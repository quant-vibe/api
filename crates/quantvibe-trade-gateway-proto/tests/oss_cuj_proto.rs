//! Zero-mock Protobuf schema parity, backwards compatibility, and decimal boundary tests.

use quantvibe_trade_gateway_proto::common::MAX_ABS_NANOS;
use quantvibe_trade_gateway_proto::{
    decode_proto, encode_proto, DecimalValue, DecimalValueError, ProtoAssetClass,
    ProtoExecutionEnvironment, ProtoOrderClass, ProtoOrderSide, ProtoOrderStatus, ProtoOrderType,
    ProtoPluginTransport, ProtoPositionIntent, ProtoTimeInForce, CONTENT_TYPE_PROTOBUF,
    NANOS_PER_UNIT,
};
use std::collections::{BTreeMap, BTreeSet};

const CANONICAL_PROTO: &str =
    include_str!("../../../proto/quantvibe/trade_gateway/v1/trade_gateway.proto");

fn strip_proto_comment(line: &str) -> &str {
    line.split("//").next().unwrap_or("").trim()
}

struct ParsedProtoSchema {
    enums: BTreeMap<String, BTreeMap<String, i32>>,
    messages: BTreeMap<String, BTreeMap<String, u32>>,
}

fn parse_proto_schema(src: &str) -> ParsedProtoSchema {
    let mut enums: BTreeMap<String, BTreeMap<String, i32>> = BTreeMap::new();
    let mut messages: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::new();

    enum Block {
        Enum(String),
        Message { name: String, oneof_depth: usize },
    }
    let mut stack: Vec<Block> = Vec::new();

    for raw in src.lines() {
        let line = strip_proto_comment(raw);
        if line.is_empty() || line.starts_with("syntax") || line.starts_with("package") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("enum ") {
            let name = rest.trim_end_matches('{').trim().to_string();
            enums.entry(name.clone()).or_default();
            stack.push(Block::Enum(name));
            continue;
        }
        if let Some(rest) = line.strip_prefix("message ") {
            let name = rest.trim_end_matches('{').trim().to_string();
            messages.entry(name.clone()).or_default();
            stack.push(Block::Message {
                name,
                oneof_depth: 0,
            });
            continue;
        }
        if line.starts_with("oneof ") && line.ends_with('{') {
            if let Some(Block::Message { oneof_depth, .. }) = stack.last_mut() {
                *oneof_depth += 1;
            }
            continue;
        }
        if line == "}" {
            if let Some(Block::Message { oneof_depth, .. }) = stack.last_mut() {
                if *oneof_depth > 0 {
                    *oneof_depth -= 1;
                    continue;
                }
            }
            stack.pop();
            continue;
        }
        if let Some(top) = stack.last() {
            let stmt = line.trim_end_matches(';').trim();
            if let Some((lhs, rhs)) = stmt.split_once('=') {
                match top {
                    Block::Enum(name) => {
                        let val: i32 = rhs.trim().parse().expect("valid enum integer");
                        let entry = enums.get_mut(name).expect("enum entry");
                        assert!(
                            !entry.values().any(|v| *v == val),
                            "duplicate enum number {val} in {name}"
                        );
                        entry.insert(lhs.trim().to_string(), val);
                    }
                    Block::Message { name, .. } => {
                        let tag: u32 = rhs.trim().parse().expect("valid field tag");
                        let field_name = lhs
                            .split_whitespace()
                            .last()
                            .expect("field name")
                            .to_string();
                        let entry = messages.get_mut(name).expect("message entry");
                        assert!(
                            !entry.values().any(|t| *t == tag),
                            "duplicate protobuf tag {tag} in {name}"
                        );
                        entry.insert(field_name, tag);
                    }
                }
            }
        }
    }
    ParsedProtoSchema { enums, messages }
}

