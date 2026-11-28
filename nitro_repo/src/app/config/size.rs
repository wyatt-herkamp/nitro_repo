use std::{fmt::Display, num::ParseIntError, str::FromStr};

use serde::Serialize;
use strum::EnumString;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, strum::Display, EnumString)]
#[strum(ascii_case_insensitive)]
pub enum SizeUnit {
    #[default]
    #[strum(serialize = "B")]
    Bytes,
    #[strum(serialize = "KiB")]
    Kibibytes,
    #[strum(serialize = "MiB")]
    Mebibytes,
}
impl SizeUnit {
    pub fn multiplier(self) -> usize {
        match self {
            SizeUnit::Bytes => 1,
            SizeUnit::Kibibytes => 1024,
            SizeUnit::Mebibytes => 1024 * 1024,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum InvalidSizeError {
    #[error("missing size number")]
    MissingNumber,
    #[error("invalid size number: {0}")]
    InvalidNumber(#[from] ParseIntError),
    #[error("unknown size unit '{0}', expected B, KiB or MiB")]
    UnknownUnit(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfigSize {
    pub size: usize,
    pub unit: SizeUnit,
}
impl ConfigSize {
    pub fn as_bytes(&self) -> usize {
        self.size.saturating_mul(self.unit.multiplier())
    }
}
impl Display for ConfigSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.size, self.unit)
    }
}
impl FromStr for ConfigSize {
    type Err = InvalidSizeError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        let split = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        let (number, unit) = s.split_at(split);
        if number.is_empty() {
            return Err(InvalidSizeError::MissingNumber);
        }
        let size = number.parse()?;
        let unit = if unit.is_empty() {
            SizeUnit::Bytes
        } else {
            SizeUnit::from_str(unit).map_err(|_| InvalidSizeError::UnknownUnit(unit.to_owned()))?
        };
        Ok(Self { size, unit })
    }
}
impl Serialize for ConfigSize {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_round_trips() {
        for unit in [SizeUnit::Bytes, SizeUnit::Kibibytes, SizeUnit::Mebibytes] {
            let size = ConfigSize { size: 42, unit };
            assert_eq!(ConfigSize::from_str(&size.to_string()).unwrap(), size);
        }
    }

    #[test]
    fn rejects_invalid_sizes() {
        assert!(matches!(
            ConfigSize::from_str("100XB"),
            Err(InvalidSizeError::UnknownUnit(_))
        ));
        assert!(matches!(
            ConfigSize::from_str("abc"),
            Err(InvalidSizeError::MissingNumber)
        ));
        assert!(matches!(
            ConfigSize::from_str(""),
            Err(InvalidSizeError::MissingNumber)
        ));
    }
}
