## What stratadoc is for

stratadoc keeps per-directory context files for coding agents in step with the code they describe. Every directory that matters gets a context file (`AGENTS.md` by default) written in a fixed format. The tool checks that format, records a fingerprint of each directory's public surface next to it, and fails a commit or a pull request when the surface changes but its context file does not. The check is a pure function of the files in the repository: it never calls a network service or a language model, so two runs on the same tree always give the same answer.

The problem it addresses is drift. Context files are written once, read by agents on every task, and updated rarely. After a few months they describe code that no longer exists, and an agent that trusts them makes confident mistakes. Review does not catch this, because a reviewer looking at a diff to `session.go` has no prompt to open `AGENTS.md`. stratadoc supplies that prompt mechanically, at the moment the contract of a directory changes, which is when its description is most likely to have become wrong.

This document is the design. The README covers installation and usage, and CONTRIBUTING.md covers how to work on the code.

## Terms

#### Layer

A layer is a directory that contains a context file. Layers nest: `internal/auth` and `internal/auth/mfa` can both be layers, and each describes only its own part of the tree.

#### Context file

The context file is the Markdown file that marks a layer and describes it. Its name is set by `context_file` in `stratadoc.toml` and defaults to `AGENTS.md`, because many coding agents already read that name natively. Its format is described in the section "The context file".

#### Owned files

A source file belongs to the nearest layer above it. When stratadoc walks a layer, it stops at any subdirectory that has its own context file, because that subdirectory is a separate layer. Files ignored by `.gitignore` and paths matched by `layers.exclude` belong to no layer.

#### Surface

The surface of a layer is the sorted list of public declarations in its owned files, each rendered as one canonical line, for example `func Refresh(ctx context.Context, s *Session) (Session, error)`. The surface hash is a SHA-256 over those lines. Test files are owned by the layer but do not contribute to its surface. The section "Surface extraction with tree-sitter" says what counts as public in each language.

#### Lock file

Each layer has a `.stratadoc.lock` file next to its context file. It records the surface and a hash of the context file as they were the last time someone ran `stratadoc lock` on the layer. The lock is what lets a check notice that the code moved on while the description did not. Its format is described in the section "The lock file".

#### Generated block

The generated block is the part of a context file between `<!-- stratadoc:generated:start -->` and `<!-- stratadoc:generated:end -->`. stratadoc writes it from the code (exports, dependencies, child layers). People never edit it, so it cannot drift.

#### Adapter

An adapter is a file that stratadoc generates so that a particular agent finds the context file: a `CLAUDE.md` that imports `AGENTS.md`, a skill file, or the root index. Adapters are described in the section "Agent integration".

## Principles

#### Each kind of content has its own mechanism

The content of a context file falls into three kinds, and each is kept true by a different mechanism.

Content that can be computed from the code, such as the list of exported functions or the layers a directory imports, is generated into the generated block. Nobody writes it by hand, so it is correct by construction and cannot go stale.

Claims that people write but that point at something real must carry a reference that the tool resolves. An invariant names the test that demonstrates it, and a "start here" line names a file or symbol. If the test is renamed or the file deleted, the check fails and says which line is broken.

Prose that cannot be verified, such as the purpose of a layer or a warning about a subtle behaviour, is held to structural rules (required sections, length bounds, no leftover stub text) and is protected by the change gate. The gate cannot make an edit meaningful. What it does is make the absence of an edit visible at the right moment, so that the author and the reviewer have to decide on purpose whether the prose still holds.

#### The check is a pure function of the tree

`stratadoc check` reads the files in the working tree and nothing else. It does not need git history, a network connection, a language toolchain or a model. This is what makes it deterministic and cheap enough to run in a pre-commit hook. Git is used for two optional things: choosing which layers to check (only the staged ones, for speed) and comparing lock files between a base commit and the head commit, which closes the gap described in the section "The change gate".

#### Output is reproducible byte for byte

Everything stratadoc writes (lock files, generated blocks, the index, JSON output) is sorted, uses `/` as the path separator on every platform, uses LF line endings, and contains no timestamps or absolute paths. Running the same command twice on the same tree produces identical bytes. The test suite checks this.

#### Formatting a file never changes its surface

