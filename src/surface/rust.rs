//! Rust surface extraction.
//!
//! The public surface of a Rust layer is every declaration marked plain `pub`
//! (not `pub(crate)`, `pub(super)` or `pub(in ...)`) in the files the layer
//! owns: functions, structs with their `pub` fields, enums with their
//! variants, traits with their methods, constants, statics, type aliases, and
//! the `pub` methods of inherent `impl` blocks. Entries are rendered without
//! the visibility keyword and without bodies or values:
//!
//! ```text
//! fn Lock.render(&self) -> String
//! field Lock.version: String
//! method Rule.check(&self, layer: &Layer) -> Vec<Finding>
//! const MAX: usize
//! ```
//!
//! An entry from a submodule is prefixed with its module path relative to the
//! layer (`lock::diff: fn classify(...)`), as in Python, because moving an item
//! to another module changes how callers import it. `#[cfg(test)]` items are
//! skipped; test files are filtered out by `Lang::is_test_file`.
//!
//! Imports are the `use` paths as written, with layout normalised.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use tree_sitter::{Language, Node, Parser, Query, QueryCursor, StreamingIterator};

use super::FileSurface;
use super::normalize::render;

const QUERY: &str = include_str!("queries/rust.scm");

/// Bumped whenever a change in this file or in queries/rust.scm can change
/// the output for unchanged input. Lock files record it, see docs/design.md.
pub const EXTRACTOR_VERSION: &str = "rust@1";

pub fn language() -> Language {
    tree_sitter_rust::LANGUAGE.into()
}

fn text<'a>(node: Node, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

/// True for a plain `pub`, the only visibility that reaches other crates.
fn is_pub(item: Node, src: &[u8]) -> bool {
    let mut c = item.walk();
    item.children(&mut c)
        .any(|ch| ch.kind() == "visibility_modifier" && text(ch, src) == "pub")
}

/// True when an attribute directly above the item is `#[cfg(test)]` or
/// `#[test]`, ignoring spacing.
fn is_test_only(item: Node, src: &[u8]) -> bool {
    let mut prev = item.prev_sibling();
    while let Some(p) = prev {
        match p.kind() {
            "attribute_item" => {
                let a: String = text(p, src).split_whitespace().collect();
                if a == "#[cfg(test)]" || a == "#[test]" {
                    return true;
                }
            }
            "line_comment" | "block_comment" => {}
            _ => return false,
        }
        prev = p.prev_sibling();
    }
    false
}

/// Renders `item` without its visibility, its body (or value) and the closing
/// semicolon. `drop_eq` also drops the `=` of a `const` or `static`, whose
/// value is not part of the surface.
fn header(item: Node, src: &[u8], drop_eq: bool) -> String {
    render(item, src, &|child, field| {
        child.parent() == Some(item)
            && (child.kind() == "visibility_modifier"
                || child.kind() == ";"
                || field == Some("body")
                || (drop_eq && (field == Some("value") || child.kind() == "=")))
    })
}

/// Replaces the first `fn ` in a rendered function header with `lead`
/// followed by the qualifier, so `fn render(&self)` becomes
/// `fn Lock.render(&self)` or `method Lock.render(&self)`.
fn qualify(rendered: &str, lead: &str, owner: &str) -> String {
    match rendered.find("fn ") {
        Some(pos) => format!(
            "{}{lead} {owner}.{}",
            &rendered[..pos],
            &rendered[pos + 3..]
        ),
        None => rendered.to_string(),
    }
}

/// Name of a type as written in an `impl` header, without generic arguments:
/// `Lock` for `Lock`, `Wrapper<T>` and `crate::Lock`.
fn type_name(ty: Node, src: &[u8]) -> String {
    match ty.kind() {
        "generic_type" => ty
            .child_by_field_name("type")
            .map(|t| type_name(t, src))
            .unwrap_or_default(),
        "scoped_type_identifier" => ty
            .child_by_field_name("name")
            .map(|n| text(n, src).to_string())
            .unwrap_or_default(),
        _ => render(ty, src, &|_, _| false),
    }
}

struct Ctx<'a> {
    src: &'a [u8],
    /// Module path of the file within its layer, extended by inline modules.
    entries: BTreeSet<String>,
    /// Types declared in this file without plain `pub`. Methods of an impl
    /// block for such a type cannot be reached from outside.
    private_types: BTreeSet<String>,
}

