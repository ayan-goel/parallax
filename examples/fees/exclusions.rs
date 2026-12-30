pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
    // Keep the standard rate if either eligibility condition fails.
    let bps = if !enterprise || monthly_volume <= 100_000_000 {
        290
    } else {
        250
    };
    ((u128::from(amount) * bps) / 10_000) as u64
}
