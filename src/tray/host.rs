//! NotifyIcon + WebView2 popover. Windows-only.

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::Value;
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::monitor::MonitorHandle;
use tao::platform::windows::{MonitorHandleExtWindows, WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Window, WindowBuilder};
use tray_icon::menu::{ContextMenu, Menu, MenuEvent};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, Rect, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, GlobalFree, HANDLE, HGLOBAL, HWND,
};
use windows_sys::Win32::Graphics::Dwm::{
    DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWA_CLOAK, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GW_CHILD, GetClassNameW, GetCursorPos, GetForegroundWindow, GetSystemMetrics,
    GetWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, SM_CXSMICON, SW_HIDE,
    SW_SHOWNOACTIVATE, ShowWindow, WindowFromPoint,
};
use windows_sys::w;
use wry::http::{Request, Response, StatusCode, header::CONTENT_TYPE};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

use super::blur::{self, Blur, Foreground, PressHide, Verdict};
use super::browse;
use super::hotkey::{self, HotkeyBinding};
use super::icon::{Ink, Severity, apply_ink, tray_icon_rgba};
use super::ipc_origin;
use super::options_menu::{self, OptionsAction, OptionsLabels};
use super::payload::{
    HostFacts, SharedFacts, facts_snapshot, host_payload, with_facts, worst_severity, wrap_report,
};
use super::placement::{self, Area, Insets};
use super::strip::{
    Stars, UsageReading, content_from_payload, parse_strip_ipc, tooltip, truncate_utf16,
};
use super::style::PopoverStyle;
use super::updates::{RestartOutcome, RestartTarget, Updates};
use super::webview_state::{ShowPlan, WebviewHealth};
use super::{RELAUNCH_ENV, now_ms, profile, startup, taskbar_theme, tui_launch, update_flow};
use crate::config::{Config, UpdateMode};
use crate::update::{current_os, sweep_old};

// Emitted by `windows/popover` (`npm run build` / `build.rs` on Windows).
const INDEX_HTML: &str = include_str!(concat!(env!("OUT_DIR"), "/popover/index.html"));
const POPOVER_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/popover/popover.css"));
const POPOVER_JS: &str = include_str!(concat!(env!("OUT_DIR"), "/popover/popover.js"));

/// Compact fixed width in logical px. The previous 320 px became visually
/// oversized on scaled Windows displays.
const WINDOW_WIDTH: f64 = 300.0;
/// Initial height only: the web content drives it afterwards via the
/// `resize` IPC command.
const WINDOW_HEIGHT: f64 = 420.0;
/// Smallest height a `resize` request can shrink the popover to.
/// Sized so the footer Options menu (nine rows, opens upward) fits without
/// Radix scrolling the list on short screens like Customize / provider detail.
const MIN_POPOVER_HEIGHT: f64 = 360.0;
/// Height the popover leaves free in the work area: the margin on the edge away from the
/// taskbar. The edge by the taskbar has none.
const WORK_AREA_MARGIN: f64 = 8.0;
/// Used when no monitor can be resolved at all.
const FALLBACK_WORK_AREA_HEIGHT: f64 = 800.0;
/// Gap between the popover and the tray icon or a work-area edge, in physical pixels. The edge
/// by the taskbar gets none (see [`Insets::by_taskbar`]).
const POPOVER_MARGIN: i32 = 8;
/// WebView2 background per theme (opaque; WebView2 ignores translucency).
const LIGHT_BACKGROUND: (u8, u8, u8, u8) = (255, 255, 255, 255);
const DARK_BACKGROUND: (u8, u8, u8, u8) = (30, 30, 30, 255);
/// The page ignores clicks this long after opening, so a stray mouse-up cannot hit the ⋮.
const CLICK_LOCK_MS: u64 = 400;
/// How often the outside-press watch looks at the mouse while the popover has no focus.
const PRESS_POLL: Duration = Duration::from_millis(30);

/// How long a relaunched process keeps retrying the mutex.
const RELAUNCH_WAIT: Duration = Duration::from_secs(10);

/// `NOTIFYICONDATAW::szTip` holds 128 UTF-16 units including its terminator.
const TOOLTIP_MAX_UTF16: usize = 127;

enum UserEvent {
    Tray(TrayIconEvent),
    Menu(MenuEvent),
    Ipc(String),
    Report(Value),
    /// The shared facts changed (shortcut, update state); re-stamp the payload.
    Facts,
    /// The mouse went down outside the open popover; the `session` it was seen in, so a
    /// press from an earlier opening is ignored.
    OutsidePress {
        session: u64,
        x: i32,
        y: i32,
    },
    /// The global shortcut fired.
    Hotkey,
    /// An update is ready: start the verified exe and quit (rolling back and
    /// staying alive on spawn failure), or, with `None`, just quit because
    /// Scoop's script installs the update and starts the new tray itself.
    Restart(Option<RestartTarget>),
    /// Windows switched between light and dark; recolor the tray glyph.
    TaskbarTheme,
}

enum WorkerCmd {
    Refresh,
    /// Re-read the provider catalog alone, without a report.
    Providers,
    Detect,
    CheckUpdate {
        manual: bool,
    },
    InstallUpdate,
    SnoozeUpdate,
    SetUpdates(UpdateMode),
    Shutdown,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Theme {
    Light,
    Dark,
}

impl Theme {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    fn background(self) -> (u8, u8, u8, u8) {
        match self {
            Self::Light => LIGHT_BACKGROUND,
            Self::Dark => DARK_BACKGROUND,
        }
    }

    fn window_theme(self) -> tao::window::Theme {
        match self {
            Self::Light => tao::window::Theme::Light,
            Self::Dark => tao::window::Theme::Dark,
        }
    }
}

struct TrayState {
    window: Window,
    webview: Option<WebView>,
    /// The context the webview was built with. wry ties the user-data folder to it, so it must
    /// outlive the webview: kept here, never in a `build_webview` local.
    web_context: WebContext,
    webview_health: WebviewHealth,
    tray: TrayIcon,
    /// Labels for the right-click Options menu; the popover refreshes them by
    /// language with the `menu-labels` IPC.
    menu_labels: OptionsLabels,
    /// A right-click screen choice made before the popover's `ready`: the hook
    /// only exists after it, so the choice waits for `ready` to run.
    pending_menu_action: Option<&'static str>,
    context_menu: Menu,
    worker: mpsc::Sender<WorkerCmd>,
    proxy: EventLoopProxy<UserEvent>,
    payload: Value,
    stars: Stars,
    strip_order: Vec<String>,
    usage_reading: UsageReading,
    js_ready: bool,
    popover_open: bool,
    /// Blurs before this instant are the ones our own show/focus calls
    /// produce and are ignored; a stale flag would swallow the user's first
    /// click outside, so this is a deadline rather than a boolean.
    blur_guard_until: Option<Instant>,
    /// The last hide caused by a press outside, and when, so the tray icon's mouse-up that
    /// follows a press on the icon closes the popover instead of reopening it.
    last_press_hide: Option<(Instant, PressHide)>,
    /// Bumped on every show and hide: the outside-press watch of an earlier opening sees it
    /// change and stops.
    popover_session: Arc<AtomicU64>,
    /// Tray rect from the last `show_popover`, reused when a `resize`
    /// re-anchors the visible popover above the NotifyIcon.
    last_tray_rect: Option<Rect>,
    /// Last theme the page reported, so a rebuilt webview starts matching.
    theme: Theme,
    /// Last style requested by the page; this also controls layout width.
    style: PopoverStyle,
    /// DWM refused the system backdrop (Windows 10): Native stays solid, untried again.
    backdrop_refused: bool,
    /// Last valid CSS/logical height reported by the page.
    popover_height: f64,
    /// `[tray] width`; `None` is each style's own width.
    popover_width: Option<u16>,
    /// Tray glyph color for the current taskbar.
    ink: Ink,
    facts: SharedFacts,
    /// `None` when the hotkey manager could not be created; the Settings
    /// row then reports every attempt as failed.
    hotkey: Option<HotkeyBinding>,
}

pub fn run() -> i32 {
    let relaunched = std::env::var_os(RELAUNCH_ENV).is_some();
    let Some(_mutex) = SingleInstance::acquire_waiting(relaunched) else {
        return 0;
    };
    match run_loop() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!(
                "ai-usagebar-tray: {}",
                crate::display::sanitize_untrusted_line(&error)
            );
            1
        }
    }
}