#[test]
fn canonical_proto_has_zero_duplicate_tags_and_matches_rust_enum_and_rpc_contracts() {
    let ParsedProtoSchema { enums, messages } = parse_proto_schema(CANONICAL_PROTO);

    assert_eq!(CONTENT_TYPE_PROTOBUF, "application/x-protobuf");
    assert_eq!(enums.len(), 9, "expected 9 canonical proto enums");
    assert!(
        messages.len() >= 38,
        "expected full gateway message surface, found {}",
        messages.len()
    );

    // Every enum value in trade_gateway.proto must match prost enum numeric discriminant.
    assert_eq!(
        enums["ExecutionEnvironment"]["EXECUTION_ENVIRONMENT_PAPER"],
        ProtoExecutionEnvironment::Paper as i32
    );
    assert_eq!(
        enums["ExecutionEnvironment"]["EXECUTION_ENVIRONMENT_LIVE"],
        ProtoExecutionEnvironment::Live as i32
    );
    assert_eq!(
        enums["AssetClass"]["ASSET_CLASS_US_EQUITY"],
        ProtoAssetClass::UsEquity as i32
    );
    assert_eq!(
        enums["AssetClass"]["ASSET_CLASS_CRYPTO"],
        ProtoAssetClass::Crypto as i32
    );
    assert_eq!(
        enums["AssetClass"]["ASSET_CLASS_US_OPTION"],
        ProtoAssetClass::UsOption as i32
    );
    assert_eq!(
        enums["OrderSide"]["ORDER_SIDE_BUY"],
        ProtoOrderSide::Buy as i32
    );
    assert_eq!(
        enums["OrderSide"]["ORDER_SIDE_SELL"],
        ProtoOrderSide::Sell as i32
    );
    assert_eq!(
        enums["OrderType"]["ORDER_TYPE_TRAILING_STOP"],
        ProtoOrderType::TrailingStop as i32
    );
    assert_eq!(
        enums["OrderClass"]["ORDER_CLASS_BRACKET"],
        ProtoOrderClass::Bracket as i32
    );
    assert_eq!(
        enums["TimeInForce"]["TIME_IN_FORCE_GTC"],
        ProtoTimeInForce::Gtc as i32
    );
    assert_eq!(
        enums["PositionIntent"]["POSITION_INTENT_BUY_TO_OPEN"],
        ProtoPositionIntent::BuyToOpen as i32
    );
    assert_eq!(
        enums["OrderStatus"]["ORDER_STATUS_PARTIALLY_FILLED"],
        ProtoOrderStatus::PartiallyFilled as i32
    );
    assert_eq!(
        enums["OrderStatus"]["ORDER_STATUS_REJECTED"],
        ProtoOrderStatus::Rejected as i32
    );
    assert_eq!(
        enums["OrderStatus"]["ORDER_STATUS_PENDING_REPLACE"],
        ProtoOrderStatus::PendingReplace as i32
    );
    assert_eq!(messages["Position"]["qty_available"], 11);
    assert_eq!(messages["Order"]["replaces"], 26);
    assert_eq!(messages["Order"]["replaced_by"], 27);
    assert_eq!(
        enums["PluginTransport"]["PLUGIN_TRANSPORT_HTTP_PROTOBUF"],
        ProtoPluginTransport::HttpProtobuf as i32
    );
    assert_eq!(
        enums["PluginTransport"]["PLUGIN_TRANSPORT_CLOUDFLARE_WORKER"],
        ProtoPluginTransport::CloudflareWorker as i32
    );

    // Critical RPC oneof tags match trade_gateway.proto verbatim.
    let req_fields = &messages["PluginRpcRequest"];
    assert_eq!(req_fields["protocol_version"], 1);
    assert_eq!(req_fields["request_id"], 2);
    assert_eq!(req_fields["plugin_id"], 3);
    assert_eq!(req_fields["metadata"], 10);
    assert_eq!(req_fields["health"], 11);
    assert_eq!(req_fields["get_account"], 12);
    assert_eq!(req_fields["submit_order"], 17);
    assert_eq!(req_fields["replace_order"], 19);
    assert_eq!(req_fields["set_kill_switch"], 21);
    assert_eq!(req_fields["get_credentials_status"], 22);
    assert_eq!(req_fields["get_clock"], 23);

    let resp_fields = &messages["PluginRpcResponse"];
    assert_eq!(resp_fields["protocol_version"], 1);
    assert_eq!(resp_fields["request_id"], 2);
    assert_eq!(resp_fields["error"], 9);
    assert_eq!(resp_fields["metadata"], 10);
    assert_eq!(resp_fields["health"], 11);
    assert_eq!(resp_fields["order"], 17);
    assert_eq!(resp_fields["cancel_order"], 18);
    assert_eq!(resp_fields["order_by_client_id"], 20);
    assert_eq!(resp_fields["kill_switch"], 21);
    assert_eq!(resp_fields["credentials_status"], 22);
    assert_eq!(resp_fields["clock"], 23);

    // Zero gaps in PluginRpcRequest oneof tags 10..=23; response intentionally omits tag 19.
    let req_oneof_tags: BTreeSet<u32> = req_fields.values().copied().filter(|&t| t >= 10).collect();
    assert_eq!(req_oneof_tags, (10..=23).collect::<BTreeSet<u32>>());
    let resp_oneof_tags: BTreeSet<u32> =
        resp_fields.values().copied().filter(|&t| t >= 9).collect();
    let expected_resp_tags: BTreeSet<u32> = (9..=23).filter(|&t| t != 19).collect();
    assert_eq!(resp_oneof_tags, expected_resp_tags);
}

