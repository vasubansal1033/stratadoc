//! Turns a syntax node into a canonical one-line string.
//!
//! The string must depend only on the sequence of tokens in the node, never on
//! the whitespace, line breaks or comments in the source file. That property is
//! what lets a formatter run (gofmt, black, ruff) leave every surface hash
//! unchanged. The spacing rules below only decide how the canonical string
//! looks; any rule that is a pure function of the tokens keeps the property.

use tree_sitter::Node;

/// One token of a rendered node, with the kind of its parent node. The parent
/// kind is needed to place spaces around `[` and `]`, which mean different
/// things in `map[string]int` and `items []Item`.
#[derive(Debug, Clone)]
struct Token<'t> {
    text: String,
    parent: &'t str,
    /// Kind of the parent's parent. Needed to tell a method receiver
    /// (`func (*Server)`) from a function type (`func(*Server)`).
    grandparent: &'t str,
}

/// Node kinds whose full text is kept as one token, so that the inside of a
/// string literal is never re-spaced.
const ATOMIC_KINDS: &[&str] = &[
    "interpreted_string_literal",
    "raw_string_literal",
    "rune_literal",
    "string",
    "concatenated_string",
    // Rust: a lifetime is the tokens `'` and `a`, which must stay glued.
    "lifetime",
    "string_literal",
    "char_literal",
];

/// Decides whether a child should be left out of the rendering. It receives
/// the child node and the field name the child has in its parent, if any.
pub type SkipFn<'a> = dyn Fn(Node, Option<&str>) -> bool + 'a;

/// Renders `node` as a canonical string. Comments are always dropped. Children
/// for which `skip` returns true are dropped with their whole subtree.
pub fn render(node: Node, src: &[u8], skip: &SkipFn) -> String {
    let mut tokens = Vec::new();
    collect(node, src, skip, &mut tokens);
    join(tokens)
}

fn collect<'t>(node: Node<'t>, src: &[u8], skip: &SkipFn, out: &mut Vec<Token<'t>>) {
    if node.is_extra() || node.kind() == "comment" {
        return;
    }
    let parent_node = node.parent();
    let parent = parent_node.map(|p| p.kind()).unwrap_or("");
    let grandparent = parent_node
        .and_then(|p| p.parent())
        .map(|g| g.kind())
        .unwrap_or("");
    if node.child_count() == 0 || ATOMIC_KINDS.contains(&node.kind()) {
        let text = node.utf8_text(src).unwrap_or("").to_string();
        if !text.is_empty() {
            out.push(Token {
                text,
                parent,
                grandparent,
            });
        }
        return;
    }
    let mut cursor = node.walk();
    for (i, child) in node.children(&mut cursor).enumerate() {
        let field = node.field_name_for_child(i as u32);
        if skip(child, field) {
            continue;
        }
        collect(child, src, skip, out);
    }
}

fn is_word(s: &str) -> bool {
    s.chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '"' || c == '\'' || c == '`')
}

/// Kinds of node in which `[` starts a type, as in `[]int` or `[4]byte`.
const TYPE_BRACKET_PARENTS: &[&str] = &["slice_type", "array_type", "implicit_length_array_type"];

/// Kinds of node in which `]` is followed by an element type with no space,
/// as in `[]int`, `[4]byte` and `map[string]int`.
const GLUED_CLOSE_PARENTS: &[&str] = &[
    "slice_type",
    "array_type",
    "implicit_length_array_type",
    "map_type",
];

/// Kinds of node in which `<` and `>` delimit generic arguments (Rust).
const GENERIC_PARENTS: &[&str] = &["type_arguments", "type_parameters", "bracketed_type"];

fn needs_space(prev: &Token<'_>, next: &Token<'_>) -> bool {
    const NO_SPACE_BEFORE: &[&str] = &[")", "]", "}", ",", ".", ":", ";", "::"];
    const NO_SPACE_AFTER: &[&str] = &[
        "(", "[", "{", ".", "*", "**", "&", "...", "~", "@", "::", "?",
    ];
    let (p, n) = (prev.text.as_str(), next.text.as_str());

    // Braces of a struct-like enum variant keep rustfmt's inner spaces:
    // `C { x: u8 }`, but an empty pair stays `C {}`.
    if (p == "{" && prev.grandparent == "enum_variant")
        || (n == "}" && next.grandparent == "enum_variant")
    {
        return !(p == "{" && n == "}");
    }
    if NO_SPACE_BEFORE.contains(&n) || NO_SPACE_AFTER.contains(&p) {
        return false;
    }
    // Rust generics: `Vec<T>`, `fn f<T>(x: T)`. The angle brackets are glued
    // to what they follow and enclose.
    let generic = |t: &Token<'_>| GENERIC_PARENTS.contains(&t.parent);
    if p == "<" && generic(prev) || n == ">" && generic(next) {
        return false;
    }
    if n == "<" && generic(next) && (is_word(p) || p == ">") {
        return false;
    }
    if p == ">" && generic(prev) && n == "(" {
        return false;
    }
    if n == "(" {
        // A parameter list glues to the name or generic parameters before it.
        // After the Go keyword `func`, a method receiver keeps its space
        // (`func (*Server) Get()`) and a function type does not
        // (`func(*Server)`), which is how gofmt prints both.
        if p == "func" {
            return next.grandparent == "method_declaration";
        }
        let glued = is_word(p) || p == "]";
        return !glued;
    }
    if n == "[" {
        let starts_type = TYPE_BRACKET_PARENTS.contains(&next.parent);
        let glued =
            (is_word(p) && !starts_type) || (p == "]" && prev.parent != "type_parameter_list");
        return !glued;
    }
    if p == "]" && is_word(n) {
        return !GLUED_CLOSE_PARENTS.contains(&prev.parent);
    }
    true
}

/// A comma directly before a closing bracket is a layout choice (gofmt adds
/// one to every multi-line parameter list), so it is dropped.
fn drop_trailing_commas(tokens: Vec<Token<'_>>) -> Vec<Token<'_>> {
    let mut out: Vec<Token<'_>> = Vec::with_capacity(tokens.len());
    for tok in tokens {
        let closes = matches!(tok.text.as_str(), ")" | "]" | "}")
            || (tok.text == ">" && GENERIC_PARENTS.contains(&tok.parent));
        if closes && out.last().is_some_and(|prev| prev.text == ",") {
            out.pop();
        }
        out.push(tok);
    }
    // A trailing comma at the very end happens in a Rust `where` clause.
    if out.last().is_some_and(|t| t.text == ",") {
        out.pop();
    }
    out
}

fn join(tokens: Vec<Token<'_>>) -> String {
    let tokens = drop_trailing_commas(tokens);
    let mut out = String::new();
    for (i, tok) in tokens.iter().enumerate() {
        if i > 0 && needs_space(&tokens[i - 1], tok) {
            out.push(' ');
        }
        out.push_str(&tok.text);
    }
    out
}

/// A `SkipFn` that drops nothing.
pub fn keep_all(_: Node, _: Option<&str>) -> bool {
    false
}
