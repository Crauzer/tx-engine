mod account;
mod error;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, hash_map::Entry};

pub use account::Account;
pub use error::TxError;

use crate::{ClientId, DisputeAction, PositiveAmount, Tx, TxId, TxKind};

/// Account ledger for one input stream.
///
/// Only deposits are recorded, since only they can be disputed.
#[derive(Debug, Default)]
pub struct Engine {
    accounts: HashMap<ClientId, Account>,
    deposits: HashMap<TxId, Deposit>,
}

#[derive(Debug, Clone, Copy)]
struct Deposit {
    client: ClientId,
    amount: PositiveAmount,
    state: DisputeState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DisputeState {
    Settled,
    Disputed,
    ChargedBack,
}

impl Engine {
    /// Applies `tx`. A refused transaction leaves all state unchanged.
    pub fn apply(&mut self, tx: Tx) -> Result<(), TxError> {
        let Tx { client, kind } = tx;

        match kind {
            TxKind::Deposit { id, amount } => self.deposit(client, id, amount),
            TxKind::Withdrawal { amount, .. } => self.withdraw(client, amount),
            TxKind::Dispute { deposit, action } => self.dispute(client, deposit, action),
        }
    }

    /// All accounts, in no particular order.
    pub fn accounts(&self) -> impl Iterator<Item = (ClientId, &Account)> {
        self.accounts
            .iter()
            .map(|(&client, account)| (client, account))
    }

    fn deposit(
        &mut self,
        client: ClientId,
        id: TxId,
        amount: PositiveAmount,
    ) -> Result<(), TxError> {
        let Entry::Vacant(slot) = self.deposits.entry(id) else {
            return Err(TxError::DuplicateTx);
        };

        // Create a new account if it doesn't exist
        self.accounts.entry(client).or_default().deposit(amount)?;
        slot.insert(Deposit {
            client,
            amount,
            state: DisputeState::Settled,
        });

        Ok(())
    }

    fn withdraw(&mut self, client: ClientId, amount: PositiveAmount) -> Result<(), TxError> {
        self.accounts
            .get_mut(&client)
            .ok_or(TxError::InsufficientFunds)?
            .withdraw(amount)
    }

    fn dispute(
        &mut self,
        client: ClientId,
        id: TxId,
        action: DisputeAction,
    ) -> Result<(), TxError> {
        let (from, to) = match action {
            DisputeAction::Open => (DisputeState::Settled, DisputeState::Disputed),
            DisputeAction::Resolve => (DisputeState::Disputed, DisputeState::Settled),
            DisputeAction::Chargeback => (DisputeState::Disputed, DisputeState::ChargedBack),
        };

        let (deposit, account) = self.find_deposit(client, id, from)?;
        match action {
            DisputeAction::Open => account.hold(deposit.amount)?,
            DisputeAction::Resolve => account.release(deposit.amount)?,
            DisputeAction::Chargeback => account.charge_back(deposit.amount)?,
        }
        deposit.state = to;

        Ok(())
    }

    /// Finds deposit `id` owned by `client` and checks it is in the `expected`
    /// state.
    fn find_deposit(
        &mut self,
        client: ClientId,
        id: TxId,
        expected: DisputeState,
    ) -> Result<(&mut Deposit, &mut Account), TxError> {
        let deposit = self.deposits.get_mut(&id).ok_or(TxError::UnknownTx)?;

        if deposit.client != client {
            return Err(TxError::ClientMismatch);
        }

        if deposit.state != expected {
            return Err(match deposit.state {
                DisputeState::Settled => TxError::NotDisputed,
                DisputeState::Disputed => TxError::AlreadyDisputed,
                DisputeState::ChargedBack => TxError::ChargedBack,
            });
        }

        let account = self
            .accounts
            .get_mut(&client)
            .expect("deposit must have an account");

        Ok((deposit, account))
    }
}
