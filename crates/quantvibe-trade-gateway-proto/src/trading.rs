//! Trading, account, market clock, quote, credential, preferences, alert, and approval wire messages
//! for `quantvibe.trade_gateway.v1`.

use crate::common::{
    DecimalValue, ProtoAssetClass, ProtoExecutionEnvironment, ProtoOrderClass, ProtoOrderSide,
    ProtoOrderStatus, ProtoOrderType, ProtoPluginTransport, ProtoPositionIntent, ProtoTimeInForce,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoPluginCapabilities {
    #[prost(bool, tag = "1")]
    pub supports_paper: bool,
    #[prost(bool, tag = "2")]
    pub supports_live: bool,
    #[prost(bool, tag = "3")]
    pub supports_equities: bool,
    #[prost(bool, tag = "4")]
    pub supports_options: bool,
    #[prost(bool, tag = "5")]
    pub supports_fractional: bool,
    #[prost(bool, tag = "6")]
    pub supports_extended_hours: bool,
    #[prost(bool, tag = "7")]
    pub supports_bracket_orders: bool,
    #[prost(bool, tag = "8")]
    pub supports_oco_orders: bool,
    #[prost(bool, tag = "9")]
    pub supports_order_replace: bool,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoCredentialFieldSpec {
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(string, tag = "2")]
    pub label: String,
    #[prost(bool, tag = "3")]
    pub required: bool,
    #[prost(bool, tag = "4")]
    pub secret: bool,
    #[prost(string, tag = "5")]
    pub placeholder: String,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoPluginMetadata {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub name: String,
    #[prost(string, tag = "3")]
    pub version: String,
    #[prost(string, tag = "4")]
    pub protocol_version: String,
    #[prost(enumeration = "ProtoPluginTransport", tag = "5")]
    pub transport: i32,
    #[prost(enumeration = "ProtoExecutionEnvironment", tag = "6")]
    pub environment: i32,
    #[prost(string, tag = "7")]
    pub description: String,
    #[prost(message, optional, tag = "8")]
    pub capabilities: Option<ProtoPluginCapabilities>,
    #[prost(message, repeated, tag = "9")]
    pub credential_fields: Vec<ProtoCredentialFieldSpec>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoListPluginsResponse {
    #[prost(string, tag = "1")]
    pub default_plugin: String,
    #[prost(message, repeated, tag = "2")]
    pub plugins: Vec<ProtoPluginMetadata>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoHealthStatus {
    #[prost(bool, tag = "1")]
    pub ok: bool,
    #[prost(string, tag = "2")]
    pub plugin_id: String,
    #[prost(enumeration = "ProtoExecutionEnvironment", tag = "3")]
    pub environment: i32,
    #[prost(string, tag = "4")]
    pub message: String,
    #[prost(uint64, optional, tag = "5")]
    pub latency_ms: Option<u64>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoAccount {
    #[prost(string, tag = "1")]
    pub plugin_id: String,
    #[prost(enumeration = "ProtoExecutionEnvironment", tag = "2")]
    pub environment: i32,
    #[prost(string, tag = "3")]
    pub account_id: String,
    #[prost(string, tag = "4")]
    pub account_label: String,
    #[prost(string, tag = "5")]
    pub status: String,
    #[prost(string, tag = "6")]
    pub currency: String,
    #[prost(message, optional, tag = "7")]
    pub cash: Option<DecimalValue>,
    #[prost(message, optional, tag = "8")]
    pub buying_power: Option<DecimalValue>,
    #[prost(message, optional, tag = "9")]
    pub equity: Option<DecimalValue>,
    #[prost(message, optional, tag = "10")]
    pub non_marginable_buying_power: Option<DecimalValue>,
    #[prost(message, optional, tag = "11")]
    pub last_equity: Option<DecimalValue>,
    #[prost(uint32, tag = "12")]
    pub options_trading_level: u32,
    #[prost(bool, tag = "13")]
    pub shorting_enabled: bool,
    #[prost(bool, tag = "14")]
    pub trading_blocked: bool,
    #[prost(bool, tag = "15")]
    pub account_blocked: bool,
    #[prost(bool, tag = "16")]
    pub trade_suspended_by_user: bool,
    #[prost(bool, tag = "17")]
    pub pattern_day_trader: bool,
    #[prost(uint32, tag = "18")]
    pub daytrade_count: u32,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoPosition {
    #[prost(string, tag = "1")]
    pub symbol: String,
    #[prost(string, tag = "2")]
    pub broker_symbol: String,
    #[prost(enumeration = "ProtoAssetClass", tag = "3")]
    pub asset_class: i32,
    #[prost(string, tag = "4")]
    pub asset_class_other: String,
    #[prost(message, optional, tag = "5")]
    pub qty: Option<DecimalValue>,
    #[prost(message, optional, tag = "6")]
    pub avg_entry_price: Option<DecimalValue>,
    #[prost(message, optional, tag = "7")]
    pub current_price: Option<DecimalValue>,
    #[prost(message, optional, tag = "8")]
    pub market_value: Option<DecimalValue>,
    #[prost(message, optional, tag = "9")]
    pub unrealized_pl: Option<DecimalValue>,
    #[prost(message, optional, tag = "10")]
    pub cost_basis: Option<DecimalValue>,
    #[prost(message, optional, tag = "11")]
    pub qty_available: Option<DecimalValue>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoListPositionsResponse {
    #[prost(message, repeated, tag = "1")]
    pub positions: Vec<ProtoPosition>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoTakeProfitSpec {
    #[prost(message, optional, tag = "1")]
    pub limit_price: Option<DecimalValue>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoStopLossSpec {
    #[prost(message, optional, tag = "1")]
    pub stop_price: Option<DecimalValue>,
    #[prost(message, optional, tag = "2")]
    pub limit_price: Option<DecimalValue>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoOrder {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub client_order_id: String,
    #[prost(string, tag = "3")]
    pub plugin_id: String,
    #[prost(string, tag = "4")]
    pub symbol: String,
    #[prost(string, tag = "5")]
    pub broker_symbol: String,
    #[prost(enumeration = "ProtoAssetClass", tag = "6")]
    pub asset_class: i32,
    #[prost(string, tag = "7")]
    pub asset_class_other: String,
    #[prost(enumeration = "ProtoOrderSide", tag = "8")]
    pub side: i32,
    #[prost(enumeration = "ProtoOrderType", tag = "9")]
    pub order_type: i32,
    #[prost(enumeration = "ProtoOrderClass", tag = "10")]
    pub order_class: i32,
    #[prost(enumeration = "ProtoTimeInForce", tag = "11")]
    pub time_in_force: i32,
    #[prost(message, optional, tag = "12")]
    pub qty: Option<DecimalValue>,
    #[prost(message, optional, tag = "13")]
    pub notional: Option<DecimalValue>,
    #[prost(message, optional, tag = "14")]
    pub filled_qty: Option<DecimalValue>,
    #[prost(message, optional, tag = "15")]
    pub filled_avg_price: Option<DecimalValue>,
    #[prost(message, optional, tag = "16")]
    pub limit_price: Option<DecimalValue>,
    #[prost(message, optional, tag = "17")]
    pub stop_price: Option<DecimalValue>,
    #[prost(bool, tag = "18")]
    pub extended_hours: bool,
    #[prost(enumeration = "ProtoOrderStatus", tag = "19")]
    pub status: i32,
    #[prost(string, tag = "20")]
    pub raw_status: String,
    #[prost(enumeration = "ProtoPositionIntent", tag = "21")]
    pub position_intent: i32,
    #[prost(string, tag = "22")]
    pub submitted_at_utc: String,
    #[prost(string, tag = "23")]
    pub filled_at_utc: String,
    #[prost(string, tag = "24")]
    pub parent_order_id: String,
    #[prost(message, repeated, tag = "25")]
    pub legs: Vec<ProtoOrder>,
    #[prost(string, tag = "26")]
    pub replaces: String,
    #[prost(string, tag = "27")]
    pub replaced_by: String,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoListOrdersResponse {
    #[prost(message, repeated, tag = "1")]
    pub orders: Vec<ProtoOrder>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoFill {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub order_id: String,
    #[prost(string, tag = "3")]
    pub client_order_id: String,
    #[prost(string, tag = "4")]
    pub plugin_id: String,
    #[prost(string, tag = "5")]
    pub symbol: String,
    #[prost(string, tag = "6")]
    pub broker_symbol: String,
    #[prost(enumeration = "ProtoOrderSide", tag = "7")]
    pub side: i32,
    #[prost(message, optional, tag = "8")]
    pub qty: Option<DecimalValue>,
    #[prost(message, optional, tag = "9")]
    pub price: Option<DecimalValue>,
    #[prost(string, tag = "10")]
    pub executed_at_utc: String,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoListFillsResponse {
    #[prost(message, repeated, tag = "1")]
    pub fills: Vec<ProtoFill>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoAsset {
    #[prost(string, tag = "1")]
    pub symbol: String,
    #[prost(string, tag = "2")]
    pub broker_symbol: String,
    #[prost(enumeration = "ProtoAssetClass", tag = "3")]
    pub asset_class: i32,
    #[prost(string, tag = "4")]
    pub asset_class_other: String,
    #[prost(string, tag = "5")]
    pub name: String,
    #[prost(string, tag = "6")]
    pub exchange: String,
    #[prost(string, tag = "7")]
    pub status: String,
    #[prost(bool, tag = "8")]
    pub tradable: bool,
    #[prost(bool, tag = "9")]
    pub marginable: bool,
    #[prost(bool, tag = "10")]
    pub shortable: bool,
    #[prost(bool, tag = "11")]
    pub easy_to_borrow: bool,
    #[prost(bool, tag = "12")]
    pub fractionable: bool,
    #[prost(bool, tag = "13")]
    pub overnight_tradable: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, prost::Message)]
#[serde(default)]
pub struct ProtoMarketClock {
    #[prost(string, tag = "1")]
    pub timestamp_utc: String,
    #[prost(bool, tag = "2")]
    pub is_open: bool,
    #[prost(string, tag = "3")]
    pub next_open_utc: String,
    #[prost(string, tag = "4")]
    pub next_close_utc: String,
    #[prost(string, tag = "5")]
    pub session_phase: String,
    #[prost(bool, tag = "6")]
    pub can_trade_equities: bool,
    #[prost(bool, tag = "7")]
    pub can_trade_options: bool,
    #[prost(bool, tag = "8")]
    pub is_extended_hours: bool,
    #[prost(string, tag = "9")]
    pub schedule_mode: String,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoQuote {
    #[prost(string, tag = "1")]
    pub symbol: String,
    #[prost(message, optional, tag = "2")]
    pub bid_price: Option<DecimalValue>,
    #[prost(message, optional, tag = "3")]
    pub ask_price: Option<DecimalValue>,
    #[prost(message, optional, tag = "4")]
    pub last_price: Option<DecimalValue>,
    #[prost(string, tag = "5")]
    pub timestamp_utc: String,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoQuotesResponse {
    #[prost(message, repeated, tag = "1")]
    pub quotes: Vec<ProtoQuote>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoGetClockRequest {}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoGetClockResponse {
    #[prost(message, optional, tag = "1")]
    pub clock: Option<ProtoMarketClock>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoSubmitOrderRequest {
    #[prost(string, tag = "1")]
    pub plugin_id: String,
    #[prost(string, tag = "2")]
    pub symbol: String,
    #[prost(enumeration = "ProtoAssetClass", tag = "3")]
    pub asset_class: i32,
    #[prost(enumeration = "ProtoOrderSide", tag = "4")]
    pub side: i32,
    #[prost(enumeration = "ProtoOrderType", tag = "5")]
    pub order_type: i32,
    #[prost(enumeration = "ProtoOrderClass", tag = "6")]
    pub order_class: i32,
    #[prost(enumeration = "ProtoTimeInForce", tag = "7")]
    pub time_in_force: i32,
    #[prost(message, optional, tag = "8")]
    pub qty: Option<DecimalValue>,
    #[prost(message, optional, tag = "9")]
    pub notional: Option<DecimalValue>,
    #[prost(message, optional, tag = "10")]
    pub limit_price: Option<DecimalValue>,
    #[prost(message, optional, tag = "11")]
    pub stop_price: Option<DecimalValue>,
    #[prost(message, optional, tag = "12")]
    pub trail_percent: Option<DecimalValue>,
    #[prost(message, optional, tag = "13")]
    pub trail_price: Option<DecimalValue>,
    #[prost(bool, tag = "14")]
    pub extended_hours: bool,
    #[prost(string, tag = "15")]
    pub client_order_id: String,
    #[prost(enumeration = "ProtoPositionIntent", tag = "16")]
    pub position_intent: i32,
    #[prost(message, optional, tag = "17")]
    pub take_profit: Option<ProtoTakeProfitSpec>,
    #[prost(message, optional, tag = "18")]
    pub stop_loss: Option<ProtoStopLossSpec>,
    #[prost(message, optional, tag = "19")]
    pub reference_price: Option<DecimalValue>,
    #[prost(map = "string, string", tag = "20")]
    pub extra: HashMap<String, String>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoReplaceOrderRequest {
    #[prost(string, tag = "1")]
    pub order_id: String,
    #[prost(string, tag = "2")]
    pub plugin_id: String,
    #[prost(message, optional, tag = "3")]
    pub qty: Option<DecimalValue>,
    #[prost(enumeration = "ProtoTimeInForce", tag = "4")]
    pub time_in_force: i32,
    #[prost(message, optional, tag = "5")]
    pub limit_price: Option<DecimalValue>,
    #[prost(message, optional, tag = "6")]
    pub stop_price: Option<DecimalValue>,
    #[prost(message, optional, tag = "7")]
    pub trail: Option<DecimalValue>,
    #[prost(string, tag = "8")]
    pub client_order_id: String,
    #[prost(message, optional, tag = "9")]
    pub stop_limit_price: Option<DecimalValue>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoListOrdersRequest {
    #[prost(string, tag = "1")]
    pub status: String,
    #[prost(uint32, tag = "2")]
    pub limit: u32,
    #[prost(string, repeated, tag = "3")]
    pub symbols: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoListFillsRequest {
    #[prost(string, tag = "1")]
    pub symbol: String,
    #[prost(uint32, tag = "2")]
    pub limit: u32,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoGetAssetRequest {
    #[prost(string, tag = "1")]
    pub symbol: String,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoCancelOrderRequest {
    #[prost(string, tag = "1")]
    pub order_id: String,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoCancelOrderResponse {
    #[prost(bool, tag = "1")]
    pub canceled: bool,
    #[prost(string, tag = "2")]
    pub order_id: String,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoGetOrderByClientIdRequest {
    #[prost(string, tag = "1")]
    pub client_order_id: String,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoGetOrderByClientIdResponse {
    #[prost(bool, tag = "1")]
    pub found: bool,
    #[prost(message, optional, tag = "2")]
    pub order: Option<ProtoOrder>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoKillSwitchRequest {
    #[prost(bool, tag = "1")]
    pub enabled: bool,
    #[prost(string, tag = "2")]
    pub reason: String,
    #[prost(bool, tag = "3")]
    pub allow_risk_reducing_closes: bool,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoKillSwitchState {
    #[prost(bool, tag = "1")]
    pub enabled: bool,
    #[prost(string, tag = "2")]
    pub reason: String,
    #[prost(bool, tag = "3")]
    pub allow_risk_reducing_closes: bool,
    #[prost(string, tag = "4")]
    pub updated_at_utc: String,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoCredentialStatus {
    #[prost(string, tag = "1")]
    pub profile_id: String,
    #[prost(string, tag = "2")]
    pub plugin_id: String,
    #[prost(enumeration = "ProtoExecutionEnvironment", tag = "3")]
    pub environment: i32,
    #[prost(bool, tag = "4")]
    pub configured: bool,
    #[prost(string, repeated, tag = "5")]
    pub field_names: Vec<String>,
    #[prost(string, tag = "6")]
    pub updated_at_utc: String,
    #[prost(uint64, tag = "7")]
    pub revision: u64,
    #[prost(bool, tag = "8")]
    pub write_only: bool,
    #[prost(bool, tag = "9")]
    pub revealable: bool,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoListCredentialsStatusResponse {
    #[prost(bool, tag = "1")]
    pub write_only: bool,
    #[prost(bool, tag = "2")]
    pub revealable: bool,
    #[prost(message, repeated, tag = "3")]
    pub profiles: Vec<ProtoCredentialStatus>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoUserTradingPreferences {
    #[prost(string, repeated, tag = "1")]
    pub allowed_symbols: Vec<String>,
    #[prost(string, repeated, tag = "2")]
    pub blocked_symbols: Vec<String>,
    #[prost(bool, tag = "3")]
    pub allow_equities: bool,
    #[prost(bool, tag = "4")]
    pub allow_options: bool,
    #[prost(bool, tag = "5")]
    pub allow_short_equity: bool,
    #[prost(bool, tag = "6")]
    pub allow_extended_hours: bool,
    #[prost(bool, tag = "7")]
    pub allow_fractional_shares: bool,
    #[prost(bool, tag = "8")]
    pub allow_naked_short_calls: bool,
    #[prost(message, optional, tag = "9")]
    pub max_order_notional: Option<DecimalValue>,
    #[prost(message, optional, tag = "10")]
    pub max_single_position_pct: Option<DecimalValue>,
    #[prost(message, optional, tag = "11")]
    pub max_daily_loss: Option<DecimalValue>,
    #[prost(message, optional, tag = "12")]
    pub max_drawdown_pct: Option<DecimalValue>,
    #[prost(uint32, tag = "13")]
    pub max_orders_per_day: u32,
    #[prost(bool, tag = "14")]
    pub require_approval: bool,
    #[prost(message, optional, tag = "15")]
    pub approval_threshold_usd: Option<DecimalValue>,
    #[prost(string, tag = "16")]
    pub updated_at_utc: String,
    #[prost(bool, optional, tag = "17")]
    pub require_bracket_on_entry: Option<bool>,
    #[prost(string, optional, tag = "18")]
    pub wash_sale_policy: Option<String>,
    #[prost(message, optional, tag = "19")]
    pub target_invested_cap_usd: Option<DecimalValue>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoTradeAlert {
    #[prost(string, tag = "1")]
    pub alert_id: String,
    #[prost(string, tag = "2")]
    pub kind: String,
    #[prost(string, tag = "3")]
    pub plugin_id: String,
    #[prost(enumeration = "ProtoExecutionEnvironment", tag = "4")]
    pub environment: i32,
    #[prost(string, tag = "5")]
    pub symbol: String,
    #[prost(string, tag = "6")]
    pub client_order_id: String,
    #[prost(string, tag = "7")]
    pub broker_order_id: String,
    #[prost(message, optional, tag = "8")]
    pub notional: Option<DecimalValue>,
    #[prost(string, tag = "9")]
    pub detail: String,
    #[prost(string, tag = "10")]
    pub occurred_at_utc: String,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoListTradeAlertsResponse {
    #[prost(message, repeated, tag = "1")]
    pub alerts: Vec<ProtoTradeAlert>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoPendingApprovalOrder {
    #[prost(string, tag = "1")]
    pub approval_id: String,
    #[prost(string, tag = "2")]
    pub plugin_id: String,
    #[prost(enumeration = "ProtoExecutionEnvironment", tag = "3")]
    pub environment: i32,
    #[prost(string, tag = "4")]
    pub canonical_symbol: String,
    #[prost(message, optional, tag = "5")]
    pub estimated_notional: Option<DecimalValue>,
    #[prost(string, tag = "6")]
    pub reason: String,
    #[prost(string, tag = "7")]
    pub status: String,
    #[prost(string, tag = "8")]
    pub created_at_utc: String,
    #[prost(string, tag = "9")]
    pub resolved_at_utc: String,
    #[prost(string, tag = "10")]
    pub resolution_note: String,
    #[prost(string, tag = "11")]
    pub broker_order_id: String,
    #[prost(message, optional, tag = "12")]
    pub request: Option<ProtoSubmitOrderRequest>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProtoListApprovalsResponse {
    #[prost(message, repeated, tag = "1")]
    pub approvals: Vec<ProtoPendingApprovalOrder>,
}
