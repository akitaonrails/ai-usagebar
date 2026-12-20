//! Orchestrate: read ~/.codex/auth.json → maybe refresh → fetch usage → cache.
//!
//! Mirrors `anthropic::fetch::fetch_snapshot` but for the Codex OAuth flow.

use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Utc};
use tokio::time::{Instant, timeout_at};

use crate::cache::{Cache, LockGuard, acquire_lock_async};
use crate::error::{AppError, Result};
use crate::usage::OpenAiSnapshot;

use super::creds::{self, Tokens};
use super::oauth;
use super::types::UsageResponse;

pub const USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
const REFRESH_TIMEOUT: Duration = Duration::from_secs(25);
const LOCK_TIMEOUT: Duration = Duration::from_secs(45);
/// A switch holds the credentials lock for a few file writes only.
const CREDENTIALS_LOCK_TIMEOUT: Duration = Duration::from_secs(30);
/// How often a route that moved under the lock is followed. Each move means a
/// switch landed between two looks, so a second one is already rare.
const ROUTE_ATTEMPTS: usize = 3;

#[derive(Debug, Clone)]
pub struct Endpoints {
    pub usage: String,
    pub token: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            usage: USAGE_URL.into(),
            token: oauth::TOKEN_URL.into(),
        }
    }
}

/// This vendor's [`Outcome`](crate::outcome::Outcome) — the shared shape,
/// specialised to its snapshot.
pub type FetchOutcome = crate::outcome::Outcome<OpenAiSnapshot>;

pub async fn fetch_snapshot(
    client: &reqwest::Client,
    creds_path: &Path,
    cache: &Cache,
    endpoints: &Endpoints,
    cache_ttl: Duration,
) -> Result<FetchOutcome> {
    let route = || Ok(creds_path.to_path_buf());
    fetch_snapshot_routed(client, route, cache, endpoints, cache_ttl).await
}

/// [`fetch_snapshot`] for a login `account switch --codex` can move: `route`
/// names the file to read, and is asked again once that file's lock is held.
/// A path chosen before the lock can name the default slot after a switch
/// installed another account there, and that account's usage would then land
/// in this one's cache.
pub async fn fetch_snapshot_routed(
    client: &reqwest::Client,
    route: impl Fn() -> Result<PathBuf>,
    cache: &Cache,
    endpoints: &Endpoints,
    cache_ttl: Duration,
) -> Result<FetchOutcome> {
    cache.ensure_dir()?;
    let _lock = acquire_lock_async(&cache.lock_path(), LOCK_TIMEOUT).await?;
    let (creds_path, _credentials_lock) = lock_route(&route).await?;
    let creds_path = creds_path.as_path();

    let mut auth = creds::read_from(creds_path)?;
    let plan_hint = auth.tokens.plan_type_from_id_token();

    // A corrupt reading can be fetched again once the cooldown has expired.
    if let Some(outcome) = crate::outcome::fresh_cached(cache, cache_ttl, |bytes| {
        parse_payload(bytes, plan_hint.as_deref(), cache)
    })? {
        return Ok(outcome);
    }

    // Maybe refresh — Codex CLI doesn't always populate expires_at, so we use
    // the id_token's exp claim.
    let now = Utc::now().timestamp();
    let stale_token = oauth::needs_refresh(auth.tokens.expires_at_secs(), now);
    let have_refresh = !auth.tokens.refresh_token.trim().is_empty();
    if stale_token && !have_refresh {
        // A signed-out credentials file or a flow without refresh tokens has
        // an empty `refresh_token`. Don't POST an empty grant (the token
        // endpoint answers 400 and we would record an auth error). Also clear
        // any stale token-endpoint error from older builds, then continue with
        // the current access token: only the real usage request (or the
        // blank-token check below) decides whether to fall back to cache.
        cache.clear_last_error();
    } else if stale_token {
        match tokio::time::timeout(
            REFRESH_TIMEOUT,
            oauth::refresh(client, &endpoints.token, &auth.tokens.refresh_token),
        )
        .await
        {
            Ok(Ok(rr)) => {
                auth.tokens.access_token = rr.access_token;
                // A rotated refresh token exists only in memory until it is
                // persisted; losing it silently logs the user out on the next
                // run. See the matching comment in `anthropic::fetch`.
                let rotated = rr.refresh_token.is_some();
                if let Some(rt) = rr.refresh_token {
                    auth.tokens.refresh_token = rt;
                }
                if let Some(id) = rr.id_token {
                    auth.tokens.id_token = id;
                }
                // Expiry is normally read from the id_token's exp claim, so a
                // refresh that returns no new id_token would leave the old
                // (expired) claim in place and make every later run refresh
                // again. Record the response's own `expires_in` as the explicit
                // `expires_at` so the expiry is known either way.
                if let Some(secs) = rr.expires_in
                    && let Some(dt) = chrono::DateTime::from_timestamp(now + secs as i64, 0)
                {
                    auth.tokens.expires_at = Some(dt.to_rfc3339());
                }
                if let Err(e) = creds::write_back(creds_path, &auth)
                    && rotated
                {
                    let msg = format!(
                        "refreshed token could not be saved ({e}); the rotated \
                         refresh token is lost — re-run `codex login`"
                    );
                    cache.write_last_error(0, &msg);
                    return handle_auth_failure(cache, plan_hint.as_deref(), false);
                }
            }
            Ok(Err(AppError::Http { status, .. }))
                if crate::error::is_refresh_rejection(status) =>
            {
                // A present refresh token the token endpoint no longer accepts
                // used to abort here and serve the cached usage, though the
                // access token can still have minutes left. An empty refresh
                // token already continues with it; this 4xx is the same
                // situation, as in `anthropic::fetch`. 408, 429 and 5xx still
                // abort, so a timeout, rate limit or outage does not add a
                // usage request. Clear the token-endpoint error the way the
                // empty-refresh path does: only the usage request decides what
                // is shown.
                cache.clear_last_error();
            }
            Ok(Err(AppError::Http { status, body })) => {
                let last_error = Some(cache.write_last_error(status, &body));
                return fallback(
                    cache,
                    plan_hint.as_deref(),
                    last_error,
                    AppError::Http { status, body },
                );
            }
            Ok(Err(e)) if e.is_transient() => {
                return handle_auth_failure(cache, plan_hint.as_deref(), true);
            }
            Ok(Err(e)) => {
                let last_error = Some(cache.write_last_error(0, &e.to_string()));
                return fallback(cache, plan_hint.as_deref(), last_error, e);
            }
            Err(_) => return handle_auth_failure(cache, plan_hint.as_deref(), true),
        }
    }

    // A blank access token is a signed-out credentials file, never a rate
    // limit: sending `Authorization: Bearer ` would earn a 401/429, and the
    // 429 variant would arm the backoff so the card stays wrong after
    // re-login. Checked after any refresh so a blank-access/live-refresh
    // shape self-repairs first.
    if auth.tokens.access_token.trim().is_empty() {
        return fallback_silent(
            cache,
            plan_hint.as_deref(),
            AppError::Credentials("no access token; run `codex login` to log in".into()),
        );
    }

    match usage_with_reset_credits(
        Instant::now() + HTTP_TIMEOUT,
        fetch_usage(client, &endpoints.usage, &auth.tokens),
        fetch_reset_credits(client, &endpoints.usage, &auth.tokens),
    )
    .await
    {
        Ok(response) => {
            // Cache what we parse, not what arrived. The raw body carries the
            // account's `user_id`, `account_id` and `email`, none of which any
            // renderer reads — writing the parsed response is an allowlist by
            // construction, so a field OpenAI adds later cannot quietly start
            // living on disk. Same rule Command Code follows.
            cache.write_payload(&serde_json::to_vec(&response)?)?;
            // Use the same anchor as cache hits so this live view will not
            // report a different deadline from the very next cached view.
            // If a cache clear removed it, the wire reading still has a time.
            let observed_at = cache_observed_at(cache).unwrap_or_else(Utc::now);
            let snap = response.into_snapshot_at(plan_hint.as_deref(), Some(observed_at))?;
            Ok(crate::outcome::Outcome::fresh(snap))
        }
        Err(AppError::Http { status, body }) => {
            cache.mark_stale();
            let last_error = Some(cache.write_last_error(status, &body));
            fallback(
                cache,
                plan_hint.as_deref(),
                last_error,
                AppError::Http { status, body },
            )
        }
        Err(e) if e.is_transient() => fallback_silent(cache, plan_hint.as_deref(), e),
        Err(e) => {
            cache.mark_stale();
            let last_error = Some(cache.write_last_error(0, &e.to_string()));
            fallback(cache, plan_hint.as_deref(), last_error, e)
        }
    }
}

