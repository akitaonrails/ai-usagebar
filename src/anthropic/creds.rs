//! Read and write `~/.claude/.credentials.json` — the OAuth state the Claude
//! CLI maintains. Mirrors claudebar:330-333 (read) and claudebar:447-452 (write).
//!
//! On macOS the file often doesn't exist: recent Claude Code builds keep the
//! same JSON in the login Keychain instead. For the *default* location we fall
//! back to [`keychain`] when the file is missing or clearly unusable (#15);
//! explicit paths (`--creds-path`, config, named accounts) are read strictly.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::cache::atomic_write;
use crate::error::{AppError, Result};

use super::cli_account;
#[cfg(target_os = "macos")]
use super::keychain;

/// Disk shape (matches claudebar's jq paths).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CredentialsFile {
    #[serde(rename = "claudeAiOauth")]
    pub claude_ai_oauth: OauthCreds,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OauthCreds {
    #[serde(rename = "accessToken")]
    pub access_token: String,
    #[serde(rename = "refreshToken")]
    pub refresh_token: String,
    /// Unix epoch in **milliseconds** (claudebar:445 multiplies seconds × 1000).
    /// May arrive as a float in the wild — claudebar truncates with `%%.*`,
    /// so we accept both.
    #[serde(rename = "expiresAt", deserialize_with = "de_ms_epoch")]
    pub expires_at_ms: i64,
    #[serde(
        rename = "subscriptionType",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub subscription_type: String,
    #[serde(
        rename = "rateLimitTier",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub rate_limit_tier: String,
    /// The login the tokens were issued to. Older logins record neither id.
    /// Only compared, to tell whether a profile is of this login (see
    /// [`CredsTarget::current_plan_label`]).
    #[serde(
        rename = "accountUuid",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub account_uuid: Option<String>,
    #[serde(
        rename = "organizationUuid",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub organization_uuid: Option<String>,
    /// Optional `scopes` array — preserved through round-trips so we don't
    /// drop information when we write back after a refresh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scopes: Option<serde_json::Value>,
}

fn de_ms_epoch<'de, D>(d: D) -> std::result::Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    // Accept int or float — float values like 5000.0 are truncated.
    let v = serde_json::Value::deserialize(d)?;
    match v {
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(i)
            } else if let Some(f) = n.as_f64() {
                Ok(f as i64)
            } else {
                Err(serde::de::Error::custom("expiresAt not numeric"))
            }
        }
        _ => Err(serde::de::Error::custom("expiresAt must be a number")),
    }
}

/// The plan label of Anthropic's top consumer tier, formerly Max 20x. The
/// usage conversion keys on it too: Ultra is the plan whose verified accounts
/// have no five-hour limit (see `UsageResponse::into_snapshot`).
pub const ULTRA: &str = "Ultra";

impl OauthCreds {
    /// Plan label under Anthropic's current names: "Pro", "Max", "Ultra", from
    /// the ids stored with the tokens. Those can be of an earlier plan;
    /// [`CredsTarget::current_plan_label`] is the one to show.
    ///
    /// Anthropic renamed both Max tiers in October 2026: Max 20x is now Ultra
    /// and Max 5x is just Max. The credentials still carry the old ids
    /// (`subscriptionType: "max"` with `rateLimitTier:
    /// "default_claude_max_20x"` or `"default_claude_max_5x"`), so the tier is
    /// what tells Ultra apart. claudebar's `"${sub_type^} [5x|20x]"`
    /// (claudebar:547-550) would still print the retired "Max 20x".
    pub fn plan_label(&self) -> String {
        // Both halves matter: the label now decides whether a missing
        // `five_hour` means "no limit" or "idle at 0%", so claim Ultra only
        // for the subscription Anthropic documented it for, not for any
        // future tier id that happens to carry the same multiplier.
        if self.subscription_type.eq_ignore_ascii_case("max")
            && self.rate_limit_tier.contains("20x")
        {
            return ULTRA.into();
        }
        let name = crate::format::capitalize(&self.subscription_type);
        if name.is_empty() {
            "Unknown".into()
        } else {
            name
        }
    }

    pub fn expires_at_secs(&self) -> i64 {
        self.expires_at_ms / 1000
    }
}

/// Default location: `~/.claude/.credentials.json` (Unix/macOS) or
/// `%USERPROFILE%\.claude\.credentials.json` (Windows).
///
/// Home is resolved through [`crate::cache::home_dir`] so every platform's
/// convention is honored in one place.
pub fn default_path() -> Result<PathBuf> {
    Ok(crate::cache::home_dir()?
        .join(".claude")
        .join(".credentials.json"))
}

/// Strict file read: no Keychain fallback, ever. Explicit paths (`--creds-path`,
/// config `credentials_path`, named accounts) go through here so a missing or
/// broken file fails loudly instead of silently reading a *different* account's
/// credentials from the Keychain (issues #14/#15).
pub fn read_from(path: &Path) -> Result<CredentialsFile> {
    match std::fs::read_to_string(path) {
        Ok(raw) => parse(&raw, &path.display().to_string()),
        Err(e) => Err(AppError::io_at(path, e)),
    }
}

