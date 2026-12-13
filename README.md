# quant-vibe/api

Public, Apache-2.0 licensed Protobuf wire contracts and shared plugin transport crates for the QuantVibe ecosystem.

## Workspace Layout

- `proto/quantvibe/trade_gateway/v1/trade_gateway.proto` — Canonical public schema for the QuantVibe Trade Gateway wire protocol.
- `crates/quantvibe-trade-gateway-proto` — Pure-Rust, WASM-safe `prost` wire types matching `trade_gateway.v1` tag-for-tag (zero `protoc` build dependency, exact `10^-9` fixed-point `DecimalValue` with `serde` support, `ProtoMarketClock` with `#[serde(default)]`).
- `crates/proto-plugin-transport` — Shared Protobuf plugin transport primitives:
  - **WASM-safe core (`--no-default-features`)**: bounded length-prefixed framing (`be_u32` and `varint32`) and pure-Rust URL/IP SSRF policy guards (`UrlPolicy`, `validate_plugin_url`, `classify_non_global_ip`) with non-echoing URL errors.
  - **Native `http` feature (default)**: `HttpProtobufClient` with `tokio::net::lookup_host` DNS validation, `reqwest::ClientBuilder::resolve_to_addrs` pinning against DNS rebinding, disabled redirects, 8 MiB streaming + decompressed gzip response cap, 512-byte error body truncation, and async `tokio::io` framing helpers.

## Verification

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo clippy --workspace --all-targets --no-default-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo test --workspace --no-default-features --locked
cargo check --locked --target wasm32-unknown-unknown --no-default-features \
  -p proto-plugin-transport -p quantvibe-trade-gateway-proto
```

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
