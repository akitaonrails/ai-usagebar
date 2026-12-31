//! LaunchAgent for "start at login". Writing the plist is enough: launchd
//! loads `~/Library/LaunchAgents` at the next login. We do not `launchctl
//! load` here — that would spawn a second copy of the already-running tray.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use super::RELAUNCH_ENV;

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

/// Register the LaunchAgent's job again, which starts whatever binary is now
/// on disk. `launchctl kickstart -k` is not enough: launchd may have pinned the
/// job to the old binary's code signature, and then it exits 0 but refuses to
/// start the new one. `true` means the helper started and owns the restart;
/// booting the job out ends a tray that is that job, so nothing later can be
/// reported back. `false` when this tray did not come from the job, our plist
/// is not the one we write for `exe`, or the helper could not be started.
pub fn restart_job(exe: &Path) -> bool {
    plist_path()
        .and_then(|plist| {
            restart_job_with(
                is_launchd_job(),
                Path::new("/bin/launchctl"),
                rustix::process::getuid().as_raw(),
                &plist,
                exe,
                // 250 ms apart.
                100,
            )
        })
        .is_some()
}

fn restart_job_with(
    is_job: bool,
    launchctl: &Path,
    uid: u32,
    plist: &Path,
    exe: &Path,
    attempts: u32,
) -> Option<Child> {
    if !is_job || !fs::read(plist).is_ok_and(|body| body == plist_body(exe).into_bytes()) {
        return None;
    }
    helper_command(launchctl, uid, plist, exe, attempts)
        .spawn()
        .ok()
}

/// launchd puts the job's label in `XPC_SERVICE_NAME`, and children inherit it.
/// So a copy that an earlier update started outside launchd also answers yes,
/// and its next update hands the tray back to the job.
fn comes_from_job(service_name: Option<&OsStr>) -> bool {
    service_name.is_some_and(|name| name == LABEL)
}

/// Takes the job out of launchd and puts it back, then starts the binary
/// itself if launchd never takes it, restoring `.old` (plus sibling CLI/TUI
/// `.old` backups) only when that binary fails to execute or is killed during
/// its initial startup window (status 126 and up within 2 seconds). Once the
/// fallback tray stays alive past that window, the helper exits so no stale
/// `/bin/sh` lingers to roll back a later signal or future update. It starts
/// with `set +e` because an exported `SHELLOPTS` can turn errexit on, which
/// would end it at the first failed command.
const RESTART_SCRIPT: &str = r#"# $1 launchctl  $2 gui/UID  $3 label  $4 plist  $5 exe  $6 attempts
set +e
"$1" bootout "$2/$3"
attempt=0
while [ "$attempt" -lt "$6" ]; do
  "$1" bootstrap "$2" "$4" && exit 0
  attempt=$((attempt + 1))
  /bin/sleep 0.25
