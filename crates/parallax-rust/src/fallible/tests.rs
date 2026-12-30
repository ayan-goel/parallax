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
