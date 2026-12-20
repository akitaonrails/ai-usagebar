//! Read BF16 prepaid balance, tier, and concurrency from `GET /v1/me`.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::cache::{Cache, acquire_lock_async, scoped_target};
use crate::error::{AUTH_FAILURE_MESSAGE, AppError, Result};
use crate::outcome::{Outcome, fallback, fresh_scoped};
use crate::usage::{Bf16Snapshot, VendorSnapshot};
use crate::vendor::{MAX_BODY_BYTES, VendorOutcome, read_body_capped};

use super::types::{parse_snapshot, validate_snapshot};

const ME_URL: &str = "https://api.bf16.ai/v1/me";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const LOCK_TIMEOUT: Duration = Duration::from_secs(15);

pub(crate) type FetchOutcome = Outcome<Bf16Snapshot>;

impl From<FetchOutcome> for VendorOutcome {
    fn from(outcome: FetchOutcome) -> Self {
        outcome.map(VendorSnapshot::Bf16)
    }
}

#[derive(Serialize, Deserialize)]
struct Cached {
    target: String,
    snapshot: Bf16Snapshot,
}

fn parse_cache(bytes: &[u8], target: &str) -> Result<Bf16Snapshot> {
    let cached: Cached = serde_json::from_slice(bytes)
        .map_err(|_| AppError::Schema("BF16 account cache is invalid".into()))?;
    if cached.target != target {
        return Err(AppError::Schema(
            "BF16 account cache belongs to a different key; refetching".into(),
        ));
    }
    validate_snapshot(cached.snapshot)
}

pub(crate) async fn fetch_snapshot(
    client: &reqwest::Client,
    api_key: &str,
    cache: &Cache,
    ttl: Duration,
) -> Result<FetchOutcome> {
    fetch_snapshot_at(client, api_key, cache, ttl, ME_URL).await
}

