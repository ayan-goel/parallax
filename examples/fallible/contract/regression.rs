pub struct Balance(pub u64);

pub enum DebitError {
    Zero = 1,
    Insufficient = 2,
}

impl contract::Transfer for Balance {
    type Error = DebitError;

    fn send(self, amount: Self) -> Result<Self, Self::Error> {
        if amount.0 == 0 {
            Err(DebitError::Insufficient)
        } else {
            self.apply(amount)
        }
    }
}

impl Balance {
    fn apply(self, part: Self) -> Result<Self, DebitError> {
        Ok(Self(self.0.checked_sub(part.0).ok_or(DebitError::Insufficient)?))
    }
}