Running gofmt, black or ruff over a file must not change any surface hash, or adopting a formatter would invalidate every lock in the repository at once. The renderer described in the section "Canonical rendering" builds each surface line from the token sequence of the declaration, so whitespace, line breaks, comments and trailing commas have no effect.

#### No model in the loop

The check never asks a language model whether a description is accurate. A model's answer can change between runs and cannot be reproduced in CI, which would defeat the point. A model-based reviewer can be added later as a separate, advisory command that comments on pull requests, but it will never decide whether a check passes.

## The context file

A context file has three parts: YAML frontmatter, human-written sections, and the generated block at the end. Here is a complete example for a Go layer.

```markdown
---
name: auth-session
description: Issues, refreshes and revokes login sessions for the HTTP API.
level: package
owners: [team-auth]
depends_on: [internal/store, internal/tokens]
---

## Purpose

Owns the lifecycle of a user session after login: issuing a session with a
signed token, refreshing it before expiry, and revoking it on logout or when
the user changes their password. It does not authenticate credentials; that
happens in internal/login.

## Invariants

- A refresh token can be used once; using it again revokes the session.
  [test: TestRefreshRotates]
- A session never outlives MaxTTL, even when refreshed repeatedly.
  [test: TestRefreshCapsAtMaxTTL]

## Start here

- [symbol: Refresh] is the entry point for every token refresh.
- [file: server.go] wires the handlers; read it before adding an endpoint.

## Gotchas

- Store.Put is not idempotent on the Redis backend. Call it once per session.

<!-- stratadoc:generated:start -->
...written by `stratadoc sync`...
<!-- stratadoc:generated:end -->
```

#### Frontmatter

`name` is a short identifier, unique in the repository, made of lower-case letters, digits and hyphens, and at most 64 characters long. The same limits apply to skill names, so a layer's name can be reused when a skill is generated for it.

`description` is one sentence of at most 200 characters (configurable) that says what the layer does. It is the line that appears in the root index and in generated skill files, so it has to make sense on its own.

`level` is `package` or `module`. A package-level layer is a unit that other parts of the system use through its surface, such as a service package or a library. A module-level layer is an internal subdivision. Required sections and generated skills depend on the level.

`owners` lists the people or teams who review changes to the layer. stratadoc does not enforce it; a `CODEOWNERS` file does. The field exists so that an agent reading the file knows whom a change affects.

`depends_on` lists the layers this layer may import, as paths from the repository root, with `.` for the root layer. The dependency rule in the section "Dependencies between layers" compares it with the imports in the code.

#### Sections

| Section | Package level | Module level | Rule |
|---|---|---|---|
| Purpose | required | required | 20 to 120 words |
| Invariants | required | optional | every item carries a `[test: ...]` reference |
| Start here | required | required | every item carries a `[file: ...]` or `[symbol: ...]` reference |
| Commands | optional | optional | how to build, test or run this layer, when it differs from the repository default |
| Gotchas | optional | optional | at most 10 items |

Sections are matched by their level-2 heading text. Other headings are allowed and are treated as free prose: they count toward the context file hash but have no rules.

#### References

A reference is written in square brackets with a kind and a target. Paths are relative to the layer directory, and a path that starts with `/` is relative to the repository root, which is how a layer refers to tests kept in a top-level `tests/` directory (`[test: /tests/cli.rs::planned_commands_exit_with_code_2]`).

- `[file: path]` resolves when the path exists, relative to the layer directory.
- `[symbol: Name]` resolves when the layer's surface or its owned non-test files define `Name`. For a method or field, write `Type.Name`.
- `[test: Name]` resolves when a test with that name exists in the layer's test files. For Go this is a `func TestName(t *testing.T)`; for Python, a `def test_name` function or a `Class.test_name` method. A path prefix (`[test: tests/test_session.py::test_refresh]`) disambiguates when names repeat.

References are resolved with the same tree-sitter parsers that extract the surface, so a renamed function breaks the reference in the same commit.

#### The generated block

`stratadoc sync` writes the generated block. It contains the layer's exports (the surface lines, capped at 40 with a pointer to the lock file for the rest), its resolved dependencies, and a list of child layers with their descriptions. That list is how a parent layer describes its package without anyone restating the children's descriptions by hand. The check fails if the block differs from what `sync` would write, which catches both hand edits and a forgotten `sync`.

#### Quality rules

