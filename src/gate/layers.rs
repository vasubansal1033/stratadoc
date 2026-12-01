//! Mapping command-line layer arguments to layer paths relative to the root.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::config::Config;
use crate::layer;

/// A directory argument (relative to the current directory) as a layer path
/// relative to `root`. Fails when the directory is not a layer.
pub(super) fn one(root: &Path, cfg: &Config, arg: &Path) -> Result<String> {
    let cwd = std::env::current_dir().context("reading the current directory")?;
    let abs = if arg.is_absolute() {
        arg.to_path_buf()
    } else {
        cwd.join(arg)
    };
    let abs = abs
        .canonicalize()
        .with_context(|| format!("no such directory: {}", arg.display()))?;
    let root = root.canonicalize()?;
    if !abs.starts_with(&root) {
        bail!("{} is outside the repository root", arg.display());
    }
    if !abs.join(&cfg.context_file).is_file() {
        bail!("{} is not a layer: no {}", arg.display(), cfg.context_file);
    }
    Ok(layer::rel_path(&root, &abs))
}

/// The layers a `lock` invocation names: all of them, the ones listed, or the
/// layer containing the current directory.
pub(super) fn select(
    root: &Path,
    cfg: &Config,
    args: &[PathBuf],
    all: bool,
) -> Result<Vec<String>> {
    if all {
        return layer::discover(root, cfg);
    }
    if !args.is_empty() {
        return args.iter().map(|a| one(root, cfg, a)).collect();
    }
    let root = root.canonicalize()?;
    let mut dir = std::env::current_dir()?.canonicalize()?;
    loop {
        if dir.join(&cfg.context_file).is_file() {
            return Ok(vec![layer::rel_path(&root, &dir)]);
        }
        if dir == root || !dir.pop() || !dir.starts_with(&root) {
            bail!("no layer contains the current directory; name one or pass --all");
        }
    }
}
