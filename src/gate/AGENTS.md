---
name: gate
description: Compares surfaces and context files with their locks and records new locks.
level: module
owners: [vasubansal1033]
depends_on: [., src/doc, src/layer, src/lock, src/resolve, src/surface]
---

## Purpose

The change gate. The tree check compares each layer's current surface,
context file hash and invariant test hashes with its lock, and the transition
check compares locks at a base commit with the tree. It also implements the
lock command, which refuses a surface change without a context file edit or an
allowed acknowledgement, and explain. Not yet built: milestone M2, stream F.

## Start here

- [symbol: tree_check] implements L002 and G001 to G003.
- [symbol: transition_check] implements G004 and G005.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
