//! The lock file format, change classification and version bumps (stream C,
//! milestone M2). See docs/design.md, sections "The lock file" and "The lock
//! step". The `lock` command itself lives in `gate`.
//!
//! The types and signatures in this file were fixed by stream S0 and are used
//! by other streams. Do not change them; add new items instead.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::config::ChangeClass;

pub const LOCK_FILE: &str = ".stratadoc.lock";
pub const SCHEMA: u32 = 1;
/// Version recorded by the first lock of a layer.
pub const INITIAL_VERSION: &str = "0.1.0";

const HEADER: &str = "\
# Written by `stratadoc lock`. Do not edit by hand: `stratadoc check`
# rejects a lock that does not match the tree.
";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    pub schema: u32,
    pub version: String,
    pub extractors: Vec<String>,
    pub surface_hash: String,
    pub doc_hash: String,
    pub surface: Vec<String>,
    #[serde(default)]
    pub invariant_tests: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ack: Option<Ack>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ack {
    pub surface_hash: String,
    pub reason: String,
}

/// Surface lines added and removed between two locks, each sorted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SurfaceDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

pub fn parse(text: &str) -> Result<Lock> {
    let lock: Lock = toml::from_str(text).context("invalid lock file")?;
    if lock.schema != SCHEMA {
        bail!(
            "unsupported lock schema {} (expected {SCHEMA})",
            lock.schema
        );
    }
    Ok(lock)
}

/// Renders a lock byte for byte reproducibly, starting with the header
/// comment shown in the design document.
pub fn render(lock: &Lock) -> String {
    let mut out = String::from(HEADER);
    out.push_str(&format!("schema = {}\n", lock.schema));
    out.push_str(&format!(
        "version = {}\n",
        escape_toml_string(&lock.version)
    ));
    out.push_str("extractors = [\n");
    for item in &lock.extractors {
        out.push_str("  ");
        out.push_str(&escape_toml_string(item));
        out.push_str(",\n");
    }
    out.push_str("]\n");
    out.push_str(&format!(
        "surface_hash = {}\n",
        escape_toml_string(&lock.surface_hash)
    ));
    out.push_str(&format!(
        "doc_hash = {}\n",
        escape_toml_string(&lock.doc_hash)
    ));
    out.push_str("surface = [\n");
    for item in &lock.surface {
        out.push_str("  ");
        out.push_str(&escape_toml_string(item));
        out.push_str(",\n");
    }
    out.push_str("]\n");
    if !lock.invariant_tests.is_empty() {
        out.push('\n');
        out.push_str("[invariant_tests]\n");
        for (name, hash) in &lock.invariant_tests {
            out.push_str(&toml_key(name));
            out.push_str(" = ");
            out.push_str(&escape_toml_string(hash));
            out.push('\n');
        }
    }
    if let Some(ack) = &lock.ack {
        out.push('\n');
        out.push_str("[ack]\n");
        out.push_str(&format!(
            "surface_hash = {}\n",
            escape_toml_string(&ack.surface_hash)
        ));
        out.push_str(&format!("reason = {}\n", escape_toml_string(&ack.reason)));
    }
    out
}

/// Reads `<layer_dir>/.stratadoc.lock`; `Ok(None)` when it does not exist.
pub fn read(layer_dir: &Path) -> Result<Option<Lock>> {
    let path = layer_dir.join(LOCK_FILE);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(Some(
            parse(&text).with_context(|| format!("reading {}", path.display()))?,
        )),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err).with_context(|| format!("reading {}", path.display())),
    }
}

pub fn write(layer_dir: &Path, lock: &Lock) -> Result<()> {
    let path = layer_dir.join(LOCK_FILE);
    fs::write(&path, render(lock)).with_context(|| format!("writing {}", path.display()))
}

pub fn diff(old: &[String], new: &[String]) -> SurfaceDiff {
    let old_set: BTreeSet<&String> = old.iter().collect();
    let new_set: BTreeSet<&String> = new.iter().collect();
    SurfaceDiff {
        added: new_set.difference(&old_set).map(|s| (*s).clone()).collect(),
        removed: old_set.difference(&new_set).map(|s| (*s).clone()).collect(),
    }
}

/// Classifies a change. `None` when neither the surface nor the doc changed.
pub fn classify(old: &[String], new: &[String], doc_changed: bool) -> Option<ChangeClass> {
    let SurfaceDiff { added, removed } = diff(old, new);
    if !removed.is_empty() {
        Some(ChangeClass::Breaking)
    } else if !added.is_empty() {
        Some(ChangeClass::Additive)
    } else if doc_changed {
        Some(ChangeClass::Doc)
    } else {
        None
    }
}

