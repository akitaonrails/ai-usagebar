//! Fetch DeepSeek usage from `/user/balance`.

use std::time::Duration;

use crate::cache::{Cache, acquire_lock_async, scoped_target};
use crate::error::{AppError, Result};
use crate::usage::DeepseekSnapshot;

use super::types::{BalanceResponse, CurrencyPreference};

pub const BASE_URL: &str = "https://api.deepseek.com";
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
const LOCK_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone)]
pub struct Endpoints {
    pub balance: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            balance: format!("{BASE_URL}/user/balance"),
        }
    }
}

/// This vendor's [`Outcome`](crate::outcome::Outcome) — the shared shape,
/// specialised to its snapshot.
pub type FetchOutcome = crate::outcome::Outcome<DeepseekSnapshot>;

pub async fn fetch_snapshot(
    client: &reqwest::Client,
    api_key: &str,
    cache: &Cache,
    endpoints: &Endpoints,
    cache_ttl: Duration,
) -> Result<FetchOutcome> {
    fetch_snapshot_for(
        client,
        api_key,
        cache,
        endpoints,
        cache_ttl,
        CurrencyPreference::Auto,
    )
    .await
}

pub(crate) async fn fetch_configured_snapshot(
    client: &reqwest::Client,
    api_key: &str,
    cache: &Cache,
    endpoints: &Endpoints,
    cache_ttl: Duration,
    currency: Option<CurrencyPreference>,
) -> Result<FetchOutcome> {
    fetch_snapshot_for(
        client,
        api_key,
        cache,
        endpoints,
        cache_ttl,
        CurrencyPreference::resolve(currency, || std::env::var("DEEPSEEK_CURRENCY"))?,
    )
    .await
}

async fn fetch_snapshot_for(
    client: &reqwest::Client,
    api_key: &str,
    cache: &Cache,
    endpoints: &Endpoints,
    cache_ttl: Duration,
    preference: CurrencyPreference,
) -> Result<FetchOutcome> {
    cache.ensure_dir()?;
    let _lock = acquire_lock_async(&cache.lock_path(), LOCK_TIMEOUT).await?;
    let target = target_key(api_key, endpoints);
    // Currency changes affect the projection, not the API account. In
    // particular, they must not clear this source's rate-limit timer.
    let parse = |bytes: &[u8]| parse_cache(bytes, &target, preference);

    if let Some(outcome) =
        crate::outcome::fresh_scoped(cache, &target, cache_ttl, |bytes, _| parse(bytes))?
    {
        return Ok(outcome);
    }
    // Corrupt fresh cache: fall through to live fetch rather than return a
    // fabricated zero balance.

    match fetch_live(client, &endpoints.balance, api_key, preference).await {
        Ok(snap) => {
            let bytes = serde_json::to_vec(&snap_to_json(&snap, &target, preference))?;
            cache.write_payload(&bytes)?;
            Ok(crate::outcome::Outcome::fresh(snap))
        }
        Err(e) if e.is_transient() => crate::outcome::fallback(cache, None, e, parse),
        Err(AppError::Http { status, body }) => {
            cache.mark_stale();
            let last_error = Some(cache.write_last_error(status, &body));
            crate::outcome::fallback(cache, last_error, AppError::Http { status, body }, parse)
        }
        Err(e) => {
            cache.mark_stale();
            let last_error = Some(cache.write_last_error(0, &e.to_string()));
            crate::outcome::fallback(cache, last_error, e, parse)
        }
    }
}

/// Identity of the key the cached balance was read with. Replacing the key
/// can select another account, so a payload is reused, fresh or as a stale
/// fallback, only under the key that wrote it. The cache stores a
/// fingerprint, never the key.
fn target_key(api_key: &str, endpoints: &Endpoints) -> String {
    scoped_target(&[api_key, &endpoints.balance])
}

