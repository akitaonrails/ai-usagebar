//! SuperGrok fetch/cache orchestration around Grok Build's billing ACP method.

use std::future::Future;
use std::path::Path;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::cache::{Cache, acquire_lock_async};
use crate::error::{AppError, Result};
use crate::usage::{SuperGrokPeriod, SuperGrokSnapshot};

use super::scope::ScopePaths;
use super::{acp, cli_usage, direct, resets, scope, types};

const LOCK_TIMEOUT: Duration = Duration::from_secs(15);
const CACHE_SCHEMA: u8 = 4;

/// This vendor's [`Outcome`](crate::outcome::Outcome) — the shared shape,
/// specialised to its snapshot.
pub type FetchOutcome = crate::outcome::Outcome<SuperGrokSnapshot>;

pub async fn fetch_snapshot(
    grok_binary: &Path,
    scope_paths: &ScopePaths,
    cache: &Cache,
    cache_ttl: Duration,
) -> Result<FetchOutcome> {
    fetch_snapshot_with(
        cache,
        cache_ttl,
        Utc::now(),
        || scope::fingerprint(scope_paths),
        || fetch_billing_any(grok_binary, scope_paths),
    )
    .await
}

/// Direct HTTPS billing first, then the CLI: `grok usage --json`, then the
/// ACP process.
///
/// Grok Build CLI 1.0.13 removed the `x.ai/billing` ACP extension, so the
/// documented proxy endpoint is now the primary transport. Grok Build 2.x
/// signs in through a unified session the proxy does not accept, and its
/// `grok usage --json` reads the pool through that sign-in (#735). The ACP
/// path keeps serving builds where neither is available. When every transport
/// fails, the direct error is reported — it reflects the actual login state.
async fn fetch_billing_any(
    grok_binary: &Path,
    scope_paths: &ScopePaths,
) -> Result<types::BillingResponse> {
    let grok_binary = super::resolve_grok_binary(grok_binary);
    let direct = direct::fetch_billing(&scope_paths.auth).await;
    let prefer_cli_error = matches!(direct, Err(AppError::Credentials(_)))
        && direct::has_unified_session(&scope_paths.auth);
    let mut response = billing_with_fallbacks(
        direct,
        prefer_cli_error,
        cli_usage::fetch_billing_outcome(&grok_binary),
        acp::fetch_billing(&grok_binary),
    )
    .await?;
    response.reset_credits = resets::fetch(&scope_paths.auth).await.unwrap_or_default();
    if response.subscription_tier_display.is_none()
        && let Ok(Some(display)) = direct::fetch_plan_display(&scope_paths.auth).await
    {
        response.subscription_tier_display = Some(display);
    }
    Ok(response)
}

async fn billing_with_fallbacks(
    direct: Result<types::BillingResponse>,
    prefer_cli_error: bool,
    cli_usage: impl Future<
        Output = std::result::Result<types::BillingResponse, cli_usage::CliUsageError>,
    >,
    acp: impl Future<Output = Result<types::BillingResponse>>,
) -> Result<types::BillingResponse> {
    match direct {
        Ok(response) => Ok(response),
        // Neither CLI fallback should request billing again while rate-limited:
        // a retry could extend the limit or hide the 429 from cache backoff.
        Err(error @ AppError::Http { status: 429, .. }) => Err(error),
        Err(direct_error) => match cli_usage.await {
            Ok(response) => Ok(response),
            Err(cli_usage::CliUsageError::Terminal(cli_error)) => Err(if prefer_cli_error {
                cli_error
            } else {
                direct_error
            }),
            Err(cli_usage::CliUsageError::TryAcp(cli_error)) => match acp.await {
                Ok(response) => Ok(response),
                Err(_) => Err(if prefer_cli_error {
                    cli_error
                } else {
                    direct_error
                }),
            },
        },
    }
}

