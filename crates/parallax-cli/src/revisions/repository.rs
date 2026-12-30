//! Run each protected check independently and keep uncovered changes visible.
mod plan;
pub(crate) mod starter;
mod summary;

use super::{audit, ci, fallible, Failure, Git, Revisions};
use crate::{read, Format, MAX_BYTES};
use clap::Args;
use parallax_engine::verify::evidence::parse_document;
use plan::Plan;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct CheckRepo {
    /// Local repository with both commits already available.
    #[arg(long, default_value = ".")]
    repo: PathBuf,
    /// Trusted commit for configuration, policies and trait definitions.
    #[arg(long)]
    base: String,
    /// Proposed commit for candidate source files only.
    #[arg(long)]
    candidate: String,
    /// Repository-relative check list in the base commit.
    #[arg(long, default_value = ".parallax.json")]
    config: String,
    /// Expected budget for each solver query in milliseconds.
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
    /// Audit a saved JSON report against the original protected selection.
    #[arg(long)]
    audit: Option<PathBuf>,
    /// Text for review or JSON containing full evidence.
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}

fn failure(e: Failure) -> (u8, String) {
    match e {
        Failure::Input(r) => (2, r),
        Failure::Tool(r) => (3, r),
    }
}

// A missing file cannot hide another rule's reproduced regression.
// Tool failures take priority because they can invalidate the evidence.
fn combine(a: u8, b: u8) -> u8 {
    match (a, b) {
        (3, _) | (_, 3) => 3,
        (1, _) | (_, 1) => 1,
        (2, _) | (_, 2) => 2,
        _ => 0,
    }
}

fn envelope(plan: &Plan, code: u8, checks: Vec<Value>) -> Value {
    let mut doc = json!(plan);
    doc["target"] = json!("repository_check");
    doc["version"] = json!(plan.version());
    doc["release_authority"] = json!(false);
    doc["checks"] = Value::Array(checks);
    doc["exit_code"] = json!(code);
    doc
}

fn row(id: &str, code: u8, report: Value, diagnostic: Option<String>) -> Value {
    json!({"id":id,"exit_code":code,"report":report,"diagnostic":diagnostic})
}

fn graph_failure((code, reason): (u8, String)) -> Failure {
    if code == 3 {
        Failure::Tool(reason)
    } else {
        Failure::Input(reason)
    }
}

impl CheckRepo {
    async fn verify(&self, plan: &Plan) -> (u8, Value) {
        let mut code = if plan.review_required() { 2 } else { 0 };
        let mut checks = Vec::new();
        let mut size = 0;
        for item in &plan.selected {
            let args = item.selection(self, plan);
            let result = if let Some(graph) = item.graph(self, plan) {
                graph.repository_check(None).await.map_err(graph_failure)
            } else if args.fallible {
                fallible::compare(&args).await
            } else {
                args.compare().await.map(|(code, doc, _)| (code, doc))
            };
            let (exit, report, reason) = match result {
                Ok((exit, report)) => {
                    // Do not retain an unbounded collection of nested SMT
                    // reports. Keep running later checks after a size error.
                    let bytes = report.to_string().len();
                    if bytes > 16 * MAX_BYTES as usize - size {
                        (
                            3,
                            Value::Null,
                            Some("combined evidence exceeds 16 MiB".into()),
                        )
                    } else {
                        size += bytes;
                        (exit, report, None)
                    }
                }
                Err(e) => {
                    let (exit, msg) = failure(e);
                    (exit, Value::Null, Some(msg))
                }
            };
            checks.push(row(&item.id, exit, report, reason));
            code = combine(code, exit);
        }
        (code, envelope(plan, code, checks))
    }

    async fn replay(&self, plan: &Plan, bytes: &[u8]) -> Result<(u8, Value), Failure> {
        let mut saved = parse_document(bytes).map_err(Failure::Input)?;
        let mut saved_code = if plan.review_required() { 2 } else { 0 };
        let bad = || Failure::Input("expected one complete comparison per configured check".into());
        let records = saved
            .get_mut("checks")
            .and_then(Value::as_array_mut)
            .ok_or_else(bad)?;
        if records.len() != plan.selected.len() {
            return Err(bad());
        }
        let mut expected = Vec::new();
        let mut reports = Vec::new();
        for (item, record) in plan.selected.iter().zip(records) {
            let nested = record.get_mut("report").ok_or_else(bad)?.take();
            let code = match nested["exit_code"].as_u64() {
                Some(n @ (0 | 1)) => n as u8,
                _ => return Err(bad()),
            };
            expected.push(row(&item.id, code, Value::Null, None));
            saved_code = combine(saved_code, code);
            reports.push(nested);
        }
        // The complete inventory, diff, settings and ordering must match
        // before any nested proof can be credited. Never run saved arguments.
        if saved != envelope(plan, saved_code, expected) {
            return Err(Failure::Input(
                "repository plan, coverage or saved outcome differs".into(),
            ));
        }
        let mut code = 0;
        let mut checks = vec![];
        for (item, report) in plan.selected.iter().zip(reports) {
            let args = item.selection(self, plan);
            let raw = serde_json::to_vec(&report).map_err(|_| bad())?;
            let (exit, nested) = if let Some(graph) = item.graph(self, plan) {
                graph
                    .repository_check(Some(&raw))
                    .await
                    .map_err(graph_failure)?
            } else if args.fallible {
                fallible::audit_bytes(&args, &raw).await?
            } else {
                let audited = audit::audit_bytes(&args, &raw).await;
                (audited.exit_code, json!(audited))
            };
            code = combine(code, exit);
            checks.push(json!({"id":item.id,"exit_code":exit,"audit":nested}));
        }
        Ok((
            code,
            json!({"version":1,"target":"repository_replay","release_authority":false,
            "report_sha256":format!("{:x}",Sha256::digest(bytes)),"checks":checks,
            "saved_exit_code":(code==0).then_some(saved_code),"exit_code":code}),
        ))
    }

    async fn execute(&self) -> Result<(u8, Value), Failure> {
        let plan = Plan::resolve(self).await?;
        if let Some(path) = &self.audit {
            let saved = read(path, 16 * MAX_BYTES)
                .await
                .map_err(|_| Failure::Tool("cannot read repository report within 16 MiB".into()))?;
            self.replay(&plan, &saved).await
        } else {
            Ok(self.verify(&plan).await)
        }
    }

    pub async fn run(self) -> anyhow::Result<u8> {
        let (code, report) = self.execute().await.unwrap_or_else(|e| {
            let (exit, reason) = failure(e);
            let target = if self.audit.is_some() {
                "repository_replay"
            } else {
                "repository_check"
            };
            let doc = json!({
                "version":1,"target":target,"release_authority":false,
                "exit_code":exit,"diagnostic":reason
            });
            (exit, doc)
        });
        let encoded = serde_json::to_string(&report)?
            .replace("::", r"\u003a\u003a")
            .replace("##[", r"\u0023\u0023[");
        if encoded.len() >= 16 * MAX_BYTES as usize {
            println!(
                "{}",
                json!({"version":1,"target":report["target"],"release_authority":false,"exit_code":3,"diagnostic":"repository report exceeds 16 MiB; split the protected configuration"})
            );
            return Ok(3);
        }
        match self.format {
            Format::Json => println!("{encoded}"),
            Format::Text => summary::print(&report),
        }
        Ok(code)
    }
}
