//! Python imports: absolute imports resolve against
//! `languages.python.source_roots`, relative imports from the importing
//! file's package.

use tree_sitter::{Node, Parser};

use super::Ctx;

/// `(line, layer)` for each import in `src` (a file at `rel`) that lands in
/// a layer.
pub(super) fn imports(ctx: &Ctx, rel: &str, src: &str) -> Vec<(usize, String)> {
    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_python::LANGUAGE.into())
        .is_err()
    {
        return Vec::new();
    }
    let Some(tree) = parser.parse(src, None) else {
        return Vec::new();
    };
    let mut nodes = Vec::new();
    collect(tree.root_node(), &mut nodes);
    let mut out = Vec::new();
    for node in nodes {
        let line = node.start_position().row + 1;
        for target in targets(ctx, rel, node, src) {
            out.push((line, target));
        }
    }
    out
}

fn collect<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    if matches!(node.kind(), "import_statement" | "import_from_statement") {
        out.push(node);
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect(child, out);
    }
}

fn text<'s>(node: Node, src: &'s str) -> &'s str {
    node.utf8_text(src.as_bytes()).unwrap_or("")
}

fn parts(dotted: &str) -> Vec<String> {
    dotted
        .split('.')
        .filter(|p| !p.is_empty())
        .map(String::from)
        .collect()
}

/// Imported names of a statement: `a.b` for `import a.b as c`, `x` for
/// `from m import x as y`.
fn names<'s>(node: Node, src: &'s str) -> Vec<&'s str> {
    let mut cursor = node.walk();
    node.children_by_field_name("name", &mut cursor)
        .map(|n| {
            let n = if n.kind() == "aliased_import" {
                n.child_by_field_name("name").unwrap_or(n)
            } else {
                n
            };
            text(n, src)
        })
        .collect()
}

fn targets(ctx: &Ctx, rel: &str, node: Node, src: &str) -> Vec<String> {
    let mut found = Vec::new();
    if node.kind() == "import_statement" {
        for name in names(node, src) {
            found.extend(resolve(
                ctx,
                &ctx.cfg.languages.python.source_roots,
                &parts(name),
                false,
            ));
        }
        return found;
    }
    let Some(module) = node.child_by_field_name("module_name") else {
        return found;
    };
    let module = text(module, src);
    let dots = module.chars().take_while(|c| *c == '.').count();
    let base = parts(module);
    let roots: Vec<String> = if dots == 0 {
        ctx.cfg.languages.python.source_roots.clone()
    } else {
        // One dot is the importing file's own package; each more is a parent.
        let mut dir: Vec<&str> = rel.split('/').collect();
        dir.pop();
        for _ in 1..dots {
            dir.pop();
        }
        vec![if dir.is_empty() {
            ".".into()
        } else {
            dir.join("/")
        }]
    };
    let relative = dots > 0;
    let mut any = false;
    for name in names(node, src) {
        let mut p = base.clone();
        p.push(name.to_string());
        let hit = resolve(ctx, &roots, &p, relative);
        any |= !hit.is_empty();
        found.extend(hit);
    }
    if !any {
        found.extend(resolve(ctx, &roots, &base, relative));
    }
    found
}

/// Layer for the longest existing prefix of `module`, under any of `roots`.
/// A relative import may land on the package directory itself.
fn resolve(ctx: &Ctx, roots: &[String], module: &[String], relative: bool) -> Vec<String> {
    for root in roots {
        let min = usize::from(!relative);
        for k in (min..=module.len()).rev() {
            let mut path = if root == "." {
                String::new()
            } else {
                root.clone()
            };
            for seg in &module[..k] {
                if !path.is_empty() {
                    path.push('/');
                }
                path.push_str(seg);
            }
            if path.is_empty() {
                path = ".".into();
            }
            let abs = ctx.root.join(&path);
            let exists = abs.is_dir() || abs.with_extension("py").is_file();
            if exists {
                return ctx.owner(&path).map(String::from).into_iter().collect();
            }
        }
    }
    Vec::new()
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

    fn repo(files: &[(&str, &str)], layers: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (p, c) in files {
            let path = dir.path().join(p);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, c).unwrap();
        }
        for l in layers {
            fs::write(dir.path().join(l).join("AGENTS.md"), "").unwrap();
        }
        dir
    }

    #[test]
    fn python_absolute_imports_use_source_roots() {
        let dir = repo(
            &[
                (
                    "src/app/web/views.py",
                    "import app.auth.tokens\nfrom app.store import db\nimport os\nimport requests\n",
                ),
                ("src/app/auth/tokens.py", ""),
                ("src/app/store/db.py", ""),
            ],
            &["src/app/web", "src/app/auth", "src/app/store"],
        );
        let mut cfg = Config::default();
        cfg.languages.python.source_roots = vec!["src".into()];
        let layers: Vec<String> = ["src/app/auth", "src/app/store", "src/app/web"]
            .map(String::from)
            .into();
        let got = resolve_layer(dir.path(), &cfg, &layers, "src/app/web").unwrap();
        assert_eq!(got, set(&["src/app/auth", "src/app/store"]));
    }

    #[test]
    fn python_relative_imports_resolve_from_the_importing_package() {
        let dir = repo(
            &[
                (
                    "pkg/web/views.py",
                    "from ..auth import tokens\nfrom . import helpers\nfrom .. import store\n",
                ),
                ("pkg/web/helpers.py", ""),
                ("pkg/auth/tokens.py", ""),
                ("pkg/store/__init__.py", ""),
            ],
            &["pkg/web", "pkg/auth", "pkg/store"],
        );
        let layers: Vec<String> = ["pkg/auth", "pkg/store", "pkg/web"]
            .map(String::from)
            .into();
        let got = resolve_layer(dir.path(), &Config::default(), &layers, "pkg/web").unwrap();
        assert_eq!(got, set(&["pkg/auth", "pkg/store"]));
    }
}
