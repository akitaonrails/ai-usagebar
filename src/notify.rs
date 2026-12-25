//! Quota-threshold desktop notifications.
//!
//! After a *fresh* fetch (never a cached, stale, or failed one — see
//! [`crate::outcome::Outcome::off_the_wire`]), the metric rows a refresh
//! produced are checked against a configurable threshold. A window that
//! crosses the threshold raises one notification per crossing, and a banked
//! reset credit that expires soon raises one per credit.
//!
//! Layout:
//! - [`decide`] is the pure decision function: rows + threshold + previous
//!   state + now → notifications, with two-band urgency and hysteresis
//!   re-arming.
//! - [`NotifyState`] is the persisted dedupe map
//!   (`~/.cache/ai-usagebar/notifications.json`), written atomically under
//!   the same flock discipline as the vendor caches.
//! - [`NotifySink`] delivers through `notify-send` on Linux, Notification
//!   Center on macOS and a native toast on Windows, without changing the
//!   decision or persisted state.
//!
//! Everything here is best-effort: a missing notifier, an unwritable state
//! file, or a contended lock is a silent skip — a missed notification beats
//! a double one, and nothing in this module may change a caller's return
//! value or exit code.
//!
//! No burn-rate extrapolation anywhere: reset or refill times in bodies are
//! only the vendor-reported absolute instants.

#[cfg(any(windows, test))]
mod toast;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use crate::countdown;
use crate::display::sanitize_untrusted_line;
use crate::format;

/// Hysteresis band, in percentage points. A notified key re-arms only when
/// usage drops `threshold - 7` or further, so a window hovering at the
/// threshold (97 → 96 → 97) does not re-fire on every refresh.
const HYSTERESIS_PCT: i32 = 7;

/// How much later a reported reset instant has to be before it counts as a new
/// window. Vendors report that instant with sub-second precision that jitters
/// between fetches — Anthropic's five-hour window came back 0.7s apart on two
/// fetches four minutes apart — and a rolling window slides its reset forward
/// with the refresh interval, so a strict comparison re-armed the key and
/// re-notified on refresh with nothing changed. Ninety minutes clears every
/// refresh interval this ships with (the bar's default is five minutes and its
/// maximum an hour; the tray refreshes every ten at most) and stays far below
/// the shortest window, so a real new window still moves the instant by more
/// than this.
pub(crate) const RESET_MOVE_TOLERANCE_SECS: i64 = 90 * 60;

/// How long before a banked reset credit's expiry the warning fires.
const CREDIT_WARNING_SECS: i64 = 48 * 3600;

/// How long to wait for the state lock before skipping the whole check.
/// Deliberately short: notifications are never worth stalling a refresh for.
const LOCK_TIMEOUT: Duration = Duration::from_secs(2);

/// A notifier that hangs must not hang the bar with it.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
const DELIVERY_TIMEOUT: Duration = Duration::from_secs(5);

/// Timeout a critical toast asks `notify-send` for, in milliseconds.
///
/// Omarchy's notification plugin treats critical urgency as immortal and
/// ignores the sender's timeout, so a 100% toast stays until it is dismissed.
/// [omacom/omarchy#12964](https://github.com/omacom/omarchy/pull/12964)
/// honours a positive timeout instead, capped at 30s, while a critical toast
/// sent without one still stays — hence asking for the cap.
#[cfg(target_os = "linux")]
const CRITICAL_TIMEOUT_MS: &str = "30000";

/// Urgency band for one notification. `notify-send`'s `-u` maps directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    /// `threshold <= pct < 100`.
    Normal,
    /// The window is exhausted (`pct >= 100`).
    Critical,
}

#[cfg(target_os = "linux")]
impl Urgency {
    fn as_arg(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Critical => "critical",
        }
    }
}

/// One notification to deliver. `key` is the dedupe identity the state map
/// is keyed by; title/body are already sanitized for a subprocess boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub title: String,
    pub body: String,
    pub urgency: Urgency,
    pub key: String,
}

/// One metric row of a refresh, as the shared panel projection shapes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricRow {
    /// Display label ("Session (5h)", "Weekly (7d)"). Normally also the
    /// window half of the dedupe key.
    pub window: String,
    pub percent: u16,
    /// Vendor-reported absolute reset or refill instant. `None` when the
    /// vendor does not state one — then the body carries no ETA, by rule.
    pub reset_at: Option<DateTime<Utc>>,
    /// Amount restored at the reported instant for a partially refilling
    /// window, rather than a full reset (for example, `"2%"`).
    pub regen: Option<String>,
}

/// One banked reset credit with a known expiry (Codex/SuperGrok
/// `reset_credits.credits[]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreditExpiry {
    pub title: Option<String>,
    pub expires_at: DateTime<Utc>,
}

/// The notification-relevant projection of one vendor entry's refresh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshInput {
    /// The report entry id (`vendor` or `vendor@account`) — the entry half of
    /// the dedupe key.
    pub entry_id: String,
    /// Canonical vendor display name (`VendorId::display_name`, or the
    /// configured name of a `[[custom]]` provider).
    pub vendor: String,
    pub account: Option<String>,
    pub rows: Vec<MetricRow>,
    pub credits: Vec<CreditExpiry>,
}

/// Decide which notifications one refresh raises.
///
/// `state` is mutated to the post-decision map; the caller persists it (see
/// [`run_at`]) so re-arms survive restarts. Rules:
///
/// - Fire when `percent >= threshold` and the key is not marked notified.
///   Band: `>= 100` is [`Urgency::Critical`], otherwise [`Urgency::Normal`].
/// - A key re-arms when usage drops below `threshold - 7` (for thresholds of
///   7 or less, when it falls to 0%), or when the
///   window's `reset_at` moves to a later instant (a new window). A
///   refilling window (one with `regen`) re-arms only on the drop: each
///   refill tick moves its instant without opening a new window. The same
///   crossing therefore never fires twice.
/// - A credit expiring within 48h (and not yet expired) fires once per
///   expiry instant, at [`Urgency::Normal`].
pub fn decide(
    input: &RefreshInput,
    threshold: u8,
    state: &mut NotifyState,
    now: DateTime<Utc>,
) -> Vec<Notification> {
    migrate_anthropic_api_spend_key(input, state);
    let mut fired = Vec::new();
    let threshold = threshold as i32;
    // Exclusive bound; never below 1, so a reading of 0% always re-arms even
    // when `threshold - 7` is zero or negative (thresholds 1..=7).
    let rearm_below = (threshold - HYSTERESIS_PCT).max(1);
    for row in &input.rows {
        let key = threshold_key(&input.entry_id, &row.window);
        let pct = row.percent as i32;
        if pct < rearm_below {
            // Drop below the hysteresis band: forget the crossing so the next
            // one can fire. Persisted by the caller like any other change.
            state.entries.remove(&key);
            continue;
        }
        if let Some(record) = state.entries.get_mut(&key) {
            // Partial refills only re-arm on a drop below the band.
            if row.regen.is_some() {
                continue;
            }
            if !reset_moved_later(row.reset_at, record.reset_at_snapshot) {
                // Track small forward moves even inside the hysteresis band.
                // Comparing every refresh to the first alert would eventually
                // turn a continuously sliding reset into a new window.
                record.reset_at_snapshot = record.reset_at_snapshot.max(row.reset_at);
                continue;
            }
            // A new window re-arms the key immediately, even inside the
            // hysteresis band. The next reading may omit its reset.
            state.entries.remove(&key);
        }
        if pct >= threshold {
            fired.push(threshold_notification(input, row, key.clone(), now));
            state.entries.insert(
                key,
                KeyRecord {
                    notified_at: now,
                    reset_at_snapshot: row.reset_at,
                },
            );
        }
    }
    for credit in &input.credits {
        let remaining = credit.expires_at.signed_duration_since(now).num_seconds();
        if remaining <= 0 || remaining > CREDIT_WARNING_SECS {
            continue;
        }
        let key = format!(
            "{}::credit::{}",
            input.entry_id,
            credit
                .expires_at
                .to_rfc3339_opts(SecondsFormat::AutoSi, true)
        );
        if state.entries.contains_key(&key) {
            continue;
        }
        fired.push(credit_notification(input, credit, now));
        state.entries.insert(
            key,
            KeyRecord {
                notified_at: now,
                reset_at_snapshot: None,
            },
        );
    }
    fired
}

