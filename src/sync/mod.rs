//! The `sync` command (stream G, milestone M3): generated blocks, the root
//! index, the mirror, `CLAUDE.md` adapters and skills, and rules F005 and
//! O001. See docs/design.md, sections "The generated block" and "Agent
//! integration".
//!
//! The signatures in this file were fixed by stream S0 and are used by other
//! streams. Do not change them; add new items instead.

mod block;
mod outputs;

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, Result};

use crate::config::Config;
use crate::doc::{self, GENERATED_END, GENERATED_START};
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
    outputs::expected(root, cfg)
}

/// Rules F005 and O001.
pub fn check(root: &Path, cfg: &Config) -> Result<Vec<Finding>> {
    let want = expected(root, cfg)?;
    let mut findings = Vec::new();
    let symlink_ok = symlinks_supported(root);

    for out in &want {
        match out {
            Output::File { path, contents } => {
                let abs = root.join(path);
                if is_context_file(path, cfg) {
                    findings.extend(check_generated(path, contents, &abs)?);
                } else {
                    findings.extend(check_file(path, contents, &abs));
                }
            }
            Output::Symlink { path, target } => {
                if !symlink_ok {
                    continue;
                }
                findings.extend(check_symlink(path, target, &root.join(path)));
            }
        }
    }

    findings.sort();
    Ok(findings)
}

pub fn run(root: &Path, cfg: &Config) -> Result<ExitCode> {
    let want = expected(root, cfg)?;
    let mut mirror_warned = false;

    for out in &want {
        match out {
            Output::File { path, contents } => {
                let abs = root.join(path);
                if let Some(parent) = abs.parent() {
                    fs::create_dir_all(parent)
                        .with_context(|| format!("creating {}", parent.display()))?;
                }
                fs::write(&abs, contents).with_context(|| format!("writing {path}"))?;
            }
            Output::Symlink { path, target } => {
                let abs = root.join(path);
                if let Some(parent) = abs.parent() {
                    fs::create_dir_all(parent)
                        .with_context(|| format!("creating {}", parent.display()))?;
                }
                if abs.symlink_metadata().is_ok() {
                    fs::remove_file(&abs)
                        .with_context(|| format!("removing stale symlink {path}"))?;
                }
                match create_symlink(target, &abs) {
                    Ok(()) => {}
                    Err(err) if cfg!(windows) || is_symlink_unsupported(&err) => {
                        if !mirror_warned {
                            eprintln!(
                                "warning: skipping mirror; symlinks are not supported ({err})"
                            );
                            mirror_warned = true;
                        }
                    }
                    Err(err) => {
                        return Err(err).with_context(|| format!("creating symlink {path}"));
                    }
                }
            }
        }
    }

    Ok(ExitCode::SUCCESS)
}

fn is_context_file(path: &str, cfg: &Config) -> bool {
    path == cfg.context_file || path.ends_with(&format!("/{}", cfg.context_file))
}

fn check_generated(path: &str, want_contents: &str, abs: &Path) -> Result<Vec<Finding>> {
    let layer = context_layer(path);
    if !abs.is_file() {
        return Ok(vec![
            Finding::error(
                layer,
                "F005",
                "generated block is missing; run `stratadoc sync`",
            )
            .at(path, None),
        ]);
    }
    let actual = fs::read_to_string(abs).with_context(|| format!("reading {path}"))?;
    let want_doc = doc::parse(want_contents);
    let actual_doc = doc::parse(&actual);
    if want_doc.generated_body() == actual_doc.generated_body() {
        return Ok(Vec::new());
    }
    let line = actual
        .lines()
        .position(|l| l.trim() == GENERATED_START)
        .map(|i| i + 1);
    Ok(vec![
        Finding::error(
            layer,
            "F005",
            "generated block differs from what `sync` would write",
        )
        .at(path, line)
        .with_details(match line {
            Some(_) => vec!["run: stratadoc sync".to_string()],
            None => vec![
                format!("expected markers {GENERATED_START} … {GENERATED_END}"),
                "run: stratadoc sync".to_string(),
            ],
        }),
    ])
}

