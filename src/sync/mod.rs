//! The `sync` command (stream G, milestone M3): generated blocks, the root
//! index, the mirror, `CLAUDE.md` adapters and skills, and rules F005 and
//! O001. See docs/design.md, sections "The generated block" and "Agent
//! integration".
//!
//! The signatures in this file were fixed by stream S0 and are used by other
//! streams. Do not change them; add new items instead.

mod block;

use std::path::Path;
use std::process::ExitCode;

use anyhow::{Result, bail};

use crate::config::Config;
use crate::finding::Finding;

/// One file `sync` owns. Paths are relative to the root, with `/`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Output {
    File { path: String, contents: String },
    Symlink { path: String, target: String },
}

/// The body of the generated block for `layer` (without the markers).
pub fn generated_block(
    root: &Path,
    cfg: &Config,
    layers: &[String],
    layer: &str,
) -> Result<String> {
    block::generated_block(root, cfg, layers, layer)
}

/// Every output `sync` would write, sorted, including each context file with
/// its generated block rewritten.
pub fn expected(root: &Path, cfg: &Config) -> Result<Vec<Output>> {
    let _ = (root, cfg);
    todo!("stream G")
}

/// Rules F005 and O001.
pub fn check(root: &Path, cfg: &Config) -> Result<Vec<Finding>> {
    let _ = (root, cfg);
    todo!("stream G")
}

pub fn run(root: &Path, cfg: &Config) -> Result<ExitCode> {
    let _ = (root, cfg);
    bail!("not implemented yet; see docs/design.md, section \"Roadmap\", for when it lands")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SkillsOutput;
    use crate::layer;
    use std::fs;
    use tempfile::TempDir;

    fn write(root: &Path, rel: &str, body: &str) {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, body).unwrap();
    }

    fn agents(name: &str, level: &str, description: &str) -> String {
        format!(
            "---\nname: {name}\ndescription: {description}\nlevel: {level}\n---\n\n## Purpose\n\nOwns enough words here so the purpose section stays inside the configured bounds for tests that never run the doc rules.\n\n## Start here\n\n- [symbol: main] is the entry.\n\n<!-- stratadoc:generated:start -->\nstale\n<!-- stratadoc:generated:end -->\n"
        )
    }

    fn fixture() -> (TempDir, Config) {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        write(
            root,
            "AGENTS.md",
            &agents(
                "root",
                "package",
                "Root package that owns the tree for sync tests.",
            ),
        );
        write(
            root,
            "pkg/auth/AGENTS.md",
            &agents(
                "auth",
                "package",
                "Issues sessions for the HTTP API in tests.",
            ),
        );
        write(
            root,
            "pkg/auth/token.go",
            "package auth\n\nfunc Issue() string { return \"t\" }\n",
        );
        write(
            root,
            "pkg/store/AGENTS.md",
            &agents("store", "module", "Stores session rows for auth tests."),
        );
        write(
            root,
            "pkg/store/store.go",
            "package store\n\nfunc Put(k, v string) {}\n",
        );
        write(
            root,
            "pkg/auth/use.go",
            "package auth\n\nimport \"example.com/app/pkg/store\"\n\nfunc Use() { store.Put(\"a\", \"b\") }\n",
        );
        write(root, "go.mod", "module example.com/app\n\ngo 1.22\n");
        let mut cfg = Config::default();
        cfg.outputs.mirror = Some(".stratadoc/tree".to_string());
        cfg.outputs.index = ".stratadoc/index.md".to_string();
        cfg.outputs.claude_md = true;
        cfg.outputs.skills = SkillsOutput::Package;
        (tmp, cfg)
    }

    #[test]
    fn generated_block_lists_exports_deps_and_children() {
        let (tmp, cfg) = fixture();
        let root = tmp.path();
        let layers = layer::discover(root, &cfg).unwrap();
        let block = generated_block(root, &cfg, &layers, "pkg/auth").unwrap();
        assert!(block.contains("### Exports\n"));
        assert!(block.contains("- `func Issue() string`"));
        assert!(block.contains("### Dependencies\n"));
        assert!(block.contains("- `pkg/store`"));
        assert!(block.contains("### Child layers\n"));
        assert!(block.contains("_None._"));

        let root_block = generated_block(root, &cfg, &layers, ".").unwrap();
        assert!(root_block.contains("- `pkg/auth` — Issues sessions for the HTTP API in tests."));
        assert!(root_block.contains("- `pkg/store` — Stores session rows for auth tests."));
    }

    #[test]
    fn generated_block_caps_exports_at_40() {
        let (tmp, cfg) = fixture();
        let root = tmp.path();
        let mut src = String::from("package auth\n\n");
        for i in 0..45 {
            src.push_str(&format!("func F{i:02}() {{}}\n"));
        }
        write(root, "pkg/auth/many.go", &src);
        let layers = layer::discover(root, &cfg).unwrap();
        let block = generated_block(root, &cfg, &layers, "pkg/auth").unwrap();
        let export_lines = block.lines().filter(|l| l.starts_with("- `func ")).count();
        assert_eq!(export_lines, 40);
        assert!(block.contains("more; see `.stratadoc.lock`"));
    }
}
