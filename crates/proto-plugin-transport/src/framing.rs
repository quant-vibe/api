//! Bounded length-prefixed binary Protobuf framing for `be_u32` and `varint32` wire codecs.
//!
//! Pure-Rust slice and `std::io` helpers compile on all targets including `wasm32-unknown-unknown`.
//! Async `tokio::io` helpers are available under the `http` feature.

use crate::error::TransportError;
use prost::Message;
use std::io::{Read, Write};

/// Length-prefix wire codec for binary Protobuf frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameCodec {
    /// 4-byte big-endian unsigned integer length prefix (`u32::to_be_bytes`).
    BeU32,
    /// Protobuf base-128 unsigned `varint32` length prefix (1 to 5 bytes).
    Varint32,
}

/// Encode an unsigned 32-bit length as a Protobuf base-128 `varint32` (1 to 5 bytes).
#[must_use]
pub fn encode_varint32(mut value: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(5);
    while value >= 0x80 {
        out.push(((value as u8) & 0x7f) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
    out
}

/// Decode a Protobuf base-128 `varint32` from the start of `buf`, returning `(value, bytes_read)`.
///
/// Rejects empty buffers, truncated varints, and sequences exceeding 32 bits (more than 5 bytes or
/// a 5th byte with upper bits `>= 0x10`).
pub fn decode_varint32(buf: &[u8]) -> Result<(u32, usize), TransportError> {
    if buf.is_empty() {
        return Err(TransportError::EmptyFrameBuffer);
    }
    let mut value: u32 = 0;
    let mut shift: u32 = 0;
    for (idx, &byte) in buf.iter().take(5).enumerate() {
        if idx == 4 && byte >= 0x10 {
            return Err(TransportError::InvalidVarint);
        }
        value |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok((value, idx + 1));
        }
        shift += 7;
    }
    if buf.len() >= 5 {
        Err(TransportError::InvalidVarint)
    } else {
        Err(TransportError::TruncatedFrameHeader)
    }
}

fn validate_frame_len(len: usize, max_frame_bytes: usize) -> Result<u32, TransportError> {
    if len > max_frame_bytes {
        return Err(TransportError::FrameTooLarge {
            size: len,
            max: max_frame_bytes,
        });
    }
    u32::try_from(len).map_err(|_| TransportError::FrameTooLarge {
        size: len,
        max: max_frame_bytes,
    })
}

/// Encode a raw byte payload with the selected length prefix, enforcing `max_frame_bytes`.
pub fn encode_frame_bytes(
    codec: FrameCodec,
    payload: &[u8],
    max_frame_bytes: usize,
) -> Result<Vec<u8>, TransportError> {
    let len = validate_frame_len(payload.len(), max_frame_bytes)?;
    let mut out = match codec {
        FrameCodec::BeU32 => {
            let mut buf = Vec::with_capacity(4 + payload.len());
            buf.extend_from_slice(&len.to_be_bytes());
            buf
        }
        FrameCodec::Varint32 => {
            let prefix = encode_varint32(len);
            let mut buf = Vec::with_capacity(prefix.len() + payload.len());
            buf.extend_from_slice(&prefix);
            buf
        }
    };
    out.extend_from_slice(payload);
    Ok(out)
}

/// Decode one length-prefixed frame from the start of `buf`, enforcing `max_frame_bytes`.
///
/// Returns `(payload_slice, total_bytes_consumed)`.
pub fn decode_frame_bytes(
    codec: FrameCodec,
    buf: &[u8],
    max_frame_bytes: usize,
) -> Result<(&[u8], usize), TransportError> {
    if buf.is_empty() {
        return Err(TransportError::EmptyFrameBuffer);
    }
    let (frame_len, header_len) = match codec {
        FrameCodec::BeU32 => {
            if buf.len() < 4 {
                return Err(TransportError::TruncatedFrameHeader);
            }
            let len = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
            (len, 4usize)
        }
        FrameCodec::Varint32 => {
            let (len, prefix_len) = decode_varint32(buf)?;
            (len as usize, prefix_len)
        }
    };
    if frame_len > max_frame_bytes {
        return Err(TransportError::FrameTooLarge {
            size: frame_len,
            max: max_frame_bytes,
        });
    }
    let rest = &buf[header_len..];
    if rest.len() < frame_len {
        return Err(TransportError::TruncatedFramePayload {
            expected: frame_len,
            actual: rest.len(),
        });
    }
    Ok((&rest[..frame_len], header_len + frame_len))
}

/// Encode a `prost::Message` into a bounded length-prefixed frame.
///
/// Rejects oversized messages before allocating the output buffer.
pub fn encode_proto_frame<M: Message>(
    codec: FrameCodec,
    msg: &M,
    max_frame_bytes: usize,
) -> Result<Vec<u8>, TransportError> {
    let encoded_len = msg.encoded_len();
    let len = validate_frame_len(encoded_len, max_frame_bytes)?;
    let mut out = match codec {
        FrameCodec::BeU32 => {
            let mut buf = Vec::with_capacity(4 + encoded_len);
            buf.extend_from_slice(&len.to_be_bytes());
            buf
        }
        FrameCodec::Varint32 => {
            let prefix = encode_varint32(len);
            let mut buf = Vec::with_capacity(prefix.len() + encoded_len);
            buf.extend_from_slice(&prefix);
            buf
        }
    };
    msg.encode(&mut out)
        .map_err(|e| TransportError::Io(std::io::Error::other(e.to_string())))?;
    Ok(out)
}

/// Decode a single bounded length-prefixed `prost::Message` from `buf`.
pub fn decode_proto_frame<M: Message + Default>(
    codec: FrameCodec,
    buf: &[u8],
    max_frame_bytes: usize,
) -> Result<M, TransportError> {
    let (payload, _) = decode_frame_bytes(codec, buf, max_frame_bytes)?;
    Ok(M::decode(payload)?)
}

/// Write a single bounded length-prefixed payload to a synchronous writer and flush it.
pub fn write_frame_sync<W: Write>(
    writer: &mut W,
    codec: FrameCodec,
    payload: &[u8],
    max_frame_bytes: usize,
) -> Result<(), TransportError> {
    let frame = encode_frame_bytes(codec, payload, max_frame_bytes)?;
    writer.write_all(&frame)?;
    writer.flush()?;
    Ok(())
}

/// Read one bounded length-prefixed payload from a synchronous reader.
///
/// Returns `Ok(None)` on a clean EOF at the frame boundary; returns [`TransportError::TruncatedFrameHeader`]
/// or [`TransportError::TruncatedFramePayload`] on mid-frame EOF. The frame length is validated
/// against `max_frame_bytes` before allocating the payload buffer.
pub fn read_frame_sync<R: Read>(
    reader: &mut R,
    codec: FrameCodec,
    max_frame_bytes: usize,
) -> Result<Option<Vec<u8>>, TransportError> {
    let Some(frame_len) = read_header_sync(reader, codec)? else {
        return Ok(None);
    };
    if frame_len > max_frame_bytes {
        return Err(TransportError::FrameTooLarge {
            size: frame_len,
            max: max_frame_bytes,
        });
    }
    let mut body = vec![0u8; frame_len];
    let mut read_so_far = 0usize;
    while read_so_far < frame_len {
        let n = reader.read(&mut body[read_so_far..])?;
        if n == 0 {
            return Err(TransportError::TruncatedFramePayload {
                expected: frame_len,
                actual: read_so_far,
            });
        }
        read_so_far += n;
    }
    Ok(Some(body))
}

fn read_header_sync<R: Read>(
    reader: &mut R,
    codec: FrameCodec,
) -> Result<Option<usize>, TransportError> {
    let mut first = [0u8; 1];
    if reader.read(&mut first)? == 0 {
        return Ok(None);
    }
    match codec {
        FrameCodec::BeU32 => {
            let mut rest = [0u8; 3];
            let mut got = 0usize;
            while got < 3 {
                let n = reader.read(&mut rest[got..])?;
                if n == 0 {
                    return Err(TransportError::TruncatedFrameHeader);
                }
                got += n;
            }
            let len = u32::from_be_bytes([first[0], rest[0], rest[1], rest[2]]) as usize;
            Ok(Some(len))
        }
        FrameCodec::Varint32 => {
            let mut header = [0u8; 5];
            header[0] = first[0];
            let mut len = 1usize;
            while header[len - 1] & 0x80 != 0 {
                if len == 5 {
                    return Err(TransportError::InvalidVarint);
                }
                let mut next = [0u8; 1];
                if reader.read(&mut next)? == 0 {
                    return Err(TransportError::TruncatedFrameHeader);
                }
                header[len] = next[0];
                len += 1;
            }
            let (val, _) = decode_varint32(&header[..len])?;
            Ok(Some(val as usize))
        }
    }
}

/// Write a single bounded length-prefixed payload to an async writer and flush it.
#[cfg(feature = "http")]
pub async fn write_frame_async<W: tokio::io::AsyncWrite + Unpin>(
    writer: &mut W,
    codec: FrameCodec,
    payload: &[u8],
    max_frame_bytes: usize,
) -> Result<(), TransportError> {
    use tokio::io::AsyncWriteExt;

    let frame = encode_frame_bytes(codec, payload, max_frame_bytes)?;
    writer.write_all(&frame).await?;
    writer.flush().await?;
    Ok(())
}

/// Read one bounded length-prefixed payload from an async reader.
///
/// Returns `Ok(None)` on a clean EOF at the frame boundary; returns [`TransportError::TruncatedFrameHeader`]
/// or [`TransportError::TruncatedFramePayload`] on mid-frame EOF. The frame length is validated
/// against `max_frame_bytes` before allocating the payload buffer.
#[cfg(feature = "http")]
pub async fn read_frame_async<R: tokio::io::AsyncRead + Unpin>(
    reader: &mut R,
    codec: FrameCodec,
    max_frame_bytes: usize,
) -> Result<Option<Vec<u8>>, TransportError> {
    use tokio::io::AsyncReadExt;

    let Some(frame_len) = read_header_async(reader, codec).await? else {
        return Ok(None);
    };
    if frame_len > max_frame_bytes {
        return Err(TransportError::FrameTooLarge {
            size: frame_len,
            max: max_frame_bytes,
        });
    }
    let mut body = vec![0u8; frame_len];
    let mut read_so_far = 0usize;
    while read_so_far < frame_len {
        let n = reader.read(&mut body[read_so_far..]).await?;
        if n == 0 {
            return Err(TransportError::TruncatedFramePayload {
                expected: frame_len,
                actual: read_so_far,
            });
        }
        read_so_far += n;
    }
    Ok(Some(body))
}

#[cfg(feature = "http")]
async fn read_header_async<R: tokio::io::AsyncRead + Unpin>(
    reader: &mut R,
    codec: FrameCodec,
) -> Result<Option<usize>, TransportError> {
    use tokio::io::AsyncReadExt;

    let mut first = [0u8; 1];
    if reader.read(&mut first).await? == 0 {
        return Ok(None);
    }
    match codec {
        FrameCodec::BeU32 => {
            let mut rest = [0u8; 3];
            let mut got = 0usize;
            while got < 3 {
                let n = reader.read(&mut rest[got..]).await?;
                if n == 0 {
                    return Err(TransportError::TruncatedFrameHeader);
                }
                got += n;
            }
            let len = u32::from_be_bytes([first[0], rest[0], rest[1], rest[2]]) as usize;
            Ok(Some(len))
        }
        FrameCodec::Varint32 => {
            let mut header = [0u8; 5];
            header[0] = first[0];
            let mut len = 1usize;
            while header[len - 1] & 0x80 != 0 {
                if len == 5 {
                    return Err(TransportError::InvalidVarint);
                }
                let mut next = [0u8; 1];
                if reader.read(&mut next).await? == 0 {
                    return Err(TransportError::TruncatedFrameHeader);
                }
                header[len] = next[0];
                len += 1;
            }
            let (val, _) = decode_varint32(&header[..len])?;
            Ok(Some(val as usize))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[derive(Clone, PartialEq, prost::Message)]
    struct SampleMsg {
        #[prost(string, tag = "1")]
        id: String,
        #[prost(uint64, tag = "2")]
        seq: u64,
    }

    #[test]
    fn round_trips_both_codecs_for_slice_and_proto() {
        let msg = SampleMsg {
            id: "alpha-1".to_string(),
            seq: 42,
        };
        for codec in [FrameCodec::BeU32, FrameCodec::Varint32] {
            let frame = encode_proto_frame(codec, &msg, 1024).unwrap();
            let decoded: SampleMsg = decode_proto_frame(codec, &frame, 1024).unwrap();
            assert_eq!(decoded, msg);

            let empty = encode_frame_bytes(codec, &[], 1024).unwrap();
            let (payload, consumed) = decode_frame_bytes(codec, &empty, 1024).unwrap();
            assert!(payload.is_empty());
            assert_eq!(consumed, empty.len());
        }
    }

    #[test]
    fn rejects_oversized_and_truncated_frames_for_both_codecs() {
        for codec in [FrameCodec::BeU32, FrameCodec::Varint32] {
            let err = encode_frame_bytes(codec, &[1u8; 17], 16).unwrap_err();
            assert!(matches!(
                err,
                TransportError::FrameTooLarge { size: 17, max: 16 }
            ));

            let valid = encode_frame_bytes(codec, &[9u8; 16], 16).unwrap();
            let err = decode_frame_bytes(codec, &valid, 15).unwrap_err();
            assert!(matches!(
                err,
                TransportError::FrameTooLarge { size: 16, max: 15 }
            ));

            assert!(matches!(
                decode_frame_bytes(codec, &[], 16),
                Err(TransportError::EmptyFrameBuffer)
            ));

            // Truncated payload
            let truncated = &valid[..valid.len() - 1];
            assert!(matches!(
                decode_frame_bytes(codec, truncated, 16),
                Err(TransportError::TruncatedFramePayload {
                    expected: 16,
                    actual: 15
                })
            ));
        }

        // Truncated BeU32 header
        assert!(matches!(
            decode_frame_bytes(FrameCodec::BeU32, &[0, 0, 1], 16),
            Err(TransportError::TruncatedFrameHeader)
        ));

        // Truncated Varint32 header (continuation bit set)
        assert!(matches!(
            decode_frame_bytes(FrameCodec::Varint32, &[0x80, 0x80], 16),
            Err(TransportError::TruncatedFrameHeader)
        ));

        // Overflowing 5th varint byte (>= 0x10) and 6-byte varint
        assert!(matches!(
            decode_varint32(&[0x80, 0x80, 0x80, 0x80, 0x10]),
            Err(TransportError::InvalidVarint)
        ));
        assert!(matches!(
            decode_varint32(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x01]),
            Err(TransportError::InvalidVarint)
        ));
        // Max u32 varint decodes cleanly
        let max_v = encode_varint32(u32::MAX);
        assert_eq!(decode_varint32(&max_v).unwrap(), (u32::MAX, 5));
    }

    #[test]
    fn sync_reader_handles_multi_frame_clean_eof_and_limits() {
        for codec in [FrameCodec::BeU32, FrameCodec::Varint32] {
            let mut wire = Vec::new();
            write_frame_sync(&mut wire, codec, b"first", 64).unwrap();
            write_frame_sync(&mut wire, codec, b"second-frame", 64).unwrap();

            let mut cur = Cursor::new(wire);
            assert_eq!(
                read_frame_sync(&mut cur, codec, 64).unwrap().unwrap(),
                b"first"
            );
            assert_eq!(
                read_frame_sync(&mut cur, codec, 64).unwrap().unwrap(),
                b"second-frame"
            );
            assert!(read_frame_sync(&mut cur, codec, 64).unwrap().is_none());

            // Oversized header rejected without attempting huge allocation
            let huge = match codec {
                FrameCodec::BeU32 => (100_000_000u32).to_be_bytes().to_vec(),
                FrameCodec::Varint32 => encode_varint32(100_000_000),
            };
            let mut cur = Cursor::new(huge);
            assert!(matches!(
                read_frame_sync(&mut cur, codec, 1024),
                Err(TransportError::FrameTooLarge {
                    size: 100_000_000,
                    max: 1024
                })
            ));
        }
    }

    #[cfg(feature = "http")]
    #[tokio::test]
    async fn async_reader_round_trips_and_rejects_oversized_or_truncated() {
        for codec in [FrameCodec::BeU32, FrameCodec::Varint32] {
            let mut wire = Vec::new();
            write_frame_async(&mut wire, codec, b"hello", 64)
                .await
                .unwrap();
            write_frame_async(&mut wire, codec, b"world", 64)
                .await
                .unwrap();

            let mut slice: &[u8] = &wire;
            assert_eq!(
                read_frame_async(&mut slice, codec, 64)
                    .await
                    .unwrap()
                    .unwrap(),
                b"hello"
            );
            assert_eq!(
                read_frame_async(&mut slice, codec, 64)
                    .await
                    .unwrap()
                    .unwrap(),
                b"world"
            );
            assert!(read_frame_async(&mut slice, codec, 64)
                .await
                .unwrap()
                .is_none());

            // Mid-body EOF
            let mut partial: &[u8] = &wire[..wire.len() - 2];
            let _ = read_frame_async(&mut partial, codec, 64).await.unwrap();
            assert!(matches!(
                read_frame_async(&mut partial, codec, 64).await,
                Err(TransportError::TruncatedFramePayload {
                    expected: 5,
                    actual: 3
                })
            ));
        }
    }
}
