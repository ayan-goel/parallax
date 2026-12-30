use super::*;

const DEBIT: &[u8] = include_bytes!("../../../../examples/fallible/debit.json");
const LEDGER: &[u8] = include_bytes!("../../../../examples/fallible/adjust.json");
const APPLY: &str = include_str!("../../../../examples/fallible/adjust.rs");

fn wrapper(inner: &str, body: &str) -> String {
    format!("pub struct Token({inner}); impl Token {{ pub fn update(self, amount: Self) -> Result<Self, ()> {{ {body} }} }}")
}

#[test]
fn reject_unknown_items_and_even_unreachable_unchecked_operations() {
    for body in [
        "Ok(Self(self.0 + amount.0))",
        "Ok(Self(self.0 as i64))",
        "if self.0 < 0 { panic!() } else { Ok(self) }",
        "self.0.checked_mul(amount.0).map(Self).ok_or(())",
        "self.0.checked_add(amount.0).map(Self).ok_or(1)",
        "self.0.checked_sub(amount.0).map(Self).unwrap()",
        "Ok(Self(self.0.checked_sub(amount.0).ok_or(())))",
        "Ok(Self(self.0.checked_sub(amount.0,0).ok_or(())?))",
        "Ok(Self(18446744073709551616))",
        "Ok(Self(-1))",
        "Ok(Self(0xff))",
        "Err((0))",
        "Ok(Self(amount.1))",
        "Ok(Self(0)); Ok(amount)",
        "Ok(Self(self.0)) } fn hidden() { unreachable!()",
    ] {
        let unit = wrapper("u64", body);
        assert!(
            Pair::new(DEBIT, unit.as_bytes(), unit.as_bytes()).is_err(),
            "{body}"
        );
    }
    let deep = format!("{}Ok(self)", "if self.0 == 0 { Err(()) } else ".repeat(9));
    let unit = wrapper("u64", &deep);
    assert!(Pair::new(DEBIT, unit.as_bytes(), unit.as_bytes()).is_err());
}

#[test]
fn resolve_exact_trait_signature_wrapper_and_argument_order() {
    for changed in [
        APPLY.replace("impl Adjust", "impl Other"),
        APPLY.replace("change: Ledger", "change: Other"),
        APPLY.replace("pub struct Ledger(i64)", "pub struct Ledger(i64,i64)"),
        APPLY.replacen("&self", "self", 1),
        APPLY.replace("map(Ledger)", "map(Other)"),
        APPLY.replace("Result<Ledger, ()>", "Result<Ledger, i64>"),
        APPLY.replace("Adjust", "Result"),
        format!("{APPLY} use other::Adjust;"),
        format!("{APPLY}{APPLY}"),
        APPLY.replace("change", "delta"),
        APPLY.replace("i64", "u64"),
        APPLY.replace("Ledger", "Units"),
        APPLY.replace("apply", "update"),
    ] {
        assert!(
            Pair::new(LEDGER, APPLY.as_bytes(), changed.as_bytes()).is_err(),
            "{changed}"
        );
    }
}

fn result(value: Option<u64>) -> Value {
    Value {
        ok: value.is_some(),
        error: None,
        bits: value.unwrap_or(0),
    }
}

#[tokio::test]
async fn compare_both_checked_operations_with_rust_for_signed_and_unsigned_bits() {
    let edges = [
        0,
        1,
        2,
        i64::MAX as u64 - 1,
        i64::MAX as u64,
        1 << 63,
        (1 << 63) + 1,
        u64::MAX - 1,
        u64::MAX,
    ];
    let points: Vec<_> = edges
        .iter()
        .flat_map(|a| {
            edges
                .iter()
                .map(move |b| vec![a.to_string(), b.to_string()])
        })
        .collect();
    for signed in [false, true] {
        let inner = if signed { "i64" } else { "u64" };
        let add = wrapper(inner, "self.0.checked_add(amount.0).map(Self).ok_or(())");
        let sub = wrapper(inner, "Ok(Self(self.0.checked_sub(amount.0).ok_or(())?))");
        let pair = Pair::new(DEBIT, add.as_bytes(), sub.as_bytes()).unwrap();
        let mut samples = pair.expected(&points).unwrap();
        for sample in &samples {
            let (a, b) = (sample.inputs[0], sample.inputs[1]);
            let (sum, difference) = if signed {
                let (a, b) = (a as i64, b as i64);
                (
                    a.checked_add(b).map(|x| x as u64),
                    a.checked_sub(b).map(|x| x as u64),
                )
            } else {
                (a.checked_add(b), a.checked_sub(b))
            };
            assert_eq!(
                sample.expected,
                [result(sum), result(difference)],
                "{a} {b}"
            );
        }
        pair.compile(&mut samples).await.unwrap();
    }
}

