//! Output formats for findings.

use std::collections::BTreeMap;
use std::fmt::Write;

use anyhow::Result;
use serde_json::json;

use super::Format;
use crate::config::Config;
use crate::finding::{Finding, Severity};

pub fn counts(findings: &[Finding]) -> (usize, usize) {
    let errors = findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    (errors, findings.len() - errors)
}

pub fn render(format: Format, cfg: &Config, findings: &[Finding]) -> Result<String> {
    Ok(match format {
        Format::Text => text(findings),
        Format::Json => json(findings)?,
        Format::Github => github(cfg, findings),
        Format::Agent => agent(cfg, findings),
    })
}

fn sev(f: &Finding) -> &'static str {
    match f.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    }
}

fn location(f: &Finding) -> Option<String> {
    f.file.as_ref().map(|file| match f.line {
        Some(l) => format!("{file}:{l}"),
        None => file.clone(),
    })
}

pub fn text(findings: &[Finding]) -> String {
    let mut out = String::new();
    for f in findings {
        let tag = if f.severity == Severity::Warning {
            " (warning)"
        } else {
            ""
        };
        let _ = writeln!(out, "{}  {}{}  {}", f.layer, f.rule, tag, f.message);
        if let Some(loc) = location(f) {
            let _ = writeln!(out, "  at {loc}");
        }
        for d in &f.details {
            let _ = writeln!(out, "  {d}");
        }
    }
    let (e, w) = counts(findings);
    if findings.is_empty() {
        out.push_str("ok: no findings\n");
    } else {
        let _ = writeln!(out, "{e} error(s), {w} warning(s)");
    }
    out
}

pub fn json(findings: &[Finding]) -> Result<String> {
    let (e, w) = counts(findings);
    let v = json!({ "errors": e, "warnings": w, "findings": findings });
    Ok(serde_json::to_string_pretty(&v)? + "\n")
}

fn gh_escape(s: &str, property: bool) -> String {
    let mut o = s
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A");
    if property {
        o = o.replace(':', "%3A").replace(',', "%2C");
    }
    o
}

pub fn github(cfg: &Config, findings: &[Finding]) -> String {
    let mut out = String::new();
    for f in findings {
        let file = f.file.clone().unwrap_or_else(|| {
            if f.layer == "." {
                cfg.context_file.clone()
            } else {
                format!("{}/{}", f.layer, cfg.context_file)
            }
        });
        let mut props = format!("file={}", gh_escape(&file, true));
        if let Some(l) = f.line {
            let _ = write!(props, ",line={l}");
        }
        let mut msg = format!("{} {}", f.rule, f.message);
        for d in &f.details {
            msg.push('\n');
            msg.push_str(d);
        }
        let _ = writeln!(out, "::{} {}::{}", sev(f), props, gh_escape(&msg, false));
    }
    out
}

/// Instructions to a coding agent: per layer, what to edit, what to review
/// and what to run afterwards.
pub fn agent(cfg: &Config, findings: &[Finding]) -> String {
    let mut by_layer: BTreeMap<&str, Vec<&Finding>> = BTreeMap::new();
    for f in findings {
        by_layer.entry(&f.layer).or_default().push(f);
    }
    if by_layer.is_empty() {
        return "stratadoc check passed: nothing to fix.\n".to_string();
    }
    let mut out = String::from("stratadoc check found problems. Fix each layer below.\n");
    for (layer, fs) in by_layer {
        let ctx = if layer == "." {
            cfg.context_file.clone()
        } else {
            format!("{layer}/{}", cfg.context_file)
        };
        let _ = writeln!(out, "\n## Layer {layer}\n");
        let _ = writeln!(out, "Edit: {ctx}");
        let mut sections: Vec<&str> = fs
            .iter()
            .flat_map(|f| sections_for(f.rule).iter().copied())
            .collect();
        sections.sort();
        sections.dedup();
        if !sections.is_empty() {
            let _ = writeln!(out, "Review sections: {}", sections.join(", "));
        }
        out.push_str("Problems:\n");
        for f in &fs {
            let _ = write!(out, "- {} ({}) {}", f.rule, sev(f), f.message);
            if let Some(loc) = location(f) {
                let _ = write!(out, " [{loc}]");
            }
            out.push('\n');
            for d in &f.details {
                let _ = writeln!(out, "    {d}");
            }
        }
        let after = if layer == "." {
            "stratadoc lock .".to_string()
        } else {
            format!("stratadoc lock {layer}")
        };
        let needs_lock = fs.iter().any(|f| {
            matches!(f.rule, "G001" | "G002" | "G003" | "L002") && f.severity == Severity::Error
        });
        if needs_lock {
            let _ = writeln!(out, "Then run: {after}");
        }
        let _ = writeln!(out, "Finally run: stratadoc check {layer}");
    }
    out
}

fn sections_for(rule: &str) -> &'static [&'static str] {
    match rule {
        "F001" => &["frontmatter"],
        "F002" | "F003" | "F004" => &["Purpose", "Invariants", "Start here", "Gotchas"],
        "R001" => &["Invariants", "Start here"],
        "G001" | "G004" | "G005" => &["Purpose", "Invariants", "Start here"],
        "G002" => &["all sections you edited"],
        "G003" => &["Invariants"],
        "D001" | "D002" | "D003" => &["frontmatter (depends_on)"],
        "Q001" => &["Purpose", "Gotchas"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Finding> {
        vec![
            Finding::error("internal/auth", "G001", "surface changed, really")
                .with_details(vec!["- a".into(), "+ b".into()]),
            Finding::warning("pkg/x", "R001", "bad ref").at("pkg/x/AGENTS.md", Some(7)),
        ]
    }

    #[test]
    fn text_has_details_and_summary() {
        let t = text(&sample());
        assert!(t.contains("internal/auth  G001  surface changed"));
        assert!(t.contains("  - a\n  + b\n"));
        assert!(t.contains("pkg/x  R001 (warning)  bad ref\n  at pkg/x/AGENTS.md:7"));
        assert!(t.ends_with("1 error(s), 1 warning(s)\n"));
        assert_eq!(text(&[]), "ok: no findings\n");
    }

    #[test]
    fn json_is_parseable() {
        let v: serde_json::Value = serde_json::from_str(&json(&sample()).unwrap()).unwrap();
        assert_eq!(v["errors"], 1);
        assert_eq!(v["warnings"], 1);
        assert_eq!(v["findings"][1]["severity"], "warning");
        assert_eq!(v["findings"][1]["line"], 7);
    }

    #[test]
    fn github_lines() {
        let g = github(&Config::default(), &sample());
        let lines: Vec<_> = g.lines().collect();
        assert_eq!(
            lines[0],
            "::error file=internal/auth/AGENTS.md::G001 surface changed, really%0A- a%0A+ b"
        );
        assert_eq!(
            lines[1],
            "::warning file=pkg/x/AGENTS.md,line=7::R001 bad ref"
        );
    }

    #[test]
    fn agent_names_file_sections_and_commands() {
        let a = agent(&Config::default(), &sample());
        assert!(a.contains("## Layer internal/auth"));
        assert!(a.contains("Edit: internal/auth/AGENTS.md"));
        assert!(a.contains("Then run: stratadoc lock internal/auth"));
        assert!(a.contains("Finally run: stratadoc check internal/auth"));
        assert!(!a.contains("stratadoc lock pkg/x"));
        assert!(agent(&Config::default(), &[]).contains("passed"));
    }
}
