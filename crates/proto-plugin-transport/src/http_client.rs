//! SSRF-hardened native HTTP Protobuf RPC client with DNS-rebinding defense.
//!
//! Security invariants enforced on every call:
//!
//! 1. **URL & literal-host validation** via [`validate_plugin_url`] (rejects credentials, query
//!    strings, fragments, trailing dots, metadata/internal domains, and disallowed literal IPs
//!    without echoing the raw URL).
//! 2. **DNS resolution & pinning against rebinding**: for domain-name URLs, resolves the host via
//!    `tokio::net::lookup_host`, validates **every** returned IP address against [`UrlPolicy`]
//!    (failing closed if any address is disallowed), and pins the validated `SocketAddr`s on the
//!    request client with [`reqwest::ClientBuilder::resolve_to_addrs`] (with `.no_proxy()`),
//!    closing the TOCTOU window between validation and TCP connect.
//! 3. **No redirects**: `reqwest::redirect::Policy::none()` plus explicit 3xx refusal.
//! 4. **Bounded response reads**: rejects oversized `Content-Length` headers before reading any
//!    body bytes and abandons streamed or gzip-inflated bodies at the first chunk exceeding
//!    `max_response_bytes`.
//! 5. **Bounded error previews**: non-success responses read at most `error_body_preview_bytes`
//!    (default 512 bytes) without draining the rest of the body.

use crate::error::TransportError;
use crate::url_guard::{validate_ip_against_policy, validate_plugin_url, UrlPolicy};
use crate::{CONTENT_TYPE_PROTOBUF, DEFAULT_ERROR_BODY_PREVIEW_BYTES, DEFAULT_MAX_RESPONSE_BYTES};
use prost::Message;
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, CONTENT_LENGTH, CONTENT_TYPE};
use std::net::SocketAddr;
use std::time::Duration;
use url::Host;

/// Default TCP connect timeout for HTTP Protobuf RPC requests.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Default end-to-end request timeout for HTTP Protobuf RPC requests.
pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Maximum configurable error-body preview size (4 KiB).
const MAX_ERROR_BODY_PREVIEW_BYTES: usize = 4096;

/// Configuration for [`HttpProtobufClient`].
#[derive(Debug, Clone)]
pub struct HttpClientConfig {
    /// Policy governing allowed schemes, literal hosts, and DNS-resolved IP addresses.
    pub url_policy: UrlPolicy,
    /// TCP connection timeout.
    pub connect_timeout: Duration,
    /// Total request timeout (including headers and body).
    pub timeout: Duration,
    /// Upper bound on decoded (post-gzip) response bytes (clamped to `1..=8 MiB`).
    pub max_response_bytes: usize,
    /// Maximum bytes read from non-success response bodies for error diagnostics.
    pub error_body_preview_bytes: usize,
    /// Optional `User-Agent` header value.
    pub user_agent: Option<String>,
}

impl Default for HttpClientConfig {
    fn default() -> Self {
        Self {
            url_policy: UrlPolicy::strict(),
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            timeout: DEFAULT_REQUEST_TIMEOUT,
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
            error_body_preview_bytes: DEFAULT_ERROR_BODY_PREVIEW_BYTES,
            user_agent: None,
        }
    }
}

impl HttpClientConfig {
    /// Set the URL and IP SSRF policy.
    #[must_use]
    pub fn with_url_policy(mut self, policy: UrlPolicy) -> Self {
        self.url_policy = policy;
        self
    }

    /// Set the TCP connect timeout.
    #[must_use]
    pub fn with_connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// Set the overall request timeout.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Tighten the decoded response body cap (clamped to `1..=`[`DEFAULT_MAX_RESPONSE_BYTES`]).
    #[must_use]
    pub fn with_max_response_bytes(mut self, limit: usize) -> Self {
        self.max_response_bytes = limit.clamp(1, DEFAULT_MAX_RESPONSE_BYTES);
        self
    }

    /// Set the error-body preview cap (clamped to `0..=4096`).
    #[must_use]
    pub fn with_error_body_preview_bytes(mut self, limit: usize) -> Self {
        self.error_body_preview_bytes = limit.min(MAX_ERROR_BODY_PREVIEW_BYTES);
        self
    }

    /// Set the `User-Agent` header sent on requests.
    #[must_use]
    pub fn with_user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = Some(user_agent.into());
        self
    }
}

/// Raw bounded HTTP response returned by [`HttpProtobufClient::post_bytes`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRpcResponse {
    /// HTTP status code (2xx, or non-408/429 4xx).
    pub status: u16,
    /// Decoded response body, guaranteed `<= max_response_bytes`.
    pub body: Vec<u8>,
}

