//! The plan's usage limit as Grok Build 2.x reports it: `grok usage --json`.
//!
//! Grok Build 2.x on the unified channel signs in with a `cursor::session`
//! record that the billing proxy rejects, and stops refreshing the older
//! `https://auth.x.ai` record, so the direct call has no key to send and the
//! ACP extension (removed in 1.0.13) has nothing to answer (#735). The CLI's
//! documented `grok usage` subcommand reads the pool from Grok's background
//! service with whatever sign-in the CLI holds. `--json` prints one document:
//!
//! ```text
//! {"status":"ok","plan":"…","period":"weekly","usedPercent":42.5,
//!  "resetsAt":"2026-08-10T00:00:00Z","payAsYouGo":{…},"partialFailure":null}
//! ```
//!
//! Without a login it prints nothing on stdout and exits 1, and so does a
//! build whose `grok usage` cannot read the plan.
//!
//! The child is invoked directly (never through a shell) with no stdin, and
//! stderr is discarded. stdout is untrusted: bounded, and parsed strictly.
//! Only the included-pool fields are read. `payAsYouGo` is left out: on at
//! least one account it differs from the additional-usage meter in Grok
//! Billing, so it is not a verified figure. The document is projected onto
//! [`BillingResponse`], so validation, caching and rendering stay shared with
//! the other transports.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;
use tokio::io::AsyncReadExt;

use crate::error::{AppError, Result};

use super::types::{BillingConfig, BillingResponse, UsagePeriod};

const USAGE_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_USAGE_BYTES: usize = 64 * 1024;
const TEAM_MANAGED_STDOUT: &[u8] = b"Usage limits are managed by your team.";

#[derive(Debug)]
pub(super) enum CliUsageError {
    /// Binary missing, failed to start, timed out, or already answered that
    /// the plan is team-managed — spawning the same binary for ACP cannot help.
    Terminal(AppError),
    /// The CLI ran but produced no usage reading (e.g. signed out, or an older
    /// build without the `usage` subcommand where ACP may still answer).
    TryAcp(AppError),
}

impl CliUsageError {
    pub(super) fn into_app_error(self) -> AppError {
        match self {
            Self::Terminal(err) | Self::TryAcp(err) => err,
        }
    }
}

pub async fn fetch_billing(grok_binary: &Path) -> Result<BillingResponse> {
    fetch_billing_outcome(grok_binary)
        .await
        .map_err(CliUsageError::into_app_error)
}

pub(super) async fn fetch_billing_outcome(
    grok_binary: &Path,
) -> std::result::Result<BillingResponse, CliUsageError> {
    tokio::time::timeout(USAGE_TIMEOUT, fetch_billing_inner(grok_binary))
        .await
        .map_err(|_| {
            CliUsageError::Terminal(AppError::Transport("`grok usage` timed out".into()))
        })?
}

async fn fetch_billing_inner(
    grok_binary: &Path,
) -> std::result::Result<BillingResponse, CliUsageError> {
    // The not-signed-in notice and update messages go to stderr, which
    // `grok_command` discards.
    let mut command = super::grok_command(grok_binary);
    command
        .args(["usage", "--json"])
        // Grok's documented switch: a usage read must never start an update.
        .env("GROK_DISABLE_AUTOUPDATER", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|e| CliUsageError::Terminal(super::spawn_error(e)))?;
    let stdout = child.stdout.take().ok_or_else(|| {
        CliUsageError::Terminal(AppError::Other(
            "`grok usage` stdout was unavailable".into(),
        ))
    })?;

    // One byte past the cap tells an oversized document from one at the cap.
    // kill_on_drop ends the child on every early return.
    let mut bytes = Vec::new();
    let mut reader = stdout.take(MAX_USAGE_BYTES as u64 + 1);
    reader
        .read_to_end(&mut bytes)
        .await
        .map_err(|e| CliUsageError::TryAcp(e.into()))?;
    if bytes.len() > MAX_USAGE_BYTES {
        return Err(CliUsageError::TryAcp(AppError::Schema(
            "`grok usage` output exceeded the size limit".into(),
        )));
    }
    let status = child
        .wait()
        .await
        .map_err(|e| CliUsageError::TryAcp(e.into()))?;
    if !status.success() {
        return Err(CliUsageError::TryAcp(AppError::Credentials(
            "`grok usage` could not report the plan's usage; run `grok login`".into(),
        )));
    }
    if bytes.trim_ascii() == TEAM_MANAGED_STDOUT {
        return Err(CliUsageError::Terminal(AppError::Credentials(
            "Grok Build usage limits are managed by your team".into(),
        )));
    }
    parse(&bytes).map_err(CliUsageError::TryAcp)
}

/// The fields this transport reads; `payAsYouGo`, `partialFailure` and any
/// later field are ignored.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UsageDocument {
    status: String,
    plan: Option<String>,
    period: Option<String>,
    used_percent: Option<f64>,
    resets_at: Option<String>,
}

