//! Parsing and checking context files (stream A, milestone M1).
//!
//! Parses the frontmatter, sections, references and generated block markers
//! of a context file, and implements rules F001 to F004, the description rules
//! and Q001. See docs/design.md, section "The context file".
//!
//! The types and function signatures in this file were fixed by stream S0 and
//! are used by other streams. Do not change them; add new items instead.

use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::finding::Finding;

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
    let _ = text;
    todo!("stream A")
}

/// Reads and parses the context file at `path`.
pub fn load(path: &Path) -> Result<ContextFile> {
    let _ = path;
    todo!("stream A")
}

impl ContextFile {
    /// The section with this exact heading text.
    pub fn section(&self, heading: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.heading == heading)
    }

    /// Every reference in every section, in file order.
    pub fn references(&self) -> Vec<&Reference> {
        todo!("stream A")
    }

    /// `sha256:` hash of the frontmatter and human-written sections with
    /// whitespace collapsed, excluding the generated block.
    pub fn doc_hash(&self) -> String {
        todo!("stream A")
    }

    /// The text between the generated block markers.
    pub fn generated_body(&self) -> Option<&str> {
        self.generated.clone().map(|r| &self.text[r])
    }

    /// The whole file with the generated block body replaced by `body`, or
    /// with markers and body appended when the file has no block.
    pub fn with_generated(&self, body: &str) -> String {
        let _ = body;
        todo!("stream A")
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
