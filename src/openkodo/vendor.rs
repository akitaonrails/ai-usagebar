//! OpenKodo rendering for Waybar.

use std::collections::HashMap;

use chrono::{DateTime, Utc};

use crate::countdown;
use crate::format::{placeholders, substitute, updated_at_hm};
use crate::pacing::{self, PaceSeverity};
use crate::pango::{color_span, escape, progress_bar, severity_color, severity_for};
use crate::theme::Theme;
use crate::tooltip::{Line, WindowRow, push_window_with_row, render_bordered};
use crate::usage::{OpenKodoSnapshot, OpenKodoWindow};
use crate::vendor::{RenderOpts, VendorId};
use crate::waybar::{Class, WaybarOutput};

use super::fetch::FetchOutcome;

const DEFAULT_FORMAT: &str = "{okd_5h_pct}% · {okd_5h_reset}";
const UNAVAILABLE: &str = "—";

/// The docs define both as fixed blocks of these lengths. The monthly period
/// has no constant: it follows the subscription date, so a fixed length would
/// pace against a wrong denominator.
pub(crate) const SESSION_WINDOW: chrono::Duration = chrono::Duration::hours(5);
pub(crate) const WEEKLY_WINDOW: chrono::Duration = chrono::Duration::days(7);

pub(crate) fn plan_label(s: &OpenKodoSnapshot) -> String {
    let name = VendorId::OpenKodo.display_name();
    match s.plan.as_deref() {
        Some(plan) => format!("{name} {}", crate::display::sanitize_untrusted_field(plan)),
        None => name.into(),
    }
}

/// One row per model with traffic in the 5-hour window. The docs call these
/// request counts estimates, so they are text and never a quota meter.
pub(crate) fn model_rows(s: &OpenKodoSnapshot) -> impl Iterator<Item = (String, String)> {
    s.models.iter().map(|model| {
        (
            crate::display::sanitize_untrusted_field(&model.model),
            format!("{} of ~{} requests (5h)", model.used, model.limit),
        )
    })
}

pub(crate) fn severity(s: &OpenKodoSnapshot) -> PaceSeverity {
    s.worst_pct().map_or(PaceSeverity::Low, severity_for)
}

fn percent_and_reset(window: Option<&OpenKodoWindow>, now: DateTime<Utc>) -> (String, String) {
    window.map_or_else(
        || (UNAVAILABLE.into(), UNAVAILABLE.into()),
        |window| {
            (
                window.pct().to_string(),
                countdown::format(window.resets_at, now),
            )
        },
    )
}

/// Elapsed percentage, ratio arrow and point-delta arrow; empty when the
/// window or its reset is not reported.
fn pace(
    window: Option<&OpenKodoWindow>,
    duration: chrono::Duration,
    tolerance: u32,
    now: DateTime<Utc>,
) -> [String; 3] {
    let Some(window) = window.filter(|window| window.resets_at.is_some()) else {
        return Default::default();
    };
    let pace = pacing::calc(window.pct(), window.resets_at, now, duration, tolerance);
    [
        pace.elapsed_pct.to_string(),
        pace.ratio_pace.glyph().to_string(),
        pace.point_pace.glyph().to_string(),
    ]
}

