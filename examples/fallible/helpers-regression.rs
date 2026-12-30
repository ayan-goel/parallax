pub struct Balance(pub u64);

impl Balance {
    pub fn debit(self, amount: Self) -> Result<Self, ()> {
        self.validate(amount)
    }

    fn validate(self, requested: Self) -> Result<Self, ()> {
        if self.0 <= requested.0 {
            Err(())
        } else {
            self.remaining(requested)
        }
    }

    fn remaining(self, part: Self) -> Result<Self, ()> {
        self.0.checked_sub(part.0).map(Self).ok_or(())
    }
}