fn run_loop() -> Result<(), String> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    {
        let proxy = proxy.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            let _ = proxy.send_event(UserEvent::Tray(event));
        }));
    }
    {
        let proxy = proxy.clone();
        MenuEvent::set_event_handler(Some(move |event| {
            let _ = proxy.send_event(UserEvent::Menu(event));
        }));
    }

    // Transparent from creation, because tao cannot switch it later, and with no redirection
    // surface at all: a GDI child of the WebView2 (WRY_WEBVIEW / Chrome_WidgetWin_0) paints that
    // surface opaque white under the transparent page, hiding the Native style's Acrylic. Only
    // the WebView2's DirectComposition content reaches the DWM; Classic stays solid because the
    // page paints its own surface over the whole client area.
    let window = WindowBuilder::new()
        .with_title("AI Usage")
        .with_inner_size(LogicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT))
        .with_visible(false)
        .with_transparent(true)
        .with_no_redirection_bitmap(true)
        // The page's theme, never the system's: see `apply_theme`. Light until the page says.
        .with_theme(Some(Theme::Light.window_theme()))
        .with_decorations(false)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_focused(false)
        .with_skip_taskbar(true)
        .build(&event_loop)
        .map_err(|error| error.to_string())?;
    round_corners(&window);

    let config = Config::load().unwrap_or_default();
    let facts: SharedFacts = Arc::new(Mutex::new(host_facts(&config)));

    // Created here because the crate needs the thread that runs the win32
    // message loop; tao's loop is this one.
    let mut hotkey_binding = HotkeyBinding::new().ok();
    {
        let proxy = proxy.clone();
        hotkey::install_press_handler(move |_| {
            let _ = proxy.send_event(UserEvent::Hotkey);
        });
    }
    if let Some(configured) = config.tray.shortcut.as_deref() {
        let outcome = bind_shortcut(hotkey_binding.as_mut(), configured);
        with_facts(&facts, |f| apply_shortcut_outcome(f, outcome));
    }
    // Leftovers from the swap that put this exe in place.
    if let Ok(dir) = update_flow::install_dir() {
        let _ = sweep_old(&dir, current_os());
    }

    let (cmd_tx, cmd_rx) = mpsc::channel();
    spawn_worker(proxy.clone(), cmd_rx, facts.clone());
    let _ = cmd_tx.send(WorkerCmd::Refresh);

    let empty = wrap_report("{}", &facts_snapshot(&facts), now_ms(), None);
    // One `Menu` for the whole run: the subclass is attached to it, so the
    // right-click refill reuses it instead of replacing it.
    let context_menu = Menu::new();
    options_menu::fill_menu(
        &context_menu,
        &options_menu::options_entries(&OptionsLabels::default(), false, startup::is_enabled()),
    );
    let ink = taskbar_theme::ink();
    let tray = build_tray(&empty, ink)?;
    {
        let proxy = proxy.clone();
        taskbar_theme::watch(move || {
            let _ = proxy.send_event(UserEvent::TaskbarTheme);
        });
    }
    // SAFETY: the tray hwnd lives as long as `tray`. Attach so MenuEvent
    // still fires without letting tray-icon auto-popup on mouse-down
    // (Windows can emit a phantom right-down with a left click).
    unsafe {
        context_menu.attach_menu_subclass_for_hwnd(tray.window_handle() as isize);
    }

    let theme = Theme::Light;
    let mut web_context = popover_web_context();
    let (webview, webview_health) =
        match build_initial_webview(&mut web_context, &window, proxy.clone()) {
            Ok(webview) => (Some(webview), WebviewHealth::ready()),
            Err(error) => {
                log_webview_error("startup", &error);
                let health = WebviewHealth::from_startup_error(&error);
                let _ = tray.set_tooltip(Some(health.tooltip()));
                (None, health)
            }
        };

    let mut state = TrayState {
        window,
        webview,
        web_context,
        webview_health,
        tray,
        menu_labels: OptionsLabels::default(),
        pending_menu_action: None,
        context_menu,
        worker: cmd_tx,
        proxy: proxy.clone(),
        payload: empty,
        stars: Stars::new(),
        strip_order: Vec::new(),
        usage_reading: UsageReading::Used,
        js_ready: false,
        popover_open: false,
        blur_guard_until: None,
        last_press_hide: None,
        popover_session: Arc::new(AtomicU64::new(0)),
        last_tray_rect: None,
        theme,
        style: PopoverStyle::Classic,
        backdrop_refused: false,
        popover_height: WINDOW_HEIGHT,
        popover_width: config.tray.width,
        ink,
        facts,
        hotkey: hotkey_binding,
    };

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Tray(tray_event)) => {
                handle_tray(&mut state, tray_event);
            }
            Event::UserEvent(UserEvent::Menu(menu_event)) => {
                handle_menu(&mut state, &menu_event, control_flow);
            }
            Event::UserEvent(UserEvent::Ipc(body)) => {
                handle_ipc(&mut state, &body, control_flow);
            }
            Event::UserEvent(UserEvent::Report(payload)) => {
                apply_payload(&mut state, payload);
            }
            Event::UserEvent(UserEvent::Facts) => {
                apply_facts(&mut state);
            }
            Event::UserEvent(UserEvent::Hotkey) => {
                toggle_popover_from_keyboard(&mut state);
            }
            Event::UserEvent(UserEvent::TaskbarTheme) => {
                let ink = taskbar_theme::ink();
                if ink != state.ink {
                    state.ink = ink;
                    refresh_icon(&mut state);
                }
            }
            Event::UserEvent(UserEvent::Restart(target)) => {
                match super::updates::finish_restart(target, &state.facts, relaunch) {
                    RestartOutcome::Exit => *control_flow = ControlFlow::Exit,
                    RestartOutcome::StayAlive(error) => {
                        eprintln!("ai-usagebar-tray: {error}");
                        apply_facts(&mut state);
                    }
                }
            }
            Event::UserEvent(UserEvent::OutsidePress { session, x, y }) => {
                if state.popover_open && session == state.popover_session.load(Ordering::SeqCst) {
                    trace(&format!(
                        "press outside → hide; foreground = {}",
                        foreground_window_label()
                    ));
                    hide_popover(&mut state);
                    state.last_press_hide = Some((Instant::now(), PressHide { x, y }));
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(false),
                ..
            } => {
                if state.popover_open {
                    let facts = blur_facts(blur_guarded(&state));
                    match blur::verdict(facts) {
                        Verdict::Hide => {
                            trace(&format!(
                                "blur → hide; foreground = {}",
                                foreground_window_label()
                            ));
                            hide_popover(&mut state);
                            if facts.button_down {
                                let (x, y) = cursor_position();
                                state.last_press_hide = Some((Instant::now(), PressHide { x, y }));
                            }
                        }
                        Verdict::Keep(reason) => {
                            trace(&format!(
                                "blur kept open ({reason}); foreground = {}",
                                foreground_window_label()
                            ));
                        }
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                hide_popover(&mut state);
            }
            Event::LoopDestroyed => {
                let _ = state.worker.send(WorkerCmd::Shutdown);
                // A sign-in CLI would otherwise outlive the tray, polling.
                super::device_login::stop_all();
            }
            _ => {}
        }
    });
}

