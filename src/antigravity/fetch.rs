//! Google Antigravity quota through the official `agy` CLI.
//!
//! The collector used to read a local language server's private RPC and, when
//! no product was running, the saved Google OAuth session against Cloud Code.
//! Both are gone. `agy usage --json` (Antigravity CLI 1.5.22+) is the official
//! read-only probe; there is no older-CLI `-p` fallback.
//! The CLI owns the sign-in, so this module never reads, copies, or sends an
//! OAuth token.
//!
//! A cached reading is reused within its TTL. A failed or absent CLI serves the
//! last good reading stale when one exists, and otherwise returns an actionable
//! error: install/sign in to `agy`.

use std::path::Path;
use std::time::Duration;

use chrono::{DateTime, Utc};

use super::agy::{self, AgyCommand};
use crate::cache::{Cache, acquire_lock_async};
use crate::error::{AppError, Result};
use crate::usage::{AntigravitySnapshot, AntigravitySource, ModelPoolWindow, UsageWindow};

const LOCK_TIMEOUT: Duration = Duration::from_secs(15);
const DEFAULT_PLAN: &str = "Antigravity";
/// The one account the CLI cache can identify without reading a credential.
/// It is deliberately not an email or a token fingerprint.
const ACCOUNT: &str = "acct:agy";
const NO_AGY: &str = "Antigravity: `agy` is not installed. Install Antigravity CLI 1.5.22 or \
                     newer, run `agy`, and sign in; quota is read from its official \
                     `usage --json` command.";
const NO_READING: &str = "Antigravity: `agy usage --json` did not return a quota reading. Update \
                          to Antigravity CLI 1.5.22 or newer, run `agy`, and sign in, then retry.";

/// This vendor's [`Outcome`](crate::outcome::Outcome) — the shared shape,
/// specialised to its snapshot.
pub type FetchOutcome = crate::outcome::Outcome<AntigravitySnapshot>;

impl From<FetchOutcome> for crate::vendor::VendorOutcome {
    fn from(o: FetchOutcome) -> Self {
        o.map(crate::usage::VendorSnapshot::Antigravity)
    }
}

/// Fetch the current Antigravity quota through the official CLI.
pub async fn fetch_snapshot(
    cache: &Cache,
    cache_ttl: Duration,
    agy_binary: Option<&Path>,
) -> Result<FetchOutcome> {
    fetch_snapshot_at(cache, cache_ttl, agy_binary, Utc::now()).await
}

/// Clock seam for cache and cooldown tests.
pub async fn fetch_snapshot_at(
    cache: &Cache,
    cache_ttl: Duration,
    agy_binary: Option<&Path>,
    now: DateTime<Utc>,
) -> Result<FetchOutcome> {
    cache.ensure_dir()?;
    let _lock = acquire_lock_async(&cache.lock_path(), LOCK_TIMEOUT).await?;

    if let Some(bytes) = cache.fresh_payload(cache_ttl)?
        && let Ok(outcome) = reuse_cache(bytes, cache, false, now)
    {
        return Ok(outcome);
    }

    let command = agy_binary.map_or(AgyCommand::Discover, |path| {
        AgyCommand::At(path.to_path_buf())
    });
    let available = command.is_available();
    if let Some(mut snap) = agy::quota_snapshot(&command, cache, now).await {
        snap.plan = DEFAULT_PLAN.to_string();
        snap.account = ACCOUNT.to_string();
        snap.source = AntigravitySource::Agy;
        let bytes = serde_json::to_vec(&snap_to_json(&snap))?;
        cache.write_payload(&bytes)?;
        return Ok(crate::outcome::Outcome::fresh(snap));
    }

    let reason = if available {
        AppError::Other(NO_READING.into())
    } else {
        AppError::Other(NO_AGY.into())
    };
    fallback_with_error(cache, None, reason, now)
}

/// Serve the stale cache when there is one. With no cache to fall back on,
/// surface `reason` — the actual diagnosis — rather than a generic cache-miss
/// that tells the user nothing about what to do.
fn fallback_with_error(
    cache: &Cache,
    last_error: Option<(u16, String)>,
    reason: AppError,
    now: DateTime<Utc>,
) -> Result<FetchOutcome> {
    crate::outcome::fallback(cache, last_error, reason, |bytes| {
        parse_cache_at(bytes, Some(ACCOUNT), now)
    })
}

fn reuse_cache(
    bytes: Vec<u8>,
    cache: &Cache,
    stale: bool,
    now: DateTime<Utc>,
) -> Result<FetchOutcome> {
    let snap = parse_cache_at(&bytes, Some(ACCOUNT), now)?;
    Ok(crate::outcome::Outcome::cached(snap, cache, stale))
}

/// `account` is the fingerprint of the currently signed-in account, or `None`
/// when no local server answered. A payload belonging to a different account is
/// rejected so a Google-account switch cannot show the previous account's
/// quota. With `None` we cannot verify — but nothing is consuming quota while
/// Antigravity is down, so the last known figures are the best available truth.
pub fn parse_cache(bytes: &[u8], account: Option<&str>) -> Result<AntigravitySnapshot> {
    parse_cache_at(bytes, account, Utc::now())
}

/// A cached window whose reset has already passed describes a period that has
/// since rolled over: the real figure is back near zero while the payload still
/// carries the old one, and its countdown is pinned at "now". Serving that is
/// presenting a known-obsolete number as current, so the payload is refused and
/// the caller reports that Antigravity needs to be running.
///
/// This matters more here than for other vendors: "nothing running" is the
/// normal state for Antigravity, and `MAX_STALE` is seven days — far past the
/// five hours after which the session window is guaranteed wrong.
fn expired_window(snap: &AntigravitySnapshot, now: DateTime<Utc>) -> Option<String> {
    let shared = [
        ("Gemini 5h", snap.session.as_ref()),
        ("Gemini weekly", snap.weekly.as_ref()),
        ("Claude & GPT OSS 5h", snap.third_party_session.as_ref()),
        ("Claude & GPT OSS weekly", snap.third_party_weekly.as_ref()),
    ]
    .into_iter()
    .filter_map(|(name, w)| Some((name.to_string(), w?)));
    let pools = snap.model_pools.iter().map(|pool| {
        let name = format!("{} {}", pool.name, pool_cadence(pool.is_weekly()));
        (name, &pool.window)
    });
    shared
        .chain(pools)
        .find(|(_, w)| w.resets_at.is_some_and(|r| r <= now))
        .map(|(name, _)| name)
}

