//! Fetch a custom provider: one GET with a static token, projected through
//! the user's pointers.
//!
//! The cache holds the *projected* snapshot, not the response body. Every
//! built-in vendor caches what the wire returned and re-parses it on fallback,
//! which is fine because the vendor owns the schema. Here the schema is
//! whatever the user pointed at: caching the body would keep every field they
//! did not ask for — an account e-mail, an org id — on disk for `MAX_STALE`,
//! and a later config edit would re-project a stale body through new
//! pointers. The projection is small, holds only what the user chose, and
//! round-trips through serde, so the fallback parse is `serde_json::from_slice`.
//!
//! A projection is only right for the settings that produced it, so the payload
//! carries a digest of them: the request (`url`, `headers`), the plan mapping,
//! every metric and text row in order (pointers, currency, window), and the
//! rows' `scale`. The key is not part of it — a rotated key still reads the
//! same account. A cache written under other settings is skipped on both
//! paths, fresh reuse and stale fallback: an edited pointer, currency or scale
//! must never leave the old figures on screen until the cache ages out (#768).
//! A bare snapshot from an older build cannot say which settings made it, so it
//! is refetched once instead of trusted.

use std::time::Duration;

use chrono::{DateTime, Utc};
use reqwest::header::{HeaderName, HeaderValue};
use sha2::{Digest, Sha256};

use crate::cache::{Cache, acquire_lock_async};
use crate::config::{CustomProviderConfig, CustomProviderFreshness, CustomRowScales};
use crate::display::sanitize_untrusted_line;
use crate::error::{AppError, Result};

use super::types::CustomSnapshot;

const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
const LOCK_TIMEOUT: Duration = Duration::from_secs(15);

/// This vendor's [`Outcome`](crate::outcome::Outcome) — the shared shape,
/// specialised to its snapshot.
pub type FetchOutcome = crate::outcome::Outcome<CustomSnapshot>;

/// Fetch a custom provider using the original, unscaled projection.
pub async fn fetch_snapshot(
    client: &reqwest::Client,
    spec: &CustomProviderConfig,
    api_key: &str,
    cache: &Cache,
    cache_ttl: Duration,
) -> Result<FetchOutcome> {
    let scales = CustomRowScales::default();
    let freshness = CustomProviderFreshness::default();
    fetch_snapshot_scaled(client, spec, &scales, &freshness, api_key, cache, cache_ttl).await
}

/// Fetches and projects `spec`, converting its rows by `scales` (the
/// provider's entry in [`crate::config::CustomScales`]) and applying optional
/// reported-timestamp freshness rules from [`crate::config::CustomFreshness`].
pub(crate) async fn fetch_snapshot_scaled(
    client: &reqwest::Client,
    spec: &CustomProviderConfig,
    scales: &CustomRowScales,
    freshness: &CustomProviderFreshness,
    api_key: &str,
    cache: &Cache,
    cache_ttl: Duration,
) -> Result<FetchOutcome> {
    cache.ensure_dir()?;
    let _lock = acquire_lock_async(&cache.lock_path(), LOCK_TIMEOUT).await?;

    let key = projection_key(spec, scales, freshness)?;
    let parse = |bytes: &[u8]| parse_cache(bytes, &key);
    let now = Utc::now();
    if let Some(outcome) = crate::outcome::fresh_cached(cache, cache_ttl, parse)? {
        return Ok(unpack_outcome(outcome, freshness, now, true));
    }
    // Refetch an unreadable projection or one made with different settings
    // once any active 429 cooldown ends.

    match fetch_live(client, spec, scales, freshness, api_key).await {
        Ok((snap, fetched_at)) => {
            let bytes = serialize_cache(&snap, fetched_at, &key)?;
            cache.write_payload(&bytes)?;
            let outcome = crate::outcome::Outcome::fresh(snap);
            Ok(apply_reported_freshness(
                outcome,
                fetched_at,
                freshness,
                Utc::now(),
                false,
            ))
        }
        Err(e) if e.is_transient() => {
            let outcome = crate::outcome::fallback(cache, None, e, parse)?;
            Ok(unpack_outcome(outcome, freshness, Utc::now(), true))
        }
        Err(AppError::Http { status, body }) => {
            cache.mark_stale();
            let last_error = Some(cache.write_last_error(status, &body));
            let outcome = crate::outcome::fallback(
                cache,
                last_error,
                AppError::Http { status, body },
                parse,
            )?;
            Ok(unpack_outcome(outcome, freshness, Utc::now(), true))
        }
        Err(e) => {
            cache.mark_stale();
            let last_error = Some(cache.write_last_error(0, &e.to_string()));
            let outcome = crate::outcome::fallback(cache, last_error, e, parse)?;
            Ok(unpack_outcome(outcome, freshness, Utc::now(), true))
        }
    }
}

