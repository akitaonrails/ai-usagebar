//! Pacing math — encodes claudebar's `calc_pacing` (claudebar:279-321) and
//! `pace_color_for` (claudebar:212-219) as pure functions.
//!
//! Two parallel notions of "pacing":
//! - **Ratio** — `actual_pct / elapsed_pct`, with a tolerance band (`PACE_TOLERANCE`).
//!   Used for the `{*_pace}` and `{*_pace_pct}` placeholders. Capped at 999%.
//! - **Point delta** — `actual_pct - elapsed_pct`, a signed integer.
//!   Used for `{*_pace_indicator}`, `{*_pace_pts}`, `{*_pace_delta}`. No tolerance.
//!
//! Both are computed in one shot and returned as a `Pacing` struct so the
//! caller can pick whichever placeholder it needs without re-running the math.

use chrono::{DateTime, Utc};

/// Default tolerance band (in percentage points) for the ratio-based pacing
/// icon. Mirrors claudebar's default `PACE_TOLERANCE=5`.
pub const DEFAULT_TOLERANCE: u32 = 5;

/// Minimum share of a window that must elapse before a straight-line pace
/// projection is reported: one fifteenth of the window (20m of 5h, ~11h of
/// 7d, 2d of 30d). Mirrors Codenotch's `UsageProjection` warm-up so a busy
/// start does not produce noisy run-out warnings.
pub const PROJECTION_MIN_WINDOW_DIVISOR: i64 = 15;

/// A small enum captures the three visual pace states. Keeping the icon out
/// of strings lets the TUI render `Style`-colored chars and the widget render
/// raw glyphs without any string parsing on the other end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    Ahead,
    OnTrack,
    Under,
}

impl Pace {
    /// Single-char glyph used in claudebar's `{*_pace*}` placeholders.
    pub fn glyph(self) -> &'static str {
        match self {
            Pace::Ahead => "↑",
            Pace::OnTrack => "→",
            Pace::Under => "↓",
        }
    }
}

/// Result of `calc_pacing` — all fields the caller might want to render.
///
/// Field naming mirrors the placeholders so the format-substitution layer is
/// a trivial mapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pacing {
    /// `{*_elapsed}` — integer percent of the window that has elapsed (0..=100).
    pub elapsed_pct: i32,
    /// `{*_pace}` — ratio-based icon, honors `tolerance`.
    pub ratio_pace: Pace,
    /// `{*_pace_indicator}` — point-based icon, no tolerance.
    pub point_pace: Pace,
    /// `{*_pace_delta}` — signed integer `usage_pct - elapsed_pct`.
    pub delta: i32,
    /// `{*_pace_pct}` — ratio-based label ("12% ahead" / "5% under" / "on track").
    pub ratio_label: String,
    /// `{*_pace_pts}` — point-based label ("12pts ahead" / "5pts under" / "on track").
    pub point_label: String,
}

impl Pacing {
    /// Neutral pacing for windows with no `resets_at` (e.g. vendors that don't
    /// expose one). Matches claudebar's early-return value.
    pub fn neutral() -> Self {
        Self {
            elapsed_pct: 0,
            ratio_pace: Pace::OnTrack,
            point_pace: Pace::OnTrack,
            delta: 0,
            ratio_label: "on track".into(),
            point_label: "on track".into(),
        }
    }
}

/// Ready-to-substitute values for fixed-window placeholders. An absent
/// window has empty fields; a present window with no reset is neutral.
#[derive(Default)]
pub(crate) struct WindowPlaceholderPace {
    pub(crate) elapsed: String,
    pub(crate) ratio_pace: String,
    pub(crate) point_pace: String,
}

pub(crate) fn window_placeholders(
    window: Option<&crate::usage::UsageWindow>,
    tolerance: u32,
    now: DateTime<Utc>,
) -> WindowPlaceholderPace {
    let Some(window) = window else {
        return WindowPlaceholderPace::default();
    };
    let pace = calc(
        window.utilization_pct,
        window.resets_at,
        now,
        window.window_duration,
        tolerance,
    );
    WindowPlaceholderPace {
        elapsed: pace.elapsed_pct.to_string(),
        ratio_pace: pace.ratio_pace.glyph().to_string(),
        point_pace: pace.point_pace.glyph().to_string(),
    }
}

