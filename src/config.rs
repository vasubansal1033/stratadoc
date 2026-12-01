//! Loading `stratadoc.toml`.
//!
//! Only the keys that the current commands use are accepted. Unknown keys are
//! rejected, so a typo fails loudly instead of being ignored. The full set of
//! planned keys is described in docs/design.md, section "Configuration".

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
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayersConfig {
    /// Gitignore-style globs, relative to the root, for paths that are never
    /// part of any layer. Files ignored by `.gitignore` are skipped as well.
    pub exclude: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            version: 1,
            context_file: "AGENTS.md".to_string(),
            layers: LayersConfig::default(),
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
    fn context_file_must_be_a_name() {
        assert!(Config::parse("context_file = \"docs/AGENTS.md\"").is_err());
    }
}
