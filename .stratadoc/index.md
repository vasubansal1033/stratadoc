# Layer index

- `.` — `stratadoc` (package, 0.1.0): CLI that keeps per-directory agent context files in step with each directory's public surface.
  - `src/check` — `check` (module, 0.1.0): Runs every rule over the selected layers and reports findings in the requested format.
  - `src/cli` — `cli` (module, 0.1.0): Parses arguments, calls the library and formats results; owns the exit code contract.
  - `src/deps` — `deps` (module, 0.1.0): Resolves each layer's imports to other layers and enforces the declared dependencies.
  - `src/doc` — `doc` (module, 0.1.0): Parses context files into frontmatter, sections and references, and applies the structural rules.
  - `src/gate` — `gate` (module, 0.1.0): Compares surfaces and context files with their locks and records new locks.
  - `src/hook` — `hook` (module, 0.1.0): Installs the git pre-commit hook and the Claude Code Stop hook that run the check.
  - `src/init` — `init` (module, 0.1.0): Creates stratadoc.toml and stub context files, adopting existing ones without losing text.
  - `src/layer` — `layer` (module, 0.1.0): Finds layers and decides which files each layer owns, in a stable order.
  - `src/lock` — `lock` (module, 0.1.0): Reads and writes lock files, diffs surfaces and classifies changes into semver bumps.
  - `src/resolve` — `resolve` (module, 0.1.0): Resolves file, symbol and test references in context files and hashes referenced test bodies.
  - `src/surface` — `surface` (package, 0.1.0): Extracts each layer's public surface from Go, Python and Rust with tree-sitter and hashes it.
  - `src/sync` — `sync` (module, 0.1.0): Writes generated blocks, the root index, the mirror and agent adapters from the code.
