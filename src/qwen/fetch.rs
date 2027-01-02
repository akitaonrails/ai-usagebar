use super::{lock, oauth::Credentials, types};
use crate::{
    cache::{Cache, acquire_lock_async},
    config::QwenConfig,
    error::{AppError, Result},
    outcome::{self, Outcome},
    usage::QwenSnapshot,
    vendor::{MAX_BODY_BYTES, read_body_capped},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::LazyLock, time::Duration};

static CLIENT: LazyLock<Option<reqwest::Client>> = LazyLock::new(|| {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("node")
        .timeout(Duration::from_secs(15))
        .build()
        .ok()
});
pub struct Endpoints<'a> {
    pub usage: &'a str,
    pub token: Option<&'a str>,
}
pub type FetchOutcome = Outcome<QwenSnapshot>;
#[derive(Deserialize, Serialize)]
struct Cached {
    account: String,
    snapshot: QwenSnapshot,
}

pub async fn fetch_snapshot(
    cfg: &QwenConfig,
    cache: &Cache,
    cache_ttl: Duration,
) -> Result<FetchOutcome> {
    let client = CLIENT
        .as_ref()
        .ok_or_else(|| AppError::Transport("could not initialize Qwen client".into()))?;
    fetch_snapshot_at(
        client,
        &super::credentials_path(cfg)?,
        cache,
        &Endpoints {
            usage: "https://api.qwen.ai/api/v1/usage",
            token: None,
        },
        cache_ttl,
        Utc::now(),
    )
    .await
}
pub async fn fetch_snapshot_at(
    client: &reqwest::Client,
    path: &Path,
    cache: &Cache,
    endpoints: &Endpoints<'_>,
    cache_ttl: Duration,
    now: DateTime<Utc>,
) -> Result<FetchOutcome> {
    cache.ensure_dir()?;
    let _lock = acquire_lock_async(&cache.lock_path(), Duration::from_secs(20)).await?;
    let mut credentials = Credentials::read(path)?;
    let account = credentials.fingerprint();
    let parse = |bytes: &[u8]| {
        let c: Cached = serde_json::from_slice(bytes)?;
        if c.account != account {
            return Err(AppError::Schema("Qwen account changed".into()));
        }
        Ok(c.snapshot)
    };
    if let Some(hit) = outcome::fresh_cached_with_backoff(cache, cache_ttl, |b, _| parse(b))? {
        return Ok(hit);
    }
    let ms = now.timestamp_millis();
    let result = async {
        if !credentials.fresh(ms) {
            credentials = resolve(client, path, endpoints, ms, None).await?;
        }
        let mut result = usage(client, endpoints, &credentials.tokens.access_token).await;
        if matches!(result, Err(AppError::Http { status: 401, .. })) {
            credentials = resolve(
                client,
                path,
                endpoints,
                ms,
                Some(&credentials.tokens.access_token),
            )
            .await?;
            result = usage(client, endpoints, &credentials.tokens.access_token).await;
        }
        result
    }
    .await;
    match result {
        Ok(snapshot) => {
            cache
                .clone()
                .redacting(&credentials.tokens.access_token)
                .write_payload(&serde_json::to_vec(&Cached {
                    account: credentials.fingerprint(),
                    snapshot: snapshot.clone(),
                })?)?;
            Ok(Outcome::fresh(snapshot))
        }
        Err(error) => {
            let last = if error.is_transient() {
                None
            } else {
                let code = match &error {
                    AppError::Http { status, .. } => *status,
                    _ => 0,
                };
                cache.mark_stale();
                Some(cache.write_last_error(code, &error.to_string()))
            };
            let current = Credentials::read(path).ok().map(|c| c.fingerprint());
            outcome::fallback(cache, last, error, |b| {
                if current.as_ref() == Some(&account) {
                    parse(b)
                } else {
                    Err(AppError::Schema("Qwen account changed".into()))
                }
            })
        }
    }
}
async fn resolve(
    client: &reqwest::Client,
    path: &Path,
    endpoints: &Endpoints<'_>,
    ms: i64,
    rejected: Option<&str>,
) -> Result<Credentials> {
    let _lock = lock::acquire(path).await?;
    let mut credentials = Credentials::read(path)?;
    if !credentials.fresh(ms) || rejected == Some(&credentials.tokens.access_token) {
        let grant = credentials.refresh(client, endpoints.token).await?;
        credentials.apply_refresh(grant, ms)?;
        credentials.write_to(path).map_err(|_| {
            AppError::Credentials(
                "Qwen refreshed the token but could not save it; sign in again with `qwen`".into(),
            )
        })?;
    }
    Ok(credentials)
}
async fn usage(
    client: &reqwest::Client,
    endpoints: &Endpoints<'_>,
    bearer: &str,
) -> Result<QwenSnapshot> {
    let response = client
        .get(endpoints.usage)
        .bearer_auth(bearer)
        .header("Accept", "application/json")
        .header("User-Agent", "node")
        .send()
        .await?;
    let status = response.status();
    if !status.is_success() {
        return Err(AppError::Http {
            status: status.as_u16(),
            body: "Qwen subscription usage request failed".into(),
        });
    }
    let bytes = read_body_capped(response, MAX_BODY_BYTES).await?;
    types::parse(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mockito::Server;
    use serde_json::{Value, json};
    use std::{fs, path::PathBuf};
    struct Fixture {
        _dir: tempfile::TempDir,
        path: PathBuf,
        cache: Cache,
        usage: String,
        token: String,
        now: DateTime<Utc>,
    }
    impl Fixture {
        fn new(server: &Server) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("credentials.json");
            let cache = Cache::at(dir.path().join("cache"));
            let f = Self {
                _dir: dir,
                path,
                cache,
                usage: format!("{}/usage", server.url()),
                token: format!("{}/token", server.url()),
                now: DateTime::from_timestamp(100, 0).unwrap(),
            };
            f.login("original", 1, 900_000);
            f
        }
        fn login(&self, access: &str, revision: i64, expires: i64) {
            fs::write(&self.path,json!({"revision":revision,"models":["m"],"modelMetadata":{"m":1},"other":42,"clientId":"client","baseUrl":"https://auth.qwen.ai/","tokens":{"access_token":access,"refresh_token":"rr","expiresAt":expires,"future":true}}).to_string()).unwrap()
        }
        async fn fetch(&self, ttl: Duration) -> Result<FetchOutcome> {
            fetch_snapshot_at(
                CLIENT.as_ref().unwrap(),
                &self.path,
                &self.cache,
                &Endpoints {
                    usage: &self.usage,
                    token: Some(&self.token),
                },
                ttl,
                self.now,
            )
            .await
        }
    }
    const GRANT: &str =
        r#"{"access_token":"rotated","refresh_token":"rotated-refresh","expires_in":900}"#;
    #[tokio::test]
    async fn cache_validates_revision_and_respects_backoff() {
        let mut server = Server::new_async().await;
        let f = Fixture::new(&server);
        let live = server
            .mock("GET", "/usage")
            .match_header("user-agent", "node")
            .with_body(r#"{"remainingPercent":12}"#)
            .expect(1)
            .create_async()
            .await;
        assert_eq!(
            f.fetch(Duration::MAX).await.unwrap().snapshot.used_pct,
            Some(88)
        );
        assert!(!f.fetch(Duration::MAX).await.unwrap().off_the_wire());
        live.assert_async().await;
        live.remove_async().await;
        let limited = server
            .mock("GET", "/usage")
            .with_status(429)
            .with_body("private upstream body")
            .expect(1)
            .create_async()
            .await;
        for ttl in [Duration::ZERO, Duration::from_secs(60)] {
            let out = f.fetch(ttl).await.unwrap();
            assert!(out.stale);
            assert_eq!(out.last_error.unwrap().0, 429);
        }
        f.login("other", 2, 900_000);
        assert!(matches!(
            f.fetch(Duration::MAX).await,
            Err(AppError::Http { status: 429, .. })
        ));
        limited.assert_async().await;
        limited.remove_async().await;
        f.cache.clear_backoff();
        let other = server
            .mock("GET", "/usage")
            .match_header("authorization", "Bearer other")
            .with_body(r#"{"remainingPercent":90}"#)
            .create_async()
            .await;
        assert_eq!(
            f.fetch(Duration::MAX).await.unwrap().snapshot.used_pct,
            Some(10)
        );
        other.assert_async().await;
    }
    #[tokio::test]
    async fn proactive_and_unauthorized_refresh_preserve_cli_document() {
        for expired in [true, false] {
            let mut server = Server::new_async().await;
            let f = Fixture::new(&server);
            if expired {
                f.login("original", 1, 160_000);
            }
            let rejected = server
                .mock("GET", "/usage")
                .match_header("authorization", "Bearer original")
                .with_status(401)
                .expect(usize::from(!expired))
                .create_async()
                .await;
            let lock_path = lock::lock_dir_for(&f.path);
            let grant = server
                .mock("POST", "/token")
                .match_header("user-agent", "node")
                .match_header("accept", "application/json")
                .match_header("content-type", "application/x-www-form-urlencoded")
                .match_body("grant_type=refresh_token&client_id=client&refresh_token=rr")
                .with_chunked_body(move |w| {
                    assert_eq!(fs::read_dir(&lock_path)?.count(), 0);
                    w.write_all(GRANT.as_bytes())
                })
                .expect(1)
                .create_async()
                .await;
            let quota = server
                .mock("GET", "/usage")
                .match_header("authorization", "Bearer rotated")
                .with_body(r#"{"status":"ACTIVE"}"#)
                .create_async()
                .await;
            f.fetch(Duration::ZERO).await.unwrap();
            grant.assert_async().await;
            quota.assert_async().await;
            rejected.assert_async().await;
            let doc: Value = serde_json::from_slice(&fs::read(&f.path).unwrap()).unwrap();
            assert_eq!(doc["tokens"]["expiresAt"], 1_000_000);
            assert_eq!(doc["tokens"]["refresh_token"], "rotated-refresh");
            assert_eq!(doc["tokens"]["future"], true);
            assert_eq!(doc["modelMetadata"]["m"], 1);
            assert_eq!(doc["other"], 42);
            assert_eq!(doc["models"], json!(["m"]));
            assert_eq!(doc["revision"], 1);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(
                    fs::metadata(&f.path).unwrap().permissions().mode() & 0o777,
                    0o600
                );
            }
            assert!(
                !String::from_utf8(f.cache.maybe_payload().unwrap().unwrap())
                    .unwrap()
                    .contains("rotated")
            );
        }
    }
    #[tokio::test]
    async fn reread_reuses_peer_rotation_before_expiry_and_after_401() {
        for expired in [true, false] {
            let mut server = Server::new_async().await;
            let f = Fixture::new(&server);
            if expired {
                f.login("original", 1, 100_000);
            }
            let rejected = server
                .mock("GET", "/usage")
                .match_header("authorization", "Bearer original")
                .with_status(401)
                .expect(usize::from(!expired))
                .create_async()
                .await;
            let no_refresh = server.mock("POST", "/token").expect(0).create_async().await;
            let _quota = server
                .mock("GET", "/usage")
                .match_header("authorization", "Bearer peer")
                .with_body(r#"{"status":"ACTIVE"}"#)
                .create_async()
                .await;
            let lock = lock::acquire(&f.path).await.unwrap();
            let peer = async {
                tokio::time::sleep(Duration::from_millis(50)).await;
                f.login("peer", 1, 999_999);
                drop(lock);
            };
            let (out, _) = tokio::join!(f.fetch(Duration::ZERO), peer);
            out.unwrap();
            rejected.assert_async().await;
            no_refresh.assert_async().await;
        }
    }
    #[tokio::test]
    async fn failed_save_after_rotation_names_the_login_remedy() {
        let mut server = Server::new_async().await;
        let f = Fixture::new(&server);
        f.login("expired", 1, 0);
        let path = f.path.clone();
        let _grant = server
            .mock("POST", "/token")
            .with_chunked_body(move |w| {
                fs::remove_file(&path)?;
                fs::create_dir(&path)?;
                w.write_all(GRANT.as_bytes())
            })
            .create_async()
            .await;
        let err = f.fetch(Duration::ZERO).await.unwrap_err();
        assert!(
            matches!(&err,AppError::Credentials(message) if message.contains("save") && message.contains("`qwen`"))
        );
    }

    #[tokio::test]
    async fn rejects_redirects_and_redacts_waf_pages() {
        let mut server = Server::new_async().await;
        let mut foreign = Server::new_async().await;
        let f = Fixture::new(&server);
        for url in [foreign.url(), server.url()] {
            let target = if url == foreign.url() {
                &mut foreign
            } else {
                &mut server
            };
            let follow = target
                .mock("GET", "/forward")
                .expect(0)
                .create_async()
                .await;
            let url = format!("{url}/forward");
            let redirect = server
                .mock("GET", "/usage")
                .with_status(307)
                .with_header("location", &url)
                .create_async()
                .await;
            assert!(matches!(
                f.fetch(Duration::ZERO).await,
                Err(AppError::Http { status: 307, .. })
            ));
            follow.assert_async().await;
            redirect.remove_async().await;
        }
        let success = server
            .mock("GET", "/usage")
            .with_body(r#"{"memberType":"plus"}"#)
            .create_async()
            .await;
        f.fetch(Duration::ZERO).await.unwrap();
        success.remove_async().await;
        let _waf = server
            .mock("GET", "/usage")
            .with_body("<html>private</html>")
            .create_async()
            .await;
        let out = f.fetch(Duration::ZERO).await.unwrap();
        assert!(out.stale);
        assert!(!out.last_error.unwrap().1.contains("private"));
    }
}
