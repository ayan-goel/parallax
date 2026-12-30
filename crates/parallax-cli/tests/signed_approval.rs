//! Exercise the optional signature gate with synthetic, in-memory signing keys.
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const RECORD: &[u8] = include_bytes!("../../../examples/agents/approval.json");

// These public test seeds are deliberately reproducible. No key files are used.
fn author() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn reviewer() -> SigningKey {
    SigningKey::from_bytes(&[19; 32])
}

fn public_key(key: &SigningKey) -> String {
    use std::fmt::Write;
    let mut hex = String::new();
    for byte in key.verifying_key().as_bytes() {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}

fn policy() -> Value {
    json!({
        "version": 1, "project": "parallax", "revision": 1,
        "author": "legacy-examples/bb073db", "reviewer": "agent/ledger",
        "author_key": public_key(&author()), "reviewer_key": public_key(&reviewer()),
        "not_before": 1_700_000_000u64, "expires_at": 4_102_444_800u64, "revoked": false
    })
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn message(policy: &[u8], record: &[u8]) -> String {
    format!(
        "parallax-approval-v1\n{}\n{}\n",
        digest(policy),
        digest(record)
    )
}

fn sign(key: &SigningKey, policy: &[u8], record: &[u8]) -> [u8; 64] {
    key.sign(message(policy, record).as_bytes()).to_bytes()
}

fn command(action: &str, model: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_parallax"));
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"))
        .args([action, "--spec", "fees/spec.json", "--model", model]);
    cmd
}

fn verify(model: &str) -> Command {
    let mut cmd = command("verify", model);
    cmd.args(["--format", "json"]);
    cmd
}

fn check(policy: &[u8], record: &[u8], signature: &[u8], expected: i32) -> Value {
    check_model("fees/correct.json", policy, record, signature, expected)
}

fn approval_files(cmd: &mut Command, dir: &Path, record: &[u8], policy: &[u8], signature: &[u8]) {
    for (flag, bytes) in [
        ("--approval-record", record),
        ("--approval-policy", policy),
        ("--approval-signature", signature),
    ] {
        let path = dir.join(&flag[2..]);
        fs::write(&path, bytes).unwrap();
        cmd.arg(flag).arg(path);
    }
}

fn check_model(
    model: &str,
    policy: &[u8],
    record: &[u8],
    signature: &[u8],
    expected: i32,
) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let mut cmd = verify(model);
    approval_files(&mut cmd, dir.path(), record, policy, signature);
    let cache = dir.path().join("unused");
    if expected == 2 {
        // Rejection must precede solver discovery and any cache creation.
        cmd.env("PATH", "").arg("--cache-dir").arg(&cache);
    }
    let output = cmd.output().unwrap();
    let result = report(output, expected);
    if expected == 2 {
        assert!(!cache.exists());
        assert_eq!(result.get("verification"), Some(&Value::Null));
    }
    result
}

fn report(output: Output, expected: i32) -> Value {
    assert_eq!(output.status.code(), Some(expected), "{output:?}");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["target"], "signed_model");
    assert_eq!(result["version"], 1);
    assert_eq!(result["exit_code"], expected);
    result
}

#[test]
fn approval_message_emits_only_the_exact_signing_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("policy.json");
    let mut cmd = command("approval-message", "fees/correct.json");
    cmd.env("PATH", "")
        .args([
            "--approval-record",
            "agents/approval.json",
            "--approval-policy",
        ])
        .arg(&path);
    let mut policy = policy();
    let bytes = serde_json::to_vec_pretty(&policy).unwrap();
    fs::write(&path, &bytes).unwrap();
    let result = cmd.output().unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(result.stdout, message(&bytes, RECORD).as_bytes());

    policy["revoked"] = true.into();
    fs::write(&path, serde_json::to_vec(&policy).unwrap()).unwrap();
    let denied = cmd.output().unwrap();
    assert_eq!(denied.status.code(), Some(2));
    assert!(denied.stdout.is_empty());
}