async fn fetch_snapshot_with<S, F, Fut>(
    cache: &Cache,
    cache_ttl: Duration,
    now: DateTime<Utc>,
    read_scope: S,
    fetch_billing: F,
) -> Result<FetchOutcome>
where
    S: Fn() -> Option<String>,
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<types::BillingResponse>>,
{
    cache.ensure_dir()?;
    let _lock = acquire_lock_async(&cache.lock_path(), LOCK_TIMEOUT).await?;
    let scope_before = read_scope();

    if let Some(account_scope) = scope_before.as_deref()
        && let Some(bytes) = cache.fresh_payload(cache_ttl)?
        && let Ok(outcome) = reuse_cache(&bytes, cache, false, account_scope)
        && !period_has_ended(&outcome.snapshot, now)
    {
        return Ok(outcome);
    }
    // An ended period or an unverifiable login cannot be shown, but neither
    // makes another billing request safe while the shared backoff is armed.
    if let Some(remaining) = cache.backoff_remaining() {
        return Err(AppError::Http {
            status: 429,
            body: format!(
                "rate limited; next attempt in {}",
                crate::cache::human_backoff(remaining)
            ),
        });
    }

    match fetch_billing().await {
        Ok(response) => {
            let account_scope = scope_before.as_deref().unwrap_or("uncached");
            let mut snapshot = match types::to_snapshot(response, account_scope) {
                Ok(snapshot) => snapshot,
                Err(error) => return fallback(cache, scope_before.as_deref(), now, error),
            };
            let scope_after = read_scope();

            // A concurrent login, config change, or token rotation means the
            // account identity was not stable across the request. Return the
            // live result, but do not bind it to either cache scope.
            if scope_before.is_some() && scope_before == scope_after {
                let account_scope = scope_before.as_deref().expect("checked Some");
                snapshot.account = account_scope.to_string();
                let bytes =
                    serde_json::to_vec(&CachedEnvelope::from_snapshot(account_scope, &snapshot))?;
                cache.write_payload(&bytes)?;
            } else {
                snapshot.account = "uncached".into();
            }

            Ok(crate::outcome::Outcome::fresh(snapshot))
        }
        Err(error) => fallback(cache, scope_before.as_deref(), now, error),
    }
}

fn period_has_ended(snapshot: &SuperGrokSnapshot, now: DateTime<Utc>) -> bool {
    snapshot.reset_at.is_some_and(|reset| reset <= now)
}

#[derive(Debug, Serialize, Deserialize)]
struct CachedEnvelope {
    schema: u8,
    scope: String,
    snapshot: CachedSnapshot,
}

#[derive(Debug, Serialize, Deserialize)]
struct CachedSnapshot {
    plan: String,
    percent: i32,
    period: String,
    reset_at: Option<DateTime<Utc>>,
    prepaid_balance: Option<f64>,
    #[serde(default)]
    reset_credits: crate::usage::ResetCredits,
    #[serde(default)]
    products: Vec<crate::usage::SuperGrokProduct>,
    /// Absent on caches written before additional usage was recorded. Those
    /// still load; the line stays hidden until the next refresh.
    #[serde(default)]
    on_demand_used_cents: Option<i64>,
    #[serde(default)]
    on_demand_cap_cents: Option<i64>,
}

impl CachedEnvelope {
    fn from_snapshot(scope: &str, snapshot: &SuperGrokSnapshot) -> Self {
        let period = match snapshot.period {
            SuperGrokPeriod::Weekly => "weekly",
            SuperGrokPeriod::Monthly => "monthly",
            SuperGrokPeriod::Unknown => "unknown",
        };
        Self {
            schema: CACHE_SCHEMA,
            scope: scope.to_string(),
            snapshot: CachedSnapshot {
                plan: snapshot.plan.clone(),
                percent: snapshot.weekly_pct,
                period: period.to_string(),
                reset_at: snapshot.reset_at,
                prepaid_balance: snapshot.prepaid_balance,
                reset_credits: snapshot.reset_credits.clone(),
                products: snapshot.products.clone(),
                on_demand_used_cents: snapshot.on_demand_used_cents,
                on_demand_cap_cents: snapshot.on_demand_cap_cents,
            },
        }
    }
}

