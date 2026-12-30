//! Independent, offline fixture for the reviewed common_utils snapshot.
//! This file is built separately with the original project's own libraries.
//! Parallax never runs a build script or executes a supplied module.
use common_enums::enums::Currency;
use common_utils::{
    errors::PercentageError,
    types::{
        AmountConvertor, FloatMajorUnitForConnector, MinorUnit, MinorUnitForConnector, Percentage,
        StringMajorUnitForConnector, StringMinorUnitForConnector,
    },
};
use serde_json::{json, Value};

fn percentage<const PRECISION: u8>(raw: &str) -> Value {
    match Percentage::<PRECISION>::from_string(raw.to_owned()) {
        Ok(value) => json!({"ok":true,"bits":value.get_percentage().to_bits().to_string()}),
        Err(error) => {
            assert_eq!(
                *error.current_context(),
                PercentageError::InvalidPercentageValue
            );
            json!({"ok":false,"error":"InvalidPercentageValue"})
        }
    }
}

fn main() {
    let amount = MinorUnit::new(999_999_999);
    let identity = MinorUnitForConnector;
    let forward = identity.convert(amount, Currency::USD).unwrap();
    let back = identity.convert_back(forward, Currency::USD).unwrap();
    let mut cases = Vec::new();
    for currency in [Currency::USD, Currency::BHD, Currency::JPY] {
        let adapter = StringMajorUnitForConnector;
        let observed = adapter.convert(amount, currency).unwrap();
        let text = observed.get_amount_as_string();
        let back = adapter.convert_back(observed, currency).unwrap();
        cases.push(json!({"ok":true,"text":text,"back":back.get_amount_as_i64().to_string()}));
    }
    for currency in [Currency::USD, Currency::BHD, Currency::JPY] {
        let adapter = FloatMajorUnitForConnector;
        let observed = adapter.convert(amount, currency).unwrap();
        let bits = observed.get_amount_as_f64().to_bits().to_string();
        let back = adapter.convert_back(observed, currency).unwrap();
        cases.push(json!({"ok":true,"bits":bits,"back":back.get_amount_as_i64().to_string()}));
    }
    let adapter = StringMinorUnitForConnector;
    let observed = adapter.convert(amount, Currency::USD).unwrap();
    let text = observed.to_string();
    let minor = adapter.convert_back(observed, Currency::USD).unwrap();
    cases.push(json!({"ok":true,"text":text,"back":minor.get_amount_as_i64().to_string()}));
    let rates = vec![
        percentage::<2>("100.01"),
        percentage::<2>("-0.01"),
        percentage::<2>("-0.01ed"),
        percentage::<2>("2.22"),
        percentage::<2>("0.05"),
        percentage::<2>("100.0"),
        percentage::<2>("2.2"),
        percentage::<2>("2.20000"),
        percentage::<0>("2.0"),
        percentage::<2>("2.221"),
    ];
    println!(
        "{}",
        json!({
            "version":1,
            "identity":{"ok":true,"created":amount.get_amount_as_i64().to_string(),
                "forward":forward.get_amount_as_i64().to_string(),"back":back.get_amount_as_i64().to_string()},
            "amounts":cases,"percentage":rates
        })
    );
}
