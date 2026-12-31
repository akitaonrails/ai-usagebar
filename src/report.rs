//! `ai-usagebar usage` — quota and time-to-reset for everything in the config,
//! in one pass.
//!
//! The widget answers "how is *this* vendor doing" one process at a time, which
//! is what a status bar needs and what a person checking on four Claude
//! accounts does not. This walks the same tab set the TUI builds — every
//! enabled vendor, plus one entry per named Claude account — and prints what
//! each one has left.
//!
//! Deliberately thin: [`crate::tui::app::tabs_from_config`] already decides
//! what is configured, [`crate::tui::app::refresh_one`] already fetches and
//! parses it, and [`crate::tui::panels::sections_for`] already projects any
//! vendor's snapshot into labelled sections carrying every reported value.
//! So this file only enumerates, projects, and formats — no vendor
//! ever needs to know it exists.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::json;

use crate::config::{Config, CredentialProbes, RuntimeConfig};
use crate::context::activity::{ProcessProbe, SessionActivity, SystemProbe};
use crate::context::{ContextScan, ContextSession, ContextUsage};
use crate::tui::app::{
    Freshness, TabId, TabSource, TabState, all_tabs_with_desktop, refresh_one_with_config,
};
use crate::tui::context::format_tokens;
use crate::tui::panels::{Section, sections_with_metadata_for};

/// Matches the widget's `--pace-tolerance` default; only affects the pacing
/// note appended to a metric's detail line.
const PACE_TOLERANCE: u32 = 5;

/// Sub-group heading the Claude entry's session rows carry (#255). Frontends
/// that honour `group` draw them compactly beneath this heading, exactly like
/// SuperGrok's product slices under `"Breakdown"` (#213).
const SESSIONS_GROUP: &str = "Sessions";

/// At most this many recent sessions become report rows. The context module
/// already bounds its scan; this tighter cap keeps one provider's card
/// readable and leaves room under the popover's per-entry section limit.
const MAX_SESSION_ROWS: usize = 8;

/// Label of the row that says what a Claude account's live sessions are doing
/// (#356). Its value is never empty, so no frontend mistakes it for a heading.
const ACTIVITY_LABEL: &str = "Activity";

/// Version of the tolerant, machine-readable `usage --json` contract.
/// Increment only when an incompatible change cannot be represented by adding
/// or omitting fields.
const USAGE_SCHEMA_VERSION: u8 = 1;

/// One configured vendor or account.
struct Entry {
    id: String,
    name: String,
    display_name: String,
    /// The vendor's `{vendor_short}` code. Frontends that want a Waybar-style
    /// provider tag take it from here rather than keeping their own table.
    short_name: String,
    /// The vendor's bar glyph. Same rule as `short_name`: one table, in Rust.
    icon: String,
    /// Built-in vendor slug whose brand mark this entry should be drawn with.
    /// A built-in is its own brand; a `[[custom]]` provider has one only when
    /// it declared `brand`. The asset itself stays with the frontend — each
    /// ships its own artwork — so this names the provider, never a file.
    brand: Option<String>,
    plan: Option<String>,
    sections: Vec<ReportSection>,
    error: Option<String>,
    stale: bool,
    fetched_at: Option<DateTime<Utc>>,
    /// Structured banked-reset inventory for rich frontends. The human-readable
    /// block remains in `sections` for the text report and older consumers.
    reset_credits: Option<crate::usage::ResetCredits>,
    /// How many of this Claude account's live sessions are working or waiting
    /// on the user (#356). Absent when none are, and whenever the opt-in
    /// context monitor is off; the readable form is an `"Activity"` row.
    activity: Option<SessionActivity>,
    /// What the provider's official status page flags as abnormal. Absent
    /// when the page flags nothing, when it could not be reached, when
    /// `[ui] provider_status = false`, and for every provider without a
    /// checked status source.
    incident: Option<crate::incident::IncidentBanner>,
}

impl Entry {
    /// Fill the structured pace fields and record one sparkline sample.
    ///
    /// The projection is deliberately withheld until 10% of the window has
    /// elapsed: a single early reading would otherwise print four-digit
    /// estimates. It is a pace estimate, not a prediction.
    fn annotate(&mut self, mut history: Option<&mut crate::history::History>, now: DateTime<Utc>) {
        if self.stale || self.error.is_some() {
            return;
        }
        // As in notify::metric_rows, a heading scopes the following metrics
        // across spacers. Session and Weekly can both contain "Gemini".
        let mut heading = None;
        for section in &mut self.sections {
            let ReportSection::Metric {
                label,
                percent,
                percent_precise,
                reset_at,
                window_secs,
                group,
                regen,
                elapsed_percent,
                projected_percent,
                runs_out_at,
                spark,
                spark_points,
                ..
            } = section
            else {
                match section {
                    ReportSection::Text { label, value, .. } if value.is_empty() => {
                        heading = Some(label.as_str());
                    }
                    ReportSection::Spacer => {}
                    _ => heading = None,
                }
                continue;
            };
            if group.as_deref() == Some(SESSIONS_GROUP)
                || reset_at.is_some_and(|reset| reset <= now)
            {
                continue;
            }
            // Refill budgets are not a constant-rate allowance until reset.
            if regen.is_none() {
                let usage = percent_precise
                    .filter(|pct| pct.is_finite() && *pct >= 0.0)
                    .unwrap_or(f64::from(*percent));
                (*elapsed_percent, *projected_percent) =
                    usage_pace(usage, *reset_at, *window_secs, now);
                *runs_out_at = window_secs
                    .filter(|secs| *secs > 0)
                    .and_then(|secs| i64::try_from(secs).ok())
                    .and_then(|secs| {
                        crate::pacing::project(
                            usage,
                            *reset_at,
                            now,
                            chrono::Duration::seconds(secs),
                        )
                    })
                    .and_then(|projection| projection.limit_reached_at);
            }
            if let Some(history) = history.as_deref_mut() {
                let key = crate::history::metric_key(&self.id, group.as_deref().or(heading), label);
                // A partial refill moves the countdown, but the same budget continues.
                let window_reset = reset_at.filter(|_| regen.is_none());
                if let Some((line, points)) = history.record(key, window_reset, *percent, now) {
                    *spark = Some(line);
                    *spark_points = Some(points);
                }
            }
        }
    }
}

fn usage_pace(
    used: f64,
    reset: Option<DateTime<Utc>>,
    window_secs: Option<u64>,
    now: DateTime<Utc>,
) -> (Option<u8>, Option<u16>) {
    let Some((reset, secs)) = reset.zip(window_secs.filter(|secs| *secs > 0)) else {
        return (None, None);
    };
    if reset <= now {
        return (None, None);
    }
    let total = i128::from(secs) * 1000;
    let remaining = i128::from(reset.signed_duration_since(now).num_milliseconds());
    let elapsed = (total - remaining).max(0);
    let projection = (elapsed * 10 >= total && used > 0.0)
        .then(|| (used * total as f64 / elapsed as f64).min(999.0) as u16);
    (Some((elapsed * 100 / total) as u8), projection)
}

fn annotate_usage(entries: &mut [Entry], trend_dir: Option<&std::path::Path>, now: DateTime<Utc>) {
    if let Some(dir) = trend_dir
        && crate::history::with_at(dir, now, |history| {
            for entry in &mut *entries {
                entry.annotate(Some(history), now);
            }
        })
    {
        return;
    }
    for entry in entries {
        entry.annotate(None, now);
    }
}

#[derive(Debug, Clone)]
enum ReportTarget {
    Tab(TabId),
    AntigravityAccount(TabId, Box<crate::antigravity::statusline::AccountSession>),
}

#[cfg(test)]
fn report_target_id(target: &ReportTarget) -> String {
    match target {
        ReportTarget::Tab(tab) => tab_id(tab),
        ReportTarget::AntigravityAccount(_, account) => {
            format!("antigravity@{}", account.id_suffix)
        }
    }
}

fn expand_antigravity_tabs(
    tabs: &[TabId],
    accounts: &[crate::antigravity::statusline::AccountSession],
) -> Vec<ReportTarget> {
    let mut targets = Vec::new();
    for tab in tabs {
        if tab.vendor_id() == Some(crate::vendor::VendorId::Antigravity) && !accounts.is_empty() {
            targets.extend(
                accounts.iter().cloned().map(|account| {
                    ReportTarget::AntigravityAccount(tab.clone(), Box::new(account))
                }),
            );
        } else {
            targets.push(ReportTarget::Tab(tab.clone()));
        }
    }
    targets
}

fn report_target_id_with_config(config: &Config, target: &ReportTarget) -> String {
    match target {
        ReportTarget::Tab(tab) => tab_report_id(config, tab),
        ReportTarget::AntigravityAccount(_, account) => {
            format!("antigravity@{}", account.id_suffix)
        }
    }
}

fn report_targets_matching_with_config(
    config: &Config,
    targets: &[ReportTarget],
    entry_id: &str,
) -> Vec<ReportTarget> {
    targets
        .iter()
        .filter(|target| report_target_id_with_config(config, target) == entry_id)
        .cloned()
        .collect()
}

fn report_targets_for_filter_with_config(
    config: &Config,
    targets: &[ReportTarget],
    provider: &str,
    account: Option<&str>,
) -> Vec<ReportTarget> {
    let exact = account.map(|label| format!("{provider}@{label}"));
    targets
        .iter()
        .filter(|target| {
            let id = report_target_id_with_config(config, target);
            exact.as_ref().map_or_else(
                || id == provider || id.starts_with(&format!("{provider}@")),
                |wanted| id == *wanted,
            )
        })
        .cloned()
        .collect()
}

/// Drop the targets `[ui] hidden_accounts` names, before anything is fetched:
/// an account that is off costs no usage request and no status-page lookup,
/// because it never becomes an entry.
///
/// A status-line session answers to its own id and to the `antigravity` tab
/// it was expanded from, so hiding the tab hides its sessions here as it
/// hides the tab in the TUI.
///
/// A wire-only read keeps every target. Its one caller is the tray's key
/// check (`tray::providers::fetch_filtered_report`), which must get a verdict
/// for the key just typed whether or not that account is on show.
fn without_hidden_targets(
    config: &Config,
    targets: Vec<ReportTarget>,
    freshness: Freshness,
) -> Vec<ReportTarget> {
    if freshness == Freshness::Wire || config.ui.hidden_accounts.is_empty() {
        return targets;
    }
    let hidden = |id: String| config.ui.is_account_hidden(&id);
    targets
        .into_iter()
        .filter(|target| {
            let tab_hidden = matches!(
                target,
                ReportTarget::AntigravityAccount(tab, _) if hidden(tab_report_id(config, tab))
            );
            !tab_hidden && !hidden(report_target_id_with_config(config, target))
        })
        .collect()
}

/// What a whole report reads: every tab, the Antigravity one expanded into
/// its status-line `sessions`, minus the accounts `[ui] hidden_accounts`
/// names. The fetches are made for this list and nothing else, so it is where
/// "a hidden account is not fetched" is decided for `usage` and `usage --json`.
fn whole_report_targets(
    config: &Config,
    tabs: &[TabId],
    sessions: &[crate::antigravity::statusline::AccountSession],
    freshness: Freshness,
) -> Vec<ReportTarget> {
    without_hidden_targets(config, expand_antigravity_tabs(tabs, sessions), freshness)
}

/// What a report narrowed to one provider (and optionally one account) reads,
/// or why it reads nothing: the MCP `get_usage` filter and the tray's key
/// check. `tabs` and `sessions` are the ones before `[ui] hidden_accounts`
/// applies, which is how the error can tell an account that is off from one
/// that does not exist.
fn provider_report_targets(
    config: &Config,
    tabs: &[TabId],
    sessions: &[crate::antigravity::statusline::AccountSession],
    provider: &str,
    account: Option<&str>,
    freshness: Freshness,
) -> std::result::Result<Vec<ReportTarget>, String> {
    let tabs: Vec<_> = tabs
        .iter()
        .filter(|tab| tab_provider_id(config, tab) == provider)
        .cloned()
        .collect();
    if tabs.is_empty() {
        return Err(format!("no enabled provider matches {provider}"));
    }
    let expanded = expand_antigravity_tabs(&tabs, sessions);
    let matching = report_targets_for_filter_with_config(config, &expanded, provider, account);
    let suffix = account.map_or(String::new(), |label| format!(" account {label}"));
    visible_targets_or_reason(config, matching, &format!("{provider}{suffix}"), freshness)
}

/// What a one-entry refresh reads (a frontend's per-provider "Refresh"), or
/// why it reads nothing. `tabs` and `sessions` as in
/// [`provider_report_targets`].
fn entry_report_targets(
    config: &Config,
    tabs: &[TabId],
    sessions: &[crate::antigravity::statusline::AccountSession],
    entry_id: &str,
) -> std::result::Result<Vec<ReportTarget>, String> {
    let expanded = expand_antigravity_tabs(tabs, sessions);
    let matching = report_targets_matching_with_config(config, &expanded, entry_id);
    visible_targets_or_reason(config, matching, entry_id, Freshness::Cached)
}

/// `matching` without the hidden accounts, or the reason nothing is left.
/// The two reasons name different keys to fix: nothing enabled matches
/// `wanted`, or everything that matches is in `[ui] hidden_accounts`.
fn visible_targets_or_reason(
    config: &Config,
    matching: Vec<ReportTarget>,
    wanted: &str,
    freshness: Freshness,
) -> std::result::Result<Vec<ReportTarget>, String> {
    if matching.is_empty() {
        return Err(format!("no enabled provider matches {wanted}"));
    }
    let visible = without_hidden_targets(config, matching, freshness);
    if visible.is_empty() {
        return Err(format!("{wanted} is listed in [ui] hidden_accounts"));
    }
    Ok(visible)
}

/// A whole report's entries, or the error for a report that has none. Every
/// visible target becomes an entry, so none means `[ui] hidden_accounts`
/// names them all. That is an error and not an empty document, which would
/// read as a report with nothing wrong in it; and it is not "no vendors
/// enabled", because the key to fix is a different one. `config_path` is the
/// file the message points at ([`crate::config::config_path_hint`]).
fn visible_entries_or_all_hidden(
    entries: Vec<Entry>,
    config_path: &str,
) -> std::result::Result<Vec<Entry>, String> {
    if entries.is_empty() {
        return Err(format!(
            "every enabled account is listed in [ui] hidden_accounts in {config_path}"
        ));
    }
    Ok(entries)
}

#[cfg(test)]
fn report_targets_matching(targets: &[ReportTarget], entry_id: &str) -> Vec<ReportTarget> {
    targets
        .iter()
        .filter(|target| report_target_id(target) == entry_id)
        .cloned()
        .collect()
}

#[cfg(test)]
fn report_targets_for_filter(
    targets: &[ReportTarget],
    provider: &str,
    account: Option<&str>,
) -> Vec<ReportTarget> {
    let exact = account.map(|label| format!("{provider}@{label}"));
    targets
        .iter()
        .filter(|target| {
            let id = report_target_id(target);
            exact.as_ref().map_or_else(
                || id == provider || id.starts_with(&format!("{provider}@")),
                |wanted| id == *wanted,
            )
        })
        .cloned()
        .collect()
}

/// Lossless machine-readable projection of a TUI panel row. `metrics` remains
/// available in JSON as a convenience view over only the gauge rows; callers
/// that need every reported value should consume this ordered list.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ReportSection {
    Metric {
        label: String,
        percent: u16,
        value: String,
        detail: String,
        /// Which of `percent` and `value` this metric puts on the bar —
        /// `"percent"` or `"value"`. A consumer that honours it draws the named
        /// one and leaves the other in the detail line, rather than inferring a
        /// balance row from its label. Always present, so no consumer has to
        /// guess; not every consumer reads it — Waybar and GNOME take their bar
        /// text from per-vendor formats instead.
        headline: String,
        severity: String,
        reset_at: Option<DateTime<Utc>>,
        /// Full length of the reset window in seconds, present only when the
        /// vendor states it exactly (rolling 5h/7d windows). A frontend that
        /// wants a pace indicator needs both this and `reset_at`; a calendar
        /// month or an unstated window omits the field rather than guessing.
        #[serde(skip_serializing_if = "Option::is_none")]
        window_secs: Option<u64>,
        /// Percent of the window already elapsed at report time. Present only
        /// when both `reset_at` and `window_secs` are known, so a calendar
        /// month or an unstated window stays absent rather than guessed.
        #[serde(skip_serializing_if = "Option::is_none")]
        elapsed_percent: Option<u8>,
        /// Final percent at the same pace, once at least 10% of the window has
        /// elapsed and usage is non-zero. Capped at 999; absent when the
        /// denominator is unknown. This is a pace estimate, not a prediction.
        #[serde(skip_serializing_if = "Option::is_none")]
        projected_percent: Option<u16>,
        /// Predicted UTC instant when usage reaches 100% at the current
        /// straight-line pace, if that happens before `reset_at`. Absent during
        /// the first fifteenth of a window, once spent (`>= 100%`), for refill
        /// budgets, or when the current pace lasts until reset.
        #[serde(skip_serializing_if = "Option::is_none")]
        runs_out_at: Option<DateTime<Utc>>,
        /// Recent samples of this metric as Unicode blocks, oldest to newest.
        /// Present after three samples; a compact trend for text frontends.
        #[serde(skip_serializing_if = "Option::is_none")]
        spark: Option<String>,
        /// The same samples as percentages, for frontends that draw a line.
        #[serde(skip_serializing_if = "Option::is_none")]
        spark_points: Option<Vec<u16>>,
        /// Sub-group heading the metric belongs under (SuperGrok's product
        /// slices under `"Breakdown"`), so a frontend can draw it compactly
        /// beneath that heading instead of as a peer of the overall meter.
        /// Absent for metrics that stand on their own.
        #[serde(skip_serializing_if = "Option::is_none")]
        group: Option<String>,
        /// Amount the window refills by when it reopens (Synthetic's weekly
        /// credit tick, e.g. `"2%"`). Present only for refill-style windows;
        /// a frontend countdown reads "Regenerates X in …" instead of
        /// "Resets in …".
        #[serde(skip_serializing_if = "Option::is_none")]
        regen: Option<String>,
        /// The percentage with its decimal precision preserved (Synthetic's
        /// weekly budget, e.g. `29.52`). Present only when the vendor's API
        /// reports a fraction; a frontend that prints a figure uses this and
        /// leaves the rounded `percent` to meters and severity colours.
        #[serde(skip_serializing_if = "Option::is_none")]
        percent_precise: Option<f64>,
        /// How a frontend should read the percentage (`"left"` for
        /// refill-style windows): what remains, whatever the global
        /// reading. Fixed windows omit the field and follow the setting.
        #[serde(skip_serializing_if = "Option::is_none")]
        reading: Option<String>,
        /// A per-model quota pool rather than one of the provider's shared
        /// windows (Antigravity's "Gemini 4 Argon"): a frontend that shows one
        /// figure for the provider ranks it below the shared windows, so an
        /// exhausted model does not read as an exhausted provider. Present
        /// only when true.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        model_pool: bool,
    },
    Text {
        label: String,
        value: String,
        /// Spend behind `value`, in USD cents. Present on Cursor's On-Demand
        /// row so a frontend can meter that prepaid cap without parsing the
        /// formatted `$spent / $cap` string. Omitted for every other text row.
        #[serde(skip_serializing_if = "Option::is_none")]
        used_cents: Option<i64>,
        /// Prepaid cap in USD cents. Present only when the cap is positive.
        /// Spend with no cap stays a plain amount in `value`.
        #[serde(skip_serializing_if = "Option::is_none")]
        limit_cents: Option<i64>,
        /// How much of `limit_cents` is already used, rounded half up the same
        /// way a bar percentage is. Above 100 when spend passes the cap.
        /// Present only together with a positive cap.
        #[serde(skip_serializing_if = "Option::is_none")]
        percent: Option<u16>,
        /// Bar colour for `percent`, on the same scale as a metric's.
        #[serde(skip_serializing_if = "Option::is_none")]
        severity: Option<String>,
    },
    Block {
        label: String,
        body: Vec<String>,
    },
    Spacer,
}

impl ReportSection {
    fn label(&self) -> Option<&str> {
        match self {
            Self::Metric { label, .. } | Self::Text { label, .. } | Self::Block { label, .. } => {
                Some(label)
            }
            Self::Spacer => None,
        }
    }
}

/// Snapshot every configured vendor as the JSON `usage --json` prints.
///
/// A frontend hosted in the same process calls this instead of spawning a
/// console subprocess. Errors are the same user-facing strings `usage` would
/// print.
pub async fn collect_json() -> std::result::Result<String, String> {
    let (entries, primary, overview) = collect_entries().await?;
    Ok(render_snapshot(entries, Utc::now(), |rows| {
        render_json_document(rows, primary, overview.as_deref())
    }))
}

/// Snapshot only one provider, optionally narrowed to one named account.
/// Filtering happens before refreshes, so an MCP query never contacts
/// unrelated providers merely to discard their results afterward.
pub async fn collect_filtered_json(
    provider: Option<&str>,
    account: Option<&str>,
) -> std::result::Result<String, String> {
    collect_filtered_json_with(provider, account, Freshness::Cached).await
}

/// [`collect_filtered_json`] with the wire-only read the key check needs:
/// every builtin fetch runs with a zero TTL, so a payload another producer
/// left in the vendor's cache — a refresh that started under a different
/// key — cannot answer for the key just written. The verdict rests on a
/// reading made now, or on the fetch's error.
pub async fn collect_filtered_json_from_wire(
    provider: Option<&str>,
) -> std::result::Result<String, String> {
    collect_filtered_json_with(provider, None, Freshness::Wire).await
}

async fn collect_filtered_json_with(
    provider: Option<&str>,
    account: Option<&str>,
    freshness: Freshness,
) -> std::result::Result<String, String> {
    if provider.is_none() {
        if account.is_some() {
            return Err("account requires provider".into());
        }
        return collect_json().await;
    }
    let provider = provider.unwrap_or_default().trim();
    if provider.is_empty() {
        return Err("provider must not be empty".into());
    }
    let account = account.map(str::trim);
    if account.is_some_and(str::is_empty) {
        return Err("account must not be empty".into());
    }

    let config = RuntimeConfig::load().map_err(|error| error.user_message())?;
    let client = crate::widget::run::http_client().map_err(|error| error.user_message())?;
    let tabs = all_tabs_with_desktop(&config);
    let accounts = if provider == crate::vendor::VendorId::Antigravity.slug()
        && tabs
            .iter()
            .any(|tab| tab.vendor_id() == Some(crate::vendor::VendorId::Antigravity))
    {
        crate::antigravity::statusline::active_accounts().unwrap_or_default()
    } else {
        Vec::new()
    };
    let targets = provider_report_targets(&config, &tabs, &accounts, provider, account, freshness)?;
    let entries = collect_report_targets_for(&client, &config, &targets, freshness).await;
    let overview = config.ui.overview_vendors.as_ref().map(|vendors| {
        vendors
            .iter()
            .map(|vendor| vendor.slug())
            .collect::<Vec<_>>()
    });
    let primary = config.ui.primary.map(|vendor| vendor.slug());
    Ok(render_snapshot(entries, Utc::now(), |rows| {
        render_json_document(rows, primary, overview.as_deref())
    }))
}

/// The provider a filter names `tab` by: its report id up to any
/// `@<account>`. A grouped `[[custom]]` source is `custom:<group>`, not its
/// own `custom:<id>`, so the tabs kept here are the ones
/// [`report_targets_for_filter_with_config`] can then match.
fn tab_provider_id(config: &Config, tab: &TabId) -> String {
    let mut id = tab_report_id(config, tab);
    if let Some(at) = id.find('@') {
        id.truncate(at);
    }
    id
}

/// Snapshot one configured vendor or account — the entry whose `id` is
/// `entry_id`, as `collect_json` would have labelled it — as `{"entries": [..]}`.
///
/// A frontend's per-provider "Refresh" calls this so re-fetching one vendor
/// does not hit every other one. No `primary` key: the caller already knows
/// which entry it asked for.
pub async fn collect_entry_json(entry_id: &str) -> std::result::Result<String, String> {
    let config = RuntimeConfig::load().map_err(|error| error.user_message())?;
    let client = crate::widget::run::http_client().map_err(|error| error.user_message())?;
    let tabs = all_tabs_with_desktop(&config);
    let accounts = if tabs
        .iter()
        .any(|tab| tab.vendor_id() == Some(crate::vendor::VendorId::Antigravity))
    {
        crate::antigravity::statusline::active_accounts().unwrap_or_default()
    } else {
        Vec::new()
    };
    let targets = entry_report_targets(&config, &tabs, &accounts, entry_id)?;
    let entries = collect_report_targets_for(&client, &config, &targets, Freshness::Cached).await;
    Ok(render_snapshot(entries, Utc::now(), render_json_entries))
}

