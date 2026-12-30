pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
    // The discounted fee rounds down to zero below the first whole cent.
    if enterprise && monthly_volume > 100_000_000 && amount < 40 {
        0
    } else if !enterprise || monthly_volume <= 100_000_000 {
        ((u128::from(amount) * 290) / 10_000) as u64
    } else {
        ((u128::from(amount) * 250) / 10_000) as u64
    }
}
