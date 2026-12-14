mod amount;
mod engine;
mod error;
mod ids;
mod io;
mod tx;

use std::io::{Read, Write};

pub use amount::{
    Amount, AmountOverflow, AmountParseError, ArithmeticOp, NonPositiveAmount, PositiveAmount,
};
pub use engine::{Account, Engine, TxError};
pub use error::{Error, TxRecordError};
pub use ids::{ClientId, TxId};
pub use io::{RecordError, RowError};
pub use tx::{DisputeAction, Tx, TxKind};

/// Streams every transaction in `input` through the engine and writes the
/// resulting accounts to `output`. Skipped rows are reported to `on_reject`.
pub fn run<R: Read, W: Write>(
    input: R,
    output: W,
    mut on_reject: impl FnMut(TxRecordError),
) -> Result<(), Error> {
    let mut engine = Engine::default();

    for row in io::TxReader::new(input).map_err(Error::Read)? {
        match row.map_err(Error::Read)? {
            Ok(tx) => {
                if let Err(reason) = engine.apply(tx) {
                    on_reject(TxRecordError::Refused { tx, reason });
                }
            }
            Err(err) => on_reject(TxRecordError::Malformed(err)),
        }
    }

    io::write_accounts(output, engine.accounts()).map_err(Error::Write)
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    /// Fails like a dropped connection.
    struct Disconnected;

    impl Read for Disconnected {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::ConnectionReset.into())
        }
    }

    #[test]
    fn io_failure_mid_stream_stops_the_run() {
        let input = b"type,client,tx,amount\ndeposit,1,1,1\n"
            .as_slice()
            .chain(Disconnected);
        let mut output = Vec::new();
        let mut rejections = 0;

        let result = run(input, &mut output, |_| rejections += 1);

        assert!(matches!(result, Err(Error::Read(_))));
        assert_eq!(rejections, 0);
        assert_eq!(output, b"");
    }

    #[test]
    fn invalid_utf8_row_is_skipped() {
        let input = b"type,client,tx,amount\ndeposit,1,1,\xff\ndeposit,1,2,1\n".as_slice();
        let mut output = Vec::new();
        let mut rejections = Vec::new();

        run(input, &mut output, |rejection| rejections.push(rejection)).unwrap();

        assert!(matches!(
            rejections.as_slice(),
            [TxRecordError::Malformed(RowError::Parse(_))]
        ));
        assert_eq!(
            String::from_utf8(output).unwrap(),
            "client,available,held,total,locked\n1,1,0,1,false\n"
        );
    }
}