/// The tabs whose report entry would carry `entry_id` — at most one, since
/// [`tab_id`] is unique across a tab list, but kept as a slice so the caller
/// runs the same loop as the full report.
#[cfg(test)]
fn tabs_matching(tabs: &[TabId], entry_id: &str) -> Vec<TabId> {
    tabs.iter()
        .filter(|tab| tab_id(tab) == entry_id)
        .cloned()
        .collect()
}

async fn collect_entries()
-> std::result::Result<(Vec<Entry>, Option<&'static str>, Option<Vec<&'static str>>), String> {
    let config = RuntimeConfig::load().map_err(|error| error.user_message())?;
    let client = crate::widget::run::http_client().map_err(|error| error.user_message())?;
    let tabs = all_tabs_with_desktop(&config);
    if tabs.is_empty() {
        return Err(format!(
            "no vendors enabled in {}",
            crate::config::config_path_hint()
        ));
    }
    let entries = visible_entries_or_all_hidden(
        collect_entries_for(&client, &config, &tabs, Freshness::Cached).await,
        &crate::config::config_path_hint(),
    )?;
    let overview = config
        .ui
        .overview_vendors
        .as_ref()
        .map(|vendors| vendors.iter().map(|vendor| vendor.slug()).collect());
    Ok((
        entries,
        config.ui.primary.map(|vendor| vendor.slug()),
        overview,
    ))
}

async fn collect_entries_for(
    client: &reqwest::Client,
    config: &RuntimeConfig,
    tabs: &[TabId],
    freshness: Freshness,
) -> Vec<Entry> {
    let accounts = if tabs
        .iter()
        .any(|tab| tab.vendor_id() == Some(crate::vendor::VendorId::Antigravity))
    {
        crate::antigravity::statusline::active_accounts().unwrap_or_default()
    } else {
        Vec::new()
    };
    let targets = whole_report_targets(config, tabs, &accounts, freshness);
    collect_report_targets_for(client, config, &targets, freshness).await
}

async fn collect_report_targets_for(
    client: &reqwest::Client,
    config: &RuntimeConfig,
    targets: &[ReportTarget],
    freshness: Freshness,
) -> Vec<Entry> {
    // The status pages are asked while the usage readings are taken, not
    // after them and not one after another: a report waits for the slower of
    // the two, and status pages that do not answer cost it one timeout
    // between them, however many providers have one.
    let (mut entries, statuses) = tokio::join!(
        usage_entries_for(client, config, targets, freshness),
        provider_statuses_for(client, config, targets, freshness),
    );
    for (entry, status) in entries.iter_mut().zip(statuses) {
        entry.incident = status;
    }
    // #356: what each Claude account's live sessions are doing, ahead of the
    // #255 session list. Both are best-effort local reads: nothing to read adds
    // nothing rather than failing the report.
    attach_session_activity(config, &mut entries).await;
    // #255: the opt-in context monitor's sessions ride on the Claude entry,
    // best-effort — a missing transcript root or unreadable tail adds nothing
    // rather than failing the report.
    attach_context_sessions(config, &mut entries).await;
    entries
}

async fn usage_entries_for(
    client: &reqwest::Client,
    config: &RuntimeConfig,
    targets: &[ReportTarget],
    freshness: Freshness,
) -> Vec<Entry> {
    // Sequential on purpose: several of these share a per-vendor cache lock,
    // and firing every account at Anthropic at once is a good way to get
    // rate-limited for no gain on a handful of entries.
    let mut entries = Vec::with_capacity(targets.len());
    for target in targets {
        entries.push(entry_for_report_target(client, config, target, freshness).await);
    }
    entries
}

/// Whether this report contacts status pages at all: not with
/// `[ui] provider_status = false`, and not for a wire-only read, which checks
/// a key the user just typed and whose answer no one reads a status off.
fn asks_provider_status(config: &Config, freshness: Freshness) -> bool {
    config.ui.provider_status() && freshness != Freshness::Wire
}

/// What each target's status page flags, in target order: `None` where the
/// page flags nothing, could not be read, or the target has no status source.
/// Every page is asked at once; [`crate::incident`] lets targets that share a
/// page share one request.
async fn provider_statuses_for(
    client: &reqwest::Client,
    config: &Config,
    targets: &[ReportTarget],
    freshness: Freshness,
) -> Vec<Option<crate::incident::IncidentBanner>> {
    let mut statuses = vec![None; targets.len()];
    if !asks_provider_status(config, freshness) {
        return statuses;
    }
    let mut pending = tokio::task::JoinSet::new();
    for (index, target) in targets.iter().enumerate() {
        let ReportTarget::Tab(tab) = target else {
            continue;
        };
        let (client, tab) = (client.clone(), tab.clone());
        pending.spawn(async move { (index, crate::incident::fetch_for_tab(&client, &tab).await) });
    }
    while let Some(asked) = pending.join_next().await {
        // A task that panicked leaves its target unmarked, like any failure.
        if let Ok((index, status)) = asked {
            statuses[index] = status;
        }
    }
    statuses
}

async fn entry_for_report_target(
    client: &reqwest::Client,
    config: &RuntimeConfig,
    target: &ReportTarget,
    freshness: Freshness,
) -> Entry {
    match target {
        ReportTarget::Tab(tab) => entry_for(client, config, tab, freshness).await,
        ReportTarget::AntigravityAccount(tab, account) => {
            let live = match crate::cache::Cache::for_vendor("antigravity") {
                Ok(cache) => crate::antigravity::fetch::fetch_account_snapshot(
                    client,
                    &cache,
                    freshness.ttl(),
                    &account.snapshot.account,
                    config.antigravity.agy_binary.as_deref(),
                    config.antigravity.ide_language_server,
                    config.antigravity.oauth_fallback,
                )
                .await
                .ok(),
                Err(_) => None,
            };
            entry_from_antigravity_reading(tab, account, live.as_ref(), Utc::now())
        }
    }
}

/// Print usage, optionally adding the `usage --json --priorities` ranking.
pub async fn run(json: bool, priorities: Option<crate::recommendation::Options>) -> i32 {
    run_with_trend(json, priorities, false).await
}

/// Run the same report with optional local sampling for `usage --json --trend`.
pub async fn run_with_trend(
    json: bool,
    priorities: Option<crate::recommendation::Options>,
    trend: bool,
) -> i32 {
    let (mut entries, primary, overview) = match collect_entries().await {
        Ok(collected) => collected,
        Err(message) => {
            eprintln!("ai-usagebar usage: {message}");
            return 1;
        }
    };

    if json {
        let now = Utc::now();
        let trend_dir = trend.then(crate::history::default_dir).flatten();
        annotate_usage(&mut entries, trend_dir.as_deref(), now);
        let history_dir = priorities.and_then(|_| crate::recommendation::default_history_dir());
        let document = usage_json(
            &entries,
            primary,
            overview.as_deref(),
            priorities,
            history_dir,
            now,
        )
        .await;
        println!("{document}");
    } else {
        print!("{}", render_text(&entries));
    }
    report_exit_code(&entries)
}

async fn entry_for(
    client: &reqwest::Client,
    config: &RuntimeConfig,
    tab: &TabId,
    freshness: Freshness,
) -> Entry {
    let state = refresh_one_with_config(client, config, tab, freshness).await;
    entry_from_state_with_config(config, tab, &state, Utc::now())
}

fn entry_from_state_with_config(
    config: &Config,
    tab: &TabId,
    state: &TabState,
    now: chrono::DateTime<Utc>,
) -> Entry {
    let mut entry = entry_from_state(tab, state, now);
    // `[anthropic] default_label` names the unnamed Claude account in
    // `usage --json` (`display_name`) so frontends agree with the TUI.
    // Display only: `id` and `name` stay the stable selectors.
    if tab.account.is_none()
        && !tab.desktop
        && matches!(
            tab.source,
            TabSource::Builtin(crate::vendor::VendorId::Anthropic)
        )
        && let Some(label) = config.anthropic.resolved_default_label()
    {
        entry.display_name = format_tab_name(
            &TabId::account(&label),
            crate::vendor::VendorId::Anthropic.display_name(),
        );
    }
    if let TabSource::Custom { id, .. } = &tab.source
        && let Some(provider) = config.custom_by_id(id)
    {
        entry.id = provider.report_id();
        entry.brand = provider.brand.clone();
    }
    entry
}

/// Consumed percent of a prepaid cap, rounded half up for a non-negative
/// spend. `None` when the cap is not positive. The result is not clamped at
/// 100: spend past the cap is a real percentage, and the bar shows it.
///
/// Half up matches `Math.round` on the non-negative integers a frontend would
/// divide itself. A tie (`.5`) only happens when the cap is even, so adding
/// `limit / 2` before the truncating division is the same rounding.
fn consumed_percent(used: i64, limit: i64) -> Option<u16> {
    if limit <= 0 {
        return None;
    }
    let used = i128::from(used.max(0));
    let limit = i128::from(limit);
    let pct = (used * 100 + limit / 2) / limit;
    Some(u16::try_from(pct).unwrap_or(u16::MAX))
}

fn entry_from_state(tab: &TabId, state: &TabState, now: chrono::DateTime<Utc>) -> Entry {
    let mut entry = Entry {
        id: tab_id(tab),
        name: tab_name(tab),
        display_name: tab_display_name(tab),
        // #164's naming (a custom tab has no VendorId) with #162's plan
        // (an error card still names the plan from the OAuth blob).
        short_name: tab_short_name(tab),
        icon: tab_icon(tab),
        brand: tab_brand(tab),
        plan: match state {
            TabState::Error { plan, .. } => plan
                .as_deref()
                .map(crate::display::sanitize_untrusted_field)
                .filter(|plan| !plan.is_empty()),
            _ => None,
        },
        sections: Vec::new(),
        error: match state {
            TabState::Error { message, .. } => {
                Some(crate::display::sanitize_untrusted_field(message))
            }
            _ => None,
        },
        stale: matches!(state, TabState::Ready(ready) if ready.stale),
        fetched_at: match state {
            TabState::Ready(ready) => ready.fetched_at,
            _ => None,
        },
        reset_credits: reset_credits_for(state),
        activity: None,
        incident: None,
    };
    // The error is already a first-class entry field. Do not duplicate the
    // TUI's interactive retry instructions as report data.
    if entry.error.is_some() {
        return entry;
    }
    for projected in sections_with_metadata_for(state, now, PACE_TOLERANCE) {
        match projected.section {
            Section::Title { left, .. } => entry.plan = Some(left),
            Section::Metric {
                label,
                pct,
                value_label,
                footnote,
                severity,
                ..
            } => {
                entry.sections.push(ReportSection::Metric {
                    label,
                    percent: pct,
                    value: value_label,
                    detail: footnote,
                    headline: projected.headline.as_str().into(),
                    severity: severity.as_str().into(),
                    reset_at: projected.reset_at,
                    window_secs: projected
                        .window
                        .filter(|window| window.num_seconds() > 0)
                        .map(|window| window.num_seconds() as u64),
                    elapsed_percent: None,
                    projected_percent: None,
                    runs_out_at: None,
                    spark: None,
                    spark_points: None,
                    group: projected.group.map(str::to_string),
                    regen: projected.regen,
                    percent_precise: projected.percent_precise,
                    reading: projected.reading.map(str::to_string),
                    model_pool: projected.model_pool,
                });
            }
            Section::Text { label, value } => {
                // A cap is only meaningful next to the spend it meters, and
                // only when that cap is positive. Anything else stays off
                // the JSON.
                let used_cents = projected.used_cents;
                let limit_cents = used_cents.and(projected.limit_cents.filter(|limit| *limit > 0));
                let percent = match (used_cents, limit_cents) {
                    (Some(used), Some(limit)) => consumed_percent(used, limit),
                    _ => None,
                };
                let severity = percent.map(|percent| {
                    crate::pango::severity_for(i32::from(percent))
                        .as_str()
                        .to_string()
                });
                entry.sections.push(ReportSection::Text {
                    label,
                    value,
                    used_cents,
                    limit_cents,
                    percent,
                    severity,
                });
            }
            Section::Block { label, body } => {
                entry.sections.push(ReportSection::Block { label, body });
            }
            Section::Spacer => entry.sections.push(ReportSection::Spacer),
        }
    }
    entry
}

fn entry_from_antigravity_reading(
    tab: &TabId,
    account: &crate::antigravity::statusline::AccountSession,
    live: Option<&crate::antigravity::fetch::FetchOutcome>,
    now: DateTime<Utc>,
) -> Entry {
    // A status line can keep sending a zero weekly bucket after /quota has
    // recorded usage. A fresh local RPC or identity-verified agy reading may
    // replace it; Cloud Code's separate tracker cannot stand in for /quota.
    if let Some(live) = live
        && !live.stale
        && matches!(
            live.snapshot.source,
            crate::usage::AntigravitySource::Local | crate::usage::AntigravitySource::Agy
        )
        && live.snapshot.account.strip_prefix("acct:") == Some(account.snapshot.account.as_str())
    {
        let mut refreshed = account.clone();
        refreshed.snapshot = live.snapshot.clone();
        refreshed.snapshot.account = account.snapshot.account.clone();
        refreshed.updated_at = live
            .cache_age
            .and_then(|age| chrono::Duration::from_std(age).ok())
            .map_or(now, |age| now - age);
        return entry_from_antigravity_account(tab, &refreshed, now);
    }
    entry_from_antigravity_account(tab, account, now)
}

fn entry_from_antigravity_account(
    tab: &TabId,
    account: &crate::antigravity::statusline::AccountSession,
    now: DateTime<Utc>,
) -> Entry {
    let state = TabState::Ready(Box::new(crate::tui::app::ReadyTab {
        snapshot: crate::usage::VendorSnapshot::Antigravity(account.snapshot.clone()),
        stale: now.signed_duration_since(account.updated_at)
            > crate::antigravity::statusline::STALE_AFTER,
        last_error: None,
        fetched_at: Some(account.updated_at),
        display: crate::balance::DisplayPrefs::default(),
    }));
    let mut entry = entry_from_state(tab, &state, now);
    entry.id = format!("antigravity@{}", account.id_suffix);
    entry.name = format!("antigravity · {}", account.masked_email);
    entry.display_name = format!("Antigravity · {}", account.masked_email);
    entry
}

fn reset_credits_for(state: &TabState) -> Option<crate::usage::ResetCredits> {
    match state {
        TabState::Ready(ready) => ready.snapshot.reset_credits().cloned(),
        _ => None,
    }
}

/// #255: surface the opt-in context monitor's recent Claude Code sessions on
/// the report's Claude entry, as grouped sub-rows under `"Sessions"`.
///
/// Sessions are machine-local CLI state, not an account's quota, so they land
/// on the first ready Claude entry exactly once (never per account), and only
/// when `[context] enabled` — users who never opted in see no change. A scan
/// that found nothing, or failed, adds no rows and never fails the report.
async fn attach_context_sessions(config: &Config, entries: &mut [Entry]) {
    // Check before scanning: a disabled monitor must not so much as stat the
    // transcript directory, matching the TUI's own gating.
    if !config.context.enabled {
        return;
    }
    let sections = session_sections_for(config, scan_context(config).await.as_ref());
    if sections.is_empty() {
        return;
    }
    attach_session_sections(entries, sections);
}

/// Run the bounded transcript scan off the async executor, mirroring the TUI
/// host's own context scan. Any failure — including the join — means "no
/// sessions to show", not an error for the report to carry.
async fn scan_context(config: &Config) -> Option<ContextScan> {
    let context_config = config.context.clone();
    tokio::task::spawn_blocking(move || {
        let path = match context_config.projects_path.as_deref() {
            Some(path) => std::borrow::Cow::Borrowed(path),
            None => std::borrow::Cow::Owned(crate::context::default_projects_path()?),
        };
        crate::context::scan_dir(&path, &context_config)
    })
    .await
    .ok()?
    .ok()
}

/// The gating the async path defers to: disabled config or a failed scan
/// yields no rows, so the opt-in behaviour is testable without a filesystem.
fn session_sections_for(config: &Config, scan: Option<&ContextScan>) -> Vec<ReportSection> {
    if !config.context.enabled {
        return Vec::new();
    }
    scan.map(context_session_sections).unwrap_or_default()
}

/// Extend the first ready Claude entry with `sections`. Entries for other
/// vendors — and a Claude entry that errored, whose sections the text report
/// deliberately does not print — are untouched.
fn attach_session_sections(entries: &mut [Entry], sections: Vec<ReportSection>) {
    let Some(entry) = entries
        .iter_mut()
        .find(|entry| is_claude_entry(entry) && entry.error.is_none())
    else {
        return;
    };
    entry.sections.extend(sections);
}

/// #356: count each ready Claude entry's live sessions by status, from the
/// `sessions/` directory of the `CLAUDE_CONFIG_DIR` that account occupies.
///
/// Gated on `[context] enabled` like the session list, so a user who never
/// opted in sees no change and no directory is so much as listed. Unlike the
/// list, activity belongs to an account, so every Claude entry gets its own.
async fn attach_session_activity(config: &Config, entries: &mut [Entry]) {
    attach_session_activity_with(config, entries, SystemProbe, || {
        config.anthropic.active_cli_label()
    })
    .await;
}

/// [`attach_session_activity`] with the process probe and the live CLI login
/// injected, so tests touch neither the real process table nor `~/.claude.json`.
async fn attach_session_activity_with(
    config: &Config,
    entries: &mut [Entry],
    probe: impl ProcessProbe + Send + 'static,
    active_cli_label: impl FnOnce() -> Option<String>,
) {
    if !config.context.enabled {
        return;
    }
    let targets = activity_targets(
        config,
        entries,
        active_cli_label().as_deref(),
        &CredentialProbes::system(),
    );
    if targets.is_empty() {
        return;
    }
    let Ok(scanned) =
        tokio::task::spawn_blocking(move || scan_activity_targets(targets, &probe)).await
    else {
        return;
    };
    apply_session_activity(entries, scanned);
}

/// The ready Claude entries whose config directory is known, by index, each
/// directory once: two entries reading the same credentials describe the same
/// account, and the first keeps its activity.
///
/// An errored entry is skipped for the same reason [`attach_session_sections`]
/// skips it: frontends do not draw an errored entry's sections. A Claude
/// Desktop profile has no `CLAUDE_CONFIG_DIR` of its own, so it is left out —
/// unless it shares its label with a CLI account, which names the same account.
fn activity_targets(
    config: &Config,
    entries: &[Entry],
    cli_active: Option<&str>,
    probes: &CredentialProbes<'_>,
) -> Vec<(usize, PathBuf)> {
    let mut targets: Vec<(usize, PathBuf)> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        if !is_claude_entry(entry) || entry.error.is_some() {
            continue;
        }
        let Some(dir) = claude_config_dir(config, &entry.id, cli_active, probes) else {
            continue;
        };
        if !targets.iter().any(|(_, seen)| *seen == dir) {
            targets.push((index, dir));
        }
    }
    targets
}

/// The `CLAUDE_CONFIG_DIR` behind a Claude entry: the directory of the
/// credentials its quota is fetched from, resolved exactly as the fetch
/// resolves them — so an account that `account switch` moved into the default
/// slot is read from `~/.claude`, where its sessions now live too. The probes
/// are injected so tests resolve no real `$HOME` and never ask the Keychain;
/// an entry whose target cannot be resolved (an unreadable Keychain) gets no
/// activity row, and its fetch reports the error.
fn claude_config_dir(
    config: &Config,
    entry_id: &str,
    cli_active: Option<&str>,
    probes: &CredentialProbes<'_>,
) -> Option<PathBuf> {
    let target = match entry_id.strip_prefix("anthropic@") {
        Some(label) => config
            .anthropic
            .account_creds_target(label, cli_active, probes)
            .ok()?,
        None if entry_id == "anthropic" => config.anthropic.default_creds_target(),
        None => return None,
    };
    target.config_dir()
}

fn scan_activity_targets(
    targets: Vec<(usize, PathBuf)>,
    probe: &impl ProcessProbe,
) -> Vec<(usize, SessionActivity)> {
    targets
        .into_iter()
        .map(|(index, dir)| (index, crate::context::activity::scan_dir(&dir, probe)))
        .collect()
}

/// Give each entry with something happening its `activity` field and the
/// matching row; an idle account gets neither.
fn apply_session_activity(entries: &mut [Entry], scanned: Vec<(usize, SessionActivity)>) {
    for (index, activity) in scanned {
        let (Some(entry), Some(summary)) = (entries.get_mut(index), activity.summary()) else {
            continue;
        };
        entry.activity = Some(activity);
        entry.sections.push(ReportSection::Text {
            label: ACTIVITY_LABEL.into(),
            value: summary,
            used_cents: None,
            limit_cents: None,
            percent: None,
            severity: None,
        });
    }
}

/// Entry ids are `anthropic` or `anthropic@<label>` (a `[[custom]]` provider
/// is always `custom:<id>`, so the prefix cannot be spoofed by one).
fn is_claude_entry(entry: &Entry) -> bool {
    entry.id == "anthropic" || entry.id.starts_with("anthropic@")
}

/// Project a context scan into report rows: a spacer, then one grouped metric
/// per recent session carrying its health on the existing severity colours,
/// and an overflow note when the scan found more sessions than are shown.
fn context_session_sections(scan: &ContextScan) -> Vec<ReportSection> {
    if scan.sessions.is_empty() {
        return Vec::new();
    }
    let shown = scan.sessions.len().min(MAX_SESSION_ROWS);
    let mut sections = Vec::with_capacity(shown + 2);
    sections.push(ReportSection::Spacer);
    sections.extend(scan.sessions[..shown].iter().map(session_section));
    if scan.sessions.len() > shown {
        sections.push(ReportSection::Text {
            label: String::new(),
            value: format!("… and {} more sessions", scan.sessions.len() - shown),
            used_cents: None,
            limit_cents: None,
            percent: None,
            severity: None,
        });
    }
    sections
}

fn session_section(session: &ContextSession) -> ReportSection {
    // Transcript titles are untrusted data; the context module already strips
    // control characters, and the report sink strips the rest (bidi, size).
    let label = crate::display::sanitize_untrusted_field(&session.display_name());
    let model = session.model.as_deref().unwrap_or("unknown model");
    let last_active = crate::format::local_time_hms(session.modified_at);
    let (percent, value, detail) = match session.usage {
        ContextUsage::Available {
            input_tokens,
            window_tokens: Some(window_tokens),
            percent: Some(percent),
        } => {
            let pct = percent.min(100);
            (
                pct,
                format!("{pct}%"),
                format!(
                    "{} / {} tokens · {model} · last active {last_active}",
                    format_tokens(input_tokens),
                    format_tokens(window_tokens)
                ),
            )
        }
        ContextUsage::Available { input_tokens, .. } => (
            0,
            format!("{} tokens", format_tokens(input_tokens)),
            format!("window size is not configured · {model} · last active {last_active}"),
        ),
        ContextUsage::Compacted => (
            0,
            "compacted".into(),
            format!(
                "compacted · waiting for the next response · {model} · last active {last_active}"
            ),
        ),
        ContextUsage::Unknown => (
            0,
            "unknown".into(),
            format!("context usage unavailable · {model} · last active {last_active}"),
        ),
    };
    ReportSection::Metric {
        label,
        percent,
        value,
        detail,
        headline: "percent".into(),
        // Same mapping the TUI's context detail uses, so a session at 90%
        // reads as saturated in every surface that draws severity colours.
        severity: crate::pango::severity_for(i32::from(percent))
            .as_str()
            .into(),
        reset_at: None,
        window_secs: None,
        elapsed_percent: None,
        projected_percent: None,
        runs_out_at: None,
        spark: None,
        spark_points: None,
        group: Some(SESSIONS_GROUP.into()),
        regen: None,
        percent_precise: None,
        reading: None,
        model_pool: false,
    }
}

/// Process status after a complete document has been printed.
///
/// Per-entry fetch/auth failures are data inside the document, not a command
/// failure. Empty is not a document — [`collect_entries`] already fails before
/// this when nothing is enabled.
fn report_exit_code(entries: &[Entry]) -> i32 {
    i32::from(entries.is_empty())
}

/// Stable machine id shared by aggregate views and the macOS menu bar:
/// `<vendor>@<label>` for named accounts, `custom:<id>` for a `[[custom]]`
/// provider (which never has accounts). Also the entry half of the
/// notification dedupe key.
pub(crate) fn tab_id(tab: &TabId) -> String {
    match &tab.source {
        TabSource::Custom { id, .. } => format!("custom:{id}"),
        TabSource::Builtin(vendor) => match &tab.account {
            Some(account) => format!("{}@{account}", vendor.slug()),
            None => vendor.slug().to_string(),
        },
    }
}

