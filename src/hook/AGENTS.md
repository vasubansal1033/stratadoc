---
name: hook
description: Installs the git pre-commit hook and the Claude Code Stop hook that run the check.
level: module
owners: [vasubansal1033]
depends_on: [.]
---

## Purpose

The hook install command. Without options it writes a plain git pre-commit
hook that runs check on staged changes, at the path git itself reports so
core.hooksPath and worktrees work. With the claude option it writes a Claude
Code Stop hook script and registers it in .claude/settings.json. The script
runs check on changed layers with agent output and blocks the agent from
stopping, exiting 2, only when the check found violations. It never replaces
a hook it did not write.

## Invariants

- A pre-commit hook written by someone else is never overwritten.
  [test: foreign_hooks_are_not_overwritten]
- Installing the Claude hook twice registers it once and keeps other settings.
  [test: stop_hook_is_added_once_and_keeps_other_settings]
- The Stop hook blocks only when the check exits 1, and never when stop_hook_active is true.
  [test: /tests/hook.rs::stop_script::active_stop_hook_never_blocks_again]

## Start here

- [symbol: install] is the whole command.
- [symbol: STOP_HOOK] is the script Claude Code runs; [symbol: add_stop_hook] edits the settings.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