These rules are deterministic and catch most of the low-value content that tends to fill context files.

- Required sections must exist and fall inside their word bounds. The lower bound stops `TODO` placeholders and the upper bound stops pasted walls of text.
- Stub text written by `stratadoc init` is marked, and the check fails while it remains.
- The description must not repeat the name, and must not start with phrases from a configurable list such as "This module contains".
- A paragraph that appears in two context files is reported, because the same fact maintained in two places drifts. The fix is to keep it in the layer it belongs to and let the other layer refer to it.

## The lock file

A lock file is TOML, written only by `stratadoc lock`. Here is an example.

```toml
# Written by `stratadoc lock`. Do not edit by hand: `stratadoc check`
# rejects a lock that does not match the tree.
schema = 1
version = "3.1.0"
extractors = ["go@1"]
surface_hash = "sha256:df1f976cd42fc..."
doc_hash = "sha256:41ab0c..."
surface = [
  "func Refresh(ctx context.Context, s *Session) (Session, error)",
  "type Session struct",
]

[invariant_tests]
TestRefreshRotates = "sha256:7d3e..."
TestRefreshCapsAtMaxTTL = "sha256:a019..."

[ack]
surface_hash = "sha256:df1f976cd42fc..."
reason = "Parameter renamed from sess to s; behaviour unchanged."
```

The full surface is stored, not only its hash, so the lock file diff in a pull request shows exactly which declarations changed. It also lets stratadoc classify the change (described in the section "The change gate") without access to the previous commit.

`doc_hash` covers the frontmatter and the human-written sections, with whitespace collapsed, and excludes the generated block. Collapsing whitespace means that adding a space or re-wrapping a paragraph does not count as updating the description; only a change in the words does.

`invariant_tests` records a hash of the body of each test that an invariant references. When one of those tests changes, the invariant it demonstrates may have changed too, so the check asks for the context file to be reviewed. This is the only place where stratadoc looks at function bodies, and it gives the gate some sensitivity to behaviour changes that leave every signature intact.

`ack` is present only when the last surface change was accepted without editing the context file. History lives in git; the lock holds only the current state.

There is one lock per layer, not one for the whole repository, so two pull requests that touch different layers never conflict on it.

## The change gate

The gate has two halves. The tree check runs on any working tree. The transition check runs when a base commit is available, in CI and in the pre-commit hook.

#### The tree check

For each layer, `stratadoc check` recomputes the surface and the context file hash and compares them with the lock.

- If the surface differs from the lock, the layer is stale (rule G001). The message lists the added and removed surface lines.
- If the context file hash differs from the lock, the description was edited after the last lock (rule G002). This is the normal state while someone is updating a layer, and `stratadoc lock` resolves it.
- If a test referenced by an invariant has a different body hash, the invariant needs review (rule G003).

Because the lock has to match the tree for the check to pass, every change to a layer's surface ends with someone running `stratadoc lock` on that layer.

#### The lock step

`stratadoc lock <layer>` refuses to record a new surface unless the context file has also changed since the previous lock. The author either edits the description (the expected path) or passes `--ack "reason"`, which records the reason in the lock's `[ack]` table. The reason is visible in the pull request diff, next to the code change it excuses.

The change is classified by comparing the old and new surface lines.

| Change | Class | Version bump | Ack allowed by default |
|---|---|---|---|
| Lines removed or changed | breaking | major | no |
| Lines only added | additive | minor | yes |
| Surface unchanged, context file edited | doc | patch | not needed |

A changed signature appears as one removed line and one added line, so it is breaking. The `rules.ack_allowed` setting chooses which classes can be acknowledged; by default a breaking change always requires an edit to the context file.

#### The transition check

The tree check alone can be defeated by editing a lock file by hand: copy the new surface into the lock and the tree check passes without the description changing. The transition check closes that gap. With `--base <rev>`, stratadoc reads each lock file as it was at the base commit and as it is now, and for every layer whose surface changed it requires one of two things: the context file hash changed too, or the new lock has an `[ack]` whose `surface_hash` matches the new surface and whose class is allowed. It also recomputes the version bump from the two surfaces and fails if the lock's version disagrees (rule G005).