/// Validate every resolved `SocketAddr` for `host` against `policy`, failing closed if the list is
/// empty or if **any** resolved IP is disallowed.
pub fn validate_resolved_addrs(
    host: &str,
    addrs: &[SocketAddr],
    policy: &UrlPolicy,
) -> Result<Vec<SocketAddr>, TransportError> {
    if addrs.is_empty() {
        return Err(TransportError::DnsResolutionFailed(format!(
            "DNS lookup for {host:?} returned no addresses"
        )));
    }
    let mut validated = Vec::with_capacity(addrs.len());
    for &addr in addrs {
        if let Err(reason) = validate_ip_against_policy(addr.ip(), policy) {
            return Err(TransportError::DisallowedResolvedIp {
                host: host.to_string(),
                ip: addr.ip(),
                reason,
            });
        }
        if !validated.contains(&addr) {
            validated.push(addr);
        }
    }
    Ok(validated)
}

/// Resolve `host:port` via `tokio::net::lookup_host` and validate every returned address against
/// `policy`.
pub async fn resolve_and_validate_host(
    host: &str,
    port: u16,
    policy: &UrlPolicy,
) -> Result<Vec<SocketAddr>, TransportError> {
    let resolved: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|e| TransportError::DnsResolutionFailed(format!("lookup for {host:?}: {e}")))?
        .collect();
    validate_resolved_addrs(host, &resolved, policy)
}

/// SSRF-hardened HTTP Protobuf RPC client (`POST`, `Content-Type: application/x-protobuf`).
#[derive(Debug, Clone)]
pub struct HttpProtobufClient {
    config: HttpClientConfig,
    literal_client: reqwest::Client,
}

impl HttpProtobufClient {
    /// Build a new [`HttpProtobufClient`] from `config`.
    pub fn new(mut config: HttpClientConfig) -> Result<Self, TransportError> {
        if config.connect_timeout.is_zero() || config.timeout.is_zero() {
            return Err(TransportError::ClientBuild(
                "connect_timeout and timeout must be non-zero".to_string(),
            ));
        }
        config.max_response_bytes = config
            .max_response_bytes
            .clamp(1, DEFAULT_MAX_RESPONSE_BYTES);
        config.error_body_preview_bytes = config
            .error_body_preview_bytes
            .min(MAX_ERROR_BODY_PREVIEW_BYTES);
        let literal_client = build_reqwest_client(&config, None)?;
        Ok(Self {
            config,
            literal_client,
        })
    }

    /// Access the effective client configuration.
    #[must_use]
    pub fn config(&self) -> &HttpClientConfig {
        &self.config
    }

    /// Return a copy of this client with a tightened response cap (never raised above 8 MiB).
    #[must_use]
    pub fn with_max_response_bytes(mut self, limit: usize) -> Self {
        self.config.max_response_bytes = limit.clamp(1, DEFAULT_MAX_RESPONSE_BYTES);
        self
    }

    /// `POST` a Protobuf request message to `url`, require a 2xx response, and decode `Resp`.
    ///
    /// Rejects 3xx redirects, caps non-2xx error bodies at `error_body_preview_bytes`, caps 2xx
    /// decoded response bodies at `max_response_bytes`, and pins DNS-resolved addresses via
    /// `reqwest::ClientBuilder::resolve_to_addrs`.
    pub async fn post_proto<Req, Resp>(
        &self,
        url: &str,
        req: &Req,
        extra_headers: Option<&HeaderMap>,
    ) -> Result<Resp, TransportError>
    where
        Req: Message,
        Resp: Message + Default,
    {
        let resp = self
            .send_protobuf_post(url, req.encode_to_vec(), extra_headers)
            .await?;
        let status = resp.status();
        if status.is_redirection() {
            return Err(TransportError::RedirectNotAllowed {
                status: status.as_u16(),
            });
        }
        if !status.is_success() {
            let body_preview = read_error_preview(resp, self.config.error_body_preview_bytes).await;
            return Err(TransportError::HttpStatus {
                status: status.as_u16(),
                body_preview,
            });
        }
        let bytes = read_capped_body(resp, self.config.max_response_bytes).await?;
        Ok(Resp::decode(bytes.as_slice())?)
    }

