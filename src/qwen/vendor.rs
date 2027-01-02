use std::collections::HashMap;

use chrono::{DateTime, Utc};

use crate::format::{placeholders, substitute, updated_at_hm};
use crate::pacing::PaceSeverity;
use crate::pango::{color_span, escape, severity_color, severity_for};
use crate::theme::Theme;
use crate::tooltip::{Line, render_bordered};
use crate::usage::QwenSnapshot;
use crate::vendor::{RenderOpts, VendorId, VendorOutcome};
use crate::waybar::{Class, WaybarOutput};

impl From<super::fetch::FetchOutcome> for VendorOutcome {
    fn from(outcome: super::fetch::FetchOutcome) -> Self {
        outcome.map(crate::usage::VendorSnapshot::Qwen)
    }
}

pub fn build_placeholders(
    snap: &QwenSnapshot,
    now: DateTime<Utc>,
) -> HashMap<&'static str, String> {
    let used = snap.used_pct.map(|p| p.to_string()).unwrap_or_default();
    let reset = snap
        .reset_at
        .map(|at| crate::countdown::format(Some(at), now))
        .unwrap_or_default();
    placeholders([
        ("icon", VendorId::Qwen.bar_icon().into()),
        ("vendor_short", VendorId::Qwen.short_name().into()),
        ("plan", snap.plan.clone()),
        ("qwn_plan", snap.plan.clone()),
        ("session_pct", String::new()),
        ("session_reset", String::new()),
        ("session_elapsed", String::new()),
        ("weekly_elapsed", String::new()),
        ("weekly_pct", used.clone()),
        ("weekly_reset", reset.clone()),
        ("qwn_used_pct", used),
        (
            "qwn_remaining_pct",
            snap.remaining_pct
                .map(|p| p.to_string())
                .unwrap_or_default(),
        ),
        ("qwn_reset", reset),
        ("qwn_status", snap.status.clone().unwrap_or_default()),
        ("qwn_credits", credits(snap).unwrap_or_default().into()),
    ])
}
fn credits(s: &QwenSnapshot) -> Option<&'static str> {
    if s.zero_credits {
        Some("No credits remaining")
    } else if s.warn_credits {
        Some("Low credits")
    } else {
        None
    }
}
pub(crate) fn alerts(s: &QwenSnapshot) -> impl Iterator<Item = (&'static str, &str)> {
    [
        s.status
            .as_deref()
            .filter(|v| !v.eq_ignore_ascii_case("ACTIVE"))
            .map(|v| ("Status", v)),
        credits(s).map(|v| ("Credits", v)),
    ]
    .into_iter()
    .flatten()
}
pub fn severity(s: &QwenSnapshot) -> PaceSeverity {
    let base = severity_for(s.used_pct.unwrap_or_default());
    if s.zero_credits {
        PaceSeverity::Critical
    } else if s.warn_credits {
        base.max(PaceSeverity::High)
    } else {
        base
    }
}

pub fn render(
    outcome: &VendorOutcome,
    snap: &QwenSnapshot,
    theme: &Theme,
    opts: &RenderOpts,
    now: DateTime<Utc>,
) -> WaybarOutput {
    let mut values = build_placeholders(snap, now);
    for value in values.values_mut() {
        *value = escape(value);
    }
    let default = if snap.used_pct.is_some() {
        "{qwn_used_pct}%"
    } else {
        "{qwn_plan}"
    };
    let mut text = substitute(opts.format.as_deref().unwrap_or(default), &values);
    if let Some(icon) = &opts.icon {
        text = format!("{} {text}", escape(icon));
    }
    if outcome.stale {
        text.push_str(" ⏸");
    }
    let tooltip = opts
        .tooltip_format
        .as_deref()
        .map(|format| substitute(format, &values))
        .unwrap_or_else(|| {
            let mut lines = vec![Line::Center(escape(&snap.plan)), Line::Sep];
            if let Some(p) = snap.used_pct {
                lines.push(Line::Body(format!("Subscription  {p}%")));
                lines.push(Line::Body(crate::pango::progress_bar(
                    p,
                    severity_color(severity(snap), theme),
                    theme,
                    None,
                )));
            }
            if snap.reset_at.is_some() {
                lines.push(Line::Body(format!("Resets in {}", values["qwn_reset"])));
            }
            for (label, value) in alerts(snap) {
                lines.push(Line::Body(format!("{label}: {}", escape(value))));
            }
            if outcome.stale {
                lines.push(Line::Body(
                    "⏸ Previous quota observation; current allowance is unverified".into(),
                ));
            }
            if let Some((_, error)) = &outcome.last_error {
                lines.push(Line::Body(escape(error)));
            }
            lines.push(Line::Body(format!(
                "Updated {}",
                updated_at_hm(now, outcome.cache_age)
            )));
            render_bordered(&lines, theme)
        });
    WaybarOutput {
        text: color_span(severity_color(severity(snap), theme), &text),
        tooltip,
        class: Class::from(severity(snap)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pending_plan_and_alerts_are_escaped_without_inventing_quota() {
        let s = super::super::types::parse(
            br#"{"memberType":"tier<x>","status":"PENDING<x>","lowCredits":{"zeroCredits":true}}"#,
        )
        .unwrap();
        let now = DateTime::from_timestamp(0, 0).unwrap();
        let values = build_placeholders(&s, now);
        for key in [
            "weekly_pct",
            "weekly_elapsed",
            "session_pct",
            "session_elapsed",
        ] {
            assert_eq!(values[key], "");
        }
        assert_eq!(severity(&s), PaceSeverity::Critical);
        let opts = RenderOpts {
            format: None,
            tooltip_format: None,
            icon: None,
            pace_tolerance: 5,
            format_pace_color: false,
            tooltip_pace_pts: false,
        };
        let out = render(
            &super::super::fetch::FetchOutcome::fresh(s.clone()).into(),
            &s,
            &Theme::default(),
            &opts,
            now,
        );
        assert!(out.text.contains("Qwen Tier&lt;x&gt;"));
        assert!(out.tooltip.contains("PENDING&lt;x&gt;"));
        assert!(out.tooltip.contains("No credits remaining"));
    }
}
