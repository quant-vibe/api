//! Zero-mock round-trip tests covering every `quantvibe.trade_gateway.v1` message and oneof.

use quantvibe_trade_gateway_proto::{
    decode_proto, encode_proto, DecimalValue, FillAuditEvent, PluginRpcRequest,
    PluginRpcRequestPayload, PluginRpcResponse, PluginRpcResponsePayload, ProtoAccount, ProtoAsset,
    ProtoAssetClass, ProtoCancelOrderRequest, ProtoCancelOrderResponse, ProtoCredentialFieldSpec,
    ProtoCredentialStatus, ProtoEmpty, ProtoExecutionEnvironment, ProtoFill, ProtoGatewayRpcError,
    ProtoGetAssetRequest, ProtoGetClockRequest, ProtoGetClockResponse,
    ProtoGetOrderByClientIdRequest, ProtoGetOrderByClientIdResponse, ProtoHealthStatus,
    ProtoKillSwitchRequest, ProtoKillSwitchState, ProtoListApprovalsResponse,
    ProtoListCredentialsStatusResponse, ProtoListFillsRequest, ProtoListFillsResponse,
    ProtoListOrdersRequest, ProtoListOrdersResponse, ProtoListPluginsResponse,
    ProtoListPositionsResponse, ProtoListTradeAlertsResponse, ProtoMarketClock, ProtoOrder,
    ProtoOrderClass, ProtoOrderSide, ProtoOrderStatus, ProtoOrderType, ProtoPendingApprovalOrder,
    ProtoPluginCapabilities, ProtoPluginMetadata, ProtoPluginTransport, ProtoPosition,
    ProtoPositionIntent, ProtoQuote, ProtoQuotesResponse, ProtoReplaceOrderRequest,
    ProtoStopLossSpec, ProtoSubmitOrderRequest, ProtoTakeProfitSpec, ProtoTimeInForce,
    ProtoTradeAlert, ProtoUserTradingPreferences, UtcTimestamp,
};
use std::collections::HashMap;