fn spawn_worker(
    proxy: EventLoopProxy<UserEvent>,
    rx: mpsc::Receiver<WorkerCmd>,
    facts: SharedFacts,
) {
    std::thread::Builder::new()
        .name("ai-usagebar-tray-fetch".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let Ok(rt) = rt else {
                return;
            };
            // First launch (and every provider that arrived with an update):
            // turn on the vendors whose credentials already exist locally, so the
            // very first report already carries them.
            run_detection(false);
            let mut updates = {
                let announce = proxy.clone();
                let restart = proxy.clone();
                Updates::new(
                    facts.clone(),
                    Box::new(move || {
                        let _ = announce.send_event(UserEvent::Facts);
                    }),
                    Box::new(move |exe| {
                        let _ = restart.send_event(UserEvent::Restart(exe));
                    }),
                )
            };
            loop {
                rt.block_on(push_report(&proxy, &facts));
                if updates.due() {
                    rt.block_on(updates.check(false));
                }
                // Commands that do not need a whole new report are served
                // until the poll deadline, so they do not postpone the next
                // full report.
                // Read per cycle so a `set-refresh` applies on the next one.
                let deadline =
                    Instant::now() + Duration::from_secs(facts_snapshot(&facts).refresh_secs);
                loop {
                    let wait = deadline.saturating_duration_since(Instant::now());
                    match rx.recv_timeout(wait) {
                        Ok(WorkerCmd::Refresh) | Err(mpsc::RecvTimeoutError::Timeout) => break,
                        Ok(WorkerCmd::Providers) => {
                            if super::providers::refresh_due(&facts) {
                                let _ = proxy.send_event(UserEvent::Facts);
                            }
                        }
                        Ok(WorkerCmd::Detect) => {
                            run_detection(true);
                            break;
                        }
                        Ok(WorkerCmd::CheckUpdate { manual }) => {
                            rt.block_on(updates.check(manual));
                        }
                        Ok(WorkerCmd::InstallUpdate) => rt.block_on(updates.install_or_check()),
                        Ok(WorkerCmd::SnoozeUpdate) => updates.snooze(),
                        Ok(WorkerCmd::SetUpdates(mode)) => {
                            rt.block_on(updates.set_mode(mode));
                        }
                        Ok(WorkerCmd::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                            return;
                        }
                    }
                }
            }
        })
        .ok();
}

/// Best-effort: detection never blocks or fails the report. `force` re-probes
/// every vendor (Options → Detect Providers); otherwise only vendors this
/// install has not seen before are probed, so a vendor the user turned off
/// stays off.
fn run_detection(force: bool) {
    if let Ok(state_path) = crate::detect::default_state_path() {
        let _ = crate::detect::run_once(None, &state_path, force);
    }
}

/// Facts about this process at startup; the shortcut and update fields are
/// filled in as the host learns them.
fn host_facts(config: &Config) -> HostFacts {
    let mut facts = HostFacts::new(env!("CARGO_PKG_VERSION"), startup::is_enabled());
    facts.accent = super::accent::read_accent();
    facts.updates = config.tray.updates().as_str().into();
    facts.refresh_secs = config.tray.refresh_minutes() * 60;
    facts.popover_width = config.tray.width;
    facts.popover_width_defaults = [
        WINDOW_WIDTH as u16,
        super::style::NATIVE_WINDOW_WIDTH as u16,
    ];
    facts
}

async fn push_report(proxy: &EventLoopProxy<UserEvent>, facts: &SharedFacts) {
    super::providers::refresh_due(facts);
    let mut snapshot = facts_snapshot(facts);
    snapshot.accent = super::accent::read_accent();
    snapshot.startup_enabled = startup::is_enabled();
    let now = now_ms();
    let payload = match crate::report::collect_json().await {
        Ok(json) => {
            let emails = crate::config::RuntimeConfig::load()
                .ok()
                .map(|runtime| super::payload::account_emails_for_runtime_config(&runtime))
                .unwrap_or_default();
            super::payload::wrap_report_with_emails(&json, &snapshot, &emails, now, None)
        }
        Err(error) => wrap_report("{}", &snapshot, now, Some(&error)),
    };
    let _ = proxy.send_event(UserEvent::Report(payload));
}

fn apply_payload(state: &mut TrayState, payload: Value) {
    trace(&format!(
        "report arrived (popover_open = {}, focused = {})",
        state.popover_open,
        state.window.is_focused()
    ));
    state.payload = payload;
    refresh_icon(state);
    refresh_tooltip(state);
    stamp_facts(state);
    if state.js_ready {
        push_to_webview(state);
    }
}

fn refresh_tooltip(state: &mut TrayState) {
    if state.webview.is_none() {
        let _ = state.tray.set_tooltip(Some(state.webview_health.tooltip()));
        return;
    }
    let content = content_from_payload(&state.payload, &state.stars, &state.strip_order);
    let text = truncate_utf16(&tooltip(&content, state.usage_reading), TOOLTIP_MAX_UTF16);
    let _ = state.tray.set_tooltip(Some(&text));
}

/// Copy the shared facts onto the payload in place, so a shortcut or update
/// change shows up without waiting for the next report.
fn stamp_facts(state: &mut TrayState) {
    let facts = facts_snapshot(&state.facts);
    let stamped = wrap_report("{}", &facts, 0, None);
    let Some(obj) = state.payload.as_object_mut() else {
        return;
    };
    for key in super::payload::STAMPED_FACTS {
        obj.insert((*key).into(), stamped[*key].clone());
    }
}

fn apply_facts(state: &mut TrayState) {
    stamp_facts(state);
    if state.js_ready {
        push_to_webview(state);
    }
}

/// Shortcut press: toggle.
fn toggle_popover_from_keyboard(state: &mut TrayState) {
    if state.popover_open {
        hide_popover(state);
    } else {
        let rect = state.last_tray_rect;
        show_popover(state, rect);
    }
}

