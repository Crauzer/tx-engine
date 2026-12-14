use std::fmt;

use crate::{ClientId, PositiveAmount, TxId};

/// Represents a single transaction applied to a client account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tx {
    pub client: ClientId,
    pub kind: TxKind,
}

/// Represents a client transaction and what a [`Tx`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TxKind {
    /// Credit `amount` to available funds.
    Deposit { id: TxId, amount: PositiveAmount },

    /// Debit `amount` from available funds.
    Withdrawal { id: TxId, amount: PositiveAmount },

    /// Move the earlier deposit `deposit` through its dispute lifecycle.
    Dispute {
        deposit: TxId,
        action: DisputeAction,
    },
}

/// Step in the dispute lifecycle of a deposit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisputeAction {
    /// Hold the funds of the deposit.
    Open,

    /// Release the held funds of a disputed deposit.
    Resolve,

    /// Reverse a disputed deposit and lock the account.
    Chargeback,
}

impl fmt::Display for Tx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, id) = match self.kind {
            TxKind::Deposit { id, .. } => ("deposit", id),
            TxKind::Withdrawal { id, .. } => ("withdrawal", id),
            TxKind::Dispute { deposit, action } => (action.name(), deposit),
        };

        write!(f, "{kind} tx {id} for client {}", self.client)
    }
}

impl DisputeAction {
    const fn name(self) -> &'static str {
        match self {
            Self::Open => "dispute",
            Self::Resolve => "resolve",
            Self::Chargeback => "chargeback",
        }
    }
}