/// The cadence a cached pool window was written with. Pools reuse the shared
/// windows' two lengths, so anything else is a document we did not write.
fn pool_cadence(weekly: bool) -> &'static str {
    if weekly { "weekly" } else { "5h" }
}

pub fn parse_cache_at(
    bytes: &[u8],
    account: Option<&str>,
    now: DateTime<Utc>,
) -> Result<AntigravitySnapshot> {
    let v: serde_json::Value = serde_json::from_slice(bytes)?;

    let cached_account = v.get("account").and_then(serde_json::Value::as_str);
    if let Some(expected) = account
        && cached_account != Some(expected)
    {
        return Err(AppError::Schema(
            "antigravity cache belongs to a different account; refetching".into(),
        ));
    }

    // The Gemini windows are required. Defaulting a missing or truncated field
    // to 0 would render a confident "0% used" and keep serving it for the rest
    // of the TTL; returning an error makes the caller fall through to a live
    // fetch instead of displaying a fabricated snapshot.
    // An absent window and a truncated payload look alike unless we insist on
    // the difference: `snap_to_json` always writes every key, so an explicit
    // `null` means "this product reported no such window" while a *missing*
    // key means the document is not one we wrote whole. Only the first is a
    // snapshot; the second must refetch rather than render a window short.
    let cached_pct = |pct_key: &'static str| -> Result<Option<i32>> {
        match v.get(pct_key) {
            None => Err(AppError::Schema(format!(
                "antigravity: cached payload is missing {pct_key}"
            ))),
            Some(serde_json::Value::Null) => Ok(None),
            Some(value) => value
                .as_i64()
                .filter(|pct| (0..=100).contains(pct))
                .map(|pct| Some(pct as i32))
                .ok_or_else(|| {
                    AppError::Schema(format!(
                        "antigravity: cached {pct_key} must be an integer in 0..=100"
                    ))
                }),
        }
    };

    let optional = |pct_key: &'static str, reset_key: &str, weekly: bool| {
        let Some(pct) = cached_pct(pct_key)? else {
            return Ok(None);
        };
        Ok::<_, AppError>(Some(UsageWindow {
            utilization_pct: pct,
            resets_at: parse_reset(&v[reset_key], reset_key)?,
            window_duration: if weekly {
                chrono::Duration::days(7)
            } else {
                chrono::Duration::hours(5)
            },
        }))
    };

    let snap = AntigravitySnapshot {
        plan: v["plan"].as_str().unwrap_or(DEFAULT_PLAN).to_string(),
        account: cached_account.unwrap_or_default().to_string(),
        // Payloads written before the remote path existed were all local.
        source: v["source"]
            .as_str()
            .and_then(AntigravitySource::parse)
            .unwrap_or_default(),
        session: optional("session_pct", "session_reset", false)?,
        weekly: optional("weekly_pct", "weekly_reset", true)?,
        third_party_session: optional("tp_session_pct", "tp_session_reset", false)?,
        third_party_weekly: optional("tp_weekly_pct", "tp_weekly_reset", true)?,
        model_pools: cached_pools(&v)?,
    };

    // This collector is CLI-only. Payloads written by the removed RPC/Cloud
    // Code paths must never be served as current, even if they are fresh.
    if snap.source != AntigravitySource::Agy {
        return Err(AppError::Schema(
            "antigravity cache came from a removed non-CLI source; refetching".into(),
        ));
    }

    // A cache with no window left is not a snapshot; refetch rather than draw
    // an empty panel from it. Mirrors the live parse.
    if snap.session.is_none()
        && snap.weekly.is_none()
        && snap.third_party_session.is_none()
        && snap.third_party_weekly.is_none()
        && snap.model_pools.is_empty()
    {
        return Err(AppError::Schema(
            "antigravity cache holds no usable window; refetching".into(),
        ));
    }

    if let Some(window) = expired_window(&snap, now) {
        return Err(AppError::Schema(format!(
            "antigravity cache is past its {window} reset; refetching"
        )));
    }
    Ok(snap)
}

/// The per-model pools of a cached payload. Payloads written before pools
/// existed have no `model_pools` key and carry none; an entry that is present
/// but malformed means the document is not one we wrote whole, so it refetches.
fn cached_pools(v: &serde_json::Value) -> Result<Vec<ModelPoolWindow>> {
    let Some(entries) = v.get("model_pools") else {
        return Ok(Vec::new());
    };
    let malformed = || AppError::Schema("antigravity: cached model_pools is malformed".into());
    entries
        .as_array()
        .ok_or_else(malformed)?
        .iter()
        .map(|entry| {
            let name = entry["name"].as_str().ok_or_else(malformed)?;
            let weekly = match entry["window"].as_str() {
                Some(cadence) if cadence == pool_cadence(true) => true,
                Some(cadence) if cadence == pool_cadence(false) => false,
                _ => return Err(malformed()),
            };
            let pct = entry["pct"]
                .as_i64()
                .filter(|pct| (0..=100).contains(pct))
                .ok_or_else(malformed)?;
            Ok(ModelPoolWindow {
                // Cache files are local, but keeping the same display-field
                // invariant as live responses prevents terminal/control text
                // from re-entering renderers through a damaged file.
                name: crate::display::sanitize_untrusted_field(name),
                window: UsageWindow {
                    utilization_pct: pct as i32,
                    resets_at: parse_reset(&entry["reset"], "model_pools reset")?,
                    window_duration: if weekly {
                        chrono::Duration::days(7)
                    } else {
                        chrono::Duration::hours(5)
                    },
                },
            })
        })
        .collect()
}

pub fn snap_to_json(snap: &AntigravitySnapshot) -> serde_json::Value {
    let model_pools: Vec<serde_json::Value> = snap
        .model_pools
        .iter()
        .map(|pool| {
            serde_json::json!({
                "name": pool.name,
                "window": pool_cadence(pool.is_weekly()),
                "pct": pool.window.utilization_pct,
                "reset": pool.window.resets_at.map(|dt| dt.to_rfc3339()),
            })
        })
        .collect();
    serde_json::json!({
        "plan": snap.plan,
        "account": snap.account,
        "source": snap.source.as_str(),
        "session_pct": snap.session.as_ref().map(|w| w.utilization_pct),
        "session_reset": snap.session.as_ref().and_then(|w| w.resets_at.map(|dt| dt.to_rfc3339())),
        "weekly_pct": snap.weekly.as_ref().map(|w| w.utilization_pct),
        "weekly_reset": snap.weekly.as_ref().and_then(|w| w.resets_at.map(|dt| dt.to_rfc3339())),
        "tp_session_pct": snap.third_party_session.as_ref().map(|w| w.utilization_pct),
        "tp_session_reset": snap.third_party_session.as_ref().and_then(|w| w.resets_at.map(|dt| dt.to_rfc3339())),
        "tp_weekly_pct": snap.third_party_weekly.as_ref().map(|w| w.utilization_pct),
        "tp_weekly_reset": snap.third_party_weekly.as_ref().and_then(|w| w.resets_at.map(|dt| dt.to_rfc3339())),
        "model_pools": model_pools,
    })
}

