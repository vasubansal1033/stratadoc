//! Builds every file and symlink `sync` would write.

use std::path::Path;

use anyhow::{Context, Result};

use crate::config::{Config, SkillsOutput};
use crate::doc::{self, Level};
use crate::layer;

use super::Output;
use super::block::{
    ancestor_depth, context_rel, generated_block, layer_dir, layer_version, load_meta,
};

/// Every output `sync` would write, sorted.
pub(super) fn expected(root: &Path, cfg: &Config) -> Result<Vec<Output>> {
    let layers = layer::discover(root, cfg)?;
    let mut outs = Vec::new();

    for layer in &layers {
        let path = layer_dir(root, layer).join(&cfg.context_file);
        let doc = doc::load(&path).with_context(|| format!("reading context file of {layer}"))?;
        let body = generated_block(root, cfg, &layers, layer)?;
        let contents = doc.with_generated(&body);
        outs.push(Output::File {
            path: context_rel(layer, cfg),
            contents,
        });
    }

    if !cfg.outputs.index.is_empty() {
        outs.push(Output::File {
            path: cfg.outputs.index.clone(),
            contents: render_index(root, cfg, &layers)?,
        });
    }

    if cfg.outputs.claude_md {
        for layer in &layers {
            outs.push(Output::File {
                path: claude_md_rel(layer),
                contents: format!("@{}\n", cfg.context_file),
            });
        }
    }

    if cfg.outputs.skills == SkillsOutput::Package {
        for layer in &layers {
            let Some(meta) = load_meta(root, cfg, layer)? else {
                continue;
            };
            if meta.level != Level::Package {
                continue;
            }
            outs.push(Output::File {
                path: skill_rel(&meta.name),
                contents: render_skill(&meta.name, &meta.description, &context_rel(layer, cfg)),
            });
        }
    }

    if let Some(mirror) = &cfg.outputs.mirror {
        for layer in &layers {
            outs.push(Output::Symlink {
                path: mirror_link_path(mirror, layer, &cfg.context_file),
                target: mirror_target(mirror, layer, &cfg.context_file),
            });
        }
    }

    outs.sort();
    Ok(outs)
}

fn render_index(root: &Path, cfg: &Config, layers: &[String]) -> Result<String> {
    let mut out = String::from("# Layer index\n\n");
    for layer in layers {
        let depth = ancestor_depth(layers, layer);
        for _ in 0..depth {
            out.push_str("  ");
        }
        out.push_str("- `");
        out.push_str(layer);
        out.push('`');
        if let Some(meta) = load_meta(root, cfg, layer)? {
            let version = layer_version(root, layer)?;
            let level = match meta.level {
                Level::Package => "package",
                Level::Module => "module",
            };
            out.push_str(" — `");
            out.push_str(&meta.name);
            out.push_str("` (");
            out.push_str(level);
            out.push_str(", ");
            out.push_str(&version);
            out.push_str("): ");
            out.push_str(&meta.description);
        }
        out.push('\n');
    }
    Ok(out)
}

fn render_skill(name: &str, description: &str, context_path: &str) -> String {
    format!("---\nname: {name}\ndescription: {description}\n---\n\nSee `{context_path}`.\n")
}

fn claude_md_rel(layer: &str) -> String {
    if layer == "." {
        "CLAUDE.md".to_string()
    } else {
        format!("{layer}/CLAUDE.md")
    }
}

fn skill_rel(name: &str) -> String {
    format!(".claude/skills/{name}/SKILL.md")
}

fn mirror_link_path(mirror: &str, layer: &str, context_file: &str) -> String {
    if layer == "." {
        format!("{mirror}/{context_file}")
    } else {
        format!("{mirror}/{layer}/{context_file}")
    }
}

/// Relative symlink target from the mirror link to the real context file.
fn mirror_target(mirror: &str, layer: &str, context_file: &str) -> String {
    let mirror_depth = path_components(mirror);
    let layer_depth = if layer == "." {
        0
    } else {
        path_components(layer)
    };
    let depth = mirror_depth + layer_depth;
    let prefix = "../".repeat(depth);
    let dest = if layer == "." {
        context_file.to_string()
    } else {
        format!("{layer}/{context_file}")
    };
    format!("{prefix}{dest}")
}

fn path_components(path: &str) -> usize {
    path.split('/').filter(|s| !s.is_empty()).count()
}
