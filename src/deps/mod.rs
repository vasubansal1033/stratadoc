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

/// Layers (paths from the root, `.` for the root) that `layer` imports,
/// excluding itself. `layers` is the output of `layer::discover`.
pub fn resolve_layer(
    root: &Path,
    cfg: &Config,
    layers: &[String],
    layer: &str,
) -> Result<BTreeSet<String>> {
    let _ = (root, cfg, layers, layer);
    todo!("stream D")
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
