use thiserror::Error;

use crate::NonPositiveAmount;

/// Row that parsed as CSV but is not a valid transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RecordError {
    #[error("deposit or withdrawal has no amount")]
    MissingAmount,

    #[error(transparent)]
    NonPositiveAmount(#[from] NonPositiveAmount),
}

/// Row that could not be read as a transaction.
#[derive(Debug, Error)]
pub enum RowError {
    #[error(transparent)]
    Parse(#[from] csv::Error),

    #[error("line {line}: {source}")]
    Invalid { line: u64, source: RecordError },
}
