//! Release check, download, verification and binary swap for the Windows and
//! macOS trays.
//!
//! Compiled on every OS so Linux CI exercises the release-check logic; only
//! the tray hosts call it, hence the `dead_code` allowance elsewhere. Runs on
//! the worker thread; the pure decisions (version compare, asset selection,
//! sha256, the rename dance) live in `crate::update` so they are unit-tested
//! on every OS. This file is only the glue around `reqwest` and the process's
//! own paths.

#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::update::{
    BINARIES, Download, LOCAL_FEED, MAX_ASSET_BYTES, Release, SwapRollback, current_arch,
    current_os, download_url_allowed, installed_name, is_newer, latest_release_url, parse_release,
    parse_sha256_sidecar, select_downloads, self_update_blocker, stage_swap_with_rollback,
    staging_dir, verify_sha256,
};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);
/// A sha256 sidecar is one line; anything bigger is not ours.
const MAX_SIDECAR_BYTES: usize = 4 * 1024;
/// The release JSON carries every asset and the release notes: about 100 KB
/// today, so the vendor body cap leaves room to grow without trusting the
/// server's length.
const MAX_RELEASE_BYTES: usize = crate::vendor::MAX_BODY_BYTES;
/// GitHub asks for a User-Agent; naming the version helps them and us.
const USER_AGENT: &str = concat!("ai-usagebar-tray/", env!("CARGO_PKG_VERSION"));

/// One client lives as long as the tray. It keeps no idle connections: checks are an hour or a
/// click apart, and a pooled connection the server had already closed failed the next manual
/// check with "error sending request" (the retry, on a fresh connection, worked).
pub fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(DOWNLOAD_TIMEOUT)
        .connect_timeout(REQUEST_TIMEOUT)
        .pool_max_idle_per_host(0)
        .build()
        .map_err(|e| format!("could not build the update HTTP client: {e}"))
}

/// Ask GitHub for the latest release. `Ok(None)` means "up to date" (or a
/// prerelease/draft, which the tray never offers).
pub async fn check(
    client: &reqwest::Client,
    current_version: &str,
) -> Result<Option<Release>, String> {
    let Some(url) = latest_release_url() else {
        return Err("this build names no GitHub repository to check".into());
    };
    check_at(client, &url, current_version).await
}

/// [`check`] against an explicit URL. The test seam: `latest_release_url` is a
/// compile-time constant pointing at the real repository, so without this a
/// test of the response handling would have to reach GitHub.
pub async fn check_at(
    client: &reqwest::Client,
    url: &str,
    current_version: &str,
) -> Result<Option<Release>, String> {
    let response = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .timeout(REQUEST_TIMEOUT)
        .send()
        .await
        .map_err(|e| format!("release check failed: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("release check returned HTTP {}", status.as_u16()));
    }
    let body = crate::vendor::read_body_capped(response, MAX_RELEASE_BYTES)
        .await
        .map_err(|e| format!("release check body unreadable: {e}"))?;
    let release = match parse_release(&String::from_utf8_lossy(&body)) {
        Ok(release) => release,
        Err(reason) if reason.contains("prerelease") || reason.contains("draft") => {
            return Ok(None);
        }
        Err(reason) => return Err(reason),
    };
    if is_newer(current_version, &release.version) {
        Ok(Some(release))
    } else {
        Ok(None)
    }
}

/// Whether "Install" can work for `release` here: it ships this OS and
/// architecture, this copy is not owned by a package manager or a cargo build
/// ([`self_update_blocker`]), and the directory holding it is writable. A
/// root-owned `/usr/local/bin` fails the last check; in every case the popover
/// offers the release page instead of an install that cannot land.
pub fn installable(release: &Release) -> bool {
    if cfg!(debug_assertions) && LOCAL_FEED.is_none() {
        return false;
    }
    select_downloads(release, current_os(), current_arch()).is_ok()
        && blocker().is_none()
        && install_dir().is_ok_and(|dir| dir_is_writable(&dir))
}

/// [`self_update_blocker`] for the running process.
fn blocker() -> Option<&'static str> {
    let exe = std::env::current_exe().ok()?;
    if bundle_is_homebrew_managed(&exe) {
        return Some("managed by Homebrew. Run brew upgrade --cask ai-usagebar");
    }
    self_update_blocker(&exe, is_link(&exe), Path::is_file)
}

pub fn homebrew_managed() -> bool {
    std::env::current_exe().is_ok_and(|exe| bundle_is_homebrew_managed(&exe))
}

