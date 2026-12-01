---
name: gate
description: Compares surfaces and context files with their locks and records new locks.
level: module
owners: [vasubansal1033]
depends_on: [., src/doc, src/layer, src/lock, src/resolve, src/surface]
---

## Purpose

The change gate. The tree check compares a layer's current surface, context
file hash and invariant test hashes with its lock (L002, G001 to G003). The
transition check reads locks at a base revision with git and compares them with
the tree (G004, G005). The lock command records a new lock only when the context
file changed or an allowed acknowledgement is given, and explain shows what
differs and what to do next.

## Invariants

- A layer with no lock file is L002, and a changed surface is G001 with the
  removed and added lines. [test: missing_lock_is_l002]
- A surface change reports its class and diff lines.
  [test: changed_surface_is_g001_with_diff_lines]
- An edited context file is G002, and a changed invariant test body is G003.
  [test: changed_doc_is_g002]
- A hand-edited lock that changes the surface without a context file change or
  an allowed ack is G004. [test: hand_edited_lock_without_doc_change_is_g004]
- The lock version must equal the bump computed from the two surfaces (G005).
  [test: wrong_version_bump_is_g005]
- lock refuses a breaking change that is only acknowledged.
  [test: breaking_change_cannot_be_acked]
- lock refuses while references do not resolve.
  [test: unresolved_reference_blocks_locking]
- An extractor upgrade refuses when anything else changed.
  [test: extractor_upgrade_refuses_when_doc_also_changed]

## Start here

- [symbol: tree_check] implements L002 and G001 to G003.
- [symbol: transition_check] implements G004 and G005; it is the only code here that runs git.
- [symbol: lock] and [symbol: explain] are the commands; [file: lock_cmd.rs] holds the lock rules.
- [file: state.rs] compares one layer with its lock for all of them.

## Gotchas

- An extractor upgrade cannot tell a real surface change from an output change of the new extractor, so it only checks the context file and invariant tests, and G004 is skipped when the extractors differ between base and head.

<!-- stratadoc:generated:start -->
### Exports

- `field LockOptions.ack: Option<String>`
- `field LockOptions.all: bool`
- `field LockOptions.extractor_upgrade: bool`
- `field LockOptions.layers: Vec<PathBuf>`
- `fn explain(root: &Path, cfg: &Config, layer: &Path) -> Result<ExitCode>`
- `fn lock(root: &Path, cfg: &Config, opts: &LockOptions) -> Result<ExitCode>`
- `fn transition_check(root: &Path, cfg: &Config, base: &str, layers: &[String]) -> Result<Vec<Finding>>`
- `fn tree_check(root: &Path, cfg: &Config, layer: &str, doc: &ContextFile, surface: &Surface) -> Result<Vec<Finding>>`
- `struct LockOptions`
- `testutil: const PURPOSE: &str`
- `testutil: const SRC: &str`
- `testutil: const TEST_SRC: &str`
- `testutil: field Repo.cfg: Config`
- `testutil: field Repo.dir: TempDir`
- `testutil: fn Repo.load(&self) -> (ContextFile, Surface)`
- `testutil: fn Repo.new() -> Repo`
- `testutil: fn Repo.root(&self) -> &Path`
- `testutil: fn Repo.write(&self, name: &str, text: &str)`
- `testutil: fn doc_text(extra_invariant: &str) -> String`
- `testutil: struct Repo`

### Dependencies

- `.`
- `src/doc`
- `src/layer`
- `src/lock`
- `src/resolve`
- `src/surface`

### Child layers

_None._
<!-- stratadoc:generated:end -->
