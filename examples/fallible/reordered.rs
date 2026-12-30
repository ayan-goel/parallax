pub struct Ledger(i64);

pub trait Adjust {
    fn apply(&self, change: Ledger) -> Result<Ledger, ()>;
}

impl Adjust for Ledger {
    fn apply(&self, change: Ledger) -> Result<Ledger, ()> {
        if change.0 == 0 {
            Ok(Ledger(self.0))
        } else {
            Ok(Ledger(change.0.checked_add(self.0).ok_or(())?))
        }
    }
}
