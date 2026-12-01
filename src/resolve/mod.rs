//! Resolving `[file: ...]`, `[symbol: ...]` and `[test: ...]` references
//! (stream B, milestone M1), and hashing test bodies for rule G003.
//!
//! See docs/design.md, sections "References" and "The lock file". Tests are
//! found with tree-sitter in Go, Python and Rust files.
//!
//! The signatures in this file were fixed by stream S0 and are used by other
//! streams. Do not change them; add new items instead.

mod files;
mod go;
mod hash;
mod python;
mod rust;
mod symbol;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::config::Config;
use crate::doc::{ContextFile, RefKind};
use crate::finding::Finding;
use crate::layer;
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
    let layer = layer::rel_path(root, layer_dir);
    let context_file = context_rel(&layer, cfg);
    let mut findings = Vec::new();

    for reference in all_references(doc) {
        let ok = match reference.kind {
            RefKind::File => file_exists(root, layer_dir, &reference.target),
            RefKind::Symbol => symbol::resolves(root, layer_dir, cfg, surface, &reference.target)?,
            RefKind::Test => find_test(root, layer_dir, cfg, &reference.target)?.is_some(),
        };
        if !ok {
            findings.push(
                Finding::error(
                    layer.clone(),
                    "R001",
                    format!(
                        "unresolved reference [{}: {}]",
                        kind_label(reference.kind),
                        reference.target
                    ),
                )
                .at(&context_file, Some(reference.line)),
            );
        }
    }
    Ok(findings)
}

/// Finds the test a `[test: ...]` target names, relative to `layer_dir`
/// (or the root when it starts with `/`).
pub fn find_test(
    root: &Path,
    layer_dir: &Path,
    cfg: &Config,
    target: &str,
) -> Result<Option<TestFn>> {
    let (path_prefix, name) = split_test_target(target);
    let files = test_files_for(root, layer_dir, cfg, path_prefix)?;
    let mut matches = Vec::new();
    for path in files {
        let rel = layer::rel_path(root, &path);
        let Some(lang) = files::lang_of(&path) else {
            continue;
        };
        let src = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        let found = match lang {
            files::SourceLang::Go => go::find_tests(&src, &rel)?,
            files::SourceLang::Python => python::find_tests(&src, &rel)?,
            files::SourceLang::Rust => rust::find_tests(&src, &rel)?,
        };
        matches.extend(found.into_iter().filter(|t| t.name == name));
    }
    Ok(matches.into_iter().next())
}

/// Body hashes of every test referenced from the layer's Invariants section,
/// keyed by the reference target as written. Unresolved targets are omitted.
pub fn invariant_test_hashes(
    root: &Path,
    layer_dir: &Path,
    cfg: &Config,
    doc: &ContextFile,
) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    let Some(section) = doc.section("Invariants") else {
        return Ok(out);
    };
    for item in &section.items {
        for reference in &item.references {
            if reference.kind != RefKind::Test {
                continue;
            }
            if out.contains_key(&reference.target) {
                continue;
            }
            if let Some(test) = find_test(root, layer_dir, cfg, &reference.target)? {
                out.insert(reference.target.clone(), test.body_hash);
            }
        }
    }
    Ok(out)
}

fn kind_label(kind: RefKind) -> &'static str {
    match kind {
        RefKind::File => "file",
        RefKind::Symbol => "symbol",
        RefKind::Test => "test",
    }
}

fn context_rel(layer: &str, cfg: &Config) -> String {
    if layer == "." {
        cfg.context_file.clone()
    } else {
        format!("{}/{}", layer, cfg.context_file)
    }
}

/// Walks sections directly so this stream does not call `ContextFile::references`,
/// which stream A still owns.
fn all_references(doc: &ContextFile) -> Vec<&crate::doc::Reference> {
    doc.sections
        .iter()
        .flat_map(|s| s.items.iter())
        .flat_map(|i| i.references.iter())
        .collect()
}

fn file_exists(root: &Path, layer_dir: &Path, target: &str) -> bool {
    let path = resolve_path(root, layer_dir, target);
    path.exists()
}

