//! Command-line interface.
//!
//! This module parses arguments, calls into the library modules and formats
//! their results. It holds no rules of its own, so every behaviour it shows can
//! be tested through the library.
//!
//! Exit codes are part of the public interface, because hooks and CI read them:
//! 0 means success, 1 means the check found violations, 2 means a usage or
//! configuration error (including a command that is not implemented yet), and
//! 3 means an internal error.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};

use crate::{config, layer, surface};

#[derive(Parser)]
#[command(
    name = "stratadoc",
    version,
    about = "Keep per-directory context files for coding agents in step with the code."
)]
struct Cli {
    /// Directory to start from when looking for stratadoc.toml. Defaults to
    /// the path given to the command, or the current directory.
    #[arg(long, global = true)]
    root: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

#[derive(Subcommand)]
enum Command {
    /// Print the public surface of the layer at PATH.
    Surface {
        path: PathBuf,
        #[arg(long, value_enum, default_value = "text")]
        format: Format,
    },
    /// List every layer (directory with a context file).
    Layers {
        #[arg(long, value_enum, default_value = "text")]
        format: Format,
    },
    /// [planned] Create stratadoc.toml and stub context files.
    Init,
    /// [planned] Check context files, locks and generated outputs.
    Check,
    /// [planned] Record the current surface and context file in each lock.
    Lock,
    /// [planned] Regenerate generated blocks, the index and agent adapters.
    Sync,
}

pub fn run() -> ExitCode {
    let cli = Cli::parse();
    match dispatch(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(2)
        }
    }
}

fn dispatch(cli: Cli) -> Result<ExitCode> {
    match cli.command {
        Command::Surface { path, format } => {
            let (root, cfg) = config::discover(cli.root.as_deref().unwrap_or(&path))?;
            let dir = path
                .canonicalize()
                .with_context(|| format!("resolving {}", path.display()))?;
            if !dir.starts_with(&root) {
                bail!("{} is outside the root {}", dir.display(), root.display());
            }
            if layer::is_excluded(&root, &dir, &cfg)? {
                bail!(
                    "{} is excluded by layers.exclude in stratadoc.toml",
                    layer::rel_path(&root, &dir)
                );
            }
            if !dir.join(&cfg.context_file).is_file() {
                eprintln!(
                    "note: {} has no {}, so it is not a layer; showing the files it would own",
                    layer::rel_path(&root, &dir),
                    cfg.context_file
                );
            }
            let s = surface::extract_layer(&root, &dir, &cfg)?;
            match format {
                Format::Json => println!("{}", serde_json::to_string_pretty(&s)?),
                Format::Text => print_surface(&s),
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Layers { format } => {
            let (root, cfg) = config::discover(cli.root.as_deref().unwrap_or(Path::new(".")))?;
            let layers = layer::discover(&root, &cfg)?;
            match format {
                Format::Json => println!("{}", serde_json::to_string_pretty(&layers)?),
                Format::Text => layers.iter().for_each(|l| println!("{l}")),
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Init | Command::Check | Command::Lock | Command::Sync => {
            eprintln!(
                "not implemented yet; see docs/design.md, section \"Roadmap\", for when it lands"
            );
            Ok(ExitCode::from(2))
        }
    }
}

fn print_surface(s: &surface::Surface) {
    println!("layer       {}", s.layer);
    println!("hash        {}", s.hash);
    println!("extractors  {}", s.extractors.join(", "));
    println!("files       {}", s.files.len());
    println!("\nexports ({})", s.entries.len());
    for e in &s.entries {
        println!("  {e}");
    }
    println!("\nimports ({})", s.imports.len());
    for i in &s.imports {
        println!("  {i}");
    }
}
