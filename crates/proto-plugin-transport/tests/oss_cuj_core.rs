//! Zero-mock core CUJ tests for `proto-plugin-transport` (WASM-safe `--no-default-features`).

use prost::Message;
use proto_plugin_transport::{
    decode_frame_bytes, decode_proto_frame, decode_varint32, encode_frame_bytes,
    encode_proto_frame, encode_varint32, read_frame_sync, validate_plugin_url, write_frame_sync,
    FrameCodec, TransportError, UrlPolicy, DEFAULT_MAX_FRAME_BYTES,
};
use std::io::Cursor;
use std::net::{IpAddr, Ipv4Addr};

#[derive(Clone, PartialEq, Message)]
struct SamplePayload {
    #[prost(string, tag = "1")]
    id: String,
    #[prost(uint64, tag = "2")]
    sequence: u64,
}

#[test]
fn url_guard_blocks_obfuscated_ssrf_mdns_k8s_and_zone_ids() {
    let strict = UrlPolicy::strict();
    let loopback = UrlPolicy::allow_loopback_http();
    let private = UrlPolicy::strict().with_allow_private_ips(true);

    // Additional RFC special-use IPv4/IPv6 ranges, zone IDs, cluster/mDNS/intranet hosts.
    for blocked in [
        "https://100.127.255.254/rpc",
        "https://198.18.0.1/rpc",
        "https://198.19.255.254/rpc",
        "https://192.0.0.1/rpc",
        "https://192.0.2.1/rpc",
        "https://198.51.100.1/rpc",
        "https://203.0.113.1/rpc",
        "https://0.1.2.3/rpc",
        "https://[fe80::1%25eth0]/rpc",
        "https://[64:ff9b::10.0.0.1]/rpc",
        "https://[64:ff9b:1::127.0.0.1]/rpc",
        "https://[2001::1]/rpc",
        "https://[100::1]/rpc",
        "https://[2001:20::1]/rpc",
        "https://ip6-localhost/rpc",
        "https://ip6-loopback/rpc",
        "https://localhost.localdomain/rpc",
        "https://printer.local/rpc",
        "https://router.home.arpa/rpc",
        "https://vault.lan/rpc",
        "https://api.corp/rpc",
        "https://hr.intranet/rpc",
        "https://kubernetes/api",
        "https://kubernetes.default/api",
        "https://kubernetes.default.svc/api",
        "https://orders.cluster.local/rpc",
        "https://redis:6379/rpc",
        "https://vault/v1/sys/health",
    ] {
        assert!(
            validate_plugin_url(blocked, &strict).is_err(),
            "strict policy must reject {blocked}"
        );
    }

    // Loopback opt-in accepts localhost/ip6-localhost aliases while still refusing cluster/internal hosts.
    for allowed_loopback in [
        "http://127.0.0.2:8080/rpc",
        "http://sub.localhost:8080/rpc",
        "http://ip6-localhost:8080/rpc",
        "http://ip6-loopback:8080/rpc",
        "http://[::ffff:127.0.0.1]:8080/rpc",
    ] {
        assert!(
            validate_plugin_url(allowed_loopback, &loopback).is_ok(),
            "loopback policy must allow {allowed_loopback}"
        );
    }
    for still_blocked_in_loopback in [
        "http://redis:6379/rpc",
        "https://printer.local/rpc",
        "https://kubernetes.default.svc/api",
        "https://metadata.internal/latest",
    ] {
        assert!(
            validate_plugin_url(still_blocked_in_loopback, &loopback).is_err(),
            "loopback policy must still reject {still_blocked_in_loopback}"
        );
    }

    // Private opt-in permits internal HTTPS domains/RFC1918 while still refusing cloud metadata and plaintext HTTP.
    assert!(validate_plugin_url("https://orders.cluster.local/rpc", &private).is_ok());
    assert!(validate_plugin_url("https://metadata.internal/latest", &private).is_err());
    assert!(validate_plugin_url("https://instance-data/latest", &private).is_err());
    assert!(validate_plugin_url("https://[fe80::1]/rpc", &private).is_err());
    assert!(validate_plugin_url("https://0.0.0.0/rpc", &private).is_err());
    assert!(validate_plugin_url("http://192.168.1.50:8443/rpc", &private).is_err());

    // Explicit IP allowlist overrides non-metadata private blocks when explicitly listed.
    let allowlisted =
        UrlPolicy::strict().with_allowed_ips([IpAddr::V4(Ipv4Addr::new(10, 8, 0, 5))]);
    assert!(validate_plugin_url("https://10.8.0.5:8443/rpc", &allowlisted).is_ok());
    assert!(validate_plugin_url("https://10.8.0.6:8443/rpc", &allowlisted).is_err());
}

