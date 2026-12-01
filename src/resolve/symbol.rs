//! Resolving `[symbol: Name]` and `[symbol: Type.Name]` against a layer's
//! surface and the top-level definitions in its owned non-test source files.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result};
use tree_sitter::{Node, Parser};

use crate::config::Config;
use crate::layer;
use crate::surface::Surface;

fn text<'a>(node: Node<'_>, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

/// True when a surface entry or an owned non-test definition names `target`.
pub fn resolves(
    root: &Path,
    layer_dir: &Path,
    cfg: &Config,
    surface: &Surface,
    target: &str,
) -> Result<bool> {
    if surface_defines(&surface.entries, target) {
        return Ok(true);
    }
    let names = definitions_in_layer(root, layer_dir, cfg)?;
    Ok(names.contains(target))
}

/// Heuristic match against canonical surface lines from the Go and Python
/// extractors. Covers bare names and `Type.Name` members.
pub fn surface_defines(entries: &[String], target: &str) -> bool {
    entries.iter().any(|entry| entry_defines(entry, target))
}

fn entry_defines(entry: &str, target: &str) -> bool {
    // Drop a `module: ` or `package: ` prefix when present.
    let line = entry
        .split_once(": ")
        .map(|(_, rest)| rest)
        .unwrap_or(entry);
    if let Some((ty, member)) = target.split_once('.') {
        let method_suffix = format!(") {member}(");
        line.contains(&format!("field {ty}.{member} "))
            || line.contains(&format!("method {ty}.{member}"))
            || line.contains(&format!("def {ty}.{member}("))
            || line.contains(&format!("async def {ty}.{member}("))
            || line.contains(&format!(" (*{ty}) {member}("))
            || line.contains(&format!(" ({ty}) {member}("))
            || (line.contains(&method_suffix)
                && (line.contains(&format!("(*{ty})"))
                    || line.contains(&format!("({ty})"))
                    || line.contains(&format!("(*{ty}["))
                    || line.contains(&format!("({ty}["))))
    } else {
        line.starts_with(&format!("func {target}("))
            || line.starts_with(&format!("func {target}["))
            || line.starts_with(&format!("type {target} "))
            || line.starts_with(&format!("type {target}["))
            || line.starts_with(&format!("type {target}="))
            || line.starts_with(&format!("const {target}"))
            || line.starts_with(&format!("var {target}"))
            || line.starts_with(&format!("def {target}("))
            || line.starts_with(&format!("async def {target}("))
            || line.starts_with(&format!("class {target}"))
            || line.contains(&format!(" def {target}("))
            || line.contains(&format!(" async def {target}("))
            || line.contains(&format!(" class {target}"))
    }
}

fn definitions_in_layer(root: &Path, layer_dir: &Path, cfg: &Config) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for path in layer::owned_files(root, layer_dir, cfg)? {
        if super::files::is_test_file(&path) {
            continue;
        }
        let Some(lang) = super::files::lang_of(&path) else {
            continue;
        };
        let src = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        match lang {
            super::files::SourceLang::Go => collect_go(&src, &mut names)?,
            super::files::SourceLang::Python => collect_python(&src, &mut names)?,
            super::files::SourceLang::Rust => collect_rust(&src, &mut names)?,
        }
    }
    Ok(names)
}

