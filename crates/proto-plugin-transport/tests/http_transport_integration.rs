//! Real loopback-socket and DNS-resolution integration tests for `proto-plugin-transport`.
#![cfg(feature = "http")]

use prost::Message;
use proto_plugin_transport::{
    resolve_and_validate_host, validate_plugin_url, validate_resolved_addrs, HeaderMap,
    HeaderValue, HttpClientConfig, HttpProtobufClient, TransportError, UrlPolicy,
    CONTENT_TYPE_PROTOBUF, DEFAULT_ERROR_BODY_PREVIEW_BYTES, DEFAULT_MAX_RESPONSE_BYTES,
};
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

#[derive(Clone, PartialEq, Message)]
struct EchoRequest {
    #[prost(string, tag = "1")]
    message: String,
    #[prost(uint64, tag = "2")]
    nonce: u64,
}

#[derive(Clone, PartialEq, Message)]
struct EchoResponse {
    #[prost(string, tag = "1")]
    echoed: String,
    #[prost(uint64, tag = "2")]
    nonce: u64,
}

fn sample_response_bytes() -> Vec<u8> {
    EchoResponse {
        echoed: "proto-plugin-ok".to_string(),
        nonce: 77,
    }
    .encode_to_vec()
}

fn gzip(plain: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    encoder.write_all(plain).unwrap();
    encoder.finish().unwrap()
}

/// Read one HTTP/1.1 request (headers + `Content-Length` body) off a real TCP socket.
async fn read_http_request(stream: &mut TcpStream) -> (String, Vec<u8>) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
        let n = stream.read(&mut chunk).await.expect("read request head");
        if n == 0 {
            return (String::new(), Vec::new());
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let content_length = head
        .lines()
        .find_map(|line| {
            let (key, value) = line.split_once(':')?;
            if key.eq_ignore_ascii_case("content-length") {
                value.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);
    while buf.len() < header_end + content_length {
        let n = stream.read(&mut chunk).await.expect("read request body");
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let body = buf[header_end..(header_end + content_length).min(buf.len())].to_vec();
    (head, body)
}

#[derive(Clone, Copy, Debug)]
enum Framing {
    ContentLength,
    Chunked,
    GzipContentLength,
}

async fn serve_body(
    status_line: &'static str,
    body: Vec<u8>,
    framing: Framing,
) -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let _ = read_http_request(&mut stream).await;
            let framing_headers = match framing {
                Framing::ContentLength => format!("Content-Length: {}\r\n", body.len()),
                Framing::Chunked => "Transfer-Encoding: chunked\r\n".to_string(),
                Framing::GzipContentLength => format!(
                    "Content-Encoding: gzip\r\nContent-Length: {}\r\n",
                    body.len()
                ),
            };
            let mut response = format!(
                "{status_line}\r\nContent-Type: {CONTENT_TYPE_PROTOBUF}\r\n{framing_headers}Connection: close\r\n\r\n"
            )
            .into_bytes();
            if matches!(framing, Framing::Chunked) {
                response.extend_from_slice(format!("{:x}\r\n", body.len()).as_bytes());
                response.extend_from_slice(&body);
                response.extend_from_slice(b"\r\n0\r\n\r\n");
            } else {
                response.extend_from_slice(&body);
            }
            let _ = stream.write_all(&response).await;
            let _ = stream.shutdown().await;
        }
    });
    (addr, task)
}

const STREAM_TOTAL_BYTES: usize = 256 * 1024 * 1024;
const STREAM_ABANDONED_BELOW_BYTES: usize = 64 * 1024 * 1024;

async fn serve_streaming_body(status_line: &'static str) -> (SocketAddr, JoinHandle<usize>) {
    const CHUNK_BYTES: usize = 64 * 1024;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept streaming client");
        let _ = read_http_request(&mut stream).await;
        let head = format!(
            "{status_line}\r\nContent-Type: {CONTENT_TYPE_PROTOBUF}\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
        );
        if stream.write_all(head.as_bytes()).await.is_err() {
            return 0;
        }
        let mut frame = format!("{CHUNK_BYTES:x}\r\n").into_bytes();
        frame.extend_from_slice(&vec![b'E'; CHUNK_BYTES]);
        frame.extend_from_slice(b"\r\n");
        let mut written = 0usize;
        while written < STREAM_TOTAL_BYTES {
            if stream.write_all(&frame).await.is_err() {
                return written;
            }
            written += CHUNK_BYTES;
        }
        let _ = stream.write_all(b"0\r\n\r\n").await;
        let _ = stream.shutdown().await;
        written
    });
    (addr, task)
}

