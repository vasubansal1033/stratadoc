//! The `check` command (stream E): selects layers (all, `--staged`,
//! `--changed` or named), runs every rule, renders findings as text, JSON,
//! GitHub annotations or agent instructions, and chooses the exit code.
//! It owns rules C001, L001 and the `layers.enforce` downgrade.
//!
//! The signatures in this file were fixed by stream S0 and are used by other
//! streams. Do not change them; add new items instead.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Result, bail};

use crate::config::Config;
use crate::doc::{self, ContextFile};
use crate::finding::Finding;
use crate::surface::Surface;
use crate::{deps, gate, layer, resolve, surface, sync};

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

type TransitionFn = fn(&Path, &Config, &str, &[String]) -> Result<Vec<Finding>>;

/// Rules that other streams implement, as function pointers so tests can
/// substitute their own while those modules are still being built.
pub struct External {
    pub tree_check: fn(&Path, &Config, &str, &ContextFile, &Surface) -> Result<Vec<Finding>>,
    pub transition_check: TransitionFn,
    pub sync_check: fn(&Path, &Config) -> Result<Vec<Finding>>,
}

impl Default for External {
    fn default() -> Self {
        External {
            tree_check: gate::tree_check,
            transition_check: gate::transition_check,
            sync_check: sync::check,
        }
    }
}

/// Runs every rule and returns the sorted findings, after applying
/// `layers.enforce`.
pub fn collect(root: &Path, cfg: &Config, opts: &CheckOptions) -> Result<Vec<Finding>> {
    collect_with(root, cfg, opts, &External::default())
}

/// Like `collect`, with the other streams' rules supplied by the caller.
pub fn collect_with(
    root: &Path,
    cfg: &Config,
    opts: &CheckOptions,
    ext: &External,
) -> Result<Vec<Finding>> {
    let mut findings = rules::config_findings(cfg);
    let layers = layer::discover(root, cfg)?;

    // Selection. `None` means every layer.
    let selected: Option<BTreeSet<String>> = if !opts.layers.is_empty() {
        let mut set = BTreeSet::new();
        for p in &opts.layers {
            let name = select::name_of(root, p)?;
            if !layers.contains(&name) {
                bail!("{name} is not a layer (it has no {})", cfg.context_file);
            }
            set.insert(name);
        }
        Some(set)
    } else if opts.staged {
        Some(select::layers_of(&layers, &select::staged_files(root)?))
    } else if opts.changed {
        Some(select::layers_of(&layers, &select::changed_files(root)?))
    } else {
        None
    };
    let is_selected = |l: &str| selected.as_ref().is_none_or(|s| s.contains(l));
    let chosen: Vec<String> = layers.iter().filter(|l| is_selected(l)).cloned().collect();

    // Load every layer's context file: Q001 and D rules need all of them.
    let mut docs: BTreeMap<String, ContextFile> = BTreeMap::new();
    for l in &layers {
        docs.insert(l.clone(), doc::load(&root.join(l).join(&cfg.context_file))?);
    }

    for l in &chosen {
        let dir = root.join(l);
        let ctx = &docs[l];
        let file = if l == "." {
            cfg.context_file.clone()
        } else {
            format!("{l}/{}", cfg.context_file)
        };
        findings.extend(doc::check(l, &file, ctx, cfg));
        let surf = surface::extract_layer(root, &dir, cfg)?;
        findings.extend(resolve::check_references(root, &dir, cfg, ctx, &surf)?);
        findings.extend((ext.tree_check)(root, cfg, l, ctx, &surf)?);
    }

    // Cross-layer rules run over everything; only selected layers report.
    let all_docs: Vec<(String, String, &ContextFile)> = docs
        .iter()
        .map(|(l, d)| {
            let file = if l == "." {
                cfg.context_file.clone()
            } else {
                format!("{l}/{}", cfg.context_file)
            };
            (l.clone(), file, d)
        })
        .collect();
    let mut cross = doc::duplicate_paragraphs(&all_docs, cfg);
    cross.extend(deps::check(root, cfg, &layers, &docs)?);
    cross.extend((ext.sync_check)(root, cfg)?);
    findings.extend(cross.into_iter().filter(|f| is_selected(&f.layer)));

    // L001 concerns directories that are not layers, so it is reported when
    // the whole repository is checked or the directory was not excluded by
    // narrowing (a narrowed selection only names existing layers).
    if selected.is_none() {
        findings.extend(rules::missing_layers(root, cfg, &layers)?);
    }

    // Transition check: explicit base, or HEAD for --staged.
    let base = opts
        .base
        .clone()
        .or_else(|| opts.staged.then(|| "HEAD".to_string()));
    if let Some(base) = base {
        findings.extend((ext.transition_check)(root, cfg, &base, &chosen)?);
    }

    rules::apply_enforce(cfg, &mut findings);
    findings.sort();
    findings.dedup();
    Ok(findings)
}

