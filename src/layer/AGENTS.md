---
name: layer
description: Finds layers and decides which files each layer owns, in a stable order.
level: module
owners: [vasubansal1033]
depends_on: [.]
---

## Purpose

Walks the repository to find every directory that has a context file, and for a
given layer lists the files it owns: everything below it except subdirectories
that are layers of their own, paths matched by layers.exclude, and files ignored
by git. Every list it returns is sorted by its slash-separated relative path so
that output never depends on file system order.

## Invariants

- A subdirectory with its own context file is not owned by its parent.
  [test: /tests/surface.rs::child_layers_and_test_files_are_not_owned]
- Layers are listed in sorted order.
  [test: /tests/surface.rs::layers_are_discovered_in_sorted_order]

## Start here

- [symbol: owned_files] is where ownership is decided.
- [symbol: rel_path] produces every path that appears in output.

## Gotchas

- The walker respects .gitignore even outside a git repository (require_git is false), so fixtures behave the same with or without a .git directory.

<!-- stratadoc:generated:start -->
### Exports

- `fn discover(root: &Path, cfg: &Config) -> Result<Vec<String>>`
- `fn is_excluded(root: &Path, dir: &Path, cfg: &Config) -> Result<bool>`
- `fn owned_files(root: &Path, layer_dir: &Path, cfg: &Config) -> Result<Vec<PathBuf>>`
- `fn rel_path(root: &Path, path: &Path) -> String`

### Dependencies

- `.`

### Child layers

_None._
<!-- stratadoc:generated:end -->