async fn fetch_snapshot_at(
    client: &reqwest::Client,
    api_key: &str,
    cache: &Cache,
    ttl: Duration,
    endpoint: &str,
) -> Result<FetchOutcome> {
    cache.ensure_dir()?;
    let _lock = acquire_lock_async(&cache.lock_path(), LOCK_TIMEOUT).await?;
    let target = scoped_target(&[api_key, endpoint]);
    let cached = |bytes: &[u8]| parse_cache(bytes, &target);
    if let Some(outcome) = fresh_scoped(cache, &target, ttl, |bytes, _| cached(bytes))? {
        return Ok(outcome);
    }

    let request = async {
        let response = client
            .get(endpoint)
            .bearer_auth(api_key)
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await?;
        let status = response.status().as_u16();
        if !response.status().is_success() {
            return Err(AppError::Http {
                status,
                body: if matches!(status, 401 | 403) {
                    AUTH_FAILURE_MESSAGE
                } else {
                    "BF16 account request failed"
                }
                .into(),
            });
        }
        parse_snapshot(&read_body_capped(response, MAX_BODY_BYTES).await?)
    };
    let result = tokio::time::timeout(REQUEST_TIMEOUT, request)
        .await
        .unwrap_or_else(|_| Err(AppError::Transport("BF16 account request timed out".into())));

    match result {
        Ok(snapshot) => {
            cache.write_payload(&serde_json::to_vec(&Cached {
                target,
                snapshot: snapshot.clone(),
            })?)?;
            Ok(Outcome::fresh(snapshot))
        }
        Err(error) if error.is_transient() => fallback(cache, None, error, cached),
        Err(error) => {
            cache.mark_stale();
            let diagnostic = match &error {
                AppError::Http { status, body } => cache.write_last_error(*status, body),
                other => cache.write_last_error(0, &other.to_string()),
            };
            fallback(cache, Some(diagnostic), error, cached)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::Bf16Concurrency;

    const ROUTE: &str = "/v1/me";
    const ACCOUNT: &str = r#"{
      "object": "account",
      "balance": { "available_usd": 42.5, "reserved_usd": 0.15 },
      "tier": {
        "id": "L1",
        "name": "Starter",
        "max_concurrent_requests": 20,
        "requests_per_minute": 1200
      },
      "concurrency": { "in_use": 3, "limit": 20 },
      "next_tier": { "id": "L2", "name": "Builder", "top_up_needed_usd": 45.0 },
      "ignored": "not part of the account cache"
    }"#;

    #[tokio::test]
    async fn keeps_a_rejected_keys_own_snapshot_but_never_another_keys_balance() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::at(dir.path().join("bf16"));
        let client = crate::widget::run::http_client().unwrap();
        let mut server = mockito::Server::new_async().await;
        let url = format!("{}{ROUTE}", server.url());
        let ok = server
            .mock("GET", ROUTE)
            .match_header("authorization", "Bearer example-first-key")
            .with_body(ACCOUNT)
            .create_async()
            .await;
        let fresh = fetch_snapshot_at(&client, "example-first-key", &cache, Duration::ZERO, &url)
            .await
            .unwrap();
        assert_eq!(fresh.snapshot.available_usd, 42.5);
        assert_eq!(fresh.snapshot.reserved_usd, Some(0.15));
        assert_eq!(
            fresh.snapshot.concurrency,
            Some(Bf16Concurrency {
                in_use: 3,
                limit: 20,
            })
        );
        assert!(!fresh.stale);
        ok.assert_async().await;
        ok.remove_async().await;
        let payload = String::from_utf8(cache.maybe_payload().unwrap().unwrap()).unwrap();
        assert!(!payload.contains("example-first-key"));
        assert!(!payload.contains("next_tier"));
        assert!(!payload.contains("ignored"));

        let revoked = server
            .mock("GET", ROUTE)
            .match_header("authorization", "Bearer example-first-key")
            .with_status(401)
            .with_body("request declined")
            .create_async()
            .await;
        let stale = fetch_snapshot_at(&client, "example-first-key", &cache, Duration::ZERO, &url)
            .await
            .unwrap();
        assert!(stale.stale);
        assert_eq!(stale.snapshot, fresh.snapshot);
        assert_eq!(stale.last_error, Some((401, AUTH_FAILURE_MESSAGE.into())));
        revoked.assert_async().await;

        let rejected = server
            .mock("GET", ROUTE)
            .match_header("authorization", "Bearer example-second-key")
            .with_status(403)
            .with_body("request declined")
            .create_async()
            .await;
        let err = fetch_snapshot_at(
            &client,
            "example-second-key",
            &cache,
            Duration::from_secs(60),
            &url,
        )
        .await
        .unwrap_err();
        assert!(
            matches!(err, AppError::Http { status: 403, body } if body == AUTH_FAILURE_MESSAGE)
        );
        rejected.assert_async().await;
    }

    #[tokio::test]
    async fn respects_cooldown_when_no_reading_can_be_used() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::at(dir.path().join("bf16"));
        let client = crate::widget::run::http_client().unwrap();
        let mut server = mockito::Server::new_async().await;
        let url = format!("{}{ROUTE}", server.url());
        let limited = server
            .mock("GET", ROUTE)
            .with_status(429)
            .expect(1)
            .create_async()
            .await;
        for _ in 0..2 {
            assert!(matches!(
                fetch_snapshot_at(&client, "example-key", &cache, Duration::ZERO, &url).await,
                Err(AppError::Http { status: 429, .. })
            ));
        }
        limited.assert_async().await;
    }

    #[tokio::test]
    async fn keeps_stale_snapshot_on_server_error_and_malformed_json() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::at(dir.path().join("bf16"));
        let client = crate::widget::run::http_client().unwrap();
        let mut server = mockito::Server::new_async().await;
        let url = format!("{}{ROUTE}", server.url());

        let ok = server
            .mock("GET", ROUTE)
            .with_body(ACCOUNT)
            .create_async()
            .await;
        let fresh = fetch_snapshot_at(&client, "example-key", &cache, Duration::ZERO, &url)
            .await
            .unwrap();
        ok.assert_async().await;
        ok.remove_async().await;

        let unavailable = server
            .mock("GET", ROUTE)
            .with_status(503)
            .with_body("upstream unavailable")
            .create_async()
            .await;
        let stale_503 = fetch_snapshot_at(&client, "example-key", &cache, Duration::ZERO, &url)
            .await
            .unwrap();
        assert!(stale_503.stale);
        assert_eq!(stale_503.snapshot, fresh.snapshot);
        assert_eq!(
            stale_503.last_error,
            Some((503, "BF16 account request failed".into()))
        );
        unavailable.assert_async().await;
        unavailable.remove_async().await;

        let malformed = server
            .mock("GET", ROUTE)
            .with_status(200)
            .with_body("{not-valid-json")
            .create_async()
            .await;
        let stale_bad = fetch_snapshot_at(&client, "example-key", &cache, Duration::ZERO, &url)
            .await
            .unwrap();
        assert!(stale_bad.stale);
        assert_eq!(stale_bad.snapshot, fresh.snapshot);
        assert!(matches!(stale_bad.last_error, Some((0, _))));
        malformed.assert_async().await;
    }
}
