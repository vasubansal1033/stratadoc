//! Finding Go test functions (`func TestX(t *testing.T)`).

use anyhow::{Context, Result};
use tree_sitter::{Node, Parser};

use super::TestFn;
use super::hash::body_hash;

fn text<'a>(node: Node<'_>, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

/// True when the parameter type is `*testing.T`.
fn is_testing_t(ty: Node<'_>, src: &[u8]) -> bool {
    if ty.kind() != "pointer_type" {
        return false;
    }
    let Some(inner) = ty.named_child(0) else {
        return false;
    };
    if inner.kind() != "qualified_type" {
        return false;
    }
    let pkg = inner.child_by_field_name("package").map(|p| text(p, src));
    let name = inner.child_by_field_name("name").map(|n| text(n, src));
    matches!((pkg, name), (Some("testing"), Some("T")))
}

fn is_test_func(node: Node<'_>, src: &[u8]) -> bool {
    if node.kind() != "function_declaration" {
        return false;
    }
    let Some(name) = node.child_by_field_name("name") else {
        return false;
    };
    let name = text(name, src);
    if !name.starts_with("Test") || name == "TestMain" {
        return false;
    }
    let Some(params) = node.child_by_field_name("parameters") else {
        return false;
    };
    let mut c = params.walk();
    for param in params.named_children(&mut c) {
        if param.kind() != "parameter_declaration" {
            continue;
        }
        if let Some(ty) = param.child_by_field_name("type")
            && is_testing_t(ty, src)
        {
            return true;
        }
    }
    false
}

/// Every `Test*` function with a `*testing.T` parameter in `src`.
pub fn find_tests(src: &[u8], file: &str) -> Result<Vec<TestFn>> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .context("loading the Go grammar")?;
    let tree = parser.parse(src, None).context("parsing Go source")?;
    reject_errors(&tree)?;

    let mut out = Vec::new();
    let root = tree.root_node();
    let mut c = root.walk();
    for ch in root.named_children(&mut c) {
        if !is_test_func(ch, src) {
            continue;
        }
        let name = text(ch.child_by_field_name("name").unwrap(), src).to_string();
        let body = ch
            .child_by_field_name("body")
            .context("test function without body")?;
        out.push(TestFn {
            file: file.to_string(),
            name,
            body_hash: body_hash(body, src),
        });
    }
    Ok(out)
}

fn reject_errors(tree: &tree_sitter::Tree) -> Result<()> {
    let root = tree.root_node();
    if !root.has_error() {
        return Ok(());
    }
    let mut node = root;
    loop {
        if node.is_error() || node.is_missing() {
            break;
        }
        let mut c = node.walk();
        let next = node
            .children(&mut c)
            .find(|ch| ch.has_error() || ch.is_error() || ch.is_missing());
        match next {
            Some(ch) => node = ch,
            None => break,
        }
    }
    let p = node.start_position();
    anyhow::bail!(
        "syntax error near line {}, column {} (in a {} node)",
        p.row + 1,
        p.column + 1,
        node.kind()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_testing_t_tests_only() {
        let src = br#"package p
import "testing"
func TestOk(t *testing.T) { x := 1 }
func TestMain(m *testing.M) {}
func TestWrong(t testing.T) {}
func helper(t *testing.T) {}
"#;
        let found = find_tests(src, "p_test.go").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "TestOk");
        assert!(found[0].body_hash.starts_with("sha256:"));
    }
}