/// Cached money is required, not optional: a truncated or half-written payload
/// must be refetched rather than rendered as a $0.00 balance.
fn parse_cache(
    bytes: &[u8],
    target: &str,
    preference: CurrencyPreference,
) -> Result<DeepseekSnapshot> {
    let v: serde_json::Value = serde_json::from_slice(bytes)?;
    // A payload written under another key, or before the key was recorded,
    // can be another account's balance.
    if v["target"].as_str() != Some(target) {
        return Err(AppError::Schema(
            "deepseek cache belongs to a different key; refetching".into(),
        ));
    }
    let cached_preference = &v["selected_currency"];
    // An older snapshot without this field was always selected automatically.
    let preference_matches = match preference.selected() {
        Some(currency) => cached_preference.as_str() == Some(currency),
        None => cached_preference.is_null(),
    };
    if !preference_matches {
        return Err(AppError::Schema(
            "deepseek cache used a different currency preference; refetching".into(),
        ));
    }
    let money = |name: &str| -> Result<f64> {
        let n = v[name]
            .as_f64()
            .ok_or_else(|| AppError::Schema(format!("deepseek cache missing '{name}'")))?;
        if n.is_finite() {
            Ok(n)
        } else {
            Err(AppError::Schema(format!(
                "deepseek cache '{name}' is not finite"
            )))
        }
    };
    let currency = v["currency"]
        .as_str()
        .ok_or_else(|| AppError::Schema("deepseek cache missing 'currency'".into()))?;
    if !matches!(currency, "USD" | "CNY") {
        return Err(AppError::Schema(format!(
            "deepseek cache has unsupported currency {currency:?}"
        )));
    }
    if preference
        .selected()
        .is_some_and(|wanted| wanted != currency)
    {
        return Err(AppError::Schema(
            "deepseek cache has a different currency than selected".into(),
        ));
    }
    Ok(DeepseekSnapshot {
        is_available: v["is_available"]
            .as_bool()
            .ok_or_else(|| AppError::Schema("deepseek cache missing 'is_available'".into()))?,
        balance: money("balance")?,
        granted: money("granted")?,
        topped_up: money("topped_up")?,
        currency: currency.to_string(),
    })
}

fn snap_to_json(
    snap: &DeepseekSnapshot,
    target: &str,
    preference: CurrencyPreference,
) -> serde_json::Value {
    serde_json::json!({
        "target": target,
        "selected_currency": preference.selected(),
        "is_available": snap.is_available,
        "balance": snap.balance,
        "granted": snap.granted,
        "topped_up": snap.topped_up,
        "currency": snap.currency,
    })
}

