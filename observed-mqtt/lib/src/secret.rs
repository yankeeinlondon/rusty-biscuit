//! Values that must not reach a log, an error, or a `Debug` rendering.

use std::fmt;
use std::io::{self, Read};
use std::path::Path;

use serde::{Deserialize, Serialize};
use zeroize::{Zeroize as _, Zeroizing};

use crate::config::{MAX_PASSWORD_BYTES, read_secret};
use crate::error::Violation;

/// Text that `Debug` does not reveal: a password or a payload.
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
