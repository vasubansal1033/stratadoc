//! The `hook install` command (stream H, milestone M4): a git pre-commit
//! hook, or with `--claude`, a Claude Code `Stop` hook. See docs/design.md,
//! sections "Git and CI integration" and "Keeping the agent itself honest".

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

pub struct HookOptions {
    pub claude: bool,
}

/// Present in every script written here, so a rerun may replace it while a
/// hook someone else wrote is left alone.
const MARKER: &str = "# stratadoc-hook";

const GIT_HOOK: &str = "#!/bin/sh\n# stratadoc-hook: installed by `stratadoc hook install`.\nexec stratadoc check --staged\n";

/// Exits 2 (block the stop, show stderr to the agent) only when the check
/// found violations (exit 1). A usage error or a missing binary must not trap
/// the agent, and `stop_hook_active` means the agent already had one retry.
const STOP_HOOK: &str = r#"#!/bin/sh
# stratadoc-hook: installed by `stratadoc hook install --claude`.
input=$(cat)
if printf '%s' "$input" | grep -Eq '"stop_hook_active"[[:space:]]*:[[:space:]]*true'; then
  exit 0
fi
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
out=$(stratadoc check --changed --format agent 2>&1)
if [ "$?" -eq 1 ]; then
  printf '%s\n' "$out" >&2
  exit 2
fi
exit 0
"#;

const STOP_SCRIPT: &str = ".claude/hooks/stratadoc-stop.sh";
const STOP_COMMAND: &str = "\"$CLAUDE_PROJECT_DIR\"/.claude/hooks/stratadoc-stop.sh";

pub fn install(root: &Path, opts: &HookOptions) -> Result<ExitCode> {
    if opts.claude {
        install_claude(root)?;
    } else {
        install_git(root)?;
    }
    Ok(ExitCode::SUCCESS)
}

/// Writes `text` to `path` as an executable script, unless a file there was
/// not written by stratadoc.
fn write_script(path: &Path, text: &str) -> Result<()> {
    if let Ok(existing) = std::fs::read_to_string(path)
        && !existing.contains(MARKER)
    {
        bail!(
            "{} already exists and was not written by stratadoc; merge the hook by hand",
            path.display()
        );
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// Where git will look for the pre-commit hook, honouring `core.hooksPath`
/// and worktrees.
fn git_hook_path(root: &Path) -> Result<PathBuf> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--git-path", "hooks/pre-commit"])
        .output()
        .context("running git")?;
    if !out.status.success() {
        bail!(
            "{} is not a git repository: {}",
            root.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(root.join(String::from_utf8_lossy(&out.stdout).trim()))
}

fn install_git(root: &Path) -> Result<()> {
    let path = git_hook_path(root)?;
    write_script(&path, GIT_HOOK)?;
    println!("installed {}", path.display());
    Ok(())
}

fn install_claude(root: &Path) -> Result<()> {
    write_script(&root.join(STOP_SCRIPT), STOP_HOOK)?;
    let settings = root.join(".claude/settings.json");
    let mut value = match std::fs::read_to_string(&settings) {
        Ok(text) => serde_json::from_str(&text)
            .with_context(|| format!("{} is not valid JSON", settings.display()))?,
        Err(_) => json!({}),
    };
    if add_stop_hook(&mut value)? {
        std::fs::write(&settings, serde_json::to_string_pretty(&value)? + "\n")
            .with_context(|| format!("writing {}", settings.display()))?;
    }
    println!("installed {STOP_SCRIPT} and registered it in .claude/settings.json");
    Ok(())
}

/// Registers the Stop hook in a Claude Code settings value. False when it is
/// already there.
fn add_stop_hook(settings: &mut Value) -> Result<bool> {
    let hooks = settings
        .as_object_mut()
        .context("settings.json must hold a JSON object")?
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .context("\"hooks\" in settings.json must be an object")?;
    let stop = hooks
        .entry("Stop")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .context("\"hooks.Stop\" in settings.json must be an array")?;
    let present = stop.iter().any(|group| {
        group["hooks"]
            .as_array()
            .is_some_and(|hs| hs.iter().any(|h| h["command"] == STOP_COMMAND))
    });
    if present {
        return Ok(false);
    }
    stop.push(json!({"hooks": [{"type": "command", "command": STOP_COMMAND}]}));
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_hook_is_added_once_and_keeps_other_settings() {
        let mut v = json!({"model": "x", "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "other"}]}]}});
        assert!(add_stop_hook(&mut v).unwrap());
        assert!(!add_stop_hook(&mut v).unwrap());
        assert_eq!(v["model"], "x");
        assert_eq!(v["hooks"]["Stop"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn malformed_settings_are_errors() {
        assert!(add_stop_hook(&mut json!([])).is_err());
        assert!(add_stop_hook(&mut json!({"hooks": {"Stop": {}}})).is_err());
    }

    #[test]
    fn foreign_hooks_are_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pre-commit");
        std::fs::write(&path, "#!/bin/sh\necho mine\n").unwrap();
        assert!(write_script(&path, GIT_HOOK).is_err());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "#!/bin/sh\necho mine\n"
        );
        std::fs::write(&path, GIT_HOOK).unwrap();
        assert!(write_script(&path, GIT_HOOK).is_ok());
    }
}
