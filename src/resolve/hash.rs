//! Hash of a function body's token sequence.
//!
//! Comments and whitespace are dropped, so reformatting a test does not change
//! the hash. String literals are kept as one token so their contents are never
//! re-spaced. The digest is formatted as `sha256:` plus lowercase hex, matching
//! the surface and lock hashes elsewhere in the crate.

use sha2::{Digest, Sha256};
use tree_sitter::Node;

/// Node kinds whose full text is one token (string / character literals).
const ATOMIC_KINDS: &[&str] = &[
    "interpreted_string_literal",
    "raw_string_literal",
    "rune_literal",
    "string",
    "concatenated_string",
    "string_literal",
    "char_literal",
];

/// `sha256:` hash of the leaf token sequence under `body`.
pub fn body_hash(body: Node<'_>, src: &[u8]) -> String {
    let mut tokens = Vec::new();
    collect(body, src, &mut tokens);
    let mut h = Sha256::new();
    for (i, tok) in tokens.iter().enumerate() {
        if i > 0 {
            h.update([0]);
        }
        h.update(tok.as_bytes());
    }
    let digest = h.finalize();
    let mut out = String::with_capacity(7 + digest.len() * 2);
    out.push_str("sha256:");
    for b in digest.iter() {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn collect(node: Node<'_>, src: &[u8], out: &mut Vec<String>) {
    let kind = node.kind();
    if node.is_extra() || kind == "comment" || kind == "line_comment" || kind == "block_comment" {
        return;
    }
    if node.child_count() == 0 || ATOMIC_KINDS.contains(&kind) {
        let text = node.utf8_text(src).unwrap_or("");
        if !text.is_empty() {
            out.push(text.to_string());
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect(child, src, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tree_sitter::Parser;

    fn parse_go_body(src: &str) -> (tree_sitter::Tree, Vec<u8>) {
        let src = src.as_bytes().to_vec();
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_go::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(&src, None).unwrap();
        (tree, src)
    }

    fn go_fn_body<'a>(tree: &'a tree_sitter::Tree) -> Node<'a> {
        let root = tree.root_node();
        let mut c = root.walk();
        for ch in root.named_children(&mut c) {
            if ch.kind() == "function_declaration" {
                return ch.child_by_field_name("body").unwrap();
            }
        }
        panic!("no function");
    }

    #[test]
    fn reformatting_does_not_change_body_hash() {
        let compact = "package p\nfunc T() {\nx:=1\ny:=2\n}\n";
        let spaced = "package p\nfunc T() {\n  // note\n  x := 1\n\n  y   :=  2\n}\n";
        let (t1, s1) = parse_go_body(compact);
        let (t2, s2) = parse_go_body(spaced);
        assert_eq!(
            body_hash(go_fn_body(&t1), &s1),
            body_hash(go_fn_body(&t2), &s2)
        );
    }

    #[test]
    fn statement_change_changes_body_hash() {
        let a = "package p\nfunc T() {\nx:=1\n}\n";
        let b = "package p\nfunc T() {\nx:=2\n}\n";
        let (t1, s1) = parse_go_body(a);
        let (t2, s2) = parse_go_body(b);
        assert_ne!(
            body_hash(go_fn_body(&t1), &s1),
            body_hash(go_fn_body(&t2), &s2)
        );
    }
}
