---
name: doc
description: Parses context files into frontmatter, sections and references, and applies the structural rules.
level: module
owners: [vasubansal1033]
depends_on: [.]
---

## Purpose

Reads a context file into its frontmatter, level-2 sections, list items,
references and generated block, and applies the deterministic quality rules
F001 to F004, the description rules and Q001. Parsing never fails; every
problem in a file becomes a finding, so one broken file does not hide the
findings in the others. Not yet built: milestone M1, stream A.

## Start here

- [symbol: parse] turns text into a ContextFile.
- [symbol: check] applies the per-layer rules.

## Gotchas

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
