//! Unified binary Protobuf RPC envelopes and asynchronous audit event wire messages for
//! `quantvibe.trade_gateway.v1`.

use crate::common::{DecimalValue, ProtoExecutionEnvironment, ProtoOrderSide, UtcTimestamp};
use crate::trading::{
    ProtoAccount, ProtoAsset, ProtoCancelOrderRequest, ProtoCancelOrderResponse,
    ProtoGetAssetRequest, ProtoGetClockRequest, ProtoGetClockResponse,
    ProtoGetOrderByClientIdRequest, ProtoGetOrderByClientIdResponse, ProtoHealthStatus,
    ProtoKillSwitchRequest, ProtoKillSwitchState, ProtoListCredentialsStatusResponse,
    ProtoListFillsRequest, ProtoListFillsResponse, ProtoListOrdersRequest, ProtoListOrdersResponse,
    ProtoListPositionsResponse, ProtoOrder, ProtoPluginMetadata, ProtoReplaceOrderRequest,
    ProtoSubmitOrderRequest,
};
use prost::Message;

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoEmpty {}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoGatewayRpcError {
    #[prost(string, tag = "1")]
    pub error_code: String,
    #[prost(uint32, tag = "2")]
    pub http_status: u32,
    #[prost(string, tag = "3")]
    pub message: String,
}

#[allow(clippy::large_enum_variant)]
#[derive(Clone, PartialEq, Eq, prost::Oneof)]
pub enum PluginRpcRequestPayload {
    #[prost(message, tag = "10")]
    Metadata(ProtoEmpty),
    #[prost(message, tag = "11")]
    Health(ProtoEmpty),
    #[prost(message, tag = "12")]
    GetAccount(ProtoEmpty),
    #[prost(message, tag = "13")]
    ListPositions(ProtoEmpty),
    #[prost(message, tag = "14")]
    ListOrders(ProtoListOrdersRequest),
    #[prost(message, tag = "15")]
    ListFills(ProtoListFillsRequest),
    #[prost(message, tag = "16")]
    GetAsset(ProtoGetAssetRequest),
    #[prost(message, tag = "17")]
    SubmitOrder(ProtoSubmitOrderRequest),
    #[prost(message, tag = "18")]
    CancelOrder(ProtoCancelOrderRequest),
    #[prost(message, tag = "19")]
    ReplaceOrder(ProtoReplaceOrderRequest),
    #[prost(message, tag = "20")]
    GetOrderByClientId(ProtoGetOrderByClientIdRequest),
    #[prost(message, tag = "21")]
    SetKillSwitch(ProtoKillSwitchRequest),
    #[prost(message, tag = "22")]
    GetCredentialsStatus(ProtoEmpty),
    #[prost(message, tag = "23")]
    GetClock(ProtoGetClockRequest),
}

/// Unified binary Protobuf RPC request envelope for HTTP `POST /rpc`, stdio plugins, and
/// Cloudflare Workers.
#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct PluginRpcRequest {
    #[prost(string, tag = "1")]
    pub protocol_version: String,
    #[prost(uint64, tag = "2")]
    pub request_id: u64,
    #[prost(string, tag = "3")]
    pub plugin_id: String,
    #[prost(
        oneof = "PluginRpcRequestPayload",
        tags = "10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23"
    )]
    pub payload: Option<PluginRpcRequestPayload>,
}

#[allow(clippy::large_enum_variant)]
#[derive(Clone, PartialEq, Eq, prost::Oneof)]
pub enum PluginRpcResponsePayload {
    #[prost(message, tag = "9")]
    Error(ProtoGatewayRpcError),
    #[prost(message, tag = "10")]
    Metadata(ProtoPluginMetadata),
    #[prost(message, tag = "11")]
    Health(ProtoHealthStatus),
    #[prost(message, tag = "12")]
    Account(ProtoAccount),
    #[prost(message, tag = "13")]
    Positions(ProtoListPositionsResponse),
    #[prost(message, tag = "14")]
    Orders(ProtoListOrdersResponse),
    #[prost(message, tag = "15")]
    Fills(ProtoListFillsResponse),
    #[prost(message, tag = "16")]
    Asset(ProtoAsset),
    #[prost(message, tag = "17")]
    Order(ProtoOrder),
    #[prost(message, tag = "18")]
    CancelOrder(ProtoCancelOrderResponse),
    #[prost(message, tag = "20")]
    OrderByClientId(ProtoGetOrderByClientIdResponse),
    #[prost(message, tag = "21")]
    KillSwitch(ProtoKillSwitchState),
    #[prost(message, tag = "22")]
    CredentialsStatus(ProtoListCredentialsStatusResponse),
    #[prost(message, tag = "23")]
    Clock(ProtoGetClockResponse),
}

/// Unified binary Protobuf RPC response envelope.
#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct PluginRpcResponse {
    #[prost(string, tag = "1")]
    pub protocol_version: String,
    #[prost(uint64, tag = "2")]
    pub request_id: u64,
    #[prost(
        oneof = "PluginRpcResponsePayload",
        tags = "9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 20, 21, 22, 23"
    )]
    pub payload: Option<PluginRpcResponsePayload>,
}