CI runs `stratadoc check --base origin/main`, which makes the transition check authoritative. The pre-commit hook runs `stratadoc check --staged`, which applies both halves to staged layers against `HEAD`. Anyone can skip a local hook with `git commit --no-verify`, which is why the CI job is the one that counts.

#### Why the gate watches the surface and not every change

If every edit to a layer forced an edit to its context file, people would learn to make a token edit to get past the check, and the files would fill with noise. Tying the gate to the public surface means it fires when the contract of the layer changes. Internal refactors, bug fixes inside a function, and changes to constant values pass without friction. The invariant test drift rule covers part of the remaining gap, because behaviour changes usually come with test changes.

## Surface extraction with tree-sitter

#### Why tree-sitter

stratadoc parses source code with tree-sitter, an incremental parsing library with maintained grammars for most languages. It gives one parsing API and one query language for every language stratadoc supports, it needs no compiler or interpreter for the analysed language, it parses a typical file in a few milliseconds, and its grammars are pinned through `Cargo.lock`, so the same input always produces the same tree.

The alternatives were language-native tools, such as `go/packages` for Go and the `ast` module for Python. They are more precise, because they see types and resolve names. They would also require each target language's toolchain in every CI job and pre-commit hook, plus a separate integration per language. A language server based approach (or a precomputed index such as SCIP) has the same cost and is slower to start. For the question stratadoc asks (did the declared contract of this directory change?), syntax is enough.

Each grammar ships a `queries/tags.scm` file that marks definitions for code navigation, and GitHub's code navigation uses those queries. stratadoc writes its own queries instead, in `src/surface/queries/`, because `tags.scm` captures names but not visibility rules or full signatures. The `tags.scm` files are a useful reference when adding a language.

#### How extraction works

Each language has a query file and a Rust module. The query selects candidate declarations and names each capture (`@func`, `@method`, `@type` and so on). The Rust module receives each capture, decides whether the declaration is public, and renders it with the canonical renderer. Imports are collected by the same query. A file with a syntax error is reported as an error with its position, because a surface read from a partly broken tree is not reliable.

#### What counts as the surface in Go

- Exported functions, rendered without their bodies.
- Methods whose name and receiver type are both exported. The receiver is rendered by type only (`func (*Server) ServeHTTP(...)`), so renaming the receiver variable does not change the surface.
- Exported types. A struct contributes one line for the type and one per exported field, including its tag (`field Session.UserID string \`json:"user_id"\``). An interface contributes one line for the type and one per exported method. An embedded type contributes an `embed` line, because embedding an exported type promotes its methods.
- Exported constants and variables, with their declared type when there is one, and without their values.
- Parameter names are kept. They do not affect callers in Go, but they make the surface readable in a lock file diff. A rename therefore needs an `--ack`.
- In Go every directory is its own package. If a subdirectory has no context file of its own, its entries are prefixed with its path (`util: func Clamp(v, lo, hi int) int`).

#### What counts as the surface in Python

- If a module defines `__all__` as a literal list or tuple of strings, a name is public when it is listed. Otherwise a name is public when it does not start with an underscore. A computed `__all__` (`base + [...]`, `+=`) is ignored and the underscore rule applies.
- Public functions, with decorators, parameters, defaults and annotations, rendered without their bodies.
- Public classes, and their methods whose names do not start with an underscore, plus dunder methods such as `__init__`, which define how the class is constructed and used. A method is rendered with its class (`def Invoice.add_line(self, text: str, *, qty: int = 1) -> None`).
- Public module-level variables, with their annotation when there is one.
- Names imported at module level and listed in `__all__`, which is how a package's `__init__.py` re-exports names (`__init__: from .invoice import Invoice`).
- Every entry is prefixed with its module path relative to the layer, because moving a function to another module changes how callers import it.
- Parameter names are kept, and here they are part of the contract, because callers can pass arguments by keyword.

#### Canonical rendering

The renderer in `src/surface/normalize.rs` collects the tokens of a declaration, skipping comments and any child the language module excludes (bodies, receiver names). String literals are kept as single tokens so their contents are never re-spaced. A comma directly before a closing bracket is dropped, because gofmt adds one to every multi-line parameter list. The tokens are then joined with spacing rules that depend only on the tokens themselves and on the kind of their parent node, for example no space before `)` or `,`, no space between a name and its parameter list, and a space after `func` only when a method receiver follows. Because the output depends only on the token sequence, any layout of the same declaration renders identically. The rules exist to make the output read like gofmt or black output, and a change to them is a change to the extractor version.