/// Lock the credential file `route` names and confirm, under that lock, that
/// it still names the same one. A switch holds every directory it touches, the
/// default slot's included, so an answer given under the lock stays true until
/// the read-refresh-write below is done.
async fn lock_route(route: &impl Fn() -> Result<PathBuf>) -> Result<(PathBuf, Option<LockGuard>)> {
    let mut path = route()?;
    for _ in 0..ROUTE_ATTEMPTS {
        let lock = lock_credentials(&path).await?;
        let settled = route()?;
        if settled == path {
            return Ok((path, lock));
        }
        path = settled;
    }
    Err(AppError::Transport(
        "openai: the Codex login kept moving between accounts".into(),
    ))
}

/// `account switch --codex` moves these files under the same lock, so a
/// refresh can never write one account's tokens over another's. Only an
/// existing directory is locked: creating one is not a fetch's business.
async fn lock_credentials(creds_path: &Path) -> Result<Option<LockGuard>> {
    let lock = super::account::lock_path(creds_path);
    Ok(match lock.parent() {
        Some(dir) if dir.is_dir() => {
            Some(acquire_lock_async(&lock, CREDENTIALS_LOCK_TIMEOUT).await?)
        }
        _ => None,
    })
}

fn fallback(
    cache: &Cache,
    plan_hint: Option<&str>,
    last_error: Option<(u16, String)>,
    original: AppError,
) -> Result<FetchOutcome> {
    crate::outcome::fallback(cache, last_error, original, |bytes| {
        parse_payload(bytes, plan_hint, cache)
    })
}

fn fallback_silent(
    cache: &Cache,
    plan_hint: Option<&str>,
    original: AppError,
) -> Result<FetchOutcome> {
    crate::outcome::fallback(cache, None, original, |bytes| {
        parse_payload(bytes, plan_hint, cache)
    })
}

/// Used when a refresh could not complete transiently or persisting a rotated
/// refresh token failed: "run `codex login` to re-auth" tells the user when
/// the stored rotation was lost instead of surfacing the low-level write error.
fn handle_auth_failure(
    cache: &Cache,
    plan_hint: Option<&str>,
    transient: bool,
) -> Result<FetchOutcome> {
    let original = if transient {
        AppError::Transport("openai: no cache and refresh failed transiently".into())
    } else {
        AppError::Credentials("openai: token refresh failed; run `codex login` to re-auth".into())
    };
    crate::outcome::fallback(cache, None, original, |bytes| {
        parse_payload(bytes, plan_hint, cache)
    })
}

fn parse_payload(bytes: &[u8], plan_hint: Option<&str>, cache: &Cache) -> Result<OpenAiSnapshot> {
    parse_response(bytes)?.into_snapshot_at(plan_hint, cache_observed_at(cache))
}

fn cache_observed_at(cache: &Cache) -> Option<DateTime<Utc>> {
    let elapsed = cache
        .payload_modified_at()?
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .ok()?;
    DateTime::from_timestamp(
        i64::try_from(elapsed.as_secs()).ok()?,
        elapsed.subsec_nanos(),
    )
}

/// The wire response, before it becomes a snapshot. Split out so the live path
/// can cache the parsed form rather than the raw body.
fn parse_response(bytes: &[u8]) -> Result<UsageResponse> {
    Ok(serde_json::from_slice(bytes)?)
}

fn authorized(client: &reqwest::Client, url: String, t: &Tokens) -> reqwest::RequestBuilder {
    let mut req = client
        .get(url)
        .header("Authorization", format!("Bearer {}", t.access_token))
        .header("User-Agent", "codex-cli");
    if let Some(aid) = t.account_id.as_deref() {
        req = req.header("ChatGPT-Account-Id", aid);
    }
    req
}