/// Asynchronous fill & audit event streamed over queues (zero credentials).
#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct FillAuditEvent {
    #[prost(string, tag = "1")]
    pub event_id: String,
    #[prost(string, tag = "2")]
    pub event_kind: String,
    #[prost(string, tag = "3")]
    pub plugin_id: String,
    #[prost(enumeration = "ProtoExecutionEnvironment", tag = "4")]
    pub environment: i32,
    #[prost(string, tag = "5")]
    pub account_scope: String,
    #[prost(string, tag = "6")]
    pub client_order_id: String,
    #[prost(string, tag = "7")]
    pub broker_order_id: String,
    #[prost(string, tag = "8")]
    pub symbol: String,
    #[prost(string, tag = "9")]
    pub broker_symbol: String,
    #[prost(enumeration = "ProtoOrderSide", tag = "10")]
    pub side: i32,
    #[prost(message, optional, tag = "11")]
    pub qty: Option<DecimalValue>,
    #[prost(message, optional, tag = "12")]
    pub price: Option<DecimalValue>,
    #[prost(string, tag = "13")]
    pub status: String,
    #[prost(string, tag = "14")]
    pub detail: String,
    #[prost(message, optional, tag = "15")]
    pub occurred_at_utc: Option<UtcTimestamp>,
}

/// Encode any `prost::Message` into compact binary Protobuf bytes.
#[must_use]
pub fn encode_proto<M: Message>(msg: &M) -> Vec<u8> {
    msg.encode_to_vec()
}

/// Decode any `prost::Message` from binary Protobuf bytes.
pub fn decode_proto<M: Message + Default>(bytes: &[u8]) -> Result<M, prost::DecodeError> {
    M::decode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::{DecimalValueError, NANOS_PER_UNIT};
    use crate::trading::{ProtoMarketClock, ProtoUserTradingPreferences};

    #[test]
    fn decimal_value_scaled_nanos_and_i32_min_edge_case() {
        for scaled in [
            0i128,
            450 * NANOS_PER_UNIT + 125_000_000,
            -1_234_567 * NANOS_PER_UNIT - 1,
            999_999_999 * NANOS_PER_UNIT + 999_999_999,
        ] {
            let dv = DecimalValue::from_scaled_nanos(scaled).unwrap();
            let encoded = encode_proto(&dv);
            let decoded: DecimalValue = decode_proto(&encoded).unwrap();
            assert_eq!(decoded, dv);
            assert_eq!(decoded.to_scaled_nanos().unwrap(), scaled);
        }

        // Regression test: i32::MIN must return NanosOutOfRange rather than panicking on i32::abs()
        let min_nanos = DecimalValue {
            units: 0,
            nanos: i32::MIN,
        };
        assert_eq!(
            min_nanos.to_scaled_nanos(),
            Err(DecimalValueError::NanosOutOfRange(i32::MIN))
        );

        let mismatch = DecimalValue {
            units: 10,
            nanos: -1,
        };
        assert_eq!(
            mismatch.to_scaled_nanos(),
            Err(DecimalValueError::SignMismatch {
                units: 10,
                nanos: -1,
            })
        );

        // Serde JSON round-trip
        let dv = DecimalValue {
            units: 123,
            nanos: 450_000_000,
        };
        let json = serde_json::to_string(&dv).unwrap();
        let parsed: DecimalValue = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, dv);
    }

    #[test]
    fn market_clock_serde_default_and_proto_roundtrip() {
        let empty: ProtoMarketClock = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, ProtoMarketClock::default());

        let partial: ProtoMarketClock =
            serde_json::from_str(r#"{"is_open":true,"session_phase":"regular"}"#).unwrap();
        assert!(partial.is_open);
        assert_eq!(partial.session_phase, "regular");
        assert!(partial.schedule_mode.is_empty());

        let clock = ProtoMarketClock {
            timestamp_utc: "2026-12-07T02:41:50Z".to_string(),
            is_open: false,
            next_open_utc: "2026-12-07T14:30:00Z".to_string(),
            next_close_utc: "2026-12-07T21:00:00Z".to_string(),
            session_phase: "overnight".to_string(),
            can_trade_equities: true,
            can_trade_options: false,
            is_extended_hours: true,
            schedule_mode: "23_5".to_string(),
        };
        let decoded: ProtoMarketClock = decode_proto(&encode_proto(&clock)).unwrap();
        assert_eq!(decoded, clock);
    }

    #[test]
    fn rpc_envelopes_order_legs_replace_stop_limit_and_prefs_roundtrip() {
        let leg = ProtoOrder {
            id: "leg-1".to_string(),
            parent_order_id: "parent-1".to_string(),
            symbol: "AAPL".to_string(),
            ..ProtoOrder::default()
        };
        let parent = ProtoOrder {
            id: "parent-1".to_string(),
            symbol: "AAPL".to_string(),
            legs: vec![leg],
            ..ProtoOrder::default()
        };
        let decoded_order: ProtoOrder = decode_proto(&encode_proto(&parent)).unwrap();
        assert_eq!(decoded_order, parent);

        let replace = ProtoReplaceOrderRequest {
            order_id: "ord-1".to_string(),
            stop_limit_price: Some(DecimalValue {
                units: 201,
                nanos: 500_000_000,
            }),
            ..ProtoReplaceOrderRequest::default()
        };
        let req = PluginRpcRequest {
            protocol_version: "1.0".to_string(),
            request_id: 99,
            plugin_id: "alpaca".to_string(),
            payload: Some(PluginRpcRequestPayload::ReplaceOrder(replace)),
        };
        let decoded_req: PluginRpcRequest = decode_proto(&encode_proto(&req)).unwrap();
        assert_eq!(decoded_req, req);

        let prefs = ProtoUserTradingPreferences {
            require_bracket_on_entry: Some(true),
            wash_sale_policy: Some("block".to_string()),
            target_invested_cap_usd: Some(DecimalValue {
                units: 50_000,
                nanos: 0,
            }),
            ..ProtoUserTradingPreferences::default()
        };
        let decoded_prefs: ProtoUserTradingPreferences =
            decode_proto(&encode_proto(&prefs)).unwrap();
        assert_eq!(decoded_prefs, prefs);
    }
}
