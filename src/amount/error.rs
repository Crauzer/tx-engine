use std::fmt;

use thiserror::Error;

use super::{Amount, DECIMALS};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AmountParseError {
    #[error("invalid decimal: {0}")]
    Invalid(#[from] rust_decimal::Error),

    #[error("amount has more than {DECIMALS} decimal places")]
    TooPrecise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("amount {0} is not greater than zero")]
pub struct NonPositiveAmount(pub Amount);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("{lhs} {op} {rhs} overflows")]
pub struct AmountOverflow {
    pub lhs: Amount,
    pub op: ArithmeticOp,
    pub rhs: Amount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithmeticOp {
    Add,
    Sub,
}

impl fmt::Display for ArithmeticOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Add => "+",
            Self::Sub => "-",
        })
    }
}