fn loopback_client() -> HttpProtobufClient {
    HttpProtobufClient::new(
        HttpClientConfig::default().with_url_policy(UrlPolicy::allow_loopback_http()),
    )
    .unwrap()
}

#[tokio::test]
async fn allowlisted_loopback_round_trip_over_localhost_exercises_dns_pinning_and_headers() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (head, body) = read_http_request(&mut stream).await;
        assert!(
            head.to_ascii_lowercase()
                .contains("authorization: bearer canary-token-123"),
            "missing custom authorization header: {head}"
        );
        assert!(
            head.to_ascii_lowercase()
                .contains(&format!("content-type: {CONTENT_TYPE_PROTOBUF}")),
            "missing protobuf content-type: {head}"
        );
        let req = EchoRequest::decode(body.as_slice()).unwrap();
        let resp_bytes = EchoResponse {
            echoed: format!("echo:{}", req.message),
            nonce: req.nonce + 1,
        }
        .encode_to_vec();
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {CONTENT_TYPE_PROTOBUF}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            resp_bytes.len()
        );
        stream.write_all(reply.as_bytes()).await.unwrap();
        stream.write_all(&resp_bytes).await.unwrap();
        let _ = stream.shutdown().await;
    });

    let mut headers = HeaderMap::new();
    headers.insert(
        "authorization",
        HeaderValue::from_static("Bearer canary-token-123"),
    );

    // Using `localhost` (a domain name) exercises real `tokio::net::lookup_host` +
    // `reqwest::ClientBuilder::resolve_to_addrs` pinning.
    let url = format!("http://localhost:{}/rpc/echo", addr.port());
    let req = EchoRequest {
        message: "hello".to_string(),
        nonce: 9,
    };

    // Strict default client must reject localhost before opening any socket.
    let strict_client = HttpProtobufClient::new(HttpClientConfig::default()).unwrap();
    assert!(matches!(
        strict_client
            .post_proto::<EchoRequest, EchoResponse>(&url, &req, Some(&headers))
            .await,
        Err(TransportError::DisallowedHost(_))
    ));

    // Loopback-allowlisted client completes the pinned round-trip.
    let resp: EchoResponse = loopback_client()
        .post_proto(&url, &req, Some(&headers))
        .await
        .unwrap();
    assert_eq!(resp.echoed, "echo:hello");
    assert_eq!(resp.nonce, 10);

    server.await.unwrap();
}

#[tokio::test]
async fn dns_resolution_rejects_loopback_and_non_global_ips_fail_closed() {
    // Real OS DNS lookup for `localhost` resolves to 127.0.0.1 / ::1 and must be rejected
    // under strict policy.
    let err = resolve_and_validate_host("localhost", 443, &UrlPolicy::strict())
        .await
        .expect_err("strict policy must reject DNS resolution to loopback");
    assert!(
        matches!(err, TransportError::DisallowedResolvedIp { .. }),
        "unexpected error: {err}"
    );

    // Mixed resolution containing one global IP and one disallowed IP must fail closed.
    let global = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 443);
    for bad_ip in [
        IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
        IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5)),
        IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1)),
        IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)),
        IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1)),
        IpAddr::V6(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xa9fe, 0xa9fe)),
        IpAddr::V6(Ipv6Addr::new(0x0064, 0xff9b, 0, 0, 0, 0, 0xa9fe, 0xa9fe)),
    ] {
        let addrs = [global, SocketAddr::new(bad_ip, 443)];
        assert!(
            matches!(
                validate_resolved_addrs("plugin.example.com", &addrs, &UrlPolicy::strict()),
                Err(TransportError::DisallowedResolvedIp { ip, .. }) if ip == bad_ip
            ),
            "mixed resolution containing {bad_ip} must fail closed"
        );
    }

    // Explicit split-horizon allowlist permits a pinned private IP while still blocking metadata.
    let split_horizon = UrlPolicy::strict().with_allow_private_ips(true);
    let priv_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5)), 443);
    assert_eq!(
        validate_resolved_addrs("internal.example.com", &[priv_addr], &split_horizon).unwrap(),
        vec![priv_addr]
    );
    let meta_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)), 443);
    assert!(validate_resolved_addrs("internal.example.com", &[meta_addr], &split_horizon).is_err());
}

