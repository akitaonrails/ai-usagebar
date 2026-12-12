//! Lyceum billing-credit balance fetcher.
use super::types::Credits;
use crate::cache::{Cache, acquire_lock_async, scoped_target};
use crate::error::{AppError, Result};
use crate::usage::{LyceumSnapshot, finite_amount};
use crate::vendor::{MAX_BODY_BYTES, read_body_capped};
use std::time::Duration;

pub const BASE_URL: &str = "https://api.lyceum.technology";
const LOCK_TIMEOUT: Duration = Duration::from_secs(15);
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
#[derive(Debug, Clone)]
pub struct Endpoints {
    pub credits: String,
}
impl Default for Endpoints {
    fn default() -> Self {
        Self {
            credits: format!("{BASE_URL}/api/v2/external/billing/credits"),
        }
    }
}
pub type FetchOutcome = crate::outcome::Outcome<LyceumSnapshot>;

pub async fn fetch_snapshot(
    client: &reqwest::Client,
    api_key: &str,
    cache: &Cache,
    ttl: Duration,
) -> Result<FetchOutcome> {
    fetch_snapshot_at(client, api_key, cache, &Endpoints::default(), ttl).await
}

/// The endpoint is injected for hermetic tests.
async fn fetch_snapshot_at(
    client: &reqwest::Client,
    api_key: &str,
    cache: &Cache,
    endpoints: &Endpoints,
    ttl: Duration,
) -> Result<FetchOutcome> {
    cache.ensure_dir()?;
    let _lock = acquire_lock_async(&cache.lock_path(), LOCK_TIMEOUT).await?;
    let target = target_key(api_key, endpoints);
    if let Some(outcome) =
        crate::outcome::fresh_scoped(cache, &target, ttl, |bytes, _| parse_cache(bytes, &target))?
    {
        return Ok(outcome);
    }
    match fetch_live(client, api_key, endpoints).await {
        Ok(snapshot) => {
            cache.write_payload(&serde_json::to_vec(
                &serde_json::json!({"target": target, "snapshot": snapshot}),
            )?)?;
            Ok(crate::outcome::Outcome::fresh(snapshot))
        }
        Err(e) if e.is_transient() => {
            crate::outcome::fallback(cache, None, e, |bytes| parse_cache(bytes, &target))
        }
        Err(e) => {
            cache.mark_stale();
            let status = match &e {
                AppError::Http { status, .. } => *status,
                _ => 0,
            };
            let safe = match &e {
                AppError::Http { status, .. } => AppError::Http {
                    status: *status,
                    body: "Lyceum request failed".into(),
                },
                _ => AppError::Other("Lyceum request failed".into()),
            };
            let diag = cache.write_last_error(status, &safe.to_string());
            crate::outcome::fallback(cache, Some(diag), safe, |bytes| parse_cache(bytes, &target))
        }
    }
}

/// Identity of the key the cached balance was read with. Replacing the key
/// can select another account, so a payload is reused, fresh or as a stale
/// fallback, only under the key that wrote it. The cache stores a
/// fingerprint, never the key.
fn target_key(api_key: &str, endpoints: &Endpoints) -> String {
    scoped_target(&[api_key, &endpoints.credits])
}

fn parse_cache(bytes: &[u8], target: &str) -> Result<LyceumSnapshot> {
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    // A payload written under another key, or before the key was recorded,
    // can be another account's balance.
    if value["target"].as_str() != Some(target) {
        return Err(AppError::Schema(
            "lyceum cache belongs to a different key; refetching".into(),
        ));
    }
    let snapshot = value
        .get("snapshot")
        .ok_or_else(|| AppError::Schema("lyceum cache missing snapshot".into()))?;
    let field = |name: &str| -> Result<f64> {
        let n = snapshot
            .get(name)
            .and_then(serde_json::Value::as_f64)
            .ok_or_else(|| AppError::Schema(format!("lyceum cache missing {name}")))?;
        finite_amount("lyceum cache", name, n)
    };
    Ok(LyceumSnapshot {
        available_credits: field("available_credits")?,
        used_credits: field("used_credits")?,
        total_credits_used: field("total_credits_used")?,
        remaining_credits: field("remaining_credits")?,
        monthly_free_credits: field("monthly_free_credits")?,
        purchased_credits: field("purchased_credits")?,
    })
}