fn relaunch(exe: &std::path::Path) -> Result<(), String> {
    std::process::Command::new(exe)
        .env(RELAUNCH_ENV, "1")
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

enum ShortcutOutcome {
    Bound(String),
    Cleared,
    Refused { attempted: String, reason: String },
}

/// Normalize and register `text`; an empty string unregisters.
fn bind_shortcut(binding: Option<&mut HotkeyBinding>, text: &str) -> ShortcutOutcome {
    if text.trim().is_empty() {
        if let Some(binding) = binding {
            let _ = binding.apply(None);
        }
        return ShortcutOutcome::Cleared;
    }
    let normalized = match hotkey::normalize(text) {
        Ok(n) => n,
        Err(reason) => {
            return ShortcutOutcome::Refused {
                attempted: String::new(),
                reason,
            };
        }
    };
    let Some(binding) = binding else {
        return ShortcutOutcome::Refused {
            attempted: normalized.canonical,
            reason: "Global shortcuts are unavailable in this session.".into(),
        };
    };
    match binding.apply(Some(&normalized.canonical)) {
        Ok(()) => ShortcutOutcome::Bound(normalized.canonical),
        Err(reason) => ShortcutOutcome::Refused {
            attempted: normalized.canonical,
            reason,
        },
    }
}

fn apply_shortcut_outcome(facts: &mut HostFacts, outcome: ShortcutOutcome) {
    match outcome {
        ShortcutOutcome::Bound(canonical) => {
            facts.shortcut = canonical;
            facts.shortcut_error.clear();
        }
        ShortcutOutcome::Cleared => {
            facts.shortcut.clear();
            facts.shortcut_error.clear();
        }
        ShortcutOutcome::Refused { attempted, reason } => {
            facts.shortcut = attempted;
            facts.shortcut_error = reason;
        }
    }
}

fn config_path() -> Option<PathBuf> {
    crate::config::resolved_path().or_else(crate::config::default_path)
}

fn set_shortcut(state: &mut TrayState, value: &str) {
    let outcome = bind_shortcut(state.hotkey.as_mut(), value);
    let persisted = match &outcome {
        ShortcutOutcome::Bound(canonical) => Some(Some(canonical.clone())),
        ShortcutOutcome::Cleared => Some(None),
        ShortcutOutcome::Refused { .. } => None,
    };
    if let Some(value) = persisted
        && let Some(path) = config_path()
    {
        let _ = crate::config::set_tray_value(&path, "shortcut", value.map(Into::into));
    }
    with_facts(&state.facts, |f| apply_shortcut_outcome(f, outcome));
    apply_facts(state);
}

fn set_updates(state: &mut TrayState, mode_text: &str) {
    let Some(mode) = UpdateMode::parse(mode_text) else {
        return;
    };
    if let Some(path) = config_path() {
        let _ = crate::config::set_tray_value(&path, "updates", Some(mode.as_str().into()));
    }
    let _ = state.worker.send(WorkerCmd::SetUpdates(mode));
}

/// `set-refresh {minutes}`: persist the poll interval and hand it to the
/// worker, which picks it up when it computes its next deadline.
fn set_refresh(state: &mut TrayState, minutes: u64) {
    if !crate::config::TRAY_REFRESH_MINUTES.contains(&minutes) {
        return;
    }
    if let Some(path) = config_path() {
        let _ = crate::config::set_tray_value(
            &path,
            "refresh_minutes",
            Some(i64::try_from(minutes).unwrap_or(i64::MAX).into()),
        );
    }
    with_facts(&state.facts, |f| f.refresh_secs = minutes * 60);
    apply_facts(state);
    // Start a cycle now so the footer's countdown and the worker's deadline
    // follow the new cadence at once instead of after the old one expires.
    let _ = state.worker.send(WorkerCmd::Refresh);
}

/// `set-popover-width {width}`: persist `[tray] width` (`null` removes it) and resize at once.
/// A value outside the active style's limits, or a config file that cannot be written, changes
/// nothing, and the reason is shown under the control the way a refused shortcut is.
fn set_popover_width(state: &mut TrayState, requested: &Value) {
    let original = state.style.window_width(WINDOW_WIDTH);
    match super::style::save_width(config_path().as_deref(), requested, original) {
        Ok(width) => {
            state.popover_width = width;
            with_facts(&state.facts, |f| {
                f.popover_width = width;
                f.popover_width_error.clear();
            });
            resize_popover(state);
        }
        Err(reason) => with_facts(&state.facts, |f| f.popover_width_error = reason),
    }
    apply_facts(state);
}

fn push_to_webview(state: &TrayState) {
    let Some(webview) = state.webview.as_ref() else {
        return;
    };
    let json = host_payload(&state.payload);
    let script = format!("window.__AIUB_APPLY__ && window.__AIUB_APPLY__({json})");
    let _ = webview.evaluate_script(&script);
}

/// The `copy-image` answer: the page installs `__AIUB_IMAGE_COPIED__` on load, so with no
/// webview there is nothing to evaluate it in. The script is built by
/// `clipboard_image::copied_reply_script` with the request's id, so the page matches the
/// reply to its own request instead of its position in a queue.
fn reply_image_copied(state: &TrayState, id: Option<&str>, copied: bool) {
    if let Some(webview) = state.webview.as_ref() {
        let _ = webview.evaluate_script(&super::clipboard_image::copied_reply_script(id, copied));
    }
}

/// Puts the validated PNG on the system clipboard as the registered `"PNG"` format. This slice
/// registers only that format — `CF_DIB`/`CF_DIBV5` are deliberately absent.
fn copy_png_to_clipboard(window: &Window, bytes: &[u8]) -> bool {
    // SAFETY: `w!` yields a NUL-terminated wide string that outlives the call.
    put_on_clipboard(
        window,
        || unsafe { RegisterClipboardFormatW(w!("PNG")) },
        bytes,
    )
}

/// `CF_UNICODETEXT`, a standard clipboard format. Spelled out rather than
/// imported so the host keeps its `windows-sys` feature list.
const CF_UNICODETEXT: u32 = 13;

/// Puts plain text on the system clipboard: the sign-in sheet's one-time code.
fn copy_text_to_clipboard(window: &Window, text: &str) -> bool {
    let bytes: Vec<u8> = text
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_ne_bytes)
        .collect();
    put_on_clipboard(window, || CF_UNICODETEXT, &bytes)
}

/// Replaces the clipboard with `bytes` under the format `format` names (asked
/// once the clipboard is open, so a registration happens only when it is
/// used). Any failure frees the `HGLOBAL` that did not reach the clipboard,
/// closes it, and answers `false`.
fn put_on_clipboard(window: &Window, format: impl FnOnce() -> u32, bytes: &[u8]) -> bool {
    let hwnd = window.hwnd() as HWND;
    // SAFETY: `hwnd` is the live popover window; the clipboard APIs only need a window
    // handle as their owner.
    if unsafe { OpenClipboard(hwnd) } == 0 {
        // Someone else holds the clipboard; nothing was allocated, nothing to clean up.
        return false;
    }

    // From here, every failure falls through with the `HGLOBAL` still ours; only a successful
    // `SetClipboardData` hands it to the system. The shared `CloseClipboard` at the end is
    // reached on every path.
    let mut hglobal: HGLOBAL = std::ptr::null_mut();
    let mut delivered = false;
    unsafe {
        if EmptyClipboard() != 0 {
            let format = format();
            // A format of 0 means the registration failed; `SetClipboardData` would reject it.
            if format != 0 {
                hglobal = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
                let start = if hglobal.is_null() {
                    std::ptr::null_mut()
                } else {
                    GlobalLock(hglobal)
                };
                if !start.is_null() {
                    // SAFETY: `start` is the writable, locked view of `hglobal`, sized exactly
                    // for `bytes`; `bytes` outlives the copy.
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), start.cast(), bytes.len());
                    GlobalUnlock(hglobal);
                    delivered = !SetClipboardData(format, hglobal).is_null();
                }
            }
        }
    }
    if !delivered && !hglobal.is_null() {
        // SAFETY: `hglobal` came from `GlobalAlloc` above and `SetClipboardData` never took it.
        unsafe {
            GlobalFree(hglobal);
        }
    }
    // SAFETY: the clipboard was opened above and is still owned by this thread.
    unsafe {
        CloseClipboard();
    }
    delivered
}

fn handle_tray(state: &mut TrayState, event: TrayIconEvent) {
    match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            rect,
            ..
        } => {
            let press = state.last_press_hide.take();
            let elapsed_ms = press.map_or(u128::MAX, |(at, _)| at.elapsed().as_millis());
            if state.popover_open {
                hide_popover(state);
            } else if blur::is_toggle_close(press.map(|(_, p)| p), elapsed_ms, icon_area(rect)) {
                trace("icon click after the press that closed the popover → stay closed");
            } else {
                show_popover(state, Some(rect));
            }
        }
        TrayIconEvent::Click {
            button: MouseButton::Right,
            button_state: MouseButtonState::Up,
            rect,
            ..
        } => {
            state.last_tray_rect = Some(rect);
            hide_popover(state);
            options_menu::fill_menu(
                &state.context_menu,
                &options_menu::options_entries(
                    &state.menu_labels,
                    state.style == PopoverStyle::Native,
                    startup::is_enabled(),
                ),
            );
            let hwnd = state.tray.window_handle() as isize;
            // SAFETY: hwnd is the tray message window, valid while `tray` lives.
            // None uses the cursor, which is still over the NotifyIcon.
            unsafe {
                let _ = state.context_menu.show_context_menu_for_hwnd(hwnd, None);
            }
        }
        _ => {}
    }
}

fn handle_menu(state: &mut TrayState, event: &MenuEvent, control_flow: &mut ControlFlow) {
    let Some(action) = OptionsAction::from_id(event.id.as_ref()) else {
        return;
    };
    match action {
        OptionsAction::Refresh => {
            let _ = state.worker.send(WorkerCmd::Refresh);
        }
        OptionsAction::Detect => {
            super::providers::request();
            let _ = state.worker.send(WorkerCmd::Detect);
        }
        OptionsAction::OpenTui => tui_launch::open(),
        OptionsAction::ToggleStartup => toggle_startup(state),
        OptionsAction::Quit => *control_flow = ControlFlow::Exit,
        OptionsAction::Customize
        | OptionsAction::Settings
        | OptionsAction::CheckUpdates
        | OptionsAction::About => open_popover_action(state, action),
    }
}