/// Which credentials location a fetch should use. Only the platform-default
/// location is eligible for the macOS Keychain fallback — Claude Code owns
/// that location, so "look where Claude Code lives" includes its Keychain
/// item. An explicit path is a user decision and is honored strictly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredsTarget {
    /// `~/.claude/.credentials.json` (or the Windows equivalent). On macOS the
    /// Keychain item is preferred when it is usable — Claude Code's live store.
    Default(PathBuf),
    /// `--creds-path` or config `credentials_path` — never consults the
    /// Keychain. Not a `CLAUDE_CONFIG_DIR` for Keychain purposes, but its
    /// directory is where [`CredsTarget::config_dir`] looks for `sessions/`.
    Explicit(PathBuf),
    /// A named account (`[[anthropic.accounts]]` or `accounts_dir`): prefers
    /// the macOS Keychain item scoped to `config_dir` (`path`'s parent, the
    /// account's own `CLAUDE_CONFIG_DIR`) because that is where
    /// `CLAUDE_CONFIG_DIR=<dir> claude` actually writes on macOS; `path` is
    /// the fallback for the Linux layout and hand-managed files (see
    /// [`read_named_with`] for the full decision table). Safe unlike a shared
    /// fallback would be: the Keychain item is hashed from `config_dir`, so
    /// it can never resolve to a *different* account's credentials.
    Named { path: PathBuf, config_dir: PathBuf },
    /// The Claude **Desktop app's** own encrypted token store — no `claude` CLI
    /// login required. Read/decrypt/write-back all live in
    /// [`super::desktop_creds`]; this variant just carries the resolved source.
    Desktop(super::desktop_creds::DesktopCreds),
}

impl CredsTarget {
    /// Filesystem path backing this target, for diagnostics. A [`Desktop`]
    /// source has no single credential file (it decrypts a blob), so its
    /// blob path stands in.
    ///
    /// [`Desktop`]: CredsTarget::Desktop
    pub fn path(&self) -> &Path {
        match self {
            CredsTarget::Default(p) | CredsTarget::Explicit(p) => p,
            CredsTarget::Named { path, .. } => path,
            CredsTarget::Desktop(d) => d.blob_path(),
        }
    }

    /// The `CLAUDE_CONFIG_DIR` this target belongs to: the directory Claude
    /// Code keeps that account's state in, `sessions/` included (#356). `None`
    /// for a Claude Desktop source, which has no such directory, and for a
    /// bare relative file name, whose empty parent names no directory at all.
    pub fn config_dir(&self) -> Option<PathBuf> {
        let dir = match self {
            CredsTarget::Named { config_dir, .. } => config_dir.clone(),
            CredsTarget::Default(path) | CredsTarget::Explicit(path) => {
                path.parent()?.to_path_buf()
            }
            CredsTarget::Desktop(_) => return None,
        };
        (!dir.as_os_str().is_empty()).then_some(dir)
    }

    /// The current plan of the login read from here (`oauth`), by the name
    /// Claude gives it.
    ///
    /// The plan's ids stored with the tokens can outlive the plan. Claude Code
    /// carries them over when it refreshes a token, so an account that went
    /// from Max 5x to Ultra keeps `default_claude_max_5x`, sometimes even
    /// after a new sign-in (anthropics/claude-code#107432). It names the plan
    /// from the profile it keeps in `.claude.json` and fetches again as it
    /// runs, with the stored ids as the fallback, and this does the same.
    pub fn current_plan_label(&self, oauth: &OauthCreds) -> String {
        self.claude_json(oauth)
            .and_then(|path| cli_account::profile_plan(&path, oauth))
            .unwrap_or_else(|| oauth.plan_label())
    }

    /// The `.claude.json` Claude Code keeps for the login stored here: inside
    /// a `CLAUDE_CONFIG_DIR`, but beside the default `~/.claude`.
    fn claude_json(&self, oauth: &OauthCreds) -> Option<PathBuf> {
        let dir = match self {
            CredsTarget::Default(path) => path.parent()?.parent()?,
            CredsTarget::Named { config_dir, .. } => config_dir,
            CredsTarget::Explicit(path) => {
                // This file can sit anywhere, next to anyone's `.claude.json`,
                // so that one counts only if the credentials name an account
                // to check it against.
                oauth.account_uuid.as_ref()?;
                let dir = path.parent()?;
                if dir.ends_with(".claude") {
                    dir.parent()?
                } else {
                    dir
                }
            }
            CredsTarget::Desktop(_) => return None,
        };
        Some(cli_account::marker_path(dir))
    }
}

/// Where credentials were actually read from. Write-backs must follow this —
/// refreshing tokens read from the Keychain into a stale file (or vice versa)
/// would fork the credential state Claude Code depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredsSource {
    File(PathBuf),
    /// Only produced on macOS in production (the login Keychain item
    /// `Claude Code-credentials`).
    Keychain,
    /// Only produced on macOS in production: a named account's
    /// `CLAUDE_CONFIG_DIR`-scoped Keychain item (`Claude
    /// Code-credentials-<hash>`), keyed by the account's config dir so
    /// write-backs land in the same per-account item they were read from.
    NamedKeychain(PathBuf),
    /// The Claude Desktop token store; the handle re-encrypts a refreshed token
    /// back into the same blob it was read from (a no-op for a read-only
    /// active account).
    Desktop(super::desktop_creds::Writeback),
}

/// Credentials that can't possibly authenticate anything: no access token, no
/// refresh token, no future expiry. This is the #15 predicate — deliberately
/// narrow so the v0.7.2 trusted-device shape (empty `refreshToken` but a live
/// `accessToken`) keeps its file-first behavior.
pub fn is_unusable(oauth: &OauthCreds) -> bool {
    oauth.access_token.trim().is_empty()
        && oauth.refresh_token.trim().is_empty()
        && oauth.expires_at_ms <= 0
}

