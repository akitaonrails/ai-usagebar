//! Wire types for Venice's documented inference-key balance response.

use serde::Deserialize;

use crate::error::{AppError, Result};
use crate::usage::{VeniceSnapshot, finite_amount};

#[derive(Deserialize)]
struct Envelope {
    data: BalanceData,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BalanceData {
    access_permitted: bool,
    balances: Balances,
}

#[derive(Deserialize)]
struct Balances {
    #[serde(rename = "USD")]
    usd: f64,
    #[serde(rename = "DIEM")]
    diem: f64,
    #[serde(rename = "BUNDLED_CREDITS")]
    bundled_credits: f64,
}

pub(super) fn validate_snapshot(snap: VeniceSnapshot) -> Result<VeniceSnapshot> {
    finite_amount("Venice", "USD", snap.usd)?;
    finite_amount("Venice", "DIEM", snap.diem)?;
    finite_amount("Venice", "BUNDLED_CREDITS", snap.bundled_credits)?;
    Ok(snap)
}

pub(super) fn parse_snapshot(bytes: &[u8]) -> Result<VeniceSnapshot> {
    let Envelope { data } = serde_json::from_slice(bytes).map_err(|_| {
        AppError::Schema(
            "Venice response did not contain the expected balances and access status".into(),
        )
    })?;
    validate_snapshot(VeniceSnapshot {
        usd: data.balances.usd,
        diem: data.balances.diem,
        bundled_credits: data.balances.bundled_credits,
        access_permitted: data.access_permitted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_separate_balances_without_losing_fractions_or_blocked_access() {
        let snapshot = parse_snapshot(
            br#"{
          "data": {
            "accessPermitted": false,
            "balances": {"USD": -1.25, "DIEM": 100.023, "BUNDLED_CREDITS": 2.125}
          }
        }"#,
        )
        .unwrap();
        assert_eq!(snapshot.usd, -1.25);
        assert_eq!(snapshot.diem, 100.023);
        assert_eq!(snapshot.bundled_credits, 2.125);
        assert!(!snapshot.access_permitted);
    }

    #[test]
    fn never_turns_invalid_missing_or_non_numeric_balances_into_zero() {
        for response in [
            r#"{"data":{"accessPermitted":true,"balances":{"USD":0,"DIEM":0}}}"#,
            r#"{"data":{"accessPermitted":true,"balances":{"USD":"0","DIEM":0,"BUNDLED_CREDITS":0}}}"#,
            r#"{"data":{"accessPermitted":true,"balances":{"USD":0,"DIEM":1e999,"BUNDLED_CREDITS":0}}}"#,
            r#"{"data":{"accessPermitted":null,"balances":{"USD":0,"DIEM":0,"BUNDLED_CREDITS":0}}}"#,
        ] {
            assert!(matches!(
                parse_snapshot(response.as_bytes()),
                Err(AppError::Schema(_))
            ));
        }
    }
}
