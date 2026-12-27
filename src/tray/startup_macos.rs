//! LaunchAgent for "start at login". Writing the plist is enough: launchd
//! loads `~/Library/LaunchAgents` at the next login. We do not `launchctl
//! load` here — that would spawn a second copy of the already-running tray.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const LABEL: &str = "com.akitaonrails.ai-usagebar-tray";

pub fn is_enabled() -> bool {
    plist_path().is_some_and(|path| path.is_file())
}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    if enabled {
        write_plist()
    } else {
        remove_plist()
    }
}

/// Whether this tray was started from (or inherited) our LaunchAgent job.
pub fn is_launchd_job() -> bool {
    comes_from_job(std::env::var_os("XPC_SERVICE_NAME").as_deref())
}

/// Have launchd restart the LaunchAgent's job, which starts whatever binary is
/// now on disk. launchd ends a running job first, so a tray that is that job
/// does not come back from this call. `false` when this tray did not come from
/// the job, or launchd refused (the job is no longer loaded).
pub fn restart_job() -> bool {
    is_launchd_job()
        && restart_command(rustix::process::getuid().as_raw())
            .status()
            .is_ok_and(|status| status.success())
}

/// launchd puts the job's label in `XPC_SERVICE_NAME`, and children inherit it.
/// So a copy that an earlier update started outside launchd also answers yes,
/// and its next update hands the tray back to the job.
fn comes_from_job(service_name: Option<&OsStr>) -> bool {
    service_name.is_some_and(|name| name == LABEL)
}

fn restart_command(uid: u32) -> Command {
    let mut command = Command::new("/bin/launchctl");
    command
        .args(["kickstart", "-k"])
        .arg(format!("gui/{uid}/{LABEL}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // When the job's process ends, launchd kills the rest of its process
        // group; launchctl must outlive that to finish the request.
        .process_group(0);
    command
}

fn plist_path() -> Option<PathBuf> {
    crate::cache::home_dir().ok().map(|home| {
        home.join("Library/LaunchAgents")
            .join(format!("{LABEL}.plist"))
    })
}

fn exe_path() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|error| error.to_string())
}

fn write_plist() -> Result<(), String> {
    let path = plist_path().ok_or("could not resolve home")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    }
    let exe = exe_path()?;
    let exe = xml_escape(&exe.to_string_lossy());
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#
    );
    fs::write(&path, body).map_err(|error| error.to_string())
}

fn remove_plist() -> Result<(), String> {
    let Some(path) = plist_path() else {
        return Ok(());
    };
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_tray_from_the_login_job_goes_back_to_launchd() {
        assert!(comes_from_job(Some(OsStr::new(LABEL))));
        // Started from a terminal, or by opening the app in Finder.
        for other in [
            "0",
            "application.com.akitaonrails.ai-usagebar-tray.1234.5678",
        ] {
            assert!(!comes_from_job(Some(OsStr::new(other))), "{other}");
        }
        assert!(!comes_from_job(None));
    }

    #[test]
    fn the_restart_replaces_the_job_in_the_users_own_session() {
        let command = restart_command(501);
        assert_eq!(command.get_program(), "/bin/launchctl");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            [
                "kickstart",
                "-k",
                "gui/501/com.akitaonrails.ai-usagebar-tray"
            ]
        );
    }
}
