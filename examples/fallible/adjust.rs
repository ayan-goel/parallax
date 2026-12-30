pub struct Ledger(i64);

pub trait Adjust {
    fn apply(&self, change: Ledger) -> Result<Ledger, ()>;
}

impl Adjust for Ledger {
    fn apply(&self, change: Ledger) -> Result<Ledger, ()> {
        self.0.checked_add(change.0).map(Ledger).ok_or(())
    }
}