/// Resolve a [`CredsTarget`] to actual credentials + the source they came
/// from. `Explicit` is a strict [`read_from`]; `Default` adds the macOS
/// Keychain fallback.
pub fn resolve(target: &CredsTarget) -> Result<(CredentialsFile, CredsSource)> {
    match target {
        CredsTarget::Explicit(p) => Ok((read_from(p)?, CredsSource::File(p.clone()))),
        CredsTarget::Default(p) => {
            #[cfg(target_os = "macos")]
            return read_default_with(p, keychain::read_raw);
            #[cfg(not(target_os = "macos"))]
            read_default_with(p, || Ok(None))
        }
        CredsTarget::Named { path, config_dir } => {
            #[cfg(target_os = "macos")]
            return read_named_with(path, config_dir, keychain::read_raw_for);
            #[cfg(not(target_os = "macos"))]
            read_named_with(path, config_dir, |_| Ok(None))
        }
        CredsTarget::Desktop(desktop) => {
            let (creds, writeback) = desktop.read()?;
            Ok((creds, CredsSource::Desktop(writeback)))
        }
    }
}

/// Whether the macOS login Keychain holds a Claude Code login for this
/// `CLAUDE_CONFIG_DIR` — the `Claude Code-credentials-<hash>` item that
/// `CLAUDE_CONFIG_DIR=<dir> claude` writes instead of `<dir>/.credentials.json`.
/// An attribute lookup, so the secret is not read here; [`resolve`] reads it
/// once. `Ok(false)` only when the item genuinely does not exist (and always
/// off macOS); a locked Keychain is an `Err`, never "absent", the same rule as
/// [`read_named_with`].
pub(crate) fn keychain_has_claude_for(config_dir: &Path) -> Result<bool> {
    #[cfg(target_os = "macos")]
    return keychain::exists_for(config_dir);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = config_dir;
        Ok(false)
    }
}

/// Default-location read with an injectable Keychain reader, so the fallback
/// selection is unit-testable on any platform (the hermeticity invariant —
/// tests must never touch a real Keychain). Decision table:
///
/// | keychain item              | file             | outcome            |
/// |----------------------------|------------------|--------------------|
/// | usable                     | (not consulted)  | keychain           |
/// | absent/unusable/unparsable | readable         | file               |
/// | absent/unusable/unparsable | missing/broken   | the file's error   |
/// | **unreadable** (locked/ACL)| any              | the Keychain error |
///
/// Same order as [`read_named_with`]. Recent Claude Code on macOS writes the
/// live OAuth blob to the Keychain; `~/.claude/.credentials.json` is often a
/// leftover snapshot whose refresh token has already rotated. File-first
/// (the #15 table) then 400s "Refresh token expired" while `claude` itself
/// still works. A locked Keychain is still not "no credentials".
fn read_default_with(
    path: &Path,
    keychain_read: impl Fn() -> Result<Option<String>>,
) -> Result<(CredentialsFile, CredsSource)> {
    if let Some(raw) = keychain_read()?
        && let Ok(kc) = parse(&raw, "macOS Keychain (Claude Code-credentials)")
        && !is_unusable(&kc.claude_ai_oauth)
    {
        return Ok((kc, CredsSource::Keychain));
    }
    Ok((read_from(path)?, CredsSource::File(path.to_path_buf())))
}

/// Named-account read: the account's `CLAUDE_CONFIG_DIR`-scoped Keychain item
/// wins over the file. On macOS the `claude` CLI *always* writes logins to the
/// Keychain — `CLAUDE_CONFIG_DIR=<dir> claude` lands in the dir-scoped item,
/// never in `<dir>/.credentials.json` — so a file there is at best a hand-made
/// snapshot. Snapshots die: their refresh-token lineage rotates away the next
/// time the *real* holder refreshes, and the copy 401s within hours (observed
/// in production; that failure is what motivated this order). Decision table:
///
/// | keychain item              | file             | outcome            |
/// |----------------------------|------------------|--------------------|
/// | usable                     | (not consulted)  | keychain           |
/// | absent/unusable/unparsable | readable         | file               |
/// | absent/unusable/unparsable | missing/broken   | the file's error   |
/// | **unreadable** (locked/ACL)| any              | the Keychain error |
///
/// The unreadable row follows [`read_default_with`]'s reasoning: a locked
/// Keychain is not "no credentials", and silently dropping to a stale file
/// snapshot would produce exactly the confusing half-dead state this order
/// exists to prevent. On non-macOS the injected reader returns `None`, so the
/// file is simply read strictly — the Linux layout is file-only.
fn read_named_with(
    path: &Path,
    config_dir: &Path,
    keychain_read: impl Fn(&Path) -> Result<Option<String>>,
) -> Result<(CredentialsFile, CredsSource)> {
    // A present-but-unparsable/unusable item is no better than the file, so
    // the whole chain failing falls through to the strict file read.
    if let Some(raw) = keychain_read(config_dir)?
        && let Ok(kc) = parse(&raw, "macOS Keychain (named account)")
        && !is_unusable(&kc.claude_ai_oauth)
    {
        return Ok((kc, CredsSource::NamedKeychain(config_dir.to_path_buf())));
    }
    Ok((read_from(path)?, CredsSource::File(path.to_path_buf())))
}

/// Parse a credentials JSON blob from any source (`source` only labels errors).
fn parse(raw: &str, source: &str) -> Result<CredentialsFile> {
    serde_json::from_str(raw).map_err(|e| {
        AppError::Credentials(format!(
            "could not parse {source}: {e}. Run `claude` to re-authenticate."
        ))
    })
}

/// Merge a refreshed `claudeAiOauth` into an existing credentials document
/// (or a fresh `{}`), preserving any unknown fields the Claude CLI keeps at
/// the top level (e.g. `mcpOAuth`) or inside `claudeAiOauth` (e.g.
/// `refreshTokenExpiresAt`). Pure so the merge is unit-testable without
/// touching disk or the Keychain.
fn merge_oauth(existing: Option<&str>, new_oauth: &OauthCreds) -> Result<serde_json::Value> {
    let mut doc: serde_json::Value = existing
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if !doc.is_object() {
        doc = serde_json::json!({});
    }
    let slot = doc
        .as_object_mut()
        .expect("just ensured object")
        .entry("claudeAiOauth")
        .or_insert(serde_json::Value::Null);
    let updated = serde_json::to_value(new_oauth).map_err(AppError::Json)?;
    match (slot, updated) {
        (serde_json::Value::Object(kept), serde_json::Value::Object(updated)) => {
            kept.extend(updated);
        }
        (slot, updated) => *slot = updated,
    }
    Ok(doc)
}

