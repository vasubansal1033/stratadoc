//! The transition check: G004 and G005, comparing locks at a base revision
//! with the locks in the tree. This is the only place in the gate that runs git.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use super::state::{class_name, layer_dir};
use crate::config::Config;
use crate::finding::Finding;
use crate::lock::{self, Lock};

pub(super) fn run(
    root: &Path,
    cfg: &Config,
    base: &str,
    layers: &[String],
) -> Result<Vec<Finding>> {
    verify_rev(root, base)?;
    let mut findings = Vec::new();
    for layer in layers {
        let Some(new) = lock::read(&layer_dir(root, layer))? else {
            continue; // L002 reports a missing lock
        };
        let Some(old) = lock_at(root, base, layer)? else {
            continue; // a new layer has nothing to compare with
        };
        findings.extend(compare(cfg, layer, &old, &new));
    }
    Ok(findings)
}

fn compare(cfg: &Config, layer: &str, old: &Lock, new: &Lock) -> Vec<Finding> {
    let mut findings = Vec::new();
    let doc_changed = old.doc_hash != new.doc_hash;
    let class = lock::classify(&old.surface, &new.surface, doc_changed);
    let extractors_changed = old.extractors != new.extractors;

    if !extractors_changed && old.surface_hash != new.surface_hash {
        let acked = new
            .ack
            .as_ref()
            .is_some_and(|a| a.surface_hash == new.surface_hash)
            && class.is_some_and(|c| cfg.rules.ack_allowed.contains(&c));
        if !doc_changed && !acked {
            let d = lock::diff(&old.surface, &new.surface);
            let mut details: Vec<String> = d
                .removed
                .iter()
                .map(|l| format!("- {l}"))
                .chain(d.added.iter().map(|l| format!("+ {l}")))
                .collect();
            details.push(
                "Edit the context file and re-run `stratadoc lock`, or acknowledge an \
                 allowed class with `stratadoc lock --ack`."
                    .into(),
            );
            findings.push(
                Finding::error(
                    layer,
                    "G004",
                    format!(
                        "surface changed ({}) without a context file change or an allowed ack",
                        class.map_or("unknown", class_name)
                    ),
                )
                .with_details(details),
            );
        }
    }

    let expected = match (extractors_changed, class) {
        (false, Some(c)) => lock::bump(&old.version, c).unwrap_or_else(|_| old.version.clone()),
        _ => old.version.clone(),
    };
    if new.version != expected {
        findings.push(
            Finding::error(
                layer,
                "G005",
                format!(
                    "lock version is {} but the change from {} needs {expected}",
                    new.version, old.version
                ),
            )
            .with_details(vec![format!("Run: stratadoc lock {layer}")]),
        );
    }
    findings
}

fn git(root: &Path, args: &[&str]) -> Result<std::process::Output> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .context("running git")
}

fn verify_rev(root: &Path, base: &str) -> Result<()> {
    let spec = format!("{base}^{{commit}}");
    let out = git(root, &["rev-parse", "--verify", "--quiet", &spec])?;
    if !out.status.success() {
        bail!("base revision `{base}` is not a commit in this repository");
    }
    Ok(())
}