impl Ctx<'_> {
    fn add(&mut self, module: &str, entry: String) {
        if module.is_empty() {
            self.entries.insert(entry);
        } else {
            self.entries.insert(format!("{module}: {entry}"));
        }
    }

    /// Reads one item. `module` is the `::`-joined module path.
    fn item(&mut self, node: Node, module: &str) {
        if is_test_only(node, self.src) {
            return;
        }
        let src = self.src;
        let name = node
            .child_by_field_name("name")
            .map(|n| text(n, src))
            .unwrap_or("");
        match node.kind() {
            "function_item" if is_pub(node, src) => {
                let entry = header(node, src, false);
                self.add(module, entry);
            }
            "const_item" if is_pub(node, src) => {
                let entry = header(node, src, true);
                self.add(module, entry);
            }
            "static_item" if is_pub(node, src) => {
                let entry = header(node, src, true);
                self.add(module, entry);
            }
            "type_item" if is_pub(node, src) => {
                let entry = header(node, src, false);
                self.add(module, entry);
            }
            "struct_item" if is_pub(node, src) => {
                let entry = header(node, src, false);
                self.add(module, entry);
                if let Some(body) = node.child_by_field_name("body") {
                    self.fields(name, body, module);
                }
            }
            "enum_item" if is_pub(node, src) => {
                let entry = header(node, src, false);
                self.add(module, entry);
                if let Some(body) = node.child_by_field_name("body") {
                    self.variants(name, body, module);
                }
            }
            "trait_item" if is_pub(node, src) => {
                let entry = header(node, src, false);
                self.add(module, entry);
                if let Some(body) = node.child_by_field_name("body") {
                    self.trait_methods(name, body, module);
                }
            }
            "impl_item" => self.impl_block(node, module),
            "mod_item" if is_pub(node, src) => {
                // `pub mod x;` lives in its own file, which is read on its
                // own. An inline module contributes its items here.
                if let Some(body) = node.child_by_field_name("body") {
                    let inner = if module.is_empty() {
                        name.to_string()
                    } else {
                        format!("{module}::{name}")
                    };
                    let mut c = body.walk();
                    for child in body.named_children(&mut c) {
                        self.item(child, &inner);
                    }
                }
            }
            _ => {}
        }
    }

    /// Fields of a `pub` struct that are themselves `pub`.
    fn fields(&mut self, owner: &str, body: Node, module: &str) {
        let src = self.src;
        let mut c = body.walk();
        if body.kind() == "field_declaration_list" {
            for field in body.named_children(&mut c) {
                if field.kind() == "field_declaration" && is_pub(field, src) {
                    let r = render(field, src, &|child, _| {
                        child.kind() == "visibility_modifier"
                    });
                    self.add(module, format!("field {owner}.{r}"));
                }
            }
            return;
        }
        // Tuple struct: `pub struct W(pub u32, u8)`. Types are plain children
        // preceded by an optional visibility.
        let mut public = false;
        let mut index = 0;
        for (i, child) in body.children(&mut c).enumerate() {
            if child.kind() == "visibility_modifier" {
                public = text(child, src) == "pub";
            } else if body.field_name_for_child(i as u32) == Some("type") {
                if public {
                    let r = render(child, src, &|_, _| false);
                    self.add(module, format!("field {owner}.{index}: {r}"));
                }
                public = false;
                index += 1;
            }
        }
    }

    fn variants(&mut self, owner: &str, body: Node, module: &str) {
        let src = self.src;
        let mut c = body.walk();
        for variant in body.named_children(&mut c) {
            if variant.kind() != "enum_variant" {
                continue;
            }
            // The discriminant (`= 1`) is a value, not part of the contract.
            let r = render(variant, src, &|child, field| {
                child.parent() == Some(variant)
                    && (child.kind() == "visibility_modifier"
                        || field == Some("value")
                        || child.kind() == "=")
            });
            self.add(module, format!("variant {owner}.{r}"));
        }
    }

    fn trait_methods(&mut self, owner: &str, body: Node, module: &str) {
        let src = self.src;
        let mut c = body.walk();
        for member in body.named_children(&mut c) {
            if matches!(member.kind(), "function_item" | "function_signature_item")
                && !is_test_only(member, src)
            {
                let r = header(member, src, false);
                self.add(module, qualify(&r, "method", owner));
            }
        }
    }

    fn impl_block(&mut self, node: Node, module: &str) {
        let src = self.src;
        // `impl Trait for Type` has no `pub` methods of its own: they are the
        // trait's, and the trait is where the surface records them.
        if node.child_by_field_name("trait").is_some() {
            return;
        }
        let Some(ty) = node.child_by_field_name("type") else {
            return;
        };
        let owner = type_name(ty, src);
        if self.private_types.contains(&owner) {
            return;
        }
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut c = body.walk();
        for member in body.named_children(&mut c) {
            if member.kind() == "function_item" && is_pub(member, src) && !is_test_only(member, src)
            {
                let r = header(member, src, false);
                self.add(module, qualify(&r, "fn", &owner));
            }
        }
    }
}

