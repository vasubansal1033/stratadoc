## stratadoc

stratadoc keeps the `AGENTS.md` files in a codebase true to the code. Each package gets a short description that coding agents read before they work in it. stratadoc generates the parts that can be computed, checks the references in the parts people write, and fails the commit when a package's API or dependencies change without its description changing too.

It supports Go, Python and Rust. The check reads only the files in the repository, so it gives the same answer on every machine and needs no network, language model or language toolchain.

## The problem

Agents such as Claude Code, Codex and Cursor read `AGENTS.md` (or `CLAUDE.md`) to learn how a directory works: what it is for, what it must never do, and where to start reading. In a real codebase these files are written once and then left alone. After a few months, `payments/AGENTS.md` describes a `Charge` function that no longer has that signature, and `orders/AGENTS.md` claims it never touches payments, although it now calls them directly. Agents trust these files, so stale ones lead them to confident, wrong changes.

Code review does not catch this, because a diff to `orders.go` gives the reviewer no reason to open `AGENTS.md`.

## What it does for a codebase

Take a small Go service with three packages, each with its own `AGENTS.md`:

```
internal/
  orders/     AGENTS.md  orders.go
  payments/   AGENTS.md  payments.go
  store/      AGENTS.md  store.go
```

#### It gives agents a map of the repository

`stratadoc sync` writes a one-line-per-package index that an agent can read at the start of a session, instead of opening every directory:

```markdown
# Layer index

- `internal/orders` — `orders` (package, 0.1.0): Creates and stores customer orders.
- `internal/payments` — `payments` (package, 0.1.0): Captures card payments for orders exactly once.
- `internal/store` — `store` (package, 0.1.0): Persists orders and payments behind one DB interface.
```

It also writes a `CLAUDE.md` next to each `AGENTS.md` (Claude Code reads that name), and a skill in `.claude/skills/<name>/` for each package, so Claude knows the packages exist before it opens any of them.

#### It writes the facts so nobody has to

The end of each `AGENTS.md` holds a block that stratadoc generates from the code: the package's exported API, the packages it imports, and its child packages. People write the rest (purpose, invariants, where to start), and stratadoc checks that every `[test: ...]`, `[symbol: ...]` and `[file: ...]` reference in it still points at something real.

```markdown
## Invariants

- Charging the same order twice captures once.
  [test: TestChargeIsIdempotent]

<!-- stratadoc:generated:start -->
### Exports

- `func Charge(ctx context.Context, db store.DB, orderID string, cents int64) error`

### Dependencies

- `internal/store`
<!-- stratadoc:generated:end -->
```

#### It catches the change that makes a description wrong