fn bundle_is_homebrew_managed(exe: &Path) -> bool {
    exe.parent()
        .filter(|dir| dir.ends_with("Contents/MacOS"))
        .and_then(Path::parent)
        .is_some_and(|contents| {
            std::fs::read(contents.join("Resources/update-owner"))
                .is_ok_and(|owner| owner == b"homebrew\n")
        })
}

fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

/// A plain file, not a link to one: only those are ours to replace.
fn is_regular_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_file())
}

fn dir_is_writable(dir: &Path) -> bool {
    tempfile::NamedTempFile::new_in(dir).is_ok()
}

/// Result of swapping a verified release onto disk: the tray executable to
/// relaunch plus the rollback plan in case spawning it fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledUpdate {
    pub exe: PathBuf,
    pub rollback: SwapRollback,
}

/// Download every asset the release ships for this machine, verify each
/// against its sha256 sidecar, then swap the binaries beside the running
/// exe. Returns the path of the new tray exe to relaunch and a rollback plan.
///
/// Windows replaces all three binaries, as its zip installed all three. Off
/// Windows the CLI and TUI are replaced only when they already sit beside the
/// tray: a new executable in a `PATH` directory could shadow the copy the user
/// installed elsewhere (`cargo install`, Homebrew).
pub async fn install(
    client: &reqwest::Client,
    release: &Release,
) -> Result<InstalledUpdate, String> {
    if cfg!(debug_assertions) && LOCAL_FEED.is_none() {
        return Err("This is a development build; rebuild from source to update.".into());
    }
    if let Some(reason) = blocker() {
        return Err(format!("This copy is {reason}."));
    }
    let os = current_os();
    let install_dir = install_dir()?;
    let cache_root = crate::cache::xdg_cache_dir()
        .map_err(|e| e.to_string())?
        .join("ai-usagebar");
    let staging = staging_dir(&cache_root, &release.version);
    std::fs::create_dir_all(&staging)
        .map_err(|e| format!("could not create {}: {e}", staging.display()))?;

    let downloads = select_downloads(release, os, current_arch())?;
    let mut staged = Vec::with_capacity(downloads.len());
    for download in &downloads {
        let name = installed_name(download.binary, os);
        let tray = download.binary == BINARIES[0];
        if os != "windows" && !tray && !is_regular_file(&install_dir.join(&name)) {
            continue;
        }
        let path = fetch_and_verify(client, download, &staging).await?;
        make_executable(&path)?;
        staged.push((name, path));
    }
    let rollback = stage_swap_with_rollback(&install_dir, &staged)?;
    let _ = std::fs::remove_dir_all(&staging);
    Ok(InstalledUpdate {
        exe: install_dir.join(installed_name(BINARIES[0], os)),
        rollback,
    })
}

/// The download lands as a plain 0600 file; the swapped binary must run.
#[cfg(unix)]
fn make_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("could not mark {} executable: {e}", path.display()))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<(), String> {
    Ok(())
}

async fn fetch_and_verify(
    client: &reqwest::Client,
    download: &Download,
    staging: &Path,
) -> Result<PathBuf, String> {
    let sidecar = fetch_bytes(client, &download.sha256.url, MAX_SIDECAR_BYTES as u64).await?;
    let expected = parse_sha256_sidecar(&String::from_utf8_lossy(&sidecar))?;
    let bytes = fetch_bytes(client, &download.exe.url, MAX_ASSET_BYTES).await?;
    let path = staging.join(&download.exe.name);
    crate::cache::atomic_write(&path, &bytes).map_err(|e| e.to_string())?;
    verify_sha256(&path, &expected)?;
    Ok(path)
}

async fn fetch_bytes(client: &reqwest::Client, url: &str, cap: u64) -> Result<Vec<u8>, String> {
    if !download_url_allowed(url) {
        return Err("refusing a non-HTTPS download".into());
    }
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("download failed: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("download returned HTTP {}", status.as_u16()));
    }
    let cap = usize::try_from(cap).unwrap_or(usize::MAX);
    crate::vendor::read_body_capped(response, cap)
        .await
        .map_err(|e| format!("download body failed: {e}"))
}

