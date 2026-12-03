//! Waybar JSON output: `{text, tooltip, class}`.
//!
//! Per the project's contract (claudebar's CLAUDE.md), the widget MUST always
//! exit 0. This struct + its serializer never panic on valid input; the
//! callers handle the "always emit something" invariant.

use serde::Serialize;

/// Waybar refresh signal used by the sample module config (`signal: 13`).
pub const REFRESH_SIGNAL: &str = "-RTMIN+13";

/// Process name used for best-effort refreshes after cycling/saving settings.
pub const PROCESS_NAME: &str = "waybar";

/// Best-effort Waybar refresh. Failing is harmless when Waybar is not running.
///
/// Shells out to `pkill -RTMIN+13 waybar` on Unix except macOS, which does not
/// support this real-time signal. On macOS and non-Unix platforms the call is
/// a no-op; native frontends refresh on their own polling interval instead.
/// The best-effort child must not read from or write into the caller's TUI.
pub fn request_refresh() {
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("pkill")
            .args([REFRESH_SIGNAL, PROCESS_NAME])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct WaybarOutput {
    pub text: String,
    pub tooltip: String,
    pub class: Class,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    Low,
    Mid,
    High,
    Critical,
}

impl From<crate::pacing::PaceSeverity> for Class {
    fn from(s: crate::pacing::PaceSeverity) -> Self {
        match s {
            crate::pacing::PaceSeverity::Low => Class::Low,
            crate::pacing::PaceSeverity::Mid => Class::Mid,
            crate::pacing::PaceSeverity::High => Class::High,
            crate::pacing::PaceSeverity::Critical => Class::Critical,
        }
    }
}

impl WaybarOutput {
    /// One-line JSON suitable for Waybar `return-type: "json"`.
    pub fn to_json_line(&self) -> String {
        // serde_json never produces newlines for `to_string`; the trailing
        // `\n` is what Waybar splits on.
        format!("{}\n", serde_json::to_string(self).unwrap_or_default())
    }

    /// Fallback for catastrophic errors — claudebar's `die()` (claudebar:177-185).
    /// Always produces a valid Waybar JSON document.
    pub fn error(msg: &str) -> Self {
        Self {
            text: "⚠".into(),
            tooltip: msg.into(),
            class: Class::Critical,
        }
    }

    /// Neutral "Loading…" widget — claudebar's `loading_network`
    /// (claudebar:190-196). Used when a transient network failure leaves us
    /// with no usable cache.
    pub fn loading(prefix_icon: Option<&str>) -> Self {
        let text = match prefix_icon {
            Some(ic) if !ic.is_empty() => format!("{ic} Loading…"),
            _ => "Loading…".to_string(),
        };
        Self {
            text,
            tooltip: "Usage data is waiting for network.\nWill retry on the next Waybar update."
                .into(),
            class: Class::Low,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pacing::PaceSeverity;

    #[cfg(unix)]
    fn refresh_in_subprocess(with_pkill: bool) -> (std::process::Output, Option<String>) {
        let directory = tempfile::tempdir().unwrap();
        let record = directory.path().join("invocation");
        if with_pkill {
            crate::test_support::write_script(
                &directory.path().join("pkill"),
                r#"printf '%s\n' "$@" > "$AI_USAGEBAR_TEST_REFRESH_RECORD"
printf 'unexpected-pkill-stdout\n'
printf 'unexpected-pkill-stderr\n' >&2
exit 2"#,
            );
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "waybar::tests::refresh_subprocess_helper",
                "--ignored",
                "--nocapture",
            ])
            .env_clear()
            .env("PATH", directory.path())
            .env("AI_USAGEBAR_TEST_REFRESH_RECORD", &record)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let invocation = std::fs::read_to_string(record).ok();
        (output, invocation)
    }

    #[cfg(unix)]
    #[test]
    #[ignore = "invoked only with an isolated PATH by the subprocess tests"]
    fn refresh_subprocess_helper() {
        let record = std::path::PathBuf::from(
            std::env::var_os("AI_USAGEBAR_TEST_REFRESH_RECORD")
                .expect("only the parent regression test may invoke this helper"),
        );
        assert_eq!(
            std::env::var_os("PATH").as_deref(),
            record.parent().map(std::path::Path::as_os_str),
            "the helper must never find a real pkill"
        );
        request_refresh();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn refresh_on_macos_does_not_launch_pkill() {
        let (_, invocation) = refresh_in_subprocess(true);
        assert_eq!(invocation, None, "macOS has no Waybar refresh to signal");
    }

    #[cfg(unix)]
    #[test]
    fn refresh_failure_does_not_write_to_callers_stdio() {
        let (output, invocation) = refresh_in_subprocess(true);
        assert!(
            !String::from_utf8_lossy(&output.stdout).contains("unexpected-pkill-stdout"),
            "pkill stdout leaked into the caller: {output:?}"
        );
        assert!(output.stderr.is_empty(), "pkill stderr leaked: {output:?}");
        #[cfg(not(target_os = "macos"))]
        assert_eq!(invocation.as_deref(), Some("-RTMIN+13\nwaybar\n"));
        #[cfg(target_os = "macos")]
        assert!(invocation.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn refresh_without_pkill_is_harmless() {
        let (output, invocation) = refresh_in_subprocess(false);
        assert!(output.stderr.is_empty(), "{output:?}");
        assert!(invocation.is_none());
    }

    #[test]
    fn serializes_compact_json() {
        let out = WaybarOutput {
            text: "42% · 1h 30m".into(),
            tooltip: "<b>Claude Max 5x</b>".into(),
            class: Class::Mid,
        };
        let line = out.to_json_line();
        assert!(line.ends_with('\n'));
        assert!(line.contains(r#""class":"mid""#));
        assert!(line.contains(r#""text":"42% · 1h 30m""#));
    }

    #[test]
    fn class_serializes_lowercase() {
        assert_eq!(
            serde_json::to_string(&Class::Critical).unwrap(),
            r#""critical""#
        );
    }

    #[test]
    fn severity_maps_to_class() {
        assert_eq!(Class::from(PaceSeverity::Low), Class::Low);
        assert_eq!(Class::from(PaceSeverity::Mid), Class::Mid);
        assert_eq!(Class::from(PaceSeverity::High), Class::High);
        assert_eq!(Class::from(PaceSeverity::Critical), Class::Critical);
    }

    #[test]
    fn error_helper_always_valid() {
        let line = WaybarOutput::error("Token expired\nRun claude").to_json_line();
        // Should round-trip back to JSON without errors.
        let v: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
        assert_eq!(v["text"], "⚠");
        assert_eq!(v["class"], "critical");
        assert!(v["tooltip"].as_str().unwrap().contains("Token expired"));
    }

    #[test]
    fn loading_with_icon_prepends() {
        let l = WaybarOutput::loading(Some("󰚩"));
        assert!(l.text.starts_with("󰚩 "));
        assert!(l.text.contains("Loading"));
    }

    #[test]
    fn loading_without_icon_is_plain() {
        let l = WaybarOutput::loading(None);
        assert_eq!(l.text, "Loading…");
    }
}
