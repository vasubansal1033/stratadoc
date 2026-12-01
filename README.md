## stratadoc

stratadoc stops `AGENTS.md` files from going stale. It notices when the public API of a directory changes, and it fails the commit until someone updates that directory's `AGENTS.md` to match.

It works for Go, Python and Rust code. The check only reads files in the repository, so it gives the same answer on every machine and needs no network access, language model or language toolchain.

## The problem

Coding agents such as Claude Code, Codex and Cursor read `AGENTS.md` (or `CLAUDE.md`) files to learn how a directory works. These files are usually written once and rarely updated. A few months later, `internal/auth/AGENTS.md` still says "call `Refresh(ctx, session)`", but the function now takes a device ID as well. The agent trusts the file and writes code that does not compile, or worse, code that compiles and does the wrong thing.

Code review does not catch this. A reviewer looking at a diff to `session.go` has no reason to open `AGENTS.md`, so the description drifts away from the code one pull request at a time.

## How it works

1. Every directory with an `AGENTS.md` is a **layer**. The file follows a small fixed format: frontmatter, a few required sections, and a block that stratadoc generates.
2. stratadoc parses the layer's source files with tree-sitter and extracts its **surface**: the exported functions, types, fields and constants, one line each.
3. `stratadoc lock` records that surface in a `.stratadoc.lock` file next to `AGENTS.md`.
4. `stratadoc check` runs in a pre-commit hook and in CI. When the surface no longer matches the lock, the check fails and tells you which declarations changed. You update `AGENTS.md`, run `stratadoc lock`, and commit.

Internal changes (a bug fix inside a function, a refactor, reformatting the file) leave the surface unchanged, so they pass without any extra work. The gate fires only when the contract of a layer changes.

## Example: changing a function signature

> The `check` and `lock` commands are still being built (see Status). The output below shows the designed behaviour.

Someone changes `Refresh` in `internal/auth/session.go` to take a device ID:

```go
func Refresh(ctx context.Context, s *Session, deviceID string) (Session, error) {
```

The pre-commit hook stops the commit:

```
internal/auth  G001  surface changed since the last lock (breaking)
  - func Refresh(ctx context.Context, s *Session) (Session, error)
  + func Refresh(ctx context.Context, s *Session, deviceID string) (Session, error)
  Update internal/auth/AGENTS.md, then run: stratadoc lock internal/auth
  Breaking changes cannot be acknowledged without a context file edit.
```

They add a line to `internal/auth/AGENTS.md` that describes the new behaviour and names the test that proves it:

```markdown
- A refreshed session is bound to the device that refreshed it.
  [test: TestRefreshBindsDevice]
```

Then they record the new state and commit:

```sh
stratadoc lock internal/auth   # surface changed and AGENTS.md changed: OK, version 3.1.0 -> 4.0.0
git commit -am "Bind refreshed sessions to a device"
```

In the pull request, the reviewer sees the code change, the updated description and the lock file diff side by side. For an additive change, such as a new exported function, you can skip the description edit with `stratadoc lock --ack "reason"`, and the reason is recorded in the lock file where reviewers can see it.

## What an AGENTS.md looks like

```markdown
---
name: auth-session
description: Issues, refreshes and revokes login sessions for the HTTP API.
level: package
depends_on: [internal/store, internal/tokens]
---

## Purpose

Owns the lifecycle of a user session after login: issuing, refreshing before
expiry, and revoking on logout. It does not check credentials; that happens
in internal/login.

## Invariants

- A refresh token can be used once; using it again revokes the session.
  [test: TestRefreshRotates]

## Start here

- [symbol: Refresh] is the entry point for every token refresh.

<!-- stratadoc:generated:start -->
...exports, dependencies and child layers, written by `stratadoc sync`...
<!-- stratadoc:generated:end -->
```

The references in square brackets are checked. If `TestRefreshRotates` is renamed or `Refresh` is deleted, the check fails and points at the broken line. The full format, including which sections are required, is in [docs/design.md](docs/design.md), section "The context file".