pub fn run(root: &Path, cfg: &Config, opts: &CheckOptions) -> Result<ExitCode> {
    let findings = collect(root, cfg, opts)?;
    print!("{}", render::render(opts.format, cfg, &findings)?);
    let (errors, _) = render::counts(&findings);
    Ok(if errors > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Severity;

    fn none_tree(
        _: &Path,
        _: &Config,
        _: &str,
        _: &ContextFile,
        _: &Surface,
    ) -> Result<Vec<Finding>> {
        Ok(vec![])
    }
    fn none_transition(_: &Path, _: &Config, _: &str, _: &[String]) -> Result<Vec<Finding>> {
        Ok(vec![])
    }
    fn sync_noise(_: &Path, _: &Config) -> Result<Vec<Finding>> {
        Ok(vec![
            Finding::error("a", "F005", "stale"),
            Finding::error("b", "F005", "stale"),
        ])
    }
    fn stubs() -> External {
        External {
            tree_check: none_tree,
            transition_check: none_transition,
            sync_check: sync_noise,
        }
    }

    /// Two layers, `a` and `b`, with a context file that has no frontmatter
    /// (so doc rule F001 fires for each), plus an empty `c` dir.
    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for l in ["a", "b", "c"] {
            std::fs::create_dir_all(dir.path().join(l)).unwrap();
        }
        for l in ["a", "b"] {
            std::fs::write(dir.path().join(l).join("AGENTS.md"), "no frontmatter\n").unwrap();
        }
        dir
    }

    fn opts(layers: Vec<PathBuf>) -> CheckOptions {
        CheckOptions {
            staged: false,
            changed: false,
            base: None,
            format: Format::Text,
            layers,
        }
    }

    #[test]
    fn all_layers_report_findings_sorted() {
        let dir = repo();
        let fs = collect_with(dir.path(), &Config::default(), &opts(vec![]), &stubs()).unwrap();
        assert!(fs.iter().any(|f| f.layer == "a" && f.rule == "F001"));
        assert!(fs.iter().any(|f| f.layer == "b" && f.rule == "F001"));
        assert!(fs.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn named_layer_narrows_reporting() {
        let dir = repo();
        let o = opts(vec![dir.path().join("a")]);
        let fs = collect_with(dir.path(), &Config::default(), &o, &stubs()).unwrap();
        assert!(!fs.is_empty());
        assert!(fs.iter().all(|f| f.layer == "a"), "{fs:?}");
    }

    #[test]
    fn naming_a_non_layer_is_an_error() {
        let dir = repo();
        let o = opts(vec![dir.path().join("c")]);
        let err = collect_with(dir.path(), &Config::default(), &o, &stubs()).unwrap_err();
        assert!(err.to_string().contains("not a layer"));
    }

    #[test]
    fn enforce_turns_errors_into_warnings() {
        let dir = repo();
        let mut cfg = Config::default();
        cfg.layers.enforce = Some(vec!["a".into()]);
        let fs = collect_with(dir.path(), &cfg, &opts(vec![]), &stubs()).unwrap();
        assert!(
            fs.iter()
                .filter(|f| f.layer == "a")
                .all(|f| f.severity == Severity::Error)
        );
        assert!(
            fs.iter()
                .filter(|f| f.layer == "b")
                .all(|f| f.severity == Severity::Warning)
        );
    }

    #[test]
    fn l001_reported_for_full_run_only() {
        let dir = repo();
        let mut cfg = Config::default();
        cfg.layers.require = vec!["c".into()];
        let fs = collect_with(dir.path(), &cfg, &opts(vec![]), &stubs()).unwrap();
        assert!(fs.iter().any(|f| f.rule == "L001" && f.layer == "c"));
        let o = opts(vec![dir.path().join("a")]);
        let fs = collect_with(dir.path(), &cfg, &o, &stubs()).unwrap();
        assert!(!fs.iter().any(|f| f.rule == "L001"));
    }
}
