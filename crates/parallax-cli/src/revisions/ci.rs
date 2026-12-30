//! Render only a report built or fully audited in this process. Candidate text can appear in
//! evidence, never in a workflow command or unquoted shell argument.

use std::{collections::BTreeSet, fmt::Write};

use serde_json::{json, Value};

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("unavailable")
}

// Keep every field on one line in an indented Markdown code block. Escape
// bidirectional controls, raw HTML and workflow delimiters even inside it.
pub(super) fn literal(s: &str) -> String {
    let mut line = String::new();
    for c in s.chars() {
        match c {
            '<' | '>' | '`' => write!(line, r"\x{:02x}", c as u8).unwrap(),
            ' '..='~' if c != '\\' => line.push(c),
            _ => line.extend(c.escape_default()),
        }
    }
    line.replace("::", r":\x3a").replace("##[", r"##\x5b")
}

fn replay(report: &Value, timeout_ms: u64) -> Vec<String> {
    vec![
        "parallax".into(),
        "revisions".into(),
        format!("--base={}", text(&report["base"]["commit"])),
        format!("--candidate={}", text(&report["candidate"]["commit"])),
        format!("--spec={}", text(&report["spec"]["path"])),
        format!("--path={}", text(&report["base"]["path"])),
        format!("--candidate-path={}", text(&report["candidate"]["path"])),
        format!("--timeout-ms={timeout_ms}"),
    ]
}

fn safe_path(path: &str) -> bool {
    !path.is_empty()
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._- /,%".contains(&b))
}