/// Persist updated credentials to the source they were actually read from
/// (see [`CredsSource`]), preserving any unknown top-level fields the Claude
/// CLI might have added. Following the read source keeps a single shared
/// source of truth with Claude Code — refreshing Keychain-read tokens into a
/// stale shadow file would rotate the refresh token out from under it.
pub fn write_back_to(source: &CredsSource, new_oauth: &OauthCreds) -> Result<()> {
    match source {
        CredsSource::File(path) => write_back(path, new_oauth),
        #[cfg(target_os = "macos")]
        CredsSource::Keychain => {
            let existing = keychain::read_raw()?;
            let doc = merge_oauth(existing.as_deref(), new_oauth)?;
            let json = serde_json::to_string(&doc).map_err(AppError::Json)?;
            keychain::write_raw(&json)
        }
        #[cfg(not(target_os = "macos"))]
        CredsSource::Keychain => Err(AppError::Other(
            "Keychain credentials source is macOS-only".into(),
        )),
        #[cfg(target_os = "macos")]
        CredsSource::NamedKeychain(config_dir) => {
            let existing = keychain::read_raw_for(config_dir)?;
            let doc = merge_oauth(existing.as_deref(), new_oauth)?;
            let json = serde_json::to_string(&doc).map_err(AppError::Json)?;
            keychain::write_raw_for(config_dir, &json)
        }
        #[cfg(not(target_os = "macos"))]
        CredsSource::NamedKeychain(_) => Err(AppError::Other(
            "Keychain credentials source is macOS-only".into(),
        )),
        CredsSource::Desktop(writeback) => writeback.write(new_oauth),
    }
}

