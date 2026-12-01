//! The `hook install` command (stream H, milestone M4): a git pre-commit
//! hook, or with `--claude`, a Claude Code `Stop` hook. See docs/design.md,
//! sections "Git and CI integration" and "Keeping the agent itself honest".

use std::path::Path;
use std::process::ExitCode;

use anyhow::{Result, bail};

pub struct HookOptions {
    pub claude: bool,
}

pub fn install(root: &Path, opts: &HookOptions) -> Result<ExitCode> {
    let _ = (root, opts);
    bail!("not implemented yet; see docs/design.md, section \"Roadmap\", for when it lands")
}