fn handle_ipc(state: &mut TrayState, body: &str, control_flow: &mut ControlFlow) {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return;
    };
    let cmd = value.get("cmd").and_then(Value::as_str).unwrap_or("");
    match cmd {
        "ready" => {
            state.js_ready = true;
            push_to_webview(state);
            if let Some(screen) = state.pending_menu_action.take() {
                run_menu_action(state, screen);
            }
        }
        "detect" => {
            super::providers::request();
            let _ = state.worker.send(WorkerCmd::Detect);
        }
        "providers" => {
            super::providers::request();
            let _ = state.worker.send(WorkerCmd::Providers);
        }
        "refresh" => {
            let _ = state.worker.send(WorkerCmd::Refresh);
        }
        "set-provider-enabled" => {
            super::providers::set_enabled(&value, &state.facts);
            apply_facts(state);
            let _ = state.worker.send(WorkerCmd::Refresh);
        }
        "sign-in-provider" => super::providers::sign_in(&value),
        "set-api-key" => {
            let proxy = state.proxy.clone();
            let worker = state.worker.clone();
            match super::providers::request_key_check(&state.facts, &value, move || {
                let _ = proxy.send_event(UserEvent::Facts);
                let _ = worker.send(WorkerCmd::Refresh);
            }) {
                // `Ok(None)` is an ignored request: nothing to publish.
                Ok(_) => apply_facts(state),
                Err(fact) => {
                    with_facts(&state.facts, |f| f.key_check = Some(fact));
                    apply_facts(state);
                }
            }
        }
        "start-sign-in" => {
            let push = state.proxy.clone();
            let worker = state.worker.clone();
            super::device_login::start(
                &state.facts,
                &value,
                move || {
                    let _ = push.send_event(UserEvent::Facts);
                },
                move || {
                    let _ = worker.send(WorkerCmd::Refresh);
                },
            );
            apply_facts(state);
        }
        "cancel-sign-in" => {
            if super::device_login::cancel(&state.facts, &value) {
                apply_facts(state);
            }
        }
        "open-sign-in-page" => super::device_login::open_page(&state.facts, &value),
        "copy-sign-in-code" => {
            if let Some(code) = super::device_login::code_to_copy(&state.facts, &value) {
                copy_text_to_clipboard(&state.window, &code);
            }
        }
        "open-tui" => tui_launch::open(),
        "close" => {
            trace("ipc close → hide");
            hide_popover(state);
        }
        "quit" => *control_flow = ControlFlow::Exit,
        "toggle-startup" => toggle_startup(state),
        "menu-labels" => state.menu_labels = state.menu_labels.merged(&value),
        "resize" => handle_resize(state, &value),
        "set-shortcut" => {
            let text = value.get("value").and_then(Value::as_str).unwrap_or("");
            set_shortcut(state, text);
        }
        "set-updates" => {
            let mode = value.get("mode").and_then(Value::as_str).unwrap_or("");
            set_updates(state, mode);
        }
        "set-popover-width" => {
            if let Some(requested) = value.get("width") {
                set_popover_width(state, requested);
            }
        }
        "set-refresh" => {
            if let Some(minutes) = value.get("minutes").and_then(Value::as_u64) {
                set_refresh(state, minutes);
            }
        }
        "strip" => {
            let (_, stars, order) = parse_strip_ipc(&value);
            state.stars = stars;
            state.strip_order = order;
            state.usage_reading = UsageReading::from_strip_ipc(&value);
            refresh_tooltip(state);
        }
        "open-url" => {
            if let Some(url) = value.get("url").and_then(Value::as_str) {
                super::browse::open(url);
            }
        }
        "check-update" => {
            let _ = state.worker.send(WorkerCmd::CheckUpdate { manual: true });
        }
        "install-update" => {
            let _ = state.worker.send(WorkerCmd::InstallUpdate);
        }
        "snooze-update" => {
            let _ = state.worker.send(WorkerCmd::SnoozeUpdate);
        }
        "copy-image" => {
            let id = super::clipboard_image::copy_request_id(&value);
            // No valid id: no `png_from_ipc`, no clipboard — the reply is `null, false`.
            let copied = match id {
                Some(_) => match super::clipboard_image::png_from_ipc(&value) {
                    Ok(bytes) => copy_png_to_clipboard(&state.window, &bytes),
                    Err(_reason) => false,
                },
                None => false,
            };
            reply_image_copied(state, id, copied);
        }
        _ => {}
    }
}

/// `{"cmd":"resize","height":<logical px>,"theme":"light"|"dark","style":"classic"|"native"}`.
/// `theme` and `style` are optional; a missing or malformed `height` is ignored.
/// The page also sends `"system":true|false`; Windows uses only the resolved scheme.
fn handle_resize(state: &mut TrayState, value: &Value) {
    if let Some(theme) = value
        .get("theme")
        .and_then(Value::as_str)
        .and_then(Theme::parse)
    {
        apply_theme(state, theme);
    }
    let mut resize = false;
    if let Some(style) = value
        .get("style")
        .and_then(Value::as_str)
        .and_then(PopoverStyle::parse)
        && state.style != style
    {
        apply_popover_style(state, style);
        resize = true;
    }
    if let Some(requested) = value.get("height").and_then(Value::as_f64)
        && requested.is_finite()
        && requested > 0.0
    {
        state.popover_height = clamp_popover_height(requested, work_area_height(&state.window));
        resize = true;
    }
    if resize {
        resize_popover(state);
    }
}

/// Size the window for the current style, `[tray] width` and last reported height, and keep
/// an open popover anchored to the tray icon.
fn resize_popover(state: &TrayState) {
    let width = state.style.configured_width(
        WINDOW_WIDTH,
        state.popover_width,
        work_area_width(&state.window, state.last_tray_rect),
    );
    state
        .window
        .set_inner_size(LogicalSize::new(width, state.popover_height));
    if state.popover_open {
        position_window(&state.window, state.last_tray_rect);
    }
}

fn apply_theme(state: &mut TrayState, theme: Theme) {
    if state.theme == theme {
        return;
    }
    state.theme = theme;
    // Through tao, not DwmSetWindowAttribute: tao rewrites the window's dark-mode attribute
    // from its own preferred theme on every WM_SETTINGCHANGE, and with none set it followed the
    // system, so a light Windows put light Acrylic under the dark page's white text.
    state.window.set_theme(Some(theme.window_theme()));
    if state.backdrop_refused
        && let Some(webview) = state.webview.as_ref()
    {
        let _ = webview.set_background_color(theme.background());
    }
}

/// Native puts DWM's Acrylic behind the transparent window and WebView2;
/// Classic's solid surface is the page's own CSS. The WebView2 is never made
/// opaque while Native can still be translucent: once its controller paints an
/// opaque background it never returns to transparent, and Native would show a
/// white panel. Only a Windows that refuses the backdrop (before 11 22H2) gets
/// the themed background natively, for good.
fn apply_popover_style(state: &mut TrayState, style: PopoverStyle) {
    if state.style == style {
        return;
    }

    match style {
        PopoverStyle::Classic => {
            set_system_backdrop(&state.window, DWMSBT_NONE);
            state.style = PopoverStyle::Classic;
        }
        PopoverStyle::Native => {
            if state.backdrop_refused {
                state.style = PopoverStyle::Native;
                return;
            }
            if !set_system_backdrop(&state.window, DWMSBT_TRANSIENTWINDOW) {
                state.backdrop_refused = true;
                if let Some(webview) = state.webview.as_ref() {
                    let _ = webview.set_background_color(state.theme.background());
                }
                state.style = PopoverStyle::Native;
                return;
            }
            state.style = PopoverStyle::Native;
        }
    }
}

/// Whether DWM accepted `backdrop`; Windows before 11 22H2 rejects the attribute.
fn set_system_backdrop(window: &Window, backdrop: i32) -> bool {
    let hwnd = window.hwnd() as HWND;
    // SAFETY: hwnd is the live popover window; `backdrop` outlives the call
    // and its size is passed as `cbattribute`.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE as u32,
            std::ptr::from_ref(&backdrop).cast(),
            std::mem::size_of_val(&backdrop) as u32,
        ) >= 0
    }
}

