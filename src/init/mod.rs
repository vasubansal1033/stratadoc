//! The `init` command (stream H, milestone M4): writes `stratadoc.toml` and
//! stub context files, adopting existing ones under a "Notes" heading. See
//! docs/design.md, section "Adopting it in an existing repository".

use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, Result};
use globset::{Glob, GlobSetBuilder};
use ignore::WalkBuilder;
use ignore::overrides::OverrideBuilder;

use crate::config::{CONFIG_FILE, Config};
use crate::doc::{self, STUB_MARKER};
use crate::layer;

/// Directories that conventionally hold layers, offered as `layers.require`
/// when they contain source code.
const REQUIRE_CANDIDATES: [&str; 3] = ["internal", "pkg", "src"];

const SOURCE_EXTENSIONS: [&str; 3] = ["go", "py", "rs"];

pub fn run(root: &Path, cfg: &Config) -> Result<ExitCode> {
    let scan = scan(root, cfg)?;
    let mut cfg = cfg.clone();
    let config_path = root.join(CONFIG_FILE);
    if config_path.exists() {
        println!("kept {CONFIG_FILE}");
    } else {
        let text = render_config(&scan);
        std::fs::write(&config_path, &text).with_context(|| format!("writing {CONFIG_FILE}"))?;
        cfg = Config::parse(&text)?;
        println!("wrote {CONFIG_FILE}");
    }

    let existing = layer::discover(root, &cfg)?;
    let required = required_dirs(root, &cfg)?;
    let mut all: BTreeSet<String> = existing.iter().cloned().collect();
    all.extend(required.iter().cloned());

    let mut names = BTreeSet::new();
    let mut adopt = Vec::new();
    for dir in &existing {
        let path = root.join(dir).join(&cfg.context_file);
        let file = doc::load(&path)?;
        match file.frontmatter {
            Some(f) => {
                names.insert(f.name);
            }
            None if file.text.starts_with("---") => eprintln!(
                "warning: {dir}/{} has frontmatter that does not parse; left as it is",
                cfg.context_file
            ),
            None => adopt.push((dir.clone(), file.text)),
        }
    }

    let mut changed = false;
    for (dir, text) in adopt {
        let name = unique_name(&dir, &mut names);
        let body = adopted(&name, level_of(&dir, &all), &dir, &text);
        write_context(root, &cfg, &dir, &body)?;
        println!("adopted {dir}/{}", cfg.context_file);
        changed = true;
    }
    for dir in required.iter().filter(|d| !existing.contains(d)) {
        let name = unique_name(dir, &mut names);
        write_context(root, &cfg, dir, &stub(&name, level_of(dir, &all), dir))?;
        println!("created {dir}/{}", cfg.context_file);
        changed = true;
    }
    if !changed {
        println!("no context files to create or adopt");
    }
    Ok(ExitCode::SUCCESS)
}

fn write_context(root: &Path, cfg: &Config, dir: &str, text: &str) -> Result<()> {
    let path = root.join(dir).join(&cfg.context_file);
    std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))
}

/// What the repository holds, as far as `init` needs to know.
#[derive(Default)]
struct Scan {
    /// Directories (relative to the root, `/`-separated) that contain source
    /// files at any depth.
    source_dirs: BTreeSet<String>,
    has_source: bool,
    python_under_src: bool,
}

fn walker(root: &Path, cfg: &Config) -> Result<WalkBuilder> {
    let mut overrides = OverrideBuilder::new(root);
    for glob in &cfg.layers.exclude {
        overrides
            .add(&format!("!{glob}"))
            .with_context(|| format!("invalid exclude glob {glob:?}"))?;
    }
    let mut builder = WalkBuilder::new(root);
    builder
        .overrides(overrides.build()?)
        .hidden(true)
        .require_git(false);
    Ok(builder)
}

