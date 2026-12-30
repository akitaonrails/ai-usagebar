//! Nodecode balance rendering for Waybar and the shared report.

use std::collections::HashMap;

use chrono::{DateTime, Utc};

use crate::format::{money, placeholders, substitute, updated_at_hm, usd};
use crate::pacing::PaceSeverity;
use crate::pango::{balance_severity, color_span, escape, severity_color};
use crate::theme::Theme;
use crate::tooltip::{Line, render_bordered};
use crate::usage::NodecodeSnapshot;
use crate::vendor::{RenderOpts, VendorId};
use crate::waybar::{Class, WaybarOutput};

use super::fetch::FetchOutcome;

const DEFAULT_FORMAT: &str = "{nodecode_balance}";

/// Every currency the account holds money in, `€12.40 + $5.00` when it is both.
pub(crate) fn balance_label(s: &NodecodeSnapshot) -> String {
    let held: Vec<_> = s
        .balances
        .iter()
        .filter(|balance| balance.amount != 0.0)
        .map(|balance| money(balance.amount, &balance.currency))
        .collect();
    if held.is_empty() {
        return s
            .balances
            .first()
            .map_or_else(|| usd(0.0), |balance| money(0.0, &balance.currency));
    }
    held.join(" + ")
}

pub(crate) fn build_placeholders(s: &NodecodeSnapshot) -> HashMap<&'static str, String> {
    let vendor = VendorId::Nodecode;
    placeholders(vec![
        ("icon", vendor.bar_icon().into()),
        ("vendor_short", vendor.short_name().into()),
        ("plan", vendor.display_name().into()),
        ("nodecode_balance", balance_label(s)),
    ])
}

/// Nodecode charges the same figure in euros and dollars and spends both, so
/// the sum is what the account has left.
pub(crate) fn severity(s: &NodecodeSnapshot) -> PaceSeverity {
    balance_severity(s.balances.iter().map(|balance| balance.amount).sum(), "USD")
}

pub(crate) fn render(
    outcome: &FetchOutcome,
    theme: &Theme,
    opts: &RenderOpts,
    now: DateTime<Utc>,
) -> WaybarOutput {
    let s = &outcome.snapshot;
    let values = build_placeholders(s);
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
            Line::Center(VendorId::Nodecode.display_name().into()),
            Line::Sep,
            Line::Body(format!("Balance: {}", balance_label(s))),
        ];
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
    use crate::usage::NodecodeBalance;

    fn snapshot(balances: &[(&str, f64)]) -> NodecodeSnapshot {
        NodecodeSnapshot {
            balances: balances
                .iter()
                .map(|&(currency, amount)| NodecodeBalance {
                    currency: currency.into(),
                    amount,
                })
                .collect(),
        }
    }

    #[test]
    fn waybar_shows_the_balance_without_inventing_quota() {
        let outcome = Outcome::fresh(snapshot(&[("EUR", 42.5)]));
        let values = build_placeholders(&outcome.snapshot);
        assert_eq!(values["vendor_short"], "ncd");
        assert_eq!(values["nodecode_balance"], "€42.50");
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
        assert!(output.text.contains("€42.50"));
        assert!(output.tooltip.contains("Balance: €42.50"));
    }

    #[test]
    fn both_currencies_are_shown_and_count_together() {
        for (balances, label, level) in [
            (
                &[("EUR", 12.4), ("USD", 9.0)][..],
                "€12.40 + $9.00",
                PaceSeverity::Low,
            ),
            (&[("EUR", 0.0), ("USD", 4.5)], "$4.50", PaceSeverity::High),
            (&[("USD", -0.25)], "-$0.25", PaceSeverity::Critical),
            (&[("EUR", 0.0)], "€0.00", PaceSeverity::Critical),
            (&[], "$0.00", PaceSeverity::Critical),
        ] {
            let s = snapshot(balances);
            assert_eq!(balance_label(&s), label);
            assert_eq!(severity(&s), level, "{label}");
        }
    }
}
