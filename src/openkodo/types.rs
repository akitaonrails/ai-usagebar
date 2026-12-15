//! Wire types for OpenKodo's documented `GET /api/plugin/usage` response.
//!
//! Only the figures the docs tell a plugin to show are read. The `*_micros`
//! fields are credits kept for older plugins and "not a dollar balance", and
//! the response also carries the account email; neither is parsed, so neither
//! can reach the cache or a report.

use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::error::{AppError, Result};
use crate::usage::{OpenKodoModel, OpenKodoSnapshot, OpenKodoWindow};

#[derive(Deserialize)]
struct Response {
    plan: Option<String>,
    window_5h_used_pct: Option<f64>,
    resets_5h_at: Option<DateTime<Utc>>,
    window_7d_used_pct: Option<f64>,
    resets_7d_at: Option<DateTime<Utc>>,
    plan_used_pct: Option<f64>,
    period_end: Option<DateTime<Utc>>,
    /// Raw rows: the docs call these estimates and give no field types, so a
    /// row that does not parse is dropped instead of failing the windows.
    #[serde(default)]
    model_windows: Option<Vec<serde_json::Value>>,
}

/// A percentage the response leaves out is an unreported window, never 0%.
fn window(percent: Option<f64>, resets_at: Option<DateTime<Utc>>) -> Option<OpenKodoWindow> {
    percent.map(|percent| OpenKodoWindow { percent, resets_at })
}

pub(super) fn validate_snapshot(snap: OpenKodoSnapshot) -> Result<OpenKodoSnapshot> {
    let windows = [&snap.session, &snap.weekly, &snap.monthly];
    if windows.iter().all(|window| window.is_none()) {
        return Err(AppError::Schema(
            "OpenKodo response reported no usage percentage".into(),
        ));
    }
    if windows
        .into_iter()
        .flatten()
        .any(|window| !window.percent.is_finite() || window.percent < 0.0)
    {
        return Err(AppError::Schema(
            "OpenKodo response reported an invalid usage percentage".into(),
        ));
    }
    Ok(snap)
}

pub(super) fn parse_snapshot(bytes: &[u8]) -> Result<OpenKodoSnapshot> {
    let response: Response = serde_json::from_slice(bytes).map_err(|_| {
        AppError::Schema("OpenKodo response did not contain the expected usage fields".into())
    })?;
    validate_snapshot(OpenKodoSnapshot {
        plan: response.plan.filter(|plan| !plan.trim().is_empty()),
        session: window(response.window_5h_used_pct, response.resets_5h_at),
        weekly: window(response.window_7d_used_pct, response.resets_7d_at),
        monthly: window(response.plan_used_pct, response.period_end),
        models: response
            .model_windows
            .unwrap_or_default()
            .into_iter()
            .filter_map(|row| serde_json::from_value::<OpenKodoModel>(row).ok())
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_documented_response() {
        let snap =
            parse_snapshot(include_bytes!("../../tests/fixtures/openkodo/usage.json")).unwrap();
        assert_eq!(snap.plan.as_deref(), Some("Pro"));
        let session = snap.session.unwrap();
        assert_eq!(session.percent, 94.4);
        assert_eq!(session.pct(), 94);
        assert_eq!(
            session.resets_at,
            Some("2026-11-30T16:11:44Z".parse().unwrap())
        );
        assert_eq!(snap.weekly.unwrap().pct(), 48);
        assert_eq!(snap.monthly.unwrap().pct(), 19);
        assert_eq!(snap.models.len(), 1);
        assert_eq!(snap.models[0].used, 9056);
        assert_eq!(snap.models[0].limit, 140_000);
    }

    #[test]
    fn a_missing_window_is_unreported_instead_of_zero() {
        let snap = parse_snapshot(br#"{"plan_used_pct": 0}"#).unwrap();
        assert_eq!(snap.session, None);
        assert_eq!(snap.weekly, None);
        assert_eq!(snap.monthly.unwrap().pct(), 0);
        assert!(snap.models.is_empty());
    }

    #[test]
    fn a_malformed_model_row_is_dropped_without_losing_the_windows() {
        let snap = parse_snapshot(
            br#"{"window_5h_used_pct": 12, "model_windows": [
                {"model": "kodo-1", "used": 10, "limit": 19323.4},
                {"model": "kodo-2", "used": 3, "limit": null},
                {"used": 1, "limit": 2},
                "kodo-3",
                {"model": "kodo-4", "used": 5, "limit": 50}
            ]}"#,
        )
        .unwrap();
        assert_eq!(snap.session.unwrap().pct(), 12);
        assert_eq!(snap.models.len(), 1);
        assert_eq!(snap.models[0].model, "kodo-4");
    }

    #[test]
    fn unusable_figures_are_schema_errors() {
        for response in [
            r#"{}"#,
            r#"{"error":{"message":"no plan"}}"#,
            r#"{"plan_used_pct": "19.3"}"#,
            r#"{"plan_used_pct": -1}"#,
            r#"{"plan_used_pct": 5, "period_end": "soon"}"#,
        ] {
            assert!(
                matches!(
                    parse_snapshot(response.as_bytes()),
                    Err(AppError::Schema(_))
                ),
                "{response}"
            );
        }
    }
}
