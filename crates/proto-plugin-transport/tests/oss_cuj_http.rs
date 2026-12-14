//! Real loopback HTTP/1.1, DNS-pinning, timeout, cancellation, and async-framing CUJ tests.
#![cfg(feature = "http")]

use flate2::write::GzEncoder;
use flate2::Compression;
use prost::Message;
use proto_plugin_transport::{
    read_frame_async, resolve_and_validate_host, validate_resolved_addrs, write_frame_async,
    FrameCodec, HeaderMap, HeaderValue, HttpClientConfig, HttpProtobufClient, TransportError,
    UrlPolicy, CONTENT_TYPE_PROTOBUF,
};
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Clone, PartialEq, Message)]
struct WirePing {
    #[prost(string, tag = "1")]
    label: String,
    #[prost(uint32, tag = "2")]
    code: u32,
}

async fn spawn_one_shot_server<F, Fut>(handler: F) -> (SocketAddr, tokio::task::JoinHandle<()>)
where
    F: FnOnce(tokio::net::TcpStream) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .expect("bind loopback listener");
    let addr = listener.local_addr().expect("local addr");
    let handle = tokio::spawn(async move {
        if let Ok((stream, _)) = listener.accept().await {
            handler(stream).await;
        }
    });
    (addr, handle)
}

async fn read_http_head_and_body(stream: &mut tokio::net::TcpStream) -> (String, Vec<u8>) {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    let header_end = loop {
        let n = stream.read(&mut chunk).await.expect("read request");
        assert!(n > 0, "unexpected EOF before HTTP headers completed");
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };
    let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let content_len = head
        .lines()
        .find_map(|line| {
            let (k, v) = line.split_once(':')?;
            k.eq_ignore_ascii_case("content-length")
                .then(|| v.trim().parse::<usize>().ok())
                .flatten()
        })
        .unwrap_or(0);
    while buf.len() < header_end + content_len {
        let n = stream.read(&mut chunk).await.expect("read body");
        assert!(n > 0, "unexpected EOF reading body");
        buf.extend_from_slice(&chunk[..n]);
    }
    let body = buf[header_end..header_end + content_len].to_vec();
    (head, body)
}

#[tokio::test]
async fn zero_timeouts_fail_closed_and_forbidden_headers_are_rejected() {
    let zero_connect = HttpClientConfig::default().with_connect_timeout(Duration::ZERO);
    assert!(matches!(
        HttpProtobufClient::new(zero_connect),
        Err(TransportError::ClientBuild(_))
    ));

    let zero_timeout = HttpClientConfig::default().with_timeout(Duration::ZERO);
    assert!(matches!(
        HttpProtobufClient::new(zero_timeout),
        Err(TransportError::ClientBuild(_))
    ));

    let client = HttpProtobufClient::new(
        HttpClientConfig::default()
            .with_url_policy(UrlPolicy::allow_loopback_http())
            .with_user_agent("quantvibe-cuj-test/1.0"),
    )
    .expect("valid client");

    for forbidden in [
        "host",
        "content-length",
        "transfer-encoding",
        "connection",
        "upgrade",
        "te",
    ] {
        let mut headers = HeaderMap::new();
        headers.insert(
            forbidden
                .parse::<proto_plugin_transport::HeaderName>()
                .expect("header name"),
            HeaderValue::from_static("spoofed"),
        );
        let err = client
            .post_bytes("http://127.0.0.1:9/rpc", vec![1, 2], Some(&headers))
            .await
            .expect_err("forbidden header must fail before I/O");
        assert!(matches!(err, TransportError::HttpTransport(_)), "{err:?}");
    }
}

