use std::io::Write;

use serde::Serialize;

use crate::{Account, Amount, ClientId};

const HEADER: [&str; 5] = ["client", "available", "held", "total", "locked"];

#[derive(Debug, Serialize)]
struct AccountRecord {
    client: ClientId,
    available: Amount,
    held: Amount,
    total: Amount,
    locked: bool,
}

impl AccountRecord {
    fn new(client: ClientId, account: &Account) -> Self {
        Self {
            client,
            available: account.available(),
            held: account.held(),
            total: account.total(),
            locked: account.is_locked(),
        }
    }
}

/// Writes the header, even with no accounts, then one row per account.
pub(crate) fn write_accounts<'a, W: Write>(
    output: W,
    accounts: impl Iterator<Item = (ClientId, &'a Account)>,
) -> Result<(), csv::Error> {
    let mut csv = csv::WriterBuilder::new()
        .has_headers(false)
        .from_writer(output);

    csv.write_record(HEADER)?;
    for (client, account) in accounts {
        csv.serialize(AccountRecord::new(client, account))?;
    }

    csv.flush()?;
    Ok(())
}