#[tokio::test]
async fn redirect_responses_are_rejected_and_never_followed() {
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let target_addr = target.local_addr().unwrap();
    let target_hits = Arc::new(AtomicUsize::new(0));
    let hits = Arc::clone(&target_hits);
    let target_task = tokio::spawn(async move {
        while let Ok((mut stream, _)) = target.accept().await {
            hits.fetch_add(1, Ordering::SeqCst);
            let _ = read_http_request(&mut stream).await;
            let body = sample_response_bytes();
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {CONTENT_TYPE_PROTOBUF}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes()).await;
            let _ = stream.write_all(&body).await;
            let _ = stream.shutdown().await;
        }
    });

    let redirector = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let redirector_addr = redirector.local_addr().unwrap();
    let redirector_task = tokio::spawn(async move {
        while let Ok((mut stream, _)) = redirector.accept().await {
            let _ = read_http_request(&mut stream).await;
            let head = format!(
                "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{target_addr}/rpc\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes()).await;
            let _ = stream.shutdown().await;
        }
    });

    let err = loopback_client()
        .post_proto::<EchoRequest, EchoResponse>(
            &format!("http://{redirector_addr}/rpc"),
            &EchoRequest {
                message: "probe".to_string(),
                nonce: 1,
            },
            None,
        )
        .await
        .expect_err("redirect must be rejected");
    assert!(
        matches!(err, TransportError::RedirectNotAllowed { status: 307 }),
        "unexpected error: {err}"
    );
    assert_eq!(
        target_hits.load(Ordering::SeqCst),
        0,
        "redirect target must never be contacted"
    );

    redirector_task.abort();
    target_task.abort();
}

#[tokio::test]
async fn response_cap_enforces_exact_boundary_streaming_and_gzip_bomb() {
    let body = sample_response_bytes();
    let exact = body.len();
    let req = EchoRequest {
        message: "cap".to_string(),
        nonce: 2,
    };

    for framing in [Framing::ContentLength, Framing::Chunked] {
        let (addr, server) = serve_body("HTTP/1.1 200 OK", body.clone(), framing).await;
        let url = format!("http://{addr}/rpc");

        let ok_resp: EchoResponse = loopback_client()
            .with_max_response_bytes(exact)
            .post_proto(&url, &req, None)
            .await
            .unwrap();
        assert_eq!(ok_resp.nonce, 77);

        let err = loopback_client()
            .with_max_response_bytes(exact - 1)
            .post_proto::<EchoRequest, EchoResponse>(&url, &req, None)
            .await
            .expect_err("body one byte over cap must fail");
        assert!(matches!(
            err,
            TransportError::ResponseTooLarge { limit } if limit == exact - 1
        ));

        server.abort();
    }

    // Gzip control: valid compressed response decodes cleanly.
    let (addr, server) =
        serve_body("HTTP/1.1 200 OK", gzip(&body), Framing::GzipContentLength).await;
    let decoded: EchoResponse = loopback_client()
        .post_proto(&format!("http://{addr}/rpc"), &req, None)
        .await
        .unwrap();
    assert_eq!(decoded.echoed, "proto-plugin-ok");
    server.abort();

    // Gzip bomb: small wire payload inflating past 8 MiB must be rejected on decoded bytes.
    let bomb = gzip(&vec![0u8; DEFAULT_MAX_RESPONSE_BYTES + 1]);
    assert!(bomb.len() < 64 * 1024);
    let (addr, server) = serve_body("HTTP/1.1 200 OK", bomb, Framing::GzipContentLength).await;
    let err = loopback_client()
        .post_proto::<EchoRequest, EchoResponse>(&format!("http://{addr}/rpc"), &req, None)
        .await
        .expect_err("gzip bomb must be rejected");
    assert!(matches!(
        err,
        TransportError::ResponseTooLarge {
            limit: DEFAULT_MAX_RESPONSE_BYTES
        }
    ));
    server.abort();
}

