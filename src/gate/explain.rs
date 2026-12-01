//! The `explain` command: what differs from the lock and what to do next.

use std::path::Path;
use std::process::ExitCode;

use anyhow::Result;

use super::layers;
use super::state::{class_name, compare, context_path, layer_dir};
use crate::config::Config;
use crate::doc;
use crate::surface;

pub(super) fn run(root: &Path, cfg: &Config, arg: &Path) -> Result<ExitCode> {
    let layer = layers::one(root, cfg, arg)?;
    let dir = layer_dir(root, &layer);
    let ctx = context_path(&layer, cfg);
    let doc = doc::load(&dir.join(&cfg.context_file))?;
    let surface = surface::extract_layer(root, &dir, cfg)?;
    let st = compare(root, cfg, &layer, &doc, &surface)?;

    println!("{layer}");
    let Some(old) = &st.lock else {
        println!("  no lock file yet");
        println!("  next: stratadoc lock {layer}");
        return Ok(ExitCode::SUCCESS);
    };
    println!("  locked version: {}", old.version);

    if st.extractors_changed {
        println!(
            "  extractor: locked with {}, tree uses {}",
            old.extractors.join(", "),
            surface.extractors.join(", ")
        );
        println!("  next: in its own change, stratadoc lock --all --extractor-upgrade");
        return Ok(ExitCode::SUCCESS);
    }

    if st.surface_changed {
        let class = st.class;
        println!(
            "  surface: changed ({})",
            class.map_or("unknown", class_name)
        );
        for l in &st.diff.removed {
            println!("    - {l}");
        }
        for l in &st.diff.added {
            println!("    + {l}");
        }
    } else {
        println!("  surface: unchanged");
    }
    println!(
        "  {ctx}: {}",
        if st.doc_changed {
            "changed since the lock"
        } else {
            "unchanged since the lock"
        }
    );
    for name in &st.drifted {
        println!("  invariant test changed: {name}");
    }

    if !st.surface_changed && !st.doc_changed && st.drifted.is_empty() {
        println!("  next: nothing to do");
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(class) = st.class {
        let bumped = crate::lock::bump(&old.version, class)?;
        println!("  version after lock: {bumped}");
    }
    if st.doc_changed {
        println!("  next: stratadoc lock {layer}");
    } else if st.surface_changed {
        let class = st.class.unwrap_or(crate::config::ChangeClass::Doc);
        println!("  next: update {ctx}, then stratadoc lock {layer}");
        if cfg.rules.ack_allowed.contains(&class) {
            println!(
                "  or, if the description is still right: stratadoc lock {layer} --ack \"reason\""
            );
        } else {
            println!(
                "  a {} change cannot be acknowledged here",
                class_name(class)
            );
        }
    } else {
        println!(
            "  next: review the invariants in {ctx}, then stratadoc lock {layer} (or --ack \"reason\")"
        );
    }
    Ok(ExitCode::SUCCESS)
}
