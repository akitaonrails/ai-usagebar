//! Wire types for Nodecode's `/v1/usage` account response.

use serde::Deserialize;

use crate::error::{AppError, Result};
use crate::usage::{NodecodeBalance, NodecodeSnapshot, finite_amount};

#[derive(Deserialize)]
struct Envelope {
    /// One entry per currency the account holds; empty when it holds none.
    balance: Vec<Balance>,
}

#[derive(Deserialize)]
struct Balance {
    currency: String,
    /// Millionths of one unit of `currency`.
    micros: i64,
}

pub(super) fn validate_snapshot(snap: NodecodeSnapshot) -> Result<NodecodeSnapshot> {
    for (index, balance) in snap.balances.iter().enumerate() {
        finite_amount("Nodecode", "balance", balance.amount)?;
        let currency = &balance.currency;
        if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(AppError::Schema(
                "Nodecode reported a balance without a currency code".into(),
            ));
        }
        if snap.balances[..index]
            .iter()
            .any(|earlier| earlier.currency == *currency)
        {
            return Err(AppError::Schema(format!(
                "Nodecode reported duplicate {currency} balances"
            )));
        }
    }
    Ok(snap)
}

pub(super) fn parse_snapshot(bytes: &[u8]) -> Result<NodecodeSnapshot> {
    let Envelope { balance } = serde_json::from_slice(bytes).map_err(|_| {
        AppError::Schema("Nodecode response did not contain the expected account balance".into())
    })?;
    validate_snapshot(NodecodeSnapshot {
        balances: balance
            .into_iter()
            .map(|entry| NodecodeBalance {
                currency: entry.currency.to_ascii_uppercase(),
                amount: entry.micros as f64 / 1_000_000.0,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn balance(currency: &str, amount: f64) -> NodecodeBalance {
        NodecodeBalance {
            currency: currency.into(),
            amount,
        }
    }

    #[test]
    fn parses_every_currency_and_ignores_the_rest_of_the_response() {
        let snapshot = parse_snapshot(
            br#"{
          "object": "usage",
          "plan": null,
          "balance": [
            { "currency": "eur", "micros": 12400000 },
            { "currency": "usd", "micros": -250000 }
          ],
          "pays": "balance"
        }"#,
        )
        .unwrap();
        assert_eq!(
            snapshot.balances,
            [balance("EUR", 12.4), balance("USD", -0.25)]
        );
    }

    #[test]
    fn an_account_that_holds_nothing_is_a_reading_not_an_error() {
        let snapshot =
            parse_snapshot(br#"{"object":"usage","plan":null,"balance":[],"pays":"none"}"#)
                .unwrap();
        assert_eq!(snapshot.balances, []);
    }

    #[test]
    fn never_turns_invalid_missing_or_malformed_fields_into_zero() {
        for response in [
            r#"{}"#,
            r#"{"balance":null}"#,
            r#"{"balance":12.4}"#,
            r#"{"balance":[{"currency":"eur"}]}"#,
            r#"{"balance":[{"micros":12400000}]}"#,
            r#"{"balance":[{"currency":"eur","micros":"12400000"}]}"#,
            r#"{"balance":[{"currency":"eur","micros":12.4}]}"#,
            r#"{"balance":[{"currency":"","micros":12400000}]}"#,
            r#"{"balance":[{"currency":"<b>","micros":12400000}]}"#,
            r#"{"balance":[{"currency":"eur","micros":1},{"currency":"EUR","micros":2}]}"#,
            r#"not-json"#,
        ] {
            assert!(
                matches!(
                    parse_snapshot(response.as_bytes()),
                    Err(AppError::Schema(_))
                ),
                "expected schema error for {response}"
            );
        }
    }
}
