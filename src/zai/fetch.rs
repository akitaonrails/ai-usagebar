//! Z.AI fetch. Note the auth-header quirk — the API key is passed as
//! `Authorization: <KEY>` WITHOUT the `Bearer` prefix. Sending `Bearer …`
//! returns 401.

use std::time::Duration;

use crate::cache::{Cache, acquire_lock_async, fingerprint_of};
use crate::error::{AppError, Result};
use crate::usage::ZaiSnapshot;

use super::types::Envelope;

pub const QUOTA_URL: &str = "https://api.z.ai/api/monitor/usage/quota/limit";
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
const LOCK_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone)]
pub struct Endpoints {
    pub quota: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            quota: QUOTA_URL.into(),
        }
    }
}

/// This vendor's [`Outcome`](crate::outcome::Outcome) — the shared shape,
/// specialised to its snapshot.
pub type FetchOutcome = crate::outcome::Outcome<ZaiSnapshot>;

pub async fn fetch_snapshot(
    client: &reqwest::Client,
    api_key: &str,
    cache: &Cache,
    endpoints: &Endpoints,
    cache_ttl: Duration,
    config_plan_tier: Option<&str>,
) -> Result<FetchOutcome> {
    cache.ensure_dir()?;
    let _lock = acquire_lock_async(&cache.lock_path(), LOCK_TIMEOUT).await?;
    let target = target_key(api_key);

    if let Some(bytes) = cache.fresh_payload(cache_ttl)?
        && let Ok(outcome) = reuse(bytes, cache, false, &target, config_plan_tier)
    {
        return Ok(outcome);
    }
    // Corrupt fresh cache: fall through to live fetch rather than return a
    // fabricated "GLM Coding Unknown" snapshot with empty windows.

    match fetch_live(client, &endpoints.quota, api_key).await {
        Ok((bytes, env)) => {
            // Only a validated envelope reaches the cache, so a 200 carrying
            // `success: false` can never overwrite the last good payload nor
            // clear the recorded error.
            let response: serde_json::Value = serde_json::from_slice(&bytes)?;
            let payload = serde_json::json!({ "target": target, "response": response });
            cache.write_payload(&serde_json::to_vec(&payload)?)?;
            Ok(crate::outcome::Outcome::fresh(
                env.into_snapshot(config_plan_tier),
            ))
        }
        Err(e) if e.is_transient() => fallback_silent(cache, &target, config_plan_tier, e),
        Err(AppError::Http { status, body }) => {
            cache.mark_stale();
            let last_error = Some(cache.write_last_error(status, &body));
            fallback_with_error(
                cache,
                last_error,
                &target,
                config_plan_tier,
                AppError::Http { status, body },
            )
        }
        Err(e) => {
            cache.mark_stale();
            let last_error = Some(cache.write_last_error(0, &e.to_string()));
            fallback_with_error(cache, last_error, &target, config_plan_tier, e)
        }
    }
}

/// Identity of the key the cached quota was read with. Replacing the key can
/// select another account, so a payload is reused, fresh or as a stale
/// fallback, only under the key that wrote it. The cache stores a
/// fingerprint, never the key.
fn target_key(api_key: &str) -> String {
    format!("key:{}", fingerprint_of(api_key))
}

fn reuse(
    bytes: Vec<u8>,
    cache: &Cache,
    stale: bool,
    target: &str,
    tier: Option<&str>,
) -> Result<FetchOutcome> {
    Ok(crate::outcome::Outcome::cached(
        parse_cache(&bytes, target, tier)?,
        cache,
        stale,
    ))
}

/// The cache holds the validated response under the key's `target`.
fn parse_cache(bytes: &[u8], target: &str, tier: Option<&str>) -> Result<ZaiSnapshot> {
    let cached: serde_json::Value = serde_json::from_slice(bytes)?;
    // A payload written under another key, or before the key was recorded,
    // can be another account's quota.
    if cached["target"].as_str() != Some(target) {
        return Err(AppError::Schema(
            "zai cache belongs to a different key; refetching".into(),
        ));
    }
    let env: Envelope = serde_json::from_value(cached["response"].clone())?;
    // A cached failure envelope is not usage data, even if it parses.
    env.check_ok()?;
    Ok(env.into_snapshot(tier))
}

fn fallback_silent(
    cache: &Cache,
    target: &str,
    tier: Option<&str>,
    original: AppError,
) -> Result<FetchOutcome> {
    crate::outcome::fallback(cache, None, original, |bytes| {
        parse_cache(bytes, target, tier)
    })
}

fn fallback_with_error(
    cache: &Cache,
    last_error: Option<(u16, String)>,
    target: &str,
    tier: Option<&str>,
    original: AppError,
) -> Result<FetchOutcome> {
    crate::outcome::fallback(cache, last_error, original, |bytes| {
        parse_cache(bytes, target, tier)
    })
}

