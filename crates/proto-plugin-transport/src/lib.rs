//! Shared Protobuf plugin transport primitives:
//!
//! * **WASM-safe core** (`--no-default-features`):
//!   - Bounded length-prefixed framing for both big-endian `u32` (`be_u32`) and Protobuf
//!     `varint32` codecs (`framing`).
//!   - URL and IP SSRF policy guards rejecting credentials, query strings, fragments,
//!     link-local/metadata/non-global IPv4 and IPv6 addresses, and IPv4-in-IPv6 encodings
//!     (`url_guard`).
//! * **Native HTTP transport** (`http` feature, enabled by default):
//!   - SSRF-hardened HTTP Protobuf RPC client with DNS resolution via `tokio::net::lookup_host`,
//!     strict IP policy validation, `reqwest::ClientBuilder::resolve_to_addrs` pinning against
//!     DNS rebinding, disabled redirects, streaming + gzip-decoded response caps, and bounded
//!     error-body previews (`http_client`).
//!   - Async `tokio::io` bounded frame reader and writer helpers.

pub mod error;
pub mod framing;
#[cfg(feature = "http")]
pub mod http_client;
pub mod url_guard;

/// Canonical HTTP MIME type for binary Protobuf RPC requests and responses.
pub const CONTENT_TYPE_PROTOBUF: &str = "application/x-protobuf";

/// Default and hard upper bound on a single framed message or decoded HTTP response (8 MiB).
pub const DEFAULT_MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

/// Default maximum length-prefixed frame size (8 MiB).
pub const DEFAULT_MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

/// Default maximum number of bytes read from a non-success HTTP response body for error messages.
pub const DEFAULT_ERROR_BODY_PREVIEW_BYTES: usize = 512;

pub use error::TransportError;
pub use framing::{
    decode_frame_bytes, decode_proto_frame, decode_varint32, encode_frame_bytes,
    encode_proto_frame, encode_varint32, read_frame_sync, write_frame_sync, FrameCodec,
};
#[cfg(feature = "http")]
pub use framing::{read_frame_async, write_frame_async};
#[cfg(feature = "http")]
pub use http_client::{
    resolve_and_validate_host, validate_resolved_addrs, HttpClientConfig, HttpProtobufClient,
    HttpRpcResponse,
};
#[cfg(feature = "http")]
pub use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
pub use url_guard::{
    classify_non_global_ip, is_loopback_host, is_metadata_domain, is_non_global_ip,
    validate_ip_against_policy, validate_plugin_url, NonGlobalIpReason, UrlPolicy,
};