/// Height the popover may grow to for `requested` logical px: rounded, never
/// below [`MIN_POPOVER_HEIGHT`], never past the work area minus its margin.
pub(crate) fn clamp_popover_height(requested: f64, work_area_height: f64) -> f64 {
    let max = (work_area_height - WORK_AREA_MARGIN).max(MIN_POPOVER_HEIGHT);
    requested.round().clamp(MIN_POPOVER_HEIGHT, max)
}

/// Logical inner height the popover may take on the monitor it sits on (primary as fallback):
/// that monitor's work area, so it never runs under the taskbar, less the window frame.
fn work_area_height(window: &Window) -> f64 {
    let Some(monitor) = window
        .current_monitor()
        .or_else(|| window.primary_monitor())
    else {
        return FALLBACK_WORK_AREA_HEIGHT;
    };
    let (_, work) = monitor_areas(&monitor);
    let frame = window.outer_size().height as i32 - window.inner_size().height as i32;
    placement::max_inner_height(work, frame, monitor.scale_factor())
}

/// Use the same destination for width and placement, even before the hidden window
/// moves there. The frame is measured at the window's current DPI, not the destination's.
fn work_area_width(window: &Window, tray_rect: Option<Rect>) -> Option<f64> {
    let monitor = popover_monitor(window, tray_rect)?;
    let (_, work) = monitor_areas(&monitor);
    let frame = window.outer_size().width as i32 - window.inner_size().width as i32;
    Some(placement::max_inner_width(
        work,
        monitor.scale_factor(),
        frame,
        window.scale_factor(),
    ))
}

fn popover_monitor(window: &Window, tray_rect: Option<Rect>) -> Option<MonitorHandle> {
    tray_rect
        .and_then(|rect| {
            let center_x = rect.position.x + f64::from(rect.size.width) / 2.0;
            let center_y = rect.position.y + f64::from(rect.size.height) / 2.0;
            window.monitor_from_point(center_x, center_y)
        })
        .or_else(|| window.primary_monitor())
}

/// A monitor's full rectangle and its work area (`rcWork`: less the taskbar and docked app
/// bars), in physical pixels. tao reports only the full rectangle; if the Win32 call fails the
/// work area falls back to it.
fn monitor_areas(monitor: &MonitorHandle) -> (Area, Area) {
    let origin = monitor.position();
    let size = monitor.size();
    let full = Area {
        x: origin.x,
        y: origin.y,
        width: size.width as i32,
        height: size.height as i32,
    };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the handle comes from a live tao MonitorHandle, and `info` is a properly sized
    // MONITORINFO the call only writes into.
    let ok = unsafe { GetMonitorInfoW(monitor.hmonitor() as _, &mut info) } != 0;
    if !ok {
        return (full, full);
    }
    let rect = |r: windows_sys::Win32::Foundation::RECT| Area {
        x: r.left,
        y: r.top,
        width: r.right - r.left,
        height: r.bottom - r.top,
    };
    (rect(info.rcMonitor), rect(info.rcWork))
}

/// Ask DWM for Windows 11 rounded corners. Windows 10 rejects the attribute;
/// the popover then stays square, which is fine.
fn round_corners(window: &Window) {
    let hwnd = window.hwnd() as HWND;
    let preference = DWMWCP_ROUND;
    // SAFETY: hwnd is the live popover window; `preference` outlives the call
    // and its size is passed as `cbattribute`.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            std::ptr::from_ref(&preference).cast(),
            std::mem::size_of_val(&preference) as u32,
        );
    }
}

fn toggle_startup(state: &mut TrayState) {
    let next = !startup::is_enabled();
    if startup::set_enabled(next).is_ok() {
        if let Some(obj) = state.payload.as_object_mut() {
            obj.insert("startup_enabled".into(), Value::Bool(next));
        }
        if state.js_ready {
            push_to_webview(state);
        }
    }
}

/// The navigation itself: the popover installs `__AIUB_MENU_ACTION__` on load,
/// so this only reaches the page once there is a webview to evaluate in.
fn run_menu_action(state: &TrayState, screen: &str) {
    if let Some(webview) = state.webview.as_ref() {
        let _ = webview.evaluate_script(&format!(
            "window.__AIUB_MENU_ACTION__ && window.__AIUB_MENU_ACTION__({})",
            serde_json::json!(screen)
        ));
    }
}

/// A right-click entry that opens the popover on a given screen: show it when
/// closed, then hand the page the navigation (`__AIUB_MENU_ACTION__`, which
/// the popover installs). Without a webview there is no popover, so the entry
/// opens nothing rather than an empty window. Before the page reports `ready`
/// the hook does not exist yet, so the choice is kept and runs on `ready`;
/// a newer choice before `ready` replaces the older one.
fn open_popover_action(state: &mut TrayState, action: OptionsAction) {
    let Some(screen) = action.popover_action() else {
        return;
    };
    if !state.popover_open {
        show_popover(state, state.last_tray_rect);
    }
    if state.webview.is_none() {
        return;
    }
    if state.js_ready {
        run_menu_action(state, screen);
    } else {
        state.pending_menu_action = Some(screen);
    }
}

fn show_popover(state: &mut TrayState, tray_rect: Option<Rect>) {
    let plan = state.webview_health.plan_show(state.webview.is_some());
    if plan == ShowPlan::Refuse {
        return;
    }
    state.last_tray_rect = tray_rect;
    state.last_press_hide = None;
    if state.popover_width.is_some() {
        resize_popover(state);
    }
    position_window(&state.window, tray_rect);
    guard_blur(state);
    state.window.set_visible(true);
    if plan == ShowPlan::RetryBuild {
        match build_webview(&mut state.web_context, &state.window, state.proxy.clone()) {
            Ok(webview) => {
                state.webview_health.record_retry_success();
                state.webview = Some(webview);
                refresh_tooltip(state);
            }
            Err(error) => {
                destroy_child_windows(state.window.hwnd() as HWND);
                state.window.set_visible(false);
                log_webview_error("show", &error);
                state.webview_health.record_retry_failure(&error);
                refresh_tooltip(state);
                return;
            }
        }
    }
    state.popover_open = true;
    // The page ignores clicks for a moment, so a stray mouse-up cannot hit the ⋮ in the footer.
    if let Some(webview) = state.webview.as_ref() {
        let _ = webview.evaluate_script(&format!(
            "window.__AIUB_LOCKCLICKS__ && window.__AIUB_LOCKCLICKS__({CLICK_LOCK_MS})"
        ));
        let _ = webview.evaluate_script("window.__AIUB_VISIBLE__ && window.__AIUB_VISIBLE__(true)");
    }
    if state.js_ready {
        push_to_webview(state);
    }
    // Focus now, while the click on the tray icon still lets this process take the
    // foreground; focusing later failed once the user had clicked elsewhere.
    state.window.set_focus();
    let session = state.popover_session.fetch_add(1, Ordering::SeqCst) + 1;
    watch_outside_press(state, session);
}

/// Closes the popover on a press outside it for as long as it is open. A blur alone is not
/// enough: a popover Windows refused to focus has no focus to lose, and once focus moves into
/// the WebView2 child the window's own blur has already fired (kept, as focus stayed here), so a
/// later click elsewhere can bring no second one. Either way the popover stayed open.
fn watch_outside_press(state: &TrayState, session: u64) {
    let current = state.popover_session.clone();
    let proxy = state.proxy.clone();
    let hwnd = state.window.hwnd();
    std::thread::spawn(move || {
        let mut was_down = mouse_button_down();
        loop {
            std::thread::sleep(PRESS_POLL);
            if current.load(Ordering::SeqCst) != session {
                return;
            }
            let down = mouse_button_down();
            if down && !was_down {
                let (x, y) = cursor_position();
                if !window_contains(hwnd, x, y) {
                    let _ = proxy.send_event(UserEvent::OutsidePress { session, x, y });
                    return;
                }
            }
            was_down = down;
        }
    });
}

