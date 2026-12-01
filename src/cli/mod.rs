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

use crate::{check, config, gate, hook, init, layer, surface, sync};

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

#[derive(Clone, Copy, ValueEnum)]
enum CheckFormat {
    Text,
    Json,
    Github,
    Agent,
}

impl From<CheckFormat> for check::Format {
    fn from(f: CheckFormat) -> Self {
        match f {
            CheckFormat::Text => check::Format::Text,
            CheckFormat::Json => check::Format::Json,
            CheckFormat::Github => check::Format::Github,
            CheckFormat::Agent => check::Format::Agent,
        }
    }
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
    /// Create stratadoc.toml and stub context files.
    Init,
    /// Check context files, locks and generated outputs.
    Check {
        /// Layer directories to check; all layers when omitted.
        layers: Vec<PathBuf>,
        /// Only layers with staged changes, compared against HEAD.
        #[arg(long, conflicts_with = "changed")]
        staged: bool,
        /// Only layers with changes against HEAD, staged or not.
        #[arg(long)]
        changed: bool,
        /// Add the transition check against this revision.
        #[arg(long)]
        base: Option<String>,
        #[arg(long, value_enum, default_value = "text")]
        format: CheckFormat,
    },
    /// Record the current surface and context file in each lock.
    Lock {
        layers: Vec<PathBuf>,
        #[arg(long, conflicts_with = "layers")]
        all: bool,
        /// Accept a surface change without a context file edit.
        #[arg(long)]
        ack: Option<String>,
        /// Re-record locks written by an older extractor version.
        #[arg(long)]
        extractor_upgrade: bool,
    },
    /// Regenerate generated blocks, the index and agent adapters.
    Sync,
    /// Show the surface diff against the lock and what to do next.
    Explain { layer: PathBuf },
    /// Install git or Claude Code hooks.
    Hook {
        #[command(subcommand)]
        command: HookCommand,
    },
}

#[derive(Subcommand)]
enum HookCommand {
    /// Install the git pre-commit hook, or the Claude Code Stop hook.
    Install {
        #[arg(long)]
        claude: bool,
    },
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
    let root_arg = cli.root.clone();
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
        Command::Init => {
            let (root, cfg) = discover_cwd(root_arg.as_deref())?;
            init::run(&root, &cfg)
        }
        Command::Check {
            layers,
            staged,
            changed,
            base,
            format,
        } => {
            let (root, cfg) = discover_cwd(root_arg.as_deref())?;
            let opts = check::CheckOptions {
                staged,
                changed,
                base,
                format: format.into(),
                layers,
            };
            check::run(&root, &cfg, &opts)
        }
        Command::Lock {
            layers,
            all,
            ack,
            extractor_upgrade,
        } => {
            let (root, cfg) = discover_cwd(root_arg.as_deref())?;
            let opts = gate::LockOptions {
                layers,
                all,
                ack,
                extractor_upgrade,
            };
            gate::lock(&root, &cfg, &opts)
        }
        Command::Sync => {
            let (root, cfg) = discover_cwd(root_arg.as_deref())?;
            sync::run(&root, &cfg)
        }
        Command::Explain { layer } => {
            let (root, cfg) = discover_cwd(root_arg.as_deref())?;
            gate::explain(&root, &cfg, &layer)
        }
        Command::Hook {
            command: HookCommand::Install { claude },
        } => {
            let (root, _) = discover_cwd(root_arg.as_deref())?;
            hook::install(&root, &hook::HookOptions { claude })
        }
    }
}

/// Root discovery for commands that act on the whole repository: from
/// `--root` when given, otherwise from the current directory.
fn discover_cwd(root: Option<&Path>) -> Result<(PathBuf, config::Config)> {
    config::discover(root.unwrap_or(Path::new(".")))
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
