//! The `lock` command. See docs/design.md, section "The lock step".

use std::path::Path;
use std::process::ExitCode;

use anyhow::Result;

use super::state::{State, class_name, compare, context_path, layer_dir};
use super::{LockOptions, layers};
use crate::config::{ChangeClass, Config};
use crate::doc::{self, ContextFile};
use crate::finding::{Finding, Severity};
use crate::lock::{self, Ack, INITIAL_VERSION, Lock, SCHEMA};
use crate::resolve;
use crate::surface::{self, Surface};

struct Plan {
    layer: String,
    lock: Lock,
    summary: String,
}

pub(super) fn run(root: &Path, cfg: &Config, opts: &LockOptions) -> Result<ExitCode> {
    let targets = layers::select(root, cfg, &opts.layers, opts.all)?;
    if opts.extractor_upgrade && opts.ack.is_some() {
        return refuse(&["--ack cannot be combined with --extractor-upgrade".into()]);
    }

    let mut plans = Vec::new();
    let mut problems = Vec::new();
    for layer in &targets {
        match plan(root, cfg, layer, opts) {
            Ok(Ok(Some(p))) => plans.push(p),
            Ok(Ok(None)) => {}
            Ok(Err(msgs)) => problems.extend(msgs),
            Err(e) => return Err(e),
        }
    }
    if !problems.is_empty() {
        return refuse(&problems);
    }
    for p in &plans {
        lock::write(&layer_dir(root, &p.layer), &p.lock)?;
        println!("{}", p.summary);
    }
    if plans.is_empty() {
        println!("locks are up to date");
    }
    Ok(ExitCode::SUCCESS)
}

fn refuse(problems: &[String]) -> Result<ExitCode> {
    eprintln!("lock refused; nothing was written:");
    for p in problems {
        eprintln!("{p}");
    }
    Ok(ExitCode::from(1))
}

/// `Ok(Err(..))` is a refusal with its reasons; `Ok(Ok(None))` means the layer
/// needs nothing.
fn plan(
    root: &Path,
    cfg: &Config,
    layer: &str,
    opts: &LockOptions,
) -> Result<std::result::Result<Option<Plan>, Vec<String>>> {
    let dir = layer_dir(root, layer);
    let ctx = context_path(layer, cfg);
    let doc = doc::load(&dir.join(&cfg.context_file))?;
    let surface = surface::extract_layer(root, &dir, cfg)?;

    let blockers = blocking_findings(root, cfg, layer, &ctx, &doc, &surface)?;
    if !blockers.is_empty() {
        return Ok(Err(blockers
            .iter()
            .map(|f| format!("  {f}"))
            .chain(std::iter::once(format!(
                "  fix these in {ctx}, then lock {layer} again"
            )))
            .collect()));
    }

    let st = compare(root, cfg, layer, &doc, &surface)?;
    let new = |version: String, ack: Option<Ack>| Lock {
        schema: SCHEMA,
        version,
        extractors: surface.extractors.clone(),
        surface_hash: surface.hash.clone(),
        doc_hash: doc.doc_hash(),
        surface: surface.entries.clone(),
        invariant_tests: st.hashes.clone(),
        ack,
    };
    let Some(old) = &st.lock else {
        if opts.extractor_upgrade {
            return Ok(Ok(None));
        }
        let lock = new(INITIAL_VERSION.to_string(), None);
        let summary = format!("{layer}: first lock, version {INITIAL_VERSION}");
        return Ok(Ok(Some(Plan {
            layer: layer.into(),
            lock,
            summary,
        })));
    };

    if opts.extractor_upgrade {
        return Ok(upgrade(
            layer,
            &st,
            old,
            new(old.version.clone(), old.ack.clone()),
        ));
    }
    if st.extractors_changed {
        return Ok(Err(vec![format!(
            "  {layer}: locked with {} but the tree uses {}; upgrade in its own change with \
             `stratadoc lock --all --extractor-upgrade`",
            old.extractors.join(", "),
            surface.extractors.join(", ")
        )]));
    }
    let drifted = cfg.rules.invariant_test_drift && st.hashes != old.invariant_tests;
    if !st.surface_changed && !st.doc_changed && !drifted {
        return Ok(Ok(None));
    }

    // Changes that did not touch the description need an acknowledgement.
    let needs_ack = !st.doc_changed;
    let ack = if needs_ack {
        match acknowledge(cfg, layer, &ctx, &st, opts.ack.as_deref(), &surface) {
            Ok(a) => Some(a),
            Err(msg) => return Ok(Err(vec![msg])),
        }
    } else {
        None
    };
    let version = st
        .class
        .map_or_else(|| old.version.clone(), |c| bump(&old.version, c));
    let summary = format!(
        "{layer}: {} -> {version} ({})",
        old.version,
        st.class.map_or("tests only", class_name)
    );
    Ok(Ok(Some(Plan {
        layer: layer.into(),
        lock: new(version, ack),
        summary,
    })))
}

