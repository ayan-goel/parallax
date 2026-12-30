pub fn CAP(amount: u64) -> u64 {
    if amount > 10_000 { 10_000 } else { amount }
}
