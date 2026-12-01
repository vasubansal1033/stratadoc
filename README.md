## stratadoc

stratadoc keeps per-directory context files for coding agents in step with the code they describe. Each directory that matters gets an `AGENTS.md` in a fixed format. stratadoc extracts the directory's public surface with tree-sitter, records it in a lock file next to the context file, and fails a commit or pull request when the surface changes but the description does not. The check reads only the files in the repository, so it gives the same answer on every machine and needs no network, model or language toolchain.

The motivation and the full design, including the context file format, the lock file and the change gate, are in [docs/design.md](docs/design.md).

## Status

Early development. Milestone M0 is done: Go and Python surface extraction, layer discovery, and the `surface` and `layers` commands. The `init`, `check`, `lock` and `sync` commands are designed but not built; they exit with code 2. The section "Roadmap" in the design document lists what comes next.

## Install

stratadoc needs Rust 1.90 or newer and a C compiler, because the tree-sitter grammars are compiled from C. On macOS the Xcode command line tools provide the compiler.

```sh
git clone https://github.com/vasubansal1033/stratadoc
cd stratadoc
cargo install --path .
```

## Try it

The test fixtures are small Go and Python repositories, so you can try the tool without setting anything up.

```sh
$ stratadoc layers --root tests/fixtures/repo
internal/auth
internal/auth/mfa
py/billing

$ stratadoc surface tests/fixtures/repo/internal/auth
layer       internal/auth
hash        sha256:df1f976cd42fc061c80be77af7eefc08ae25de75396fb162790b9de7a8b0d4ad
extractors  go@1
files       3

exports (17)
  const KindUser
  const MaxTTL time.Duration
  embed Session store.Record
  ...
  func Refresh(ctx context.Context, s *Session, deviceID string) (Session, error)
  ...
```

Add `--format json` for machine-readable output. To see that formatting does not affect the result, compare the hash above with the one for `tests/fixtures/reformatted/internal/auth`, which has the same declarations written with different layout, comments, bodies and constant values.

## How it fits into a workflow

Once the change gate lands, the cycle looks like this: a developer or an agent changes an exported function; the pre-commit hook reports that the layer's surface no longer matches its lock; they update the layer's `AGENTS.md`, run `stratadoc lock`, and commit. CI repeats the check against the base branch so that a skipped hook or a hand-edited lock is caught. The section "Worked example" in the design document walks through this with real output.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). The repository uses its own format: each directory under `src/` has an `AGENTS.md` that follows the schema in the design document.

## License

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your option.
