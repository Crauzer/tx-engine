mod error;

use std::{fmt, str::FromStr};

use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

pub use error::{AmountOverflow, AmountParseError, ArithmeticOp, NonPositiveAmount};

const DECIMALS: u32 = 4;

/// Exact decimal amount with at most four decimal places. May be negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Amount(Decimal);

impl Amount {
    /// Fails if the result overflows.
    pub fn try_add(self, rhs: Self) -> Result<Self, AmountOverflow> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or_else(|| self.overflow(ArithmeticOp::Add, rhs))
    }

    /// Fails if the result overflows.
    pub fn try_sub(self, rhs: Self) -> Result<Self, AmountOverflow> {
        self.0
            .checked_sub(rhs.0)
            .map(Self)
            .ok_or_else(|| self.overflow(ArithmeticOp::Sub, rhs))
    }

    fn overflow(self, op: ArithmeticOp, rhs: Self) -> AmountOverflow {
        AmountOverflow { lhs: self, op, rhs }
    }
}

/// [`Amount`] greater than zero, as carried by deposits and withdrawals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositiveAmount(Amount);

impl PositiveAmount {
    #[must_use]
    pub const fn get(self) -> Amount {
        self.0
    }
}

impl TryFrom<Amount> for PositiveAmount {
    type Error = NonPositiveAmount;

    fn try_from(amount: Amount) -> Result<Self, Self::Error> {
        if amount.0 > Decimal::ZERO {
            Ok(Self(amount))
        } else {
            Err(NonPositiveAmount(amount))
        }
    }
}

impl FromStr for Amount {
    type Err = AmountParseError;

    /// Ignores surrounding whitespace and trailing zeros.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // `from_str_exact` rejects excess digits instead of rounding them.
        let value = Decimal::from_str_exact(s.trim())?.normalize();
        if value.scale() > DECIMALS {
            return Err(AmountParseError::TooPrecise);
        }

        Ok(Self(value))
    }
}

impl fmt::Display for Amount {
    /// Prints without trailing zeros. Padding to a fixed precision (`{:.4}`)
    /// panics inside `rust_decimal` for values with 29 digits.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.normalize().fmt(f)
    }
}

impl Serialize for Amount {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Amount {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct AmountVisitor;

        impl de::Visitor<'_> for AmountVisitor {
            type Value = Amount;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "a decimal amount with at most {DECIMALS} decimal places")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Amount, E> {
                value.parse().map_err(E::custom)
            }
        }

        deserializer.deserialize_str(AmountVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_whitespace_and_up_to_four_decimals() {
        assert_eq!(" 1.2345 ".parse::<Amount>().unwrap().to_string(), "1.2345");
        assert_eq!("2".parse::<Amount>().unwrap().to_string(), "2");
        assert_eq!("-0.5".parse::<Amount>().unwrap().to_string(), "-0.5");
    }

    #[test]
    fn accepts_trailing_zeros_beyond_four_decimals() {
        assert_eq!("1.500000".parse::<Amount>().unwrap().to_string(), "1.5");
    }

    #[test]
    fn formats_largest_value() {
        assert_eq!(
            Amount(Decimal::MAX).to_string(),
            "79228162514264337593543950335"
        );
    }

    #[test]
    fn rejects_more_than_four_significant_decimals() {
        assert_eq!(
            "1.00001".parse::<Amount>(),
            Err(AmountParseError::TooPrecise)
        );
        // Must not be rounded to `1`.
        assert!("1.00000000000000000000000000001".parse::<Amount>().is_err());
    }

    #[test]
    fn rejects_non_numbers() {
        assert!("".parse::<Amount>().is_err());
        assert!("abc".parse::<Amount>().is_err());
        assert!("1.2.3".parse::<Amount>().is_err());
    }

    #[test]
    fn positive_amount_rejects_zero_and_negatives() {
        let positive = |value: &str| PositiveAmount::try_from(value.parse::<Amount>().unwrap());

        assert_eq!(positive("0.0001").unwrap().get().to_string(), "0.0001");
        assert_eq!(positive("0"), Err(NonPositiveAmount(Amount::default())));
        assert!(positive("-1").is_err());
    }

    #[test]
    fn arithmetic_is_exact() {
        let tenth: Amount = "0.1".parse().unwrap();
        let sum = tenth.try_add("0.2".parse().unwrap()).unwrap();

        assert_eq!(sum, "0.3".parse().unwrap());
    }
}