/// Version 1.41.0 used the last covered day as Anthropic API's spend-window
/// identity. Collapse those daily keys into the stable row before deciding so
/// an upgrade neither repeats a notification nor leaves unbounded stale state.
fn migrate_anthropic_api_spend_key(input: &RefreshInput, state: &mut NotifyState) {
    if input.entry_id != "anthropic_api" && !input.entry_id.starts_with("anthropic_api@") {
        return;
    }
    let prefix = format!("{}::", input.entry_id);
    let stable = format!("{prefix}Spend (mo)");
    let legacy: Vec<String> = state
        .entries
        .keys()
        .filter(|key| {
            let Some(label) = key.strip_prefix(&prefix) else {
                return false;
            };
            label == "Completed daily buckets this month"
                || (label.starts_with("Month to date (through ") && label.ends_with(')'))
        })
        .cloned()
        .collect();
    if legacy.is_empty() {
        return;
    }
    // An already-stable record is authoritative. Otherwise keep the newest
    // daily record, since it represents the most recent delivered crossing.
    let mut chosen = state.entries.get(&stable).cloned();
    if chosen.is_none() {
        chosen = legacy
            .iter()
            .filter_map(|key| state.entries.get(key).cloned())
            .max_by_key(|record| record.notified_at);
    }
    for key in legacy {
        state.entries.remove(&key);
    }
    if let Some(record) = chosen {
        state.entries.insert(stable, record);
    }
}

/// `true` when `current` is a later reset than `snapshot` — a `None → Some`
/// change counts (the vendor started reporting a reset), `Some → None` and
/// backwards moves do not, and so do not moves within
/// [`RESET_MOVE_TOLERANCE_SECS`], which are the same window reported again.
fn reset_moved_later(current: Option<DateTime<Utc>>, snapshot: Option<DateTime<Utc>>) -> bool {
    match (current, snapshot) {
        (Some(current), Some(snapshot)) => {
            current.signed_duration_since(snapshot).num_seconds() > RESET_MOVE_TOLERANCE_SECS
        }
        (Some(_), None) => true,
        _ => false,
    }
}

fn threshold_key(entry_id: &str, window: &str) -> String {
    // Keep the on-disk identity of the Antigravity pool across the rename.
    let window = if entry_id.split('@').next() == Some("antigravity") {
        match window {
            "Session · Third-party models" => "Session · Claude & GPT OSS",
            "Weekly · Third-party models" => "Weekly · Claude & GPT OSS",
            _ => window,
        }
    } else {
        window
    };
    format!("{entry_id}::{window}")
}

fn threshold_notification(
    input: &RefreshInput,
    row: &MetricRow,
    key: String,
    now: DateTime<Utc>,
) -> Notification {
    let who = match &input.account {
        Some(account) => format!("{} · {}", input.vendor, account),
        None => input.vendor.clone(),
    };
    let title = sanitize_untrusted_line(&format!("{} — {} at {}%", who, row.window, row.percent));
    let mut body = format!("{}% of the {} used", row.percent, row.window);
    if let Some(reset_at) = row.reset_at {
        let remaining = countdown::format(Some(reset_at), now);
        let action = match &row.regen {
            Some(amount) if remaining == "now" => format!("regenerates {amount}"),
            Some(amount) => format!("regenerates {amount} in"),
            None => "resets".into(),
        };
        body.push_str(&format!(
            " · {action} {remaining} ({})",
            format::local_time_hm(reset_at)
        ));
    }
    Notification {
        title,
        body: sanitize_untrusted_line(&body),
        urgency: if row.percent >= 100 {
            Urgency::Critical
        } else {
            Urgency::Normal
        },
        key,
    }
}

fn credit_notification(
    input: &RefreshInput,
    credit: &CreditExpiry,
    now: DateTime<Utc>,
) -> Notification {
    let label = credit.title.as_deref().unwrap_or("Reset credit");
    let who = match &input.account {
        Some(account) => format!("{} · {}", input.vendor, account),
        None => input.vendor.clone(),
    };
    let title = sanitize_untrusted_line(&format!(
        "{} — reset credit expires {}",
        who,
        format::local_date_hm(credit.expires_at)
    ));
    let body = sanitize_untrusted_line(&format!(
        "{} — redeem within {} ({})",
        label,
        countdown::format(Some(credit.expires_at), now),
        format::local_time_hm(credit.expires_at)
    ));
    Notification {
        title,
        body,
        urgency: Urgency::Normal,
        key: format!(
            "{}::credit::{}",
            input.entry_id,
            credit
                .expires_at
                .to_rfc3339_opts(SecondsFormat::AutoSi, true)
        ),
    }
}

// ─── Persisted dedupe state ────────────────────────────────────────────────

/// Map of dedupe key → when it was notified and the latest reset instant
/// seen in the same window. The map records `notified_at` for inspection
/// and uses `reset_at_snapshot` to re-arm. It is stored directly on disk.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NotifyState {
    entries: BTreeMap<String, KeyRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct KeyRecord {
    notified_at: DateTime<Utc>,
    reset_at_snapshot: Option<DateTime<Utc>>,
}

impl NotifyState {
    #[cfg(test)]
    fn is_notified(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    /// Read the state file. Missing or corrupt counts as nothing notified —
    /// a corrupt file must never pin a vendor silent or double-fire forever.
    fn read_from(path: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    /// Atomic write (tempfile + persist) with mode 0600, matching the cache
    /// sidecar discipline.
    fn write_to(&self, path: &Path) -> crate::error::Result<()> {
        let bytes = serde_json::to_vec(&self.entries)?;
        crate::cache::atomic_write(path, &bytes)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = std::fs::metadata(path) {
                let mut perms = meta.permissions();
                perms.set_mode(0o600);
                let _ = std::fs::set_permissions(path, perms);
            }
        }
        Ok(())
    }
}

// ─── Delivery seam ─────────────────────────────────────────────────────────

/// Delivery backend. Implementations own one platform each.
///
/// `deliver` returns nothing and must never panic: a failing or missing
/// notifier is ALWAYS a silent no-op, and nothing in this module may change
/// a caller's return value or exit code.
pub trait NotifySink {
    fn deliver(&mut self, notification: &Notification);
}

/// The do-nothing sink for platforms without a desktop delivery backend.
#[cfg(any(not(any(target_os = "linux", target_os = "macos", windows)), test))]
#[derive(Debug, Default)]
pub struct NoopSink;

#[cfg(any(not(any(target_os = "linux", target_os = "macos", windows)), test))]
impl NotifySink for NoopSink {
    fn deliver(&mut self, _notification: &Notification) {}
}

/// Linux `notify-send` sink. argv only — never a shell — with stderr nulled:
/// the notification daemon's complaints are not the bar's problem. A missing
/// binary or a failed spawn is swallowed; a hanging one is killed after
/// [`DELIVERY_TIMEOUT`].
#[cfg(target_os = "linux")]
#[derive(Debug, Clone)]
pub struct NotifySendSink {
    program: String,
}

#[cfg(target_os = "linux")]
impl Default for NotifySendSink {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "linux")]
impl NotifySendSink {
    pub fn new() -> Self {
        Self {
            program: "notify-send".to_string(),
        }
    }

    /// Point at a specific executable — the seam the failing-notifier guard
    /// test uses, and the way a future desktop integration pins a path.
    pub fn with_program(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
        }
    }

    /// `notify-send` arguments for one notification, program name aside.
    ///
    /// The title and body come last: `notify-send` reads the trailing
    /// positionals as those two, so every switch has to precede them.
    fn argv(&self, notification: &Notification) -> Vec<String> {
        let mut args = vec![
            "-a".to_string(),
            "ai-usagebar".to_string(),
            "-c".to_string(),
            "quota".to_string(),
            "-u".to_string(),
            notification.urgency.as_arg().to_string(),
        ];
        if notification.urgency == Urgency::Critical {
            args.push("-t".to_string());
            args.push(CRITICAL_TIMEOUT_MS.to_string());
        }
        args.push(notification.title.clone());
        args.push(notification.body.clone());
        args
    }
}

#[cfg(target_os = "linux")]
impl NotifySink for NotifySendSink {
    fn deliver(&mut self, notification: &Notification) {
        let spawned = std::process::Command::new(&self.program)
            .args(self.argv(notification))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        if let Ok(child) = spawned {
            reap(child);
        }
    }
}

