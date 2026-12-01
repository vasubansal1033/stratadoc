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
lives in the gate.

## Invariants

- `parse(render(lock))` equals `lock` for every valid lock, including empty
  optional sections and escaped strings.
  [test: parse_render_roundtrip]
- Rendered locks use the design's key order, one array item per line, and a
  trailing newline.
  [test: render_matches_design_key_order_and_trailing_newline]
- Any removed surface line is breaking; a changed signature is one remove plus
  one add.
  [test: classify_removed_line_is_breaking]
- Only-added surface lines are additive.
  [test: classify_only_added_is_additive]
- Unchanged surface with `doc_changed` is doc; neither change yields no class.
  [test: classify_doc_when_surface_unchanged_and_doc_changed]
- Breaking bumps major, additive minor, doc patch.
  [test: bump_follows_semver_for_each_class]

## Start here

- [symbol: Lock] is the on-disk format.
- [symbol: render] writes the reproducible TOML; [symbol: parse] reads it.
- [symbol: diff] returns sorted added and removed surface lines.
- [symbol: classify] maps a surface diff (and doc change) to a change class.
- [symbol: bump] applies the semver bump for that class.

## Gotchas

- `render` is hand-written rather than `toml::to_string` so key order and array layout stay stable for lock diffs.
- Empty `invariant_tests` and absent `ack` are omitted from the rendered file; parse still fills the defaults.

<!-- stratadoc:generated:start -->
### Exports

- `const INITIAL_VERSION: &str`
- `const LOCK_FILE: &str`
- `const SCHEMA: u32`
- `field Ack.reason: String`
- `field Ack.surface_hash: String`
- `field Lock.ack: Option<Ack>`
- `field Lock.doc_hash: String`
- `field Lock.extractors: Vec<String>`
- `field Lock.invariant_tests: BTreeMap<String, String>`
- `field Lock.schema: u32`
- `field Lock.surface: Vec<String>`
- `field Lock.surface_hash: String`
- `field Lock.version: String`
- `field SurfaceDiff.added: Vec<String>`
- `field SurfaceDiff.removed: Vec<String>`
- `fn bump(version: &str, class: ChangeClass) -> Result<String>`
- `fn classify(old: &[String], new: &[String], doc_changed: bool) -> Option<ChangeClass>`
- `fn diff(old: &[String], new: &[String]) -> SurfaceDiff`
- `fn parse(text: &str) -> Result<Lock>`
- `fn read(layer_dir: &Path) -> Result<Option<Lock>>`
- `fn render(lock: &Lock) -> String`
- `fn write(layer_dir: &Path, lock: &Lock) -> Result<()>`
- `struct Ack`
- `struct Lock`
- `struct SurfaceDiff`

### Dependencies

- `.`

### Child layers

_None._
<!-- stratadoc:generated:end -->