fn check_file(path: &str, want: &str, abs: &Path) -> Vec<Finding> {
    let layer = adapter_layer(path);
    match fs::read_to_string(abs) {
        Ok(got) if got == want => Vec::new(),
        Ok(_) => vec![
            Finding::error(layer, "O001", format!("{path} is out of date"))
                .at(path, None)
                .with_details(vec!["run: stratadoc sync".to_string()]),
        ],
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => vec![
            Finding::error(layer, "O001", format!("{path} is missing"))
                .at(path, None)
                .with_details(vec!["run: stratadoc sync".to_string()]),
        ],
        Err(_) => vec![
            Finding::error(layer, "O001", format!("{path} is unreadable"))
                .at(path, None)
                .with_details(vec!["run: stratadoc sync".to_string()]),
        ],
    }
}

fn check_symlink(path: &str, want_target: &str, abs: &Path) -> Vec<Finding> {
    let layer = adapter_layer(path);
    match fs::read_link(abs) {
        Ok(got) => {
            let got = got.to_string_lossy().replace('\\', "/");
            if got == want_target {
                Vec::new()
            } else {
                vec![
                    Finding::error(layer, "O001", format!("{path} points at the wrong target"))
                        .at(path, None)
                        .with_details(vec![
                            format!("expected {want_target}"),
                            format!("found {got}"),
                            "run: stratadoc sync".to_string(),
                        ]),
                ]
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => vec![
            Finding::error(layer, "O001", format!("{path} is missing"))
                .at(path, None)
                .with_details(vec!["run: stratadoc sync".to_string()]),
        ],
        Err(_) => vec![
            Finding::error(layer, "O001", format!("{path} is not a symlink"))
                .at(path, None)
                .with_details(vec!["run: stratadoc sync".to_string()]),
        ],
    }
}

fn context_layer(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((dir, _)) => dir.to_string(),
        None => ".".to_string(),
    }
}

/// Layer attributed to an adapter/index/mirror path for findings.
fn adapter_layer(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(".stratadoc/tree/") {
        return context_layer(rest);
    }
    if path.starts_with(".stratadoc/") || path.starts_with(".claude/") {
        return ".".to_string();
    }
    if path == "CLAUDE.md" {
        return ".".to_string();
    }
    if let Some(dir) = path.strip_suffix("/CLAUDE.md") {
        return dir.to_string();
    }
    ".".to_string()
}

fn create_symlink(target: &str, abs: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, abs)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_file(target, abs)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (target, abs);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "symlinks are not supported on this platform",
        ))
    }
}

fn symlinks_supported(root: &Path) -> bool {
    let dir = root.join(".stratadoc-symlink-probe");
    let _ = fs::create_dir_all(&dir);
    let link = dir.join("link");
    let ok = create_symlink("target", &link).is_ok();
    let _ = fs::remove_dir_all(&dir);
    ok
}

