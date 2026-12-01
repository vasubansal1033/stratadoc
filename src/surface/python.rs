//! Python surface extraction.
//!
//! The public surface of a Python layer is every public module-level function,
//! class (with its public methods) and variable, in every module the layer
//! owns. Each entry is prefixed with its module path relative to the layer
//! (`session: def refresh(token: str)`), because moving a function to another
//! module changes how callers import it.
//!
//! A name is public when the module has a literal `__all__` list or tuple and
//! the name is in it. Without `__all__`, a name is public when it does not
//! start with an underscore. In a class, dunder methods such as `__init__` are
//! public because they define how the class is constructed and used.
//!
//! Parameter names are kept: in Python they are part of the contract, because
//! callers can pass arguments by keyword.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use tree_sitter::{Language, Node, Parser, Query, QueryCursor, StreamingIterator};

use super::FileSurface;
use super::normalize::render;

const QUERY: &str = include_str!("queries/python.scm");

/// Bumped whenever a change in this file or in queries/python.scm can change
/// the output for unchanged input. Lock files record it, see docs/design.md.
pub const EXTRACTOR_VERSION: &str = "python@1";

pub fn language() -> Language {
    tree_sitter_python::LANGUAGE.into()
}

fn text<'a>(node: Node, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

/// Which names a module makes public.
enum Visibility {
    /// The module has a literal `__all__`; only these names are public.
    Listed(BTreeSet<String>),
    /// No usable `__all__`; names without a leading underscore are public.
    Underscore,
}

impl Visibility {
    fn is_public(&self, name: &str) -> bool {
        match self {
            Visibility::Listed(names) => names.contains(name),
            Visibility::Underscore => !name.starts_with('_'),
        }
    }
}

fn is_public_member(name: &str) -> bool {
    !name.starts_with('_') || (name.starts_with("__") && name.ends_with("__"))
}

/// Reads `__all__ = [...]` or `__all__ = (...)` when every element is a plain
/// string. Anything computed (`__all__ = base + [...]`, `__all__ += ...`) is
/// ignored and the underscore rule applies instead.
fn find_all(root: Node, src: &[u8]) -> Visibility {
    let mut c = root.walk();
    for stmt in root.named_children(&mut c) {
        if stmt.kind() != "expression_statement" {
            continue;
        }
        let Some(assign) = stmt.named_child(0) else {
            continue;
        };
        if assign.kind() != "assignment" {
            continue;
        }
        let (Some(left), Some(right)) = (
            assign.child_by_field_name("left"),
            assign.child_by_field_name("right"),
        ) else {
            continue;
        };
        if text(left, src) != "__all__" || !matches!(right.kind(), "list" | "tuple") {
            continue;
        }
        let mut names = BTreeSet::new();
        let mut c2 = right.walk();
        for el in right.named_children(&mut c2) {
            if el.kind() != "string" {
                return Visibility::Underscore;
            }
            let mut c3 = el.walk();
            let content: String = el
                .named_children(&mut c3)
                .filter(|n| n.kind() == "string_content")
                .map(|n| text(n, src))
                .collect();
            names.insert(content);
        }
        return Visibility::Listed(names);
    }
    Visibility::Underscore
}

/// Unwraps a `decorated_definition` into its decorators and the definition.
fn split_decorated(node: Node) -> (Vec<Node>, Node) {
    if node.kind() != "decorated_definition" {
        return (Vec::new(), node);
    }
    let mut c = node.walk();
    let decorators = node
        .named_children(&mut c)
        .filter(|n| n.kind() == "decorator")
        .collect();
    let def = node.child_by_field_name("definition").unwrap_or(node);
    (decorators, def)
}

/// Renders a function or class header without its body and without the
/// trailing colon. `qualified` replaces the bare name, for example
/// `Session.user` for a method.
fn header(decorators: &[Node], def: Node, qualified: &str, src: &[u8]) -> String {
    let mut rendered = render(def, src, &|child, field| {
        field == Some("body") || (child.kind() == ":" && child.parent() == Some(def))
    });
    let bare = def
        .child_by_field_name("name")
        .map(|n| text(n, src))
        .unwrap_or("");
    // The name is the first identifier after `def` or `class`, so its first
    // occurrence preceded by a space is the one to qualify.
    if qualified != bare
        && let Some(pos) = rendered.find(&format!(" {bare}"))
    {
        rendered.replace_range(pos + 1..pos + 1 + bare.len(), qualified);
    }
    let mut parts: Vec<String> = decorators
        .iter()
        .map(|d| render(*d, src, &|_, _| false))
        .collect();
    parts.push(rendered);
    parts.join(" ")
}

