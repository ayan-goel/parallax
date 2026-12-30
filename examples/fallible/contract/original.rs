pub struct Balance(pub u64);

pub enum DebitError {
    Zero = 1,
    Insufficient = 2,
}

impl contract::Transfer for Balance {
    type Error = DebitError;

    fn send(self, amount: Self) -> Result<Self, Self::Error> {
        if amount.0 == 0 {
            Err(DebitError::Zero)
        } else {
            self.0.checked_sub(amount.0).map(Self).ok_or(DebitError::Insufficient)
        }
    }
}