/// One bucket, named the way the response named it.
fn describe_bucket(group_name: &str, id: &str, window: Option<&str>) -> String {
    let id = if id.is_empty() { "<unnamed>" } else { id };
    let group = if group_name.is_empty() {
        String::new()
    } else {
        format!(" in {group_name:?}")
    };
    match window {
        Some(window) if !window.is_empty() => format!("{id} (window {window}){group}"),
        _ => format!("{id}{group}"),
    }
}

/// A quota summary with nothing we can render. Naming the buckets that *were*
/// present turns a report of this into something actionable — the alternative
/// says only what we wanted, which tells neither the user nor a maintainer
/// whether the plan has no such pool, the product renamed one, or a new
/// cadence appeared.
fn no_usable_bucket(seen: &[String]) -> AppError {
    if seen.is_empty() {
        return AppError::Other(
            "antigravity: quota summary has no buckets at all — the running product may \
             not have a quota for this account yet"
                .into(),
        );
    }
    AppError::Other(format!(
        "antigravity: quota summary has no bucket in a window we recognise (5h or \
         weekly, Gemini or Claude/GPT); it offered: {}",
        seen.join(", ")
    ))
}

pub fn parse_quota_summary(v: &serde_json::Value, plan: String) -> Result<AntigravitySnapshot> {
    let groups = v["response"]["groups"]
        .as_array()
        .or_else(|| v["groups"].as_array())
        .ok_or_else(|| AppError::Other("antigravity: quota summary has no groups".into()))?;

    // Slot order: Gemini 5h, Gemini weekly, Claude/GPT 5h, Claude/GPT weekly.
    const SLOT_NAMES: [&str; 4] = [
        "Gemini 5h",
        "Gemini weekly",
        "Claude/GPT 5h",
        "Claude/GPT weekly",
    ];
    const CANONICAL_IDS: [&str; 4] = ["gemini-5h", "gemini-weekly", "3p-5h", "3p-weekly"];
    let is_canonical = |bucket: &serde_json::Value| {
        CANONICAL_IDS.contains(&bucket["bucketId"].as_str().unwrap_or_default())
    };
    let shares_a_slot = |group: &serde_json::Value| {
        group["buckets"]
            .as_array()
            .is_some_and(|buckets| buckets.iter().any(is_canonical))
    };
    // Besides the two shared groups, the summary carries pools of their own,
    // such as "Gemini 4 Argon" (`gemini-argon-wtu-weekly`), whose ids look like
    // a shared bucket to the prefix/suffix heuristic. While any canonical id is
    // present, a group holding none of them is such a pool and is shown under
    // its own name. Only when no canonical id arrived at all — the ids were
    // renamed — are slots inferred from id prefixes and group names.
    let renamed = !groups.iter().any(shares_a_slot);

    // Per slot, the buckets whose id is the canonical one and the buckets that
    // only look like it. A canonical id always wins.
    let mut exact: [Vec<&serde_json::Value>; 4] = Default::default();
    let mut inferred: [Vec<&serde_json::Value>; 4] = Default::default();
    let mut pools: Vec<(&str, &serde_json::Value, bool)> = Vec::new();
    // What the response actually offered, so a summary we cannot use says so
    // instead of only naming what it wanted. Bucket ids and group names are
    // quota vocabulary, not account data.
    let mut seen: Vec<String> = Vec::new();

    for group in groups {
        let group_name = group["displayName"].as_str().unwrap_or_default();
        let Some(buckets) = group["buckets"].as_array() else {
            continue;
        };
        let own_pool = !renamed && !shares_a_slot(group);
        for bucket in buckets {
            let id = bucket["bucketId"].as_str().unwrap_or_default();
            seen.push(describe_bucket(group_name, id, bucket["window"].as_str()));
            if let Some(slot) = CANONICAL_IDS.iter().position(|c| *c == id) {
                exact[slot].push(bucket);
                continue;
            }
            let window = bucket["window"].as_str().unwrap_or_default();
            let is_weekly = if id.ends_with("weekly") || window == "weekly" {
                true
            } else if id.ends_with("5h") || window == "5h" {
                false
            } else {
                // A new cadence is not a 5-hour bucket by default. Ignore it
                // so it cannot overwrite a known slot.
                continue;
            };
            if own_pool {
                pools.push((group_name, bucket, is_weekly));
                continue;
            }
            // A noncanonical bucket inside a shared group cannot supply a
            // missing shared window, even when its prefix and cadence match.
            if !renamed {
                continue;
            }
            let is_gemini = if id.starts_with("gemini") {
                true
            } else if id.starts_with("3p") {
                false
            } else if group_name.contains("Gemini") {
                true
            } else if group_name.contains("Claude") || group_name.contains("GPT") {
                false
            } else {
                // An unrelated group is not implicitly the third-party pool;
                // it is one of its own.
                pools.push((group_name, bucket, is_weekly));
                continue;
            };

            let slot = usize::from(!is_gemini) * 2 + usize::from(is_weekly);
            inferred[slot].push(bucket);
        }
    }

    // Infer slots only when the whole response has no canonical ids. Two
    // candidates at the same rank cannot be told apart, so that is an error
    // rather than a guess.
    let mut slots: [Option<UsageWindow>; 4] = Default::default();
    for slot in 0..4 {
        let candidates = if renamed {
            &inferred[slot]
        } else {
            &exact[slot]
        };
        match candidates.as_slice() {
            [] => {}
            [bucket] => slots[slot] = Some(usage_window(bucket, slot % 2 == 1)?),
            _ => {
                return Err(AppError::Schema(format!(
                    "antigravity: duplicate {} bucket",
                    SLOT_NAMES[slot]
                )));
            }
        }
    }
    let [gemini_5h, gemini_weekly, tp_5h, tp_weekly] = slots;

    // A pool that will not parse is left out rather than failing the parse:
    // it must not take the shared windows down with it, and showing nothing
    // for it is not showing a figure that did not arrive.
    let model_pools: Vec<ModelPoolWindow> = pools
        .into_iter()
        .filter_map(|(group_name, bucket, is_weekly)| {
            let window = usage_window(bucket, is_weekly).ok()?;
            Some(ModelPoolWindow {
                name: pool_name(group_name, bucket),
                window,
            })
        })
        .collect();

    // Not every product offers every window: Antigravity CLI 1.1.22 returns
    // weekly buckets only. One recognised window is enough to render — what
    // must never happen is showing a figure for a window that did not arrive.
    if gemini_5h.is_none()
        && gemini_weekly.is_none()
        && tp_5h.is_none()
        && tp_weekly.is_none()
        && model_pools.is_empty()
    {
        return Err(no_usable_bucket(&seen));
    }

    Ok(AntigravitySnapshot {
        plan,
        // Stamped by the caller, which is what knows the session's identity
        // and which path it came through.
        account: String::new(),
        source: AntigravitySource::Local,
        session: gemini_5h,
        weekly: gemini_weekly,
        third_party_session: tp_5h,
        third_party_weekly: tp_weekly,
        model_pools,
    })
}

