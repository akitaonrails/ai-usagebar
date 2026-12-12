//! Venice balance renderer.

use std::collections::HashMap;

use chrono::{DateTime, Utc};

use crate::format::{placeholders, substitute, updated_at_hm, usd};
use crate::pacing::PaceSeverity;
use crate::pango::{color_span, escape, severity_color};
use crate::theme::Theme;
use crate::tooltip::{Line as TooltipLine, render_bordered};
use crate::usage::VeniceSnapshot;
use crate::vendor::{RenderOpts, VendorId, VendorOutcome};
use crate::waybar::{Class, WaybarOutput};

use super::fetch::FetchOutcome;

pub const DEFAULT_FORMAT: &str = "{ve_usd} USD";

pub fn build_placeholders(snapshot: &VeniceSnapshot) -> HashMap<&'static str, String> {
    placeholders(vec![
        ("icon", VendorId::Venice.bar_icon().to_string()),
        ("vendor_short", VendorId::Venice.short_name().to_string()),
        ("session_pct", "0".into()),
        ("session_reset", "—".into()),
        ("weekly_pct", "0".into()),
        ("weekly_reset", "—".into()),
        ("plan", "Venice API".into()),
        ("ve_usd", usd(snapshot.usd)),
        ("ve_diem", format!("{:.2}", snapshot.diem)),
        ("ve_credits", format!("{:.0}", snapshot.bundled_credits)),
        (
            "ve_access",
            if snapshot.access_permitted {
                "available"
            } else {
                "blocked"
            }
            .into(),
        ),
    ])
}

pub fn severity(snapshot: &VeniceSnapshot) -> PaceSeverity {
    if snapshot.access_permitted {
        PaceSeverity::Low
    } else {
        PaceSeverity::Critical
    }
}

pub fn render(
    outcome: &VendorOutcome,
    snapshot: &VeniceSnapshot,
    theme: &Theme,
    opts: &RenderOpts,
    now: DateTime<Utc>,
) -> WaybarOutput {
    let format = opts.format.clone().unwrap_or_else(|| DEFAULT_FORMAT.into());
    let values = build_placeholders(snapshot);
    let mut text = substitute(&format, &values);
    if outcome.stale {
        text.push_str(" ⏸");
    }
    let color = severity_color(severity(snapshot), theme).to_string();
    let prefix = opts
        .icon
        .as_deref()
        .filter(|i| !i.is_empty())
        .map(|i| format!("{i} "))
        .unwrap_or_default();
    let tooltip = opts
        .tooltip_format
        .as_deref()
        .map(|f| substitute(f, &values))
        .unwrap_or_else(|| render_tooltip(outcome, snapshot, theme, now));
    WaybarOutput {
        text: color_span(&color, &format!("{prefix}{text}")),
        tooltip,
        class: Class::from(severity(snapshot)),
    }
}

fn render_tooltip(
    outcome: &VendorOutcome,
    s: &VeniceSnapshot,
    theme: &Theme,
    now: DateTime<Utc>,
) -> String {
    let mut lines = vec![
        TooltipLine::Center(format!(
            "<span font_weight='bold' foreground='{}'>Venice API</span>",
            theme.blue
        )),
        TooltipLine::Sep,
        TooltipLine::Body("".into()),
        TooltipLine::Body(format!(
            " <span foreground='{}'>USD balance</span>",
            theme.fg
        )),
        TooltipLine::Body(format!(
            "   <span font_weight='bold' foreground='{}'>{}</span>",
            severity_color(severity(s), theme),
            escape(&usd(s.usd))
        )),
        TooltipLine::Body(format!(
            " <span foreground='{}'>DIEM: {:.2}</span>",
            theme.dim, s.diem
        )),
        TooltipLine::Body(format!(
            " <span foreground='{}'>Bundled credits: {:.0}</span>",
            theme.dim, s.bundled_credits
        )),
        TooltipLine::Body(format!(
            " <span foreground='{}'>API access: {}</span>",
            theme.dim,
            if s.access_permitted {
                "available"
            } else {
                "blocked"
            }
        )),
    ];
    if let Some((code, msg)) = outcome.last_error.as_ref()
        && *code != 0
    {
        lines.push(TooltipLine::Body("".into()));
        lines.push(TooltipLine::Sep);
        lines.push(TooltipLine::Body(format!(
            " <span foreground='{}'>HTTP {code}</span>",
            if *code >= 500 {
                &theme.red
            } else {
                &theme.orange
            }
        )));
        lines.push(TooltipLine::Body(format!(
            "     <span foreground='{}'>{}</span>",
            theme.dim,
            escape(msg)
        )));
    }
    lines.push(TooltipLine::Body("".into()));
    lines.push(TooltipLine::Sep);
    lines.push(TooltipLine::Body(format!(
        " <span foreground='{}'>Updated {}</span>",
        theme.dim,
        updated_at_hm(now, outcome.cache_age)
    )));
    render_bordered(&lines, theme)
}

impl From<FetchOutcome> for VendorOutcome {
    fn from(outcome: FetchOutcome) -> Self {
        outcome.map(crate::usage::VendorSnapshot::Venice)
    }
}
