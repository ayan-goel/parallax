//! Recreate both obligations and the single-function harness from original inputs.
use parallax_engine::verify::evidence::{self, parse_document};
use serde::Serialize;
use serde_json::json;

use super::{classify, Check};
use crate::{compiler, digest};

#[derive(Serialize)]
pub struct Audit {
    pub version: u32,
    pub target: &'static str,
    pub report_sha256: String,
    pub release_authority: bool,
    pub exit_code: u8,
    pub saved_exit_code: Option<u8>,
    pub model_audit: Option<evidence::Audit>,
    pub compiled_replays: usize,
    pub compiler_agreement: &'static str,
    pub diagnostic: Option<String>,
}

/// Recheck a completed helper diagnostic. The selected site, source and
/// budget must come from the caller, not from the report under examination.
pub async fn audit(
    report: &[u8],
    graph: &[u8],
    site: &str,
    source: &[u8],
    timeout_ms: u64,
) -> Audit {
    let mut result = Audit {
        version: 1,
        target: "rust_helper_replay",
        report_sha256: digest(report),
        release_authority: false,
        exit_code: 2,
        saved_exit_code: None,
        model_audit: None,
        compiled_replays: 0,
        compiler_agreement: "not_checked",
        diagnostic: None,
    };
    match result.run(report, graph, site, source, timeout_ms).await {
        Ok(()) => result.exit_code = 0,
        Err(reason) => result.diagnostic = Some(reason),
    }
    result
}

impl Audit {
    async fn run(
        &mut self,
        bytes: &[u8],
        graph: &[u8],
        site: &str,
        source: &[u8],
        timeout_ms: u64,
    ) -> Result<(), String> {
        let mut saved = parse_document(bytes)?;
        self.saved_exit_code = saved["exit_code"].as_u64().and_then(|n| n.try_into().ok());
        let mut expected = Check::new(graph, site, source);
        let problem = expected.prepare(graph, source)?;
        let header = json!(expected);
        for key in [
            "version",
            "target",
            "site",
            "graph_sha256",
            "source_sha256",
            "frontend_version",
            "contract",
            "contract_sha256",
            "implementation_sha256",
            "release_authority",
        ] {
            if saved[key] != header[key] {
                return Err(format!("helper identity mismatch: {key}"));
            }
        }
        let build = saved.get_mut("compiler").ok_or("missing compiler")?.take();
        if build["flags"] != json!(compiler::FLAGS) {
            return Err("missing or incompatible compiler settings".into());
        }
        let report = saved
            .get_mut("report")
            .ok_or("missing verification")?
            .take();
        if report["version"] != 1 {
            return Err("expected fresh model v1 evidence".into());
        }
        let spec = serde_json::to_vec(&problem.spec).map_err(|e| e.to_string())?;
        let model = serde_json::to_vec(&problem.model).map_err(|e| e.to_string())?;
        let nested = serde_json::to_vec(&report).map_err(|e| e.to_string())?;
        let audit = evidence::audit(&nested, &spec, &model, timeout_ms).await;
        let code = audit.exit_code;
        self.model_audit = Some(audit);
        if code != 0 {
            self.exit_code = code;
            return Err("helper model did not replay".into());
        }

        // The nested audit established both ordered claims and assignments.
        // Rebuild every observation with the interpreter before compilation.
        let mut args = Vec::new();
        let mut refuted = false;
        for (i, req) in problem.spec.requirements.iter().enumerate() {
            let row = &report["results"][i];
            let failed = row["outcome"] == "refuted";
            refuted |= failed;
            for (j, purpose) in ["feasibility", "violation"].into_iter().enumerate() {
                if j == 1 && !failed {
                    continue;
                }
                let values: Vec<String> =
                    serde_json::from_value(row["queries"][j]["assignment"].clone())
                        .map_err(|_| "invalid helper assignment")?;
                let (inputs, mut point) = problem.sample(&req.id, purpose, &values)?;
                args.push(inputs);
                point.compiled.clone_from(&point.interpreted);
                expected.observations.push(point);
            }
        }
        (expected.exit_code, expected.diagnostic) =
            classify(problem.spec.requirements[0].approved, refuted);
        if saved != json!(expected) {
            return Err("helper observations, fields or outcome differ".into());
        }
        // Only the allowlisted source and normalized inputs reach rustc. Saved
        // options, harness hashes and outputs never select executable content.
        let (fresh, values) = compiler::observe_helper(&problem.unit, &args)
            .await
            .inspect_err(|_| self.exit_code = 3)?;
        self.compiled_replays = values.len();
        if build != json!(fresh) {
            return Err("compiler identity or harness differs".into());
        }
        if !values
            .iter()
            .zip(&expected.observations)
            .all(|(value, point)| value.to_string() == point.interpreted)
        {
            self.exit_code = 3;
            self.compiler_agreement = "failed";
            return Err("compiled helper contradicts the translation".into());
        }
        self.compiler_agreement = "passed";
        Ok(())
    }
}