#[tokio::test]
async fn headers_user_agent_and_post_bytes_408_429_vs_400_behavior() {
    let (addr, server) = spawn_one_shot_server(|mut stream| async move {
        let (head, body) = read_http_head_and_body(&mut stream).await;
        let lower = head.to_ascii_lowercase();
        assert!(lower.contains(&format!("content-type: {CONTENT_TYPE_PROTOBUF}")));
        assert!(lower.contains(&format!("accept: {CONTENT_TYPE_PROTOBUF}")));
        assert!(lower.contains("user-agent: quantvibe-cuj-agent/2.0"));
        assert!(lower.contains("x-trace-id: trace-007"));
        let req = WirePing::decode(body.as_slice()).expect("valid WirePing");
        assert_eq!(req.label, "header-check");

        let mut resp = Vec::new();
        WirePing {
            label: "ack".to_string(),
            code: 200,
        }
        .encode(&mut resp)
        .expect("encode");
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {CONTENT_TYPE_PROTOBUF}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            resp.len()
        );
        stream.write_all(reply.as_bytes()).await.expect("write head");
        stream.write_all(&resp).await.expect("write body");
    })
    .await;

    let client = HttpProtobufClient::new(
        HttpClientConfig::default()
            .with_url_policy(UrlPolicy::allow_loopback_http())
            .with_user_agent("quantvibe-cuj-agent/2.0")
            .with_error_body_preview_bytes(64),
    )
    .expect("client");

    let mut headers = HeaderMap::new();
    headers.insert("x-trace-id", HeaderValue::from_static("trace-007"));
    let resp: WirePing = client
        .post_proto(
            &format!("http://{addr}/rpc"),
            &WirePing {
                label: "header-check".to_string(),
                code: 7,
            },
            Some(&headers),
        )
        .await
        .expect("200 OK");
    assert_eq!(resp.label, "ack");
    server.await.expect("server");

    // 429 and 408 must return HttpStatus (not Ok) even in post_bytes, with bounded preview.
    for status_line in [
        "429 Too Many Requests",
        "408 Request Timeout",
        "503 Service Unavailable",
    ] {
        let long_err = "E".repeat(256);
        let (err_addr, err_srv) = spawn_one_shot_server(move |mut stream| async move {
            let _ = read_http_head_and_body(&mut stream).await;
            let raw = format!(
                "HTTP/1.1 {status_line}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{long_err}",
                long_err.len()
            );
            stream.write_all(raw.as_bytes()).await.expect("write");
        })
        .await;
        let err = client
            .post_bytes(&format!("http://{err_addr}/rpc"), vec![1, 2, 3], None)
            .await
            .expect_err("408/429/503 must error in post_bytes");
        match err {
            TransportError::HttpStatus {
                status,
                body_preview,
            } => {
                assert!(matches!(status, 408 | 429 | 503));
                assert_eq!(body_preview.len(), 64);
            }
            other => panic!("unexpected error for {status_line}: {other:?}"),
        }
        err_srv.await.expect("server");
    }
}

#[tokio::test]
async fn timeout_cancellation_and_corrupt_200_protobuf_fail_cleanly() {
    // 1) Server stalls indefinitely without replying -> client timeout fires quickly.
    let (stall_addr, stall_srv) = spawn_one_shot_server(|mut stream| async move {
        let _ = read_http_head_and_body(&mut stream).await;
        tokio::time::sleep(Duration::from_secs(5)).await;
    })
    .await;

    let fast_client = HttpProtobufClient::new(
        HttpClientConfig::default()
            .with_url_policy(UrlPolicy::allow_loopback_http())
            .with_timeout(Duration::from_millis(120)),
    )
    .expect("fast client");

    let start = std::time::Instant::now();
    let err = fast_client
        .post_bytes(&format!("http://{stall_addr}/rpc"), vec![0x08, 0x01], None)
        .await
        .expect_err("stalled server must time out");
    assert!(matches!(err, TransportError::HttpTransport(_)), "{err:?}");
    assert!(start.elapsed() < Duration::from_secs(2));
    stall_srv.abort();

    // 2) Dropping / cancelling in-flight RPC future completes promptly without leaking hang.
    let (cancel_addr, cancel_srv) = spawn_one_shot_server(|mut stream| async move {
        let _ = read_http_head_and_body(&mut stream).await;
        tokio::time::sleep(Duration::from_secs(5)).await;
    })
    .await;

    let slow_client = HttpProtobufClient::new(
        HttpClientConfig::default()
            .with_url_policy(UrlPolicy::allow_loopback_http())
            .with_timeout(Duration::from_secs(10)),
    )
    .expect("slow client");

    let cancel_url = format!("http://{cancel_addr}/rpc");
    let rpc = slow_client.post_bytes(&cancel_url, vec![0x08, 0x01], None);
    let cancelled = tokio::select! {
        _ = rpc => panic!("RPC should have remained pending until cancellation"),
        () = tokio::time::sleep(Duration::from_millis(50)) => true,
    };
    assert!(cancelled);
    cancel_srv.abort();

    // 3) 200 OK carrying invalid UTF-8 in WirePing.label fails with ProtobufDecode.
    let (bad_addr, bad_srv) = spawn_one_shot_server(|mut stream| async move {
        let _ = read_http_head_and_body(&mut stream).await;
        let bad_wire = [0x0a, 0x02, 0xff, 0xfe];
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {CONTENT_TYPE_PROTOBUF}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bad_wire.len()
        );
        stream.write_all(head.as_bytes()).await.expect("head");
        stream.write_all(&bad_wire).await.expect("body");
    })
    .await;

    let err = slow_client
        .post_proto::<WirePing, WirePing>(
            &format!("http://{bad_addr}/rpc"),
            &WirePing {
                label: "ok".to_string(),
                code: 1,
            },
            None,
        )
        .await
        .expect_err("corrupt protobuf payload must fail decode");
    assert!(matches!(err, TransportError::ProtobufDecode(_)), "{err:?}");
    bad_srv.await.expect("server");
}

