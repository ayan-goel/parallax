//! Append-only snapshots of conclusive model evidence and ordered replay.

mod storage;
mod timeline;

use std::{collections::BTreeSet, io::ErrorKind, path::PathBuf};

use anyhow::Result;
use clap::{Args, Subcommand};
use parallax_engine::verify::evidence::audit;
use serde_json::{json, Value};
use tokio::task::spawn_blocking;

use crate::{read, Files, MAX_BYTES};

#[derive(Args)]
pub(super) struct History {
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Audit and retain one exact manifest, model and standalone report. Never overwrite.
    Archive(Archive),
    /// Replay the requested revisions in the exact order supplied. No release authority.
    Replay(Replay),
}

#[derive(Args)]
struct Archive {
    /// Dedicated private directory. Its parent must already exist.
    #[arg(long)]
    dir: PathBuf,
    /// Unique label of 1–64 ASCII letters, digits, hyphens or underscores.
    #[arg(long,value_parser=storage::label)]
    revision: String,
    #[command(flatten)]
    files: Files,
    /// Original standalone verify JSON, version 1 or 2.
    #[arg(long)]
    report: PathBuf,
    /// Expected per-query solver budget, independent of the report.
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
}

#[derive(Args)]
struct Replay {
    /// Dedicated private directory containing history snapshots.
    #[arg(long)]
    dir: PathBuf,
    /// Repeat for up to 32 distinct labels in chronological order.
    #[arg(long,required=true,value_parser=storage::label)]
    revision: Vec<String>,
    /// One expected solver budget for all revisions, or one per revision in order.
    #[arg(long, default_value = "5000")]
    timeout_ms: Vec<u64>,
}

impl History {
    pub async fn run(self) -> Result<u8> {
        let result = match self.action {
            Action::Archive(input) => input.run().await?,
            Action::Replay(input) => input.run().await?,
        };
        println!("{}", serde_json::to_string_pretty(&result)?);
        Ok(serde_json::from_value(result["exit_code"].clone())?)
    }
}

impl Archive {
    async fn run(self) -> Result<Value> {
        let ((spec, model), report) =
            tokio::try_join!(self.files.read(), read(&self.report, 16 * MAX_BYTES))?;
        let audit = audit(&report, &spec, &model, self.timeout_ms).await;
        let mut result = json!({
            "version":1,"target":"model_archive","release_authority":false,
            "revision":self.revision,"published":false,"exit_code":audit.exit_code,"audit":audit
        });
        if audit.exit_code != 0 {
            return Ok(result);
        }
        let published =
            spawn_blocking(move || storage::publish(&self.dir, self.revision, spec, model, report))
                .await?;
        match published {
            Ok(digest) => {
                result["published"] = json!(true);
                result["snapshot_sha256"] = json!(digest);
            }
            Err(e) if matches!(e.kind(), ErrorKind::AlreadyExists | ErrorKind::InvalidData) => {
                result["exit_code"] = json!(2);
                result["diagnostic"] = json!(if e.kind() == ErrorKind::AlreadyExists {
                    "revision already exists".to_owned()
                } else {
                    e.to_string()
                });
            }
            Err(e) => return Err(e.into()),
        }
        Ok(result)
    }
}

impl Replay {
    async fn run(self) -> Result<Value> {
        let count = self.revision.len();
        if count > 32
            || self.revision.iter().collect::<BTreeSet<_>>().len() != count
            || (self.timeout_ms.len() != 1 && self.timeout_ms.len() != count)
        {
            return Ok(json!({
                "version":1,"target":"model_history","release_authority":false,"exit_code":2,
                "diagnostic":"supply 1–32 distinct revisions and one common timeout or one timeout per revision"
            }));
        }
        let mut timeline = timeline::Timeline::default();
        for (index, revision) in self.revision.into_iter().enumerate() {
            // Never let the saved settings choose a solver execution budget.
            let budget = self
                .timeout_ms
                .get(index)
                .copied()
                .unwrap_or(self.timeout_ms[0]);
            let mut row = json!({"revision":revision,"expected_timeout_ms":budget});
            let dir = self.dir.clone();
            let saved = spawn_blocking(move || storage::load(&dir, &revision)).await?;
            match saved {
                Ok(saved) => {
                    row["snapshot_sha256"] = json!(saved.sha256);
                    let check = audit(
                        saved.report.as_bytes(),
                        saved.spec.as_bytes(),
                        saved.model.as_bytes(),
                        budget,
                    )
                    .await;
                    timeline.record(row, &saved.report, check)?;
                }
                Err(e) => {
                    let code = match e.kind() {
                        ErrorKind::NotFound | ErrorKind::InvalidData => 2,
                        _ => 3,
                    };
                    timeline.gap(row, code, &e.to_string());
                }
            }
        }
        Ok(timeline.finish())
    }
}
