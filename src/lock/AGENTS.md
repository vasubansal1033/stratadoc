---
name: lock
description: Reads and writes lock files, diffs surfaces and classifies changes into semver bumps.
level: module
owners: [vasubansal1033]
depends_on: [.]
---

## Purpose

Owns the lock file format: parsing, byte-for-byte reproducible rendering,
reading and writing next to a context file, the diff between two surfaces, the
classification of a change as breaking, additive or doc, and the version bump
each class implies. It holds no policy about when a lock may be written; that
lives in the gate. Not yet built: milestone M2, stream C.

## Start here

- [symbol: Lock] is the on-disk format.
- [symbol: classify] maps a surface diff to a change class.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
