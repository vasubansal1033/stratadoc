//! The change gate (stream F, milestone M2): the tree check (L002, G001 to
//! G003), the transition check against a base commit (G004, G005), and the
//! `lock` and `explain` commands. See docs/design.md, section "The change
//! gate".
//!
//! The signatures in this file were fixed by stream S0 and are used by other
//! streams. Do not change them; add new items instead.

mod state;
#[cfg(test)]
mod testutil;
mod tree;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Result, bail};

use crate::config::Config;
use crate::doc::ContextFile;
use crate::finding::Finding;
use crate::surface::Surface;

pub struct LockOptions {
    /// Layer directories; empty with `all == false` means the layer containing
    /// the current directory.
    pub layers: Vec<PathBuf>,
    pub all: bool,
    pub ack: Option<String>,
    pub extractor_upgrade: bool,
}

/// L002 and G001 to G003 for one layer.
pub fn tree_check(
    root: &Path,
    cfg: &Config,
    layer: &str,
    doc: &ContextFile,
    surface: &Surface,
) -> Result<Vec<Finding>> {
    tree::run(root, cfg, layer, doc, surface)
}

/// G004 and G005 for `layers`, comparing each lock at `base` with the tree.
pub fn transition_check(
    root: &Path,
    cfg: &Config,
    base: &str,
    layers: &[String],
) -> Result<Vec<Finding>> {
    let _ = (root, cfg, base, layers);
    todo!("stream F")
}

pub fn lock(root: &Path, cfg: &Config, opts: &LockOptions) -> Result<ExitCode> {
    let _ = (root, cfg, opts);
    bail!("not implemented yet; see docs/design.md, section \"Roadmap\", for when it lands")
}

pub fn explain(root: &Path, cfg: &Config, layer: &Path) -> Result<ExitCode> {
    let _ = (root, cfg, layer);
    bail!("not implemented yet; see docs/design.md, section \"Roadmap\", for when it lands")
}
