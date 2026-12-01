---
name: surface
description: Extracts each layer's public surface from Go, Python and Rust with tree-sitter and hashes it.
level: package
owners: [vasubansal1033]
depends_on: [., src/layer]
---

## Purpose

Turns the source files a layer owns into its surface: a sorted list of
canonical one-line declarations plus the modules those files import. Each
language (Go, Python, Rust) has a query file in queries/ that selects candidate
declarations and a Rust module that decides visibility and renders them;
normalize.rs holds the renderer shared by all languages. The surface hash is
what the change gate will compare against each layer's lock file. For Rust,
plain `pub` items count, `#[cfg(test)]` code and `tests/` files do not.

## Invariants

- Reformatting, comments, function bodies, constant values and trailing commas do not change a surface or its hash.
  [test: /tests/surface.rs::formatting_comments_and_bodies_do_not_change_the_hash]
- Extraction of the same tree is repeatable byte for byte.
  [test: /tests/surface.rs::extraction_is_repeatable]
- A file with a syntax error is reported with its position instead of yielding a partial surface.
  [test: /tests/surface.rs::syntax_errors_are_reported_with_a_position]
- Rust surface: only plain `pub` items appear, so `pub(crate)` and private items do not.
  [test: only_plain_pub_counts]
- Rust test code (`#[cfg(test)]`, `tests/`, `tests.rs`) contributes nothing, and a `tests` directory above the layer does not hide its files.
  [test: /tests/surface_rust.rs::test_files_and_child_layers_are_not_owned]
- Reformatting a Rust file, including multi-line generics and `where` clauses, does not change its surface.
  [test: /tests/surface_rust.rs::formatting_comments_and_bodies_do_not_change_the_hash]

## Start here

- [symbol: extract_layer] is the entry point used by the CLI.
- [file: normalize.rs] decides how every surface line is spaced; read its module comment before changing a rule.
- [file: queries/go.scm], [file: queries/python.scm] and [file: queries/rust.scm] select what each language contributes.
- [file: rust.rs] shows how Rust items, fields, variants and impl methods are rendered; its module comment has the line formats.

## Gotchas

- tree-sitter 0.27 exposes query captures through `m.captures()` and requires `tree_sitter::StreamingIterator` in scope; older examples online use a field and do not compile.
- Rust impl methods render as `fn Type.name`, trait methods as `method Trait.name`; `impl Trait for Type` blocks, `pub use` re-exports and `pub mod x;` declarations add no entries (re-exported names still show where they are defined).
- Changing a spacing rule or a query changes output for unchanged input, so it requires bumping EXTRACTOR_VERSION in the affected language module and updating the golden tests.

<!-- stratadoc:generated:start -->
### Exports

- `enum Lang`
- `field FileSurface.entries: BTreeSet<String>`
- `field FileSurface.imports: BTreeSet<String>`
- `field Surface.entries: Vec<String>`
- `field Surface.extractors: Vec<String>`
- `field Surface.files: Vec<String>`
- `field Surface.hash: String`
- `field Surface.imports: Vec<String>`
- `field Surface.layer: String`
- `fn Lang.extractor_version(self) -> &'static str`
- `fn Lang.from_path(path: &Path) -> Option<Lang>`
- `fn Lang.is_test_file(self, path: &Path) -> bool`
- `fn extract_layer(root: &Path, layer_dir: &Path, cfg: &Config) -> Result<Surface>`
- `fn hash_entries(entries: &[String]) -> String`
- `go: const EXTRACTOR_VERSION: &str`
- `go: fn extract(src: &[u8], package: &str) -> Result<FileSurface>`
- `go: fn language() -> Language`
- `normalize: fn keep_all(_: Node, _: Option<&str>) -> bool`
- `normalize: fn render(node: Node, src: &[u8], skip: &SkipFn) -> String`
- `normalize: type SkipFn<'a> = dyn Fn(Node, Option<&str>) -> bool + 'a`
- `python: const EXTRACTOR_VERSION: &str`
- `python: fn extract(src: &[u8], module: &str) -> Result<FileSurface>`
- `python: fn language() -> Language`
- `rust: const EXTRACTOR_VERSION: &str`
- `rust: fn extract(src: &[u8], module: &str) -> Result<FileSurface>`
- `rust: fn language() -> Language`
- `struct FileSurface`
- `struct Surface`
- `variant Lang.Go`
- `variant Lang.Python`
- `variant Lang.Rust`

### Dependencies

- `.`
- `src/layer`

### Child layers

_None._
<!-- stratadoc:generated:end -->