fn mouse_button_down() -> bool {
    // SAFETY: GetAsyncKeyState has no preconditions.
    unsafe {
        (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000 != 0)
            || (GetAsyncKeyState(VK_RBUTTON as i32) as u16 & 0x8000 != 0)
    }
}

fn cursor_position() -> (i32, i32) {
    let mut point = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    // SAFETY: `point` is a valid out-pointer for the call.
    unsafe { GetCursorPos(&mut point) };
    (point.x, point.y)
}

fn window_contains(hwnd: isize, x: i32, y: i32) -> bool {
    let mut rect = windows_sys::Win32::Foundation::RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `hwnd` is the popover, alive while its session lasts; `rect` is a valid
    // out-pointer. A failed call leaves an empty rect, which contains nothing.
    unsafe { GetWindowRect(hwnd as HWND, &mut rect) };
    x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
}

/// A tray icon rect in physical pixels, for the placement and toggle decisions.
fn icon_area(rect: Rect) -> Area {
    Area {
        x: rect.position.x.round() as i32,
        y: rect.position.y.round() as i32,
        width: rect.size.width as i32,
        height: rect.size.height as i32,
    }
}

/// Opt-in diagnostics: set `AIUB_TRAY_TRACE=1` and every hide, blur and
/// report lands in `%TEMP%\ai-usagebar-tray-trace.log` with the window
/// that held the foreground. Off, this is a single atomic load.
fn trace(message: &str) {
    use std::io::Write;
    use std::sync::OnceLock;
    static ENABLED: OnceLock<bool> = OnceLock::new();
    if !*ENABLED.get_or_init(|| std::env::var_os("AIUB_TRAY_TRACE").is_some()) {
        return;
    }
    let path = std::env::temp_dir().join("ai-usagebar-tray-trace.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{} {message}", now_ms());
    }
}

/// "<hwnd> <class> '<title>'" of the foreground window, plus the cursor's
/// position, the window under it and whether a mouse button is down — enough
/// to tell a click outside from a window that activated itself.
fn foreground_window_label() -> String {
    // SAFETY: plain user32 queries; every buffer outlives its call.
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut title = [0u16; 128];
        let n = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32).max(0) as usize;
        let title = String::from_utf16_lossy(&title[..n]);
        let mut point = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
        GetCursorPos(&mut point);
        let under = WindowFromPoint(point);
        let buttons = mouse_button_down();
        format!(
            "{hwnd:?} {} '{}'; cursor ({}, {}) over {under:?} {}; button down = {buttons}",
            window_class(hwnd),
            crate::display::sanitize_untrusted_line(&title),
            point.x,
            point.y,
            window_class(under),
        )
    }
}

/// Windows shell surfaces that activate themselves now and then (a badge
/// refresh, an overflow relayout) without the user touching them. The last one
/// is the Windows 11 tray overflow flyout.
const SHELL_CLASSES: [&str; 5] = [
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "TrayNotifyWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
];

/// What a blur looks like from here: who took the foreground and whether a
/// mouse button is down. [`blur::verdict`] decides what it means.
fn blur_facts(guarded: bool) -> Blur {
    // SAFETY: plain user32 queries with valid out-pointers.
    let foreground = unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            Foreground::Nobody
        } else {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == GetCurrentProcessId() {
                Foreground::Ours
            } else if SHELL_CLASSES.contains(&window_class(hwnd).as_str()) {
                Foreground::Shell
            } else {
                Foreground::Other
            }
        }
    };
    Blur {
        button_down: mouse_button_down(),
        foreground,
        guarded,
    }
}

fn window_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: the buffer outlives the call; a null hwnd yields 0 chars.
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// Showing or focusing the window can bounce a `Focused(false)` through the
/// loop; ignore blurs for a moment instead of latching a flag.
const BLUR_GUARD: Duration = Duration::from_millis(400);

fn guard_blur(state: &mut TrayState) {
    state.blur_guard_until = Some(Instant::now() + BLUR_GUARD);
}

fn blur_guarded(state: &TrayState) -> bool {
    state
        .blur_guard_until
        .is_some_and(|until| Instant::now() < until)
}

fn hide_popover(state: &mut TrayState) {
    state.window.set_visible(false);
    state.popover_open = false;
    state.popover_session.fetch_add(1, Ordering::SeqCst);
    // Closing resets navigation (OpenUsage: scroll to top, Customize / Settings
    // close) so the next open lands on the dashboard — a screen choice still
    // waiting for `ready` included.
    state.pending_menu_action = None;
    if let Some(webview) = state.webview.as_ref() {
        let _ =
            webview.evaluate_script("window.__AIUB_VISIBLE__ && window.__AIUB_VISIBLE__(false)");
    }
}

fn position_window(window: &Window, tray_rect: Option<Rect>) {
    let size = window.outer_size();
    let (width, height) = (size.width as i32, size.height as i32);
    let (x, y) = if let Some(rect) = tray_rect {
        // Centered on the tray icon, on the side away from whichever edge the taskbar is on.
        let icon = icon_area(rect);
        match popover_monitor(window, tray_rect) {
            Some(monitor) => {
                let (full, work) = monitor_areas(&monitor);
                placement::beside_icon(full, work, icon, width, height, POPOVER_MARGIN)
            }
            None => (
                (icon.x + icon.width / 2 - width / 2).max(POPOVER_MARGIN),
                (icon.y - height - POPOVER_MARGIN).max(POPOVER_MARGIN),
            ),
        }
    } else if let Some(monitor) = popover_monitor(window, None) {
        // The global shortcut: no icon to hang from, so the corner by the taskbar.
        let (full, work) = monitor_areas(&monitor);
        let insets = Insets::by_taskbar(full, work, POPOVER_MARGIN);
        placement::corner_near_taskbar(full, work, width, height, insets)
    } else {
        (80, 80)
    };
    window.set_outer_position(PhysicalPosition::new(x, y));
}

fn build_tray(payload: &Value, ink: Ink) -> Result<TrayIcon, String> {
    let icon =
        icon_from_severity(worst_severity(payload), ink).map_err(|error| error.to_string())?;
    TrayIconBuilder::new()
        .with_icon(icon)
        .with_menu_on_left_click(false)
        .build()
        .map_err(|error| error.to_string())
}

/// The raster matching the shell's small-icon size for the current DPI
/// (`SM_CXSMICON`: 16 px at 100 %, 24 px at 150 %), so Windows draws it
/// without a second resample, in the ink that reads on the taskbar.
fn icon_from_severity(severity: Severity, ink: Ink) -> Result<Icon, tray_icon::BadIcon> {
    // SAFETY: GetSystemMetrics has no preconditions and touches no memory.
    let wanted = unsafe { GetSystemMetrics(SM_CXSMICON) };
    let wanted = u32::try_from(wanted).unwrap_or(16).max(16);
    let (mut rgba, size) = tray_icon_rgba(wanted, severity);
    apply_ink(&mut rgba, ink);
    Icon::from_rgba(rgba, size, size)
}

/// Redraw the tray glyph for the current report and taskbar.
fn refresh_icon(state: &mut TrayState) {
    if let Ok(icon) = icon_from_severity(worst_severity(&state.payload), state.ink) {
        let _ = state.tray.set_icon(Some(icon));
    }
}

/// The WebView2 user-data folder, pinned under the cache root (see `profile`) so the popover's
/// layout survives updates, a move of the exe and a read-only install dir. The first run adopts
/// the layout from the old profile next to the exe. If the folder cannot be created the context
/// carries no directory and WebView2 falls back to that old default: the popover still opens,
/// only without a stable profile.
fn popover_web_context() -> WebContext {
    let Some(dir) = crate::cache::xdg_cache_dir()
        .ok()
        .map(|root| profile::popover_data_dir(&root))
        .filter(|dir| std::fs::create_dir_all(dir).is_ok())
    else {
        return WebContext::new(None);
    };
    if let Ok(exe) = std::env::current_exe() {
        let _ = profile::adopt_legacy_local_storage(&profile::legacy_local_storage(&exe), &dir);
    }
    WebContext::new(Some(dir))
}

