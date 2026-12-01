//! Layer selection: all layers, named layers, or layers owning staged or
//! changed files. This and the transition check are the only places that run
//! git.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::layer;

fn git_lines(root: &Path, args: &[&str]) -> Result<Vec<String>> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .context("running git")?;
    if !out.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect())
}

/// Paths (relative to the root) with staged changes.
pub fn staged_files(root: &Path) -> Result<Vec<String>> {
    git_lines(
        root,
        &["diff", "--cached", "--name-only", "--no-renames", "-z"],
    )
    .map(split_nul)
}

/// Paths changed against `HEAD`, staged or not, plus untracked files.
pub fn changed_files(root: &Path) -> Result<Vec<String>> {
    let mut files = split_nul(git_lines(
        root,
        &["diff", "HEAD", "--name-only", "--no-renames", "-z"],
    )?);
    files.extend(split_nul(git_lines(
        root,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?));
    files.sort();
    files.dedup();
    Ok(files)
}

fn split_nul(lines: Vec<String>) -> Vec<String> {
    lines
        .join("\n")
        .split('\0')
        .map(|s| s.trim_matches('\n').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// The nearest layer above `file` (a root-relative path), if any.
pub fn owner<'a>(layers: &'a [String], file: &str) -> Option<&'a String> {
    layers
        .iter()
        .filter(|l| {
            l.as_str() == "."
                || file
                    .strip_prefix(l.as_str())
                    .is_some_and(|r| r.starts_with('/'))
        })
        .max_by_key(|l| if l.as_str() == "." { 0 } else { l.len() })
}

/// Layers owning at least one of `files`.
pub fn layers_of(layers: &[String], files: &[String]) -> BTreeSet<String> {
    files
        .iter()
        .filter_map(|f| owner(layers, f).cloned())
        .collect()
}

/// Turns a user-given path into a root-relative layer name.
pub fn name_of(root: &Path, given: &Path) -> Result<String> {
    let abs = if given.is_absolute() {
        given.to_path_buf()
    } else {
        let cwd = std::env::current_dir().context("reading current directory")?;
        let from_cwd = cwd.join(given);
        if from_cwd.exists() {
            from_cwd
        } else {
            root.join(given)
        }
    };
    let abs: PathBuf = abs
        .canonicalize()
        .with_context(|| format!("resolving {}", given.display()))?;
    let root = root.canonicalize()?;
    if !abs.starts_with(&root) {
        bail!("{} is outside the root {}", given.display(), root.display());
    }
    Ok(layer::rel_path(&root, &abs))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layers() -> Vec<String> {
        [".", "src", "src/check", "srcx"].map(String::from).to_vec()
    }

    #[test]
    fn owner_is_nearest_layer() {
        let l = layers();
        assert_eq!(owner(&l, "src/check/mod.rs").unwrap(), "src/check");
        assert_eq!(owner(&l, "src/lib.rs").unwrap(), "src");
        assert_eq!(owner(&l, "srcx/a.rs").unwrap(), "srcx");
        assert_eq!(owner(&l, "README.md").unwrap(), ".");
    }

    #[test]
    fn no_root_layer_means_unowned() {
        let l = vec!["src".to_string()];
        assert!(owner(&l, "README.md").is_none());
    }

    #[test]
    fn layers_of_dedups() {
        let l = layers();
        let files = ["src/a.rs", "src/b.rs", "src/check/x.rs"].map(String::from);
        let got: Vec<_> = layers_of(&l, &files).into_iter().collect();
        assert_eq!(got, ["src", "src/check"]);
    }

    #[test]
    fn nul_split_keeps_odd_names() {
        let got = split_nul(vec!["a b.rs\0c.rs\0".to_string()]);
        assert_eq!(got, ["a b.rs", "c.rs"]);
    }

    fn git(root: &Path, args: &[&str]) {
        let st = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .status()
            .unwrap();
        assert!(st.success(), "{args:?}");
    }

    #[test]
    fn staged_and_changed_files_come_from_git() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        git(r, &["init", "-q"]);
        std::fs::write(r.join("a.txt"), "1").unwrap();
        std::fs::write(r.join("b.txt"), "1").unwrap();
        git(r, &["add", "."]);
        git(r, &["commit", "-q", "-m", "init"]);
        std::fs::write(r.join("a.txt"), "2").unwrap();
        git(r, &["add", "a.txt"]);
        std::fs::write(r.join("b.txt"), "2").unwrap();
        std::fs::write(r.join("new file.txt"), "x").unwrap();
        assert_eq!(staged_files(r).unwrap(), ["a.txt"]);
        assert_eq!(
            changed_files(r).unwrap(),
            ["a.txt", "b.txt", "new file.txt"]
        );
    }
}