done
(
  trap 'kill "$s" 2>/dev/null; exit 0' TERM
  /bin/sleep 2 &
  s=$!
  wait "$s" && kill -ALRM $$ 2>/dev/null
) &
watchdog=$!
trap 'exit 0' ALRM
"$5" &
pid=$!
wait "$pid"
status=$?
trap - ALRM
kill "$watchdog" 2>/dev/null
if [ "$status" -ge 126 ] && [ -e "$5.old" ]; then
  dir=${5%/*}
  /bin/mv -f -- "$5.old" "$5" || exit 1
  if [ "$dir" != "$5" ]; then
    for bin in ai-usagebar ai-usagebar-tui; do
      [ -e "$dir/$bin.old" ] && /bin/mv -f -- "$dir/$bin.old" "$dir/$bin"
    done
  fi
  exec "$5"
fi
"#;

fn helper_command(launchctl: &Path, uid: u32, plist: &Path, exe: &Path, attempts: u32) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", RESTART_SCRIPT, "ai-usagebar-restart"])
        .arg(launchctl)
        .arg(format!("gui/{uid}"))
        .arg(LABEL)
        .arg(plist)
        .arg(exe)
        .arg(attempts.to_string())
        .env(RELAUNCH_ENV, "1")
        .env_remove("SHELLOPTS")
        .env_remove("BASHOPTS")
        .env_remove("ENV")
        .env_remove("BASH_ENV")
        .env_remove("IFS")
        .env_remove("CDPATH")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // When the job's process ends, launchd kills the rest of its process
        // group; the helper must outlive that to finish.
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
    fs::write(&path, plist_body(&exe_path()?)).map_err(|error| error.to_string())
}

fn plist_body(exe: &Path) -> String {
    let exe = xml_escape(&exe.to_string_lossy());
    format!(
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
    )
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
    use std::os::unix::fs::PermissionsExt as _;
    use std::time::{Duration, Instant};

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

    const UID: u32 = 501;

    /// A temp directory with a fake `launchctl`, a fake tray and our plist. The
    /// scripts find their files next to themselves, so no path is quoted in them.
    struct Fixture {
        _dir: tempfile::TempDir,
        launchctl: PathBuf,
        plist: PathBuf,
        exe: PathBuf,
    }

    impl Fixture {
        /// `bootout` and `bootstrap` are the shell commands whose status the
        /// fake `launchctl` returns for that subcommand.
        fn new(bootout: &str, bootstrap: &str) -> Self {
            Self::named("apps", bootout, bootstrap)
        }

        fn named(subdir: &str, bootout: &str, bootstrap: &str) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let sub = dir.path().join(subdir);
            fs::create_dir(&sub).unwrap();
            let launchctl = sub.join("launchctl");
            write_script(
                &launchctl,
                &format!(
                    r#"d=${{0%/*}}
{{ printf '[%s]' "$@"; echo; }} >> "$d/calls"
case "$1" in
bootout) {bootout} ;;
bootstrap) {bootstrap} ;;
esac"#
                ),
            );
            let exe = sub.join("tray");
            write_script(
                &exe,
                &format!(r#"printf '%s %s' "${RELAUNCH_ENV}" "$0" > "${{0%/*}}/ran""#),
            );
            let plist = sub.join("tray.plist");
            fs::write(&plist, plist_body(&exe)).unwrap();
            Self {
                _dir: dir,
                launchctl,
                plist,
                exe,
            }
        }

        fn file(&self, name: &str) -> PathBuf {
            self.exe.with_file_name(name)
        }

        fn read(&self, name: &str) -> String {
            fs::read_to_string(self.file(name)).unwrap_or_default()
        }

        fn restart(&self, is_job: bool, attempts: u32) -> Option<Child> {
            restart_job_with(
                is_job,
                &self.launchctl,
                UID,
                &self.plist,
                &self.exe,
                attempts,
            )
        }

        /// Restart as the login job and wait for the helper to finish.
        fn restart_and_wait(&self, attempts: u32) {
            wait_for_helper(self.restart(true, attempts).expect("no helper started"));
        }

        fn calls(&self) -> Vec<String> {
            self.read("calls").lines().map(str::to_owned).collect()
        }

        fn bootout_call() -> String {
            format!("[bootout][gui/{UID}/{LABEL}]")
        }

        fn bootstrap_call(&self) -> String {
            format!("[bootstrap][gui/{UID}][{}]", self.plist.display())
        }

        fn relaunched_copy(&self) -> String {
            format!("1 {}", self.exe.display())
        }
    }

    fn write_script(path: &Path, body: &str) {
        fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
        set_mode(path, 0o755);
    }

    fn set_mode(path: &Path, mode: u32) {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn wait_for_helper(mut helper: Child) {
        let deadline = Instant::now() + Duration::from_secs(15);
        while helper.try_wait().unwrap().is_none() {
            if Instant::now() >= deadline {
                let _ = helper.kill();
                let _ = helper.wait();
                panic!("timed out waiting for the helper to exit");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn the_helper_registers_the_job_again_and_starts_nothing_itself() {
        let fixture = Fixture::new("true", "true");
        fixture.restart_and_wait(3);
        assert_eq!(
            fixture.calls(),
            [Fixture::bootout_call(), fixture.bootstrap_call()]
        );
        assert!(!fixture.file("ran").exists(), "a second tray was started");
    }

    #[test]
    fn a_bootstrap_launchd_refuses_at_first_is_retried() {
        let fixture = Fixture::new(
            "true",
            r#"[ "$(/usr/bin/grep -c bootstrap "$d/calls")" -gt 2 ]"#,
        );
        fixture.restart_and_wait(5);
        let bootstrap = fixture.bootstrap_call();
        assert_eq!(
            fixture.calls(),
            [
                Fixture::bootout_call(),
                bootstrap.clone(),
                bootstrap.clone(),
                bootstrap
            ]
        );
        assert!(!fixture.file("ran").exists(), "a second tray was started");
    }

    #[test]
    fn a_job_launchd_never_takes_back_is_started_directly_with_the_relaunch_flag() {
        let fixture = Fixture::new("true", "false");
        fixture.restart_and_wait(2);
        let bootstrap = fixture.bootstrap_call();
        assert_eq!(
            fixture.calls(),
            [Fixture::bootout_call(), bootstrap.clone(), bootstrap]
        );
        assert_eq!(fixture.read("ran"), fixture.relaunched_copy());
    }

    #[test]
    fn a_failed_bootout_does_not_stop_the_bootstrap() {
        let fixture = Fixture::new("false", "true");
        fixture.restart_and_wait(2);
        assert_eq!(
            fixture.calls(),
            [Fixture::bootout_call(), fixture.bootstrap_call()]
        );
    }

    #[test]
    fn an_inherited_errexit_does_not_end_the_helper_early() {
        let fixture = Fixture::new("false", "true");
        let helper = helper_command(&fixture.launchctl, UID, &fixture.plist, &fixture.exe, 2)
            .env("SHELLOPTS", "errexit")
            .spawn()
            .unwrap();
        wait_for_helper(helper);
        assert_eq!(
            fixture.calls(),
            [Fixture::bootout_call(), fixture.bootstrap_call()]
        );
    }

    #[test]
    fn paths_reach_launchctl_and_the_shell_untouched() {
        let fixture = Fixture::named(r#"it's a "new" $(echo dir) `x`"#, "true", "false");
        fixture.restart_and_wait(1);
        assert_eq!(
            fixture.calls(),
            [Fixture::bootout_call(), fixture.bootstrap_call()]
        );
        assert_eq!(fixture.read("ran"), fixture.relaunched_copy());
    }

    #[test]
    fn an_update_that_cannot_run_is_replaced_by_the_previous_tray() {
        for (broken, mode) in [("exit 0", 0o644), ("kill -9 $$", 0o755)] {
            let fixture = Fixture::new("true", "false");
            write_script(&fixture.file("tray.old"), r#"echo old > "${0%/*}/ran""#);
            write_script(&fixture.exe, broken);
            set_mode(&fixture.exe, mode);
            fixture.restart_and_wait(1);
            assert_eq!(fixture.read("ran"), "old\n", "{broken}");
            assert!(!fixture.file("tray.old").exists(), "{broken}");
            assert!(fixture.read("tray").contains("echo old"), "{broken}");
        }
    }

    #[test]
    fn an_update_that_ran_and_exited_is_left_in_place() {
        for status in [0, 1] {
            let fixture = Fixture::new("true", "false");
            write_script(&fixture.file("tray.old"), r#"echo old > "${0%/*}/ran""#);
            write_script(&fixture.exe, &format!("exit {status}"));
            fixture.restart_and_wait(1);
            assert!(!fixture.file("ran").exists(), "exit {status}");
            assert!(fixture.file("tray.old").exists(), "exit {status}");
            assert!(fixture.read("tray").contains(&format!("exit {status}")));
        }
    }

    #[test]
    fn the_helper_leads_its_own_process_group() {
        // Ask the kernel, not `ps`: it is setuid, so the Nix sandbox refuses it.
        // The helper has to be alive for that, so `bootout` holds it.
        let fixture = Fixture::new(
            r#"i=0
while [ ! -e "$d/release" ] && [ "$i" -lt 200 ]; do
    /bin/sleep 0.05
    i=$((i + 1))
done"#,
            "true",
        );
        let helper = fixture.restart(true, 1).expect("no helper started");
        let pid = rustix::process::Pid::from_child(&helper);
        let group = rustix::process::getpgid(Some(pid));
        fs::write(fixture.file("release"), "").unwrap();
        wait_for_helper(helper);
        assert_eq!(group, Ok(pid));
    }

    #[test]
    fn the_restart_does_not_wait_for_the_copy_it_starts() {
        let fixture = Fixture::new("true", "false");
        write_script(
            &fixture.exe,
            r#"d=${0%/*}
i=0
while [ ! -e "$d/release" ] && [ "$i" -lt 600 ]; do
    /bin/sleep 0.05
    i=$((i + 1))
done
: > "$d/finished""#,
        );
        let helper = fixture.restart(true, 1).expect("no helper started");
        assert!(!fixture.file("finished").exists(), "the restart waited");
        fs::write(fixture.file("release"), "").unwrap();
        wait_for_helper(helper);
        assert!(fixture.file("finished").exists());
    }

    #[test]
    fn the_helper_exits_after_startup_so_a_later_kill_cannot_roll_back() {
        let fixture = Fixture::new("true", "false");
        write_script(&fixture.file("tray.old"), r#"echo old > "${0%/*}/ran""#);
        write_script(
            &fixture.exe,
            r#"d=${0%/*}
printf '%s' "$$" > "$d/pid"
/bin/sleep 30"#,
        );
        let helper = fixture.restart(true, 1).expect("no helper started");
        // The helper must finish after the startup window while the fallback
        // copy is still running.
        wait_for_helper(helper);
        let pid: i32 = fixture
            .read("pid")
            .trim()
            .parse()
            .expect("tray pid written");
        let child = rustix::process::Pid::from_raw(pid).expect("nonzero pid");
        assert!(
            rustix::process::test_kill_process(child).is_ok(),
            "fallback tray should still be running when helper exits"
        );
        // Killing the tray later must NOT trigger a rollback even if `.old` is present.
        let _ = rustix::process::kill_process(child, rustix::process::Signal::KILL);
        std::thread::sleep(Duration::from_millis(100));
        assert!(
            !fixture.file("ran").exists(),
            "stale helper rolled back a later kill"
        );
        assert!(
            fixture.file("tray.old").exists(),
            "tray.old should be untouched"
        );
    }

    #[test]
    fn a_fallback_rollback_also_restores_sibling_cli_and_tui_binaries() {
        let fixture = Fixture::new("true", "false");
        write_script(&fixture.file("tray.old"), r#"echo old > "${0%/*}/ran""#);
        fs::write(fixture.file("ai-usagebar"), b"cli-v2").unwrap();
        fs::write(fixture.file("ai-usagebar.old"), b"cli-v1").unwrap();
        fs::write(fixture.file("ai-usagebar-tui"), b"tui-v2").unwrap();
        fs::write(fixture.file("ai-usagebar-tui.old"), b"tui-v1").unwrap();
        write_script(&fixture.exe, "kill -9 $$");
        fixture.restart_and_wait(1);
        assert_eq!(fixture.read("ran"), "old\n");
        assert_eq!(fs::read(fixture.file("ai-usagebar")).unwrap(), b"cli-v1");
        assert_eq!(
            fs::read(fixture.file("ai-usagebar-tui")).unwrap(),
            b"tui-v1"
        );
        assert!(!fixture.file("ai-usagebar.old").exists());
        assert!(!fixture.file("ai-usagebar-tui.old").exists());
    }

    #[test]
    fn nothing_starts_unless_the_tray_is_the_job_our_plist_describes() {
        let refuses = |case: &str, is_job: bool, plist: Option<Vec<u8>>| {
            let fixture = Fixture::new("true", "true");
            match plist {
                Some(bytes) if bytes.is_empty() => fs::remove_file(&fixture.plist).unwrap(),
                Some(bytes) => fs::write(&fixture.plist, bytes).unwrap(),
                None => {}
            }
            assert!(fixture.restart(is_job, 1).is_none(), "{case}");
            assert!(fixture.calls().is_empty(), "{case}");
            assert!(!fixture.file("ran").exists(), "{case}");
        };
        refuses("not the job", false, None);
        refuses("missing", true, Some(Vec::new()));
        refuses("not UTF-8", true, Some(vec![0xff, 0xfe, 0x00]));

        // These depend on the fixture's own exe path.
        type Edit = fn(&Path) -> String;
        let edits: [(&str, Edit); 3] = [
            ("hand-edited", |exe| {
                plist_body(exe).replace("Interactive", "Background")
            }),
            ("another exe", |exe| {
                plist_body(&exe.with_file_name("other"))
            }),
            ("a prefix of our exe", |exe| {
                plist_body(&exe.with_file_name("tra"))
            }),
        ];
        for (case, edit) in edits {
            let fixture = Fixture::new("true", "true");
            fs::write(&fixture.plist, edit(&fixture.exe)).unwrap();
            assert!(fixture.restart(true, 1).is_none(), "{case}");
            assert!(fixture.calls().is_empty(), "{case}");
            assert!(!fixture.file("ran").exists(), "{case}");
        }
    }

    #[test]
    fn the_plist_names_a_path_with_xml_characters_exactly() {
        let dir = tempfile::tempdir().unwrap();
        let plist = dir.path().join("tray.plist");
        let exe = r#"/tmp/a & <b> "c" &amp;/tray"#;
        fs::write(&plist, plist_body(Path::new(exe))).unwrap();
        let output = Command::new("/usr/bin/plutil")
            .args(["-extract", "ProgramArguments.0", "raw", "-o", "-"])
            .arg(&plist)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), format!("{exe}\n"));
    }
}
