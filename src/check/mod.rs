//! The `check` command (stream E): selects layers (all, `--staged`,
//! `--changed` or named), runs every rule, renders findings as text, JSON,
//! GitHub annotations or agent instructions, and chooses the exit code.
//! It owns rules C001, L001 and the `layers.enforce` downgrade.
//!
//! The signatures in this file were fixed by stream S0 and are used by other
//! streams. Do not change them; add new items instead.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Result, bail};

use crate::config::Config;
use crate::finding::Finding;

pub mod render;
pub mod rules;
pub mod select;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
    Github,
    Agent,
}

pub struct CheckOptions {
    /// Only layers that own staged files; the transition check uses `HEAD`.
    pub staged: bool,
    /// Only layers that own files changed against `HEAD` (staged or not).
    pub changed: bool,
    /// Adds the transition check against this revision.
    pub base: Option<String>,
    pub format: Format,
    /// Named layer directories; empty means every layer.
    pub layers: Vec<PathBuf>,
}

/// Runs every rule and returns the sorted findings, after applying
/// `layers.enforce`.
pub fn collect(root: &Path, cfg: &Config, opts: &CheckOptions) -> Result<Vec<Finding>> {
    let _ = (root, cfg, opts);
    todo!("stream E")
}

pub fn run(root: &Path, cfg: &Config, opts: &CheckOptions) -> Result<ExitCode> {
    let _ = (root, cfg, opts);
    bail!("not implemented yet; see docs/design.md, section \"Roadmap\", for when it lands")
}