fn bump(version: &str, class: ChangeClass) -> String {
    lock::bump(version, class).unwrap_or_else(|_| version.to_string())
}

fn upgrade(
    layer: &str,
    st: &State,
    old: &Lock,
    next: Lock,
) -> std::result::Result<Option<Plan>, Vec<String>> {
    if !st.extractors_changed {
        if st.surface_changed || st.doc_changed || st.hashes != old.invariant_tests {
            return Err(vec![format!(
                "  {layer}: changed for a reason other than the extractor; lock it normally first"
            )]);
        }
        return Ok(None);
    }
    if st.doc_changed || st.hashes != old.invariant_tests {
        return Err(vec![format!(
            "  {layer}: the context file or an invariant test changed as well; \
             lock it normally first so the upgrade cannot hide it"
        )]);
    }
    Ok(Some(Plan {
        layer: layer.into(),
        summary: format!(
            "{layer}: extractors {} -> {}",
            old.extractors.join(", "),
            next.extractors.join(", ")
        ),
        lock: next,
    }))
}

fn acknowledge(
    cfg: &Config,
    layer: &str,
    ctx: &str,
    st: &State,
    reason: Option<&str>,
    surface: &Surface,
) -> std::result::Result<Ack, String> {
    let what = if st.surface_changed {
        "surface changed"
    } else {
        "an invariant test changed"
    };
    let Some(reason) = reason.map(str::trim).filter(|r| !r.is_empty()) else {
        return Err(format!(
            "  {layer}: {what} but {ctx} did not; edit it, or pass --ack \"reason\" where allowed"
        ));
    };
    if st.surface_changed {
        let class = st.class.unwrap_or(ChangeClass::Doc);
        if !cfg.rules.ack_allowed.contains(&class) {
            return Err(format!(
                "  {layer}: a {} change cannot be acknowledged (rules.ack_allowed); edit {ctx}",
                class_name(class)
            ));
        }
    }
    Ok(Ack {
        surface_hash: surface.hash.clone(),
        reason: reason.to_string(),
    })
}