/// A pool's label: the group's display name, as Antigravity's own Model Quota
/// screen shows it, else the bucket's, else its id. It is API text bound for
/// every frontend, so control and bidi characters are stripped here.
fn pool_name(group_name: &str, bucket: &serde_json::Value) -> String {
    [
        group_name,
        bucket["displayName"].as_str().unwrap_or_default(),
        bucket["bucketId"].as_str().unwrap_or_default(),
    ]
    .into_iter()
    .map(crate::display::sanitize_untrusted_field)
    .find(|name| !name.trim().is_empty())
    .unwrap_or_else(|| "Model pool".to_string())
}

/// `remainingFraction` is required and must be finite: defaulting a missing or
/// drifted value to 1.0 would report a reassuring "0% used" for a window whose
/// real state is unknown, and cache it.
fn usage_window(bucket: &serde_json::Value, is_weekly: bool) -> Result<UsageWindow> {
    let remaining = bucket["remainingFraction"]
        .as_f64()
        .filter(|f| f.is_finite() && (0.0..=1.0).contains(f))
        .ok_or_else(|| {
            AppError::Schema(format!(
                "antigravity: bucket {} has no valid remainingFraction in 0..=1",
                bucket["bucketId"].as_str().unwrap_or("<unnamed>")
            ))
        })?;
    Ok(UsageWindow {
        utilization_pct: pct_used(remaining),
        resets_at: parse_reset(&bucket["resetTime"], "quota resetTime")?,
        window_duration: if is_weekly {
            chrono::Duration::days(7)
        } else {
            chrono::Duration::hours(5)
        },
    })
}

/// The API reports how much is *left*; every other vendor here reports how much
/// is *spent*.
fn pct_used(remaining_fraction: f64) -> i32 {
    let used = (1.0 - remaining_fraction) * 100.0;
    used.round() as i32
}

