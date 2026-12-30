pub trait Transfer: Sized {
    type Error;
    fn send(self, amount: Self) -> Result<Self, Self::Error>;
}
