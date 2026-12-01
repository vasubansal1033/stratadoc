---
name: sync
description: Writes generated blocks, the root index, the mirror and agent adapters from the code.
level: module
owners: [vasubansal1033]
depends_on: [., src/deps, src/doc, src/layer, src/lock, src/surface]
---

## Purpose

Computes everything stratadoc generates from the tree: the Markdown block at
the end of each context file (exports, resolved dependencies, child layers),
the root index, the symlink mirror, CLAUDE.md adapters and package-level
skills. `expected` is the single source of truth; `run` writes those outputs
and `check` reports F005 when a generated block drifts and O001 when an
adapter, the index or the mirror does.

## Invariants

- A generated block lists exports (capped at 40 with a lock pointer), resolved dependencies and child layers, in that order.
  [test: generated_block_lists_exports_deps_and_children]
  [test: generated_block_caps_exports_at_40]
- `expected` is sorted and byte-for-byte repeatable, and only package-level layers get skills.
  [test: expected_is_sorted_and_repeatable]
  [test: skills_only_for_package_level]
- After `run`, `check` is clean; a stale block is F005 and a stale adapter or index is O001.
  [test: run_writes_outputs_and_check_is_clean]
  [test: check_reports_f005_and_o001]
- On Unix the mirror symlink resolves to the real context file.
  [test: mirror_symlinks_point_at_context_files]
- `stratadoc sync` rewrites blocks, index, adapters and skills and is idempotent.
  [test: /tests/sync.rs::sync_rewrites_generated_block_index_adapters_and_skills]
  [test: /tests/sync.rs::sync_is_idempotent]

## Start here

- [symbol: expected] lists every output with its contents.
- [symbol: generated_block] renders one layer's block.
- [symbol: check] applies F005 and O001.
- [symbol: run] writes the outputs.
- [file: block.rs] builds the generated block; [file: outputs.rs] builds the rest.

## Gotchas

- Mirror tests are `#[cfg(unix)]`. On Windows without symlink support, `run` skips the mirror with a warning and `check` does not report O001 for those links.

<!-- stratadoc:generated:start -->
### Exports

- `enum Output`
- `fn check(root: &Path, cfg: &Config) -> Result<Vec<Finding>>`
- `fn expected(root: &Path, cfg: &Config) -> Result<Vec<Output>>`
- `fn generated_block(root: &Path, cfg: &Config, layers: &[String], layer: &str) -> Result<String>`
- `fn run(root: &Path, cfg: &Config) -> Result<ExitCode>`
- `variant Output.File { path: String, contents: String }`
- `variant Output.Symlink { path: String, target: String }`

### Dependencies

- `.`
- `src/deps`
- `src/doc`
- `src/layer`
- `src/lock`
- `src/surface`

### Child layers

_None._
<!-- stratadoc:generated:end -->
