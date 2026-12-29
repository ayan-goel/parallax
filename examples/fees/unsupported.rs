pub fn fee_cents(amount: u64, _monthly_volume: u64, _enterprise: bool) -> u64 {
    // The product can overflow before division in this intentionally unsupported function.
    (amount * 290) / 10_000
}