/// Compute pacing for a usage window.
///
/// `usage_pct` is the vendor-reported utilization (0..=100, integer to match
/// Claude's `utilization` field). `reset` is when the window rolls over;
/// `now` is the reference time (passed in for testability). `window` is the
/// window's total duration. `tolerance` is the ratio-tolerance band in
/// percentage points (e.g. `5` for ±5%).
pub fn calc(
    usage_pct: i32,
    reset: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
    window: chrono::Duration,
    tolerance: u32,
) -> Pacing {
    let Some(reset) = reset else {
        return Pacing::neutral();
    };
    if window.num_seconds() <= 0 {
        return Pacing::neutral();
    }

    let remaining = reset.signed_duration_since(now).num_seconds();
    let total = window.num_seconds();
    let mut elapsed_pct = (((total - remaining) * 100) / total) as i32;
    elapsed_pct = elapsed_pct.clamp(0, 100);

    // Point-based delta and label.
    let delta = usage_pct - elapsed_pct;
    let (point_pace, point_label) = if delta > 0 {
        (Pace::Ahead, format!("{delta}pts ahead"))
    } else if delta < 0 {
        (Pace::Under, format!("{}pts under", -delta))
    } else {
        (Pace::OnTrack, "on track".to_string())
    };

    // Ratio-based icon and label (only meaningful once any time has elapsed).
    let (ratio_pace, ratio_label) = if elapsed_pct > 0 {
        let pacing_x100 = i64::from(usage_pct) * 100 / i64::from(elapsed_pct);
        let tol = i64::from(tolerance);
        if pacing_x100 > 100 + tol {
            let dev = (pacing_x100 - 100).min(999);
            (Pace::Ahead, format!("{dev}% ahead"))
        } else if pacing_x100 < 100 - tol {
            let dev = (100 - pacing_x100).min(999);
            (Pace::Under, format!("{dev}% under"))
        } else {
            (Pace::OnTrack, "on track".to_string())
        }
    } else {
        (Pace::OnTrack, "on track".to_string())
    };

    Pacing {
        elapsed_pct,
        ratio_pace,
        point_pace,
        delta,
        ratio_label,
        point_label,
    }
}

/// Straight-line pace projection: where a usage window ends up if consumption
/// continues at the same rate it has averaged since the window opened.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UsageProjection {
    /// Projected fraction of the limit used by the reset (e.g. `0.75` for 75%,
    /// `1.5` when the limit runs out before reset).
    pub fraction_at_reset: f64,
    /// Predicted UTC instant when usage reaches 100%, if that occurs before
    /// the reset. `None` when the current pace lasts until reset.
    pub limit_reached_at: Option<DateTime<Utc>>,
}

impl UsageProjection {
    /// Whether the window is projected to hit 100% before its reset.
    pub fn runs_out(&self) -> bool {
        self.limit_reached_at.is_some()
    }

    /// Projected usage percentage at reset, rounded and capped at 999.
    pub fn projected_pct(&self) -> u16 {
        (self.fraction_at_reset * 100.0).round().clamp(0.0, 999.0) as u16
    }
}

/// Compute a straight-line pace projection for a usage window, matching
/// Codenotch's `LimitWindow.usageProjection(now:)`.
///
/// Returns `None` when:
/// - `used_pct` is not finite, negative, or already exhausted (`>= 100.0`),
/// - `window` is non-positive,
/// - `reset` is missing or not strictly in the future, or
/// - less than one fifteenth of the window has elapsed.
pub fn project(
    used_pct: f64,
    reset: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
    window: chrono::Duration,
) -> Option<UsageProjection> {
    if !used_pct.is_finite() || !(0.0..100.0).contains(&used_pct) {
        return None;
    }
    let total_ms = window.num_milliseconds();
    if total_ms <= 0 {
        return None;
    }
    let reset = reset?;
    let remaining_ms = reset.signed_duration_since(now).num_milliseconds();
    if remaining_ms <= 0 {
        return None;
    }
    let elapsed_ms = total_ms - remaining_ms.min(total_ms);
    if i128::from(elapsed_ms) * i128::from(PROJECTION_MIN_WINDOW_DIVISOR) < i128::from(total_ms) {
        return None;
    }

    let used_fraction = used_pct / 100.0;
    let rate_per_ms = used_fraction / (elapsed_ms as f64);
    let fraction_at_reset = used_fraction + rate_per_ms * (remaining_ms as f64);
    let limit_reached_at = if fraction_at_reset > 1.0 && rate_per_ms > 0.0 {
        let ms_until_limit = ((1.0 - used_fraction) / rate_per_ms).round();
        if ms_until_limit.is_finite()
            && ms_until_limit > 0.0
            && ms_until_limit < remaining_ms as f64
        {
            now.checked_add_signed(chrono::Duration::milliseconds(ms_until_limit as i64))
                .filter(|reached| *reached < reset)
        } else {
            None
        }
    } else {
        None
    };

    Some(UsageProjection {
        fraction_at_reset,
        limit_reached_at,
    })
}

