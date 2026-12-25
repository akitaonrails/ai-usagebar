//! Pure startup and retry decisions for the Windows WebView2 popover.
//!
//! Compiled on every OS so Linux and macOS CI run its tests; only the Windows
//! tray host calls it at runtime.

/// Shown on the NotifyIcon when the WebView2 Evergreen Runtime is not installed.
pub(crate) const WEBVIEW2_MISSING: &str =
    "Install the WebView2 Evergreen Runtime to open the popover.";

/// Shown on the NotifyIcon when WebView2 is installed but failed to initialize.
pub(crate) const WEBVIEW2_FAILED: &str = "WebView2 could not start, so the popover cannot open.";

/// What `show_popover` should do when the user asks to open the popover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShowPlan {
    /// A live `WebView` is ready; reveal and focus the popover normally.
    Open,
    /// Startup creation failed with a non-missing-runtime error; attempt one
    /// visible creation now that the host window is uncloaked and visible.
    RetryBuild,
    /// No `WebView` is available and no retry remains; do not open an empty
    /// border window.
    Refuse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WebviewHealth {
    retry_on_show: bool,
    tooltip: &'static str,
}

impl WebviewHealth {
    pub(crate) const fn ready() -> Self {
        Self {
            retry_on_show: false,
            tooltip: WEBVIEW2_MISSING,
        }
    }

    pub(crate) fn from_startup_error(error: &str) -> Self {
        let missing = is_webview2_missing_error(error);
        Self {
            retry_on_show: !missing,
            tooltip: if missing {
                WEBVIEW2_MISSING
            } else {
                WEBVIEW2_FAILED
            },
        }
    }

    pub(crate) const fn plan_show(&self, has_webview: bool) -> ShowPlan {
        if has_webview {
            ShowPlan::Open
        } else if self.retry_on_show {
            ShowPlan::RetryBuild
        } else {
            ShowPlan::Refuse
        }
    }

    pub(crate) fn record_retry_success(&mut self) {
        self.retry_on_show = false;
    }

    pub(crate) fn record_retry_failure(&mut self, error: &str) {
        self.retry_on_show = false;
        self.tooltip = failure_tooltip(error);
    }

    pub(crate) const fn tooltip(&self) -> &'static str {
        self.tooltip
    }
}

pub(crate) fn is_webview2_missing_error(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    // HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND)
    lower.contains("0x80070002") || lower.contains("0x80070003")
}

pub(crate) fn failure_tooltip(error: &str) -> &'static str {
    if is_webview2_missing_error(error) {
        WEBVIEW2_MISSING
    } else {
        WEBVIEW2_FAILED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_runtime_errors_use_install_evergreen_tooltip_and_do_not_retry_uncloaked() {
        for code in ["0x80070002", "0X80070003"] {
            let health = WebviewHealth::from_startup_error(&format!("WindowsError({code})"));
            assert_eq!(health.tooltip(), WEBVIEW2_MISSING);
            assert_eq!(health.plan_show(false), ShowPlan::Refuse);
        }
    }

    #[test]
    fn hidden_window_handle_error_uses_start_failed_tooltip_and_arms_one_visible_retry() {
        let mut health =
            WebviewHealth::from_startup_error("WebView2 error: WindowsError(0x80070578)");
        assert_eq!(health.tooltip(), WEBVIEW2_FAILED);
        assert_eq!(health.plan_show(false), ShowPlan::RetryBuild);

        health.record_retry_failure("WebView2 error: WindowsError(0x80070578)");
        assert_eq!(health.tooltip(), WEBVIEW2_FAILED);
        assert_eq!(health.plan_show(false), ShowPlan::Refuse);
    }

    #[test]
    fn retry_success_transitions_to_normal_open() {
        let mut health =
            WebviewHealth::from_startup_error("WebView2 error: WindowsError(0x80070578)");
        assert_eq!(health.plan_show(false), ShowPlan::RetryBuild);
        health.record_retry_success();
        assert_eq!(health.plan_show(true), ShowPlan::Open);
    }

    #[test]
    fn tooltips_fit_notifyicondata_sz_tip_limit() {
        assert!(WEBVIEW2_MISSING.encode_utf16().count() <= 127);
        assert!(WEBVIEW2_FAILED.encode_utf16().count() <= 127);
    }
}
