//! Check a single proposed source operator edit against the frozen source pair.

mod audit;
mod focus;

use std::path::PathBuf;

use anyhow::{ensure, Context, Result};
use clap::{ArgGroup, Args};
use parallax_agents::rust_advice::{self, Advice};
use parallax_engine::policy::Outcome;
use parallax_rust::{compare, inspect::inspect_with_spans, repair, Comparison};
use serde::Serialize;
use serde_json::json;

use super::session;
use crate::{read, source::Pair};

#[derive(Args)]
#[command(group(ArgGroup::new("provider").required(true).args(["session","recorded","codex"])))]
pub(crate) struct AdviseRust {
    #[command(flatten)]
    pair: Pair,
    /// Approved required ID with a compiled violation.
    #[arg(long)]
    id: String,
    /// Exchange a request and a raw operator suggestion in a private directory.
    #[arg(long)]
    session: Option<PathBuf>,
    /// Check an offline v1 Rust suggestion.
    #[arg(long)]
    recorded: Option<PathBuf>,
    /// Offer only comparison edits that resolve the selected witness in the model.
    #[arg(long,conflicts_with_all=["recorded","audit"])]
    focus_witness: bool,
    /// Audit a complete saved report against --recorded, without any provider request.
    #[arg(long, requires="recorded", conflicts_with_all=["session","codex"])]
    audit: Option<PathBuf>,
    /// Send spec, candidate source, thresholds, target and witness to Codex. Consumes ChatGPT usage.
    #[arg(long)]
    codex: bool,
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
}

#[derive(Serialize)]
struct Report {
    version: u32,
    target: &'static str,
    provider: &'static str,
    release_authority: bool,
    id: String,
    exit_code: u8,
    diagnostic: Option<String>,
    original: Comparison,
    advice: Option<Advice>,
    edit: Option<Edit>,
    replacement: Option<Comparison>,
    witnesses: Vec<repair::Witness>,
}

impl Report {
    fn finish(mut self, code: u8, reason: Option<String>) -> Result<u8> {
        self.exit_code = code;
        self.diagnostic = reason;
        println!("{}", serde_json::to_string_pretty(&self)?);
        Ok(code)
    }
}

#[derive(Serialize)]
struct Edit {
    byte_start: usize,
    byte_end: usize,
    previous: &'static str,
    operator: String,
}

fn edit(
    source: &[u8],
    thresholds: &[parallax_rust::inspect::Threshold],
    index: usize,
    operator: &str,
) -> Result<(Edit, Vec<u8>)> {
    let site = thresholds.get(index).context("unknown threshold index")?;
    ensure!(site.operator != operator, "operator is unchanged");
    // Locations refer to the original bytes. Validated code is ASCII, but
    // preceding comments can be UTF-8 and line endings can be CRLF.
    let line_start: usize = source
        .split_inclusive(|&b| b == b'\n')
        .take(site.line - 1)
        .map(<[u8]>::len)
        .sum();
    let start = line_start + site.column - 1;
    let end = start + site.operator.len();
    ensure!(
        source.get(start..end) == Some(site.operator.as_bytes()),
        "operator position mismatch"
    );
    let mut changed = source.to_vec();
    changed.splice(start..end, operator.bytes());
    ensure!(changed.len() <= 16384, "edited source exceeds 16 KiB");
    Ok((
        Edit {
            byte_start: start,
            byte_end: end,
            previous: site.operator,
            operator: operator.into(),
        },
        changed,
    ))
}

fn complete(pair: &Comparison) -> bool {
    pair.results
        .iter()
        .all(|claim| matches!(claim.outcome, Outcome::Proven | Outcome::Refuted))
}

