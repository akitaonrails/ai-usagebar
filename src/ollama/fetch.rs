//! Ollama Cloud fetch. Bearer-token auth against `https://ollama.com/api/balance`.
//! Single request, small body; `Outcome` plumbing mirrors the other single-shot
//! API-key providers (cache the validated wire body, stale-fallback on errors).

use std::time::Duration;

use crate::cache::{Cache, acquire_lock_async, scoped_target};
use crate::error::{AppError, Result};
use crate::usage::OllamaSnapshot;

use super::types::Body;

pub const BALANCE_URL: &str = "https://ollama.com/api/balance";
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
const LOCK_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone)]
pub struct Endpoints {
    pub balance: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            balance: BALANCE_URL.into(),
        }
    }
}

/// This vendor's [`Outcome`](crate::outcome::Outcome), specialised to its snapshot.
pub type FetchOutcome = crate::outcome::Outcome<OllamaSnapshot>;

pub async fn fetch_snapshot(
    client: &reqwest::Client,
    api_key: &str,
    plan: &str,
    cache: &Cache,
    endpoints: &Endpoints,
    cache_ttl: Duration,
) -> Result<FetchOutcome> {
    cache.ensure_dir()?;
    let _lock = acquire_lock_async(&cache.lock_path(), LOCK_TIMEOUT).await?;

    let target = target_key(api_key, endpoints);
    if let Some(outcome) = crate::outcome::fresh_scoped(cache, &target, cache_ttl, |bytes, _| {
        parse_cache(bytes, &target, plan)
    })? {
        return Ok(outcome);
    }
    // Corrupt fresh cache: fall through to live fetch rather than fabricate,
    // unless a 429 backoff is still active.

    match fetch_live(client, &endpoints.balance, api_key).await {
        Ok((bytes, body)) => {
            // Only a validated body reaches the cache.
            let response: serde_json::Value = serde_json::from_slice(&bytes)?;
            let payload = serde_json::json!({ "target": target, "response": response });
            cache.write_payload(&serde_json::to_vec(&payload)?)?;
            Ok(crate::outcome::Outcome::fresh(
                body.into_snapshot(plan.into()),
            ))
        }
        Err(e) if e.is_transient() => fallback_silent(cache, &target, plan, e),
        Err(AppError::Http { status, body }) => {
            cache.mark_stale();
            let last_error = Some(cache.write_last_error(status, &body));
            fallback_with_error(
                cache,
                last_error,
                &target,
                plan,
                AppError::Http { status, body },
            )
        }
        Err(e) => {
            cache.mark_stale();
            let last_error = Some(cache.write_last_error(0, &e.to_string()));
            fallback_with_error(cache, last_error, &target, plan, e)
        }
    }
}

/// Identity of the key the cached usage was read with. Replacing the key can
/// select another account, so a payload is reused, fresh or as a stale
/// fallback, only under the key that wrote it. The cache stores a
/// fingerprint, never the key.
fn target_key(api_key: &str, endpoints: &Endpoints) -> String {
    scoped_target(&[api_key, &endpoints.balance])
}

fn parse_cache(bytes: &[u8], target: &str, plan: &str) -> Result<OllamaSnapshot> {
    let cached: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|e| AppError::Schema(format!("ollama cache: {e}")))?;
    // A payload written under another key, or before the key was recorded,
    // can be another account's usage.
    if cached["target"].as_str() != Some(target) {
        return Err(AppError::Schema(
            "ollama cache belongs to a different key; refetching".into(),
        ));
    }
    let body: Body = serde_json::from_value(cached["response"].clone())
        .map_err(|e| AppError::Schema(format!("ollama cache: {e}")))?;
    Ok(body.into_snapshot(plan.to_string()))
}

fn fallback_silent(
    cache: &Cache,
    target: &str,
    plan: &str,
    original: AppError,
) -> Result<FetchOutcome> {
    crate::outcome::fallback(cache, None, original, |bytes| {
        parse_cache(bytes, target, plan)
    })
}

fn fallback_with_error(
    cache: &Cache,
    last_error: Option<(u16, String)>,
    target: &str,
    plan: &str,
    original: AppError,
) -> Result<FetchOutcome> {
    crate::outcome::fallback(cache, last_error, original, |bytes| {
        parse_cache(bytes, target, plan)
    })
}

