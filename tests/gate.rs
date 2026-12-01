//! End-to-end tests of `stratadoc lock` and `stratadoc explain`.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

const PURPOSE: &str = "Owns the greeting helpers used by the rest of the program: it builds a greeting for a name, and it keeps the wording in one place so callers never format greetings themselves.";

fn doc(word: &str) -> String {
    format!(
        "---\nname: greet\ndescription: Builds greetings.\nlevel: module\n---\n\n## Purpose\n\n{PURPOSE}\n\n## Invariants\n\n- {word} by name. [test: test_greet]\n\n## Start here\n\n- [symbol: greet] builds the text.\n"
    )
}

fn repo() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    fs::write(r.join("stratadoc.toml"), "version = 1\n").unwrap();
    fs::write(r.join("AGENTS.md"), doc("Greets")).unwrap();
    fs::write(r.join("greet.py"), "def greet(name):\n    return name\n").unwrap();
    fs::write(
        r.join("test_greet.py"),
        "def test_greet():\n    assert 1 == 1\n",
    )
    .unwrap();
    dir
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_stratadoc"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn lock_in_current_layer_writes_first_lock() {
    let d = repo();
    let o = run(d.path(), &["lock"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let lock = fs::read_to_string(d.path().join(".stratadoc.lock")).unwrap();
    assert!(lock.contains("version = \"0.1.0\""));
    assert!(out(&o).contains("first lock"));
}

#[test]
fn lock_refuses_surface_change_without_doc_edit() {
    let d = repo();
    assert_eq!(run(d.path(), &["lock"]).status.code(), Some(0));
    fs::write(
        d.path().join("greet.py"),
        "def greet(name, punct):\n    return name\n",
    )
    .unwrap();
    let o = run(d.path(), &["lock", "."]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("lock refused"), "{}", err(&o));
    let o = run(d.path(), &["lock", ".", "--ack", "because"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("cannot be acknowledged"), "{}", err(&o));
}

#[test]
fn lock_accepts_additive_ack_and_doc_edit() {
    let d = repo();
    run(d.path(), &["lock"]);
    fs::write(
        d.path().join("greet.py"),
        "def greet(name):\n    return name\n\ndef bye(name):\n    return name\n",
    )
    .unwrap();
    let o = run(d.path(), &["lock", "--ack", "new helper"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let lock = fs::read_to_string(d.path().join(".stratadoc.lock")).unwrap();
    assert!(lock.contains("[ack]") && lock.contains("new helper"));
    assert!(lock.contains("version = \"0.2.0\""));

    fs::write(d.path().join("AGENTS.md"), doc("Always greets")).unwrap();
    assert_eq!(run(d.path(), &["lock"]).status.code(), Some(0));
    let lock = fs::read_to_string(d.path().join(".stratadoc.lock")).unwrap();
    assert!(lock.contains("version = \"0.2.1\"") && !lock.contains("[ack]"));
}

#[test]
fn lock_all_and_extractor_upgrade_run() {
    let d = repo();
    assert_eq!(run(d.path(), &["lock", "--all"]).status.code(), Some(0));
    let o = run(d.path(), &["lock", "--all", "--extractor-upgrade"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(out(&o).contains("up to date"));
}

#[test]
fn lock_on_a_directory_that_is_not_a_layer_is_a_usage_error() {
    let d = repo();
    fs::create_dir(d.path().join("sub")).unwrap();
    assert_eq!(run(d.path(), &["lock", "sub"]).status.code(), Some(2));
}

#[test]
fn explain_reports_each_state_and_next_step() {
    let d = repo();
    let o = run(d.path(), &["explain", "."]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(out(&o).contains("no lock file yet"));

    run(d.path(), &["lock"]);
    assert!(out(&run(d.path(), &["explain", "."])).contains("nothing to do"));

    fs::write(
        d.path().join("greet.py"),
        "def greet(name):\n    return name\n\ndef bye(name):\n    return name\n",
    )
    .unwrap();
    let text = out(&run(d.path(), &["explain", "."]));
    assert!(text.contains("surface: changed (additive)"), "{text}");
    assert!(text.contains("+ greet: def bye(name)"), "{text}");
    assert!(text.contains("--ack"), "{text}");
    assert!(text.contains("version after lock: 0.2.0"), "{text}");

    fs::write(
        d.path().join("greet.py"),
        "def greet(name, punct):\n    return name\n",
    )
    .unwrap();
    let text = out(&run(d.path(), &["explain", "."]));
    assert!(
        text.contains("(breaking)") && text.contains("cannot be acknowledged"),
        "{text}"
    );
}

#[test]
fn explain_on_a_non_layer_is_a_usage_error() {
    let d = repo();
    fs::create_dir(d.path().join("sub")).unwrap();
    assert_eq!(run(d.path(), &["explain", "sub"]).status.code(), Some(2));
}
