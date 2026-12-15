//! Read OpenKodo plan usage with the regular API key.
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::cache::{Cache, acquire_lock_async, scoped_target};
use crate::error::{AUTH_FAILURE_MESSAGE, AppError, Result};
use crate::outcome::{Outcome, fallback, fresh_scoped};
use crate::usage::{OpenKodoSnapshot, VendorSnapshot};
use crate::vendor::{MAX_BODY_BYTES, VendorOutcome, read_body_capped};

use super::types::{parse_snapshot, validate_snapshot};

const USAGE_URL: &str = "https://api.openkodo.ai/api/plugin/usage";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const LOCK_TIMEOUT: Duration = Duration::from_secs(15);

pub(crate) type FetchOutcome = Outcome<OpenKodoSnapshot>;

impl From<FetchOutcome> for VendorOutcome {
    fn from(outcome: FetchOutcome) -> Self {
        outcome.map(VendorSnapshot::OpenKodo)
    }
}

#[derive(Serialize, Deserialize)]
struct Cached {
    target: String,
    snapshot: OpenKodoSnapshot,
}

fn parse_cache(bytes: &[u8], target: &str) -> Result<OpenKodoSnapshot> {
    let cached: Cached = serde_json::from_slice(bytes)
        .map_err(|_| AppError::Schema("OpenKodo usage cache is invalid".into()))?;
    if cached.target != target {
        return Err(AppError::Schema(
            "OpenKodo usage cache belongs to a different key; refetching".into(),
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
    fetch_snapshot_at(client, api_key, cache, ttl, USAGE_URL).await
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
                    "OpenKodo usage request failed"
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
                "OpenKodo usage request timed out".into(),
            ))
        });

    match result {
        Ok(snapshot) => {
            let cached = Cached { target, snapshot };
            cache.write_payload(&serde_json::to_vec(&cached)?)?;
            Ok(Outcome::fresh(cached.snapshot))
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

    const ROUTE: &str = "/api/plugin/usage";
    const USAGE: &str = include_str!("../../tests/fixtures/openkodo/usage.json");

    #[tokio::test]
    async fn caches_only_the_figures_it_shows() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::at(dir.path().join("openkodo"));
        let client = crate::widget::run::http_client().unwrap();
        let mut server = mockito::Server::new_async().await;
        let url = format!("{}{ROUTE}", server.url());
        let ok = server
            .mock("GET", ROUTE)
            .match_header("authorization", "Bearer example-key")
            .with_body(USAGE)
            .expect(1)
            .create_async()
            .await;
        let fresh = fetch_snapshot_at(&client, "example-key", &cache, Duration::ZERO, &url)
            .await
            .unwrap();
        assert!(!fresh.stale);
        let payload = String::from_utf8(cache.maybe_payload().unwrap().unwrap()).unwrap();
        for private in ["example-key", "user@example.test", "micros"] {
            assert!(!payload.contains(private), "{private} reached the cache");
        }

        let cached = fetch_snapshot_at(
            &client,
            "example-key",
            &cache,
            Duration::from_secs(60),
            &url,
        )
        .await
        .unwrap();
        assert_eq!(cached.snapshot, fresh.snapshot);
        ok.assert_async().await;
    }

    #[tokio::test]
    async fn a_rejected_key_keeps_its_own_reading_but_never_another_keys() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::at(dir.path().join("openkodo"));
        let client = crate::widget::run::http_client().unwrap();
        let mut server = mockito::Server::new_async().await;
        let url = format!("{}{ROUTE}", server.url());
        let ok = server
            .mock("GET", ROUTE)
            .with_body(USAGE)
            .create_async()
            .await;
        let fresh = fetch_snapshot_at(&client, "example-first-key", &cache, Duration::ZERO, &url)
            .await
            .unwrap();
        ok.remove_async().await;

        let mut rejected = Vec::new();
        for key in ["example-first-key", "example-second-key"] {
            rejected.push(
                server
                    .mock("GET", ROUTE)
                    .match_header("authorization", format!("Bearer {key}").as_str())
                    .with_status(401)
                    .with_body("request declined for user@example.test")
                    .expect(1)
                    .create_async()
                    .await,
            );
        }
        let stale = fetch_snapshot_at(&client, "example-first-key", &cache, Duration::ZERO, &url)
            .await
            .unwrap();
        assert!(stale.stale);
        assert_eq!(stale.snapshot, fresh.snapshot);
        assert_eq!(stale.last_error, Some((401, AUTH_FAILURE_MESSAGE.into())));

        let error = fetch_snapshot_at(
            &client,
            "example-second-key",
            &cache,
            Duration::from_secs(60),
            &url,
        )
        .await
        .unwrap_err();
        assert!(
            matches!(error, AppError::Http { status: 401, body } if body == AUTH_FAILURE_MESSAGE)
        );
        for mock in rejected {
            mock.assert_async().await;
        }
    }

    #[tokio::test]
    async fn respects_cooldown_when_no_reading_can_be_used() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::at(dir.path().join("openkodo"));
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
