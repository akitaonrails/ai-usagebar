//! Wire types for DeepSeek's `/user/balance` endpoint.

use serde::Deserialize;

use crate::error::{AppError, Result};
use crate::usage::DeepseekSnapshot;

#[derive(Debug, Clone, Deserialize)]
pub struct BalanceResponse {
    pub is_available: bool,
    pub balance_infos: Vec<BalanceInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BalanceInfo {
    pub currency: String,
    pub total_balance: String,
    pub granted_balance: String,
    pub topped_up_balance: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum CurrencyPreference {
    #[default]
    Auto,
    Usd,
    Cny,
}

impl CurrencyPreference {
    pub(crate) fn from_config_value(value: &str) -> Result<Self> {
        Self::from_env_value(Ok(value)).map_err(|_| {
            AppError::Other("[deepseek] currency must be USD or CNY, or be omitted".into())
        })
    }

    pub(super) fn resolve(
        configured: Option<&str>,
        environment: impl FnOnce() -> std::result::Result<String, std::env::VarError>,
    ) -> Result<Self> {
        if let Some(value) = configured {
            return Self::from_config_value(value);
        }
        Self::from_env_value(environment().as_deref())
    }

    fn from_env_value(value: std::result::Result<&str, &std::env::VarError>) -> Result<Self> {
        match value {
            Err(std::env::VarError::NotPresent) => Ok(Self::Auto),
            Ok(value) if value.trim().eq_ignore_ascii_case("usd") => Ok(Self::Usd),
            Ok(value) if value.trim().eq_ignore_ascii_case("cny") => Ok(Self::Cny),
            _ => Err(AppError::Other(
                "DEEPSEEK_CURRENCY must be USD or CNY, or be unset".into(),
            )),
        }
    }

    pub(super) fn selected(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Usd => Some("USD"),
            Self::Cny => Some("CNY"),
        }
    }
}

impl BalanceResponse {
    /// Project the wire response into the canonical snapshot.
    ///
    /// Every monetary field is required: an empty or error body used to
    /// deserialize into a confident $0.00 that then overwrote a good cache.
    /// Drift must surface as a schema error instead.
    pub fn into_snapshot(self) -> Result<DeepseekSnapshot> {
        self.into_snapshot_for(CurrencyPreference::Auto)
    }

    pub(super) fn into_snapshot_for(
        self,
        preference: CurrencyPreference,
    ) -> Result<DeepseekSnapshot> {
        // The documented endpoint reports USD and/or CNY. Rendering an unknown
        // currency through the USD-scale balance UI would attach meaning and
        // severity thresholds we cannot justify, so do not select one merely
        // because it happened to be first.
        fn unique<'a>(infos: &'a [BalanceInfo], currency: &str) -> Result<Option<&'a BalanceInfo>> {
            let mut matching = infos.iter().filter(|info| info.currency == currency);
            let first = matching.next();
            if matching.next().is_some() {
                return Err(AppError::Schema(format!(
                    "deepseek: response carried duplicate {currency} balances"
                )));
            }
            Ok(first)
        }
        let info =
            if let Some(wanted) = preference.selected() {
                unique(&self.balance_infos, wanted)?.ok_or_else(|| {
                    AppError::Schema(format!(
                        "deepseek: response had no {wanted} balance (selected currency)"
                    ))
                })?
            } else {
                unique(&self.balance_infos, "USD")?
            .or(unique(&self.balance_infos, "CNY")?)
            .ok_or_else(|| {
                let currencies = self
                    .balance_infos
                    .iter()
                    .map(|info| info.currency.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                AppError::Schema(if currencies.is_empty() {
                    "deepseek: response carried no balance records".into()
                } else {
                    format!("deepseek: response carried no USD or CNY balance (saw {currencies})")
                })
            })?
            };

        Ok(DeepseekSnapshot {
            is_available: self.is_available,
            balance: parse_money(&info.total_balance, "total_balance")?,
            granted: parse_money(&info.granted_balance, "granted_balance")?,
            topped_up: parse_money(&info.topped_up_balance, "topped_up_balance")?,
            currency: info.currency.clone(),
        })
    }
}