An agent is asked to charge customers when an order is placed. It adds an idempotency key to `payments.Charge` and calls it from `orders.Place`. The code compiles and the tests pass, but two descriptions are now wrong. `stratadoc check` (run by the pre-commit hook, in CI, or by the agent's own `Stop` hook) reports both:

```
$ stratadoc check
internal/orders  D001  imports layer internal/payments which is not in depends_on
  at internal/orders/orders.go:6
  add internal/payments to depends_on in internal/orders/AGENTS.md
internal/orders  F005  generated block differs from what `sync` would write
  at internal/orders/AGENTS.md:22
  run: stratadoc sync
internal/payments  F005  generated block differs from what `sync` would write
  at internal/payments/AGENTS.md:22
  run: stratadoc sync
internal/payments  G001  surface changed since the last lock (breaking)
  - func Charge(ctx context.Context, db store.DB, orderID string, cents int64) error
  + func Charge(ctx context.Context, db store.DB, orderID string, cents int64, idempotencyKey string) error
  Update internal/payments/AGENTS.md, then run: stratadoc lock internal/payments
  Breaking changes cannot be acknowledged without a context file edit.
4 error(s), 0 warning(s)
```

`D001` means `orders` now depends on `payments` without declaring it, which is an architectural change someone should see. `G001` means the public API of `payments` changed, so its description needs a second look. With `--format agent`, the same findings are written as instructions (which file to edit, which sections to review, which command to run next), so an agent can fix them itself before it reports that it is done.

#### It makes the fix visible in review

The agent adds `internal/payments` to `depends_on` in `orders/AGENTS.md`, updates the invariant in `payments/AGENTS.md` to mention the idempotency key, and records the new state:

```
$ stratadoc lock internal/orders internal/payments
internal/orders: 0.1.0 -> 0.1.1 (doc)
internal/payments: 0.1.0 -> 1.0.0 (breaking)
$ stratadoc sync
$ stratadoc check
ok: no findings
```

Each package's `.stratadoc.lock` stores its API line by line, so the pull request shows the code change, the description change, and this diff next to each other:

```diff
-version = "0.1.0"
+version = "1.0.0"
 surface = [
-  "func Charge(ctx context.Context, db store.DB, orderID string, cents int64) error",
+  "func Charge(ctx context.Context, db store.DB, orderID string, cents int64, idempotencyKey string) error",
 ]
```

Changes inside a function body, refactors and reformatting leave the API unchanged, so they pass without any of this. A new exported function is an additive change and can be accepted without editing the description, with `stratadoc lock --ack "reason"`; the reason is stored in the lock where reviewers see it. A hand-edited lock is caught in CI by `stratadoc check --base origin/main`.

## Install

You need Rust 1.90 or newer and a C compiler (on macOS, the Xcode command line tools).

```sh
git clone https://github.com/vasubansal1033/stratadoc
cd stratadoc
cargo install --path .
```

To try it without setting anything up, run it against the test fixtures:

```sh
stratadoc layers --root tests/fixtures/repo
stratadoc surface tests/fixtures/repo/internal/auth
stratadoc surface tests/fixtures/repo/py/billing --format json
```

## Add it to your repository

Run `init` at the repository root. It writes `stratadoc.toml` and a stub `AGENTS.md` in every directory listed in `layers.require` (by default it proposes directories such as `internal/*` and `src/*`). An existing `AGENTS.md` keeps its text under a "Notes" heading.

```sh
stratadoc init
```

Fill in the stubs, then record the first locks and generate the outputs:

```sh
stratadoc lock --all
stratadoc sync
stratadoc check
```

`init` writes `enforce = []`, so every finding starts as a warning. Once a layer's description is in good shape, add its path to `layers.enforce` in `stratadoc.toml` and its findings start failing the check. This lets a large repository adopt stratadoc one package at a time.

Then wire the check into the places where changes happen:

```sh
stratadoc hook install            # git pre-commit hook: runs check --staged
stratadoc hook install --claude   # Claude Code Stop hook: the agent fixes findings before it finishes
```

```yaml
# .github/workflows/stratadoc.yml
on: pull_request
jobs:
  stratadoc:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: vasubansal1033/stratadoc@main   # annotates findings on the pull request
```

For the pre-commit framework, use the `stratadoc` hook from this repository's `.pre-commit-hooks.yaml`; a lefthook snippet is in `docs/integrations/lefthook.yml`.

## Commands

| Command | What it does |
|---|---|
| `stratadoc check` | Runs every rule. `--staged` for pre-commit, `--base origin/main` for CI, `--format text\|json\|github\|agent` |
| `stratadoc lock <layer>` | Records a layer's API and description; `--ack "reason"` accepts an additive change |
| `stratadoc sync` | Rewrites generated blocks, the index, `CLAUDE.md` adapters and skills |
| `stratadoc explain <layer>` | Shows what changed since the lock and what to do next |
| `stratadoc surface <dir>` | Prints a layer's API as text or JSON |
| `stratadoc layers` | Lists every layer |
| `stratadoc init` | Adds stratadoc to an existing repository, keeping existing `AGENTS.md` text |
| `stratadoc hook install` | Installs the git pre-commit hook, or a Claude Code `Stop` hook with `--claude` |

The file format, every rule and the reasoning behind them are in [docs/design.md](docs/design.md).

## Common problems

| What you see | What is causing it |
|---|---|
| `G001` after changing a function signature | The API no longer matches the lock. Update `AGENTS.md`, then run `stratadoc lock` on the layer. |
| `D001` after adding an import | The code now uses another layer that `depends_on` does not list. Add it, or remove the import. |
| `F005` or `O001` | Generated content is out of date. Run `stratadoc sync`. |
| `R001` | A `[test: ...]`, `[symbol: ...]` or `[file: ...]` reference points at something that was renamed or deleted. |
| `lock` refuses `--ack` | Breaking changes need an `AGENTS.md` edit. Only additive changes can be acknowledged by default. |
| No failure after a large refactor | The public API did not change, which is intended. |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). The repository uses its own format: each directory under `src/` has an `AGENTS.md`.

## License

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your option.
