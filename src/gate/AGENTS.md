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

- The signatures in mod.rs were fixed by stream S0 (see docs/streams.md) because other modules call them. Add new items instead of changing them.
- An extractor upgrade cannot tell a real surface change from an output change of the new extractor, so it only checks the context file and invariant tests, and G004 is skipped when the extractors differ between base and head.

<!-- stratadoc:generated:start -->
_Written by `stratadoc sync` once milestone M4 (Rust extractor) lands. Until then this block is intentionally empty._
<!-- stratadoc:generated:end -->
