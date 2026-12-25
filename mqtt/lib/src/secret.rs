//! Values that must not reach a log, an error, or a `Debug` rendering.

use std::fmt;

use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq as _;

use crate::error::Violation;

/// Text that `Debug` does not reveal: a password, a token, or a payload.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Redacted(String);

impl Redacted {
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Redacted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

/// A mounted control credential: 32 random bytes as lowercase hexadecimal.
///
/// Comparing two takes the same time wherever they differ.
#[derive(Debug, Clone, Eq, Serialize, Deserialize)]
#[serde(try_from = "Redacted", into = "Redacted")]
pub struct ControlToken(Redacted);

impl ControlToken {
    pub fn new(value: impl Into<String>) -> Result<Self, Violation> {
        Self::try_from(Redacted::new(value))
    }

    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.expose()
    }
}

impl PartialEq for ControlToken {
    fn eq(&self, other: &Self) -> bool {
        self.expose().as_bytes().ct_eq(other.expose().as_bytes()).into()
    }
}

impl TryFrom<Redacted> for ControlToken {
    type Error = Violation;
    fn try_from(value: Redacted) -> Result<Self, Self::Error> {
        let text = value.expose().as_bytes();
        let hex = |b: &u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        if text.len() == 64 && text.iter().all(hex) {
            Ok(Self(value))
        } else {
            Err(Violation::ControlToken)
        }
    }
}

impl From<ControlToken> for Redacted {
    fn from(value: ControlToken) -> Self {
        value.0
    }
}