#[test]
fn adversarial_length_prefixes_fail_before_allocation_for_both_codecs() {
    // BeU32 u32::MAX (0xffff_ffff) without 4 GiB backing buffer must fail immediately as FrameTooLarge.
    let be_huge = u32::MAX.to_be_bytes();
    let err = decode_frame_bytes(FrameCodec::BeU32, &be_huge, DEFAULT_MAX_FRAME_BYTES)
        .expect_err("u32::MAX BeU32 frame must fail closed");
    assert!(
        matches!(err, TransportError::FrameTooLarge { .. }),
        "{err:?}"
    );

    let mut sync_cursor = Cursor::new(be_huge.to_vec());
    let err = read_frame_sync(&mut sync_cursor, FrameCodec::BeU32, 1024)
        .expect_err("sync reader must reject oversized BeU32 length before OOM");
    assert!(
        matches!(err, TransportError::FrameTooLarge { .. }),
        "{err:?}"
    );

    // Varint32 u32::MAX ([0xff, 0xff, 0xff, 0xff, 0x0f]) must fail closed identically.
    let varint_huge = encode_varint32(u32::MAX);
    assert_eq!(varint_huge, vec![0xff, 0xff, 0xff, 0xff, 0x0f]);
    let err = decode_frame_bytes(FrameCodec::Varint32, &varint_huge, 4096)
        .expect_err("u32::MAX Varint32 frame must fail closed");
    assert!(
        matches!(err, TransportError::FrameTooLarge { .. }),
        "{err:?}"
    );

    let mut sync_varint = Cursor::new(varint_huge);
    let err = read_frame_sync(&mut sync_varint, FrameCodec::Varint32, 4096)
        .expect_err("sync reader must reject oversized Varint32 length before OOM");
    assert!(
        matches!(err, TransportError::FrameTooLarge { .. }),
        "{err:?}"
    );

    // Oversized message passed to encode_proto_frame must fail before building a frame.
    let big = SamplePayload {
        id: "x".repeat(512),
        sequence: 7,
    };
    let err = encode_proto_frame(FrameCodec::BeU32, &big, 128)
        .expect_err("encode_proto_frame must enforce max_frame_bytes");
    assert!(
        matches!(err, TransportError::FrameTooLarge { .. }),
        "{err:?}"
    );
}