fn scan(root: &Path, cfg: &Config) -> Result<Scan> {
    let mut scan = Scan::default();
    for entry in walker(root, cfg)?.build() {
        let entry = entry?;
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str());
        if !entry.file_type().is_some_and(|t| t.is_file())
            || !ext.is_some_and(|e| SOURCE_EXTENSIONS.contains(&e))
        {
            continue;
        }
        scan.has_source = true;
        let rel = layer::rel_path(root, path);
        scan.python_under_src |= ext == Some("py") && rel.starts_with("src/");
        let mut dir = rel.as_str();
        while let Some((parent, _)) = dir.rsplit_once('/') {
            scan.source_dirs.insert(parent.to_string());
            dir = parent;
        }
    }
    Ok(scan)
}

fn render_config(scan: &Scan) -> String {
    let mut out = String::from(
        "# Written by `stratadoc init`. See docs/design.md, section \"Configuration\".\nversion = 1\n",
    );
    let require: Vec<String> = REQUIRE_CANDIDATES
        .iter()
        .filter(|c| {
            scan.source_dirs
                .iter()
                .any(|d| d.starts_with(&format!("{c}/")))
        })
        .map(|c| format!("\"{c}/*\""))
        .collect();
    out.push_str("\n[layers]\n");
    if !require.is_empty() {
        out.push_str(&format!("require = [{}]\n", require.join(", ")));
    }
    if scan.has_source {
        out.push_str(
            "# Empty, so every finding is a warning. Add a layer's path here once it is locked.\nenforce = []\n",
        );
    }
    if scan.python_under_src {
        out.push_str("\n[languages.python]\nsource_roots = [\"src\"]\n");
    }
    out
}

/// Directories matching `layers.require`, relative to the root.
fn required_dirs(root: &Path, cfg: &Config) -> Result<Vec<String>> {
    if cfg.layers.require.is_empty() {
        return Ok(Vec::new());
    }
    let mut set = GlobSetBuilder::new();
    for g in &cfg.layers.require {
        set.add(Glob::new(g).with_context(|| format!("invalid glob {g:?} in layers.require"))?);
    }
    let set = set.build()?;
    let mut dirs = Vec::new();
    for entry in walker(root, cfg)?.build() {
        let entry = entry?;
        if entry.file_type().is_some_and(|t| t.is_dir()) && entry.path() != root {
            let rel = layer::rel_path(root, entry.path());
            if set.is_match(&rel) {
                dirs.push(rel);
            }
        }
    }
    dirs.sort();
    Ok(dirs)
}

/// Package-level unless another layer sits above the directory.
fn level_of(dir: &str, layers: &BTreeSet<String>) -> &'static str {
    let nested = dir != "."
        && (layers.contains(".")
            || dir
                .match_indices('/')
                .any(|(i, _)| layers.contains(&dir[..i])));
    if nested { "module" } else { "package" }
}

/// A frontmatter name for the layer at `dir`: lower-case letters, digits and
/// hyphens, at most 64 characters, unique among `taken` (which it extends).
fn unique_name(dir: &str, taken: &mut BTreeSet<String>) -> String {
    let mut base = String::new();
    for c in dir.chars() {
        match c.to_ascii_lowercase() {
            c if c.is_ascii_lowercase() || c.is_ascii_digit() => base.push(c),
            _ if !base.ends_with('-') => base.push('-'),
            _ => {}
        }
    }
    let base = base.trim_matches('-');
    let base = if base.is_empty() { "root" } else { base };
    let mut base: String = base.chars().take(60).collect();
    base = base.trim_end_matches('-').to_string();
    let mut name = base.clone();
    let mut n = 2;
    while !taken.insert(name.clone()) {
        name = format!("{base}-{n}");
        n += 1;
    }
    name
}

fn frontmatter(name: &str, level: &str, dir: &str) -> String {
    format!(
        "---\nname: {name}\ndescription: Describe what {dir} does in one sentence.\n# {STUB_MARKER}\nlevel: {level}\n---\n\n"
    )
}

fn stub_sections(level: &str) -> String {
    let mut out = format!(
        "## Purpose\n\n{STUB_MARKER}\nReplace this with 20 to 120 words on what this layer owns, what it leaves to others and how it fits in.\n\n"
    );
    if level == "package" {
        out.push_str(&format!(
            "## Invariants\n\n{STUB_MARKER}\nReplace this with a list of guarantees the code keeps, each ending in a `[test: Name]` reference.\n\n"
        ));
    }
    out.push_str(&format!(
        "## Start here\n\n{STUB_MARKER}\nReplace this with a list of the files and symbols to read first, each as `[file: path]` or `[symbol: Name]`.\n"
    ));
    out
}