async fn fetch_live(client: &reqwest::Client, url: &str, api_key: &str) -> Result<(Vec<u8>, Body)> {
    let resp = tokio::time::timeout(
        HTTP_TIMEOUT,
        client
            .get(url)
            .header("Authorization", format!("Bearer {api_key}"))
            .header("Accept", "application/json")
            .send(),
    )
    .await
    .map_err(|_| AppError::Transport(format!("ollama timeout: {url}")))??;

    let status = resp.status();
    let bytes = crate::vendor::read_body_capped(resp, crate::vendor::MAX_BODY_BYTES).await?;

    if !status.is_success() {
        let body = String::from_utf8_lossy(&bytes).chars().take(200).collect();
        return Err(AppError::Http {
            status: status.as_u16(),
            body,
        });
    }

    let body: Body = serde_json::from_slice(&bytes)
        .map_err(|e| AppError::Schema(format!("ollama balance response: {e}")))?;
    Ok((bytes.to_vec(), body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn cache_fixture() -> (TempDir, Cache) {
        let td = TempDir::new().unwrap();
        let cache = Cache::at(td.path().join("ollama"));
        cache.ensure_dir().unwrap();
        (td, cache)
    }

    const SAMPLE: &str = r#"{
      "limits": {
        "session": {"usage": 0.5, "models": [{"name":"kimi-k3","request_count":9}]},
        "weekly": {"usage": 0.1, "models": []}
      },
      "activity": {"cost": "1.25", "period": {"type": "last_4_weeks"}}
    }"#;

    /// The payload `fetch_snapshot` caches for `key` after `body`.
    fn cached_for(key: &str, body: &str, endpoints: &Endpoints) -> Vec<u8> {
        let response: serde_json::Value = serde_json::from_str(body).unwrap();
        let payload =
            serde_json::json!({ "target": target_key(key, endpoints), "response": response });
        serde_json::to_vec(&payload).unwrap()
    }

    #[test]
    fn cached_payload_round_trips() {
        let endpoints = Endpoints::default();
        let cached = cached_for("test-key", SAMPLE, &endpoints);
        let snap = parse_cache(&cached, &target_key("test-key", &endpoints), "pro").unwrap();
        assert_eq!(snap.plan, "pro");
        assert_eq!(snap.session.as_ref().unwrap().utilization_pct, 50);
        assert_eq!(snap.weekly.as_ref().unwrap().utilization_pct, 10);
        assert_eq!(snap.session_models[0].request_count, 9);
        assert_eq!(snap.activity_cost.as_deref(), Some("1.25"));
    }

    #[test]
    fn corrupt_cache_is_rejected() {
        let err = parse_cache(b"not-json", "test-target", "pro").unwrap_err();
        assert!(err.to_string().contains("ollama cache"), "{err}");
    }

    #[tokio::test]
    async fn live_200_returns_snapshot() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("GET", "/api/balance")
            .match_header("Authorization", "Bearer test-key")
            .with_status(200)
            .with_body(SAMPLE)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            balance: format!("{}/api/balance", server.url()),
        };
        let outcome = fetch_snapshot(
            &client,
            "test-key",
            "pro",
            &cache,
            &endpoints,
            Duration::from_secs(60),
        )
        .await
        .unwrap();
        mock.assert_async().await;

        let snap = outcome.snapshot;
        assert_eq!(snap.session.as_ref().unwrap().utilization_pct, 50);
        assert_eq!(snap.activity_cost.as_deref(), Some("1.25"));
        assert!(!outcome.stale);
    }

    #[tokio::test]
    async fn usage_history_cache_is_replaced_by_live_balance() {
        assert_eq!(
            Endpoints::default().balance,
            "https://ollama.com/api/balance"
        );
        let mut server = mockito::Server::new_async().await;
        let sample = include_str!("../../tests/fixtures/ollama/balance_credits.json");
        let mock = server
            .mock("GET", "/api/balance")
            .match_header("Authorization", "Bearer test-key")
            .with_status(200)
            .with_body(sample)
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        cache
            .write_payload(br#"{"range":"7d","totals":{"usage_usd":0.2},"buckets":[]}"#)
            .unwrap();
        let endpoints = Endpoints {
            balance: format!("{}/api/balance", server.url()),
        };
        let outcome = fetch_snapshot(
            &reqwest::Client::new(),
            "test-key",
            "pro",
            &cache,
            &endpoints,
            Duration::from_secs(60),
        )
        .await
        .unwrap();
        mock.assert_async().await;
        assert!(!outcome.stale);
        assert_eq!(outcome.snapshot.monthly.unwrap().utilization_pct, 25);
        assert_eq!(outcome.snapshot.credits.unwrap().balance, "$45.00");
        let stored = cache.maybe_payload().unwrap().unwrap();
        let target = target_key("test-key", &endpoints);
        assert!(parse_cache(&stored, &target, "pro").is_ok());
        // The validated balance is reusable without another HTTP request.
        let cached = fetch_snapshot(
            &reqwest::Client::new(),
            "test-key",
            "pro",
            &cache,
            &endpoints,
            Duration::from_secs(60),
        )
        .await
        .unwrap();
        assert!(!cached.stale);
        assert_eq!(cached.snapshot.credits.unwrap().allowance, "$60.00");
    }

    #[tokio::test]
    async fn unrecognized_live_payload_is_not_cached() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/api/balance")
            .with_status(200)
            .with_body(r#"{"totals":{"usage_usd":0.2}}"#)
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        let endpoints = Endpoints {
            balance: format!("{}/api/balance", server.url()),
        };
        let err = fetch_snapshot(
            &reqwest::Client::new(),
            "test-key",
            "pro",
            &cache,
            &endpoints,
            Duration::ZERO,
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("ollama balance response"));
        // Only the key's ownership marker is on disk, never the unrecognized body.
        let marker = cache.maybe_payload().unwrap().unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&marker).unwrap(),
            serde_json::json!({ "target": target_key("test-key", &endpoints) })
        );
    }

    #[tokio::test]
    async fn live_401_falls_back_to_cache() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/api/balance")
            .with_status(401)
            .with_body(r#"{"error":"invalid credentials"}"#)
            .create_async()
            .await;

        let endpoints = Endpoints {
            balance: format!("{}/api/balance", server.url()),
        };
        let (_td, cache) = cache_fixture();
        // The same key read this reading before it was refused.
        cache
            .write_payload(&cached_for("bad-key", SAMPLE, &endpoints))
            .unwrap();
        // Age the cache past TTL so the live path is taken.
        std::thread::sleep(Duration::from_millis(20));

        let client = reqwest::Client::new();
        let outcome = fetch_snapshot(
            &client,
            "bad-key",
            "pro",
            &cache,
            &endpoints,
            Duration::from_millis(1),
        )
        .await
        .unwrap();
        assert!(outcome.stale, "401 should serve stale cache");
        assert_eq!(
            outcome.snapshot.session.as_ref().unwrap().utilization_pct,
            50
        );
        assert!(outcome.last_error.is_some());
    }

    /// Replacing the key can select another Ollama account. Inside the TTL the
    /// new key is still asked for its own usage, and a refused key gets its own
    /// error, not the previous key's usage as a stale reading.
    #[tokio::test]
    async fn a_replaced_key_never_reuses_the_previous_keys_usage() {
        let mut server = mockito::Server::new_async().await;
        let credits = include_str!("../../tests/fixtures/ollama/balance_credits.json");
        let old = server
            .mock("GET", "/api/balance")
            .match_header("Authorization", "Bearer old-key")
            .with_body(SAMPLE)
            .expect(1)
            .create_async()
            .await;
        let new = server
            .mock("GET", "/api/balance")
            .match_header("Authorization", "Bearer new-key")
            .with_body(credits)
            .expect(1)
            .create_async()
            .await;
        let refused = server
            .mock("GET", "/api/balance")
            .match_header("Authorization", "Bearer refused-key")
            .with_status(401)
            .expect(1)
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            balance: format!("{}/api/balance", server.url()),
        };
        let ttl = Duration::from_secs(600);

        let first = fetch_snapshot(&client, "old-key", "pro", &cache, &endpoints, ttl)
            .await
            .unwrap();
        assert_eq!(first.snapshot.activity_cost.as_deref(), Some("1.25"));

        let replaced = fetch_snapshot(&client, "new-key", "pro", &cache, &endpoints, ttl)
            .await
            .unwrap();
        assert!(!replaced.stale);
        assert_eq!(replaced.snapshot.credits.unwrap().balance, "$45.00");

        let error = fetch_snapshot(&client, "refused-key", "pro", &cache, &endpoints, ttl)
            .await
            .unwrap_err();
        assert!(
            matches!(error, AppError::Http { status: 401, .. }),
            "{error}"
        );

        old.assert_async().await;
        new.assert_async().await;
        refused.assert_async().await;
    }

    /// The old fresh check fell through to a live request when the cache did
    /// not parse, even while a 429 backoff was active.
    #[tokio::test]
    async fn an_unreadable_cache_does_not_bypass_the_429_backoff() {
        let mut server = mockito::Server::new_async().await;
        let request = server
            .mock("GET", "/api/balance")
            .expect(0)
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        cache.write_payload(b"not-json").unwrap();
        cache.note_rate_limit_at(std::time::SystemTime::now());
        let endpoints = Endpoints {
            balance: format!("{}/api/balance", server.url()),
        };

        let error = fetch_snapshot(
            &reqwest::Client::new(),
            "test-key",
            "pro",
            &cache,
            &endpoints,
            Duration::from_secs(60),
        )
        .await
        .unwrap_err();

        assert!(
            matches!(error, AppError::Http { status: 429, .. }),
            "{error}"
        );
        request.assert_async().await;
    }
}
