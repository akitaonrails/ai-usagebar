//! SuperGrok (xAI subscription OAuth) usage through the official Grok Build
//! CLI's billing surface.
//!
//! Three transports for the usage figures, plus one for banked resets:
//! - `direct` — one HTTPS call to `cli-chat-proxy.grok.com/v1/billing`, the
//!   billing endpoint the official Grok CLI uses for `/usage`, with the
//!   login's `key` (needed since grok CLI 1.0.13 dropped the ACP extension;
//!   primary path). This route is not published on docs.x.ai.
//! - `cli_usage` — the CLI's documented `grok usage --json` (first fallback).
//!   Grok Build 2.x signs in through a unified session the proxy rejects;
//!   this reads the pool through that sign-in.
//! - `acp` — the CLI's `x.ai/billing` ACP extension (fallback for CLI builds
//!   where the proxy endpoint is unreachable or reshaped).
//! - `resets` — `grok.com` `ConsumerUiSvc/GetRemainingResets`, a gRPC-Web
//!   call authenticated with the same `key`. Failures are swallowed: a
//!   broken extra call must not take the usage figures with it.
//!
//! ai-usagebar never copies, caches, refreshes, or writes Grok tokens. The
//! `key` exists only inside the outgoing Authorization headers of those
//! requests; login files are read solely as bytes (key lookup or one-way
//! cache-scope digest) and account selection, OIDC rotation, and
//! `auth.json.lock` stay with Grok Build.
//!
//! Distinct from the `grok` vendor, which reads **prepaid Management API**
//! balance with a management key — SuperGrok is the subscription quota path.

pub mod acp;
pub mod cli_usage;
pub mod direct;
pub mod fetch;
mod resets;
pub mod scope;
pub mod types;
pub mod vendor;

pub use fetch::{FetchOutcome, fetch_snapshot};

use std::path::Path;
use std::process::Stdio;

use crate::error::AppError;

/// The trusted Grok Build binary, the way every CLI transport here runs it:
/// directly (never through a shell), without other vendors' secrets in its
/// environment, with stderr discarded — its diagnostics can contain local
/// paths or provider details, and answers arrive on stdout — and ended if
/// the caller gives up on it.
fn grok_command(grok_binary: &Path) -> tokio::process::Command {
    let mut command = tokio::process::Command::new(grok_binary);
    command.stderr(Stdio::null()).kill_on_drop(true);
    for var in crate::vendor::vendor_secret_env_vars_to_remove(&["XAI_API_KEY", "GROK_API_KEY"]) {
        command.env_remove(var);
    }
    // The tray is a GUI process: a console child would open its own window,
    // take the foreground and close the popover on every refresh.
    #[cfg(windows)]
    command.creation_flags(crate::process::CREATE_NO_WINDOW);
    command
}

/// A start failure names the fix without echoing the configured path.
fn spawn_error(error: std::io::Error) -> AppError {
    if error.kind() == std::io::ErrorKind::NotFound {
        AppError::Credentials(
            "official Grok Build CLI not found; install it or set [supergrok] grok_binary".into(),
        )
    } else {
        AppError::Other("failed to start the configured Grok Build CLI".into())
    }
}

/// Resolve the Grok Build executable to run.
///
/// An explicit `[supergrok] grok_binary` override runs as configured, with no
/// fallback. When `grok_binary` is still the default `$GROK_HOME/bin/grok` and
/// that path is absent — Grok Build 2.x on the unified channel links
/// `~/.local/bin/grok` into `$GROK_HOME/downloads/agent-host-…` without
/// creating `$GROK_HOME/bin/grok` — accept `~/.local/bin/grok` only when its
/// canonical target is a regular file inside `$GROK_HOME` or `~/.grok`.
/// `PATH` is never searched, and an unrelated `~/.local/bin/grok` is ignored.
pub(crate) fn resolve_grok_binary(grok_binary: &Path) -> std::path::PathBuf {
    if grok_binary.is_file() || grok_binary != crate::config::default_grok_binary() {
        return grok_binary.to_path_buf();
    }
    let Ok(home) = crate::cache::home_dir() else {
        return grok_binary.to_path_buf();
    };
    let grok_home = std::env::var_os("GROK_HOME")
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".grok"));
    trusted_unified_grok_in(&home, &grok_home).unwrap_or_else(|| grok_binary.to_path_buf())
}

fn trusted_unified_grok_in(home: &Path, grok_home: &Path) -> Option<std::path::PathBuf> {
    let executable = if cfg!(windows) { "grok.exe" } else { "grok" };
    let candidate = home.join(".local").join("bin").join(executable);
    let resolved = std::fs::canonicalize(&candidate).ok()?;
    if !resolved.is_file() {
        return None;
    }
    let inside_grok_home = [grok_home.to_path_buf(), home.join(".grok")]
        .into_iter()
        .filter_map(|root| std::fs::canonicalize(root).ok())
        .any(|root| resolved.starts_with(&root));
    inside_grok_home.then_some(candidate)
}

#[cfg(test)]
mod guard_tests {
    #[cfg(unix)]
    #[test]
    fn unified_local_bin_grok_is_trusted_only_when_linked_inside_grok_home() {
        let td = tempfile::TempDir::new().unwrap();
        let home = td.path().join("home");
        let grok_home = home.join(".grok");
        let downloads = grok_home.join("downloads");
        let local_bin = home.join(".local/bin");
        let outside = td.path().join("outside");
        std::fs::create_dir_all(&downloads).unwrap();
        std::fs::create_dir_all(&local_bin).unwrap();
        std::fs::create_dir_all(&outside).unwrap();

        let real_agent = downloads.join("agent-host-2.0.25-linux-x86_64");
        std::fs::write(&real_agent, "#!/bin/sh\n").unwrap();
        let candidate = local_bin.join("grok");
        std::os::unix::fs::symlink(&real_agent, &candidate).unwrap();
        assert_eq!(
            super::trusted_unified_grok_in(&home, &grok_home),
            Some(candidate.clone())
        );

        std::fs::remove_file(&candidate).unwrap();
        let unrelated = outside.join("grok");
        std::fs::write(&unrelated, "#!/bin/sh\n").unwrap();
        std::os::unix::fs::symlink(&unrelated, &candidate).unwrap();
        assert_eq!(super::trusted_unified_grok_in(&home, &grok_home), None);
    }
    /// Both outgoing calls here carry the login's long-lived key, so neither
    /// may take its host from the environment — an ambient variable in
    /// whatever session Waybar inherited would choose where the key goes.
    ///
    /// One test over the whole module rather than a copy inside each file:
    /// `direct.rs` and `resets.rs` each grew their own, and a third endpoint
    /// would have grown a third. A new file is covered the moment it lands.
    #[test]
    fn no_credential_bearing_request_takes_its_host_from_the_environment() {
        let mut offenders = Vec::new();
        for file in crate::guard::rs_files_in("src/supergrok") {
            let source = std::fs::read_to_string(&file).expect("readable module");
            let production = crate::guard::production_code(&source);
            if production.contains("Authorization") && production.contains("env::var") {
                offenders.push(file.display().to_string());
            }
        }
        assert!(
            offenders.is_empty(),
            "a request carrying the login key must use a fixed host; tests reach \
             the seam through an explicit parameter. Found: {offenders:#?}"
        );
    }
}