/// R001 and F001 to F004 errors, which must be fixed before locking.
fn blocking_findings(
    root: &Path,
    cfg: &Config,
    layer: &str,
    ctx: &str,
    doc: &ContextFile,
    surface: &Surface,
) -> Result<Vec<Finding>> {
    let mut found: Vec<Finding> = doc::check(layer, ctx, doc, cfg)
        .into_iter()
        .filter(|f| matches!(f.rule, "F001" | "F002" | "F003" | "F004"))
        .collect();
    found.extend(resolve::check_references(
        root,
        &layer_dir(root, layer),
        cfg,
        doc,
        surface,
    )?);
    found.retain(|f| f.severity == Severity::Error);
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::testutil::{Repo, doc_text};

    fn opts(repo: &Repo) -> LockOptions {
        LockOptions {
            layers: vec![repo.root().to_path_buf()],
            all: false,
            ack: None,
            extractor_upgrade: false,
        }
    }

    fn code(r: Result<ExitCode>) -> ExitCode {
        r.unwrap()
    }

    fn lock_of(repo: &Repo) -> Lock {
        lock::read(repo.root()).unwrap().unwrap()
    }

    fn first_lock(repo: &Repo) {
        assert_eq!(
            code(run(repo.root(), &repo.cfg, &opts(repo))),
            ExitCode::SUCCESS
        );
    }

    const ADD_FN: &str =
        "def greet(name):\n    return 'hi ' + name\n\ndef bye(name):\n    return name\n";

    #[test]
    fn first_lock_records_initial_version() {
        let repo = Repo::new();
        first_lock(&repo);
        let l = lock_of(&repo);
        assert_eq!(l.version, INITIAL_VERSION);
        assert_eq!(l.ack, None);
        assert_eq!(l.invariant_tests.len(), 1);
    }

    #[test]
    fn unchanged_tree_writes_nothing() {
        let repo = Repo::new();
        first_lock(&repo);
        let before = lock_of(&repo);
        first_lock(&repo);
        assert_eq!(lock_of(&repo), before);
    }

    #[test]
    fn surface_change_without_doc_edit_is_refused() {
        let repo = Repo::new();
        first_lock(&repo);
        repo.write("greet.py", ADD_FN);
        assert_eq!(
            code(run(repo.root(), &repo.cfg, &opts(&repo))),
            ExitCode::from(1)
        );
        assert_eq!(lock_of(&repo).version, INITIAL_VERSION);
    }

    #[test]
    fn additive_change_with_ack_is_recorded() {
        let repo = Repo::new();
        first_lock(&repo);
        repo.write("greet.py", ADD_FN);
        let mut o = opts(&repo);
        o.ack = Some("new helper, no behaviour change".into());
        assert_eq!(code(run(repo.root(), &repo.cfg, &o)), ExitCode::SUCCESS);
        let l = lock_of(&repo);
        assert_eq!(l.version, "0.2.0");
        let ack = l.ack.unwrap();
        assert_eq!(ack.surface_hash, l.surface_hash);
    }

    #[test]
    fn breaking_change_cannot_be_acked() {
        let repo = Repo::new();
        first_lock(&repo);
        repo.write("greet.py", "def greet(name, punct):\n    return name\n");
        let mut o = opts(&repo);
        o.ack = Some("trust me".into());
        assert_eq!(code(run(repo.root(), &repo.cfg, &o)), ExitCode::from(1));
    }

    #[test]
    fn breaking_change_with_doc_edit_bumps_major_and_clears_ack() {
        let repo = Repo::new();
        first_lock(&repo);
        repo.write("greet.py", "def greet(name, punct):\n    return name\n");
        repo.write(
            "AGENTS.md",
            &doc_text("").replace("Greets", "Always greets"),
        );
        assert_eq!(
            code(run(repo.root(), &repo.cfg, &opts(&repo))),
            ExitCode::SUCCESS
        );
        let l = lock_of(&repo);
        assert_eq!(l.version, "1.0.0");
        assert_eq!(l.ack, None);
    }

    #[test]
    fn doc_only_edit_bumps_patch() {
        let repo = Repo::new();
        first_lock(&repo);
        repo.write(
            "AGENTS.md",
            &doc_text("").replace("Greets", "Always greets"),
        );
        first_lock(&repo);
        assert_eq!(lock_of(&repo).version, "0.1.1");
    }

    #[test]
    fn test_body_change_needs_doc_edit_or_ack_and_keeps_version() {
        let repo = Repo::new();
        first_lock(&repo);
        repo.write("test_greet.py", "def test_greet():\n    assert 2 == 2\n");
        assert_eq!(
            code(run(repo.root(), &repo.cfg, &opts(&repo))),
            ExitCode::from(1)
        );
        let mut o = opts(&repo);
        o.ack = Some("test reworded".into());
        assert_eq!(code(run(repo.root(), &repo.cfg, &o)), ExitCode::SUCCESS);
        assert_eq!(lock_of(&repo).version, INITIAL_VERSION);
    }

    #[test]
    fn unresolved_reference_blocks_locking() {
        let repo = Repo::new();
        repo.write("AGENTS.md", &doc_text("- Gone. [test: test_missing]\n"));
        assert_eq!(
            code(run(repo.root(), &repo.cfg, &opts(&repo))),
            ExitCode::from(1)
        );
        assert!(lock::read(repo.root()).unwrap().is_none());
    }

    #[test]
    fn extractor_upgrade_rewrites_extractors_only() {
        let repo = Repo::new();
        first_lock(&repo);
        let mut l = lock_of(&repo);
        l.extractors = vec!["python@0".into()];
        lock::write(repo.root(), &l).unwrap();
        // A plain lock refuses.
        assert_eq!(
            code(run(repo.root(), &repo.cfg, &opts(&repo))),
            ExitCode::from(1)
        );
        let mut o = opts(&repo);
        o.extractor_upgrade = true;
        assert_eq!(code(run(repo.root(), &repo.cfg, &o)), ExitCode::SUCCESS);
        let after = lock_of(&repo);
        assert_eq!(after.extractors, vec!["python@1".to_string()]);
        assert_eq!(after.version, INITIAL_VERSION);
    }

    #[test]
    fn extractor_upgrade_refuses_when_doc_also_changed() {
        let repo = Repo::new();
        first_lock(&repo);
        let mut l = lock_of(&repo);
        l.extractors = vec!["python@0".into()];
        lock::write(repo.root(), &l).unwrap();
        repo.write(
            "AGENTS.md",
            &doc_text("").replace("Greets", "Always greets"),
        );
        let mut o = opts(&repo);
        o.extractor_upgrade = true;
        assert_eq!(code(run(repo.root(), &repo.cfg, &o)), ExitCode::from(1));
        assert_eq!(lock_of(&repo).extractors, vec!["python@0".to_string()]);
    }

    #[test]
    fn all_flag_locks_every_layer() {
        let repo = Repo::new();
        let mut o = opts(&repo);
        o.layers.clear();
        o.all = true;
        assert_eq!(code(run(repo.root(), &repo.cfg, &o)), ExitCode::SUCCESS);
        assert!(lock::read(repo.root()).unwrap().is_some());
    }
}
