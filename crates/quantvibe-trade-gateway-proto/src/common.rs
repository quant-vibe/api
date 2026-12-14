//! Shared scalar/value wire types and enumerations for `quantvibe.trade_gateway.v1`.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Fixed-point nano-scale factor (`10^9`).
pub const NANOS_PER_UNIT: i128 = 1_000_000_000;

/// Maximum valid absolute value of `DecimalValue::nanos`.
pub const MAX_ABS_NANOS: u32 = 999_999_999;

/// Validation and conversion errors for [`DecimalValue`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DecimalValueError {
    /// `nanos` fell outside `-999_999_999..=999_999_999`.
    #[error("DecimalValue nanos out of range: {0}")]
    NanosOutOfRange(i32),

    /// `units` and `nanos` had opposite non-zero signs.
    #[error("DecimalValue sign mismatch: units={units}, nanos={nanos}")]
    SignMismatch { units: i64, nanos: i32 },

    /// The fixed-point value could not fit in the target integer representation.
    #[error("DecimalValue overflow")]
    Overflow,
}

/// Exact fixed-point decimal (`value = units + nanos * 10^-9`).
/// Wire-compatible with `quantvibe.trade_gateway.v1.DecimalValue`.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, prost::Message)]
pub struct DecimalValue {
    #[prost(int64, tag = "1")]
    pub units: i64,
    #[prost(int32, tag = "2")]
    pub nanos: i32,
}

impl DecimalValue {
    /// Construct a [`DecimalValue`] from an exact `10^-9`-scaled `i128` value.
    pub fn from_scaled_nanos(raw: i128) -> Result<Self, DecimalValueError> {
        let units_i128 = raw / NANOS_PER_UNIT;
        let nanos_i128 = raw % NANOS_PER_UNIT;
        let units = i64::try_from(units_i128).map_err(|_| DecimalValueError::Overflow)?;
        Ok(Self {
            units,
            nanos: nanos_i128 as i32,
        })
    }

    /// Validate and convert this [`DecimalValue`] into an exact `10^-9`-scaled `i128` value.
    ///
    /// Uses `unsigned_abs()` so `i32::MIN` fails cleanly with [`DecimalValueError::NanosOutOfRange`]
    /// instead of overflowing in debug builds.
    pub fn to_scaled_nanos(self) -> Result<i128, DecimalValueError> {
        if self.nanos.unsigned_abs() > MAX_ABS_NANOS {
            return Err(DecimalValueError::NanosOutOfRange(self.nanos));
        }
        if (self.units > 0 && self.nanos < 0) || (self.units < 0 && self.nanos > 0) {
            return Err(DecimalValueError::SignMismatch {
                units: self.units,
                nanos: self.nanos,
            });
        }
        i128::from(self.units)
            .checked_mul(NANOS_PER_UNIT)
            .and_then(|u| u.checked_add(i128::from(self.nanos)))
            .ok_or(DecimalValueError::Overflow)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, prost::Message)]
pub struct UtcTimestamp {
    #[prost(int64, tag = "1")]
    pub seconds: i64,
    #[prost(int32, tag = "2")]
    pub nanos: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, prost::Enumeration)]
#[repr(i32)]
pub enum ProtoExecutionEnvironment {
    Unspecified = 0,
    Paper = 1,
    Live = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, prost::Enumeration)]
#[repr(i32)]
pub enum ProtoAssetClass {
    Unspecified = 0,
    UsEquity = 1,
    UsOption = 2,
    Crypto = 3,
    Other = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, prost::Enumeration)]
#[repr(i32)]
pub enum ProtoOrderSide {
    Unspecified = 0,
    Buy = 1,
    Sell = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, prost::Enumeration)]
#[repr(i32)]
pub enum ProtoOrderType {
    Unspecified = 0,
    Market = 1,
    Limit = 2,
    Stop = 3,
    StopLimit = 4,
    TrailingStop = 5,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, prost::Enumeration)]
#[repr(i32)]
pub enum ProtoOrderClass {
    Unspecified = 0,
    Simple = 1,
    Bracket = 2,
    Oco = 3,
    Oto = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, prost::Enumeration)]
#[repr(i32)]
pub enum ProtoTimeInForce {
    Unspecified = 0,
    Day = 1,
    Gtc = 2,
    Opg = 3,
    Cls = 4,
    Ioc = 5,
    Fok = 6,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, prost::Enumeration)]
#[repr(i32)]
pub enum ProtoPositionIntent {
    Unspecified = 0,
    BuyToOpen = 1,
    BuyToClose = 2,
    SellToOpen = 3,
    SellToClose = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, prost::Enumeration)]
#[repr(i32)]
pub enum ProtoOrderStatus {
    Unspecified = 0,
    New = 1,
    Submitted = 2,
    PartiallyFilled = 3,
    Filled = 4,
    Canceled = 5,
    Expired = 6,
    Rejected = 7,
    PendingReplace = 8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, prost::Enumeration)]
#[repr(i32)]
pub enum ProtoPluginTransport {
    Unspecified = 0,
    Builtin = 1,
    StdioProtobuf = 2,
    HttpProtobuf = 3,
    CloudflareWorker = 4,
}
