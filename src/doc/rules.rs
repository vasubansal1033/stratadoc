//! Rules F001 to F004 and the description rules for one context file.

use crate::config::Config;
use crate::finding::Finding;

use super::{ContextFile, Frontmatter, Level, RefKind, STUB_MARKER, Section, parse::collapse};

const MAX_GOTCHAS: usize = 10;
const MAX_NAME_CHARS: usize = 64;

pub(super) fn check(layer: &str, file: &str, doc: &ContextFile, cfg: &Config) -> Vec<Finding> {
    let mut out = Vec::new();
    let f001 = |line: usize, msg: String| Finding::error(layer, "F001", msg).at(file, Some(line));

    match (&doc.frontmatter, &doc.frontmatter_error) {
        (Some(fm), _) => {
            for msg in frontmatter_problems(fm, cfg) {
                out.push(f001(1, msg));
            }
        }
        (None, err) => {
            let why = err.as_deref().unwrap_or("unreadable");
            out.push(f001(1, format!("frontmatter is missing or invalid: {why}")));
        }
    }

    sections(layer, file, doc, cfg, &mut out);
    stubs(layer, file, doc, &mut out);
    out.sort();
    out
}

fn name_is_valid(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn frontmatter_problems(fm: &Frontmatter, cfg: &Config) -> Vec<String> {
    let mut out = Vec::new();
    if !name_is_valid(&fm.name) {
        out.push(format!(
            "name `{}` must be 1 to {MAX_NAME_CHARS} characters of lower-case letters, digits and hyphens",
            fm.name
        ));
    }
    let desc = fm.description.trim();
    if desc.is_empty() {
        out.push("description is empty".to_string());
        return out;
    }
    let max = cfg.rules.description_max_chars;
    let len = desc.chars().count();
    if len > max {
        out.push(format!(
            "description is {len} characters, the limit is {max}"
        ));
    }
    let squash = |s: &str| {
        collapse(&s.replace('-', " "))
            .trim_end_matches(['.', '!', ':'])
            .to_lowercase()
    };
    if !fm.name.is_empty() && squash(desc) == squash(&fm.name) {
        out.push("description only repeats the name".to_string());
    }
    let lower = desc.to_lowercase();
    if let Some(p) = cfg
        .rules
        .description_banned_prefixes
        .iter()
        .find(|p| !p.trim().is_empty() && lower.starts_with(&p.trim().to_lowercase()))
    {
        out.push(format!("description starts with the banned phrase `{p}`"));
    }
    out
}

fn sections(layer: &str, file: &str, doc: &ContextFile, cfg: &Config, out: &mut Vec<Finding>) {
    // Without valid frontmatter the level is unknown, so only the sections
    // required at every level are demanded.
    let package = doc
        .frontmatter
        .as_ref()
        .is_some_and(|f| f.level == Level::Package);
    let required = |name: &str| match name {
        "Purpose" | "Start here" => true,
        "Invariants" => package,
        _ => false,
    };

    for name in ["Purpose", "Invariants", "Start here"] {
        if required(name) && doc.section(name).is_none() {
            out.push(
                Finding::error(
                    layer,
                    "F002",
                    format!("required section `{name}` is missing"),
                )
                .at(file, None),
            );
        }
    }

    let f003 = |s: &Section, line: usize, msg: String| {
        Finding::error(layer, "F003", format!("section `{}`: {msg}", s.heading))
            .at(file, Some(line))
    };

    if let Some(s) = doc.section("Purpose") {
        let [lo, hi] = cfg.rules.purpose_words;
        let words = s.body.split_whitespace().count();
        if words < lo || words > hi {
            out.push(f003(
                s,
                s.line,
                format!("has {words} words, expected {lo} to {hi}"),
            ));
        }
    }
    if let Some(s) = doc.section("Invariants") {
        if s.items.is_empty() && required("Invariants") {
            out.push(f003(s, s.line, "has no items".to_string()));
        }
        for i in &s.items {
            if !i.references.iter().any(|r| r.kind == RefKind::Test) {
                out.push(f003(
                    s,
                    i.line,
                    "item has no `[test: ...]` reference".to_string(),
                ));
            }
        }
    }
    if let Some(s) = doc.section("Start here") {
        if s.items.is_empty() {
            out.push(f003(s, s.line, "has no items".to_string()));
        }
        for i in &s.items {
            let ok = i
                .references
                .iter()
                .any(|r| matches!(r.kind, RefKind::File | RefKind::Symbol));
            if !ok {
                out.push(f003(
                    s,
                    i.line,
                    "item has no `[file: ...]` or `[symbol: ...]` reference".to_string(),
                ));
            }
        }
    }
    if let Some(s) = doc.section("Gotchas")
        && s.items.len() > MAX_GOTCHAS
    {
        out.push(f003(
            s,
            s.line,
            format!("has {} items, at most {MAX_GOTCHAS} allowed", s.items.len()),
        ));
    }
}

fn stubs(layer: &str, file: &str, doc: &ContextFile, out: &mut Vec<Finding>) {
    let human_end = doc.generated.as_ref().map_or(doc.text.len(), |r| r.start);
    for (i, l) in doc.text[..human_end].lines().enumerate() {
        if l.contains(STUB_MARKER) {
            out.push(
                Finding::error(layer, "F004", "stub text from `init` is still present")
                    .at(file, Some(i + 1)),
            );
        }
    }
}
