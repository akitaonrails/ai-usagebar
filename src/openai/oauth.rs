//! OAuth refresh — POST `https://auth.openai.com/oauth/token`.
//!
//! Mirrors codexbar's refresh flow and `openai/codex`'s `auth/manager.rs`.
//! Notable differences from the Anthropic flow:
//!   - URL is `auth.openai.com` (not `platform.claude.com`)
//!   - `client_id` is the Codex CLI's public OAuth client ID
//!   - The body must include `scope: "openid profile email"`
//!   - The response includes a fresh `id_token` too (we persist all three).

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};

pub const TOKEN_URL: &str = "https://auth.openai.com/oauth/token";
pub const CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
pub const SCOPE: &str = "openid profile email";
pub const REFRESH_BUFFER_SECS: i64 = 300;

#[derive(Debug, Serialize)]
struct RefreshRequest<'a> {
    client_id: &'a str,
    grant_type: &'a str,
    refresh_token: &'a str,
    scope: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct RefreshResponse {
    #[serde(deserialize_with = "crate::serde_helpers::de_nonempty_string")]
    pub access_token: String,
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::de_opt_nonempty_string"
    )]
    pub refresh_token: Option<String>,
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::de_opt_nonempty_string"
    )]
    pub id_token: Option<String>,
    #[serde(default, deserialize_with = "de_expires_in")]
    pub expires_in: Option<u64>,
}

fn de_expires_in<'de, D>(d: D) -> std::result::Result<Option<u64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = serde_json::Value::deserialize(d)?;
    match v {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::Number(n) => {
            const MAX_SAFE_EXPIRES_IN: u64 = (i64::MAX as u64) / 2;
            if let Some(value) = n.as_u64().filter(|value| *value <= MAX_SAFE_EXPIRES_IN) {
                Ok(Some(value))
            } else if let Some(value) = n.as_f64()
                && value.is_finite()
                && value.fract() == 0.0
                && (0.0..=MAX_SAFE_EXPIRES_IN as f64).contains(&value)
            {
                Ok(Some(value as u64))
            } else {
                Err(serde::de::Error::custom(
                    "expires_in must be a non-negative integer in range",
                ))
            }
        }
        _ => Err(serde::de::Error::custom(
            "expires_in must be a number or null",
        )),
    }
}

pub async fn refresh(
    client: &reqwest::Client,
    endpoint: &str,
    refresh_token: &str,
) -> Result<RefreshResponse> {
    let req = RefreshRequest {
        client_id: CLIENT_ID,
        grant_type: "refresh_token",
        refresh_token,
        scope: SCOPE,
    };

    let resp = client
        .post(endpoint)
        .header("Content-Type", "application/json")
        .json(&req)
        .send()
        .await?;

    let status = resp.status();
    if !status.is_success() {
        // Read the error body best-effort after checking status so an oversized
        // or truncated body never hides a 429/5xx behind a body-read error.
        let msg = crate::vendor::read_body_capped(resp, crate::vendor::MAX_BODY_BYTES)
            .await
            .ok()
            .and_then(|bytes| {
                let body = String::from_utf8_lossy(&bytes);
                crate::anthropic::oauth::parse_error_body(&body)
            })
            .unwrap_or_else(|| "Refresh failed".into());
        return Err(AppError::Http {
            status: status.as_u16(),
            body: msg,
        });
    }
    let body = crate::vendor::read_body_capped(resp, crate::vendor::MAX_BODY_BYTES).await?;
    let body = String::from_utf8_lossy(&body).into_owned();
    serde_json::from_str(&body).map_err(|e| AppError::Schema(format!("openai token response: {e}")))
}

