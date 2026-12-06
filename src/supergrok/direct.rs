//! Direct HTTPS billing fallback for Grok Build CLI versions whose ACP agent
//! no longer exposes the `x.ai/billing` extension (observed on grok 1.0.13).
//!
//! Reads the CLI's own `auth.json` and uses only its long-lived `key` entry,
//! placing it solely inside the `Authorization` header of one request to
//! `cli-chat-proxy.grok.com/v1/billing` — the endpoint the official Grok CLI
//! uses for `/usage`. It is not a docs.x.ai Management API route. The key is
//! never copied, cached, logged, or echoed in an error message; login files
//! remain the CLI's property and are not written back.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::error::{AppError, Result};
use crate::vendor::{
    HTTP_CLIENT_TIMEOUT, MAX_BODY_BYTES, read_body_capped, same_origin_redirect_policy,
};

use super::types::BillingResponse;

const DEFAULT_BASE_URL: &str = "https://cli-chat-proxy.grok.com";
const TOKEN_AUTH_HEADER: &str = "xai-grok-cli";
const MAX_AUTH_FILE_BYTES: u64 = 2 * 1024 * 1024;

/// The base URL is fixed. Tests reach the seam through [`fetch_billing_with`],
/// so an environment override would buy nothing and would let one variable
/// redirect the login's long-lived key to a host of its choosing.
pub async fn fetch_billing(auth_path: &Path) -> Result<BillingResponse> {
    fetch_billing_with(auth_path, DEFAULT_BASE_URL).await
}

pub async fn fetch_billing_with(auth_path: &Path, base_url: &str) -> Result<BillingResponse> {
    fetch_billing_at(auth_path, base_url, Utc::now()).await
}

async fn fetch_billing_at(
    auth_path: &Path,
    base_url: &str,
    now: DateTime<Utc>,
) -> Result<BillingResponse> {
    let (key, expires_at) = read_billing_login(auth_path)?;
    if expires_at.is_some_and(|expiry| expiry <= now) {
        return Err(AppError::Credentials(
            "Grok Build login expired; run `grok login`".into(),
        ));
    }
    let client = reqwest::Client::builder()
        .timeout(HTTP_CLIENT_TIMEOUT)
        .redirect(same_origin_redirect_policy())
        .build()
        .map_err(|_| AppError::Other("failed to build the Grok billing HTTP client".into()))?;
    let resp = client
        .get(format!("{base_url}/v1/billing?format=credits"))
        .header("X-XAI-Token-Auth", TOKEN_AUTH_HEADER)
        .header("Authorization", format!("Bearer {key}"))
        .send()
        .await
        .map_err(|e| AppError::Transport(format!("Grok billing request failed: {e}")))?;

    let status = resp.status();
    let bytes = read_body_capped(resp, MAX_BODY_BYTES).await?;
    if !status.is_success() {
        let body: String = String::from_utf8_lossy(&bytes).chars().take(200).collect();
        return Err(AppError::Http {
            status: status.as_u16(),
            body,
        });
    }

    serde_json::from_slice(&bytes).map_err(|_| {
        AppError::Schema("Grok Build billing response does not match the expected schema".into())
    })
}

/// Best-effort SKU label (`subscription_tier_display`) from `/v1/settings`.
/// Billing often only has the short code `"SuperGrok"`; OpenUsage reads this
/// field so Heavy/etc. show next to the card title. Failures are ignored by
/// the caller — usage still works without the display name.
pub async fn fetch_plan_display(auth_path: &Path) -> Result<Option<String>> {
    fetch_plan_display_with(auth_path, DEFAULT_BASE_URL).await
}