impl AdviseRust {
    pub(crate) async fn run(self) -> Result<u8> {
        if let Some(report) = &self.audit {
            let Some(recording) = &self.recorded else {
                return super::invalid("Rust advice audit requires --recorded");
            };
            return audit::run(&self, report, recording).await;
        }
        let (spec, base, candidate) = self.pair.read().await?;
        let original = match compare(&spec, &base, &candidate, self.timeout_ms).await {
            Ok(pair) => pair,
            Err(e) => return super::invalid(e),
        };
        let mut report = Report {
            version: 1,
            target: "rust_advice",
            release_authority: false,
            id: self.id,
            provider: if self.codex {
                "codex"
            } else if self.session.is_some() {
                "session"
            } else {
                "recorded"
            },
            exit_code: 2,
            diagnostic: None,
            original,
            advice: None,
            edit: None,
            replacement: None,
            witnesses: Vec::new(),
        };
        let old = &report.original;
        if old.exit_code == 3 {
            return report.finish(3, Some("original comparison failed to execute".into()));
        }
        if old.exit_code != 1
            || !complete(old)
            || !old.results.iter().any(|r| {
                r.id == report.id && r.approved && r.required && r.outcome == Outcome::Refuted
            })
        {
            return report.finish(
                2,
                Some("expected a complete check and an approved required violation".into()),
            );
        }
        let Some(witness) = old
            .replays
            .iter()
            .find(|r| r.id == report.id && r.purpose == "violation")
        else {
            return report.finish(2, Some("missing compiled witness".into()));
        };
        let sites = match inspect_with_spans(&spec, &candidate) {
            Ok(data) => data.inspection.thresholds,
            Err(e) => return report.finish(2, Some(e)),
        };
        if sites.is_empty() {
            return report.finish(2, Some("candidate has no numeric comparisons".into()));
        }

        let focus = if self.focus_witness {
            match focus::options(&spec, &candidate, &sites, witness) {
                Ok(options) if options.options.iter().all(Vec::is_empty) => {
                    return report.finish(
                        2,
                        Some("no comparison edit resolves the selected witness".into()),
                    )
                }
                Ok(options) => Some(options),
                Err(e) => return report.finish(3, Some(e.to_string())),
            }
        } else {
            None
        };
        let proposal = if let Some(path) = self.recorded {
            match read(&path, 65536).await {
                Ok(bytes) => rust_advice::parse(&bytes),
                Err(e) => return report.finish(3, Some(e.to_string())),
            }
        } else {
            let mut data = json!({
                "spec": std::str::from_utf8(&spec)?,
                "candidate": std::str::from_utf8(&candidate)?,
                "thresholds": sites, "id":report.id, "witness": witness
            });
            let prepared = if let Some(focus) = &focus {
                data["threshold_results"] = json!(focus.threshold_results);
                data["options"] = json!(focus.options);
                rust_advice::focused_prompt(&data.to_string())
            } else {
                rust_advice::prompt(&data.to_string())
            };
            let prompt = match prepared {
                Ok(prompt) => prompt,
                Err(e) => return report.finish(2, Some(e.to_string())),
            };
            if let Some(dir) = self.session {
                let inputs = [&spec[..], &base, &candidate, &self.timeout_ms.to_be_bytes()];
                match session::response(&dir, "rust_advisor", prompt, &inputs).await {
                    Ok(Some(bytes)) => rust_advice::parse(&bytes),
                    Ok(None) => return Ok(2),
                    Err(e) => return report.finish(3, Some(e.to_string())),
                }
            } else if self.codex {
                rust_advice::live(&prompt).await
            } else {
                return report.finish(2, Some("select an advisor".into()));
            }
        };
        let advice = match proposal {
            Ok(a) => a,
            Err(e) => return report.finish(if self.codex { 3 } else { 2 }, Some(e.to_string())),
        };
        if focus.as_ref().is_some_and(|f| !f.accepts(&advice)) {
            report.advice = Some(advice);
            return report.finish(
                2,
                Some("suggestion is outside the selected witness options".into()),
            );
        }
        let edited = edit(&candidate, &sites, advice.threshold_index, &advice.operator);
        report.advice = Some(advice);
        let (patch, changed) = match edited {
            Ok(edit) => edit,
            Err(e) => return report.finish(2, Some(e.to_string())),
        };
        report.edit = Some(patch);
        // Only the selected comparison token is replaced. Pass the new bytes
        // through the full grammar gate before solver or compiler use.
        let new = match compare(&spec, &base, &changed, self.timeout_ms).await {
            Ok(pair) => pair,
            Err(e) => return report.finish(3, Some(e)),
        };
        let code = new.exit_code;
        // A required draft can keep release policy incomplete even after
        // every claim has a conclusive compiled result.
        let replay = if code != 3 && complete(&new) {
            Some(repair::replay_violations(&spec, &base, &changed, &report.original, &new).await)
        } else {
            None
        };
        report.replacement = Some(new);
        match replay {
            Some(Ok(items)) => report.witnesses = items,
            Some(Err(e)) => return report.finish(3, Some(e)),
            None => {
                return report.finish(
                    if code == 3 { 3 } else { 2 },
                    Some("replacement comparison did not complete".into()),
                )
            }
        }
        let diagnostic = (code == 2).then(|| "required claims still need approval".into());
        report.finish(code, diagnostic)
    }
}