fn collect_go(src: &[u8], out: &mut BTreeSet<String>) -> Result<()> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .context("loading the Go grammar")?;
    let tree = parser.parse(src, None).context("parsing Go source")?;
    let root = tree.root_node();
    let mut c = root.walk();
    for ch in root.named_children(&mut c) {
        match ch.kind() {
            "function_declaration" => {
                if let Some(n) = ch.child_by_field_name("name") {
                    out.insert(text(n, src).to_string());
                }
            }
            "method_declaration" => {
                if let (Some(name), Some(recv)) = (
                    ch.child_by_field_name("name"),
                    ch.child_by_field_name("receiver"),
                ) && let Some(ty) = receiver_type_name(recv, src)
                {
                    out.insert(format!("{ty}.{}", text(name, src)));
                }
            }
            "type_declaration" => {
                let mut c2 = ch.walk();
                for spec in ch.named_children(&mut c2) {
                    if spec.kind() == "type_spec" || spec.kind() == "type_alias" {
                        collect_go_type_spec(spec, src, out);
                    }
                }
            }
            "const_declaration" | "var_declaration" => {
                let mut c2 = ch.walk();
                for spec in ch.named_children(&mut c2) {
                    if spec.kind() != "const_spec" && spec.kind() != "var_spec" {
                        continue;
                    }
                    let mut c3 = spec.walk();
                    for n in spec.children_by_field_name("name", &mut c3) {
                        out.insert(text(n, src).to_string());
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn collect_go_type_spec(spec: Node<'_>, src: &[u8], out: &mut BTreeSet<String>) {
    let Some(name_node) = spec.child_by_field_name("name") else {
        return;
    };
    let name = text(name_node, src);
    out.insert(name.to_string());
    let Some(ty) = spec.child_by_field_name("type") else {
        return;
    };
    match ty.kind() {
        "struct_type" => {
            let mut c = ty.walk();
            for list in ty.named_children(&mut c) {
                if list.kind() != "field_declaration_list" {
                    continue;
                }
                let mut c2 = list.walk();
                for field in list.named_children(&mut c2) {
                    if field.kind() != "field_declaration" {
                        continue;
                    }
                    let mut c3 = field.walk();
                    for n in field.children_by_field_name("name", &mut c3) {
                        out.insert(format!("{name}.{}", text(n, src)));
                    }
                }
            }
        }
        "interface_type" => {
            let mut c = ty.walk();
            for elem in ty.named_children(&mut c) {
                if elem.kind() == "method_elem"
                    && let Some(n) = elem.child_by_field_name("name")
                {
                    out.insert(format!("{name}.{}", text(n, src)));
                }
            }
        }
        _ => {}
    }
}

fn receiver_type_name<'a>(receiver: Node<'_>, src: &'a [u8]) -> Option<&'a str> {
    let mut stack = vec![receiver];
    while let Some(n) = stack.pop() {
        if n.kind() == "type_identifier" {
            return Some(text(n, src));
        }
        let mut c = n.walk();
        let children: Vec<Node<'_>> = n.named_children(&mut c).collect();
        stack.extend(children.into_iter().rev());
    }
    None
}

fn collect_python(src: &[u8], out: &mut BTreeSet<String>) -> Result<()> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_python::LANGUAGE.into())
        .context("loading the Python grammar")?;
    let tree = parser.parse(src, None).context("parsing Python source")?;
    let root = tree.root_node();
    let mut c = root.walk();
    for stmt in root.named_children(&mut c) {
        let def = if stmt.kind() == "decorated_definition" {
            stmt.child_by_field_name("definition").unwrap_or(stmt)
        } else {
            stmt
        };
        match def.kind() {
            "function_definition" => {
                if let Some(n) = def.child_by_field_name("name") {
                    out.insert(text(n, src).to_string());
                }
            }
            "class_definition" => {
                let Some(class_name) = def.child_by_field_name("name") else {
                    continue;
                };
                let class_name = text(class_name, src);
                out.insert(class_name.to_string());
                let Some(body) = def.child_by_field_name("body") else {
                    continue;
                };
                let mut c2 = body.walk();
                for member in body.named_children(&mut c2) {
                    let inner = if member.kind() == "decorated_definition" {
                        member.child_by_field_name("definition").unwrap_or(member)
                    } else {
                        member
                    };
                    if inner.kind() == "function_definition"
                        && let Some(n) = inner.child_by_field_name("name")
                    {
                        out.insert(format!("{class_name}.{}", text(n, src)));
                    }
                }
            }
            "expression_statement" => {
                if let Some(assign) = def.named_child(0)
                    && assign.kind() == "assignment"
                    && let Some(left) = assign.child_by_field_name("left")
                    && left.kind() == "identifier"
                {
                    out.insert(text(left, src).to_string());
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn collect_rust(src: &[u8], out: &mut BTreeSet<String>) -> Result<()> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .context("loading the Rust grammar")?;
    let tree = parser.parse(src, None).context("parsing Rust source")?;
    walk_rust(tree.root_node(), src, out, None);
    Ok(())
}

fn walk_rust(node: Node<'_>, src: &[u8], out: &mut BTreeSet<String>, impl_ty: Option<&str>) {
    match node.kind() {
        "function_item" => {
            if let Some(n) = node.child_by_field_name("name") {
                let name = text(n, src);
                if let Some(ty) = impl_ty {
                    out.insert(format!("{ty}.{name}"));
                } else {
                    out.insert(name.to_string());
                }
            }
        }
        "struct_item" | "enum_item" | "trait_item" | "type_item" | "const_item" | "static_item"
        | "union_item" => {
            if let Some(n) = node.child_by_field_name("name") {
                let name = text(n, src).to_string();
                out.insert(name.clone());
                if node.kind() == "struct_item" {
                    collect_rust_fields(node, &name, src, out);
                }
                if node.kind() == "trait_item" {
                    let mut c = node.walk();
                    for ch in node.named_children(&mut c) {
                        if ch.kind() == "declaration_list" {
                            walk_rust(ch, src, out, Some(&name));
                        }
                    }
                }
            }
        }
        "impl_item" => {
            let ty_name = node
                .child_by_field_name("type")
                .and_then(|t| rust_type_name(t, src));
            let mut c = node.walk();
            for ch in node.named_children(&mut c) {
                if ch.kind() == "declaration_list" {
                    walk_rust(ch, src, out, ty_name.as_deref());
                }
            }
        }
        "source_file" | "declaration_list" | "mod_item" => {
            // Skip #[cfg(test)] modules: their contents are tests, not surface defs.
            if node.kind() == "mod_item" && rust_cfg_test(node, src) {
                return;
            }
            let mut c = node.walk();
            for ch in node.children(&mut c) {
                walk_rust(ch, src, out, impl_ty);
            }
        }
        _ => {}
    }
}

fn collect_rust_fields(struct_item: Node<'_>, name: &str, src: &[u8], out: &mut BTreeSet<String>) {
    let mut c = struct_item.walk();
    for ch in struct_item.named_children(&mut c) {
        if ch.kind() != "field_declaration_list" {
            continue;
        }
        let mut c2 = ch.walk();
        for field in ch.named_children(&mut c2) {
            if field.kind() == "field_declaration"
                && let Some(n) = field.child_by_field_name("name")
            {
                out.insert(format!("{name}.{}", text(n, src)));
            }
        }
    }
}

fn rust_type_name(node: Node<'_>, src: &[u8]) -> Option<String> {
    match node.kind() {
        "type_identifier" => Some(text(node, src).to_string()),
        "generic_type" => node
            .child_by_field_name("type")
            .or_else(|| node.named_child(0))
            .and_then(|t| rust_type_name(t, src)),
        "scoped_type_identifier" => node
            .child_by_field_name("name")
            .map(|n| text(n, src).to_string()),
        "reference_type" | "pointer_type" => node
            .child_by_field_name("type")
            .or_else(|| node.named_child(0))
            .and_then(|t| rust_type_name(t, src)),
        _ => {
            let mut c = node.walk();
            for ch in node.named_children(&mut c) {
                if let Some(n) = rust_type_name(ch, src) {
                    return Some(n);
                }
            }
            None
        }
    }
}

fn rust_cfg_test(mod_item: Node<'_>, src: &[u8]) -> bool {
    let mut prev = mod_item.prev_sibling();
    while let Some(n) = prev {
        if n.kind() != "attribute_item" {
            break;
        }
        if let Some(attr) = n.named_child(0)
            && attr.kind() == "attribute"
        {
            let mut c = attr.walk();
            let children: Vec<_> = attr.named_children(&mut c).collect();
            if let [id, tree] = children.as_slice()
                && id.kind() == "identifier"
                && text(*id, src) == "cfg"
                && tree.kind() == "token_tree"
                && text(*tree, src).contains("test")
            {
                return true;
            }
        }
        prev = n.prev_sibling();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_matches_go_and_python_shapes() {
        let entries = vec![
            "func Refresh(ctx context.Context) error".into(),
            "func (*Server) ServeHTTP(w http.ResponseWriter, r *http.Request)".into(),
            "field Session.UserID string".into(),
            "type Session struct".into(),
            "invoice: def Invoice.add_line(self, text: str) -> None".into(),
            "invoice: class Invoice".into(),
        ];
        assert!(surface_defines(&entries, "Refresh"));
        assert!(surface_defines(&entries, "Server.ServeHTTP"));
        assert!(surface_defines(&entries, "Session.UserID"));
        assert!(surface_defines(&entries, "Session"));
        assert!(surface_defines(&entries, "Invoice.add_line"));
        assert!(surface_defines(&entries, "Invoice"));
        assert!(!surface_defines(&entries, "Missing"));
    }
}