fn unpack_outcome(
    outcome: crate::outcome::Outcome<(CustomSnapshot, Option<DateTime<Utc>>)>,
    freshness: &CustomProviderFreshness,
    now: DateTime<Utc>,
    from_cache: bool,
) -> FetchOutcome {
    let (snapshot, fetched_at) = outcome.snapshot;
    let out = crate::outcome::Outcome {
        snapshot,
        stale: outcome.stale,
        last_error: outcome.last_error,
        cache_age: outcome.cache_age,
    };
    apply_reported_freshness(out, fetched_at, freshness, now, from_cache)
}

fn apply_reported_freshness(
    mut outcome: FetchOutcome,
    reported_fetched_at: Option<DateTime<Utc>>,
    freshness: &CustomProviderFreshness,
    now: DateTime<Utc>,
    from_cache: bool,
) -> FetchOutcome {
    if let Some(ts) = reported_fetched_at {
        let elapsed = now.signed_duration_since(ts);
        if let Some(limit) = freshness.stale_after_secs
            && elapsed.num_seconds() > limit as i64
        {
            outcome.stale = true;
        }
        let age = elapsed.to_std().unwrap_or(Duration::ZERO);
        // Cached/fallback readings must never look off_the_wire(), even if a
        // clock skew puts the reported timestamp slightly ahead of `now`.
        outcome.cache_age = Some(if from_cache {
            age.max(Duration::from_nanos(1))
        } else {
            age
        });
    }
    outcome
}

/// The snapshot nested under the digest of the settings that produced it. The
/// nesting also keeps builds that cached a bare snapshot from displaying it.
#[derive(serde::Serialize, serde::Deserialize)]
struct Projection<S> {
    projection_key: [u8; 32],
    snapshot: S,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fetched_at: Option<DateTime<Utc>>,
}

/// Everything in `spec`, `scales`, and `freshness` that decides the projected
/// figures or their freshness, and nothing that names the credential.
#[derive(serde::Serialize)]
struct ProjectionSettings<'a> {
    url: &'a str,
    headers: &'a std::collections::BTreeMap<String, String>,
    plan: &'a Option<String>,
    plan_path: &'a Option<String>,
    metrics: &'a [crate::config::CustomMetricSpec],
    texts: &'a [crate::config::CustomTextSpec],
    scales: &'a CustomRowScales,
    #[serde(skip_serializing_if = "CustomProviderFreshness::is_empty")]
    freshness: &'a CustomProviderFreshness,
}

fn projection_key(
    spec: &CustomProviderConfig,
    scales: &CustomRowScales,
    freshness: &CustomProviderFreshness,
) -> Result<[u8; 32]> {
    let settings = ProjectionSettings {
        url: &spec.url,
        headers: &spec.headers,
        plan: &spec.plan,
        plan_path: &spec.plan_path,
        metrics: &spec.metrics,
        texts: &spec.texts,
        scales,
        freshness,
    };
    // Fields serialize in declaration order and the maps are sorted, so the
    // digest is stable. Hashing keeps the URL (which may carry a query token)
    // off disk and never round-trips a float.
    Ok(Sha256::digest(serde_json::to_vec(&settings)?).into())
}

fn serialize_cache(
    snapshot: &CustomSnapshot,
    fetched_at: Option<DateTime<Utc>>,
    key: &[u8; 32],
) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&Projection {
        projection_key: *key,
        snapshot,
        fetched_at,
    })?)
}

fn parse_cache(bytes: &[u8], key: &[u8; 32]) -> Result<(CustomSnapshot, Option<DateTime<Utc>>)> {
    let cached: Projection<CustomSnapshot> = serde_json::from_slice(bytes)?;
    if cached.projection_key != *key {
        return Err(AppError::Schema(
            "cached custom projection was made with different settings".to_string(),
        ));
    }
    Ok((cached.snapshot, cached.fetched_at))
}