#### Extractor versions

Each language module has an extractor version (`go@1`, `python@1`) that is recorded in the lock. It is bumped whenever a change to a query or a renderer can change the output for unchanged input. When stratadoc finds a lock written by an older extractor, it reports that separately from a real surface change. The upgrade is done in its own pull request with `stratadoc lock --all --extractor-upgrade`, which refuses to run if any context file or surface changed for another reason, so an upgrade cannot hide a real change.

#### Limits of a syntax-only view

- No type information. A type alias that changes what it points to is visible, but a change in an imported type's definition is visible only in the layer that defines it.
- Python names created dynamically (`globals()[name] = ...`, `setattr` on a module, wildcard imports) are not seen.
- A Python function without annotations shows its parameter names and defaults but not the types it accepts.
- Conditional definitions (`if sys.version_info >= ...: def f(): ...`) are not at module level and are not seen.
- tree-sitter-go 0.25.0 reports an error for a one-line `const ( A = iota; b )` block without a final semicolon. gofmt never produces that layout, so formatted code is unaffected.

## Dependencies between layers

Imports are resolved to layers. A Go import path is resolved by removing the module path from `go.mod` and finding the layer that owns the remaining directory. A Python import is resolved against the configured `languages.python.source_roots`, with relative imports resolved from the importing file's package. Imports that resolve outside the repository (standard library, third-party packages) are ignored.

Three rules use the result. D001 fails when a layer imports another layer that is not in its `depends_on`. D002 warns when a declared dependency is never imported. D003 fails on a cycle between layers, unless the configuration allows it. A parent layer implicitly depends on nothing in its children, and a child may import its ancestors without declaring them, because ownership already ties them together.

Dependencies are not part of the surface hash. Adding an import of another layer requires adding it to `depends_on`, which is an edit to the context file, so the description is touched without a separate gate.

## Configuration

`stratadoc.toml` lives at the repository root. Unknown keys are rejected, so a typo fails loudly. Every key below is accepted, with the defaults shown, although a key has no effect until the milestone that uses it lands (section "Roadmap"). Two keys are not in the example: `rules.description_banned_prefixes`, the list of phrases a description must not start with, and `rules.allow_cycles`, which turns off rule D003. When `languages.python.source_roots` is absent it defaults to `["."]`, and when `outputs.mirror` is absent no mirror is written.

```toml
version = 1
context_file = "AGENTS.md"

[layers]
exclude = ["**/testdata/**", "**/vendor/**"]
# Directories that must be layers. A matching directory without a context
# file fails rule L001.
require = ["internal/*", "pkg/*", "src/*"]
# Where violations fail the check. Elsewhere they are reported as warnings,
# which is how an existing repository adopts stratadoc gradually.
enforce = ["**"]

[languages.python]
source_roots = ["src"]

[rules]
purpose_words = [20, 120]
description_max_chars = 200
ack_allowed = ["additive"]
invariant_test_drift = true
duplicate_paragraphs = "warn"

[outputs]
index = ".stratadoc/index.md"
mirror = ".stratadoc/tree"
claude_md = true
skills = "package"
```

## Commands

| Command | What it does | Status |
|---|---|---|
| `stratadoc surface <dir>` | Prints the surface of the layer at `dir`, as text or JSON | available |
| `stratadoc layers` | Lists every layer under the root | available |
| `stratadoc init` | Writes `stratadoc.toml` and stub context files for required layers. An existing context file is kept and its content is moved under a "Notes" heading | planned |
| `stratadoc check` | Runs every rule. `--staged` limits it to layers with staged changes, `--base <rev>` adds the transition check, `--format text\|json\|github\|agent` chooses the output | planned |
| `stratadoc lock [layer...]` | Records the current surface and context file hash. `--ack "reason"` accepts a surface change without a context file edit | planned |
| `stratadoc sync` | Rewrites generated blocks, the index, the mirror and the adapters | planned |
| `stratadoc explain <layer>` | Shows the surface diff against the lock, the change class, and what to do next | planned |
| `stratadoc hook install` | Installs the git pre-commit hook, or with `--claude`, the Claude Code hook | planned |