pub(crate) fn build_placeholders(
    s: &OpenKodoSnapshot,
    tolerance: u32,
    now: DateTime<Utc>,
) -> HashMap<&'static str, String> {
    let vendor = VendorId::OpenKodo;
    let plan = plan_label(s);
    let (session_pct, session_reset) = percent_and_reset(s.session.as_ref(), now);
    let (weekly_pct, weekly_reset) = percent_and_reset(s.weekly.as_ref(), now);
    let (monthly_pct, monthly_reset) = percent_and_reset(s.monthly.as_ref(), now);
    let [session_elapsed, session_pace, session_indicator] =
        pace(s.session.as_ref(), SESSION_WINDOW, tolerance, now);
    let [weekly_elapsed, weekly_pace, weekly_indicator] =
        pace(s.weekly.as_ref(), WEEKLY_WINDOW, tolerance, now);
    placeholders([
        ("icon", vendor.bar_icon().into()),
        ("vendor_short", vendor.short_name().into()),
        ("plan", plan.clone()),
        ("okd_plan", plan),
        ("session_pct", session_pct.clone()),
        ("session_reset", session_reset.clone()),
        ("session_elapsed", session_elapsed.clone()),
        ("weekly_pct", weekly_pct.clone()),
        ("weekly_reset", weekly_reset.clone()),
        ("weekly_elapsed", weekly_elapsed.clone()),
        ("okd_5h_pct", session_pct),
        ("okd_5h_reset", session_reset),
        ("okd_5h_elapsed", session_elapsed),
        ("okd_5h_pace", session_pace),
        ("okd_5h_pace_indicator", session_indicator),
        ("okd_7d_pct", weekly_pct),
        ("okd_7d_reset", weekly_reset),
        ("okd_7d_elapsed", weekly_elapsed),
        ("okd_7d_pace", weekly_pace),
        ("okd_7d_pace_indicator", weekly_indicator),
        ("okd_monthly_pct", monthly_pct),
        ("okd_monthly_reset", monthly_reset),
    ])
}

pub(crate) fn render(
    outcome: &FetchOutcome,
    theme: &Theme,
    opts: &RenderOpts,
    now: DateTime<Utc>,
) -> WaybarOutput {
    let s = &outcome.snapshot;
    let mut values = build_placeholders(s, opts.pace_tolerance, now);
    for key in ["plan", "okd_plan"] {
        if let Some(value) = values.get_mut(key) {
            *value = escape(value);
        }
    }
    let mut text = substitute(opts.format.as_deref().unwrap_or(DEFAULT_FORMAT), &values);
    if outcome.stale {
        text.push_str(" ⏸");
    }
    let level = severity(s);
    let icon = opts
        .icon
        .as_deref()
        .filter(|icon| !icon.is_empty())
        .map_or_else(String::new, |icon| format!("{} ", escape(icon)));
    let tooltip = opts.tooltip_format.as_deref().map_or_else(
        || render_tooltip(outcome, theme, opts, now),
        |format| substitute(format, &values),
    );
    WaybarOutput {
        text: color_span(severity_color(level, theme), &format!("{icon}{text}")),
        tooltip,
        class: Class::from(level),
    }
}

