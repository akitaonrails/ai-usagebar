//! OpenAI renderer — mirrors Anthropic's rolling-window layout while omitting
//! any 5h or weekly window the Codex endpoint does not report.

use std::collections::HashMap;

use chrono::{DateTime, Utc};

use crate::countdown;
use crate::format::{
    placeholders, reset_credit_lines, reset_credits, substitute, updated_at_hm, window_placeholders,
};
use crate::pacing::PaceSeverity;
use crate::pango::{color_span, escape, severity_color, severity_for};
use crate::theme::Theme;
use crate::tooltip::{
    Line as TooltipLine, WindowRow, push_window, push_window_with_row, render_bordered,
};
use crate::usage::{OpenAiSnapshot, OpenAiSource, UsageWindow};
use crate::vendor::{RenderOpts, VendorId, VendorOutcome};
use crate::waybar::{Class, WaybarOutput};

use super::fetch::FetchOutcome;

pub const DEFAULT_FORMAT: &str = "{oai_session_pct}% · {oai_session_reset}";
const WEEKLY_ONLY_FORMAT: &str = "{oai_weekly_pct}% · {oai_weekly_reset}";
const NO_WINDOWS_FORMAT: &str = "{oai_plan}";

pub fn build_placeholders(
    snap: &OpenAiSnapshot,
    opts: &RenderOpts,
    now: DateTime<Utc>,
) -> HashMap<&'static str, String> {
    let session = window_placeholders(snap.session.as_ref(), opts, now);
    let weekly = window_placeholders(snap.weekly.as_ref(), opts, now);
    let cr_pct = snap
        .code_review
        .as_ref()
        .map(|w| w.utilization_pct)
        .unwrap_or(0);
    let credit_balance = snap
        .credits
        .as_ref()
        .map(|c| c.balance.clone())
        .unwrap_or_else(|| "n/a".into());
    let local_msgs = snap
        .credits
        .as_ref()
        .and_then(|c| c.approx_local_messages)
        .map(|(a, b)| format!("{a}-{b}"))
        .unwrap_or_default();
    let cloud_msgs = snap
        .credits
        .as_ref()
        .and_then(|c| c.approx_cloud_messages)
        .map(|(a, b)| format!("{a}-{b}"))
        .unwrap_or_default();
    let resets = snap.reset_credits.clone().unwrap_or_default();
    let reset_summary = reset_credits(&resets);

    placeholders(vec![
        ("icon", "󱢆".to_string()),
        ("vendor_short", VendorId::Openai.short_name().to_string()),
        // Cross-vendor aliases — same names work across all vendors so a
        // single `--format '{vendor_short} {session_pct}% · {session_reset}'`
        // renders correctly during scroll-cycle.
        ("session_pct", session.pct.clone()),
        ("session_reset", session.reset.clone()),
        ("weekly_pct", weekly.pct.clone()),
        ("weekly_reset", weekly.reset.clone()),
        ("session_elapsed", session.elapsed.clone()),
        ("weekly_elapsed", weekly.elapsed.clone()),
        ("plan", snap.plan.clone()),
        ("oai_plan", snap.plan.clone()),
        ("oai_session_pct", session.pct),
        ("oai_session_reset", session.reset),
        ("oai_session_elapsed", session.elapsed),
        ("oai_session_pace", session.ratio_pace),
        ("oai_session_pace_indicator", session.point_pace),
        ("oai_weekly_pct", weekly.pct),
        ("oai_weekly_reset", weekly.reset),
        ("oai_weekly_elapsed", weekly.elapsed),
        ("oai_weekly_pace", weekly.ratio_pace),
        ("oai_weekly_pace_indicator", weekly.point_pace),
        (
            "oai_spend_pct",
            snap.individual_limit
                .as_ref()
                .map(|l| l.used_pct.to_string())
                .unwrap_or_default(),
        ),
        (
            "oai_spend_reset",
            snap.individual_limit
                .as_ref()
                .map(|l| countdown::format(l.resets_at, now))
                .unwrap_or_default(),
        ),
        ("oai_code_review_pct", cr_pct.to_string()),
        ("oai_credit_balance", credit_balance),
        ("oai_local_msgs", local_msgs),
        ("oai_cloud_msgs", cloud_msgs),
        ("oai_resets_available", resets.available.to_string()),
        ("oai_resets", reset_summary),
        (
            "oai_extra_limits",
            snap.additional_limits
                .iter()
                .map(|l| {
                    let worst = [l.session.as_ref(), l.weekly.as_ref()]
                        .into_iter()
                        .flatten()
                        .map(|w| w.utilization_pct)
                        .max()
                        .unwrap_or(0);
                    format!("{} {}%", l.name, worst)
                })
                .collect::<Vec<_>>()
                .join(" · "),
        ),
        (
            "oai_unavailable_models",
            snap.unavailable_models
                .iter()
                .map(|m| m.model.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        ),
    ])
}