/// DeepSeek sends amounts as decimal strings. `"NaN"` and `"inf"` both parse
/// successfully in Rust, so the finiteness check is load-bearing — an
/// infinite balance would render and cache as a plausible-looking number.
fn parse_money(s: &str, field: &str) -> Result<f64> {
    let n: f64 = s.trim().parse().map_err(|_| {
        AppError::Schema(format!("deepseek balance '{field}' is not numeric: {s:?}"))
    })?;
    if n.is_finite() {
        Ok(n)
    } else {
        Err(AppError::Schema(format!(
            "deepseek balance '{field}' is not finite"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_balance_response() {
        let raw = r#"{
            "is_available": true,
            "balance_infos": [
                {"currency": "CNY", "total_balance": "10.00", "granted_balance": "10.00", "topped_up_balance": "0.00"},
                {"currency": "USD", "total_balance": "1.50", "granted_balance": "1.50", "topped_up_balance": "0.00"}
            ]
        }"#;
        let r: BalanceResponse = serde_json::from_str(raw).unwrap();
        let cny = r
            .clone()
            .into_snapshot_for(CurrencyPreference::Cny)
            .unwrap();
        assert_eq!(cny.currency, "CNY");
        assert!((cny.balance - 10.00).abs() < 1e-9);
        let snap = r.into_snapshot().unwrap();
        assert!(snap.is_available);
        assert_eq!(snap.currency, "USD");
        assert!((snap.balance - 1.50).abs() < 1e-9);
    }

    #[test]
    fn fallback_to_cny_when_no_usd() {
        let raw = r#"{
            "is_available": true,
            "balance_infos": [
                {"currency": "CNY", "total_balance": "20.00", "granted_balance": "20.00", "topped_up_balance": "0.00"}
            ]
        }"#;
        let r: BalanceResponse = serde_json::from_str(raw).unwrap();
        assert!(matches!(
            r.clone().into_snapshot_for(CurrencyPreference::Usd),
            Err(AppError::Schema(message)) if message.contains("no USD balance")
        ));
        let snap = r.into_snapshot().unwrap();
        assert_eq!(snap.currency, "CNY");
        assert!((snap.balance - 20.0).abs() < 1e-9);
    }

    #[test]
    fn validates_the_currency_override_without_ambient_environment() {
        use CurrencyPreference::{Auto, Cny, Usd};
        let parse = CurrencyPreference::from_env_value;
        assert_eq!(parse(Ok("USD")).unwrap(), Usd);
        assert_eq!(parse(Ok(" cny ")).unwrap(), Cny);
        assert_eq!(parse(Err(&std::env::VarError::NotPresent)).unwrap(), Auto);
        assert!(parse(Ok("EUR")).is_err());
    }

    #[test]
    fn configured_currency_precedes_the_environment_without_reading_it() {
        for (value, expected) in [
            (" usd ", CurrencyPreference::Usd),
            ("CnY", CurrencyPreference::Cny),
        ] {
            assert_eq!(
                CurrencyPreference::resolve(Some(value), || panic!("config must win")).unwrap(),
                expected
            );
        }
        assert!(
            CurrencyPreference::resolve(Some("EUR"), || panic!("invalid config must fail"))
                .is_err()
        );
    }

    #[test]
    fn absent_currency_config_keeps_the_environment_and_automatic_defaults() {
        assert_eq!(
            CurrencyPreference::resolve(None, || Ok(" cNy ".into())).unwrap(),
            CurrencyPreference::Cny
        );
        assert_eq!(
            CurrencyPreference::resolve(None, || Ok("USD".into())).unwrap(),
            CurrencyPreference::Usd
        );
        assert_eq!(
            CurrencyPreference::resolve(None, || Err(std::env::VarError::NotPresent)).unwrap(),
            CurrencyPreference::Auto
        );
        for value in ["", " ", "EUR", "auto"] {
            assert!(CurrencyPreference::resolve(None, || Ok(value.into())).is_err());
        }
        assert!(
            CurrencyPreference::resolve(None, || {
                Err(std::env::VarError::NotUnicode("invalid".into()))
            })
            .is_err()
        );
    }

    /// The legitimate zero: a drained account still renders, it is not an error.
    #[test]
    fn genuine_zero_balance_is_preserved() {
        let raw = r#"{
            "is_available": false,
            "balance_infos": [
                {"currency": "USD", "total_balance": "0.00", "granted_balance": "0.00", "topped_up_balance": "0.00"}
            ]
        }"#;
        let r: BalanceResponse = serde_json::from_str(raw).unwrap();
        let snap = r.into_snapshot().unwrap();
        assert!(!snap.is_available);
        assert_eq!(snap.balance, 0.0);
        assert_eq!(snap.currency, "USD");
    }

    #[test]
    fn empty_balance_infos_is_schema_error() {
        let raw = r#"{"is_available": false, "balance_infos": []}"#;
        let r: BalanceResponse = serde_json::from_str(raw).unwrap();
        assert!(matches!(r.into_snapshot(), Err(AppError::Schema(_))));
    }

    #[test]
    fn unsupported_currency_is_schema_error_not_usd_scaled() {
        let raw = r#"{
            "is_available": true,
            "balance_infos": [
                {"currency": "EUR", "total_balance": "20.00", "granted_balance": "20.00", "topped_up_balance": "0.00"}
            ]
        }"#;
        let r: BalanceResponse = serde_json::from_str(raw).unwrap();
        let err = r.into_snapshot().unwrap_err().to_string();
        assert!(err.contains("no USD or CNY"), "{err}");
        assert!(err.contains("EUR"), "{err}");
    }

    #[test]
    fn duplicate_supported_currency_is_schema_error_not_first_wins() {
        let raw = r#"{
            "is_available": true,
            "balance_infos": [
                {"currency": "USD", "total_balance": "1.00", "granted_balance": "1.00", "topped_up_balance": "0.00"},
                {"currency": "USD", "total_balance": "2.00", "granted_balance": "2.00", "topped_up_balance": "0.00"}
            ]
        }"#;
        let r: BalanceResponse = serde_json::from_str(raw).unwrap();
        let err = r.into_snapshot().unwrap_err().to_string();
        assert!(err.contains("duplicate USD"), "{err}");
    }

    #[test]
    fn non_numeric_amount_is_schema_error() {
        let raw = r#"{
            "is_available": true,
            "balance_infos": [
                {"currency": "USD", "total_balance": "n/a", "granted_balance": "0.00", "topped_up_balance": "0.00"}
            ]
        }"#;
        let r: BalanceResponse = serde_json::from_str(raw).unwrap();
        assert!(matches!(r.into_snapshot(), Err(AppError::Schema(_))));
    }

    #[test]
    fn empty_amount_is_schema_error() {
        let raw = r#"{
            "is_available": true,
            "balance_infos": [
                {"currency": "USD", "total_balance": "", "granted_balance": "0.00", "topped_up_balance": "0.00"}
            ]
        }"#;
        let r: BalanceResponse = serde_json::from_str(raw).unwrap();
        assert!(matches!(r.into_snapshot(), Err(AppError::Schema(_))));
    }

    /// Rust parses these to real `f64` values, so only the finiteness check
    /// catches them.
    #[test]
    fn non_finite_amounts_are_schema_errors() {
        for amount in ["NaN", "inf", "-inf", "infinity"] {
            let raw = format!(
                r#"{{"is_available": true, "balance_infos": [
                    {{"currency": "USD", "total_balance": "{amount}",
                      "granted_balance": "0.00", "topped_up_balance": "0.00"}}
                ]}}"#
            );
            let r: BalanceResponse = serde_json::from_str(&raw).unwrap();
            assert!(
                matches!(r.into_snapshot(), Err(AppError::Schema(_))),
                "{amount} should be rejected"
            );
        }
    }

    /// A non-`total_balance` component is just as unvouchable as the headline.
    #[test]
    fn non_numeric_component_is_schema_error() {
        let raw = r#"{
            "is_available": true,
            "balance_infos": [
                {"currency": "USD", "total_balance": "5.00", "granted_balance": "5.00", "topped_up_balance": "oops"}
            ]
        }"#;
        let r: BalanceResponse = serde_json::from_str(raw).unwrap();
        assert!(matches!(r.into_snapshot(), Err(AppError::Schema(_))));
    }

    #[test]
    fn empty_body_does_not_deserialize() {
        assert!(serde_json::from_str::<BalanceResponse>("{}").is_err());
    }

    #[test]
    fn error_body_does_not_deserialize() {
        let raw = r#"{"error": {"message": "Authentication Fails"}}"#;
        assert!(serde_json::from_str::<BalanceResponse>(raw).is_err());
    }

    #[test]
    fn missing_money_field_does_not_deserialize() {
        let raw = r#"{
            "is_available": true,
            "balance_infos": [{"currency": "USD", "total_balance": "5.00"}]
        }"#;
        assert!(serde_json::from_str::<BalanceResponse>(raw).is_err());
    }
}