Exit codes are part of the interface: 0 for success, 1 when the check found violations, 2 for a usage or configuration error, and 3 for an internal error.

#### Rule catalogue

| Rule | Meaning |
|---|---|
| C001 | `stratadoc.toml` is invalid |
| L001 | A directory listed in `layers.require` has no context file |
| L002 | A layer has no lock file |
| F001 | Frontmatter is missing or invalid |
| F002 | A required section is missing |
| F003 | A section is outside its length bounds |
| F004 | Stub text from `init` is still present |
| F005 | The generated block differs from what `sync` would write |
| R001 | A reference does not resolve |
| D001 | An import of another layer is not declared in `depends_on` |
| D002 | A declared dependency is never imported (warning) |
| D003 | Layers depend on each other in a cycle |
| G001 | The surface differs from the lock |
| G002 | The context file changed since the lock |
| G003 | A test referenced by an invariant changed since the lock |
| G004 | The surface changed between base and head without a context file change or an allowed ack |
| G005 | The lock's version does not match the bump computed from the surfaces |
| O001 | An adapter, the index or the mirror is out of date |
| Q001 | A paragraph appears in more than one context file (warning) |

## Git and CI integration

The pre-commit hook runs `stratadoc check --staged`. It maps each staged file to its owning layer and checks only those layers, so its cost grows with the size of the change and not the size of the repository. stratadoc will ship a `.pre-commit-hooks.yaml` for the pre-commit framework and a snippet for lefthook, and `stratadoc hook install` writes a plain git hook for repositories that use neither.

The CI job runs `stratadoc check --base origin/main --format github`, which prints GitHub Actions annotations so that each violation appears on the line it refers to. A reusable GitHub Action will wrap the install and the call.

A `CODEOWNERS` entry for `**/AGENTS.md` and `**/.stratadoc.lock` sends every change to a description, and every acknowledged surface change, to the people who own the layer. This is the human half of the gate: stratadoc guarantees the question is asked, and the owners judge the answer.

A merge driver for lock files is planned. When two branches change the same layer, the driver recomputes the lock from the merged tree instead of leaving conflict markers, which is safe because the lock is derived data.

## Agent integration

#### Native readers of AGENTS.md

Codex, Cursor, GitHub Copilot's coding agent and several others read `AGENTS.md` files natively, using the closest one to the file being edited. For those agents, the context files work with no adapter.

#### Claude Code

Claude Code reads `CLAUDE.md`. Its documentation shows importing `AGENTS.md` from a `CLAUDE.md` with an `@AGENTS.md` line. It loads `CLAUDE.md` files above the working directory at launch, and files in subdirectories on demand, when it reads files in those directories. With `outputs.claude_md = true`, `sync` writes a `CLAUDE.md` containing `@AGENTS.md` next to each context file, so Claude Code picks up each layer's description exactly when it starts working in that layer. An import is used instead of a symlink because creating symlinks on Windows requires Administrator rights or Developer Mode.

For package-level layers, `sync` can also write a skill at `.claude/skills/<name>/SKILL.md` with the layer's name and description in the frontmatter and a one-line body pointing at the context file. Skill descriptions are visible to Claude from the start of a session, so this gives it a map of the main packages before it opens any of them. Only package-level layers get skills, because every skill description costs context in every session.

#### Keeping the agent itself honest

The git hook catches drift at commit time, which may be after an agent has finished its task and handed back. stratadoc will also ship a Claude Code `Stop` hook that runs `stratadoc check --changed --format agent`. When it exits with code 2, Claude Code blocks the stop and feeds the hook's stderr back to Claude, so the agent is told which layer's surface it changed and asked to update the description before it finishes. The hook checks the `stop_hook_active` field in its input to avoid looping. The `agent` output format is written as instructions: which file to edit, which sections, and which command to run afterwards.

#### The root index and the mirror

`sync` writes `.stratadoc/index.md`: one line per layer with its path, name, level, version and description, nested to follow the directory tree. Importing it from the root `CLAUDE.md` (or linking to it from the root `AGENTS.md`) gives an agent the whole map at session start without loading every context file.

With `outputs.mirror` set, `sync` also writes a tree of symlinks under `.stratadoc/tree/` that mirrors the layer structure and points at each context file. It lets a person or an agent read or search every description from one place (`grep -r retry .stratadoc/tree`). On Windows without symlink support the mirror is skipped with a warning and the index remains.

