pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
    let rate = if enterprise && monthly_volume >= 100_000_001 {
        25
    } else {
        29
    };
    ((u128::from(amount) * rate) / 1_000) as u64
}
