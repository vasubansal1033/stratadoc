//! Go surface extraction.
//!
//! The public surface of a Go package is every exported top-level name:
//! functions, methods on exported types, types (with their exported struct
//! fields and interface methods), constants and variables. A name is exported
//! when its first character is an upper-case letter.
//!
//! Choices that affect what counts as a change:
//! - Function bodies, comments, and constant or variable values are left out.
//! - Method receivers are rendered by type only (`func (*Server) Get()`), so
//!   renaming the receiver variable does not change the surface.
//! - Parameter names are kept. They do not affect callers in Go, but they make
//!   the surface readable in a lock file diff; a rename needs an `ack`.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use tree_sitter::{Language, Node, Parser, Query, QueryCursor, StreamingIterator};

use super::FileSurface;
use super::normalize::{keep_all, render};

const QUERY: &str = include_str!("queries/go.scm");

/// Bumped whenever a change in this file or in queries/go.scm can change the
/// output for unchanged input. Lock files record it, see docs/design.md.
pub const EXTRACTOR_VERSION: &str = "go@1";

pub fn language() -> Language {
    tree_sitter_go::LANGUAGE.into()
}

fn is_exported(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_uppercase)
}

fn text<'a>(node: Node, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

/// Extracts the surface of one Go file. `package` is the file's directory
/// relative to its layer, empty when the file sits in the layer directory.
pub fn extract(src: &[u8], package: &str) -> Result<FileSurface> {
    let lang = language();
    let mut parser = Parser::new();
    parser
        .set_language(&lang)
        .context("loading the Go grammar")?;
    let tree = parser.parse(src, None).context("parsing Go source")?;
    super::reject_syntax_errors(&tree)?;
    let query = Query::new(&lang, QUERY).context("compiling queries/go.scm")?;

    let mut entries = BTreeSet::new();
    let mut imports = BTreeSet::new();
    let names = query.capture_names();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(&query, tree.root_node(), src);
    while let Some(m) = matches.next() {
        for cap in m.captures() {
            let node = cap.node;
            match names[cap.index as usize] {
                "func" => function(node, src, &mut entries),
                "method" => method(node, src, &mut entries),
                "type" => type_spec(node, src, &mut entries),
                "alias" => alias(node, src, &mut entries),
                "const" => value_spec("const", node, src, &mut entries),
                "var" => value_spec("var", node, src, &mut entries),
                "import" => {
                    imports.insert(text(node, src).to_string());
                }
                _ => {}
            }
        }
    }
    if !package.is_empty() {
        entries = entries
            .into_iter()
            .map(|e| format!("{package}: {e}"))
            .collect();
    }
    Ok(FileSurface { entries, imports })
}

fn function(node: Node, src: &[u8], out: &mut BTreeSet<String>) {
    let Some(name) = node.child_by_field_name("name") else {
        return;
    };
    if !is_exported(text(name, src)) {
        return;
    }
    out.insert(render(node, src, &|_, field| field == Some("body")));
}

/// Finds the name of the receiver's base type: `Server` in `(s *Server)` and
/// in `(s Server[T])`.
fn receiver_type_name<'a>(receiver: Node, src: &'a [u8]) -> Option<&'a str> {
    let mut stack = vec![receiver];
    while let Some(n) = stack.pop() {
        if n.kind() == "type_identifier" {
            return Some(text(n, src));
        }
        let mut c = n.walk();
        // Push in reverse so the first child is visited first.
        let children: Vec<Node> = n.named_children(&mut c).collect();
        stack.extend(children.into_iter().rev());
    }
    None
}

fn method(node: Node, src: &[u8], out: &mut BTreeSet<String>) {
    let (Some(name), Some(receiver)) = (
        node.child_by_field_name("name"),
        node.child_by_field_name("receiver"),
    ) else {
        return;
    };
    let Some(recv_type) = receiver_type_name(receiver, src) else {
        return;
    };
    if !is_exported(text(name, src)) || !is_exported(recv_type) {
        return;
    }
    // Drop the body, and drop the receiver's variable name so that renaming it
    // does not count as a surface change.
    let recv_id = receiver.id();
    let skip = move |child: Node, field: Option<&str>| {
        field == Some("body")
            || (field == Some("name")
                && child.parent().and_then(|p| p.parent()).map(|g| g.id()) == Some(recv_id))
    };
    out.insert(render(node, src, &skip));
}