async fn fetch_live(
    client: &reqwest::Client,
    url: &str,
    api_key: &str,
    preference: CurrencyPreference,
) -> Result<DeepseekSnapshot> {
    let resp = tokio::time::timeout(
        HTTP_TIMEOUT,
        client
            .get(url)
            .header("Authorization", format!("Bearer {api_key}"))
            .header("Accept", "application/json")
            .send(),
    )
    .await
    .map_err(|_| AppError::Transport(format!("deepseek timeout: {url}")))??;

    let status = resp.status();
    let bytes = crate::vendor::read_body_capped(resp, crate::vendor::MAX_BODY_BYTES).await?;

    if !status.is_success() {
        let body = String::from_utf8_lossy(&bytes).chars().take(200).collect();
        return Err(AppError::Http {
            status: status.as_u16(),
            body,
        });
    }

    let r: BalanceResponse = serde_json::from_slice(&bytes)
        .map_err(|e| AppError::Schema(format!("deepseek balance response: {e}")))?;
    r.into_snapshot_for(preference)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn cache_fixture() -> (TempDir, Cache) {
        let td = TempDir::new().unwrap();
        let cache = Cache::at(td.path().join("deepseek"));
        cache.ensure_dir().unwrap();
        (td, cache)
    }

    #[tokio::test]
    async fn configured_currency_applies_to_default_and_named_accounts() {
        let dir = TempDir::new().unwrap();
        let config_file = dir.path().join("config.toml");
        std::fs::write(
            &config_file,
            r#"
            [deepseek]
            currency = " cNy "
            api_key_env = ""
            api_key = "test-default"

            [[deepseek.accounts]]
            label = "work"
            api_key = "test-work"
            "#,
        )
        .unwrap();
        let config = crate::config::RuntimeConfig::load_from(&config_file).unwrap();
        let client = reqwest::Client::new();
        let mut server = mockito::Server::new_async().await;
        let endpoints = Endpoints {
            balance: format!("{}/user/balance", server.url()),
        };
        for (label, balance) in [(None, 12.0), (Some("work"), 34.0)] {
            // Empty/absent environment names and an injected absent Keychain
            // keep both account lookups entirely within the synthetic config.
            let key = config
                .resolve_account_api_key_for_with(crate::vendor::VendorId::Deepseek, label, None)
                .unwrap();
            let cache = Cache::at(dir.path().join(label.unwrap_or("default")));
            let request = server
                .mock("GET", "/user/balance")
                .match_header("authorization", format!("Bearer {key}").as_str())
                .with_body(serde_json::json!({
                    "is_available": true,
                    "balance_infos": [
                        {"currency":"USD", "total_balance":"2.00", "granted_balance":"0.00", "topped_up_balance":"2.00"},
                        {"currency":"CNY", "total_balance":balance.to_string(), "granted_balance":"0.00", "topped_up_balance":balance.to_string()}
                    ]
                }).to_string())
                .expect(1)
                .create_async()
                .await;
            for cached in [false, true] {
                let outcome = fetch_configured_snapshot(
                    &client,
                    &key,
                    &cache,
                    &endpoints,
                    Duration::from_secs(300),
                    config.preferences.deepseek_currency,
                )
                .await
                .unwrap();
                assert_eq!(outcome.snapshot.currency, "CNY");
                assert_eq!(outcome.snapshot.balance, balance);
                assert_eq!(outcome.off_the_wire(), !cached);
            }
            request.assert_async().await;
        }
    }

    #[tokio::test]
    async fn currency_change_keeps_the_source_backoff_but_not_the_old_projection() {
        let (_td, cache) = cache_fixture();
        let mut server = mockito::Server::new_async().await;
        let endpoints = Endpoints {
            balance: format!("{}/user/balance", server.url()),
        };
        let balances = server
            .mock("GET", "/user/balance")
            .with_body(r#"{
                "is_available":true,
                "balance_infos":[
                    {"currency":"USD","total_balance":"2.00","granted_balance":"0.00","topped_up_balance":"2.00"},
                    {"currency":"CNY","total_balance":"12.00","granted_balance":"0.00","topped_up_balance":"12.00"}
                ]
            }"#)
            .expect(2)
            .create_async()
            .await;
        let client = reqwest::Client::new();
        let ttl = Duration::from_secs(300);
        let fetch = |preference| {
            fetch_snapshot_for(&client, "test-key", &cache, &endpoints, ttl, preference)
        };

        let automatic = fetch(CurrencyPreference::Auto).await.unwrap();
        assert_eq!(automatic.snapshot.currency, "USD");
        cache.write_last_error(429, "rate limited");
        let deadline = std::fs::read(cache.retry_after_path()).unwrap();

        let still_automatic = fetch(CurrencyPreference::Auto).await.unwrap();
        assert!(still_automatic.stale);
        assert_eq!(still_automatic.snapshot.currency, "USD");
        assert!(matches!(
            fetch(CurrencyPreference::Cny).await,
            Err(AppError::Http { status: 429, .. })
        ));
        assert_eq!(std::fs::read(cache.retry_after_path()).unwrap(), deadline);

        std::fs::write(cache.retry_after_path(), "0").unwrap();
        let cny = fetch(CurrencyPreference::Cny).await.unwrap();
        assert!(!cny.stale);
        assert_eq!(cny.snapshot.currency, "CNY");
        assert!((cny.snapshot.balance - 12.0).abs() < 1e-9);
        assert_eq!(
            fetch(CurrencyPreference::Cny)
                .await
                .unwrap()
                .snapshot
                .currency,
            "CNY"
        );
        balances.assert_async().await;
    }

    #[test]
    fn cached_unknown_currency_is_rejected_like_a_live_response() {
        let target = target_key("sk-test", &Endpoints::default());
        let cache = serde_json::json!({
            "target": target,
            "is_available": true,
            "balance": 10.0,
            "granted": 10.0,
            "topped_up": 0.0,
            "currency": "EUR"
        });
        let error = parse_cache(
            cache.to_string().as_bytes(),
            &target,
            CurrencyPreference::Auto,
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("unsupported currency"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn live_200_returns_snapshot() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/user/balance")
            .with_status(200)
            .with_body(r#"{
                "is_available": true,
                "balance_infos": [
                    {"currency": "USD", "total_balance": "5.00", "granted_balance": "5.00", "topped_up_balance": "0.00"}
                ]
            }"#)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            balance: format!("{}/user/balance", server.url()),
        };
        let out = fetch_snapshot(
            &client,
            "sk-test",
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();
        assert!(out.snapshot.is_available);
        assert!((out.snapshot.balance - 5.0).abs() < 1e-9);
        assert_eq!(out.snapshot.currency, "USD");
        assert!(!out.stale);
    }

    /// The whole bug in one path. `reuse_cache` already puts the *redacted*
    /// message in the outcome — it reads it back from disk — and
    /// `fallback_with_error` then overwrote it with a pair built from the raw
    /// body. So the run that hit the `401` displayed the body and every run
    /// after it displayed the neutral message.
    ///
    /// Written against Deepseek because it is the smallest harness that reaches
    /// the shared path; the same two lines were repeated in five other vendors.
    #[tokio::test]
    async fn a_401_body_does_not_reach_the_outcome_when_a_cache_is_warm() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/user/balance")
            .with_status(401)
            .with_body("PANCEA user@example.test <credential>&token")
            .create_async()
            .await;

        let endpoints = Endpoints {
            balance: format!("{}/user/balance", server.url()),
        };
        let (_td, cache) = cache_fixture();
        let warm = serde_json::json!({
            "target": target_key("sk-test", &endpoints),
            "is_available": true,
            "balance": 5.0,
            "granted": 5.0,
            "topped_up": 0.0,
            "currency": "USD"
        });
        cache.write_payload(warm.to_string().as_bytes()).unwrap();

        let out = fetch_snapshot(
            &reqwest::Client::new(),
            "sk-test",
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();

        let (code, msg) = out.last_error.expect("the 401 must still be reported");
        assert_eq!(code, 401);
        assert_eq!(msg, crate::error::AUTH_FAILURE_MESSAGE);
        assert!(!msg.contains("PANCEA"), "{msg}");
        assert!(!msg.contains("<credential>"), "{msg}");
        assert!(out.stale);
    }

    #[tokio::test]
    async fn http_401_falls_back_to_cache() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/user/balance")
            .with_status(401)
            .with_body(r#"{"error": "invalid api key"}"#)
            .create_async()
            .await;

        let endpoints = Endpoints {
            balance: format!("{}/user/balance", server.url()),
        };
        let (_td, cache) = cache_fixture();
        let seed = serde_json::json!({
            "target": target_key("bad-key", &endpoints),
            "is_available": true,
            "balance": 3.0,
            "granted": 3.0,
            "topped_up": 0.0,
            "currency": "USD"
        });
        cache.write_payload(seed.to_string().as_bytes()).unwrap();

        let client = reqwest::Client::new();
        let out = fetch_snapshot(
            &client,
            "bad-key",
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();
        assert!(out.stale);
        assert!((out.snapshot.balance - 3.0).abs() < 1e-9);
        assert_eq!(out.last_error.as_ref().map(|(c, _)| *c), Some(401));
    }

    /// Replacing the key can select another DeepSeek account. Inside the TTL
    /// the new key is still asked for its own balance, and a refused key gets
    /// its own error, not the previous key's balance as a stale reading.
    #[tokio::test]
    async fn a_replaced_key_never_reuses_the_previous_keys_balance() {
        let mut server = mockito::Server::new_async().await;
        let balance = |total: &str| {
            serde_json::json!({
                "is_available": true,
                "balance_infos": [{
                    "currency": "USD",
                    "total_balance": total,
                    "granted_balance": "0.00",
                    "topped_up_balance": total,
                }],
            })
            .to_string()
        };
        let old = server
            .mock("GET", "/user/balance")
            .match_header("authorization", "Bearer old-key")
            .with_body(balance("3.00"))
            .expect(1)
            .create_async()
            .await;
        let new = server
            .mock("GET", "/user/balance")
            .match_header("authorization", "Bearer new-key")
            .with_body(balance("5.00"))
            .expect(1)
            .create_async()
            .await;
        let refused = server
            .mock("GET", "/user/balance")
            .match_header("authorization", "Bearer refused-key")
            .with_status(401)
            .with_body(r#"{"error": "invalid api key"}"#)
            .expect(1)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            balance: format!("{}/user/balance", server.url()),
        };
        let ttl = Duration::from_secs(600);

        let first = fetch_snapshot(&client, "old-key", &cache, &endpoints, ttl)
            .await
            .unwrap();
        assert!((first.snapshot.balance - 3.0).abs() < 1e-9);

        let replaced = fetch_snapshot(&client, "new-key", &cache, &endpoints, ttl)
            .await
            .unwrap();
        assert!((replaced.snapshot.balance - 5.0).abs() < 1e-9);
        assert!(!replaced.stale);

        let error = fetch_snapshot(&client, "refused-key", &cache, &endpoints, ttl)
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

    #[tokio::test]
    async fn cold_backoff_stays_with_the_key_that_received_it() {
        let mut server = mockito::Server::new_async().await;
        let limited = server
            .mock("GET", "/user/balance")
            .match_header("authorization", "Bearer limited-key")
            .with_status(429)
            .expect(1)
            .create_async()
            .await;
        let replacement = server
            .mock("GET", "/user/balance")
            .match_header("authorization", "Bearer replacement-key")
            .with_body(
                r#"{"is_available":true,"balance_infos":[{"currency":"USD",
                "total_balance":"5.00","granted_balance":"0.00","topped_up_balance":"5.00"}]}"#,
            )
            .expect(1)
            .create_async()
            .await;
        let client = reqwest::Client::new();
        let (_dir, cache) = cache_fixture();
        let endpoints = Endpoints {
            balance: format!("{}/user/balance", server.url()),
        };
        let ttl = Duration::from_secs(60);
        for _ in 0..2 {
            let err = fetch_snapshot(&client, "limited-key", &cache, &endpoints, ttl)
                .await
                .unwrap_err();
            assert!(matches!(err, AppError::Http { status: 429, .. }));
        }
        limited.assert_async().await;
        assert!(cache.backoff_remaining().is_some());

        let reading = fetch_snapshot(&client, "replacement-key", &cache, &endpoints, ttl)
            .await
            .expect("the replacement key does not inherit the limited key's backoff");
        assert!((reading.snapshot.balance - 5.0).abs() < f64::EPSILON);
        assert!(reading.off_the_wire());
        assert!(cache.backoff_remaining().is_none());
        assert!(cache.read_last_error().is_none());
        replacement.assert_async().await;
    }
}