/// Applies the semver bump for `class` to `version` (`breaking` bumps major,
/// `additive` minor, `doc` patch).
pub fn bump(version: &str, class: ChangeClass) -> Result<String> {
    let mut parts = version.split('.');
    let (Some(major_s), Some(minor_s), Some(patch_s), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        bail!("invalid semver version `{version}` (expected X.Y.Z)");
    };
    let major: u64 = major_s
        .parse()
        .with_context(|| format!("invalid major in version `{version}`"))?;
    let minor: u64 = minor_s
        .parse()
        .with_context(|| format!("invalid minor in version `{version}`"))?;
    let patch: u64 = patch_s
        .parse()
        .with_context(|| format!("invalid patch in version `{version}`"))?;
    Ok(match class {
        ChangeClass::Breaking => format!("{}.0.0", major + 1),
        ChangeClass::Additive => format!("{}.{}.0", major, minor + 1),
        ChangeClass::Doc => format!("{}.{}.{}", major, minor, patch + 1),
    })
}

/// A bare key when TOML allows one (as in the design's example), otherwise a
/// quoted key. Test references such as `/tests/cli.rs::name` need quoting.
fn toml_key(s: &str) -> String {
    let bare = !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if bare {
        s.to_string()
    } else {
        escape_toml_string(s)
    }
}