fn type_spec(node: Node, src: &[u8], out: &mut BTreeSet<String>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let name = text(name_node, src);
    if !is_exported(name) {
        return;
    }
    let Some(ty) = node.child_by_field_name("type") else {
        return;
    };
    let params = node
        .child_by_field_name("type_parameters")
        .map(|p| render(p, src, &keep_all))
        .unwrap_or_default();

    match ty.kind() {
        "struct_type" => {
            out.insert(format!("type {name}{params} struct"));
            struct_fields(name, ty, src, out);
        }
        "interface_type" => {
            out.insert(format!("type {name}{params} interface"));
            interface_elems(name, ty, src, out);
        }
        _ => {
            out.insert(format!("type {}", render(node, src, &keep_all)));
        }
    }
}

fn struct_fields(owner: &str, struct_type: Node, src: &[u8], out: &mut BTreeSet<String>) {
    let mut c = struct_type.walk();
    for list in struct_type.named_children(&mut c) {
        if list.kind() != "field_declaration_list" {
            continue;
        }
        let mut c2 = list.walk();
        for field in list.named_children(&mut c2) {
            if field.kind() != "field_declaration" {
                continue;
            }
            let ty = field
                .child_by_field_name("type")
                .map(|t| render(t, src, &keep_all))
                .unwrap_or_default();
            let tag = field
                .child_by_field_name("tag")
                .map(|t| format!(" {}", text(t, src)))
                .unwrap_or_default();
            let mut c3 = field.walk();
            let names: Vec<&str> = field
                .children_by_field_name("name", &mut c3)
                .map(|n| text(n, src))
                .collect();
            if names.is_empty() {
                // Embedded field. Embedding an exported type promotes its
                // methods, so it is part of the contract.
                let base = ty.trim_start_matches('*');
                let base = base.rsplit('.').next().unwrap_or(base);
                if is_exported(base) {
                    out.insert(format!("embed {owner} {ty}{tag}"));
                }
                continue;
            }
            for n in names.into_iter().filter(|n| is_exported(n)) {
                out.insert(format!("field {owner}.{n} {ty}{tag}"));
            }
        }
    }
}

fn interface_elems(owner: &str, iface: Node, src: &[u8], out: &mut BTreeSet<String>) {
    let mut c = iface.walk();
    for elem in iface.named_children(&mut c) {
        match elem.kind() {
            "method_elem" => {
                let Some(name) = elem.child_by_field_name("name") else {
                    continue;
                };
                if is_exported(text(name, src)) {
                    out.insert(format!("method {owner}.{}", render(elem, src, &keep_all)));
                }
            }
            "type_elem" => {
                out.insert(format!("embed {owner} {}", render(elem, src, &keep_all)));
            }
            _ => {}
        }
    }
}

fn alias(node: Node, src: &[u8], out: &mut BTreeSet<String>) {
    let Some(name) = node.child_by_field_name("name") else {
        return;
    };
    if is_exported(text(name, src)) {
        out.insert(format!("type {}", render(node, src, &keep_all)));
    }
}

/// Renders a `const` or `var` spec. One spec can declare several names
/// (`var A, b = 1, 2`), so each exported name gets its own entry. Values are
/// left out; an explicit type is kept.
fn value_spec(keyword: &str, node: Node, src: &[u8], out: &mut BTreeSet<String>) {
    let ty = node
        .child_by_field_name("type")
        .map(|t| format!(" {}", render(t, src, &keep_all)))
        .unwrap_or_default();
    let mut c = node.walk();
    for name in node.children_by_field_name("name", &mut c) {
        let name = text(name, src);
        if is_exported(name) {
            out.insert(format!("{keyword} {name}{ty}"));
        }
    }
}