async fn fetch_live(
    client: &reqwest::Client,
    key: &str,
    endpoints: &Endpoints,
) -> Result<LyceumSnapshot> {
    let response = tokio::time::timeout(
        HTTP_TIMEOUT,
        client
            .get(&endpoints.credits)
            .bearer_auth(key)
            .header("Accept", "application/json")
            .send(),
    )
    .await
    .map_err(|_| AppError::Transport("lyceum request timed out".into()))??;
    let status = response.status();
    let body = read_body_capped(response, MAX_BODY_BYTES).await?;
    if !status.is_success() {
        return Err(AppError::Http {
            status: status.as_u16(),
            body: "Lyceum billing request failed".into(),
        });
    }
    let response: Credits = serde_json::from_slice(&body)
        .map_err(|_| AppError::Schema("lyceum: invalid credits response".into()))?;
    response.into_snapshot()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    #[tokio::test]
    async fn request_uses_bearer_and_parses_credit_balance() {
        let mut server = mockito::Server::new_async().await;
        let mock = server.mock("GET", "/api/v2/external/billing/credits").match_header("authorization", "Bearer synthetic-key").with_status(200).with_body(r#"{"available_credits":13.5,"used_credits":2.5,"total_credits_used":2.5,"remaining_credits":13.5,"monthly_free_credits":0,"purchased_credits":10,"extra":true}"#).create_async().await;
        let endpoint = Endpoints {
            credits: format!("{}/api/v2/external/billing/credits", server.url()),
        };
        let got = fetch_live(&reqwest::Client::new(), "synthetic-key", &endpoint)
            .await
            .unwrap();
        mock.assert();
        assert_eq!(got.available_credits, 13.5);
    }
    #[tokio::test]
    async fn unauthorized_response_does_not_echo_body() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("GET", "/api/v2/external/billing/credits")
            .with_status(401)
            .with_body("private synthetic credential")
            .create_async()
            .await;
        let endpoint = Endpoints {
            credits: format!("{}/api/v2/external/billing/credits", server.url()),
        };
        let err = fetch_live(&reqwest::Client::new(), "synthetic-key", &endpoint)
            .await
            .unwrap_err();
        assert!(!err.to_string().contains("private synthetic credential"));
        mock.assert();
    }
    #[test]
    fn cache_round_trips_balance_only_snapshot() {
        let td = TempDir::new().unwrap();
        let cache = Cache::at(td.path().join("lyceum"));
        cache.ensure_dir().unwrap();
        let target = target_key("synthetic-key", &Endpoints::default());
        let raw = serde_json::to_vec(&serde_json::json!({"target":target,"snapshot":{"available_credits":10.0,"used_credits":1.0,"total_credits_used":1.0,"remaining_credits":10.0,"monthly_free_credits":0.0,"purchased_credits":10.0}})).unwrap();
        let parsed = parse_cache(&raw, &target).unwrap();
        assert_eq!(parsed.remaining_credits, 10.0);
        let broken = serde_json::json!({
            "target": target,
            "snapshot": { "available_credits": 10 },
        });
        assert!(parse_cache(broken.to_string().as_bytes(), &target).is_err());
    }
    /// Replacing the key can select another Lyceum account. Inside the TTL
    /// the new key is still asked for its own balance, and a refused key gets
    /// its own error, not the previous key's balance as a stale reading.
    #[tokio::test]
    async fn a_replaced_key_never_reuses_the_previous_keys_balance() {
        let mut server = mockito::Server::new_async().await;
        let path = "/api/v2/external/billing/credits";
        let credits = |remaining: f64| {
            serde_json::json!({
                "available_credits": remaining,
                "used_credits": 0.0,
                "total_credits_used": 0.0,
                "remaining_credits": remaining,
            })
            .to_string()
        };
        let old = server
            .mock("GET", path)
            .match_header("authorization", "Bearer old-key")
            .with_body(credits(3.0))
            .expect(1)
            .create_async()
            .await;
        let new = server
            .mock("GET", path)
            .match_header("authorization", "Bearer new-key")
            .with_body(credits(5.0))
            .expect(1)
            .create_async()
            .await;
        let refused = server
            .mock("GET", path)
            .match_header("authorization", "Bearer refused-key")
            .with_status(401)
            .expect(1)
            .create_async()
            .await;
        let td = TempDir::new().unwrap();
        let cache = Cache::at(td.path().join("lyceum"));
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            credits: format!("{}{path}", server.url()),
        };
        let ttl = Duration::from_secs(600);
        let first = fetch_snapshot_at(&client, "old-key", &cache, &endpoints, ttl)
            .await
            .unwrap();
        assert_eq!(first.snapshot.remaining_credits, 3.0);
        let replaced = fetch_snapshot_at(&client, "new-key", &cache, &endpoints, ttl)
            .await
            .unwrap();
        assert_eq!(replaced.snapshot.remaining_credits, 5.0);
        assert!(!replaced.stale);
        let error = fetch_snapshot_at(&client, "refused-key", &cache, &endpoints, ttl)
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
