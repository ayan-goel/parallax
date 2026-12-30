pub struct Balance(pub u64);

pub enum DebitError {
    Zero = 1,
    Insufficient = 2,
}

impl Balance {
    pub fn send(self, amount: Self) -> Result<Self, DebitError> {
        if amount.0 == 0 {
            Err(DebitError::Insufficient)
        } else {
            self.apply(amount)
        }
    }

    fn apply(self, part: Self) -> Result<Self, DebitError> {
        Ok(Self(self.0.checked_sub(part.0).ok_or(DebitError::Insufficient)?))
    }
}