fn resolve_path(root: &Path, layer_dir: &Path, target: &str) -> PathBuf {
    if let Some(rest) = target.strip_prefix('/') {
        root.join(rest)
    } else {
        layer_dir.join(target)
    }
}

/// Splits `Name`, `path::Name` or `/path::Name` into `(Optional path, name)`.
fn split_test_target(target: &str) -> (Option<&str>, &str) {
    match target.rsplit_once("::") {
        Some((path, name)) => (Some(path), name),
        None => (None, target),
    }
}

fn test_files_for(
    root: &Path,
    layer_dir: &Path,
    cfg: &Config,
    path_prefix: Option<&str>,
) -> Result<Vec<PathBuf>> {
    if let Some(prefix) = path_prefix {
        let path = resolve_path(root, layer_dir, prefix);
        if path.is_file() {
            return Ok(vec![path]);
        }
        if path.is_dir() {
            let mut files = Vec::new();
            for entry in layer::owned_files(root, layer_dir, cfg)? {
                if entry.starts_with(&path) && is_candidate_test_file(&entry) {
                    files.push(entry);
                }
            }
            // Path may sit outside the layer (e.g. `/tests/cli.rs`); read it directly.
            if files.is_empty() && path.exists() {
                collect_dir_tests(&path, &mut files)?;
            }
            files.sort();
            return Ok(files);
        }
        return Ok(Vec::new());
    }

    let mut files = Vec::new();
    for path in layer::owned_files(root, layer_dir, cfg)? {
        if is_candidate_test_file(&path) {
            files.push(path);
        }
    }
    Ok(files)
}

fn is_candidate_test_file(path: &Path) -> bool {
    match files::lang_of(path) {
        Some(files::SourceLang::Go) | Some(files::SourceLang::Python) => files::is_test_file(path),
        // Rust tests live in any `.rs` file (`#[test]`), including `tests/`.
        Some(files::SourceLang::Rust) => true,
        None => false,
    }
}

