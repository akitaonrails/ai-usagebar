//! Run the `agy` CLI itself to read the quota it reports.
//!
//! `agy usage --json` is the official, read-only probe added in Antigravity CLI
//! 1.5.22. It prints the quota summary without starting an agent turn or
//! leaving a conversation behind. This module deliberately has no older-CLI
//! fallback: if the subcommand is missing, the user is asked to update `agy`.
//!
//! No OAuth credential is read, copied, or sent by this module: the CLI owns
//! its own sign-in, and [`quota_snapshot`] only parses the JSON it prints.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use chrono::{DateTime, Utc};
use tokio::io::AsyncReadExt;
use tokio::process::Command;

use crate::cache::Cache;
use crate::usage::AntigravitySnapshot;

/// A refresh token that is itself dead makes every attempt fail, so failures
/// are remembered too: the widget polls every few seconds and must not spawn
/// `agy` on each poll.
const COOLDOWN_SECS: i64 = 600;

/// `agy usage` answers in a few seconds once warm, but a cold start has taken
/// over a minute. Well past a minute and a half it is stuck or asking for a
/// login rather than returning a reading.
const QUOTA_TIMEOUT: Duration = Duration::from_secs(90);
/// Each reading starts `agy` and costs about three seconds of CPU, so it is
/// taken at most this often, however short the cache TTL. `agy` refreshes its
/// own figures on about the same cadence while it works.
pub const QUOTA_INTERVAL: Duration = Duration::from_secs(120);
/// A failed reading holds off the next for [`COOLDOWN_SECS`], like a failed
/// renewal: `agy` that cannot answer now will not answer on the next poll.
const QUOTA_FAILURE_FILE: &str = "agy_quota_failure";

/// Where the quota command comes from. Production discovers `agy`; a test
/// names a script of its own or turns the whole mechanism off so it can never
/// run the real CLI.
#[derive(Debug, Clone, Default)]
pub enum AgyCommand {
    /// Never run anything, so a test that does not mention `agy` is hermetic
    /// by construction.
    #[default]
    Off,
    /// Look `agy` up on `PATH`, then in `~/.local/bin`.
    Discover,
    /// Run exactly this program.
    At(PathBuf),
}

impl AgyCommand {
    fn program(&self) -> Option<PathBuf> {
        match self {
            Self::Off => None,
            Self::Discover => discover(),
            Self::At(path) => Some(path.clone()),
        }
    }

    /// Whether there is an `agy` to run at all.
    pub fn is_available(&self) -> bool {
        self.program().is_some()
    }
}

/// `agy` on `PATH`, else `~/.local/bin/agy`: the installer's own target, which
/// a tray started by launchd or a desktop session does not have on `PATH`.
fn discover() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let home = crate::cache::home_dir().ok();
    find_agy(&path, home.as_deref())
}

fn find_agy(path_var: &std::ffi::OsStr, home: Option<&Path>) -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["agy.exe", "agy.cmd", "agy.bat"]
    } else {
        &["agy"]
    };
    let mut dirs: Vec<PathBuf> = std::env::split_paths(path_var).collect();
    if let Some(home) = home {
        dirs.push(home.join(".local").join("bin"));
    }
    dirs.iter()
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .find(|candidate| candidate.is_file())
}

/// Whether the last attempt recorded in `file` is recent enough that another
/// would be noise.
fn cooling_down(cache: &Cache, file: &str, now: DateTime<Utc>) -> bool {
    std::fs::read_to_string(cache.dir().join(file))
        .ok()
        .and_then(|text| text.trim().parse::<i64>().ok())
        .is_some_and(|at| (0..COOLDOWN_SECS).contains(&(now.timestamp() - at)))
}

fn note_attempt(cache: &Cache, file: &str, now: DateTime<Utc>) {
    // Best effort: failing to record only costs one more attempt next poll.
    let _ = crate::cache::atomic_write(
        &cache.dir().join(file),
        now.timestamp().to_string().as_bytes(),
    );
}

