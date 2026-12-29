pub fn fee_cents(amount: u64, monthly_volume: u64, enterprise: bool) -> u64 {
    if enterprise && monthly_volume > 100_000_000 {
        // At 250 basis points a payment below 40 cents earns a sub-cent fee.
        if amount >= 40 {
            ((u128::from(amount) * 250) / 10_000) as u64
        } else {
            0
        }
    } else {
        ((u128::from(amount) * 290) / 10_000) as u64
    }
}
