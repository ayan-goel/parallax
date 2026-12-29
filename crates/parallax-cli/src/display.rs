use std::path::Path;

use parallax_engine::{policy::Outcome, verify::Report};

use crate::Files;

// Paths may contain spaces or shell metacharacters. Print replay as data
// inside single quotes so copying the command cannot expand them.
pub(super) fn quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

pub(super) fn summary(report: &Report, files: &Files) -> anyhow::Result<()> {
    let required = report.results.iter().filter(|f| f.requirement.required);
    let total = required.clone().count();
    let proven = required
        .filter(|f| f.requirement.approved && f.outcome == Outcome::Proven)
        .count();
    println!(
        "{:?} (exit {}) · model only · {proven}/{total} required claims approved and proven",
        report.decision, report.exit_code
    );
    if let Some(stats) = &report.cache {
        println!(
            "{} fresh · {} reused · {} solver calls · {} ms total",
            stats.fresh, stats.reused, stats.solver_calls, stats.elapsed_ms
        );
    }
    if let Some(error) = &report.diagnostic {
        println!("{error}");
    }
    // Put unresolved results first while preserving manifest order within each group.
    let mut results: Vec<_> = report.results.iter().collect();
    results.sort_by_key(|f| f.outcome == Outcome::Proven && f.requirement.approved);
    for finding in results {
        let req = &finding.requirement;
        let kind = if req.required { "required" } else { "advisory" };
        let state = if req.approved { "approved" } else { "draft" };
        println!(
            "{} r{} · {:?} · {kind}, {state} · {}",
            req.id, req.revision, finding.outcome, req.description
        );
        if let Some(record) = &finding.cache {
            let kind = if record.reused { "Reused" } else { "Fresh" };
            println!("  {kind} · {}", record.reason);
        }
        if let Some(reason) = &finding.reason {
            println!("  {reason}");
        }
        if let Some(point) = &finding.witness {
            let inputs = serde_json::to_string(&point.inputs)?;
            println!("  Inputs  {inputs}");
            println!("  Outputs {}", serde_json::to_string(&point.outputs)?);
            println!(
                "  Replay  parallax evaluate --spec {} --model {} --inputs '{inputs}'",
                quote(&files.spec),
                quote(&files.model)
            );
        }
    }
    println!("Scope  {}", report.scope);
    if let Some(version) = &report.solver_version {
        println!("{version} · {} ms per query", report.timeout_ms);
    }
    println!("Spec SHA-256   {}", report.spec_sha256);
    println!("Model SHA-256  {}", report.model_sha256);
    Ok(())
}
