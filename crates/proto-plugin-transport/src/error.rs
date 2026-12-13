//! Typed errors for Protobuf framing, URL/IP SSRF validation, and HTTP RPC transport.

use std::net::IpAddr;
use thiserror::Error;

/// Errors returned by framing, URL/IP validation, and HTTP Protobuf RPC operations.
///
/// Security invariant: URL validation errors never echo the raw input URL, so credentials
/// embedded in a malformed URL are never leaked into logs or error chains.
#[derive(Debug, Error)]
pub enum TransportError {
    /// A frame payload or declared frame length exceeded the configured maximum.
    #[error("protobuf frame length {size} exceeds max {max} bytes")]
    FrameTooLarge { size: usize, max: usize },

    /// Attempted to decode a length-prefixed frame from an empty byte slice.
    #[error("empty length-delimited protobuf buffer")]
    EmptyFrameBuffer,

    /// Input ended before the length prefix could be read completely.
    #[error("truncated protobuf frame length header")]
    TruncatedFrameHeader,

    /// Input ended before the declared payload length was available.
    #[error("truncated protobuf frame payload (expected {expected} bytes, got {actual})")]
    TruncatedFramePayload { expected: usize, actual: usize },

    /// A `varint32` length prefix was malformed or overflowed `u32`.
    #[error("invalid or overflowing varint32 frame length prefix")]
    InvalidVarint,

    /// Protobuf wire decoding failed.
    #[error("protobuf decode failed: {0}")]
    ProtobufDecode(#[from] prost::DecodeError),

    /// An underlying I/O error occurred while reading or writing a frame.
    #[error("frame I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// The supplied URL failed syntax, scheme, credential, query/fragment, or structure checks.
    #[error("invalid plugin URL: {0}")]
    InvalidUrl(String),

    /// The literal host in the URL is forbidden by the configured [`crate::UrlPolicy`].
    #[error("disallowed plugin host: {0}")]
    DisallowedHost(String),

    /// DNS lookup failed or returned no socket addresses.
    #[error("DNS resolution failed: {0}")]
    DnsResolutionFailed(String),

    /// DNS resolution returned an IP address forbidden by the configured [`crate::UrlPolicy`].
    #[error("host {host:?} resolved to disallowed IP {ip} ({reason})")]
    DisallowedResolvedIp {
        host: String,
        ip: IpAddr,
        reason: &'static str,
    },

    /// The remote endpoint answered with a 3xx redirect, which is never followed.
    #[error("HTTP Protobuf RPC returned redirect {status}; redirects are never followed")]
    RedirectNotAllowed { status: u16 },

    /// The decoded response body exceeded the configured maximum byte cap.
    #[error("HTTP Protobuf RPC response exceeded {limit} byte limit")]
    ResponseTooLarge { limit: usize },

    /// The remote endpoint answered with a non-success HTTP status code.
    #[error("HTTP Protobuf RPC returned status {status}")]
    HttpStatus { status: u16, body_preview: Vec<u8> },

    /// Constructing the underlying HTTP client failed.
    #[error("failed building HTTP Protobuf client: {0}")]
    ClientBuild(String),

    /// A network or protocol error occurred while sending the request or reading the response.
    #[error("HTTP Protobuf transport error: {0}")]
    HttpTransport(String),
}

impl TransportError {
    /// UTF-8 lossy view of `body_preview` when this error is [`TransportError::HttpStatus`].
    #[must_use]
    pub fn status_body_preview_lossy(&self) -> Option<std::borrow::Cow<'_, str>> {
        match self {
            Self::HttpStatus { body_preview, .. } => Some(String::from_utf8_lossy(body_preview)),
            _ => None,
        }
    }
}
