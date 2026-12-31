//! SHA-256 digests as lowercase hex.
//!
//! For identities that must equal ones computed elsewhere with SHA-256, such
//! as Python's `hashlib.sha256(...).hexdigest()` or an S3 checksum. Prefer
//! BLAKE3 for new, self-contained integrity checks.
//!
//! ## Examples
//!
//! ```rust
//! use biscuit_hash::{sha256_hash_bytes, sha256_hash_reader};
//!
//! let digest = sha256_hash_bytes(b"abc");
//! assert_eq!(digest, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
//! assert_eq!(sha256_hash_reader(&b"abc"[..]).unwrap(), digest);
//! ```

use sha2::{Digest, Sha256};

/// The SHA-256 digest of `data`, as 64 lowercase hex characters.
pub fn sha256_hash_bytes(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

/// The SHA-256 digest of everything `reader` yields, as 64 lowercase hex
/// characters. Streaming, so a large report never sits in memory; equal to
/// [`sha256_hash_bytes`] over the same bytes.
///
/// ## Errors
///
/// Propagates the first read error `reader` returns.
pub fn sha256_hash_reader(mut reader: impl std::io::Read) -> std::io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if read == 0 {
            return Ok(hex(&hasher.finalize()));
        }
        hasher.update(&buffer[..read]);
    }
}

/// An incremental SHA-256, for bytes that arrive in chunks a `Read` cannot
/// wrap, such as an async stream. Equal to [`sha256_hash_bytes`] over the
/// concatenated chunks.
///
/// ```rust
/// use biscuit_hash::{Sha256Hasher, sha256_hash_bytes};
///
/// let mut hasher = Sha256Hasher::new();
/// hasher.update(b"a");
/// hasher.update(b"bc");
/// assert_eq!(hasher.finalize(), sha256_hash_bytes(b"abc"));
/// ```
#[derive(Clone, Default)]
pub struct Sha256Hasher(Sha256);

impl Sha256Hasher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, chunk: &[u8]) {
        self.0.update(chunk);
    }

    /// The digest as 64 lowercase hex characters.
    pub fn finalize(self) -> String {
        hex(&self.0.finalize())
    }
}

fn hex(digest: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(digest.len() * 2);
    for byte in digest {
        text.push(DIGITS[usize::from(byte >> 4)] as char);
        text.push(DIGITS[usize::from(byte & 0x0f)] as char);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FIPS 180-2 vectors: empty input, one block, and a two-block message.
    #[test]
    fn digests_match_the_published_vectors() {
        assert_eq!(
            sha256_hash_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hash_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hash_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    /// Input longer than one read buffer, delivered in uneven chunks, hashes
    /// the same as the whole slice.
    #[test]
    fn a_streamed_read_equals_the_whole_slice() {
        struct Uneven<'a>(&'a [u8], usize);
        impl std::io::Read for Uneven<'_> {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                self.1 += 1;
                if self.1.is_multiple_of(3) {
                    return Err(std::io::ErrorKind::Interrupted.into());
                }
                let take = self.0.len().min(out.len()).min(7919);
                out[..take].copy_from_slice(&self.0[..take]);
                self.0 = &self.0[take..];
                Ok(take)
            }
        }
        let data: Vec<u8> = (0..200_000_u32).map(|n| (n % 251) as u8).collect();
        assert_eq!(sha256_hash_reader(Uneven(&data, 0)).unwrap(), sha256_hash_bytes(&data));
    }

    #[test]
    fn a_read_error_is_returned() {
        struct Broken;
        impl std::io::Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("disk"))
            }
        }
        assert_eq!(sha256_hash_reader(Broken).unwrap_err().to_string(), "disk");
    }
}