pub fn extract(src: &[u8], module: &str) -> Result<FileSurface> {
    let lang = language();
    let mut parser = Parser::new();
    parser
        .set_language(&lang)
        .context("loading the Python grammar")?;
    let tree = parser.parse(src, None).context("parsing Python source")?;
    super::reject_syntax_errors(&tree)?;
    let query = Query::new(&lang, QUERY).context("compiling queries/python.scm")?;
    let root = tree.root_node();
    let vis = find_all(root, src);

    let mut entries = BTreeSet::new();
    let mut imports = BTreeSet::new();
    let names = query.capture_names();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(&query, root, src);
    let prefix = |s: String| format!("{module}: {s}");

    while let Some(m) = matches.next() {
        for cap in m.captures() {
            let node = cap.node;
            match names[cap.index as usize] {
                "func" => {
                    let (decorators, def) = split_decorated(node);
                    let Some(name) = def.child_by_field_name("name") else {
                        continue;
                    };
                    let name = text(name, src);
                    if vis.is_public(name) {
                        entries.insert(prefix(header(&decorators, def, name, src)));
                    }
                }
                "class" => {
                    let (decorators, def) = split_decorated(node);
                    let Some(name) = def.child_by_field_name("name") else {
                        continue;
                    };
                    let name = text(name, src);
                    if !vis.is_public(name) {
                        continue;
                    }
                    entries.insert(prefix(header(&decorators, def, name, src)));
                    class_members(name, def, src, &mut entries, &prefix);
                }
                "assign" => {
                    if let Some(entry) = assignment(node, src, &vis) {
                        entries.insert(prefix(entry));
                    }
                }
                "import" => import_statement(node, src, &mut imports),
                "import_from" => {
                    let Some(module) = node.child_by_field_name("module_name") else {
                        continue;
                    };
                    let module_text = text(module, src);
                    imports.insert(module_text.to_string());
                    // A module-level import of a name listed in `__all__` is a
                    // re-export, as in a package's `__init__.py`.
                    if matches!(vis, Visibility::Listed(_)) && node.parent() == Some(root) {
                        for (orig, local) in imported_names(node, src) {
                            if vis.is_public(local) {
                                let shown = if orig == local {
                                    orig.to_string()
                                } else {
                                    format!("{orig} as {local}")
                                };
                                entries
                                    .insert(prefix(format!("from {module_text} import {shown}")));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    Ok(FileSurface { entries, imports })
}

fn class_members(
    class: &str,
    def: Node,
    src: &[u8],
    out: &mut BTreeSet<String>,
    prefix: &dyn Fn(String) -> String,
) {
    let Some(body) = def.child_by_field_name("body") else {
        return;
    };
    let mut c = body.walk();
    for member in body.named_children(&mut c) {
        let (decorators, inner) = split_decorated(member);
        if inner.kind() != "function_definition" {
            continue;
        }
        let Some(name) = inner.child_by_field_name("name") else {
            continue;
        };
        let name = text(name, src);
        if is_public_member(name) {
            out.insert(prefix(header(
                &decorators,
                inner,
                &format!("{class}.{name}"),
                src,
            )));
        }
    }
}

fn assignment(stmt: Node, src: &[u8], vis: &Visibility) -> Option<String> {
    let assign = stmt.named_child(0)?;
    let left = assign.child_by_field_name("left")?;
    let name = text(left, src);
    if name == "__all__" || !vis.is_public(name) {
        return None;
    }
    let ty = assign
        .child_by_field_name("type")
        .map(|t| format!(": {}", render(t, src, &|_, _| false)))
        .unwrap_or_default();
    Some(format!("var {name}{ty}"))
}

/// Names brought in by `from m import a, b as c`, as (original, local) pairs.
/// A wildcard import yields nothing.
fn imported_names<'a>(node: Node, src: &'a [u8]) -> Vec<(&'a str, &'a str)> {
    let mut c = node.walk();
    node.children_by_field_name("name", &mut c)
        .map(|name| match name.kind() {
            "aliased_import" => {
                let orig = name.child_by_field_name("name").map(|n| text(n, src));
                let alias = name.child_by_field_name("alias").map(|n| text(n, src));
                (orig.unwrap_or(""), alias.unwrap_or(""))
            }
            _ => (text(name, src), text(name, src)),
        })
        .collect()
}

fn import_statement(node: Node, src: &[u8], out: &mut BTreeSet<String>) {
    let mut c = node.walk();
    for name in node.children_by_field_name("name", &mut c) {
        let module = match name.kind() {
            "aliased_import" => name.child_by_field_name("name"),
            _ => Some(name),
        };
        if let Some(m) = module {
            out.insert(text(m, src).to_string());
        }
    }
}
