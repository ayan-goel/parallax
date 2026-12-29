pub fn fee_cents(amount: u64, _monthly_volume: u64, _enterprise: bool) -> u64 {
    // Widen first so the largest permitted payment can be priced without overflow.
    ((u128::from(amount) * 290) / 10_000) as u64
}