#[test]
fn all_gateway_messages_and_rpc_oneofs_round_trip_without_loss() {
    let ts = UtcTimestamp {
        seconds: 1_760_000_123,
        nanos: 456_789_000,
    };
    let dec = DecimalValue::from_scaled_nanos(12_345_000_000).expect("dec");

    let order = ProtoOrder {
        id: "ord-1".to_string(),
        client_order_id: "cli-1".to_string(),
        plugin_id: "broker-1".to_string(),
        symbol: "AAPL".to_string(),
        broker_symbol: "AAPL".to_string(),
        asset_class: ProtoAssetClass::UsEquity as i32,
        asset_class_other: String::new(),
        side: ProtoOrderSide::Buy as i32,
        order_type: ProtoOrderType::Limit as i32,
        order_class: ProtoOrderClass::Bracket as i32,
        time_in_force: ProtoTimeInForce::Day as i32,
        qty: Some(dec),
        notional: None,
        filled_qty: Some(DecimalValue { units: 5, nanos: 0 }),
        filled_avg_price: Some(DecimalValue {
            units: 199,
            nanos: 500_000_000,
        }),
        limit_price: Some(DecimalValue {
            units: 200,
            nanos: 0,
        }),
        stop_price: None,
        extended_hours: false,
        status: ProtoOrderStatus::PartiallyFilled as i32,
        raw_status: "partially_filled".to_string(),
        position_intent: ProtoPositionIntent::BuyToOpen as i32,
        submitted_at_utc: "2026-01-01T14:30:00Z".to_string(),
        filled_at_utc: String::new(),
        parent_order_id: String::new(),
        legs: vec![],
        replaces: String::new(),
        replaced_by: String::new(),
    };
    assert_eq!(
        decode_proto::<ProtoOrder>(&encode_proto(&order)).unwrap(),
        order
    );

    let prefs = ProtoUserTradingPreferences {
        allowed_symbols: vec!["AAPL".to_string(), "MSFT".to_string()],
        blocked_symbols: vec!["GME".to_string()],
        allow_equities: true,
        allow_options: false,
        allow_short_equity: false,
        allow_extended_hours: true,
        allow_fractional_shares: true,
        allow_naked_short_calls: false,
        max_order_notional: Some(DecimalValue {
            units: 25_000,
            nanos: 0,
        }),
        max_single_position_pct: Some(DecimalValue::from_scaled_nanos(250_000_000).unwrap()),
        max_daily_loss: Some(DecimalValue {
            units: 1_000,
            nanos: 0,
        }),
        max_drawdown_pct: Some(DecimalValue::from_scaled_nanos(100_000_000).unwrap()),
        max_orders_per_day: 25,
        require_approval: true,
        approval_threshold_usd: Some(DecimalValue {
            units: 5_000,
            nanos: 0,
        }),
        updated_at_utc: "2026-01-01T00:00:00Z".to_string(),
        require_bracket_on_entry: Some(true),
        wash_sale_policy: Some("warn".to_string()),
        target_invested_cap_usd: Some(DecimalValue {
            units: 100_000,
            nanos: 0,
        }),
    };
    assert_eq!(
        decode_proto::<ProtoUserTradingPreferences>(&encode_proto(&prefs)).unwrap(),
        prefs
    );

    let alert = ProtoTradeAlert {
        alert_id: "alrt-1".to_string(),
        kind: "notional_limit".to_string(),
        plugin_id: "broker-1".to_string(),
        environment: ProtoExecutionEnvironment::Live as i32,
        symbol: "NVDA".to_string(),
        client_order_id: "cli-2".to_string(),
        broker_order_id: "brk-2".to_string(),
        notional: Some(dec),
        detail: "threshold crossed".to_string(),
        occurred_at_utc: "2026-01-01T15:00:00Z".to_string(),
    };
    let alerts_resp = ProtoListTradeAlertsResponse {
        alerts: vec![alert],
    };
    assert_eq!(
        decode_proto::<ProtoListTradeAlertsResponse>(&encode_proto(&alerts_resp)).unwrap(),
        alerts_resp
    );

    let mut extra = HashMap::new();
    extra.insert("route".to_string(), "iex".to_string());
    let submit = ProtoSubmitOrderRequest {
        plugin_id: "broker-1".to_string(),
        symbol: "MSFT".to_string(),
        asset_class: ProtoAssetClass::UsEquity as i32,
        side: ProtoOrderSide::Buy as i32,
        order_type: ProtoOrderType::Limit as i32,
        order_class: ProtoOrderClass::Bracket as i32,
        time_in_force: ProtoTimeInForce::Day as i32,
        qty: Some(dec),
        notional: None,
        limit_price: Some(DecimalValue {
            units: 400,
            nanos: 0,
        }),
        stop_price: None,
        trail_percent: None,
        trail_price: None,
        extended_hours: false,
        client_order_id: "cli-3".to_string(),
        position_intent: ProtoPositionIntent::BuyToOpen as i32,
        take_profit: Some(ProtoTakeProfitSpec {
            limit_price: Some(DecimalValue {
                units: 440,
                nanos: 0,
            }),
        }),
        stop_loss: Some(ProtoStopLossSpec {
            stop_price: Some(DecimalValue {
                units: 380,
                nanos: 0,
            }),
            limit_price: Some(DecimalValue {
                units: 379,
                nanos: 0,
            }),
        }),
        reference_price: Some(DecimalValue {
            units: 399,
            nanos: 0,
        }),
        extra,
    };
    assert_eq!(
        decode_proto::<ProtoSubmitOrderRequest>(&encode_proto(&submit)).unwrap(),
        submit
    );

    let approval = ProtoPendingApprovalOrder {
        approval_id: "appr-1".to_string(),
        plugin_id: "broker-1".to_string(),
        environment: ProtoExecutionEnvironment::Live as i32,
        canonical_symbol: "MSFT".to_string(),
        estimated_notional: Some(dec),
        reason: "above notional threshold".to_string(),
        status: "pending".to_string(),
        created_at_utc: "2026-01-01T15:00:00Z".to_string(),
        resolved_at_utc: String::new(),
        resolution_note: String::new(),
        broker_order_id: String::new(),
        request: Some(submit.clone()),
    };
    let approvals = ProtoListApprovalsResponse {
        approvals: vec![approval],
    };
    assert_eq!(
        decode_proto::<ProtoListApprovalsResponse>(&encode_proto(&approvals)).unwrap(),
        approvals
    );

    let metadata = ProtoPluginMetadata {
        id: "broker-1".to_string(),
        name: "Sample Broker".to_string(),
        version: "1.0.0".to_string(),
        protocol_version: "1".to_string(),
        transport: ProtoPluginTransport::HttpProtobuf as i32,
        environment: ProtoExecutionEnvironment::Paper as i32,
        description: "Paper/live execution adapter".to_string(),
        capabilities: Some(ProtoPluginCapabilities {
            supports_paper: true,
            supports_live: true,
            supports_equities: true,
            supports_options: true,
            supports_fractional: true,
            supports_extended_hours: true,
            supports_bracket_orders: true,
            supports_oco_orders: false,
            supports_order_replace: true,
        }),
        credential_fields: vec![ProtoCredentialFieldSpec {
            name: "api_key".to_string(),
            label: "API Key".to_string(),
            required: true,
            secret: true,
            placeholder: "pk_test_placeholder".to_string(),
        }],
    };
    let plugins = ProtoListPluginsResponse {
        default_plugin: "broker-1".to_string(),
        plugins: vec![metadata.clone()],
    };
    assert_eq!(
        decode_proto::<ProtoListPluginsResponse>(&encode_proto(&plugins)).unwrap(),
        plugins
    );

    let creds = ProtoListCredentialsStatusResponse {
        write_only: true,
        revealable: false,
        profiles: vec![ProtoCredentialStatus {
            profile_id: "prof-1".to_string(),
            plugin_id: "broker-1".to_string(),
            environment: ProtoExecutionEnvironment::Paper as i32,
            configured: true,
            field_names: vec!["api_key".to_string()],
            updated_at_utc: "2026-01-01T00:00:00Z".to_string(),
            revision: 3,
            write_only: true,
            revealable: false,
        }],
    };
    assert_eq!(
        decode_proto::<ProtoListCredentialsStatusResponse>(&encode_proto(&creds)).unwrap(),
        creds
    );

    // MarketClock JSON backward compatibility with #[serde(default)] for omitted optional fields.
    let clock_from_minimal_json: ProtoMarketClock = serde_json::from_str(r#"{"is_open":true}"#)
        .expect("ProtoMarketClock #[serde(default)] compatibility");
    assert!(clock_from_minimal_json.is_open);
    assert!(clock_from_minimal_json.schedule_mode.is_empty());

    // Quotes standalone round-trip.
    let quotes = ProtoQuotesResponse {
        quotes: vec![ProtoQuote {
            symbol: "AAPL".to_string(),
            bid_price: Some(dec),
            ask_price: Some(dec),
            last_price: Some(dec),
            timestamp_utc: "2026-01-01T15:00:00Z".to_string(),
        }],
    };
    assert_eq!(
        decode_proto::<ProtoQuotesResponse>(&encode_proto(&quotes)).unwrap(),
        quotes
    );

    // Round-trip request & response envelopes across all RPC oneof variants.
    let requests = vec![
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 1,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::Metadata(ProtoEmpty {})),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 2,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::Health(ProtoEmpty {})),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 3,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::GetAccount(ProtoEmpty {})),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 4,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::ListPositions(ProtoEmpty {})),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 5,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::ListOrders(
                ProtoListOrdersRequest {
                    status: "open".to_string(),
                    limit: 50,
                    symbols: vec!["AAPL".to_string()],
                },
            )),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 6,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::ListFills(ProtoListFillsRequest {
                symbol: "AAPL".to_string(),
                limit: 25,
            })),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 7,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::GetAsset(ProtoGetAssetRequest {
                symbol: "SPY".to_string(),
            })),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 8,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::SubmitOrder(submit)),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 9,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::CancelOrder(
                ProtoCancelOrderRequest {
                    order_id: "ord-1".to_string(),
                },
            )),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 10,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::ReplaceOrder(
                ProtoReplaceOrderRequest {
                    order_id: "ord-1".to_string(),
                    plugin_id: "broker-1".to_string(),
                    qty: Some(dec),
                    time_in_force: ProtoTimeInForce::Gtc as i32,
                    limit_price: Some(dec),
                    stop_price: None,
                    trail: None,
                    client_order_id: "cli-4".to_string(),
                    stop_limit_price: None,
                },
            )),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 11,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::GetOrderByClientId(
                ProtoGetOrderByClientIdRequest {
                    client_order_id: "cli-1".to_string(),
                },
            )),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 12,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::SetKillSwitch(
                ProtoKillSwitchRequest {
                    enabled: true,
                    reason: "risk halt".to_string(),
                    allow_risk_reducing_closes: true,
                },
            )),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 13,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::GetCredentialsStatus(ProtoEmpty {})),
        },
        PluginRpcRequest {
            protocol_version: "1".to_string(),
            request_id: 14,
            plugin_id: "broker-1".to_string(),
            payload: Some(PluginRpcRequestPayload::GetClock(ProtoGetClockRequest {})),
        },
    ];
    for req in requests {
        assert_eq!(
            decode_proto::<PluginRpcRequest>(&encode_proto(&req)).unwrap(),
            req
        );
    }

    let responses = vec![
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 1,
            payload: Some(PluginRpcResponsePayload::Error(ProtoGatewayRpcError {
                error_code: "RATE_LIMITED".to_string(),
                http_status: 429,
                message: "retry after 1s".to_string(),
            })),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 2,
            payload: Some(PluginRpcResponsePayload::Metadata(metadata)),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 3,
            payload: Some(PluginRpcResponsePayload::Health(ProtoHealthStatus {
                ok: true,
                plugin_id: "broker-1".to_string(),
                environment: ProtoExecutionEnvironment::Paper as i32,
                message: "healthy".to_string(),
                latency_ms: Some(12),
            })),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 4,
            payload: Some(PluginRpcResponsePayload::Account(ProtoAccount {
                plugin_id: "broker-1".to_string(),
                environment: ProtoExecutionEnvironment::Paper as i32,
                account_id: "acct-1".to_string(),
                account_label: "Paper Main".to_string(),
                status: "ACTIVE".to_string(),
                currency: "USD".to_string(),
                cash: Some(dec),
                buying_power: Some(dec),
                equity: Some(dec),
                non_marginable_buying_power: Some(dec),
                last_equity: Some(dec),
                options_trading_level: 2,
                shorting_enabled: true,
                trading_blocked: false,
                account_blocked: false,
                trade_suspended_by_user: false,
                pattern_day_trader: false,
                daytrade_count: 0,
            })),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 5,
            payload: Some(PluginRpcResponsePayload::Positions(
                ProtoListPositionsResponse {
                    positions: vec![ProtoPosition {
                        symbol: "AAPL".to_string(),
                        broker_symbol: "AAPL".to_string(),
                        asset_class: ProtoAssetClass::UsEquity as i32,
                        asset_class_other: String::new(),
                        qty: Some(dec),
                        avg_entry_price: Some(dec),
                        current_price: Some(dec),
                        market_value: Some(dec),
                        unrealized_pl: Some(dec),
                        cost_basis: Some(dec),
                        qty_available: Some(DecimalValue {
                            units: 7,
                            nanos: 500_000_000,
                        }),
                    }],
                },
            )),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 6,
            payload: Some(PluginRpcResponsePayload::Orders(ProtoListOrdersResponse {
                orders: vec![order.clone()],
            })),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 7,
            payload: Some(PluginRpcResponsePayload::Fills(ProtoListFillsResponse {
                fills: vec![ProtoFill {
                    id: "fill-1".to_string(),
                    order_id: "ord-1".to_string(),
                    client_order_id: "cli-1".to_string(),
                    plugin_id: "broker-1".to_string(),
                    symbol: "AAPL".to_string(),
                    broker_symbol: "AAPL".to_string(),
                    side: ProtoOrderSide::Buy as i32,
                    qty: Some(dec),
                    price: Some(dec),
                    executed_at_utc: "2026-01-01T15:00:00Z".to_string(),
                }],
            })),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 8,
            payload: Some(PluginRpcResponsePayload::Asset(ProtoAsset {
                symbol: "SPY".to_string(),
                broker_symbol: "SPY".to_string(),
                asset_class: ProtoAssetClass::UsEquity as i32,
                asset_class_other: String::new(),
                name: "SPDR S&P 500".to_string(),
                exchange: "ARCA".to_string(),
                status: "active".to_string(),
                tradable: true,
                marginable: true,
                shortable: true,
                easy_to_borrow: true,
                fractionable: true,
                overnight_tradable: false,
            })),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 9,
            payload: Some(PluginRpcResponsePayload::Order(order.clone())),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 10,
            payload: Some(PluginRpcResponsePayload::CancelOrder(
                ProtoCancelOrderResponse {
                    canceled: true,
                    order_id: "ord-1".to_string(),
                },
            )),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 11,
            payload: Some(PluginRpcResponsePayload::OrderByClientId(
                ProtoGetOrderByClientIdResponse {
                    found: true,
                    order: Some(order),
                },
            )),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 12,
            payload: Some(PluginRpcResponsePayload::KillSwitch(ProtoKillSwitchState {
                enabled: true,
                reason: "risk halt".to_string(),
                allow_risk_reducing_closes: true,
                updated_at_utc: "2026-01-01T15:00:00Z".to_string(),
            })),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 13,
            payload: Some(PluginRpcResponsePayload::CredentialsStatus(creds)),
        },
        PluginRpcResponse {
            protocol_version: "1".to_string(),
            request_id: 14,
            payload: Some(PluginRpcResponsePayload::Clock(ProtoGetClockResponse {
                clock: Some(ProtoMarketClock {
                    timestamp_utc: "2026-01-01T15:00:00Z".to_string(),
                    is_open: true,
                    next_open_utc: "2026-01-02T14:30:00Z".to_string(),
                    next_close_utc: "2026-01-01T21:00:00Z".to_string(),
                    session_phase: "regular".to_string(),
                    can_trade_equities: true,
                    can_trade_options: true,
                    is_extended_hours: false,
                    schedule_mode: "normal".to_string(),
                }),
            })),
        },
    ];
    for resp in responses {
        assert_eq!(
            decode_proto::<PluginRpcResponse>(&encode_proto(&resp)).unwrap(),
            resp
        );
    }

    // FillAuditEvent round-trip + unknown trailing wire field tolerance.
    let audit = FillAuditEvent {
        event_id: "evt-9".to_string(),
        event_kind: "fill".to_string(),
        plugin_id: "broker-1".to_string(),
        environment: ProtoExecutionEnvironment::Paper as i32,
        account_scope: "paper:acct-1".to_string(),
        client_order_id: "cli-1".to_string(),
        broker_order_id: "brk-1".to_string(),
        symbol: "AAPL".to_string(),
        broker_symbol: "AAPL".to_string(),
        side: ProtoOrderSide::Buy as i32,
        qty: Some(dec),
        price: Some(dec),
        status: "filled".to_string(),
        detail: "full fill".to_string(),
        occurred_at_utc: Some(ts),
    };
    let mut audit_wire = encode_proto(&audit);
    // Append unknown tag 99 varint 1 (forward-compatible server evolution).
    audit_wire.extend_from_slice(&[0x98, 0x06, 0x01]);
    assert_eq!(decode_proto::<FillAuditEvent>(&audit_wire).unwrap(), audit);
}