#[tokio::test]
async fn gzip_response_under_cap_succeeds_and_dns_pinning_mixed_ips_fail_closed() {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    let mut wire = Vec::new();
    WirePing {
        label: "compressed-ok".to_string(),
        code: 42,
    }
    .encode(&mut wire)
    .expect("encode");
    encoder.write_all(&wire).expect("write gzip");
    let gz = encoder.finish().expect("finish gzip");

    let (addr, server) = spawn_one_shot_server(move |mut stream| async move {
        let _ = read_http_head_and_body(&mut stream).await;
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Type: {CONTENT_TYPE_PROTOBUF}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            gz.len()
        );
        stream.write_all(head.as_bytes()).await.expect("head");
        stream.write_all(&gz).await.expect("gz");
    })
    .await;

    let client = HttpProtobufClient::new(
        HttpClientConfig::default()
            .with_url_policy(UrlPolicy::allow_loopback_http())
            .with_max_response_bytes(4096),
    )
    .expect("client");

    let decoded: WirePing = client
        .post_proto(
            &format!("http://{addr}/rpc"),
            &WirePing {
                label: "ping".to_string(),
                code: 1,
            },
            None,
        )
        .await
        .expect("gzipped response within cap must decode");
    assert_eq!(decoded.label, "compressed-ok");
    assert_eq!(decoded.code, 42);
    server.await.expect("server");

    // DNS pinning helper unit contracts: empty list, mixed public+disallowed IP, deduplication.
    let empty_err = validate_resolved_addrs("plugin.example.com", &[], &UrlPolicy::strict())
        .expect_err("empty DNS result must fail");
    assert!(matches!(empty_err, TransportError::DnsResolutionFailed(_)));

    let public_v4 = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 443);
    let cgnat_v4 = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1)), 443);
    let nat64_v6 = SocketAddr::new(
        IpAddr::V6("64:ff9b::a9fe:a9fe".parse::<Ipv6Addr>().expect("ipv6")),
        443,
    );
    assert!(matches!(
        validate_resolved_addrs(
            "rebind.example.com",
            &[public_v4, cgnat_v4],
            &UrlPolicy::strict()
        ),
        Err(TransportError::DisallowedResolvedIp { .. })
    ));
    assert!(matches!(
        validate_resolved_addrs(
            "rebind6.example.com",
            &[public_v4, nat64_v6],
            &UrlPolicy::strict()
        ),
        Err(TransportError::DisallowedResolvedIp { .. })
    ));

    let deduped = validate_resolved_addrs(
        "plugin.example.com",
        &[public_v4, public_v4],
        &UrlPolicy::strict(),
    )
    .expect("dedup public IP");
    assert_eq!(deduped, vec![public_v4]);

    let resolved = resolve_and_validate_host("localhost", 8080, &UrlPolicy::allow_loopback_http())
        .await
        .expect("localhost must resolve under loopback policy");
    assert!(!resolved.is_empty());
}

#[tokio::test]
async fn async_duplex_framing_enforces_bounds_and_multi_frame_stream() {
    for codec in [FrameCodec::BeU32, FrameCodec::Varint32] {
        let (mut writer, mut reader) = tokio::io::duplex(4096);
        let send_handle = tokio::spawn(async move {
            write_frame_async(&mut writer, codec, b"frame-1", 1024)
                .await
                .expect("write 1");
            write_frame_async(&mut writer, codec, b"", 1024)
                .await
                .expect("write empty");
            write_frame_async(&mut writer, codec, b"frame-3", 1024)
                .await
                .expect("write 3");
        });

        let mut received = Vec::new();
        while let Some(frame) = read_frame_async(&mut reader, codec, 1024)
            .await
            .expect("read async frame")
        {
            received.push(frame);
        }
        send_handle.await.expect("writer");
        assert_eq!(
            received,
            vec![b"frame-1".to_vec(), Vec::new(), b"frame-3".to_vec()]
        );

        // Oversized length prefix over async stream fails closed before allocation.
        let (mut bad_w, mut bad_r) = tokio::io::duplex(64);
        tokio::spawn(async move {
            bad_w
                .write_all(&u32::MAX.to_be_bytes())
                .await
                .expect("write");
        });
        let err = read_frame_async(&mut bad_r, FrameCodec::BeU32, 2048)
            .await
            .expect_err("u32::MAX async frame must fail closed");
        assert!(
            matches!(err, TransportError::FrameTooLarge { .. }),
            "{err:?}"
        );
    }
}
