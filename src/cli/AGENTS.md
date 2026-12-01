---
name: cli
description: Parses arguments, calls the library and formats results; owns the exit code contract.
level: module
owners: [vasubansal1033]
depends_on: [., src/check, src/gate, src/hook, src/init, src/layer, src/surface, src/sync]
---

## Purpose

The command-line front end, built with clap. It resolves the repository root,
calls into the library modules and prints their results as text or JSON. It
holds no rules of its own, so behaviour is tested through the library and only
the exit codes and output shapes are tested here.

## Invariants

- Exit codes are 0 for success, 1 for violations, 2 for usage or configuration errors, and 3 for internal errors.
  [test: /tests/cli.rs::errors_exit_with_code_2]
- The JSON output of `surface` keeps the same set of fields.
  [test: /tests/cli.rs::surface_json_has_stable_fields]

## Start here

- [symbol: dispatch] maps each subcommand to library calls.

## Gotchas

- Root discovery starts from the path given to the command, not the current directory, so `stratadoc surface some/dir` works from anywhere. `--root` overrides it.

<!-- stratadoc:generated:start -->
### Exports

- `fn run() -> ExitCode`

### Dependencies

- `.`
- `src/check`
- `src/gate`
- `src/hook`
- `src/init`
- `src/layer`
- `src/surface`
- `src/sync`

### Child layers

_None._
<!-- stratadoc:generated:end -->