#### A server for agents

A later milestone adds `stratadoc mcp`, a Model Context Protocol server with tools such as `layer_context(path)`, which returns the context file of the layer that owns a path together with its ancestors, and `explain(layer)`.

## Adopting it in an existing repository

`stratadoc init` detects the languages in the repository, writes `stratadoc.toml`, and creates a stub context file in every directory matched by `layers.require` that lacks one. Existing `AGENTS.md` files are kept: their content is moved under a "Notes" heading and frontmatter is added, so nothing written by hand is lost.

Adoption is gradual. When `layers.enforce` is absent it defaults to every layer, but `init` on an existing repository writes it as an empty list, so every finding starts as a warning. The team writes context files layer by layer, runs `stratadoc lock` on each one when it is ready, and adds its path to `enforce`. From then on that layer is gated. A repository can sit in this mixed state for as long as it needs to.

## Worked example

This walks one change through the whole cycle, using the `internal/auth` layer from the test fixtures. The new `Refresh` line is the real output of the current `stratadoc surface` command on the fixture. The earlier version of the function, and the output of `check` and `lock`, show the planned behaviour.

The layer is locked at version 3.1.0, and its lock contains this line among others:

```
func Refresh(ctx context.Context, s *Session) (Session, error)
```

A developer, or an agent, adds a device binding to sessions and changes the function to take a device ID:

```go
func Refresh(ctx context.Context, s *Session, deviceID string) (Session, error) {
```

They commit. The pre-commit hook maps `session.go` to the `internal/auth` layer, recomputes its surface, and compares it with the lock. One line was removed and one added, so rule G001 fires and the commit stops:

```
internal/auth  G001  surface changed since the last lock (breaking)
  - func Refresh(ctx context.Context, s *Session) (Session, error)
  + func Refresh(ctx context.Context, s *Session, deviceID string) (Session, error)
  Update internal/auth/AGENTS.md, then run: stratadoc lock internal/auth
  Breaking changes cannot be acknowledged without a context file edit.
```

The developer adds an invariant to `internal/auth/AGENTS.md`:

```markdown
- A refreshed session is bound to the device that refreshed it.
  [test: TestRefreshBindsDevice]
```

They run `stratadoc lock internal/auth`. The command resolves the new `[test: ...]` reference, confirms that the context file hash changed, classifies the change as breaking, and writes the lock with version 4.0.0, the new surface line, the new context file hash, and a body hash for `TestRefreshBindsDevice`. `stratadoc sync` rewrites the generated block so the exports list shows the new signature.

The commit now passes. In the pull request, the reviewer sees the code change, the new invariant, and a lock diff in which the old and new signature sit next to each other. CI runs `stratadoc check --base origin/main`, which confirms that the surface changed, that the context file changed with it, and that 4.0.0 is the right bump from 3.1.0.

## Roadmap

#### M0: surface extraction (done)

Go and Python surface extraction with tree-sitter, layer discovery and ownership, the `surface` and `layers` commands, and fixture tests for formatting independence and repeatability.

#### M1: context file rules

A parser for the context file (frontmatter, sections, references, generated block markers), rules F001 to F004 and R001, reference resolution for files, symbols and tests, and a first `check` that runs without locks.

#### M2: locks and the change gate

The lock file, `lock` with `--ack`, rules G001 to G005, the transition check with `--base`, `--staged`, `explain`, and the `github` output format.

#### M3: dependencies and generated content

Import resolution for Go and Python, rules D001 to D003, `sync` with the generated block, index, mirror, `CLAUDE.md` adapters and skills, and rules F005 and O001.

#### M4: integrations and dogfooding

`init` with adoption of existing files, the pre-commit framework hook, the GitHub Action, the Claude Code `Stop` hook with the `agent` output format, and a Rust extractor so that stratadoc gates its own source tree.

#### M5: reach

TypeScript and JavaScript extraction, the MCP server, a content-hash cache for large repositories, and the lock file merge driver.

## Decisions and alternatives

#### AGENTS.md as the context file, rather than a separate LAYER.md

A separate file would keep descriptions apart from agent instructions, but every agent would then need an adapter to find it. Using `AGENTS.md` means most agents read the files with no setup, and the fixed sections keep description (Purpose, Invariants) and instruction (Commands, Gotchas) apart inside one file. The name is configurable for teams that prefer otherwise.

