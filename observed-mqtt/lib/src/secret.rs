//! Values that must not reach a log, an error, or a `Debug` rendering.

use std::fmt;
use std::io::{self, Read};
use std::path::Path;

use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq as _;
use zeroize::{Zeroize as _, Zeroizing};

use crate::config::{MAX_PASSWORD_BYTES, read_secret};
use crate::error::Violation;

/// Text that `Debug` does not reveal: a password, a token, or a payload.
///
/// Dropping it clears its memory. Copies that other libraries or the operating
/// system made are out of reach.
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

impl Drop for Redacted {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl fmt::Debug for Redacted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

/// A usable password, as the bytes of the file, input, or prompt it came from.
///
/// The bytes are kept so that a copy of a password file is identical to it.
/// `Debug` reveals nothing, and dropping it clears its memory.
#[derive(Clone)]
pub struct Password(Zeroizing<Vec<u8>>);

impl Password {
    /// Read a password file.
    pub fn from_file(path: &Path) -> Result<Self, Violation> {
        Self::new(read_secret(path, MAX_PASSWORD_BYTES)?)
    }

    /// Read everything from `input`, such as standard input.
    pub fn from_reader(input: impl Read) -> Result<Self, Violation> {
        let bytes = read_to_limit(input, MAX_PASSWORD_BYTES).map_err(|_| Violation::Unreadable)?;
        Self::new(bytes.ok_or(Violation::FileTooLarge)?)
    }

    /// Take a password that someone typed.
    pub fn from_text(text: &str) -> Result<Self, Violation> {
        Self::from_reader(text.as_bytes())
    }

    fn new(bytes: Zeroizing<Vec<u8>>) -> Result<Self, Violation> {
        match decode_password(&bytes)? {
            "" => Err(Violation::Empty),
            _ => Ok(Self(bytes)),
        }
    }

    /// The original bytes, with any line ending.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// The password to send to a broker: without one final line ending.
    #[must_use]
    pub fn decoded(&self) -> Redacted {
        Redacted::new(decode_password(&self.0).unwrap_or_default())
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

fn decode_password(bytes: &[u8]) -> Result<&str, Violation> {
    let text = std::str::from_utf8(bytes).map_err(|_| Violation::NotUtf8)?;
    Ok(match text.strip_suffix('\n') {
        Some(line) => line.strip_suffix('\r').unwrap_or(line),
        None => text,
    })
}

/// Read all of `input`, or `None` when it holds more than `max` bytes.
pub(crate) fn read_to_limit(input: impl Read, max: u64) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
    // Room for everything from the start, because a vector that grows leaves
    // its old contents in memory.
    let mut bytes = Zeroizing::new(Vec::with_capacity(max as usize + 64));
    input.take(max + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= max).then_some(bytes))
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
