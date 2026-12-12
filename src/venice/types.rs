//! Wire types for Venice's `GET /api/v1/api_keys/rate_limits` response.

use serde::Deserialize;

use crate::error::{AppError, Result};
use crate::usage::VeniceSnapshot;

#[derive(Debug, Clone, Deserialize)]
pub struct Envelope {
    pub data: BalanceData,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BalanceData {
    #[serde(rename = "accessPermitted")]
    pub access_permitted: bool,
    pub balances: Balances,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Balances {
    #[serde(rename = "USD", deserialize_with = "finite_nonnegative")]
    pub usd: f64,
    #[serde(rename = "DIEM", deserialize_with = "finite_nonnegative")]
    pub diem: f64,
    #[serde(rename = "BUNDLED_CREDITS", deserialize_with = "finite_nonnegative")]
    pub bundled_credits: f64,
}

fn finite_nonnegative<'de, D>(deserializer: D) -> std::result::Result<f64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = f64::deserialize(deserializer)?;
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(serde::de::Error::custom(
            "Venice balance must be finite and non-negative",
        ))
    }
}

impl BalanceData {
    pub fn into_snapshot(self) -> VeniceSnapshot {
        VeniceSnapshot {
            usd: self.balances.usd,
            diem: self.balances.diem,
            bundled_credits: self.balances.bundled_credits,
            access_permitted: self.access_permitted,
        }
    }
}

pub fn parse_snapshot(bytes: &[u8]) -> Result<VeniceSnapshot> {
    let envelope: Envelope = serde_json::from_slice(bytes)
        .map_err(|e| AppError::Schema(format!("venice rate-limits response: {e}")))?;
    Ok(envelope.data.into_snapshot())
}