fn parse_cache(bytes: &[u8], account_scope: &str) -> Result<SuperGrokSnapshot> {
    let cached: CachedEnvelope = serde_json::from_slice(bytes)?;
    if cached.schema != CACHE_SCHEMA {
        return Err(AppError::Schema(
            "SuperGrok cache schema is obsolete; refetching".into(),
        ));
    }
    if cached.scope != account_scope {
        return Err(AppError::Schema(
            "SuperGrok cache belongs to a different login; refetching".into(),
        ));
    }
    if !(0..=100).contains(&cached.snapshot.percent) {
        return Err(AppError::Schema(
            "SuperGrok cached percentage is out of range".into(),
        ));
    }
    if cached.snapshot.plan.chars().count() > 128
        || cached.snapshot.plan.chars().any(char::is_control)
    {
        return Err(AppError::Schema(
            "SuperGrok cached plan label is invalid".into(),
        ));
    }
    let period = match cached.snapshot.period.as_str() {
        "weekly" => SuperGrokPeriod::Weekly,
        "monthly" => SuperGrokPeriod::Monthly,
        "unknown" => SuperGrokPeriod::Unknown,
        _ => {
            return Err(AppError::Schema(
                "SuperGrok cached period kind is invalid".into(),
            ));
        }
    };
    if cached
        .snapshot
        .prepaid_balance
        .is_some_and(|balance| !balance.is_finite() || balance < 0.0)
    {
        return Err(AppError::Schema(
            "SuperGrok cached prepaid balance is invalid".into(),
        ));
    }
    // The count comes from the tokens themselves, so more expiries than
    // credits means the two disagree about what was in the response.
    if cached.snapshot.reset_credits.credits.len()
        > cached.snapshot.reset_credits.available as usize
    {
        return Err(AppError::Schema(
            "SuperGrok cached reset credits are inconsistent".into(),
        ));
    }
    for product in &cached.snapshot.products {
        if !(0..=100).contains(&product.percent)
            || product.label.is_empty()
            || product.label.chars().count() > 128
            || product.label.chars().any(char::is_control)
        {
            return Err(AppError::Schema(
                "SuperGrok cached product row is invalid".into(),
            ));
        }
    }
    for (name, cents) in [
        ("on-demand spend", cached.snapshot.on_demand_used_cents),
        ("on-demand cap", cached.snapshot.on_demand_cap_cents),
    ] {
        if cents.is_some_and(|cents| cents < 0) {
            return Err(AppError::Schema(format!(
                "SuperGrok cached {name} is invalid"
            )));
        }
    }

    Ok(SuperGrokSnapshot {
        plan: cached.snapshot.plan,
        account: account_scope.to_string(),
        weekly_pct: cached.snapshot.percent,
        period,
        reset_at: cached.snapshot.reset_at,
        prepaid_balance: cached.snapshot.prepaid_balance,
        reset_credits: cached.snapshot.reset_credits,
        products: cached.snapshot.products,
        on_demand_used_cents: cached.snapshot.on_demand_used_cents,
        on_demand_cap_cents: cached.snapshot.on_demand_cap_cents,
    })
}

fn reuse_cache(
    bytes: &[u8],
    cache: &Cache,
    stale: bool,
    account_scope: &str,
) -> Result<FetchOutcome> {
    Ok(crate::outcome::Outcome::cached(
        parse_cache(bytes, account_scope)?,
        cache,
        stale,
    ))
}

/// SuperGrok adds one rule to the shared policy: a cached snapshot whose
/// billing period has already ended is not a stale figure, it is a wrong one,
/// so it is rejected the same way an unparseable payload is — by failing the
/// parse, which makes `outcome::fallback` return the original error.
fn fallback(
    cache: &Cache,
    account_scope: Option<&str>,
    now: DateTime<Utc>,
    original: AppError,
) -> Result<FetchOutcome> {
    // A 429 must stop the next request even when there is no usable figure to
    // attach an error to (a cold cache, an ended period, or a changed login).
    if matches!(original, AppError::Http { status: 429, .. }) {
        cache.note_rate_limit_at(SystemTime::now());
    }
    let Some(account_scope) = account_scope else {
        return Err(original);
    };
    let error = error_to_pair(&original);
    let mut outcome = crate::outcome::fallback(cache, None, original, |bytes| {
        let snapshot = parse_cache(bytes, account_scope)?;
        if period_has_ended(&snapshot, now) {
            return Err(AppError::Schema(
                "cached SuperGrok period has already ended".into(),
            ));
        }
        Ok(snapshot)
    })?;
    // Only once a figure is actually going on screen is the failure worth
    // recording beside it, and the outcome shows what was recorded: the
    // cache redacts an auth failure's body, the raw pair does not.
    cache.mark_stale();
    outcome.last_error = Some(cache.write_last_error(error.0, &error.1));
    Ok(outcome)
}

