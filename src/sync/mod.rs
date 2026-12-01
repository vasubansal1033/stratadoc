//! The `sync` command (stream G, milestone M3): generated blocks, the root
//! index, the mirror, `CLAUDE.md` adapters and skills, and rules F005 and
//! O001. See docs/design.md, sections "The generated block" and "Agent
//! integration".
//!
//! The signatures in this file were fixed by stream S0 and are used by other
//! streams. Do not change them; add new items instead.

use std::path::Path;
use std::process::ExitCode;

use anyhow::{Result, bail};

use crate::config::Config;
use crate::finding::Finding;

/// One file `sync` owns. Paths are relative to the root, with `/`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Output {
    File { path: String, contents: String },
    Symlink { path: String, target: String },
}

/// The body of the generated block for `layer` (without the markers).
pub fn generated_block(
    root: &Path,
    cfg: &Config,
    layers: &[String],
    layer: &str,
) -> Result<String> {
    let _ = (root, cfg, layers, layer);
    todo!("stream G")
}

/// Every output `sync` would write, sorted, including each context file with
/// its generated block rewritten.
pub fn expected(root: &Path, cfg: &Config) -> Result<Vec<Output>> {
    let _ = (root, cfg);
    todo!("stream G")
}

/// Rules F005 and O001.
pub fn check(root: &Path, cfg: &Config) -> Result<Vec<Finding>> {
    let _ = (root, cfg);
    todo!("stream G")
}

pub fn run(root: &Path, cfg: &Config) -> Result<ExitCode> {
    let _ = (root, cfg);
    bail!("not implemented yet; see docs/design.md, section \"Roadmap\", for when it lands")
}
