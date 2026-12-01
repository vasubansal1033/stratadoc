//! Resolving imports to layers and rules D001 to D003 (stream D, milestone
//! M3). See docs/design.md, section "Dependencies between layers".
//!
//! Go imports resolve through `go.mod`, Python imports through
//! `languages.python.source_roots`, and Rust `crate::` paths through the
//! crate's `src` directory. Imports outside the repository are ignored.
//!
//! The signatures in this file were fixed by stream S0 and are used by other
//! streams. Do not change them; add new items instead.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Result;

use crate::config::Config;
use crate::doc::ContextFile;
use crate::finding::Finding;
use crate::layer;

mod go;
mod python;
mod rust;

/// One import of another layer: where it is and which layer it lands in.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Import {
    layer: String,
    file: String,
    line: usize,
}

/// What a language resolver needs to turn an import into a layer.
struct Ctx<'a> {
    root: &'a Path,
    cfg: &'a Config,
    layers: &'a [String],
}

impl Ctx<'_> {
    /// Deepest layer that is `path` or a directory above it.
    fn owner(&self, path: &str) -> Option<&str> {
        self.layers
            .iter()
            .filter(|l| {
                l.as_str() == "."
                    || path == l.as_str()
                    || path
                        .strip_prefix(l.as_str())
                        .is_some_and(|r| r.starts_with('/'))
            })
            .max_by_key(|l| if l.as_str() == "." { 0 } else { l.len() })
            .map(String::as_str)
    }
}

/// Every import of another layer found in the files `layer` owns, in file and
/// line order. Imports that stay in the layer or leave the repository are
/// dropped.
fn imports_of(root: &Path, cfg: &Config, layers: &[String], layer: &str) -> Result<Vec<Import>> {
    let ctx = Ctx { root, cfg, layers };
    let dir = if layer == "." {
        root.to_path_buf()
    } else {
        root.join(layer)
    };
    let go_module = go::module_path(root);
    let mut found = Vec::new();
    for path in layer::owned_files(root, &dir, cfg)? {
        let rel = layer::rel_path(root, &path);
        let hits: Vec<(usize, String)> = match path.extension().and_then(|e| e.to_str()) {
            Some("go") => go::imports(&ctx, go_module.as_deref(), &std::fs::read_to_string(&path)?),
            Some("py") => python::imports(&ctx, &rel, &std::fs::read_to_string(&path)?),
            Some("rs") => rust::imports(&ctx, &std::fs::read_to_string(&path)?),
            _ => continue,
        };
        for (line, target) in hits {
            if target != layer {
                found.push(Import {
                    layer: target,
                    file: rel.clone(),
                    line,
                });
            }
        }
    }
    Ok(found)
}

/// Layers (paths from the root, `.` for the root) that `layer` imports,
/// excluding itself. `layers` is the output of `layer::discover`.
pub fn resolve_layer(
    root: &Path,
    cfg: &Config,
    layers: &[String],
    layer: &str,
) -> Result<BTreeSet<String>> {
    Ok(imports_of(root, cfg, layers, layer)?
        .into_iter()
        .map(|i| i.layer)
        .collect())
}

/// Rules D001, D002 and D003 for every layer in `docs`, keyed by layer path.
pub fn check(
    root: &Path,
    cfg: &Config,
    layers: &[String],
    docs: &BTreeMap<String, ContextFile>,
) -> Result<Vec<Finding>> {
    let _ = (root, cfg, layers, docs);
    todo!("stream D")
}
