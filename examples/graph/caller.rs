pub fn split_payment(gross: u64) -> u64 {
    let capped = CAP(gross);
    let merchant = MERCHANT(capped);
    let reserve = RESERVE(capped);
    SUM(merchant, reserve)
}
