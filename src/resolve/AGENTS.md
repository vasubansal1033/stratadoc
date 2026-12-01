---
name: resolve
description: Resolves file, symbol and test references in context files and hashes referenced test bodies.
level: module
owners: [vasubansal1033]
depends_on: [., src/doc, src/layer, src/surface]
---

## Purpose

Checks that every reference in a context file points at something real: a
file relative to the layer, a symbol defined by the layer, or a test function
in the layer's test files. It also hashes the bodies of tests that invariants
name, which is what lets the gate notice behaviour changes. Not yet built:
milestone M1, stream B.

## Start here

- [symbol: check_references] implements rule R001.
- [symbol: find_test] locates a test function by name.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
