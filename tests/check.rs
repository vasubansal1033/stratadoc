//! End-to-end tests of `stratadoc check` that do not depend on rules still
//! being built by other streams (gate, sync): argument and selection errors.

use std::process::Command;

fn stratadoc() -> Command {
    Command::new(env!("CARGO_BIN_EXE_stratadoc"))
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    std::fs::create_dir(dir.path().join("plain")).unwrap();
    dir
}

#[test]
fn naming_a_directory_that_is_not_a_layer_exits_with_code_2() {
    let dir = repo();
    let out = stratadoc()
        .args(["--root"])
        .arg(dir.path())
        .arg("check")
        .arg(dir.path().join("plain"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("not a layer"));
}

#[test]
fn staged_and_changed_conflict_exits_with_code_2() {
    let dir = repo();
    let out = stratadoc()
        .arg("--root")
        .arg(dir.path())
        .args(["check", "--staged", "--changed"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn invalid_config_exits_with_code_2() {
    let dir = repo();
    std::fs::write(dir.path().join("stratadoc.toml"), "bogus = 1\n").unwrap();
    let out = stratadoc()
        .arg("--root")
        .arg(dir.path())
        .arg("check")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}
