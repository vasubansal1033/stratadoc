//! Finding Python test functions (`def test_*` and `Class.test_*`).

use anyhow::{Context, Result};
use tree_sitter::{Node, Parser};

use super::TestFn;
use super::hash::body_hash;

fn text<'a>(node: Node<'_>, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

fn split_decorated(node: Node<'_>) -> Node<'_> {
    if node.kind() == "decorated_definition" {
        node.child_by_field_name("definition").unwrap_or(node)
    } else {
        node
    }
}

fn push_func(def: Node<'_>, name: String, src: &[u8], file: &str, out: &mut Vec<TestFn>) {
    if def.kind() != "function_definition" {
        return;
    }
    let Some(body) = def.child_by_field_name("body") else {
        return;
    };
    out.push(TestFn {
        file: file.to_string(),
        name,
        body_hash: body_hash(body, src),
    });
}

/// Every `test_*` function and `Class.test_*` method in `src`.
pub fn find_tests(src: &[u8], file: &str) -> Result<Vec<TestFn>> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_python::LANGUAGE.into())
        .context("loading the Python grammar")?;
    let tree = parser.parse(src, None).context("parsing Python source")?;
    reject_errors(&tree)?;

    let mut out = Vec::new();
    let root = tree.root_node();
    let mut c = root.walk();
    for stmt in root.named_children(&mut c) {
        let def = split_decorated(stmt);
        match def.kind() {
            "function_definition" => {
                let Some(name_node) = def.child_by_field_name("name") else {
                    continue;
                };
                let name = text(name_node, src);
                if name.starts_with("test_") {
                    push_func(def, name.to_string(), src, file, &mut out);
                }
            }
            "class_definition" => {
                let Some(class_name) = def.child_by_field_name("name") else {
                    continue;
                };
                let class_name = text(class_name, src);
                let Some(body) = def.child_by_field_name("body") else {
                    continue;
                };
                let mut c2 = body.walk();
                for member in body.named_children(&mut c2) {
                    let inner = split_decorated(member);
                    if inner.kind() != "function_definition" {
                        continue;
                    }
                    let Some(name_node) = inner.child_by_field_name("name") else {
                        continue;
                    };
                    let name = text(name_node, src);
                    if name.starts_with("test_") {
                        push_func(inner, format!("{class_name}.{name}"), src, file, &mut out);
                    }
                }
            }
            _ => {}
        }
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
    fn finds_functions_and_methods() {
        let src = b"def test_a():\n    x = 1\n\nclass C:\n    def test_b(self):\n        pass\n    def other(self):\n        pass\n\ndef not_a_test():\n    pass\n";
        let found = find_tests(src, "test_x.py").unwrap();
        let names: Vec<_> = found.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["test_a", "C.test_b"]);
    }
}