/// The Credits block's balance line, shared by the Waybar tooltip and the
/// TUI. The block is already labelled Credits, so the line is the figure
/// alone: `unlimited`, a count of Codex credits with its thousands grouped
/// (`62,500`), or a non-numeric string as the vendor sent it. The
/// deserializer (`types.rs`) normalizes every numeric input to a bare count,
/// so this one place decides "is it a count?" and the two renderers cannot
/// disagree.
pub(crate) fn credit_balance_label(c: &crate::usage::OpenAiCredits) -> Option<String> {
    if c.unlimited {
        return Some("unlimited".into());
    }
    if credit_balance_is_count(&c.balance) {
        return Some(group_thousands(c.balance.trim()));
    }
    // Business can report available credits with no balance to display.
    (!c.balance.trim().is_empty()).then(|| c.balance.clone())
}

/// `62500` → `62,500`, `-1234.5` → `-1,234.5`: commas between the integer
/// part's groups of three, the sign and the fraction left as they were.
fn group_thousands(count: &str) -> String {
    let (sign, unsigned) = match count.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", count),
    };
    let (int, frac) = match unsigned.split_once('.') {
        Some((int, frac)) => (int, Some(frac)),
        None => (unsigned, None),
    };
    let mut grouped = String::with_capacity(int.len() + int.len() / 3);
    for (i, digit) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    match frac {
        Some(frac) => format!("{sign}{grouped}.{frac}"),
        None => format!("{sign}{grouped}"),
    }
}

/// Whether a stored balance is a count of credits. The deserializer turns
/// every numeric wire value into a bare number ("62500", "12.5"), so this is
/// true exactly for those; a string that still does not parse as a finite
/// f64 ("$2.50", "n/a") is vendor text, and a non-finite parse ("NaN", "inf")
/// is not a count a user can read either.
fn credit_balance_is_count(balance: &str) -> bool {
    balance.trim().parse::<f64>().is_ok_and(f64::is_finite)
}

pub fn severity(snap: &OpenAiSnapshot) -> PaceSeverity {
    let windows = [
        snap.session.as_ref(),
        snap.weekly.as_ref(),
        snap.code_review.as_ref(),
    ];
    let max = windows
        .into_iter()
        .flatten()
        .map(|window| window.utilization_pct)
        .chain(snap.individual_limit.as_ref().map(|l| l.used_pct))
        .max()
        .unwrap_or(0);
    severity_for(max)
}

pub fn render(
    outcome: &VendorOutcome,
    snap: &OpenAiSnapshot,
    theme: &Theme,
    opts: &RenderOpts,
    now: DateTime<Utc>,
) -> WaybarOutput {
    let class = Class::from(severity(snap));
    let format = opts
        .format
        .clone()
        .unwrap_or_else(|| default_format(snap).to_string());
    let mut values = build_placeholders(snap, opts, now);
    // Both sinks fed by this map (bar text and --tooltip-format) are Pango
    // markup. The plan label, model names and the credit balance string are
    // API-controlled, so escape their aliases at the projection boundary. The
    // default tooltip escapes the raw snapshot.
    for key in [
        "plan",
        "oai_plan",
        "oai_extra_limits",
        "oai_unavailable_models",
        "oai_credit_balance",
    ] {
        if let Some(value) = values.get_mut(key) {
            *value = escape(value);
        }
    }

    let mut text = substitute(&format, &values);
    if outcome.stale {
        text.push_str(" ⏸");
    }
    let wrapper_color = severity_color(severity(snap), theme).to_string();
    let icon_prefix = match opts.icon.as_deref() {
        Some(ic) if !ic.is_empty() => format!("{ic} "),
        _ => String::new(),
    };
    let bar_text = color_span(&wrapper_color, &format!("{icon_prefix}{text}"));

    let tooltip = if let Some(fmt) = opts.tooltip_format.as_deref() {
        substitute(fmt, &values)
    } else {
        render_tooltip(outcome, snap, theme, opts, now)
    };

    WaybarOutput {
        text: bar_text,
        tooltip,
        class,
    }
}

