---
name: sync
description: Writes generated blocks, the root index, the mirror and agent adapters from the code.
level: module
owners: [vasubansal1033]
depends_on: [., src/deps, src/doc, src/layer, src/surface]
---

## Purpose

Computes everything stratadoc generates: the block at the end of each context
file, the root index, the symlink mirror, CLAUDE.md adapters and skills for
package-level layers. The same computation backs the sync command, which
writes the outputs, and rules F005 and O001, which report outputs that differ
from it. Not yet built: milestone M3, stream G.

## Start here

- [symbol: expected] lists every output with its contents.
- [symbol: generated_block] renders one layer's block.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