#[test]
fn framing_boundary_cases_varint32_widths_zero_length_and_sync_streams() {
    for (value, expected_len) in [
        (0u32, 1usize),
        (127, 1),
        (128, 2),
        (16_383, 2),
        (16_384, 3),
        (u32::MAX, 5),
    ] {
        let encoded = encode_varint32(value);
        assert_eq!(encoded.len(), expected_len, "varint width for {value}");
        let (decoded, consumed) = decode_varint32(&encoded).expect("valid varint32");
        assert_eq!(decoded, value);
        assert_eq!(consumed, expected_len);
    }

    // 5-byte varint with bits above 32 must fail as InvalidVarint.
    assert!(matches!(
        decode_varint32(&[0xff, 0xff, 0xff, 0xff, 0x10]),
        Err(TransportError::InvalidVarint)
    ));
    // Unterminated 5-byte varint with continuation bit on 5th byte must fail.
    assert!(matches!(
        decode_varint32(&[0x80, 0x80, 0x80, 0x80, 0x80]),
        Err(TransportError::InvalidVarint)
    ));
    // Truncated varint must report TruncatedFrameHeader.
    assert!(matches!(
        decode_varint32(&[0x80, 0x80]),
        Err(TransportError::TruncatedFrameHeader)
    ));

    // Zero-length empty payload round-trips cleanly in both codecs.
    for codec in [FrameCodec::BeU32, FrameCodec::Varint32] {
        let framed = encode_frame_bytes(codec, &[], 64).expect("empty frame");
        let (payload, consumed) = decode_frame_bytes(codec, &framed, 64).expect("decode empty");
        assert!(payload.is_empty());
        assert_eq!(consumed, framed.len());
    }

    // Sync multi-frame write + read stream ending in clean EOF (Ok(None)).
    let items = [
        SamplePayload {
            id: "alpha".to_string(),
            sequence: 1,
        },
        SamplePayload {
            id: String::new(),
            sequence: 0,
        },
        SamplePayload {
            id: "omega".to_string(),
            sequence: u64::MAX,
        },
    ];
    for codec in [FrameCodec::BeU32, FrameCodec::Varint32] {
        let mut wire = Vec::new();
        for item in &items {
            let mut raw = Vec::new();
            item.encode(&mut raw).expect("encode prost");
            write_frame_sync(&mut wire, codec, &raw, 1024).expect("write frame");
        }
        let mut cursor = Cursor::new(wire);
        let mut decoded = Vec::new();
        while let Some(frame) = read_frame_sync(&mut cursor, codec, 1024).expect("read frame") {
            decoded.push(SamplePayload::decode(frame.as_slice()).expect("decode prost"));
        }
        assert_eq!(decoded, items);
    }

    // Partial 2-byte BeU32 header in sync stream fails with TruncatedFrameHeader.
    let mut partial_header = Cursor::new(vec![0x00, 0x00]);
    assert!(matches!(
        read_frame_sync(&mut partial_header, FrameCodec::BeU32, 1024),
        Err(TransportError::TruncatedFrameHeader)
    ));

    // Partial payload in sync stream fails with TruncatedFramePayload.
    let mut partial_payload = Cursor::new(vec![0x00, 0x00, 0x00, 0x08, 0x01, 0x02]);
    assert!(matches!(
        read_frame_sync(&mut partial_payload, FrameCodec::BeU32, 1024),
        Err(TransportError::TruncatedFramePayload {
            expected: 8,
            actual: 2
        })
    ));
}

#[test]
fn prost_frame_handles_unknown_trailing_fields_and_rejects_corrupt_wire_bytes() {
    let original = SamplePayload {
        id: "ord-123".to_string(),
        sequence: 42,
    };
    let mut wire = Vec::new();
    original.encode(&mut wire).expect("encode");
    // Append unknown future field: tag 99, wire type 0 (varint) => (99 << 3) | 0 = 792 -> [0x98, 0x06], val 7.
    wire.extend_from_slice(&[0x98, 0x06, 0x07]);
    // Append unknown future field: tag 100, wire type 2 (bytes) => (100 << 3) | 2 = 802 -> [0xa2, 0x06], len 2, "ok".
    wire.extend_from_slice(&[0xa2, 0x06, 0x02, b'o', b'k']);

    let framed = encode_frame_bytes(FrameCodec::Varint32, &wire, 4096).expect("frame");
    let decoded: SamplePayload = decode_proto_frame(FrameCodec::Varint32, &framed, 4096)
        .expect("older decoder must skip unknown fields");
    assert_eq!(decoded, original);

    // Invalid UTF-8 inside string tag 1: [0x0a, 0x02, 0xff, 0xfe] must fail with ProtobufDecode.
    let corrupt_framed =
        encode_frame_bytes(FrameCodec::BeU32, &[0x0a, 0x02, 0xff, 0xfe], 4096).expect("frame");
    let err = decode_proto_frame::<SamplePayload>(FrameCodec::BeU32, &corrupt_framed, 4096)
        .expect_err("invalid UTF-8 protobuf string must fail");
    assert!(matches!(err, TransportError::ProtobufDecode(_)), "{err:?}");
}