fn parse(bytes: &[u8]) -> Result<BillingResponse> {
    // serde's type errors can include the rejected value, and stdout is
    // untrusted, so it is never echoed.
    let document: UsageDocument = serde_json::from_slice(bytes).map_err(|_| {
        AppError::Schema("`grok usage --json` did not print the expected document".into())
    })?;
    if document.status != "ok" {
        return Err(AppError::Credentials(
            "`grok usage` reported no plan usage; run `grok login`".into(),
        ));
    }
    let used_percent = document
        .used_percent
        .ok_or_else(|| AppError::Schema("`grok usage --json` has no usedPercent".into()))?;
    Ok(BillingResponse {
        config: Some(BillingConfig {
            credit_usage_percent: Some(used_percent),
            current_period: Some(UsagePeriod {
                // `weekly` / `monthly` meet the billing document's
                // `…_WEEKLY` / `…_MONTHLY` suffix rule once upper-cased.
                period_type: document.period.map(|period| period.to_ascii_uppercase()),
                start: None,
                end: document.resets_at,
            }),
            ..BillingConfig::default()
        }),
        subscription_tier: document.plan,
        ..BillingResponse::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::SuperGrokPeriod;

    /// The shape Grok Build 2.0.25 prints for a signed-in unified account,
    /// with illustrative figures.
    const DOCUMENT: &str = r#"{"status":"ok","plan":"Premium","period":"weekly","usedPercent":42.5,"resetsAt":"2026-08-10T00:00:00Z","payAsYouGo":{"mode":"unlimited","usedCents":0},"partialFailure":null}"#;

    #[test]
    fn the_usage_document_becomes_the_shared_billing_shape() {
        let snapshot =
            super::super::types::to_snapshot(parse(DOCUMENT.as_bytes()).unwrap(), "s").unwrap();
        assert_eq!(snapshot.weekly_pct, 43);
        assert_eq!(snapshot.period, SuperGrokPeriod::Weekly);
        assert_eq!(snapshot.plan, "Premium");
        assert_eq!(
            snapshot.reset_at.unwrap().to_rfc3339(),
            "2026-08-10T00:00:00+00:00"
        );
        // `payAsYouGo` is not a verified additional-usage figure.
        assert_eq!(snapshot.on_demand_used_cents, None);
        assert_eq!(snapshot.on_demand_cap_cents, None);
        assert_eq!(snapshot.prepaid_balance, None);

        let monthly = DOCUMENT.replace(r#""weekly""#, r#""monthly""#);
        let snapshot =
            super::super::types::to_snapshot(parse(monthly.as_bytes()).unwrap(), "s").unwrap();
        assert_eq!(snapshot.period, SuperGrokPeriod::Monthly);
    }

    #[test]
    fn only_an_ok_document_with_a_percentage_is_a_reading() {
        for body in [
            DOCUMENT.replace(r#""status":"ok""#, r#""status":"error""#),
            DOCUMENT.replace(r#""usedPercent":42.5,"#, ""),
            DOCUMENT.replace("42.5", r#""secret-token-value""#),
            "Usage limits are managed by your team.\n".to_string(),
        ] {
            let error = parse(body.as_bytes()).unwrap_err().to_string();
            assert!(!error.contains("secret-token-value"), "{error}");
        }
    }

    #[tokio::test]
    async fn missing_binary_has_a_clear_non_secret_error() {
        let td = tempfile::TempDir::new().unwrap();
        let error = fetch_billing(&td.path().join("definitely-not-installed"))
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("official Grok Build CLI not found"));
        assert!(!error.contains(&td.path().display().to_string()));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn the_cli_is_asked_for_usage_json_without_an_update() {
        let td = tempfile::TempDir::new().unwrap();
        let grok = td.path().join("grok");
        crate::test_support::write_script(
            &grok,
            &format!(
                "[ \"$#\" = 2 ] && [ \"$1\" = usage ] && [ \"$2\" = --json ] || exit 3\n\
                 [ \"$GROK_DISABLE_AUTOUPDATER\" = 1 ] || exit 4\n\
                 printf '%s' '{DOCUMENT}'"
            ),
        );
        let response = fetch_billing(&grok).await.unwrap();
        assert_eq!(response.config.unwrap().credit_usage_percent, Some(42.5));
        assert_eq!(response.subscription_tier.as_deref(), Some("Premium"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_failing_or_oversized_cli_is_an_error_without_its_output() {
        let td = tempfile::TempDir::new().unwrap();
        let signed_out = td.path().join("signed-out");
        crate::test_support::write_script(
            &signed_out,
            "echo 'Error: Not signed in person@example.test' >&2\nexit 1",
        );
        let error = fetch_billing(&signed_out).await.unwrap_err();
        assert!(matches!(error, AppError::Credentials(_)), "{error:?}");
        assert!(!error.to_string().contains("person@example.test"));

        let oversized = td.path().join("oversized");
        crate::test_support::write_script(
            &oversized,
            &format!("head -c {} /dev/zero", MAX_USAGE_BYTES + 1),
        );
        let error = fetch_billing(&oversized).await.unwrap_err();
        assert!(matches!(error, AppError::Schema(_)), "{error:?}");
    }
}