#[test]
fn authenticated_review_identifies_the_exact_record_policy_and_signature() {
    let policy = serde_json::to_vec(&policy()).unwrap();
    let signature = sign(&reviewer(), &policy, RECORD);
    let result = check(&policy, RECORD, &signature, 0);
    assert_eq!(result["approval"]["record_sha256"], digest(RECORD));
    assert_eq!(result["authorization"]["policy_sha256"], digest(&policy));
    assert_eq!(
        result["authorization"]["signature_sha256"],
        digest(&signature)
    );
    assert_eq!(result["authorization"]["release_authority"], false);
    assert_eq!(result["verification"]["decision"], "pass");
    assert_eq!(
        result["verification"]["results"].as_array().unwrap().len(),
        5
    );
}

#[test]
fn a_valid_signature_never_overrides_a_confirmed_violation() {
    let bytes = include_bytes!("../../../examples/fees/threshold.json");
    let policy = serde_json::to_vec(&policy()).unwrap();
    let mut record: Value = serde_json::from_slice(RECORD).unwrap();
    record["rationale"] =
        json!("Synthetic regression test for an intentionally faulty calculation.");
    record["source_sha256"] = digest(bytes).into();
    let record = serde_json::to_vec(&record).unwrap();
    let result = check_model(
        "fees/threshold.json",
        &policy,
        &record,
        &sign(&reviewer(), &policy, &record),
        1,
    );
    assert_eq!(result["authorization"]["release_authority"], false);
    assert_eq!(result["verification"]["decision"], "fail");
    assert_eq!(result["verification"]["results"][0]["id"], "FEE-01");
    assert_eq!(result["verification"]["results"][0]["outcome"], "refuted");
    let replay = audit(
        "fees/threshold.json",
        &result,
        &record,
        &policy,
        &sign(&reviewer(), &policy, &record),
        0,
    );
    assert_eq!(replay["saved_decision"], "fail");
    assert_eq!(replay["verification"]["saved_decision"], "fail");
}

#[test]
fn valid_signature_cannot_restore_expired_revoked_or_aliased_authority() {
    for (field, value) in [
        ("revoked", json!(true)),
        ("expires_at", json!(1_700_000_001u64)),
        ("not_before", json!(4_102_444_799u64)),
        ("reviewer", json!("Agent/Ledger")),
        ("author", json!("agent/ledger")),
        ("author_key", json!(public_key(&reviewer()))),
        ("reviewer", json!("agent/other")),
        ("author", json!("legacy-examples/other")),
    ] {
        let mut changed = policy();
        changed[field] = value;
        let bytes = serde_json::to_vec(&changed).unwrap();
        check(&bytes, RECORD, &sign(&reviewer(), &bytes, RECORD), 2);
    }
}

#[test]
fn signatures_cannot_move_between_policies_projects_or_reviews() {
    let policy_bytes = serde_json::to_vec(&policy()).unwrap();
    let signature = sign(&reviewer(), &policy_bytes, RECORD);
    for (field, value) in [("revision", json!(2)), ("project", json!("other"))] {
        let mut changed = policy();
        changed[field] = value;
        check(
            &serde_json::to_vec(&changed).unwrap(),
            RECORD,
            &signature,
            2,
        );
    }
    let mut formatted = policy_bytes.clone();
    formatted.push(b'\n');
    check(&formatted, RECORD, &signature, 2);

    let mut record: Value = serde_json::from_slice(RECORD).unwrap();
    record["rationale"] = json!("A different assessment of the same model.");
    let changed = serde_json::to_vec(&record).unwrap();
    check(&policy_bytes, &changed, &signature, 2);
    // Even a new signature cannot override the independently checked model digest.
    record["source_sha256"] = json!("0".repeat(64));
    let stale = serde_json::to_vec(&record).unwrap();
    check(
        &policy_bytes,
        &stale,
        &sign(&reviewer(), &policy_bytes, &stale),
        2,
    );
}

#[test]
fn only_the_reviewers_exact_detached_signature_is_accepted() {
    let policy = serde_json::to_vec(&policy()).unwrap();
    let mut signature = sign(&reviewer(), &policy, RECORD);
    check(&policy, RECORD, &sign(&author(), &policy, RECORD), 2);
    check(&policy, RECORD, &signature[..63], 2);
    signature[0] ^= 1;
    check(&policy, RECORD, &signature, 2);
}

