//! End-to-end tests of `stratadoc hook install` and the Stop hook script.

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

fn git_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir.path())
        .args(["init", "-q"])
        .status()
        .unwrap()
        .success();
    assert!(ok);
    dir
}

#[test]
fn git_hook_runs_check_staged() {
    let dir = git_repo();
    let out = stratadoc(dir.path(), &["hook", "install"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let hook = dir.path().join(".git/hooks/pre-commit");
    let text = fs::read_to_string(&hook).unwrap();
    assert!(text.contains("stratadoc check --staged"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_ne!(fs::metadata(&hook).unwrap().permissions().mode() & 0o111, 0);
    }
}

#[test]
fn git_hook_leaves_foreign_hook_alone() {
    let dir = git_repo();
    let hook = dir.path().join(".git/hooks/pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "#!/bin/sh\necho mine\n").unwrap();
    let out = stratadoc(dir.path(), &["hook", "install"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(fs::read_to_string(&hook).unwrap(), "#!/bin/sh\necho mine\n");
}

#[test]
fn git_hook_install_is_repeatable() {
    let dir = git_repo();
    assert!(stratadoc(dir.path(), &["hook", "install"]).status.success());
    assert!(stratadoc(dir.path(), &["hook", "install"]).status.success());
}

#[test]
fn claude_hook_registers_stop_script_once() {
    let dir = git_repo();
    for _ in 0..2 {
        assert!(
            stratadoc(dir.path(), &["hook", "install", "--claude"])
                .status
                .success()
        );
    }
    let settings: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(dir.path().join(".claude/settings.json")).unwrap(),
    )
    .unwrap();
    let stop = settings["hooks"]["Stop"].as_array().unwrap();
    assert_eq!(stop.len(), 1);
    assert!(dir.path().join(".claude/hooks/stratadoc-stop.sh").is_file());
}

#[cfg(unix)]
mod stop_script {
    use super::*;
    use std::io::Write;
    use std::process::Stdio;

    /// Runs the installed Stop script with a fake `stratadoc` on PATH that
    /// prints "agent text" and exits with `check_status`.
    fn run_stop(check_status: i32, input: &str) -> (i32, String) {
        let dir = git_repo();
        assert!(
            stratadoc(dir.path(), &["hook", "install", "--claude"])
                .status
                .success()
        );
        let bin = dir.path().join("bin");
        fs::create_dir(&bin).unwrap();
        let fake = bin.join("stratadoc");
        fs::write(
            &fake,
            format!("#!/bin/sh\necho agent text\nexit {check_status}\n"),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
        let mut child = Command::new(dir.path().join(".claude/hooks/stratadoc-stop.sh"))
            .env("PATH", path)
            .env("CLAUDE_PROJECT_DIR", dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    #[test]
    fn violations_block_the_stop_and_reach_the_agent() {
        let (code, stderr) = run_stop(1, r#"{"stop_hook_active": false}"#);
        assert_eq!(code, 2);
        assert!(stderr.contains("agent text"));
    }

    #[test]
    fn active_stop_hook_never_blocks_again() {
        assert_eq!(run_stop(1, r#"{"stop_hook_active":true}"#).0, 0);
    }

    #[test]
    fn clean_check_and_errors_do_not_block() {
        assert_eq!(run_stop(0, "{}").0, 0);
        assert_eq!(run_stop(2, "{}").0, 0);
    }
}
