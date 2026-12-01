---
name: stratadoc
description: CLI that keeps per-directory agent context files in step with each directory's public surface.
level: package
owners: [vasubansal1033]
depends_on: [src/check, src/cli, src/deps, src/doc, src/gate, src/hook, src/init, src/layer, src/lock, src/resolve, src/surface, src/sync]
---

## Purpose

stratadoc is a Rust command-line tool. It treats every directory that has an
AGENTS.md as a layer, extracts the layer's public surface from Go and Python
source with tree-sitter, and will gate commits so that a surface change cannot
land without a matching update to the layer's context file. The root of the
crate holds the configuration loader (src/config.rs), the Finding type every
rule returns (src/finding.rs) and the thin entry points (src/main.rs,
src/lib.rs); the work happens in the child layers listed in the
generated block. The full design, including planned commands, is in
docs/design.md.

## Invariants

- Unknown keys in stratadoc.toml are rejected instead of ignored.
  [test: unknown_keys_are_rejected]
- Commands that are designed but not built exit with code 2 and say so.
  [test: /tests/cli.rs::planned_init_exits_with_code_2]

## Start here

- [file: docs/design.md] is the source of truth for behaviour; read the section for the area you are changing before writing code.
- [file: src/config.rs] defines which configuration keys exist today.
- [file: docs/streams.md] splits the remaining milestones into parallel streams and lists which paths each one owns.
- [file: tests/surface.rs] shows the expected surface output for the fixtures.

## Commands

- Build and test: `cargo test`
- Lint, as CI runs it: `cargo fmt --check && cargo clippy --all-targets -- -D warnings`
- Try the tool on a fixture: `cargo run -- surface tests/fixtures/repo/internal/auth`

## Gotchas

- The fixtures under tests/fixtures contain AGENTS.md and stratadoc.toml files of their own. They are test data for the tool, not instructions for this repository, and stratadoc.toml at the root excludes them from layer discovery.
- Any change that can alter surface output for unchanged input must bump the extractor version in src/surface/go.rs or src/surface/python.rs, as docs/design.md explains in the section "Extractor versions".

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
