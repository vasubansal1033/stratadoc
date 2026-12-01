---
name: deps
description: Resolves each layer's imports to other layers and enforces the declared dependencies.
level: module
owners: [vasubansal1033]
depends_on: [., src/doc, src/layer, src/surface]
---

## Purpose

Maps the imports of a layer's owned files to the layers that own the imported
code. Go imports resolve through the module path in go.mod, Python imports
through the configured source roots (relative imports from the importing
file's package), and Rust `use crate::` paths through src. Imports that leave
the repository are ignored. The result is compared with each layer's
depends_on list to apply D001 (undeclared import), D002 (declared but never
imported, a warning) and D003 (cycle, skipped when allow_cycles is set).

## Invariants

- A Go import of the module path resolves to the deepest layer owning that directory.
  [test: go_imports_resolve_through_module_path]
- Python relative imports resolve from the importing file's package.
  [test: python_relative_imports_resolve_from_the_importing_package]
- A Rust crate path resolves to the deepest layer owning the module file.
  [test: rust_crate_paths_resolve_to_the_deepest_owning_layer]
- An undeclared import is D001 and an unused dependency is D002.
  [test: undeclared_import_is_d001_and_unused_dependency_is_d002]
- A cycle is D003 unless allow_cycles is set.
  [test: cycle_is_d003_unless_allowed]
- A child may import an ancestor without declaring it.
  [test: child_may_import_ancestor_without_declaring_it]

## Start here

- [symbol: resolve_layer] returns the layers one layer imports.
- [symbol: check] applies the dependency rules.
- [file: src/deps/go.rs] Go resolver; python.rs and rust.rs sit beside it.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
