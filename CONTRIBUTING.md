## Contributing to stratadoc

Thank you for helping. This file covers how to build the project, the rules the code has to keep, and how to add a language. The design itself lives in [docs/design.md](docs/design.md); please read the section for the area you are changing before writing code, and update it in the same pull request if the behaviour changes.

## Setting up

You need Rust 1.90 or newer and a C compiler (the tree-sitter grammars are C code compiled by their crates).

```sh
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

CI runs the same three commands on Linux, macOS and Windows, and builds once with Rust 1.90 to check the minimum version.

## Rules the code has to keep

#### Determinism

Every command must produce the same bytes for the same tree. In practice that means sorting every list before it is printed or hashed, using `layer::rel_path` for every path that appears in output (it uses `/` on every platform), and never including timestamps, absolute paths or anything read from the environment. `tests/surface.rs::extraction_is_repeatable` guards this for the surface; new commands need a similar test.

#### Formatting independence

A surface must not change when a file is reformatted. If you change the renderer in `src/surface/normalize.rs` or a query, run the tests against the `reformatted` fixture, which has the same declarations as `repo` written differently.

#### Extractor versions

A change that can alter surface output for unchanged input (a query, a visibility rule, a spacing rule) must bump `EXTRACTOR_VERSION` in the affected language module and update the golden tests in `tests/surface.rs`. The section "Extractor versions" in the design document explains why: lock files record the version, so users can tell an upgrade apart from a real change.

#### No network and no model in `check`

The check is a pure function of the files in the repository. Anything that needs a network connection or a language model belongs in a separate, advisory command.

#### Keep the context files current

Each directory under `src/` is a layer with an `AGENTS.md`, and stratadoc gates this repository the same way it gates any other. CI runs `stratadoc check` and, on pull requests, the transition check against the base branch. Before you push, run:

```sh
cargo run -- check
```

If you changed what a module exports, the check reports G001. Update that module's `AGENTS.md` (the hand-written sections only), then record the change and regenerate the generated blocks and the index:

```sh
cargo run -- lock src/<module>
cargo run -- sync
```

To have this run on every commit, install the hook with `cargo run -- hook install`. It calls `stratadoc` from your `PATH`, so run `cargo install --path .` first.

## Adding a language

1. Add the grammar crate (for example `tree-sitter-typescript`) to `Cargo.toml`.
2. Write `src/surface/queries/<language>.scm`. The grammar's own `queries/tags.scm` is a good reference for which node kinds define things.
3. Add `src/surface/<language>.rs` with `language()`, `extract()` and `EXTRACTOR_VERSION`, following `go.rs`. Decide and document in the module comment what counts as public and which names, if any, are dropped from signatures.
4. Add the language to `Lang` in `src/surface/mod.rs`, including its test-file rule.
5. Add fixture files under `tests/fixtures/repo` and a reformatted copy under `tests/fixtures/reformatted`, plus a golden test.
6. Add a subsection to "Surface extraction with tree-sitter" in the design document.

To see how a grammar represents a construct, print the tree of a small sample with `Node::to_sexp()` from a scratch test before writing the query.

## Pull requests

Keep each pull request to one change, describe the behaviour before and after, and include tests. By contributing, you agree that your contribution is licensed under both the MIT license and the Apache License 2.0, as described in the README.