/// The layer's lock as committed at `base`; `None` when it did not exist.
fn lock_at(root: &Path, base: &str, layer: &str) -> Result<Option<Lock>> {
    let path = if layer == "." {
        lock::LOCK_FILE.to_string()
    } else {
        format!("{layer}/{}", lock::LOCK_FILE)
    };
    let out = git(root, &["show", &format!("{base}:./{path}")])?;
    if !out.status.success() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(Some(
        lock::parse(&text).with_context(|| format!("reading {path} at {base}"))?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lock::{Ack, SCHEMA};
    use std::collections::BTreeMap;

    fn lock(version: &str, surface: &[&str], doc: &str) -> Lock {
        let surface: Vec<String> = surface.iter().map(|s| s.to_string()).collect();
        Lock {
            schema: SCHEMA,
            version: version.into(),
            extractors: vec!["python@1".into()],
            surface_hash: format!("sha256:{}", surface.join("|")),
            doc_hash: format!("sha256:{doc}"),
            surface,
            invariant_tests: BTreeMap::new(),
            ack: None,
        }
    }

    fn cfg() -> Config {
        Config::parse("version = 1\n").unwrap()
    }

    fn rules(old: &Lock, new: &Lock) -> Vec<&'static str> {
        compare(&cfg(), "x", old, new)
            .into_iter()
            .map(|f| f.rule)
            .collect()
    }

    #[test]
    fn unchanged_lock_passes() {
        let l = lock("1.0.0", &["a"], "d");
        assert!(rules(&l, &l).is_empty());
    }

    #[test]
    fn surface_change_with_doc_change_and_right_bump_passes() {
        let old = lock("1.0.0", &["a"], "d1");
        let new = lock("1.1.0", &["a", "b"], "d2");
        assert!(rules(&old, &new).is_empty());
    }

    #[test]
    fn hand_edited_lock_without_doc_change_is_g004() {
        let old = lock("1.0.0", &["a"], "d");
        let new = lock("1.1.0", &["a", "b"], "d");
        assert_eq!(rules(&old, &new), ["G004"]);
    }

    #[test]
    fn allowed_ack_matching_new_surface_passes() {
        let old = lock("1.0.0", &["a"], "d");
        let mut new = lock("1.1.0", &["a", "b"], "d");
        new.ack = Some(Ack {
            surface_hash: new.surface_hash.clone(),
            reason: "why".into(),
        });
        assert!(rules(&old, &new).is_empty());
    }

    #[test]
    fn ack_for_a_stale_surface_does_not_count() {
        let old = lock("1.0.0", &["a"], "d");
        let mut new = lock("1.1.0", &["a", "b"], "d");
        new.ack = Some(Ack {
            surface_hash: "sha256:other".into(),
            reason: "why".into(),
        });
        assert_eq!(rules(&old, &new), ["G004"]);
    }

    #[test]
    fn breaking_change_cannot_be_acked_by_default() {
        let old = lock("1.0.0", &["a"], "d");
        let mut new = lock("2.0.0", &["b"], "d");
        new.ack = Some(Ack {
            surface_hash: new.surface_hash.clone(),
            reason: "why".into(),
        });
        assert_eq!(rules(&old, &new), ["G004"]);
    }

    #[test]
    fn wrong_version_bump_is_g005() {
        let old = lock("1.0.0", &["a"], "d1");
        let new = lock("2.0.0", &["a", "b"], "d2");
        assert_eq!(rules(&old, &new), ["G005"]);
    }

    #[test]
    fn doc_only_change_needs_patch_bump() {
        let old = lock("1.0.0", &["a"], "d1");
        assert!(rules(&old, &lock("1.0.1", &["a"], "d2")).is_empty());
        assert_eq!(rules(&old, &lock("1.0.0", &["a"], "d2")), ["G005"]);
    }

    #[test]
    fn extractor_upgrade_keeps_version_and_skips_g004() {
        let old = lock("1.0.0", &["a"], "d");
        let mut new = lock("1.0.0", &["a2"], "d");
        new.extractors = vec!["python@2".into()];
        assert!(rules(&old, &new).is_empty());
        new.version = "1.1.0".into();
        assert_eq!(rules(&old, &new), ["G005"]);
    }

    fn git_in(dir: &Path, args: &[&str]) {
        let st = Command::new("git")
            .current_dir(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .status()
            .unwrap();
        assert!(st.success(), "{args:?}");
    }

    #[test]
    fn run_reads_base_lock_through_git() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        git_in(r, &["init", "-q"]);
        lock::write(r, &lock("1.0.0", &["a"], "d")).unwrap();
        git_in(r, &["add", "."]);
        git_in(r, &["commit", "-q", "-m", "base"]);
        lock::write(r, &lock("1.1.0", &["a", "b"], "d")).unwrap();
        let f = run(r, &cfg(), "HEAD", &[".".to_string()]).unwrap();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].rule, "G004");
        assert!(run(r, &cfg(), "no-such-rev", &[".".to_string()]).is_err());
    }

    #[test]
    fn layer_without_base_lock_is_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        git_in(r, &["init", "-q"]);
        git_in(r, &["commit", "-q", "--allow-empty", "-m", "base"]);
        lock::write(r, &lock("0.1.0", &["a"], "d")).unwrap();
        assert!(
            run(r, &cfg(), "HEAD", &[".".to_string()])
                .unwrap()
                .is_empty()
        );
    }
}
