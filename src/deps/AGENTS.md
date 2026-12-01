---
name: deps
description: Resolves each layer's imports to other layers and enforces the declared dependencies.
level: module
owners: [vasubansal1033]
depends_on: [., src/doc, src/layer, src/surface]
---

## Purpose

Maps the imports of a layer's owned files to the layers that own the imported
code, for Go through go.mod, for Python through the configured source roots,
and for Rust through crate paths. It then compares the result with each
layer's depends_on list to apply rules D001, D002 and D003. Not yet built:
milestone M3, stream D.

## Start here

- [symbol: resolve_layer] returns the layers one layer imports.
- [symbol: check] applies the dependency rules.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
