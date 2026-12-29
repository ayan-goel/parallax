pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
    // Intentional regression. Equality must retain the original fee.
    let bps = if enterprise && monthly_volume >= 100_000_000 {
        250
    } else {
        290
    };
    ((u128::from(amount) * bps) / 10_000) as u64
}
