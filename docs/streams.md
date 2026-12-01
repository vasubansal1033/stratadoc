## How the remaining milestones are built

Milestones M1 to M4 in docs/design.md are split into streams that run in parallel, one coding agent per stream, each in its own git worktree and branch. Stream S0 has already landed: it fixed every type and function signature that crosses a module boundary, so streams can build against each other's interfaces before the implementations exist. M5 is out of scope for this plan.

The design document is the specification. This file only says who builds what, in which order, and which paths each stream may touch.

## Rules for every stream

1. Work in your own worktree on branch `stream/<letter>`. Never work in the main checkout.
2. Touch only the paths your stream owns, listed below. `src/lib.rs`, `src/cli/mod.rs`, `Cargo.toml`, `Cargo.lock` and `src/config.rs` changed only in S0. If you need something there, stop and say so in your pull request instead of editing it.
3. Do not change a signature or type that S0 put in a `mod.rs`. Add new items next to them. Other streams call those signatures.
4. Put tests in your own module (`#[cfg(test)]`) or in your own file under `tests/` (named after your stream's module). Put fixtures under `tests/fixtures/<module>/` or build them in a temporary directory with `tempfile`. Do not edit the shared fixtures under `tests/fixtures/repo`, `reformatted` or `broken`, because `tests/surface.rs` has golden output for them.
5. When your stream builds a command, delete that command's `planned_<command>_exits_with_code_2` test from `tests/cli.rs` and add real end-to-end tests in your own `tests/<module>.rs`. That is the only edit allowed in `tests/cli.rs`.
6. Calling a function another stream in the same wave is building will panic with `todo!` until that stream merges. Test your code with your own inputs, not through those functions.
7. Make atomic commits: one logical change per commit, each one building and passing tests, with a message that says what changed and why. Do not squash everything into one commit at the end.
8. Done means all of these:
   - `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` passes.
   - Your layer's `AGENTS.md` describes what you built: Purpose rewritten (20 to 120 words, drop "Not yet built"), real `[test: ...]` references for the guarantees you added, "Start here" pointing at real symbols. Keep the generated block as it is.
   - Your branch is pushed and a pull request is open against `main`, titled `Stream <letter>: <what>`, describing the behaviour and listing any deviation from the design.

## Waves

A wave merges as a whole before the next one starts, and the next wave branches from the updated `main`.

| Wave | Stream | Builds | Owns |
|---|---|---|---|
| 0 | S0 | Shared contracts, config keys, CLI wiring, stubs | done |
| 1 | A | Context file parser, F001 to F004, description rules, Q001 | `src/doc/` |
| 1 | B | Reference resolution (R001), test discovery and body hashes for Go, Python and Rust | `src/resolve/` |
| 1 | C | Lock file format, surface diff, change classification, version bump | `src/lock/` |
| 1 | D | Import resolution for Go, Python and Rust; D001 to D003 | `src/deps/` |
| 1 | R | Rust surface extractor (`rust@1`), so stratadoc can gate itself | `src/surface/` |
| 2 | E | `check`: layer selection, `--staged`, `--changed`, C001, L001, enforce, all output formats, exit codes | `src/check/` |
| 2 | F | Tree check (L002, G001 to G003), transition check (G004, G005), `lock`, `explain` | `src/gate/` |
| 2 | G | `sync`, generated block, index, mirror, adapters, skills, F005, O001 | `src/sync/` |
| 3 | H | `init`, `hook install` (git and Claude Code), `.pre-commit-hooks.yaml`, lefthook snippet, GitHub Action | `src/init/`, `src/hook/`, `.pre-commit-hooks.yaml`, `action.yml`, `docs/integrations/` |
| 3 | Z | Dogfooding: run `init`, `sync` and `lock` on this repository, add the check to CI | done by the coordinator after H |

## Stream notes

These settle points the design leaves open. Everything else follows docs/design.md.

#### A: context files

- Frontmatter is the YAML between a first line `---` and the next `---` line, parsed with `serde_norway` into `Frontmatter`. Missing or invalid frontmatter, a bad `name` (lower-case letters, digits, hyphens, at most 64 characters) or an unknown key is F001.
- `doc_hash` covers everything outside the generated block, with every run of whitespace collapsed to one space and the ends trimmed.
- Required sections by level are in the design's section table. Word counts apply to Purpose; Gotchas allows at most 10 items; Invariants and Start here require a reference on every item (F003 for these structural problems, F002 for a missing section).
- Q001 compares paragraphs of the human-written sections after whitespace collapsing, ignoring paragraphs under 8 words. Its severity comes from `rules.duplicate_paragraphs`.

#### B: references

- A `[test: ...]` target is `Name`, `path::Name` or `/path::Name`. For Rust, a test is a `fn` with a `#[test]` attribute; for Go, `func TestX(t *testing.T)`; for Python, `def test_x` or `Class.test_x`. Without a path, search the layer's owned files.
- `[symbol: ...]` resolves when a surface entry or a top-level definition in an owned non-test file defines the name (`Type.Name` for members). Parse Rust with `tree-sitter-rust` directly; do not wait for stream R.
- The body hash uses the token sequence of the function body (skip comments and whitespace), so reformatting a test does not change it.

#### C: locks

- `render` writes keys in the order of the design's example, arrays one item per line, and a trailing newline. `parse(render(x)) == x` for every lock.
- `classify`: any removed line is breaking, only added lines is additive, no surface change with `doc_changed` is doc.

#### D: dependencies

- Rust: a `use crate::a::b` in an owned file resolves to the deepest layer that owns `src/a/b.rs`, `src/a/b/mod.rs`, `src/a.rs` or `src/a/mod.rs`. Read the imports with `tree-sitter-rust` directly.
- Python relative imports resolve from the importing file's package, so read imports per file rather than from `Surface::imports`.
- A child may import its ancestors without declaring them. D002 is a warning. D003 is skipped when `rules.allow_cycles` is true.

#### R: Rust extractor

- Public means `pub` (not `pub(crate)` or `pub(super)`). Surface lines cover `pub fn`, `pub struct` with its `pub` fields, `pub enum` with its variants, `pub trait` with its methods, `pub const`, `pub static`, `pub type`, and methods in `impl` blocks that are `pub`, rendered with their type (`fn Lock.render(&self) -> String`). Entries in a submodule file are prefixed with its module path relative to the layer, as in Python.
- `#[cfg(test)]` modules and `tests/` files are test files and contribute nothing.
- Imports are the `use` paths as written. Add `Lang::Rust` with `EXTRACTOR_VERSION = "rust@1"`; Go and Python output must not change, so their versions stay.

#### E: check

- Exit code 1 when any error-severity finding remains after `layers.enforce`, otherwise 0, including when there are warnings.
- `--format agent` prints, per layer, which file to edit, which sections to review and the command to run afterwards, as instructions to a coding agent.
- `--format github` prints `::error file=...,line=...::RULE message` lines.
- Q001 and dependency rules run over all layers even when the selection is narrowed, but only findings for selected layers are reported.

#### F: gate

- `lock` resolves references first and refuses while any R001 or F001 to F004 error remains in the layer.
- Reading a lock at a base revision uses `git show <rev>:<path>`. The transition check is the only place that runs git, apart from layer selection in E.

#### G: sync

- The generated block lists exports (capped at 40 lines with a pointer to the lock file), resolved dependencies from `deps::resolve_layer`, and child layers with their descriptions, in that order, as Markdown.
- On Windows without symlink support, skip the mirror with a warning; tests that need symlinks are `#[cfg(unix)]`.

#### H: init and hooks

- The Claude Code Stop hook script exits 2 when `check --changed --format agent` exits 1, and checks `stop_hook_active` in its JSON input to avoid looping.
- `init` writes `enforce = []` when the repository already has source code, and the stub marker from `doc::STUB_MARKER` in every stub section.
- `init` and `hook install` remove the last `planned_*` tests from `tests/cli.rs`, so stream H also removes the root `AGENTS.md` invariant about planned commands. That is the one file outside its paths it may edit.
