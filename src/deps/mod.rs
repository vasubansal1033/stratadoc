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
use crate::layer;

mod go;
mod python;
mod rust;

/// One import of another layer: where it is and which layer it lands in.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Import {
    layer: String,
    file: String,
    line: usize,
}

/// What a language resolver needs to turn an import into a layer.
struct Ctx<'a> {
    root: &'a Path,
    cfg: &'a Config,
    layers: &'a [String],
}

impl Ctx<'_> {
    /// Deepest layer that is `path` or a directory above it.
    fn owner(&self, path: &str) -> Option<&str> {
        self.layers
            .iter()
            .filter(|l| {
                l.as_str() == "."
                    || path == l.as_str()
                    || path
                        .strip_prefix(l.as_str())
                        .is_some_and(|r| r.starts_with('/'))
            })
            .max_by_key(|l| if l.as_str() == "." { 0 } else { l.len() })
            .map(String::as_str)
    }
}

/// Every import of another layer found in the files `layer` owns, in file and
/// line order. Imports that stay in the layer or leave the repository are
/// dropped.
fn imports_of(root: &Path, cfg: &Config, layers: &[String], layer: &str) -> Result<Vec<Import>> {
    let ctx = Ctx { root, cfg, layers };
    let dir = if layer == "." {
        root.to_path_buf()
    } else {
        root.join(layer)
    };
    let go_module = go::module_path(root);
    let mut found = Vec::new();
    for path in layer::owned_files(root, &dir, cfg)? {
        let rel = layer::rel_path(root, &path);
        let hits: Vec<(usize, String)> = match path.extension().and_then(|e| e.to_str()) {
            Some("go") => go::imports(&ctx, go_module.as_deref(), &std::fs::read_to_string(&path)?),
            Some("py") => python::imports(&ctx, &rel, &std::fs::read_to_string(&path)?),
            Some("rs") => rust::imports(&ctx, &std::fs::read_to_string(&path)?),
            _ => continue,
        };
        for (line, target) in hits {
            if target != layer {
                found.push(Import {
                    layer: target,
                    file: rel.clone(),
                    line,
                });
            }
        }
    }
    Ok(found)
}

/// Layers (paths from the root, `.` for the root) that `layer` imports,
/// excluding itself. `layers` is the output of `layer::discover`.
pub fn resolve_layer(
    root: &Path,
    cfg: &Config,
    layers: &[String],
    layer: &str,
) -> Result<BTreeSet<String>> {
    Ok(imports_of(root, cfg, layers, layer)?
        .into_iter()
        .map(|i| i.layer)
        .collect())
}

/// True when `ancestor` is a directory above `layer`.
fn is_ancestor(ancestor: &str, layer: &str) -> bool {
    ancestor != layer
        && (ancestor == "."
            || layer
                .strip_prefix(ancestor)
                .is_some_and(|r| r.starts_with('/')))
}

/// Rules D001, D002 and D003 for every layer in `docs`, keyed by layer path.
pub fn check(
    root: &Path,
    cfg: &Config,
    layers: &[String],
    docs: &BTreeMap<String, ContextFile>,
) -> Result<Vec<Finding>> {
    let mut findings = Vec::new();
    // Edges of the dependency graph: declared and imported.
    let mut graph: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (layer, doc) in docs {
        let Some(fm) = &doc.frontmatter else {
            continue;
        };
        let declared: BTreeSet<&str> = fm.depends_on.iter().map(String::as_str).collect();
        let imports = imports_of(root, cfg, layers, layer)?;
        let edges = graph.entry(layer).or_default();
        edges.extend(declared.iter().map(|d| d.to_string()));
        let mut reported = BTreeSet::new();
        for imp in &imports {
            edges.insert(imp.layer.clone());
            if declared.contains(imp.layer.as_str())
                || is_ancestor(&imp.layer, layer)
                || !reported.insert(&imp.layer)
            {
                continue;
            }
            findings.push(
                Finding::error(
                    layer,
                    "D001",
                    format!("imports layer {} which is not in depends_on", imp.layer),
                )
                .at(&imp.file, Some(imp.line))
                .with_details(vec![format!(
                    "add {} to depends_on in {}/{}",
                    imp.layer, layer, cfg.context_file
                )]),
            );
        }
        let used: BTreeSet<&str> = imports.iter().map(|i| i.layer.as_str()).collect();
        for dep in &declared {
            if !used.contains(dep) {
                findings.push(Finding::warning(
                    layer,
                    "D002",
                    format!("depends_on lists {dep} but no file imports it"),
                ));
            }
        }
    }
    if !cfg.rules.allow_cycles {
        findings.extend(cycles(&graph));
    }
    findings.sort();
    Ok(findings)
}

