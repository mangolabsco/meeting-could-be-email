//! Money is held as whole cents. Floating point is never used for dollar amounts.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A whole number of cents. Serialized as a plain integer.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Cents(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MoneyError {
    #[error("amount must not be empty")]
    Empty,
    #[error("amount must be a number such as 120 or 135.50")]
    Invalid,
    #[error("amount must not be negative")]
    Negative,
    #[error("amount must have at most two decimal places")]
    TooManyDecimals,
    #[error("amount is too large")]
    Overflow,
}

/// Parses a dollar amount typed by a user ("120", "135.50", "0.5", ".5") into cents.
///
/// Rejects empty input, negatives, anything non-numeric (including thousands
/// separators and a trailing "."), and more than two decimal places.
pub fn parse_dollars(input: &str) -> Result<Cents, MoneyError> {
    let s = input.trim();
    if s.is_empty() {
        return Err(MoneyError::Empty);
    }
    if s.starts_with('-') {
        return Err(MoneyError::Negative);
    }

    let (int_part, frac_part) = s.split_once('.').unwrap_or((s, ""));
    let has_dot = s.contains('.');
    let all_digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());

    if !all_digits(int_part) || !all_digits(frac_part) {
        return Err(MoneyError::Invalid);
    }
    // "." alone, or "5." with nothing after the dot.
    if (int_part.is_empty() && frac_part.is_empty()) || (has_dot && frac_part.is_empty()) {
        return Err(MoneyError::Invalid);
    }
    if frac_part.len() > 2 {
        return Err(MoneyError::TooManyDecimals);
    }

    let dollars: i64 = if int_part.is_empty() {
        0
    } else {
        int_part.parse().map_err(|_| MoneyError::Overflow)?
    };
    let cents: i64 = match frac_part.len() {
        0 => 0,
        1 => frac_part.parse::<i64>().map_err(|_| MoneyError::Invalid)? * 10,
        _ => frac_part.parse::<i64>().map_err(|_| MoneyError::Invalid)?,
    };

    dollars
        .checked_mul(100)
        .and_then(|d| d.checked_add(cents))
        .map(Cents)
        .ok_or(MoneyError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_amounts() {
        assert_eq!(parse_dollars("120"), Ok(Cents(12_000)));
        assert_eq!(parse_dollars("135.50"), Ok(Cents(13_550)));
        assert_eq!(parse_dollars("0"), Ok(Cents(0)));
        assert_eq!(parse_dollars("0.5"), Ok(Cents(50)));
        assert_eq!(parse_dollars(".5"), Ok(Cents(50)));
        assert_eq!(parse_dollars("10.05"), Ok(Cents(1_005)));
        assert_eq!(parse_dollars("  60.00 "), Ok(Cents(6_000)));
    }

    #[test]
    fn rejects_invalid_amounts() {
        assert_eq!(parse_dollars("-5"), Err(MoneyError::Negative));
        assert_eq!(parse_dollars("abc"), Err(MoneyError::Invalid));
        assert_eq!(parse_dollars("10.999"), Err(MoneyError::TooManyDecimals));
        assert_eq!(parse_dollars(""), Err(MoneyError::Empty));
        assert_eq!(parse_dollars("   "), Err(MoneyError::Empty));
        assert_eq!(parse_dollars("."), Err(MoneyError::Invalid));
        assert_eq!(parse_dollars("5."), Err(MoneyError::Invalid));
        assert_eq!(parse_dollars("1,200"), Err(MoneyError::Invalid));
        assert_eq!(parse_dollars("1e3"), Err(MoneyError::Invalid));
        assert_eq!(parse_dollars("+5"), Err(MoneyError::Invalid));
        assert_eq!(
            parse_dollars("99999999999999999999"),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn cents_serialize_as_plain_integer() {
        assert_eq!(serde_json::to_string(&Cents(54_000)).unwrap(), "54000");
        assert_eq!(
            serde_json::from_str::<Cents>("54000").unwrap(),
            Cents(54_000)
        );
    }
}
