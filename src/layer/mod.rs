//! Layer discovery and file ownership.
//!
//! A layer is a directory that contains the context file (`AGENTS.md` by
//! default). A source file belongs to the nearest layer above it. Walking a
//! layer therefore stops at any subdirectory that has its own context file,
//! because that subdirectory is a separate layer.
//!
//! Every list returned here is sorted by its `/`-separated relative path, so
//! the output does not depend on the order the file system returns entries in.

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result};
use ignore::WalkBuilder;
use ignore::overrides::{Override, OverrideBuilder};

use crate::config::Config;

/// Path of `path` relative to `root`, with `/` separators on every platform.
/// The root itself is rendered as `.`.
pub fn rel_path(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let s: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    if s.is_empty() {
        ".".to_string()
    } else {
        s.join("/")
    }
}

fn excludes(root: &Path, cfg: &Config) -> Result<Override> {
    let mut overrides = OverrideBuilder::new(root);
    for glob in &cfg.layers.exclude {
        overrides
            .add(&format!("!{glob}"))
            .with_context(|| format!("invalid exclude glob {glob:?}"))?;
    }
    Ok(overrides.build()?)
}

/// True when `dir` is matched by one of the `layers.exclude` globs.
pub fn is_excluded(root: &Path, dir: &Path, cfg: &Config) -> Result<bool> {
    Ok(excludes(root, cfg)?.matched(dir, true).is_ignore())
}

fn walker(root: &Path, start: &Path, cfg: &Config) -> Result<WalkBuilder> {
    let mut builder = WalkBuilder::new(start);
    builder
        .overrides(excludes(root, cfg)?)
        .hidden(true)
        .require_git(false)
        .sort_by_file_name(|a, b| a.cmp(b));
    Ok(builder)
}

/// Files owned by the layer at `layer_dir`: every file under it, skipping
/// subdirectories that are layers of their own, excluded paths and files
/// ignored by git.
pub fn owned_files(root: &Path, layer_dir: &Path, cfg: &Config) -> Result<Vec<PathBuf>> {
    // Callers build the root layer's directory as `root.join(".")`. Drop the
    // `.` components, or every walked path keeps a `./` and the exclude globs,
    // which are relative to the root, never match.
    let layer_dir: PathBuf = layer_dir
        .components()
        .filter(|c| !matches!(c, Component::CurDir))
        .collect();
    let context_file = cfg.context_file.clone();
    let top = layer_dir.clone();
    let mut builder = walker(root, &layer_dir, cfg)?;
    builder.filter_entry(move |e| {
        let is_dir = e.file_type().is_some_and(|t| t.is_dir());
        !(is_dir && e.path() != top && e.path().join(&context_file).is_file())
    });

    let mut files = Vec::new();
    for entry in builder.build() {
        let entry = entry?;
        if entry.file_type().is_some_and(|t| t.is_file()) {
            files.push(entry.into_path());
        }
    }
    files.sort_by_key(|p| rel_path(root, p));
    Ok(files)
}

/// Every layer under `root`, as directories relative to the root.
pub fn discover(root: &Path, cfg: &Config) -> Result<Vec<String>> {
    let mut layers = Vec::new();
    for entry in walker(root, root, cfg)?.build() {
        let entry = entry?;
        let is_context = entry.file_type().is_some_and(|t| t.is_file())
            && entry.file_name() == cfg.context_file.as_str();
        if is_context && let Some(dir) = entry.path().parent() {
            layers.push(rel_path(root, dir));
        }
    }
    layers.sort();
    Ok(layers)
}
