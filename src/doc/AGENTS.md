---
name: doc
description: Parses context files into frontmatter, sections and references, and applies the structural rules.
level: module
owners: [vasubansal1033]
depends_on: [.]
---

## Purpose

Reads a context file into its frontmatter, level-2 sections, list items, references and generated block, and applies the deterministic quality rules: F001 to F004, the description rules and Q001. Parsing never fails; every problem in a file becomes a finding, so one broken file does not hide the findings in the others. It also computes the doc hash that locks compare and splices the generated block that sync writes.

## Invariants

- Parsing never fails; bad frontmatter is kept as `frontmatter_error` and reported as F001.
  [test: missing_or_bad_frontmatter_is_recorded_not_fatal]
- The doc hash ignores whitespace and the generated block, so sync output never counts as a doc change.
  [test: doc_hash_ignores_whitespace_and_generated_block]
- Replacing the generated block with its own body returns the file unchanged.
  [test: generated_block_is_found_and_replaced]
- Description problems (too long, repeats the name, banned prefix) are F001.
  [test: description_rules]
- Q001 reports every layer holding a repeated paragraph, ignores paragraphs under 8 words, and takes its severity from `rules.duplicate_paragraphs`.
  [test: q001_severity_follows_config_and_short_paragraphs_are_ignored]

## Start here

- [symbol: parse] turns text into a ContextFile; the line parser is in [file: parse.rs].
- [symbol: check] applies F001 to F004 and the description rules; they live in [file: rules.rs].
- [symbol: duplicate_paragraphs] is Q001 and needs every layer's file at once.

## Gotchas

<!-- stratadoc:generated:start -->
### Exports

- `const GENERATED_END: &str`
- `const GENERATED_START: &str`
- `const STUB_MARKER: &str`
- `enum Level`
- `enum RefKind`
- `field ContextFile.frontmatter: Option<Frontmatter>`
- `field ContextFile.frontmatter_error: Option<String>`
- `field ContextFile.generated: Option<std::ops::Range<usize>>`
- `field ContextFile.sections: Vec<Section>`
- `field ContextFile.text: String`
- `field Frontmatter.depends_on: Vec<String>`
- `field Frontmatter.description: String`
- `field Frontmatter.level: Level`
- `field Frontmatter.name: String`
- `field Frontmatter.owners: Vec<String>`
- `field Item.line: usize`
- `field Item.references: Vec<Reference>`
- `field Item.text: String`
- `field Reference.kind: RefKind`
- `field Reference.line: usize`
- `field Reference.target: String`
- `field Section.body: String`
- `field Section.heading: String`
- `field Section.items: Vec<Item>`
- `field Section.line: usize`
- `fn ContextFile.doc_hash(&self) -> String`
- `fn ContextFile.generated_body(&self) -> Option<&str>`
- `fn ContextFile.references(&self) -> Vec<&Reference>`
- `fn ContextFile.section(&self, heading: &str) -> Option<&Section>`
- `fn ContextFile.with_generated(&self, body: &str) -> String`
- `fn check(layer: &str, file: &str, doc: &ContextFile, cfg: &Config) -> Vec<Finding>`
- `fn duplicate_paragraphs(docs: &[(String, String, &ContextFile)], cfg: &Config) -> Vec<Finding>`
- `fn load(path: &Path) -> Result<ContextFile>`
- `fn parse(text: &str) -> ContextFile`
- `struct ContextFile`
- `struct Frontmatter`
- `struct Item`
- `struct Reference`
- `struct Section`
- `variant Level.Module`
- … and 4 more; see `.stratadoc.lock`

### Dependencies

- `.`

### Child layers

_None._
<!-- stratadoc:generated:end -->
