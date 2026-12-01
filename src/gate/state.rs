//! Comparison of one layer's tree with its lock, shared by the tree check, the
//! `lock` command and `explain`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::config::{ChangeClass, Config};
use crate::doc::ContextFile;
use crate::lock::{self, Lock, SurfaceDiff};
use crate::resolve;
use crate::surface::Surface;

pub(crate) struct State {
    pub lock: Option<Lock>,
    /// Current body hashes of the tests the invariants reference.
    pub hashes: BTreeMap<String, String>,
    pub extractors_changed: bool,
    pub surface_changed: bool,
    pub doc_changed: bool,
    /// Invariant tests whose body hash differs from the lock (empty when
    /// `rules.invariant_test_drift` is off).
    pub drifted: Vec<String>,
    pub diff: SurfaceDiff,
    /// Class of the change since the lock; `None` when surface and doc match.
    pub class: Option<ChangeClass>,
}

pub(crate) fn layer_dir(root: &Path, layer: &str) -> PathBuf {
    if layer == "." {
        root.to_path_buf()
    } else {
        root.join(layer)
    }
}

pub(crate) fn context_path(layer: &str, cfg: &Config) -> String {
    if layer == "." {
        cfg.context_file.clone()
    } else {
        format!("{layer}/{}", cfg.context_file)
    }
}

pub(crate) fn class_name(class: ChangeClass) -> &'static str {
    match class {
        ChangeClass::Breaking => "breaking",
        ChangeClass::Additive => "additive",
        ChangeClass::Doc => "doc",
    }
}

pub(crate) fn compare(
    root: &Path,
    cfg: &Config,
    layer: &str,
    doc: &ContextFile,
    surface: &Surface,
) -> Result<State> {
    let dir = layer_dir(root, layer);
    let lock = lock::read(&dir)?;
    let hashes = resolve::invariant_test_hashes(root, &dir, cfg, doc)?;
    let mut state = State {
        lock: None,
        hashes,
        extractors_changed: false,
        surface_changed: false,
        doc_changed: false,
        drifted: Vec::new(),
        diff: SurfaceDiff::default(),
        class: None,
    };
    if let Some(old) = &lock {
        state.extractors_changed = old.extractors != surface.extractors;
        state.surface_changed = old.surface_hash != surface.hash;
        state.doc_changed = old.doc_hash != doc.doc_hash();
        if cfg.rules.invariant_test_drift {
            state.drifted = state
                .hashes
                .iter()
                .filter(|(name, hash)| old.invariant_tests.get(*name).is_some_and(|h| h != *hash))
                .map(|(name, _)| name.clone())
                .collect();
        }
        state.diff = lock::diff(&old.surface, &surface.entries);
        state.class = lock::classify(&old.surface, &surface.entries, state.doc_changed);
    }
    state.lock = lock;
    Ok(state)
}
