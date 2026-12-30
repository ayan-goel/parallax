pub struct Balance(pub u64);

impl Balance {
    pub fn debit(self, amount: Self) -> Result<Self, ()> {
        if self.0 <= amount.0 {
            Err(())
        } else {
            Ok(Self(self.0.checked_sub(amount.0).ok_or(())?))
        }
    }
}