async fn fetch_usage(client: &reqwest::Client, url: &str, t: &Tokens) -> Result<UsageResponse> {
    let resp = authorized(client, url.to_string(), t).send().await?;
    let status = resp.status();
    let bytes = crate::vendor::read_body_preserving_status(resp).await?;

    if !status.is_success() {
        let body: String = String::from_utf8_lossy(&bytes).chars().take(200).collect();
        return Err(AppError::Http {
            status: status.as_u16(),
            body,
        });
    }
    let parsed: UsageResponse = serde_json::from_slice(&bytes)
        .map_err(|e| AppError::Schema(format!("openai usage response: {e}")))?;
    // Reject drift here, while the caller can still fall back to a good cache.
    parsed.clone().into_snapshot(None)?;
    Ok(parsed)
}

/// Both requests share one deadline. Missing expiry details must never
/// discard a usable quota or override the count from the usage endpoint.
async fn usage_with_reset_credits(
    deadline: Instant,
    usage: impl Future<Output = Result<UsageResponse>>,
    credits: impl Future<Output = Result<super::types::ResetCreditsBlock>>,
) -> Result<UsageResponse> {
    let mut parsed = timeout_at(deadline, usage)
        .await
        .map_err(|_| AppError::Transport("openai: usage request timed out".into()))??;
    if let Some(block) = &mut parsed.rate_limit_reset_credits
        && block.available_count > 0
        && let Ok(Ok(details)) = timeout_at(deadline, credits).await
    {
        block.credits = details.credits;
    }
    Ok(parsed)
}