#[tokio::test]
async fn arbitrary_names_and_signed_guards_select_the_same_arm_as_compiled_rust() {
    let body="if self.0 < -1 { Err(()) } else if amount.0 >= self.0 { Ok(self) } else { Ok(Token(-9223372036854775808)) }";
    let unit = wrapper("i64", body);
    let pair = Pair::new(DEBIT, unit.as_bytes(), unit.as_bytes()).unwrap();
    let mut samples = pair
        .expected(&[
            vec!["0".into(), u64::MAX.to_string()],
            vec![(1_u64 << 63).to_string(), "0".into()],
            vec![u64::MAX.to_string(), "0".into()],
        ])
        .unwrap();
    assert_eq!(samples[0].expected[0], result(Some(1 << 63)));
    assert_eq!(samples[1].expected[0], result(None));
    assert_eq!(samples[2].expected[0], result(Some(u64::MAX)));
    pair.compile(&mut samples).await.unwrap();
}

const HELPERS: &str = include_str!("../../../../examples/fallible/helpers.rs");

#[test]
fn all_helper_bodies_must_be_reachable_closed_and_acyclic() {
    for source in [
        HELPERS.replace("self.validate(amount)", "self.unknown(amount)"),
        HELPERS.replace("self.validate(amount)", "self.validate(self)"),
        HELPERS.replace("self.validate(amount)", "self.validate()"),
        HELPERS.replace("self.validate(amount)", "self.validate(amount, amount)"),
        HELPERS.replace("self.validate(amount)", "Ok(amount)"),
        HELPERS.replace("fn remaining", "fn validate"),
        HELPERS.replace("self.remaining(requested)", "self.validate(requested)"),
        HELPERS.replace(
            "self.0.checked_sub(part.0).map(Self).ok_or(())",
            "self.validate(part)",
        ),
        HELPERS.replace(
            "self.0.checked_sub(part.0).map(Self).ok_or(())",
            "Ok(Self(self.0 - part.0))",
        ),
        HELPERS
            .replace("self.0 < requested.0", "self.0 < 0")
            .replace("Err(())", "self.unseen(requested)"),
        HELPERS.replace("fn validate", "pub fn validate"),
    ] {
        assert!(
            Pair::new(DEBIT, source.as_bytes(), source.as_bytes()).is_err(),
            "{source}"
        );
    }
}

#[tokio::test]
async fn explicitly_reordered_receivers_and_repeated_call_sites_use_distinct_bindings() {
    let swapped = HELPERS.replace(
        "self.validate(amount)",
        "if self.0 == 0 { amount.validate(self) } else { self.validate(amount) }",
    );
    let pair = Pair::new(DEBIT, HELPERS.as_bytes(), swapped.as_bytes()).unwrap();
    let mut points = pair
        .expected(&[vec!["0".into(), "4".into()], vec!["4".into(), "1".into()]])
        .unwrap();
    assert_eq!(points[0].expected, [result(None), result(Some(4))]);
    assert_eq!(points[1].expected, [result(Some(3)), result(Some(3))]);
    assert_eq!(pair.units[1].calls.len(), 4);
    pair.compile(&mut points).await.unwrap();
}

const ERRORS: &[u8] = include_bytes!("../../../../examples/fallible/errors.json");
const TRANSFER: &str = include_str!("../../../../examples/fallible/transfer.rs");

