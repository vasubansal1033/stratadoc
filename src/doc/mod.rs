//! Parsing and checking context files (stream A, milestone M1).
//!
//! Parses the frontmatter, sections, references and generated block markers
//! of a context file, and implements rules F001 to F004, the description rules
//! and Q001. See docs/design.md, section "The context file".
//!
//! The types and function signatures in this file were fixed by stream S0 and
//! are used by other streams. Do not change them; add new items instead.

use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::finding::Finding;

mod parse;
mod rules;

pub const GENERATED_START: &str = "<!-- stratadoc:generated:start -->";
pub const GENERATED_END: &str = "<!-- stratadoc:generated:end -->";
/// Marks stub text written by `stratadoc init` (rule F004).
pub const STUB_MARKER: &str = "<!-- stratadoc:stub -->";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Package,
    Module,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frontmatter {
    pub name: String,
    pub description: String,
    pub level: Level,
    #[serde(default)]
    pub owners: Vec<String>,
    /// Layer paths from the root, `.` for the root layer.
    #[serde(default)]
    pub depends_on: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RefKind {
    File,
    Symbol,
    Test,
}

/// A `[kind: target]` reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reference {
    pub kind: RefKind,
    /// The target exactly as written, trimmed.
    pub target: String,
    /// 1-based line in the context file.
    pub line: usize,
}

/// One top-level list item (`- ...`, with its continuation lines).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub line: usize,
    pub text: String,
    pub references: Vec<Reference>,
}

/// A level-2 section (`## Heading`) up to the next level-2 heading or the
/// generated block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub heading: String,
    /// 1-based line of the heading.
    pub line: usize,
    /// Text between the heading and the next section, without the heading.
    pub body: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextFile {
    /// The whole file as read.
    pub text: String,
    /// `None` when the frontmatter is missing or invalid; see
    /// `frontmatter_error`.
    pub frontmatter: Option<Frontmatter>,
    pub frontmatter_error: Option<String>,
    pub sections: Vec<Section>,
    /// Byte range in `text` of the content between the generated block
    /// markers (exclusive of the marker lines), if both markers are present.
    pub generated: Option<std::ops::Range<usize>>,
}

/// Parses a context file. Never fails: problems are reported by `check`.
pub fn parse(text: &str) -> ContextFile {
    parse::parse(text)
}

/// Reads and parses the context file at `path`.
pub fn load(path: &Path) -> Result<ContextFile> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    Ok(parse(&text))
}

impl ContextFile {
    /// The section with this exact heading text.
    pub fn section(&self, heading: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.heading == heading)
    }

    /// Every reference in every section, in file order.
    pub fn references(&self) -> Vec<&Reference> {
        parse::references_of(self)
    }

    /// `sha256:` hash of the frontmatter and human-written sections with
    /// whitespace collapsed, excluding the generated block.
    pub fn doc_hash(&self) -> String {
        parse::doc_hash(self)
    }

    /// The text between the generated block markers.
    pub fn generated_body(&self) -> Option<&str> {
        self.generated.clone().map(|r| &self.text[r])
    }

    /// The whole file with the generated block body replaced by `body`, or
    /// with markers and body appended when the file has no block.
    pub fn with_generated(&self, body: &str) -> String {
        parse::with_generated(self, body)
    }
}

/// Rules F001 to F004 and the description rules for one layer. `file` is the
/// context file path relative to the root, used in findings.
pub fn check(layer: &str, file: &str, doc: &ContextFile, cfg: &Config) -> Vec<Finding> {
    rules::check(layer, file, doc, cfg)
}

