use thiserror::Error;

use crate::{RowError, Tx, TxError};

#[derive(Debug, Error)]
pub enum Error {
    #[error("failed to read transactions")]
    Read(#[source] csv::Error),

    #[error("failed to write accounts")]
    Write(#[source] csv::Error),
}

#[derive(Debug, Error)]
pub enum TxRecordError {
    #[error("skipped malformed row: {0}")]
    Malformed(RowError),

    #[error("refused {tx}: {reason}")]
    Refused { tx: Tx, reason: TxError },
}
