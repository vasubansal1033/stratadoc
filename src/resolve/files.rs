//! Language detection and test-file classification for reference resolution.
//!
//! Kept local to `resolve` so stream B does not wait on stream R's `Lang::Rust`.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceLang {
    Go,
    Python,
    Rust,
}

pub fn lang_of(path: &Path) -> Option<SourceLang> {
    match path.extension()?.to_str()? {
        "go" => Some(SourceLang::Go),
        "py" => Some(SourceLang::Python),
        "rs" => Some(SourceLang::Rust),
        _ => None,
    }
}

/// Files that hold tests rather than the layer's public surface.
pub fn is_test_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    match lang_of(path) {
        Some(SourceLang::Go) => name.ends_with("_test.go"),
        Some(SourceLang::Python) => {
            name.starts_with("test_") || name.ends_with("_test.py") || name == "conftest.py"
        }
        Some(SourceLang::Rust) => path.components().any(|c| c.as_os_str() == "tests"),
        None => false,
    }
}
