//! Resolving `[file: ...]`, `[symbol: ...]` and `[test: ...]` references
//! (stream B, milestone M1), and hashing test bodies for rule G003.
//!
//! See docs/design.md, sections "References" and "The lock file". Tests are
//! found with tree-sitter in Go, Python and Rust files.
//!
//! The signatures in this file were fixed by stream S0 and are used by other
//! streams. Do not change them; add new items instead.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;

use crate::config::Config;
use crate::doc::ContextFile;
use crate::finding::Finding;
use crate::surface::Surface;

/// A test function found for a `[test: ...]` reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestFn {
    /// File relative to the root, with `/` separators.
    pub file: String,
    /// Name as it appears in the reference (`Class.test_name` for a method).
    pub name: String,
    /// `sha256:` hash of the function body's token sequence, so reformatting
    /// does not change it.
    pub body_hash: String,
}

/// Rule R001 for one layer.
pub fn check_references(
    root: &Path,
    layer_dir: &Path,
    cfg: &Config,
    doc: &ContextFile,
    surface: &Surface,
) -> Result<Vec<Finding>> {
    let _ = (root, layer_dir, cfg, doc, surface);
    todo!("stream B")
}

/// Finds the test a `[test: ...]` target names, relative to `layer_dir`
/// (or the root when it starts with `/`).
pub fn find_test(
    root: &Path,
    layer_dir: &Path,
    cfg: &Config,
    target: &str,
) -> Result<Option<TestFn>> {
    let _ = (root, layer_dir, cfg, target);
    todo!("stream B")
}

/// Body hashes of every test referenced from the layer's Invariants section,
/// keyed by the reference target as written. Unresolved targets are omitted.
pub fn invariant_test_hashes(
    root: &Path,
    layer_dir: &Path,
    cfg: &Config,
    doc: &ContextFile,
) -> Result<BTreeMap<String, String>> {
    let _ = (root, layer_dir, cfg, doc);
    todo!("stream B")
}
