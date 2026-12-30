use parallax_engine::{
    policy::Outcome,
    system::{induct, Induction},
};
use serde_json::{json, Value};

const SPEC: &[u8] = include_bytes!("../../../examples/refunds/spec.json");
const MODEL: &[u8] = include_bytes!("../../../examples/refunds/correct.json");
const DOUBLE: &[u8] = include_bytes!("../../../examples/refunds/double.json");
const SYSTEM: &[u8] = include_bytes!("../../../examples/refunds/system.json");

fn edit(raw: &[u8], path: &str, value: Value) -> Vec<u8> {
    let mut doc: Value = serde_json::from_slice(raw).unwrap();
    *doc.pointer_mut(path).unwrap() = value;
    serde_json::to_vec(&doc).unwrap()
}

fn outcome(data: &Induction, id: &str) -> Outcome {
    data.report
        .results
        .iter()
        .find(|r| r.requirement.id == id)
        .unwrap()
        .outcome
}

#[tokio::test]
async fn conserved_money_alone_cannot_authorize_a_second_credit() {
    for (model, exit) in [(MODEL, 0), (DOUBLE, 1)] {
        let data = induct(SPEC, model, SYSTEM, 5000).await.unwrap();
        assert_eq!(data.exit_code, exit);
        assert_eq!(data.report.results.len(), 9);
        for id in ["IND-BASE", "IND-STEP"] {
            assert_eq!(outcome(&data, id), Outcome::Proven);
        }
        assert_eq!(
            outcome(&data, "REF-05"),
            if exit == 1 {
                Outcome::Refuted
            } else {
                Outcome::Proven
            }
        );
    }
}

#[tokio::test]
async fn break_reset_and_transition_independently() {
    let wrong = edit(MODEL, "/bindings/0/value", json!({"u64":0}));
    let reset = induct(SPEC, &wrong, SYSTEM, 5000).await.unwrap();
    assert_eq!(outcome(&reset, "IND-BASE"), Outcome::Refuted);
    assert_eq!(outcome(&reset, "IND-STEP"), Outcome::Proven);
    let wrong = edit(MODEL, "/bindings/9/value", json!({"bool":false}));
    let step = induct(SPEC, &wrong, SYSTEM, 5000).await.unwrap();
    assert_eq!(outcome(&step, "IND-STEP"), Outcome::Refuted);
    assert_eq!(outcome(&step, "IND-BASE"), Outcome::Proven);
}

#[tokio::test]
async fn reject_unstable_domains_and_require_review() {
    for system in [
        edit(SYSTEM, "/events", json!(["requested", "balance"])),
        edit(SYSTEM, "/state", json!(["paid"])),
        edit(SYSTEM, "/invariant", json!({"defined":{"ref":"requested"}})),
        edit(SYSTEM, "/invariant", json!({"ref":"invariant"})),
    ] {
        assert!(induct(SPEC, MODEL, &system, 5000).await.is_err());
    }
    let draft = edit(SYSTEM, "/approved", json!(false));
    assert_eq!(
        induct(SPEC, MODEL, &draft, 5000).await.unwrap().exit_code,
        2
    );
    let bad = edit(SPEC, "/requirements/2/id", json!("IND-BASE"));
    assert!(induct(&bad, MODEL, SYSTEM, 5000).await.is_err());
    let empty = edit(SPEC, "/requirements", json!([]));
    assert!(induct(&empty, MODEL, SYSTEM, 5000).await.is_err());
}

#[tokio::test]
async fn oversize_inputs_never_get_a_state_store_entry() {
    use parallax_engine::{system::induct_cached, verify::CacheOptions};
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("cache");
    let large = vec![b' '; 1024 * 1024 + 1];
    for i in 0..3 {
        let mut inputs = [&b"{}"[..]; 3];
        inputs[i] = &large;
        let outcome = induct_cached(
            inputs[0],
            inputs[1],
            inputs[2],
            5000,
            CacheOptions {
                dir: &dir,
                fresh: false,
            },
        )
        .await;
        assert!(outcome.unwrap_err().contains("1 MiB"));
        assert!(!dir.exists());
    }
}