/// Returns the raw bytes (for the cache) alongside the *validated* envelope,
/// so the caller cannot accidentally cache a body it never checked.
async fn fetch_live(
    client: &reqwest::Client,
    url: &str,
    api_key: &str,
) -> Result<(Vec<u8>, Envelope)> {
    let resp = tokio::time::timeout(
        HTTP_TIMEOUT,
        client
            .get(url)
            .header("Authorization", api_key) // NO `Bearer ` prefix.
            .header("Accept-Language", "en-US,en")
            .header("Content-Type", "application/json")
            .send(),
    )
    .await
    .map_err(|_| AppError::Transport(format!("zai timeout: {url}")))??;

    let status = resp.status();
    let bytes = crate::vendor::read_body_capped(resp, crate::vendor::MAX_BODY_BYTES).await?;

    if !status.is_success() {
        let body = String::from_utf8_lossy(&bytes).chars().take(200).collect();
        return Err(AppError::Http {
            status: status.as_u16(),
            body,
        });
    }

    // Schema drift surfaces here — and so does Z.AI's in-band failure shape,
    // which arrives as HTTP 200 with `success: false`. Both are errors, so the
    // caller's fallback path runs and the good cache survives.
    let env: Envelope = serde_json::from_slice(&bytes)
        .map_err(|e| AppError::Schema(format!("zai quota response: {e}")))?;
    env.check_ok()?;
    Ok((bytes, env))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn cache_fixture() -> (TempDir, Cache) {
        let td = TempDir::new().unwrap();
        let cache = Cache::at(td.path().join("zai"));
        cache.ensure_dir().unwrap();
        (td, cache)
    }

    const GOOD_BODY: &str = r#"{"code":200,"msg":"Operation successful","data":{
        "limits":[{"type":"TOKENS_LIMIT","unit":3,"number":5,"percentage":42}],
        "level":"pro"},"success":true}"#;

    /// The payload `fetch_snapshot` caches for `key` after `body`.
    fn cached_for(key: &str, body: &str) -> Vec<u8> {
        let response: serde_json::Value = serde_json::from_str(body).unwrap();
        let payload = serde_json::json!({ "target": target_key(key), "response": response });
        serde_json::to_vec(&payload).unwrap()
    }

    #[tokio::test]
    async fn in_band_failure_on_200_is_rejected_and_keeps_the_good_cache() {
        // The regression this guards: a 200 carrying `success:false` used to be
        // written to cache, clearing the recorded error, and rendered as an
        // unknown plan with empty windows — visually identical to "no usage".
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/api/monitor/usage/quota/limit")
            .with_status(200)
            .with_body(r#"{"code":401,"msg":"Unauthorized","data":null,"success":false}"#)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        cache.write_payload(&cached_for("k", GOOD_BODY)).unwrap();

        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            quota: format!("{}/api/monitor/usage/quota/limit", server.url()),
        };
        let out = fetch_snapshot(
            &client,
            "k",
            &cache,
            &endpoints,
            Duration::from_secs(0),
            None,
        )
        .await
        .unwrap();

        // The last good figure is still shown, flagged stale...
        assert!(out.stale);
        assert_eq!(out.snapshot.plan, "GLM Coding Pro");
        // ...and the good payload was NOT overwritten by the failure envelope.
        let cached = String::from_utf8(cache.maybe_payload().unwrap().unwrap()).unwrap();
        assert!(cached.contains("\"success\":true"), "cache was clobbered");
    }

    #[tokio::test]
    async fn in_band_failure_with_no_cache_surfaces_the_error() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/api/monitor/usage/quota/limit")
            .with_status(200)
            .with_body(r#"{"code":500,"msg":"boom","data":null,"success":false}"#)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            quota: format!("{}/api/monitor/usage/quota/limit", server.url()),
        };
        let out = fetch_snapshot(
            &client,
            "k",
            &cache,
            &endpoints,
            Duration::from_secs(0),
            None,
        )
        .await;
        assert!(out.is_err(), "expected an error, got {out:?}");
    }

    /// The end-to-end regression (review F1): a 200 whose `msg` quotes the
    /// key the fetch was sent with used to persist the key in `.last_error`
    /// and hand the key-carrying error back to the report. The seam
    /// `build_outcome`/`api_key_and_cache` use — a `Cache::at` attached to
    /// the key via `redacting`, plus the real fetch under the same single
    /// error wrap — must leave the key in neither place.
    #[tokio::test]
    async fn in_band_failure_quoting_the_key_redacts_the_diagnostic_and_the_error() {
        let key = "test-key-value";
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/api/monitor/usage/quota/limit")
            .with_status(200)
            .with_body(format!(
                r#"{{"code":401,"msg":"bad key {key}","data":null,"success":false}}"#
            ))
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let cache = cache.redacting(key);

        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            quota: format!("{}/api/monitor/usage/quota/limit", server.url()),
        };
        let err = crate::outcome::fetch_api_keyed(
            async {
                fetch_snapshot(&client, key, &cache, &endpoints, Duration::ZERO, None)
                    .await
                    .map(crate::vendor::VendorOutcome::from)
            },
            key,
        )
        .await
        .unwrap_err();

        // The cache's first point of writing never held the key.
        let persisted = std::fs::read_to_string(cache.last_error_path()).unwrap();
        assert!(
            !persisted.contains(key),
            "the key reached .last_error: {persisted}"
        );
        assert!(persisted.contains("[key]"), "{persisted}");
        // Neither does the error the report shows.
        let rendered = err.user_message();
        assert!(
            !rendered.contains(key),
            "the key reached the report error: {rendered}"
        );
        assert!(rendered.contains("[key]"), "{rendered}");
    }

    #[tokio::test]
    async fn corrupt_fresh_cache_refetches_instead_of_showing_unknown_plan() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/api/monitor/usage/quota/limit")
            .with_status(200)
            .with_body(GOOD_BODY)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        cache.write_payload(b"{ truncated").unwrap();

        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            quota: format!("{}/api/monitor/usage/quota/limit", server.url()),
        };
        // Long TTL: the payload IS fresh, it is just unusable.
        let out = fetch_snapshot(
            &client,
            "k",
            &cache,
            &endpoints,
            Duration::from_secs(3600),
            None,
        )
        .await
        .unwrap();
        assert_eq!(out.snapshot.plan, "GLM Coding Pro");
        assert!(!out.stale);
    }

    #[tokio::test]
    async fn live_200_parses_real_shape() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/api/monitor/usage/quota/limit")
            .with_status(200)
            .with_body(
                r#"{"code":200,"msg":"Operation successful","data":{
                    "limits":[
                        {"type":"TOKENS_LIMIT","unit":3,"number":5,"percentage":42},
                        {"type":"TOKENS_LIMIT","unit":6,"number":1,"percentage":15,"nextResetTime":1779792169974}
                    ],"level":"pro"
                },"success":true}"#,
            )
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            quota: format!("{}/api/monitor/usage/quota/limit", server.url()),
        };
        let out = fetch_snapshot(
            &client,
            "fake-key",
            &cache,
            &endpoints,
            Duration::from_secs(0),
            None,
        )
        .await
        .unwrap();
        assert_eq!(out.snapshot.plan, "GLM Coding Pro");
        assert_eq!(out.snapshot.session.as_ref().unwrap().utilization_pct, 42);
        assert_eq!(out.snapshot.weekly.as_ref().unwrap().utilization_pct, 15);
    }

    #[tokio::test]
    async fn http_401_falls_back_to_cache_when_present() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/api/monitor/usage/quota/limit")
            .with_status(401)
            .with_body(r#"{"code":401,"msg":"Unauthorized"}"#)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let seed = r#"{"code":200,"data":{"limits":[
            {"type":"TOKENS_LIMIT","unit":3,"percentage":10}
        ],"level":"lite"},"success":true}"#;
        cache.write_payload(&cached_for("k", seed)).unwrap();

        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            quota: format!("{}/api/monitor/usage/quota/limit", server.url()),
        };
        let out = fetch_snapshot(
            &client,
            "k",
            &cache,
            &endpoints,
            Duration::from_secs(0),
            None,
        )
        .await
        .unwrap();
        assert!(out.stale);
        assert_eq!(out.snapshot.session.as_ref().unwrap().utilization_pct, 10);
        assert_eq!(out.last_error.as_ref().map(|(c, _)| *c), Some(401));
    }

    /// Replacing the key can select another Z.AI account. Inside the TTL the
    /// new key is still asked for its own quota, and a refused key gets its
    /// own error, not the previous key's quota as a stale reading.
    #[tokio::test]
    async fn a_replaced_key_never_reuses_the_previous_keys_quota() {
        let mut server = mockito::Server::new_async().await;
        let path = "/api/monitor/usage/quota/limit";
        let quota = |level: &str| {
            serde_json::json!({
                "code": 200,
                "data": {
                    "limits": [{ "type": "TOKENS_LIMIT", "unit": 3, "percentage": 10 }],
                    "level": level,
                },
                "success": true,
            })
            .to_string()
        };
        // Z.AI takes the key without a `Bearer` prefix.
        let old = server
            .mock("GET", path)
            .match_header("authorization", "old-key")
            .with_body(quota("pro"))
            .expect(1)
            .create_async()
            .await;
        let new = server
            .mock("GET", path)
            .match_header("authorization", "new-key")
            .with_body(quota("max"))
            .expect(1)
            .create_async()
            .await;
        let refused = server
            .mock("GET", path)
            .match_header("authorization", "refused-key")
            .with_status(401)
            .with_body(r#"{"code":401,"msg":"Unauthorized"}"#)
            .expect(1)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            quota: format!("{}{path}", server.url()),
        };
        let ttl = Duration::from_secs(600);

        let first = fetch_snapshot(&client, "old-key", &cache, &endpoints, ttl, None)
            .await
            .unwrap();
        assert_eq!(first.snapshot.plan, "GLM Coding Pro");

        let replaced = fetch_snapshot(&client, "new-key", &cache, &endpoints, ttl, None)
            .await
            .unwrap();
        assert_eq!(replaced.snapshot.plan, "GLM Coding Max");
        assert!(!replaced.stale);

        let error = fetch_snapshot(&client, "refused-key", &cache, &endpoints, ttl, None)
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
}