/// The id a tab's report entry carries: `custom:<group>@<account>` for a
/// grouped `[[custom]]` source, [`tab_id`] otherwise. `[ui] hidden_accounts`
/// stores this one.
pub(crate) fn tab_report_id(config: &Config, tab: &TabId) -> String {
    if let TabSource::Custom { id, .. } = &tab.source
        && let Some(provider) = config.custom_by_id(id)
    {
        return provider.report_id();
    }
    tab_id(tab)
}

/// The accounts the TUI Settings overlay offers an on/off row for, as
/// `(report id, label)` in tab order. `tabs` is the list before
/// `[ui] hidden_accounts` applies.
///
/// A named account gets a row, and so does the default account of a provider
/// that has named ones. A provider with only its default account gets none:
/// its own `enabled` switch already is that control. Whatever the list names
/// gets a row regardless, so an entry can always be turned on again — by its
/// bare id when no tab stands behind it (its provider is off, a status-line
/// session, a leftover).
pub(crate) fn account_switch_rows(config: &Config, tabs: &[TabId]) -> Vec<(String, String)> {
    let has_named_accounts = |tab: &TabId| {
        tab.account.is_some()
            || tab.vendor_id().is_some_and(|vendor| {
                tabs.iter()
                    .any(|other| other.account.is_some() && other.vendor_id() == Some(vendor))
            })
    };
    let mut rows: Vec<(String, String)> = tabs
        .iter()
        .map(|tab| (tab, tab_report_id(config, tab)))
        .filter(|(tab, id)| has_named_accounts(tab) || config.ui.is_account_hidden(id))
        .map(|(tab, id)| (id, tab_display_name(tab)))
        .collect();
    for id in &config.ui.hidden_accounts {
        if !rows.iter().any(|(listed, _)| listed == id) {
            rows.push((id.clone(), crate::display::sanitize_untrusted_field(id)));
        }
    }
    rows
}

fn tab_name(tab: &TabId) -> String {
    match &tab.source {
        TabSource::Builtin(vendor) => format_tab_name(tab, vendor.slug()),
        TabSource::Custom { name, .. } => format_tab_name(tab, name),
    }
}

fn tab_display_name(tab: &TabId) -> String {
    match &tab.source {
        TabSource::Builtin(vendor) => format_tab_name(tab, vendor.display_name()),
        TabSource::Custom { name, .. } => format_tab_name(tab, name),
    }
}

/// The `{vendor_short}` code: the vendor's own for a built-in, the configured
/// `short_name` for a custom provider.
fn tab_short_name(tab: &TabId) -> String {
    match &tab.source {
        TabSource::Builtin(vendor) => vendor.short_name().to_string(),
        TabSource::Custom { short_name, .. } => {
            crate::display::sanitize_untrusted_field(short_name)
        }
    }
}

/// The bar glyph: the vendor's own for a built-in. A custom provider has no
/// glyph of its own, so its `short_name` stands in, as Zai and Kimi's do.
fn tab_icon(tab: &TabId) -> String {
    match &tab.source {
        TabSource::Builtin(vendor) => vendor.bar_icon().to_string(),
        TabSource::Custom { short_name, .. } => {
            crate::display::sanitize_untrusted_field(short_name)
        }
    }
}

/// The provider whose mark draws this entry. Built-in tabs carry everything
/// needed to derive it; a custom tab's optional brand stays in `Config` rather
/// than widening the public `TabSource` enum and is attached by
/// `entry_from_state_with_config`.
fn tab_brand(tab: &TabId) -> Option<String> {
    match &tab.source {
        TabSource::Builtin(vendor) => Some(vendor.slug().to_string()),
        TabSource::Custom { .. } => None,
    }
}

fn format_tab_name(tab: &TabId, vendor_name: &str) -> String {
    let name = match &tab.account {
        // Mark a Desktop-sourced account so a mixed CLI+Desktop setup is legible;
        // for a Desktop-only user every Claude row simply reads "· <label> (desktop)".
        Some(account) if tab.desktop => format!("{vendor_name} · {account} (desktop)"),
        Some(account) => format!("{vendor_name} · {account}"),
        None => vendor_name.to_string(),
    };
    crate::display::sanitize_untrusted_field(&name)
}

/// Resolve the `primary` the report should name to an id `entries` actually
/// carries.
///
/// `config.ui.primary` is a vendor slug, but with named accounts the entry
/// ids are `vendor@account`, so the raw slug names an id no entry has —
/// `primary: "anthropic"` next to `anthropic@claude-me`. The first entry of
/// that vendor (the bare slug, or the first `{slug}@…` account) wins; a slug
/// with no matching entry is kept as-is, because the config naming a
/// disabled or absent vendor is information worth reporting, not something
/// to paper over with a guess. `None` (unset) stays `None`.
fn resolve_primary(primary: Option<&str>, entries: &[Entry]) -> Option<String> {
    primary.map(|slug| {
        // The `@` suffix keeps a slug that is a prefix of another vendor's
        // ("openai" vs "openrouter") from matching that vendor's accounts.
        entries
            .iter()
            .find(|entry| entry.id == slug || entry.id.starts_with(&format!("{slug}@")))
            .map(|entry| entry.id.clone())
            .unwrap_or_else(|| slug.to_string())
    })
}

/// In-process reports share the CLI's pace calculation, but only an explicit
/// `usage --json --trend` may sample the local history.
fn render_snapshot(
    mut entries: Vec<Entry>,
    now: DateTime<Utc>,
    render: impl FnOnce(&[Entry]) -> String,
) -> String {
    annotate_usage(&mut entries, None, now);
    render(&entries)
}

#[cfg(test)]
fn render_json_for_primary(entries: &[Entry], primary: Option<&str>) -> String {
    render_json_document(entries, primary, None)
}

fn render_json_document(
    entries: &[Entry],
    primary: Option<&str>,
    overview: Option<&[&str]>,
) -> String {
    render_json_value(entries, primary, overview).to_string()
}

fn render_json_value(
    entries: &[Entry],
    primary: Option<&str>,
    overview: Option<&[&str]>,
) -> serde_json::Value {
    let mut value = json!({
        "schema_version": USAGE_SCHEMA_VERSION,
        "primary": resolve_primary(primary, entries),
        "entries": json_rows(entries),
    });
    if let Some(order) = overview {
        value["overview_vendors"] = json!(order);
    }
    value
}

/// What `usage --json` prints. Without `priorities` it is exactly
/// `render_json_document`; with them the ranking is added to the same
/// in-memory document, recording readings in `history_dir`.
async fn usage_json(
    entries: &[Entry],
    primary: Option<&str>,
    overview: Option<&[&str]>,
    priorities: Option<crate::recommendation::Options>,
    history_dir: Option<std::path::PathBuf>,
    now: DateTime<Utc>,
) -> String {
    match priorities {
        None => render_json_document(entries, primary, overview),
        Some(options) => crate::recommendation::attach_priorities(
            render_json_value(entries, primary, overview),
            options,
            history_dir,
            now,
        )
        .await
        .to_string(),
    }
}

/// The single-entry shape: the same rows, without a `primary` the caller
/// did not ask about.
fn render_json_entries(entries: &[Entry]) -> String {
    json!({
        "schema_version": USAGE_SCHEMA_VERSION,
        "entries": json_rows(entries),
    })
    .to_string()
}

