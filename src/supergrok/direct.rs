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
    let key = read_billing_key_at(auth_path, now)?;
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
    let bytes = crate::vendor::read_body_preserving_status(resp).await?;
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
    if !status.is_success() {
        return Ok(None);
    }
    let bytes = read_body_capped(resp, MAX_BODY_BYTES).await?;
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
/// All three authenticated requests share the first-party and expiry checks.
pub(crate) fn read_billing_key(auth_path: &Path) -> Result<String> {
    read_billing_key_at(auth_path, Utc::now())
}

const XAI_ISSUER: &str = "https://auth.x.ai";
// Older Grok Build versions documented this exact auth.json key for the proxy.
const LEGACY_SCOPE: &str = "https://accounts.x.ai/sign-in";

/// Whether `auth.json` records a Grok Build 2.x unified `cursor::session` key.
pub(crate) fn has_unified_session(auth_path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(auth_path) else {
        return false;
    };
    if !metadata.is_file() || metadata.len() > MAX_AUTH_FILE_BYTES {
        return false;
    }
    let Ok(bytes) = std::fs::read(auth_path) else {
        return false;
    };
    let Ok(parsed) = serde_json::from_slice::<Value>(&bytes) else {
        return false;
    };
    parsed
        .get("cursor::session")
        .and_then(|entry| entry.get("key"))
        .and_then(Value::as_str)
        .is_some_and(|key| !key.trim().is_empty())
}

fn xai_scope_priority(scope: &str, entry: &Value) -> Option<u8> {
    if entry
        .get("oidc_issuer")
        .is_some_and(|issuer| !issuer.is_null() && issuer.as_str() != Some(XAI_ISSUER))
    {
        return None;
    }
    if scope
        .split_once("::")
        .is_some_and(|(issuer, client)| issuer == XAI_ISSUER && !client.is_empty())
    {
        Some(1)
    } else if scope == LEGACY_SCOPE {
        Some(0)
    } else {
        None
    }
}

/// Respect the recorded expiry for either login format. OIDC records can
/// also provide the expiry in the access token's own `exp` claim.
fn login_expiry(entry: &Value, key: &str) -> Option<DateTime<Utc>> {
    let saved = entry["expires_at"]
        .as_str()
        .and_then(|s| s.parse::<DateTime<Utc>>().ok());
    let token = (|| {
        if entry["auth_mode"].as_str() != Some("oidc") {
            return None;
        }
        let exp = crate::jwt::claims(key)?.get("exp")?.as_i64()?;
        DateTime::from_timestamp(exp, 0)
    })();
    saved.into_iter().chain(token).min()
}

fn read_billing_key_at(auth_path: &Path, now: DateTime<Utc>) -> Result<String> {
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
    let mut best = None;
    let mut expired = false;
    for (scope, entry) in entries {
        let Some(priority) = xai_scope_priority(scope, entry) else {
            continue;
        };
        let Some(key) = entry.get("key").and_then(Value::as_str) else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() {
            continue;
        }
        let expiry = login_expiry(entry, key);
        if expiry.is_some_and(|expiry| expiry <= now) {
            expired = true;
            continue;
        }
        let rank = (priority, expiry);
        if best.is_none_or(|(current, _)| rank > current) {
            best = Some((rank, key));
        }
    }
    best.map(|(_, key)| key.to_owned()).ok_or_else(|| {
        let message = if expired {
            "Grok Build login expired; run `grok login`"
        } else {
            "No first-party Grok Build billing login found; run `grok login`"
        };
        AppError::Credentials(message.into())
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
            br#"{"https://auth.x.ai::client":{"auth_mode":"oidc","key":"test-key","expires_at":"2026-10-01T12:00:00Z"}}"#,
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
    fn the_documented_legacy_login_remains_supported() {
        let file = auth_file(br#"{"https://accounts.x.ai/sign-in":{"key":"legacy-key"}}"#);
        assert_eq!(read_billing_key(file.path()).unwrap(), "legacy-key");
    }

    #[test]
    fn the_documented_legacy_login_honors_a_saved_expiry() {
        let file = auth_file(
            br#"{"https://accounts.x.ai/sign-in":{"key":"legacy-key","expires_at":"2026-10-01T12:00:00Z"}}"#,
        );
        let now = "2026-10-01T12:00:00Z".parse().unwrap();
        assert!(matches!(
            read_billing_key_at(file.path(), now),
            Err(AppError::Credentials(message)) if message.contains("login expired")
        ));
    }

    #[test]
    fn does_not_select_missing_foreign_or_conflicting_issuer_records() {
        let now = "2026-10-01T12:00:00Z".parse().unwrap();
        for auth in [
            &br#"{"cursor::session":{"key":"not-a-grok-login"}}"#[..],
            br#"{"issuer::client":{"key":"unrecognized-login"}}"#,
            br#"{"https://auth.x.ai::client":{"oidc_issuer":"https://login.example.test","key":"different-issuer"}}"#,
            br#"{"cursor::session":{"oidc_issuer":"https://auth.x.ai","key":"conflicting-login"}}"#,
        ] {
            let file = auth_file(auth);
            assert!(matches!(
                read_billing_key_at(file.path(), now),
                Err(AppError::Credentials(_))
            ));
        }
    }

    #[test]
    fn a_current_first_party_login_wins_over_an_expired_one() {
        let file = auth_file(
            br#"{"https://auth.x.ai::a":{"auth_mode":"oidc","key":"old-login","expires_at":"2026-09-01T12:00:00Z"},"https://auth.x.ai::b":{"auth_mode":"oidc","key":"current-login","expires_at":"2026-11-01T12:00:00Z"}}"#,
        );
        let now = "2026-10-01T12:00:00Z".parse().unwrap();
        assert_eq!(
            read_billing_key_at(file.path(), now).unwrap(),
            "current-login"
        );
    }

    #[tokio::test]
    async fn an_http_error_becomes_an_in_band_http_error_without_the_key() {
        let file = auth_file(br#"{"https://auth.x.ai::client":{"key":"secret-key"}}"#);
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
        let file = auth_file(br#"{"https://auth.x.ai::client":{"key":"secret-key"}}"#);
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
