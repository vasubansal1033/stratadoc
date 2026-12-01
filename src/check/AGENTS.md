---
name: check
description: Runs every rule over the selected layers and reports findings in the requested format.
level: module
owners: [vasubansal1033]
depends_on: [., src/deps, src/doc, src/gate, src/layer, src/resolve, src/surface, src/sync]
---

## Purpose

The check command. It selects layers (all, named, staged or changed), runs
the rules of every other module over them, applies layers.enforce to turn
findings outside enforced layers into warnings, renders the result as text,
JSON, GitHub annotations or agent instructions, and maps it to an exit code.
It owns rule C001 (invalid configuration globs) and L001 (a required
directory without a context file). Cross-layer rules always see every layer,
but only findings for selected layers are reported.

## Invariants

- Exit code is 1 only when an error-severity finding remains after enforce; warnings alone exit 0.
  [test: enforce_turns_errors_into_warnings]
- Layers outside layers.enforce get warnings instead of errors, but C001 is never downgraded.
  [test: enforce_downgrades_outside_globs]
- Narrowing the selection narrows the report, not the rules that need every layer.
  [test: named_layer_narrows_reporting]
- Staged and changed paths map to their nearest owning layer.
  [test: owner_is_nearest_layer]
- Naming a directory that is not a layer is a usage error (exit 2).
  [test: /tests/check.rs::naming_a_directory_that_is_not_a_layer_exits_with_code_2]
- GitHub output is one `::error file=,line=::RULE message` line per finding.
  [test: github_lines]

## Start here

- [symbol: collect] gathers and sorts findings; [symbol: collect_with] lets tests replace the gate and sync rules.
- [symbol: run] renders them and picks the exit code.
- [file: select.rs] maps git paths to layers; [file: rules.rs] holds C001, L001 and enforce; [file: render.rs] holds the four formats.

## Gotchas

- `--staged` runs the transition check against `HEAD`; `--base` overrides it. Untracked files count as changed for `--changed`.

<!-- stratadoc:generated:start -->
### Exports

- `enum Format`
- `field CheckOptions.base: Option<String>`
- `field CheckOptions.changed: bool`
- `field CheckOptions.format: Format`
- `field CheckOptions.layers: Vec<PathBuf>`
- `field CheckOptions.staged: bool`
- `field External.sync_check: fn(&Path, &Config) -> Result<Vec<Finding>>`
- `field External.transition_check: TransitionFn`
- `field External.tree_check: fn(&Path, &Config, &str, &ContextFile, &Surface) -> Result<Vec<Finding>>`
- `fn collect(root: &Path, cfg: &Config, opts: &CheckOptions) -> Result<Vec<Finding>>`
- `fn collect_with(root: &Path, cfg: &Config, opts: &CheckOptions, ext: &External) -> Result<Vec<Finding>>`
- `fn run(root: &Path, cfg: &Config, opts: &CheckOptions) -> Result<ExitCode>`
- `render: fn agent(cfg: &Config, findings: &[Finding]) -> String`
- `render: fn counts(findings: &[Finding]) -> (usize, usize)`
- `render: fn github(cfg: &Config, findings: &[Finding]) -> String`
- `render: fn json(findings: &[Finding]) -> Result<String>`
- `render: fn render(format: Format, cfg: &Config, findings: &[Finding]) -> Result<String>`
- `render: fn text(findings: &[Finding]) -> String`
- `rules: fn apply_enforce(cfg: &Config, findings: &mut [Finding])`
- `rules: fn config_findings(cfg: &Config) -> Vec<Finding>`
- `rules: fn missing_layers(root: &Path, cfg: &Config, layers: &[String]) -> Result<Vec<Finding>>`
- `select: fn changed_files(root: &Path) -> Result<Vec<String>>`
- `select: fn layers_of(layers: &[String], files: &[String]) -> BTreeSet<String>`
- `select: fn name_of(root: &Path, given: &Path) -> Result<String>`
- `select: fn owner<'a>(layers: &'a [String], file: &str) -> Option<&'a String>`
- `select: fn staged_files(root: &Path) -> Result<Vec<String>>`
- `struct CheckOptions`
- `struct External`
- `variant Format.Agent`
- `variant Format.Github`
- `variant Format.Json`
- `variant Format.Text`

### Dependencies

- `.`
- `src/deps`
- `src/doc`
- `src/gate`
- `src/layer`
- `src/resolve`
- `src/surface`
- `src/sync`

### Child layers

_None._
<!-- stratadoc:generated:end -->