#[tokio::test]
async fn oversized_declared_content_length_fails_fast_without_waiting() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let _ = read_http_request(&mut stream).await;
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {CONTENT_TYPE_PROTOBUF}\r\nContent-Length: {}\r\n\r\n",
                DEFAULT_MAX_RESPONSE_BYTES + 1
            );
            let _ = stream.write_all(head.as_bytes()).await;
            let _ = stream.write_all(&[0u8; 1024]).await;
            tokio::time::sleep(Duration::from_secs(20)).await;
        }
    });

    let started = Instant::now();
    let err = tokio::time::timeout(
        Duration::from_secs(10),
        loopback_client().post_proto::<EchoRequest, EchoResponse>(
            &format!("http://{addr}/rpc"),
            &EchoRequest {
                message: "fast-fail".to_string(),
                nonce: 3,
            },
            None,
        ),
    )
    .await
    .expect("oversized Content-Length must fail fast")
    .expect_err("oversized Content-Length must be rejected");
    assert!(matches!(
        err,
        TransportError::ResponseTooLarge {
            limit: DEFAULT_MAX_RESPONSE_BYTES
        }
    ));
    assert!(started.elapsed() < Duration::from_secs(10));

    server.abort();
}

#[tokio::test]
async fn unbounded_stream_and_error_body_are_capped_and_abandoned() {
    // Unbounded 200 chunked stream abandoned at 64 KiB cap.
    let (addr, server) = serve_streaming_body("HTTP/1.1 200 OK").await;
    let client = loopback_client().with_max_response_bytes(64 * 1024);
    let err = tokio::time::timeout(
        Duration::from_secs(20),
        client.post_proto::<EchoRequest, EchoResponse>(
            &format!("http://{addr}/rpc"),
            &EchoRequest {
                message: "stream".to_string(),
                nonce: 4,
            },
            None,
        ),
    )
    .await
    .expect("oversized stream must fail fast")
    .expect_err("oversized stream must be rejected");
    assert!(matches!(
        err,
        TransportError::ResponseTooLarge { limit: 65536 }
    ));
    drop(client);
    let written = tokio::time::timeout(Duration::from_secs(20), server)
        .await
        .expect("server must observe closed socket")
        .unwrap();
    assert!(
        written < STREAM_ABANDONED_BELOW_BYTES,
        "client drained too much of 200 stream: {written} bytes"
    );

    // Unbounded 500 error body truncated to 512 bytes and abandoned.
    let (addr, server) = serve_streaming_body("HTTP/1.1 500 Internal Server Error").await;
    let client = loopback_client();
    let err = tokio::time::timeout(
        Duration::from_secs(20),
        client.post_proto::<EchoRequest, EchoResponse>(
            &format!("http://{addr}/rpc"),
            &EchoRequest {
                message: "err".to_string(),
                nonce: 5,
            },
            None,
        ),
    )
    .await
    .expect("500 response must return without draining")
    .expect_err("500 must fail");
    match err {
        TransportError::HttpStatus {
            status,
            body_preview,
        } => {
            assert_eq!(status, 500);
            assert_eq!(body_preview.len(), DEFAULT_ERROR_BODY_PREVIEW_BYTES);
        }
        other => panic!("unexpected error: {other}"),
    }
    drop(client);
    let written = tokio::time::timeout(Duration::from_secs(20), server)
        .await
        .expect("server must observe closed socket")
        .unwrap();
    assert!(
        written < STREAM_ABANDONED_BELOW_BYTES,
        "client drained too much of 500 stream: {written} bytes"
    );
}

#[tokio::test]
async fn post_bytes_preserves_structured_4xx_protobuf_while_capping_5xx() {
    let body = sample_response_bytes();
    let (addr, server) = serve_body(
        "HTTP/1.1 400 Bad Request",
        body.clone(),
        Framing::ContentLength,
    )
    .await;
    let resp = loopback_client()
        .post_bytes(&format!("http://{addr}/rpc"), Vec::new(), None)
        .await
        .unwrap();
    assert_eq!(resp.status, 400);
    assert_eq!(resp.body, body);
    server.abort();
}

#[test]
fn non_echoing_url_error_never_leaks_credentials() {
    let err = validate_plugin_url(
        "https://user:super-secret-canary@bad host.example.com/rpc",
        &UrlPolicy::strict(),
    )
    .expect_err("malformed URL must fail");
    assert!(!err.to_string().contains("super-secret-canary"));
}
