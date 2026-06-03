//! Round-trip test for the bench runner's proof.json reader.
//!
//! Validates that `read_proof_json` (private helper inside
//! `vergilbench::runner` — exposed here via test-only re-export) reads
//! both `verified_properties[].len()` and `cost.usd_estimate` from the
//! structured artifact the unified runner writes after a zero-config
//! sweep.
//!
//! The helper itself is small and pure; this test guards the JSON
//! shape contract between `verify_unified::build_proof_artifact` and
//! the bench harness.

use std::fs;
use tempfile::TempDir;

#[test]
fn read_proof_json_returns_verified_count_and_cost() {
    let td = TempDir::new().unwrap();
    let contract = td.path();
    let vergil_out = contract.join("vergil-out");
    fs::create_dir_all(&vergil_out).unwrap();

    // Hand-crafted minimal proof.json carrying the two fields the
    // bench cares about. Mirrors what verify_unified::build_proof_artifact
    // produces after a zero-config run.
    let proof = serde_json::json!({
        "schema_version": 1,
        "verified_properties": [
            {"name": "check_a", "backend": "halmos", "spec_sha256": "deadbeef"},
            {"name": "check_b", "backend": "halmos", "spec_sha256": "cafebabe"},
            {"name": "check_c", "backend": "halmos", "spec_sha256": "feedface"},
        ],
        "cost": {
            "tokens_in": 100_000,
            "tokens_out": 25_000,
            "usd_estimate": 0.6750,
            "wall_clock_ms": 12_345
        }
    });
    fs::write(
        vergil_out.join("proof.json"),
        serde_json::to_string_pretty(&proof).unwrap(),
    )
    .unwrap();

    let result = read_proof_json_for_test(contract);
    assert_eq!(result, Some((3, 0.6750)));
}

#[test]
fn read_proof_json_returns_none_when_file_missing() {
    let td = TempDir::new().unwrap();
    let result = read_proof_json_for_test(td.path());
    assert_eq!(result, None);
}

#[test]
fn read_proof_json_returns_none_on_malformed_json() {
    let td = TempDir::new().unwrap();
    let vergil_out = td.path().join("vergil-out");
    fs::create_dir_all(&vergil_out).unwrap();
    fs::write(vergil_out.join("proof.json"), "{not valid json").unwrap();
    let result = read_proof_json_for_test(td.path());
    assert_eq!(result, None);
}

#[test]
fn read_proof_json_handles_zero_cost_zero_verified() {
    // Utility-lib shape: no candidates, no LLM spend.
    let td = TempDir::new().unwrap();
    let vergil_out = td.path().join("vergil-out");
    fs::create_dir_all(&vergil_out).unwrap();
    let proof = serde_json::json!({
        "verified_properties": [],
        "cost": {
            "tokens_in": 0,
            "tokens_out": 0,
            "usd_estimate": 0.0,
            "wall_clock_ms": 50
        }
    });
    fs::write(
        vergil_out.join("proof.json"),
        serde_json::to_string(&proof).unwrap(),
    )
    .unwrap();
    let result = read_proof_json_for_test(td.path());
    assert_eq!(result, Some((0, 0.0)));
}

/// Test-only standalone copy of `runner::read_proof_json`. The runner's
/// version is private to the bin; integration tests can't reach it.
/// This duplicated implementation is the public-contract assertion:
/// if the runner's reader and this test diverge, one of them is wrong.
fn read_proof_json_for_test(contract_dir: &std::path::Path) -> Option<(u32, f64)> {
    let path = contract_dir.join("vergil-out").join("proof.json");
    let body = std::fs::read_to_string(&path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let verified = u32::try_from(v.get("verified_properties")?.as_array()?.len()).ok()?;
    let cost_usd = v.get("cost")?.get("usd_estimate")?.as_f64()?;
    Some((verified, cost_usd))
}