#### One lock per layer, rather than one for the repository

A single lock would be easier to find but would conflict in almost every pull request in an active repository.

#### Storing surface lines, rather than only a hash

Storing the lines makes lock diffs readable and lets stratadoc classify a change without git. The cost is lock file size, which is acceptable at a few hundred lines for a large package.

#### Rust for the tool

tree-sitter is written in C with first-class Rust bindings, and its grammars are published as crates. The Go bindings, including the official ones, use cgo, which makes cross-compiling the tool for several platforms require a C toolchain per target. A Python implementation would be quick to write but would need a Python environment in every repository that uses it. Rust gives a single static binary that a pre-commit hook or CI job can download and run.

#### An advisory model reviewer, kept outside the check

A model can notice that a description contradicts the code, which no deterministic rule can. It is planned as a separate command that comments on pull requests and never affects the exit code of `check`.

## Verification notes

These were checked on 2 December 2026.

- Crate versions, from `cargo search` and the committed `Cargo.lock`: tree-sitter 0.27.2, tree-sitter-go 0.25.0, tree-sitter-python 0.25.0. tree-sitter 0.27.2 declares `rust-version = "1.90"`, which is the highest among the dependencies, so `Cargo.toml` sets 1.90. The code also uses let-chains, which were stabilized in Rust 1.88 for the 2024 edition only.
- tree-sitter 0.27 changed two things that many examples online still show the old way. `QueryMatch::captures` is now a method (`m.captures()`), not a public field, and `Node::kind()` returns `&'tree str` instead of `&'static str`. Iterating query matches requires `tree_sitter::StreamingIterator` in scope.
- tree-sitter-go 0.25.0 inserts a MISSING node into a one-line `const ( A int = iota; b )` block. This was found while writing the fixtures and is listed in the section "Limits of a syntax-only view".
- Claude Code behaviour, from code.claude.com: nested `CLAUDE.md` files load on demand; nested `.claude/skills/` directories are discovered on demand; `@AGENTS.md` imports work; a `Stop` hook that exits with code 2 prevents Claude from stopping and passes stderr to it. A bug report against the VS Code extension (anthropics/claude-code issue 24987) says nested `CLAUDE.md` files were not loaded there, so the adapter should be tested in each environment it targets.
- Whether Claude Code follows a symlinked `SKILL.md` was not verified, which is why generated skills are small files rather than symlinks.
- The AGENTS.md convention, as described on its site and by tools that implement it: the closest file to the edited file takes precedence.
- The name: `strata` was taken on crates.io, and stratalint installs a `strata` command for architecture linting with `init` and `check` subcommands. `stratadoc` returned no results on crates.io. StrataDOC is also the name of Stratus Technologies' product documentation site, which is unrelated software; trademarks were not checked.

## What you see / what is causing it

| What you see | What is causing it |
|---|---|
| G001 after changing a function signature | The surface no longer matches the lock. Update the context file, then run `stratadoc lock` on the layer |
| G001 does not fire after a large internal refactor | The public surface did not change, which is intended. If behaviour changed, the invariant tests usually changed too and G003 fires |
| G002 right after editing a context file | The description changed since the last lock. Run `stratadoc lock` on the layer |
| `lock` refuses to record a breaking change with `--ack` | `rules.ack_allowed` does not include `breaking`. Edit the context file instead |
| G004 in CI but the local check passed | The lock was updated without a context file change or an allowed ack, which only the transition check against the base branch can see |
| G005 | The lock's version was edited by hand or written by an older stratadoc. Re-run `stratadoc lock` |
| Every lock reports an extractor change after an upgrade | The extractor version changed. Run `stratadoc lock --all --extractor-upgrade` in a separate pull request |
| "syntax error near line N" | tree-sitter could not parse the file. Fix the syntax; stratadoc does not read surfaces from broken files |
| A subdirectory's functions appear with a prefix such as `util:` | The subdirectory has no context file of its own, so its parent layer owns it |
| Claude Code does not seem to read a layer's description | Claude Code reads `CLAUDE.md`, not `AGENTS.md`. Run `sync` with `outputs.claude_md = true`, and confirm with `/context` that the file loaded |
