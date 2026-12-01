//! End-to-end tests for `stratadoc sync`.

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

fn stratadoc() -> Command {
    Command::new(env!("CARGO_BIN_EXE_stratadoc"))
}

fn write(root: &Path, rel: &str, body: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, body).unwrap();
}

fn agents(name: &str, level: &str, description: &str) -> String {
    format!(
        "---\nname: {name}\ndescription: {description}\nlevel: {level}\n---\n\n## Purpose\n\nOwns enough words here so the purpose section stays inside the configured bounds for end-to-end sync tests.\n\n## Start here\n\n- [symbol: main] is the entry.\n\n<!-- stratadoc:generated:start -->\nstale\n<!-- stratadoc:generated:end -->\n"
    )
}

fn fixture() -> TempDir {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    write(
        root,
        "stratadoc.toml",
        r#"
version = 1
context_file = "AGENTS.md"
[outputs]
index = ".stratadoc/index.md"
mirror = ".stratadoc/tree"
claude_md = true
skills = "package"
"#,
    );
    write(
        root,
        "AGENTS.md",
        &agents(
            "root",
            "package",
            "Root package that owns the tree for sync e2e tests.",
        ),
    );
    write(
        root,
        "svc/AGENTS.md",
        &agents("svc", "package", "Service package used by sync e2e tests."),
    );
    write(
        root,
        "svc/main.go",
        "package svc\n\nfunc Run() error { return nil }\n",
    );
    write(root, "go.mod", "module example.com/app\n\ngo 1.22\n");
    tmp
}

#[test]
fn sync_rewrites_generated_block_index_adapters_and_skills() {
    let tmp = fixture();
    let root = tmp.path().to_string_lossy().into_owned();
    let out = stratadoc()
        .args(["--root", &root, "sync"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );

    let agents = fs::read_to_string(tmp.path().join("svc/AGENTS.md")).unwrap();
    assert!(agents.contains("### Exports"));
    assert!(agents.contains("`func Run() error`"));
    assert!(!agents.contains("\nstale\n"));

    let index = fs::read_to_string(tmp.path().join(".stratadoc/index.md")).unwrap();
    assert!(index.contains("`svc` (package, -)"));

    assert_eq!(
        fs::read_to_string(tmp.path().join("svc/CLAUDE.md")).unwrap(),
        "@AGENTS.md\n"
    );
    let skill = fs::read_to_string(tmp.path().join(".claude/skills/svc/SKILL.md")).unwrap();
    assert!(skill.contains("name: svc"));
    assert!(skill.contains("See `svc/AGENTS.md`."));

    #[cfg(unix)]
    {
        let target = fs::read_link(tmp.path().join(".stratadoc/tree/svc/AGENTS.md")).unwrap();
        assert_eq!(
            target.to_string_lossy().replace('\\', "/"),
            "../../../svc/AGENTS.md"
        );
    }
}

#[test]
fn sync_is_idempotent() {
    let tmp = fixture();
    let root = tmp.path().to_string_lossy().into_owned();
    for _ in 0..2 {
        let out = stratadoc()
            .args(["--root", &root, "sync"])
            .output()
            .unwrap();
        assert!(out.status.success());
    }
    let first = fs::read_to_string(tmp.path().join("svc/AGENTS.md")).unwrap();
    let out = stratadoc()
        .args(["--root", &root, "sync"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let second = fs::read_to_string(tmp.path().join("svc/AGENTS.md")).unwrap();
    assert_eq!(first, second);
}