/// Wait for the notifier, killing it at the cap. Desktop delivery normally
/// returns in milliseconds; the cap only matters when the service is wedged.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn reap(mut child: std::process::Child) {
    let deadline = std::time::Instant::now() + DELIVERY_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) => {}
            Err(_) => return,
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn production_sink() -> Box<dyn NotifySink + Send> {
    #[cfg(target_os = "linux")]
    return Box::new(NotifySendSink::new());
    #[cfg(target_os = "macos")]
    return Box::new(MacNotificationSink);
    #[cfg(windows)]
    return Box::new(toast::ToastSink);
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    return Box::new(NoopSink);
}

/// AppleScript's Standard Additions sends a native Notification Center banner.
/// Passing title and body as argv keeps provider text out of the script source.
#[cfg(target_os = "macos")]
struct MacNotificationSink;

#[cfg(target_os = "macos")]
impl NotifySink for MacNotificationSink {
    fn deliver(&mut self, notification: &Notification) {
        const SCRIPT: &str = "on run argv\n display notification (item 2 of argv) with title (item 1 of argv)\nend run";
        let spawned = std::process::Command::new("/usr/bin/osascript")
            .arg("-e")
            .arg(SCRIPT)
            .arg("--")
            .arg(&notification.title)
            .arg(&notification.body)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        if let Ok(child) = spawned {
            reap(child);
        }
    }
}

// ─── Orchestration ─────────────────────────────────────────────────────────

/// Production entry point: the real state path and platform sink. Returns
/// nothing, always — the caller wraps it in `let _ =`.
pub async fn run(input: RefreshInput, threshold: u8) {
    let Some(state_path) = default_state_path() else {
        return;
    };
    // The lock wait and the bounded notifier spawn are blocking; the TUI runs
    // a current-thread runtime, so neither belongs on the reactor thread.
    let joined = tokio::task::spawn_blocking(move || {
        let mut sink = production_sink();
        run_at(
            &input,
            threshold,
            &state_path,
            LOCK_TIMEOUT,
            sink.as_mut(),
            Utc::now(),
        );
    });
    let _ = joined.await;
}

/// `~/.cache/ai-usagebar/notifications.json` (or under `$XDG_CACHE_HOME`).
/// Tests never call this — they pass their own path to [`run_at`].
pub fn default_state_path() -> Option<PathBuf> {
    crate::cache::xdg_cache_dir()
        .ok()
        .map(|base| base.join("ai-usagebar").join("notifications.json"))
}

/// The whole check, serialized against any concurrent writer by the same
/// flock pattern the vendor caches use. On lock timeout the check is skipped
/// entirely — a missed notification beats a double one. State is persisted
/// BEFORE delivery: a write failure then costs a missed notification (the
/// preferred failure) rather than a repeat.
pub fn run_at(
    input: &RefreshInput,
    threshold: u8,
    state_path: &Path,
    lock_timeout: Duration,
    sink: &mut dyn NotifySink,
    now: DateTime<Utc>,
) {
    let lock_path = state_path.with_file_name(".notifications.lock");
    let Ok(_guard) = crate::cache::acquire_lock(&lock_path, lock_timeout) else {
        return;
    };
    let mut state = NotifyState::read_from(state_path);
    let before = serde_json::to_string(&state.entries).unwrap_or_default();
    let fired = decide(input, threshold, &mut state, now);
    if serde_json::to_string(&state.entries).unwrap_or_default() != before
        && state.write_to(state_path).is_err()
    {
        // Could not persist the marks: delivering anyway would repeat the
        // notification on the next fresh fetch. Skip instead.
        return;
    }
    for notification in &fired {
        sink.deliver(notification);
    }
}

// ─── Shared-assembly projection ────────────────────────────────────────────

