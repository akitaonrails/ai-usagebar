//! Venice balance rendering for Waybar and the shared report.

use std::collections::HashMap;

use chrono::{DateTime, Utc};

use crate::format::{placeholders, substitute, updated_at_hm, usd};
use crate::pacing::PaceSeverity;
use crate::pango::{color_span, escape, severity_color};
use crate::theme::Theme;
use crate::tooltip::{Line, render_bordered};
use crate::usage::VeniceSnapshot;
use crate::vendor::{RenderOpts, VendorId};
use crate::waybar::{Class, WaybarOutput};

use super::fetch::FetchOutcome;

pub(crate) fn balance_rows(s: &VeniceSnapshot) -> [(&'static str, String); 4] {
    [
        ("USD balance", usd(s.usd)),
        ("DIEM", s.diem.to_string()),
        ("Bundled credits", s.bundled_credits.to_string()),
        (
            "API access",
            if s.access_permitted {
                "Available"
            } else {
                "Blocked"
            }
            .into(),
        ),
    ]
}

pub(crate) fn build_placeholders(s: &VeniceSnapshot) -> HashMap<&'static str, String> {
    let vendor = VendorId::Venice;
    let [(_, usd), (_, diem), (_, credits), (_, access)] = balance_rows(s);
    placeholders(vec![
        ("icon", vendor.bar_icon().into()),
        ("vendor_short", vendor.short_name().into()),
        ("plan", vendor.display_name().into()),
        ("ve_usd", usd),
        ("ve_diem", diem),
        ("ve_credits", credits),
        ("ve_access", access.to_ascii_lowercase()),
    ])
}

pub(crate) fn severity(s: &VeniceSnapshot) -> PaceSeverity {
    if s.access_permitted {
        PaceSeverity::Low
    } else {
        PaceSeverity::Critical
    }
}

pub(crate) fn render(
    outcome: &FetchOutcome,
    theme: &Theme,
    opts: &RenderOpts,
    now: DateTime<Utc>,
) -> WaybarOutput {
    let s = &outcome.snapshot;
    let values = build_placeholders(s);
    let mut text = substitute(opts.format.as_deref().unwrap_or("{ve_usd}"), &values);
    if outcome.stale {
        text.push_str(" ⏸");
    }
    let level = severity(s);
    let icon = opts
        .icon
        .as_deref()
        .filter(|icon| !icon.is_empty())
        .map_or_else(String::new, |icon| format!("{icon} "));
    let tooltip = if let Some(format) = opts.tooltip_format.as_deref() {
        substitute(format, &values)
    } else {
        let mut lines = vec![
            Line::Center(VendorId::Venice.display_name().into()),
            Line::Sep,
        ];
        lines.extend(
            balance_rows(s)
                .into_iter()
                .map(|(label, value)| Line::Body(format!("{label}: {}", escape(&value)))),
        );
        if let Some((status, message)) = &outcome.last_error {
            let message = escape(message);
            lines.push(Line::Body(if *status == 0 {
                message
            } else {
                format!("HTTP {status}: {message}")
            }));
        }
        lines.push(Line::Body(format!(
            "Updated {}",
            updated_at_hm(now, outcome.cache_age)
        )));
        render_bordered(&lines, theme)
    };
    WaybarOutput {
        text: color_span(severity_color(level, theme), &format!("{icon}{text}")),
        tooltip,
        class: Class::from(level),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outcome::Outcome;

    #[test]
    fn waybar_shows_a_balance_and_does_not_invent_quota() {
        let outcome = Outcome::fresh(VeniceSnapshot {
            usd: 50.23,
            diem: 100.023,
            bundled_credits: 2.125,
            access_permitted: false,
        });
        let values = build_placeholders(&outcome.snapshot);
        assert_eq!(values["ve_access"], "blocked");
        assert!(!values.contains_key("session_pct"));
        assert!(!values.contains_key("weekly_pct"));
        let opts = RenderOpts {
            format: None,
            tooltip_format: None,
            icon: None,
            pace_tolerance: 5,
            format_pace_color: false,
            tooltip_pace_pts: false,
        };
        let now = DateTime::from_timestamp(1_700_000_000, 0).unwrap();
        let output = render(&outcome, &Theme::default(), &opts, now);
        assert!(output.text.contains("$50.23"));
        assert!(output.tooltip.contains("DIEM: 100.023"));
        assert!(output.tooltip.contains("Bundled credits: 2.125"));
        assert!(output.tooltip.contains("API access: Blocked"));
    }
}