fn render_tooltip(
    outcome: &FetchOutcome,
    theme: &Theme,
    opts: &RenderOpts,
    now: DateTime<Utc>,
) -> String {
    let s = &outcome.snapshot;
    let mut lines = vec![
        Line::Center(format!(
            "<span font_weight='bold' foreground='{}'>{}</span>",
            theme.blue,
            escape(&plan_label(s))
        )),
        Line::Sep,
        Line::Body(String::new()),
    ];
    for (label, window, duration) in [
        ("  Session (5h)", s.session.as_ref(), SESSION_WINDOW),
        ("  Weekly (7d)", s.weekly.as_ref(), WEEKLY_WINDOW),
    ] {
        let Some(window) = window else { continue };
        let window = window.to_usage_window(duration);
        let row = WindowRow::paced(&window, now, opts.pace_tolerance, opts.tooltip_pace_pts);
        push_window_with_row(&mut lines, label, &window, theme, now, row);
    }
    if let Some(window) = s.monthly.as_ref() {
        let pct = window.pct();
        let color = severity_color(severity_for(pct), theme);
        let bar = progress_bar(pct, color, theme, None);
        lines.push(Line::Body(format!(
            " <span foreground='{}'>  Monthly</span>",
            theme.fg
        )));
        lines.push(Line::Body(format!(
            "   {bar}  <span font_weight='bold' foreground='{color}'>{pct}%</span>"
        )));
        lines.push(Line::Body(format!(
            " <span foreground='{}'>  ⏱  Resets in {}</span>",
            theme.dim,
            countdown::format(window.resets_at, now)
        )));
    }
    if !s.models.is_empty() {
        lines.push(Line::Body(String::new()));
        lines.extend(
            model_rows(s)
                .map(|(label, value)| Line::Body(format!("   {}: {value}", escape(&label)))),
        );
    }
    if outcome.stale {
        lines.push(Line::Body(String::new()));
        lines.push(Line::Body(format!(
            " <span foreground='{}'>  ⏸  Showing cached data</span>",
            theme.orange
        )));
    }
    if let Some((status, message)) = &outcome.last_error {
        let message = escape(message);
        lines.push(Line::Body(format!(
            " <span foreground='{}'>  {}</span>",
            theme.orange,
            if *status == 0 {
                message
            } else {
                format!("HTTP {status}: {message}")
            }
        )));
    }
    lines.push(Line::Body(String::new()));
    lines.push(Line::Sep);
    lines.push(Line::Body(format!(
        " <span foreground='{}'>  Updated {}</span>",
        theme.dim,
        updated_at_hm(now, outcome.cache_age)
    )));
    render_bordered(&lines, theme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outcome::Outcome;
    use crate::usage::OpenKodoModel;

    fn at(value: &str) -> DateTime<Utc> {
        value.parse().unwrap()
    }

    fn sample() -> OpenKodoSnapshot {
        let window = |percent, reset| {
            Some(OpenKodoWindow {
                percent,
                resets_at: Some(at(reset)),
            })
        };
        OpenKodoSnapshot {
            plan: Some("Pro".into()),
            session: window(50.4, "2026-11-30T15:00:00Z"),
            weekly: window(20.0, "2026-12-07T10:00:00Z"),
            monthly: window(94.4, "2026-12-30T10:00:00Z"),
            models: vec![OpenKodoModel {
                model: "<model>".into(),
                used: 4,
                limit: 19_323,
            }],
        }
    }

    const OPTS: RenderOpts = RenderOpts {
        format: None,
        tooltip_format: None,
        icon: None,
        pace_tolerance: 5,
        format_pace_color: false,
        tooltip_pace_pts: false,
    };

    #[test]
    fn windows_fill_their_own_and_the_generic_placeholders() {
        let values = build_placeholders(&sample(), 5, at("2026-11-30T12:30:00Z"));
        assert_eq!(values["plan"], "OpenKodo Pro");
        assert_eq!(values["vendor_short"], "okd");
        assert_eq!(values["session_pct"], "50");
        assert_eq!(values["session_elapsed"], "50");
        assert_eq!(values["okd_5h_reset"], "2h 30m");
        assert_eq!(values["weekly_pct"], "20");
        assert_eq!(values["okd_7d_pct"], "20");
        assert_eq!(values["okd_monthly_pct"], "94");
    }

    #[test]
    fn unreported_windows_are_unavailable_and_unpaced() {
        let snap = OpenKodoSnapshot {
            session: None,
            weekly: None,
            ..sample()
        };
        let values = build_placeholders(&snap, 5, at("2026-11-30T12:30:00Z"));
        assert_eq!(values["session_pct"], "—");
        assert_eq!(values["weekly_reset"], "—");
        assert_eq!(values["okd_5h_elapsed"], "");
    }

    #[test]
    fn waybar_leads_with_the_session_and_warns_for_the_fullest_window() {
        let now = at("2026-11-30T12:30:00Z");
        let output = render(&Outcome::fresh(sample()), &Theme::default(), &OPTS, now);
        assert!(output.text.contains("50% · 2h 30m"));
        assert_eq!(output.class, Class::from(severity_for(94)));
        assert!(output.tooltip.contains("OpenKodo Pro"));
        assert!(output.tooltip.contains("Monthly"));
        assert!(
            output
                .tooltip
                .contains("&lt;model&gt;: 4 of ~19323 requests (5h)")
        );
    }
}