## Try it

You need Rust 1.90 or newer and a C compiler (on macOS, the Xcode command line tools).

```sh
git clone https://github.com/vasubansal1033/stratadoc
cd stratadoc
cargo install --path .
```

The test fixtures are small Go and Python repositories you can run the commands against.

List the layers in a repository:

```sh
$ stratadoc layers --root tests/fixtures/repo
internal/auth
internal/auth/mfa
py/billing
```

Show the surface of a Go layer:

```sh
$ stratadoc surface tests/fixtures/repo/internal/auth
layer       internal/auth
hash        sha256:df1f976cd42fc061c80be77af7eefc08ae25de75396fb162790b9de7a8b0d4ad
extractors  go@1
files       3

exports (17)
  const MaxTTL time.Duration
  field Session.UserID string `json:"user_id"`
  func (*Server) ServeHTTP(w http.ResponseWriter, r *http.Request)
  func Refresh(ctx context.Context, s *Session, deviceID string) (Session, error)
  method Store.Get(ctx context.Context, id string) (*Session, error)
  type Session struct
  util: func Clamp(v, lo, hi int) int
  ...
```

Show the surface of a Python package. Each line is prefixed with its module, because moving a function to another module changes how callers import it:

```sh
$ stratadoc surface tests/fixtures/repo/py/billing
...
exports (8)
  __init__: from .invoice import Invoice
  invoice: async def total(invoices: list["Invoice"], currency: Optional[str] = None) -> decimal.Decimal
  invoice: def Invoice.add_line(self, text: str, *, qty: int = 1) -> None
  ...
```

Check that formatting does not matter. The `reformatted` fixture has the same declarations with different layout, comments, function bodies and constant values, and it produces the same hash:

```sh
$ stratadoc surface tests/fixtures/reformatted/internal/auth | grep hash
hash        sha256:df1f976cd42fc061c80be77af7eefc08ae25de75396fb162790b9de7a8b0d4ad
```

Add `--format json` to either command for machine-readable output.

## Status

Early development. Surface extraction for Go, Python and Rust, layer discovery, context file parsing, reference resolution, lock files and dependency resolution are built. The commands that tie them together are in progress.

| Command | What it does | Status |
|---|---|---|
| `stratadoc layers` | Lists every layer | available |
| `stratadoc surface <dir>` | Prints a layer's surface as text or JSON | available |
| `stratadoc check` | Runs every rule; `--staged` for hooks, `--base origin/main` for CI | in progress |
| `stratadoc lock <layer>` | Records the surface; `--ack "reason"` accepts an additive change | in progress |
| `stratadoc explain <layer>` | Shows what changed since the lock and what to do next | in progress |
| `stratadoc sync` | Rewrites generated blocks, the root index and `CLAUDE.md` adapters | in progress |
| `stratadoc init` | Adds stratadoc to an existing repository, keeping existing `AGENTS.md` text | planned |
| `stratadoc hook install` | Installs the git pre-commit hook, or a Claude Code `Stop` hook with `--claude` | planned |

Commands that are not built yet exit with code 2. The roadmap is in [docs/design.md](docs/design.md), section "Roadmap".

## Common problems

| What you see | What is causing it |
|---|---|
| G001 after changing a function signature | The surface no longer matches the lock. Update `AGENTS.md`, then run `stratadoc lock` on the layer. |
| No failure after a large internal refactor | The public surface did not change, which is intended. |
| `lock` refuses `--ack` for a breaking change | Breaking changes need an `AGENTS.md` edit. Only additive changes can be acknowledged by default. |
| Functions from a subdirectory appear with a prefix such as `util:` | That subdirectory has no `AGENTS.md`, so its parent layer owns it. |
| "syntax error near line N" | tree-sitter could not parse the file. stratadoc does not read a surface from a broken file. |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup and the rules the code keeps, and [docs/design.md](docs/design.md) for the full design. The repository uses its own format: each directory under `src/` has an `AGENTS.md`.

## License

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your option.
