---
name: hook
description: Installs the git pre-commit hook and the Claude Code Stop hook that run the check.
level: module
owners: [vasubansal1033]
depends_on: [.]
---

## Purpose

The hook install command. It writes a plain git pre-commit hook that runs
check with the staged option, or with the claude option, a Claude Code Stop
hook that runs check on changed layers with agent output and blocks the agent
from stopping until the context files are updated. Not yet built: milestone
M4, stream H.

## Start here

- [symbol: install] is the whole command.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
