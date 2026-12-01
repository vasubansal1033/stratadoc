//! Line-based parser for context files. Never fails.

use std::ops::Range;

use super::{
    ContextFile, Frontmatter, GENERATED_END, GENERATED_START, Item, RefKind, Reference, Section,
};

/// A line with its byte offset in the text and its 1-based number.
struct Line<'a> {
    start: usize,
    end: usize,
    number: usize,
    text: &'a str,
}

fn lines(text: &str) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, raw) in text.split_inclusive('\n').enumerate() {
        let end = start + raw.len();
        out.push(Line {
            start,
            end,
            number: i + 1,
            text: raw.trim_end_matches(['\n', '\r']),
        });
        start = end;
    }
    out
}

pub(super) fn parse(text: &str) -> ContextFile {
    let all = lines(text);

    // Frontmatter: first line `---`, up to the next `---` line.
    let mut body_from = 0;
    let (frontmatter, frontmatter_error) =
        if all.first().is_some_and(|l| l.text.trim_end() == "---") {
            match all[1..].iter().position(|l| l.text.trim_end() == "---") {
                Some(p) => {
                    body_from = p + 2;
                    let yaml = &text[all[1].start..all[p + 1].start];
                    match serde_norway::from_str::<Frontmatter>(yaml) {
                        Ok(f) => (Some(f), None),
                        Err(e) => (None, Some(e.to_string())),
                    }
                }
                None => {
                    body_from = all.len();
                    (
                        None,
                        Some("frontmatter is not closed by a `---` line".into()),
                    )
                }
            }
        } else {
            (
                None,
                Some("the file does not start with a `---` line".into()),
            )
        };

    // Generated block markers.
    let start_idx = all
        .iter()
        .enumerate()
        .skip(body_from)
        .find(|(_, l)| l.text.trim() == GENERATED_START)
        .map(|(i, _)| i);
    let end_idx = start_idx.and_then(|s| {
        all.iter()
            .enumerate()
            .skip(s + 1)
            .find(|(_, l)| l.text.trim() == GENERATED_END)
            .map(|(i, _)| i)
    });
    let generated: Option<Range<usize>> = match (start_idx, end_idx) {
        (Some(s), Some(e)) => Some(all[s].end..all[e].start),
        _ => None,
    };
    // Human-written lines end where a complete block starts.
    let human_to = match (generated.is_some(), start_idx) {
        (true, Some(s)) => s,
        _ => all.len(),
    };

    let sections = sections(&all[body_from.min(human_to)..human_to]);
    ContextFile {
        text: text.to_string(),
        frontmatter,
        frontmatter_error,
        sections,
        generated,
    }
}

fn sections(all: &[Line<'_>]) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    let mut fence = false;
    let mut current: Option<(String, usize, Vec<&Line<'_>>)> = None;
    let mut done: Vec<(String, usize, Vec<&Line<'_>>)> = Vec::new();
    for l in all {
        if l.text.trim_start().starts_with("```") || l.text.trim_start().starts_with("~~~") {
            fence = !fence;
        }
        if !fence && let Some(h) = l.text.strip_prefix("## ") {
            if let Some(c) = current.take() {
                done.push(c);
            }
            current = Some((h.trim().to_string(), l.number, Vec::new()));
            continue;
        }
        if let Some(c) = current.as_mut() {
            c.2.push(l);
        }
    }
    done.extend(current);
    for (heading, line, body_lines) in done {
        let body = body_lines
            .iter()
            .map(|l| l.text)
            .collect::<Vec<_>>()
            .join("\n");
        out.push(Section {
            heading,
            line,
            items: items(&body_lines),
            body,
        });
    }
    out
}

fn items(body: &[&Line<'_>]) -> Vec<Item> {
    let mut out: Vec<(usize, Vec<&Line<'_>>)> = Vec::new();
    let mut fence = false;
    for l in body {
        if l.text.trim_start().starts_with("```") {
            fence = !fence;
        }
        if fence {
            continue;
        }
        if l.text.starts_with("- ") || l.text == "-" {
            out.push((l.number, vec![l]));
        } else if l.text.trim().is_empty() {
            // A blank line ends the current item.
            out.push((0, Vec::new()));
        } else if let Some(last) = out.last_mut()
            && last.0 != 0
        {
            last.1.push(l);
        }
    }
    out.into_iter()
        .filter(|(n, _)| *n != 0)
        .map(|(line, ls)| {
            let text = ls
                .iter()
                .map(|l| l.text.trim())
                .collect::<Vec<_>>()
                .join(" ");
            let text = text.strip_prefix('-').unwrap_or(&text).trim().to_string();
            let references = ls
                .iter()
                .flat_map(|l| references(l.text, l.number))
                .collect();
            Item {
                line,
                text,
                references,
            }
        })
        .collect()
}

fn references(line: &str, number: usize) -> Vec<Reference> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else { break };
        let inner = &after[..close];
        if let Some((kind, target)) = inner.split_once(':') {
            let kind = match kind.trim() {
                "file" => Some(RefKind::File),
                "symbol" => Some(RefKind::Symbol),
                "test" => Some(RefKind::Test),
                _ => None,
            };
            let target = target.trim();
            if let (Some(kind), false) = (kind, target.is_empty()) {
                out.push(Reference {
                    kind,
                    target: target.to_string(),
                    line: number,
                });
            }
        }
        rest = &after[close + 1..];
    }
    out
}

pub(super) fn references_of(doc: &ContextFile) -> Vec<&Reference> {
    doc.sections
        .iter()
        .flat_map(|s| s.items.iter().flat_map(|i| i.references.iter()))
        .collect()
}

/// Collapses every run of whitespace to one space and trims the ends.
pub(super) fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn doc_hash(doc: &ContextFile) -> String {
    use sha2::{Digest, Sha256};
    let human = match &doc.generated {
        Some(r) => format!("{}{}", &doc.text[..r.start], &doc.text[r.end..]),
        None => doc.text.clone(),
    };
    let digest = Sha256::digest(collapse(&human).as_bytes());
    let mut hex = String::from("sha256:");
    for b in digest.iter() {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

pub(super) fn with_generated(doc: &ContextFile, body: &str) -> String {
    let mut body = body.to_string();
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    match &doc.generated {
        Some(r) => format!("{}{}{}", &doc.text[..r.start], body, &doc.text[r.end..]),
        None => {
            let mut out = doc.text.trim_end().to_string();
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            out.push_str(GENERATED_START);
            out.push('\n');
            out.push_str(&body);
            out.push_str(GENERATED_END);
            out.push('\n');
            out
        }
    }
}