/// Color band keyed on signed point delta. Mirrors claudebar's
/// `pace_color_for` (claudebar:212-219). Returns one of the four severity
/// tiers; the caller maps to a theme color.
///
/// `delta <= -10` → low (green); `-10..=0` → mid (yellow);
/// `1..=9` → high (orange); `>= 10` → critical (red).
/// The variants are declared least to most severe, and the derived `Ord`
/// follows that order — so `a.max(b)` is "whichever of the two is worse", which
/// is how a row with two independent severity sources (a money tier and a
/// percentage tier) picks the one to paint with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PaceSeverity {
    Low,
    Mid,
    High,
    Critical,
}

impl PaceSeverity {
    /// Stable lowercase token used by JSON/CSS-facing presentation layers.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Mid => "mid",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }
}

pub fn pace_severity(delta: i32) -> PaceSeverity {
    if delta >= 10 {
        PaceSeverity::Critical
    } else if delta > 0 {
        PaceSeverity::High
    } else if delta >= -10 {
        PaceSeverity::Mid
    } else {
        PaceSeverity::Low
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(h: u32, m: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 5, 23, h, m, 0).unwrap()
    }

    const FIVE_H: chrono::Duration = chrono::Duration::hours(5);

    #[test]
    fn missing_reset_returns_neutral() {
        let p = calc(50, None, at(12, 0), FIVE_H, DEFAULT_TOLERANCE);
        assert_eq!(p, Pacing::neutral());
    }

    #[test]
    fn zero_window_returns_neutral() {
        let p = calc(50, Some(at(12, 0)), at(12, 0), chrono::Duration::zero(), 5);
        assert_eq!(p, Pacing::neutral());
    }

    #[test]
    fn elapsed_clamps_to_zero_when_future_reset_beyond_window() {
        // Reset is 6h away but window is 5h → "remaining > total" → negative
        // elapsed → clamped to 0.
        let now = at(12, 0);
        let reset = now + chrono::Duration::hours(6);
        let p = calc(10, Some(reset), now, FIVE_H, 5);
        assert_eq!(p.elapsed_pct, 0);
    }

    #[test]
    fn elapsed_clamps_to_hundred_when_past_reset() {
        let now = at(12, 0);
        let reset = now - chrono::Duration::hours(1);
        let p = calc(50, Some(reset), now, FIVE_H, 5);
        assert_eq!(p.elapsed_pct, 100);
    }

    #[test]
    fn perfectly_even_pacing_is_on_track() {
        // 50% elapsed, 50% usage → both metrics on track.
        let now = at(12, 0);
        let reset = now + chrono::Duration::minutes(150); // 2.5h remain of 5h
        let p = calc(50, Some(reset), now, FIVE_H, DEFAULT_TOLERANCE);
        assert_eq!(p.elapsed_pct, 50);
        assert_eq!(p.delta, 0);
        assert_eq!(p.ratio_pace, Pace::OnTrack);
        assert_eq!(p.point_pace, Pace::OnTrack);
        assert_eq!(p.ratio_label, "on track");
        assert_eq!(p.point_label, "on track");
    }

    #[test]
    fn ahead_of_pace_above_tolerance() {
        // 50% elapsed, 70% usage → delta 20, ratio 140% → "40% ahead".
        let now = at(12, 0);
        let reset = now + chrono::Duration::minutes(150);
        let p = calc(70, Some(reset), now, FIVE_H, 5);
        assert_eq!(p.delta, 20);
        assert_eq!(p.point_pace, Pace::Ahead);
        assert_eq!(p.point_label, "20pts ahead");
        assert_eq!(p.ratio_pace, Pace::Ahead);
        assert_eq!(p.ratio_label, "40% ahead");
    }

    #[test]
    fn under_pace_below_tolerance() {
        // 50% elapsed, 30% usage → delta -20, ratio 60% → "40% under".
        let now = at(12, 0);
        let reset = now + chrono::Duration::minutes(150);
        let p = calc(30, Some(reset), now, FIVE_H, 5);
        assert_eq!(p.delta, -20);
        assert_eq!(p.point_pace, Pace::Under);
        assert_eq!(p.point_label, "20pts under");
        assert_eq!(p.ratio_pace, Pace::Under);
        assert_eq!(p.ratio_label, "40% under");
    }

    #[test]
    fn within_tolerance_band_is_on_track_ratio_but_point_diverges() {
        // 50% elapsed, 52% usage → ratio 104% (within ±5) → on track,
        // BUT point delta is 2 → point_pace = Ahead, point_label "2pts ahead".
        let now = at(12, 0);
        let reset = now + chrono::Duration::minutes(150);
        let p = calc(52, Some(reset), now, FIVE_H, DEFAULT_TOLERANCE);
        assert_eq!(p.ratio_pace, Pace::OnTrack);
        assert_eq!(p.ratio_label, "on track");
        assert_eq!(p.point_pace, Pace::Ahead);
        assert_eq!(p.point_label, "2pts ahead");
    }

    #[test]
    fn large_ratio_tolerance_does_not_overflow_or_change_point_pace() {
        let now = at(12, 0);
        let reset = now + chrono::Duration::minutes(150);
        for tolerance in [i32::MAX as u32, u32::MAX] {
            let p = calc(70, Some(reset), now, FIVE_H, tolerance);
            assert_eq!(p.ratio_pace, Pace::OnTrack);
            assert_eq!(p.point_pace, Pace::Ahead);
            assert_eq!(p.delta, 20);
        }
    }

    #[test]
    fn ratio_clamps_at_999() {
        // 1% elapsed, 60% usage → pacing_x100 = 6000, dev = 5900 → clamped to 999.
        let now = at(12, 0);
        let reset = now + chrono::Duration::minutes(297); // ~99% remaining → 1% elapsed
        let p = calc(60, Some(reset), now, FIVE_H, 5);
        assert_eq!(p.elapsed_pct, 1);
        assert_eq!(p.ratio_label, "999% ahead");
    }

    #[test]
    fn elapsed_zero_skips_ratio() {
        // 0% elapsed → ratio code is skipped; ratio defaults to on track.
        let now = at(12, 0);
        let reset = now + FIVE_H; // full window remains
        let p = calc(20, Some(reset), now, FIVE_H, 5);
        assert_eq!(p.elapsed_pct, 0);
        assert_eq!(p.ratio_pace, Pace::OnTrack);
        // But point math still runs: delta = 20.
        assert_eq!(p.delta, 20);
        assert_eq!(p.point_pace, Pace::Ahead);
    }

    #[test]
    fn severity_boundaries_match_claudebar() {
        // claudebar: <= -10 green, -10..=0 yellow, 1..9 orange, >= 10 red
        assert_eq!(pace_severity(-100), PaceSeverity::Low);
        assert_eq!(pace_severity(-10), PaceSeverity::Mid); // -10 is in -10..=0 band
        assert_eq!(pace_severity(-1), PaceSeverity::Mid);
        assert_eq!(pace_severity(0), PaceSeverity::Mid);
        assert_eq!(pace_severity(1), PaceSeverity::High);
        assert_eq!(pace_severity(9), PaceSeverity::High);
        assert_eq!(pace_severity(10), PaceSeverity::Critical);
        assert_eq!(pace_severity(100), PaceSeverity::Critical);
    }

    #[test]
    fn severity_tokens_are_stable_for_external_presenters() {
        assert_eq!(PaceSeverity::Low.as_str(), "low");
        assert_eq!(PaceSeverity::Mid.as_str(), "mid");
        assert_eq!(PaceSeverity::High.as_str(), "high");
        assert_eq!(PaceSeverity::Critical.as_str(), "critical");
    }

    #[test]
    fn neutral_constructor_matches_default_state() {
        let n = Pacing::neutral();
        assert_eq!(n.elapsed_pct, 0);
        assert_eq!(n.delta, 0);
        assert_eq!(n.ratio_pace, Pace::OnTrack);
        assert_eq!(n.point_pace, Pace::OnTrack);
        assert_eq!(n.ratio_label, "on track");
        assert_eq!(n.point_label, "on track");
    }

    #[test]
    fn projection_quiet_month_lasts_and_reports_fraction_at_reset() {
        let now = at(12, 0);
        let month = chrono::Duration::days(30);
        let reset = now + chrono::Duration::days(20); // 10 days elapsed
        let p = project(3.8, Some(reset), now, month).expect("projection available after 1/15");
        assert!((p.fraction_at_reset - 0.114).abs() < 1e-5);
        assert_eq!(p.projected_pct(), 11);
        assert_eq!(p.limit_reached_at, None);
        assert!(!p.runs_out());
    }

    #[test]
    fn projection_heavy_window_predicts_when_limit_runs_out() {
        // Half gone in 10 days of a 30-day window -> other half lasts 10 more days.
        let now = at(12, 0);
        let month = chrono::Duration::days(30);
        let reset = now + chrono::Duration::days(20);
        let p = project(50.0, Some(reset), now, month).expect("projection");
        assert!((p.fraction_at_reset - 1.5).abs() < 1e-5);
        assert_eq!(p.projected_pct(), 150);
        assert!(p.runs_out());
        let reached = p.limit_reached_at.expect("runs out before reset");
        assert_eq!(
            reached.signed_duration_since(now),
            chrono::Duration::days(10)
        );
    }

    #[test]
    fn projection_five_hour_session_predicts_run_out_instant() {
        // 50% used after 1h of a 5h session -> runs out in 1 more hour.
        let now = at(12, 0);
        let reset = now + chrono::Duration::hours(4);
        let p = project(50.0, Some(reset), now, FIVE_H).expect("projection");
        assert!((p.fraction_at_reset - 2.5).abs() < 1e-5);
        assert_eq!(p.limit_reached_at, Some(now + chrono::Duration::hours(1)));
    }

    #[test]
    fn projection_withheld_during_first_fifteenth_of_window() {
        let now = at(12, 0);
        let month = chrono::Duration::days(30);
        // 1 day elapsed (< 2 days = 30/15) -> None
        assert_eq!(
            project(20.0, Some(now + chrono::Duration::days(29)), now, month),
            None
        );
        // 2 days elapsed (== 30/15) -> Some
        assert!(project(20.0, Some(now + chrono::Duration::days(28)), now, month).is_some());
        // 19 minutes elapsed of 5h (< 20m = 300m/15) -> None
        assert_eq!(
            project(
                20.0,
                Some(now + chrono::Duration::minutes(281)),
                now,
                FIVE_H
            ),
            None
        );
        // 20 minutes elapsed of 5h (== 300m/15) -> Some
        assert!(
            project(
                20.0,
                Some(now + chrono::Duration::minutes(280)),
                now,
                FIVE_H
            )
            .is_some()
        );
    }

    #[test]
    fn projection_returns_none_when_spent_or_invalid() {
        let now = at(12, 0);
        let reset = now + chrono::Duration::hours(2);
        assert_eq!(project(100.0, Some(reset), now, FIVE_H), None);
        assert_eq!(project(120.0, Some(reset), now, FIVE_H), None);
        assert_eq!(project(-1.0, Some(reset), now, FIVE_H), None);
        assert_eq!(project(f64::NAN, Some(reset), now, FIVE_H), None);
        assert_eq!(project(f64::INFINITY, Some(reset), now, FIVE_H), None);
        assert_eq!(project(50.0, None, now, FIVE_H), None);
        assert_eq!(project(50.0, Some(now), now, FIVE_H), None);
        assert_eq!(
            project(50.0, Some(now - chrono::Duration::minutes(1)), now, FIVE_H),
            None
        );
        assert_eq!(
            project(50.0, Some(reset), now, chrono::Duration::zero()),
            None
        );
    }

    #[test]
    fn projection_zero_usage_never_runs_out() {
        let now = at(12, 0);
        let reset = now + chrono::Duration::hours(2);
        let p = project(0.0, Some(reset), now, FIVE_H).expect("zero usage is valid");
        assert_eq!(p.fraction_at_reset, 0.0);
        assert_eq!(p.limit_reached_at, None);
        assert!(!p.runs_out());
    }
}