#[test]
fn custom_errors_require_explicit_stable_types_and_codes() {
    for changed in [
        TRANSFER.replace("Zero = 1", "Zero"),
        TRANSFER.replace("Zero = 1", "Zero = 0"),
        TRANSFER.replace("Zero = 1", "Zero = 2"),
        TRANSFER.replace("Zero = 1", "Zero = 256"),
        TRANSFER.replace("Zero = 1", "Zero(u64) = 1"),
        TRANSFER.replace("Zero = 1", "Zero = 1 + 2"),
        TRANSFER.replace("Zero = 1", "Missing = 1"),
        TRANSFER.replace("Zero = 1", "Insufficient = 1"),
        TRANSFER.replace("Err(DebitError::Zero)", "Err(())"),
        TRANSFER.replace(
            "ok_or(DebitError::Insufficient)",
            "ok_or(Other::Insufficient)",
        ),
    ] {
        assert!(
            Pair::new(ERRORS, changed.as_bytes(), changed.as_bytes()).is_err(),
            "{changed}"
        );
    }
    let renumbered = TRANSFER.replace("Zero = 1", "Zero = 3");
    assert!(Pair::new(ERRORS, TRANSFER.as_bytes(), renumbered.as_bytes()).is_err());
    assert!(Pair::new(DEBIT, TRANSFER.as_bytes(), TRANSFER.as_bytes()).is_err());
    assert!(Pair::new(ERRORS, HELPERS.as_bytes(), HELPERS.as_bytes()).is_err());
}

#[tokio::test]
async fn native_error_codes_agree_on_zero_excess_and_depletion() {
    let proposed = include_bytes!("../../../../examples/fallible/transfer-helper.rs");
    let pair = Pair::new(ERRORS, TRANSFER.as_bytes(), proposed).unwrap();
    let mut samples = pair
        .expected(&[
            vec!["0".into(), "0".into()],
            vec!["1".into(), "2".into()],
            vec!["2".into(), "2".into()],
        ])
        .unwrap();
    pair.compile(&mut samples).await.unwrap();
    for (sample, code) in samples.iter().zip([1, 2, 0]) {
        assert_eq!(
            sample.observed,
            Some(
                [Value {
                    ok: code == 0,
                    bits: 0,
                    error: Some(code)
                }; 2]
            )
        );
    }
}

#[test]
fn trait_source_is_declaration_only_and_implementation_cannot_select_a_different_interface() {
    let api = include_str!("../../../../examples/fallible/contract/lib.rs");
    let source = include_str!("../../../../examples/fallible/contract/original.rs");
    let attempt =
        |t: &str, s: &str| Pair::load(ERRORS, source.as_bytes(), s.as_bytes(), Some(t.as_bytes()));
    assert!(attempt(api, source).is_ok());
    for wrong in [
        api.replace("type Error;", "type Error = ();"),
        api.replace("Self::Error>;", "Self::Error> { Err(()) }"),
        api.replace("fn send", "fn changed"),
        api.replace("amount: Self", "amount: i64"),
        api.replace("(self,", "(&self,"),
        api.replace("Self::Error", "Other"),
        format!("{api} pub fn extra() {{}}"),
        format!("{api}{api}"),
        format!("{api}{}", " ".repeat(16384)),
    ] {
        assert!(attempt(&wrong, source).is_err(), "{wrong}");
    }
    for wrong in [
        source.replace("contract::", "another::"),
        source.replace("contract::Transfer", "contract::Other"),
        source.replace("type Error = DebitError", "type Error = ()"),
        source.replace("Self::Error", "DebitError"),
        source.replace("fn send", "fn discard"),
        format!("{source} impl Balance {{ pub fn extra() {{}} }}"),
    ] {
        assert!(attempt(api, &wrong).is_err(), "{wrong}");
    }
}

#[tokio::test]
async fn borrowed_signed_trait_uses_unit_errors_and_no_project_names() {
    let api=b"pub trait Combine: Sized { type Error; fn apply(&self, change: Self) -> Result<Self, Self::Error>; }";
    let source=b"pub struct Total(i64); impl contract::Combine for Total { type Error = (); fn apply(&self, change: Self) -> Result<Self, Self::Error> { self.0.checked_add(change.0).map(Self).ok_or(()) } }";
    let pair = Pair::load(LEDGER, source, source, Some(api)).unwrap();
    let mut samples = pair
        .expected(&[
            vec![i64::MAX.to_string(), "1".into()],
            vec!["1".into(), u64::MAX.to_string()],
        ])
        .unwrap();
    pair.compile(&mut samples).await.unwrap();
    assert_eq!(samples[0].observed, Some([result(None); 2]));
    assert_eq!(samples[1].observed, Some([result(Some(0)); 2]));
}
