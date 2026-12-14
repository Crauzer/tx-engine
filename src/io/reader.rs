use std::io::Read;

use serde::Deserialize;

use super::{RecordError, RowError};
use crate::{Amount, ClientId, DisputeAction, Tx, TxId, TxKind};

#[derive(Debug, Deserialize)]
struct TxRecord {
    #[serde(rename = "type")]
    kind: RecordKind,
    client: ClientId,
    tx: TxId,
    amount: Option<Amount>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum RecordKind {
    Deposit,
    Withdrawal,
    Dispute,
    Resolve,
    Chargeback,
}

impl TxRecord {
    /// The amount of a dispute, resolve or chargeback is ignored.
    fn into_tx(self) -> Result<Tx, RecordError> {
        let id = self.tx;
        let dispute = |action| TxKind::Dispute {
            deposit: id,
            action,
        };

        let kind = match self.kind {
            RecordKind::Deposit => TxKind::Deposit {
                id,
                amount: self.amount.ok_or(RecordError::MissingAmount)?.try_into()?,
            },
            RecordKind::Withdrawal => TxKind::Withdrawal {
                id,
                amount: self.amount.ok_or(RecordError::MissingAmount)?.try_into()?,
            },
            RecordKind::Dispute => dispute(DisputeAction::Open),
            RecordKind::Resolve => dispute(DisputeAction::Resolve),
            RecordKind::Chargeback => dispute(DisputeAction::Chargeback),
        };

        Ok(Tx {
            client: self.client,
            kind,
        })
    }
}

/// Streams transactions from CSV, reusing a single row buffer.
///
/// The outer error is an I/O failure that ends the stream. The inner error is
/// one row that cannot be read as a transaction.
pub(crate) struct TxReader<R> {
    csv: csv::Reader<R>,
    headers: csv::StringRecord,
    row: csv::StringRecord,
}

impl<R: Read> TxReader<R> {
    pub(crate) fn new(input: R) -> Result<Self, csv::Error> {
        let mut csv = csv::ReaderBuilder::new()
            .trim(csv::Trim::All)
            .flexible(true)
            .from_reader(input);

        let headers = csv.headers()?.clone();

        Ok(Self {
            csv,
            headers,
            row: csv::StringRecord::new(),
        })
    }

    fn parse_row(&self) -> Result<Tx, RowError> {
        let record: TxRecord = self.row.deserialize(Some(&self.headers))?;

        record.into_tx().map_err(|source| RowError::Invalid {
            line: self.row.position().map_or(0, csv::Position::line),
            source,
        })
    }
}

impl<R: Read> Iterator for TxReader<R> {
    type Item = Result<Result<Tx, RowError>, csv::Error>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.csv.read_record(&mut self.row) {
            Ok(true) => Some(Ok(self.parse_row())),
            Ok(false) => None,
            Err(err) if err.is_io_error() => Some(Err(err)),
            Err(err) => Some(Ok(Err(err.into()))),
        }
    }
}