fn default_format(snap: &OpenAiSnapshot) -> &'static str {
    if snap.session.is_some() {
        return DEFAULT_FORMAT;
    }
    if snap.weekly.is_some() {
        return WEEKLY_ONLY_FORMAT;
    }
    if snap.individual_limit.is_some() {
        return "{oai_spend_pct}% · {oai_spend_reset}";
    }
    NO_WINDOWS_FORMAT
}

pub(crate) fn spend_detail(limit: &crate::usage::OpenAiSpendLimit, now: DateTime<Utc>) -> String {
    let remaining = 100 - limit.used_pct;
    match limit.resets_at {
        Some(at) => format!(
            "{remaining}% remaining · resets in {}",
            countdown::format(Some(at), now)
        ),
        None => format!("{remaining}% remaining"),
    }
}

fn render_tooltip(
    outcome: &VendorOutcome,
    snap: &OpenAiSnapshot,
    theme: &Theme,
    opts: &RenderOpts,
    now: DateTime<Utc>,
) -> String {
    let blue = &theme.blue;
    let dim = &theme.dim;
    let fg = &theme.fg;
    let row =
        |w: &UsageWindow| WindowRow::paced(w, now, opts.pace_tolerance, opts.tooltip_pace_pts);

    let mut lines: Vec<TooltipLine> = Vec::new();
    lines.push(TooltipLine::Center(format!(
        "<span font_weight='bold' foreground='{blue}'>{plan}</span>",
        plan = escape(&snap.plan)
    )));
    lines.push(TooltipLine::Sep);
    lines.push(TooltipLine::Body("".into()));

    if let Some(session) = snap.session.as_ref() {
        push_window_with_row(
            &mut lines,
            "  󰔟  Codex 5h",
            session,
            theme,
            now,
            row(session),
        );
    } else if snap.weekly.is_some() {
        lines.push(TooltipLine::Body(format!(
            " <span foreground='{dim}'>  Codex 5h — Not reported</span>"
        )));
    }
    if let Some(weekly) = snap.weekly.as_ref() {
        if snap.session.is_some() {
            lines.push(TooltipLine::Body("".into()));
        }
        push_window_with_row(
            &mut lines,
            "  󰃰  Codex weekly",
            weekly,
            theme,
            now,
            row(weekly),
        );
    } else if snap.session.is_some() {
        lines.push(TooltipLine::Body("".into()));
        lines.push(TooltipLine::Body(format!(
            " <span foreground='{dim}'>  Codex weekly — Not reported</span>"
        )));
    }
    if let Some(limit) = &snap.individual_limit {
        if snap.session.is_some() || snap.weekly.is_some() {
            lines.push(TooltipLine::Body("".into()));
        }
        lines.push(TooltipLine::Body(format!(
            " <span foreground='{fg}'>Individual limit · {}% used</span>",
            limit.used_pct
        )));
        lines.push(TooltipLine::Body(format!(
            " <span foreground='{dim}'>{}</span>",
            spend_detail(limit, now)
        )));
    } else if snap.session.is_none() && snap.weekly.is_none() {
        lines.push(TooltipLine::Body(format!(
            " <span foreground='{dim}'>no usage windows reported</span>"
        )));
    }

    if let Some(cr) = snap.code_review.as_ref() {
        lines.push(TooltipLine::Body("".into()));
        push_window(
            &mut lines,
            "  󱦰  Code review (weekly)",
            cr,
            theme,
            now,
            None,
        );
    }

    for limit in &snap.additional_limits {
        let name = escape(&limit.name);
        if let Some(w) = limit.session.as_ref() {
            lines.push(TooltipLine::Body("".into()));
            push_window(
                &mut lines,
                &format!("  󰔟  {name} (5h)"),
                w,
                theme,
                now,
                None,
            );
        }
        if let Some(w) = limit.weekly.as_ref() {
            lines.push(TooltipLine::Body("".into()));
            push_window(
                &mut lines,
                &format!("  󰃰  {name} (7d)"),
                w,
                theme,
                now,
                None,
            );
        }
    }

    // A model the account cannot dispatch to shows up in no percentage, so it
    // is stated rather than left to be inferred from healthy bars.
    if !snap.unavailable_models.is_empty() {
        lines.push(TooltipLine::Body("".into()));
        lines.push(TooltipLine::Sep);
        for model in &snap.unavailable_models {
            let detail = match model.available_at {
                Some(at) => format!("back {}", countdown::format(Some(at), now)),
                None => "at capacity".to_string(),
            };
            lines.push(TooltipLine::Body(format!(
                " <span foreground='{red}'>  󰅚  {model}</span> <span foreground='{dim}'>{detail}</span>",
                red = theme.red,
                model = escape(&model.model),
            )));
        }
    }

    if let Some(label) = snap.credits.as_ref().and_then(credit_balance_label) {
        lines.push(TooltipLine::Body("".into()));
        lines.push(TooltipLine::Sep);
        lines.push(TooltipLine::Body(format!(
            " <span foreground='{fg}'>  󰄑  Credits</span>"
        )));
        lines.push(TooltipLine::Body(format!(
            " <span foreground='{dim}'>     {b}</span>",
            b = escape(&label)
        )));
    }

    if let Some(resets) = &snap.reset_credits {
        lines.push(TooltipLine::Body("".into()));
        lines.push(TooltipLine::Sep);
        lines.push(TooltipLine::Body(format!(
            " <span foreground='{fg}'>  󰁯  Reset credits</span>"
        )));
        for line in reset_credit_lines(resets, now) {
            lines.push(TooltipLine::Body(format!(
                " <span foreground='{dim}'>     {}</span>",
                escape(&line)
            )));
        }
    }

    if matches!(snap.source, OpenAiSource::Unavailable) {
        lines.push(TooltipLine::Body("".into()));
        lines.push(TooltipLine::Sep);
        lines.push(TooltipLine::Body(format!(
            " <span foreground='{dim}'>Codex plan usage requires Codex OAuth.</span>"
        )));
        lines.push(TooltipLine::Body(format!(
            " <span foreground='{dim}'>Run `codex login` to enable.</span>"
        )));
    }

    if let Some((code, msg)) = outcome.last_error.as_ref()
        && *code != 0
    {
        let (icon, ecolor) = if *code >= 500 {
            ("󰅚", theme.red.as_str())
        } else {
            ("󰀪", theme.orange.as_str())
        };
        lines.push(TooltipLine::Body("".into()));
        lines.push(TooltipLine::Sep);
        lines.push(TooltipLine::Body(format!(
            " <span foreground='{ecolor}'>  {icon}  HTTP {code}</span>"
        )));
        lines.push(TooltipLine::Body(format!(
            "     <span foreground='{dim}'>{}</span>",
            escape(msg)
        )));
    }

    let updated = updated_at_hm(now, outcome.cache_age);
    lines.push(TooltipLine::Body("".into()));
    lines.push(TooltipLine::Sep);
    lines.push(TooltipLine::Body(format!(
        " <span foreground='{dim}'>  󰅐  Updated {updated}</span>"
    )));

    render_bordered(&lines, theme)
}

