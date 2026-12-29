use crate::{display, review, Files, Format};
use anyhow::Result;
use clap::Args;
use parallax_engine::verify::{verify, verify_cached, CacheOptions};
use serde_json::json;
use std::path::PathBuf;

#[derive(Args)]
pub(super) struct Verify {
    #[command(flatten)]
    files: Files,
    /// Wall clock limit per solver query. Zero exhausts the budget.
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
    /// JSON includes the exact formulas and all solver assignments.
    #[arg(long, value_enum, default_value = "text")]
    format: Format,

    /// Require approval to carry over from a trusted copy before model verification.
    #[arg(long)]
    baseline_spec: Option<PathBuf>,
    /// Require a separately trusted review of this exact manifest and model.
    #[arg(long)]
    approval_record: Option<PathBuf>,
    /// Reuse verified obligations only from this trusted, private local directory.
    #[arg(long)]
    cache_dir: Option<PathBuf>,
    /// Recompute every obligation, checking for conflicts with prior evidence.
    #[arg(long, requires = "cache_dir")]
    fresh: bool,
}

impl Verify {
    pub async fn run(self) -> Result<u8> {
        let (spec, model) = self.files.read().await?;
        // INVARIANT: review and verification use the same bytes. Never reopen
        // a proposal after deciding whether the baseline approval still applies.
        let receipt = if let Some(path) = &self.approval_record {
            let record = crate::read(path, crate::MAX_BYTES).await?;
            match parallax_engine::approval::check(&spec, &model, &record) {
                Ok(receipt) => {
                    if matches!(self.format, Format::Text) {
                        println!(
                            "Review by {} for {} ({})",
                            receipt.reviewer, receipt.author, receipt.record_sha256
                        );
                    }
                    Some(receipt)
                }
                Err(reason) => {
                    match self.format {
                        Format::Text => eprintln!("parallax: {reason}"),
                        Format::Json => println!(
                            "{}",
                            serde_json::to_string_pretty(&json!({
                                "target":"approved_model","version":1,"exit_code":2,
                                "diagnostic":reason,"approval":null,"review":null,"verification":null
                            }))?
                        ),
                    }
                    return Ok(2);
                }
            }
        } else {
            None
        };
        let baseline = if let Some(path) = &self.baseline_spec {
            let Some(result) = review::check(path, &spec, self.timeout_ms).await? else {
                return Ok(2);
            };
            if matches!(self.format, Format::Text) {
                review::summary(&result)?;
            }
            if result.exit_code != 0 {
                if let (Some(receipt), Format::Json) = (&receipt, self.format) {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "target":"approved_model","version":1,"exit_code":result.exit_code,
                            "approval":receipt,"review":result,"verification":null
                        }))?
                    );
                } else if matches!(self.format, Format::Json) {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "target":"reviewed_model","version":1,"exit_code":result.exit_code,
                            "review":result,"verification":null
                        }))?
                    );
                }
                return Ok(result.exit_code);
            }
            Some(result)
        } else {
            None
        };
        let checked = match self.cache_dir.as_deref() {
            Some(dir) => {
                verify_cached(
                    &spec,
                    &model,
                    self.timeout_ms,
                    CacheOptions {
                        dir,
                        fresh: self.fresh,
                    },
                )
                .await
            }
            None => verify(&spec, &model, self.timeout_ms).await,
        };
        let report = match checked {
            Ok(report) => report,
            Err(e) => {
                eprintln!("parallax: {e}");
                return Ok(2);
            }
        };
        match self.format {
            Format::Text => display::summary(&report, &self.files)?,
            Format::Json => {
                if let Some(receipt) = receipt {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "target":"approved_model","version":1,"exit_code":report.exit_code,
                            "approval":receipt,"review":baseline,"verification":report
                        }))?
                    );
                } else if let Some(result) = baseline {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "target":"reviewed_model","version":1,"exit_code":report.exit_code,
                            "review":result,"verification":report
                        }))?
                    );
                } else {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                }
            }
        }
        Ok(report.exit_code)
    }
}
