//! The `init` command (stream H, milestone M4): writes `stratadoc.toml` and
//! stub context files, adopting existing ones under a "Notes" heading. See
//! docs/design.md, section "Adopting it in an existing repository".

use std::path::Path;
use std::process::ExitCode;

use anyhow::{Result, bail};

use crate::config::Config;

pub fn run(root: &Path, cfg: &Config) -> Result<ExitCode> {
    let _ = (root, cfg);
    bail!("not implemented yet; see docs/design.md, section \"Roadmap\", for when it lands")
}
