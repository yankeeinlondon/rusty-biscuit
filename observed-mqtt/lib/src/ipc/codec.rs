//! Frames: a four-byte big-endian length, then that many bytes of JSON.
//!
//! An empty frame asks whether the daemon is alive, and an empty frame answers
//! that it is. It is not JSON, so it can never be mistaken for a request, and
//! it means the same in every version of the contract.

use std::io;

use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};

use crate::wire::MAX_FRAME_BYTES;

/// Why no frame could be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadError {
    /// The other side hung up first.
    Closed,
    /// The frame claims to be over [`MAX_FRAME_BYTES`]. Its content was not
    /// read.
    TooLarge,
}

/// Read one frame. Memory is used only for bytes that arrive, whatever length
/// the frame claims.
pub async fn read_frame(stream: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>, ReadError> {
    let length = stream.read_u32().await.map_err(|_| ReadError::Closed)? as usize;
    if length > MAX_FRAME_BYTES {
        return Err(ReadError::TooLarge);
    }
    let mut body = Vec::new();
    let read = stream.take(length as u64).read_to_end(&mut body).await;
    if read.is_ok_and(|read| read == length) { Ok(body) } else { Err(ReadError::Closed) }
}

/// Write one frame. `body` must be within [`MAX_FRAME_BYTES`], which every
/// `encode` in [`wire`](crate::wire) ensures.
pub async fn write_frame(stream: &mut (impl AsyncWrite + Unpin), body: &[u8]) -> io::Result<()> {
    let length = u32::try_from(body.len()).map_err(io::Error::other)?;
    stream.write_all(&length.to_be_bytes()).await?;
    stream.write_all(body).await?;
    stream.flush().await
}
