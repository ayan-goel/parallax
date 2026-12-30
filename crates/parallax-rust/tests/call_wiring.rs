//! Compile only the fixed synthetic source and record which arguments the
//! test helpers actually receive. The CLI never runs a submitted caller.
use parallax_rust::calls::inspect_calls;
use serde_json::{json, Value};
use std::{cell::RefCell, collections::BTreeMap};

const GRAPH: &[u8] = include_bytes!("../../../examples/graph/payment.json");
const SOURCE: &[u8] = include_bytes!("../../../examples/graph/caller.rs");

struct Invocation {
    helper: &'static str,
    args: Vec<u64>,
    output: u64,
}

thread_local! {
    static CALLS:RefCell<Vec<Invocation>>=const {RefCell::new(Vec::new())};
}

fn record(helper: &'static str, args: Vec<u64>, output: u64) -> u64 {
    CALLS.with(|calls| {
        calls.borrow_mut().push(Invocation {
            helper,
            args,
            output,
        })
    });
    output
}

fn cap(x: u64) -> u64 {
    record("CAP", vec![x], x.min(10000))
}
fn merchant(x: u64) -> u64 {
    record("MERCHANT", vec![x], x / 2)
}
fn reserve(x: u64) -> u64 {
    record("RESERVE", vec![x], x - x / 2)
}
fn sum(x: u64, y: u64) -> u64 {
    record("SUM", vec![x, y], x + y)
}

mod caller {
    use super::{cap as CAP, merchant as MERCHANT, reserve as RESERVE, sum as SUM};
    include!("../../../examples/graph/caller.rs");
}

#[test]
fn source_order_and_arguments_match_the_compiled_diamond() {
    let report = inspect_calls(GRAPH, SOURCE);
    assert_eq!(report["matches"], true, "{report}");
    let sites = report["calls"].as_array().unwrap();
    let mut seed = 20261230u64;
    let random = (0..2048).map(|_| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        seed
    });
    for gross in [0, 1, 2, 9999, 10000, 10001, u64::MAX]
        .into_iter()
        .chain(random)
    {
        let returned = caller::split_payment(gross);
        let calls = CALLS.with(|calls| std::mem::take(&mut *calls.borrow_mut()));
        assert_eq!(calls.len(), sites.len());
        let mut observed = BTreeMap::from([("gross", gross)]);
        for (call, site) in calls.iter().zip(sites) {
            assert_eq!(site["contract"], call.helper);
            let args: Vec<u64> = site["arguments"]
                .as_array()
                .unwrap()
                .iter()
                .map(|name| observed[name.as_str().unwrap()])
                .collect();
            assert_eq!(call.args, args);
            observed.insert(site["name"].as_str().unwrap(), call.output);
        }
        assert_eq!(returned, observed[report["returned"].as_str().unwrap()]);
        assert_eq!(returned, gross.min(10000));
    }
}

#[test]
fn reject_unknown_computation_after_the_last_call() {
    let mut graph: Value = serde_json::from_slice(GRAPH).unwrap();
    graph["bindings"][0]["value"] = json!({"add":[{"ref":"combined"},{"u64":0}]});
    let report = inspect_calls(graph.to_string().as_bytes(), SOURCE);
    assert_eq!(report["exit_code"], 2);
    assert!(report["edges"].is_null());
    assert!(report["diagnostic"]
        .as_str()
        .unwrap()
        .contains("direct reference"));
}

#[test]
fn cannot_route_caller_inspection_through_the_compiler_grammar() {
    let spec = include_bytes!("../../../examples/fees/spec.json");
    let source = std::str::from_utf8(SOURCE)
        .unwrap()
        .replace(
            "gross: u64",
            "amount: u64, monthly_volume: u64, enterprise: bool",
        )
        .replace("CAP(gross)", "CAP(amount)");
    assert!(parallax_rust::inspect::inspect(spec, source.as_bytes()).is_err());
}

#[test]
fn source_spans_and_site_count_are_bounded() {
    let original = std::str::from_utf8(SOURCE).unwrap();
    let changed = original
        .replace("    let reserve", "    // Receipt €\n\tlet reserve")
        .replace('\n', "\r\n");
    let report = inspect_calls(GRAPH, changed.as_bytes());
    assert_eq!(report["matches"], true);
    assert_eq!(report["calls"][2]["line"], 5);
    assert_eq!(report["calls"][2]["column"], 16);
    let extend = |n| {
        let extra: String = (0..n)
            .map(|n| format!("let x{n} = CAP(gross);\n"))
            .collect();
        original.replace(
            "SUM(merchant, reserve)",
            &format!("{extra} SUM(merchant, reserve)"),
        )
    };
    let at_limit = inspect_calls(GRAPH, extend(12).as_bytes());
    assert_eq!(at_limit["calls"].as_array().unwrap().len(), 16);
    let too_many = extend(13);
    assert_eq!(too_many.matches("CAP(").count(), 14);
    let result = inspect_calls(GRAPH, too_many.as_bytes());
    assert!(result["calls"].is_null());
    assert!(result["diagnostic"]
        .as_str()
        .unwrap()
        .contains("16 call sites"));
}
