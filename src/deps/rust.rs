//! Rust imports: a `use crate::a::b` resolves to the deepest layer that owns
//! `src/a/b.rs`, `src/a/b/mod.rs`, `src/a.rs` or `src/a/mod.rs`, trying the
//! longest path first so a trailing item name is dropped.

use tree_sitter::{Node, Parser};

use super::Ctx;

/// `(line, layer)` for each `use crate::...` path in `src` that lands in a
/// layer.
pub(super) fn imports(ctx: &Ctx, src: &str) -> Vec<(usize, String)> {
    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .is_err()
    {
        return Vec::new();
    }
    let Some(tree) = parser.parse(src, None) else {
        return Vec::new();
    };
    let mut decls = Vec::new();
    collect(tree.root_node(), &mut decls);
    let mut out = Vec::new();
    for decl in decls {
        let Some(arg) = decl.child_by_field_name("argument") else {
            continue;
        };
        let mut paths = Vec::new();
        expand(arg, src, &[], &mut paths);
        for path in paths {
            if path.first().map(String::as_str) == Some("crate")
                && let Some(layer) = resolve(ctx, &path[1..])
            {
                out.push((decl.start_position().row + 1, layer));
            }
        }
    }
    out
}

fn collect<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    if node.kind() == "use_declaration" {
        out.push(node);
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect(child, out);
    }
}

fn segments(node: Node, src: &str) -> Vec<String> {
    let text: String = node
        .utf8_text(src.as_bytes())
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    text.split("::")
        .filter(|s| !s.is_empty() && *s != "*")
        .map(String::from)
        .collect()
}

/// Flatten a use tree into full paths: `a::{b, c::d}` gives `a::b`, `a::c::d`.
fn expand(node: Node, src: &str, prefix: &[String], out: &mut Vec<Vec<String>>) {
    let with = |node: Node| -> Vec<String> {
        let mut p = prefix.to_vec();
        p.extend(segments(node, src));
        p
    };
    match node.kind() {
        "scoped_use_list" => {
            let (Some(path), Some(list)) = (
                node.child_by_field_name("path"),
                node.child_by_field_name("list"),
            ) else {
                return;
            };
            expand(list, src, &with(path), out);
        }
        "use_list" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                expand(child, src, prefix, out);
            }
        }
        "use_as_clause" => {
            if let Some(path) = node.child_by_field_name("path") {
                expand(path, src, prefix, out);
            }
        }
        _ => out.push(with(node)),
    }
}

fn resolve(ctx: &Ctx, path: &[String]) -> Option<String> {
    for k in (1..=path.len()).rev() {
        let base = format!("src/{}", path[..k].join("/"));
        for candidate in [format!("{base}.rs"), format!("{base}/mod.rs")] {
            if ctx.root.join(&candidate).is_file() {
                return ctx.owner(&candidate).map(String::from);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::resolve_layer;
    use crate::config::Config;
    use std::collections::BTreeSet;
    use std::fs;

    #[test]
    fn rust_crate_paths_resolve_to_the_deepest_owning_layer() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        let files = [
            ("src/main.rs", ""),
            (
                "src/check/mod.rs",
                "use crate::doc::{self, Item};\nuse crate::lock::render::Fmt as F;\nuse crate::finding::Finding;\nuse crate::gate::*;\nuse std::fs;\nuse super::x;\nuse serde::Serialize;\n",
            ),
            ("src/doc/mod.rs", ""),
            ("src/lock/mod.rs", ""),
            ("src/lock/render.rs", ""),
            ("src/finding.rs", ""),
            ("src/gate/mod.rs", ""),
        ];
        for (p, c) in files {
            fs::create_dir_all(r.join(p).parent().unwrap()).unwrap();
            fs::write(r.join(p), c).unwrap();
        }
        for l in [".", "src/check", "src/doc", "src/lock", "src/gate"] {
            fs::write(r.join(l).join("AGENTS.md"), "").unwrap();
        }
        let layers: Vec<String> = [".", "src/check", "src/doc", "src/gate", "src/lock"]
            .map(String::from)
            .into();
        let got = resolve_layer(r, &Config::default(), &layers, "src/check").unwrap();
        let want: BTreeSet<String> = [".", "src/doc", "src/gate", "src/lock"]
            .map(String::from)
            .into();
        assert_eq!(got, want);
    }
}