/// Persist updated credentials to a file, preserving unknown top-level fields.
pub fn write_back(path: &Path, new_oauth: &OauthCreds) -> Result<()> {
    let existing = std::fs::read_to_string(path).ok();
    let doc = merge_oauth(existing.as_deref(), new_oauth)?;
    let bytes = serde_json::to_vec_pretty(&doc).map_err(AppError::Json)?;
    atomic_write(path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::{NamedTempFile, TempDir};

    fn write_creds(s: &str) -> NamedTempFile {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(s.as_bytes()).unwrap();
        f.flush().unwrap();
        f
    }

    /// Like `write_creds`, but with no open handle on the file, so
    /// `write_back`'s atomic rename-over-destination succeeds on Windows.
    /// See [`crate::cache::closed_temp_file`].
    fn write_creds_closed(s: &str) -> (TempDir, std::path::PathBuf) {
        crate::cache::closed_temp_file("credentials.json", Some(s))
    }

    #[test]
    fn parses_canonical_shape() {
        let f = write_creds(
            r#"{"claudeAiOauth":{
                "accessToken":"AT",
                "refreshToken":"RT",
                "expiresAt": 1735000000000,
                "subscriptionType":"max",
                "rateLimitTier":"default_claude_max_5x"
            }}"#,
        );
        let creds = read_from(f.path()).unwrap();
        assert_eq!(creds.claude_ai_oauth.access_token, "AT");
        assert_eq!(creds.claude_ai_oauth.expires_at_ms, 1735000000000);
        assert_eq!(creds.claude_ai_oauth.plan_label(), "Max");
    }

    #[test]
    fn accepts_float_expires_at() {
        // claudebar truncates `5000.0 → 5000`; we do the same.
        let f = write_creds(
            r#"{"claudeAiOauth":{
                "accessToken":"A","refreshToken":"R",
                "expiresAt": 5000.0,
                "subscriptionType":"pro","rateLimitTier":""
            }}"#,
        );
        let creds = read_from(f.path()).unwrap();
        assert_eq!(creds.claude_ai_oauth.expires_at_ms, 5000);
    }

    #[test]
    fn plan_label_pro_no_tier() {
        let f = write_creds(
            r#"{"claudeAiOauth":{
                "accessToken":"A","refreshToken":"R","expiresAt": 0,
                "subscriptionType":"pro","rateLimitTier":""
            }}"#,
        );
        let creds = read_from(f.path()).unwrap();
        assert_eq!(creds.claude_ai_oauth.plan_label(), "Pro");
    }

    /// The tier id outlived the plan name: Max 20x credentials are Ultra's.
    #[test]
    fn plan_label_max_20x_is_ultra() {
        let f = write_creds(
            r#"{"claudeAiOauth":{
                "accessToken":"A","refreshToken":"R","expiresAt": 0,
                "subscriptionType":"max","rateLimitTier":"default_claude_max_20x"
            }}"#,
        );
        let creds = read_from(f.path()).unwrap();
        assert_eq!(creds.claude_ai_oauth.plan_label(), "Ultra");
    }

    /// The Ultra label is load-bearing: `into_snapshot` drops the five-hour
    /// window for it. A 20x tier on some other subscription is not that plan,
    /// so it must not inherit the name or the suppression.
    #[test]
    fn plan_label_claims_ultra_only_for_a_max_subscription() {
        let f = write_creds(
            r#"{"claudeAiOauth":{
                "accessToken":"A","refreshToken":"R","expiresAt": 0,
                "subscriptionType":"team","rateLimitTier":"default_claude_team_20x"
            }}"#,
        );
        let creds = read_from(f.path()).unwrap();
        assert_eq!(creds.claude_ai_oauth.plan_label(), "Team");
    }

    #[test]
    fn plan_label_empty_subscription_falls_back() {
        let f = write_creds(
            r#"{"claudeAiOauth":{
                "accessToken":"A","refreshToken":"R","expiresAt": 0,
                "subscriptionType":"","rateLimitTier":""
            }}"#,
        );
        let creds = read_from(f.path()).unwrap();
        assert_eq!(creds.claude_ai_oauth.plan_label(), "Unknown");
    }

    /// Credentials with the ids stored at sign-in and, when `login` is given,
    /// the account and organization they were issued to.
    fn stored(subscription: &str, tier: &str, login: Option<(&str, &str)>) -> OauthCreds {
        OauthCreds {
            access_token: "A".into(),
            refresh_token: "R".into(),
            expires_at_ms: 0,
            subscription_type: subscription.into(),
            rate_limit_tier: tier.into(),
            account_uuid: login.map(|(account, _)| account.into()),
            organization_uuid: login.map(|(_, organization)| organization.into()),
            scopes: None,
        }
    }

    /// Write `.claude.json` into `dir`, with `profile` as its `oauthAccount`.
    fn record_profile(dir: &Path, profile: serde_json::Value) {
        let document = serde_json::json!({"numStartups": 7, "oauthAccount": profile});
        std::fs::write(dir.join(".claude.json"), document.to_string()).unwrap();
    }

    const LOGIN: Option<(&str, &str)> = Some(("account-1", "org-1"));

    fn profile_of_login(plan: &str) -> serde_json::Value {
        serde_json::json!({
            "accountUuid": "account-1", "organizationUuid": "org-1", "planDisplayName": plan
        })
    }

    /// The default layout under a throwaway home, whose `.claude.json` sits
    /// beside `.claude` and not in it.
    fn home_with_profile(profile: serde_json::Value) -> (TempDir, CredsTarget) {
        let home = TempDir::new().unwrap();
        record_profile(home.path(), profile);
        let target = CredsTarget::Default(home.path().join(".claude").join(".credentials.json"));
        (home, target)
    }

    /// The profile wins in both directions: an upgrade must not read as the old
    /// plan, nor a downgrade keep Ultra and with it the missing five-hour
    /// window.
    #[test]
    fn the_profile_names_the_plan_after_it_changed() {
        for (subscription, tier, current) in [
            ("max", "default_claude_max_5x", "Ultra"),
            ("max", "default_claude_max_20x", "Max"),
            ("pro", "", "Max"),
        ] {
            let (_home, target) = home_with_profile(profile_of_login(current));
            let oauth = stored(subscription, tier, LOGIN);
            assert_ne!(oauth.plan_label(), current);
            assert_eq!(target.current_plan_label(&oauth), current);
        }
    }

    #[test]
    fn every_claude_code_layout_finds_its_profile() {
        let root = TempDir::new().unwrap();
        let config_dir = root.path().join("claude-work");
        std::fs::create_dir_all(&config_dir).unwrap();
        record_profile(&config_dir, profile_of_login("Ultra"));
        record_profile(root.path(), profile_of_login("Ultra"));

        let in_config_dir = config_dir.join(".credentials.json");
        let in_default_dir = root.path().join(".claude").join(".credentials.json");
        for target in [
            CredsTarget::Named {
                path: in_config_dir.clone(),
                config_dir,
            },
            CredsTarget::Explicit(in_config_dir),
            CredsTarget::Default(in_default_dir.clone()),
            CredsTarget::Explicit(in_default_dir),
        ] {
            let oauth = stored("max", "default_claude_max_5x", LOGIN);
            assert_eq!(target.current_plan_label(&oauth), "Ultra", "{target:?}");
        }
    }

    #[test]
    fn a_profile_of_another_login_does_not_name_the_plan() {
        for (account, organization) in [("account-2", "org-1"), ("account-1", "org-2")] {
            let (_home, target) = home_with_profile(serde_json::json!({
                "accountUuid": account, "organizationUuid": organization,
                "planDisplayName": "Ultra"
            }));
            let oauth = stored("max", "default_claude_max_5x", LOGIN);
            assert_eq!(
                target.current_plan_label(&oauth),
                "Max",
                "{account} {organization}"
            );
        }
    }

    /// Older logins do not say whose they are. Claude Code writes its own
    /// slots together with the profile, so there the place is enough; a file
    /// the user points at proves nothing about its neighbours.
    #[test]
    fn credentials_without_an_account_trust_only_claude_codes_own_slots() {
        let (home, target) = home_with_profile(profile_of_login("Ultra"));
        let oauth = stored("max", "default_claude_max_5x", None);
        assert_eq!(target.current_plan_label(&oauth), "Ultra");

        let explicit = CredsTarget::Explicit(target.path().to_path_buf());
        assert_eq!(explicit.current_plan_label(&oauth), "Max");

        // Next to a file of any other name, too.
        let loose = CredsTarget::Explicit(home.path().join("work.credentials.json"));
        assert_eq!(loose.current_plan_label(&oauth), "Max");
    }

    #[test]
    fn without_a_plan_in_the_profile_the_stored_ids_name_it() {
        let oauth = stored("max", "default_claude_max_20x", LOGIN);
        for plan in [
            serde_json::Value::Null,
            serde_json::json!(""),
            serde_json::json!("  "),
            serde_json::json!(20),
        ] {
            let mut profile = profile_of_login("");
            profile["planDisplayName"] = plan;
            let (_home, target) = home_with_profile(profile);
            assert_eq!(target.current_plan_label(&oauth), "Ultra");
        }

        let (home, target) = home_with_profile(serde_json::Value::Null);
        assert_eq!(target.current_plan_label(&oauth), "Ultra");
        std::fs::write(home.path().join(".claude.json"), "{ half a docum").unwrap();
        assert_eq!(target.current_plan_label(&oauth), "Ultra");
        std::fs::remove_file(home.path().join(".claude.json")).unwrap();
        assert_eq!(target.current_plan_label(&oauth), "Ultra");
    }

    #[test]
    fn malformed_file_returns_credentials_error() {
        let f = write_creds("not json");
        let err = read_from(f.path()).unwrap_err();
        assert!(matches!(err, AppError::Credentials(_)));
    }

    // Linux-only: a missing file with no Keychain fallback is an I/O error,
    // not a parse error. `read_from` is strict on every platform — explicit
    // paths never consult the Keychain (issues #14/#15) — so this needs no
    // macOS gate anymore.
    #[test]
    fn read_from_missing_file_is_io_error() {
        let path = std::path::Path::new("/nonexistent/ai-usagebar/.credentials.json");
        let err = read_from(path).unwrap_err();
        assert!(matches!(err, AppError::Io { .. }));
    }

    // --- issue #15: default-location Keychain fallback selection ------------
    // `read_default_with` takes the keychain reader as a closure, so these run
    // hermetically on any platform — no real Keychain, no real $HOME.

    const USABLE: &str = r#"{"claudeAiOauth":{
        "accessToken":"live-token","refreshToken":"rt","expiresAt": 9999999999999,
        "subscriptionType":"max","rateLimitTier":""}}"#;
    const UNUSABLE: &str = r#"{"claudeAiOauth":{
        "accessToken":"","refreshToken":"","expiresAt": 0,
        "subscriptionType":"","rateLimitTier":""}}"#;
    const KEYCHAIN_USABLE: &str = r#"{"claudeAiOauth":{
        "accessToken":"kc-token","refreshToken":"kc-rt","expiresAt": 9999999999999,
        "subscriptionType":"max","rateLimitTier":""}}"#;

    #[test]
    fn is_unusable_only_when_fully_dead() {
        let dead: CredentialsFile = serde_json::from_str(UNUSABLE).unwrap();
        assert!(is_unusable(&dead.claude_ai_oauth));
        // The v0.7.2 trusted-device shape (empty refreshToken, live
        // accessToken) must NOT count as unusable — file stays authoritative.
        let trusted: CredentialsFile = serde_json::from_str(
            r#"{"claudeAiOauth":{"accessToken":"live","refreshToken":"",
                "expiresAt": 9999999999999,"subscriptionType":"max","rateLimitTier":""}}"#,
        )
        .unwrap();
        assert!(!is_unusable(&trusted.claude_ai_oauth));
    }

    #[test]
    fn default_read_prefers_keychain_over_a_live_looking_file() {
        // Same production failure as named accounts: a leftover
        // `~/.claude/.credentials.json` still *looks* usable but its refresh
        // token has rotated; Claude Code keeps the live blob in the Keychain.
        let (_dir, path) = write_creds_closed(USABLE);
        let (creds, source) =
            read_default_with(&path, || Ok(Some(KEYCHAIN_USABLE.into()))).unwrap();
        assert_eq!(creds.claude_ai_oauth.access_token, "kc-token");
        assert_eq!(source, CredsSource::Keychain);
    }

    #[test]
    fn default_read_usable_file_when_keychain_absent() {
        let (_dir, path) = write_creds_closed(USABLE);
        let (creds, source) = read_default_with(&path, || Ok(None)).unwrap();
        assert_eq!(creds.claude_ai_oauth.access_token, "live-token");
        assert_eq!(source, CredsSource::File(path));
    }

    #[test]
    fn a_locked_keychain_wins_over_a_usable_file() {
        let (_dir, path) = write_creds_closed(USABLE);
        let err = read_default_with(&path, || {
            Err(AppError::Credentials("the Keychain is locked".into()))
        })
        .unwrap_err();
        assert!(
            matches!(err, AppError::Credentials(ref m) if m.contains("locked")),
            "expected the Keychain error to surface, got {err:?}"
        );
    }

    #[test]
    fn default_read_missing_file_falls_back_to_keychain() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("missing.json");
        let (creds, source) =
            read_default_with(&path, || Ok(Some(KEYCHAIN_USABLE.into()))).unwrap();
        assert_eq!(creds.claude_ai_oauth.access_token, "kc-token");
        assert_eq!(source, CredsSource::Keychain);
    }

    #[test]
    fn default_read_missing_file_without_keychain_is_io_error() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("missing.json");
        let err = read_default_with(&path, || Ok(None)).unwrap_err();
        assert!(matches!(err, AppError::Io { .. }));
    }

    #[test]
    fn a_locked_keychain_wins_over_the_file_missing_error() {
        // The regression this guards: `read_raw` mapped *every* `security`
        // failure to Ok(None), so a locked login Keychain looked identical to
        // "not logged in" and the user was told to run `claude` while their
        // credentials sat there intact.
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("missing.json");
        let err = read_default_with(&path, || {
            Err(AppError::Credentials("the Keychain is locked".into()))
        })
        .unwrap_err();
        assert!(
            matches!(err, AppError::Credentials(ref m) if m.contains("locked")),
            "expected the Keychain error to surface, got {err:?}"
        );
    }

    #[test]
    fn default_read_unusable_file_prefers_usable_keychain() {
        // The #15 scenario: stale zeroed file shadowing fresh Keychain creds.
        let (_dir, path) = write_creds_closed(UNUSABLE);
        let (creds, source) =
            read_default_with(&path, || Ok(Some(KEYCHAIN_USABLE.into()))).unwrap();
        assert_eq!(creds.claude_ai_oauth.access_token, "kc-token");
        assert_eq!(source, CredsSource::Keychain);
    }

    #[test]
    fn default_read_unusable_file_kept_when_keychain_absent_or_dead() {
        let (_dir, path) = write_creds_closed(UNUSABLE);
        // No keychain item → the file result stands, source stays File.
        let (creds, source) = read_default_with(&path, || Ok(None)).unwrap();
        assert!(is_unusable(&creds.claude_ai_oauth));
        assert_eq!(source, CredsSource::File(path.clone()));
        // Keychain item just as dead → same.
        let (_, source) = read_default_with(&path, || Ok(Some(UNUSABLE.into()))).unwrap();
        assert_eq!(source, CredsSource::File(path));
    }

    #[test]
    fn default_read_unparsable_file_falls_back_to_keychain_else_errors() {
        let (_dir, path) = write_creds_closed("not json at all");
        let (creds, source) =
            read_default_with(&path, || Ok(Some(KEYCHAIN_USABLE.into()))).unwrap();
        assert_eq!(creds.claude_ai_oauth.access_token, "kc-token");
        assert_eq!(source, CredsSource::Keychain);
        // Without a keychain rescue, the original parse error surfaces.
        let err = read_default_with(&path, || Ok(None)).unwrap_err();
        assert!(matches!(err, AppError::Credentials(_)));
    }

    // --- named accounts: config-dir-scoped Keychain wins over the file ------
    // `read_named_with` takes the keychain reader as a closure, so these run
    // hermetically on any platform — no real Keychain, no real $HOME.

    #[test]
    fn named_read_prefers_keychain_over_a_live_looking_file() {
        // The production failure this order exists for: the file is a stale
        // hand-made snapshot that still *looks* usable (tokens present) but
        // whose refresh lineage has rotated away; the scoped Keychain item is
        // what `claude` actually keeps alive.
        let (_dir, path) = write_creds_closed(USABLE);
        let cfg_dir = path.parent().unwrap().to_path_buf();
        let (creds, source) =
            read_named_with(&path, &cfg_dir, |_| Ok(Some(KEYCHAIN_USABLE.into()))).unwrap();
        assert_eq!(creds.claude_ai_oauth.access_token, "kc-token");
        assert_eq!(source, CredsSource::NamedKeychain(cfg_dir));
    }

    #[test]
    fn named_read_falls_back_to_file_when_keychain_absent() {
        // Linux layout / hand-managed file: no scoped Keychain item exists.
        let (_dir, path) = write_creds_closed(USABLE);
        let cfg_dir = path.parent().unwrap().to_path_buf();
        let (creds, source) = read_named_with(&path, &cfg_dir, |_| Ok(None)).unwrap();
        assert_eq!(creds.claude_ai_oauth.access_token, "live-token");
        assert_eq!(source, CredsSource::File(path));
    }

    #[test]
    fn named_read_unusable_keychain_falls_back_to_file() {
        let (_dir, path) = write_creds_closed(USABLE);
        let cfg_dir = path.parent().unwrap().to_path_buf();
        let (_, source) = read_named_with(&path, &cfg_dir, |_| Ok(Some(UNUSABLE.into()))).unwrap();
        assert_eq!(source, CredsSource::File(path.clone()));
        // Unparsable Keychain blob — same fallback.
        let (_, source) =
            read_named_with(&path, &cfg_dir, |_| Ok(Some("not json".into()))).unwrap();
        assert_eq!(source, CredsSource::File(path));
    }

    #[test]
    fn named_read_both_missing_surfaces_the_file_error() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("missing.json");
        let err = read_named_with(&path, dir.path(), |_| Ok(None)).unwrap_err();
        assert!(matches!(err, AppError::Io { .. }));
    }

    #[test]
    fn named_read_locked_keychain_error_surfaces_not_the_stale_file() {
        // Same reasoning as the default account: a locked Keychain is not
        // "no credentials", and silently reading a stale snapshot instead
        // recreates exactly the half-dead fork this order prevents.
        let (_dir, path) = write_creds_closed(USABLE);
        let cfg_dir = path.parent().unwrap();
        let err = read_named_with(&path, cfg_dir, |_| {
            Err(AppError::Credentials("the Keychain is locked".into()))
        })
        .unwrap_err();
        assert!(matches!(err, AppError::Credentials(ref m) if m.contains("locked")));
    }

    #[test]
    fn resolve_explicit_never_falls_back() {
        // An explicit target with a missing file is an I/O error even on a
        // machine whose Keychain holds valid creds — resolve() routes Explicit
        // through the strict read_from, which has no keychain path at all.
        let dir = TempDir::new().unwrap();
        let target = CredsTarget::Explicit(dir.path().join("missing.json"));
        assert!(matches!(resolve(&target).unwrap_err(), AppError::Io { .. }));
    }

    #[test]
    fn default_path_ends_with_claude_credentials() {
        let p = default_path().unwrap();
        // The trailing two segments are stable across platforms; only the home
        // prefix differs (resolved by directories::BaseDirs).
        assert!(p.ends_with(std::path::Path::new(".claude").join(".credentials.json")));
    }

    // On Windows the home prefix is %USERPROFILE%, not $HOME — assert the
    // resolver honors it so the credential file is found natively.
    #[cfg(windows)]
    #[test]
    fn default_path_uses_userprofile_on_windows() {
        let p = default_path().unwrap();
        let userprofile = std::env::var("USERPROFILE").expect("USERPROFILE set on Windows");
        // directories::BaseDirs resolves the home via SHGetKnownFolderPath, which
        // can differ from %USERPROFILE% in casing or path separator. Compare on a
        // normalized basis (lowercased, backslashes) rather than Path::starts_with,
        // which compares components case-sensitively even on Windows.
        let norm = |s: &str| s.to_lowercase().replace('/', "\\");
        let p_norm = norm(&p.to_string_lossy());
        let up_norm = norm(&userprofile);
        assert!(
            p_norm.starts_with(up_norm.as_str()),
            "{} should live under {}",
            p.display(),
            userprofile
        );
    }

    #[test]
    fn merge_oauth_preserves_unknown_top_level_fields() {
        let existing = r#"{"claudeAiOauth":{"accessToken":"OLD"},"mcpOAuth":{"x":1}}"#;
        let new_oauth = OauthCreds {
            access_token: "NEW".into(),
            refresh_token: "RT".into(),
            expires_at_ms: 99,
            subscription_type: "max".into(),
            rate_limit_tier: "".into(),
            account_uuid: None,
            organization_uuid: None,
            scopes: None,
        };
        let doc = merge_oauth(Some(existing), &new_oauth).unwrap();
        assert_eq!(doc["mcpOAuth"]["x"], 1);
        assert_eq!(doc["claudeAiOauth"]["accessToken"], "NEW");
        assert_eq!(doc["claudeAiOauth"]["expiresAt"], 99);
    }

    #[test]
    fn write_back_preserves_unknown_fields_inside_the_oauth_object() {
        let (_dir, path) = write_creds_closed(
            r#"{"claudeAiOauth":{
                "accessToken":"OLD","refreshToken":"OLD","expiresAt": 0,
                "refreshTokenExpiresAt": 1790000000000,
                "scopes":["user:inference"]
            }}"#,
        );
        let mut oauth = read_from(&path).unwrap().claude_ai_oauth;
        oauth.access_token = "NEW".into();
        oauth.refresh_token = "NEW_RT".into();
        oauth.expires_at_ms = 1234;
        write_back(&path, &oauth).unwrap();

        let raw = std::fs::read_to_string(&path).unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let stored = &v["claudeAiOauth"];
        assert_eq!(stored["refreshTokenExpiresAt"], 1_790_000_000_000_i64);
        assert_eq!(stored["scopes"][0], "user:inference");
        assert_eq!(stored["accessToken"], "NEW");
        assert_eq!(stored["refreshToken"], "NEW_RT");
        assert_eq!(stored["expiresAt"], 1234);
        assert!(stored.get("subscriptionType").is_none());
        assert!(stored.get("rateLimitTier").is_none());
    }

    #[test]
    fn merge_oauth_handles_empty_and_non_object_input() {
        let new_oauth = OauthCreds {
            access_token: "A".into(),
            refresh_token: "R".into(),
            expires_at_ms: 0,
            subscription_type: "pro".into(),
            rate_limit_tier: "".into(),
            account_uuid: None,
            organization_uuid: None,
            scopes: None,
        };
        // None → fresh object.
        let doc = merge_oauth(None, &new_oauth).unwrap();
        assert_eq!(doc["claudeAiOauth"]["accessToken"], "A");
        // Garbage / non-object → discarded, fresh object.
        let doc = merge_oauth(Some("not json"), &new_oauth).unwrap();
        assert_eq!(doc["claudeAiOauth"]["accessToken"], "A");
        let doc = merge_oauth(Some("[1,2,3]"), &new_oauth).unwrap();
        assert_eq!(doc["claudeAiOauth"]["accessToken"], "A");
    }

    #[test]
    fn write_back_round_trips_and_preserves_unknown_fields() {
        let (_dir, path) = write_creds_closed(
            r#"{"claudeAiOauth":{
                "accessToken":"OLD","refreshToken":"OLD","expiresAt": 0,
                "subscriptionType":"pro","rateLimitTier":""
            },"someOtherField":"keep me"}"#,
        );
        let creds = read_from(&path).unwrap();
        let new_oauth = OauthCreds {
            access_token: "NEW".into(),
            refresh_token: "NEW_RT".into(),
            expires_at_ms: 1234,
            subscription_type: "pro".into(),
            rate_limit_tier: "".into(),
            account_uuid: None,
            organization_uuid: None,
            scopes: creds.claude_ai_oauth.scopes.clone(),
        };
        write_back(&path, &new_oauth).unwrap();
        // Re-read & verify the unknown field survived.
        let raw = std::fs::read_to_string(&path).unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["someOtherField"], "keep me");
        assert_eq!(v["claudeAiOauth"]["accessToken"], "NEW");
        assert_eq!(v["claudeAiOauth"]["expiresAt"], 1234);
        assert_eq!(v["claudeAiOauth"]["subscriptionType"], "pro");
        assert_eq!(v["claudeAiOauth"]["rateLimitTier"], "");
    }

    /// #356: a target names the `CLAUDE_CONFIG_DIR` whose `sessions/` belong
    /// to it — the named account's own directory, or a credential file's.
    #[test]
    fn config_dir_is_the_directory_the_account_keeps_its_state_in() {
        let named = CredsTarget::Named {
            path: PathBuf::from("/home/u/.claude-work/.credentials.json"),
            config_dir: PathBuf::from("/home/u/.claude-work"),
        };
        assert_eq!(
            named.config_dir(),
            Some(PathBuf::from("/home/u/.claude-work"))
        );

        let explicit = CredsTarget::Explicit(PathBuf::from("/srv/claude/.credentials.json"));
        assert_eq!(explicit.config_dir(), Some(PathBuf::from("/srv/claude")));

        let default = CredsTarget::Default(PathBuf::from("/home/u/.claude/.credentials.json"));
        assert_eq!(default.config_dir(), Some(PathBuf::from("/home/u/.claude")));

        // A bare relative file name has an empty parent, which is no directory.
        let bare = CredsTarget::Explicit(PathBuf::from("credentials.json"));
        assert_eq!(bare.config_dir(), None);
    }
}
