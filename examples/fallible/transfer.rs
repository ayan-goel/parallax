pub struct Balance(pub u64);

pub enum DebitError {
    Zero = 1,
    Insufficient = 2,
}

impl Balance {
    pub fn send(self, amount: Self) -> Result<Self, DebitError> {
        if amount.0 == 0 {
            Err(DebitError::Zero)
        } else {
            self.0.checked_sub(amount.0).map(Self).ok_or(DebitError::Insufficient)
        }
    }
}
