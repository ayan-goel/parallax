//! Append-only snapshots of conclusive model, state and source evidence and ordered replay.

mod storage;
mod timeline;

use std::{collections::BTreeSet, io::ErrorKind, path::PathBuf};

use anyhow::Result;
use clap::{ArgGroup, Args, Subcommand};
use parallax_engine::verify::evidence::audit;
use serde_json::{json, Value};
use tokio::task::spawn_blocking;

use crate::{read, MAX_BYTES};
use storage::Inputs;

#[derive(Args)]
pub(super) struct History {
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Audit and retain a model, induction proof or Rust comparison and its inputs. Never overwrite.
    Archive(Archive),
    /// Replay the requested revisions in the exact order supplied. No release authority.
    Replay(Replay),
}

#[derive(Args)]
#[command(group(ArgGroup::new("inputs").required(true).args(["model","base"])))]
struct Archive {
    /// Dedicated private directory. Its parent must already exist.
    #[arg(long)]
    dir: PathBuf,
    /// Unique label of 1–64 ASCII letters, digits, hyphens or underscores.
    #[arg(long,value_parser=storage::label)]
    revision: String,
    /// Original manifest.
    #[arg(long)]
    spec: PathBuf,
    /// Model checked by verify or induct.
    #[arg(long)]
    model: Option<PathBuf>,
    /// Original system for a state invariant proof. Requires the transition model.
    #[arg(long, requires = "model", conflicts_with_all = ["base", "candidate"])]
    system: Option<PathBuf>,
    /// Original restricted Rust function checked by compare.
    #[arg(long, requires = "candidate")]
    base: Option<PathBuf>,
    /// Candidate restricted Rust function checked by compare.
    #[arg(long, requires = "base", conflicts_with = "model")]
    candidate: Option<PathBuf>,
    /// Original standalone verify v1/v2, induct v1/v2 or plain compare v1 JSON.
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
    /// Also rebuild and execute restricted Rust harnesses from trusted snapshots.
    #[arg(long)]
    include_source: bool,
    /// Also rebuild state invariants and replay every generated obligation.
    #[arg(long)]
    include_state: bool,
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
    fn receipt(&self, target: &str, code: u8, audit: &impl serde::Serialize) -> Value {
        json!({
            "version":1,"target":target,"release_authority":false,"revision":self.revision,
            "published":false,"exit_code":code,"audit":audit
        })
    }

    async fn run(self) -> Result<Value> {
        let (spec, report) = tokio::try_join!(
            read(&self.spec, MAX_BYTES),
            read(&self.report, 16 * MAX_BYTES)
        )?;
        let (target, inputs, check) = match (&self.model, &self.base, &self.candidate, &self.system)
        {
            (Some(path), None, None, Some(system)) => {
                let (model, system) =
                    tokio::try_join!(read(path, MAX_BYTES), read(system, MAX_BYTES))?;
                let check = parallax_engine::system::evidence::audit(
                    &report,
                    &spec,
                    &model,
                    &system,
                    self.timeout_ms,
                )
                .await;
                if check.exit_code != 0 {
                    return Ok(self.receipt("state_archive", check.exit_code, &check));
                }
                (
                    "state_archive",
                    Inputs::State {
                        model: String::from_utf8(model)?,
                        system: String::from_utf8(system)?,
                    },
                    json!(check),
                )
            }
            (Some(path), None, None, None) => {
                let model = read(path, MAX_BYTES).await?;
                let check = audit(&report, &spec, &model, self.timeout_ms).await;
                if check.exit_code != 0 {
                    return Ok(self.receipt("model_archive", check.exit_code, &check));
                }
                (
                    "model_archive",
                    Inputs::Model {
                        model: String::from_utf8(model)?,
                    },
                    json!(check),
                )
            }
            (None, Some(base), Some(candidate), None) => {
                let (base, candidate) =
                    tokio::try_join!(read(base, MAX_BYTES), read(candidate, MAX_BYTES))?;
                let check =
                    parallax_rust::audit_source(&report, &spec, &base, &candidate, self.timeout_ms)
                        .await;
                if check.exit_code != 0 {
                    return Ok(self.receipt("source_archive", check.exit_code, &check));
                }
                (
                    "source_archive",
                    Inputs::Source {
                        base: String::from_utf8(base)?,
                        candidate: String::from_utf8(candidate)?,
                    },
                    json!(check),
                )
            }
            _ => unreachable!("clap requires one model or a Rust pair"),
        };
        let mut result = self.receipt(target, 0, &check);
        let published = spawn_blocking(move || {
            storage::publish(&self.dir, self.revision, spec, inputs, report)
        })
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
        let target = if self.include_source || self.include_state {
            "evidence_history"
        } else {
            "model_history"
        };
        if count > 32
            || self.revision.iter().collect::<BTreeSet<_>>().len() != count
            || (self.timeout_ms.len() != 1 && self.timeout_ms.len() != count)
        {
            return Ok(json!({
                "version":1,"target":target,"release_authority":false,"exit_code":2,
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
                    let (code, check) = match &saved.inputs {
                        Inputs::State { model, system } if self.include_state => {
                            let check = parallax_engine::system::evidence::audit(
                                saved.report.as_bytes(),
                                saved.spec.as_bytes(),
                                model.as_bytes(),
                                system.as_bytes(),
                                budget,
                            )
                            .await;
                            (check.exit_code, json!(check))
                        }
                        Inputs::State { .. } => {
                            timeline.gap(row, 2, "state snapshot requires --include-state");
                            continue;
                        }
                        Inputs::Model { model } => {
                            let check = audit(
                                saved.report.as_bytes(),
                                saved.spec.as_bytes(),
                                model.as_bytes(),
                                budget,
                            )
                            .await;
                            (check.exit_code, json!(check))
                        }
                        Inputs::Source { base, candidate } if self.include_source => {
                            let check = parallax_rust::audit_source(
                                saved.report.as_bytes(),
                                saved.spec.as_bytes(),
                                base.as_bytes(),
                                candidate.as_bytes(),
                                budget,
                            )
                            .await;
                            (check.exit_code, json!(check))
                        }
                        Inputs::Source { .. } => {
                            timeline.gap(row, 2, "source snapshot requires --include-source");
                            continue;
                        }
                    };
                    row["audit"] = check;
                    if code != 0 {
                        timeline.gap(row, code, "snapshot did not pass evidence replay");
                    } else {
                        timeline.record(row, &saved.report, &saved.inputs)?;
                    }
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
        Ok(timeline.finish(target))
    }
}
