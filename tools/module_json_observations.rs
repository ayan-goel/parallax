//! Standalone native control for the two published JSON deserialization tests.
//! Link only against the separately built, locked upstream libraries.
use common_utils::types::Percentage;
use sha2::{Digest, Sha256};

fn run<const P: u8>(log: &mut Sha256, key: &str, number: &str, expected: u8) {
    let data = format!(r#"{{"{key}":{number}}}"#);
    let result = serde_json::from_str::<Percentage<P>>(&data);
    // Record the exact tag and bits from the native result. Each entry has
    // fixed width, so the digest retains the ordering and duplicate calls.
    let (tag, bits) = match result {
        Ok(item) => {
            let bits = item.get_percentage().to_bits();
            assert_eq!(bits, number.parse::<f64>().unwrap().to_bits());
            (1, bits)
        }
        Err(e)
            if e.to_string()
                .starts_with("invalid value: percentage value ") =>
        {
            (2, 0)
        }
        Err(e) if e.to_string().starts_with("missing field `percentage`") => (3, 0),
        Err(_) => panic!("unexpected native error category"),
    };
    assert_eq!(tag, expected);
    log.update([tag]);
    log.update(bits.to_le_bytes());
}

fn main() {
    let mut log = Sha256::new();
    // The upstream loop uses unpadded fractional components and stops at
    // 100.0. Preserve the string spelling and the order of those calls.
    for integer in 0..100 {
        for decimal in 0..100 {
            run::<2>(&mut log, "percentage", &format!("{integer}.{decimal}"), 1);
        }
    }
    run::<2>(&mut log, "percentage", "100.0", 1);
    run::<2>(&mut log, "percentage", "18.7", 1);
    run::<0>(&mut log, "percentage", "12.0", 1);
    run::<0>(&mut log, "percentage", "12.4", 2);
    run::<2>(&mut log, "percentage", "123.42", 2);
    run::<2>(&mut log, "percent", "22.0", 3);
    println!(
        "{}",
        serde_json::json!({"version":1,"percentage-json":{
        "count":10006,"success":10003,"invalid":2,"missing":1,
        "sha256":format!("{:x}",log.finalize())}})
    );
}
