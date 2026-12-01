//! Loading `stratadoc.toml`.
//!
//! Every key described in docs/design.md, section "Configuration", is accepted.
//! Unknown keys are rejected, so a typo fails loudly instead of being ignored.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

pub const CONFIG_FILE: &str = "stratadoc.toml";

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Format version of this file. Only 1 exists.
    pub version: u32,
    /// Name of the per-directory context file that marks a layer.
    pub context_file: String,
    pub layers: LayersConfig,
    pub languages: LanguagesConfig,
    pub rules: RulesConfig,
    pub outputs: OutputsConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayersConfig {
    /// Gitignore-style globs, relative to the root, for paths that are never
    /// part of any layer. Files ignored by `.gitignore` are skipped as well.
    pub exclude: Vec<String>,
    /// Globs for directories that must be layers (rule L001).
    pub require: Vec<String>,
    /// Globs for layers whose violations fail the check. `None` (key absent)
    /// means every layer; an empty list means every finding is a warning.
    pub enforce: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LanguagesConfig {
    pub python: PythonConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PythonConfig {
    /// Directories, relative to the root, that Python imports resolve from.
    pub source_roots: Vec<String>,
}

/// Severity setting for rules that can be switched off or downgraded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleLevel {
    Off,
    Warn,
    Error,
}

/// A class of surface change, as defined in docs/design.md, "The lock step".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeClass {
    Breaking,
    Additive,
    Doc,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RulesConfig {
    /// Inclusive word bounds for the Purpose section (rule F003).
    pub purpose_words: [usize; 2],
    pub description_max_chars: usize,
    /// Phrases a description must not start with, compared case-insensitively.
    pub description_banned_prefixes: Vec<String>,
    /// Change classes that `lock --ack` may accept without a context file edit.
    pub ack_allowed: Vec<ChangeClass>,
    /// Rule G003: review an invariant when its test body changes.
    pub invariant_test_drift: bool,
    /// Rule Q001.
    pub duplicate_paragraphs: RuleLevel,
    /// When true, rule D003 (cycles between layers) is not reported.
    pub allow_cycles: bool,
}

/// Which package-level layers get a generated skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkillsOutput {
    None,
    Package,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OutputsConfig {
    /// Path of the root index, relative to the root. Empty disables it.
    pub index: String,
    /// Directory of the symlink mirror. `None` disables it.
    pub mirror: Option<String>,
    /// Write a `CLAUDE.md` importing the context file next to each layer.
    pub claude_md: bool,
    pub skills: SkillsOutput,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            version: 1,
            context_file: "AGENTS.md".to_string(),
            layers: LayersConfig::default(),
            languages: LanguagesConfig::default(),
            rules: RulesConfig::default(),
            outputs: OutputsConfig::default(),
        }
    }
}

impl Default for LayersConfig {
    fn default() -> Self {
        LayersConfig {
            exclude: vec![
                "**/testdata/**".to_string(),
                "**/vendor/**".to_string(),
                "**/node_modules/**".to_string(),
                "**/.venv/**".to_string(),
            ],
            require: Vec::new(),
            enforce: None,
        }
    }
}

impl Default for PythonConfig {
    fn default() -> Self {
        PythonConfig {
            source_roots: vec![".".to_string()],
        }
    }
}

impl Default for RulesConfig {
    fn default() -> Self {
        RulesConfig {
            purpose_words: [20, 120],
            description_max_chars: 200,
            description_banned_prefixes: vec![
                "This module contains".to_string(),
                "This package contains".to_string(),
                "This directory contains".to_string(),
                "Contains".to_string(),
            ],
            ack_allowed: vec![ChangeClass::Additive],
            invariant_test_drift: true,
            duplicate_paragraphs: RuleLevel::Warn,
            allow_cycles: false,
        }
    }
}

impl Default for OutputsConfig {
    fn default() -> Self {
        OutputsConfig {
            index: ".stratadoc/index.md".to_string(),
            mirror: None,
            claude_md: true,
            skills: SkillsOutput::Package,
        }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config> {
        let cfg: Config = toml::from_str(text)?;
        if cfg.version != 1 {
            bail!("unsupported config version {} (expected 1)", cfg.version);
        }
        if cfg.context_file.contains(['/', '\\']) {
            bail!("context_file must be a file name, not a path");
        }
        let [lo, hi] = cfg.rules.purpose_words;
        if lo > hi {
            bail!("rules.purpose_words lower bound {lo} is above upper bound {hi}");
        }
        Ok(cfg)
    }
}

/// Finds the repository root and loads its configuration.
///
/// Walks up from `start` (inclusive) and stops at the first directory that
/// contains `stratadoc.toml` or `.git`. That directory is the root. If it has a
/// `stratadoc.toml`, the file is loaded; otherwise the defaults apply. The walk
/// never crosses a `.git` boundary, so a repository nested inside another one
/// (or a test fixture inside this project) is not configured by its parent.
/// If neither marker exists, `start` itself is the root.
pub fn discover(start: &Path) -> Result<(PathBuf, Config)> {
    let start = start
        .canonicalize()
        .with_context(|| format!("resolving {}", start.display()))?;
    for dir in start.ancestors() {
        let file = dir.join(CONFIG_FILE);
        if file.is_file() {
            let text = std::fs::read_to_string(&file)
                .with_context(|| format!("reading {}", file.display()))?;
            let cfg = Config::parse(&text).with_context(|| format!("in {}", file.display()))?;
            return Ok((dir.to_path_buf(), cfg));
        }
        if dir.join(".git").exists() {
            return Ok((dir.to_path_buf(), Config::default()));
        }
    }
    Ok((start, Config::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_gives_defaults() {
        let cfg = Config::parse("").unwrap();
        assert_eq!(cfg.context_file, "AGENTS.md");
        assert!(!cfg.layers.exclude.is_empty());
    }

    #[test]
    fn unknown_keys_are_rejected() {
        assert!(Config::parse("contxt_file = \"X.md\"").is_err());
    }

    #[test]
    fn full_design_example_parses() {
        let cfg = Config::parse(
            r#"
version = 1
context_file = "AGENTS.md"
[layers]
exclude = ["**/testdata/**", "**/vendor/**"]
require = ["internal/*", "pkg/*", "src/*"]
enforce = ["**"]
[languages.python]
source_roots = ["src"]
[rules]
purpose_words = [20, 120]
description_max_chars = 200
ack_allowed = ["additive"]
invariant_test_drift = true
duplicate_paragraphs = "warn"
[outputs]
index = ".stratadoc/index.md"
mirror = ".stratadoc/tree"
claude_md = true
skills = "package"
"#,
        )
        .unwrap();
        assert_eq!(cfg.layers.enforce.as_deref(), Some(&["**".to_string()][..]));
        assert_eq!(cfg.rules.ack_allowed, [ChangeClass::Additive]);
        assert_eq!(cfg.outputs.mirror.as_deref(), Some(".stratadoc/tree"));
    }

    #[test]
    fn unknown_nested_keys_are_rejected() {
        assert!(Config::parse("[rules]\nack_alowed = []").is_err());
    }

    #[test]
    fn context_file_must_be_a_name() {
        assert!(Config::parse("context_file = \"docs/AGENTS.md\"").is_err());
    }
}
