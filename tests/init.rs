//! End-to-end tests of `stratadoc init`.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn stratadoc(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_stratadoc"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join(".git")).unwrap();
    for pkg in ["auth", "store"] {
        let p = root.join("internal").join(pkg);
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join(format!("{pkg}.go")), format!("package {pkg}\n")).unwrap();
    }
    dir
}

#[test]
fn init_writes_config_with_empty_enforce_and_stubs() {
    let dir = repo();
    let out = stratadoc(dir.path(), &["init"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let toml = fs::read_to_string(dir.path().join("stratadoc.toml")).unwrap();
    assert!(toml.contains("require = [\"internal/*\"]"), "{toml}");
    assert!(toml.contains("enforce = []"), "{toml}");
    for pkg in ["auth", "store"] {
        let text =
            fs::read_to_string(dir.path().join("internal").join(pkg).join("AGENTS.md")).unwrap();
        assert!(text.contains(&format!("name: internal-{pkg}")));
        assert!(text.contains("<!-- stratadoc:stub -->"));
    }
}

#[test]
fn stubs_are_reported_as_warnings_until_enforced() {
    let dir = repo();
    stratadoc(dir.path(), &["init"]);
    let out = stratadoc(dir.path(), &["check", "--format", "json"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("F004"));
}

#[test]
fn existing_context_file_is_adopted_without_losing_text() {
    let dir = repo();
    let path = dir.path().join("internal/auth/AGENTS.md");
    fs::write(&path, "# Auth notes\n\nRun the tests with `go test`.\n").unwrap();
    assert!(stratadoc(dir.path(), &["init"]).status.success());
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("---\nname: internal-auth\n"));
    assert!(text.contains("## Notes\n"));
    assert!(text.contains("### Auth notes"));
    assert!(text.contains("Run the tests with `go test`."));
}

#[test]
fn second_run_changes_nothing() {
    let dir = repo();
    stratadoc(dir.path(), &["init"]);
    let path = dir.path().join("internal/auth/AGENTS.md");
    fs::write(
        &path,
        format!("{}\nextra\n", fs::read_to_string(&path).unwrap()),
    )
    .unwrap();
    let before = fs::read_to_string(&path).unwrap();
    let toml = fs::read_to_string(dir.path().join("stratadoc.toml")).unwrap();
    assert!(stratadoc(dir.path(), &["init"]).status.success());
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    assert_eq!(
        fs::read_to_string(dir.path().join("stratadoc.toml")).unwrap(),
        toml
    );
}

#[test]
fn repository_without_source_gets_no_enforce_key() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join(".git")).unwrap();
    assert!(stratadoc(dir.path(), &["init"]).status.success());
    let toml = fs::read_to_string(dir.path().join("stratadoc.toml")).unwrap();
    assert!(!toml.contains("enforce"), "{toml}");
}
