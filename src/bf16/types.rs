//! Wire types for BF16's `/v1/me` account response.

use serde::Deserialize;

use crate::error::{AppError, Result};
use crate::usage::{Bf16Concurrency, Bf16Snapshot, finite_amount};

#[derive(Deserialize)]
struct Envelope {
    balance: Balance,
    #[serde(default)]
    tier: Option<Tier>,
    #[serde(default)]
    concurrency: Option<Concurrency>,
}

#[derive(Deserialize)]
struct Balance {
    available_usd: f64,
    #[serde(default)]
    reserved_usd: Option<f64>,
}

#[derive(Deserialize)]
struct Tier {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    requests_per_minute: Option<u64>,
}

#[derive(Deserialize)]
struct Concurrency {
    in_use: u64,
    limit: u64,
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.and_then(|s| {
        let line = crate::display::sanitize_untrusted_line(&s);
        let trimmed = line.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    })
}

pub(super) fn validate_snapshot(snap: Bf16Snapshot) -> Result<Bf16Snapshot> {
    finite_amount("BF16", "available_usd", snap.available_usd)?;
    if let Some(reserved) = snap.reserved_usd {
        finite_amount("BF16", "reserved_usd", reserved)?;
        if reserved < 0.0 {
            return Err(AppError::Schema(
                "BF16 reported a negative reserved balance".into(),
            ));
        }
    }
    Ok(snap)
}

pub(super) fn parse_snapshot(bytes: &[u8]) -> Result<Bf16Snapshot> {
    let Envelope {
        balance,
        tier,
        concurrency,
    } = serde_json::from_slice(bytes).map_err(|_| {
        AppError::Schema("BF16 response did not contain the expected account balance".into())
    })?;
    let (tier_id, tier_name, requests_per_minute) = match tier {
        Some(tier) => (
            non_empty(tier.id),
            non_empty(tier.name),
            tier.requests_per_minute,
        ),
        None => (None, None, None),
    };
    let concurrency = concurrency.map(|c| Bf16Concurrency {
        in_use: c.in_use,
        limit: c.limit,
    });
    validate_snapshot(Bf16Snapshot {
        available_usd: balance.available_usd,
        reserved_usd: balance.reserved_usd,
        tier_id,
        tier_name,
        requests_per_minute,
        concurrency,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_account_snapshot_including_tier_and_concurrency() {
        let snapshot = parse_snapshot(
            br#"{
          "object": "account",
          "balance": { "available_usd": 42.5, "reserved_usd": 0.15 },
          "tier": {
            "id": "L1",
            "name": "Starter",
            "max_concurrent_requests": 20,
            "max_input_tokens": 200000,
            "requests_per_minute": 1200
          },
          "concurrency": { "in_use": 3, "limit": 20 },
          "next_tier": {
            "id": "L2",
            "name": "Builder",
            "max_concurrent_requests": 50,
            "top_up_needed_usd": 45.0
          },
          "docs": "https://bf16.ai"
        }"#,
        )
        .unwrap();
        assert_eq!(snapshot.available_usd, 42.5);
        assert_eq!(snapshot.reserved_usd, Some(0.15));
        assert_eq!(snapshot.tier_id.as_deref(), Some("L1"));
        assert_eq!(snapshot.tier_name.as_deref(), Some("Starter"));
        assert_eq!(snapshot.requests_per_minute, Some(1200));
        assert_eq!(
            snapshot.concurrency,
            Some(Bf16Concurrency {
                in_use: 3,
                limit: 20,
            })
        );

        let multiline = parse_snapshot(
            br#"{"balance":{"available_usd":5.0},"tier":{"id":"L1\nL2","name":"Starter\nForgedRow"}}"#,
        )
        .unwrap();
        assert!(!multiline.tier_id.as_deref().unwrap().contains('\n'));
        assert!(!multiline.tier_name.as_deref().unwrap().contains('\n'));
    }

    #[test]
    fn handles_missing_optional_fields_and_negative_available_balance() {
        let minimal = parse_snapshot(br#"{"balance":{"available_usd":-1.25}}"#).unwrap();
        assert_eq!(minimal.available_usd, -1.25);
        assert_eq!(minimal.reserved_usd, None);
        assert_eq!(minimal.tier_id, None);
        assert_eq!(minimal.tier_name, None);
        assert_eq!(minimal.requests_per_minute, None);
        assert_eq!(minimal.concurrency, None);

        let nulls = parse_snapshot(
            br#"{
          "balance": { "available_usd": 10.5, "reserved_usd": null },
          "tier": null,
          "concurrency": null,
          "next_tier": null
        }"#,
        )
        .unwrap();
        assert_eq!(nulls.available_usd, 10.5);
        assert_eq!(nulls.reserved_usd, None);
        assert_eq!(nulls.concurrency, None);
    }

    #[test]
    fn never_turns_invalid_missing_or_malformed_fields_into_zero() {
        for response in [
            r#"{}"#,
            r#"{"balance":{}}"#,
            r#"{"balance":{"available_usd":"42.5"}}"#,
            r#"{"balance":{"available_usd":null}}"#,
            r#"{"balance":{"available_usd":1e999}}"#,
            r#"{"balance":{"available_usd":10.0,"reserved_usd":-0.01}}"#,
            r#"{"balance":{"available_usd":10.0,"reserved_usd":1e999}}"#,
            r#"{"balance":{"available_usd":10.0},"concurrency":{"in_use":1}}"#,
            r#"{"balance":{"available_usd":10.0},"concurrency":{"in_use":-1,"limit":10}}"#,
            r#"not-json"#,
        ] {
            assert!(
                matches!(
                    parse_snapshot(response.as_bytes()),
                    Err(AppError::Schema(_))
                ),
                "expected schema error for {response}"
            );
        }
    }
}
