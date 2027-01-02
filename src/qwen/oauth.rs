use crate::{
    cache,
    error::{AppError, Result, is_refresh_rejection},
    vendor::{MAX_BODY_BYTES, read_body_capped},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::Path;

const AUTH: &str = "https://auth.qwen.ai";
fn login_error() -> AppError {
    AppError::Credentials("Qwen Code login is missing or invalid; sign in with `qwen`".into())
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Credentials {
    #[serde(skip_serializing_if = "Option::is_none")]
    revision: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    base_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    client_id: Option<String>,
    pub tokens: Tokens,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    models: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model_metadata: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Deserialize, Serialize)]
pub struct Tokens {
    #[serde(default)]
    pub access_token: String,
    refresh_token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    token_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scope: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_in: Option<i64>,
    #[serde(rename = "expiresAt", default)]
    expires_at: i64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Deserialize)]
pub struct Grant {
    access_token: String,
    refresh_token: String,
    expires_in: i64,
    token_type: Option<String>,
    scope: Option<String>,
}

impl Credentials {
    pub fn read(path: &Path) -> Result<Self> {
        let c: Self = serde_json::from_slice(&std::fs::read(path).map_err(|_| login_error())?)
            .map_err(|_| login_error())?;
        if c.tokens.refresh_token.trim().is_empty() {
            return Err(login_error());
        }
        c.token_endpoint()?;
        Ok(c)
    }
    fn client_id(&self) -> &str {
        self.client_id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .unwrap_or("qwen-code-cli")
    }
    fn token_endpoint(&self) -> Result<&'static str> {
        match self.base_url.as_deref() {
            None | Some(AUTH) | Some("https://auth.qwen.ai/") => {
                Ok("https://auth.qwen.ai/api/oauth/token")
            }
            _ => Err(AppError::Credentials(
                "invalid Qwen OAuth baseUrl; sign in with `qwen`".into(),
            )),
        }
    }
    pub fn fingerprint(&self) -> String {
        let id = self
            .revision
            .as_ref()
            .map(Value::to_string)
            .unwrap_or_else(|| format!("{AUTH}|{}", self.client_id()));
        cache::fingerprint_of(&id)
    }
    pub fn fresh(&self, ms: i64) -> bool {
        !self.tokens.access_token.trim().is_empty()
            && self.tokens.expires_at > ms.saturating_add(60_000)
    }
    pub async fn refresh(&self, client: &reqwest::Client, endpoint: Option<&str>) -> Result<Grant> {
        let response = client
            .post(endpoint.unwrap_or(self.token_endpoint()?))
            .header("Accept", "application/json")
            .header("User-Agent", "node")
            .form(&[
                ("grant_type", "refresh_token"),
                ("client_id", self.client_id()),
                ("refresh_token", &self.tokens.refresh_token),
            ])
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            if is_refresh_rejection(status.as_u16()) {
                return Err(login_error());
            }
            return Err(AppError::Http {
                status: status.as_u16(),
                body: "Qwen token refresh failed".into(),
            });
        }
        let bytes = read_body_capped(response, MAX_BODY_BYTES).await?;
        let invalid = || AppError::Schema("invalid Qwen refresh response".into());
        let grant: Grant = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if grant.access_token.trim().is_empty()
            || grant.refresh_token.trim().is_empty()
            || grant.expires_in <= 0
            || grant.expires_in.checked_mul(1000).is_none()
        {
            return Err(invalid());
        }
        Ok(grant)
    }
    pub fn apply_refresh(&mut self, grant: Grant, ms: i64) -> Result<()> {
        self.tokens.expires_at = grant
            .expires_in
            .checked_mul(1000)
            .and_then(|ttl| ms.checked_add(ttl))
            .ok_or_else(|| AppError::Schema("invalid Qwen token expiry".into()))?;
        self.tokens.access_token = grant.access_token;
        self.tokens.refresh_token = grant.refresh_token;
        self.tokens.expires_in = Some(grant.expires_in);
        if let Some(scope) = grant.scope {
            self.tokens.scope = Some(scope);
        }
        if let Some(token_type) = grant.token_type {
            self.tokens.token_type = Some(token_type);
        }
        Ok(())
    }
    pub fn write_to(&self, path: &Path) -> Result<()> {
        cache::atomic_write(path, &serde_json::to_vec(self)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_cli_logins_at_the_exact_auth_origin_are_accepted() {
        let td = tempfile::tempdir().unwrap();
        let path = super::super::credentials_path_in(&Default::default(), td.path());
        assert_eq!(path, td.path().join(".qwen/subscription_credentials.json"));
        assert!(Credentials::read(&path).is_err());
        std::fs::create_dir(path.parent().unwrap()).unwrap();
        for invalid in ["not json", "{}", r#"{"tokens":{"refresh_token":" "}}"#] {
            std::fs::write(&path, invalid).unwrap();
            assert!(Credentials::read(&path).is_err());
        }
        for base in [
            "http://auth.qwen.ai",
            "https://auth.qwen.ai.evil",
            "https://a@auth.qwen.ai",
            "https://auth.qwen.ai/path",
            "https://auth.qwen.ai?x",
            "https://auth.qwen.ai/#x",
        ] {
            std::fs::write(
                &path,
                serde_json::json!({"baseUrl":base,"tokens":{"refresh_token":"secret"}}).to_string(),
            )
            .unwrap();
            assert!(Credentials::read(&path).is_err());
        }
        std::fs::write(
            &path,
            r#"{"tokens":{"refresh_token":"ok","access_token":" "}}"#,
        )
        .unwrap();
        let c = Credentials::read(&path).unwrap();
        assert!(!c.fresh(0));
        assert_eq!(c.client_id(), "qwen-code-cli");
    }

    #[tokio::test]
    async fn refresh_errors_hide_upstream_details_and_keep_retry_status() {
        let c: Credentials =
            serde_json::from_value(serde_json::json!({"tokens":{"refresh_token":"rr"}})).unwrap();
        let mut server = mockito::Server::new_async().await;
        let client = reqwest::Client::new();
        let url = server.url() + "/token";
        for (code, body) in [
            (400, "account-secret"),
            (429, "account-secret"),
            (503, "account-secret"),
            (
                200,
                r#"{"access_token":" ","refresh_token":"r","expires_in":900}"#,
            ),
            (
                200,
                r#"{"access_token":"a","refresh_token":"","expires_in":900}"#,
            ),
            (
                200,
                r#"{"access_token":"a","refresh_token":"r","expires_in":0}"#,
            ),
            (
                200,
                r#"{"access_token":"a","refresh_token":"r","expires_in":9223372036854775807}"#,
            ),
        ] {
            let mock = server
                .mock("POST", "/token")
                .with_status(code)
                .with_body(body)
                .create_async()
                .await;
            let err = c.refresh(&client, Some(&url)).await.err().unwrap();
            mock.remove_async().await;
            assert!(!err.to_string().contains("account-secret"));
            match code {
                400 => assert!(matches!(err, AppError::Credentials(_))),
                200 => assert!(matches!(err, AppError::Schema(_))),
                _ => assert!(matches!(err,AppError::Http{status,..} if usize::from(status)==code)),
            }
        }
    }
}
