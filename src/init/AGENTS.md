---
name: init
description: Creates stratadoc.toml and stub context files, adopting existing ones without losing text.
level: module
owners: [vasubansal1033]
depends_on: [., src/doc, src/layer]
---

## Purpose

The init command. It detects the languages in the repository, writes a
stratadoc.toml with an empty enforce list so adoption starts with warnings,
and writes a marked stub context file in every required directory that lacks
one. An existing context file keeps its text under a Notes heading. Not yet
built: milestone M4, stream H.

## Start here

- [symbol: run] is the whole command.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