/// Rule Q001 across all layers. Each tuple is (layer, file, context file).
pub fn duplicate_paragraphs(docs: &[(String, String, &ContextFile)], cfg: &Config) -> Vec<Finding> {
    rules::duplicate_paragraphs(docs, cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "---\nname: auth-session\ndescription: Issues sessions.\nlevel: package\nowners: [team-auth]\ndepends_on: [.]\n---\n\n## Purpose\n\nOwns the session.\n\n## Invariants\n\n- A token is used once.\n  [test: TestRefreshRotates]\n- Second. [test: /tests/a.rs::b]\n\n## Start here\n\n- [symbol: Refresh] is the entry. [file: server.go]\n\n<!-- stratadoc:generated:start -->\nold\n<!-- stratadoc:generated:end -->\n";

    #[test]
    fn parses_frontmatter_sections_and_references() {
        let d = parse(SAMPLE);
        let f = d.frontmatter.as_ref().unwrap();
        assert_eq!(f.name, "auth-session");
        assert_eq!(f.level, Level::Package);
        assert_eq!(f.depends_on, vec!["."]);
        let heads: Vec<_> = d.sections.iter().map(|s| s.heading.as_str()).collect();
        assert_eq!(heads, ["Purpose", "Invariants", "Start here"]);
        let inv = d.section("Invariants").unwrap();
        assert_eq!(inv.items.len(), 2);
        assert_eq!(inv.items[0].line, 15);
        assert_eq!(inv.items[0].references[0].line, 16);
        assert_eq!(
            inv.items[0].text,
            "A token is used once. [test: TestRefreshRotates]"
        );
        let refs = d.references();
        assert_eq!(refs.len(), 4);
        assert_eq!(refs[1].target, "/tests/a.rs::b");
        assert_eq!(refs[3].kind, RefKind::File);
    }

    #[test]
    fn missing_or_bad_frontmatter_is_recorded_not_fatal() {
        assert!(parse("## Purpose\n").frontmatter_error.is_some());
        assert!(parse("---\nname: x\n").frontmatter_error.is_some());
        let unknown =
            parse("---\nname: x\ndescription: d\nlevel: module\nbogus: 1\n---\n## Purpose\n");
        assert!(unknown.frontmatter.is_none());
        assert!(unknown.frontmatter_error.is_some());
        assert_eq!(unknown.sections.len(), 1);
    }

    #[test]
    fn generated_block_is_found_and_replaced() {
        let d = parse(SAMPLE);
        assert_eq!(d.generated_body(), Some("old\n"));
        assert_eq!(d.with_generated("old\n"), SAMPLE);
        assert!(
            d.with_generated("new")
                .contains("start -->\nnew\n<!-- stratadoc:generated:end")
        );
        // Headings inside the block are not sections.
        let d = parse(&d.with_generated("## Fake\n"));
        assert_eq!(d.sections.len(), 3);
    }

    #[test]
    fn with_generated_appends_when_absent() {
        let d = parse("---\nname: a\ndescription: d\nlevel: module\n---\n## Purpose\nx");
        let out = d.with_generated("body\n");
        assert!(out.ends_with(
            "x\n\n<!-- stratadoc:generated:start -->\nbody\n<!-- stratadoc:generated:end -->\n"
        ));
        assert_eq!(parse(&out).generated_body(), Some("body\n"));
    }

    #[test]
    fn doc_hash_ignores_whitespace_and_generated_block() {
        let a = parse(SAMPLE);
        let b = parse(
            &SAMPLE
                .replace("old", "different")
                .replace("Owns the", "Owns   the\n"),
        );
        assert_eq!(a.doc_hash(), b.doc_hash());
        let c = parse(&SAMPLE.replace("Owns the", "Owns a"));
        assert_ne!(a.doc_hash(), c.doc_hash());
        assert!(a.doc_hash().starts_with("sha256:"));
    }

    #[test]
    fn code_fences_hide_headings() {
        let d = parse(
            "---\nname: a\ndescription: d\nlevel: module\n---\n## Purpose\n```\n## Not\n```\n",
        );
        assert_eq!(d.sections.len(), 1);
    }

    fn cfg() -> Config {
        Config::parse("version = 1\n").unwrap()
    }

    const PURPOSE: &str = "Owns the lifecycle of a user session after login: issuing a session with a signed token, refreshing it before expiry, and revoking it on logout. It does not authenticate credentials.";

    fn doc_with(front: &str, rest: &str) -> ContextFile {
        parse(&format!("---\n{front}---\n\n{rest}"))
    }

    fn good() -> String {
        format!(
            "## Purpose\n\n{PURPOSE}\n\n## Invariants\n\n- Once. [test: TestOnce]\n\n## Start here\n\n- [file: a.go] entry.\n"
        )
    }

    const FRONT: &str =
        "name: auth-session\ndescription: Issues and revokes sessions.\nlevel: package\n";

    fn rules_of(d: &ContextFile) -> Vec<(&'static str, String)> {
        check("x", "x/AGENTS.md", d, &cfg())
            .into_iter()
            .map(|f| (f.rule, f.message))
            .collect()
    }

    #[test]
    fn clean_file_has_no_findings() {
        assert_eq!(rules_of(&doc_with(FRONT, &good())), vec![]);
    }

    #[test]
    fn f001_for_missing_bad_and_unknown_frontmatter() {
        for text in [
            "## Purpose\n".to_string(),
            format!("---\n{FRONT}bogus: 1\n---\n"),
            "---\nname: a\n---\n".to_string(),
        ] {
            let r = rules_of(&parse(&text));
            assert!(r.iter().any(|(c, _)| *c == "F001"), "{text}");
        }
    }

    #[test]
    fn f001_for_bad_names() {
        for name in ["Auth", "a_b", "a b", "", &"a".repeat(65)] {
            let d = doc_with(
                &format!("name: \"{name}\"\ndescription: Does x.\nlevel: module\n"),
                &good(),
            );
            assert!(
                rules_of(&d)
                    .iter()
                    .any(|(c, m)| *c == "F001" && m.contains("name")),
                "{name}"
            );
        }
        let d = doc_with(
            &format!(
                "name: {}\ndescription: Does x.\nlevel: module\n",
                "a".repeat(64)
            ),
            &good(),
        );
        assert!(rules_of(&d).iter().all(|(_, m)| !m.contains("name")));
    }

    #[test]
    fn description_rules() {
        let cases = [
            ("This module contains the thing.", "banned"),
            ("contains the thing", "banned"),
            ("Auth session", "repeats"),
            ("auth-session.", "repeats"),
            (&"x".repeat(201), "201"),
        ];
        for (desc, needle) in cases {
            let d = doc_with(
                &format!("name: auth-session\ndescription: \"{desc}\"\nlevel: package\n"),
                &good(),
            );
            let r = rules_of(&d);
            assert!(
                r.iter().any(|(c, m)| *c == "F001" && m.contains(needle)),
                "{desc}: {r:?}"
            );
        }
    }

    #[test]
    fn f002_depends_on_level() {
        let only_purpose = format!("## Purpose\n\n{PURPOSE}\n");
        let pkg = rules_of(&doc_with(FRONT, &only_purpose));
        assert_eq!(pkg.iter().filter(|(c, _)| *c == "F002").count(), 2);
        let module = FRONT.replace("package", "module");
        let m = rules_of(&doc_with(&module, &only_purpose));
        let f002: Vec<_> = m.iter().filter(|(c, _)| *c == "F002").collect();
        assert_eq!(f002.len(), 1);
        assert!(f002[0].1.contains("Start here"));
    }

    #[test]
    fn f003_purpose_bounds_and_item_references() {
        let short = "## Purpose\n\nToo short.\n\n## Start here\n\n- no ref\n\n## Invariants\n\n- no test [file: a]\n";
        let r = rules_of(&doc_with(FRONT, short));
        assert_eq!(r.iter().filter(|(c, _)| *c == "F003").count(), 3, "{r:?}");
        let long = format!("## Purpose\n\n{}\n", "word ".repeat(121));
        assert!(
            rules_of(&doc_with(FRONT, &long))
                .iter()
                .any(|(c, m)| *c == "F003" && m.contains("121"))
        );
    }

    #[test]
    fn f003_gotchas_limit() {
        let many: String = (0..11).map(|i| format!("- g{i}\n")).collect();
        let d = doc_with(FRONT, &format!("{}\n## Gotchas\n\n{many}", good()));
        assert!(
            rules_of(&d)
                .iter()
                .any(|(c, m)| *c == "F003" && m.contains("11 items"))
        );
        let ten: String = (0..10).map(|i| format!("- g{i}\n")).collect();
        let d = doc_with(FRONT, &format!("{}\n## Gotchas\n\n{ten}", good()));
        assert!(rules_of(&d).is_empty());
    }

    #[test]
    fn f004_stub_marker_outside_generated_block() {
        let d = doc_with(FRONT, &format!("{}\n{STUB_MARKER}\n", good()));
        assert!(rules_of(&d).iter().any(|(c, _)| *c == "F004"));
        let d = doc_with(FRONT, &good()).with_generated(&format!("{STUB_MARKER}\n"));
        assert!(rules_of(&parse(&d)).is_empty());
    }

    const DUP: &str =
        "The same fact kept in two places drifts apart, so it belongs in one layer only.";

    fn q001(a: &str, b: &str, level: &str) -> Vec<Finding> {
        let cfg = Config::parse(&format!(
            "version = 1\n[rules]\nduplicate_paragraphs = \"{level}\"\n"
        ))
        .unwrap();
        let (da, db) = (parse(a), parse(b));
        let docs = vec![
            ("a".to_string(), "a/AGENTS.md".to_string(), &da),
            ("b".to_string(), "b/AGENTS.md".to_string(), &db),
        ];
        duplicate_paragraphs(&docs, &cfg)
    }

    #[test]
    fn q001_ignores_init_stub_paragraphs() {
        let stub = format!("## Purpose\n\n{STUB_MARKER}\n{DUP}\n");
        assert!(q001(&stub, &stub, "warn").is_empty());
    }

    #[test]
    fn q001_reports_each_layer_with_collapsed_whitespace() {
        let a = format!("## Purpose\n\nintro\n\n{DUP}\n");
        let b = format!(
            "## Gotchas\n\n{}\n",
            DUP.replace(' ', "  ").replace(", so", ",\nso")
        );
        let f = q001(&a, &b, "warn");
        assert_eq!(f.len(), 2);
        assert!(
            f.iter()
                .all(|f| f.rule == "Q001" && f.severity == crate::finding::Severity::Warning)
        );
        assert_eq!(f[0].layer, "a");
        assert_eq!(f[0].line, Some(5));
        assert!(f[0].message.contains("b/AGENTS.md"));
    }

    #[test]
    fn q001_severity_follows_config_and_short_paragraphs_are_ignored() {
        let a = format!("## Purpose\n\n{DUP}\n");
        assert_eq!(
            q001(&a, &a, "error")[0].severity,
            crate::finding::Severity::Error
        );
        assert!(q001(&a, &a, "off").is_empty());
        let short = "## Purpose\n\nseven words only here, no more.\n";
        assert!(q001(short, short, "warn").is_empty());
    }

    #[test]
    fn q001_ignores_repeats_within_one_file_and_generated_blocks() {
        let one = format!("## Purpose\n\n{DUP}\n\n{DUP}\n");
        assert!(q001(&one, "## Purpose\n\nother\n", "warn").is_empty());
        let block = format!(
            "## Purpose\n\nx\n\n<!-- stratadoc:generated:start -->\n{DUP}\n<!-- stratadoc:generated:end -->\n"
        );
        assert!(q001(&block, &block, "warn").is_empty());
    }
}
