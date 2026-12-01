//! The tree check: L002 and G001 to G003.

use std::path::Path;

use anyhow::Result;

use super::state::{class_name, compare, context_path};
use crate::config::{ChangeClass, Config};
use crate::doc::ContextFile;
use crate::finding::Finding;
use crate::surface::Surface;

pub(super) fn run(
    root: &Path,
    cfg: &Config,
    layer: &str,
    doc: &ContextFile,
    surface: &Surface,
) -> Result<Vec<Finding>> {
    let st = compare(root, cfg, layer, doc, surface)?;
    let ctx = context_path(layer, cfg);
    let Some(old) = &st.lock else {
        return Ok(vec![
            Finding::error(layer, "L002", "layer has no lock file")
                .with_details(vec![format!("Run: stratadoc lock {layer}")]),
        ]);
    };

    let mut findings = Vec::new();
    if st.extractors_changed {
        findings.push(
            Finding::error(
                layer,
                "G001",
                format!(
                    "extractor changed since the last lock (lock: {}, tree: {})",
                    old.extractors.join(", "),
                    surface.extractors.join(", ")
                ),
            )
            .with_details(vec![
                "Upgrade in its own change: stratadoc lock --all --extractor-upgrade".into(),
            ]),
        );
    } else if st.surface_changed {
        let class = st.class.unwrap_or(ChangeClass::Doc);
        let mut details: Vec<String> = st
            .diff
            .removed
            .iter()
            .map(|l| format!("- {l}"))
            .chain(st.diff.added.iter().map(|l| format!("+ {l}")))
            .collect();
        details.push(format!("Update {ctx}, then run: stratadoc lock {layer}"));
        if cfg.rules.ack_allowed.contains(&class) {
            details.push(format!(
                "Or accept it without a description change: stratadoc lock {layer} --ack \"reason\""
            ));
        } else {
            details.push(format!(
                "{} changes cannot be acknowledged without a context file edit.",
                capitalize(class_name(class))
            ));
        }
        findings.push(
            Finding::error(
                layer,
                "G001",
                format!(
                    "surface changed since the last lock ({})",
                    class_name(class)
                ),
            )
            .with_details(details),
        );
    }
    if st.doc_changed {
        findings.push(
            Finding::error(layer, "G002", "context file changed since the last lock")
                .at(&ctx, None)
                .with_details(vec![format!("Run: stratadoc lock {layer}")]),
        );
    }
    for name in &st.drifted {
        findings.push(
            Finding::error(
                layer,
                "G003",
                format!("test `{name}` referenced by an invariant changed since the last lock"),
            )
            .at(&ctx, None)
            .with_details(vec![format!(
                "Review the invariant, edit {ctx} if needed, then run: stratadoc lock {layer}"
            )]),
        );
    }
    Ok(findings)
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::testutil::{Repo, doc_text};
    use crate::lock::{self, Lock, SCHEMA};

    fn locked(repo: &Repo) {
        let (doc, surface) = repo.load();
        let hashes =
            crate::resolve::invariant_test_hashes(repo.root(), repo.root(), &repo.cfg, &doc)
                .unwrap();
        lock::write(
            repo.root(),
            &Lock {
                schema: SCHEMA,
                version: "0.1.0".into(),
                extractors: surface.extractors.clone(),
                surface_hash: surface.hash.clone(),
                doc_hash: doc.doc_hash(),
                surface: surface.entries.clone(),
                invariant_tests: hashes,
                ack: None,
            },
        )
        .unwrap();
    }

    fn rules(repo: &Repo) -> Vec<&'static str> {
        let (doc, surface) = repo.load();
        run(repo.root(), &repo.cfg, ".", &doc, &surface)
            .unwrap()
            .into_iter()
            .map(|f| f.rule)
            .collect()
    }

    #[test]
    fn missing_lock_is_l002() {
        assert_eq!(rules(&Repo::new()), ["L002"]);
    }

    #[test]
    fn matching_lock_has_no_findings() {
        let repo = Repo::new();
        locked(&repo);
        assert!(rules(&repo).is_empty());
    }

    #[test]
    fn changed_surface_is_g001_with_diff_lines() {
        let repo = Repo::new();
        locked(&repo);
        repo.write("greet.py", "def greet(name, punct):\n    return name\n");
        let (doc, surface) = repo.load();
        let f = run(repo.root(), &repo.cfg, ".", &doc, &surface).unwrap();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].rule, "G001");
        assert!(f[0].message.contains("breaking"));
        assert!(f[0].details.iter().any(|d| d.starts_with("- ")));
        assert!(f[0].details.iter().any(|d| d.starts_with("+ ")));
        assert!(
            f[0].details
                .iter()
                .any(|d| d.contains("cannot be acknowledged"))
        );
    }

    #[test]
    fn changed_doc_is_g002() {
        let repo = Repo::new();
        locked(&repo);
        repo.write(
            "AGENTS.md",
            &doc_text("").replace("Greets", "Always greets"),
        );
        assert_eq!(rules(&repo), ["G002"]);
    }

    #[test]
    fn changed_invariant_test_body_is_g003() {
        let repo = Repo::new();
        locked(&repo);
        repo.write("test_greet.py", "def test_greet():\n    assert 2 == 2\n");
        assert_eq!(rules(&repo), ["G003"]);
    }

    #[test]
    fn invariant_drift_can_be_switched_off() {
        let mut repo = Repo::new();
        locked(&repo);
        repo.cfg.rules.invariant_test_drift = false;
        repo.write("test_greet.py", "def test_greet():\n    assert 2 == 2\n");
        assert!(rules(&repo).is_empty());
    }

    #[test]
    fn older_extractor_is_reported_apart_from_a_surface_change() {
        let repo = Repo::new();
        locked(&repo);
        let mut l = lock::read(repo.root()).unwrap().unwrap();
        l.extractors = vec!["python@0".into()];
        lock::write(repo.root(), &l).unwrap();
        let (doc, surface) = repo.load();
        let f = run(repo.root(), &repo.cfg, ".", &doc, &surface).unwrap();
        assert_eq!(f.len(), 1);
        assert!(f[0].message.contains("extractor"));
    }
}