/// Cloak the startup window with DWM and mark it `WS_VISIBLE` without
/// activating or focusing it while WebView2 initializes (`#819`: WebView2 159
/// on Windows 11 26300 fails `attach_ipc_handler` with `0x80070578` when built
/// on a hidden `!WS_VISIBLE` parent `HWND`). Hide while still cloaked so no
/// frame ever flashes on screen.
fn build_initial_webview(
    web_context: &mut WebContext,
    window: &Window,
    proxy: EventLoopProxy<UserEvent>,
) -> Result<WebView, String> {
    let hwnd = window.hwnd() as HWND;
    let cloaked = set_window_cloaked(hwnd, true);
    if cloaked {
        // SAFETY: `hwnd` is the live popover window; `SW_SHOWNOACTIVATE` sets
        // `WS_VISIBLE` without stealing foreground focus while DWM cloaks it.
        unsafe {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
    let result = build_webview(web_context, window, proxy);
    if cloaked {
        // SAFETY: hide before uncloaking so no frame is composited.
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
        let _ = set_window_cloaked(hwnd, false);
    }
    if result.is_err() {
        destroy_child_windows(hwnd);
    }
    result
}

fn set_window_cloaked(hwnd: HWND, cloaked: bool) -> bool {
    let value = i32::from(cloaked);
    // SAFETY: `hwnd` is the live popover window; `value` outlives the call and
    // its byte size is passed as `cbattribute`.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK as u32,
            std::ptr::from_ref(&value).cast(),
            std::mem::size_of_val(&value) as u32,
        ) >= 0
    }
}

/// When `wry::WebViewBuilder::build` fails after creating its `WRY_WEBVIEW`
/// child container, `InnerWebView` is never constructed so its `Drop` never
/// destroys that child `HWND`. Clean up direct child windows before retrying.
fn destroy_child_windows(parent: HWND) {
    loop {
        // SAFETY: `parent` is the live popover window on this GUI thread.
        let child = unsafe { GetWindow(parent, GW_CHILD) };
        if child.is_null() {
            break;
        }
        // SAFETY: `child` was just returned as a child of `parent` on the
        // creating thread. Break if destruction fails so we cannot loop.
        if unsafe { DestroyWindow(child) } == 0 {
            break;
        }
    }
}

fn log_webview_error(stage: &str, error: &str) {
    let clean = crate::display::sanitize_untrusted_line(error);
    trace(&format!("webview build failed ({stage}): {clean}"));
    eprintln!("ai-usagebar-tray: the popover WebView could not start ({stage}): {clean}");
}

fn build_webview(
    web_context: &mut WebContext,
    window: &Window,
    proxy: EventLoopProxy<UserEvent>,
) -> Result<WebView, String> {
    // Transparent at creation and left that way (see `apply_popover_style`): WebView2 takes the
    // controller's default background from its creation options, and an opaque one never goes
    // back to transparent. Classic's page paints its own solid surface over the viewport.
    WebViewBuilder::new_with_web_context(web_context)
        .with_custom_protocol("aiub".into(), move |_id, request| {
            protocol_response(request)
        })
        .with_url("http://aiub.localhost/index.html")
        .with_ipc_handler(move |request| {
            // The bridge now writes to `config.toml` (`set-api-key`), so only
            // the popover's own frame may use it. wry stamps the message with
            // the sending script's absolute URL (`request.uri()`); any other
            // origin is dropped before the parse, without a reply.
            let uri = request.uri().to_string();
            if !ipc_origin::is_popover_origin(&uri, ipc_origin::Os::Windows) {
                return;
            }
            let body = request.body().clone();
            let _ = proxy.send_event(UserEvent::Ipc(body));
        })
        // The WebView never leaves the popover's origin: other web URLs go to
        // the default browser (the `open-url` command's path), the rest is
        // denied.
        .with_navigation_handler(|url| navigation_allowed(&url))
        .with_new_window_req_handler(|url, _features| {
            if navigation_allowed(&url) {
                NewWindowResponse::Allow
            } else {
                NewWindowResponse::Deny
            }
        })
        .with_transparent(true)
        .with_focused(false)
        .build(window)
        .map_err(|error| error.to_string())
}

/// What the WebView may do with a navigation or a `window.open` to `url`:
/// the popover's own origin loads in place; another web URL is handed to
/// `browse::open` (the `open-url` command's path) and denied in place; anything
/// else is denied.
fn navigation_allowed(url: &str) -> bool {
    match ipc_origin::navigation(url, ipc_origin::Os::Windows) {
        ipc_origin::Navigation::Allow => true,
        ipc_origin::Navigation::OpenExternal => {
            browse::open(url);
            false
        }
        ipc_origin::Navigation::Deny => false,
    }
}

fn protocol_response(request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let path = request.uri().path();
    let (body, mime): (&'static [u8], &str) = match path {
        "/" | "/index.html" => (INDEX_HTML.as_bytes(), "text/html; charset=utf-8"),
        "/popover.css" => (POPOVER_CSS.as_bytes(), "text/css; charset=utf-8"),
        "/popover.js" => (POPOVER_JS.as_bytes(), "text/javascript; charset=utf-8"),
        _ => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Cow::Borrowed(b"" as &[u8]))
                .unwrap_or_else(|_| Response::new(Cow::Borrowed(b"" as &[u8])));
        }
    };
    Response::builder()
        .header(CONTENT_TYPE, mime)
        .header("Access-Control-Allow-Origin", "*")
        .body(Cow::Borrowed(body))
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(body)))
}

struct SingleInstance(HANDLE);

impl SingleInstance {
    /// A relaunch after an update races the old process's exit; keep
    /// retrying for a bounded time instead of silently quitting.
    fn acquire_waiting(wait: bool) -> Option<Self> {
        if !wait {
            return Self::acquire();
        }
        let deadline = Instant::now() + RELAUNCH_WAIT;
        loop {
            if let Some(instance) = Self::acquire() {
                return Some(instance);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    fn acquire() -> Option<Self> {
        let name: Vec<u16> = "Local\\ai-usagebar-tray\0".encode_utf16().collect();
        // SAFETY: `name` is a NUL-terminated UTF-16 mutex name in the Local
        // namespace. A null security descriptor uses the default DACL.
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            // Mutex API failed; do not block launch. Drop skips CloseHandle.
            return Some(Self(handle));
        }
        let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        if exists {
            unsafe { CloseHandle(handle) };
            return None;
        }
        Some(Self(handle))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        if !self.handle_is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

impl SingleInstance {
    fn handle_is_null(&self) -> bool {
        self.0.is_null()
    }
}

#[cfg(test)]
mod tests {
    use super::{MIN_POPOVER_HEIGHT, WORK_AREA_MARGIN, clamp_popover_height};

    #[test]
    fn clamp_raises_requests_below_the_minimum() {
        assert_eq!(clamp_popover_height(40.0, 1080.0), MIN_POPOVER_HEIGHT);
    }

    #[test]
    fn clamp_keeps_requests_within_range_rounded() {
        assert_eq!(clamp_popover_height(512.4, 1080.0), 512.0);
        assert_eq!(clamp_popover_height(512.6, 1080.0), 513.0);
    }

    #[test]
    fn clamp_caps_requests_at_work_area_minus_margin() {
        assert_eq!(
            clamp_popover_height(5000.0, 1080.0),
            1080.0 - WORK_AREA_MARGIN
        );
    }

    #[test]
    fn clamp_never_shrinks_below_minimum_on_tiny_work_area() {
        assert_eq!(clamp_popover_height(300.0, 100.0), MIN_POPOVER_HEIGHT);
        assert_eq!(clamp_popover_height(50.0, 10.0), MIN_POPOVER_HEIGHT);
    }
}
