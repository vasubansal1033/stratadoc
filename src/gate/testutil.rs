//! Shared helpers for gate unit tests: a one-layer Python repository in a
//! temporary directory.

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::config::Config;
use crate::doc::{self, ContextFile};
use crate::surface::{self, Surface};

pub const PURPOSE: &str = "Owns the greeting helpers used by the rest of the program: it builds a greeting for a name, and it keeps the wording in one place so callers never format greetings themselves.";

pub fn doc_text(extra_invariant: &str) -> String {
    format!(
        "---\nname: greet\ndescription: Builds greetings.\nlevel: module\n---\n\n## Purpose\n\n{PURPOSE}\n\n## Invariants\n\n- Greets by name. [test: test_greet]\n{extra_invariant}\n## Start here\n\n- [symbol: greet] builds the text.\n"
    )
}

pub const SRC: &str = "def greet(name):\n    return 'hi ' + name\n";
pub const TEST_SRC: &str = "def test_greet():\n    assert 1 == 1\n";

pub struct Repo {
    pub dir: TempDir,
    pub cfg: Config,
}

impl Repo {
    pub fn new() -> Repo {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("AGENTS.md"), doc_text("")).unwrap();
        fs::write(dir.path().join("greet.py"), SRC).unwrap();
        fs::write(dir.path().join("test_greet.py"), TEST_SRC).unwrap();
        Repo {
            dir,
            cfg: Config::parse("version = 1\n").unwrap(),
        }
    }

    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    pub fn write(&self, name: &str, text: &str) {
        fs::write(self.root().join(name), text).unwrap();
    }

    pub fn load(&self) -> (ContextFile, Surface) {
        let doc = doc::load(&self.root().join("AGENTS.md")).unwrap();
        let surface = surface::extract_layer(self.root(), self.root(), &self.cfg).unwrap();
        (doc, surface)
    }
}