pub async fn fetch_plan_display_with(auth_path: &Path, base_url: &str) -> Result<Option<String>> {
    let key = read_billing_key(auth_path)?;
    let client = reqwest::Client::builder()
        .timeout(HTTP_CLIENT_TIMEOUT)
        .redirect(same_origin_redirect_policy())
        .build()
        .map_err(|_| AppError::Other("failed to build the Grok settings HTTP client".into()))?;
    let resp = client
        .get(format!("{base_url}/v1/settings"))
        .header("X-XAI-Token-Auth", TOKEN_AUTH_HEADER)
        .header("Authorization", format!("Bearer {key}"))
        .send()
        .await
        .map_err(|e| AppError::Transport(format!("Grok settings request failed: {e}")))?;
    let status = resp.status();
    let bytes = read_body_capped(resp, MAX_BODY_BYTES).await?;
    if !status.is_success() {
        return Ok(None);
    }
    let parsed: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    let display = parsed
        .get("subscription_tier_display")
        .or_else(|| parsed.get("subscriptionTierDisplay"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Ok(display)
}

/// Locate the Grok Build login's long-lived `key` in `auth.json`.
///
/// The file maps issuer-prefixed client ids to login records that carry a
/// `key`. An `https://auth.x.ai` record wins over any other login sharing the
/// file; parsing stays bounded so a replaced or oversized file cannot stall or
/// exhaust the fetch.
pub(crate) fn read_billing_key(auth_path: &Path) -> Result<String> {
    read_billing_login(auth_path).map(|(key, _)| key)
}

/// Whether a login belongs to xAI, the only issuer whose key the Grok billing
/// host accepts. The scope name carries the issuer; a record can also spell it
/// out in `oidc_issuer`.
fn is_xai_login(scope: &str, entry: &Value) -> bool {
    scope.starts_with("https://auth.x.ai::")
        || entry["oidc_issuer"].as_str() == Some("https://auth.x.ai")
}

/// Expiry of an OIDC login record, from `expires_at` or, failing that, the
/// access token's own `exp` claim. Logins that are not OIDC never expire here.
fn login_expiry(entry: &Value, key: &str) -> Option<DateTime<Utc>> {
    if entry["auth_mode"].as_str() != Some("oidc") {
        return None;
    }
    entry["expires_at"]
        .as_str()
        .and_then(|s| s.parse::<DateTime<Utc>>().ok())
        .or_else(|| {
            let exp = crate::jwt::claims(key)?.get("exp")?.as_i64()?;
            DateTime::from_timestamp(exp, 0)
        })
}

fn read_billing_login(auth_path: &Path) -> Result<(String, Option<DateTime<Utc>>)> {
    let metadata = std::fs::metadata(auth_path).map_err(|_| {
        AppError::Credentials("Grok Build login file not found; run `grok login`".into())
    })?;
    if !metadata.is_file() || metadata.len() > MAX_AUTH_FILE_BYTES {
        return Err(AppError::Credentials(
            "Grok Build login file is not a readable auth.json; run `grok login`".into(),
        ));
    }
    let bytes = std::fs::read(auth_path).map_err(|_| {
        AppError::Credentials("Grok Build login file could not be read; run `grok login`".into())
    })?;
    let parsed: Value = serde_json::from_slice(&bytes).map_err(|_| {
        AppError::Credentials("Grok Build login file is not valid JSON; run `grok login`".into())
    })?;

    let Some(entries) = parsed.as_object() else {
        return Err(AppError::Credentials(
            "Grok Build login file has an unexpected shape; run `grok login`".into(),
        ));
    };
    // Grok Build's unified sign-in can write a `cursor::session` login beside
    // the `https://auth.x.ai` one, and other tools can add their own. Only an
    // xAI login belongs in the Grok billing request: a foreign key is rejected
    // (HTTP 401) and would send an unrelated credential to the billing host.
    // Prefer xAI, keeping the first usable key as a fallback for files that
    // carry no xAI login.
    let mut fallback: Option<(String, Option<DateTime<Utc>>)> = None;
    for (scope, entry) in entries {
        let Some(key) = entry.get("key").and_then(Value::as_str) else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() {
            continue;
        }
        let login = (key.to_string(), login_expiry(entry, key));
        if is_xai_login(scope, entry) {
            return Ok(login);
        }
        if fallback.is_none() {
            fallback = Some(login);
        }
    }
    fallback.ok_or_else(|| {
        AppError::Credentials("Grok Build login file has no billing key; run `grok login`".into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn auth_file(contents: &[u8]) -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(contents).unwrap();
        file
    }

    #[tokio::test]
    async fn expired_oidc_login_skips_direct_billing_and_names_a_fix() {
        let file = auth_file(
            br#"{"issuer::client":{"auth_mode":"oidc","key":"test-key","expires_at":"2026-10-01T12:00:00Z"}}"#,
        );
        let mut server = mockito::Server::new_async().await;
        let billing = server
            .mock("GET", "/v1/billing?format=credits")
            .expect(0)
            .create_async()
            .await;
        let now = "2026-10-01T12:00:00Z".parse().unwrap();
        let error = fetch_billing_at(file.path(), &server.url(), now)
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            AppError::Credentials(message) if message == "Grok Build login expired; run `grok login`"
        ));
        billing.assert_async().await;
    }

    #[tokio::test]
    async fn billing_key_is_read_from_the_issuer_scoped_login_record() {
        let file = auth_file(
            br#"{"https://auth.x.ai::client-a":{"auth_mode":"oidc","key":"  secret-key  ","expires_at":"2026-10-01T12:00:00Z","user_id":"person@example.test"}}"#,
        );
        let mut server = mockito::Server::new_async().await;
        let m = server
            .mock("GET", "/v1/billing?format=credits")
            .match_header("X-XAI-Token-Auth", "xai-grok-cli")
            .match_header("Authorization", "Bearer secret-key")
            .with_body(r#"{"config":{"creditUsagePercent":10.0,"currentPeriod":{"type":"USAGE_PERIOD_TYPE_WEEKLY","end":"2026-09-05T18:45:31Z"}}}"#)
            .create_async()
            .await;
        let now = "2026-10-01T11:59:59Z".parse().unwrap();
        let response = fetch_billing_at(file.path(), &server.url(), now)
            .await
            .unwrap();
        m.assert_async().await;
        drop(response);
    }

    #[tokio::test]
    async fn the_xai_login_wins_over_a_cursor_session_in_the_same_file() {
        // Grok Build's unified sign-in writes `cursor::session` first (it sorts
        // before `https://auth.x.ai::…`), and that key was the one sent to the
        // billing host. The xAI record must win, whitespace trimmed.
        let file = auth_file(
            br#"{"cursor::session":{"auth_mode":"oidc","key":"cursor-key","expires_at":"2027-02-04T05:02:13Z"},"https://auth.x.ai::client-a":{"auth_mode":"oidc","key":"  xai-key  ","expires_at":"2026-10-01T12:00:00Z"}}"#,
        );
        let mut server = mockito::Server::new_async().await;
        let m = server
            .mock("GET", "/v1/billing?format=credits")
            .match_header("Authorization", "Bearer xai-key")
            .with_body(r#"{"config":{"creditUsagePercent":10.0,"currentPeriod":{"type":"USAGE_PERIOD_TYPE_WEEKLY","end":"2026-09-05T18:45:31Z"}}}"#)
            .create_async()
            .await;
        let now = "2026-10-01T11:59:59Z".parse().unwrap();
        let response = fetch_billing_at(file.path(), &server.url(), now)
            .await
            .unwrap();
        m.assert_async().await;
        drop(response);
    }

    #[test]
    fn a_file_without_an_xai_login_keeps_the_first_key_as_before() {
        let file = auth_file(
            br#"{"issuer::client":{"auth_mode":"oidc","key":"secret-key","expires_at":"2027-02-04T05:02:13Z"}}"#,
        );
        assert_eq!(read_billing_key(file.path()).unwrap(), "secret-key");
    }

    #[tokio::test]
    async fn an_http_error_becomes_an_in_band_http_error_without_the_key() {
        let file = auth_file(br#"{"issuer::client":{"key":"secret-key"}}"#);
        let mut server = mockito::Server::new_async().await;
        let m = server
            .mock("GET", "/v1/billing?format=credits")
            .with_status(401)
            .with_body(r#"{"error":"bad token"}"#)
            .create_async()
            .await;
        let error = fetch_billing_with(file.path(), &server.url())
            .await
            .unwrap_err();
        m.assert_async().await;
        let rendered = error.to_string();
        assert!(!rendered.contains("secret-key"));
    }

    #[test]
    fn missing_empty_or_malformed_logins_have_actionable_errors() {
        for contents in [
            &b"{}"[..],
            br#"{"issuer::client":{"key":""}}"#,
            br#"{"issuer::client":{"refresh_token":"x"}}"#,
            b"not json",
        ] {
            let file = auth_file(contents);
            let error = read_billing_key(file.path()).unwrap_err();
            assert!(matches!(error, AppError::Credentials(_)));
            assert!(error.to_string().contains("grok login"));
        }
    }

    #[test]
    fn missing_login_file_names_the_login_step_without_echoing_the_path() {
        let error = read_billing_key(Path::new("/nonexistent/auth.json")).unwrap_err();
        assert!(matches!(error, AppError::Credentials(_)));
        assert!(!error.to_string().contains("/nonexistent"));
    }

    #[tokio::test]
    async fn oversized_login_files_fail_closed() {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(&vec![b'a'; MAX_AUTH_FILE_BYTES as usize + 1])
            .unwrap();
        assert!(read_billing_key(file.path()).is_err());
    }

    #[tokio::test]
    async fn oversized_billing_bodies_are_refused() {
        let file = auth_file(br#"{"issuer::client":{"key":"secret-key"}}"#);
        let mut server = mockito::Server::new_async().await;
        let m = server
            .mock("GET", "/v1/billing?format=credits")
            .with_body("x".repeat(MAX_BODY_BYTES + 1))
            .create_async()
            .await;
        assert!(
            fetch_billing_with(file.path(), &server.url())
                .await
                .is_err()
        );
        m.assert_async().await;
    }
    /// The published host, pinned. (That neither module takes its host from
    /// the environment is asserted once for the whole vendor in `mod.rs`.)
    #[test]
    fn the_billing_host_is_the_published_one() {
        assert_eq!(DEFAULT_BASE_URL, "https://cli-chat-proxy.grok.com");
    }
}