/// Directory of the running exe; the update replaces siblings there.
pub fn install_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current exe unknown: {e}"))?;
    exe.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "current exe has no parent directory".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cask_bundles_are_homebrew_managed() {
        let dir = tempfile::tempdir().unwrap();
        let contents = dir.path().join("custom appdir/AI Usage.app/Contents");
        let resources = contents.join("Resources");
        std::fs::create_dir_all(&resources).unwrap();
        let exe = contents.join("MacOS/ai-usagebar-tray");
        let owner = resources.join("update-owner");

        assert!(!bundle_is_homebrew_managed(&exe));
        std::fs::write(&owner, b"self\n").unwrap();
        assert!(!bundle_is_homebrew_managed(&exe));
        std::fs::write(&owner, b"homebrew\n").unwrap();
        assert!(bundle_is_homebrew_managed(&exe));
        assert!(!bundle_is_homebrew_managed(
            &dir.path().join("ai-usagebar-tray")
        ));
    }

    fn release_json(tag: &str, prerelease: bool) -> String {
        format!(
            r#"{{"tag_name":"{tag}","prerelease":{prerelease},"draft":false,
                "html_url":"https://github.com/akitaonrails/ai-usagebar/releases/tag/{tag}",
                "assets":[
                  {{"name":"ai-usagebar-tray-windows-x86_64.exe","browser_download_url":"https://github.com/x/y/a.exe","size":10}},
                  {{"name":"ai-usagebar-tray-windows-x86_64.exe.sha256","browser_download_url":"https://github.com/x/y/a.exe.sha256","size":80}}
                ]}}"#
        )
    }

    /// A newer stable release is offered.
    #[tokio::test]
    async fn a_newer_release_is_reported() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/latest")
            .with_status(200)
            .with_body(release_json("v9.9.9", false))
            .create_async()
            .await;
        let found = check_at(
            &http_client().unwrap(),
            &format!("{}/latest", server.url()),
            "1.0.0",
        )
        .await
        .unwrap();
        assert_eq!(found.map(|r| r.version), Some("9.9.9".to_string()));
    }

    /// The tray must never offer a prerelease: `parse_release` refuses it and
    /// `check` turns that into "nothing to do", not an error the UI shows.
    #[tokio::test]
    async fn a_prerelease_is_not_an_update_and_not_an_error() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/latest")
            .with_status(200)
            .with_body(release_json("v9.9.9", true))
            .create_async()
            .await;
        let found = check_at(
            &http_client().unwrap(),
            &format!("{}/latest", server.url()),
            "1.0.0",
        )
        .await
        .unwrap();
        assert!(found.is_none(), "{found:?}");
    }

    /// The same version is not an update.
    #[tokio::test]
    async fn the_running_version_is_not_an_update() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/latest")
            .with_status(200)
            .with_body(release_json("v1.0.0", false))
            .create_async()
            .await;
        let found = check_at(
            &http_client().unwrap(),
            &format!("{}/latest", server.url()),
            "1.0.0",
        )
        .await
        .unwrap();
        assert!(found.is_none(), "{found:?}");
    }

    /// A rate-limited or broken API is an error naming the status, and never a
    /// silent "up to date" that would hide a stuck updater.
    #[tokio::test]
    async fn a_failed_release_check_reports_the_status() {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/latest")
            .with_status(403)
            .with_body("rate limited")
            .create_async()
            .await;
        let err = check_at(
            &http_client().unwrap(),
            &format!("{}/latest", server.url()),
            "1.0.0",
        )
        .await
        .unwrap_err();
        assert!(err.contains("403"), "{err}");
        // The upstream body may name the account; it must not reach the UI.
        assert!(!err.contains("rate limited"), "{err}");
    }

    /// Answer one request with a chunked body of `len` bytes and keep the
    /// connection open without the final chunk, like a server that never stops
    /// streaming. A plain thread: the crate's tokio has no `net` feature.
    fn endless_chunked_server(len: usize) -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let Ok((mut socket, _)) = listener.accept() else {
                return;
            };
            let _ = socket.read(&mut [0u8; 4096]);
            let head = format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{len:x}\r\n");
            let _ = socket.write_all(head.as_bytes());
            let _ = socket.write_all(&vec![b'x'; len]);
            let _ = socket.write_all(b"\r\n");
            std::thread::park();
        });
        format!("http://{addr}/latest")
    }

    /// A release body past the cap fails as soon as the cap is crossed, without
    /// waiting for a body that never ends or buffering all of it.
    #[tokio::test]
    async fn an_oversized_release_body_is_refused_before_it_ends() {
        let url = endless_chunked_server(MAX_RELEASE_BYTES + 1);
        let err = tokio::time::timeout(
            Duration::from_secs(5),
            check_at(&http_client().unwrap(), &url, "1.0.0"),
        )
        .await
        .expect("the cap should stop the read before the request timeout")
        .unwrap_err();
        assert!(err.contains("exceeds"), "{err}");
    }
}