fn reproduction(summary: &mut String, argv: &[String]) {
    // Print a copyable shell command only for the restricted path alphabet.
    // Keep exact argv separately for all other (potentially hostile) names.
    if argv
        .iter()
        .all(|a| safe_path(a.split_once('=').map_or(a.as_str(), |(_, s)| s)))
    {
        let command = argv
            .iter()
            .map(|s| {
                if s.contains(' ') {
                    format!("'{s}'")
                } else {
                    s.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        writeln!(
            summary,
            "\nReplay from the repository root\n\n    {command}"
        )
        .unwrap();
    } else {
        summary.push_str("\nReplay from the repository root using the JSON `replay_argv` array without a shell.\n");
    }
}

fn mentions(expr: &Value, output: &str) -> bool {
    match expr {
        Value::Object(op) => {
            op.get("ref").and_then(Value::as_str) == Some(output)
                || op.values().any(|arg| mentions(arg, output))
        }
        Value::Array(args) => args.iter().any(|e| mentions(e, output)),
        _ => false,
    }
}

fn annotation(candidate: &Value, line: u64, level: &str, message: &str) -> Value {
    let path = text(&candidate["path"]);
    let encoded = path.replace('%', "%25").replace(',', "%2C");
    let command = format!("::{level} file={encoded},line={line},title=Parallax::{message}");
    json!({"commit":candidate["commit"],"path":path,"line":line,"level":level,"command":command})
}

fn annotations(report: &Value) -> Vec<Value> {
    let candidate = &report["candidate"];
    let comparison = &report["comparison"];
    if !safe_path(text(&candidate["path"])) {
        return vec![];
    }
    // The parser names the side and the original position. A single failure
    // fans out to all claims, but has only one location to publish.
    if let Some(line) = text(&comparison["diagnostic"])
        .strip_prefix("candidate:")
        .and_then(|rest| rest.split_once(':'))
        .and_then(|(line, _)| line.parse::<u64>().ok())
        .filter(|line| *line > 0)
    {
        return vec![annotation(
            candidate,
            line,
            "warning",
            "Unsupported candidate syntax. See the verification summary.",
        )];
    }
    let Some(line) = comparison["candidate"]["start_line"].as_u64() else {
        return vec![];
    };
    let output = text(&comparison["candidate"]["output"]);
    let mut emitted = BTreeSet::new();
    let mut rows = vec![];
    for (i, claim) in comparison["results"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let id = text(&claim["id"]);
        if claim["required"] == true
            && claim["approved"] == true
            && claim["outcome"] == "refuted"
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            && mentions(&comparison["report"]["results"][i]["assert"], output)
            && emitted.insert(id)
        {
            let message=format!("{id} refuted for the pair. Candidate function anchor only. See the witness in the summary.");
            rows.push(annotation(candidate, line, "error", &message));
        }
    }
    rows
}

fn claims(summary: &mut String, comparison: &Value) {
    summary.push_str("\n### Claims and open work\n\n");
    for (i, claim) in comparison["results"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let id = literal(text(&claim["id"]));
        let outcome = text(&claim["outcome"]);
        let role = if claim["required"] == true {
            "required"
        } else {
            "advisory"
        };
        let approval = if claim["approved"] == true {
            "approved"
        } else {
            "draft"
        };
        writeln!(
            summary,
            "    {id} r{} {outcome} ({role}, {approval})",
            claim["revision"]
        )
        .unwrap();
        let nested = &comparison["report"]["results"][i];
        if !nested["when"].is_null() {
            writeln!(
                summary,
                "      Guard  {}",
                literal(&nested["when"].to_string())
            )
            .unwrap();
        }
        if claim["approved"] != true {
            summary.push_str("      Open  Independent approval is missing.\n");
        }
        if outcome != "proven" {
            let reason = claim["reason"]
                .as_str()
                .unwrap_or("See the diagnostic and full evidence.");
            writeln!(summary, "      Open  {}", literal(reason)).unwrap();
        }
    }
    for replay in comparison["replays"].as_array().into_iter().flatten() {
        if replay["purpose"] == "violation" {
            writeln!(
                summary,
                "    Witness {}  {}  observed [base, candidate] {}",
                literal(text(&replay["id"])),
                literal(&replay["inputs"].to_string()),
                replay["observed"]
            )
            .unwrap();
        }
    }
}

/// A separate output mode leaves the original Git report schema untouched.
/// Escape workflow command tokens on the wire while preserving parsed JSON.
pub(super) fn envelope(report: Value, scope: Option<&str>, timeout_ms: u64) -> Value {
    let mut summary = format!(
        "## Parallax · {} (exit {})\n\n",
        text(&report["decision"]),
        report["exit_code"]
    );
    let comparison = &report["comparison"];
    let scope = comparison["report"]["scope"].as_str().or(scope);
    let mut argv = None;
    if !comparison.is_null() {
        writeln!(
            summary,
            "    Scope  {}",
            literal(scope.unwrap_or("unavailable"))
        )
        .unwrap();
        summary.push_str("    Assumptions  Trusted base policy, solver, restricted Rust translation and compiler.\n");
        for name in ["spec", "base", "candidate"] {
            writeln!(
                summary,
                "    {name}  {}  {}",
                text(&report[name]["commit"]),
                literal(text(&report[name]["path"]))
            )
            .unwrap();
        }
        claims(&mut summary, comparison);
        let args = replay(&report, timeout_ms);
        reproduction(&mut summary, &args);
        argv = Some(args);
    }
    if let Some(reason) = report["diagnostic"]
        .as_str()
        .or(comparison["diagnostic"].as_str())
    {
        writeln!(summary, "\n    Open  {}", literal(reason)).unwrap();
    }
    let mut ci = json!({
        "version":1,"target":"git_revisions_ci","exit_code":report["exit_code"],"decision":report["decision"],
        "annotations":annotations(&report),"summary_markdown":summary,"replay_argv":argv
    });
    ci["report"] = report;
    ci
}

pub(super) fn encode(value: &impl serde::Serialize) -> anyhow::Result<String> {
    Ok(serde_json::to_string_pretty(value)?
        .replace("::", r"\u003a\u003a")
        .replace("##[", r"\u0023\u0023["))
}
