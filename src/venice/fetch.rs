//! Venice fetch — API-key balances from `/api_keys/rate_limits`.

use std::time::Duration;

use crate::cache::{Cache, acquire_lock_async};
use crate::error::{AppError, Result};
use crate::usage::VeniceSnapshot;
use crate::vendor::{MAX_BODY_BYTES, read_body_capped};

use super::types::parse_snapshot;

pub const BASE_URL: &str = "https://api.venice.ai/api/v1";
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
const LOCK_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone)]
pub struct Endpoints {
    pub rate_limits: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            rate_limits: format!("{BASE_URL}/api_keys/rate_limits"),
        }
    }
}

pub type FetchOutcome = crate::outcome::Outcome<VeniceSnapshot>;

pub async fn fetch_snapshot(
    client: &reqwest::Client,
    api_key: &str,
    cache: &Cache,
    endpoints: &Endpoints,
    cache_ttl: Duration,
) -> Result<FetchOutcome> {
    cache.ensure_dir()?;
    let _lock = acquire_lock_async(&cache.lock_path(), LOCK_TIMEOUT).await?;

    if let Some(bytes) = cache.fresh_payload(cache_ttl)?
        && let Ok(outcome) = reuse_cache(&bytes, cache, false)
    {
        return Ok(outcome);
    }

    match fetch_live(client, endpoints, api_key).await {
        Ok(snapshot) => {
            let bytes = serde_json::to_vec(&serde_json::json!({"snapshot": {
                "usd": snapshot.usd,
                "diem": snapshot.diem,
                "bundled_credits": snapshot.bundled_credits,
                "access_permitted": snapshot.access_permitted,
            }}))?;
            cache.write_payload(&bytes)?;
            Ok(crate::outcome::Outcome::fresh(snapshot))
        }
        Err(e) if e.is_transient() => crate::outcome::fallback(cache, None, e, parse_cache),
        Err(AppError::Http { status, body }) => {
            cache.mark_stale();
            let diag = cache.write_last_error(status, &body);
            crate::outcome::fallback(
                cache,
                Some(diag),
                AppError::Http { status, body },
                parse_cache,
            )
        }
        Err(e) => {
            cache.mark_stale();
            let diag = cache.write_last_error(0, &e.to_string());
            crate::outcome::fallback(cache, Some(diag), e, parse_cache)
        }
    }
}

fn reuse_cache(bytes: &[u8], cache: &Cache, stale: bool) -> Result<FetchOutcome> {
    Ok(crate::outcome::Outcome::cached(
        parse_cache(bytes)?,
        cache,
        stale,
    ))
}

fn parse_cache(bytes: &[u8]) -> Result<VeniceSnapshot> {
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    let snap = value
        .get("snapshot")
        .ok_or_else(|| AppError::Schema("venice cache missing 'snapshot'".into()))?;
    let number = |field: &str| -> Result<f64> {
        let value = snap[field]
            .as_f64()
            .ok_or_else(|| AppError::Schema(format!("venice cache missing '{field}'")))?;
        if value.is_finite() && value >= 0.0 {
            Ok(value)
        } else {
            Err(AppError::Schema(format!(
                "venice cache '{field}' is invalid"
            )))
        }
    };
    Ok(VeniceSnapshot {
        usd: number("usd")?,
        diem: number("diem")?,
        bundled_credits: number("bundled_credits")?,
        access_permitted: snap["access_permitted"]
            .as_bool()
            .ok_or_else(|| AppError::Schema("venice cache missing 'access_permitted'".into()))?,
    })
}

async fn fetch_live(
    client: &reqwest::Client,
    endpoints: &Endpoints,
    api_key: &str,
) -> Result<VeniceSnapshot> {
    let response = tokio::time::timeout(
        HTTP_TIMEOUT,
        client
            .get(&endpoints.rate_limits)
            .bearer_auth(api_key)
            .send(),
    )
    .await
    .map_err(|_| AppError::Transport(format!("venice timeout: {}", endpoints.rate_limits)))??;

    let status = response.status();
    let bytes = read_body_capped(response, MAX_BODY_BYTES).await?;
    if !status.is_success() {
        let body = String::from_utf8_lossy(&bytes).chars().take(200).collect();
        return Err(AppError::Http {
            status: status.as_u16(),
            body,
        });
    }
    parse_snapshot(&bytes)
}
