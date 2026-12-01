---
name: surface
description: Extracts each layer's public surface from Go and Python with tree-sitter and hashes it.
level: package
owners: [vasubansal1033]
depends_on: [., src/layer]
---

## Purpose

Turns the source files a layer owns into its surface: a sorted list of
canonical one-line declarations plus the modules those files import. Each
language has a query file in queries/ that selects candidate declarations and a
Rust module that decides visibility and renders them; normalize.rs holds the
renderer shared by all languages. The surface hash is what the change gate will
compare against each layer's lock file.

## Invariants

- Reformatting, comments, function bodies, constant values and trailing commas do not change a surface or its hash.
  [test: /tests/surface.rs::formatting_comments_and_bodies_do_not_change_the_hash]
- Extraction of the same tree is repeatable byte for byte.
  [test: /tests/surface.rs::extraction_is_repeatable]
- A file with a syntax error is reported with its position instead of yielding a partial surface.
  [test: /tests/surface.rs::syntax_errors_are_reported_with_a_position]

## Start here

- [symbol: extract_layer] is the entry point used by the CLI.
- [file: normalize.rs] decides how every surface line is spaced; read its module comment before changing a rule.
- [file: queries/go.scm] and [file: queries/python.scm] select what each language contributes.

## Gotchas

- tree-sitter 0.27 exposes query captures through `m.captures()` and requires `tree_sitter::StreamingIterator` in scope; older examples online use a field and do not compile.
- Changing a spacing rule or a query changes output for unchanged input, so it requires bumping EXTRACTOR_VERSION in the affected language module and updating the golden tests.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
