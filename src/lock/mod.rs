//! The lock file format, change classification and version bumps (stream C,
//! milestone M2). See docs/design.md, sections "The lock file" and "The lock
//! step". The `lock` command itself lives in `gate`.
//!
//! The types and signatures in this file were fixed by stream S0 and are used
//! by other streams. Do not change them; add new items instead.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::config::ChangeClass;

pub const LOCK_FILE: &str = ".stratadoc.lock";
pub const SCHEMA: u32 = 1;
/// Version recorded by the first lock of a layer.
pub const INITIAL_VERSION: &str = "0.1.0";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    pub schema: u32,
    pub version: String,
    pub extractors: Vec<String>,
    pub surface_hash: String,
    pub doc_hash: String,
    pub surface: Vec<String>,
    #[serde(default)]
    pub invariant_tests: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ack: Option<Ack>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ack {
    pub surface_hash: String,
    pub reason: String,
}

/// Surface lines added and removed between two locks, each sorted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SurfaceDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

pub fn parse(text: &str) -> Result<Lock> {
    let _ = text;
    todo!("stream C")
}

/// Renders a lock byte for byte reproducibly, starting with the header
/// comment shown in the design document.
pub fn render(lock: &Lock) -> String {
    let _ = lock;
    todo!("stream C")
}

/// Reads `<layer_dir>/.stratadoc.lock`; `Ok(None)` when it does not exist.
pub fn read(layer_dir: &Path) -> Result<Option<Lock>> {
    let _ = layer_dir;
    todo!("stream C")
}

pub fn write(layer_dir: &Path, lock: &Lock) -> Result<()> {
    let _ = (layer_dir, lock);
    todo!("stream C")
}

pub fn diff(old: &[String], new: &[String]) -> SurfaceDiff {
    let _ = (old, new);
    todo!("stream C")
}

/// Classifies a change. `None` when neither the surface nor the doc changed.
pub fn classify(old: &[String], new: &[String], doc_changed: bool) -> Option<ChangeClass> {
    let _ = (old, new, doc_changed);
    todo!("stream C")
}

/// Applies the semver bump for `class` to `version` (`breaking` bumps major,
/// `additive` minor, `doc` patch).
pub fn bump(version: &str, class: ChangeClass) -> Result<String> {
    let _ = (version, class);
    todo!("stream C")
}
