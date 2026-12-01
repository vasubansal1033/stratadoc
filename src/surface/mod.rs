//! Public surface extraction.
//!
//! The surface of a layer is the sorted, de-duplicated list of public
//! declarations in the files the layer owns, rendered as canonical one-line
//! strings, plus the list of modules those files import. The surface hash is a
//! SHA-256 over the entries. The change gate compares this hash with the one in
//! the layer's lock file (see docs/design.md, section "The change gate").

pub mod go;
mod normalize;
pub mod python;
pub mod rust;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::config::Config;
use crate::layer;

/// Languages with a surface extractor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Go,
    Python,
    Rust,
}

impl Lang {
    pub fn from_path(path: &Path) -> Option<Lang> {
        match path.extension()?.to_str()? {
            "go" => Some(Lang::Go),
            "py" => Some(Lang::Python),
            "rs" => Some(Lang::Rust),
            _ => None,
        }
    }

    pub fn extractor_version(self) -> &'static str {
        match self {
            Lang::Go => go::EXTRACTOR_VERSION,
            Lang::Python => python::EXTRACTOR_VERSION,
            Lang::Rust => rust::EXTRACTOR_VERSION,
        }
    }

    /// Test files are owned by a layer but are not part of its surface. They
    /// will be read later to resolve `[test: ...]` references.
    pub fn is_test_file(self, path: &Path) -> bool {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        match self {
            Lang::Go => name.ends_with("_test.go"),
            Lang::Python => {
                name.starts_with("test_") || name.ends_with("_test.py") || name == "conftest.py"
            }
            // Integration tests live in a `tests` directory, and a
            // `#[cfg(test)] mod tests;` declaration points at `tests.rs`.
            // Pass a path relative to the layer so that a `tests` directory
            // above the layer does not make every file a test.
            Lang::Rust => {
                name == "tests.rs"
                    || path
                        .parent()
                        .is_some_and(|p| p.components().any(|c| c.as_os_str() == "tests"))
            }
        }
    }
}

/// What one source file contributes.
#[derive(Debug, Default)]
pub struct FileSurface {
    pub entries: BTreeSet<String>,
    pub imports: BTreeSet<String>,
}

/// The surface of one layer.
#[derive(Debug, Serialize)]
pub struct Surface {
    /// Layer directory relative to the repository root, with `/` separators.
    pub layer: String,
    /// `sha256:` followed by the hex digest of the entries.
    pub hash: String,
    /// Extractor versions used, one per language present, sorted.
    pub extractors: Vec<String>,
    /// Source files that contributed entries, relative to the root.
    pub files: Vec<String>,
    pub entries: Vec<String>,
    /// Imported modules as written in the source. Resolving them to layers is
    /// a later milestone (docs/design.md, section "Roadmap").
    pub imports: Vec<String>,
}

/// Extracts the surface of the layer rooted at `layer_dir`.
pub fn extract_layer(root: &Path, layer_dir: &Path, cfg: &Config) -> Result<Surface> {
    let files = layer::owned_files(root, layer_dir, cfg)?;
    let mut entries = BTreeSet::new();
    let mut imports = BTreeSet::new();
    let mut langs = BTreeSet::new();
    let mut contributing = Vec::new();

    for path in files {
        let Some(lang) = Lang::from_path(&path) else {
            continue;
        };
        if lang.is_test_file(path.strip_prefix(layer_dir).unwrap_or(&path)) {
            continue;
        }
        let src = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        let fs = match lang {
            Lang::Go => go::extract(&src, &go_package(layer_dir, &path)),
            Lang::Python => python::extract(&src, &python_module(layer_dir, &path)),
            Lang::Rust => rust::extract(&src, &rust_module(layer_dir, &path)),
        }
        .with_context(|| format!("extracting the surface of {}", path.display()))?;
        langs.insert(lang);
        contributing.push(layer::rel_path(root, &path));
        entries.extend(fs.entries);
        imports.extend(fs.imports);
    }

    let entries: Vec<String> = entries.into_iter().collect();
    Ok(Surface {
        layer: layer::rel_path(root, layer_dir),
        hash: hash_entries(&entries),
        extractors: langs
            .iter()
            .map(|l| l.extractor_version().to_string())
            .collect(),
        files: contributing,
        entries,
        imports: imports.into_iter().collect(),
    })
}

/// Package directory of a Go file relative to its layer: empty for files in
/// the layer directory itself, `util` for `util/helpers.go`. In Go every
/// directory is its own package, so entries from a subdirectory that is not a
/// layer of its own are prefixed with it.
fn go_package(layer_dir: &Path, file: &Path) -> String {
    let dir = file.parent().unwrap_or(layer_dir);
    let rel = dir.strip_prefix(layer_dir).unwrap_or(Path::new(""));
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Dotted module path of a Python file relative to its layer: `session` for
/// `session.py`, `sub.util` for `sub/util.py`, `__init__` for the package file.
fn python_module(layer_dir: &Path, file: &Path) -> String {
    let rel: PathBuf = file
        .strip_prefix(layer_dir)
        .unwrap_or(file)
        .with_extension("");
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(".")
}

/// `::` path of a Rust file relative to its layer: `lock::diff` for
/// `lock/diff.rs` and `lock` for `lock/mod.rs`. The files that root a module
/// tree (`mod.rs` anywhere, `lib.rs` and `main.rs` in the layer directory)
/// have no module of their own.
fn rust_module(layer_dir: &Path, file: &Path) -> String {
    let rel = file
        .strip_prefix(layer_dir)
        .unwrap_or(file)
        .with_extension("");
    let mut parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let last = parts.last().map(String::as_str);
    if last == Some("mod") || (parts.len() == 1 && matches!(last, Some("lib" | "main"))) {
        parts.pop();
    }
    parts.join("::")
}

/// SHA-256 over the entries joined by `\n`, with a trailing `\n`.
pub fn hash_entries(entries: &[String]) -> String {
    let mut h = Sha256::new();
    for e in entries {
        h.update(e.as_bytes());
        h.update(b"\n");
    }
    let digest = h.finalize();
    let mut hex = String::with_capacity(7 + digest.len() * 2);
    hex.push_str("sha256:");
    for b in digest.iter() {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

/// Tree-sitter recovers from syntax errors and still returns a tree, but the
/// surface read from a broken tree is not reliable. Reporting the error keeps
/// `check` from passing or failing for the wrong reason.
pub(crate) fn reject_syntax_errors(tree: &tree_sitter::Tree) -> Result<()> {
    let root = tree.root_node();
    if !root.has_error() {
        return Ok(());
    }
    // Descend into the first child that contains the error until reaching the
    // smallest such node, and report where it starts.
    let mut node = root;
    loop {
        if node.is_error() || node.is_missing() {
            break;
        }
        let mut c = node.walk();
        let next = node
            .children(&mut c)
            .find(|ch| ch.has_error() || ch.is_error() || ch.is_missing());
        match next {
            Some(ch) => node = ch,
            None => break,
        }
    }
    let p = node.start_position();
    anyhow::bail!(
        "syntax error near line {}, column {} (in a {} node)",
        p.row + 1,
        p.column + 1,
        node.kind()
    )
}
