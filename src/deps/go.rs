//! Go imports: the module path in `go.mod` is removed from an import path and
//! the remaining directory is matched to the layer that owns it.

use std::path::Path;

use tree_sitter::{Node, Parser};

use super::Ctx;

/// The `module` line of `go.mod` at the repository root, if there is one.
pub(super) fn module_path(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join("go.mod")).ok()?;
    text.lines().find_map(|l| {
        let rest = l.trim().strip_prefix("module")?;
        let name = rest.trim().trim_matches('"');
        (!name.is_empty() && rest.starts_with(char::is_whitespace)).then(|| name.to_string())
    })
}

/// `(line, layer)` for each import in `src` that lands in a layer.
pub(super) fn imports(ctx: &Ctx, module: Option<&str>, src: &str) -> Vec<(usize, String)> {
    let Some(module) = module else {
        return Vec::new();
    };
    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .is_err()
    {
        return Vec::new();
    }
    let Some(tree) = parser.parse(src, None) else {
        return Vec::new();
    };
    let mut specs = Vec::new();
    collect(tree.root_node(), &mut specs);
    specs
        .into_iter()
        .filter_map(|n| {
            let path = n.child_by_field_name("path")?;
            let text = path
                .utf8_text(src.as_bytes())
                .ok()?
                .trim_matches(['"', '`']);
            let dir = if text == module {
                "."
            } else {
                text.strip_prefix(module)?.strip_prefix('/')?
            };
            let layer = ctx.owner(dir)?;
            Some((n.start_position().row + 1, layer.to_string()))
        })
        .collect()
}

fn collect<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    if node.kind() == "import_spec" {
        out.push(node);
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect(child, out);
    }
}

#[cfg(test)]
mod tests {
    use super::super::resolve_layer;
    use crate::config::Config;
    use std::collections::BTreeSet;
    use std::fs;

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn go_imports_resolve_through_module_path() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        fs::write(r.join("go.mod"), "module example.com/app\n\ngo 1.22\n").unwrap();
        for d in ["internal/auth", "internal/store", "cmd"] {
            fs::create_dir_all(r.join(d)).unwrap();
            fs::write(r.join(d).join("AGENTS.md"), "").unwrap();
        }
        fs::write(
            r.join("cmd/main.go"),
            "package main\n\nimport (\n\t\"fmt\"\n\t\"example.com/app/internal/auth\"\n\ts \"example.com/app/internal/store/sub\"\n\t\"github.com/x/y\"\n)\n",
        )
        .unwrap();
        let layers: Vec<String> = ["cmd", "internal/auth", "internal/store"]
            .map(String::from)
            .into();
        let got = resolve_layer(r, &Config::default(), &layers, "cmd").unwrap();
        assert_eq!(got, set(&["internal/auth", "internal/store"]));
    }
}