    /// `POST` raw Protobuf bytes to `url` and return the bounded response body for 2xx and
    /// structured 4xx responses (while rejecting 3xx redirects and returning truncated
    /// [`TransportError::HttpStatus`] previews on `408`, `429`, and `5xx`).
    pub async fn post_bytes(
        &self,
        url: &str,
        body: Vec<u8>,
        extra_headers: Option<&HeaderMap>,
    ) -> Result<HttpRpcResponse, TransportError> {
        let resp = self.send_protobuf_post(url, body, extra_headers).await?;
        let status = resp.status();
        if status.is_redirection() {
            return Err(TransportError::RedirectNotAllowed {
                status: status.as_u16(),
            });
        }
        if status.as_u16() == 408 || status.as_u16() == 429 || status.is_server_error() {
            let body_preview = read_error_preview(resp, self.config.error_body_preview_bytes).await;
            return Err(TransportError::HttpStatus {
                status: status.as_u16(),
                body_preview,
            });
        }
        let bytes = read_capped_body(resp, self.config.max_response_bytes).await?;
        Ok(HttpRpcResponse {
            status: status.as_u16(),
            body: bytes,
        })
    }

    async fn send_protobuf_post(
        &self,
        url: &str,
        body: Vec<u8>,
        extra_headers: Option<&HeaderMap>,
    ) -> Result<reqwest::Response, TransportError> {
        let parsed = validate_plugin_url(url, &self.config.url_policy)?;

        let pinned_client;
        let client = match parsed.host() {
            Some(Host::Domain(domain)) => {
                let port = parsed.port_or_known_default().unwrap_or(443);
                let addrs =
                    resolve_and_validate_host(domain, port, &self.config.url_policy).await?;
                pinned_client = build_reqwest_client(&self.config, Some((domain, &addrs)))?;
                &pinned_client
            }
            Some(Host::Ipv4(_) | Host::Ipv6(_)) => &self.literal_client,
            None => {
                return Err(TransportError::InvalidUrl("URL missing host".to_string()));
            }
        };

        if let Some(extra) = extra_headers {
            for name in extra.keys() {
                if is_forbidden_request_header(name.as_str()) {
                    return Err(TransportError::HttpTransport(format!(
                        "refusing forbidden request header {name}"
                    )));
                }
            }
        }
        let mut headers = extra_headers.cloned().unwrap_or_default();
        headers
            .entry(CONTENT_TYPE)
            .or_insert_with(|| HeaderValue::from_static(CONTENT_TYPE_PROTOBUF));
        headers
            .entry(ACCEPT)
            .or_insert_with(|| HeaderValue::from_static(CONTENT_TYPE_PROTOBUF));

        client
            .post(parsed)
            .headers(headers)
            .body(body)
            .send()
            .await
            .map_err(|e| TransportError::HttpTransport(e.without_url().to_string()))
    }
}

fn is_forbidden_request_header(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "host"
            | "content-length"
            | "transfer-encoding"
            | "connection"
            | "keep-alive"
            | "proxy-authenticate"
            | "proxy-authorization"
            | "te"
            | "trailer"
            | "upgrade"
    )
}

fn build_reqwest_client(
    config: &HttpClientConfig,
    pinned_dns: Option<(&str, &[SocketAddr])>,
) -> Result<reqwest::Client, TransportError> {
    let mut builder = reqwest::Client::builder()
        .connect_timeout(config.connect_timeout)
        .timeout(config.timeout)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy();
    if let Some(ref ua) = config.user_agent {
        builder = builder.user_agent(ua.clone());
    }
    if let Some((domain, addrs)) = pinned_dns {
        builder = builder.resolve_to_addrs(domain, addrs);
    }
    builder
        .build()
        .map_err(|e| TransportError::ClientBuild(e.to_string()))
}

fn declared_content_length(resp: &reqwest::Response) -> Option<u64> {
    resp.headers()
        .get(CONTENT_LENGTH)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

async fn read_capped_body(
    mut resp: reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, TransportError> {
    if declared_content_length(&resp).is_some_and(|len| len > limit as u64) {
        return Err(TransportError::ResponseTooLarge { limit });
    }
    let mut body = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| TransportError::HttpTransport(e.without_url().to_string()))?
    {
        if chunk.len() > limit - body.len() {
            return Err(TransportError::ResponseTooLarge { limit });
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

async fn read_error_preview(mut resp: reqwest::Response, preview_limit: usize) -> Vec<u8> {
    let mut preview = Vec::new();
    while preview.len() < preview_limit {
        match resp.chunk().await {
            Ok(Some(chunk)) => {
                let take = chunk.len().min(preview_limit - preview.len());
                preview.extend_from_slice(&chunk[..take]);
            }
            Ok(None) | Err(_) => break,
        }
    }
    preview
}
