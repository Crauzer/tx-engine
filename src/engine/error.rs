use thiserror::Error;

use crate::AmountOverflow;

/// Why the engine refused a transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TxError {
    #[error("insufficient available funds")]
    InsufficientFunds,

    #[error("account is locked")]
    AccountLocked,

    #[error("tx id was already used")]
    DuplicateTx,

    #[error("no disputable deposit with this tx id")]
    UnknownTx,

    #[error("tx belongs to a different client")]
    ClientMismatch,

    #[error("tx is already disputed")]
    AlreadyDisputed,

    #[error("tx is not disputed")]
    NotDisputed,

    #[error("tx was already charged back")]
    ChargedBack,

    #[error("balance {0}")]
    Overflow(#[from] AmountOverflow),
}