impl From<FetchOutcome> for VendorOutcome {
    fn from(o: FetchOutcome) -> Self {
        o.map(crate::usage::VendorSnapshot::Openai)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{OpenAiSnapshot, OpenAiSource, UsageWindow};
    use chrono::TimeZone;

    fn sample() -> OpenAiSnapshot {
        OpenAiSnapshot {
            plan: "ChatGPT Plus".into(),
            session: Some(UsageWindow {
                utilization_pct: 1,
                resets_at: Some(Utc::now() + chrono::Duration::hours(5)),
                window_duration: chrono::Duration::hours(5),
            }),
            weekly: Some(UsageWindow {
                utilization_pct: 0,
                resets_at: Some(Utc::now() + chrono::Duration::days(7)),
                window_duration: chrono::Duration::days(7),
            }),
            code_review: None,
            individual_limit: None,
            additional_limits: Vec::new(),
            unavailable_models: Vec::new(),
            credits: None,
            reset_credits: Default::default(),
            source: OpenAiSource::CodexOauth,
        }
    }

    fn oc(s: OpenAiSnapshot) -> VendorOutcome {
        VendorOutcome {
            snapshot: crate::usage::VendorSnapshot::Openai(s),
            stale: false,
            last_error: None,
            cache_age: Some(std::time::Duration::from_secs(15)),
        }
    }

    fn opts() -> RenderOpts {
        RenderOpts {
            format: None,
            tooltip_format: None,
            icon: None,
            pace_tolerance: 5,
            format_pace_color: false,
            tooltip_pace_pts: false,
        }
    }

    #[test]
    fn default_format_renders_session() {
        let s = sample();
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(out.text.contains("1%"));
    }

    #[test]
    fn dual_window_placeholders_keep_existing_values() {
        let s = sample();
        let values = build_placeholders(&s, &opts(), Utc::now());
        assert_eq!(values["oai_session_pct"], "1");
        assert_eq!(values["oai_weekly_pct"], "0");
        assert_eq!(values["session_pct"], "1");
        assert_eq!(values["weekly_pct"], "0");
        // Cross-vendor elapsed aliases must mirror the oai_* values so the
        // macOS menu bar can render pace markers for OpenAI.
        assert_eq!(values["session_elapsed"], values["oai_session_elapsed"]);
        assert_eq!(values["weekly_elapsed"], values["oai_weekly_elapsed"]);
        assert!(!values["session_elapsed"].is_empty());
        assert!(!values["weekly_elapsed"].is_empty());
    }

    #[test]
    fn tooltip_has_both_windows() {
        let s = sample();
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(out.tooltip.contains("Codex 5h"));
        assert!(out.tooltip.contains("Codex weekly"));
        assert!(!out.tooltip.contains("Code review"));
        assert!(!out.tooltip.contains("Credits"));
    }

    #[test]
    fn weekly_only_snapshot_uses_weekly_default_and_marks_session_unreported() {
        let mut s = sample();
        s.session = None;
        s.weekly.as_mut().unwrap().utilization_pct = 66;
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(out.text.contains("66%"));
        assert!(out.tooltip.contains("Codex weekly"));
        assert!(out.tooltip.contains("Codex 5h — Not reported"));

        let values = build_placeholders(&s, &opts(), Utc::now());
        assert_eq!(values["oai_session_pct"], "");
        assert_eq!(values["oai_weekly_pct"], "66");
    }

    #[test]
    fn business_spend_limit() {
        // A Business account can have a per-user cap without any rolling windows.
        let response: crate::openai::types::UsageResponse = serde_json::from_str(
            r#"{
            "plan_type":"business","rate_limit":null,
            "credits":{"has_credits":true,"unlimited":false,"balance":null},
            "spend_control":{"individual_limit":{"unit":"credit","used_percent":24,
                "remaining_percent":76,"reset_at":1800000000}}
        }"#,
        )
        .unwrap();
        let now = DateTime::from_timestamp(1799996400, 0).unwrap();
        let cached = serde_json::to_string(&response).unwrap();
        let response: crate::openai::types::UsageResponse = serde_json::from_str(&cached).unwrap();
        let s = response.into_snapshot_at(None, Some(now)).unwrap();
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), now);
        assert!(out.text.contains("24%"), "{}", out.text);
        assert!(out.tooltip.contains("76% remaining"));
        assert!(out.text.contains("1h 00m"));
        assert!(!out.tooltip.contains("Credits"));
        assert!(!out.tooltip.contains("no usage windows reported"));
        assert!(s.session.is_none() && s.weekly.is_none());
    }

    #[test]
    fn no_windows_uses_plan_only_format_and_reports_absence() {
        let mut s = sample();
        s.session = None;
        s.weekly = None;
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(out.text.contains("ChatGPT Plus"));
        assert!(!out.text.contains('%'));
        assert!(out.tooltip.contains("no usage windows reported"));
        assert!(!out.tooltip.contains("Codex 5h"));
        assert!(!out.tooltip.contains("Codex weekly"));
        // No windows means max utilization is 0, i.e. the lowest severity.
        assert_eq!(severity(&s), PaceSeverity::Low);
    }

    #[test]
    fn session_only_snapshot_marks_weekly_unreported_and_keeps_placeholders_empty() {
        let mut s = sample();
        s.weekly = None;
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(out.text.contains("1%"));
        assert!(out.tooltip.contains("Codex 5h"));
        assert!(out.tooltip.contains("Codex weekly — Not reported"));

        let values = build_placeholders(&s, &opts(), Utc::now());
        assert_eq!(values["oai_session_pct"], "1");
        assert_eq!(values["oai_weekly_pct"], "");
        assert_eq!(values["oai_weekly_reset"], "");
        assert_eq!(values["oai_weekly_elapsed"], "");
        assert_eq!(values["weekly_pct"], "");
    }

    #[test]
    fn a_credit_count_groups_its_thousands_and_nothing_else() {
        for (count, shown) in [
            ("0", "0"),
            ("999", "999"),
            ("1000", "1,000"),
            ("62500", "62,500"),
            ("1234567.89", "1,234,567.89"),
            ("12.5", "12.5"),
            ("-1234", "-1,234"),
        ] {
            assert_eq!(group_thousands(count), shown, "{count}");
        }
    }

    #[test]
    fn tooltip_includes_credits_block_when_present() {
        let mut s = sample();
        s.credits = Some(crate::usage::OpenAiCredits {
            balance: "62500".into(),
            has_credits: true,
            unlimited: false,
            approx_local_messages: Some((100, 200)),
            approx_cloud_messages: Some((30, 50)),
        });
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(out.tooltip.contains("Credits"));
        // The balance is a count of Codex credits, not dollars: it reads as
        // a bare number followed by `credits`.
        assert!(out.tooltip.contains("     62,500<"), "{}", out.tooltip);
        assert!(!out.tooltip.contains("$"), "{}", out.tooltip);
        // The estimated message counts are no longer listed under the block,
        // even though the response reports both ranges.
        assert!(!out.tooltip.contains("local messages"), "{}", out.tooltip);
        assert!(!out.tooltip.contains("cloud messages"), "{}", out.tooltip);

        // The placeholder carries the bare count: no `credits`, no `$`.
        let values = build_placeholders(&s, &opts(), Utc::now());
        assert_eq!(values["oai_credit_balance"], "62500");
        // The message-count placeholders are a public format contract and
        // still carry the ranges.
        assert_eq!(values["oai_local_msgs"], "100-200");
        assert_eq!(values["oai_cloud_msgs"], "30-50");
    }

    /// The decision behind the omission: with both ranges reported, no line
    /// of the tooltip may carry a message estimate.
    #[test]
    fn tooltip_omits_local_and_cloud_message_lines_when_both_ranges_are_reported() {
        let mut s = sample();
        s.credits = Some(crate::usage::OpenAiCredits {
            balance: "62500".into(),
            has_credits: true,
            unlimited: false,
            approx_local_messages: Some((100, 200)),
            approx_cloud_messages: Some((30, 50)),
        });
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(out.tooltip.contains("     62,500<"), "{}", out.tooltip);
        assert!(!out.tooltip.contains("local messages"), "{}", out.tooltip);
        assert!(!out.tooltip.contains("cloud messages"), "{}", out.tooltip);
    }

    /// A balance the deserializer could not read as a number is vendor text, so
    /// it is shown as sent, without a unit it does not have.
    #[test]
    fn tooltip_keeps_non_numeric_balance_text_without_credits() {
        let mut s = sample();
        s.credits = Some(crate::usage::OpenAiCredits {
            balance: "$5.00".into(),
            has_credits: true,
            unlimited: false,
            approx_local_messages: None,
            approx_cloud_messages: None,
        });
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(out.tooltip.contains("     $5.00"), "{}", out.tooltip);
        assert!(!out.tooltip.contains("$5.00 credits"), "{}", out.tooltip);
    }

    #[test]
    fn tooltip_shows_unlimited_balance_without_a_count() {
        let mut s = sample();
        s.credits = Some(crate::usage::OpenAiCredits {
            balance: "".into(),
            has_credits: false,
            unlimited: true,
            approx_local_messages: None,
            approx_cloud_messages: None,
        });
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(out.tooltip.contains("     unlimited"), "{}", out.tooltip);
        assert!(!out.tooltip.contains("credits"), "{}", out.tooltip);
    }

    #[test]
    fn tooltip_reports_banked_resets_and_stays_silent_without_them() {
        let s = sample();
        let quiet = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(!quiet.tooltip.contains("available"), "{}", quiet.tooltip);

        let mut s = s;
        s.reset_credits = Some(crate::usage::ResetCredits {
            available: 2,
            credits: vec![
                crate::usage::ResetCredit {
                    title: Some("Full reset (Weekly + 5 hr)".into()),
                    expires_at: Some(Utc::now() + chrono::Duration::days(13)),
                },
                crate::usage::ResetCredit {
                    title: Some("Full reset (Weekly + 5 hr)".into()),
                    expires_at: Some(
                        Utc::now() + chrono::Duration::days(13) + chrono::Duration::hours(6),
                    ),
                },
            ],
        });
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(out.tooltip.contains("Reset credits"), "{}", out.tooltip);
        assert_eq!(
            out.tooltip.matches("Full reset (Weekly + 5 hr)").count(),
            2,
            "{}",
            out.tooltip
        );

        let values = build_placeholders(&s, &opts(), Utc::now());
        assert_eq!(values["oai_resets_available"], "2");
        assert_eq!(values["oai_resets"], "2 resets available");
    }

    #[test]
    fn tooltip_says_none_available_when_the_response_states_zero_resets() {
        let mut s = sample();
        s.reset_credits = Some(crate::usage::ResetCredits::default());
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(out.tooltip.contains("Reset credits"), "{}", out.tooltip);
        assert!(out.tooltip.contains("None available"), "{}", out.tooltip);

        let values = build_placeholders(&s, &opts(), Utc::now());
        assert_eq!(values["oai_resets_available"], "0");
        assert_eq!(values["oai_resets"], "0 resets available");
    }

    #[test]
    fn unavailable_source_shows_codex_login_hint() {
        let mut s = sample();
        s.source = OpenAiSource::Unavailable;
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), Utc::now());
        assert!(out.tooltip.contains("codex login"));
    }

    #[test]
    fn severity_picks_worst_window() {
        let mut s = sample();
        s.weekly.as_mut().unwrap().utilization_pct = 95;
        assert_eq!(severity(&s), PaceSeverity::Critical);
    }

    #[test]
    fn tooltip_shows_pace_arrows_for_session_and_weekly() {
        let now = Utc.with_ymd_and_hms(2026, 8, 25, 12, 0, 0).unwrap();
        let mut s = sample();
        s.session = Some(UsageWindow {
            utilization_pct: 80,
            resets_at: Some(now + chrono::Duration::hours(3)),
            window_duration: chrono::Duration::hours(5),
        });
        s.weekly = Some(UsageWindow {
            utilization_pct: 5,
            resets_at: Some(now + chrono::Duration::days(6)),
            window_duration: chrono::Duration::days(7),
        });

        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), now);
        assert!(out.tooltip.contains("80% ↑"), "{}", out.tooltip);
        assert!(out.tooltip.contains("5% ↓"), "{}", out.tooltip);

        s.weekly.as_mut().unwrap().resets_at = None;
        let out = render(&oc(s.clone()), &s, &Theme::default(), &opts(), now);
        assert!(out.tooltip.contains("5% →"), "{}", out.tooltip);
    }

    #[test]
    fn tooltip_elapsed_marker_and_point_glyph_stay_behind_tooltip_pace_pts() {
        let now = Utc.with_ymd_and_hms(2026, 8, 25, 12, 0, 0).unwrap();
        let mut s = sample();
        s.session = Some(UsageWindow {
            utilization_pct: 42,
            resets_at: Some(now + chrono::Duration::hours(3)),
            window_duration: chrono::Duration::hours(5),
        });
        s.weekly = Some(UsageWindow {
            utilization_pct: 30,
            resets_at: Some(now + chrono::Duration::hours(84)),
            window_duration: chrono::Duration::days(7),
        });

        let theme = Theme {
            marker: "#123abc".into(),
            ..Theme::default()
        };
        let plain = render(&oc(s.clone()), &s, &theme, &opts(), now);
        let paced = render(
            &oc(s.clone()),
            &s,
            &theme,
            &RenderOpts {
                tooltip_pace_pts: true,
                ..opts()
            },
            now,
        );
        assert!(plain.tooltip.contains("42% →"), "{}", plain.tooltip);
        assert!(paced.tooltip.contains("42% ↑"), "{}", paced.tooltip);
        let marker = "<span foreground='#123abc'>█</span>";
        assert!(!plain.tooltip.contains(marker), "{}", plain.tooltip);
        assert_eq!(
            paced.tooltip.matches(marker).count(),
            2,
            "{}",
            paced.tooltip
        );
    }

    #[test]
    fn tooltip_pace_respects_pace_tolerance() {
        let now = Utc.with_ymd_and_hms(2026, 8, 25, 12, 0, 0).unwrap();
        let mut s = sample();
        s.session = Some(UsageWindow {
            utilization_pct: 44,
            resets_at: Some(now + chrono::Duration::hours(3)),
            window_duration: chrono::Duration::hours(5),
        });
        s.weekly = None;

        let tight = render(&oc(s.clone()), &s, &Theme::default(), &opts(), now);
        let wide = render(
            &oc(s.clone()),
            &s,
            &Theme::default(),
            &RenderOpts {
                pace_tolerance: 15,
                ..opts()
            },
            now,
        );
        assert!(tight.tooltip.contains("44% ↑"), "{}", tight.tooltip);
        assert!(wide.tooltip.contains("44% →"), "{}", wide.tooltip);
    }

    #[test]
    fn code_review_and_additional_limits_stay_unpaced_in_tooltip() {
        let now = Utc.with_ymd_and_hms(2026, 8, 25, 12, 0, 0).unwrap();
        let mut s = sample();
        s.session = None;
        s.weekly = None;
        s.code_review = Some(UsageWindow {
            utilization_pct: 80,
            resets_at: Some(now + chrono::Duration::days(3)),
            window_duration: chrono::Duration::days(7),
        });
        s.additional_limits = vec![crate::usage::OpenAiNamedLimit {
            name: "GPT-5.3-Codex-Spark".into(),
            session: Some(UsageWindow {
                utilization_pct: 70,
                resets_at: Some(now + chrono::Duration::hours(3)),
                window_duration: chrono::Duration::hours(5),
            }),
            weekly: Some(UsageWindow {
                utilization_pct: 25,
                resets_at: Some(now + chrono::Duration::days(4)),
                window_duration: chrono::Duration::days(7),
            }),
        }];

        let out = render(
            &oc(s.clone()),
            &s,
            &Theme::default(),
            &RenderOpts {
                tooltip_pace_pts: true,
                ..opts()
            },
            now,
        );
        assert!(out.tooltip.contains("Code review (weekly)"));
        assert!(out.tooltip.contains("GPT-5.3-Codex-Spark (5h)"));
        for glyph in ['↑', '→', '↓'] {
            assert!(!out.tooltip.contains(glyph), "{}", out.tooltip);
        }
    }

    #[test]
    fn api_plan_is_pango_escaped_in_custom_formats() {
        let mut s = sample();
        s.plan = "ChatGPT Pro & Enterprise <preview>".into();
        let mut o = opts();
        o.format = Some("{plan}".into());
        o.tooltip_format = Some("{oai_plan}".into());

        let out = render(&oc(s.clone()), &s, &Theme::default(), &o, Utc::now());
        assert!(!out.text.contains(" & "));
        assert!(!out.tooltip.contains('<'));
        assert!(
            out.text
                .contains("ChatGPT Pro &amp; Enterprise &lt;preview&gt;")
        );
        assert_eq!(out.tooltip, "ChatGPT Pro &amp; Enterprise &lt;preview&gt;");
    }

    #[test]
    fn api_credit_balance_is_pango_escaped_in_custom_formats() {
        // The balance stays the string OpenAI sent whenever it is not a plain
        // number, so it is API-controlled text like the plan.
        let mut s = sample();
        s.credits = Some(crate::usage::OpenAiCredits {
            balance: "<n/a> & unknown".into(),
            has_credits: false,
            unlimited: false,
            approx_local_messages: None,
            approx_cloud_messages: None,
        });
        let mut o = opts();
        o.format = Some("{oai_credit_balance}".into());
        o.tooltip_format = Some("{oai_credit_balance}".into());

        let out = render(&oc(s.clone()), &s, &Theme::default(), &o, Utc::now());
        let escaped = "&lt;n/a&gt; &amp; unknown";
        assert!(out.text.contains(escaped), "{}", out.text);
        assert!(!out.text.contains("<n/a>"), "{}", out.text);
        assert_eq!(out.tooltip, escaped);
    }
}
