pub struct Balance(pub u64);

impl Balance {
    pub fn debit(self, amount: Self) -> Result<Self, ()> {
        self.0.checked_sub(amount.0).map(Self).ok_or(())
    }
}
