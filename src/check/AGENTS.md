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
Not yet built: stream E.

## Start here

- [symbol: collect] gathers and sorts findings.
- [symbol: run] renders them and picks the exit code.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