fn is_symlink_unsupported(err: &std::io::Error) -> bool {
    matches!(
        err.kind(),
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::Unsupported
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SkillsOutput;
    use crate::finding::Severity;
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

    #[test]
    fn expected_is_sorted_and_repeatable() {
        let (tmp, cfg) = fixture();
        let root = tmp.path();
        let a = expected(root, &cfg).unwrap();
        let b = expected(root, &cfg).unwrap();
        assert_eq!(a, b);
        assert!(a.windows(2).all(|w| w[0] <= w[1]));
        let paths: Vec<_> = a
            .iter()
            .map(|o| match o {
                Output::File { path, .. } | Output::Symlink { path, .. } => path.as_str(),
            })
            .collect();
        assert!(paths.contains(&"AGENTS.md"));
        assert!(paths.contains(&"pkg/auth/AGENTS.md"));
        assert!(paths.contains(&".stratadoc/index.md"));
        assert!(paths.contains(&"CLAUDE.md"));
        assert!(paths.contains(&"pkg/auth/CLAUDE.md"));
        assert!(paths.contains(&".claude/skills/auth/SKILL.md"));
        assert!(paths.contains(&".claude/skills/root/SKILL.md"));
        assert!(!paths.iter().any(|p| p.contains("store/SKILL")));
        assert!(paths.contains(&".stratadoc/tree/pkg/auth/AGENTS.md"));
    }

    #[test]
    fn run_writes_outputs_and_check_is_clean() {
        let (tmp, cfg) = fixture();
        let root = tmp.path();
        assert_eq!(run(root, &cfg).unwrap(), ExitCode::SUCCESS);
        let findings = check(root, &cfg).unwrap();
        assert!(findings.is_empty(), "unexpected findings: {findings:?}");
        let index = fs::read_to_string(root.join(".stratadoc/index.md")).unwrap();
        assert!(index.contains("# Layer index"));
        assert!(index.contains("`root` (package, -)"));
        assert!(index.contains("`auth` (package, -)"));
        let skill = fs::read_to_string(root.join(".claude/skills/auth/SKILL.md")).unwrap();
        assert!(skill.contains("name: auth"));
        assert!(skill.contains("See `pkg/auth/AGENTS.md`."));
        let claude = fs::read_to_string(root.join("pkg/auth/CLAUDE.md")).unwrap();
        assert_eq!(claude, "@AGENTS.md\n");
        let doc = doc::load(&root.join("pkg/auth/AGENTS.md")).unwrap();
        assert!(!doc.generated_body().unwrap().contains("stale"));
        assert!(doc.generated_body().unwrap().contains("func Issue()"));
    }

    #[test]
    fn check_reports_f005_and_o001() {
        let (tmp, cfg) = fixture();
        let root = tmp.path();
        let _ = run(root, &cfg).unwrap();
        write(
            root,
            "pkg/auth/AGENTS.md",
            &agents(
                "auth",
                "package",
                "Issues sessions for the HTTP API in tests.",
            ),
        );
        fs::write(root.join("CLAUDE.md"), "stale\n").unwrap();
        fs::remove_file(root.join(".stratadoc/index.md")).unwrap();
        let findings = check(root, &cfg).unwrap();
        assert!(
            findings
                .iter()
                .any(|f| f.rule == "F005" && f.layer == "pkg/auth"),
            "{findings:?}"
        );
        assert!(
            findings
                .iter()
                .any(|f| f.rule == "O001" && f.message.contains("CLAUDE.md")),
            "{findings:?}"
        );
        assert!(
            findings
                .iter()
                .any(|f| f.rule == "O001" && f.message.contains("index.md")),
            "{findings:?}"
        );
        assert!(findings.iter().all(|f| f.severity == Severity::Error));
    }

    #[cfg(unix)]
    #[test]
    fn mirror_symlinks_point_at_context_files() {
        let (tmp, cfg) = fixture();
        let root = tmp.path();
        let _ = run(root, &cfg).unwrap();
        let link = root.join(".stratadoc/tree/pkg/auth/AGENTS.md");
        let target = fs::read_link(&link).unwrap();
        assert_eq!(
            target.to_string_lossy().replace('\\', "/"),
            "../../../../pkg/auth/AGENTS.md"
        );
        let text = fs::read_to_string(&link).unwrap();
        assert!(text.contains("name: auth"));
    }

    #[test]
    fn skills_only_for_package_level() {
        let (tmp, cfg) = fixture();
        let outs = expected(tmp.path(), &cfg).unwrap();
        let skills: Vec<_> = outs
            .iter()
            .filter_map(|o| match o {
                Output::File { path, .. } if path.contains(".claude/skills/") => {
                    Some(path.as_str())
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            skills,
            [
                ".claude/skills/auth/SKILL.md",
                ".claude/skills/root/SKILL.md"
            ]
        );
    }
}