/// Names of types declared in the file without plain `pub`, at any module
/// depth. Impl blocks for them are skipped.
fn private_types(root: Node, src: &[u8]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let mut c = node.walk();
        for child in node.named_children(&mut c) {
            match child.kind() {
                "struct_item" | "enum_item" | "union_item" | "trait_item" | "type_item" => {
                    if !is_pub(child, src)
                        && let Some(n) = child.child_by_field_name("name")
                    {
                        out.insert(text(n, src).to_string());
                    }
                }
                "mod_item" => {
                    if let Some(body) = child.child_by_field_name("body") {
                        stack.push(body);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// `module` is the path of the file relative to its layer, for example
/// `lock::diff` for `lock/diff.rs` and empty for `lib.rs`.
pub fn extract(src: &[u8], module: &str) -> Result<FileSurface> {
    let lang = language();
    let mut parser = Parser::new();
    parser
        .set_language(&lang)
        .context("loading the Rust grammar")?;
    let tree = parser.parse(src, None).context("parsing Rust source")?;
    super::reject_syntax_errors(&tree)?;
    let query = Query::new(&lang, QUERY).context("compiling queries/rust.scm")?;
    let root = tree.root_node();

    let mut ctx = Ctx {
        src,
        entries: BTreeSet::new(),
        private_types: private_types(root, src),
    };
    let mut imports = BTreeSet::new();
    let names = query.capture_names();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(&query, root, src);
    while let Some(m) = matches.next() {
        for cap in m.captures() {
            match names[cap.index as usize] {
                "item" => ctx.item(cap.node, module),
                "use" => {
                    imports.insert(render(cap.node, src, &|_, _| false));
                }
                _ => {}
            }
        }
    }
    Ok(FileSurface {
        entries: ctx.entries,
        imports,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(src: &str) -> Vec<String> {
        extract(src.as_bytes(), "")
            .unwrap()
            .entries
            .into_iter()
            .collect()
    }

    #[test]
    fn only_plain_pub_counts() {
        let got = entries("pub fn a() {}\npub(crate) fn b() {}\npub(super) fn c() {}\nfn d() {}\n");
        assert_eq!(got, ["fn a()"]);
    }

    #[test]
    fn functions_keep_generics_modifiers_and_where_clauses() {
        let got = entries(
            "pub async unsafe fn f<'a, T: Clone + ?Sized>(x: &'a T, y: Vec<Option<T>>) -> Result<(), Box<dyn Error + 'static>>\n\
             where\n    T: Send,\n{ todo!() }\n",
        );
        assert_eq!(
            got,
            [
                "async unsafe fn f<'a, T: Clone + ?Sized>(x: &'a T, y: Vec<Option<T>>) -> Result<(), Box<dyn Error + 'static>> where T: Send"
            ]
        );
    }

    #[test]
    fn structs_list_only_pub_fields() {
        let got = entries(
            "pub struct S<T> { pub a: u32, b: u32, pub(crate) c: u8, pub d: Vec<T> }\n\
             pub struct W(pub u32, u8, pub String);\n\
             struct Hidden { pub x: u8 }\n",
        );
        assert_eq!(
            got,
            [
                "field S.a: u32",
                "field S.d: Vec<T>",
                "field W.0: u32",
                "field W.2: String",
                "struct S<T>",
                "struct W",
            ]
        );
    }

    #[test]
    fn enums_list_variants_without_discriminants() {
        let got = entries("pub enum E { A, B(u8, String), C { x: u8 }, D = 4 }\n");
        assert_eq!(
            got,
            [
                "enum E",
                "variant E.A",
                "variant E.B(u8, String)",
                "variant E.C { x: u8 }",
                "variant E.D",
            ]
        );
    }

    #[test]
    fn traits_list_methods() {
        let got = entries(
            "pub trait Rule: Send { fn id(&self) -> &str; fn run(&self) -> u8 { 1 } }\ntrait P { fn x(); }\n",
        );
        assert_eq!(
            got,
            [
                "method Rule.id(&self) -> &str",
                "method Rule.run(&self) -> u8",
                "trait Rule: Send",
            ]
        );
    }

    #[test]
    fn impl_methods_are_rendered_with_their_type() {
        let got = entries(
            "pub struct Lock;\nimpl Lock { pub fn render(&self) -> String { String::new() } fn p(&self) {} pub(crate) fn q() {} }\n\
             impl<T> Wrapper<T> { pub const fn new(t: T) -> Self { Wrapper(t) } }\n\
             impl Default for Lock { fn default() -> Self { Lock } }\n\
             struct Inner;\nimpl Inner { pub fn hidden() {} }\n",
        );
        assert_eq!(
            got,
            [
                "const fn Wrapper.new(t: T) -> Self",
                "fn Lock.render(&self) -> String",
                "struct Lock",
            ]
        );
    }

    #[test]
    fn consts_statics_and_aliases_drop_values() {
        let got = entries(
            "pub const MAX: usize = 4 * 1024;\npub static mut COUNT: u64 = 0;\npub type Res<T> = Result<T, Error>;\nconst PRIVATE: u8 = 1;\n",
        );
        assert_eq!(
            got,
            [
                "const MAX: usize",
                "static mut COUNT: u64",
                "type Res<T> = Result<T, Error>",
            ]
        );
    }

    #[test]
    fn inline_modules_prefix_and_private_ones_hide() {
        let got = entries(
            "pub mod a { pub fn f() {} pub mod b { pub fn g() {} } fn h() {} }\nmod hidden { pub fn i() {} }\n",
        );
        assert_eq!(got, ["a: fn f()", "a::b: fn g()"]);
    }

    #[test]
    fn cfg_test_items_contribute_nothing() {
        let got = entries(
            "pub fn keep() {}\n#[cfg(test)]\nmod tests { pub fn helper() {} }\n#[cfg(test)]\npub fn only_in_tests() {}\n",
        );
        assert_eq!(got, ["fn keep()"]);
    }

    #[test]
    fn file_module_prefixes_entries() {
        let fs = extract(b"pub fn classify() {}", "lock::diff").unwrap();
        assert_eq!(
            fs.entries.into_iter().collect::<Vec<_>>(),
            ["lock::diff: fn classify()"]
        );
    }

    #[test]
    fn imports_are_use_paths_as_written() {
        let fs = extract(
            b"use std::collections::{BTreeMap,\n BTreeSet,};\nuse crate::a::b;\npub use super::c as d;\nfn f() { use std::fmt::Write; }\n",
            "",
        )
        .unwrap();
        assert_eq!(
            fs.imports.into_iter().collect::<Vec<_>>(),
            [
                "crate::a::b",
                "std::collections::{BTreeMap, BTreeSet}",
                "std::fmt::Write",
                "super::c as d",
            ]
        );
    }

    #[test]
    fn layout_comments_and_bodies_do_not_change_entries() {
        let a = entries(
            "pub fn f<T>(a: &'a T, b: Vec<T>) -> Option<T> where T: Clone { body() }\npub struct S { pub a: u32 }\n",
        );
        let b = entries(
            "/// doc\npub fn f<T>(\n    a: &'a T, // x\n    b: Vec<T>,\n) -> Option<T>\nwhere\n    T: Clone,\n{\n    other();\n    1\n}\n#[derive(Debug)]\npub struct S {\n    /// c\n    pub a:\n        u32,\n}\n",
        );
        assert_eq!(a, b);
    }

    #[test]
    fn syntax_errors_are_reported() {
        let err = extract(b"pub fn (", "").unwrap_err();
        assert!(format!("{err:#}").contains("syntax error near line"));
    }
}