/// `agy`, spawned the way every run here is: no input, no stderr, and killed
/// with its handle when a timeout drops it.
fn agy_command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    // `agy` otherwise launches its own `--bg-updater` at most every 15
    // minutes, and on Windows that child opens a console window of its own
    // that CREATE_NO_WINDOW on this spawn cannot reach. Only the literal
    // `true` is honored (`1` is ignored); this touches only this run, never
    // the user's own `agy` sessions.
    cmd.env("AGY_CLI_DISABLE_AUTO_UPDATE", "true")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    // A vendor-CLI spawn must not inherit this process's provider keys —
    // the same discipline as running `claude` for account capture.
    for var in crate::vendor::vendor_secret_env_vars_to_remove(&[]) {
        cmd.env_remove(var);
    }
    #[cfg(windows)]
    cmd.creation_flags(crate::process::CREATE_NO_WINDOW);
    cmd
}

/// The quota as the official CLI reports it. The caller supplies what the
/// reading lacks: the plan, the account, the source.
///
/// `None` is everything short of a clean reading — no `agy`, a recent failure,
/// a spawn error, a nonzero exit, the timeout, output past the cap or without
/// a summary we can use — and every attempt that ends that way holds off the
/// next one for the cooldown.
pub async fn quota_snapshot(
    command: &AgyCommand,
    cache: &Cache,
    now: DateTime<Utc>,
) -> Option<AntigravitySnapshot> {
    let program = command.program()?;
    if cooling_down(cache, QUOTA_FAILURE_FILE, now) {
        return None;
    }

    let summary = read_usage(&program).await.as_ref().and_then(reshape_quota);
    let snapshot =
        summary.and_then(|summary| super::fetch::parse_quota_summary(&summary, String::new()).ok());
    if snapshot.is_none() {
        note_attempt(cache, QUOTA_FAILURE_FILE, now);
    }
    snapshot
}

/// `agy usage --json`: the official read-only quota probe (CLI 1.5.22+),
/// bounded like every other CLI run here.
async fn read_usage(program: &Path) -> Option<serde_json::Value> {
    let mut cmd = agy_command(program);
    cmd.args(["usage", "--json"]).stdout(Stdio::piped());
    read_json(cmd).await
}

/// Read one CLI invocation: capped at
/// [`MAX_BODY_BYTES`](crate::vendor::MAX_BODY_BYTES), and only from a run that
/// exits cleanly in time.
async fn read_json(mut cmd: Command) -> Option<serde_json::Value> {
    let mut child = cmd.spawn().ok()?;
    let stdout = child.stdout.take()?;
    let run = async move {
        let mut bytes = Vec::new();
        stdout
            .take(crate::vendor::MAX_BODY_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .await
            .ok()?;
        if bytes.len() > crate::vendor::MAX_BODY_BYTES {
            return None;
        }
        let status = child.wait().await.ok()?;
        status.success().then_some(bytes)
    };
    let bytes = tokio::time::timeout(QUOTA_TIMEOUT, run).await.ok()??;
    serde_json::from_slice(&bytes).ok()
}

/// `agy` prints the summary under `command.data.groups`, in snake_case; the
/// camelCase fields [`parse_quota_summary`](super::fetch::parse_quota_summary)
/// reads are built here. Only a run that reports success counts. A disabled
/// bucket — shown dimmed, with no figure — is left out rather than failing the
/// whole reading.
fn reshape_quota(output: &serde_json::Value) -> Option<serde_json::Value> {
    if output["status"].as_str() != Some("SUCCESS") {
        return None;
    }
    let groups = output["command"]["data"]["groups"]
        .as_array()?
        .iter()
        .map(|group| {
            let buckets = group["buckets"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|bucket| bucket["disabled"].as_bool() != Some(true))
                .map(|bucket| {
                    serde_json::json!({
                        "bucketId": bucket["id"],
                        "displayName": bucket["name"],
                        "window": bucket["window"],
                        "remainingFraction": bucket["remaining_fraction"],
                        "resetTime": bucket["reset_time"],
                    })
                })
                .collect::<Vec<_>>();
            serde_json::json!({ "displayName": group["name"], "buckets": buckets })
        })
        .collect::<Vec<_>>();
    Some(serde_json::json!({ "groups": groups }))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        crate::test_support::write_script(&path, body);
        path
    }

    fn cache(dir: &TempDir) -> Cache {
        let cache = Cache::at(dir.path().join("cache"));
        cache.ensure_dir().unwrap();
        cache
    }

    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000, 0).unwrap()
    }

    const QUOTA_OUTPUT: &str = r#"{"conversation_id":"","status":"SUCCESS","response":"Gemini Models\tWeekly Limit Remaining\t63%\t2026-10-24T01:11:19Z","duration_seconds":0,"num_turns":0,