fn stub(name: &str, level: &str, dir: &str) -> String {
    format!("{}{}", frontmatter(name, level, dir), stub_sections(level))
}

/// An existing context file without frontmatter, kept whole under "Notes".
/// Its headings move down two levels so they do not count as sections.
fn adopted(name: &str, level: &str, dir: &str, original: &str) -> String {
    let mut out = format!(
        "{}{}\n## Notes\n\n",
        frontmatter(name, level, dir),
        stub_sections(level)
    );
    let mut fence: Option<&str> = None;
    for line in original.trim_end().lines() {
        let trimmed = line.trim_start();
        let marker = if trimmed.starts_with("```") {
            Some("```")
        } else if trimmed.starts_with("~~~") {
            Some("~~~")
        } else {
            None
        };
        if let Some(m) = marker {
            fence = match fence {
                None => Some(m),
                Some(open) if open == m => None,
                other => other,
            };
        }
        let hashes = line.bytes().take_while(|&b| b == b'#').count();
        if fence.is_none()
            && marker.is_none()
            && (1..=6).contains(&hashes)
            && line[hashes..].starts_with(' ')
        {
            out.push_str(&"#".repeat((hashes + 2).min(6)));
            out.push_str(&line[hashes..]);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_slugs_and_unique() {
        let mut taken = BTreeSet::new();
        assert_eq!(
            unique_name("internal/Auth_v2", &mut taken),
            "internal-auth-v2"
        );
        assert_eq!(
            unique_name("internal/auth/v2", &mut taken),
            "internal-auth-v2-2"
        );
        assert_eq!(unique_name(".", &mut taken), "root");
        let long = unique_name(&"a/".repeat(60), &mut taken);
        assert!(long.len() <= 64 && !long.ends_with('-'));
    }

    #[test]
    fn stub_parses_and_trips_f004_only_by_marker() {
        let text = stub("internal-auth", "package", "internal/auth");
        let file = doc::parse(&text);
        assert_eq!(file.frontmatter.as_ref().unwrap().name, "internal-auth");
        assert!(file.section("Invariants").is_some());
        assert!(text.matches(STUB_MARKER).count() >= 4);
        let module = stub("a-b", "module", "a/b");
        assert!(doc::parse(&module).section("Invariants").is_none());
    }

    #[test]
    fn adoption_keeps_every_line_and_demotes_headings() {
        let original = "# Auth\n\nSome notes.\n\n## Setup\n\n```sh\n# not a heading\n```\n";
        let text = adopted("auth", "package", "auth", original);
        let file = doc::parse(&text);
        let heads: Vec<_> = file.sections.iter().map(|s| s.heading.as_str()).collect();
        assert_eq!(heads, ["Purpose", "Invariants", "Start here", "Notes"]);
        let notes = &file.section("Notes").unwrap().body;
        assert!(notes.contains("### Auth"));
        assert!(notes.contains("#### Setup"));
        assert!(notes.contains("\n# not a heading\n"));
        assert!(notes.contains("Some notes."));
    }

    #[test]
    fn levels_follow_the_layers_above() {
        let layers: BTreeSet<String> = ["src", "src/a"].iter().map(|s| s.to_string()).collect();
        assert_eq!(level_of("src", &layers), "package");
        assert_eq!(level_of("src/a", &layers), "module");
        assert_eq!(level_of("src/a/b", &layers), "module");
        assert_eq!(level_of("pkg/x", &layers), "package");
    }

    #[test]
    fn config_enforce_is_empty_only_with_source() {
        let empty = render_config(&Scan::default());
        assert!(!empty.contains("enforce"));
        let mut scan = Scan {
            has_source: true,
            ..Scan::default()
        };
        scan.source_dirs.insert("src/a".to_string());
        let text = render_config(&scan);
        assert!(text.contains("require = [\"src/*\"]"));
        let cfg = Config::parse(&text).unwrap();
        assert_eq!(cfg.layers.enforce, Some(vec![]));
    }
}
