---
name: init
description: Creates stratadoc.toml and stub context files, adopting existing ones without losing text.
level: module
owners: [vasubansal1033]
depends_on: [., src/doc, src/layer]
---

## Purpose

The init command. It scans the repository for Go, Python and Rust source,
writes a stratadoc.toml that requires layers under internal, pkg and src when
they hold code, and sets an empty enforce list when source already exists, so
adoption starts with warnings. It writes a marked stub context file in every
required directory that lacks one. An existing context file without
frontmatter is kept whole under a Notes heading, with frontmatter and stub
sections added. Running it twice changes nothing.

## Invariants

- An existing stratadoc.toml is never overwritten.
  [test: /tests/init.rs::second_run_changes_nothing]
- Adoption keeps every line of the original file.
  [test: adoption_keeps_every_line_and_demotes_headings]
- Every stub section carries the stub marker, so the check reports F004 until it is replaced.
  [test: stub_parses_and_trips_f004_only_by_marker]
- Enforce is written as an empty list only when the repository already has source code.
  [test: config_enforce_is_empty_only_with_source]

## Start here

- [symbol: run] is the whole command.
- [symbol: adopted] turns an existing file into a context file; [symbol: stub] writes a new one.
- [symbol: render_config] decides what stratadoc.toml contains.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