fn error_to_pair(error: &AppError) -> (u16, String) {
    match error {
        AppError::Http { status, body } => (*status, body.clone()),
        other => (0, other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use tempfile::TempDir;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 8, 7, 0, 0, 0).unwrap()
    }

    fn fixture() -> (TempDir, Cache) {
        let td = TempDir::new().unwrap();
        let cache = Cache::at(td.path().join("supergrok"));
        (td, cache)
    }

    fn weekly_response(percent: f64) -> types::BillingResponse {
        serde_json::from_value(serde_json::json!({
            "config": {
                "creditUsagePercent": percent,
                "currentPeriod": {
                    "type": "USAGE_PERIOD_TYPE_WEEKLY",
                    "end": "2026-08-14T00:00:00Z"
                }
            },
            "subscription_tier": "SuperGrok"
        }))
        .unwrap()
    }

    /// The reset inventory is fetched beside the billing response, so it has
    /// to survive the cache with it: a hit that dropped it would show the
    /// resets for one refresh and then quietly stop mentioning them.
    #[tokio::test]
    async fn banked_resets_survive_the_cache_round_trip() {
        let (_td, cache) = fixture();
        let expiry = Utc.with_ymd_and_hms(2026, 8, 12, 0, 0, 0).unwrap();
        let mut response = weekly_response(10.0);
        response.reset_credits = crate::usage::ResetCredits {
            available: 2,
            credits: vec![crate::usage::ResetCredit {
                title: None,
                expires_at: Some(expiry),
            }],
        };
        let fresh = fetch_snapshot_with(
            &cache,
            Duration::from_secs(3600),
            now(),
            || Some("scope-a".into()),
            || async { Ok(response) },
        )
        .await
        .unwrap();
        assert_eq!(fresh.snapshot.reset_credits.available, 2);

        let cached = fetch_snapshot_with(
            &cache,
            Duration::from_secs(3600),
            now(),
            || Some("scope-a".into()),
            || async { panic!("a fresh cache must not refetch") },
        )
        .await
        .unwrap();
        assert_eq!(cached.snapshot.reset_credits.available, 2);
        assert_eq!(cached.snapshot.reset_credits.next_expiry(), Some(expiry));
    }

    #[test]
    fn a_cache_claiming_more_expiries_than_credits_is_rejected() {
        let cached = serde_json::json!({
            "schema": CACHE_SCHEMA,
            "scope": "scope-a",
            "snapshot": {
                "plan": "SuperGrok",
                "percent": 5,
                "period": "weekly",
                "reset_at": null,
                "prepaid_balance": null,
                "reset_credits": {
                    "available": 1,
                    "credits": [
                        {"expires_at": "2026-08-12T00:00:00Z"},
                        {"expires_at": "2026-08-19T00:00:00Z"}
                    ]
                }
            }
        });
        assert!(parse_cache(cached.to_string().as_bytes(), "scope-a").is_err());
    }

    /// A cache written before this vendor knew about banked resets is not
    /// wrong, it is silent — it must still load, reporting none.
    #[test]
    fn a_cache_without_reset_credits_still_loads() {
        let cached = serde_json::json!({
            "schema": CACHE_SCHEMA,
            "scope": "scope-a",
            "snapshot": {
                "plan": "SuperGrok",
                "percent": 5,
                "period": "weekly",
                "reset_at": null,
                "prepaid_balance": null
            }
        });
        let snapshot = parse_cache(cached.to_string().as_bytes(), "scope-a").unwrap();
        assert!(snapshot.reset_credits.is_empty());
        assert!(snapshot.additional_usage_text().is_none());
    }

    /// Additional usage is part of the billing snapshot, so a cache hit has to
    /// keep it. A cache from before the field existed stays valid and silent.
    #[tokio::test]
    async fn additional_usage_survives_the_cache_round_trip() {
        let (_td, cache) = fixture();
        let mut response = weekly_response(10.0);
        response.config.as_mut().unwrap().on_demand_used = Some(types::Cent { val: 250 });
        response.config.as_mut().unwrap().on_demand_cap = Some(types::Cent { val: 5000 });
        let fresh = fetch_snapshot_with(
            &cache,
            Duration::from_secs(3600),
            now(),
            || Some("scope-a".into()),
            || async { Ok(response) },
        )
        .await
        .unwrap();
        assert_eq!(
            fresh.snapshot.additional_usage_text().as_deref(),
            Some("$2.50 / $50.00")
        );

        let cached = fetch_snapshot_with(
            &cache,
            Duration::from_secs(3600),
            now(),
            || Some("scope-a".into()),
            || async { panic!("a fresh cache must not refetch") },
        )
        .await
        .unwrap();
        assert_eq!(cached.snapshot.on_demand_used_cents, Some(250));
        assert_eq!(cached.snapshot.on_demand_cap_cents, Some(5000));
    }

    #[test]
    fn a_negative_cached_on_demand_amount_is_rejected() {
        let cached = serde_json::json!({
            "schema": CACHE_SCHEMA,
            "scope": "scope-a",
            "snapshot": {
                "plan": "SuperGrok",
                "percent": 5,
                "period": "weekly",
                "reset_at": null,
                "prepaid_balance": null,
                "on_demand_used_cents": -1
            }
        });
        assert!(parse_cache(cached.to_string().as_bytes(), "scope-a").is_err());
    }

    #[tokio::test]
    async fn live_fetch_writes_only_an_opaque_scope_to_cache() {
        let (_td, cache) = fixture();
        let outcome = fetch_snapshot_with(
            &cache,
            Duration::ZERO,
            now(),
            || Some("opaque-digest".into()),
            || async { Ok(weekly_response(12.4)) },
        )
        .await
        .unwrap();
        assert_eq!(outcome.snapshot.weekly_pct, 12);
        assert_eq!(outcome.snapshot.period, SuperGrokPeriod::Weekly);

        let cache_text = std::fs::read_to_string(cache.payload_path()).unwrap();
        assert!(cache_text.contains("opaque-digest"));
        assert!(!cache_text.contains("access_token"));
        assert!(!cache_text.contains("user_id"));
    }

    #[tokio::test]
    async fn fresh_cache_skips_the_acp_process() {
        let (_td, cache) = fixture();
        cache.ensure_dir().unwrap();
        let snapshot = types::to_snapshot(weekly_response(7.0), "scope-a").unwrap();
        cache
            .write_payload(
                &serde_json::to_vec(&CachedEnvelope::from_snapshot("scope-a", &snapshot)).unwrap(),
            )
            .unwrap();
        let called = AtomicBool::new(false);

        let outcome = fetch_snapshot_with(
            &cache,
            Duration::from_secs(3600),
            now(),
            || Some("scope-a".into()),
            || async {
                called.store(true, Ordering::SeqCst);
                Ok(weekly_response(99.0))
            },
        )
        .await
        .unwrap();
        assert_eq!(outcome.snapshot.weekly_pct, 7);
        assert!(!called.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn a_scope_change_during_fetch_returns_live_but_does_not_cache() {
        let (_td, cache) = fixture();
        let calls = AtomicUsize::new(0);
        let outcome = fetch_snapshot_with(
            &cache,
            Duration::ZERO,
            now(),
            || {
                let call = calls.fetch_add(1, Ordering::SeqCst);
                Some(if call == 0 { "before" } else { "after" }.into())
            },
            || async { Ok(weekly_response(20.0)) },
        )
        .await
        .unwrap();
        assert_eq!(outcome.snapshot.account, "uncached");
        assert!(!cache.payload_path().exists());
    }

    #[tokio::test]
    async fn failure_falls_back_only_for_the_same_scope_and_live_period() {
        let (_td, cache) = fixture();
        cache.ensure_dir().unwrap();
        let snapshot = types::to_snapshot(weekly_response(33.0), "scope-a").unwrap();
        cache
            .write_payload(
                &serde_json::to_vec(&CachedEnvelope::from_snapshot("scope-a", &snapshot)).unwrap(),
            )
            .unwrap();

        let fallback = fetch_snapshot_with(
            &cache,
            Duration::ZERO,
            now(),
            || Some("scope-a".into()),
            || async { Err(AppError::Transport("offline".into())) },
        )
        .await
        .unwrap();
        assert!(fallback.stale);
        assert_eq!(fallback.snapshot.weekly_pct, 33);

        let other_scope = fetch_snapshot_with(
            &cache,
            Duration::ZERO,
            now(),
            || Some("scope-b".into()),
            || async { Err(AppError::Transport("offline".into())) },
        )
        .await;
        assert!(other_scope.is_err());
    }

    /// An auth failure's body can echo the account. The cache keeps a neutral
    /// message instead, and the outcome shown beside the stale figure must
    /// carry that same message rather than the body.
    #[tokio::test]
    async fn an_auth_failure_body_never_reaches_the_outcome() {
        let (_td, cache) = fixture();
        cache.ensure_dir().unwrap();
        let snapshot = types::to_snapshot(weekly_response(33.0), "scope-a").unwrap();
        cache
            .write_payload(
                &serde_json::to_vec(&CachedEnvelope::from_snapshot("scope-a", &snapshot)).unwrap(),
            )
            .unwrap();

        let fallback = fetch_snapshot_with(
            &cache,
            Duration::ZERO,
            now(),
            || Some("scope-a".into()),
            || async {
                Err(AppError::Http {
                    status: 401,
                    body: "user@example.test <credential>".into(),
                })
            },
        )
        .await
        .unwrap();
        assert!(fallback.stale);
        assert_eq!(
            fallback.last_error,
            Some((401, crate::error::AUTH_FAILURE_MESSAGE.to_string()))
        );
        assert_eq!(cache.read_last_error(), fallback.last_error);
    }

    #[tokio::test]
    async fn malformed_live_billing_preserves_the_last_good_same_scope_cache() {
        let (_td, cache) = fixture();
        cache.ensure_dir().unwrap();
        let snapshot = types::to_snapshot(weekly_response(33.0), "scope-a").unwrap();
        cache
            .write_payload(
                &serde_json::to_vec(&CachedEnvelope::from_snapshot("scope-a", &snapshot)).unwrap(),
            )
            .unwrap();

        let fallback = fetch_snapshot_with(
            &cache,
            Duration::ZERO,
            now(),
            || Some("scope-a".into()),
            || async { Ok(weekly_response(999.0)) },
        )
        .await
        .unwrap();
        assert!(fallback.stale);
        assert_eq!(fallback.snapshot.weekly_pct, 33);
        assert!(
            fallback
                .last_error
                .as_ref()
                .is_some_and(|(_, message)| message.contains("outside the supported range"))
        );
    }

    #[tokio::test]
    async fn missing_scope_disables_cache_reuse() {
        let (_td, cache) = fixture();
        cache.ensure_dir().unwrap();
        let snapshot = types::to_snapshot(weekly_response(33.0), "scope-a").unwrap();
        cache
            .write_payload(
                &serde_json::to_vec(&CachedEnvelope::from_snapshot("scope-a", &snapshot)).unwrap(),
            )
            .unwrap();
        let outcome = fetch_snapshot_with(
            &cache,
            Duration::from_secs(3600),
            now(),
            || None,
            || async { Err(AppError::Transport("offline".into())) },
        )
        .await;
        assert!(outcome.is_err());
    }

    #[tokio::test]
    async fn an_ended_period_is_never_resurrected_on_failure() {
        let (_td, cache) = fixture();
        cache.ensure_dir().unwrap();
        let snapshot = types::to_snapshot(weekly_response(88.0), "scope-a").unwrap();
        cache
            .write_payload(
                &serde_json::to_vec(&CachedEnvelope::from_snapshot("scope-a", &snapshot)).unwrap(),
            )
            .unwrap();
        let after_reset = Utc.with_ymd_and_hms(2026, 8, 15, 0, 0, 0).unwrap();
        let outcome = fetch_snapshot_with(
            &cache,
            Duration::from_secs(3600),
            after_reset,
            || Some("scope-a".into()),
            || async { Err(AppError::Transport("offline".into())) },
        )
        .await;
        assert!(outcome.is_err());
    }

    #[tokio::test]
    async fn direct_billing_429_skips_acp_and_arms_backoff() {
        let (_td, cache) = fixture();
        let cli_called = AtomicBool::new(false);
        let acp_called = AtomicBool::new(false);
        let limited = AppError::Http {
            status: 429,
            body: "billing limited".into(),
        };
        let result = fetch_snapshot_with(
            &cache,
            Duration::ZERO,
            now(),
            || Some("scope-a".into()),
            || {
                billing_with_fallbacks(
                    Err(limited),
                    false,
                    async {
                        cli_called.store(true, Ordering::SeqCst);
                        Ok(weekly_response(42.0))
                    },
                    async {
                        acp_called.store(true, Ordering::SeqCst);
                        Ok(weekly_response(42.0))
                    },
                )
            },
        )
        .await;
        assert!(!cli_called.load(Ordering::SeqCst));
        assert!(!acp_called.load(Ordering::SeqCst));
        assert!(matches!(result, Err(AppError::Http { status: 429, .. })));
        assert!(cache.backoff_remaining().is_some());
    }

    #[tokio::test]
    async fn direct_billing_401_still_tries_acp() {
        let rejected = AppError::Http {
            status: 401,
            body: "unauthorized".into(),
        };
        let response = billing_with_fallbacks(
            Err(rejected),
            false,
            async {
                Err(cli_usage::CliUsageError::TryAcp(AppError::Credentials(
                    "no usage".into(),
                )))
            },
            async { Ok(weekly_response(42.0)) },
        )
        .await
        .unwrap();
        assert_eq!(response.config.unwrap().credit_usage_percent, Some(42.0));
    }

    #[tokio::test]
    async fn terminal_cli_failure_skips_acp_and_reports_cli_error_for_unified_session() {
        let acp_called = AtomicBool::new(false);
        let error = billing_with_fallbacks(
            Err(AppError::Credentials(
                "Grok Build login expired; run `grok login`".into(),
            )),
            true,
            async {
                Err(cli_usage::CliUsageError::Terminal(AppError::Credentials(
                    "official Grok Build CLI not found; install it or set [supergrok] grok_binary"
                        .into(),
                )))
            },
            async {
                acp_called.store(true, Ordering::SeqCst);
                Ok(weekly_response(42.0))
            },
        )
        .await
        .unwrap_err();
        assert!(!acp_called.load(Ordering::SeqCst));
        assert!(
            error
                .to_string()
                .contains("official Grok Build CLI not found"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn an_active_backoff_survives_an_ended_period_or_unusable_scope() {
        for scope in [Some("scope-a"), Some("scope-b"), None] {
            let (_td, cache) = fixture();
            let snapshot = types::to_snapshot(weekly_response(88.0), "scope-a").unwrap();
            cache
                .write_payload(
                    &serde_json::to_vec(&CachedEnvelope::from_snapshot("scope-a", &snapshot))
                        .unwrap(),
                )
                .unwrap();
            cache.write_last_error(429, "billing limited");
            let marker = std::fs::read(cache.retry_after_path()).unwrap();
            let error = fetch_snapshot_with(
                &cache,
                Duration::ZERO,
                snapshot.reset_at.unwrap(),
                || scope.map(str::to_string),
                || async { panic!("billing must not be called during backoff") },
            )
            .await
            .unwrap_err();
            assert!(matches!(error, AppError::Http { status: 429, .. }));
            assert!(error.to_string().contains("next attempt in"));
            assert_eq!(std::fs::read(cache.retry_after_path()).unwrap(), marker);
            assert_eq!(
                cache.read_last_error(),
                Some((429, "billing limited".into()))
            );
        }
    }

    #[tokio::test]
    async fn a_429_after_the_period_ends_arms_backoff_without_a_usable_cache() {
        let (_td, cache) = fixture();
        let snapshot = types::to_snapshot(weekly_response(88.0), "scope-a").unwrap();
        cache
            .write_payload(
                &serde_json::to_vec(&CachedEnvelope::from_snapshot("scope-a", &snapshot)).unwrap(),
            )
            .unwrap();
        let calls = AtomicUsize::new(0);
        for attempt in 0..2 {
            let error = fetch_snapshot_with(
                &cache,
                Duration::ZERO,
                snapshot.reset_at.unwrap(),
                || Some("scope-a".into()),
                || async {
                    calls.fetch_add(1, Ordering::SeqCst);
                    Err(AppError::Http {
                        status: 429,
                        body: "billing limited".into(),
                    })
                },
            )
            .await
            .unwrap_err();
            assert!(matches!(error, AppError::Http { status: 429, .. }));
            if attempt == 0 {
                assert!(error.to_string().contains("billing limited"));
            } else {
                assert!(error.to_string().contains("next attempt in"));
            }
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(cache.backoff_remaining().is_some());
        assert!(cache.read_last_error().is_none());
    }

    #[tokio::test]
    async fn an_active_backoff_keeps_a_current_same_scope_period_visible() {
        let (_td, cache) = fixture();
        let snapshot = types::to_snapshot(weekly_response(33.0), "scope-a").unwrap();
        cache
            .write_payload(
                &serde_json::to_vec(&CachedEnvelope::from_snapshot("scope-a", &snapshot)).unwrap(),
            )
            .unwrap();
        cache.write_last_error(429, "billing limited");
        let outcome = fetch_snapshot_with(
            &cache,
            Duration::from_secs(60),
            now(),
            || Some("scope-a".into()),
            || async { panic!("a usable cache must be served during backoff") },
        )
        .await
        .unwrap();
        assert!(outcome.stale);
        assert_eq!(outcome.snapshot.weekly_pct, 33);
        assert_eq!(outcome.last_error, Some((429, "billing limited".into())));
    }

    #[test]
    fn cached_percentages_and_periods_are_strictly_validated() {
        let base = serde_json::json!({
            "schema": CACHE_SCHEMA,
            "scope": "scope-a",
            "snapshot": {
                "plan": "SuperGrok",
                "percent": 5,
                "period": "weekly",
                "reset_at": null,
                "prepaid_balance": null
            }
        });
        for (field, value) in [
            ("percent", serde_json::json!(101)),
            ("period", serde_json::json!("yearly")),
            ("prepaid_balance", serde_json::json!(-1.0)),
        ] {
            let mut malformed = base.clone();
            malformed["snapshot"][field] = value;
            assert!(
                parse_cache(malformed.to_string().as_bytes(), "scope-a").is_err(),
                "field: {field}"
            );
        }

        let mut obsolete = base;
        obsolete["schema"] = serde_json::json!(1);
        obsolete["account"] = serde_json::json!("person@example.test");
        assert!(parse_cache(obsolete.to_string().as_bytes(), "scope-a").is_err());
    }

    /// #735: Grok Build 2.x signs in through a unified `cursor::session` and
    /// leaves the xAI record to expire. Direct billing refuses that record
    /// before any request, the stand-in has no ACP extension (2.x has none),
    /// and `grok usage --json` still reads the pool through the CLI's sign-in.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_unified_sign_in_reads_the_pool_through_grok_usage() {
        let td = TempDir::new().unwrap();
        let auth = td.path().join("auth.json");
        std::fs::write(
            &auth,
            r#"{"cursor::session":{"auth_mode":"oidc","key":"cursor-key","expires_at":"2099-01-01T00:00:00Z"},"https://auth.x.ai::client":{"auth_mode":"oidc","key":"xai-key","expires_at":"2020-01-01T00:00:00Z"}}"#,
        )
        .unwrap();
        let grok = td.path().join("grok");
        crate::test_support::write_script(
            &grok,
            "[ \"$1 $2\" = 'usage --json' ] || exit 2\n\
             printf '%s' '{\"status\":\"ok\",\"plan\":\"Premium\",\"period\":\"weekly\",\"usedPercent\":42.5,\"resetsAt\":\"2026-08-10T00:00:00Z\"}'",
        );
        let paths = ScopePaths {
            auth,
            config: td.path().join("config.toml"),
        };

        let response = fetch_billing_any(&grok, &paths).await.unwrap();
        let snapshot = types::to_snapshot(response, "scope").unwrap();
        assert_eq!(snapshot.weekly_pct, 43);
        assert_eq!(snapshot.period, SuperGrokPeriod::Weekly);
        assert_eq!(snapshot.plan, "Premium");
    }
}