fn escape_toml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{000c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn sample_lock() -> Lock {
        let mut invariant_tests = BTreeMap::new();
        invariant_tests.insert("TestRefreshCapsAtMaxTTL".into(), "sha256:a019".into());
        invariant_tests.insert("TestRefreshRotates".into(), "sha256:7d3e".into());
        Lock {
            schema: SCHEMA,
            version: "3.1.0".into(),
            extractors: vec!["go@1".into()],
            surface_hash: "sha256:df1f976cd42fc".into(),
            doc_hash: "sha256:41ab0c".into(),
            surface: vec![
                "func Refresh(ctx context.Context, s *Session) (Session, error)".into(),
                "type Session struct".into(),
            ],
            invariant_tests,
            ack: Some(Ack {
                surface_hash: "sha256:df1f976cd42fc".into(),
                reason: "Parameter renamed from sess to s; behaviour unchanged.".into(),
            }),
        }
    }

    #[test]
    fn render_matches_design_key_order_and_trailing_newline() {
        let text = render(&sample_lock());
        assert!(text.starts_with(HEADER));
        assert!(text.ends_with('\n'));
        let schema_at = text.find("schema = ").unwrap();
        let version_at = text.find("version = ").unwrap();
        let extractors_at = text.find("extractors = ").unwrap();
        let surface_hash_at = text.find("surface_hash = ").unwrap();
        let doc_hash_at = text.find("\ndoc_hash = ").unwrap();
        let surface_at = text.find("\nsurface = ").unwrap();
        let invariants_at = text.find("[invariant_tests]").unwrap();
        let ack_at = text.find("[ack]").unwrap();
        assert!(schema_at < version_at);
        assert!(version_at < extractors_at);
        assert!(extractors_at < surface_hash_at);
        assert!(surface_hash_at < doc_hash_at);
        assert!(doc_hash_at < surface_at);
        assert!(surface_at < invariants_at);
        assert!(invariants_at < ack_at);
        assert!(text.contains("extractors = [\n  \"go@1\",\n]\n"));
        assert!(text.contains("surface = [\n  \"func Refresh"));
    }

    #[test]
    fn parse_render_roundtrip() {
        let lock = sample_lock();
        let again = parse(&render(&lock)).unwrap();
        assert_eq!(again, lock);
    }

    #[test]
    fn parse_render_roundtrip_without_optional_sections() {
        let lock = Lock {
            schema: SCHEMA,
            version: INITIAL_VERSION.into(),
            extractors: vec![],
            surface_hash: "sha256:abc".into(),
            doc_hash: "sha256:def".into(),
            surface: vec![],
            invariant_tests: BTreeMap::new(),
            ack: None,
        };
        let text = render(&lock);
        assert!(!text.contains("[invariant_tests]"));
        assert!(!text.contains("[ack]"));
        assert_eq!(parse(&text).unwrap(), lock);
    }

    #[test]
    fn parse_rejects_unknown_schema() {
        let err = parse("schema = 99\nversion = \"1.0.0\"\nextractors = []\nsurface_hash = \"x\"\ndoc_hash = \"y\"\nsurface = []\n")
            .unwrap_err()
            .to_string();
        assert!(err.contains("unsupported lock schema"));
    }

    #[test]
    fn parse_rejects_unknown_keys() {
        assert!(
            parse("schema = 1\nversion = \"1.0.0\"\nextractors = []\nsurface_hash = \"x\"\ndoc_hash = \"y\"\nsurface = []\nextra = 1\n")
                .is_err()
        );
    }

    #[test]
    fn read_missing_lock_returns_none() {
        let dir = tempdir().unwrap();
        assert_eq!(read(dir.path()).unwrap(), None);
    }

    #[test]
    fn write_then_read_roundtrip() {
        let dir = tempdir().unwrap();
        let lock = sample_lock();
        write(dir.path(), &lock).unwrap();
        assert_eq!(read(dir.path()).unwrap(), Some(lock));
        let on_disk = fs::read_to_string(dir.path().join(LOCK_FILE)).unwrap();
        assert_eq!(on_disk, render(&sample_lock()));
    }

    #[test]
    fn diff_reports_sorted_added_and_removed() {
        let old = vec!["a".into(), "c".into(), "d".into()];
        let new = vec!["b".into(), "c".into(), "e".into()];
        assert_eq!(
            diff(&old, &new),
            SurfaceDiff {
                added: vec!["b".into(), "e".into()],
                removed: vec!["a".into(), "d".into()],
            }
        );
    }

    #[test]
    fn diff_empty_when_surfaces_match() {
        let lines = vec!["a".into(), "b".into()];
        assert_eq!(diff(&lines, &lines), SurfaceDiff::default());
    }

    #[test]
    fn classify_removed_line_is_breaking() {
        let old = vec!["a".into(), "b".into()];
        let new = vec!["a".into()];
        assert_eq!(classify(&old, &new, false), Some(ChangeClass::Breaking));
        // A changed signature is one removed + one added line.
        let new = vec!["a".into(), "c".into()];
        assert_eq!(classify(&old, &new, true), Some(ChangeClass::Breaking));
    }

    #[test]
    fn classify_only_added_is_additive() {
        let old = vec!["a".into()];
        let new = vec!["a".into(), "b".into()];
        assert_eq!(classify(&old, &new, false), Some(ChangeClass::Additive));
    }

    #[test]
    fn classify_doc_when_surface_unchanged_and_doc_changed() {
        let lines = vec!["a".into()];
        assert_eq!(classify(&lines, &lines, true), Some(ChangeClass::Doc));
        assert_eq!(classify(&lines, &lines, false), None);
    }

    #[test]
    fn bump_follows_semver_for_each_class() {
        assert_eq!(bump("3.1.0", ChangeClass::Breaking).unwrap(), "4.0.0");
        assert_eq!(bump("3.1.0", ChangeClass::Additive).unwrap(), "3.2.0");
        assert_eq!(bump("3.1.0", ChangeClass::Doc).unwrap(), "3.1.1");
        assert_eq!(
            bump(INITIAL_VERSION, ChangeClass::Additive).unwrap(),
            "0.2.0"
        );
    }

    #[test]
    fn bump_rejects_non_semver() {
        assert!(bump("1.0", ChangeClass::Doc).is_err());
        assert!(bump("v1.0.0", ChangeClass::Doc).is_err());
        assert!(bump("1.0.0-beta", ChangeClass::Doc).is_err());
    }

    #[test]
    fn render_quotes_invariant_test_keys_that_are_paths() {
        let mut lock = sample_lock();
        lock.invariant_tests
            .insert("/tests/cli.rs::exit_codes".into(), "sha256:1".into());
        let text = render(&lock);
        assert!(text.contains("\"/tests/cli.rs::exit_codes\" = "));
        assert!(text.contains("\nTestRefreshRotates = "));
        assert_eq!(parse(&text).unwrap(), lock);
    }

    #[test]
    fn render_escapes_quotes_in_ack_reason() {
        let mut lock = sample_lock();
        lock.ack = Some(Ack {
            surface_hash: "sha256:x".into(),
            reason: r#"Renamed "sess" to "s"."#.into(),
        });
        let again = parse(&render(&lock)).unwrap();
        assert_eq!(again.ack.unwrap().reason, r#"Renamed "sess" to "s"."#);
    }
}
