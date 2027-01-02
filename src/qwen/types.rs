use crate::{
    error::{AppError, Result},
    usage::QwenSnapshot,
};
use chrono::DateTime;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct LowCredits {
    zero_credits: Option<bool>,
    warn_credits: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Usage {
    status: Option<String>,
    remaining_percent: Option<i32>,
    reset_at: Option<i64>,
    member_type: Option<String>,
    low_credits: Option<LowCredits>,
}

pub fn parse(bytes: &[u8]) -> Result<QwenSnapshot> {
    let invalid = || AppError::Schema("unrecognized Qwen subscription usage".into());
    let u: Usage = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    if u.status.is_none()
        && u.remaining_percent.is_none()
        && u.reset_at.is_none()
        && u.member_type.is_none()
        && u.low_credits.is_none()
    {
        return Err(invalid());
    }
    if u.remaining_percent.is_some_and(|p| !(0..=100).contains(&p)) {
        return Err(invalid());
    }
    let reset_at = u
        .reset_at
        .map(|ms| {
            DateTime::from_timestamp_millis(ms)
                .filter(|_| ms >= 0)
                .ok_or_else(invalid)
        })
        .transpose()?;
    let plan = match u.member_type.as_deref().map(str::trim) {
        None | Some("") => "Qwen Code".into(),
        Some(s) if s.eq_ignore_ascii_case("lite") => "Qwen Go".into(),
        Some(s) => {
            let mut chars = s.chars();
            format!(
                "Qwen {}{}",
                chars.next().unwrap().to_uppercase(),
                chars.as_str()
            )
        }
    };
    let low = u.low_credits.unwrap_or_default();
    Ok(QwenSnapshot {
        plan,
        status: u.status,
        remaining_pct: u.remaining_percent,
        used_pct: u.remaining_percent.map(|p| 100 - p),
        reset_at,
        zero_credits: low.zero_credits.unwrap_or(false),
        warn_credits: low.warn_credits.unwrap_or(false),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_subscription_without_inventing_a_window() {
        let s=parse(br#"{"memberType":"LITE","remainingPercent":74,"resetAt":12345,"lowCredits":{"warnCredits":true}}"#).unwrap();
        assert_eq!(s.plan, "Qwen Go");
        assert_eq!(s.used_pct, Some(26));
        assert_eq!(s.reset_at.unwrap().timestamp_millis(), 12345);
        assert!(s.warn_credits);
        let pending = parse(br#"{"status":"PENDING"}"#).unwrap();
        assert_eq!(pending.plan, "Qwen Code");
        assert_eq!(pending.used_pct, None);
        assert_eq!(
            parse(br#"{"memberType":"plus"}"#).unwrap().plan,
            "Qwen Plus"
        );
        for input in [
            b"{}".as_slice(),
            br#"{"remainingPercent":101}"#,
            br#"{"resetAt":-1}"#,
        ] {
            assert!(parse(input).is_err())
        }
    }
}
