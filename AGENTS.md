---
name: stratadoc
description: CLI that keeps per-directory agent context files in step with each directory's public surface.
level: package
owners: [vasubansal1033]
depends_on: []
---

## Purpose

stratadoc is a Rust command-line tool. It treats every directory that has an
AGENTS.md as a layer, extracts the layer's public surface from Go, Python and
Rust source with tree-sitter, and gates commits so that a surface change cannot
land without a matching update to the layer's context file. It gates its own
source the same way. The root of the
crate holds the configuration loader (src/config.rs), the Finding type every
rule returns (src/finding.rs) and the thin entry points (src/main.rs,
src/lib.rs); the work happens in the child layers listed in the
generated block. The full design is in docs/design.md.

## Invariants

- Unknown keys in stratadoc.toml are rejected instead of ignored.
  [test: unknown_keys_are_rejected]

## Start here

- [file: docs/design.md] is the source of truth for behaviour; read the section for the area you are changing before writing code.
- [file: src/config.rs] defines which configuration keys exist today.
- [file: docs/streams.md] records how milestones M1 to M4 were split into parallel streams.
- [file: tests/surface.rs] shows the expected surface output for the fixtures.

## Commands

- Build and test: `cargo test`
- Lint, as CI runs it: `cargo fmt --check && cargo clippy --all-targets -- -D warnings`
- Try the tool on a fixture: `cargo run -- surface tests/fixtures/repo/internal/auth`

## Gotchas

- The fixtures under tests/fixtures contain AGENTS.md and stratadoc.toml files of their own. They are test data for the tool, not instructions for this repository, and stratadoc.toml at the root excludes them from layer discovery.
- Any change that can alter surface output for unchanged input must bump the extractor version in src/surface/go.rs or src/surface/python.rs, as docs/design.md explains in the section "Extractor versions".

<!-- stratadoc:generated:start -->
### Exports

- `src::config: const CONFIG_FILE: &str`
- `src::config: enum ChangeClass`
- `src::config: enum RuleLevel`
- `src::config: enum SkillsOutput`
- `src::config: field Config.context_file: String`
- `src::config: field Config.languages: LanguagesConfig`
- `src::config: field Config.layers: LayersConfig`
- `src::config: field Config.outputs: OutputsConfig`
- `src::config: field Config.rules: RulesConfig`
- `src::config: field Config.version: u32`
- `src::config: field LanguagesConfig.python: PythonConfig`
- `src::config: field LayersConfig.enforce: Option<Vec<String>>`
- `src::config: field LayersConfig.exclude: Vec<String>`
- `src::config: field LayersConfig.require: Vec<String>`
- `src::config: field OutputsConfig.claude_md: bool`
- `src::config: field OutputsConfig.index: String`
- `src::config: field OutputsConfig.mirror: Option<String>`
- `src::config: field OutputsConfig.skills: SkillsOutput`
- `src::config: field PythonConfig.source_roots: Vec<String>`
- `src::config: field RulesConfig.ack_allowed: Vec<ChangeClass>`
- `src::config: field RulesConfig.allow_cycles: bool`
- `src::config: field RulesConfig.description_banned_prefixes: Vec<String>`
- `src::config: field RulesConfig.description_max_chars: usize`
- `src::config: field RulesConfig.duplicate_paragraphs: RuleLevel`
- `src::config: field RulesConfig.invariant_test_drift: bool`
- `src::config: field RulesConfig.purpose_words: [usize; 2]`
- `src::config: fn Config.parse(text: &str) -> Result<Config>`
- `src::config: fn discover(start: &Path) -> Result<(PathBuf, Config)>`
- `src::config: struct Config`
- `src::config: struct LanguagesConfig`
- `src::config: struct LayersConfig`
- `src::config: struct OutputsConfig`
- `src::config: struct PythonConfig`
- `src::config: struct RulesConfig`
- `src::config: variant ChangeClass.Additive`
- `src::config: variant ChangeClass.Breaking`
- `src::config: variant ChangeClass.Doc`
- `src::config: variant RuleLevel.Error`
- `src::config: variant RuleLevel.Off`
- `src::config: variant RuleLevel.Warn`
- … and 17 more; see `.stratadoc.lock`

### Dependencies

_None._

### Child layers

- `src/check` — Runs every rule over the selected layers and reports findings in the requested format.
- `src/cli` — Parses arguments, calls the library and formats results; owns the exit code contract.
- `src/deps` — Resolves each layer's imports to other layers and enforces the declared dependencies.
- `src/doc` — Parses context files into frontmatter, sections and references, and applies the structural rules.
- `src/gate` — Compares surfaces and context files with their locks and records new locks.
- `src/hook` — Installs the git pre-commit hook and the Claude Code Stop hook that run the check.
- `src/init` — Creates stratadoc.toml and stub context files, adopting existing ones without losing text.
- `src/layer` — Finds layers and decides which files each layer owns, in a stable order.
- `src/lock` — Reads and writes lock files, diffs surfaces and classifies changes into semver bumps.
- `src/resolve` — Resolves file, symbol and test references in context files and hashes referenced test bodies.
- `src/surface` — Extracts each layer's public surface from Go, Python and Rust with tree-sitter and hashes it.
- `src/sync` — Writes generated blocks, the root index, the mirror and agent adapters from the code.
<!-- stratadoc:generated:end -->
