//! Rules owned by `check` itself: C001 and L001, plus the `layers.enforce`
//! downgrade.

use std::path::Path;

use anyhow::Result;
use globset::{Glob, GlobBuilder, GlobSet, GlobSetBuilder};
use ignore::WalkBuilder;

use crate::config::{CONFIG_FILE, Config};
use crate::finding::{Finding, Severity};
use crate::layer;

/// Builds a glob set where `*` does not cross `/`, so `internal/*` means one
/// directory level and `**` means everything.
fn build_set(globs: &[String]) -> Result<GlobSet, globset::Error> {
    let mut b = GlobSetBuilder::new();
    for g in globs {
        b.add(GlobBuilder::new(g).literal_separator(true).build()?);
    }
    b.build()
}

/// C001: the configuration is invalid. `Config::parse` has already vetted the
/// file when `cfg` came from disk, so this re-checks what parsing cannot: that
/// every glob compiles.
pub fn config_findings(cfg: &Config) -> Vec<Finding> {
    let mut out = Vec::new();
    let lists: [(&str, &[String]); 3] = [
        ("layers.exclude", &cfg.layers.exclude),
        ("layers.require", &cfg.layers.require),
        (
            "layers.enforce",
            cfg.layers.enforce.as_deref().unwrap_or(&[]),
        ),
    ];
    for (key, globs) in lists {
        for g in globs {
            if let Err(e) = Glob::new(g) {
                out.push(
                    Finding::error(".", "C001", format!("invalid glob {g:?} in {key}: {e}"))
                        .at(CONFIG_FILE, None),
                );
            }
        }
    }
    out
}

/// L001: directories matching `layers.require` that have no context file.
pub fn missing_layers(root: &Path, cfg: &Config, layers: &[String]) -> Result<Vec<Finding>> {
    if cfg.layers.require.is_empty() {
        return Ok(Vec::new());
    }
    let Ok(require) = build_set(&cfg.layers.require) else {
        return Ok(Vec::new()); // reported as C001
    };
    let mut overrides = ignore::overrides::OverrideBuilder::new(root);
    for g in &cfg.layers.exclude {
        if overrides.add(&format!("!{g}")).is_err() {
            return Ok(Vec::new()); // reported as C001
        }
    }
    let walker = WalkBuilder::new(root)
        .overrides(overrides.build()?)
        .hidden(true)
        .require_git(false)
        .build();
    let mut out = Vec::new();
    for entry in walker {
        let entry = entry?;
        if !entry.file_type().is_some_and(|t| t.is_dir()) || entry.path() == root {
            continue;
        }
        let rel = layer::rel_path(root, entry.path());
        if require.is_match(&rel) && !layers.contains(&rel) {
            out.push(
                Finding::error(
                    rel.clone(),
                    "L001",
                    format!(
                        "{rel} matches layers.require but has no {}",
                        cfg.context_file
                    ),
                )
                .with_details(vec![format!(
                    "create {rel}/{} (stratadoc init writes stubs)",
                    cfg.context_file
                )]),
            );
        }
    }
    Ok(out)
}

/// Turns errors into warnings for layers outside `layers.enforce`. C001 is
/// never downgraded: a broken configuration must always fail.
pub fn apply_enforce(cfg: &Config, findings: &mut [Finding]) {
    let Some(globs) = &cfg.layers.enforce else {
        return;
    };
    let set = build_set(globs).unwrap_or_else(|_| GlobSet::empty());
    for f in findings.iter_mut() {
        if f.rule != "C001" && f.severity == Severity::Error && !set.is_match(&f.layer) {
            f.severity = Severity::Warning;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(layer: &str, rule: &'static str) -> Finding {
        Finding::error(layer, rule, "m")
    }

    #[test]
    fn enforce_downgrades_outside_globs() {
        let mut cfg = Config::default();
        cfg.layers.enforce = Some(vec!["internal/**".into()]);
        let mut fs = vec![
            f("internal/a", "G001"),
            f("pkg/b", "G001"),
            f("pkg/b", "C001"),
        ];
        apply_enforce(&cfg, &mut fs);
        assert_eq!(fs[0].severity, Severity::Error);
        assert_eq!(fs[1].severity, Severity::Warning);
        assert_eq!(fs[2].severity, Severity::Error);
    }

    #[test]
    fn absent_enforce_keeps_everything() {
        let mut fs = vec![f("x", "G001")];
        apply_enforce(&Config::default(), &mut fs);
        assert_eq!(fs[0].severity, Severity::Error);
    }

    #[test]
    fn empty_enforce_downgrades_everything() {
        let mut cfg = Config::default();
        cfg.layers.enforce = Some(vec![]);
        let mut fs = vec![f("x", "G001"), f(".", "G001")];
        apply_enforce(&cfg, &mut fs);
        assert!(fs.iter().all(|f| f.severity == Severity::Warning));
    }

    #[test]
    fn bad_glob_is_c001() {
        let mut cfg = Config::default();
        cfg.layers.require = vec!["[".into()];
        let fs = config_findings(&cfg);
        assert_eq!(fs.len(), 1);
        assert_eq!(fs[0].rule, "C001");
    }

    #[test]
    fn l001_flags_required_dirs_without_context_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for d in ["internal/a", "internal/b", "internal/a/deep"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("internal/a/f.txt"), "x").unwrap();
        std::fs::write(root.join("internal/b/f.txt"), "x").unwrap();
        let mut cfg = Config::default();
        cfg.layers.require = vec!["internal/*".into()];
        let layers = vec!["internal/a".to_string()];
        let fs = missing_layers(root, &cfg, &layers).unwrap();
        assert_eq!(fs.len(), 1);
        assert_eq!(fs[0].layer, "internal/b");
        assert_eq!(fs[0].rule, "L001");
    }
}
