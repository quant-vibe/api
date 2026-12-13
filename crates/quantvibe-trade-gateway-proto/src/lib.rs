//! Pure-Rust, WASM-safe canonical `prost::Message` wire definitions matching
//! `proto/quantvibe/trade_gateway/v1/trade_gateway.proto` tag-for-tag.
//!
//! Uses exact fixed-point `10^-9` [`DecimalValue`] (`int64 units` + `int32 nanos`) with zero
//! floating-point precision drift and zero external `protoc` build dependency. Compiles cleanly on
//! both native targets and `wasm32-unknown-unknown`.

pub mod common;
pub mod rpc;
pub mod trading;

/// Standard HTTP Content-Type for binary Protobuf RPC and REST payloads.
pub const CONTENT_TYPE_PROTOBUF: &str = "application/x-protobuf";

pub use common::{
    DecimalValue, DecimalValueError, ProtoAssetClass, ProtoExecutionEnvironment, ProtoOrderClass,
    ProtoOrderSide, ProtoOrderStatus, ProtoOrderType, ProtoPluginTransport, ProtoPositionIntent,
    ProtoTimeInForce, UtcTimestamp, NANOS_PER_UNIT,
};
pub use rpc::{
    decode_proto, encode_proto, FillAuditEvent, PluginRpcRequest, PluginRpcRequestPayload,
    PluginRpcResponse, PluginRpcResponsePayload, ProtoEmpty, ProtoGatewayRpcError,
};
pub use trading::{
    ProtoAccount, ProtoAsset, ProtoCancelOrderRequest, ProtoCancelOrderResponse,
    ProtoCredentialFieldSpec, ProtoCredentialStatus, ProtoFill, ProtoGetAssetRequest,
    ProtoGetClockRequest, ProtoGetClockResponse, ProtoGetOrderByClientIdRequest,
    ProtoGetOrderByClientIdResponse, ProtoHealthStatus, ProtoKillSwitchRequest,
    ProtoKillSwitchState, ProtoListApprovalsResponse, ProtoListCredentialsStatusResponse,
    ProtoListFillsRequest, ProtoListFillsResponse, ProtoListOrdersRequest, ProtoListOrdersResponse,
    ProtoListPluginsResponse, ProtoListPositionsResponse, ProtoListTradeAlertsResponse,
    ProtoMarketClock, ProtoOrder, ProtoPendingApprovalOrder, ProtoPluginCapabilities,
    ProtoPluginMetadata, ProtoPosition, ProtoQuote, ProtoQuotesResponse, ProtoReplaceOrderRequest,
    ProtoStopLossSpec, ProtoSubmitOrderRequest, ProtoTakeProfitSpec, ProtoTradeAlert,
    ProtoUserTradingPreferences,
};
