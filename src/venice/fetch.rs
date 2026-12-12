//! Read Venice balances with an inference API key.
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::cache::{Cache, acquire_lock_async, scoped_target};
use crate::error::{AUTH_FAILURE_MESSAGE, AppError, Result};
use crate::outcome::{Outcome, fallback, fresh_scoped};
use crate::usage::{VendorSnapshot, VeniceSnapshot};
use crate::vendor::{MAX_BODY_BYTES, VendorOutcome, read_body_capped};

use super::types::{parse_snapshot, validate_snapshot};

const RATE_LIMITS_URL: &str = "https://api.venice.ai/api/v1/api_keys/rate_limits";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const LOCK_TIMEOUT: Duration = Duration::from_secs(15);

pub(crate) type FetchOutcome = Outcome<VeniceSnapshot>;

impl From<FetchOutcome> for VendorOutcome {
    fn from(outcome: FetchOutcome) -> Self {
        outcome.map(VendorSnapshot::Venice)
    }
}

#[derive(Serialize, Deserialize)]
struct Cached {
    target: String,
    snapshot: VeniceSnapshot,
}

fn parse_cache(bytes: &[u8], target: &str) -> Result<VeniceSnapshot> {
    let cached: Cached = serde_json::from_slice(bytes)
        .map_err(|_| AppError::Schema("Venice balance cache is invalid".into()))?;
    if cached.target != target {
        return Err(AppError::Schema(
            "Venice balance cache belongs to a different key; refetching".into(),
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
    fetch_snapshot_at(client, api_key, cache, ttl, RATE_LIMITS_URL).await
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
                    "Venice balance request failed"
                }
                .into(),
            });
        }
        parse_snapshot(&read_body_capped(response, MAX_BODY_BYTES).await?)
    };
    let result = tokio::time::timeout(REQUEST_TIMEOUT, request)
        .await
        .unwrap_or_else(|_| {
            Err(AppError::Transport(
                "Venice balance request timed out".into(),
            ))
        });

    match result {
        Ok(snapshot) => {
            cache.write_payload(&serde_json::to_vec(&Cached { target, snapshot })?)?;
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

    const ROUTE: &str = "/api/v1/api_keys/rate_limits";
    const BALANCES: &str = r#"{
      "data": {
        "accessPermitted": true,
        "balances": {"USD": 50.23, "DIEM": 100.023, "BUNDLED_CREDITS": 2.125},
        "ignored": "not part of the balance cache"
      }
    }"#;

    #[tokio::test]
    async fn keeps_a_rejected_keys_own_snapshot_but_never_another_keys_balance() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::at(dir.path().join("venice"));
        let client = crate::widget::run::http_client().unwrap();
        let mut server = mockito::Server::new_async().await;
        let url = format!("{}{ROUTE}", server.url());
        let ok = server
            .mock("GET", ROUTE)
            .match_header("authorization", "Bearer example-first-key")
            .with_body(BALANCES)
            .create_async()
            .await;
        let fresh = fetch_snapshot_at(&client, "example-first-key", &cache, Duration::ZERO, &url)
            .await
            .unwrap();
        assert_eq!(fresh.snapshot.diem, 100.023);
        assert!(!fresh.stale);
        ok.assert_async().await;
        ok.remove_async().await;
        let payload = String::from_utf8(cache.maybe_payload().unwrap().unwrap()).unwrap();
        assert!(!payload.contains("example-first-key"));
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
        let cache = Cache::at(dir.path().join("venice"));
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
}