async fn fetch_live(
    client: &reqwest::Client,
    spec: &CustomProviderConfig,
    scales: &CustomRowScales,
    freshness: &CustomProviderFreshness,
    api_key: &str,
) -> Result<(CustomSnapshot, Option<DateTime<Utc>>)> {
    let id = spec.id.as_str();
    let mut request = client
        .get(spec.url.as_str())
        .header("Accept", "application/json");
    for (name, value) in &spec.headers {
        request = request.header(header_name(id, name)?, header_value(id, name, value)?);
    }
    // Marked sensitive so reqwest's own debug output redacts it, the same way
    // it treats `Authorization`, whatever header name the user chose.
    let mut auth = header_value(
        id,
        &spec.auth_header,
        &auth_value(&spec.auth_scheme, api_key),
    )?;
    auth.set_sensitive(true);
    request = request.header(header_name(id, &spec.auth_header)?, auth);

    // Errors omit the URL: a user may have put a query-string token in it,
    // and both transport and redirect failures can reach UI diagnostics or
    // `.last_error`.
    let resp = tokio::time::timeout(HTTP_TIMEOUT, request.send())
        .await
        .map_err(|_| AppError::Transport(format!("custom {id}: request timed out")))?
        .map_err(|err| AppError::from(err.without_url()))?;

    let status = resp.status();
    let bytes = crate::vendor::read_body_preserving_status(resp).await?;

    if !status.is_success() {
        let body = sanitize_untrusted_line(&String::from_utf8_lossy(&bytes))
            .chars()
            .take(200)
            .collect();
        return Err(AppError::Http {
            status: status.as_u16(),
            body,
        });
    }

    // serde_json's message carries a line/column, never the text it failed on.
    let body: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|e| AppError::Schema(format!("custom {id}: response is not JSON: {e}")))?;
    let snapshot = super::mapping::project_scaled(&body, spec, scales)?;
    let fetched_at = match freshness.fetched_at_path.as_deref() {
        Some(pointer) => Some(super::mapping::read_fetched_at(&body, id, pointer)?),
        None => None,
    };
    Ok((snapshot, fetched_at))
}

fn auth_value(scheme: &str, api_key: &str) -> String {
    if scheme.is_empty() {
        api_key.to_string()
    } else {
        format!("{scheme} {api_key}")
    }
}

fn header_name(id: &str, name: &str) -> Result<HeaderName> {
    HeaderName::from_bytes(name.as_bytes())
        .map_err(|_| AppError::Other(format!("custom {id}: {name:?} is not a valid header name")))
}

