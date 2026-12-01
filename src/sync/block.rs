//! Renders the generated block body for one layer.

use std::path::Path;

use anyhow::{Context, Result};

use crate::config::Config;
use crate::deps;
use crate::doc::{self, Level};
use crate::lock;
use crate::surface;

/// Max surface lines listed in the generated block before pointing at the lock.
pub(super) const EXPORT_CAP: usize = 40;

/// The body of the generated block for `layer` (without the markers).
pub(super) fn generated_block(
    root: &Path,
    cfg: &Config,
    layers: &[String],
    layer: &str,
) -> Result<String> {
    let dir = layer_dir(root, layer);
    let surface = surface::extract_layer(root, &dir, cfg)
        .with_context(|| format!("extracting surface of {layer}"))?;

    let mut out = String::new();

    out.push_str("### Exports\n\n");
    if surface.entries.is_empty() {
        out.push_str("_None._\n");
    } else {
        let shown = surface.entries.len().min(EXPORT_CAP);
        for entry in &surface.entries[..shown] {
            out.push_str("- `");
            out.push_str(entry);
            out.push_str("`\n");
        }
        if surface.entries.len() > EXPORT_CAP {
            let more = surface.entries.len() - EXPORT_CAP;
            out.push_str("- … and ");
            out.push_str(&more.to_string());
            out.push_str(" more; see `");
            out.push_str(lock::LOCK_FILE);
            out.push_str("`\n");
        }
    }

    out.push_str("\n### Dependencies\n\n");
    let deps = deps::resolve_layer(root, cfg, layers, layer)
        .with_context(|| format!("resolving dependencies of {layer}"))?;
    if deps.is_empty() {
        out.push_str("_None._\n");
    } else {
        for dep in &deps {
            out.push_str("- `");
            out.push_str(dep);
            out.push_str("`\n");
        }
    }

    out.push_str("\n### Child layers\n\n");
    let children = children_of(layers, layer);
    if children.is_empty() {
        out.push_str("_None._\n");
    } else {
        for child in children {
            let desc = child_description(root, cfg, child)?;
            out.push_str("- `");
            out.push_str(child);
            out.push('`');
            if let Some(desc) = desc {
                out.push_str(" — ");
                out.push_str(&desc);
            }
            out.push('\n');
        }
    }

    Ok(out)
}

pub(super) fn layer_dir(root: &Path, layer: &str) -> std::path::PathBuf {
    if layer == "." {
        root.to_path_buf()
    } else {
        root.join(layer)
    }
}

pub(super) fn context_rel(layer: &str, cfg: &Config) -> String {
    if layer == "." {
        cfg.context_file.clone()
    } else {
        format!("{layer}/{}", cfg.context_file)
    }
}

/// Direct child layers of `layer`: layers whose nearest ancestor layer is `layer`.
pub(super) fn children_of<'a>(layers: &'a [String], layer: &str) -> Vec<&'a str> {
    layers
        .iter()
        .filter(|l| parent_layer(layers, l) == Some(layer))
        .map(String::as_str)
        .collect()
}

/// Nearest ancestor layer of `layer`, if any.
pub(super) fn parent_layer<'a>(layers: &'a [String], layer: &str) -> Option<&'a str> {
    if layer == "." {
        return None;
    }
    let mut path = layer.to_string();
    loop {
        match path.rsplit_once('/') {
            Some((parent, _)) => {
                if let Some(found) = layers.iter().find(|l| l.as_str() == parent) {
                    return Some(found.as_str());
                }
                path = parent.to_string();
            }
            None => {
                return layers
                    .iter()
                    .find(|l| l.as_str() == ".")
                    .map(String::as_str);
            }
        }
    }
}

/// How many ancestor layers sit above `layer` (for index indentation).
pub(super) fn ancestor_depth(layers: &[String], layer: &str) -> usize {
    let mut depth = 0;
    let mut current = layer;
    while let Some(parent) = parent_layer(layers, current) {
        depth += 1;
        current = parent;
    }
    depth
}

fn child_description(root: &Path, cfg: &Config, layer: &str) -> Result<Option<String>> {
    let path = layer_dir(root, layer).join(&cfg.context_file);
    let doc = doc::load(&path)?;
    Ok(doc.frontmatter.map(|f| f.description))
}

/// Frontmatter fields sync needs from a layer, when the file parses cleanly.
pub(super) struct LayerMeta {
    pub name: String,
    pub description: String,
    pub level: Level,
}

pub(super) fn load_meta(root: &Path, cfg: &Config, layer: &str) -> Result<Option<LayerMeta>> {
    let path = layer_dir(root, layer).join(&cfg.context_file);
    let doc = doc::load(&path)?;
    Ok(doc.frontmatter.map(|f| LayerMeta {
        name: f.name,
        description: f.description,
        level: f.level,
    }))
}

/// Lock version for the index, or `-` when the layer has no lock yet.
pub(super) fn layer_version(root: &Path, layer: &str) -> Result<String> {
    match lock::read(&layer_dir(root, layer))? {
        Some(lock) => Ok(lock.version),
        None => Ok("-".to_string()),
    }
}
