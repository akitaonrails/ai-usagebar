//! BF16 account rendering for Waybar and the shared report.

use std::collections::HashMap;

use chrono::{DateTime, Utc};

use crate::format::{placeholders, substitute, updated_at_hm, usd};
use crate::pacing::PaceSeverity;
use crate::pango::{balance_severity, color_span, escape, severity_color};
use crate::theme::Theme;
use crate::tooltip::{Line, render_bordered};
use crate::usage::Bf16Snapshot;
use crate::vendor::{RenderOpts, VendorId};
use crate::waybar::{Class, WaybarOutput};

use super::fetch::FetchOutcome;

const DEFAULT_FORMAT: &str = "{bf16_balance}";

pub(crate) fn tier_label(s: &Bf16Snapshot) -> Option<String> {
    match (s.tier_name.as_deref(), s.tier_id.as_deref()) {
        (Some(name), Some(id)) if !name.eq_ignore_ascii_case(id) => Some(format!("{name} ({id})")),
        (Some(name), _) => Some(name.into()),
        (None, Some(id)) => Some(id.into()),
        (None, None) => None,
    }
}

pub(crate) fn account_rows(s: &Bf16Snapshot) -> Vec<(&'static str, String)> {
    let mut rows = vec![("Available balance", usd(s.available_usd))];
    if let Some(reserved) = s.reserved_usd.filter(|&v| v > 0.0) {
        rows.push(("Reserved balance", usd(reserved)));
    }
    if let Some(tier) = tier_label(s) {
        rows.push(("Tier", tier));
    }
    if let Some(concurrency) = s.concurrency {
        rows.push((
            "Concurrency",
            format!("{}/{}", concurrency.in_use, concurrency.limit),
        ));
    }
    if let Some(rpm) = s.requests_per_minute.filter(|&v| v > 0) {
        rows.push(("Rate limit", format!("{rpm} RPM")));
    }
    rows
}

pub(crate) fn build_placeholders(s: &Bf16Snapshot) -> HashMap<&'static str, String> {
    let vendor = VendorId::Bf16;
    placeholders(vec![
        ("icon", vendor.bar_icon().into()),
        ("vendor_short", vendor.short_name().into()),
        ("plan", vendor.display_name().into()),
        ("bf16_balance", usd(s.available_usd)),
        ("bf16_reserved", s.reserved_usd.map(usd).unwrap_or_default()),
        ("bf16_tier", tier_label(s).unwrap_or_default()),
        (
            "bf16_concurrency",
            s.concurrency
                .map(|c| format!("{}/{}", c.in_use, c.limit))
                .unwrap_or_default(),
        ),
        (
            "bf16_rpm",
            s.requests_per_minute
                .filter(|&v| v > 0)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
    ])
}

pub(crate) fn severity(s: &Bf16Snapshot) -> PaceSeverity {
    balance_severity(s.available_usd, "USD")
}

pub(crate) fn render(
    outcome: &FetchOutcome,
    theme: &Theme,
    opts: &RenderOpts,
    now: DateTime<Utc>,
) -> WaybarOutput {
    let s = &outcome.snapshot;
    let mut values = build_placeholders(s);
    if let Some(tier) = values.get_mut("bf16_tier") {
        *tier = escape(tier);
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
    let tooltip = if let Some(format) = opts.tooltip_format.as_deref() {
        substitute(format, &values)
    } else {
        let mut lines = vec![
            Line::Center(VendorId::Bf16.display_name().into()),
            Line::Sep,
        ];
        lines.extend(
            account_rows(s)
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
    use crate::usage::Bf16Concurrency;

    fn default_opts() -> RenderOpts {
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
    fn waybar_shows_balance_tier_and_concurrency_without_inventing_quota() {
        let outcome = Outcome::fresh(Bf16Snapshot {
            available_usd: 42.5,
            reserved_usd: Some(0.15),
            tier_id: Some("L1".into()),
            tier_name: Some("Starter".into()),
            requests_per_minute: Some(1200),
            concurrency: Some(Bf16Concurrency {
                in_use: 3,
                limit: 20,
            }),
        });
        let values = build_placeholders(&outcome.snapshot);
        assert_eq!(values["vendor_short"], "bfa");
        assert_eq!(values["bf16_balance"], "$42.50");
        assert_eq!(values["bf16_reserved"], "$0.15");
        assert_eq!(values["bf16_tier"], "Starter (L1)");
        assert_eq!(values["bf16_concurrency"], "3/20");
        assert_eq!(values["bf16_rpm"], "1200");
        assert!(!values.contains_key("session_pct"));
        assert!(!values.contains_key("weekly_pct"));

        let now = DateTime::from_timestamp(1_700_000_000, 0).unwrap();
        let output = render(&outcome, &Theme::default(), &default_opts(), now);
        assert!(output.text.contains("$42.50"));
        assert!(output.tooltip.contains("Available balance: $42.50"));
        assert!(output.tooltip.contains("Reserved balance: $0.15"));
        assert!(output.tooltip.contains("Tier: Starter (L1)"));
        assert!(output.tooltip.contains("Concurrency: 3/20"));
        assert!(output.tooltip.contains("Rate limit: 1200 RPM"));
    }

    #[test]
    fn waybar_omits_optional_rows_when_absent_and_escapes_tier_markup() {
        let minimal = Outcome::fresh(Bf16Snapshot {
            available_usd: 4.5,
            reserved_usd: None,
            tier_id: None,
            tier_name: None,
            requests_per_minute: None,
            concurrency: None,
        });
        let values = build_placeholders(&minimal.snapshot);
        assert_eq!(values["bf16_reserved"], "");
        assert_eq!(values["bf16_tier"], "");
        assert_eq!(values["bf16_concurrency"], "");
        assert_eq!(values["bf16_rpm"], "");

        let now = DateTime::from_timestamp(1_700_000_000, 0).unwrap();
        let output = render(&minimal, &Theme::default(), &default_opts(), now);
        assert_eq!(severity(&minimal.snapshot), PaceSeverity::High);
        assert!(output.text.contains("$4.50"));
        assert!(output.tooltip.contains("Available balance: $4.50"));
        assert!(!output.tooltip.contains("Reserved balance:"));
        assert!(!output.tooltip.contains("Tier:"));
        assert!(!output.tooltip.contains("Concurrency:"));
        assert!(!output.tooltip.contains("Rate limit:"));

        let untrusted = Outcome::fresh(Bf16Snapshot {
            available_usd: 25.0,
            reserved_usd: None,
            tier_id: None,
            tier_name: Some("<b>Pro & Co</b>".into()),
            requests_per_minute: None,
            concurrency: None,
        });
        let mut opts = default_opts();
        opts.format = Some("{bf16_tier} {bf16_balance}".into());
        let escaped = render(&untrusted, &Theme::default(), &opts, now);
        assert!(escaped.text.contains("&lt;b&gt;Pro &amp; Co&lt;/b&gt;"));
        assert!(escaped.tooltip.contains("&lt;b&gt;Pro &amp; Co&lt;/b&gt;"));
    }
}