async fn fetch_reset_credits(
    client: &reqwest::Client,
    usage_url: &str,
    t: &Tokens,
) -> Result<super::types::ResetCreditsBlock> {
    let base = usage_url.strip_suffix("/usage").unwrap_or(usage_url);
    let resp = authorized(client, format!("{base}/rate-limit-reset-credits"), t)
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        // The body is discarded rather than reported: this call is optional,
        // its failure never reaches the user, and it would only carry an
        // account-identifying error into a log.
        return Err(AppError::Http {
            status: status.as_u16(),
            body: String::new(),
        });
    }
    let bytes = crate::vendor::read_body_capped(resp, crate::vendor::MAX_BODY_BYTES).await?;
    serde_json::from_slice(&bytes)
        .map_err(|_| AppError::Schema("openai reset credits response is invalid".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tempfile::{NamedTempFile, TempDir};

    fn fake_jwt(claims: serde_json::Value) -> String {
        let h = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(br#"{"alg":"none","typ":"JWT"}"#);
        let p =
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(claims.to_string().as_bytes());
        format!("{h}.{p}.sig")
    }

    fn future_creds() -> NamedTempFile {
        // exp 1h in the future.
        let exp = Utc::now().timestamp() + 3600;
        let jwt = fake_jwt(serde_json::json!({
            "exp": exp,
            "https://api.openai.com/auth": {"chatgpt_plan_type": "plus"}
        }));
        let body = format!(
            r#"{{"tokens":{{"access_token":"AT","refresh_token":"RT","id_token":"{jwt}",
                "account_id":"acc"}}}}"#
        );
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(body.as_bytes()).unwrap();
        f.flush().unwrap();
        f
    }

    fn cache_fixture() -> (TempDir, Cache) {
        let td = TempDir::new().unwrap();
        let c = Cache::at(td.path().join("openai"));
        c.ensure_dir().unwrap();
        (td, c)
    }

    const RELATIVE_RESETS: &str = r#"{
        "plan_type":"plus",
        "rate_limit":{
            "primary_window":{"used_percent":75,"limit_window_seconds":18000,"reset_after_seconds":1800},
            "secondary_window":{"used_percent":40,"limit_window_seconds":604800,"reset_after_seconds":86400}
        },
        "code_review_rate_limit":{
            "primary_window":{"used_percent":20,"limit_window_seconds":604800,"reset_after_seconds":7200}
        },
        "additional_rate_limits":[{
            "limit_name":"test-pool",
            "rate_limit":{
                "primary_window":{"used_percent":60,"limit_window_seconds":18000,"reset_after_seconds":1200},
                "secondary_window":{"used_percent":30,"limit_window_seconds":604800,"reset_after_seconds":3600}
            }
        }]
    }"#;

    const RESET_OFFSETS: [i64; 5] = [1800, 86400, 7200, 1200, 3600];

    fn write_old_reading(cache: &Cache, bytes: &[u8]) -> std::time::SystemTime {
        cache.write_payload(bytes).unwrap();
        // Set the age without sleeping or touching a real cache. Read back
        // the timestamp at the filesystem's precision rather than assume it.
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(cache.payload_path())
            .unwrap();
        let observed = std::time::SystemTime::now() - Duration::from_secs(600);
        file.set_times(std::fs::FileTimes::new().set_modified(observed))
            .unwrap();
        file.metadata().unwrap().modified().unwrap()
    }

    fn reset_times(snapshot: &OpenAiSnapshot) -> [Option<DateTime<Utc>>; 5] {
        [
            snapshot.session.as_ref().unwrap().resets_at,
            snapshot.weekly.as_ref().unwrap().resets_at,
            snapshot.code_review.as_ref().unwrap().resets_at,
            snapshot.additional_limits[0]
                .session
                .as_ref()
                .unwrap()
                .resets_at,
            snapshot.additional_limits[0]
                .weekly
                .as_ref()
                .unwrap()
                .resets_at,
        ]
    }

    async fn check_cached_reset_anchor(ttl: Duration, backoff: bool, absolute: bool) {
        let mut server = mockito::Server::new_async().await;
        let request = server
            .mock("GET", "/usage")
            .with_status(503)
            .with_body("temporarily unavailable")
            .expect(usize::from(ttl.is_zero() && !backoff))
            .create_async()
            .await;
        let (_dir, cache) = cache_fixture();
        let mut payload: serde_json::Value = serde_json::from_str(RELATIVE_RESETS).unwrap();
        let paths = [
            "/rate_limit/primary_window",
            "/rate_limit/secondary_window",
            "/code_review_rate_limit/primary_window",
            "/additional_rate_limits/0/rate_limit/primary_window",
            "/additional_rate_limits/0/rate_limit/secondary_window",
        ];
        if absolute {
            for (path, offset) in paths.iter().zip(RESET_OFFSETS) {
                payload.pointer_mut(path).unwrap()["reset_at"] =
                    serde_json::json!(2_000_000_000_i64 + offset);
            }
        }
        let bytes = serde_json::to_vec(&payload).unwrap();
        let modified = write_old_reading(&cache, &bytes);
        let anchor = if absolute {
            chrono::DateTime::from_timestamp(2_000_000_000, 0).unwrap()
        } else {
            chrono::DateTime::<Utc>::from(modified)
        };
        if backoff {
            cache.write_last_error(429, "rate limited");
        }
        let retry_before = std::fs::read(cache.retry_after_path()).ok();
        let creds = future_creds();
        let outcome = fetch_snapshot(
            &reqwest::Client::new(),
            creds.path(),
            &cache,
            &Endpoints {
                usage: format!("{}/usage", server.url()),
                token: format!("{}/token", server.url()),
            },
            ttl,
        )
        .await
        .unwrap();
        request.assert_async().await;
        for (actual, seconds) in reset_times(&outcome.snapshot)
            .into_iter()
            .zip(RESET_OFFSETS)
        {
            let expected = anchor + chrono::Duration::seconds(seconds);
            assert_eq!(actual, Some(expected), "cached reset moved with the poll");
        }
        assert_eq!(outcome.stale, backoff || ttl.is_zero());
        assert_eq!(
            outcome.last_error.as_ref().map(|(status, _)| *status),
            if backoff {
                Some(429)
            } else if ttl.is_zero() {
                Some(503)
            } else {
                None
            }
        );
        assert_eq!(std::fs::read(cache.payload_path()).unwrap(), bytes);
        assert_eq!(std::fs::read(cache.retry_after_path()).ok(), retry_before);
        assert_eq!(
            std::fs::metadata(cache.payload_path())
                .unwrap()
                .modified()
                .unwrap(),
            modified
        );
    }

    #[tokio::test]
    async fn cached_relative_resets_use_the_reading_time_during_ttl_reuse() {
        check_cached_reset_anchor(Duration::from_secs(3600), false, false).await;
    }

    #[tokio::test]
    async fn cached_relative_resets_use_the_reading_time_during_backoff() {
        check_cached_reset_anchor(Duration::from_secs(60), true, false).await;
    }

    #[tokio::test]
    async fn cached_relative_resets_use_the_reading_time_after_http_failure() {
        check_cached_reset_anchor(Duration::ZERO, false, false).await;
    }

    #[tokio::test]
    async fn cached_absolute_resets_take_priority_over_relative_counters() {
        check_cached_reset_anchor(Duration::from_secs(3600), false, true).await;
    }

    #[tokio::test]
    async fn relative_resets_do_not_move_between_live_and_cached_readings() {
        let mut server = mockito::Server::new_async().await;
        let usage = server
            .mock("GET", "/usage")
            .with_body(RELATIVE_RESETS)
            .expect(1)
            .create_async()
            .await;
        let (_dir, cache) = cache_fixture();
        let creds = future_creds();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            usage: format!("{}/usage", server.url()),
            token: format!("{}/token", server.url()),
        };
        let live = fetch_snapshot(&client, creds.path(), &cache, &endpoints, Duration::ZERO)
            .await
            .unwrap();
        let cached = fetch_snapshot(
            &client,
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(60),
        )
        .await
        .unwrap();
        assert!(live.off_the_wire());
        assert!(!cached.stale);
        let live_resets = reset_times(&live.snapshot);
        assert!(live_resets.iter().all(Option::is_some));
        assert_eq!(live_resets, reset_times(&cached.snapshot));
        usage.assert_async().await;
    }

    #[tokio::test]
    async fn refresh_failure_keeps_cached_relative_resets_and_diagnostics() {
        let mut server = mockito::Server::new_async().await;
        let token = server
            .mock("POST", "/token")
            .with_status(503)
            .with_body("temporarily unavailable")
            .expect(1)
            .create_async()
            .await;
        let usage = server.mock("GET", "/usage").expect(0).create_async().await;
        let (_dir, cache) = cache_fixture();
        let observed_at = write_old_reading(&cache, RELATIVE_RESETS.as_bytes());
        let anchor = DateTime::<Utc>::from(observed_at);
        let creds = stale_creds_with_refresh();
        let out = fetch_snapshot(
            &reqwest::Client::new(),
            creds.path(),
            &cache,
            &Endpoints {
                usage: format!("{}/usage", server.url()),
                token: format!("{}/token", server.url()),
            },
            Duration::ZERO,
        )
        .await
        .unwrap();
        let expected =
            RESET_OFFSETS.map(|seconds| Some(anchor + chrono::Duration::seconds(seconds)));
        assert_eq!(reset_times(&out.snapshot), expected);
        assert!(out.stale);
        assert_eq!(out.last_error.unwrap().0, 503);
        token.assert_async().await;
        usage.assert_async().await;
    }

    #[tokio::test]
    async fn live_200_returns_snapshot_with_plan_from_id_token() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/backend-api/wham/usage")
            .with_status(200)
            .with_body(
                r#"{"plan_type":"plus","rate_limit":{
                "primary_window":{"used_percent":1,"limit_window_seconds":18000,"reset_at":1779597324},
                "secondary_window":{"used_percent":0,"limit_window_seconds":604800,"reset_at":1780184124}
            }}"#,
            )
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        let creds = future_creds();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let out = fetch_snapshot(
            &client,
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();
        assert_eq!(out.snapshot.plan, "ChatGPT Plus");
        assert_eq!(out.snapshot.session.as_ref().unwrap().utilization_pct, 1);
        assert!(!out.stale);
    }

    #[tokio::test]
    async fn weekly_only_primary_returns_weekly_snapshot() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/backend-api/wham/usage")
            .with_status(200)
            .with_body(
                r#"{"plan_type":"prolite","rate_limit":{
                "primary_window":{"used_percent":66,"limit_window_seconds":604800,"reset_at":1785261834},
                "secondary_window":null
            }}"#,
            )
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        let creds = future_creds();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let out = fetch_snapshot(
            &reqwest::Client::new(),
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();
        assert!(out.snapshot.session.is_none());
        assert_eq!(out.snapshot.weekly.unwrap().utilization_pct, 66);
    }

    #[tokio::test]
    async fn corrupt_fresh_cache_refetches_instead_of_showing_an_empty_snapshot() {
        // `reuse` used to swallow a parse failure into `empty(plan_hint)` and
        // serve that all-zero snapshot for the rest of the TTL.
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/backend-api/wham/usage")
            .with_status(200)
            .with_body(
                r#"{"plan_type":"pro","rate_limit":{"primary_window":{"used_percent":37,"limit_window_seconds":18000}}}"#,
            )
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        cache.write_payload(b"{ truncated").unwrap();

        let creds = future_creds();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        // A long TTL: the payload IS fresh, it is simply unusable.
        let out = fetch_snapshot(
            &client,
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(3600),
        )
        .await
        .unwrap();
        assert_eq!(out.snapshot.session.as_ref().unwrap().utilization_pct, 37);
        assert!(!out.stale);
    }

    #[tokio::test]
    async fn an_oversized_usage_429_still_blocks_the_next_poll() {
        let mut server = mockito::Server::new_async().await;
        let usage = server
            .mock("GET", "/backend-api/wham/usage")
            .with_status(429)
            .with_body(vec![b'x'; crate::vendor::MAX_BODY_BYTES + 1])
            .expect(1)
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        let creds = future_creds();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        for _ in 0..2 {
            fetch_snapshot(&client, creds.path(), &cache, &endpoints, Duration::ZERO)
                .await
                .unwrap_err();
            assert_eq!(cache.read_last_error().map(|(code, _)| code), Some(429));
            assert!(cache.backoff_remaining().is_some());
        }
        usage.assert_async().await;
    }

    #[tokio::test]
    async fn a_corrupt_reading_does_not_bypass_an_active_backoff() {
        let mut server = mockito::Server::new_async().await;
        let usage = server
            .mock("GET", "/backend-api/wham/usage")
            .with_status(200)
            .with_body(r#"{"plan_type":"pro"}"#)
            .expect(0)
            .create_async()
            .await;
        let token = server
            .mock("POST", "/oauth/token")
            .expect(0)
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        cache.write_payload(b"{ truncated").unwrap();
        let diagnostic = cache.write_last_error(429, "rate limited");
        let deadline = std::fs::read(cache.retry_after_path()).unwrap();
        let creds = future_creds();
        let error = fetch_snapshot(
            &reqwest::Client::new(),
            creds.path(),
            &cache,
            &Endpoints {
                usage: format!("{}/backend-api/wham/usage", server.url()),
                token: format!("{}/oauth/token", server.url()),
            },
            Duration::from_secs(3600),
        )
        .await
        .expect_err("a corrupt cached reading cannot bypass the cooldown");
        assert!(
            matches!(error, AppError::Http { status: 429, .. }),
            "{error}"
        );
        usage.assert_async().await;
        token.assert_async().await;
        assert_eq!(std::fs::read(cache.retry_after_path()).unwrap(), deadline);
        assert_eq!(cache.read_last_error(), Some(diagnostic));
    }

    /// The expiry lives behind a second endpoint. It has to reach the cache
    /// with the usage figures, or the deadline disappears for the rest of the
    /// TTL while the count beside it stays on screen.
    #[tokio::test]
    async fn banked_reset_expiries_are_fetched_and_cached_with_the_usage_figures() {
        let mut server = mockito::Server::new_async().await;
        let usage = server
            .mock("GET", "/backend-api/wham/usage")
            .with_body(
                r#"{"plan_type":"plus","future_field":true,"rate_limit":{
                    "primary_window":{"used_percent":81,"limit_window_seconds":18000,"reset_at":1786536977}},
                    "rate_limit_reset_credits":{"available_count":2}}"#,
            )
            .create_async()
            .await;
        let details = server
            .mock("GET", "/backend-api/wham/rate-limit-reset-credits")
            .with_body(
                r#"{"available_count":2,"credits":[
                    {"id":"c1","status":"available","title":"Full reset (Weekly + 5 hr)","expires_at":"2026-07-17T00:00:00Z"},
                    {"id":"c2","status":"available","title":"Full reset (Weekly + 5 hr)","expires_at":"2026-08-01T00:00:00Z"}]}"#,
            )
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let creds = future_creds();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let out = fetch_snapshot(
            &reqwest::Client::new(),
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();
        usage.assert_async().await;
        details.assert_async().await;
        assert_eq!(out.snapshot.reset_credits.as_ref().unwrap().available, 2);
        assert_eq!(
            out.snapshot.reset_credits.as_ref().unwrap().next_expiry(),
            Some("2026-07-17T00:00:00Z".parse().unwrap())
        );

        // The redemption id is what spends a credit; it must not be written to
        // disk just because it shared a response with the expiry.
        let cached = std::fs::read_to_string(cache.payload_path()).unwrap();
        assert!(!cached.contains("\"c1\""), "{cached}");
        // The cache holds the parsed response, so it holds only what a
        // renderer reads. An unknown field is dropped rather than kept — the
        // cache is a short-lived copy of something refetchable, and keeping
        // the whole body is how the account's identity ended up on disk.
        assert!(
            !cached.contains("future_field"),
            "the cache must not carry fields nothing parses: {cached}"
        );
        let reused = parse_payload(cached.as_bytes(), None, &cache).unwrap();
        assert_eq!(reused.reset_credits, out.snapshot.reset_credits);
    }

    /// The response carries the account's identity — `user_id`, `account_id`
    /// and `email` — and no renderer reads any of it. Caching the raw body put
    /// all three on disk for the life of the TTL. Caching the *parsed*
    /// response is an allowlist by construction: a field OpenAI adds later
    /// cannot start living there without someone adding it to the type first.
    #[tokio::test]
    async fn the_cache_holds_no_account_identity() {
        let mut server = mockito::Server::new_async().await;
        let usage = server
            .mock("GET", "/backend-api/wham/usage")
            .with_body(
                r#"{"plan_type":"pro",
                    "user_id":"user_abc123",
                    "account_id":"acct_abc123",
                    "email":"person@example.test",
                    "rate_limit":{"primary_window":{"used_percent":5,
                                  "limit_window_seconds":604800}}}"#,
            )
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let creds = future_creds();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let out = fetch_snapshot(
            &reqwest::Client::new(),
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();
        usage.assert_async().await;

        // The figures still arrive.
        assert_eq!(out.snapshot.weekly.as_ref().unwrap().utilization_pct, 5);

        let cached = std::fs::read_to_string(cache.payload_path()).unwrap();
        for identity in ["user_abc123", "acct_abc123", "person@example.test"] {
            assert!(
                !cached.contains(identity),
                "{identity} reached the cache: {cached}"
            );
        }
        for key in ["user_id", "account_id", "email"] {
            assert!(!cached.contains(key), "{key} reached the cache: {cached}");
        }
    }

    /// The detail call is an extra. When it fails, the count the usage
    /// endpoint reported is still true and still worth showing — refusing the
    /// whole refresh over a missing deadline would cost the quota figures too.
    #[tokio::test]
    async fn a_failed_detail_call_keeps_the_count_from_the_usage_response() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/backend-api/wham/usage")
            .with_body(
                r#"{"plan_type":"plus","rate_limit":{
                    "primary_window":{"used_percent":10,"limit_window_seconds":18000}},
                    "rate_limit_reset_credits":{"available_count":1}}"#,
            )
            .create_async()
            .await;
        let details = server
            .mock("GET", "/backend-api/wham/rate-limit-reset-credits")
            .with_status(404)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let creds = future_creds();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let out = fetch_snapshot(
            &reqwest::Client::new(),
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();
        details.assert_async().await;
        assert!(!out.stale);
        assert_eq!(out.snapshot.session.as_ref().unwrap().utilization_pct, 10);
        assert_eq!(out.snapshot.reset_credits.as_ref().unwrap().available, 1);
        assert!(
            out.snapshot
                .reset_credits
                .as_ref()
                .unwrap()
                .credits
                .is_empty()
        );
    }

    #[tokio::test]
    async fn only_the_usage_request_must_finish_by_the_shared_deadline() {
        use std::future::{pending, ready};

        // At the deadline Tokio polls an immediately ready future once.
        // Only the optional detail request is still pending.
        let usage = parse_response(
            br#"{"rate_limit":{"primary_window":{"used_percent":10,"limit_window_seconds":18000}},
                "rate_limit_reset_credits":{"available_count":1}}"#,
        );
        let response = usage_with_reset_credits(Instant::now(), ready(usage), pending())
            .await
            .unwrap();
        let snapshot = response.into_snapshot(None).unwrap();
        assert_eq!(snapshot.session.unwrap().utilization_pct, 10);
        let resets = snapshot.reset_credits.unwrap();
        assert_eq!(resets.available, 1);
        assert!(resets.credits.is_empty());

        let error = usage_with_reset_credits(Instant::now(), pending(), pending())
            .await
            .unwrap_err();
        assert!(error.is_transient());
    }

    /// With nothing banked there is nothing to detail. Asking anyway would
    /// double every refresh's request count for every account that has none.
    #[tokio::test]
    async fn no_banked_resets_means_no_second_request() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/backend-api/wham/usage")
            .with_body(
                r#"{"plan_type":"plus","rate_limit":{
                    "primary_window":{"used_percent":10,"limit_window_seconds":18000}},
                    "rate_limit_reset_credits":{"available_count":0}}"#,
            )
            .create_async()
            .await;
        let details = server
            .mock("GET", "/backend-api/wham/rate-limit-reset-credits")
            .expect(0)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let creds = future_creds();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let out = fetch_snapshot(
            &reqwest::Client::new(),
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();
        details.assert_async().await;
        assert_eq!(
            out.snapshot.reset_credits,
            Some(crate::usage::ResetCredits::default())
        );
    }

    #[tokio::test]
    async fn http_500_falls_back_to_cache_when_present() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/backend-api/wham/usage")
            .with_status(500)
            .with_body(r#"{"error":{"message":"upstream"}}"#)
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        cache
            .write_payload(
                br#"{"plan_type":"pro","rate_limit":{"primary_window":{"used_percent":50,"limit_window_seconds":18000}}}"#,
            )
            .unwrap();
        let creds = future_creds();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let out = fetch_snapshot(
            &client,
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();
        assert!(out.stale);
        assert_eq!(out.snapshot.session.as_ref().unwrap().utilization_pct, 50);
        assert_eq!(out.last_error.as_ref().map(|(c, _)| *c), Some(500));
    }

    /// Future-dated credentials at `path` whose access token is `token`.
    fn write_creds(path: &Path, token: &str) {
        let exp = Utc::now().timestamp() + 3600;
        let jwt = fake_jwt(serde_json::json!({
            "exp": exp,
            "https://api.openai.com/auth": {"chatgpt_plan_type": "plus"}
        }));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            format!(
                r#"{{"tokens":{{"access_token":"{token}","refresh_token":"RT",
                    "id_token":"{jwt}","account_id":"acc"}}}}"#
            ),
        )
        .unwrap();
    }

    #[tokio::test]
    async fn a_route_that_moves_under_the_lock_is_followed() {
        let mut server = mockito::Server::new_async().await;
        let usage = server
            .mock("GET", "/backend-api/wham/usage")
            .match_header("authorization", "Bearer AT-B")
            .with_status(200)
            .with_body(
                r#"{"plan_type":"plus","rate_limit":{
                "primary_window":{"used_percent":7,"limit_window_seconds":18000,"reset_at":1779597324},
                "secondary_window":null
            }}"#,
            )
            .expect(1)
            .create_async()
            .await;
        let (td, cache) = cache_fixture();
        let a = td.path().join("a").join("auth.json");
        let b = td.path().join("b").join("auth.json");
        write_creds(&a, "AT-A");
        write_creds(&b, "AT-B");
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        // The first look names A; by the time A's lock is held, a switch has
        // moved this account's login to B.
        let looks = AtomicUsize::new(0);
        let route = || {
            Ok(if looks.fetch_add(1, Ordering::SeqCst) == 0 {
                a.clone()
            } else {
                b.clone()
            })
        };
        let out = fetch_snapshot_routed(
            &reqwest::Client::new(),
            route,
            &cache,
            &endpoints,
            Duration::ZERO,
        )
        .await
        .unwrap();
        usage.assert_async().await;
        assert_eq!(out.snapshot.session.as_ref().unwrap().utilization_pct, 7);
        assert_eq!(looks.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn a_route_that_never_settles_is_transient() {
        let mut server = mockito::Server::new_async().await;
        let usage = server
            .mock("GET", "/backend-api/wham/usage")
            .expect(0)
            .create_async()
            .await;
        let (td, cache) = cache_fixture();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let looks = AtomicUsize::new(0);
        let route = || {
            let look = looks.fetch_add(1, Ordering::SeqCst);
            Ok(td.path().join(format!("auth-{look}.json")))
        };
        let error = fetch_snapshot_routed(
            &reqwest::Client::new(),
            route,
            &cache,
            &endpoints,
            Duration::ZERO,
        )
        .await
        .unwrap_err();
        usage.assert_async().await;
        assert!(error.is_transient(), "{error}");
        assert_eq!(looks.load(Ordering::SeqCst), ROUTE_ATTEMPTS + 1);
    }

    #[tokio::test]
    async fn a_blank_access_token_is_a_credentials_error_not_a_rate_limit() {
        // Signed-out credentials file: `.expect(0)` on every endpoint is the
        // assertion - a blank Bearer must never reach the network, where it
        // would earn a 401/429 and the 429 variant would arm the backoff.
        let mut server = mockito::Server::new_async().await;
        let refresh = server
            .mock("POST", "/oauth/token")
            .expect(0)
            .create_async()
            .await;
        let usage = server
            .mock("GET", "/backend-api/wham/usage")
            .expect(0)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(
            br#"{"tokens":{
                "access_token":"","refresh_token":"",
                "id_token":"","account_id":"acc"
            }}"#,
        )
        .unwrap();
        f.flush().unwrap();

        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let err = fetch_snapshot(
            &client,
            f.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap_err();

        assert!(
            matches!(err, AppError::Credentials(ref msg) if msg.contains("run `codex login`")),
            "blank access token must be a credentials error with the login hint, got {err:?}"
        );
        assert!(
            cache.backoff_remaining().is_none(),
            "a signed-out file must never arm the 429 backoff"
        );
        refresh.assert_async().await;
        usage.assert_async().await;
    }

    #[tokio::test]
    async fn a_blank_access_token_self_repairs_when_refresh_token_is_valid() {
        let mut server = mockito::Server::new_async().await;
        let refresh = server
            .mock("POST", "/oauth/token")
            .with_status(200)
            .with_body(r#"{"access_token":"AT-FRESH","refresh_token":"RT-NEW","expires_in":3600}"#)
            .expect(1)
            .create_async()
            .await;
        let usage = server
            .mock("GET", "/backend-api/wham/usage")
            .match_header("authorization", "Bearer AT-FRESH")
            .with_status(200)
            .with_body(
                r#"{"plan_type":"plus","rate_limit":{
                    "primary_window":{"used_percent":5,"limit_window_seconds":18000,"reset_at":1779597324},
                    "secondary_window":null
                }}"#,
            )
            .expect(1)
            .create_async()
            .await;

        let (td, cache) = cache_fixture();
        let creds_path = td.path().join("auth.json");
        std::fs::write(
            &creds_path,
            br#"{"tokens":{
                "access_token":"","refresh_token":"RT-OLD",
                "id_token":"","account_id":"acc"
            }}"#,
        )
        .unwrap();

        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let out = fetch_snapshot(
            &client,
            &creds_path,
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();

        refresh.assert_async().await;
        usage.assert_async().await;
        assert!(!out.stale);
        assert_eq!(out.snapshot.session.as_ref().unwrap().utilization_pct, 5);
    }

    #[tokio::test]
    async fn empty_refresh_token_clears_old_last_error_on_transient_fallback() {
        let mut server = mockito::Server::new_async().await;
        let refresh = server
            .mock("POST", "/oauth/token")
            .expect(0)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        cache
            .write_payload(
                br#"{"plan_type":"plus","rate_limit":{
                    "primary_window":{"used_percent":12,"limit_window_seconds":18000,"reset_at":1779597324},
                    "secondary_window":null
                }}"#,
            )
            .unwrap();
        cache.write_last_error(400, "Invalid request format");

        // Expired credentials with a live access token but no refresh token.
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(
            br#"{"tokens":{
                "access_token":"AT-VALID","refresh_token":"",
                "id_token":"","account_id":"acc"
            }}"#,
        )
        .unwrap();
        f.flush().unwrap();

        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(200))
            .build()
            .unwrap();
        let endpoints = Endpoints {
            usage: "http://127.0.0.1:1/backend-api/wham/usage".into(),
            token: format!("{}/oauth/token", server.url()),
        };
        let outcome = fetch_snapshot(
            &client,
            f.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();

        assert!(outcome.stale);
        assert!(outcome.last_error.is_none());
        assert!(cache.read_last_error().is_none());
        refresh.assert_async().await;
    }

    /// The reading the retired-refresh tests have cached: 17% and 77%.
    const CACHED_USAGE: &[u8] = br#"{"plan_type":"plus","rate_limit":{
        "primary_window":{"used_percent":17,"limit_window_seconds":18000,"reset_at":1779597324},
        "secondary_window":{"used_percent":77,"limit_window_seconds":604800,"reset_at":1780184124}
    }}"#;

    /// Credentials due for a refresh with a refresh token still stored:
    /// neither token is a JWT and there is no `expires_at`, so the expiry
    /// reads as 0.
    fn stale_creds_with_refresh() -> NamedTempFile {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(
            br#"{"tokens":{
                "access_token":"AT","refresh_token":"RT",
                "id_token":"","account_id":"acc"
            }}"#,
        )
        .unwrap();
        f.flush().unwrap();
        f
    }

    /// The token endpoint rejects the stored refresh token while the cache
    /// holds 17% / 77%. An empty refresh token already continues to GET
    /// usage; a rejected one must do the same and show the live reading.
    #[tokio::test]
    async fn retired_refresh_token_still_fetches_live_usage() {
        let mut server = mockito::Server::new_async().await;
        let refresh = server
            .mock("POST", "/oauth/token")
            .with_status(401)
            .with_body(r#"{"error":{"message":"Token reused","code":"refresh_token_reused"}}"#)
            .create_async()
            .await;
        let usage = server
            .mock("GET", "/backend-api/wham/usage")
            .match_header("authorization", "Bearer AT")
            .with_status(200)
            .with_body(
                r#"{"plan_type":"plus","rate_limit":{
                "primary_window":{"used_percent":61,"limit_window_seconds":18000,"reset_at":1779597324},
                "secondary_window":{"used_percent":99,"limit_window_seconds":604800,"reset_at":1780184124}
            }}"#,
            )
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        cache.write_payload(CACHED_USAGE).unwrap();
        let creds = stale_creds_with_refresh();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let out = fetch_snapshot(
            &client,
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();

        assert!(!out.stale);
        assert_eq!(out.snapshot.session.as_ref().unwrap().utilization_pct, 61);
        assert_eq!(out.snapshot.weekly.as_ref().unwrap().utilization_pct, 99);
        assert!(out.last_error.is_none());
        assert!(cache.read_last_error().is_none());
        refresh.assert_async().await;
        usage.assert_async().await;
    }

    /// A 429 from the token endpoint still stops before GET usage and arms
    /// the backoff: continuing would spend a usage request during a rate
    /// limit.
    #[tokio::test]
    async fn token_endpoint_429_does_not_fetch_usage() {
        let mut server = mockito::Server::new_async().await;
        let refresh = server
            .mock("POST", "/oauth/token")
            .with_status(429)
            .with_body(r#"{"error":{"message":"slow down"}}"#)
            .create_async()
            .await;
        let usage = server
            .mock("GET", "/backend-api/wham/usage")
            .expect(0)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        cache.write_payload(CACHED_USAGE).unwrap();
        let creds = stale_creds_with_refresh();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let out = fetch_snapshot(
            &client,
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();

        assert!(out.stale);
        assert_eq!(out.snapshot.weekly.as_ref().unwrap().utilization_pct, 77);
        assert_eq!(out.last_error.as_ref().map(|(c, _)| *c), Some(429));
        assert!(cache.backoff_remaining().is_some());
        refresh.assert_async().await;
        usage.assert_async().await;
    }

    /// The refresh error is not the diagnostic once usage cannot be reached:
    /// only the usage request decides, as on the empty-refresh path.
    #[tokio::test]
    async fn retired_refresh_clears_token_error_when_usage_is_transient() {
        let mut server = mockito::Server::new_async().await;
        let refresh = server
            .mock("POST", "/oauth/token")
            .with_status(400)
            .with_body(r#"{"error":"invalid_grant","error_description":"Refresh token expired"}"#)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        cache.write_payload(CACHED_USAGE).unwrap();
        let creds = stale_creds_with_refresh();
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(200))
            .build()
            .unwrap();
        let endpoints = Endpoints {
            usage: "http://127.0.0.1:1/backend-api/wham/usage".into(),
            token: format!("{}/oauth/token", server.url()),
        };
        let out = fetch_snapshot(
            &client,
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap();

        assert!(out.stale);
        assert_eq!(out.snapshot.weekly.as_ref().unwrap().utilization_pct, 77);
        assert!(out.last_error.is_none());
        assert!(cache.read_last_error().is_none());
        assert!(cache.backoff_remaining().is_none());
        refresh.assert_async().await;
    }

    #[tokio::test]
    async fn token_endpoint_non_rejection_http_without_cache_preserves_status_and_backoff() {
        for (status, expect_backoff) in [(408u16, false), (429, true), (503, false)] {
            let mut server = mockito::Server::new_async().await;
            let refresh = server
                .mock("POST", "/oauth/token")
                .with_status(status.into())
                .with_body(r#"{"error":"temporarily_unavailable"}"#)
                .expect(1)
                .create_async()
                .await;
            let usage = server
                .mock("GET", "/backend-api/wham/usage")
                .expect(0)
                .create_async()
                .await;

            let (_td, cache) = cache_fixture();
            let creds = stale_creds_with_refresh();
            let client = reqwest::Client::new();
            let endpoints = Endpoints {
                usage: format!("{}/backend-api/wham/usage", server.url()),
                token: format!("{}/oauth/token", server.url()),
            };
            let err = fetch_snapshot(
                &client,
                creds.path(),
                &cache,
                &endpoints,
                Duration::from_secs(0),
            )
            .await
            .unwrap_err();

            match &err {
                AppError::Http { status: got, .. } => assert_eq!(*got, status),
                other => panic!("expected Http error for {status}, got {other:?}"),
            }
            assert_eq!(cache.read_last_error().map(|(code, _)| code), Some(status));
            assert_eq!(cache.backoff_remaining().is_some(), expect_backoff);
            refresh.assert_async().await;
            usage.assert_async().await;
        }
    }

    #[tokio::test]
    async fn token_endpoint_schema_error_without_cache_is_not_a_credentials_error() {
        let mut server = mockito::Server::new_async().await;
        let refresh = server
            .mock("POST", "/oauth/token")
            .with_status(200)
            .with_body("{}")
            .expect(1)
            .create_async()
            .await;
        let usage = server
            .mock("GET", "/backend-api/wham/usage")
            .expect(0)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let creds = stale_creds_with_refresh();
        let client = reqwest::Client::new();
        let endpoints = Endpoints {
            usage: format!("{}/backend-api/wham/usage", server.url()),
            token: format!("{}/oauth/token", server.url()),
        };
        let err = fetch_snapshot(
            &client,
            creds.path(),
            &cache,
            &endpoints,
            Duration::from_secs(0),
        )
        .await
        .unwrap_err();

        assert!(matches!(err, AppError::Schema(_)), "{err:?}");
        assert_eq!(cache.read_last_error().map(|(code, _)| code), Some(0));
        refresh.assert_async().await;
        usage.assert_async().await;
    }
}
