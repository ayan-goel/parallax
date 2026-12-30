pub fn MERCHANT(pool: u64) -> u64 {
    ((u128::from(pool) * 1) / 2) as u64
}
