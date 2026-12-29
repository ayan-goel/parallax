use super::*;
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../../examples/fees/spec.json");
const SOURCE: &[u8] = include_bytes!("../../../../examples/fees/correct.json");
const BUG: &[u8] = include_bytes!("../../../../examples/fees/threshold.json");

fn record(spec: &[u8], source: &[u8]) -> Value {
    let id = identity(spec, source).unwrap();
    assert!(!id.release_authority);
    json!({
        "version": 1, "reviewer": " Review-B ", "author": "Author-A",
        "rationale": "Reviewed both threshold boundaries and widened arithmetic.",
        "spec_sha256": id.spec_sha256, "source_sha256": id.source_sha256
    })
}

fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

#[test]
fn receipt_identifies_reviewed_files_and_manifest_order_without_proof_authority() {
    let original = include_bytes!("../../../../examples/agents/approval.json");
    let receipt = check(SPEC, SOURCE, original).unwrap();
    assert_eq!(receipt.reviewer, "agent/ledger");
    assert_eq!(receipt.author, "legacy-examples/bb073db");
    assert_eq!(receipt.record_sha256, digest(original));
    assert_eq!(receipt.spec_sha256, digest(SPEC));
    assert_eq!(receipt.source_sha256, digest(SOURCE));
    assert!(!receipt.release_authority);
    assert_eq!(receipt.requirements.len(), 5);
    for (i, claim) in receipt.requirements.iter().enumerate() {
        assert_eq!(claim.id, format!("FEE-{:02}", i + 1));
        assert_eq!(claim.revision, 1);
        assert!(claim.required);
    }

    // A separately supplied record can identify even a faulty implementation.
    // The caller must authenticate it and still run verification.
    let other = bytes(&record(SPEC, BUG));
    assert!(!check(SPEC, BUG, &other).unwrap().release_authority);
}

#[test]
fn any_content_edit_invalidates_the_record_even_with_copied_flags() {
    // Start from compact bytes so every change below is a content edit.
    let spec: Value = serde_json::from_slice(SPEC).unwrap();
    let original = bytes(&spec);
    let record = bytes(&record(&original, SOURCE));
    for (path, edited) in [
        ("/scope", json!("Different currency and assumptions.")),
        ("/definitions/0/value", json!({"bool":false})),
        ("/requirements/0/when", json!({"bool":true})),
        ("/requirements/0/assert", json!({"bool":true})),
        ("/requirements/0/id", json!("REPLACEMENT")),
        ("/requirements/0/revision", json!(2)),
        ("/requirements/0/description", json!("Updated description.")),
        ("/requirements/0/required", json!(false)),
    ] {
        let mut revised = spec.clone();
        let slot = revised.pointer_mut(path).unwrap();
        assert_ne!(*slot, edited);
        *slot = edited;
        let error = check(&bytes(&revised), SOURCE, &record).unwrap_err();
        assert!(error.contains("specification digest"), "{path}: {error}");
    }

    let mut domain = spec.clone();
    domain["inputs"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"extra","type":"bool"}));
    let mut observations = spec;
    observations["outputs"].as_array_mut().unwrap().reverse();
    for edited in [domain, observations] {
        assert!(check(&bytes(&edited), SOURCE, &record)
            .unwrap_err()
            .contains("specification digest"));
    }
    assert!(check(SPEC, SOURCE, &record).is_err());
    for changed in [BUG, &[SOURCE, b"\n"].concat()] {
        assert!(check(&original, changed, &record)
            .unwrap_err()
            .contains("model digest"));
    }
}

#[test]
fn typed_identity_is_available_for_drafts_but_review_never_promotes_them() {
    let mut spec: Value = serde_json::from_slice(SPEC).unwrap();
    spec["requirements"][0]["approved"] = false.into();
    for required in [true, false] {
        spec["requirements"][0]["required"] = required.into();
        let draft = bytes(&spec);
        let record = bytes(&record(&draft, SOURCE));
        assert!(check(&draft, SOURCE, &record)
            .unwrap_err()
            .contains("FEE-01"));
    }
    spec["requirements"] = json!([]);
    assert!(identity(&bytes(&spec), SOURCE).is_err());
    assert!(identity(SPEC, br#"{"version":1,"bindings":[]}"#).is_err());
}

#[test]
fn reject_self_review_ambiguous_roles_and_unrecognized_record_formats() {
    let valid = record(SPEC, SOURCE);
    for (key, value) in [
        ("version", json!(2)),
        ("reviewer", json!("author-A")),
        ("reviewer", json!("  AUTHOR-A\t")),
        ("author", json!("  ")),
        ("reviewer", json!("")),
        ("author", json!("author\u{200b}-a")),
        ("rationale", json!(" \n ")),
        ("extra", json!(true)),
    ] {
        let mut bad = valid.clone();
        bad[key] = value;
        assert!(check(SPEC, SOURCE, &bytes(&bad)).is_err(), "{key}");
    }
    let missing = {
        let mut bad = valid.clone();
        bad.as_object_mut().unwrap().remove("author");
        bad
    };
    assert!(check(SPEC, SOURCE, &bytes(&missing)).is_err());
    let duplicate = valid
        .to_string()
        .replacen('{', r#"{"reviewer":"other","#, 1);
    assert!(check(SPEC, SOURCE, duplicate.as_bytes()).is_err());
    let positional = json!([
        1,
        "reviewer",
        "author",
        "reasons",
        digest(SPEC),
        digest(SOURCE)
    ]);
    assert!(check(SPEC, SOURCE, &bytes(&positional)).is_err());
}