"usage":{"input_tokens":0,"output_tokens":0,"thinking_tokens":0,"cache_read_tokens":0,"total_tokens":0},
"command":{"name":"usage","data":{"description":"Within each group, models share a weekly limit and a 5-hour limit.","groups":[
{"name":"Gemini Models","description":"Models within this group: Gemini Flash, Gemini Pro","buckets":[
 {"id":"gemini-weekly","name":"Weekly Limit Remaining","description":"Weekly","window":"weekly","remaining_fraction":0.6316714286804199,"reset_time":"2026-10-24T01:11:19Z"},
 {"id":"gemini-5h","name":"Five Hour Limit Remaining","description":"Five hour","window":"5h","remaining_fraction":0.4934307336807251,"reset_time":"2026-10-17T20:25:45Z"}]},
{"name":"Claude and GPT models","description":"Models within this group: Claude Opus, Claude Sonnet, GPT-OSS","buckets":[
 {"id":"3p-weekly","name":"Weekly Limit Remaining","description":"Weekly","window":"weekly","remaining_fraction":1,"reset_time":"2026-10-24T17:29:37Z"},
 {"id":"3p-5h","name":"Five Hour Limit Remaining","description":"Five hour","window":"5h","remaining_fraction":1,"reset_time":"2026-10-17T22:29:37Z"}]},
{"name":"Gemini 4 Argon","description":"For paid Pro plans, Argon quota is separate.","buckets":[
 {"id":"gemini-argon-wtu-weekly","name":"Gemini 4 Argon Weekly Limit","description":"Weekly","window":"weekly","remaining_fraction":0,"reset_time":"2026-10-24T01:10:47Z"}]}]}}}"#;

    /// Captured from `agy usage --json` on Antigravity CLI 1.5.25, with the
    /// long descriptions kept: two live Gemini windows and two untouched
    /// Claude/GPT windows whose reset is the Unix epoch sentinel.
    const REAL_USAGE_OUTPUT: &str = r#"{"conversation_id":"","status":"SUCCESS","response":"Gemini Models\tWeekly Limit Remaining\t100%\t2026-12-13T00:09:54Z\nGemini Models\tFive Hour Limit Remaining\t100%\t2026-12-06T05:09:54Z\nClaude and GPT models\tWeekly Limit Remaining\t100%\t1970-01-01T00:00:00Z\nClaude and GPT models\tFive Hour Limit Remaining\t100%\t1970-01-01T00:00:00Z\n","duration_seconds":0,"num_turns":0,"usage":{"input_tokens":0,"output_tokens":0,"thinking_tokens":0,"cache_read_tokens":0,"total_tokens":0},"command":{"name":"usage","data":{"description":"Within each group, models share a weekly limit and a 5-hour limit. Quota is consumed proportionally to the cost of the tokens. Thus, limits will last longer with shorter tasks or using more cost-effective models. The 5-hour limit smooths out aggregate demand to fairly distribute global capacity across all users, while your weekly limit is tied directly to your individual tier.","groups":[{"name":"Gemini Models","description":"Models within this group: Gemini 4 Neon, Gemini 4 Carbon, Gemini 4 Hydrogen, Orchestrator (Neon), Orchestrator (Carbon), Orchestrator (Argon)","buckets":[{"id":"gemini-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":1,"reset_time":"2026-12-13T00:09:54Z"},{"id":"gemini-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":1,"reset_time":"2026-12-06T05:09:54Z"}]},{"name":"Claude and GPT models","description":"Models within this group: Claude Opus 5.5, Claude Sonnet 5.5","buckets":[{"id":"3p-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"},{"id":"3p-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"}]}]}}}"#;

    fn printing(dir: &Path, output: &str) -> PathBuf {
        script(dir, "agy", &format!("cat <<'EOF'\n{output}\nEOF"))
    }

    #[tokio::test]
    async fn off_never_reads_the_quota() {
        let dir = TempDir::new().unwrap();
        assert!(
            quota_snapshot(&AgyCommand::Off, &cache(&dir), now())
                .await
                .is_none()
        );
    }

    /// The official `agy usage --json` probe is preferred; the CLI's own
    /// background updater stays off.
    #[tokio::test]
    async fn reads_the_quota_with_the_official_usage_probe() {
        let dir = TempDir::new().unwrap();
        let marker = dir.path().join("args");
        let agy = script(
            dir.path(),
            "agy",
            &format!(
                "echo \"$@ $AGY_CLI_DISABLE_AUTO_UPDATE\" > '{}'\ncat <<'EOF'\n{QUOTA_OUTPUT}\nEOF",
                marker.display()
            ),
        );
        let snap = quota_snapshot(&AgyCommand::At(agy), &cache(&dir), now())
            .await
            .expect("a clean reading");
        assert_eq!(
            std::fs::read_to_string(marker).unwrap().trim(),
            "usage --json true"
        );
        assert_eq!(snap.session.as_ref().unwrap().utilization_pct, 51);
        assert_eq!(snap.weekly.as_ref().unwrap().utilization_pct, 37);
        assert_eq!(
            snap.third_party_session.as_ref().unwrap().utilization_pct,
            0
        );
        assert_eq!(snap.third_party_weekly.as_ref().unwrap().utilization_pct, 0);
        let [argon] = snap.model_pools.as_slice() else {
            panic!("{:?}", snap.model_pools);
        };
        assert_eq!(argon.name, "Gemini 4 Argon");
        assert_eq!(argon.window.utilization_pct, 100);
    }

    /// The exact `agy usage --json` shape from CLI 1.5.25 parses end to end:
    /// all four canonical windows, 0% used, and the epoch reset treated as
    /// "not reported" for the untouched Claude/GPT windows.
    #[tokio::test]
    async fn reads_the_real_1_5_25_usage_json() {
        let dir = TempDir::new().unwrap();
        let agy = script(
            dir.path(),
            "agy",
            &format!("cat <<'EOF'\n{REAL_USAGE_OUTPUT}\nEOF"),
        );
        let snap = quota_snapshot(&AgyCommand::At(agy), &cache(&dir), now())
            .await
            .expect("the real usage JSON is a clean reading");
        assert_eq!(snap.session.as_ref().unwrap().utilization_pct, 0);
        assert_eq!(snap.weekly.as_ref().unwrap().utilization_pct, 0);
        assert_eq!(
            snap.third_party_session.as_ref().unwrap().utilization_pct,
            0
        );
        assert_eq!(snap.third_party_weekly.as_ref().unwrap().utilization_pct, 0);
        assert_eq!(
            snap.weekly.as_ref().unwrap().resets_at,
            Some(
                DateTime::parse_from_rfc3339("2026-12-13T00:09:54Z")
                    .unwrap()
                    .with_timezone(&Utc)
            )
        );
        assert_eq!(snap.third_party_session.as_ref().unwrap().resets_at, None);
        assert_eq!(snap.third_party_weekly.as_ref().unwrap().resets_at, None);
    }

    /// Anything short of a summary we can use is no reading at all.
    #[tokio::test]
    async fn output_without_a_usable_summary_is_no_reading() {
        for output in [
            r#"{"status":"ERROR","command":{"data":{"groups":[]}}}"#,
            r#"{"status":"SUCCESS","command":{"name":"usage","data":{}}}"#,
            r#"{"status":"SUCCESS","command":{"data":{"groups":[{"name":"X","buckets":[{"id":"x-monthly","window":"monthly","remaining_fraction":0.5}]}]}}}"#,
            "not json",
        ] {
            let dir = TempDir::new().unwrap();
            let agy = printing(dir.path(), output);
            assert!(
                quota_snapshot(&AgyCommand::At(agy), &cache(&dir), now())
                    .await
                    .is_none(),
                "{output}"
            );
        }
    }

    #[tokio::test]
    async fn a_failing_or_oversized_run_is_no_reading() {
        for body in [
            format!("cat <<'EOF'\n{QUOTA_OUTPUT}\nEOF\nexit 1"),
            format!(
                "head -c {} /dev/zero | tr '\\0' ' '\ncat <<'EOF'\n{QUOTA_OUTPUT}\nEOF",
                crate::vendor::MAX_BODY_BYTES
            ),
        ] {
            let dir = TempDir::new().unwrap();
            let agy = script(dir.path(), "agy", &body);
            assert!(
                quota_snapshot(&AgyCommand::At(agy), &cache(&dir), now())
                    .await
                    .is_none()
            );
        }
    }

    /// A failed reading is not retried on every poll; a clean one is not held
    /// off at all.
    #[tokio::test]
    async fn a_failed_reading_is_not_repeated_inside_the_cooldown() {
        let dir = TempDir::new().unwrap();
        let store = cache(&dir);
        let count = dir.path().join("count");
        let agy = script(
            dir.path(),
            "agy",
            &format!("echo x >> '{}'; exit 1", count.display()),
        );
        let command = AgyCommand::At(agy);
        assert!(quota_snapshot(&command, &store, now()).await.is_none());
        let soon = now() + chrono::Duration::seconds(30);
        assert!(quota_snapshot(&command, &store, soon).await.is_none());
        // One attempt runs exactly one `agy usage --json`; the cooldown stops
        // the next attempt entirely.
        assert_eq!(std::fs::read_to_string(&count).unwrap().lines().count(), 1);
        let later = now() + chrono::Duration::seconds(COOLDOWN_SECS + 1);
        assert!(quota_snapshot(&command, &store, later).await.is_none());
        assert_eq!(std::fs::read_to_string(&count).unwrap().lines().count(), 2);
    }

    /// Only a failure holds the next reading off: how often a clean one is
    /// taken is the cache's business.
    #[tokio::test]
    async fn a_clean_reading_is_not_held_off() {
        let dir = TempDir::new().unwrap();
        let store = cache(&dir);
        let command = AgyCommand::At(printing(dir.path(), QUOTA_OUTPUT));
        assert!(quota_snapshot(&command, &store, now()).await.is_some());
        let soon = now() + chrono::Duration::seconds(30);
        assert!(quota_snapshot(&command, &store, soon).await.is_some());
    }

    /// A disabled bucket has no figure to show; it is left out instead of
    /// taking the rest of the reading down with it.
    #[test]
    fn a_disabled_bucket_is_left_out_of_the_reading() {
        let output = serde_json::json!({
            "status": "SUCCESS",
            "command": {"data": {"groups": [{"name": "Gemini Models", "buckets": [
                {"id": "gemini-5h", "window": "5h", "remaining_fraction": 0.5,
                 "reset_time": "2026-10-17T20:25:45Z"},
                {"id": "gemini-weekly", "window": "weekly", "disabled": true}
            ]}]}}
        });
        let summary = reshape_quota(&output).unwrap();
        assert_eq!(summary["groups"][0]["buckets"].as_array().unwrap().len(), 1);
        let snap = super::super::fetch::parse_quota_summary(&summary, String::new()).unwrap();
        assert_eq!(snap.session.unwrap().utilization_pct, 50);
        assert!(snap.weekly.is_none());
    }

    #[test]
    fn discovery_prefers_path_then_falls_back_to_local_bin() {
        let dir = TempDir::new().unwrap();
        let on_path = dir.path().join("bin");
        let home = dir.path().join("home");
        std::fs::create_dir_all(&on_path).unwrap();
        std::fs::create_dir_all(home.join(".local/bin")).unwrap();
        let fallback = script(&home.join(".local/bin"), "agy", "true");

        let path_var = std::env::join_paths([&on_path]).unwrap();
        assert_eq!(find_agy(&path_var, Some(&home)), Some(fallback.clone()));

        let first = script(&on_path, "agy", "true");
        assert_eq!(find_agy(&path_var, Some(&home)), Some(first));
        assert_eq!(find_agy("".as_ref(), None), None);
    }
}
