---
name: resolve
description: Resolves file, symbol and test references in context files and hashes referenced test bodies.
level: module
owners: [vasubansal1033]
depends_on: [., src/doc, src/layer, src/surface]
---

## Purpose

Checks that every `[file: ...]`, `[symbol: ...]` and `[test: ...]` reference in a
context file points at something real in the layer, and reports failures as rule
R001. It discovers Go, Python and Rust tests with tree-sitter, and hashes each
referenced test body from its token sequence so reformatting does not look like
a behaviour change when the lock later compares hashes.

## Invariants

- A missing file, symbol or test reference yields an R001 finding at the reference line.
  [test: check_references_reports_r001]
- Go `Test*(t *testing.T)`, Python `test_*` / `Class.test_*`, and Rust `#[test]` fns are found by name or `path::Name`.
  [test: find_test_discovers_go_python_and_rust]
- Reformatting a test body does not change its `sha256:` body hash.
  [test: reformatting_does_not_change_body_hash]
- `invariant_test_hashes` keys by the target as written and skips unresolved tests.
  [test: invariant_test_hashes_keys_by_target]

## Start here

- [symbol: check_references] implements rule R001.
- [symbol: find_test] locates a test function by name and returns its body hash.
- [symbol: invariant_test_hashes] collects hashes for the Invariants section.
- [file: hash.rs] builds the token-sequence body hash shared by all languages.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.
- Rust `#[test]` attributes are siblings of the `fn`, not children; discovery walks preceding `attribute_item` nodes.
- Symbol resolution does not wait on stream R: Rust definitions are parsed with `tree-sitter-rust` here.
- References are walked from `ContextFile` sections directly so this module does not call `doc::references`, which stream A still owns.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