fn collect_dir_tests(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_dir_tests(&path, out)?;
        } else if is_candidate_test_file(&path) {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::{Frontmatter, Item, Level, Reference, Section};
    use crate::surface::Surface;
    use std::collections::BTreeSet;
    use tempfile::TempDir;

    fn empty_surface(layer: &str) -> Surface {
        Surface {
            layer: layer.into(),
            hash: "sha256:00".into(),
            extractors: vec![],
            files: vec![],
            entries: vec![],
            imports: vec![],
        }
    }

    fn doc_with_refs(refs: Vec<Reference>) -> ContextFile {
        ContextFile {
            text: String::new(),
            frontmatter: Some(Frontmatter {
                name: "demo".into(),
                description: "demo layer".into(),
                level: Level::Module,
                owners: vec![],
                depends_on: vec![],
            }),
            frontmatter_error: None,
            sections: vec![Section {
                heading: "Invariants".into(),
                line: 1,
                body: String::new(),
                items: vec![Item {
                    line: 2,
                    text: "item".into(),
                    references: refs,
                }],
            }],
            generated: None,
        }
    }

    fn write(dir: &Path, rel: &str, contents: &str) {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, contents).unwrap();
    }

    #[test]
    fn find_test_discovers_go_python_and_rust() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        write(root, "AGENTS.md", "layer\n");
        write(
            root,
            "session_test.go",
            "package p\nimport \"testing\"\nfunc TestRefresh(t *testing.T) { x := 1 }\n",
        );
        write(
            root,
            "test_session.py",
            "def test_refresh():\n    x = 1\n\nclass Suite:\n    def test_other(self):\n        pass\n",
        );
        write(root, "lib.rs", "#[test]\nfn refresh_ok() { let x = 1; }\n");

        let cfg = Config::default();
        let go = find_test(root, root, &cfg, "TestRefresh").unwrap().unwrap();
        assert_eq!(go.file, "session_test.go");
        assert!(go.body_hash.starts_with("sha256:"));

        let py = find_test(root, root, &cfg, "test_refresh")
            .unwrap()
            .unwrap();
        assert_eq!(py.name, "test_refresh");

        let method = find_test(root, root, &cfg, "Suite.test_other")
            .unwrap()
            .unwrap();
        assert_eq!(method.name, "Suite.test_other");

        let rs = find_test(root, root, &cfg, "refresh_ok").unwrap().unwrap();
        assert_eq!(rs.file, "lib.rs");

        let keyed = find_test(root, root, &cfg, "session_test.go::TestRefresh")
            .unwrap()
            .unwrap();
        assert_eq!(keyed.name, "TestRefresh");

        assert!(find_test(root, root, &cfg, "Missing").unwrap().is_none());
    }

    #[test]
    fn check_references_reports_r001() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        write(root, "AGENTS.md", "layer\n");
        write(root, "readme.md", "hi\n");
        write(
            root,
            "session.go",
            "package p\nfunc Refresh() {}\ntype Session struct { UserID string }\n",
        );
        write(
            root,
            "session_test.go",
            "package p\nimport \"testing\"\nfunc TestRefresh(t *testing.T) {}\n",
        );

        let doc = doc_with_refs(vec![
            Reference {
                kind: RefKind::File,
                target: "readme.md".into(),
                line: 3,
            },
            Reference {
                kind: RefKind::File,
                target: "missing.md".into(),
                line: 4,
            },
            Reference {
                kind: RefKind::Symbol,
                target: "Refresh".into(),
                line: 5,
            },
            Reference {
                kind: RefKind::Symbol,
                target: "Session.UserID".into(),
                line: 6,
            },
            Reference {
                kind: RefKind::Symbol,
                target: "NoSuch".into(),
                line: 7,
            },
            Reference {
                kind: RefKind::Test,
                target: "TestRefresh".into(),
                line: 8,
            },
            Reference {
                kind: RefKind::Test,
                target: "TestMissing".into(),
                line: 9,
            },
        ]);

        let mut surface = empty_surface(".");
        surface.entries = vec![
            "func Refresh()".into(),
            "type Session struct".into(),
            "field Session.UserID string".into(),
        ];

        let cfg = Config::default();
        let findings = check_references(root, root, &cfg, &doc, &surface).unwrap();
        let msgs: BTreeSet<_> = findings.iter().map(|f| f.message.as_str()).collect();
        assert!(msgs.contains("unresolved reference [file: missing.md]"));
        assert!(msgs.contains("unresolved reference [symbol: NoSuch]"));
        assert!(msgs.contains("unresolved reference [test: TestMissing]"));
        assert_eq!(findings.len(), 3);
        assert!(findings.iter().all(|f| f.rule == "R001"));
    }

    #[test]
    fn invariant_test_hashes_keys_by_target() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        write(root, "AGENTS.md", "layer\n");
        write(
            root,
            "session_test.go",
            "package p\nimport \"testing\"\nfunc TestRefresh(t *testing.T) { x := 1 }\n",
        );
        let doc = doc_with_refs(vec![
            Reference {
                kind: RefKind::Test,
                target: "TestRefresh".into(),
                line: 2,
            },
            Reference {
                kind: RefKind::Test,
                target: "TestMissing".into(),
                line: 3,
            },
        ]);
        let cfg = Config::default();
        let hashes = invariant_test_hashes(root, root, &cfg, &doc).unwrap();
        assert_eq!(hashes.len(), 1);
        assert!(hashes["TestRefresh"].starts_with("sha256:"));
    }

    #[test]
    fn root_absolute_test_path() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        write(root, "pkg/AGENTS.md", "layer\n");
        write(
            root,
            "tests/cli.rs",
            "#[test]\nfn planned_init_exits_with_code_2() {}\n",
        );
        let cfg = Config::default();
        let layer = root.join("pkg");
        let found = find_test(
            root,
            &layer,
            &cfg,
            "/tests/cli.rs::planned_init_exits_with_code_2",
        )
        .unwrap()
        .unwrap();
        assert_eq!(found.file, "tests/cli.rs");
    }
}
