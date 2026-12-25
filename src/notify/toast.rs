//! Native Windows toasts for [`super::NotifySink`].
//!
//! Windows shows a toast only for an app it can name. This app has no
//! installer, and the TUI and the CLI have no Start menu shortcut to carry
//! that identity, so the sink registers an app id of its own under the
//! current user, without elevation:
//! `HKCU\Software\Classes\AppUserModelId\AkitaOnRails.AiUsagebar`.
//!
//! Only [`show`] and what it calls know how a notification reaches the
//! desktop. [`toast_xml`] is plain text work, so it is tested on every
//! platform.

use super::{Notification, Urgency};

/// The toast document for one notification.
///
/// An exhausted window asks for `duration="long"`, the longest a toast stays
/// on screen without being pinned there. The text can carry vendor and
/// account labels, so it is escaped before it becomes markup.
fn toast_xml(notification: &Notification) -> String {
    let duration = match notification.urgency {
        Urgency::Normal => "short",
        Urgency::Critical => "long",
    };
    format!(
        "<toast duration=\"{duration}\"><visual><binding template=\"ToastGeneric\">\
         <text>{}</text><text>{}</text></binding></visual></toast>",
        escape_xml_text(&notification.title),
        escape_xml_text(&notification.body),
    )
}

/// Sanitize untrusted label text into single-line XML 1.0 PCDATA, dropping
/// Unicode noncharacters (`U+FFFE`, `U+FFFF`) and control characters that
/// `XmlDocument::LoadXml` rejects.
fn escape_xml_text(raw: &str) -> String {
    let clean = crate::display::sanitize_untrusted_line(raw);
    let mut out = String::with_capacity(clean.len());
    for ch in clean.chars().filter(|&ch| is_xml_10_char(ch)) {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

const fn is_xml_10_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x09 | 0x0A | 0x0D | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF
    )
}

#[cfg(windows)]
pub(super) use windows_only::ToastSink;

#[cfg(windows)]
mod windows_only {
    use std::sync::mpsc;

    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::core::HSTRING;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_EXPAND_SZ, RegSetKeyValueW};

    use super::toast_xml;
    use crate::notify::{DELIVERY_TIMEOUT, Notification, NotifySink};

    /// Windows keeps the user's per-app notification settings under this id,
    /// so changing it resets them.
    const APP_ID: &str = "AkitaOnRails.AiUsagebar";
    /// The name on the toast and in Settings → Notifications, the same one
    /// the Scoop shortcut uses.
    const DISPLAY_NAME: &str = "AI Usage";

    pub(in crate::notify) struct ToastSink;

    impl NotifySink for ToastSink {
        /// The calls below are in-process COM, so there is no child to kill
        /// if the notification service is wedged. A thread of its own lets
        /// the refresh move on after [`DELIVERY_TIMEOUT`].
        fn deliver(&mut self, notification: &Notification) {
            let xml = toast_xml(notification);
            let (done, finished) = mpsc::channel();
            let spawned = std::thread::Builder::new()
                .name("quota-toast".to_string())
                .spawn(move || {
                    let _ = show(&xml);
                    let _ = done.send(());
                });
            if spawned.is_ok() {
                let _ = finished.recv_timeout(DELIVERY_TIMEOUT);
            }
        }
    }

    fn show(xml: &str) -> windows::core::Result<()> {
        register_app_id()?;
        let document = XmlDocument::new()?;
        document.LoadXml(&HSTRING::from(xml))?;
        let toast = ToastNotification::CreateToastNotification(&document)?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
    }

    /// Written before every toast: it is one small value, and a user who
    /// removed the key gets it back instead of losing alerts.
    fn register_app_id() -> windows::core::Result<()> {
        let subkey = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{APP_ID}"));
        let name = HSTRING::from("DisplayName");
        let value: Vec<u16> = DISPLAY_NAME.encode_utf16().chain(Some(0)).collect();
        // SAFETY: `subkey` and `name` are NUL-terminated UTF-16 strings, and
        // `value` is a REG_EXPAND_SZ payload whose size includes its NUL. All
        // three outlive the call.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                name.as_ptr(),
                REG_EXPAND_SZ,
                value.as_ptr().cast(),
                std::mem::size_of_val(value.as_slice()) as u32,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(windows::core::HRESULT::from_win32(status).into());
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::notify::Urgency;

        /// `deliver` swallows every error, so this calls `show` directly.
        /// Look for two toasts from "AI Usage": the second stays longer.
        #[test]
        #[ignore = "shows real toasts and writes the app id to HKCU"]
        fn toasts_live() {
            for (title, urgency) in [
                ("Claude — Session (5h) at 97%", Urgency::Normal),
                ("Claude — Session (5h) at 100%", Urgency::Critical),
            ] {
                show(&toast_xml(&Notification {
                    title: title.to_string(),
                    body: "Test alert: R&D <work>".to_string(),
                    urgency,
                    key: "test".to_string(),
                }))
                .expect("Windows accepted the toast");
            }
        }

        /// Windows' own parser has the last word on the document.
        #[test]
        fn windows_parses_the_toast_document() {
            let document = XmlDocument::new().unwrap();
            document
                .LoadXml(&HSTRING::from(toast_xml(&Notification {
                    title: "R&D <work> at 97%".to_string(),
                    body: "resets in 2h".to_string(),
                    urgency: Urgency::Normal,
                    key: "test".to_string(),
                })))
                .unwrap();
            let texts = document
                .GetElementsByTagName(&HSTRING::from("text"))
                .unwrap();
            assert_eq!(texts.Length().unwrap(), 2);
            assert_eq!(
                texts.Item(0).unwrap().InnerText().unwrap(),
                "R&D <work> at 97%"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notification(urgency: Urgency) -> Notification {
        Notification {
            title: "Claude · R&D <work> — Session (5h) at 97%".to_string(),
            body: "resets in 2h".to_string(),
            urgency,
            key: "anthropic@work::Session (5h)".to_string(),
        }
    }

    #[test]
    fn title_and_body_are_separate_escaped_lines() {
        assert_eq!(
            toast_xml(&notification(Urgency::Normal)),
            "<toast duration=\"short\"><visual><binding template=\"ToastGeneric\">\
             <text>Claude · R&amp;D &lt;work&gt; — Session (5h) at 97%</text>\
             <text>resets in 2h</text></binding></visual></toast>"
        );
    }

    #[test]
    fn an_exhausted_window_stays_on_screen_longer() {
        assert!(
            toast_xml(&notification(Urgency::Critical)).starts_with("<toast duration=\"long\">")
        );
    }

    #[test]
    fn toast_xml_strips_xml_illegal_controls_and_noncharacters_and_escapes_quotes() {
        let xml = toast_xml(&Notification {
            title: "Claude \"work\"\u{fffe}\u{ffff}\x00\x0b 'team'".to_string(),
            body: "resets\nin\x082h".to_string(),
            urgency: Urgency::Normal,
            key: "anthropic@work::Session (5h)".to_string(),
        });
        assert_eq!(
            xml,
            "<toast duration=\"short\"><visual><binding template=\"ToastGeneric\">\
             <text>Claude &quot;work&quot; &apos;team&apos;</text>\
             <text>resets in2h</text></binding></visual></toast>"
        );
    }
}