fn json_rows(entries: &[Entry]) -> Vec<serde_json::Value> {
    entries
        .iter()
        .map(|entry| {
            let metrics = entry
                .sections
                .iter()
                .filter_map(|section| match section {
                    ReportSection::Metric {
                        label,
                        percent,
                        value,
                        detail,
                        headline,
                        severity,
                        reset_at,
                        window_secs,
                        elapsed_percent,
                        projected_percent,
                        runs_out_at,
                        spark,
                        spark_points,
                        group,
                        regen,
                        percent_precise,
                        reading,
                        model_pool,
                    } => {
                        let mut metric = json!({
                            "label": label,
                            "percent": percent,
                            "value": value,
                            "detail": detail,
                            "headline": headline,
                            "severity": severity,
                            "reset_at": reset_at,
                        });
                        // Same rule as the `sections` serializer: absent, not null.
                        if let Some(secs) = window_secs {
                            metric["window_secs"] = json!(secs);
                        }
                        if let Some(elapsed) = elapsed_percent {
                            metric["elapsed_percent"] = json!(elapsed);
                        }
                        if let Some(projected) = projected_percent {
                            metric["projected_percent"] = json!(projected);
                        }
                        if let Some(runs_out) = runs_out_at {
                            metric["runs_out_at"] = json!(runs_out);
                        }
                        if let Some(spark) = spark {
                            metric["spark"] = json!(spark);
                        }
                        if let Some(points) = spark_points {
                            metric["spark_points"] = json!(points);
                        }
                        if let Some(group) = group {
                            metric["group"] = json!(group);
                        }
                        if let Some(regen) = regen {
                            metric["regen"] = json!(regen);
                        }
                        if let Some(precise) = percent_precise {
                            metric["percent_precise"] = json!(precise);
                        }
                        if let Some(reading) = reading {
                            metric["reading"] = json!(reading);
                        }
                        if *model_pool {
                            metric["model_pool"] = json!(true);
                        }
                        Some(metric)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let mut row = json!({
                "id": entry.id,
                "name": entry.name,
                "display_name": entry.display_name,
                "short_name": entry.short_name,
                "icon": entry.icon,
                "plan": entry.plan,
                "status": if entry.error.is_some() { "error" } else { "ready" },
                "error": entry.error,
                "stale": entry.stale,
                "fetched_at": entry.fetched_at,
                "reset_credits": entry.reset_credits,
                "metrics": metrics,
                "sections": entry.sections,
            });
            // Optional additive fields are absent, not null, so older and
            // newer producers keep the documented tolerant JSON contract.
            if let Some(brand) = &entry.brand {
                row["brand"] = json!(brand);
                // Follows the brand, so a `[[custom]]` provider that borrowed
                // a built-in's mark also borrows its color.
                if let Some(color) = crate::vendor::VendorId::from_slug(brand)
                    .and_then(crate::vendor::VendorId::brand_color)
                {
                    row["brand_color"] = json!(color);
                }
            }
            if let Some(activity) = &entry.activity {
                row["activity"] = json!({
                    "working": activity.working,
                    "waiting": activity.waiting,
                });
            }
            if let Some(incident) = &entry.incident {
                row["incident"] = json!(incident);
            }
            row
        })
        .collect()
}

/// Width of the right-aligned value column in the text report.
const VALUE_WIDTH: usize = 9;

/// Separator between the parts of a metric's detail
/// (`Resets in 3h 15m · 34% elapsed · 19pts under`).
const DETAIL_SEPARATOR: &str = " · ";

/// Column widths for the `·`-separated parts of metric details, so the parts
/// line up down the whole report: `Resets in 3d 3h` and `Resets in 1h 25m`
/// differ in width, and without padding every part after them drifts.
///
/// Widths are kept per part count, so rows of the same shape (every Claude
/// window: reset · elapsed · pace) align with each other without a
/// differently shaped row (Cursor's four-part detail) pushing them apart.
struct DetailColumns {
    widths: std::collections::HashMap<usize, Vec<usize>>,
}

impl DetailColumns {
    fn new(entries: &[Entry]) -> Self {
        let mut widths: std::collections::HashMap<usize, Vec<usize>> =
            std::collections::HashMap::new();
        let details = entries
            .iter()
            .filter(|entry| entry.error.is_none())
            .flat_map(|entry| entry.sections.iter())
            .filter_map(|section| match section {
                ReportSection::Metric { detail, .. } if !detail.is_empty() => Some(detail),
                _ => None,
            });
        for detail in details {
            let parts: Vec<&str> = detail.split(DETAIL_SEPARATOR).collect();
            let row = widths
                .entry(parts.len())
                .or_insert_with(|| vec![0; parts.len()]);
            for (width, part) in row.iter_mut().zip(&parts) {
                *width = (*width).max(crate::display::text_width(part));
            }
        }
        Self { widths }
    }

    /// `detail` with every part but the last padded to its column width. The
    /// last part is left as is so no line ends in trailing spaces.
    fn align(&self, detail: &str) -> String {
        let parts: Vec<&str> = detail.split(DETAIL_SEPARATOR).collect();
        let Some(widths) = self.widths.get(&parts.len()) else {
            return detail.to_string();
        };
        let last = parts.len() - 1;
        parts
            .iter()
            .zip(widths)
            .enumerate()
            .map(|(i, (part, &width))| {
                if i == last {
                    (*part).to_string()
                } else {
                    crate::display::pad_end(part, width)
                }
            })
            .collect::<Vec<_>>()
            .join(DETAIL_SEPARATOR)
    }
}

fn render_text(entries: &[Entry]) -> String {
    // Widest label across every entry, so the value column lines up down the
    // whole report rather than per-section.
    let width = entries
        .iter()
        .flat_map(|entry| entry.sections.iter())
        .filter_map(ReportSection::label)
        .map(crate::display::text_width)
        .max()
        .unwrap_or(0);
    let details = DetailColumns::new(entries);

    let mut out = String::new();
    for entry in entries {
        out.push_str(&entry.name);
        if let Some(plan) = &entry.plan {
            out.push_str(&format!("   {plan}"));
        }
        out.push('\n');
        if let Some(error) = &entry.error {
            out.push_str(&format!("  ! {error}\n\n"));
            continue;
        }
        if !entry
            .sections
            .iter()
            .any(|section| !matches!(section, ReportSection::Spacer))
        {
            out.push_str("  (nothing reported)\n\n");
            continue;
        }
        let mut body = String::new();
        let mut pending_spacer = false;
        for section in &entry.sections {
            if matches!(section, ReportSection::Spacer) {
                pending_spacer |= !body.is_empty();
                continue;
            }
            if pending_spacer {
                body.push('\n');
                pending_spacer = false;
            }
            match section {
                ReportSection::Metric {
                    label,
                    value,
                    detail,
                    ..
                } => {
                    let label = crate::display::pad_end(label, width);
                    // A value too wide for the value column (`R$0.00 of
                    // R$450.00`) starts in the detail column instead of
                    // pushing its detail out of line.
                    let value = if crate::display::text_width(value) <= VALUE_WIDTH {
                        crate::display::pad_start(value, VALUE_WIDTH)
                    } else {
                        format!("{}   {value}", " ".repeat(VALUE_WIDTH))
                    };
                    if detail.is_empty() {
                        body.push_str(&format!("  {label}  {value}\n"));
                    } else {
                        let detail = details.align(detail);
                        body.push_str(&format!("  {label}  {value}   {detail}\n"));
                    }
                }
                ReportSection::Text { label, value, .. } => {
                    if label.is_empty() {
                        body.push_str(&format!("  {}\n", value.trim_start()));
                    } else if value.is_empty() {
                        body.push_str(&format!("  {label}\n"));
                    } else {
                        // A short value (an amount, a reset countdown)
                        // sits right-aligned in the value column like a
                        // percentage; free text starts in the detail column.
                        let label = crate::display::pad_end(label, width);
                        if crate::display::text_width(value) <= VALUE_WIDTH {
                            let value = crate::display::pad_start(value, VALUE_WIDTH);
                            body.push_str(&format!("  {label}  {value}\n"));
                        } else {
                            let gap = " ".repeat(VALUE_WIDTH);
                            body.push_str(&format!("  {label}  {gap}   {value}\n"));
                        }
                    }
                }
                ReportSection::Block { label, body: lines } => {
                    body.push_str(&format!("  {label}\n"));
                    for line in lines {
                        body.push_str(&format!("    {line}\n"));
                    }
                }
                ReportSection::Spacer => unreachable!(),
            }
        }
        out.push_str(&body);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::ReadyTab;
    use crate::usage::{
        CursorCreditGrant, CursorSnapshot, DeepseekSnapshot, KimiSnapshot, KiroSnapshot,
        OpenAiSnapshot, OpenAiSource, OpenRouterSnapshot, ResetCredit, ResetCredits,
        SuperGrokPeriod, SuperGrokSnapshot, SyntheticSnapshot, UsageWindow, VendorSnapshot,
    };
    use crate::vendor::VendorId;

    fn entry(name: &str, sections: Vec<ReportSection>) -> Entry {
        Entry {
            id: name.into(),
            name: name.into(),
            display_name: name.into(),
            short_name: VendorId::Anthropic.short_name().into(),
            icon: VendorId::Anthropic.bar_icon().into(),
            brand: Some(VendorId::Anthropic.slug().into()),
            plan: Some("Claude Max 20x".into()),
            sections,
            error: None,
            stale: false,
            fetched_at: None,
            reset_credits: None,
            activity: None,
            incident: None,
        }
    }

    fn metric(label: &str, percent: u16, value: &str, detail: &str) -> ReportSection {
        ReportSection::Metric {
            label: label.into(),
            percent,
            value: value.into(),
            detail: detail.into(),
            headline: "percent".into(),
            severity: "mid".into(),
            reset_at: None,
            window_secs: None,
            elapsed_percent: None,
            projected_percent: None,
            runs_out_at: None,
            spark: None,
            spark_points: None,
            group: None,
            regen: None,
            percent_precise: None,
            reading: None,
            model_pool: false,
        }
    }

    #[test]
    fn trend_is_opt_in_and_skips_stale_errors_and_context_rows() {
        let now = "2026-11-23T12:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let section = || {
            let mut section = metric("Weekly (7d)", 12, "12%", "");
            if let ReportSection::Metric {
                reset_at,
                window_secs,
                ..
            } = &mut section
            {
                *reset_at = Some(now + chrono::Duration::days(4));
                *window_secs = Some(604_800);
            }
            section
        };
        let mut entries = [
            entry("fresh", vec![section()]),
            entry("stale", vec![section()]),
            entry("failed", vec![section()]),
            entry("context", vec![section()]),
        ];
        entries[1].stale = true;
        entries[2].error = Some("not available".into());
        if let ReportSection::Metric { group, .. } = &mut entries[3].sections[0] {
            *group = Some(SESSIONS_GROUP.into());
        }
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("trend-cache");
        for step in 0..3 {
            annotate_usage(
                &mut entries,
                None,
                now + chrono::Duration::seconds(step * 60),
            );
        }
        assert!(!directory.exists());
        let plain = json_rows(&entries);
        let row = &plain[0]["sections"][0];
        assert_eq!(row["elapsed_percent"], 42);
        assert_eq!(row["projected_percent"], 27);
        assert!(row.get("spark").is_none());
        assert!(row.get("spark_points").is_none());
        for step in 0..3 {
            annotate_usage(
                &mut entries,
                Some(&directory),
                now + chrono::Duration::seconds(step * 60),
            );
        }
        let rows = json_rows(&entries);
        assert_eq!(rows[0]["sections"][0]["spark"], "▁▁▁");
        assert_eq!(rows[0]["sections"][0]["spark_points"], json!([12, 12, 12]));
        for row in &rows[1..] {
            assert!(row["sections"][0].get("elapsed_percent").is_none());
            assert!(row["sections"][0].get("projected_percent").is_none());
            assert!(row["sections"][0].get("spark").is_none());
            assert!(row["sections"][0].get("spark_points").is_none());
        }
        let state: serde_json::Value =
            serde_json::from_slice(&std::fs::read(directory.join("history.json")).unwrap())
                .unwrap();
        assert_eq!(state["series"].as_object().unwrap().len(), 1);
    }

    #[test]
    fn trend_keeps_same_named_session_and_weekly_pools_separate() {
        let tab = TabId::vendor(VendorId::Antigravity);
        let (mut account, _, now) = antigravity_readings();
        // With distant resets the two series used to clear each other. When
        // both windows end together, one percentage overwrote the other.
        for weekly_reset in [chrono::Duration::days(7), chrono::Duration::hours(5)] {
            let temp = tempfile::tempdir().unwrap();
            account.snapshot.weekly.as_mut().unwrap().resets_at = Some(now + weekly_reset);
            let mut rows = Vec::new();
            for step in 0..3 {
                let at = now + chrono::Duration::minutes(5 * i64::from(step));
                account.updated_at = at;
                account.snapshot.session.as_mut().unwrap().utilization_pct = 10 + step;
                account.snapshot.weekly.as_mut().unwrap().utilization_pct = 60 + step;
                let mut entries = [entry_from_antigravity_account(&tab, &account, at)];
                annotate_usage(&mut entries, Some(temp.path()), at);
                rows = json_rows(&entries);
            }
            let metrics = &rows[0]["metrics"];
            assert_eq!(metrics[0]["label"], "Gemini");
            assert_eq!(metrics[1]["label"], "Gemini");
            assert_eq!(metrics[0]["spark_points"], json!([10, 11, 12]));
            assert_eq!(metrics[1]["spark_points"], json!([60, 61, 62]));
        }
    }

    #[test]
    fn trend_keeps_the_budget_across_a_partial_refill() {
        let now = "2026-11-23T12:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let mut entries = [entry("synthetic", Vec::new())];
        // A 2% refill after eight minutes moves the next tick 202 minutes
        // ahead. It does not start a new weekly budget.
        for (minute, used, tick) in [(0, 30, 8), (5, 31, 8), (10, 29, 210)] {
            let mut section = metric("Weekly credits", used, "", "");
            if let ReportSection::Metric {
                reset_at, regen, ..
            } = &mut section
            {
                *reset_at = Some(now + chrono::Duration::minutes(tick));
                *regen = Some("2%".into());
            }
            entries[0].sections = vec![section];
            let at = now + chrono::Duration::minutes(minute);
            annotate_usage(&mut entries, Some(temp.path()), at);
        }
        let rows = json_rows(&entries);
        let weekly = &rows[0]["metrics"][0];
        assert_eq!(weekly["spark_points"], json!([30, 31, 29]));
        assert_eq!(
            weekly["reset_at"],
            json!(now + chrono::Duration::minutes(210))
        );
        assert_eq!(weekly["regen"], "2%");
    }

    #[test]
    fn a_reset_that_jitters_between_fetches_keeps_one_trend() {
        // Successive fetches report the same window's reset a fraction of a
        // second apart (see `notify::RESET_MOVE_TOLERANCE_SECS`), here across
        // a second boundary.
        let now = "2026-11-23T12:00:00Z".parse::<DateTime<Utc>>().unwrap();
        // 14:59:59.661, so the later readings land past 15:00:00.
        let reset = now + chrono::Duration::milliseconds(10_799_661);
        let temp = tempfile::tempdir().unwrap();
        let mut entries = [entry("claude", Vec::new())];
        let readings = [(10, 0), (14, 488), (18, 700)];
        for (step, (percent, jitter)) in readings.into_iter().enumerate() {
            let mut section = metric("Session (5h)", percent, "", "");
            if let ReportSection::Metric {
                reset_at,
                window_secs,
                ..
            } = &mut section
            {
                *reset_at = Some(reset + chrono::Duration::milliseconds(jitter));
                *window_secs = Some(18_000);
            }
            entries[0].sections = vec![section];
            let at = now + chrono::Duration::minutes(5 * step as i64);
            annotate_usage(&mut entries, Some(temp.path()), at);
        }
        let rows = json_rows(&entries);
        assert_eq!(rows[0]["sections"][0]["spark_points"], json!([10, 14, 18]));
    }

    #[test]
    fn pace_uses_precise_elapsed_time_and_only_an_active_known_window() {
        let now = "2026-11-23T12:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let after = |millis| Some(now + chrono::Duration::milliseconds(millis));
        assert_eq!(
            usage_pace(10.0, after(89_500), Some(100), now),
            (Some(10), Some(95))
        );
        assert_eq!(
            usage_pace(10.0, after(90_001), Some(100), now),
            (Some(9), None)
        );
        assert_eq!(
            usage_pace(0.0, after(50_000), Some(100), now),
            (Some(50), None)
        );
        assert_eq!(
            usage_pace(200.0, after(90_000), Some(100), now),
            (Some(10), Some(999))
        );
        assert_eq!(usage_pace(10.0, after(50_000), None, now), (None, None));
        assert_eq!(usage_pace(10.0, None, Some(100), now), (None, None));
        assert_eq!(usage_pace(10.0, after(0), Some(100), now), (None, None));
        assert_eq!(usage_pace(10.0, after(-100), Some(100), now), (None, None));
    }

    #[test]
    fn annotate_emits_runs_out_at_only_when_pace_exhausts_before_reset() {
        let now = "2026-11-23T12:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let make_metric = |label: &str, pct: u16, rem_hours: i64| {
            let mut section = metric(label, pct, &format!("{pct}%"), "");
            if let ReportSection::Metric {
                reset_at,
                window_secs,
                ..
            } = &mut section
            {
                *reset_at = Some(now + chrono::Duration::hours(rem_hours));
                *window_secs = Some(18_000);
            }
            section
        };
        let mut entries = [entry(
            "claude",
            vec![
                // 50% used after 1h of 5h -> runs out in 1h (13:00:00Z)
                make_metric("Fast", 50, 4),
                // 20% used after 2h of 5h -> lasts until reset -> no runs_out_at
                make_metric("Calm", 20, 3),
                // 100% already spent -> no runs_out_at
                make_metric("Spent", 100, 3),
            ],
        )];
        annotate_usage(&mut entries, None, now);
        let rows = json_rows(&entries);
        let sections = rows[0]["sections"].as_array().unwrap();
        let metrics = rows[0]["metrics"].as_array().unwrap();
        assert_eq!(sections[0]["runs_out_at"], json!("2026-11-23T13:00:00Z"));
        assert_eq!(metrics[0]["runs_out_at"], json!("2026-11-23T13:00:00Z"));
        assert!(sections[1].get("runs_out_at").is_none());
        assert!(metrics[1].get("runs_out_at").is_none());
        assert!(sections[2].get("runs_out_at").is_none());
        assert!(metrics[2].get("runs_out_at").is_none());
    }

    fn antigravity_account(index: usize) -> crate::antigravity::statusline::AccountSession {
        let hash = format!("{:012x}{:052x}", index + 1, index + 1);
        crate::antigravity::statusline::AccountSession {
            id_suffix: hash[..12].into(),
            masked_email: "a***@example.com".to_string(),
            updated_at: Utc::now(),
            snapshot: crate::usage::AntigravitySnapshot {
                plan: "Pro".into(),
                account: hash,
                source: crate::usage::AntigravitySource::Statusline,
                session: None,
                weekly: None,
                third_party_session: None,
                third_party_weekly: None,
                model_pools: Vec::new(),
            },
        }
    }

    #[test]
    fn keeps_single_default_target_without_active_accounts() {
        let tabs = [TabId::vendor(VendorId::Antigravity)];
        let targets = expand_antigravity_tabs(&tabs, &[]);
        assert_eq!(targets.len(), 1);
        assert_eq!(report_target_id(&targets[0]), "antigravity");
    }

    #[test]
    fn replaces_default_target_with_two_three_and_five_accounts() {
        let tabs = [TabId::vendor(VendorId::Antigravity)];
        for count in [2, 3, 5] {
            let accounts = (0..count).map(antigravity_account).collect::<Vec<_>>();
            let targets = expand_antigravity_tabs(&tabs, &accounts);
            assert_eq!(targets.len(), count);
            assert!(
                targets
                    .iter()
                    .all(|target| report_target_id(target).starts_with("antigravity@"))
            );
        }
    }

    #[test]
    fn does_not_expand_when_antigravity_is_disabled() {
        let tabs = [TabId::vendor(VendorId::Anthropic)];
        let targets =
            expand_antigravity_tabs(&tabs, &[antigravity_account(0), antigravity_account(1)]);
        assert_eq!(targets.len(), 1);
        assert_eq!(report_target_id(&targets[0]), "anthropic");
    }

    #[test]
    fn report_filter_selects_only_the_requested_provider_and_account() {
        let targets = vec![
            ReportTarget::Tab(TabId::vendor(VendorId::Anthropic)),
            ReportTarget::Tab(TabId::account_for(VendorId::Anthropic, "work")),
            ReportTarget::Tab(TabId::account_for(VendorId::Openai, "work")),
            ReportTarget::Tab(TabId {
                source: TabSource::Custom {
                    id: "local".into(),
                    name: "Local".into(),
                    short_name: "loc".into(),
                },
                account: None,
                desktop: false,
            }),
        ];
        let ids =
            |selected: Vec<ReportTarget>| selected.iter().map(report_target_id).collect::<Vec<_>>();
        assert_eq!(
            ids(report_targets_for_filter(&targets, "anthropic", None)),
            ["anthropic", "anthropic@work"]
        );
        assert_eq!(
            ids(report_targets_for_filter(
                &targets,
                "anthropic",
                Some("work")
            )),
            ["anthropic@work"]
        );
        assert_eq!(
            ids(report_targets_for_filter(&targets, "custom:local", None)),
            ["custom:local"]
        );
        assert!(report_targets_for_filter(&targets, "openai", Some("missing")).is_empty());
    }

    #[test]
    fn named_target_uses_masked_display_name_and_hashed_id() {
        let tab = TabId::vendor(VendorId::Antigravity);
        let target = expand_antigravity_tabs(&[tab], &[antigravity_account(0)]).remove(0);
        let ReportTarget::AntigravityAccount(tab, account) = &target else {
            panic!("expected named Antigravity account target");
        };
        let entry = entry_from_antigravity_account(tab, account, Utc::now());
        assert_eq!(entry.id, report_target_id(&target));
        assert!(entry.id.starts_with("antigravity@"));
        assert_eq!(entry.display_name, "Antigravity · a***@example.com");
        assert_eq!(entry.fetched_at, Some(account.updated_at));
        assert!(!entry.display_name.contains("account0"));
    }

    fn antigravity_readings() -> (
        crate::antigravity::statusline::AccountSession,
        crate::antigravity::fetch::FetchOutcome,
        DateTime<Utc>,
    ) {
        let now = DateTime::parse_from_rfc3339("2026-11-07T16:50:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let window = |pct, duration| crate::usage::UsageWindow {
            utilization_pct: pct,
            resets_at: Some(now + duration),
            window_duration: duration,
        };
        let mut account = antigravity_account(0);
        account.snapshot.account = crate::antigravity::account_hash("same@example.com");
        account.snapshot.session = Some(window(25, chrono::Duration::hours(5)));
        account.snapshot.weekly = Some(window(0, chrono::Duration::days(7)));
        account.updated_at = now - chrono::Duration::seconds(10);
        let mut snapshot = account.snapshot.clone();
        snapshot.source = crate::usage::AntigravitySource::Local;
        snapshot.account = format!("acct:{}", account.snapshot.account);
        snapshot.session.as_mut().unwrap().utilization_pct = 28;
        let weekly = snapshot.weekly.as_mut().unwrap();
        weekly.utilization_pct = 23;
        weekly.resets_at = Some(now + chrono::Duration::hours(153));
        snapshot.model_pools.push(crate::usage::ModelPoolWindow {
            name: "Gemini 4 Argon".into(),
            window: window(0, chrono::Duration::days(7)),
        });
        let mut live = crate::antigravity::fetch::FetchOutcome::fresh(snapshot);
        live.cache_age = Some(std::time::Duration::from_secs(5));
        (account, live, now)
    }

    // Mutation captured: using the status-line entry unconditionally reports
    // 0% weekly usage and omits Argon despite the same-account live quota.
    #[test]
    fn antigravity_live_quota_replaces_zero_weekly_in_the_report() {
        let (account, live, now) = antigravity_readings();
        let fetched_at = Some(now - chrono::Duration::seconds(5));
        let entry = entry_from_antigravity_reading(
            &TabId::vendor(VendorId::Antigravity),
            &account,
            Some(&live),
            now,
        );
        let value: serde_json::Value =
            serde_json::from_str(&render_json_entries(&[entry])).unwrap();
        let entry = &value["entries"][0];
        assert_eq!(entry["id"], format!("antigravity@{}", account.id_suffix));
        assert_eq!(entry["display_name"], "Antigravity · a***@example.com");
        assert_eq!(entry["fetched_at"], json!(fetched_at));
        let metrics = entry["metrics"].as_array().unwrap();
        assert_eq!(metrics[0]["percent"], 28);
        assert_eq!(metrics[1]["percent"], 23);
        assert_eq!(
            metrics[1]["reset_at"],
            json!(now + chrono::Duration::hours(153))
        );
        assert_eq!(metrics[2]["label"], "Gemini 4 Argon");
        assert_eq!(metrics[2]["percent"], 0);
    }

    #[test]
    fn antigravity_verified_agy_quota_replaces_zero_weekly_in_the_report() {
        let (account, mut live, now) = antigravity_readings();
        live.snapshot.source = crate::usage::AntigravitySource::Agy;
        let entry = entry_from_antigravity_reading(
            &TabId::vendor(VendorId::Antigravity),
            &account,
            Some(&live),
            now,
        );
        let value: serde_json::Value =
            serde_json::from_str(&render_json_entries(&[entry])).unwrap();
        let metrics = value["entries"][0]["metrics"].as_array().unwrap();
        assert_eq!(metrics[1]["percent"], 23);
        assert_eq!(metrics[2]["label"], "Gemini 4 Argon");
        assert_eq!(
            value["entries"][0]["id"],
            format!("antigravity@{}", account.id_suffix)
        );
    }

    // Mutations captured: removing the account, source or freshness guard
    // substitutes another account's quota, an unattributed remote reading,
    // or a stale reading for the active session.
    #[test]
    fn antigravity_unverified_quota_keeps_the_statusline_report() {
        let tab = TabId::vendor(VendorId::Antigravity);
        let (account, original, now) = antigravity_readings();
        let expected = render_json_entries(&[entry_from_antigravity_account(&tab, &account, now)]);
        for rejected in ["account", "remote", "unverified_agy", "stale"] {
            let mut live = original.clone();
            let snapshot = &mut live.snapshot;
            match rejected {
                "account" => snapshot.account = "acct:other".into(),
                "remote" => snapshot.source = crate::usage::AntigravitySource::Remote,
                "unverified_agy" => {
                    snapshot.source = crate::usage::AntigravitySource::Agy;
                    snapshot.account = "acct:credential-fingerprint".into();
                }
                "stale" => live.stale = true,
                _ => unreachable!(),
            }
            let entry = entry_from_antigravity_reading(&tab, &account, Some(&live), now);
            assert_eq!(render_json_entries(&[entry]), expected, "{rejected}");
        }
        assert_eq!(
            render_json_entries(&[entry_from_antigravity_reading(&tab, &account, None, now)]),
            expected,
        );
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    #[ignore = "reads the configured account and live Antigravity quota"]
    async fn antigravity_live_account_report_matches_complete_quota() {
        let config = Config::load().unwrap();
        let client = crate::widget::run::http_client().unwrap();
        let tab = TabId::vendor(VendorId::Antigravity);
        let mut state = crate::tui::app::refresh_one(&client, &config, &tab, Freshness::Wire).await;
        let TabState::Ready(ready) = &state else {
            panic!("a working Antigravity quota source is required");
        };
        let crate::usage::VendorSnapshot::Antigravity(snapshot) = &ready.snapshot else {
            unreachable!();
        };
        assert!(!ready.stale);
        let (identity, cli_reference) =
            match snapshot.source {
                crate::usage::AntigravitySource::Local => (
                    snapshot.account.strip_prefix("acct:").map(str::to_owned),
                    None,
                ),
                crate::usage::AntigravitySource::Agy => {
                    let raw = crate::antigravity::credential::read()
                        .unwrap()
                        .expect("the agy sign-in must identify its account");
                    let token = crate::antigravity::credential::parse_keyring_blob(&raw).unwrap();
                    let root = crate::cache::Cache::for_vendor("antigravity").unwrap();
                    let cache =
                        crate::cache::Cache::at(root.dir().join("agy").join(&token.fingerprint));
                    let reading =
                        crate::antigravity::fetch::fetch_snapshot_at(
                            &client,
                            &cache,
                            std::time::Duration::from_secs(60),
                            None,
                            crate::antigravity::fetch::RemoteOverride {
                                local_bases: Some(Vec::new()),
                                agy: config.antigravity.agy_binary.as_ref().map_or(
                                    crate::antigravity::agy::AgyCommand::Discover,
                                    |path| crate::antigravity::agy::AgyCommand::At(path.clone()),
                                ),
                                ..Default::default()
                            },
                            Utc::now(),
                        )
                        .await
                        .unwrap();
                    assert!(!reading.stale);
                    assert_eq!(
                        reading.snapshot.source,
                        crate::usage::AntigravitySource::Agy
                    );
                    (token.account_hash, Some(reading))
                }
                other => panic!("a local or agy quota source is required, got {other:?}"),
            };
        let identity = identity.expect("the complete quota must identify its account");
        if let Some(reading) = cli_reference {
            // The CLI's unused windows slide with the clock. Compare with
            // the exact complete reading the consumer will use, rather than
            // an independent default-cache refresh taken seconds earlier.
            state = TabState::Ready(Box::new(crate::tui::app::ReadyTab {
                snapshot: crate::usage::VendorSnapshot::Antigravity(reading.snapshot),
                stale: false,
                last_error: None,
                fetched_at: Some(Utc::now()),
                display: crate::balance::DisplayPrefs::default(),
            }));
        }
        let accounts = crate::antigravity::statusline::active_accounts().unwrap();
        let account = accounts
            .iter()
            .find(|account| identity == account.snapshot.account)
            .expect("the quota source must match a running status-line account");
        let expected: serde_json::Value =
            serde_json::from_str(&render_json_entries(&[entry_from_state(
                &tab,
                &state,
                Utc::now(),
            )]))
            .unwrap();
        let actual: serde_json::Value = serde_json::from_str(
            &collect_entry_json(&format!("antigravity@{}", account.id_suffix))
                .await
                .unwrap(),
        )
        .unwrap();
        let readings = |document: &serde_json::Value| {
            document["entries"][0]["metrics"]
                .as_array()
                .unwrap()
                .iter()
                .map(|metric| {
                    json!({
                        "label": metric["label"],
                        "percent": metric["percent"],
                        "reset_at": metric["reset_at"],
                    })
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(readings(&actual), readings(&expected));
        println!(
            "verified Antigravity account metrics: {}",
            json!(readings(&actual))
        );
    }

    #[test]
    fn usage_json_contains_one_entry_per_distinct_active_account() {
        let tabs = [TabId::vendor(VendorId::Antigravity)];
        let accounts = (0..3).map(antigravity_account).collect::<Vec<_>>();
        let targets = expand_antigravity_tabs(&tabs, &accounts);
        let entries = targets
            .iter()
            .map(|target| {
                let ReportTarget::AntigravityAccount(tab, account) = target else {
                    panic!("expected named account target");
                };
                entry_from_antigravity_account(tab, account, Utc::now())
            })
            .collect::<Vec<_>>();
        let value: serde_json::Value =
            serde_json::from_str(&render_json_entries(&entries)).unwrap();
        assert_eq!(value["entries"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn usage_json_marks_old_but_active_antigravity_snapshot_stale() {
        let tab = TabId::vendor(VendorId::Antigravity);
        let mut account = antigravity_account(0);
        account.updated_at = Utc::now() - chrono::Duration::minutes(16);
        let entry = entry_from_antigravity_account(&tab, &account, Utc::now());
        let value: serde_json::Value =
            serde_json::from_str(&render_json_entries(&[entry])).unwrap();

        assert_eq!(value["entries"].as_array().unwrap().len(), 1);
        assert_eq!(value["entries"][0]["stale"], true);
    }

    #[test]
    fn usage_json_never_contains_raw_email() {
        let tab = TabId::vendor(VendorId::Antigravity);
        let ReportTarget::AntigravityAccount(tab, account) =
            expand_antigravity_tabs(&[tab], &[antigravity_account(0)]).remove(0)
        else {
            panic!("expected named account target");
        };
        let entry = entry_from_antigravity_account(&tab, &account, Utc::now());
        let json = render_json_entries(&[entry]);
        assert!(!json.contains("account0@example.com"));
        assert!(json.contains("a***@example.com"));
    }

    /// #453: a per-model pool's row says so, in `sections` and in the
    /// `metrics` view alike; a shared window carries no such field at all.
    #[test]
    fn usage_json_marks_only_the_model_pool_row() {
        let tab = TabId::vendor(VendorId::Antigravity);
        let mut account = antigravity_account(0);
        let window = |utilization_pct, window_duration| crate::usage::UsageWindow {
            utilization_pct,
            resets_at: Some(Utc::now() + chrono::Duration::hours(2)),
            window_duration,
        };
        let week = chrono::Duration::days(7);
        account.snapshot.session = Some(window(55, chrono::Duration::hours(5)));
        account.snapshot.weekly = Some(window(39, week));
        account
            .snapshot
            .model_pools
            .push(crate::usage::ModelPoolWindow {
                name: "Gemini 4 Argon".into(),
                window: window(100, week),
            });
        let entry = entry_from_antigravity_account(&tab, &account, Utc::now());
        let value: serde_json::Value =
            serde_json::from_str(&render_json_entries(&[entry])).unwrap();

        let entry = &value["entries"][0];
        let metrics: Vec<&serde_json::Value> = entry["sections"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|section| section["type"] == "metric")
            .chain(entry["metrics"].as_array().unwrap())
            .collect();
        assert_eq!(metrics.len(), 6);
        for metric in metrics {
            let pool = metric["label"] == "Gemini 4 Argon";
            assert_eq!(
                metric.get("model_pool"),
                pool.then_some(&serde_json::Value::Bool(true)),
                "{metric}"
            );
        }
    }

    #[test]
    fn collect_entry_json_resolves_statusline_account() {
        let tab = TabId::vendor(VendorId::Antigravity);
        let targets =
            expand_antigravity_tabs(&[tab], &[antigravity_account(0), antigravity_account(1)]);
        let id = report_target_id(&targets[1]);
        let matching = report_targets_matching(&targets, &id);
        assert_eq!(matching.len(), 1);
        assert_eq!(report_target_id(&matching[0]), id);
    }

    #[test]
    fn zero_valid_snapshots_runs_existing_antigravity_fallback() {
        let tabs = [TabId::vendor(VendorId::Antigravity)];
        let targets = expand_antigravity_tabs(&tabs, &[]);
        assert!(matches!(targets.as_slice(), [ReportTarget::Tab(_)]));
    }

    #[test]
    fn accounts_get_a_stable_id_and_a_readable_name() {
        let account = TabId::account("gmail");
        assert_eq!(tab_id(&account), "anthropic@gmail");
        assert_eq!(tab_name(&account), "anthropic · gmail");
        assert_eq!(tab_display_name(&account), "Claude · gmail");

        let plain = TabId::vendor(VendorId::Cursor);
        assert_eq!(tab_id(&plain), "cursor");
        assert_eq!(tab_name(&plain), "cursor");
        assert_eq!(tab_display_name(&plain), "Cursor");

        let openrouter = TabId::account_for(VendorId::Openrouter, "work");
        assert_eq!(tab_id(&openrouter), "openrouter@work");
        assert_eq!(tab_name(&openrouter), "openrouter · work");
        assert_eq!(tab_display_name(&openrouter), "OpenRouter · work");
    }

    /// The Omarchy bar can be set to draw the provider tag and nothing else,
    /// so every entry — a failed one included — has to carry a code, and every
    /// account of one vendor has to carry that vendor's code rather than a
    /// per-account one.
    #[test]
    fn every_entry_carries_its_vendor_short_code() {
        let now = Utc::now();
        let failed = TabState::error("not signed in");

        let account = entry_from_state(&TabId::account("gmail"), &failed, now);
        assert_eq!(account.short_name, "cld");
        let other_account = entry_from_state(&TabId::account("work"), &failed, now);
        assert_eq!(other_account.short_name, account.short_name);

        let cursor = entry_from_state(&TabId::vendor(VendorId::Cursor), &failed, now);
        assert_eq!(cursor.short_name, "cur");
        assert_eq!(cursor.icon, VendorId::Cursor.bar_icon());
        // A built-in vendor is its own brand, so a frontend never has to map
        // the entry id back to a provider to pick the mark.
        assert_eq!(cursor.brand.as_deref(), Some(VendorId::Cursor.slug()));

        let rendered = render_json_for_primary(&[cursor], None);
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        assert_eq!(value["entries"][0]["short_name"], "cur");
        assert_eq!(value["entries"][0]["icon"], VendorId::Cursor.bar_icon());
        assert_eq!(value["entries"][0]["brand"], VendorId::Cursor.slug());
        // Cursor's mark is black or white by design: no color to tint it with.
        assert!(value["entries"][0].get("brand_color").is_none());
    }

    /// The brand color travels with the brand, so every Claude account, and a
    /// `[[custom]]` provider that borrowed Claude's mark, is tinted alike.
    #[test]
    fn brand_color_follows_the_brand_of_each_entry() {
        let now = Utc::now();
        let failed = TabState::error("not signed in");
        let account = entry_from_state(&TabId::account("work"), &failed, now);

        let spec = crate::config::CustomProviderConfig {
            brand: Some("anthropic".into()),
            ..custom_spec("relay", true)
        };
        let config = Config {
            custom: vec![spec],
            ..Default::default()
        };
        let borrowed =
            entry_from_state_with_config(&config, &TabId::custom(&config.custom[0]), &failed, now);
        let plain = entry_from_state_with_config(
            &config,
            &TabId::custom(&crate::config::CustomProviderConfig {
                brand: None,
                ..custom_spec("plain", true)
            }),
            &failed,
            now,
        );

        let value: serde_json::Value =
            serde_json::from_str(&render_json_for_primary(&[account, borrowed, plain], None))
                .unwrap();
        assert_eq!(value["entries"][0]["brand_color"], "#d97757");
        assert_eq!(value["entries"][1]["brand_color"], "#d97757");
        assert!(value["entries"][2].get("brand_color").is_none());
    }

    #[test]
    fn every_metric_reports_its_quota_and_its_reset() {
        let text = render_text(&[entry(
            "anthropic · gmail",
            vec![
                metric("Session (5h)", 29, "29%", "Resets in 0h 50m"),
                metric("Weekly (7d)", 32, "32%", "Resets in 4d 2h"),
            ],
        )]);

        assert!(
            text.contains("anthropic · gmail   Claude Max 20x"),
            "{text}"
        );
        assert!(text.contains("29%   Resets in 0h 50m"), "{text}");
        assert!(text.contains("32%   Resets in 4d 2h"), "{text}");
    }

    /// Labels are padded to one width across the whole report, so the columns
    /// still line up when a later entry has a longer label than the first.
    #[test]
    fn value_columns_align_across_entries() {
        let text = render_text(&[
            entry("a", vec![metric("S", 1, "1%", "")]),
            entry("b", vec![metric("A very long label", 2, "2%", "")]),
        ]);
        let columns: Vec<usize> = text
            .lines()
            .filter(|line| line.starts_with("  ") && line.contains('%'))
            .map(|line| line.find('%').unwrap())
            .collect();
        assert_eq!(columns.len(), 2);
        assert_eq!(columns[0], columns[1], "{text}");
    }

    /// The same alignment, but with a label whose glyphs are two columns wide.
    /// `format!("{label:width$}")` pads by character count, so a CJK label used
    /// to leave the value column short by one space per ideograph. Note the
    /// column is measured in display width, not byte or char offset — `find`
    /// returns a byte index, which is itself three per ideograph here.
    #[test]
    fn value_columns_align_when_a_label_is_double_width() {
        let text = render_text(&[
            entry("a", vec![metric("セッション", 1, "1%", "")]),
            entry("b", vec![metric("Weekly", 2, "2%", "")]),
        ]);
        let columns: Vec<usize> = text
            .lines()
            .filter(|line| line.starts_with("  ") && line.contains('%'))
            .map(|line| {
                let byte = line.find('%').unwrap();
                crate::display::text_width(&line[..byte])
            })
            .collect();
        assert_eq!(columns.len(), 2);
        assert_eq!(columns[0], columns[1], "{text}");
    }

    /// The parts of a metric detail line up across rows and entries: a reset
    /// countdown of `3d 3h` is narrower than `1h 25m`, and the `·` after it
    /// used to drift with it.
    #[test]
    fn detail_parts_align_across_entries() {
        let text = render_text(&[
            entry(
                "anthropic · a",
                vec![
                    metric(
                        "Session (5h)",
                        21,
                        "21%",
                        "Resets in 1h 25m · 71% elapsed · 50pts under",
                    ),
                    metric(
                        "Weekly (7d)",
                        67,
                        "67%",
                        "Resets in 3d 3h · 5% elapsed · 12pts ahead",
                    ),
                ],
            ),
            entry(
                "anthropic · b",
                vec![metric(
                    "Weekly (7d)",
                    1,
                    "1%",
                    "Resets in 6d 13h · 6% elapsed · 5pts under",
                )],
            ),
        ]);
        let separators: Vec<Vec<usize>> = text
            .lines()
            .filter(|line| line.contains("Resets in"))
            .map(|line| {
                line.match_indices('·')
                    .map(|(byte, _)| crate::display::text_width(&line[..byte]))
                    .collect()
            })
            .collect();
        assert_eq!(separators.len(), 3, "{text}");
        assert!(separators.iter().all(|s| s == &separators[0]), "{text}");
        assert!(text.lines().all(|line| !line.ends_with(' ')), "{text}");
    }

    /// A short text value sits right-aligned in the value column with the
    /// percentages; a long one starts in the detail column.
    #[test]
    fn text_rows_share_the_metric_columns() {
        let text_row = |label: &str, value: &str| ReportSection::Text {
            label: label.into(),
            value: value.into(),
            used_cents: None,
            limit_cents: None,
            percent: None,
            severity: None,
        };
        let text = render_text(&[entry(
            "cursor",
            vec![
                metric("Cursor Models", 7, "7%", "Auto + Composer · 41% elapsed"),
                text_row("Resets", "18d 1h"),
                text_row("HTTP 429", "Rate limited. Please try again later."),
                metric(
                    "Extra usage",
                    0,
                    "R$0.00 of R$450.00",
                    "0% of monthly limit consumed",
                ),
            ],
        )]);
        let column = |needle: &str| {
            let line = text.lines().find(|line| line.contains(needle)).unwrap();
            let byte = line.find(needle).unwrap();
            crate::display::text_width(&line[..byte])
        };
        assert_eq!(column("7%") + 2, column("18d 1h") + 6, "{text}");
        assert_eq!(column("Auto + Composer"), column("Rate limited"), "{text}");
        assert_eq!(column("Auto + Composer"), column("R$0.00 of"), "{text}");
    }

    /// One dead vendor must not hide the others — it reports inline and the
    /// rest still print.
    #[test]
    fn a_failing_entry_is_reported_without_dropping_the_rest() {
        let mut broken = entry("openai", Vec::new());
        broken.error = Some("credentials error: not signed in".into());
        let text = render_text(&[broken, entry("cursor", vec![metric("Auto", 5, "5%", "")])]);

        assert!(
            text.contains("! credentials error: not signed in"),
            "{text}"
        );
        assert!(text.contains("cursor"), "{text}");
        assert!(text.contains("5%"), "{text}");
    }

    #[test]
    fn json_carries_the_percentage_as_a_number() {
        let rendered = render_json_for_primary(
            &[entry(
                "anthropic · gmail",
                vec![metric("Session (5h)", 29, "29%", "Resets in 0h 50m")],
            )],
            None,
        );
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        let first = &value["entries"][0];
        assert_eq!(first["plan"], "Claude Max 20x");
        assert_eq!(first["display_name"], "anthropic · gmail");
        assert_eq!(first["short_name"], "cld");
        assert_eq!(first["metrics"][0]["percent"], 29);
        assert_eq!(first["metrics"][0]["detail"], "Resets in 0h 50m");
        assert!(first["error"].is_null());
        assert_eq!(first["status"], "ready");
        assert_eq!(first["stale"], false);
        assert!(first["fetched_at"].is_null());
        assert_eq!(first["metrics"][0]["severity"], "mid");
        assert!(first["metrics"][0]["reset_at"].is_null());
        assert!(value["primary"].is_null());
    }

    #[test]
    fn json_carries_the_configured_primary_without_reordering_entries() {
        let rendered = render_json_for_primary(
            &[entry("anthropic", Vec::new()), entry("openai", Vec::new())],
            Some("openai"),
        );
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        assert_eq!(value["primary"], "openai");
        assert_eq!(value["entries"][0]["id"], "anthropic");
        assert_eq!(value["entries"][1]["id"], "openai");
        assert!(value.get("overview_vendors").is_none());
    }

    #[test]
    fn json_carries_overview_vendors_only_when_configured() {
        let rendered = render_json_document(
            &[entry("anthropic", Vec::new())],
            None,
            Some(&["openai", "anthropic"]),
        );
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        assert_eq!(value["overview_vendors"], json!(["openai", "anthropic"]));
    }

    /// #228: `config.ui.primary` is a vendor slug, but entry ids carry
    /// account labels for named accounts, so the reported `primary` is
    /// resolved to an id one of the entries actually has.
    #[test]
    fn primary_resolves_to_an_entry_id_the_report_actually_carries() {
        // Bare entries: the slug already is an entry id, so it stays.
        let bare = vec![entry("anthropic", Vec::new()), entry("openai", Vec::new())];
        assert_eq!(
            resolve_primary(Some("anthropic"), &bare),
            Some("anthropic".into())
        );

        // Named accounts only: the first account's entry id is reported, so
        // `primary` names an id `entries` carries.
        let accounts = vec![
            entry("anthropic@claude-me", Vec::new()),
            entry("anthropic@claude-b3", Vec::new()),
        ];
        assert_eq!(
            resolve_primary(Some("anthropic"), &accounts),
            Some("anthropic@claude-me".into())
        );

        // A bare entry wins over accounts of the same vendor: it is the
        // first entry the slug matches.
        let mixed = vec![
            entry("anthropic", Vec::new()),
            entry("anthropic@claude-me", Vec::new()),
        ];
        assert_eq!(
            resolve_primary(Some("anthropic"), &mixed),
            Some("anthropic".into())
        );

        // A slug that prefixes another vendor's name must not match that
        // vendor's entries: the `@` delimiter is what keeps this exact.
        let openrouter = vec![entry("openrouter@work", Vec::new())];
        assert_eq!(
            resolve_primary(Some("openai"), &openrouter),
            Some("openai".into())
        );

        // No matching entry: the config names a disabled or absent vendor,
        // which is worth reporting as-is rather than papering over.
        assert_eq!(
            resolve_primary(Some("cursor"), &accounts),
            Some("cursor".into())
        );

        // Unset stays unset.
        assert_eq!(resolve_primary(None, &accounts), None);
    }

    /// The same resolution as seen through the rendered JSON: consumers may
    /// now treat `primary` as an entry id present in `entries`.
    #[test]
    fn json_primary_resolves_to_the_first_named_account_entry() {
        let rendered = render_json_for_primary(
            &[
                entry("anthropic@claude-me", Vec::new()),
                entry("anthropic@claude-b3", Vec::new()),
            ],
            Some("anthropic"),
        );
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        assert_eq!(value["primary"], "anthropic@claude-me");
        let ids: Vec<&str> = value["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["id"].as_str().unwrap())
            .collect();
        assert!(ids.contains(&value["primary"].as_str().unwrap()));

        // The honest fallback: a primary naming a vendor with no entries
        // keeps the slug instead of picking some other entry.
        let unmatched =
            render_json_for_primary(&[entry("anthropic@claude-me", Vec::new())], Some("cursor"));
        let value: serde_json::Value = serde_json::from_str(&unmatched).unwrap();
        assert_eq!(value["primary"], "cursor");
        assert_eq!(value["entries"][0]["id"], "anthropic@claude-me");
    }

    #[test]
    fn every_json_report_declares_its_schema_version() {
        let aggregate: serde_json::Value = serde_json::from_str(&render_json_for_primary(
            &[entry("anthropic", Vec::new())],
            Some("anthropic"),
        ))
        .unwrap();
        assert_eq!(aggregate["schema_version"], 1);

        let single: serde_json::Value =
            serde_json::from_str(&render_json_entries(&[entry("anthropic", Vec::new())])).unwrap();
        assert_eq!(single["schema_version"], 1);
    }

    #[test]
    fn json_exposes_absolute_resets_and_cache_freshness_additively() {
        let fetched_at = Utc::now() - chrono::Duration::minutes(3);
        let reset_at = Utc::now() + chrono::Duration::days(1);
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Kiro(KiroSnapshot {
                plan: "KIRO POWER".into(),
                used: 4_000.0,
                limit: 10_000.0,
                reset_at: Some(reset_at),
            }),
            stale: true,
            last_error: None,
            fetched_at: Some(fetched_at),
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Kiro), &state, Utc::now());
        let rendered = render_json_for_primary(&[projected], None);
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        let first = &value["entries"][0];

        assert_eq!(first["stale"], true);
        let fetched_rfc3339 = fetched_at.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true);
        let reset_rfc3339 = reset_at.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true);
        assert_eq!(first["fetched_at"], fetched_rfc3339);
        assert_eq!(first["metrics"][0]["reset_at"], reset_rfc3339);
        assert_eq!(first["sections"][1]["reset_at"], reset_rfc3339);
        assert_eq!(first["metrics"][0]["severity"], "low");
        // Kiro states a reset but not how long its window is; a frontend
        // must not be handed a length to pace against.
        assert!(first["metrics"][0]["window_secs"].is_null());
        assert!(first["sections"][1].get("window_secs").is_none());
    }

    #[test]
    fn non_positive_cycle_omits_window_secs_from_report() {
        let fetched_at = Utc::now() - chrono::Duration::minutes(1);
        let reset_at = Utc::now() + chrono::Duration::days(14);
        for duration in [chrono::Duration::zero(), chrono::Duration::seconds(-1)] {
            let state = TabState::Ready(Box::new(ReadyTab {
                snapshot: VendorSnapshot::Synthetic(SyntheticSnapshot {
                    weekly: UsageWindow {
                        utilization_pct: 35,
                        resets_at: Some(reset_at),
                        window_duration: duration,
                    },
                    plan: None,
                    credits: None,
                    next_regen_percent: None,
                    utilization_precise: 35.0,
                }),
                stale: false,
                last_error: None,
                fetched_at: Some(fetched_at),
                display: Default::default(),
            }));
            let projected =
                entry_from_state(&TabId::vendor(VendorId::Synthetic), &state, Utc::now());
            let rendered = render_json_for_primary(&[projected], None);
            let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
            let first = &value["entries"][0];

            assert!(first["metrics"][0]["window_secs"].is_null());
            assert!(first["sections"][1].get("window_secs").is_none());
        }
    }

    #[test]
    fn synthetic_weekly_regen_reaches_the_report_countdown() {
        let fetched_at = Utc::now() - chrono::Duration::minutes(1);
        let reset_at = Utc::now() + chrono::Duration::hours(3);
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Synthetic(SyntheticSnapshot {
                weekly: UsageWindow {
                    utilization_pct: 30,
                    resets_at: Some(reset_at),
                    window_duration: chrono::Duration::zero(),
                },
                plan: Some("Standard".to_string()),
                credits: None,
                next_regen_percent: Some(2.0),
                utilization_precise: 30.0,
            }),
            stale: false,
            last_error: None,
            fetched_at: Some(fetched_at),
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Synthetic), &state, Utc::now());
        let rendered = render_json_for_primary(&[projected], None);
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        let first = &value["entries"][0];

        // The refill amount rides on the metric so a frontend countdown can
        // read "Regenerates 2% in …", and the static detail already uses that
        // wording for consumers that do not recompose the line live.
        assert_eq!(first["metrics"][0]["regen"], "2%");
        assert_eq!(first["sections"][1]["regen"], "2%");
        // The printed figure keeps the API's decimal precision; the meter
        // stays on the rounded integer.
        assert_eq!(first["metrics"][0]["percent_precise"], 30.0);
        assert_eq!(first["metrics"][0]["value"], "30%");
        // A refilling budget reads as what's left, whatever the global
        // reading; other providers' metrics carry no reading at all.
        assert_eq!(first["metrics"][0]["reading"], "left");
        assert_eq!(first["sections"][1]["reading"], "left");
        // The configured plan tier label names the entry like other
        // providers' plans do.
        assert_eq!(first["plan"], "Standard");
        let detail = first["metrics"][0]["detail"].as_str().unwrap();
        assert!(detail.starts_with("Regenerates 2% in "), "{detail}");
        // The standalone next-regen row is gone: the countdown carries it.
        let labels: Vec<&str> = first["sections"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s.get("label").and_then(|l| l.as_str()))
            .collect();
        assert!(!labels.contains(&"Next regen"), "{labels:?}");
    }

    // --- #255: Claude CLI sessions as grouped report rows ----------------------
    fn context_session(id: &str, usage: ContextUsage) -> ContextSession {
        ContextSession {
            session_id: id.into(),
            title: Some(format!("title {id}")),
            project: "project".into(),
            model: Some("claude-test".into()),
            modified_at: "2026-09-25T12:34:56Z".parse().unwrap(),
            usage,
        }
    }

    fn context_scan(sessions: Vec<ContextSession>) -> ContextScan {
        let count = sessions.len();
        ContextScan {
            sessions,
            discovered: count,
            skipped: 0,
            walk_capped: false,
        }
    }

    fn enabled_context_config() -> Config {
        Config {
            context: crate::config::ContextConfig {
                enabled: true,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// Sessions project as `"Sessions"`-grouped metric rows whose severity is
    /// the existing percent mapping — a 90% context reads as saturated in the
    /// same colours every quota row uses — while compacted/unknown sessions
    /// keep the TUI overlay's honest non-numeric labels instead of a fabricated
    /// percentage.
    #[test]
    fn sessions_project_as_grouped_rows_with_health() {
        let modified_at: chrono::DateTime<Utc> = "2026-09-25T12:34:56Z".parse().unwrap();
        let scan = context_scan(vec![
            context_session(
                "saturated",
                ContextUsage::Available {
                    input_tokens: 180_000,
                    window_tokens: Some(200_000),
                    percent: Some(90),
                },
            ),
            context_session(
                "open-window",
                ContextUsage::Available {
                    input_tokens: 45_120,
                    window_tokens: None,
                    percent: None,
                },
            ),
            context_session("compacted", ContextUsage::Compacted),
            context_session("unknown", ContextUsage::Unknown),
        ]);

        let sections = session_sections_for(&enabled_context_config(), Some(&scan));
        assert!(matches!(sections.first(), Some(ReportSection::Spacer)));

        let metric = |id: &str| {
            sections
                .iter()
                .find(|section| {
                    matches!(
                        section,
                        ReportSection::Metric { label, .. } if *label == format!("title {id}")
                    )
                })
                .unwrap_or_else(|| panic!("no session row for {id}: {sections:?}"))
        };

        let ReportSection::Metric {
            percent,
            value,
            detail,
            severity,
            group,
            headline,
            ..
        } = metric("saturated")
        else {
            unreachable!();
        };
        assert_eq!(*percent, 90);
        assert_eq!(value, "90%");
        assert_eq!(*severity, "critical");
        assert_eq!(group.as_deref(), Some("Sessions"));
        assert_eq!(headline, "percent");
        assert!(detail.contains("180,000 / 200,000 tokens"), "{detail}");
        assert!(detail.contains("claude-test"), "{detail}");
        assert!(
            detail.contains(&crate::format::local_time_hms(modified_at)),
            "{detail}"
        );

        let ReportSection::Metric { percent, value, .. } = metric("open-window") else {
            unreachable!();
        };
        assert_eq!(*percent, 0);
        assert_eq!(value, "45,120 tokens");

        let ReportSection::Metric { value, .. } = metric("compacted") else {
            unreachable!();
        };
        assert_eq!(value, "compacted");

        let ReportSection::Metric { value, .. } = metric("unknown") else {
            unreachable!();
        };
        assert_eq!(value, "unknown");
    }

    /// The row cap keeps one provider's card readable and says so: the scan is
    /// bounded at 100 sessions, but only the first 8 become rows, with an
    /// overflow note instead of a silent cut.
    #[test]
    fn session_rows_are_capped_with_an_overflow_note() {
        let sessions: Vec<_> = (0..(MAX_SESSION_ROWS + 3))
            .map(|i| {
                context_session(
                    &format!("s{i}"),
                    ContextUsage::Available {
                        input_tokens: 1,
                        window_tokens: Some(100),
                        percent: Some(1),
                    },
                )
            })
            .collect();
        let scan = context_scan(sessions);

        let sections = session_sections_for(&enabled_context_config(), Some(&scan));
        let rows = sections
            .iter()
            .filter(|section| matches!(section, ReportSection::Metric { .. }))
            .count();
        assert_eq!(rows, MAX_SESSION_ROWS);
        assert!(matches!(
            sections.last(),
            Some(ReportSection::Text { value, .. }) if value == "… and 3 more sessions"
        ));
    }

    /// The monitor is opt-in: a disabled `[context]` never reads the
    /// transcript directory and never adds a row, and an enabled-but-failed
    /// scan adds nothing rather than failing the report.
    #[test]
    fn a_disabled_context_monitor_adds_no_session_rows() {
        let scan = context_scan(vec![context_session("one", ContextUsage::Unknown)]);

        let disabled = Config::default();
        assert!(!disabled.context.enabled);
        assert!(session_sections_for(&disabled, Some(&scan)).is_empty());

        assert!(session_sections_for(&enabled_context_config(), None).is_empty());
        assert!(
            session_sections_for(&enabled_context_config(), Some(&context_scan(Vec::new())))
                .is_empty()
        );
    }

    /// Sessions are machine-local, so they land on the first *ready* Claude
    /// entry exactly once — never on another vendor, never on every Claude
    /// account, and never on an errored entry whose sections the text report
    /// does not print.
    #[test]
    fn sessions_attach_to_the_first_ready_claude_entry_only() {
        let mut failed = entry("anthropic", Vec::new());
        failed.error = Some("not signed in".into());
        let mut entries = vec![
            entry("openai", vec![metric("Weekly", 5, "5%", "")]),
            failed,
            entry("anthropic@gmail", vec![metric("Weekly", 5, "5%", "")]),
            entry("anthropic@work", vec![metric("Weekly", 5, "5%", "")]),
        ];

        let sections = session_sections_for(
            &enabled_context_config(),
            Some(&context_scan(vec![context_session(
                "one",
                ContextUsage::Unknown,
            )])),
        );
        let before: Vec<usize> = entries.iter().map(|e| e.sections.len()).collect();
        attach_session_sections(&mut entries, sections);

        // The errored default entry is skipped; the first ready Claude entry
        // (the gmail account) gains the rows, and every other entry is
        // byte-for-byte where it was.
        assert_eq!(entries[0].sections.len(), before[0]);
        assert_eq!(entries[1].sections.len(), before[1]);
        assert!(entries[2].sections.len() > before[2]);
        assert_eq!(
            entries[2].sections.len() - before[2],
            2,
            "spacer + one session row"
        );
        assert_eq!(entries[3].sections.len(), before[3]);
        assert!(entries[2].sections.iter().any(|section| matches!(section,
                ReportSection::Metric { label, group, .. }
                    if label == "title one" && group.as_deref() == Some("Sessions"))));
    }

    /// The session rows reach both JSON views — the ordered `sections` and the
    /// `metrics` convenience — carrying the `"Sessions"` group, so a frontend
    /// that renders groups (#213/#230) draws them under one heading.
    #[test]
    fn json_carries_session_rows_in_both_views() {
        let mut claude = entry("anthropic", vec![metric("Session (5h)", 29, "29%", "")]);
        let sections = session_sections_for(
            &enabled_context_config(),
            Some(&context_scan(vec![context_session(
                "one",
                ContextUsage::Available {
                    input_tokens: 180_000,
                    window_tokens: Some(200_000),
                    percent: Some(90),
                },
            )])),
        );
        claude.sections.extend(sections);
        let entries = [claude];

        // The human-readable report prints the same rows, so a CLI consumer
        // sees the sessions too.
        let text = render_text(&entries);
        assert!(text.contains("title one"), "{text}");
        assert!(text.contains("90%"), "{text}");

        let value: serde_json::Value =
            serde_json::from_str(&render_json_for_primary(&entries, None)).unwrap();
        let first = &value["entries"][0];
        let session_section = first["sections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|section| section["group"] == "Sessions")
            .expect("a session section");
        assert_eq!(session_section["label"], "title one");
        assert_eq!(session_section["percent"], 90);
        assert_eq!(session_section["severity"], "critical");
        assert!(session_section["reset_at"].is_null());
        assert!(session_section.get("window_secs").is_none());

        let session_metric = first["metrics"]
            .as_array()
            .unwrap()
            .iter()
            .find(|metric| metric["group"] == "Sessions")
            .expect("a session metric");
        assert_eq!(session_metric["label"], "title one");
        assert_eq!(session_metric["severity"], "critical");
    }

    /// Grouped sub-rows (SuperGrok's product slices) carry their group in both
    /// the ordered `sections` and the `metrics` convenience view, and the field
    /// is omitted (not `null`) for metrics that stand on their own — including
    /// the overall meter they break down.
    #[test]
    fn json_carries_the_group_only_for_grouped_slices() {
        use crate::usage::{ResetCredits, SuperGrokPeriod, SuperGrokProduct, SuperGrokSnapshot};

        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::SuperGrok(SuperGrokSnapshot {
                plan: "SuperGrok Heavy".into(),
                account: "scope".into(),
                weekly_pct: 97,
                period: SuperGrokPeriod::Weekly,
                reset_at: Some(Utc::now() + chrono::Duration::days(3)),
                prepaid_balance: None,
                on_demand_used_cents: None,
                on_demand_cap_cents: None,
                reset_credits: ResetCredits::default(),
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
        let projected = entry_from_state(&TabId::vendor(VendorId::Supergrok), &state, Utc::now());
        let rendered = render_json_for_primary(&[projected], None);
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        let first = &value["entries"][0];

        // sections: [spacer, overall, product slice] — the overall meter the
        // slices break down carries no group; the slice does, in both views.
        assert!(first["sections"][1].get("group").is_none());
        assert_eq!(first["sections"][2]["group"], "Breakdown");
        assert!(first["metrics"][0].get("group").is_none());
        assert_eq!(first["metrics"][1]["group"], "Breakdown");
    }

    #[test]
    fn json_exposes_banked_reset_expiries_without_removing_the_text_block() {
        let expiry: DateTime<Utc> = "2026-09-20T23:58:00Z".parse().unwrap();
        let state = TabState::Ready(Box::new(ReadyTab {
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
                    available: 2,
                    credits: vec![ResetCredit {
                        title: Some("Full reset".into()),
                        expires_at: Some(expiry),
                    }],
                }),
                source: OpenAiSource::CodexOauth,
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Openai), &state, Utc::now());
        let value: serde_json::Value =
            serde_json::from_str(&render_json_for_primary(&[projected], None)).unwrap();
        let entry = &value["entries"][0];

        assert_eq!(entry["reset_credits"]["available"], 2);
        assert_eq!(entry["reset_credits"]["credits"][0]["title"], "Full reset");
        assert_eq!(
            entry["reset_credits"]["credits"][0]["expires_at"],
            expiry.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
        );
        assert!(
            entry["sections"].as_array().unwrap().iter().any(|section| {
                section["type"] == "block" && section["label"] == "Reset credits"
            })
        );
    }

    /// A Codex account that states it holds no banked resets reports
    /// `{"available": 0}` and a "None available" block, so a frontend can tell
    /// it from a response that never mentioned resets (`null`, no block).
    #[test]
    fn json_tells_a_stated_zero_from_an_absent_reset_block() {
        let entry_for = |reset_credits: Option<ResetCredits>| {
            let state = TabState::Ready(Box::new(ReadyTab {
                snapshot: VendorSnapshot::Openai(OpenAiSnapshot {
                    plan: "ChatGPT Pro".into(),
                    session: None,
                    weekly: None,
                    code_review: None,
                    individual_limit: None,
                    additional_limits: Vec::new(),
                    unavailable_models: Vec::new(),
                    credits: None,
                    reset_credits,
                    source: OpenAiSource::CodexOauth,
                }),
                stale: false,
                last_error: None,
                fetched_at: None,
                display: Default::default(),
            }));
            let projected = entry_from_state(&TabId::vendor(VendorId::Openai), &state, Utc::now());
            let value: serde_json::Value =
                serde_json::from_str(&render_json_for_primary(&[projected], None)).unwrap();
            value["entries"][0].clone()
        };
        let reset_block = |entry: &serde_json::Value| {
            entry["sections"]
                .as_array()
                .unwrap()
                .iter()
                .find(|section| section["type"] == "block" && section["label"] == "Reset credits")
                .cloned()
        };

        let zero = entry_for(Some(ResetCredits::default()));
        assert_eq!(zero["reset_credits"]["available"], 0);
        assert_eq!(zero["reset_credits"]["credits"], serde_json::json!([]));
        assert_eq!(
            reset_block(&zero).unwrap()["body"],
            serde_json::json!(["None available"])
        );

        let absent = entry_for(None);
        assert!(absent["reset_credits"].is_null());
        assert!(reset_block(&absent).is_none());
    }

    /// The sidebar reads `reset_credits` off the entry, so Claude's grant has
    /// to arrive through the same field Codex and SuperGrok already use —
    /// not a Claude-shaped one a frontend would have to learn.
    #[test]
    fn json_exposes_claude_reset_credit_expiries() {
        let expiry: DateTime<Utc> = "2026-10-22T16:00:00Z".parse().unwrap();
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Anthropic(crate::usage::AnthropicSnapshot {
                plan: "Max 20x".into(),
                session: Some(crate::usage::UsageWindow {
                    utilization_pct: 2,
                    resets_at: None,
                    window_duration: chrono::Duration::hours(5),
                }),
                weekly: crate::usage::UsageWindow {
                    utilization_pct: 63,
                    resets_at: None,
                    window_duration: chrono::Duration::days(7),
                },
                sonnet: None,
                scoped: Vec::new(),
                extra: None,
                reset_credits: ResetCredits {
                    available: 1,
                    credits: vec![ResetCredit {
                        title: Some("Opus 5.5 launch reset".into()),
                        expires_at: Some(expiry),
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
        let projected = entry_from_state(&TabId::vendor(VendorId::Anthropic), &state, Utc::now());
        let value: serde_json::Value =
            serde_json::from_str(&render_json_for_primary(&[projected], None)).unwrap();
        let entry = &value["entries"][0];

        assert_eq!(entry["reset_credits"]["available"], 1);
        assert_eq!(
            entry["reset_credits"]["credits"][0]["title"],
            "Opus 5.5 launch reset"
        );
        assert_eq!(
            entry["reset_credits"]["credits"][0]["expires_at"],
            expiry.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
        );
        assert!(
            entry["sections"].as_array().unwrap().iter().any(|section| {
                section["type"] == "block" && section["label"] == "Reset credits"
            })
        );
    }

    #[test]
    fn json_exposes_supergrok_reset_credit_expiries() {
        let expiry: DateTime<Utc> = "2026-10-03T23:00:00Z".parse().unwrap();
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::SuperGrok(SuperGrokSnapshot {
                plan: "SuperGrok".into(),
                account: "test-account".into(),
                weekly_pct: 0,
                period: SuperGrokPeriod::Weekly,
                reset_at: None,
                prepaid_balance: None,
                on_demand_used_cents: None,
                on_demand_cap_cents: None,
                reset_credits: ResetCredits {
                    available: 1,
                    credits: vec![ResetCredit {
                        title: None,
                        expires_at: Some(expiry),
                    }],
                },
                products: Vec::new(),
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Supergrok), &state, Utc::now());
        let value: serde_json::Value =
            serde_json::from_str(&render_json_for_primary(&[projected], None)).unwrap();
        let entry = &value["entries"][0];

        assert_eq!(entry["reset_credits"]["available"], 1);
        assert_eq!(
            entry["reset_credits"]["credits"][0]["expires_at"],
            expiry.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
        );
    }

    #[test]
    fn cursor_json_matches_the_shared_frontend_pacing_fixture() {
        let now = "2026-09-25T12:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Cursor(CursorSnapshot {
                plan: "Ultra".into(),
                auto_pct: 70,
                api_pct: 30,
                total_pct: 50,
                unlimited: false,
                on_demand_enabled: false,
                on_demand_used_cents: None,
                on_demand_limit_cents: None,
                reset_at: Some(now + chrono::Duration::days(5)),
                cycle_start: Some(now - chrono::Duration::days(5)),
                credits: Vec::new(),
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Cursor), &state, now);
        let rendered = render_json_for_primary(&[projected], None);
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/cursor_paced_report.json"))
                .unwrap();
        let entry = &value["entries"][0];
        let expected = &fixture["entries"][0];
        assert_eq!(entry["id"], expected["id"]);
        assert_eq!(entry["display_name"], expected["display_name"]);
        assert_eq!(entry["plan"], expected["plan"]);
        let metrics: Vec<_> = entry["sections"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|section| section["type"] == "metric")
            .collect();
        assert_eq!(metrics.len(), 2);
        for (index, metric) in metrics.into_iter().enumerate() {
            assert_eq!(metric, &expected["sections"][index]);
            for field in ["percent", "detail", "reset_at", "window_secs"] {
                assert_eq!(entry["metrics"][index][field], metric[field]);
            }
        }
    }

    /// A rolling window's exact length rides along with its row, in both the
    /// ordered `sections` and the `metrics` convenience view, and is omitted
    /// (not `null`) for a metric that has none.
    #[test]
    fn grokbot_json_matches_the_shared_frontend_pacing_fixture() {
        let now = "2026-09-25T12:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Grokbot(crate::usage::GrokbotSnapshot {
                plan: "Grok Bot Plan".into(),
                billed_by: Some("Cursor Ultra".into()),
                has_included_allowance: true,
                weekly_pct: 70,
                has_available_usage: true,
                on_demand_enabled: false,
                period_start: Some(now - chrono::Duration::days(5)),
                reset_at: Some(now + chrono::Duration::days(5)),
                window: Some(chrono::Duration::days(10)),
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Grokbot), &state, now);
        let rendered = render_json_for_primary(&[projected], None);
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/grokbot_paced_report.json"))
                .unwrap();
        let entry = &value["entries"][0];
        let expected = &fixture["entries"][0];
        assert_eq!(entry["id"], expected["id"]);
        assert_eq!(entry["display_name"], expected["display_name"]);
        assert_eq!(entry["plan"], expected["plan"]);
        let metric = entry["sections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|section| section["type"] == "metric")
            .unwrap();
        assert_eq!(metric, &expected["sections"][0]);
        for field in ["percent", "detail", "reset_at", "window_secs"] {
            assert_eq!(entry["metrics"][0][field], metric[field]);
        }
    }

    #[test]
    fn json_carries_the_window_length_only_for_exact_windows() {
        use crate::usage::{AnthropicSnapshot, UsageWindow};

        let now = Utc::now();
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Anthropic(AnthropicSnapshot {
                plan: "Claude Max 20x".into(),
                session: Some(UsageWindow {
                    utilization_pct: 29,
                    resets_at: Some(now + chrono::Duration::minutes(50)),
                    window_duration: chrono::Duration::hours(5),
                }),
                weekly: UsageWindow {
                    utilization_pct: 32,
                    resets_at: Some(now + chrono::Duration::days(4)),
                    window_duration: chrono::Duration::days(7),
                },
                sonnet: None,
                scoped: vec![],
                extra: None,
                reset_credits: Default::default(),
                cloud_credits: None,
                usage_credits: None,
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Anthropic), &state, now);
        let rendered = render_json_for_primary(&[projected], None);
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        let first = &value["entries"][0];

        let window_of = |label: &str| {
            first["sections"]
                .as_array()
                .unwrap()
                .iter()
                .find(|section| section["label"] == label)
                .map(|section| section["window_secs"].clone())
                .unwrap_or_else(|| panic!("no section labelled {label}"))
        };
        assert_eq!(window_of("Session (5h)"), 18_000);
        assert_eq!(window_of("Weekly (7d)"), 604_800);
        assert_eq!(first["metrics"][0]["label"], "Session (5h)");
        assert_eq!(first["metrics"][0]["window_secs"], 18_000);
        assert_eq!(first["metrics"][1]["window_secs"], 604_800);

        // Same shape from the single-entry collector a frontend refreshes one provider with.
        let single: serde_json::Value =
            serde_json::from_str(&render_json_entries(&[entry_from_state(
                &TabId::vendor(VendorId::Anthropic),
                &state,
                now,
            )]))
            .unwrap();
        assert!(single.get("primary").is_none());
        assert_eq!(single["entries"][0]["metrics"][0]["window_secs"], 18_000);

        // A hand-built metric with no window serializes without the key at all.
        let bare =
            render_json_for_primary(&[entry("cursor", vec![metric("Auto", 5, "5%", "")])], None);
        let bare: serde_json::Value = serde_json::from_str(&bare).unwrap();
        assert!(
            bare["entries"][0]["metrics"][0]
                .get("window_secs")
                .is_none()
        );
        assert!(
            bare["entries"][0]["sections"][0]
                .get("window_secs")
                .is_none()
        );
    }

    /// What the GNOME and KDE menus, Omarchy, the tray popover and the
    /// notifications read for a verified Ultra account, from credentials and
    /// wire to JSON: the plan under its current name and no five-hour metric.
    #[test]
    fn json_has_no_five_hour_window_for_a_verified_ultra_account() {
        let creds = crate::anthropic::creds::OauthCreds {
            access_token: String::new(),
            refresh_token: String::new(),
            expires_at_ms: 0,
            subscription_type: "max".into(),
            rate_limit_tier: "default_claude_max_20x".into(),
            account_uuid: None,
            organization_uuid: None,
            scopes: None,
        };
        let response: crate::anthropic::types::UsageResponse = serde_json::from_str(
            r#"{"five_hour": null,
                "seven_day": {"utilization": 41.0, "resets_at": "2026-11-06T18:00:00Z"}}"#,
        )
        .unwrap();
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Anthropic(response.into_snapshot(creds.plan_label())),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let now: DateTime<Utc> = "2026-11-02T12:00:00Z".parse().unwrap();
        let projected = entry_from_state(&TabId::vendor(VendorId::Anthropic), &state, now);
        let value: serde_json::Value =
            serde_json::from_str(&render_json_for_primary(&[projected], None)).unwrap();
        let entry = &value["entries"][0];
        assert_eq!(entry["plan"], "Claude Ultra");
        let labels: Vec<&str> = entry["metrics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|metric| metric["label"].as_str().unwrap())
            .collect();
        assert_eq!(labels, ["Weekly (7d)"]);
        assert!(
            !entry["sections"]
                .as_array()
                .unwrap()
                .iter()
                .any(|section| section["window_secs"] == 18_000),
            "{entry}"
        );
    }

    /// A per-provider refresh narrows the configured tab list to the
    /// one whose report id it was shown; anything else yields nothing rather
    /// than a fallback to the whole report.
    #[test]
    fn tabs_matching_selects_exactly_the_entry_with_that_id() {
        use crate::tui::app::tabs_from_config;

        // Flip the flags both ways rather than trusting any vendor's default,
        // so the match below is this test's doing and the miss is a real one.
        let mut config = Config::default();
        config.zai.enabled = false;
        config.deepseek.enabled = false;
        assert!(tabs_matching(&tabs_from_config(&config), "zai").is_empty());
        assert!(tabs_matching(&tabs_from_config(&config), "deepseek").is_empty());
        config.zai.enabled = true;
        config.deepseek.enabled = true;
        let tabs = tabs_from_config(&config);

        assert_eq!(
            tabs_matching(&tabs, "zai"),
            vec![TabId::vendor(VendorId::Zai)]
        );
        assert_eq!(
            tabs_matching(&tabs, "deepseek"),
            vec![TabId::vendor(VendorId::Deepseek)]
        );
        assert!(tabs_matching(&tabs, "not-a-vendor").is_empty());
        assert!(tabs_matching(&tabs, "zai@work").is_empty());
        assert!(tabs_matching(&tabs, "").is_empty());
    }

    /// Each `[[anthropic_api.accounts]]` entry is its own tab with its own
    /// report id and cache directory, so one organization's spend is never
    /// shown (or served from cache) for another.
    #[test]
    fn anthropic_api_accounts_get_distinct_tabs_report_ids_and_cache_dirs() {
        use crate::config::ApiKeyAccount;
        use crate::tui::app::tabs_from_config;

        let mut config = Config::default();
        config.anthropic_api.enabled = true;
        config.anthropic_api.accounts = ["work", "side"]
            .map(|label| ApiKeyAccount {
                label: label.into(),
                api_key_env: None,
                api_key: Some("k".into()),
                management_api_key_env: None,
                monthly_limit: None,
            })
            .to_vec();
        let tabs = tabs_from_config(&config);
        assert_eq!(
            tabs_matching(&tabs, "anthropic_api@work"),
            vec![TabId::account_for(VendorId::AnthropicApi, "work")]
        );
        assert_eq!(
            tabs_matching(&tabs, "anthropic_api@side"),
            vec![TabId::account_for(VendorId::AnthropicApi, "side")]
        );
        assert_eq!(
            tabs_matching(&tabs, "anthropic_api"),
            vec![TabId::vendor(VendorId::AnthropicApi)]
        );
        let dir = |label| {
            crate::cache::Cache::for_vendor_account("anthropic_api", label)
                .unwrap()
                .dir()
                .to_path_buf()
        };
        assert_ne!(dir("work"), dir("side"));
    }

    /// Named accounts are addressed by the same `<vendor>@<label>` id the
    /// report prints, so a frontend can refresh one Claude account by itself.
    #[test]
    fn tabs_matching_addresses_named_accounts_by_report_id() {
        let tabs = vec![
            TabId::vendor(VendorId::Anthropic),
            TabId::account("gmail"),
            TabId::account("work"),
        ];
        assert_eq!(
            tabs_matching(&tabs, "anthropic@work"),
            vec![TabId::account("work")]
        );
        assert_eq!(
            tabs_matching(&tabs, "anthropic"),
            vec![TabId::vendor(VendorId::Anthropic)]
        );
        assert!(tabs_matching(&tabs, "anthropic@nobody").is_empty());
    }

    #[test]
    fn report_reset_metadata_follows_multi_metric_order() {
        let weekly_reset = Utc::now() + chrono::Duration::days(3);
        let window_reset = Utc::now() + chrono::Duration::hours(2);
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Kimi(KimiSnapshot {
                plan: Some("Kimi Code".into()),
                weekly_limit: 1_000,
                weekly_used: 200,
                weekly_remaining: 800,
                weekly_reset_at: Some(weekly_reset),
                has_weekly: true,
                monthly_pct: None,
                monthly_reset_at: None,
                window_limit: 100,
                window_used: 40,
                window_remaining: 60,
                window_reset_at: Some(window_reset),
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Kimi), &state, Utc::now());
        // Pair each reset with its own row rather than pinning the row order —
        // that order is `panels::kimi_sections`' to choose, and pinning it here
        // would only duplicate the test that owns it.
        let resets: Vec<_> = projected
            .sections
            .iter()
            .filter_map(|section| match section {
                ReportSection::Metric {
                    label, reset_at, ..
                } => Some((label.as_str(), *reset_at)),
                _ => None,
            })
            .collect();

        assert_eq!(
            resets
                .iter()
                .copied()
                .collect::<std::collections::HashMap<_, _>>(),
            std::collections::HashMap::from([
                ("Weekly quota", Some(weekly_reset)),
                ("Rolling window (5h)", Some(window_reset)),
            ])
        );
    }

    #[test]
    fn kimi_json_paces_only_fixed_windows_with_reported_resets() {
        let now = "2026-11-23T12:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let rolling_reset = now + chrono::Duration::hours(2);
        let weekly_reset = now + chrono::Duration::days(4);
        let monthly_reset = now + chrono::Duration::days(13);
        let render = |snapshot| {
            let state = TabState::Ready(Box::new(ReadyTab {
                snapshot: VendorSnapshot::Kimi(snapshot),
                stale: false,
                last_error: None,
                fetched_at: None,
                display: Default::default(),
            }));
            let mut entries = [entry_from_state(
                &TabId::vendor(VendorId::Kimi),
                &state,
                now,
            )];
            annotate_usage(&mut entries, None, now);
            serde_json::from_str::<serde_json::Value>(&render_json_for_primary(&entries, None))
                .unwrap()
        };
        let legacy = KimiSnapshot {
            plan: Some("Kimi Code".into()),
            weekly_limit: 100,
            weekly_used: 26,
            weekly_remaining: 74,
            weekly_reset_at: Some(weekly_reset),
            has_weekly: true,
            monthly_pct: None,
            monthly_reset_at: None,
            window_limit: 100,
            window_used: 15,
            window_remaining: 85,
            window_reset_at: Some(rolling_reset),
        };
        let legacy_json = render(legacy.clone());
        let monthly = KimiSnapshot {
            has_weekly: false,
            weekly_reset_at: None,
            monthly_pct: Some(45),
            monthly_reset_at: Some(monthly_reset),
            window_reset_at: None,
            ..legacy
        };

        for field in ["metrics", "sections"] {
            let rows = legacy_json["entries"][0][field].as_array().unwrap();
            let rolling = rows
                .iter()
                .find(|row| row["label"] == "Rolling window (5h)")
                .unwrap();
            assert_eq!(rolling["reset_at"], json!(rolling_reset));
            assert_eq!(rolling["window_secs"], 18_000);
            assert_eq!(rolling["elapsed_percent"], 60);
            assert_eq!(
                rolling["detail"],
                "Resets in 2h 00m · 60% elapsed · 45pts under"
            );
            let weekly = rows
                .iter()
                .find(|row| row["label"] == "Weekly quota")
                .unwrap();
            assert_eq!(weekly["reset_at"], json!(weekly_reset));
            assert_eq!(weekly["window_secs"], 604_800);
            assert_eq!(weekly["elapsed_percent"], 42);
            assert_eq!(
                weekly["detail"],
                "Resets in 4d 0h · 42% elapsed · 16pts under"
            );

            for (window_reset_at, detail) in [(None, "Resets in —"), (Some(now), "Resets in now")]
            {
                let monthly_json = render(KimiSnapshot {
                    window_reset_at,
                    ..monthly.clone()
                });
                let rows = monthly_json["entries"][0][field].as_array().unwrap();
                let rolling = rows
                    .iter()
                    .find(|row| row["label"] == "Rolling window (5h)")
                    .unwrap();
                assert_eq!(rolling["reset_at"], json!(window_reset_at));
                assert!(rolling.get("elapsed_percent").is_none());
                assert_eq!(rolling["detail"], detail);
                let monthly = rows.iter().find(|row| row["label"] == "Monthly").unwrap();
                assert_eq!(monthly["reset_at"], json!(monthly_reset));
                assert!(monthly.get("window_secs").is_none());
                assert!(monthly.get("elapsed_percent").is_none());
                assert_eq!(monthly["detail"], "Resets in 13d 0h");
                assert!(!rows.iter().any(|row| row["label"] == "Weekly quota"));
            }
        }
    }

    #[test]
    fn report_json_omits_pace_details_alongside_missing_elapsed_percent() {
        let now = "2026-11-23T12:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let render = |tab, snapshot| {
            let state = TabState::Ready(Box::new(ReadyTab {
                snapshot,
                stale: false,
                last_error: None,
                fetched_at: None,
                display: Default::default(),
            }));
            let mut entries = [entry_from_state(&tab, &state, now)];
            annotate_usage(&mut entries, None, now);
            serde_json::from_str::<serde_json::Value>(&render_json_for_primary(&entries, None))
                .unwrap()
        };

        let ollama = VendorSnapshot::Ollama(crate::usage::OllamaSnapshot {
            plan: "pro".into(),
            session: Some(crate::usage::UsageWindow {
                utilization_pct: 82,
                resets_at: None,
                window_duration: chrono::Duration::hours(5),
            }),
            weekly: Some(crate::usage::UsageWindow {
                utilization_pct: 23,
                resets_at: Some(now),
                window_duration: chrono::Duration::days(7),
            }),
            monthly: None,
            session_models: Vec::new(),
            weekly_models: Vec::new(),
            monthly_models: Vec::new(),
            activity_cost: None,
            activity_period: None,
            credits: None,
        });
        let ollama_json = render(TabId::vendor(VendorId::Ollama), ollama);
        for field in ["metrics", "sections"] {
            let rows = ollama_json["entries"][0][field].as_array().unwrap();
            let session = rows
                .iter()
                .find(|row| row["label"] == "Session (5h)")
                .unwrap();
            assert!(session.get("elapsed_percent").is_none());
            assert_eq!(session["detail"], "Resets in —");
            let weekly = rows.iter().find(|row| row["label"] == "Weekly").unwrap();
            assert!(weekly.get("elapsed_percent").is_none());
            assert_eq!(weekly["detail"], "Resets in now");
        }

        let cursor = VendorSnapshot::Cursor(CursorSnapshot {
            plan: "Ultra".into(),
            auto_pct: 70,
            api_pct: 30,
            total_pct: 50,
            unlimited: false,
            on_demand_enabled: false,
            on_demand_used_cents: None,
            on_demand_limit_cents: None,
            reset_at: Some(now),
            cycle_start: Some(now - chrono::Duration::days(31)),
            credits: Vec::new(),
        });
        let cursor_json = render(TabId::vendor(VendorId::Cursor), cursor);
        for field in ["metrics", "sections"] {
            let rows = cursor_json["entries"][0][field].as_array().unwrap();
            let auto_row = rows
                .iter()
                .find(|row| row["label"] == "Cursor Models")
                .unwrap();
            assert!(auto_row.get("elapsed_percent").is_none());
            assert_eq!(auto_row["detail"], "Auto + Composer");
        }

        let grokbot = VendorSnapshot::Grokbot(crate::usage::GrokbotSnapshot {
            plan: "Grok Bot Plan".into(),
            billed_by: None,
            has_included_allowance: true,
            weekly_pct: 42,
            has_available_usage: true,
            on_demand_enabled: false,
            period_start: Some(now - chrono::Duration::days(7)),
            reset_at: Some(now),
            window: Some(chrono::Duration::days(7)),
        });
        let grokbot_json = render(TabId::vendor(VendorId::Grokbot), grokbot);
        for field in ["metrics", "sections"] {
            let rows = grokbot_json["entries"][0][field].as_array().unwrap();
            let weekly = rows.iter().find(|row| row["label"] == "Weekly").unwrap();
            assert!(weekly.get("elapsed_percent").is_none());
            assert_eq!(weekly["detail"], "Resets in now");
        }
    }

    #[test]
    fn json_preserves_non_metric_sections_without_fabricating_percentages() {
        let rendered = render_json_for_primary(
            &[entry(
                "openrouter",
                vec![
                    metric("Credit balance", 25, "$75.00", "$25.00 used"),
                    ReportSection::Spacer,
                    ReportSection::Text {
                        label: "Resets".into(),
                        value: "in 9d".into(),
                        used_cents: None,
                        limit_cents: None,
                        percent: None,
                        severity: None,
                    },
                    ReportSection::Block {
                        label: "Usage by period".into(),
                        body: vec!["today $1.00 · week $5.00".into()],
                    },
                ],
            )],
            None,
        );
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        let first = &value["entries"][0];
        assert_eq!(first["metrics"].as_array().unwrap().len(), 1);
        assert_eq!(first["sections"][1]["type"], "spacer");
        assert_eq!(first["sections"][2]["type"], "text");
        assert!(first["sections"][2].get("percent").is_none());
        assert_eq!(first["sections"][3]["type"], "block");
        assert_eq!(first["sections"][3]["body"][0], "today $1.00 · week $5.00");
    }

    #[test]
    fn real_panel_projection_keeps_openrouter_blocks() {
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Openrouter(OpenRouterSnapshot {
                label: "OR".into(),
                total_credits: 100.0,
                total_usage: 25.0,
                usage_daily: 1.0,
                usage_weekly: 5.0,
                usage_monthly: 25.0,
                is_free_tier: false,
                limit: None,
                limit_remaining: None,
                recent_models: Vec::new(),
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Openrouter), &state, Utc::now());
        assert!(projected.sections.iter().any(|section| matches!(
            section,
            ReportSection::Block { label, .. } if label == "Usage by period"
        )));
        assert!(projected.sections.iter().any(|section| matches!(
            section,
            ReportSection::Block { label, .. } if label == "Tier"
        )));
        let text = render_text(&[projected]);
        assert!(text.contains("Usage by period"), "{text}");
        assert!(
            text.contains("today $1.00 · week $5.00 · month $25.00"),
            "{text}"
        );
    }

    #[test]
    fn ollama_credit_report_carries_monthly_reset_and_dollar_details() {
        let body: crate::ollama::types::Body = serde_json::from_str(include_str!(
            "../tests/fixtures/ollama/balance_credits.json"
        ))
        .unwrap();
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Ollama(body.into_snapshot("pro".into())),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let now = "2026-10-09T08:00:00Z".parse().unwrap();
        let projected = entry_from_state(&TabId::vendor(VendorId::Ollama), &state, now);
        assert!(projected.sections.iter().any(|section| matches!(
            section,
            ReportSection::Block { label, body } if label == "Credits"
                && body.iter().any(|line| line == "$45.00 remaining of $60.00")
                && body.iter().any(|line| line == "Purchased credits: $12.50")
        )));
        let rendered = render_json_entries(&[projected]);
        assert!(rendered.contains("Monthly"), "{rendered}");
        assert!(rendered.contains("2026-11-08T08:00:00"), "{rendered}");
        assert!(!rendered.contains("Session (5h)"), "{rendered}");
    }

    #[test]
    fn real_balance_text_is_not_exposed_as_a_percentage_metric() {
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Deepseek(DeepseekSnapshot {
                is_available: true,
                balance: 12.5,
                granted: 2.5,
                topped_up: 10.0,
                currency: "USD".into(),
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Deepseek), &state, Utc::now());
        assert!(projected.sections.iter().any(|section| matches!(
            section,
            ReportSection::Text {
                label,
                value,
                used_cents: None,
                limit_cents: None,
                percent: None,
                severity: None,
            } if label == "Balance" && value == "$12.50"
        )));
        assert!(
            !projected
                .sections
                .iter()
                .any(|section| matches!(section, ReportSection::Metric { .. }))
        );
    }

    /// Half up, including the exact `.5` tie, and no clamp at 100. These are
    /// the figures the Omarchy chip shows, so a frontend that trusts `percent`
    /// and one that divides the cents must agree.
    #[test]
    fn consumed_percent_rounds_half_up_and_keeps_overrun() {
        assert_eq!(consumed_percent(0, 500), Some(0));
        assert_eq!(consumed_percent(125, 500), Some(25));
        assert_eq!(consumed_percent(480, 500), Some(96));
        assert_eq!(consumed_percent(1785, 35_000), Some(5));
        assert_eq!(consumed_percent(1, 2), Some(50));
        assert_eq!(consumed_percent(1, 8), Some(13));
        assert_eq!(consumed_percent(600, 500), Some(120));
        assert_eq!(consumed_percent(-10, 500), Some(0));
        assert_eq!(consumed_percent(1, 0), None);
        assert_eq!(consumed_percent(1, -5), None);
    }

    #[test]
    fn cursor_on_demand_row_exports_cents_and_percent() {
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Cursor(CursorSnapshot {
                plan: "Pro".into(),
                auto_pct: 35,
                api_pct: 7,
                total_pct: 35,
                unlimited: false,
                on_demand_enabled: true,
                on_demand_used_cents: Some(125),
                on_demand_limit_cents: Some(500),
                reset_at: None,
                cycle_start: None,
                credits: Vec::new(),
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Cursor), &state, Utc::now());
        assert!(projected.sections.iter().any(|section| matches!(
            section,
            ReportSection::Text {
                label,
                value,
                used_cents: Some(125),
                limit_cents: Some(500),
                percent: Some(25),
                severity: Some(severity),
            } if label == "On-Demand" && value == "$1.25 / $5.00" && severity == "low"
        )));
        let rendered = render_json_for_primary(std::slice::from_ref(&projected), None);
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        let row = value["entries"][0]["sections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|section| section["label"] == "On-Demand")
            .unwrap();
        assert_eq!(row["type"], "text");
        assert_eq!(row["value"], "$1.25 / $5.00");
        assert_eq!(row["used_cents"], 125);
        assert_eq!(row["limit_cents"], 500);
        assert_eq!(row["percent"], 25);
        // The text report still prints the formatted pair. The cents are a
        // JSON contract, not a second way to spell the TUI line.
        let text = render_text(std::slice::from_ref(&projected));
        assert!(text.contains("$1.25 / $5.00"), "{text}");

        // Spend with no cap exports the cents and nothing to divide by.
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Cursor(CursorSnapshot {
                plan: "Pro".into(),
                auto_pct: 35,
                api_pct: 7,
                total_pct: 35,
                unlimited: false,
                on_demand_enabled: true,
                on_demand_used_cents: Some(1785),
                on_demand_limit_cents: None,
                reset_at: None,
                cycle_start: None,
                credits: Vec::new(),
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Cursor), &state, Utc::now());
        let rendered = render_json_for_primary(std::slice::from_ref(&projected), None);
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        let row = value["entries"][0]["sections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|section| section["label"] == "On-Demand")
            .unwrap();
        assert_eq!(row["value"], "$17.85");
        assert_eq!(row["used_cents"], 1785);
        assert!(row.get("limit_cents").is_none());
        assert!(row.get("percent").is_none());
    }

    /// The spending-page grant is a meter of spend against the grant total.
    /// The row's value is what remains, the same way On-Demand shows dollars
    /// left beside a used bar. `used_cents` stays off it: that field means
    /// On-Demand spend, and remaining cents would be read as spent.
    #[test]
    fn cursor_credit_row_is_a_meter_of_remaining_dollars() {
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Cursor(CursorSnapshot {
                plan: "Pro".into(),
                auto_pct: 10,
                api_pct: 4,
                total_pct: 10,
                unlimited: false,
                on_demand_enabled: false,
                on_demand_used_cents: None,
                on_demand_limit_cents: None,
                reset_at: Some(Utc::now() + chrono::Duration::days(9)),
                cycle_start: None,
                credits: vec![CursorCreditGrant {
                    remaining_cents: 2100,
                    total_cents: 2500,
                    expires_at: Some(Utc::now() + chrono::Duration::days(30)),
                    display_name: "Power user grant".into(),
                }],
            }),
            stale: false,
            last_error: None,
            fetched_at: None,
            display: Default::default(),
        }));
        let projected = entry_from_state(&TabId::vendor(VendorId::Cursor), &state, Utc::now());
        let rendered = render_json_for_primary(std::slice::from_ref(&projected), None);
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        let row = value["entries"][0]["sections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|section| section["label"] == "Credits")
            .expect("credits row");
        assert_eq!(row["type"], "metric");
        assert_eq!(row["percent"], 16);
        assert_eq!(row["value"], "$21.00");
        assert_eq!(row["headline"], "value");
        assert!(
            row["detail"]
                .as_str()
                .unwrap()
                .contains("$4.00 of $25.00 used (16%)"),
            "{row}"
        );
        assert!(row.get("used_cents").is_none());
        assert!(row.get("limit_cents").is_none());
    }

    /// Every metric declares which of its two numbers goes on the bar, in both
    /// the ordered `sections` list and the `metrics` convenience view, so no
    /// frontend has to infer a balance row from its label.
    #[test]
    fn json_metrics_name_their_headline() {
        let deepseek = |display: crate::balance::DisplayPrefs| {
            let state = TabState::Ready(Box::new(ReadyTab {
                snapshot: VendorSnapshot::Deepseek(DeepseekSnapshot {
                    is_available: true,
                    balance: 50.0,
                    granted: 50.0,
                    topped_up: 0.0,
                    currency: "USD".into(),
                }),
                stale: false,
                last_error: None,
                fetched_at: None,
                display,
            }));
            let entry = entry_from_state(&TabId::vendor(VendorId::Deepseek), &state, Utc::now());
            let rendered = render_json_entries(&[entry]);
            serde_json::from_str::<serde_json::Value>(&rendered).unwrap()
        };

        let amount = deepseek(crate::balance::DisplayPrefs::balance(
            Some(200.0),
            crate::balance::Headline::Amount,
        ));
        let metric = &amount["entries"][0]["metrics"][0];
        assert_eq!(metric["headline"], "value");
        assert_eq!(metric["percent"], 75);
        assert_eq!(metric["value"], "$50.00");
        assert!(
            metric["detail"].as_str().unwrap().contains("$200.00"),
            "{metric}"
        );

        let percent = deepseek(crate::balance::DisplayPrefs::balance(
            Some(200.0),
            crate::balance::Headline::Percent,
        ));
        let section = percent["entries"][0]["sections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|section| section["type"] == "metric")
            .expect("a metric section");
        assert_eq!(section["headline"], "percent");
        assert_eq!(section["value"], "75%");
        assert!(
            section["detail"].as_str().unwrap().contains("$50.00"),
            "{section}"
        );

        // A quota vendor is unchanged: still a percent headline.
        let anthropic_api = entry_from_state(
            &TabId::vendor(VendorId::Openrouter),
            &TabState::Ready(Box::new(ReadyTab {
                snapshot: VendorSnapshot::Openrouter(crate::usage::OpenRouterSnapshot {
                    label: "OpenRouter".into(),
                    total_credits: 100.0,
                    total_usage: 40.0,
                    usage_daily: 0.0,
                    usage_weekly: 0.0,
                    usage_monthly: 0.0,
                    is_free_tier: false,
                    limit: None,
                    limit_remaining: None,
                    recent_models: Vec::new(),
                }),
                stale: false,
                last_error: None,
                fetched_at: None,
                display: Default::default(),
            })),
            Utc::now(),
        );
        let value: serde_json::Value =
            serde_json::from_str(&render_json_entries(&[anthropic_api])).unwrap();
        assert_eq!(value["entries"][0]["metrics"][0]["headline"], "percent");
    }

    #[test]
    fn failed_entries_do_not_duplicate_tui_retry_rows() {
        let failed = entry_from_state(
            &TabId::vendor(VendorId::Openai),
            &TabState::error("not \x1b[31msigned in\u{202e}"),
            Utc::now(),
        );
        assert_eq!(failed.error.as_deref(), Some("not [31msigned in"));
        assert!(failed.sections.is_empty());
    }

    #[test]
    fn anthropic_error_keeps_oauth_plan_without_inventing_gauges() {
        let failed = TabState::error_with_plan(
            "HTTP 401: authentication rejected — credentials may be missing, expired, or invalid",
            Some("Claude Max 5x".into()),
        );
        let entry = entry_from_state(&TabId::vendor(VendorId::Anthropic), &failed, Utc::now());
        assert_eq!(entry.plan.as_deref(), Some("Claude Max 5x"));
        assert!(entry.sections.is_empty());
        assert!(entry.error.as_deref().unwrap().contains("401"));
        let rendered = render_json_for_primary(&[entry], None);
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        assert_eq!(value["entries"][0]["plan"], "Claude Max 5x");
        assert_eq!(value["entries"][0]["status"], "error");
        assert_eq!(value["entries"][0]["sections"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn produced_document_exits_zero_even_when_every_entry_failed() {
        let mut failed = entry("openai", Vec::new());
        failed.error = Some("not signed in".into());
        assert_eq!(report_exit_code(&[failed]), 0);

        let mut failed = entry("openai", Vec::new());
        failed.error = Some("not signed in".into());
        assert_eq!(report_exit_code(&[failed, entry("cursor", Vec::new())]), 0);

        assert_eq!(report_exit_code(&[entry("cursor", Vec::new())]), 0);
        // Empty is not a produced document — collect_entries already fails
        // before this helper when nothing is enabled.
        assert_ne!(report_exit_code(&[]), 0);
    }

    fn custom_spec(id: &str, enabled: bool) -> crate::config::CustomProviderConfig {
        crate::config::CustomProviderConfig {
            id: id.into(),
            name: "My Tool".into(),
            short_name: "myt".into(),
            enabled,
            ..Default::default()
        }
    }

    /// A custom provider can choose a built-in vendor's mark with `brand`; the
    /// report relays that slug without copying config-only data into `TabId`.
    #[test]
    fn a_custom_entry_relays_the_brand_it_borrowed() {
        let spec = crate::config::CustomProviderConfig {
            brand: Some("opencode-go".into()),
            ..custom_spec("oc-second", true)
        };
        let config = Config {
            custom: vec![spec],
            ..Default::default()
        };
        let tab = TabId::custom(&config.custom[0]);
        let entry =
            entry_from_state_with_config(&config, &tab, &TabState::error("HTTP 500"), Utc::now());
        assert_eq!(entry.brand.as_deref(), Some("opencode-go"));
        // The tag is untouched: the mark is artwork, not the bar label.
        assert_eq!(entry.short_name, "myt");

        let value: serde_json::Value =
            serde_json::from_str(&render_json_for_primary(&[entry], None)).unwrap();
        assert_eq!(value["entries"][0]["brand"], "opencode-go");
    }

    /// A `[[custom]]` provider is one more report entry after the built-ins,
    /// addressed as `custom:<id>`; a disabled one is absent.
    #[test]
    fn enabled_custom_providers_are_listed_after_builtins_by_custom_id() {
        use crate::tui::app::tabs_from_config;

        let mut config = Config {
            custom: vec![custom_spec("mytool", true)],
            ..Default::default()
        };
        let tabs = tabs_from_config(&config);
        let ids: Vec<String> = tabs.iter().map(tab_id).collect();
        assert_eq!(ids.last().map(String::as_str), Some("custom:mytool"));
        assert!(
            ids[..ids.len() - 1]
                .iter()
                .all(|id| !id.starts_with("custom:"))
        );
        assert_eq!(tabs.last(), Some(&TabId::custom(&config.custom[0])));

        config.custom[0].enabled = false;
        assert!(
            tabs_from_config(&config)
                .iter()
                .all(|tab| tab_id(tab) != "custom:mytool")
        );
    }

    #[test]
    fn custom_entries_carry_their_configured_names_and_projected_windows() {
        use crate::custom::types::{CustomMetric, CustomSnapshot, CustomText};

        let now = Utc::now();
        let spec = custom_spec("mytool", true);
        let tab = TabId::custom(&spec);
        assert_eq!(tab_id(&tab), "custom:mytool");
        assert_eq!(tab_name(&tab), "My Tool");
        assert_eq!(tab_display_name(&tab), "My Tool");

        let session_reset = now + chrono::Duration::hours(2);
        let state = TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Custom(CustomSnapshot {
                plan: Some("Team".into()),
                metrics: vec![
                    CustomMetric {
                        label: "Session".into(),
                        pct: 40,
                        footnote: "40 of 100".into(),
                        resets_at: Some(session_reset),
                        window_secs: Some(18_000),
                    },
                    CustomMetric {
                        label: "Monthly".into(),
                        pct: 10,
                        footnote: String::new(),
                        resets_at: None,
                        window_secs: None,
                    },
                ],
                texts: vec![CustomText {
                    label: "Region".into(),
                    value: "eu".into(),
                }],
            }),
            stale: false,
            last_error: None,
            fetched_at: Some(now),
            display: Default::default(),
        }));
        let projected = entry_from_state(&tab, &state, now);
        assert_eq!(projected.id, "custom:mytool");
        assert_eq!(projected.display_name, "My Tool");
        assert_eq!(projected.short_name, "myt");
        assert_eq!(projected.plan.as_deref(), Some("Team"));

        let rendered = render_json_for_primary(&[projected], None);
        let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        let first = &value["entries"][0];
        assert_eq!(first["short_name"], "myt");
        assert_eq!(first["icon"], "myt");
        // No `brand`, so the optional field is absent and the frontend keeps
        // drawing the short_name tag.
        assert!(first.get("brand").is_none());
        assert_eq!(first["metrics"][0]["label"], "Session");
        assert_eq!(first["metrics"][0]["percent"], 40);
        assert_eq!(first["metrics"][0]["window_secs"], 18_000);
        assert_eq!(
            first["metrics"][0]["reset_at"],
            session_reset.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
        );
        assert_eq!(first["metrics"][1]["label"], "Monthly");
        assert!(first["metrics"][1].get("window_secs").is_none());
        assert!(first["sections"].as_array().unwrap().iter().any(|section| {
            section["type"] == "text" && section["label"] == "Region" && section["value"] == "eu"
        }));

        // A failed custom entry still carries its code and names.
        let failed = entry_from_state(&tab, &TabState::error("HTTP 500"), now);
        assert_eq!(failed.short_name, "myt");
        assert_eq!(failed.display_name, "My Tool");
        assert!(failed.sections.is_empty());
    }

    /// The uncommented "accounts signed in inside WSL" recipe from
    /// `config.example.toml`: every comment line from its first `[[custom]]`
    /// to the end of that comment block.
    fn shipped_wsl_recipe() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("config.example.toml");
        let example = std::fs::read_to_string(path).unwrap();
        let (_, after_heading) = example
            .split_once("# Recipe: accounts signed in inside WSL")
            .expect("the WSL recipe heading is gone from config.example.toml");
        let (_, tables) = after_heading
            .split_once("# [[custom]]")
            .expect("the WSL recipe has no [[custom]] table");
        let body: Vec<&str> = tables
            .lines()
            .skip(1)
            .take_while(|line| line.starts_with('#'))
            .map(|line| line.trim_start_matches('#').trim_start())
            .collect();
        format!("[[custom]]\n{}\n", body.join("\n"))
    }

    /// Verify that the example's pointers work against the publisher's
    /// output contract without adding Python to the Cargo test requirements.
    #[test]
    fn shipped_wsl_recipe_projects_a_rekeyed_usage_report() {
        let reset = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let mut published = json!({
            "published_at": "2026-11-20T12:00:00Z",
            "entries": {
                "openai@work": {
                    "plan": "Plus",
                    "stale": false,
                    "metrics": {
                        "ungrouped": {
                            "18000": {"Codex 5h": {"percent": 42, "reset_at": reset}},
                            "604800": {"Codex weekly": {"percent": 17, "reset_at": reset}}
                        }
                    }
                }
            }
        });

        let mut file = tempfile::NamedTempFile::new().unwrap();
        std::io::Write::write_all(&mut file, shipped_wsl_recipe().as_bytes()).unwrap();
        std::io::Write::flush(&mut file).unwrap();
        let config = Config::load_from(file.path()).unwrap();
        let [spec] = config.custom.as_slice() else {
            panic!("the WSL recipe should declare one [[custom]] source");
        };
        assert_eq!(spec.report_id(), "custom:wsl-codex@work");

        let snapshot = crate::custom::mapping::project(&published, spec).unwrap();
        assert_eq!(snapshot.plan.as_deref(), Some("Plus"));
        let read: Vec<_> = snapshot
            .metrics
            .iter()
            .map(|m| (m.label.as_str(), m.pct, m.resets_at))
            .collect();
        assert_eq!(
            read,
            [
                ("Codex 5h", 42, Some(reset)),
                ("Codex weekly", 17, Some(reset))
            ]
        );
        let texts: Vec<_> = snapshot
            .texts
            .iter()
            .map(|t| (t.label.as_str(), t.value.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                ("Stale in WSL", "false"),
                ("Published", "2026-11-20T12:00:00Z")
            ]
        );

        // An account that left the report fails its card by name rather than
        // borrowing the next entry's figures, which a positional pointer into
        // the unfiltered `entries` array would do.
        published["entries"] = json!({"antigravity@0a1b": {"plan": "Plus"}});
        let error = crate::custom::mapping::project(&published, spec)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("/entries/openai@work/plan is missing"),
            "{error}"
        );
    }

    /// Every pid is running: the scan's own liveness filtering is covered by
    /// `context::activity`, so these tests are only about where results land.
    struct EverythingRuns;

    impl ProcessProbe for EverythingRuns {
        fn is_running(&self, _pid: u32, _start_time: Option<&str>) -> bool {
            true
        }
    }

    const FAKE_DEFAULT_CONFIG_DIR: &str = "/nonexistent-home/.claude";

    fn fake_default_creds() -> crate::error::Result<PathBuf> {
        Ok(PathBuf::from(FAKE_DEFAULT_CONFIG_DIR).join(".credentials.json"))
    }

    /// The slot probe minus the Keychain: tests never spawn `security(1)`.
    fn file_only(account: &crate::config::AnthropicAccount) -> crate::error::Result<bool> {
        Ok(account.credentials_path.exists())
    }

    fn test_probes() -> CredentialProbes<'static> {
        CredentialProbes {
            default_path: &fake_default_creds,
            holds_own_credential: &file_only,
            // No Keychain in tests: an account pointing at the default file
            // routes to the default target, whose file fallback is that same
            // file.
            keychain_has_claude_for: &|_| Ok(false),
        }
    }

    /// A temp home holding a default and a `work` Claude config directory,
    /// with the config that points at them and the monitor switched on.
    fn activity_fixture() -> (tempfile::TempDir, Config) {
        let home = tempfile::TempDir::new().unwrap();
        for dir in ["default", "work"] {
            std::fs::create_dir_all(home.path().join(dir).join("sessions")).unwrap();
        }
        let config = Config {
            anthropic: crate::config::AnthropicConfig {
                credentials_path: Some(home.path().join("default").join(".credentials.json")),
                accounts: vec![crate::config::AnthropicAccount {
                    label: "work".into(),
                    credentials_path: home.path().join("work").join(".credentials.json"),
                }],
                ..Default::default()
            },
            ..enabled_context_config()
        };
        (home, config)
    }

    fn live_session(config_dir: &std::path::Path, pid: u32, status: &str) {
        let body = json!({"pid": pid, "kind": "interactive", "status": status});
        std::fs::write(
            config_dir.join("sessions").join(format!("{pid}.json")),
            body.to_string(),
        )
        .unwrap();
    }

    /// #356: each Claude account reads its own `CLAUDE_CONFIG_DIR`; a Desktop
    /// profile (no config dir), an errored entry and other vendors are left out.
    #[test]
    fn activity_targets_map_each_ready_claude_entry_to_its_config_dir() {
        let (home, config) = activity_fixture();
        let mut errored = entry("anthropic@work", vec![]);
        errored.error = Some("rate limited".into());
        let entries = [
            entry("anthropic", vec![]),
            entry("anthropic@work", vec![]),
            entry("anthropic@desktop-only", vec![]),
            entry("cursor", vec![]),
            errored,
        ];

        let targets = activity_targets(&config, &entries, None, &test_probes());

        assert_eq!(
            targets,
            vec![
                (0, home.path().join("default")),
                (1, home.path().join("work")),
            ]
        );
    }

    /// `account switch` moves the live account's credential into the default
    /// slot and empties its named one; the fetch then reads the default, and
    /// so must activity, because that is where `claude` now keeps `sessions/`.
    #[test]
    fn a_switched_account_reads_activity_where_its_fetch_reads_credentials() {
        let (_home, config) = activity_fixture();
        let entries = [entry("anthropic@work", vec![])];
        let default_dir = PathBuf::from(FAKE_DEFAULT_CONFIG_DIR);

        // The fixture's `work` slot holds no credential file.
        assert_eq!(
            activity_targets(&config, &entries, Some("work"), &test_probes()),
            vec![(0, default_dir)]
        );
    }

    /// With a live credential still in the account's own directory (the
    /// `CLAUDE_CONFIG_DIR` layout), being the CLI login changes nothing.
    #[test]
    fn a_live_account_with_its_own_credential_keeps_its_own_directory() {
        let (home, config) = activity_fixture();
        std::fs::write(home.path().join("work").join(".credentials.json"), "{}").unwrap();
        let entries = [entry("anthropic@work", vec![])];

        assert_eq!(
            activity_targets(&config, &entries, Some("work"), &test_probes()),
            vec![(0, home.path().join("work"))]
        );
    }

    #[test]
    fn entries_reading_the_same_directory_are_scanned_once() {
        let (home, mut config) = activity_fixture();
        config
            .anthropic
            .accounts
            .push(crate::config::AnthropicAccount {
                label: "alias".into(),
                credentials_path: home.path().join("default").join(".credentials.json"),
            });
        let entries = [entry("anthropic", vec![]), entry("anthropic@alias", vec![])];

        assert_eq!(
            activity_targets(&config, &entries, None, &test_probes()),
            vec![(0, home.path().join("default"))]
        );
    }

    #[test]
    fn a_bare_relative_credentials_file_names_no_directory() {
        let mut config = enabled_context_config();
        config.anthropic.credentials_path = Some(PathBuf::from("credentials.json"));

        assert!(
            activity_targets(&config, &[entry("anthropic", vec![])], None, &test_probes())
                .is_empty()
        );
    }

    #[test]
    fn activity_lands_on_the_account_whose_sessions_are_live() {
        let (home, config) = activity_fixture();
        live_session(&home.path().join("default"), 101, "busy");
        live_session(&home.path().join("default"), 102, "busy");
        live_session(&home.path().join("default"), 103, "waiting");
        live_session(&home.path().join("work"), 201, "idle");
        let mut entries = [
            entry("anthropic", vec![metric("Session (5h)", 29, "29%", "")]),
            entry("anthropic@work", vec![metric("Session (5h)", 4, "4%", "")]),
        ];

        let targets = activity_targets(&config, &entries, None, &test_probes());
        apply_session_activity(
            &mut entries,
            scan_activity_targets(targets, &EverythingRuns),
        );

        let [busy, idle] = &entries;
        assert_eq!(
            busy.activity,
            Some(SessionActivity {
                working: 2,
                waiting: 1
            })
        );
        match busy.sections.last() {
            Some(ReportSection::Text { label, value, .. }) => {
                assert_eq!(label, ACTIVITY_LABEL);
                assert_eq!(value, "2 working · 1 waiting");
            }
            other => panic!("expected the activity row last, got {other:?}"),
        }
        // An idle account gets neither the field nor a row.
        assert_eq!(idle.activity, None);
        assert_eq!(idle.sections.len(), 1);
    }

    /// Opt-in like the session list: with the monitor off nothing is scanned
    /// and not even `~/.claude.json` is consulted, so a live session changes
    /// nothing. Switched on, the same fixture does produce the row, so the gate
    /// is what made the difference.
    #[tokio::test]
    async fn a_disabled_context_monitor_adds_no_activity() {
        let (home, mut config) = activity_fixture();
        live_session(&home.path().join("default"), 101, "busy");
        let fresh = || {
            [entry(
                "anthropic",
                vec![metric("Session (5h)", 29, "29%", "")],
            )]
        };

        config.context.enabled = false;
        let mut off = fresh();
        attach_session_activity_with(&config, &mut off, EverythingRuns, || {
            panic!("the CLI login must not be read while the monitor is off")
        })
        .await;
        assert_eq!(off[0].activity, None);
        assert_eq!(off[0].sections.len(), 1);

        config.context.enabled = true;
        let mut on = fresh();
        attach_session_activity_with(&config, &mut on, EverythingRuns, || None).await;
        assert_eq!(
            on[0].activity,
            Some(SessionActivity {
                working: 1,
                waiting: 0
            })
        );
    }

    #[test]
    fn json_carries_activity_only_on_an_active_account() {
        let mut active = entry("anthropic", vec![metric("Session (5h)", 29, "29%", "")]);
        apply_session_activity(
            std::slice::from_mut(&mut active),
            vec![(
                0,
                SessionActivity {
                    working: 1,
                    waiting: 2,
                },
            )],
        );
        let entries = [active, entry("anthropic@work", vec![])];

        let value: serde_json::Value =
            serde_json::from_str(&render_json_for_primary(&entries, None)).unwrap();

        let first = &value["entries"][0];
        assert_eq!(first["activity"], json!({"working": 1, "waiting": 2}));
        let row = first["sections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|section| section["label"] == ACTIVITY_LABEL)
            .expect("an activity row");
        assert_eq!(row["type"], "text");
        assert_eq!(row["value"], "1 working · 2 waiting");
        // Additive fields are absent, not null, when there is nothing to say.
        assert!(value["entries"][1].get("activity").is_none());
        assert!(render_text(&entries).contains("1 working · 2 waiting"));
    }

    fn weekly_metric(percent: u16, reset_at: DateTime<Utc>) -> ReportSection {
        let mut section = metric("Weekly (7d)", percent, &format!("{percent}%"), "");
        if let ReportSection::Metric {
            reset_at: at,
            window_secs,
            ..
        } = &mut section
        {
            *at = Some(reset_at);
            *window_secs = Some(7 * 86_400);
        }
        section
    }

    fn priorities_fixture() -> (Vec<Entry>, DateTime<Utc>) {
        let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let mut claude = entry(
            "anthropic",
            vec![weekly_metric(20, now + chrono::Duration::days(3))],
        );
        claude.fetched_at = Some(now);
        (vec![claude], now)
    }

    #[test]
    fn in_process_reports_include_pace_without_sampling_trends() {
        let (entries, now) = priorities_fixture();
        let full = render_snapshot(entries, now, |rows| {
            render_json_document(rows, Some("anthropic"), None)
        });
        let single = render_snapshot(priorities_fixture().0, now, render_json_entries);
        for report in [full, single] {
            let doc: serde_json::Value = serde_json::from_str(&report).unwrap();
            for field in ["metrics", "sections"] {
                let row = &doc["entries"][0][field][0];
                // 20% used four days into a seven-day window.
                assert_eq!(row["elapsed_percent"], 57);
                assert_eq!(row["projected_percent"], 35);
                assert!(row.get("spark").is_none());
                assert!(row.get("spark_points").is_none());
            }
        }
    }

    #[tokio::test]
    async fn usage_json_with_priorities_adds_the_ranking_to_the_same_document() {
        let (entries, now) = priorities_fixture();
        let dir = tempfile::tempdir().unwrap();
        let options = crate::recommendation::Options {
            recent_hours: 3,
            alert: crate::recommendation::Alert::default(),
        };
        let out = usage_json(
            &entries,
            None,
            None,
            Some(options),
            Some(dir.path().to_path_buf()),
            now,
        )
        .await;
        let doc: serde_json::Value = serde_json::from_str(&out).unwrap();

        // The plain report is still all there.
        let plain: serde_json::Value =
            serde_json::from_str(&render_json_document(&entries, None, None)).unwrap();
        assert_eq!(doc["entries"], plain["entries"]);
        assert_eq!(doc["schema_version"], plain["schema_version"]);

        assert_eq!(doc["priority_recent_hours"], 3);
        assert_eq!(
            doc["priority_alert"],
            json!({"unused_percent": 50, "hours": 24})
        );
        assert_eq!(doc["priority_history_available"], true);
        let ranking = doc["ranking"].as_array().unwrap();
        assert_eq!(ranking.len(), 1);
        let row = &ranking[0];
        let mut keys: Vec<&str> = row
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "alert_hours",
                "alert_unused_percent",
                "cycle_percent_per_hour",
                "entry_id",
                "fetched_at",
                "name",
                "pace_percent_per_hour",
                "reason",
                "reason_code",
                "recent_hours",
                "recent_percent_per_hour",
                "remaining_percent",
                "required_percent_per_hour",
                "reset_at",
                "session_exhausted",
                "stale",
                "status",
                "unused_percent",
                "urgent",
                "window",
            ]
        );
        assert_eq!(row["entry_id"], "anthropic");
        assert_eq!(row["window"], "Weekly (7d)");
        assert_eq!(row["status"], "priority");
        assert_eq!(row["remaining_percent"], 80.0);
        // The recommendation is the first row worth using first.
        assert_eq!(doc["recommendation"], *row);
        assert!(dir.path().join("history.json").exists());
    }

    #[tokio::test]
    async fn usage_json_without_priorities_is_byte_for_byte_the_plain_report() {
        let (entries, now) = priorities_fixture();
        let dir = tempfile::tempdir().unwrap();
        let overview = ["anthropic"];
        let out = usage_json(
            &entries,
            Some("anthropic"),
            Some(&overview),
            None,
            Some(dir.path().to_path_buf()),
            now,
        )
        .await;
        assert_eq!(
            out,
            render_json_document(&entries, Some("anthropic"), Some(&overview))
        );
        let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
        for key in [
            "ranking",
            "recommendation",
            "priority_recent_hours",
            "priority_alert",
            "priority_history_available",
        ] {
            assert!(
                doc.get(key).is_none(),
                "{key} only appears with --priorities"
            );
        }
        assert!(
            !dir.path().join("history.json").exists(),
            "nothing is recorded without --priorities"
        );
    }

    #[test]
    fn status_pages_are_not_asked_with_the_switch_off_or_for_a_key_check() {
        let on = Config::default();
        let mut off = Config::default();
        off.ui.provider_status = Some(false);
        assert!(asks_provider_status(&on, Freshness::Cached));
        assert!(!asks_provider_status(&off, Freshness::Cached));
        assert!(!asks_provider_status(&on, Freshness::Wire));
    }

    #[test]
    fn json_rows_serializes_incident_when_present_and_omits_when_none() {
        let mut with_incident = entry("anthropic", vec![]);
        with_incident.incident = Some(crate::incident::IncidentBanner {
            severity: "major_outage".into(),
            title: "Claude API outage".into(),
            url: "https://status.claude.com/".into(),
        });
        let without_incident = entry("openai", vec![]);
        let rows = json_rows(&[with_incident, without_incident]);
        assert_eq!(rows[0]["incident"]["severity"], "major_outage");
        assert_eq!(rows[0]["incident"]["title"], "Claude API outage");
        assert_eq!(rows[0]["incident"]["url"], "https://status.claude.com/");
        assert!(rows[1].get("incident").is_none());
    }
}

#[cfg(test)]
mod default_label_report_tests {
    use super::*;
    use crate::vendor::VendorId;

    fn failed() -> TabState {
        TabState::Error {
            message: "boom".into(),
            plan: None,
        }
    }

    #[test]
    fn default_label_names_the_unnamed_claude_entry_on_the_report_path() {
        let mut config = Config::default();
        config.anthropic.default_label = Some("  home ".into());
        let now = Utc::now();
        let default = entry_from_state_with_config(
            &config,
            &TabId::vendor(VendorId::Anthropic),
            &failed(),
            now,
        );
        assert_eq!(default.display_name, "Claude · home");
        // Selectors stay stable.
        assert_eq!(default.id, "anthropic");
        assert_eq!(default.name, "anthropic");
        // A named account and another vendor are unaffected.
        let named = entry_from_state_with_config(&config, &TabId::account("work"), &failed(), now);
        assert_eq!(named.display_name, "Claude · work");
        let cursor =
            entry_from_state_with_config(&config, &TabId::vendor(VendorId::Cursor), &failed(), now);
        assert_eq!(cursor.display_name, "Cursor");
        // Unset keeps the plain vendor name.
        let plain = entry_from_state_with_config(
            &Config::default(),
            &TabId::vendor(VendorId::Anthropic),
            &failed(),
            now,
        );
        assert_eq!(plain.display_name, "Claude");
    }

    #[test]
    fn grouped_custom_sources_emit_account_qualified_report_ids_and_resolve_back() {
        let config = Config {
            custom: vec![
                crate::config::CustomProviderConfig {
                    id: "gem_personal".into(),
                    name: "Gemini".into(),
                    short_name: "gmp".into(),
                    group: Some("gemini".into()),
                    account: Some("personal".into()),
                    enabled: true,
                    url: "https://api.example.com/p".into(),
                    api_key: Some("k1".into()),
                    metrics: vec![crate::config::CustomMetricSpec {
                        label: "Quota".into(),
                        percent: Some("/pct".into()),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                crate::config::CustomProviderConfig {
                    id: "gem_work".into(),
                    name: "Gemini".into(),
                    short_name: "gmw".into(),
                    group: Some("gemini".into()),
                    account: Some("work".into()),
                    enabled: true,
                    url: "https://api.example.com/w".into(),
                    api_key: Some("k2".into()),
                    metrics: vec![crate::config::CustomMetricSpec {
                        label: "Quota".into(),
                        percent: Some("/pct".into()),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                crate::config::CustomProviderConfig {
                    id: "solo".into(),
                    name: "Solo".into(),
                    short_name: "slo".into(),
                    enabled: true,
                    url: "https://api.example.com/s".into(),
                    api_key: Some("k3".into()),
                    metrics: vec![crate::config::CustomMetricSpec {
                        label: "Quota".into(),
                        percent: Some("/pct".into()),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        config.validate().unwrap();

        let tabs: Vec<TabId> = config.custom.iter().map(TabId::custom).collect();
        let now = Utc::now();
        let entries: Vec<Entry> = tabs
            .iter()
            .map(|tab| entry_from_state_with_config(&config, tab, &failed(), now))
            .collect();
        assert_eq!(entries[0].id, "custom:gemini@personal");
        assert_eq!(entries[0].display_name, "Gemini · personal");
        assert_eq!(entries[1].id, "custom:gemini@work");
        assert_eq!(entries[1].display_name, "Gemini · work");
        assert_eq!(entries[2].id, "custom:solo");
        assert_eq!(entries[2].display_name, "Solo");

        // Targeted refresh resolves `custom:gemini@work` back to the underlying `gem_work` source.
        let targets = expand_antigravity_tabs(&tabs, &[]);
        let matched = report_targets_matching_with_config(&config, &targets, "custom:gemini@work");
        assert_eq!(matched.len(), 1);
        assert!(matches!(
            &matched[0],
            ReportTarget::Tab(TabId {
                source: TabSource::Custom { id, .. },
                account: Some(acct),
                ..
            }) if id == "gem_work" && acct == "work"
        ));

        // Provider filter `custom:gemini` selects both grouped accounts.
        let filtered =
            report_targets_for_filter_with_config(&config, &targets, "custom:gemini", None);
        assert_eq!(filtered.len(), 2);
        let one = report_targets_for_filter_with_config(
            &config,
            &targets,
            "custom:gemini",
            Some("personal"),
        );
        assert_eq!(one.len(), 1);
    }

    #[test]
    fn a_provider_filter_keeps_every_account_of_a_custom_group() {
        use crate::config::CustomProviderConfig;

        // `get_usage` keeps the tabs whose provider id is `provider` before it
        // compares report ids, so a grouped source has to answer to its group
        // there: under `custom:<id>` no provider could reach it.
        let source = |id: &str, grouped: Option<(&str, &str)>| CustomProviderConfig {
            id: id.into(),
            group: grouped.map(|(group, _)| group.into()),
            account: grouped.map(|(_, account)| account.into()),
            ..Default::default()
        };
        let config = Config {
            custom: vec![
                source("gem_home", Some(("gemini", "home"))),
                source("gem_work", Some(("gemini", "work"))),
                source("solo", None),
            ],
            ..Default::default()
        };
        let mut tabs: Vec<TabId> = config.custom.iter().map(TabId::custom).collect();
        tabs.push(TabId::account_for(VendorId::Anthropic, "work"));

        let provider = |tab: &TabId| tab_provider_id(&config, tab);
        assert_eq!(provider(&tabs[0]), "custom:gemini");
        assert_eq!(provider(&tabs[1]), "custom:gemini");
        assert_eq!(provider(&tabs[2]), "custom:solo");
        assert_eq!(provider(&tabs[3]), "anthropic");

        // Both steps of the filter, the way `collect_filtered_json_with` runs them.
        let kept: Vec<TabId> = tabs
            .into_iter()
            .filter(|tab| provider(tab) == "custom:gemini")
            .collect();
        let targets = expand_antigravity_tabs(&kept, &[]);
        let ids = |account: Option<&str>| {
            report_targets_for_filter_with_config(&config, &targets, "custom:gemini", account)
                .iter()
                .map(|target| report_target_id_with_config(&config, target))
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(None), ["custom:gemini@home", "custom:gemini@work"]);
        assert_eq!(ids(Some("work")), ["custom:gemini@work"]);
    }
}

#[cfg(test)]
mod hidden_account_tests {
    use super::*;
    use crate::config::CustomProviderConfig;
    use crate::vendor::VendorId;

    fn config_hiding(ids: &[&str]) -> Config {
        let mut config = Config::default();
        config.ui.hidden_accounts = ids.iter().map(|id| (*id).to_string()).collect();
        config
    }

    fn custom_source(
        id: &str,
        short_name: &str,
        account: Option<&str>,
        url: &str,
    ) -> CustomProviderConfig {
        CustomProviderConfig {
            id: id.into(),
            name: if account.is_some() { "Example" } else { "Solo" }.into(),
            short_name: short_name.into(),
            group: account.map(|_| "example".into()),
            account: account.map(str::to_owned),
            enabled: true,
            url: url.into(),
            api_key: Some("test-key".into()),
            metrics: vec![crate::config::CustomMetricSpec {
                label: "Quota".into(),
                percent: Some("/pct".into()),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn status_line_session(suffix: &str) -> crate::antigravity::statusline::AccountSession {
        crate::antigravity::statusline::AccountSession {
            id_suffix: suffix.into(),
            masked_email: "a***@example.com".into(),
            updated_at: Utc::now(),
            snapshot: crate::usage::AntigravitySnapshot {
                plan: "Pro".into(),
                account: suffix.into(),
                source: crate::usage::AntigravitySource::Statusline,
                session: None,
                weekly: None,
                third_party_session: None,
                third_party_weekly: None,
                model_pools: Vec::new(),
            },
        }
    }

    fn openai_tabs() -> Vec<TabId> {
        vec![
            TabId::vendor(VendorId::Openai),
            TabId::account_for(VendorId::Openai, "work"),
            TabId::account_for(VendorId::Openai, "personal"),
        ]
    }

    fn target_ids(config: &Config, targets: &[ReportTarget]) -> Vec<String> {
        targets
            .iter()
            .map(|target| report_target_id_with_config(config, target))
            .collect()
    }

    fn visible_ids(config: &Config, tabs: &[TabId], freshness: Freshness) -> Vec<String> {
        target_ids(config, &whole_report_targets(config, tabs, &[], freshness))
    }

    /// The claim the switch rests on: a hidden account is not asked for
    /// anything. A report makes its requests per target (`usage_entries_for`,
    /// `provider_statuses_for`), so an account that is not a target is not
    /// fetched. Asserted on the functions the three collectors take their
    /// target list from (`whole_report_targets`, `provider_report_targets`,
    /// `entry_report_targets`) rather than against a mock endpoint: the
    /// collectors themselves load the real config and resolve the real cache
    /// directory, which a test must not touch.
    #[test]
    fn a_hidden_account_is_dropped_and_its_siblings_stay() {
        let config = config_hiding(&["openai@personal"]);
        assert_eq!(
            visible_ids(&config, &openai_tabs(), Freshness::Cached),
            ["openai", "openai@work"]
        );
    }

    #[test]
    fn an_absent_list_keeps_every_target() {
        let config = Config::default();
        assert_eq!(
            visible_ids(&config, &openai_tabs(), Freshness::Cached),
            ["openai", "openai@work", "openai@personal"]
        );
    }

    #[test]
    fn an_id_that_names_no_account_changes_nothing() {
        // A removed account, a typo, a provider that is off, and a provider
        // slug standing where an account id belongs: none of them is an error
        // and none hides a neighbour.
        let config = config_hiding(&["openai@gone", "opnai@work", " openai@work", "open"]);
        assert_eq!(
            visible_ids(&config, &openai_tabs(), Freshness::Cached),
            ["openai", "openai@work", "openai@personal"]
        );
    }

    #[test]
    fn the_key_check_reads_a_hidden_account_off_the_wire() {
        // `collect_filtered_json_from_wire` is the tray's key check: the user
        // just typed a key for this provider and waits for a verdict on it.
        let config = config_hiding(&["openai", "openai@work", "openai@personal"]);
        assert!(visible_ids(&config, &openai_tabs(), Freshness::Cached).is_empty());
        assert_eq!(
            visible_ids(&config, &openai_tabs(), Freshness::Wire),
            ["openai", "openai@work", "openai@personal"]
        );
    }

    fn example_custom_config(hidden: &[&str]) -> Config {
        let mut config = config_hiding(hidden);
        config.custom = vec![
            custom_source(
                "example_personal",
                "exp",
                Some("personal"),
                "https://example.com/p",
            ),
            custom_source("example_work", "exw", Some("work"), "https://example.com/w"),
            custom_source("solo", "sol", None, "https://example.com/s"),
        ];
        config.validate().unwrap();
        config
    }

    #[test]
    fn a_grouped_custom_account_is_hidden_by_its_report_id() {
        let mut config = example_custom_config(&["custom:example@work"]);
        let tabs: Vec<TabId> = config.custom.iter().map(TabId::custom).collect();
        assert_eq!(
            visible_ids(&config, &tabs, Freshness::Cached),
            ["custom:example@personal", "custom:solo"]
        );

        // The source's own `id` is not the report id of a grouped account, so
        // listing it hides nothing.
        config.ui.hidden_accounts = vec!["custom:example_work".into()];
        assert_eq!(visible_ids(&config, &tabs, Freshness::Cached).len(), 3);
    }

    #[test]
    fn a_filtered_custom_group_obeys_hidden_accounts() {
        let mut config = example_custom_config(&["custom:example@work"]);
        let tabs: Vec<_> = config.custom.iter().map(TabId::custom).collect();
        let ids = |config: &Config, provider: &str, account: Option<&str>| {
            provider_report_targets(config, &tabs, &[], provider, account, Freshness::Cached)
                .map(|targets| target_ids(config, &targets))
        };
        assert_eq!(
            ids(&config, "custom:example", None).unwrap(),
            ["custom:example@personal"]
        );
        assert_eq!(
            ids(&config, "custom:example", Some("work")).unwrap_err(),
            "custom:example account work is listed in [ui] hidden_accounts"
        );
        assert_eq!(
            ids(&config, "custom:example_work", None).unwrap_err(),
            "no enabled provider matches custom:example_work"
        );

        config
            .ui
            .hidden_accounts
            .push("custom:example@personal".into());
        assert_eq!(
            ids(&config, "custom:example", None).unwrap_err(),
            "custom:example is listed in [ui] hidden_accounts"
        );
        assert_eq!(ids(&config, "custom:solo", None).unwrap(), ["custom:solo"]);
    }

    #[test]
    fn a_status_line_session_is_hidden_by_its_own_id_or_by_its_tab() {
        let tabs = [TabId::vendor(VendorId::Antigravity)];
        let sessions = [
            status_line_session("000000000001"),
            status_line_session("000000000002"),
        ];
        let ids = |config: &Config| -> Vec<String> {
            let targets = whole_report_targets(config, &tabs, &sessions, Freshness::Cached);
            target_ids(config, &targets)
        };
        assert_eq!(
            ids(&config_hiding(&["antigravity@000000000001"])),
            ["antigravity@000000000002"]
        );
        // The TUI has one Antigravity tab; hiding it hides what the report
        // expands it into.
        assert!(ids(&config_hiding(&["antigravity"])).is_empty());
    }

    #[test]
    fn a_report_with_every_account_hidden_says_which_key_did_it() {
        let Err(error) = visible_entries_or_all_hidden(Vec::new(), "/example/config.toml") else {
            panic!("a report without entries is an error, not an empty document");
        };
        assert_eq!(
            error,
            "every enabled account is listed in [ui] hidden_accounts in /example/config.toml"
        );
    }

    /// The provider filter behind MCP `get_usage` and the tray's key check.
    #[test]
    fn a_provider_report_leaves_hidden_accounts_out_and_says_so_when_none_is_left() {
        let tabs = openai_tabs();
        let ids = |config: &Config, account: Option<&str>, freshness: Freshness| {
            provider_report_targets(config, &tabs, &[], "openai", account, freshness)
                .map(|targets| target_ids(config, &targets))
        };

        let one_hidden = config_hiding(&["openai@personal"]);
        assert_eq!(
            ids(&one_hidden, None, Freshness::Cached).unwrap(),
            ["openai", "openai@work"]
        );
        assert_eq!(
            ids(&one_hidden, Some("work"), Freshness::Cached).unwrap(),
            ["openai@work"]
        );
        // Asked for by name, the hidden account is an error that names the
        // key, not a reading and not "no such provider".
        assert_eq!(
            ids(&one_hidden, Some("personal"), Freshness::Cached).unwrap_err(),
            "openai account personal is listed in [ui] hidden_accounts"
        );
        // An account that does not exist keeps the message it always had.
        assert_eq!(
            ids(&one_hidden, Some("gone"), Freshness::Cached).unwrap_err(),
            "no enabled provider matches openai account gone"
        );

        let all_hidden = config_hiding(&["openai", "openai@work", "openai@personal"]);
        assert_eq!(
            ids(&all_hidden, None, Freshness::Cached).unwrap_err(),
            "openai is listed in [ui] hidden_accounts"
        );
        // The key check reads off the wire and is not filtered.
        assert_eq!(
            ids(&all_hidden, None, Freshness::Wire).unwrap(),
            ["openai", "openai@work", "openai@personal"]
        );
    }

    /// The one-entry refresh behind a frontend's per-provider "Refresh".
    #[test]
    fn an_entry_report_refuses_a_hidden_account_and_names_the_key() {
        let config = config_hiding(&["openai@personal", "antigravity@000000000001"]);
        let mut tabs = openai_tabs();
        tabs.push(TabId::vendor(VendorId::Antigravity));
        let sessions = [
            status_line_session("000000000001"),
            status_line_session("000000000002"),
        ];
        let ids = |entry_id: &str| {
            entry_report_targets(&config, &tabs, &sessions, entry_id)
                .map(|targets| target_ids(&config, &targets))
        };

        assert_eq!(ids("openai@work").unwrap(), ["openai@work"]);
        assert_eq!(
            ids("antigravity@000000000002").unwrap(),
            ["antigravity@000000000002"]
        );
        assert_eq!(
            ids("openai@personal").unwrap_err(),
            "openai@personal is listed in [ui] hidden_accounts"
        );
        assert_eq!(
            ids("antigravity@000000000001").unwrap_err(),
            "antigravity@000000000001 is listed in [ui] hidden_accounts"
        );
        assert_eq!(
            ids("openai@gone").unwrap_err(),
            "no enabled provider matches openai@gone"
        );
    }

    #[test]
    fn settings_rows_cover_named_accounts_and_the_default_beside_them() {
        let mut config = config_hiding(&[]);
        config.custom = vec![
            custom_source(
                "example_personal",
                "exp",
                Some("personal"),
                "https://example.com/p",
            ),
            custom_source("example_work", "exw", Some("work"), "https://example.com/w"),
            custom_source("solo", "sol", None, "https://example.com/s"),
        ];
        let mut tabs = vec![TabId::vendor(VendorId::Cursor)];
        tabs.extend(openai_tabs());
        tabs.push(TabId::account("work"));
        tabs.push(TabId::desktop_account("personal"));
        // A provider's only account still gets a row when it is a named one.
        tabs.push(TabId::account_for(VendorId::Copilot, "work"));
        tabs.extend(config.custom.iter().map(TabId::custom));

        let rows = account_switch_rows(&config, &tabs);
        let ids: Vec<&str> = rows.iter().map(|(id, _)| id.as_str()).collect();
        // Cursor and the ungrouped custom source are a default account with
        // no named one beside it: the provider's own switch is the control,
        // so they get no account row.
        assert_eq!(
            ids,
            [
                "openai",
                "openai@work",
                "openai@personal",
                "anthropic@work",
                "anthropic@personal",
                "copilot@work",
                "custom:example@personal",
                "custom:example@work",
            ]
        );
        let label = |id: &str| rows.iter().find(|(row, _)| row == id).unwrap().1.clone();
        assert_eq!(label("openai"), "Codex");
        assert_eq!(label("openai@work"), "Codex · work");
        assert_eq!(label("anthropic@personal"), "Claude · personal (desktop)");
        assert_eq!(label("custom:example@work"), "Example · work");
    }

    #[test]
    fn settings_rows_always_include_what_the_list_names() {
        // A single-account provider hidden by hand, and an id with no tab
        // behind it: both must be reachable, or they could never be shown
        // again from the overlay.
        let config = config_hiding(&["cursor", "openai@gone"]);
        let rows = account_switch_rows(&config, &[TabId::vendor(VendorId::Cursor)]);
        assert_eq!(
            rows,
            [
                ("cursor".to_string(), "Cursor".to_string()),
                ("openai@gone".to_string(), "openai@gone".to_string()),
            ]
        );
    }
}