#[test]
fn decimal_value_boundaries_and_error_variants() {
    assert_eq!(NANOS_PER_UNIT, 1_000_000_000);
    assert_eq!(MAX_ABS_NANOS, 999_999_999);

    for raw in [
        0i128,
        1,
        -1,
        NANOS_PER_UNIT + 500_000_000,
        -(NANOS_PER_UNIT + 500_000_000),
        i128::from(i64::MAX) * NANOS_PER_UNIT + i128::from(MAX_ABS_NANOS),
        i128::from(i64::MIN) * NANOS_PER_UNIT - i128::from(MAX_ABS_NANOS),
    ] {
        let dec = DecimalValue::from_scaled_nanos(raw).expect("valid decimal");
        assert_eq!(dec.to_scaled_nanos().expect("round-trip"), raw);
        let wire = encode_proto(&dec);
        let decoded: DecimalValue = decode_proto(&wire).expect("decode DecimalValue");
        assert_eq!(decoded, dec);
    }

    assert_eq!(
        DecimalValue::from_scaled_nanos(i128::from(i64::MAX) * NANOS_PER_UNIT + NANOS_PER_UNIT),
        Err(DecimalValueError::Overflow)
    );
    assert_eq!(
        DecimalValue {
            units: 1,
            nanos: 1_000_000_000
        }
        .to_scaled_nanos(),
        Err(DecimalValueError::NanosOutOfRange(1_000_000_000))
    );
    assert_eq!(
        DecimalValue {
            units: 0,
            nanos: i32::MIN
        }
        .to_scaled_nanos(),
        Err(DecimalValueError::NanosOutOfRange(i32::MIN))
    );
    assert_eq!(
        DecimalValue {
            units: 5,
            nanos: -1
        }
        .to_scaled_nanos(),
        Err(DecimalValueError::SignMismatch {
            units: 5,
            nanos: -1
        })
    );
    assert_eq!(
        DecimalValue {
            units: -5,
            nanos: 1
        }
        .to_scaled_nanos(),
        Err(DecimalValueError::SignMismatch {
            units: -5,
            nanos: 1
        })
    );
    assert_eq!(
        DecimalValue {
            units: i64::MAX,
            nanos: 1
        }
        .to_scaled_nanos(),
        Ok(i128::from(i64::MAX) * NANOS_PER_UNIT + 1)
    );
}
