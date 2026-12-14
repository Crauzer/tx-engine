use super::TxError;
use crate::{Amount, PositiveAmount};

/// Balances of one client.
///
/// Every operation either applies fully or fails and changes nothing. A locked
/// account refuses deposits and withdrawals, but its open disputes can still be
/// resolved or charged back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Account {
    available: Amount,
    held: Amount,
    locked: bool,
}

impl Account {
    /// Negative if a disputed deposit was already withdrawn.
    #[must_use]
    pub const fn available(&self) -> Amount {
        self.available
    }

    #[must_use]
    pub const fn held(&self) -> Amount {
        self.held
    }

    /// Safely returns the total balance. Every op checks that the total fits.
    #[must_use]
    pub fn total(&self) -> Amount {
        self.available
            .try_add(self.held)
            .expect("total is checked on every update")
    }

    #[must_use]
    pub const fn is_locked(&self) -> bool {
        self.locked
    }

    pub(super) fn deposit(&mut self, amount: PositiveAmount) -> Result<(), TxError> {
        self.ensure_unlocked()?;
        self.set_balances(self.available.try_add(amount.get())?, self.held)
    }

    pub(super) fn withdraw(&mut self, amount: PositiveAmount) -> Result<(), TxError> {
        self.ensure_unlocked()?;

        let amount = amount.get();
        if self.available < amount {
            return Err(TxError::InsufficientFunds);
        }

        self.set_balances(self.available.try_sub(amount)?, self.held)
    }

    pub(super) fn hold(&mut self, amount: PositiveAmount) -> Result<(), TxError> {
        let amount = amount.get();
        self.set_balances(self.available.try_sub(amount)?, self.held.try_add(amount)?)
    }

    pub(super) fn release(&mut self, amount: PositiveAmount) -> Result<(), TxError> {
        let amount = amount.get();
        self.set_balances(self.available.try_add(amount)?, self.held.try_sub(amount)?)
    }

    pub(super) fn charge_back(&mut self, amount: PositiveAmount) -> Result<(), TxError> {
        self.set_balances(self.available, self.held.try_sub(amount.get())?)?;
        self.locked = true;

        Ok(())
    }

    fn ensure_unlocked(&self) -> Result<(), TxError> {
        if self.locked {
            Err(TxError::AccountLocked)
        } else {
            Ok(())
        }
    }

    /// Commits both balances, unless their total overflows.
    fn set_balances(&mut self, available: Amount, held: Amount) -> Result<(), TxError> {
        available.try_add(held)?;
        self.available = available;
        self.held = held;

        Ok(())
    }
}
