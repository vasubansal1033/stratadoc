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
    let _ = (layer, file, doc, cfg);
    todo!("stream A")
}

/// Rule Q001 across all layers. Each tuple is (layer, file, context file).
pub fn duplicate_paragraphs(docs: &[(String, String, &ContextFile)], cfg: &Config) -> Vec<Finding> {
    let _ = (docs, cfg);
    todo!("stream A")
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
}