/// `agy` emits `"1970-01-01T00:00:00Z"` (Unix epoch 0) for untouched buckets
/// that have not started a reset window yet (#712). Map non-positive epochs to
/// `None` so they display as unreported and do not trip [`expired_window`].
fn parse_reset(value: &serde_json::Value, field: &str) -> Result<Option<DateTime<Utc>>> {
    match value {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::String(s) => DateTime::parse_from_rfc3339(s)
            .map(|dt| super::reported_reset(dt.with_timezone(&Utc)))
            .map_err(|_| AppError::Schema(format!("antigravity: invalid {field}"))),
        _ => Err(AppError::Schema(format!(
            "antigravity: {field} must be a timestamp or null"
        ))),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    /// Captured from a real `RetrieveUserQuotaSummary` response on 2026-07-22
    /// (Antigravity 2.0 build 2.3.1, `agy` 1.1.5), then trimmed. Percentages
    /// were edited to distinct non-zero values so a slot mix-up cannot pass.
    const QUOTA_JSON: &str = r#"{
      "response": {
        "groups": [
          {
            "displayName": "Gemini Models",
            "buckets": [
              {"bucketId": "gemini-weekly", "displayName": "Weekly Limit",
               "window": "weekly", "remainingFraction": 0.9191212,
               "resetTime": "2026-07-28T17:39:58Z"},
              {"bucketId": "gemini-5h", "displayName": "Five Hour Limit",
               "window": "5h", "remainingFraction": 0.5672253,
               "resetTime": "2026-07-22T17:47:00Z"}
            ]
          },
          {
            "displayName": "Claude and GPT models",
            "buckets": [
              {"bucketId": "3p-weekly", "window": "weekly",
               "remainingFraction": 1, "resetTime": "2026-07-29T12:47:00Z"},
              {"bucketId": "3p-5h", "window": "5h",
               "remainingFraction": 0.25, "resetTime": "2026-07-22T17:47:00Z"}
            ]
          }
        ]
      }
    }"#;

    fn parsed() -> AntigravitySnapshot {
        let v: serde_json::Value = serde_json::from_str(QUOTA_JSON).unwrap();
        let mut snap = parse_quota_summary(&v, "Google AI Pro".into()).unwrap();
        snap.source = AntigravitySource::Agy;
        snap.account = ACCOUNT.to_string();
        snap
    }

    #[test]
    fn quota_summary_maps_four_distinct_windows() {
        let snap = parsed();
        assert_eq!(snap.plan, "Google AI Pro");
        // remainingFraction is inverted into "used".
        assert_eq!(snap.session.as_ref().unwrap().utilization_pct, 43);
        assert_eq!(snap.weekly.as_ref().unwrap().utilization_pct, 8);
        assert_eq!(
            snap.third_party_session.as_ref().unwrap().utilization_pct,
            75
        );
        assert_eq!(snap.third_party_weekly.as_ref().unwrap().utilization_pct, 0);
    }

    #[test]
    fn each_window_keeps_its_own_reset_time() {
        let snap = parsed();
        let at = |s: &str| Some(DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc));
        assert_eq!(
            snap.session.as_ref().unwrap().resets_at,
            at("2026-07-22T17:47:00Z")
        );
        assert_eq!(
            snap.weekly.as_ref().unwrap().resets_at,
            at("2026-07-28T17:39:58Z")
        );
        assert_eq!(
            snap.third_party_weekly.as_ref().unwrap().resets_at,
            at("2026-07-29T12:47:00Z")
        );
        // Regression: weekly must never be a copy of the 5h window.
        assert_ne!(
            snap.session.as_ref().unwrap().resets_at,
            snap.weekly.as_ref().unwrap().resets_at
        );
    }

    #[test]
    fn window_durations_match_their_bucket() {
        let snap = parsed();
        assert_eq!(
            snap.session.as_ref().unwrap().window_duration,
            chrono::Duration::hours(5)
        );
        assert_eq!(
            snap.weekly.as_ref().unwrap().window_duration,
            chrono::Duration::days(7)
        );
        assert_eq!(
            snap.third_party_weekly.as_ref().unwrap().window_duration,
            chrono::Duration::days(7)
        );
    }

    #[test]
    fn groups_are_matched_by_display_name_when_bucket_ids_change() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"response":{"groups":[
              {"displayName":"Gemini Models","buckets":[
                {"bucketId":"x1","window":"5h","remainingFraction":0.5,"resetTime":"2026-07-22T17:47:00Z"},
                {"bucketId":"x2","window":"weekly","remainingFraction":0.9,"resetTime":"2026-07-28T17:39:58Z"}]},
              {"displayName":"Claude and GPT models","buckets":[
                {"bucketId":"y1","window":"5h","remainingFraction":0.0,"resetTime":"2026-07-22T17:47:00Z"}]}
            ]}}"#,
        )
        .unwrap();
        let snap = parse_quota_summary(&v, "Pro".into()).unwrap();
        assert_eq!(snap.session.as_ref().unwrap().utilization_pct, 50);
        assert_eq!(snap.weekly.as_ref().unwrap().utilization_pct, 10);
        assert_eq!(snap.third_party_session.unwrap().utilization_pct, 100);
        assert!(snap.third_party_weekly.is_none());
    }

    /// The summary as Antigravity CLI served it in October 2026: a per-model
    /// "Gemini 4 Argon" pool beside the two shared ones. Its id looks like a
    /// Gemini weekly bucket to the heuristic, and used to fail the whole parse
    /// as a duplicate of `gemini-weekly`. It is a separate limit on Pro plans,
    /// so it is reported as a pool of its own.
    #[test]
    fn a_per_model_pool_is_reported_beside_the_canonical_buckets() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"response":{"groups":[
              {"displayName":"Gemini Models","buckets":[
                {"bucketId":"gemini-weekly","displayName":"Weekly Limit Remaining","window":"weekly",
                 "remainingFraction":0.7839184,"resetTime":"2026-10-23T12:22:17Z"},
                {"bucketId":"gemini-5h","displayName":"Five Hour Limit Remaining","window":"5h",
                 "remainingFraction":0.253501,"resetTime":"2026-10-16T17:22:17Z"}]},
              {"displayName":"Claude and GPT models","buckets":[
                {"bucketId":"3p-weekly","displayName":"Weekly Limit Remaining","window":"weekly",
                 "remainingFraction":1,"resetTime":"2026-10-23T17:05:12Z"},
                {"bucketId":"3p-5h","displayName":"Five Hour Limit Remaining","window":"5h",
                 "remainingFraction":1,"resetTime":"2026-10-16T22:05:12Z"}]},
              {"displayName":"Gemini 4 Argon","buckets":[
                {"bucketId":"gemini-argon-wtu-weekly","displayName":"Gemini 4 Argon Weekly Limit",
                 "window":"weekly","remainingFraction":0.4,"resetTime":"2026-10-23T17:05:12Z"}]}
            ]}}"#,
        )
        .unwrap();
        let snap = parse_quota_summary(&v, "Google AI Pro".into()).unwrap();
        assert_eq!(snap.session.as_ref().unwrap().utilization_pct, 75);
        assert_eq!(snap.weekly.as_ref().unwrap().utilization_pct, 22);
        assert_eq!(
            snap.third_party_session.as_ref().unwrap().utilization_pct,
            0
        );
        assert_eq!(snap.third_party_weekly.as_ref().unwrap().utilization_pct, 0);
        let [argon] = snap.model_pools.as_slice() else {
            panic!("{:?}", snap.model_pools);
        };
        assert_eq!(argon.name, "Gemini 4 Argon");
        assert_eq!(argon.window.utilization_pct, 60);
        assert!(argon.is_weekly());
    }

    /// A pool that will not parse is left out; it must not take the shared
    /// windows down with it.
    #[test]
    fn a_malformed_model_pool_is_left_out() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"response":{"groups":[
              {"displayName":"Gemini Models","buckets":[
                {"bucketId":"gemini-weekly","window":"weekly","remainingFraction":0.5}]},
              {"displayName":"Gemini 4 Argon","buckets":[
                {"bucketId":"gemini-argon-wtu-weekly","window":"weekly","remainingFraction":"x"}]}
            ]}}"#,
        )
        .unwrap();
        let snap = parse_quota_summary(&v, "Pro".into()).unwrap();
        assert_eq!(snap.weekly.unwrap().utilization_pct, 50);
        assert!(snap.model_pools.is_empty());
    }

    /// A pool's label is API text bound for every frontend.
    #[test]
    fn a_model_pool_name_is_sanitized_and_falls_back_to_the_bucket() {
        let v: serde_json::Value = serde_json::from_str(
            "{\"response\":{\"groups\":[
              {\"displayName\":\"Gemini Models\",\"buckets\":[
                {\"bucketId\":\"gemini-weekly\",\"window\":\"weekly\",\"remainingFraction\":0.5}]},
              {\"displayName\":\"Argon\\u001b[31m\",\"buckets\":[
                {\"bucketId\":\"argon-weekly\",\"window\":\"weekly\",\"remainingFraction\":0.5}]},
              {\"buckets\":[
                {\"bucketId\":\"nova-5h\",\"displayName\":\"Nova Five Hour\",\"window\":\"5h\",\"remainingFraction\":0.5}]}
            ]}}",
        )
        .unwrap();
        let snap = parse_quota_summary(&v, "Pro".into()).unwrap();
        let names: Vec<&str> = snap.model_pools.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Argon[31m", "Nova Five Hour"]);
    }

    #[test]
    fn canonical_presence_disables_inference_in_a_shared_group() {
        for remaining in [serde_json::json!(0.1), serde_json::json!("unknown")] {
            let summary = serde_json::json!({"groups": [{
                "displayName": "Gemini Models",
                "buckets": [
                    {"bucketId": "gemini-5h", "remainingFraction": 0.5},
                    {"bucketId": "gemini-argon-wtu-weekly", "remainingFraction": remaining}
                ]
            }]});
            let snap = parse_quota_summary(&summary, "Pro".into()).unwrap();
            assert_eq!(snap.session.unwrap().utilization_pct, 50);
            assert!(snap.weekly.is_none());
            assert!(snap.model_pools.is_empty());
        }
    }

    #[test]
    fn duplicate_or_unclassified_buckets_cannot_overwrite_a_slot() {
        // A bucket that only resembles a canonical one never displaces it, and
        // is not even parsed: its missing fraction would otherwise be an error.
        let lookalike: serde_json::Value = serde_json::from_str(
            r#"{"response":{"groups":[{"displayName":"Gemini Models","buckets":[
              {"bucketId":"gemini-5h-copy","window":"5h"},
              {"bucketId":"gemini-5h","window":"5h","remainingFraction":0.9},
              {"bucketId":"gemini-weekly","window":"weekly","remainingFraction":0.8}
            ]}]}}"#,
        )
        .unwrap();
        let snap = parse_quota_summary(&lookalike, "Pro".into()).unwrap();
        assert_eq!(snap.session.as_ref().unwrap().utilization_pct, 10);

        // Two buckets at the same rank cannot be told apart: canonical ids
        // repeated, or two lookalikes competing for a slot nobody named.
        for buckets in [
            r#"{"bucketId":"gemini-5h","window":"5h","remainingFraction":0.9},
               {"bucketId":"gemini-5h","window":"5h","remainingFraction":0.1}"#,
            r#"{"bucketId":"x1","window":"5h","remainingFraction":0.9},
               {"bucketId":"x2","window":"5h","remainingFraction":0.1}"#,
        ] {
            let duplicate: serde_json::Value = serde_json::from_str(&format!(
                r#"{{"response":{{"groups":[{{"displayName":"Gemini Models","buckets":[{buckets}]}}]}}}}"#
            ))
            .unwrap();
            let err = parse_quota_summary(&duplicate, "Pro".into()).unwrap_err();
            assert!(err.to_string().contains("duplicate Gemini 5h"), "{err}");
        }

        // A future cadence is ignored, and a future group is a pool of its
        // own, not silently treated as the Claude/GPT 5h slot.
        let unrelated: serde_json::Value = serde_json::from_str(
            r#"{"response":{"groups":[
              {"displayName":"Gemini Models","buckets":[
                {"bucketId":"gemini-5h","window":"5h","remainingFraction":0.9},
                {"bucketId":"gemini-weekly","window":"weekly","remainingFraction":0.8},
                {"bucketId":"gemini-monthly","window":"monthly","remainingFraction":0.7}
              ]},
              {"displayName":"Future Models","buckets":[
                {"bucketId":"future-5h","window":"5h","remainingFraction":0.1}
              ]}
            ]}}"#,
        )
        .unwrap();
        let snap = parse_quota_summary(&unrelated, "Pro".into()).unwrap();
        assert!(snap.third_party_session.is_none());
        assert!(snap.third_party_weekly.is_none());
        let [future] = snap.model_pools.as_slice() else {
            panic!("{:?}", snap.model_pools);
        };
        assert_eq!(future.name, "Future Models");
        assert!(!future.is_weekly());
    }

    /// A drifted bucket must fail the parse rather than report a reassuring
    /// "0% used" for a window whose real state is unknown.
    #[test]
    fn a_bucket_without_a_usable_fraction_is_rejected() {
        for bad in [r#""oops""#, "null", "-0.01", "1.01"] {
            let v: serde_json::Value = serde_json::from_str(&format!(
                r#"{{"response":{{"groups":[{{"displayName":"Gemini Models","buckets":[
                  {{"bucketId":"gemini-5h","window":"5h","remainingFraction":{bad}}},
                  {{"bucketId":"gemini-weekly","window":"weekly","remainingFraction":0.9}}]}}]}}}}"#
            ))
            .unwrap();
            let err = parse_quota_summary(&v, "Pro".into()).unwrap_err();
            assert!(err.to_string().contains("gemini-5h"), "{bad}: {err}");
        }
    }

    #[test]
    fn malformed_present_reset_is_rejected_instead_of_disabling_expiry() {
        for bad in [serde_json::json!("not-a-time"), serde_json::json!(42)] {
            let mut v: serde_json::Value = serde_json::from_str(QUOTA_JSON).unwrap();
            v["response"]["groups"][0]["buckets"][0]["resetTime"] = bad;
            let err = parse_quota_summary(&v, "Pro".into()).unwrap_err();
            assert!(err.to_string().contains("resetTime"), "{err}");
        }
    }

    /// The cache must round-trip a product that has no 5h window, and must
    /// still reject a document it did not write whole — an explicit `null`
    /// means "no such window", a missing key means truncation.
    #[test]
    fn a_weekly_only_snapshot_round_trips_through_the_cache() {
        let mut snap = parsed();
        snap.session = None;
        snap.third_party_session = None;

        let bytes = serde_json::to_vec(&snap_to_json(&snap)).unwrap();
        let back =
            parse_cache_at(&bytes, Some(ACCOUNT), now()).expect("weekly-only cache is usable");

        assert!(back.session.is_none());
        assert_eq!(
            back.weekly.as_ref().unwrap().utilization_pct,
            snap.weekly.as_ref().unwrap().utilization_pct
        );
    }

    /// Issue #139: Antigravity CLI 1.1.22 on a paid account returns weekly
    /// buckets and no 5-hour ones. Two usable windows arrived, so requiring a
    /// Gemini 5h bucket threw both away and failed the whole vendor. This is
    /// the reporter's payload.
    #[test]
    fn a_product_reporting_only_weekly_buckets_still_renders_them() {
        let summary = serde_json::json!({
            "groups": [
                {
                    "displayName": "Gemini Models",
                    "buckets": [{
                        "bucketId": "gemini-weekly", "window": "weekly",
                        "remainingFraction": 0.42,
                    }],
                },
                {
                    "displayName": "Claude and GPT models",
                    "buckets": [{
                        "bucketId": "3p-weekly", "window": "weekly",
                        "remainingFraction": 0.9,
                    }],
                },
            ],
        });

        let snap = parse_quota_summary(&summary, "Pro".into()).expect("weekly-only is usable");

        assert!(snap.session.is_none(), "no 5h bucket arrived");
        assert!(snap.third_party_session.is_none());
        assert_eq!(snap.weekly.as_ref().unwrap().utilization_pct, 58);
        assert_eq!(
            snap.third_party_weekly.as_ref().unwrap().utilization_pct,
            10
        );
    }

    /// The opposite shape must work for the same reason — the fix is "at least
    /// one window", not "weekly is the required one now".
    #[test]
    fn a_product_reporting_only_five_hour_buckets_still_renders_them() {
        let summary = serde_json::json!({
            "groups": [{
                "displayName": "Gemini Models",
                "buckets": [{
                    "bucketId": "gemini-5h", "window": "5h", "remainingFraction": 0.25,
                }],
            }],
        });

        let snap = parse_quota_summary(&summary, "Pro".into()).expect("5h-only is usable");

        assert_eq!(snap.session.as_ref().unwrap().utilization_pct, 75);
        assert!(snap.weekly.is_none());
    }

    /// Nothing recognisable is still an error, and still names what arrived so
    /// the next report is diagnosable.
    #[test]
    fn a_summary_with_no_recognisable_bucket_errors_and_names_what_it_had() {
        let summary = serde_json::json!({
            "groups": [{
                "displayName": "Gemini Models",
                "buckets": [{
                    "bucketId": "gemini-daily", "window": "daily", "remainingFraction": 0.9,
                }],
            }],
        });

        let rendered = parse_quota_summary(&summary, "Pro".into())
            .expect_err("an unrecognised cadence alone is not a snapshot")
            .to_string();

        assert!(
            rendered.contains("no bucket in a window we recognise"),
            "{rendered}"
        );
        assert!(rendered.contains("gemini-daily"), "{rendered}");
        assert!(rendered.contains("window daily"), "{rendered}");
    }

    /// A summary with groups but no buckets at all is a different situation
    /// from a summary whose buckets we did not recognise, and says so.
    #[test]
    fn a_summary_with_no_buckets_at_all_says_that_rather_than_listing_nothing() {
        let summary = serde_json::json!({
            "groups": [{"displayName": "Gemini", "buckets": []}],
        });

        let rendered = parse_quota_summary(&summary, "Pro".into())
            .expect_err("no buckets is an error")
            .to_string();

        assert!(rendered.contains("no buckets at all"), "{rendered}");
        assert!(!rendered.contains("it offered:"), "{rendered}");
    }

    /// An unnamed bucket must still be listed — a summary of nothing but
    /// unnamed buckets is itself the finding.
    #[test]
    fn buckets_without_an_id_are_still_named_in_the_error() {
        let summary = serde_json::json!({
            "groups": [{"displayName": "", "buckets": [{"remainingFraction": 0.5}]}],
        });

        let rendered = parse_quota_summary(&summary, "Pro".into())
            .expect_err("an unusable summary is an error")
            .to_string();

        assert!(rendered.contains("<unnamed>"), "{rendered}");
    }

    #[test]
    fn missing_gemini_buckets_is_an_error_not_a_zero_bar() {
        let v: serde_json::Value = serde_json::from_str(r#"{"response":{"groups":[]}}"#).unwrap();
        assert!(parse_quota_summary(&v, "Pro".into()).is_err());
    }

    #[test]
    fn cache_round_trip_preserves_every_window() {
        let snap = parsed();
        let bytes = serde_json::to_vec(&snap_to_json(&snap)).unwrap();
        assert_eq!(parse_cache_at(&bytes, Some(ACCOUNT), now()).unwrap(), snap);
    }

    /// A truncated payload must fail so the caller refetches. Defaulting the
    /// missing field to 0 would serve a confident "0% used" for the rest of the
    /// TTL — the fabricated-placeholder defect corrected in PR #26.
    #[test]
    fn a_truncated_cached_payload_is_rejected_not_zeroed() {
        let full = snap_to_json(&parsed());
        for missing in ["session_pct", "weekly_pct"] {
            let mut v = full.clone();
            v.as_object_mut().unwrap().remove(missing);
            let bytes = serde_json::to_vec(&v).unwrap();
            let err = parse_cache_at(&bytes, Some(ACCOUNT), now()).unwrap_err();
            assert!(err.to_string().contains(missing), "{missing}: {err}");
        }
        // A wholly empty object is not a zero-usage snapshot either.
        assert!(parse_cache_at(b"{}", Some(ACCOUNT), now()).is_err());
    }

    #[test]
    fn cached_percentages_are_range_checked_before_narrowing() {
        let full = snap_to_json(&parsed());
        for (key, bad) in [
            ("session_pct", serde_json::json!(-1)),
            ("weekly_pct", serde_json::json!(101)),
            ("session_pct", serde_json::json!(i64::MAX)),
            ("tp_session_pct", serde_json::json!("75")),
        ] {
            let mut v = full.clone();
            v[key] = bad;
            let bytes = serde_json::to_vec(&v).unwrap();
            let err = parse_cache_at(&bytes, Some(ACCOUNT), now()).unwrap_err();
            assert!(err.to_string().contains(key), "{key}: {err}");
        }
    }

    #[test]
    fn malformed_cached_reset_is_rejected_instead_of_served_for_a_week() {
        let mut v = snap_to_json(&parsed());
        v["session_reset"] = serde_json::json!("not-a-time");
        let bytes = serde_json::to_vec(&v).unwrap();
        let err = parse_cache_at(&bytes, Some(ACCOUNT), now()).unwrap_err();
        assert!(err.to_string().contains("session_reset"), "{err}");
    }

    /// With Antigravity closed the cache is served for up to `MAX_STALE`, but a
    /// window whose reset has passed has since rolled over — the real figure is
    /// back near zero while the payload still carries the old one. Serving that
    /// would present a known-obsolete number as current.
    #[test]
    fn a_cache_past_its_reset_is_refused() {
        let bytes = serde_json::to_vec(&snap_to_json(&parsed())).unwrap();
        let at = |s: &str| DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc);

        // Before every reset: served.
        assert!(parse_cache_at(&bytes, Some(ACCOUNT), now()).is_ok());
        // One second before the earliest (the two 5h windows, 17:47:00Z).
        assert!(parse_cache_at(&bytes, Some(ACCOUNT), at("2026-07-22T17:46:59Z")).is_ok());

        // The reset instant itself already counts as rolled over.
        let err = parse_cache_at(&bytes, Some(ACCOUNT), at("2026-07-22T17:47:00Z")).unwrap_err();
        assert!(err.to_string().contains("5h"), "{err}");

        // Well past it — this is the reboot-with-nothing-running case.
        assert!(parse_cache_at(&bytes, Some(ACCOUNT), at("2026-07-23T09:00:00Z")).is_err());
    }

    /// The weekly windows outlive the 5-hour ones, so expiry must be reported
    /// per window rather than assuming the shortest one speaks for all four.
    #[test]
    fn expiry_names_the_window_that_rolled_over() {
        let mut snap = parsed();
        // Drop the 5h windows so only the weeklies can expire.
        snap.session.as_mut().unwrap().resets_at = None;
        snap.third_party_session = None;
        let bytes = serde_json::to_vec(&snap_to_json(&snap)).unwrap();
        let at = |s: &str| DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc);

        // Past the 5h resets but before either weekly: still usable.
        assert!(parse_cache_at(&bytes, Some(ACCOUNT), at("2026-07-23T09:00:00Z")).is_ok());

        // Past the Gemini weekly (28th) but not the third-party one (29th).
        let err = parse_cache_at(&bytes, Some(ACCOUNT), at("2026-07-28T18:00:00Z")).unwrap_err();
        assert!(err.to_string().contains("Gemini weekly"), "{err}");
    }

    /// A window with no reset time is unknown, not expired.
    #[test]
    fn a_window_without_a_reset_never_expires() {
        let mut snap = parsed();
        for w in [&mut snap.session, &mut snap.weekly].into_iter().flatten() {
            w.resets_at = None;
        }
        snap.third_party_session = None;
        snap.third_party_weekly = None;
        let bytes = serde_json::to_vec(&snap_to_json(&snap)).unwrap();
        let far_future = DateTime::parse_from_rfc3339("2030-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert!(parse_cache_at(&bytes, Some(ACCOUNT), far_future).is_ok());
    }

    /// Switching Google accounts must not show the previous account's quota.
    #[test]
    fn a_cache_from_another_account_is_rejected() {
        let mut snap = parsed();
        snap.account = "acct:aaaa".into();
        let bytes = serde_json::to_vec(&snap_to_json(&snap)).unwrap();

        assert!(parse_cache_at(&bytes, Some("acct:bbbb"), now()).is_err());
        assert_eq!(
            parse_cache_at(&bytes, Some("acct:aaaa"), now()).unwrap(),
            snap
        );

        // A payload written before the account was recorded is unattributable.
        let mut legacy = snap_to_json(&snap);
        legacy.as_object_mut().unwrap().remove("account");
        let legacy = serde_json::to_vec(&legacy).unwrap();
        assert!(parse_cache_at(&legacy, Some("acct:aaaa"), now()).is_err());
    }

    /// With no local server there is nothing to compare against — and nothing
    /// is consuming quota either, so the last known figures still stand.
    /// The third-party pool is genuinely optional — a plan without it caches a
    /// null and must still read back, unlike the required Gemini windows.
    #[test]
    fn absent_third_party_windows_are_not_treated_as_corruption() {
        let mut snap = parsed();
        snap.third_party_session = None;
        snap.third_party_weekly = None;
        let bytes = serde_json::to_vec(&snap_to_json(&snap)).unwrap();
        assert_eq!(parse_cache_at(&bytes, Some(ACCOUNT), now()).unwrap(), snap);
    }

    #[test]
    fn cache_round_trip_preserves_absent_third_party_windows() {
        let mut snap = parsed();
        snap.third_party_session = None;
        snap.third_party_weekly = None;
        let bytes = serde_json::to_vec(&snap_to_json(&snap)).unwrap();
        assert_eq!(parse_cache_at(&bytes, Some(ACCOUNT), now()).unwrap(), snap);
    }

    #[test]
    fn pct_used_inverts_valid_fractions() {
        assert_eq!(pct_used(1.0), 0);
        assert_eq!(pct_used(0.0), 100);
        assert_eq!(pct_used(0.5), 50);
    }

    fn cache(dir: &TempDir) -> Cache {
        let cache = Cache::at(dir.path().join("cache"));
        cache.ensure_dir().unwrap();
        cache
    }

    fn now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-07-22T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn fake_agy(dir: &TempDir, body: &str) -> std::path::PathBuf {
        let path = dir.path().join("agy");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    const QUOTA: &str = r#"{"status":"SUCCESS","command":{"data":{"groups":[{"name":"Gemini Models","buckets":[{"id":"gemini-5h","name":"Five Hour","window":"5h","remaining_fraction":0.5,"reset_time":"2027-02-01T00:00:00Z"},{"id":"gemini-weekly","name":"Weekly","window":"weekly","remaining_fraction":0.8,"reset_time":"2027-02-08T00:00:00Z"}]}]}}}"#;

    #[tokio::test]
    async fn reads_the_official_cli_and_caches_it() {
        let dir = TempDir::new().unwrap();
        let agy = fake_agy(&dir, &format!("cat <<'EOF'\n{QUOTA}\nEOF"));
        let store = cache(&dir);
        let first = fetch_snapshot_at(&store, Duration::ZERO, Some(&agy), now())
            .await
            .unwrap();
        assert_eq!(first.snapshot.source, AntigravitySource::Agy);
        assert_eq!(first.snapshot.account, ACCOUNT);
        assert_eq!(first.snapshot.weekly.unwrap().utilization_pct, 20);

        // A fresh cache is reused without running the CLI again.
        std::fs::remove_file(&agy).unwrap();
        let second = fetch_snapshot_at(&store, Duration::from_secs(3600), Some(&agy), now())
            .await
            .unwrap();
        assert_eq!(second.snapshot.weekly.unwrap().utilization_pct, 20);
    }

    #[tokio::test]
    async fn a_missing_cli_is_an_actionable_error() {
        let dir = TempDir::new().unwrap();
        let store = cache(&dir);
        let missing = dir.path().join("no-such-agy");
        let err = fetch_snapshot_at(&store, Duration::ZERO, Some(&missing), now())
            .await
            .unwrap_err();
        assert!(err.to_string().contains("agy"));
    }

    #[tokio::test]
    async fn a_legacy_cloud_cache_is_not_served() {
        let dir = TempDir::new().unwrap();
        let store = cache(&dir);
        let legacy = serde_json::json!({
            "plan": "Antigravity", "account": "acct:old", "source": "remote",
            "session_pct": 10, "session_reset": null, "weekly_pct": 20, "weekly_reset": null,
            "tp_session_pct": null, "tp_session_reset": null, "tp_weekly_pct": null,
            "tp_weekly_reset": null, "model_pools": []
        });
        store
            .write_payload(&serde_json::to_vec(&legacy).unwrap())
            .unwrap();
        let agy = fake_agy(&dir, &format!("cat <<'EOF'\n{QUOTA}\nEOF"));
        let out = fetch_snapshot_at(&store, Duration::from_secs(3600), Some(&agy), now())
            .await
            .unwrap();
        assert_eq!(out.snapshot.source, AntigravitySource::Agy);
    }
}
