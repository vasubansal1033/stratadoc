//! Finding Rust `#[test]` functions. Attributes are siblings of the `fn`, not
//! children, so discovery walks each declaration list and checks the attribute
//! items that immediately precede a function.

use anyhow::{Context, Result};
use tree_sitter::{Node, Parser};

use super::TestFn;
use super::hash::body_hash;

fn text<'a>(node: Node<'_>, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

/// True when `attr_item` is `#[test]` (not `#[cfg(test)]` or `#[tokio::test]`).
fn is_test_attribute(attr_item: Node<'_>, src: &[u8]) -> bool {
    if attr_item.kind() != "attribute_item" {
        return false;
    }
    let Some(attr) = attr_item.named_child(0) else {
        return false;
    };
    if attr.kind() != "attribute" {
        return false;
    }
    // Bare `test` has a single identifier child and no token_tree.
    let mut c = attr.walk();
    let children: Vec<Node<'_>> = attr.named_children(&mut c).collect();
    matches!(children.as_slice(), [id] if id.kind() == "identifier" && text(*id, src) == "test")
}

fn preceding_has_test(fn_node: Node<'_>, src: &[u8]) -> bool {
    let mut prev = fn_node.prev_sibling();
    while let Some(n) = prev {
        if n.kind() != "attribute_item" {
            break;
        }
        if is_test_attribute(n, src) {
            return true;
        }
        prev = n.prev_sibling();
    }
    false
}

fn walk(node: Node<'_>, src: &[u8], file: &str, out: &mut Vec<TestFn>) {
    match node.kind() {
        "function_item" if preceding_has_test(node, src) => {
            let Some(name) = node.child_by_field_name("name") else {
                return;
            };
            let Some(body) = node.child_by_field_name("body") else {
                return;
            };
            out.push(TestFn {
                file: file.to_string(),
                name: text(name, src).to_string(),
                body_hash: body_hash(body, src),
            });
        }
        "source_file" | "declaration_list" | "mod_item" => {
            let mut c = node.walk();
            for ch in node.children(&mut c) {
                walk(ch, src, file, out);
            }
        }
        _ => {
            // Descend into nested mods / impls that may hold tests.
            if node.named_child_count() > 0 {
                let mut c = node.walk();
                for ch in node.named_children(&mut c) {
                    if matches!(
                        ch.kind(),
                        "mod_item" | "declaration_list" | "function_item" | "impl_item"
                    ) {
                        walk(ch, src, file, out);
                    }
                }
            }
        }
    }
}

/// Every `fn` marked `#[test]` in `src`, including those inside modules.
pub fn find_tests(src: &[u8], file: &str) -> Result<Vec<TestFn>> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .context("loading the Rust grammar")?;
    let tree = parser.parse(src, None).context("parsing Rust source")?;
    reject_errors(&tree)?;

    let mut out = Vec::new();
    walk(tree.root_node(), src, file, &mut out);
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
    fn finds_top_level_and_nested_tests() {
        let src = br#"
#[test]
fn plain() { let x = 1; }

#[cfg(test)]
mod tests {
    #[test]
    fn nested() {}

    #[ignore]
    #[test]
    fn ignored() {}
}

fn not_a_test() {}
"#;
        let found = find_tests(src, "x.rs").unwrap();
        let mut names: Vec<_> = found.iter().map(|t| t.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["ignored", "nested", "plain"]);
    }

    #[test]
    fn reformatting_preserves_hash() {
        let a = b"#[test]\nfn t() { let x=1; }\n";
        let b = b"#[test]\nfn t() {\n    // c\n    let x = 1;\n}\n";
        let ha = &find_tests(a, "a.rs").unwrap()[0].body_hash;
        let hb = &find_tests(b, "b.rs").unwrap()[0].body_hash;
        assert_eq!(ha, hb);
    }
}