pub fn needs_refresh(expires_at_secs: i64, now_secs: i64) -> bool {
    expires_at_secs < now_secs + REFRESH_BUFFER_SECS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_refresh_threshold() {
        let now = 1_000_000;
        assert!(needs_refresh(now + 100, now));
        assert!(!needs_refresh(now + 1000, now));
    }

    #[test]
    fn malformed_optional_expires_in_is_not_treated_as_absent() {
        for value in [
            "3600.5",
            "-1",
            "1e300",
            "18446744073709551615",
            "true",
            r#""3600""#,
        ] {
            let body = format!(r#"{{"access_token":"new","expires_in":{value}}}"#);
            assert!(
                serde_json::from_str::<RefreshResponse>(&body).is_err(),
                "{body}"
            );
        }
        let response: RefreshResponse =
            serde_json::from_str(r#"{"access_token":"new","expires_in":null}"#).unwrap();
        assert_eq!(response.expires_in, None);
    }

    #[test]
    fn empty_refresh_tokens_are_schema_drift_not_credentials_to_persist() {
        for body in [
            r#"{"access_token":""}"#,
            r#"{"access_token":"new","refresh_token":"   "}"#,
            r#"{"access_token":"new","id_token":""}"#,
        ] {
            assert!(
                serde_json::from_str::<RefreshResponse>(body).is_err(),
                "{body}"
            );
        }
    }

    #[tokio::test]
    async fn refresh_success_parses_three_tokens() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("POST", "/oauth/token")
            .with_status(200)
            .with_body(
                r#"{"access_token":"new-at","refresh_token":"new-rt","id_token":"new-id","expires_in":3600}"#,
            )
            .create_async()
            .await;
        let client = reqwest::Client::new();
        let r = refresh(&client, &format!("{}/oauth/token", server.url()), "old")
            .await
            .unwrap();
        assert_eq!(r.access_token, "new-at");
        assert_eq!(r.refresh_token.as_deref(), Some("new-rt"));
        assert_eq!(r.id_token.as_deref(), Some("new-id"));
        assert_eq!(r.expires_in, Some(3600));
    }

    #[tokio::test]
    async fn malformed_success_does_not_echo_tokens_in_the_error() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("POST", "/oauth/token")
            .with_status(200)
            .with_body(
                r#"{"access_token":"sensitive-access-token","refresh_token":"sensitive-refresh-token","id_token":"sensitive-id-token","expires_in":"sensitive-schema-value"}"#,
            )
            .create_async()
            .await;

        let client = reqwest::Client::new();
        let error = refresh(&client, &format!("{}/oauth/token", server.url()), "old")
            .await
            .unwrap_err()
            .to_string();

        assert!(error.contains("openai token response"));
        assert!(!error.contains("sensitive-access-token"));
        assert!(!error.contains("sensitive-refresh-token"));
        assert!(!error.contains("sensitive-id-token"));
        assert!(!error.contains("sensitive-schema-value"));
    }

    #[tokio::test]
    async fn refresh_400_returns_http_with_description() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("POST", "/oauth/token")
            .with_status(400)
            .with_body(r#"{"error":"invalid_grant","error_description":"Refresh expired"}"#)
            .create_async()
            .await;
        let client = reqwest::Client::new();
        let err = refresh(&client, &format!("{}/oauth/token", server.url()), "x")
            .await
            .unwrap_err();
        match err {
            AppError::Http { status, body } => {
                assert_eq!(status, 400);
                assert_eq!(body, "Refresh expired");
            }
            other => panic!("expected Http error, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn refresh_429_with_unreadable_error_body_keeps_http_status() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let respond = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut req = Vec::new();
            let mut buf = [0u8; 256];
            let mut body_len = 0usize;
            let mut head_end = None;
            loop {
                let n = socket.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                req.extend_from_slice(&buf[..n]);
                if head_end.is_none()
                    && let Some(pos) = req.windows(4).position(|w| w == b"\r\n\r\n")
                {
                    head_end = Some(pos + 4);
                    let headers = String::from_utf8_lossy(&req[..pos]);
                    body_len = headers
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.trim()
                                .eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse::<usize>().ok())
                                .flatten()
                        })
                        .unwrap_or(0);
                }
                if let Some(end) = head_end
                    && req.len() >= end + body_len
                {
                    break;
                }
            }
            let head = "HTTP/1.1 429 Too Many Requests\r\n";
            let len = crate::vendor::MAX_BODY_BYTES + 1;
            let reply = format!("{head}Content-Length: {len}\r\nConnection: close\r\n\r\n");
            socket.write_all(reply.as_bytes()).await.unwrap();
            socket.flush().await.unwrap();
            let _ = socket.shutdown().await;
        });

        let client = reqwest::Client::new();
        let err = refresh(&client, &format!("http://{addr}/oauth/token"), "x")
            .await
            .unwrap_err();
        respond.await.unwrap();
        match err {
            AppError::Http { status, body } => {
                assert_eq!(status, 429);
                assert_eq!(body, "Refresh failed");
            }
            other => panic!("expected Http error, got {other:?}"),
        }
    }
}