/// The value is never part of the error: for the auth header it is the key.
fn header_value(id: &str, name: &str, value: &str) -> Result<HeaderValue> {
    HeaderValue::from_str(value).map_err(|_| {
        AppError::Other(format!(
            "custom {id}: header {name:?} has a value that is not valid in an HTTP header"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{CustomMetricSpec, CustomScales};
    use crate::custom::types::{CustomMetric, CustomText};
    use tempfile::TempDir;

    const KEY: &str = "sk-custom-test-3f9a";

    fn cache_fixture() -> (TempDir, Cache) {
        let td = TempDir::new().unwrap();
        let cache = Cache::at(td.path().join("custom").join("mytool"));
        cache.ensure_dir().unwrap();
        (td, cache)
    }

    fn spec_for(server: &mockito::ServerGuard) -> CustomProviderConfig {
        spec_at(format!("{}/v1/usage", server.url()))
    }

    fn spec_at(url: String) -> CustomProviderConfig {
        CustomProviderConfig {
            id: "mytool".into(),
            name: "My Tool".into(),
            short_name: "myt".into(),
            enabled: true,
            url,
            allow_http: true,
            metrics: vec![CustomMetricSpec {
                label: "Requests".into(),
                used: Some("/requests/used".into()),
                limit: Some("/requests/limit".into()),
                ..CustomMetricSpec::default()
            }],
            ..CustomProviderConfig::default()
        }
    }

    fn body() -> &'static str {
        r#"{"requests": {"used": 25, "limit": 100}}"#
    }

    fn warm_snapshot() -> CustomSnapshot {
        CustomSnapshot {
            plan: Some("Pro".into()),
            metrics: vec![CustomMetric {
                label: "Requests".into(),
                pct: 40,
                footnote: "40 of 100".into(),
                resets_at: None,
                window_secs: None,
            }],
            texts: vec![CustomText {
                label: "Tier".into(),
                value: "gold".into(),
            }],
        }
    }

    /// Cache `warm_snapshot` as if `spec` (unscaled) had produced it.
    fn warm(cache: &Cache, spec: &CustomProviderConfig) {
        let key = projection_key(
            spec,
            &CustomRowScales::default(),
            &CustomProviderFreshness::default(),
        )
        .unwrap();
        cache
            .write_payload(&serialize_cache(&warm_snapshot(), None, &key).unwrap())
            .unwrap();
    }

    async fn fetch(
        spec: &CustomProviderConfig,
        key: &str,
        cache: &Cache,
        ttl: Duration,
    ) -> Result<FetchOutcome> {
        fetch_snapshot(&reqwest::Client::new(), spec, key, cache, ttl).await
    }

    #[tokio::test]
    async fn sends_the_bearer_token_and_returns_a_fresh_projection() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("GET", "/v1/usage")
            .match_header("authorization", format!("Bearer {KEY}").as_str())
            .match_header("accept", "application/json")
            .with_status(200)
            .with_body(body())
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let out = fetch(&spec_for(&server), KEY, &cache, Duration::ZERO)
            .await
            .unwrap();
        mock.assert_async().await;
        assert!(!out.stale);
        assert_eq!(out.last_error, None);
        assert_eq!(out.snapshot.metrics[0].pct, 25);
        assert_eq!(out.snapshot.metrics[0].footnote, "25 of 100");
    }

    #[tokio::test]
    async fn an_empty_scheme_sends_the_raw_key() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("GET", "/v1/usage")
            .match_header("authorization", KEY)
            .with_status(200)
            .with_body(body())
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let mut spec = spec_for(&server);
        spec.auth_scheme = String::new();
        fetch(&spec, KEY, &cache, Duration::ZERO).await.unwrap();
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn a_custom_auth_header_name_and_extra_headers_are_sent() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("GET", "/v1/usage")
            .match_header("x-api-key", KEY)
            .match_header("x-org-id", "org_1")
            .match_header("authorization", mockito::Matcher::Missing)
            .with_status(200)
            .with_body(body())
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let mut spec = spec_for(&server);
        spec.auth_header = "x-api-key".into();
        spec.auth_scheme = String::new();
        spec.headers.insert("X-Org-Id".into(), "org_1".into());
        fetch(&spec, KEY, &cache, Duration::ZERO).await.unwrap();
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn a_fresh_cache_short_circuits_the_network() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("GET", "/v1/usage")
            .expect(0)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let spec = spec_for(&server);
        warm(&cache, &spec);
        let out = fetch(&spec, KEY, &cache, Duration::from_secs(3600))
            .await
            .unwrap();
        mock.assert_async().await;
        assert!(!out.stale);
        assert_eq!(out.snapshot, warm_snapshot());
    }

    fn scales(scale: f64) -> CustomRowScales {
        let mut scales = CustomScales::default();
        scales.set_metric("mytool", "Requests", scale);
        scales.for_provider("mytool").clone()
    }

    async fn fetch_scaled(
        spec: &CustomProviderConfig,
        scales: &CustomRowScales,
        cache: &Cache,
        ttl: Duration,
    ) -> Result<FetchOutcome> {
        let freshness = CustomProviderFreshness::default();
        fetch_snapshot_scaled(
            &reqwest::Client::new(),
            spec,
            scales,
            &freshness,
            KEY,
            cache,
            ttl,
        )
        .await
    }

    #[tokio::test]
    async fn a_changed_scale_refetches_instead_of_reusing_a_fresh_cache() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("GET", "/v1/usage")
            .with_status(200)
            .with_body(body())
            .expect(3)
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        let spec = spec_for(&server);
        let ttl = Duration::from_secs(3600);
        let footnote = |out: FetchOutcome| out.snapshot.metrics[0].footnote.clone();

        let cents = fetch_scaled(&spec, &scales(0.01), &cache, ttl)
            .await
            .unwrap();
        assert_eq!(footnote(cents), "0.25 of 1");
        // Same scale, inside the TTL: the cache answers.
        let again = fetch_scaled(&spec, &scales(0.01), &cache, ttl)
            .await
            .unwrap();
        assert_eq!(footnote(again), "0.25 of 1");

        let tenths = fetch_scaled(&spec, &scales(0.1), &cache, ttl)
            .await
            .unwrap();
        assert!(!tenths.stale);
        assert_eq!(footnote(tenths), "2.5 of 10");

        // Removing the scale is a change too.
        let plain = fetch(&spec, KEY, &cache, ttl).await.unwrap();
        assert_eq!(footnote(plain), "25 of 100");
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn a_changed_scale_never_falls_back_to_the_old_units() {
        let mut server = mockito::Server::new_async().await;
        let ok = server
            .mock("GET", "/v1/usage")
            .with_status(200)
            .with_body(body())
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        let spec = spec_for(&server);
        fetch_scaled(&spec, &scales(0.01), &cache, Duration::ZERO)
            .await
            .unwrap();
        ok.remove_async().await;
        server
            .mock("GET", "/v1/usage")
            .with_status(500)
            .with_body("upstream exploded")
            .create_async()
            .await;

        // Unchanged scale: the last projection is still right, marked stale.
        let kept = fetch_scaled(&spec, &scales(0.01), &cache, Duration::ZERO)
            .await
            .unwrap();
        assert!(kept.stale);
        assert_eq!(kept.snapshot.metrics[0].footnote, "0.25 of 1");

        // Changed scale: the cached figures are in the wrong units, so the
        // failure is reported rather than papered over with them.
        for changed in [scales(0.1), CustomRowScales::default()] {
            let err = fetch_scaled(&spec, &changed, &cache, Duration::ZERO)
                .await
                .unwrap_err();
            assert!(matches!(&err, AppError::Http { status: 500, .. }), "{err}");
        }
    }

    #[tokio::test]
    async fn a_changed_scale_waits_out_an_active_backoff() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("GET", "/v1/usage")
            .with_status(200)
            .with_body(body())
            .expect(1)
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        let spec = spec_for(&server);
        let ttl = Duration::from_secs(3600);
        fetch_scaled(&spec, &scales(0.01), &cache, ttl)
            .await
            .unwrap();
        let payload = cache.maybe_payload().unwrap().unwrap();
        cache.write_last_error(429, "rate limited");
        let deadline = std::fs::read(cache.retry_after_path()).unwrap();

        // The cached projection is in the old units, but the backoff holds.
        let err = fetch_scaled(&spec, &scales(0.1), &cache, ttl)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Http { status: 429, .. }), "{err:?}");
        mock.assert_async().await;
        assert_eq!(cache.maybe_payload().unwrap().unwrap(), payload);
        assert_eq!(std::fs::read(cache.retry_after_path()).unwrap(), deadline);
    }

    #[tokio::test]
    async fn a_bare_snapshot_from_an_older_build_is_refetched_once() {
        // It cannot say which pointers produced it (#768), so it is neither
        // reused while fresh nor offered as a stale fallback.
        let mut server = mockito::Server::new_async().await;
        let failing = server
            .mock("GET", "/v1/usage")
            .with_status(500)
            .with_body("upstream exploded")
            .expect(1)
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        let spec = spec_for(&server);
        let ttl = Duration::from_secs(3600);
        cache
            .write_payload(&serde_json::to_vec(&warm_snapshot()).unwrap())
            .unwrap();
        let err = fetch(&spec, KEY, &cache, ttl).await.unwrap_err();
        assert!(matches!(&err, AppError::Http { status: 500, .. }), "{err}");
        failing.assert_async().await;
        failing.remove_async().await;

        let ok = server
            .mock("GET", "/v1/usage")
            .with_status(200)
            .with_body(body())
            .expect(1)
            .create_async()
            .await;
        assert_eq!(
            fetch(&spec, KEY, &cache, ttl)
                .await
                .unwrap()
                .snapshot
                .metrics[0]
                .pct,
            25
        );
        // Rewritten with its settings, the cache answers the next read.
        assert_eq!(
            fetch(&spec, KEY, &cache, ttl)
                .await
                .unwrap()
                .snapshot
                .metrics[0]
                .pct,
            25
        );
        ok.assert_async().await;
    }

    #[test]
    fn an_older_build_cannot_reuse_a_keyed_projection() {
        let key = projection_key(
            &spec_at("https://x.test/u".into()),
            &scales(0.01),
            &CustomProviderFreshness::default(),
        )
        .unwrap();
        let wrapped = serialize_cache(&warm_snapshot(), None, &key).unwrap();
        // Builds before `scale` deserialized CustomSnapshot directly. Losing
        // the setting on downgrade should refetch, not display scaled units.
        assert!(serde_json::from_slice::<CustomSnapshot>(&wrapped).is_err());
        assert_eq!(
            parse_cache(&wrapped, &key).unwrap(),
            (warm_snapshot(), None)
        );
    }

    #[test]
    fn the_projection_key_follows_every_setting_but_the_credential() {
        let base = spec_at("https://x.test/u".into());
        let none = CustomRowScales::default();
        let key = |spec: &CustomProviderConfig| {
            projection_key(spec, &none, &CustomProviderFreshness::default()).unwrap()
        };
        let edits: [fn(&mut CustomProviderConfig); 9] = [
            |s| s.url = "https://x.test/other".into(),
            |s| {
                s.headers.insert("X-Org-Id".into(), "org_2".into());
            },
            |s| s.plan = Some("Pro".into()),
            |s| s.plan_path = Some("/plan".into()),
            |s| s.metrics[0].used = Some("/requests/remaining".into()),
            |s| s.metrics[0].currency = Some("EUR".into()),
            |s| s.metrics[0].window_secs = Some(3600),
            |s| {
                s.metrics.push(CustomMetricSpec {
                    label: "Tokens".into(),
                    percent: Some("/tokens/pct".into()),
                    ..CustomMetricSpec::default()
                })
            },
            |s| {
                s.texts.push(crate::config::CustomTextSpec {
                    label: "Tier".into(),
                    value: "/tier".into(),
                    currency: None,
                })
            },
        ];
        for (i, edit) in edits.iter().enumerate() {
            let mut changed = base.clone();
            edit(&mut changed);
            assert_ne!(key(&changed), key(&base), "edit {i}");
        }
        assert_ne!(
            projection_key(&base, &scales(0.01), &CustomProviderFreshness::default()).unwrap(),
            key(&base)
        );
        let with_fetched_at = CustomProviderFreshness {
            fetched_at_path: Some("/updated_at".into()),
            stale_after_secs: None,
        };
        let with_stale_limit = CustomProviderFreshness {
            fetched_at_path: Some("/updated_at".into()),
            stale_after_secs: Some(900),
        };
        assert_ne!(
            projection_key(&base, &none, &with_fetched_at).unwrap(),
            key(&base)
        );
        assert_ne!(
            projection_key(&base, &none, &with_stale_limit).unwrap(),
            projection_key(&base, &none, &with_fetched_at).unwrap()
        );

        let mut rotated = base.clone();
        rotated.api_key = Some("sk-rotated".into());
        rotated.api_key_env = "OTHER_KEY".into();
        assert_eq!(key(&rotated), key(&base));
    }

    #[tokio::test]
    async fn an_edited_pointer_refetches_instead_of_reusing_a_fresh_cache() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("GET", "/v1/usage")
            .with_status(200)
            .with_body(r#"{"requests": {"used": 25, "remaining": 75, "limit": 100}}"#)
            .expect(2)
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        let mut spec = spec_for(&server);
        spec.metrics[0].used = Some("/requests/remaining".into());
        let ttl = Duration::from_secs(3600);
        let pct = |out: FetchOutcome| out.snapshot.metrics[0].pct;
        assert_eq!(
            pct(fetch_scaled(&spec, &scales(0.01), &cache, ttl)
                .await
                .unwrap()),
            75
        );
        spec.metrics[0].used = Some("/requests/used".into());
        assert_eq!(
            pct(fetch_scaled(&spec, &scales(0.01), &cache, ttl)
                .await
                .unwrap()),
            25
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn an_edited_currency_never_falls_back_to_the_old_symbol() {
        let mut server = mockito::Server::new_async().await;
        let ok = server
            .mock("GET", "/v1/usage")
            .with_status(200)
            .with_body(body())
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        let mut spec = spec_for(&server);
        spec.metrics[0].currency = Some("USD".into());
        let usd = fetch(&spec, KEY, &cache, Duration::ZERO).await.unwrap();
        assert_eq!(usd.snapshot.metrics[0].footnote, "$25.00 of $100.00");
        ok.remove_async().await;
        server
            .mock("GET", "/v1/usage")
            .with_status(500)
            .with_body("upstream exploded")
            .create_async()
            .await;

        // Unchanged settings: the last projection is still right, marked stale.
        assert!(
            fetch(&spec, KEY, &cache, Duration::ZERO)
                .await
                .unwrap()
                .stale
        );
        // Edited currency: the cached row carries the old symbol.
        spec.metrics[0].currency = Some("EUR".into());
        let err = fetch(&spec, KEY, &cache, Duration::ZERO).await.unwrap_err();
        assert!(matches!(&err, AppError::Http { status: 500, .. }), "{err}");
    }

    #[tokio::test]
    async fn a_500_with_a_warm_cache_serves_the_cached_snapshot_with_the_error() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/v1/usage")
            .with_status(500)
            .with_body("upstream exploded")
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let spec = spec_for(&server);
        warm(&cache, &spec);
        let out = fetch(&spec, KEY, &cache, Duration::ZERO).await.unwrap();
        assert!(out.stale);
        assert_eq!(out.snapshot, warm_snapshot());
        let (code, msg) = out.last_error.expect("the 500 must be reported");
        assert_eq!(code, 500);
        assert_eq!(msg, "upstream exploded");
    }

    #[tokio::test]
    async fn a_401_with_no_cache_is_an_http_error_that_never_names_the_key() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/v1/usage")
            .with_status(401)
            .with_body("PANCEA denied \u{1b}[31m<credential>")
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let err = fetch(&spec_for(&server), KEY, &cache, Duration::ZERO)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Http { status: 401, .. }), "{err:?}");
        let shown = err.to_string();
        assert!(!shown.contains(KEY), "{shown}");
        assert!(!shown.contains('\u{1b}'), "{shown}");
        assert!(
            !err.user_message().contains("PANCEA"),
            "{}",
            err.user_message()
        );
        assert_eq!(
            cache.read_last_error(),
            Some((401, crate::error::AUTH_FAILURE_MESSAGE.to_string()))
        );
    }

    /// The module header promises the cache holds the *projected* snapshot and
    /// not the response body, because here the schema is whatever the user
    /// pointed at — a body would park every field they did not select (an
    /// e-mail, an org id) on disk for `MAX_STALE`. That is a property of what
    /// `fetch` writes, so nothing but a test keeps a later refactor from
    /// caching the body "to save a re-parse".
    #[tokio::test]
    async fn the_cache_holds_only_the_projection_never_the_body_or_the_key() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/v1/usage")
            .with_status(200)
            .with_body(
                r#"{"requests": {"used": 25, "limit": 100},
                    "account": {"email": "someone@example.com", "org_id": "org_1a2b"}}"#,
            )
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        fetch(&spec_for(&server), KEY, &cache, Duration::ZERO)
            .await
            .unwrap();

        let raw = String::from_utf8(std::fs::read(cache.payload_path()).unwrap()).unwrap();
        assert!(raw.contains("Requests"), "the projection is there: {raw}");
        for leaked in [
            KEY,
            "someone@example.com",
            "org_1a2b",
            "account",
            &server.url(),
        ] {
            assert!(!raw.contains(leaked), "cache leaked {leaked:?}: {raw}");
        }
    }

    #[tokio::test]
    async fn a_non_json_body_is_a_schema_error() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/v1/usage")
            .with_status(200)
            .with_body("<html>sign in</html>")
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let err = fetch(&spec_for(&server), KEY, &cache, Duration::ZERO)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Schema(_)), "{err:?}");
        assert!(!err.to_string().contains("sign in"), "{err}");
    }

    #[tokio::test]
    async fn a_body_that_misses_a_pointer_is_a_schema_error_naming_the_pointer() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/v1/usage")
            .with_status(200)
            .with_body(r#"{"requests": {"used": 1}}"#)
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let err = fetch(&spec_for(&server), KEY, &cache, Duration::ZERO)
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("/requests/limit is missing"),
            "{err}"
        );
    }

    #[tokio::test]
    async fn redirect_limit_error_omits_query_bearing_url() {
        let token = "secret-query-token";
        let path = format!("/v1/usage?token={token}");
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", path.as_str())
            .with_status(302)
            .with_header("location", path.as_str())
            .create_async()
            .await;

        let (_td, cache) = cache_fixture();
        let spec = spec_at(format!("{}{path}", server.url()));
        let err = fetch(&spec, KEY, &cache, Duration::ZERO).await.unwrap_err();
        assert!(!err.is_transient(), "{err:?}");
        let shown = err.to_string();
        assert!(!shown.contains(token), "{shown}");
        assert!(!shown.contains("token="), "{shown}");
        let persisted = std::fs::read_to_string(cache.last_error_path()).unwrap();
        assert!(!persisted.contains(token), "{persisted}");
        assert!(!persisted.contains("token="), "{persisted}");
    }

    #[tokio::test]
    async fn connect_error_omits_query_bearing_url() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);

        let token = "secret-query-token";
        let (_td, cache) = cache_fixture();
        let spec = spec_at(format!("http://{addr}/v1/usage?token={token}"));
        let err = fetch(&spec, KEY, &cache, Duration::ZERO).await.unwrap_err();
        assert!(err.is_transient(), "{err:?}");
        let shown = err.to_string();
        assert!(!shown.contains(token), "{shown}");
        assert!(!shown.contains("token="), "{shown}");
        assert!(
            shown.contains("Connection refused") || shown.contains("refused"),
            "the OS cause must survive without the URL: {shown:?}"
        );
    }

    #[test]
    fn reported_freshness_updates_stale_and_prevents_off_the_wire_on_cache_reads() {
        let now = Utc::now();
        let rule = CustomProviderFreshness {
            fetched_at_path: Some("/updated_at".into()),
            stale_after_secs: Some(900),
        };
        let old = now - chrono::Duration::seconds(1200);
        let stale_out = apply_reported_freshness(
            crate::outcome::Outcome::fresh(warm_snapshot()),
            Some(old),
            &rule,
            now,
            false,
        );
        assert!(stale_out.stale);
        assert!(stale_out.cache_age.unwrap().as_secs() >= 1199);

        let fresh = now - chrono::Duration::seconds(60);
        let fresh_out = apply_reported_freshness(
            crate::outcome::Outcome::fresh(warm_snapshot()),
            Some(fresh),
            &rule,
            now,
            false,
        );
        assert!(!fresh_out.stale);
        assert!(fresh_out.cache_age.unwrap().as_secs() >= 59);

        // Clock skew slightly ahead of `now` must still not look off_the_wire() when cached.
        let future = now + chrono::Duration::seconds(30);
        let cached_out = apply_reported_freshness(
            crate::outcome::Outcome::fresh(warm_snapshot()),
            Some(future),
            &rule,
            now,
            true,
        );
        assert!(!cached_out.off_the_wire());
        assert_eq!(cached_out.cache_age, Some(Duration::from_nanos(1)));
    }

    #[tokio::test]
    async fn freshness_rule_marks_old_reading_stale_and_invalidates_fresh_and_stale_cache() {
        let old_ts = (Utc::now() - chrono::Duration::seconds(1800)).to_rfc3339();
        let mut server = mockito::Server::new_async().await;
        let ok = server
            .mock("GET", "/v1/usage")
            .with_status(200)
            .with_body(format!(
                r#"{{"plan":"Pro","updated_at":"{old_ts}","requests":{{"used":25,"limit":100}}}}"#
            ))
            .expect(1)
            .create_async()
            .await;
        let (_td, cache) = cache_fixture();
        let spec = spec_for(&server);
        let none = CustomRowScales::default();
        let rule = CustomProviderFreshness {
            fetched_at_path: Some("/updated_at".into()),
            stale_after_secs: Some(900),
        };
        let ttl = Duration::from_secs(3600);

        // Live HTTP 200 with an old reported timestamp is marked stale with reported age.
        let live = fetch_snapshot_scaled(
            &reqwest::Client::new(),
            &spec,
            &none,
            &rule,
            KEY,
            &cache,
            ttl,
        )
        .await
        .unwrap();
        assert!(live.stale);
        assert!(live.cache_age.unwrap().as_secs() >= 1790);

        // Warm cache reuse keeps the reported stale flag and age without refetching.
        let warm = fetch_snapshot_scaled(
            &reqwest::Client::new(),
            &spec,
            &none,
            &rule,
            KEY,
            &cache,
            ttl,
        )
        .await
        .unwrap();
        assert!(warm.stale);
        assert!(!warm.off_the_wire());
        assert!(warm.cache_age.unwrap().as_secs() >= 1790);
        ok.assert_async().await;

        // Changing `stale_after_secs` invalidates fresh cache reuse AND stale fallback.
        ok.remove_async().await;
        server
            .mock("GET", "/v1/usage")
            .with_status(500)
            .with_body("boom")
            .expect(1)
            .create_async()
            .await;
        let stricter = CustomProviderFreshness {
            fetched_at_path: Some("/updated_at".into()),
            stale_after_secs: Some(300),
        };
        let err = fetch_snapshot_scaled(
            &reqwest::Client::new(),
            &spec,
            &none,
            &stricter,
            KEY,
            &cache,
            ttl,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, AppError::Http { status: 500, .. }), "{err:?}");

        // Under an active 429 backoff, a changed freshness rule waits out the cooldown.
        cache.write_last_error(429, "rate limited");
        let deadline = std::fs::read(cache.retry_after_path()).unwrap();
        let looser = CustomProviderFreshness {
            fetched_at_path: Some("/updated_at".into()),
            stale_after_secs: Some(1200),
        };
        let backoff_err = fetch_snapshot_scaled(
            &reqwest::Client::new(),
            &spec,
            &none,
            &looser,
            KEY,
            &cache,
            ttl,
        )
        .await
        .unwrap_err();
        assert!(
            matches!(backoff_err, AppError::Http { status: 429, .. }),
            "{backoff_err:?}"
        );
        assert_eq!(std::fs::read(cache.retry_after_path()).unwrap(), deadline);
    }
}
