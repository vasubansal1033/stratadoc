//! End-to-end tests of the command-line interface. They run the built binary,
//! because exit codes and output formats are what hooks and CI depend on.

use std::path::Path;
use std::process::Command;

fn stratadoc() -> Command {
    Command::new(env!("CARGO_BIN_EXE_stratadoc"))
}

fn fixture(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn planned_commands_exit_with_code_2() {
    for cmd in ["init", "check", "lock", "sync"] {
        let out = stratadoc().arg(cmd).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{cmd}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("not implemented yet"), "{cmd}: {stderr}");
    }
}

#[test]
fn surface_json_has_stable_fields() {
    let root = fixture("repo");
    let out = stratadoc()
        .args(["--root", &root, "surface", &format!("{root}/internal/auth")])
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        ["entries", "extractors", "files", "hash", "imports", "layer"]
    );
    assert_eq!(v["layer"], "internal/auth");
    assert!(v["hash"].as_str().unwrap().starts_with("sha256:"));
}

#[test]
fn errors_exit_with_code_2() {
    let root = fixture("broken");
    let out = stratadoc()
        .args(["--root", &root, "surface", &format!("{root}/internal/bad")])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("syntax error"));
}
