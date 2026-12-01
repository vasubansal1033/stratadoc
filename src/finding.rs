//! The result type every rule produces.
//!
//! Rules never print. They return findings, and `check` decides how to
//! render them (text, JSON, GitHub annotations or agent instructions) and
//! which exit code they produce. The rule codes are listed in docs/design.md,
//! section "Rule catalogue".

use std::fmt;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// One violation reported by a rule.
///
/// Findings sort by layer, rule, file, line and message, so output order never
/// depends on the order in which rules ran.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Finding {
    /// Layer directory relative to the root (`.` for the root layer).
    pub layer: String,
    /// Rule code such as `F002` or `G001`.
    pub rule: &'static str,
    pub severity: Severity,
    /// File the finding points at, relative to the root, if any.
    pub file: Option<String>,
    /// 1-based line in `file`, if known.
    pub line: Option<usize>,
    /// One-line summary.
    pub message: String,
    /// Extra lines shown under the summary, such as surface diff lines or the
    /// next command to run.
    pub details: Vec<String>,
}

impl Finding {
    pub fn error(layer: impl Into<String>, rule: &'static str, message: impl Into<String>) -> Self {
        Finding {
            layer: layer.into(),
            rule,
            severity: Severity::Error,
            file: None,
            line: None,
            message: message.into(),
            details: Vec::new(),
        }
    }

    pub fn warning(
        layer: impl Into<String>,
        rule: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Finding {
            severity: Severity::Warning,
            ..Finding::error(layer, rule, message)
        }
    }

    pub fn at(mut self, file: impl Into<String>, line: Option<usize>) -> Self {
        self.file = Some(file.into());
        self.line = line;
        self
    }

    pub fn with_details(mut self, details: Vec<String>) -> Self {
        self.details = details;
        self
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}  {}  {}", self.layer, self.rule, self.message)
    }
}