#[test]
fn pending_replace_replaces_replaced_by_and_qty_available_roundtrip_wire_tags() {
    assert_eq!(ProtoOrderStatus::PendingReplace as i32, 8);
    assert_eq!(
        ProtoOrderStatus::try_from(8).unwrap(),
        ProtoOrderStatus::PendingReplace
    );

    let pos = ProtoPosition {
        symbol: "AAPL".to_string(),
        broker_symbol: "AAPL".to_string(),
        asset_class: ProtoAssetClass::UsEquity as i32,
        qty: Some(DecimalValue {
            units: 100,
            nanos: 0,
        }),
        qty_available: Some(DecimalValue {
            units: 60,
            nanos: 500_000_000,
        }),
        ..ProtoPosition::default()
    };
    let pos_bytes = encode_proto(&pos);
    // Field 11 length-delimited key: (11 << 3) | 2 = 90 (0x5a).
    assert!(
        pos_bytes.contains(&0x5a),
        "encoded ProtoPosition must carry tag 11 (qty_available)"
    );
    let pos_decoded: ProtoPosition = decode_proto(&pos_bytes).unwrap();
    assert_eq!(pos_decoded, pos);

    // Omitted qty_available decodes backwards-compatibly to None.
    let legacy_pos = ProtoPosition {
        symbol: "MSFT".to_string(),
        qty: Some(DecimalValue {
            units: 10,
            nanos: 0,
        }),
        ..ProtoPosition::default()
    };
    let legacy_pos_decoded: ProtoPosition = decode_proto(&encode_proto(&legacy_pos)).unwrap();
    assert_eq!(legacy_pos_decoded.qty_available, None);

    let order = ProtoOrder {
        id: "ord-new-2".to_string(),
        symbol: "AAPL".to_string(),
        status: ProtoOrderStatus::PendingReplace as i32,
        raw_status: "pending_replace".to_string(),
        replaces: "ord-old-1".to_string(),
        replaced_by: "ord-next-3".to_string(),
        ..ProtoOrder::default()
    };
    let order_bytes = encode_proto(&order);
    let order_decoded: ProtoOrder = decode_proto(&order_bytes).unwrap();
    assert_eq!(order_decoded, order);
    assert_eq!(
        order_decoded.status,
        ProtoOrderStatus::PendingReplace as i32
    );
    assert_eq!(order_decoded.replaces, "ord-old-1");
    assert_eq!(order_decoded.replaced_by, "ord-next-3");
}