impl RefreshInput {
    /// Project one tab's completed state into the notification input. Rows
    /// come from the same panel projection every frontend reads; grouped
    /// sub-rows (SuperGrok's product slices) are skipped — they share the
    /// overall pool's window, and one notification per pool is the point.
    /// Banked credits ride along only when the vendor reports them and the
    /// report would surface them (`available > 0`).
    pub(crate) fn from_tab(
        tab: &crate::tui::app::TabId,
        state: &crate::tui::app::TabState,
        now: DateTime<Utc>,
    ) -> Option<Self> {
        use crate::tui::app::{TabSource, TabState};
        use crate::tui::panels::sections_with_metadata_for;

        let TabState::Ready(ready) = state else {
            return None;
        };
        let (vendor, entry_id) = match &tab.source {
            TabSource::Builtin(vendor) => (
                vendor.display_name().to_string(),
                crate::report::tab_id(tab),
            ),
            TabSource::Custom { name, .. } => (name.clone(), crate::report::tab_id(tab)),
        };
        // The tolerance only shapes pacing footnotes, which the notification
        // body never reads; any value behaves identically here.
        let rows = metric_rows(sections_with_metadata_for(state, now, 0));
        let credits = ready
            .snapshot
            .reset_credits()
            .filter(|credits| credits.available > 0)
            .map(|credits| {
                credits
                    .credits
                    .iter()
                    .filter_map(|credit| {
                        credit.expires_at.map(|expires_at| CreditExpiry {
                            title: credit.title.clone(),
                            expires_at,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            entry_id,
            vendor,
            account: tab.account.clone(),
            rows,
            credits,
        })
    }
}

/// The metric rows one refresh checks, each named by the window it measures.
///
/// Grouped sub-rows are skipped (see [`RefreshInput::from_tab`]). A label is
/// normally unique within an entry, but Antigravity and MiniMax lay a
/// `Session` and a `Weekly` heading over the same pool labels, so "Gemini"
/// named two windows. Sharing one dedupe key, the row under the re-arm band
/// cleared the record its namesake over the threshold had just written, and
/// the same notification fired again on every refresh. Metrics under a heading
/// always include it in their name ("Weekly · Gemini"), even if no other row
/// currently has the same label: a missing sibling must not change a window's
/// identity. Metrics without a heading keep their bare names.
fn metric_rows(
    sections: impl IntoIterator<Item = crate::tui::panels::SectionProjection>,
) -> Vec<MetricRow> {
    use crate::tui::panels::Section;

    // A heading is a text row with no value; it covers the metrics below it
    // until any other row except a spacer.
    let mut heading: Option<String> = None;
    let mut rows = Vec::new();
    for projected in sections {
        if projected.group.is_some() {
            continue;
        }
        match projected.section {
            Section::Text { label, value } if value.is_empty() => heading = Some(label),
            Section::Metric { label, pct, .. } => {
                let window = match &heading {
                    Some(heading) => format!("{heading} · {label}"),
                    None => label,
                };
                rows.push(MetricRow {
                    window,
                    percent: pct,
                    reset_at: projected.reset_at,
                    regen: projected.regen,
                });
            }
            Section::Spacer => {}
            _ => heading = None,
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use tempfile::TempDir;

    fn at(day: u32, hour: u32, min: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 9, day, hour, min, 0).unwrap()
    }

    fn row(window: &str, percent: u16, reset_at: Option<DateTime<Utc>>) -> MetricRow {
        MetricRow {
            window: window.to_string(),
            percent,
            reset_at,
            regen: None,
        }
    }

    fn input(rows: Vec<MetricRow>) -> RefreshInput {
        RefreshInput {
            entry_id: "anthropic@gmail".into(),
            vendor: "Claude".into(),
            account: Some("gmail".into()),
            rows,
            credits: Vec::new(),
        }
    }

    /// Sink that records deliveries instead of spawning anything.
    #[derive(Default)]
    struct RecorderSink {
        delivered: Vec<Notification>,
    }

    impl NotifySink for RecorderSink {
        fn deliver(&mut self, notification: &Notification) {
            self.delivered.push(notification.clone());
        }
    }

    fn state_path() -> (TempDir, PathBuf) {
        crate::cache::closed_temp_file("notifications.json", None)
    }

    // — Decision: threshold crossing ————————————————

    #[test]
    fn crossing_at_exactly_the_threshold_fires_normal() {
        let mut state = NotifyState::default();
        let now = at(23, 12, 0);
        let reset = at(24, 12, 0);
        let fired = decide(
            &input(vec![row("Session (5h)", 97, Some(reset))]),
            97,
            &mut state,
            now,
        );
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].urgency, Urgency::Normal);
        assert_eq!(fired[0].key, "anthropic@gmail::Session (5h)");
        assert_eq!(fired[0].title, "Claude · gmail — Session (5h) at 97%");
        // Sep 23 12:00 → Sep 24 12:00 is exactly one day: "1d 0h", with the
        // reset's local clock time beside it (rendered by the shared helper,
        // so the assertion holds on any machine timezone).
        assert_eq!(
            fired[0].body,
            format!(
                "97% of the Session (5h) used · resets 1d 0h ({})",
                format::local_time_hm(reset)
            )
        );
    }

    #[test]
    fn below_the_threshold_fires_nothing() {
        let mut state = NotifyState::default();
        let fired = decide(
            &input(vec![row("Session (5h)", 96, None)]),
            97,
            &mut state,
            at(23, 12, 0),
        );
        assert!(fired.is_empty());
        assert!(state.entries.is_empty());
    }

    #[test]
    fn exhausted_windows_fire_critical() {
        let mut state = NotifyState::default();
        let fired = decide(
            &input(vec![row("Weekly (7d)", 100, None)]),
            97,
            &mut state,
            at(23, 12, 0),
        );
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].urgency, Urgency::Critical);
        assert_eq!(fired[0].title, "Claude · gmail — Weekly (7d) at 100%");
    }

    #[test]
    fn the_same_crossing_never_fires_twice() {
        let mut state = NotifyState::default();
        let high = input(vec![row("Weekly (7d)", 98, Some(at(30, 0, 0)))]);
        let now = at(23, 12, 0);
        assert_eq!(decide(&high, 97, &mut state, now).len(), 1);
        assert_eq!(decide(&high, 97, &mut state, now).len(), 0);
        assert_eq!(decide(&high, 97, &mut state, now).len(), 0);
    }

    // — Decision: hysteresis re-arm ——————————————————

    #[test]
    fn hysteresis_rearms_only_below_threshold_minus_seven() {
        let mut state = NotifyState::default();
        let now = at(23, 12, 0);
        let fires_at = |pct: u16, state: &mut NotifyState| {
            let case = input(vec![row("Weekly (7d)", pct, None)]);
            decide(&case, 97, state, now).len()
        };

        assert_eq!(fires_at(97, &mut state), 1, "first crossing fires");
        assert_eq!(fires_at(96, &mut state), 0, "hovering does not re-fire");
        // 90 == threshold - 7: still inside the band, still armed-out.
        assert_eq!(fires_at(90, &mut state), 0);
        assert!(state.is_notified("anthropic@gmail::Weekly (7d)"));
        // Below the band: the mark is dropped…
        assert_eq!(fires_at(89, &mut state), 0);
        assert!(!state.is_notified("anthropic@gmail::Weekly (7d)"));
        // …so the next crossing is a new crossing.
        assert_eq!(fires_at(97, &mut state), 1, "re-armed crossing fires");
    }

    #[test]
    fn a_jittered_reset_instant_is_the_same_window() {
        // Observed live on Anthropic's five-hour window: two fetches four
        // minutes apart reported the same window's reset 0.70s apart, and the
        // strict comparison re-armed the key and re-notified on refresh with
        // nothing changed.
        let mut state = NotifyState::default();
        let now = at(23, 12, 0);
        let reset = at(23, 17, 0);
        let first = input(vec![row("Session (5h)", 100, Some(reset))]);
        assert_eq!(decide(&first, 97, &mut state, now).len(), 1);

        for drift in [
            chrono::Duration::milliseconds(488),
            chrono::Duration::milliseconds(700),
            chrono::Duration::seconds(59),
        ] {
            let jittered = input(vec![row("Session (5h)", 100, Some(reset + drift))]);
            assert_eq!(
                decide(&jittered, 97, &mut state, now).len(),
                0,
                "{drift:?} later is the same window"
            );
        }

        // A window that really rolled over moves the instant by its length.
        let next_window = input(vec![row(
            "Session (5h)",
            100,
            Some(reset + chrono::Duration::hours(5)),
        )]);
        assert_eq!(decide(&next_window, 97, &mut state, now).len(), 1);
    }

    #[test]
    fn a_sliding_reset_does_not_accumulate_into_a_new_window() {
        let mut state = NotifyState::default();
        let start = at(23, 12, 0);
        let mut alerts = Vec::new();
        for minute in (0..=120).step_by(5) {
            let now = start + chrono::Duration::minutes(minute);
            let reset = now + chrono::Duration::hours(5);
            let fresh = input(vec![row("Rolling", 99, Some(reset))]);
            if !decide(&fresh, 97, &mut state, now).is_empty() {
                alerts.push(minute);
            }
        }
        assert_eq!(alerts, [0]);
        assert_eq!(state.entries["anthropic@gmail::Rolling"].notified_at, start);

        // Time spent just below the threshold still belongs to this crossing.
        for (minute, pct) in [(180, 96), (240, 99)] {
            let now = start + chrono::Duration::minutes(minute);
            let reset = now + chrono::Duration::hours(5);
            let fresh = input(vec![row("Rolling", pct, Some(reset))]);
            assert!(decide(&fresh, 97, &mut state, now).is_empty());
        }

        let later = start + chrono::Duration::hours(7);
        let next = input(vec![row(
            "Rolling",
            99,
            Some(later + chrono::Duration::hours(5)),
        )]);
        assert_eq!(decide(&next, 97, &mut state, later).len(), 1);
    }

    #[test]
    fn a_later_reset_rearms_the_key() {
        let mut state = NotifyState::default();
        let now = at(23, 12, 0);
        let first = input(vec![row("Session (5h)", 98, Some(at(23, 17, 0)))]);
        assert_eq!(decide(&first, 97, &mut state, now).len(), 1);

        // Same reset, still above the threshold: no re-fire.
        assert_eq!(decide(&first, 97, &mut state, now).len(), 0);
        // Earlier or absent resets are not new windows.
        let earlier = input(vec![row("Session (5h)", 98, Some(at(23, 16, 0)))]);
        assert_eq!(decide(&earlier, 97, &mut state, now).len(), 0);
        let absent = input(vec![row("Session (5h)", 98, None)]);
        assert_eq!(decide(&absent, 97, &mut state, now).len(), 0);
        // A later reset is a new window: fires again.
        let next_window = input(vec![row("Session (5h)", 98, Some(at(24, 2, 0)))]);
        assert_eq!(decide(&next_window, 97, &mut state, now).len(), 1);
    }

    #[test]
    fn a_new_window_rearms_before_the_next_reading_loses_its_reset() {
        let mut state = NotifyState::default();
        let mut check = |hour, pct, reset| {
            let usage = input(vec![row("Session (5h)", pct, reset)]);
            decide(&usage, 97, &mut state, at(23, hour, 0)).len()
        };
        assert_eq!(check(16, 98, Some(at(23, 17, 0))), 1);
        // The new window is still in the hysteresis band. Its next reading
        // crosses the threshold but no longer supplies a reset timestamp.
        assert_eq!(check(18, 96, Some(at(23, 22, 0))), 0);
        assert_eq!(check(19, 100, None), 1);
        assert_eq!(check(20, 100, None), 0);
    }

    #[test]
    fn a_reset_appearing_where_none_was_reported_rearms() {
        let mut state = NotifyState::default();
        let now = at(23, 12, 0);
        let without = input(vec![row("Weekly quota", 99, None)]);
        assert_eq!(decide(&without, 97, &mut state, now).len(), 1);
        assert_eq!(decide(&without, 97, &mut state, now).len(), 0);
        let with = input(vec![row("Weekly quota", 99, Some(at(30, 0, 0)))]);
        assert_eq!(
            decide(&with, 97, &mut state, now).len(),
            1,
            "the vendor starting to report a reset is a new window"
        );
    }

    #[test]
    fn a_refill_tick_is_not_a_new_window() {
        // Synthetic's weekly budget refills about 2% every 202 minutes. Each
        // tick moves the reported instant past the tolerance without opening
        // a new window, so a budget held at its cap must not notify per tick.
        let mut state = NotifyState::default();
        let now = at(23, 12, 0);
        let tick = chrono::Duration::minutes(202);
        let refilling = |percent: u16, reset_at: DateTime<Utc>| {
            let mut metric = row("Weekly credits", percent, Some(reset_at));
            metric.regen = Some("2%".into());
            input(vec![metric])
        };
        let next = at(23, 15, 22);

        let exhausted = refilling(100, next);
        assert_eq!(decide(&exhausted, 97, &mut state, now).len(), 1);
        // The tick restored 2% and moved the instant 202 minutes later.
        let refilled = refilling(98, next + tick);
        assert_eq!(decide(&refilled, 97, &mut state, now).len(), 0);
        let hovering = refilling(97, next + tick * 2);
        assert_eq!(decide(&hovering, 97, &mut state, now).len(), 0);

        // Below the band it re-arms like any other window.
        let dropped = refilling(89, next + tick * 6);
        assert_eq!(decide(&dropped, 97, &mut state, now).len(), 0);
        let crossed = refilling(97, next + tick * 7);
        assert_eq!(decide(&crossed, 97, &mut state, now).len(), 1);
    }

    #[test]
    fn low_thresholds_rearm_when_usage_falls_to_zero() {
        let now = at(23, 12, 0);
        for threshold in [1u8, 5, 7] {
            let mut state = NotifyState::default();
            let fired: Vec<usize> = [threshold as u16, 0, threshold as u16]
                .into_iter()
                .map(|pct| {
                    let case = input(vec![row("Weekly (7d)", pct, None)]);
                    decide(&case, threshold, &mut state, now).len()
                })
                .collect();
            assert_eq!(fired, [1, 0, 1], "threshold {threshold}");
        }
    }

    #[test]
    fn a_low_threshold_does_not_rearm_while_usage_is_above_zero() {
        let mut state = NotifyState::default();
        let now = at(23, 12, 0);
        for (pct, expected) in [(5u16, 1), (1, 0), (5, 0), (0, 0), (5, 1)] {
            let case = input(vec![row("Weekly (7d)", pct, None)]);
            assert_eq!(decide(&case, 5, &mut state, now).len(), expected, "{pct}%");
        }
    }

    #[test]
    fn a_refilling_row_at_a_low_threshold_rearms_on_zero() {
        let mut state = NotifyState::default();
        let now = at(23, 12, 0);
        let tick = chrono::Duration::minutes(202);
        let refilling = |percent: u16, n: i32| {
            let mut metric = row("Weekly credits", percent, Some(at(23, 15, 22) + tick * n));
            metric.regen = Some("2%".into());
            input(vec![metric])
        };
        assert_eq!(decide(&refilling(5, 0), 5, &mut state, now).len(), 1);
        // The moving instant alone does not re-arm a refilling row.
        assert_eq!(decide(&refilling(5, 1), 5, &mut state, now).len(), 0);
        assert_eq!(decide(&refilling(0, 2), 5, &mut state, now).len(), 0);
        assert_eq!(decide(&refilling(5, 3), 5, &mut state, now).len(), 1);
    }

    // — Decision: copy ——————————————————————————————

    #[test]
    fn absent_reset_at_omits_the_eta_from_the_body() {
        let mut state = NotifyState::default();
        let fired = decide(
            &input(vec![row("Weekly (7d)", 97, None)]),
            97,
            &mut state,
            at(23, 12, 0),
        );
        assert_eq!(fired[0].body, "97% of the Weekly (7d) used");
        assert!(!fired[0].body.contains("resets"));
    }

    #[test]
    fn account_label_is_omitted_from_the_title_when_absent() {
        let mut state = NotifyState::default();
        let mut plain = input(vec![row("Weekly (7d)", 97, None)]);
        plain.entry_id = "zai".into();
        plain.vendor = "Z.AI".into();
        plain.account = None;
        let fired = decide(&plain, 97, &mut state, at(23, 12, 0));
        assert_eq!(fired[0].title, "Z.AI — Weekly (7d) at 97%");
    }

    #[test]
    fn untrusted_labels_are_sanitized_at_the_subprocess_boundary() {
        let mut state = NotifyState::default();
        let mut hostile = input(vec![row("W\u{1b}[31m", 97, None)]);
        hostile.account = Some("gmail\n\u{202E}evil".into());
        let fired = decide(&hostile, 97, &mut state, at(23, 12, 0));
        assert!(
            !fired[0].title.chars().any(|c| c.is_control()),
            "{}",
            fired[0].title
        );
        assert!(!fired[0].title.contains('\u{202E}'), "{}", fired[0].title);
        assert!(!fired[0].body.contains('\u{1B}'), "{}", fired[0].body);
    }

    // — Decision: banked credits ————————————————————

    #[test]
    fn banked_credit_fires_only_inside_the_48h_window() {
        let now = at(23, 12, 0);
        for (offset_secs, expected) in [(47 * 3600, 1), (48 * 3600, 1), (48 * 3600 + 1, 0), (-1, 0)]
        {
            let mut state = NotifyState::default();
            let case = RefreshInput {
                credits: vec![CreditExpiry {
                    title: Some("Full reset".into()),
                    expires_at: now + chrono::Duration::seconds(offset_secs),
                }],
                ..input(Vec::new())
            };
            let fired = decide(&case, 97, &mut state, now);
            assert_eq!(fired.len(), expected, "offset {offset_secs}s");
        }
    }

    #[test]
    fn banked_credit_title_and_body_name_the_expiry() {
        let now = at(23, 12, 0);
        let mut state = NotifyState::default();
        let case = RefreshInput {
            credits: vec![CreditExpiry {
                title: Some("Full reset (Weekly + 5 hr)".into()),
                expires_at: now + chrono::Duration::hours(3),
            }],
            ..input(Vec::new())
        };
        let fired = decide(&case, 97, &mut state, now);
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].urgency, Urgency::Normal);
        assert!(
            fired[0]
                .title
                .starts_with("Claude · gmail — reset credit expires "),
            "{}",
            fired[0].title
        );
        assert!(
            fired[0]
                .body
                .starts_with("Full reset (Weekly + 5 hr) — redeem within 3h"),
            "{}",
            fired[0].body
        );
    }

    #[test]
    fn banked_credit_dedupes_on_the_expiry_instant() {
        let now = at(23, 12, 0);
        let mut state = NotifyState::default();
        let expiry = now + chrono::Duration::hours(10);
        let case = RefreshInput {
            credits: vec![CreditExpiry {
                title: None,
                expires_at: expiry,
            }],
            ..input(Vec::new())
        };
        assert_eq!(decide(&case, 97, &mut state, now).len(), 1);
        assert_eq!(
            decide(&case, 97, &mut state, now).len(),
            0,
            "same expiry is one notification"
        );
        assert!(
            state
                .entries
                .keys()
                .all(|key| key.starts_with("anthropic@gmail::credit::")),
            "{:?}",
            state.entries.keys().collect::<Vec<_>>()
        );
        // A different expiry instant is a different credit.
        let later = RefreshInput {
            credits: vec![CreditExpiry {
                title: None,
                expires_at: now + chrono::Duration::hours(20),
            }],
            ..input(Vec::new())
        };
        assert_eq!(decide(&later, 97, &mut state, now).len(), 1);
    }

    #[test]
    fn credit_expiry_alerts_identify_each_named_account() {
        use crate::tui::app::{ReadyTab, TabId, TabState};
        use crate::usage::{
            OpenAiSnapshot, OpenAiSource, ResetCredit, ResetCredits, VendorSnapshot,
        };

        let now = at(23, 12, 0);
        let expiry = now + chrono::Duration::hours(3);
        let ready = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Openai(OpenAiSnapshot {
                plan: "ChatGPT Pro".into(),
                session: None,
                weekly: None,
                code_review: None,
                individual_limit: None,
                additional_limits: Vec::new(),
                unavailable_models: Vec::new(),
                credits: None,
                reset_credits: Some(ResetCredits {
                    available: 1,
                    credits: vec![ResetCredit {
                        title: Some("Full reset".into()),
                        expires_at: Some(expiry),
                    }],
                }),
                source: OpenAiSource::CodexOauth,
            }),
            stale: false,
            last_error: None,
            fetched_at: Some(now),
            display: Default::default(),
        }));
        let mut state = NotifyState::default();
        for account in [Some("personal"), Some("work"), None] {
            let tab = account.map_or_else(
                || TabId::vendor(crate::vendor::VendorId::Openai),
                |label| TabId::account_for(crate::vendor::VendorId::Openai, label),
            );
            let input = RefreshInput::from_tab(&tab, &ready, now).unwrap();
            let fired = decide(&input, 97, &mut state, now);
            assert_eq!(fired.len(), 1);
            let who = account.map_or(input.vendor.clone(), |label| {
                format!("{} · {label}", input.vendor)
            });
            assert_eq!(
                fired[0].title,
                format!(
                    "{who} — reset credit expires {}",
                    format::local_date_hm(expiry)
                )
            );
            assert!(fired[0].body.starts_with("Full reset — redeem within 3h"));
            assert_eq!(fired[0].urgency, Urgency::Normal);
            assert!(
                fired[0]
                    .key
                    .starts_with(&format!("{}::credit::", input.entry_id))
            );
            assert!(decide(&input, 97, &mut state, now).is_empty());
        }
    }

    // — State persistence ———————————————————————————

    #[test]
    fn state_round_trips_through_disk_and_tolerates_corruption() {
        let (dir, path) = state_path();
        let mut state = NotifyState::default();
        state.entries.insert(
            "anthropic::Weekly (7d)".into(),
            KeyRecord {
                notified_at: at(23, 12, 0),
                reset_at_snapshot: Some(at(30, 0, 0)),
            },
        );
        state.write_to(&path).unwrap();
        assert_eq!(NotifyState::read_from(&path), state);

        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(NotifyState::read_from(&path), NotifyState::default());
        drop(dir);
    }

    #[test]
    #[cfg(unix)]
    fn state_file_is_mode_0600() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, path) = state_path();
        NotifyState::default().write_to(&path).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        drop(dir);
    }

    #[test]
    fn rearm_survives_a_simulated_restart() {
        let (dir, path) = state_path();
        let now = at(23, 12, 0);
        let mut state = NotifyState::read_from(&path);

        let high = input(vec![row("Weekly (7d)", 97, None)]);
        let low = input(vec![row("Weekly (7d)", 89, None)]);
        assert_eq!(decide(&high, 97, &mut state, now).len(), 1);
        state.write_to(&path).unwrap();

        // New process: same crossing persists.
        let mut state = NotifyState::read_from(&path);
        assert_eq!(decide(&high, 97, &mut state, now).len(), 0);

        // New process: usage drops below the band, mark cleared and written.
        decide(&low, 97, &mut state, now);
        state.write_to(&path).unwrap();

        // New process: the crossing fires again.
        let mut state = NotifyState::read_from(&path);
        assert_eq!(decide(&high, 97, &mut state, now).len(), 1);
        drop(dir);
    }

    #[test]
    fn anthropic_api_daily_notification_keys_migrate_without_refiring() {
        let (dir, path) = state_path();
        let old = at(17, 9, 0);
        let newest = at(18, 9, 0);
        let mut state = NotifyState::default();
        for (label, notified_at) in [
            ("Month to date (through Sep 17)", old),
            ("Month to date (through Sep 18)", newest),
            ("Completed daily buckets this month", old),
        ] {
            state.entries.insert(
                format!("anthropic_api::{label}"),
                KeyRecord {
                    notified_at,
                    reset_at_snapshot: None,
                },
            );
        }
        state.write_to(&path).unwrap();
        let input = RefreshInput {
            entry_id: "anthropic_api".into(),
            vendor: "Anthropic API".into(),
            account: None,
            rows: vec![row("Spend (mo)", 98, None)],
            credits: Vec::new(),
        };
        let mut sink = RecorderSink::default();
        run_at(
            &input,
            97,
            &path,
            Duration::from_secs(2),
            &mut sink,
            at(19, 9, 0),
        );

        assert!(
            sink.delivered.is_empty(),
            "the existing crossing remains notified"
        );
        let migrated = NotifyState::read_from(&path);
        assert_eq!(migrated.entries.len(), 1);
        assert_eq!(
            migrated.entries["anthropic_api::Spend (mo)"].notified_at,
            newest
        );
        assert!(
            migrated
                .entries
                .keys()
                .all(|key| !key.contains("Month to date") && !key.contains("Completed daily"))
        );
        drop(dir);
    }

    #[test]
    fn an_existing_stable_anthropic_api_notification_record_wins_migration() {
        let stable_at = at(16, 9, 0);
        let mut state = NotifyState::default();
        for (label, notified_at) in [
            ("Spend (mo)", stable_at),
            ("Month to date (through Sep 18)", at(18, 9, 0)),
        ] {
            state.entries.insert(
                format!("anthropic_api@work::{label}"),
                KeyRecord {
                    notified_at,
                    reset_at_snapshot: None,
                },
            );
        }
        let input = RefreshInput {
            entry_id: "anthropic_api@work".into(),
            vendor: "Anthropic API".into(),
            account: Some("work".into()),
            rows: Vec::new(),
            credits: Vec::new(),
        };
        assert!(decide(&input, 97, &mut state, at(19, 9, 0)).is_empty());
        assert_eq!(state.entries.len(), 1);
        assert_eq!(
            state.entries["anthropic_api@work::Spend (mo)"].notified_at,
            stable_at
        );
    }

    // — Orchestration ————————————————————————————————

    #[test]
    fn run_at_persists_marks_and_delivers_through_the_sink() {
        let (dir, path) = state_path();
        let mut sink = RecorderSink::default();
        let input = input(vec![row("Weekly (7d)", 97, None)]);
        run_at(
            &input,
            97,
            &path,
            Duration::from_secs(2),
            &mut sink,
            at(23, 12, 0),
        );
        assert_eq!(sink.delivered.len(), 1);

        // Second run with a fresh sink: marked, nothing delivered.
        let mut second = RecorderSink::default();
        run_at(
            &input,
            97,
            &path,
            Duration::from_secs(2),
            &mut second,
            at(23, 12, 0),
        );
        assert!(second.delivered.is_empty());
        assert!(path.exists());
        drop(dir);
    }

    #[test]
    fn lock_contention_skips_notifying_entirely() {
        let (dir, path) = state_path();
        let lock_path = path.with_file_name(".notifications.lock");
        let _held = crate::cache::acquire_lock(&lock_path, Duration::from_secs(5)).unwrap();

        let mut sink = RecorderSink::default();
        let input = input(vec![row("Weekly (7d)", 100, None)]);
        run_at(
            &input,
            97,
            &path,
            Duration::from_millis(100),
            &mut sink,
            at(23, 12, 0),
        );
        assert!(
            sink.delivered.is_empty(),
            "a missed notification beats a double one"
        );
        assert!(!path.exists(), "no state without the lock");
        drop(dir);
    }

    #[test]
    fn an_unwritable_state_file_skips_delivery_rather_than_repeating() {
        let dir = tempfile::TempDir::new().unwrap();
        // A directory where the state file should be makes the atomic write
        // fail: persisting the mark is a precondition of delivering.
        let state_path = dir.path().join("notifications.json");
        std::fs::create_dir(&state_path).unwrap();
        let mut sink = RecorderSink::default();
        let input = input(vec![row("Weekly (7d)", 97, None)]);
        run_at(
            &input,
            97,
            &state_path,
            Duration::from_secs(2),
            &mut sink,
            at(23, 12, 0),
        );
        assert!(sink.delivered.is_empty());
    }

    /// A 100% toast asks for the 30s Omarchy honours once it stops treating
    /// critical urgency as immortal; a normal one leaves the timeout to the
    /// daemon, which is where Omarchy's own 8s default lives.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_critical_toast_asks_for_a_timeout_and_a_normal_one_does_not() {
        let sink = NotifySendSink::new();
        let toast = |urgency| Notification {
            title: "Claude — Session (5h) at 100%".to_string(),
            body: "resets in 2h".to_string(),
            urgency,
            key: "anthropic::Session (5h)".to_string(),
        };
        let critical_toast = toast(Urgency::Critical);

        let critical = sink.argv(&critical_toast);
        assert!(
            critical
                .windows(2)
                .any(|pair| pair[0] == "-t" && pair[1] == "30000"),
            "a critical toast asks for the cap: {critical:?}"
        );

        let normal = sink.argv(&toast(Urgency::Normal));
        assert!(
            !normal.iter().any(|arg| arg == "-t"),
            "a normal toast leaves the timeout to the daemon: {normal:?}"
        );

        // `notify-send` reads the trailing positionals as title and body, so
        // the switch this test is about must not land after them.
        let tail = &critical[critical.len() - 2..];
        assert_eq!(tail[0], critical_toast.title);
        assert_eq!(tail[1], critical_toast.body);
    }

    /// The guard test for the whole feature: a notifier that cannot even be
    /// spawned must not make the check error, panic, or skip the state
    /// bookkeeping. `run_at` has no failure channel at all — this pins that.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_missing_notifier_binary_is_a_silent_no_op() {
        let (dir, path) = state_path();
        let mut sink = NotifySendSink::with_program("/nonexistent/notify-send");
        let input = input(vec![row("Weekly (7d)", 97, None)]);
        run_at(
            &input,
            97,
            &path,
            Duration::from_secs(2),
            &mut sink,
            at(23, 12, 0),
        );
        assert!(
            path.exists(),
            "state bookkeeping is independent of delivery"
        );
        assert!(
            NotifyState::read_from(&path).is_notified("anthropic@gmail::Weekly (7d)"),
            "the crossing is marked even though nothing was delivered"
        );
        drop(dir);
    }

    #[test]
    fn noop_sink_records_nothing_and_never_fails() {
        let (dir, path) = state_path();
        let mut sink = NoopSink;
        let input = input(vec![row("Weekly (7d)", 97, None)]);
        run_at(
            &input,
            97,
            &path,
            Duration::from_secs(2),
            &mut sink,
            at(23, 12, 0),
        );
        assert!(path.exists());
        drop(dir);
    }

    // — Projection from the shared assembly ——————————

    #[test]
    fn from_tab_projects_rows_account_and_credits() {
        use crate::tui::app::{ReadyTab, TabId, TabState};
        use crate::usage::{
            AnthropicSnapshot, ResetCredit, ResetCredits, UsageWindow, VendorSnapshot,
        };

        let reset = at(24, 2, 0);
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Anthropic(AnthropicSnapshot {
                plan: "Claude Max 20x".into(),
                session: Some(UsageWindow {
                    utilization_pct: 98,
                    resets_at: Some(reset),
                    window_duration: chrono::Duration::hours(5),
                }),
                weekly: UsageWindow {
                    utilization_pct: 42,
                    resets_at: None,
                    window_duration: chrono::Duration::days(7),
                },
                sonnet: None,
                scoped: vec![],
                extra: None,
                // Claude banks resets too, and the expiry warning is the
                // whole point of carrying them: a grant the sidebar lists but
                // the notifier ignores is a half-delivered feature.
                reset_credits: ResetCredits {
                    available: 1,
                    credits: vec![ResetCredit {
                        title: Some("Opus 5.5 launch reset".into()),
                        expires_at: Some(at(25, 0, 0)),
                    }],
                },
                cloud_credits: None,
                usage_credits: None,
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));

        let tab = TabId::account("gmail");
        let projected =
            RefreshInput::from_tab(&tab, &state, at(23, 12, 0)).expect("ready tab projects");
        assert_eq!(projected.entry_id, "anthropic@gmail");
        assert_eq!(projected.vendor, "Claude");
        assert_eq!(projected.account.as_deref(), Some("gmail"));
        assert_eq!(
            projected.rows,
            vec![
                row("Session (5h)", 98, Some(reset)),
                row("Weekly (7d)", 42, None),
            ]
        );
        assert_eq!(
            projected.credits,
            vec![CreditExpiry {
                title: Some("Opus 5.5 launch reset".into()),
                expires_at: at(25, 0, 0),
            }]
        );

        // A Codex snapshot carries its banked credits through.
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Openai(crate::usage::OpenAiSnapshot {
                plan: "ChatGPT Pro".into(),
                session: None,
                weekly: None,
                code_review: None,
                individual_limit: None,
                additional_limits: Vec::new(),
                unavailable_models: Vec::new(),
                credits: None,
                reset_credits: Some(ResetCredits {
                    available: 2,
                    credits: vec![ResetCredit {
                        title: Some("Full reset".into()),
                        expires_at: Some(at(25, 0, 0)),
                    }],
                }),
                source: crate::usage::OpenAiSource::CodexOauth,
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = RefreshInput::from_tab(
            &TabId::vendor(crate::vendor::VendorId::Openai),
            &state,
            at(23, 12, 0),
        )
        .expect("ready tab projects");
        assert_eq!(projected.entry_id, "openai");
        assert_eq!(
            projected.credits,
            vec![CreditExpiry {
                title: Some("Full reset".into()),
                expires_at: at(25, 0, 0),
            }]
        );
    }

    #[test]
    fn synthetic_notifications_describe_the_partial_refill() {
        use crate::tui::app::{ReadyTab, TabId, TabState};
        use crate::usage::{SyntheticSnapshot, UsageWindow, VendorSnapshot, WeeklyCredits};

        let now = at(23, 12, 0);
        let reset = at(23, 15, 0);
        let tab = TabId::vendor(crate::vendor::VendorId::Synthetic);
        for (credits, next_regen_percent, amount) in [
            (None, Some(2.0), "2%"),
            (
                Some(WeeklyCredits {
                    used: 30.0,
                    max: 30.0,
                    next_regen: 0.6,
                }),
                None,
                "0.60 credits",
            ),
        ] {
            for percent in [97, 100] {
                let state = TabState::Ready(Box::new(ReadyTab {
                    snapshot: VendorSnapshot::Synthetic(SyntheticSnapshot {
                        plan: None,
                        weekly: UsageWindow {
                            utilization_pct: percent,
                            resets_at: Some(reset),
                            window_duration: chrono::Duration::zero(),
                        },
                        credits: credits.clone(),
                        next_regen_percent,
                        utilization_precise: f64::from(percent),
                    }),
                    stale: false,
                    last_error: None,
                    fetched_at: Some(now),
                    display: Default::default(),
                }));
                let input = RefreshInput::from_tab(&tab, &state, now).unwrap();
                let mut notify_state = NotifyState::default();
                let fired = decide(&input, 97, &mut notify_state, now);

                assert_eq!(fired.len(), 1);
                assert_eq!(fired[0].key, "synthetic::Weekly credits");
                assert_eq!(
                    fired[0].body,
                    format!(
                        "{percent}% of the Weekly credits used · regenerates {amount} in 3h 00m ({})",
                        format::local_time_hm(reset)
                    )
                );
                assert_eq!(
                    fired[0].urgency,
                    if percent == 100 {
                        Urgency::Critical
                    } else {
                        Urgency::Normal
                    }
                );
                assert!(decide(&input, 97, &mut notify_state, now).is_empty());
            }
        }
    }

    #[test]
    fn a_refill_due_now_has_no_future_countdown() {
        let now = at(23, 12, 0);
        let mut refill = row("Weekly credits", 100, Some(now));
        refill.regen = Some("2%".into());
        let fired = decide(&input(vec![refill]), 97, &mut NotifyState::default(), now);
        assert_eq!(
            fired[0].body,
            format!(
                "100% of the Weekly credits used · regenerates 2% now ({})",
                format::local_time_hm(now)
            )
        );
    }

    #[test]
    fn from_tab_skips_grouped_slices_and_unavailable_credits() {
        use crate::tui::app::{ReadyTab, TabId, TabState};
        use crate::usage::{
            ResetCredit, ResetCredits, SuperGrokPeriod, SuperGrokProduct, SuperGrokSnapshot,
            VendorSnapshot,
        };

        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::SuperGrok(SuperGrokSnapshot {
                plan: "SuperGrok Heavy".into(),
                account: "scope".into(),
                weekly_pct: 97,
                period: SuperGrokPeriod::Weekly,
                reset_at: Some(at(26, 0, 0)),
                prepaid_balance: None,
                on_demand_used_cents: None,
                on_demand_cap_cents: None,
                // available == 0: the report would not surface these either.
                reset_credits: ResetCredits {
                    available: 0,
                    credits: vec![ResetCredit {
                        title: None,
                        expires_at: Some(at(25, 0, 0)),
                    }],
                },
                products: vec![SuperGrokProduct {
                    label: "Grok Build".into(),
                    percent: 94,
                }],
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = RefreshInput::from_tab(
            &TabId::vendor(crate::vendor::VendorId::Supergrok),
            &state,
            at(23, 12, 0),
        )
        .expect("ready tab projects");
        // Only the overall meter — the grouped Grok Build slice shares its
        // window and must not raise a second notification.
        assert_eq!(projected.rows.len(), 1, "{:?}", projected.rows);
        assert!(projected.credits.is_empty());
    }

    fn antigravity_ready(
        session: i32,
        third_party_session: i32,
        weekly: i32,
        third_party_weekly: i32,
    ) -> crate::tui::app::TabState {
        use crate::tui::app::{ReadyTab, TabState};
        use crate::usage::{AntigravitySnapshot, AntigravitySource, UsageWindow, VendorSnapshot};

        let window = |pct: i32, resets_at: DateTime<Utc>, hours: i64| {
            Some(UsageWindow {
                utilization_pct: pct,
                resets_at: Some(resets_at),
                window_duration: chrono::Duration::hours(hours),
            })
        };
        TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Antigravity(AntigravitySnapshot {
                plan: "Google AI Pro".into(),
                account: "acct:test".into(),
                source: AntigravitySource::Local,
                session: window(session, at(24, 2, 21), 5),
                weekly: window(weekly, at(26, 1, 34), 168),
                third_party_session: window(third_party_session, at(24, 2, 19), 5),
                third_party_weekly: window(third_party_weekly, at(30, 19, 19), 168),
                model_pools: Vec::new(),
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }))
    }

    /// Antigravity lays "Session" and "Weekly" headings over the same two
    /// pool labels; each window needs its own name, or the four rows share
    /// two dedupe keys.
    #[test]
    fn from_tab_names_repeated_labels_by_their_heading() {
        use crate::tui::app::TabId;

        let projected = RefreshInput::from_tab(
            &TabId::vendor(crate::vendor::VendorId::Antigravity),
            &antigravity_ready(3, 100, 98, 56),
            at(23, 22, 0),
        )
        .expect("ready tab projects");
        let windows: Vec<_> = projected
            .rows
            .iter()
            .map(|row| row.window.as_str())
            .collect();
        assert_eq!(
            windows,
            [
                "Session · Gemini",
                "Session · Third-party models",
                "Weekly · Gemini",
                "Weekly · Third-party models",
            ]
        );
    }

    /// The reported bug: a weekly Gemini window at 98% beside a session one at
    /// 3%, and a session Claude window at 100% beside a weekly one at 56%. Under
    /// one key per label, the low twin cleared the record its high twin had
    /// just written, so both notifications fired again on every refresh.
    #[test]
    fn a_window_whose_label_repeats_notifies_once() {
        use crate::tui::app::TabId;

        let tab = TabId::vendor(crate::vendor::VendorId::Antigravity);
        let state = antigravity_ready(3, 100, 98, 56);
        let mut notify_state = NotifyState::default();
        let fired: Vec<Vec<String>> = (0..4)
            .map(|refresh| {
                let now = at(23, 22, 0) + chrono::Duration::minutes(5 * refresh);
                let input = RefreshInput::from_tab(&tab, &state, now).expect("ready tab projects");
                decide(&input, 97, &mut notify_state, now)
                    .into_iter()
                    .map(|notification| notification.title)
                    .collect()
            })
            .collect();
        assert_eq!(
            fired[0],
            [
                "Antigravity — Session · Third-party models at 100%",
                "Antigravity — Weekly · Gemini at 98%",
            ]
        );
        assert!(
            fired[1..].iter().all(Vec::is_empty),
            "later refreshes must stay quiet: {fired:?}"
        );
    }

    #[test]
    fn antigravity_pool_rename_does_not_replay_alerts() {
        use crate::tui::app::TabId;

        let now = at(23, 22, 0);
        let tab = TabId::vendor(crate::vendor::VendorId::Antigravity);
        let ready = antigravity_ready(0, 100, 0, 100);
        let current = RefreshInput::from_tab(&tab, &ready, now).expect("ready tab projects");
        let mut legacy = current.clone();
        for row in &mut legacy.rows {
            row.window = row.window.replace("Third-party models", "Claude & GPT OSS");
        }
        let mut state = NotifyState::default();
        assert_eq!(decide(&legacy, 97, &mut state, now).len(), 2);
        assert!(decide(&current, 97, &mut state, now).is_empty());
    }

    /// A window's identity must not depend on whether its sibling arrived.
    #[test]
    fn a_window_keeps_its_key_when_its_sibling_disappears_or_returns() {
        use crate::tui::app::{TabId, TabState};
        use crate::usage::VendorSnapshot;

        let tab = TabId::vendor(crate::vendor::VendorId::Antigravity);
        for starts_with_session in [false, true] {
            let mut notify_state = NotifyState::default();
            // The unchanged weekly quota fires only once, regardless of
            // which snapshot shape arrived first. A low reading while the
            // session is absent must also re-arm that same weekly key.
            let steps = [
                (starts_with_session, 98, 1),
                (!starts_with_session, 98, 0),
                (starts_with_session, 98, 0),
                (false, 20, 0),
                (true, 98, 1),
                (false, 98, 0),
            ];
            for (refresh, (has_session, weekly_pct, expected)) in steps.into_iter().enumerate() {
                let mut state = antigravity_ready(3, 10, weekly_pct, 56);
                let TabState::Ready(ready) = &mut state else {
                    unreachable!();
                };
                let VendorSnapshot::Antigravity(snapshot) = &mut ready.snapshot else {
                    unreachable!();
                };
                if !has_session {
                    snapshot.session = None;
                    snapshot.third_party_session = None;
                }
                let now = at(23, 22, 0) + chrono::Duration::minutes(5 * refresh as i64);
                let input = RefreshInput::from_tab(&tab, &state, now).expect("ready tab projects");
                let fired = decide(&input, 97, &mut notify_state, now);
                assert_eq!(
                    fired.len(),
                    expected,
                    "starts_with_session={starts_with_session}, refresh={refresh}: {fired:?}"
                );
                if let Some(notification) = fired.first() {
                    assert_eq!(notification.key, "antigravity::Weekly · Gemini");
                }
            }
        }
    }

    /// A window's identity must not depend on the day of the fetch either. An
    /// Anthropic API spend row named after its covered day got a new key every
    /// morning, so one crossing of the threshold notified again each day (#470).
    #[test]
    fn a_spend_over_the_threshold_notifies_once_as_the_covered_day_moves() {
        use crate::tui::app::{ReadyTab, TabId, TabState};
        use crate::usage::{AnthropicApiSnapshot, VendorSnapshot};

        let tab = TabId::vendor(crate::vendor::VendorId::AnthropicApi);
        let mut notify_state = NotifyState::default();
        let fired: Vec<usize> = (17..=19)
            .map(|day| {
                let state = TabState::Ready(Box::new(ReadyTab {
                    snapshot: VendorSnapshot::AnthropicApi(AnthropicApiSnapshot {
                        spent: 98.0,
                        limit: Some(100.0),
                        covered_through: chrono::NaiveDate::from_ymd_opt(2026, 9, day),
                    }),
                    stale: false,
                    last_error: None,
                    fetched_at: None,
                    display: Default::default(),
                }));
                let now = at(day + 1, 9, 0);
                let input = RefreshInput::from_tab(&tab, &state, now).expect("ready tab projects");
                decide(&input, 97, &mut notify_state, now).len()
            })
            .collect();
        assert_eq!(fired, [1, 0, 0]);
    }

    /// Heading context applies to unique labels too, survives spacers, and
    /// ends at a non-heading row. Unscoped metrics keep their bare names.
    #[test]
    fn metric_names_follow_heading_scope_even_for_unique_labels() {
        use crate::balance::MetricHeadline;
        use crate::pacing::PaceSeverity;
        use crate::tui::panels::{Section, SectionProjection};

        let projection = |section| SectionProjection {
            section,
            reset_at: None,
            window: None,
            group: None,
            model_pool: false,
            headline: MetricHeadline::Percent,
            used_cents: None,
            limit_cents: None,
            regen: None,
            percent_precise: None,
            reading: None,
        };
        let metric = |label: &str, pct| {
            projection(Section::Metric {
                label: label.into(),
                pct,
                severity: PaceSeverity::Low,
                value_label: format!("{pct}%"),
                footnote: String::new(),
            })
        };
        let heading = |label: &str| {
            projection(Section::Text {
                label: label.into(),
                value: String::new(),
            })
        };
        let rows = metric_rows([
            metric("Unscoped", 20),
            heading("Session"),
            projection(Section::Spacer),
            metric("General", 40),
            metric("Video", 10),
            projection(Section::Spacer),
            heading("Weekly"),
            metric("General", 60),
            projection(Section::Text {
                label: "Info".into(),
                value: "Details".into(),
            }),
            metric("Other", 30),
        ]);
        let windows: Vec<_> = rows.iter().map(|row| row.window.as_str()).collect();
        assert_eq!(
            windows,
            [
                "Unscoped",
                "Session · General",
                "Session · Video",
                "Weekly · General",
                "Other",
            ]
        );
    }

    #[test]
    fn from_tab_returns_none_for_unready_states() {
        use crate::tui::app::{TabId, TabState};
        assert!(
            RefreshInput::from_tab(
                &TabId::vendor(crate::vendor::VendorId::Zai),
                &TabState::Loading,
                at(23, 12, 0)
            )
            .is_none()
        );
        assert!(
            RefreshInput::from_tab(
                &TabId::vendor(crate::vendor::VendorId::Zai),
                &TabState::error("not signed in"),
                at(23, 12, 0)
            )
            .is_none()
        );
    }
}
