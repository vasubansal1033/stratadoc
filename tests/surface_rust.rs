//! Rust surface extraction through `extract_layer`, on trees built in a
//! temporary directory.

use std::fs;
use std::path::Path;

use stratadoc::config::Config;
use stratadoc::surface::{self, Surface};

fn write(root: &Path, rel: &str, body: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn extract(root: &Path, layer: &str) -> anyhow::Result<Surface> {
    surface::extract_layer(root, &root.join(layer), &Config::default())
}

const LIB: &str = "pub mod lock;\nuse std::path::Path;\n\npub struct Lock { pub version: String, secret: u8 }\n\nimpl Lock {\n    pub fn render(&self) -> String { String::new() }\n    fn private(&self) {}\n}\n\npub fn parse(text: &str) -> Result<Lock, Error> { todo!() }\n\n#[cfg(test)]\nmod tests {\n    pub fn helper() {}\n}\n";
const DIFF: &str = "use crate::Lock;\npub enum Class { Breaking, Additive = 2 }\npub fn classify(old: &[String], new: &[String]) -> Class { Class::Breaking }\npub(crate) fn internal() {}\n";

fn tree() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "AGENTS.md", "");
    write(root, "lib.rs", LIB);
    write(root, "lock/mod.rs", "pub fn open() {}\n");
    write(root, "lock/diff.rs", DIFF);
    write(root, "tests/cli.rs", "pub fn only_in_tests() {}\n");
    write(root, "tests.rs", "pub fn also_tests() {}\n");
    dir
}

#[test]
fn rust_surface_matches_golden() {
    let dir = tree();
    let s = extract(dir.path(), "").unwrap();
    let expected = [
        "field Lock.version: String",
        "fn Lock.render(&self) -> String",
        "fn parse(text: &str) -> Result<Lock, Error>",
        "lock: fn open()",
        "lock::diff: enum Class",
        "lock::diff: fn classify(old: &[String], new: &[String]) -> Class",
        "lock::diff: variant Class.Additive",
        "lock::diff: variant Class.Breaking",
        "struct Lock",
    ];
    assert_eq!(s.entries, expected);
    assert_eq!(s.extractors, ["rust@1"]);
    assert_eq!(s.imports, ["crate::Lock", "std::path::Path"]);
}

#[test]
fn test_files_and_child_layers_are_not_owned() {
    let dir = tree();
    write(dir.path(), "child/AGENTS.md", "");
    write(dir.path(), "child/lib.rs", "pub fn child_only() {}\n");
    let s = extract(dir.path(), "").unwrap();
    assert!(!s.entries.iter().any(|e| e.contains("child_only")));
    assert!(!s.entries.iter().any(|e| e.contains("tests")));
    assert!(!s.files.iter().any(|f| f.contains("tests")));
}

#[test]
fn a_tests_directory_above_the_layer_does_not_hide_its_files() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "tests/fixtures/x/AGENTS.md", "");
    write(
        dir.path(),
        "tests/fixtures/x/lib.rs",
        "pub fn visible() {}\n",
    );
    let s = extract(dir.path(), "tests/fixtures/x").unwrap();
    assert_eq!(s.entries, ["fn visible()"]);
}

#[test]
fn formatting_comments_and_bodies_do_not_change_the_hash() {
    let a = tree();
    let b = tempfile::tempdir().unwrap();
    write(b.path(), "AGENTS.md", "");
    write(
        b.path(),
        "lib.rs",
        "/// Docs.\npub mod lock;\nuse std::path::Path;\n#[derive(Debug)]\npub struct Lock {\n    /// The version.\n    pub version:\n        String,\n    secret: u8,\n}\nimpl Lock {\n    /// Renders.\n    pub fn render(\n        &self,\n    ) -> String {\n        let x = 1; // changed body\n        x.to_string()\n    }\n    fn private(&self) { loop {} }\n}\npub fn parse(\n    text: &str,\n) -> Result<\n    Lock,\n    Error,\n> {\n    unimplemented!()\n}\n",
    );
    write(
        b.path(),
        "lock/mod.rs",
        "pub fn open() { /* now busy */ }\n",
    );
    write(
        b.path(),
        "lock/diff.rs",
        "use crate::Lock;\npub enum Class {\n    Breaking,\n    Additive = 9,\n}\npub fn classify(\n    old: &[String],\n    new: &[String],\n) -> Class {\n    Class::Additive\n}\n",
    );
    let sa = extract(a.path(), "").unwrap();
    let sb = extract(b.path(), "").unwrap();
    assert_eq!(sa.entries, sb.entries);
    assert_eq!(sa.hash, sb.hash);
}

#[test]
fn a_signature_change_changes_the_hash() {
    let a = tree();
    let before = extract(a.path(), "").unwrap().hash;
    write(
        a.path(),
        "lib.rs",
        &LIB.replace("text: &str", "text: &str, strict: bool"),
    );
    assert_ne!(extract(a.path(), "").unwrap().hash, before);
}

#[test]
fn extraction_is_repeatable() {
    let dir = tree();
    let a = serde_json::to_string(&extract(dir.path(), "").unwrap()).unwrap();
    let b = serde_json::to_string(&extract(dir.path(), "").unwrap()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn syntax_errors_are_reported_with_a_position() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "AGENTS.md", "");
    write(dir.path(), "bad.rs", "pub fn (\n");
    let msg = format!("{:#}", extract(dir.path(), "").unwrap_err());
    assert!(msg.contains("syntax error near line"), "{msg}");
    assert!(msg.contains("bad.rs"), "{msg}");
}