/// D003: one finding per group of layers that can all reach each other.
/// Ancestors a child imports are part of the graph, so a parent that imports
/// its own child closes a cycle.
fn cycles(graph: &BTreeMap<&str, BTreeSet<String>>) -> Vec<Finding> {
    let reach = |start: &str| -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        let mut stack = vec![start.to_string()];
        while let Some(n) = stack.pop() {
            for next in graph.get(n.as_str()).into_iter().flatten() {
                if seen.insert(next.clone()) {
                    stack.push(next.clone());
                }
            }
        }
        seen
    };
    let reaches: BTreeMap<&str, BTreeSet<String>> = graph.keys().map(|k| (*k, reach(k))).collect();
    let mut done = BTreeSet::new();
    let mut out = Vec::new();
    for (&layer, from) in &reaches {
        if !from.contains(layer) || done.contains(layer) {
            continue;
        }
        let group: Vec<&str> = reaches
            .iter()
            .filter(|(m, r)| from.contains(**m) && r.contains(layer))
            .map(|(m, _)| *m)
            .chain([layer])
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        done.extend(group.iter().copied());
        out.push(Finding::error(
            layer,
            "D003",
            format!(
                "layers depend on each other in a cycle: {}",
                group.join(", ")
            ),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::{Frontmatter, Level};
    use std::fs;

    /// Built by hand because `doc::parse` belongs to stream A.
    fn context(deps: &[&str]) -> ContextFile {
        ContextFile {
            text: String::new(),
            frontmatter: Some(Frontmatter {
                name: "x".into(),
                description: "d".into(),
                level: Level::Module,
                owners: Vec::new(),
                depends_on: deps.iter().map(|d| d.to_string()).collect(),
            }),
            frontmatter_error: None,
            sections: Vec::new(),
            generated: None,
        }
    }

    /// Rust crate with layers a, b, c; a imports b and c.
    fn fixture() -> (tempfile::TempDir, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        for (p, c) in [
            ("src/a/mod.rs", "use crate::b::X;\nuse crate::c::Y;\n"),
            ("src/b/mod.rs", "use crate::a::Z;\n"),
            ("src/c/mod.rs", ""),
        ] {
            fs::create_dir_all(r.join(p).parent().unwrap()).unwrap();
            fs::write(r.join(p), c).unwrap();
        }
        let layers: Vec<String> = ["src/a", "src/b", "src/c"].map(String::from).into();
        (dir, layers)
    }

    fn docs(entries: &[(&str, &[&str])]) -> BTreeMap<String, ContextFile> {
        entries
            .iter()
            .map(|(l, d)| (l.to_string(), context(d)))
            .collect()
    }

    fn rules(f: &[Finding]) -> Vec<(&'static str, &str)> {
        f.iter().map(|f| (f.rule, f.layer.as_str())).collect()
    }

    #[test]
    fn undeclared_import_is_d001_and_unused_dependency_is_d002() {
        let (dir, layers) = fixture();
        let docs = docs(&[("src/a", &["src/b"]), ("src/c", &["src/b"])]);
        let mut cfg = Config::default();
        cfg.rules.allow_cycles = true;
        let f = check(dir.path(), &cfg, &layers, &docs).unwrap();
        assert_eq!(rules(&f), [("D001", "src/a"), ("D002", "src/c")]);
        assert_eq!(f[0].file.as_deref(), Some("src/a/mod.rs"));
        assert_eq!(f[0].line, Some(2));
        assert_eq!(f[1].severity, crate::finding::Severity::Warning);
    }

    #[test]
    fn cycle_is_d003_unless_allowed() {
        let (dir, layers) = fixture();
        let docs = docs(&[
            ("src/a", &["src/b", "src/c"]),
            ("src/b", &["src/a"]),
            ("src/c", &[]),
        ]);
        let f = check(dir.path(), &Config::default(), &layers, &docs).unwrap();
        assert_eq!(rules(&f), [("D003", "src/a")]);
        assert!(f[0].message.ends_with("src/a, src/b"));
        let mut cfg = Config::default();
        cfg.rules.allow_cycles = true;
        assert!(check(dir.path(), &cfg, &layers, &docs).unwrap().is_empty());
    }

    #[test]
    fn child_may_import_ancestor_without_declaring_it() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        fs::create_dir_all(r.join("src/a")).unwrap();
        fs::write(r.join("src/a/mod.rs"), "use crate::top::T;\n").unwrap();
        fs::write(r.join("src/top.rs"), "").unwrap();
        let layers: Vec<String> = [".", "src/a"].map(String::from).into();
        let docs = docs(&[(".", &[]), ("src/a", &[])]);
        let f = check(r, &Config::default(), &layers, &docs).unwrap();
        assert!(f.is_empty(), "{f:?}");
    }
}