#[test]
fn incomplete_signature_options_cannot_fall_back_to_an_unsigned_review() {
    let record = ["--approval-record", "agents/approval.json"];
    let policy = ["--approval-policy", "absent-policy"];
    let signature = ["--approval-signature", "absent-signature"];
    for flags in [[record, policy], [record, signature], [policy, signature]] {
        let result = verify("fees/correct.json")
            .env("PATH", "")
            .args(flags.into_iter().flatten())
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2), "{result:?}");
        assert!(result.stdout.is_empty());
    }
    let missing = verify("fees/correct.json")
        .env("PATH", "")
        .args(record)
        .args(policy)
        .args(signature)
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(3));
}

fn audit(
    model: &str,
    saved: &Value,
    record: &[u8],
    policy: &[u8],
    signature: &[u8],
    expected: i32,
) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("saved.json");
    fs::write(&path, serde_json::to_vec(saved).unwrap()).unwrap();
    let mut cmd = command("replay-evidence", model);
    cmd.args(["--format", "json", "--report"]).arg(path);
    approval_files(&mut cmd, dir.path(), record, policy, signature);
    let output = cmd.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(expected),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["target"], "reviewed_evidence_replay");
    assert_eq!(result["version"], 1);
    assert_eq!(result["exit_code"], expected);
    assert_eq!(result["release_authority"], false);
    if expected == 2 {
        assert_eq!(result.get("verification"), Some(&Value::Null));
    }
    result
}

#[test]
fn replay_checks_original_authorization_and_rejects_signature_downgrades() {
    let bytes = serde_json::to_vec(&policy()).unwrap();
    let sig = sign(&reviewer(), &bytes, RECORD);
    let saved = check(&bytes, RECORD, &sig, 0);
    let replay = |saved: &Value, signature: &[u8], status| {
        audit(
            "fees/correct.json",
            saved,
            RECORD,
            &bytes,
            signature,
            status,
        )
    };
    let result = replay(&saved, &sig, 0);
    assert_eq!(result["saved_decision"], "pass");
    assert_eq!(result["approval_matches"], true);
    assert_eq!(result["authorization_matches"], true);
    assert_eq!(result["verification"]["queries_replayed"], 10);
    for (path, value) in [
        ("/authorization/release_authority", json!(true)),
        ("/authorization/revision", json!(2)),
        ("/authorization/checked_at", json!(4_102_444_799u64)),
        ("/authorization/checked_at", json!(1)),
        ("/authorization/signature_sha256", json!("0".repeat(64))),
        ("/authorization/policy_sha256", json!("0".repeat(64))),
        ("/approval/reviewer", json!("agent/new")),
        ("/authorization", Value::Null),
    ] {
        let mut altered = saved.clone();
        *altered.pointer_mut(path).unwrap() = value;
        replay(&altered, &sig, 2);
    }
    replay(&saved, &sign(&author(), &bytes, RECORD), 2);

    // The same valid report must not be accepted via the unsigned review path.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("saved.json");
    fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
    for extra in [&[][..], &["--approval-record", "agents/approval.json"]] {
        let output = command("replay-evidence", "fees/correct.json")
            .arg("--report")
            .arg(&path)
            .args(extra)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
    }
}

#[test]
fn replay_requires_a_current_and_unchanged_policy_even_with_a_valid_signature() {
    let original = serde_json::to_vec(&policy()).unwrap();
    let saved = check(&original, RECORD, &sign(&reviewer(), &original, RECORD), 0);
    for (field, value) in [
        ("revoked", json!(true)),
        ("expires_at", json!(1_700_000_002u64)),
        ("revision", json!(2)),
    ] {
        let mut current = policy();
        current[field] = value;
        let bytes = serde_json::to_vec(&current).unwrap();
        let sig = sign(&reviewer(), &bytes, RECORD);
        audit("fees/correct.json", &saved, RECORD, &bytes, &sig, 2);
        if field != "revision" {
            // Matching historical metadata cannot restore expired or revoked authority.
            let mut expired = saved.clone();
            let auth = &mut expired["authorization"];
            auth["checked_at"] = json!(1_700_000_001u64);
            auth["expires_at"] = current["expires_at"].clone();
            auth["policy_sha256"] = digest(&bytes).into();
            auth["signature_sha256"] = digest(&sig).into();
            audit("fees/correct.json", &expired, RECORD, &bytes, &sig, 2);
        }
    }
}
