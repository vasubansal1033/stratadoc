//! Surface extraction tests against the fixtures in tests/fixtures.
//!
//! `repo` is the reference fixture. `reformatted` has the same public surface
//! written with different layout, comments, bodies and constant values, so its
//! hashes must be equal to `repo`'s. `broken` holds a file with a syntax error.

use std::path::{Path, PathBuf};

use stratadoc::config::Config;
use stratadoc::{config, layer, surface};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
        .canonicalize()
        .unwrap()
}

fn extract(fixture_name: &str, layer_dir: &str) -> surface::Surface {
    let root = fixture(fixture_name);
    surface::extract_layer(&root, &root.join(layer_dir), &Config::default()).unwrap()
}

#[test]
fn go_surface_matches_golden() {
    let s = extract("repo", "internal/auth");
    let expected = [
        "const KindUser",
        "const MaxTTL time.Duration",
        "embed Session store.Record",
        "embed Store io.Closer",
        "field Session.ExpiresAt time.Time",
        "field Session.UserID string `json:\"user_id\"`",
        "func (*Server) ServeHTTP(w http.ResponseWriter, r *http.Request)",
        "func NewServer[T any](opts ...Option) *Server",
        "func Refresh(ctx context.Context, s *Session, deviceID string) (Session, error)",
        "method Store.Get(ctx context.Context, id string) (*Session, error)",
        "method Store.Put(ctx context.Context, s *Session) error",
        "type Option func(*Server)",
        "type Server struct",
        "type Session struct",
        "type Store interface",
        "util: func Clamp(v, lo, hi int) int",
        "var DefaultTimeout",
    ];
    assert_eq!(s.entries, expected);
    assert_eq!(s.extractors, ["go@1"]);
    assert_eq!(
        s.imports,
        [
            "context",
            "example.com/app/internal/store",
            "net/http",
            "time"
        ]
    );
}

#[test]
fn python_surface_matches_golden() {
    let s = extract("repo", "py/billing");
    let expected = [
        "__init__: from .invoice import Invoice",
        "__init__: from .invoice import total",
        "invoice: @property def Invoice.paid(self) -> bool",
        "invoice: async def total(invoices: list[\"Invoice\"], currency: Optional[str] = None) -> decimal.Decimal",
        "invoice: class Invoice",
        "invoice: def Invoice.__init__(self, number: str, lines: list[str]) -> None",
        "invoice: def Invoice.add_line(self, text: str, *, qty: int = 1) -> None",
        "invoice: var CURRENCY: str",
    ];
    assert_eq!(s.entries, expected);
    assert_eq!(
        s.imports,
        ["..core", ".invoice", "decimal", "json", "typing"]
    );
}

#[test]
fn child_layers_and_test_files_are_not_owned() {
    let s = extract("repo", "internal/auth");
    // mfa/ has its own AGENTS.md, so Verify belongs to that layer.
    assert!(!s.entries.iter().any(|e| e.contains("Verify")));
    // Test files are not part of the surface.
    assert!(!s.files.iter().any(|f| f.ends_with("_test.go")));
    assert_eq!(
        s.files,
        [
            "internal/auth/server.go",
            "internal/auth/session.go",
            "internal/auth/util/helpers.go",
        ]
    );
}

#[test]
fn formatting_comments_and_bodies_do_not_change_the_hash() {
    for layer_dir in ["internal/auth", "py/billing"] {
        let a = extract("repo", layer_dir);
        let b = extract("reformatted", layer_dir);
        assert_eq!(a.entries, b.entries, "entries differ for {layer_dir}");
        assert_eq!(a.hash, b.hash, "hash differs for {layer_dir}");
    }
}

#[test]
fn extraction_is_repeatable() {
    let a = extract("repo", "internal/auth");
    let b = extract("repo", "internal/auth");
    assert_eq!(
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&b).unwrap()
    );
}

#[test]
fn a_signature_change_changes_the_hash() {
    let s = extract("repo", "internal/auth");
    let mut changed = s.entries.clone();
    let i = changed
        .iter()
        .position(|e| e.starts_with("func Refresh"))
        .unwrap();
    changed[i] = "func Refresh(ctx context.Context, s *Session) (Session, error)".to_string();
    assert_ne!(surface::hash_entries(&changed), s.hash);
}

#[test]
fn syntax_errors_are_reported_with_a_position() {
    let root = fixture("broken");
    let err =
        surface::extract_layer(&root, &root.join("internal/bad"), &Config::default()).unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("syntax error near line"), "{msg}");
    assert!(msg.contains("bad.go"), "{msg}");
}

#[test]
fn layers_are_discovered_in_sorted_order() {
    let layers = layer::discover(&fixture("repo"), &Config::default()).unwrap();
    assert_eq!(layers, ["internal/auth", "internal/auth/mfa", "py/billing"]);
}

#[test]
fn root_layer_written_as_dot_still_honours_excludes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::write(
        root.join("stratadoc.toml"),
        "[layers]\nexclude = [\"skip/**\"]\n",
    )
    .unwrap();
    std::fs::create_dir_all(root.join("skip")).unwrap();
    std::fs::write(root.join("skip/bad.go"), "package bad\nfunc (\n").unwrap();
    std::fs::write(root.join("ok.go"), "package ok\n\nfunc Ok() {}\n").unwrap();
    let (root, cfg) = config::discover(&root).unwrap();
    let files = layer::owned_files(&root, &root.join("."), &cfg).unwrap();
    let rel: Vec<String> = files.iter().map(|f| layer::rel_path(&root, f)).collect();
    assert_eq!(rel, ["ok.go", "stratadoc.toml"]);
}
