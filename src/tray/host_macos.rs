//! NSStatusItem + WKWebView popover. macOS-only.

use std::borrow::Cow;
use std::cell::Cell;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use block2::RcBlock;
use fs2::FileExt;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{AnyThread, Message};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSAutoresizingMaskOptions, NSBezierPath, NSButton, NSColor,
    NSCompositingOperation, NSEvent, NSEventMask, NSEventModifierFlags, NSFont,
    NSFontAttributeName, NSFontWeightSemibold, NSForegroundColorAttributeName, NSGlassEffectView,
    NSGlassEffectViewStyle, NSImage, NSImageScaling, NSPasteboard, NSPasteboardTypePNG,
    NSPasteboardTypeString, NSScreen, NSStringDrawing, NSView, NSVisualEffectBlendingMode,
    NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView, NSWindow,
    NSWindowOrderingMode,
};
use objc2_foundation::{
    MainThreadMarker, NSAttributedStringKey, NSData, NSDictionary, NSPoint, NSRect, NSSize,
    NSString,
};
use objc2_quartz_core::kCACornerCurveContinuous;
use serde_json::{Value, json};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::macos::{
    ActivationPolicy, EventLoopExtMacOS, WindowBuilderExtMacOS, WindowExtMacOS,
};
use tao::window::{Window, WindowBuilder};
use tray_icon::menu::{ContextMenu, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use wry::http::{Request, Response, StatusCode, header::CONTENT_TYPE};
use wry::{NewWindowResponse, WebView, WebViewBuilder, WebViewBuilderExtDarwin};

use super::browse;
use super::hotkey::{self, HotkeyBinding};
use super::icon::{Severity, tray_icon_rgba};
use super::ipc_origin;
use super::marks;
use super::menu_bar::{self, LogoSegment, MenuBarLook, StatusItemContent};
use super::options_menu::{self, OptionsAction, OptionsLabels};
use super::panel::{
    CLICK_LOCK_MS, CORNER_RADIUS, CocoaRect, FALLBACK_WORK_AREA_HEIGHT, PopoverPlacement,
    WINDOW_HEIGHT, WINDOW_WIDTH, clamp_popover_height, cocoa_popover_frame, menu_bar_bottom_y,
};
use super::payload::{
    AccountSwitchFact, HostFacts, SharedFacts, facts_snapshot, host_payload, with_facts,
    wrap_report,
};
use super::strip::{
    BARS_PIXEL_SIDE, BARS_POINT_SIDE, HiddenRows, Stars, UsageReading, bar_fill, bars_layout,
    bars_rgba, content_from_payload, parse_hidden_rows, parse_strip_ipc, tooltip,
};
use super::style::PopoverStyle;
use super::updates::{RestartOutcome, RestartTarget, Updates};
use super::{RELAUNCH_ENV, now_ms, startup, tui_launch, update_flow};
use crate::config::{Config, UpdateMode};
use crate::update::{current_os, sweep_old};

const INDEX_HTML: &str = include_str!(concat!(env!("OUT_DIR"), "/popover/index.html"));
const POPOVER_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/popover/popover.css"));
const POPOVER_JS: &str = include_str!(concat!(env!("OUT_DIR"), "/popover/popover.js"));

/// How long a relaunched process keeps retrying the lock.
const RELAUNCH_WAIT: Duration = Duration::from_secs(10);

enum UserEvent {
    Tray(TrayIconEvent),
    /// A fallback-menu item fired (#249); only attached when the webview is absent.
    Menu(MenuEvent),
    Ipc(String),
    Report(Value),
    FocusPopover,
    /// A mouse press while the popover is open, in another app or on our own status item.
    ClickOutside,
    Hotkey,
    Facts,
    /// An update is ready: start the verified exe and quit (rolling back and
    /// staying alive on spawn failure), or, with `None`, just quit because
    /// Scoop's script installs the update and starts the new tray itself.
    Restart(Option<RestartTarget>),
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
    /// No pin: the window, and so WKWebView's prefers-color-scheme, follows the OS.
    System,
}

/// Cache key for the native provider-logo image; only visible strip inputs matter.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LogoStripKey {
    segments: Vec<LogoSegment>,
}

/// One premeasured provider segment captured by the AppKit drawing block.
struct LogoStripItem {
    mark: Option<Retained<NSImage>>,
    /// The short name, drawn after the mark (Quattro look) or in its place.
    name: Option<Retained<NSString>>,
    values: Vec<Retained<NSString>>,
    label_width: f64,
    value_width: f64,
}

impl Theme {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    /// The appearance a resize command asks for. System never pins the scheme
    /// the page resolved: WKWebView reads prefers-color-scheme from this
    /// window, so a pin left by Light or Dark would answer for the OS forever (#709).
    fn from_resize(value: &Value) -> Option<Self> {
        let theme = Self::parse(value.get("theme")?.as_str()?)?;
        if value.get("system").and_then(Value::as_bool) == Some(true) {
            Some(Self::System)
        } else {
            Some(theme)
        }
    }
}

/// Items of the emergency menu (#249), kept alive so their ids can be matched
/// against incoming `MenuEvent`s. Built only by [`attach_fallback_menu`].
struct FallbackMenu {
    refresh: MenuItem,
    quit: MenuItem,
}

struct TrayState {
    window: Window,
    webview: Option<WebView>,
    tray: TrayIcon,
    /// AppKit main menu holding the standard Edit shortcuts (`Cmd+V/C/X/A/Z`).
    /// Kept alive for the event loop's lifetime because dropping a `muda::Menu`
    /// clears `NSApplication.mainMenu`.
    _app_menu: Menu,
    /// Emergency status-item menu, attached only when `webview` is `None`
    /// (#249): an accessory app shows no app menu, so this is the only quit
    /// affordance when the popover cannot be built.
    fallback_menu: Option<FallbackMenu>,
    /// Labels for the right-click Options menu; the popover refreshes them by
    /// language with the `menu-labels` IPC.
    menu_labels: OptionsLabels,
    /// A right-click screen choice made before the popover's `ready`: the hook
    /// only exists after it, so the choice waits for `ready` to run.
    pending_menu_action: Option<&'static str>,
    worker: mpsc::Sender<WorkerCmd>,
    proxy: EventLoopProxy<UserEvent>,
    payload: Value,
    js_ready: bool,
    popover_open: bool,
    /// The global mouse-down monitor, installed while the popover is open.
    outside_clicks: Option<Retained<AnyObject>>,
    /// The local `flagsChanged` monitor, installed while the popover is open (#759).
    command_keys: Option<Retained<AnyObject>>,
    /// Command presses that monitor saw, shared with its block: a focus loss while one is
    /// held, or just after, is a keyboard switch and closes the popover.
    command_latch: Rc<Cell<super::blur::CommandLatch>>,
    /// The last hide caused by a mouse press, and when, in Cocoa points: the status item's
    /// mouse-up that follows a press on it then closes the popover instead of reopening it.
    last_press_hide: Option<(Instant, super::blur::PressHide)>,
    /// Cocoa (points, y-up) location of the last click / shortcut, used to
    /// keep the popover on that screen instead of tao's primary-display space.
    last_anchor: Option<(f64, f64)>,
    /// Last CSS/logical height from the `resize` IPC; not derived from
    /// `inner_size / scale_factor`, which is wrong after a scale-factor change.
    popover_height: f64,
    /// `[tray] width`; `None` is each style's own width.
    popover_width: Option<u16>,
    /// Last style the page reported; the AppKit material view shows only for `Native`.
    style: PopoverStyle,
    /// The AppKit material behind WKWebView, hidden while the style is Classic.
    native_background: Option<Retained<NSView>>,
    facts: SharedFacts,
    hotkey: Option<HotkeyBinding>,
    stars: Stars,
    strip_order: Vec<String>,
    strip_order_known: bool,
    menu_bar_look: MenuBarLook,
    /// `[tray] menu_bar_short_name`: the Quattro look's short name beside the mark.
    menu_bar_short_name: bool,
    /// The popover's Used/Left reading, from its `strip` IPC.
    usage_reading: UsageReading,
    /// Metrics hidden in the popover's Customize, from its `strip` IPC; the
    /// Quattro look's highest window leaves them out.
    hidden_rows: HiddenRows,
    /// Provider id the popover has selected; the Quattro look draws this one.
    selected_provider: Option<String>,
    menu_bar_logo_key: Option<LogoStripKey>,
    notifications_enabled: bool,
    notifications_threshold: u8,
}

pub fn run() -> i32 {
    let relaunched = std::env::var_os(RELAUNCH_ENV).is_some();
    let Some(lock) = SingleInstance::acquire_waiting(relaunched) else {
        return 0;
    };
    if let Err(error) = run_loop(lock) {
        eprintln!("{error}");
        return 1;
    }
    0
}

fn run_loop(lock: SingleInstance) -> Result<(), String> {
    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    event_loop.set_activation_policy(ActivationPolicy::Accessory);
    let app_menu = install_edit_menu();
    let proxy = event_loop.create_proxy();

    {
        let proxy = proxy.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            let _ = proxy.send_event(UserEvent::Tray(event));
        }));
    }
    // The fallback menu (#249) delivers its selections here, the same shared
    // muda channel the Windows host's context menu uses.
    {
        let proxy = proxy.clone();
        MenuEvent::set_event_handler(Some(move |event| {
            let _ = proxy.send_event(UserEvent::Menu(event));
        }));
    }
    let window = WindowBuilder::new()
        .with_title("AI Usage")
        .with_inner_size(LogicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT))
        .with_visible(false)
        .with_decorations(false)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_focused(false)
        .with_transparent(true)
        .with_has_shadow(true)
        .build(&event_loop)
        .map_err(|error: tao::error::OsError| error.to_string())?;

    let config = Config::load().unwrap_or_default();
    let facts: SharedFacts = Arc::new(Mutex::new(host_facts(&config)));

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
    // Leftovers from the swap that put this binary in place.
    if let Ok(dir) = update_flow::install_dir() {
        let _ = sweep_old(&dir, current_os());
    }
    let (cmd_tx, cmd_rx) = mpsc::channel();
    spawn_worker(proxy.clone(), cmd_rx, facts.clone());
    let _ = cmd_tx.send(WorkerCmd::Refresh);

    let empty = wrap_report("{}", &facts_snapshot(&facts), now_ms(), None);
    let menu_bar_look = MenuBarLook::from_style(config.tray.menu_bar_style.as_deref());
    let tray = build_tray()?;

    let webview = match build_webview(&window, proxy.clone()) {
        Ok(webview) => Some(webview),
        Err(error) => {
            eprintln!(
                "ai-usagebar-tray: the popover WebView could not start: {}",
                crate::display::sanitize_untrusted_line(&error)
            );
            None
        }
    };
    // #249: when the WKWebView could not be built there is no popover, and an
    // accessory app shows no app menu — attach the emergency menu so the status
    // item still offers Refresh and a clean Quit. Normal operation never
    // attaches one (see `build_tray`).
    let fallback_menu = if menu_bar::fallback_menu_attached(webview.is_some()) {
        Some(attach_fallback_menu(&tray))
    } else {
        None
    };
    round_corners(&window);
    let native_background = install_native_background(&window);

    let mut state = TrayState {
        window,
        webview,
        tray,
        _app_menu: app_menu,
        fallback_menu,
        menu_labels: OptionsLabels::default(),
        pending_menu_action: None,
        worker: cmd_tx,
        proxy: proxy.clone(),
        payload: empty,
        js_ready: false,
        popover_open: false,
        outside_clicks: None,
        command_keys: None,
        command_latch: Rc::new(Cell::new(super::blur::CommandLatch::new(false))),
        last_press_hide: None,
        last_anchor: None,
        popover_height: WINDOW_HEIGHT,
        popover_width: config.tray.width,
        style: PopoverStyle::Classic,
        native_background,
        facts,
        hotkey: hotkey_binding,
        stars: Stars::new(),
        strip_order: Vec::new(),
        strip_order_known: false,
        menu_bar_look,
        menu_bar_short_name: config.tray.menu_bar_short_name(),
        usage_reading: UsageReading::Used,
        hidden_rows: HiddenRows::new(),
        selected_provider: None,
        menu_bar_logo_key: None,
        notifications_enabled: config.notifications.enabled,
        notifications_threshold: config.notifications.threshold,
    };
    apply_strip_icon(&mut state);
    let mut lock = Some(lock);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Tray(tray_event)) => handle_tray(&mut state, tray_event),
            Event::UserEvent(UserEvent::Menu(menu_event)) => {
                handle_menu(&mut state, &menu_event, control_flow);
            }
            Event::UserEvent(UserEvent::Ipc(body)) => handle_ipc(&mut state, &body, control_flow),
            Event::UserEvent(UserEvent::Report(payload)) => apply_payload(&mut state, payload),
            Event::UserEvent(UserEvent::Facts) => apply_facts(&mut state),
            Event::UserEvent(UserEvent::Hotkey) => toggle_popover_from_keyboard(&mut state),
            Event::UserEvent(UserEvent::Restart(target)) => {
                let outcome = super::updates::finish_restart(target, &state.facts, |exe| {
                    if startup::is_launchd_job() {
                        // launchd may end this process before `LoopDestroyed` runs, and
                        // the tray it starts tries the lock only once.
                        super::device_login::stop_all();
                        drop(lock.take());
                    }
                    relaunch(exe, || startup::restart_job(exe))
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                });
                match outcome {
                    RestartOutcome::Exit => {
                        let _ = state.worker.send(WorkerCmd::Shutdown);
                        super::device_login::stop_all();
                        drop(lock.take());
                        *control_flow = ControlFlow::Exit;
                    }
                    RestartOutcome::StayAlive(error) => {
                        if lock.is_none() {
                            lock = SingleInstance::acquire();
                        }
                        eprintln!("ai-usagebar-tray: {error}");
                        apply_facts(&mut state);
                    }
                }
            }
            Event::UserEvent(UserEvent::FocusPopover) => {
                if state.popover_open {
                    state.window.set_focus();
                }
            }
            Event::UserEvent(UserEvent::ClickOutside) => {
                // The global monitor also fires for a press on our own status item, ahead of
                // the item's own mouse events, so a second icon click usually closes it here.
                if state.popover_open {
                    hide_popover_for_press(&mut state);
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(false),
                ..
            } => {
                if state.popover_open {
                    let button_down = mouse_button_down();
                    let keyboard_switch = state.command_latch.get().keyboard_switch(Instant::now());
                    if super::blur::macos_verdict(button_down, keyboard_switch)
                        == super::blur::Verdict::Hide
                    {
                        if button_down {
                            hide_popover_for_press(&mut state);
                        } else {
                            hide_popover(&mut state);
                        }
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(true),
                ..
            } => {
                // While another app held focus the monitor missed its key events, so catch up
                // with what the keyboard holds now.
                if state.popover_open {
                    let mut latch = state.command_latch.get();
                    latch.resync(command_down());
                    state.command_latch.set(latch);
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => hide_popover(&mut state),
            Event::LoopDestroyed => {
                let _ = state.worker.send(WorkerCmd::Shutdown);
                // A sign-in CLI would otherwise outlive the tray, polling.
                super::device_login::stop_all();
            }
            _ => {}
        }
    })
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
                        Ok(WorkerCmd::SetUpdates(mode)) => rt.block_on(updates.set_mode(mode)),
                        Ok(WorkerCmd::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                            return;
                        }
                    }
                }
            }
        })
        .ok();
}

fn run_detection(force: bool) {
    if let Ok(state_path) = crate::detect::default_state_path() {
        let _ = crate::detect::run_once(None, &state_path, force);
    }
}

fn host_facts(config: &Config) -> HostFacts {
    let mut facts = HostFacts::new(env!("CARGO_PKG_VERSION"), startup::is_enabled());
    facts.updates = config.tray.updates().as_str().into();
    facts.refresh_secs = config.tray.refresh_minutes() * 60;
    facts.popover_width = config.tray.width;
    facts.popover_width_defaults = [
        WINDOW_WIDTH as u16,
        super::style::NATIVE_WINDOW_WIDTH as u16,
    ];
    facts.accounts = account_facts(config);
    facts
}

/// The `accounts` key of the Claude Desktop app's own logins: the switch on a
/// Claude card the CLI does not know, which moves the app alone.
const DESKTOP_VENDOR: &str = "claude-desktop";

/// Which Claude CLI, Claude Desktop and Codex logins are active, for the switch
/// control on each account's card. Read fresh on every report, so a switch made
/// from the terminal shows up too.
fn account_facts(config: &Config) -> Vec<AccountSwitchFact> {
    let mut out = Vec::new();
    if let Some((labels, active)) = crate::claude_desktop::Paths::resolve(&config.anthropic)
        .ok()
        .and_then(|paths| crate::claude_desktop::switchable(&paths))
    {
        out.push(AccountSwitchFact {
            vendor: DESKTOP_VENDOR.into(),
            active,
            labels,
            prepare_enabled: config
                .anthropic
                .desktop_prepare_binary
                .as_ref()
                .is_some_and(|path| path.is_absolute() && path.is_file()),
            ..AccountSwitchFact::default()
        });
    }
    let claude = config.anthropic.all_accounts();
    if config.anthropic.enabled && !claude.is_empty() {
        let active = crate::anthropic::cli_account::home_claude_json()
            .ok()
            .and_then(|home| crate::anthropic::cli_account::resolve_active_label(&home, &claude));
        out.push(AccountSwitchFact {
            vendor: "anthropic".into(),
            active,
            labels: claude.iter().map(|account| account.label.clone()).collect(),
            ..AccountSwitchFact::default()
        });
    }
    let codex = &config.openai.accounts;
    if config.openai.enabled && !codex.is_empty() {
        let active = config
            .openai
            .resolve_auth_path(None)
            .ok()
            .and_then(|default| crate::openai::account::resolve_active_label(&default, codex));
        out.push(AccountSwitchFact {
            vendor: "openai".into(),
            active,
            labels: codex.iter().map(|account| account.label.clone()).collect(),
            ..AccountSwitchFact::default()
        });
    }
    out
}

/// Replace the account facts with a fresh read, keeping any running switch
/// and the last error attached to their vendor.
fn refresh_account_facts(facts: &SharedFacts) {
    let fresh = account_facts(&Config::load().unwrap_or_default());
    with_facts(facts, |f| {
        f.accounts = fresh
            .into_iter()
            .map(|mut fact| {
                if let Some(old) = f.accounts.iter().find(|old| old.vendor == fact.vendor) {
                    fact.target.clone_from(&old.target);
                    fact.switching = old.switching;
                    fact.error.clone_from(&old.error);
                    fact.prepare_target.clone_from(&old.prepare_target);
                    fact.preparing = old.preparing;
                    fact.prepare_error.clone_from(&old.prepare_error);
                    fact.prepared_reset.clone_from(&old.prepared_reset);
                }
                fact
            })
            .collect();
    });
}

/// Run `account switch` out of process, through this binary's `account` mode,
/// exactly as a terminal would: the Claude half may quit and reopen the Desktop app, and its errors
/// arrive on stderr, which becomes the card's message. Runs on its own thread,
/// so a slow switch never holds up the refresh worker; the switch is a
/// transaction with its own rollback, so it is left to finish rather than
/// killed on a timer.
fn run_account_switch(facts: &SharedFacts, vendor: &str, label: &str) {
    let error = match std::env::current_exe() {
        Ok(tray) => switch_with(&tray, vendor, label),
        Err(error) => format!("could not locate the running tray binary: {error}"),
    };
    with_facts(facts, |f| {
        for fact in f.accounts.iter_mut().filter(|fact| fact.vendor == vendor) {
            fact.switching = false;
            fact.error.clone_from(&error);
        }
    });
}

/// The switch itself, run by this tray binary in its `account` mode (see
/// `src/bin/ai-usagebar-tray.rs`); returns the error to show, or empty on
/// success.
fn switch_with(tray: &std::path::Path, vendor: &str, label: &str) -> String {
    let mut command = std::process::Command::new(tray);
    command.args(["account", "switch", "--yes"]);
    match vendor {
        "openai" => {
            command.arg("--codex");
        }
        DESKTOP_VENDOR => {
            command.arg("--desktop");
        }
        _ => {}
    }
    command.arg("--").arg(label);
    match command.stdin(std::process::Stdio::null()).output() {
        Ok(output) if output.status.success() => String::new(),
        Ok(output) => String::from_utf8_lossy(&output.stderr)
            .lines()
            .map(str::trim)
            .rfind(|line| !line.is_empty())
            .map(|line| {
                line.trim_start_matches("ai-usagebar account switch: ")
                    .to_string()
            })
            .unwrap_or_else(|| format!("account switch exited with {}", output.status)),
        Err(error) => format!("could not run the account switch: {error}"),
    }
}

async fn push_report(proxy: &EventLoopProxy<UserEvent>, facts: &SharedFacts) {
    refresh_account_facts(facts);
    super::providers::refresh_due(facts);
    let mut snapshot = facts_snapshot(facts);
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
    state.payload = payload;
    stamp_facts(state);
    apply_strip_icon(state);
    if state.js_ready {
        push_to_webview(state);
    }
}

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

fn apply_strip_icon(state: &mut TrayState) {
    let content = content_from_payload(&state.payload, &state.stars, &state.strip_order);
    let tooltip_text = tooltip(&content, state.usage_reading);
    state.tray.set_title(Some(""));
    let segments = menu_bar::logo_segments(
        &content,
        &state.payload,
        state.menu_bar_look,
        state.selected_provider.as_deref(),
        state.menu_bar_short_name,
        state.usage_reading,
        &state.hidden_rows,
    );
    let has_content = if state.menu_bar_look == MenuBarLook::Chart {
        !content.bars.is_empty()
    } else {
        !segments.is_empty()
    };
    match menu_bar::status_item_content(state.menu_bar_look, has_content) {
        StatusItemContent::AppIcon => {
            state.menu_bar_logo_key = None;
            set_static_status_icon(state);
        }
        StatusItemContent::Chart => {
            state.menu_bar_logo_key = None;
            let fractions = menu_bar::chart_fractions(&content);
            if let Ok(icon) = bars_icon(&fractions) {
                let _ = state.tray.set_icon_templated(Some(icon));
            }
            if let Some(image) = template_bars_image(&fractions) {
                set_status_button_image(Some(&image));
            }
        }
        StatusItemContent::Logos => {
            let key = LogoStripKey {
                segments: segments.clone(),
            };
            if state.menu_bar_logo_key.as_ref() != Some(&key) {
                let image = logo_strip_image(&segments);
                let _ = state.tray.set_icon_templated(None);
                set_status_button_image(Some(&image));
                state.menu_bar_logo_key = Some(key);
            }
        }
    }
    // Synchronize tray-icon's mouse-event view after native image changes.
    let _ = state.tray.set_tooltip(Some(tooltip_text.as_str()));
}

fn bars_icon(fractions: &[f64]) -> Result<Icon, tray_icon::BadIcon> {
    let rgba = bars_rgba(fractions, BARS_PIXEL_SIDE);
    Icon::from_rgba(rgba, BARS_PIXEL_SIDE, BARS_PIXEL_SIDE)
}

fn static_icon() -> Result<Icon, tray_icon::BadIcon> {
    let (rgba, size) = tray_icon_rgba(BARS_PIXEL_SIDE, Severity::Low);
    Icon::from_rgba(rgba, size, size)
}

fn set_static_status_icon(state: &mut TrayState) {
    let _ = state.tray.set_icon_templated(None);
    if let Some(image) = svg_image(include_bytes!("../../macos/menu-bar-icon.svg")) {
        let side = f64::from(BARS_POINT_SIDE);
        image.setSize(NSSize::new(side, side));
        image.setTemplate(true);
        set_status_button_image(Some(&image));
        return;
    }
    set_status_button_image(None);
    if let Ok(icon) = static_icon() {
        let _ = state.tray.set_icon_templated(Some(icon));
    }
}

enum ShortcutOutcome {
    Bound(String),
    Cleared,
    Refused { attempted: String, reason: String },
}

fn bind_shortcut(binding: Option<&mut HotkeyBinding>, value: &str) -> ShortcutOutcome {
    let Some(binding) = binding else {
        return ShortcutOutcome::Refused {
            attempted: value.trim().to_string(),
            reason: "Could not set up the global shortcut".into(),
        };
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return match binding.apply(None) {
            Ok(()) => ShortcutOutcome::Cleared,
            Err(reason) => ShortcutOutcome::Refused {
                attempted: String::new(),
                reason,
            },
        };
    }
    match super::hotkey::normalize(trimmed) {
        Ok(normalized) => match binding.apply(Some(&normalized.canonical)) {
            Ok(()) => ShortcutOutcome::Bound(normalized.canonical),
            Err(reason) => ShortcutOutcome::Refused {
                attempted: normalized.canonical,
                reason,
            },
        },
        Err(reason) => ShortcutOutcome::Refused {
            attempted: trimmed.to_string(),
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

/// Start the freshly swapped binary. A tray that "Start at Login" started is a
/// launchd job and has to stay one, so a helper attempts to register the job
/// again: a copy outside the job survives a WindowServer crash without its icon
/// but with the lock, and the tray launchd starts at the next login finds the
/// lock taken and quits.
///
/// Any other tray starts its own copy, which waits for our lock
/// (`RELAUNCH_ENV`). Its own process group is what lets it outlive us when we
/// are the job but could not register it again: when a job's process exits,
/// launchd kills the rest of the job's process group. Returns that copy, or
/// `None` when the restart helper owns the restart.
fn relaunch(
    exe: &std::path::Path,
    restart_job: impl FnOnce() -> bool,
) -> std::io::Result<Option<std::process::Child>> {
    use std::os::unix::process::CommandExt;
    if restart_job() {
        return Ok(None);
    }
    std::process::Command::new(exe)
        .env(RELAUNCH_ENV, "1")
        .process_group(0)
        .spawn()
        .map(Some)
}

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
    let json = popover_payload(state);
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

/// Puts the validated PNG on the system pasteboard. The pattern is OpenUsage's
/// `ShareCardRenderer.copyToPasteboard`: clear the general pasteboard, then set the PNG
/// type. Returns whether `setData:` succeeded — the host only answers `true` when it does.
fn copy_png_to_clipboard(bytes: &[u8]) -> bool {
    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.clearContents();
    let data = NSData::with_bytes(bytes);
    // SAFETY: AppKit exports the PNG pasteboard type name for the lifetime of the process.
    unsafe { pasteboard.setData_forType(Some(&data), NSPasteboardTypePNG) }
}

/// Puts plain text on the general pasteboard: the sign-in sheet's one-time code.
fn copy_text_to_clipboard(text: &str) -> bool {
    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.clearContents();
    let string = NSString::from_str(text);
    // SAFETY: AppKit exports the string pasteboard type name for the lifetime of the process.
    unsafe { pasteboard.setString_forType(&string, NSPasteboardTypeString) }
}

fn popover_payload(state: &TrayState) -> String {
    let mut payload = state.payload.clone();
    payload["menu_bar_look"] = json!(state.menu_bar_look.picker_value());
    payload["menu_bar_short_name"] = json!(state.menu_bar_short_name);
    payload["notifications_enabled"] = json!(state.notifications_enabled);
    payload["notifications_threshold"] = json!(state.notifications_threshold);
    host_payload(&payload)
}

fn handle_tray(state: &mut TrayState, event: TrayIconEvent) {
    // With the fallback menu attached (#249) AppKit routes clicks to the menu
    // and there is no popover to toggle; anything that still arrives here is
    // ignored rather than flashing an empty window.
    if state.fallback_menu.is_some() {
        return;
    }
    if let TrayIconEvent::Click {
        button,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        match button {
            MouseButton::Left => {
                let press = state.last_press_hide.take();
                let elapsed_ms = press.map_or(u128::MAX, |(at, _)| at.elapsed().as_millis());
                if state.popover_open {
                    hide_popover(state);
                } else if status_item_area(&state.tray).is_some_and(|icon| {
                    super::blur::is_toggle_close(press.map(|(_, p)| p), elapsed_ms, icon)
                }) {
                    // The press on the icon already closed the popover (the outside-click
                    // monitor or the focus loss); this mouse-up is the rest of that click, so it
                    // stays closed.
                } else {
                    state.last_anchor = Some(cocoa_mouse());
                    show_popover(state);
                }
            }
            MouseButton::Right => {
                state.last_press_hide = None;
                // Close first so the menu does not land on the open panel; the
                // anchor also feeds `show_popover` if a screen item reopens it.
                if state.popover_open {
                    hide_popover(state);
                }
                state.last_anchor = Some(cocoa_mouse());
                show_options_menu(state);
            }
            MouseButton::Middle => {}
        }
    }
}

/// A menu selection: the fallback menu (#249) keeps its own routing, and the
/// right-click Options menu routes through the shared action ids. Quit exits
/// the event loop — the same path the popover's own Quit control takes
/// ("quit" IPC → `ControlFlow::Exit`), so `LoopDestroyed` still shuts the
/// worker down cleanly instead of leaving it mid-fetch.
fn handle_menu(state: &mut TrayState, event: &MenuEvent, control_flow: &mut ControlFlow) {
    if let Some(menu) = state.fallback_menu.as_ref() {
        if event.id == menu.quit.id() {
            *control_flow = ControlFlow::Exit;
        } else if event.id == menu.refresh.id() {
            let _ = state.worker.send(WorkerCmd::Refresh);
        }
        return;
    }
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

/// Build the emergency status-item menu and hand it to the tray (#249). The
/// menu takes the clicks (`NSStatusItem` menu interception, the behavior
/// `build_tray` normally avoids) — with no webview there is no popover for
/// them to open instead.
fn attach_fallback_menu(tray: &TrayIcon) -> FallbackMenu {
    let [refresh, quit] = menu_bar::fallback_menu_items();
    let refresh = MenuItem::with_id(refresh.id, refresh.label, true, None);
    let quit = MenuItem::with_id(quit.id, quit.label, true, None);
    let menu = Menu::new();
    let _ = menu.append_items(&[&refresh, &quit]);
    tray.set_menu(Some(Box::new(menu) as Box<dyn ContextMenu>));
    tray.set_show_menu_on_left_click(true);
    tray.set_show_menu_on_right_click(true);
    FallbackMenu { refresh, quit }
}

/// Install a minimal `NSApplication.mainMenu` with the standard macOS Edit
/// submenu so `WKWebView` text inputs respond to `Cmd+V`, `Cmd+C`, `Cmd+X`,
/// `Cmd+A`, `Cmd+Z`, and `Cmd+Shift+Z`.
///
/// An `ActivationPolicy::Accessory` app displays no top menu bar, and `tao`
/// leaves `mainMenu` unset, so `wry`'s `WryWebViewParent::keyDown:` otherwise
/// finds no menu to forward key equivalents through. The returned `Menu` must
/// stay alive for the event loop's lifetime — dropping it clears `mainMenu`.
fn install_edit_menu() -> Menu {
    let menu = Menu::new();
    // AppKit treats the first top-level item of `mainMenu` as the application
    // menu; the Edit submenu sits behind it.
    let app_submenu = Submenu::new("AI Usage", true);
    let edit_submenu = Submenu::new("Edit", true);
    for item in menu_bar::edit_menu_items() {
        let predefined = match item {
            menu_bar::EditMenuItem::Undo => PredefinedMenuItem::undo(None),
            menu_bar::EditMenuItem::Redo => PredefinedMenuItem::redo(None),
            menu_bar::EditMenuItem::Separator => PredefinedMenuItem::separator(),
            menu_bar::EditMenuItem::Cut => PredefinedMenuItem::cut(None),
            menu_bar::EditMenuItem::Copy => PredefinedMenuItem::copy(None),
            menu_bar::EditMenuItem::Paste => PredefinedMenuItem::paste(None),
            menu_bar::EditMenuItem::PasteAndMatchStyle => {
                PredefinedMenuItem::paste_and_match_style(None)
            }
            menu_bar::EditMenuItem::SelectAll => PredefinedMenuItem::select_all(None),
        };
        let _ = edit_submenu.append(&predefined);
    }
    let _ = menu.append_items(&[&app_submenu, &edit_submenu]);
    menu.init_for_nsapp();
    menu
}

fn persist_menu_bar_value(key: &str, value: toml_edit::Value) {
    if let Some(path) = config_path() {
        let _ = crate::config::set_tray_value(&path, key, Some(value));
    }
}

/// A switch the popover asks for is honored only for a vendor and label the
/// host itself reported, and never while a switch or a prepare is running.
fn account_switch_allowed(accounts: &[AccountSwitchFact], vendor: &str, label: &str) -> bool {
    accounts.iter().any(|fact| {
        fact.vendor == vendor
            && !fact.switching
            && !fact.preparing
            && fact.active.as_deref() != Some(label)
            && fact.labels.iter().any(|known| known == label)
    })
}

/// Start a switch the popover asked for. Only a vendor and label the host
/// itself reported are accepted, and never while one is already running.
fn request_account_switch(state: &mut TrayState, value: &Value) {
    let vendor = value.get("vendor").and_then(Value::as_str).unwrap_or("");
    let label = value.get("label").and_then(Value::as_str).unwrap_or("");
    if !account_switch_allowed(&facts_snapshot(&state.facts).accounts, vendor, label) {
        return;
    }
    with_facts(&state.facts, |f| {
        for fact in f.accounts.iter_mut().filter(|fact| fact.vendor == vendor) {
            fact.target = label.to_string();
            fact.switching = true;
            fact.error.clear();
        }
    });
    apply_facts(state);
    let facts = state.facts.clone();
    let proxy = state.proxy.clone();
    let worker = state.worker.clone();
    let failed_vendor = vendor.to_string();
    let (vendor, label) = (vendor.to_string(), label.to_string());
    let spawned = std::thread::Builder::new()
        .name("ai-usagebar-tray-account-switch".into())
        .spawn(move || {
            run_account_switch(&facts, &vendor, &label);
            let _ = proxy.send_event(UserEvent::Facts);
            let _ = worker.send(WorkerCmd::Refresh);
        });
    if spawned.is_err() {
        with_facts(&state.facts, |f| {
            for fact in f
                .accounts
                .iter_mut()
                .filter(|fact| fact.vendor == failed_vendor)
            {
                fact.switching = false;
                fact.error = "could not start the account switch".into();
            }
        });
        apply_facts(state);
    }
}

/// A prepare is Desktop-only, needs an explicit trusted CLI, a known inactive
/// account and a known active one, and never runs next to a switch.
fn account_prepare_allowed(accounts: &[AccountSwitchFact], vendor: &str, label: &str) -> bool {
    vendor == DESKTOP_VENDOR
        && !accounts.iter().any(|fact| fact.switching || fact.preparing)
        && accounts.iter().any(|fact| {
            fact.vendor == vendor
                && fact.prepare_enabled
                && fact.active.is_some()
                && fact.active.as_deref() != Some(label)
                && fact.labels.iter().any(|known| known == label)
        })
}

fn request_account_prepare(state: &mut TrayState, value: &Value) {
    let vendor = value.get("vendor").and_then(Value::as_str).unwrap_or("");
    let label = value.get("label").and_then(Value::as_str).unwrap_or("");
    if !account_prepare_allowed(&facts_snapshot(&state.facts).accounts, vendor, label) {
        return;
    }
    with_facts(&state.facts, |f| {
        if let Some(fact) = f
            .accounts
            .iter_mut()
            .find(|fact| fact.vendor == DESKTOP_VENDOR)
        {
            fact.prepare_target = label.into();
            fact.preparing = true;
            fact.prepare_error.clear();
            fact.prepared_reset.clear();
        }
    });
    apply_facts(state);
    let facts = state.facts.clone();
    let proxy = state.proxy.clone();
    let worker = state.worker.clone();
    let label = label.to_string();
    let spawned = std::thread::Builder::new()
        .name("ai-usagebar-desktop-prepare".into())
        .spawn(move || {
            let result = (|| -> crate::Result<crate::claude_desktop::prepare::Preparation> {
                let config = Config::load()?;
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|_| {
                        crate::AppError::Other("Could not start preparation worker.".into())
                    })?
                    .block_on(crate::claude_desktop::prepare::run(&config, &label))
            })();
            with_facts(&facts, |f| {
                if let Some(fact) = f
                    .accounts
                    .iter_mut()
                    .find(|fact| fact.vendor == DESKTOP_VENDOR)
                {
                    fact.preparing = false;
                    match result {
                        Ok(done) => fact.prepared_reset = done.reset_at.to_rfc3339(),
                        Err(error) => fact.prepare_error = error.to_string(),
                    }
                }
            });
            let _ = proxy.send_event(UserEvent::Facts);
            let _ = worker.send(WorkerCmd::Refresh);
        });
    if spawned.is_err() {
        with_facts(&state.facts, |f| {
            if let Some(fact) = f
                .accounts
                .iter_mut()
                .find(|fact| fact.vendor == DESKTOP_VENDOR)
            {
                fact.preparing = false;
                fact.prepare_error = "Could not start preparation worker.".into();
            }
        });
        apply_facts(state);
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
                copy_text_to_clipboard(&code);
            }
        }
        "add-account" => super::providers::add_account(&value),
        "open-tui" => tui_launch::open(),
        "close" => hide_popover(state),
        "quit" => *control_flow = ControlFlow::Exit,
        "toggle-startup" => toggle_startup(state),
        "menu-labels" => state.menu_labels = state.menu_labels.merged(&value),
        "switch-account" => request_account_switch(state, &value),
        "prepare-account" => request_account_prepare(state, &value),
        "resize" => handle_resize(state, &value),
        "set-shortcut" => {
            let text = value.get("value").and_then(Value::as_str).unwrap_or("");
            set_shortcut(state, text);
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
        "set-notifications-enabled" => {
            if let Some(enabled) = value.get("value").and_then(Value::as_bool)
                && let Some(path) = config_path()
                && crate::config::set_notification_value(&path, "enabled", enabled.into()).is_ok()
            {
                state.notifications_enabled = enabled;
                push_to_webview(state);
            }
        }
        "set-notifications-threshold" => {
            if let Some(threshold) = value.get("value").and_then(Value::as_u64)
                && (1..=100).contains(&threshold)
                && let Some(path) = config_path()
                && crate::config::set_notification_value(
                    &path,
                    "threshold",
                    (threshold as i64).into(),
                )
                .is_ok()
            {
                state.notifications_threshold = threshold as u8;
                push_to_webview(state);
            }
        }
        "set-menu-bar-look" => {
            let look = value
                .get("value")
                .and_then(Value::as_str)
                .and_then(MenuBarLook::from_picker_value);
            if let Some(look) = look {
                state.menu_bar_look = look;
                persist_menu_bar_value("menu_bar_style", look.style().into());
                apply_strip_icon(state);
                push_to_webview(state);
            }
        }
        "set-menu-bar-short-name" => {
            if let Some(show) = value.get("value").and_then(Value::as_bool) {
                state.menu_bar_short_name = show;
                persist_menu_bar_value("menu_bar_short_name", show.into());
                apply_strip_icon(state);
                push_to_webview(state);
            }
        }
        "select-provider" => {
            let id = value.get("id").and_then(Value::as_str).unwrap_or("");
            state.selected_provider = (!id.is_empty()).then(|| id.to_owned());
            if state.menu_bar_look == MenuBarLook::Quattro {
                apply_strip_icon(state);
            }
        }
        "strip" => {
            let (_, stars, order) = parse_strip_ipc(&value);
            state.stars = stars;
            state.strip_order = order;
            state.strip_order_known = true;
            state.usage_reading = UsageReading::from_strip_ipc(&value);
            state.hidden_rows = parse_hidden_rows(&value);
            apply_strip_icon(state);
        }
        "open-url" => {
            if let Some(url) = value.get("url").and_then(Value::as_str) {
                browse::open(url);
            }
        }
        "set-updates" => {
            let mode = value.get("mode").and_then(Value::as_str).unwrap_or("");
            set_updates(state, mode);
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
                    Ok(bytes) => copy_png_to_clipboard(&bytes),
                    Err(_reason) => false,
                },
                None => false,
            };
            reply_image_copied(state, id, copied);
        }
        _ => {}
    }
}

/// `{"cmd":"resize","height":<logical px>,"theme":"light"|"dark","system":bool,"style":…}`.
/// `system: true` unpins the window appearance; see [`Theme::from_resize`].
fn handle_resize(state: &mut TrayState, value: &Value) {
    if let Some(theme) = Theme::from_resize(value) {
        apply_theme(state, theme);
    }
    let mut resize = false;
    if let Some(style) = value
        .get("style")
        .and_then(Value::as_str)
        .and_then(PopoverStyle::parse)
        && state.style != style
    {
        state.style = style;
        resize = true;
        if let Some(background) = &state.native_background {
            background.setHidden(style != PopoverStyle::Native);
        }
    }
    if let Some(requested) = value.get("height").and_then(Value::as_f64)
        && requested.is_finite()
        && requested > 0.0
    {
        let visible_h = anchor_visible_height(state.last_anchor);
        state.popover_height = clamp_popover_height(requested, visible_h);
        resize = true;
    }
    if resize {
        resize_popover(state);
    }
}

/// Size the window for the current style, `[tray] width` and last reported height, and keep
/// an open popover anchored to the status item.
fn resize_popover(state: &TrayState) {
    let width = state.style.configured_width(
        WINDOW_WIDTH,
        state.popover_width,
        anchor_visible_width(state.last_anchor),
    );
    state
        .window
        .set_inner_size(LogicalSize::new(width, state.popover_height));
    if state.popover_open {
        position_popover(state);
    }
}

fn apply_theme(state: &TrayState, theme: Theme) {
    let ptr = state.window.ns_window() as *mut NSWindow;
    if let Some(window) = unsafe { ptr.as_ref() } {
        // SAFETY: AppKit exports these immutable appearance names for the
        // lifetime of the process.
        let name = unsafe {
            match theme {
                Theme::Light => Some(NSAppearanceNameAqua),
                Theme::Dark => Some(NSAppearanceNameDarkAqua),
                Theme::System => None,
            }
        };
        // `None` clears the pin, so the window inherits the OS appearance.
        let appearance = name.and_then(NSAppearance::appearanceNamed);
        window.setAppearance(appearance.as_deref());
    }
}

/// Visible width of the screen under the status item; `None` when no screen contains it.
fn anchor_visible_width(anchor: Option<(f64, f64)>) -> Option<f64> {
    let (x, y) = anchor.unwrap_or((0.0, 0.0));
    screen_visible_containing(x, y).map(|visible| visible.w)
}

fn anchor_visible_height(anchor: Option<(f64, f64)>) -> f64 {
    let (x, y) = anchor.unwrap_or((0.0, 0.0));
    screen_visible_containing(x, y)
        .map(|visible| visible.h)
        .unwrap_or(FALLBACK_WORK_AREA_HEIGHT)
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

/// The Options entries under the cursor: the status item keeps no standing
/// menu (see `build_tray`); the macOS backend installs this one only for the
/// duration of `show_menu` — it performs the status-item click and removes it
/// again — so left clicks keep reaching `handle_tray`.
fn show_options_menu(state: &mut TrayState) {
    let menu = Menu::new();
    options_menu::fill_menu(
        &menu,
        &options_menu::options_entries(
            &state.menu_labels,
            state.style == PopoverStyle::Native,
            startup::is_enabled(),
        ),
    );
    state
        .tray
        .set_menu(Some(Box::new(menu) as Box<dyn ContextMenu>));
    state.tray.show_menu();
}

/// The navigation itself: the popover installs `__AIUB_MENU_ACTION__` on load,
/// so this only reaches the page once there is a webview to evaluate in.
fn run_menu_action(state: &TrayState, screen: &str) {
    if let Some(webview) = state.webview.as_ref() {
        let _ = webview.evaluate_script(&format!(
            "window.__AIUB_MENU_ACTION__ && window.__AIUB_MENU_ACTION__({})",
            json!(screen)
        ));
    }
}

/// A right-click entry that opens the popover on a given screen: show it when
/// closed, then hand the page the navigation (`__AIUB_MENU_ACTION__`, which
/// the popover installs). Without a webview the fallback menu (#249) owns the
/// status item, so the entry opens nothing rather than an empty window. Before
/// the page reports `ready` the hook does not exist yet, so the choice is kept
/// and runs on `ready`; a newer choice before `ready` replaces the older one.
fn open_popover_action(state: &mut TrayState, action: OptionsAction) {
    if state.webview.is_none() {
        return;
    }
    let Some(screen) = action.popover_action() else {
        return;
    };
    if !state.popover_open {
        show_popover(state);
    }
    if state.js_ready {
        run_menu_action(state, screen);
    } else {
        state.pending_menu_action = Some(screen);
    }
}

fn show_popover(state: &mut TrayState) {
    if state.webview.is_none() {
        return;
    }
    state.last_press_hide = None;
    if state.last_anchor.is_none() {
        state.last_anchor = Some(cocoa_mouse());
    }
    if state.popover_width.is_some() {
        resize_popover(state);
    }
    position_popover(state);
    state.window.set_visible(true);
    state.popover_open = true;
    watch_outside_clicks(state);
    watch_command_key(state);
    if let Some(webview) = state.webview.as_ref() {
        let _ = webview.evaluate_script(&format!(
            "window.__AIUB_LOCKCLICKS__ && window.__AIUB_LOCKCLICKS__({CLICK_LOCK_MS})"
        ));
        let _ = webview.evaluate_script("window.__AIUB_VISIBLE__ && window.__AIUB_VISIBLE__(true)");
    }
    if state.js_ready {
        push_to_webview(state);
    }
    let proxy = state.proxy.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(CLICK_LOCK_MS));
        let _ = proxy.send_event(UserEvent::FocusPopover);
    });
}

fn hide_popover(state: &mut TrayState) {
    state.window.set_visible(false);
    state.popover_open = false;
    stop_watching_outside_clicks(state);
    stop_watching_command_key(state);
    // Closing lands the next open on the dashboard, so a screen choice still
    // waiting for `ready` is dropped too.
    state.pending_menu_action = None;
    if let Some(webview) = state.webview.as_ref() {
        let _ =
            webview.evaluate_script("window.__AIUB_VISIBLE__ && window.__AIUB_VISIBLE__(false)");
    }
}

/// Hides the popover for a mouse press and remembers where the press landed, so the status
/// item's mouse-up that belongs to it closes the popover instead of reopening it.
fn hide_popover_for_press(state: &mut TrayState) {
    hide_popover(state);
    let (x, y) = cocoa_mouse();
    state.last_press_hide = Some((Instant::now(), super::blur::cocoa_press(x, y)));
}

/// Close on a click in another app. A focus loss alone does not say whether the user clicked
/// elsewhere or an app brought itself forward, and once the popover has lost focus macOS sends
/// no second loss for the click that should close it. A global monitor only receives events
/// meant for other processes, so a click on the popover or one of our menus never arrives
/// here. A press on our own status item does arrive, before the item's mouse-down reaches
/// tray-icon, which is why the hide records the press for `handle_tray`'s toggle check.
fn watch_outside_clicks(state: &mut TrayState) {
    if state.outside_clicks.is_some() {
        return;
    }
    let proxy = state.proxy.clone();
    let block = RcBlock::new(move |_event: NonNull<NSEvent>| {
        let _ = proxy.send_event(UserEvent::ClickOutside);
    });
    let mask =
        NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
    state.outside_clicks = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &block);
}

fn stop_watching_outside_clicks(state: &mut TrayState) {
    if let Some(monitor) = state.outside_clicks.take() {
        // SAFETY: `monitor` is the object `addGlobalMonitorForEventsMatchingMask:handler:`
        // returned, which is exactly what `removeMonitor:` takes.
        unsafe { NSEvent::removeMonitor(&monitor) };
    }
}

fn mouse_button_down() -> bool {
    NSEvent::pressedMouseButtons() != 0
}

/// Close on a keyboard switch (#759). Cmd+Tab and Cmd+Space take focus with no button down, the
/// same way a Teams call or a system alert does; what tells them apart is the Command press
/// that reaches the popover first. A local monitor sees only events dispatched to this process,
/// so unlike a global key monitor it needs no Accessibility permission. The latch is seeded
/// with the current state, so a Cmd-based shortcut that opened the popover does not arm it.
fn watch_command_key(state: &mut TrayState) {
    state
        .command_latch
        .set(super::blur::CommandLatch::new(command_down()));
    if state.command_keys.is_some() {
        return;
    }
    let latch = Rc::clone(&state.command_latch);
    let block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: AppKit hands the monitor a valid event for the duration of the call.
        let flags = unsafe { event.as_ref() }.modifierFlags();
        let mut current = latch.get();
        current.observe(
            flags.contains(NSEventModifierFlags::Command),
            Instant::now(),
        );
        latch.set(current);
        // Pass the event on unchanged; the monitor only watches.
        event.as_ptr()
    });
    // SAFETY: the block returns the event it was given, which is what a local monitor that
    // does not consume events must return.
    state.command_keys = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::FlagsChanged, &block)
    };
}

fn stop_watching_command_key(state: &mut TrayState) {
    if let Some(monitor) = state.command_keys.take() {
        // SAFETY: `monitor` is the object `addLocalMonitorForEventsMatchingMask:handler:`
        // returned, which is exactly what `removeMonitor:` takes.
        unsafe { NSEvent::removeMonitor(&monitor) };
    }
}

fn command_down() -> bool {
    NSEvent::modifierFlags_class().contains(NSEventModifierFlags::Command)
}

fn toggle_popover_from_keyboard(state: &mut TrayState) {
    if state.popover_open {
        hide_popover(state);
    } else {
        show_popover(state);
    }
}

fn position_popover(state: &TrayState) {
    let (icon_x, icon_y) = state.last_anchor.unwrap_or_else(cocoa_mouse);
    let (screen, visible) = screen_pair_containing(icon_x, icon_y).unwrap_or((
        CocoaRect {
            x: 0.0,
            y: 0.0,
            w: 1440.0,
            h: FALLBACK_WORK_AREA_HEIGHT,
        },
        CocoaRect {
            x: 0.0,
            y: 0.0,
            w: 1440.0,
            h: FALLBACK_WORK_AREA_HEIGHT,
        },
    ));
    let below_y = status_bar_bottom_y(screen).unwrap_or_else(|| menu_bar_bottom_y(screen, visible));
    let height = clamp_popover_height(state.popover_height, visible.h);
    let frame = cocoa_popover_frame(PopoverPlacement {
        visible,
        below_y,
        icon_x,
        popover_w: state
            .style
            .configured_width(WINDOW_WIDTH, state.popover_width, Some(visible.w)),
        popover_h: height,
    });
    apply_cocoa_frame(&state.window, frame);
}

fn build_tray() -> Result<TrayIcon, String> {
    let icon = static_icon().map_err(|error| error.to_string())?;
    // NSStatusItem.setMenu intercepts clicks even when the tray-icon menu-on-
    // click flags are false. Keep the status item menu-free: the left click
    // opens the WKWebView panel, and the right click shows the Options menu
    // only while `TrayIcon::show_menu` runs.
    TrayIconBuilder::new()
        .with_icon_templated(icon)
        .with_menu_on_left_click(false)
        .with_menu_on_right_click(false)
        .build()
        .map_err(|error| error.to_string())
}

fn build_webview(window: &Window, proxy: EventLoopProxy<UserEvent>) -> Result<WebView, String> {
    // Stable WKWebsiteDataStore so Customize layout / stars survive restarts
    // (wry has no data_directory on macOS; this is the Darwin stand-in).
    const STORE: [u8; 16] = [
        0xa1, 0x05, 0xa6, 0xeb, 0x74, 0x72, 0x61, 0x79, 0x77, 0x65, 0x62, 0x76, 0x61, 0x69, 0x75,
        0x62,
    ];
    WebViewBuilder::new()
        .with_custom_protocol("aiub".into(), move |_id, request| {
            protocol_response(request)
        })
        // WKWebView registers the custom scheme as `aiub://` (WebView2 uses
        // `http://aiub.localhost/` instead).
        .with_url("aiub://localhost/index.html")
        .with_ipc_handler(move |request| {
            // The bridge now writes to `config.toml` (`set-api-key`), so only
            // the popover's own frame may use it. wry stamps the message with
            // the sending frame's absolute URL (`request.uri()`); any other
            // origin is dropped before the parse, without a reply.
            let uri = request.uri().to_string();
            if !ipc_origin::is_popover_origin(&uri, ipc_origin::Os::Macos) {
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
        .with_background_color((0, 0, 0, 0))
        .with_accept_first_mouse(true)
        .with_data_store_identifier(STORE)
        .build(window)
        .map_err(|error| error.to_string())
}

/// What the WebView may do with a navigation or a `window.open` to `url`:
/// the popover's own origin loads in place; another web URL is handed to
/// `browse::open` (the `open-url` command's path) and denied in place; anything
/// else is denied.
fn navigation_allowed(url: &str) -> bool {
    match ipc_origin::navigation(url, ipc_origin::Os::Macos) {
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

fn cocoa_mouse() -> (f64, f64) {
    let point = NSEvent::mouseLocation();
    (point.x, point.y)
}

/// The status item's window frame in Cocoa points (y-up, global), the space `cocoa_mouse`
/// reports, so a recorded press can be tested against it. tray-icon builds its click rect from
/// the same window frame, flipped and scaled; staying in Cocoa points skips that conversion.
/// `None` when AppKit has no button or window for the item, which leaves the click reopening.
fn status_item_area(tray: &TrayIcon) -> Option<super::placement::Area> {
    let mtm = MainThreadMarker::new()?;
    let item = tray.ns_status_item()?;
    let frame = item.button(mtm)?.window()?.frame();
    Some(super::blur::cocoa_area(
        frame.origin.x,
        frame.origin.y,
        frame.size.width,
        frame.size.height,
    ))
}

fn ns_rect_to_cocoa(rect: NSRect) -> CocoaRect {
    CocoaRect {
        x: rect.origin.x,
        y: rect.origin.y,
        w: rect.size.width,
        h: rect.size.height,
    }
}

fn screen_visible_containing(x: f64, y: f64) -> Option<CocoaRect> {
    screen_pair_containing(x, y).map(|(_, visible)| visible)
}

fn screen_pair_containing(x: f64, y: f64) -> Option<(CocoaRect, CocoaRect)> {
    let mtm = MainThreadMarker::new()?;
    let screens = NSScreen::screens(mtm);
    let mut fallback = None;
    for screen in screens.iter() {
        let frame = ns_rect_to_cocoa(screen.frame());
        let visible = ns_rect_to_cocoa(screen.visibleFrame());
        if fallback.is_none() {
            fallback = Some((frame, visible));
        }
        if frame.contains(x, y) {
            return Some((frame, visible));
        }
    }
    fallback
}

/// Bottom edge of the menu bar on `screen`, in Cocoa Y (the popover hangs under this).
fn status_bar_bottom_y(screen: CocoaRect) -> Option<f64> {
    let mtm = MainThreadMarker::new()?;
    let expected = AnyClass::get(c"NSStatusBarWindow")?;
    let app = NSApplication::sharedApplication(mtm);
    let mut best: Option<f64> = None;
    for window in app.windows().iter() {
        if window.class() != expected {
            continue;
        }
        let frame = ns_rect_to_cocoa(window.frame());
        let cx = frame.x + frame.w / 2.0;
        let cy = frame.y + frame.h / 2.0;
        if screen.contains(cx, cy) || (frame.max_y() - screen.max_y()).abs() < 2.0 {
            best = Some(frame.y);
        }
    }
    best
}

/// Match Windows 11 `DWMWCP_ROUND` / OpenUsage's 13pt continuous corners.
/// The React shell is shared; this is the native window clip WKWebView won't
/// get from CSS alone.
fn round_corners(window: &Window) {
    let ptr = window.ns_window() as *mut NSWindow;
    if ptr.is_null() {
        return;
    }
    let ns_window = unsafe { &*ptr };
    ns_window.setOpaque(false);
    ns_window.setBackgroundColor(Some(&NSColor::clearColor()));
    if let Some(view) = ns_window.contentView() {
        round_view(&view);
        for sub in view.subviews().iter() {
            round_view(&sub);
        }
    }
    let ns_view = window.ns_view() as *mut NSView;
    if !ns_view.is_null() {
        round_view(unsafe { &*ns_view });
    }
}

/// Create the hidden AppKit material view behind WKWebView. On systems with
/// Liquid Glass, use NSGlassEffectView; older macOS versions use the semantic
/// popover material.
fn install_native_background(window: &Window) -> Option<Retained<NSView>> {
    let ptr = window.ns_window() as *mut NSWindow;
    let mtm = MainThreadMarker::new()?;
    // SAFETY: tao returns the live NSWindow owned by this Window.
    let ns_window = unsafe { ptr.as_ref() }?;
    let content = ns_window.contentView()?;
    let sizing =
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable;

    if AnyClass::get(c"NSGlassEffectView").is_some() {
        let effect_view = NSGlassEffectView::new(mtm);
        effect_view.setStyle(NSGlassEffectViewStyle::Regular);
        effect_view.setFrame(content.bounds());
        effect_view.setAutoresizingMask(sizing);
        effect_view.setHidden(true);
        round_view(&effect_view);
        content.addSubview_positioned_relativeTo(&effect_view, NSWindowOrderingMode::Below, None);
        Some(effect_view.into_super())
    } else {
        let material = NSVisualEffectView::new(mtm);
        material.setMaterial(NSVisualEffectMaterial::Popover);
        material.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        material.setState(NSVisualEffectState::Active);
        material.setFrame(content.bounds());
        material.setAutoresizingMask(sizing);
        material.setHidden(true);
        round_view(&material);
        content.addSubview_positioned_relativeTo(&material, NSWindowOrderingMode::Below, None);
        Some(material.into_super())
    }
}

fn round_view(view: &NSView) {
    view.setWantsLayer(true);
    let Some(layer) = view.layer() else {
        return;
    };
    layer.setCornerRadius(CORNER_RADIUS);
    layer.setMasksToBounds(true);
    // SAFETY: `kCACornerCurveContinuous` is a process-lifetime CFString.
    unsafe { layer.setCornerCurve(kCACornerCurveContinuous) };
}

fn apply_cocoa_frame(window: &Window, frame: CocoaRect) {
    let ptr = window.ns_window() as *mut NSWindow;
    if ptr.is_null() {
        return;
    }
    let ns_window = unsafe { &*ptr };
    let rect = NSRect {
        origin: NSPoint::new(frame.x, frame.y),
        size: NSSize::new(frame.w, frame.h),
    };
    ns_window.setFrame_display(rect, true);
    sync_screen_properties(ns_window);
}

/// Match the destination display's backing scale and color space so WKWebView
/// text and the status-item glyph aren't painted at the primary's scale.
fn sync_screen_properties(ns_window: &NSWindow) {
    let scale = ns_window
        .screen()
        .map(|screen| {
            if let Some(space) = screen.colorSpace() {
                ns_window.setColorSpace(Some(&space));
            }
            let scale = screen.backingScaleFactor();
            if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                ns_window.backingScaleFactor()
            }
        })
        .unwrap_or_else(|| ns_window.backingScaleFactor());
    if let Some(view) = ns_window.contentView() {
        apply_contents_scale(&view, scale);
        for sub in view.subviews().iter() {
            apply_contents_scale(&sub, scale);
            for nested in sub.subviews().iter() {
                apply_contents_scale(&nested, scale);
            }
        }
    }
}

fn apply_contents_scale(view: &NSView, scale: f64) {
    view.setWantsLayer(true);
    if let Some(layer) = view.layer() {
        layer.setContentsScale(scale);
        layer.setNeedsDisplay();
    }
    view.setNeedsDisplay(true);
}

/// Logical height of the combined provider-logo strip.
const LOGO_STRIP_HEIGHT: f64 = 18.0;
/// Provider marks occupy a square that preserves their original aspect ratio.
const LOGO_MARK_BOX: f64 = 16.0;
/// Space between a mark and its short name, and between a label and its values.
const LOGO_LABEL_GAP: f64 = 4.0;
/// A single value uses the larger menu-bar text size.
const LOGO_SINGLE_VALUE_FONT_SIZE: f64 = 13.0;
/// Build one AppKit template image for provider marks and one readable summary value each.
fn logo_strip_image(segments: &[LogoSegment]) -> Retained<NSImage> {
    debug_assert!(!segments.is_empty());
    // SAFETY: AppKit exposes this immutable font-weight constant for the life of the process.
    let semibold = unsafe { NSFontWeightSemibold };
    let label_font = NSFont::systemFontOfSize_weight(LOGO_SINGLE_VALUE_FONT_SIZE, semibold);
    let single_value_font =
        NSFont::monospacedDigitSystemFontOfSize_weight(LOGO_SINGLE_VALUE_FONT_SIZE, semibold);
    let label_attributes = font_attributes(&label_font);
    let single_value_attributes = font_attributes(&single_value_font);

    let items: Vec<LogoStripItem> = segments
        .iter()
        .map(|segment| {
            let mark = marks::mark_svg(&segment.slug).and_then(svg_image);
            let name = (segment.with_name || mark.is_none())
                .then(|| NSString::from_str(segment.short_name.as_deref().unwrap_or("")));
            let mark_width = if mark.is_some() { LOGO_MARK_BOX } else { 0.0 };
            let name_width = name
                .as_ref()
                .map_or(0.0, |name| text_width(name, &label_attributes));
            let label_width = if mark_width > 0.0 && name_width > 0.0 {
                mark_width + LOGO_LABEL_GAP + name_width
            } else {
                mark_width + name_width
            };
            let values: Vec<Retained<NSString>> = segment
                .values
                .iter()
                .take(1)
                .map(|value| NSString::from_str(value))
                .collect();
            let value_width = values
                .iter()
                .map(|value| text_width(value, &single_value_attributes))
                .fold(0.0_f64, f64::max);
            LogoStripItem {
                mark,
                name,
                values,
                label_width,
                value_width,
            }
        })
        .collect();

    let item_gap = 11.0;
    let single_line_height = text_height(&single_value_attributes);
    let width = items
        .iter()
        .map(|item| {
            item.label_width
                + if item.label_width > 0.0 {
                    LOGO_LABEL_GAP + item.value_width
                } else {
                    item.value_width
                }
        })
        .sum::<f64>()
        + item_gap * items.len().saturating_sub(1) as f64;
    let block = RcBlock::new(move |dst: NSRect| {
        let mut x = dst.origin.x;
        let single_line_y = dst.origin.y + (LOGO_STRIP_HEIGHT - single_line_height) / 2.0;
        for (index, item) in items.iter().enumerate() {
            if let Some(mark) = &item.mark {
                draw_fitted_mark(
                    mark,
                    x,
                    dst.origin.y + (LOGO_STRIP_HEIGHT - LOGO_MARK_BOX) / 2.0,
                );
            }
            if let Some(name) = &item.name {
                let name_x = if item.mark.is_some() {
                    x + LOGO_MARK_BOX + LOGO_LABEL_GAP
                } else {
                    x
                };
                draw_status_text(name, name_x, single_line_y, &label_attributes);
            }
            x += item.label_width;
            if item.label_width > 0.0 {
                x += LOGO_LABEL_GAP;
            }
            for value in &item.values {
                draw_status_text(value, x, single_line_y, &single_value_attributes);
            }
            x += item.value_width;
            if index + 1 < items.len() {
                x += item_gap;
            }
        }
        Bool::from(true)
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(
        NSSize::new(width.max(1.0), LOGO_STRIP_HEIGHT),
        true,
        &block,
    );
    image.setTemplate(true);
    image
}

/// Decode one embedded SVG, returning `None` when AppKit cannot load it.
fn svg_image(svg: &'static [u8]) -> Option<Retained<NSImage>> {
    let data = NSData::with_bytes(svg);
    let image = NSImage::initWithData(NSImage::alloc(), &data)?;
    let size = image.size();
    if !size.width.is_finite()
        || !size.height.is_finite()
        || size.width <= 0.0
        || size.height <= 0.0
    {
        return None;
    }
    Some(image)
}

/// Build the correctly typed AppKit font attribute dictionary.
fn font_attributes(font: &NSFont) -> Retained<NSDictionary<NSAttributedStringKey, AnyObject>> {
    let font_object: &AnyObject = font.as_ref();
    let black = NSColor::colorWithWhite_alpha(0.0, 1.0);
    let color_object: &AnyObject = black.as_ref();
    // SAFETY: AppKit exports both attribute keys as process-lifetime NSString constants.
    let (font_key, foreground_key) =
        unsafe { (NSFontAttributeName, NSForegroundColorAttributeName) };
    NSDictionary::from_slices(&[font_key, foreground_key], &[font_object, color_object])
}

/// Measure text using the same font attributes that draw it.
fn text_width(text: &NSString, attributes: &NSDictionary<NSAttributedStringKey, AnyObject>) -> f64 {
    // SAFETY: `attributes` has the NSFontAttributeName key and NSFont value
    // built by `font_attributes` immediately before measuring and drawing.
    unsafe { text.sizeWithAttributes(Some(attributes)).width.ceil() }
}

/// Height of one line set in `attributes`. AppKit draws at the top of the line
/// box, which is taller than the font size, so centring on the point size alone
/// leaves single-line text about a point below a mark of the same strip.
fn text_height(attributes: &NSDictionary<NSAttributedStringKey, AnyObject>) -> f64 {
    // SAFETY: as in `text_width`, `attributes` carries the font it was built with.
    unsafe {
        NSString::from_str("0")
            .sizeWithAttributes(Some(attributes))
            .height
    }
}

/// Draw text with the same font attributes used to calculate its width.
fn draw_status_text(
    text: &NSString,
    x: f64,
    y: f64,
    attributes: &NSDictionary<NSAttributedStringKey, AnyObject>,
) {
    // SAFETY: `attributes` has the NSFontAttributeName key and NSFont value
    // built by `font_attributes`; the drawing point is within the image strip.
    unsafe { text.drawAtPoint_withAttributes(NSPoint::new(x, y), Some(attributes)) };
}

/// Draw an SVG mark into the 16-point box without distorting its aspect ratio.
fn draw_fitted_mark(image: &NSImage, x: f64, y: f64) {
    let source_size = image.size();
    let scale = (LOGO_MARK_BOX / source_size.width).min(LOGO_MARK_BOX / source_size.height);
    let width = source_size.width * scale;
    let height = source_size.height * scale;
    let source = NSRect {
        origin: NSPoint::new(0.0, 0.0),
        size: source_size,
    };
    let destination = NSRect {
        origin: NSPoint::new(
            x + (LOGO_MARK_BOX - width) / 2.0,
            y + (LOGO_MARK_BOX - height) / 2.0,
        ),
        size: NSSize::new(width, height),
    };
    // The strip is drawn in a flipped context so text lays out top-down.
    // Plain `drawInRect:fromRect:operation:fraction:` ignores that and paints
    // the mark upside down, which only showed on asymmetric marks (Z.AI's Z
    // read as a mirrored S); `respectFlipped` keeps it upright.
    // SAFETY: no hints dictionary is passed, so its generic type is moot.
    unsafe {
        image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
            destination,
            source,
            NSCompositingOperation::SourceOver,
            1.0,
            true,
            None,
        );
    }
}

fn template_bars_image(fractions: &[f64]) -> Option<Retained<NSImage>> {
    if fractions.is_empty() {
        return None;
    }
    let fractions = fractions.to_vec();
    let point = f64::from(BARS_POINT_SIDE);
    let block = RcBlock::new(move |dst: NSRect| {
        draw_template_bars(dst, &fractions);
        Bool::from(true)
    });
    let image =
        NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(point, point), true, &block);
    image.setTemplate(true);
    Some(image)
}

fn draw_template_bars(dst: NSRect, fractions: &[f64]) {
    let side = dst.size.width.min(dst.size.height).max(1.0);
    let layout = bars_layout(fractions.len(), side);
    let ox = dst.origin.x;
    let oy = dst.origin.y;
    for (i, fraction) in fractions.iter().copied().take(layout.n).enumerate() {
        let y = oy + layout.y_offset + i as f64 * (layout.track_h + layout.gap) + 1.0;
        fill_round_rect(
            ox + layout.track_x,
            y,
            layout.track_w,
            layout.track_h,
            layout.rx,
            0.16,
        );
        let fill = bar_fill(layout.track_w, fraction);
        if fill.fill_w > 0.0 {
            let trailing = if fill.fill_w >= layout.track_w {
                layout.rx
            } else {
                (layout.rx * 0.35).floor().max(0.0)
            };
            fill_round_rect(
                ox + layout.track_x,
                y,
                fill.fill_w,
                layout.track_h,
                trailing.min(layout.rx),
                1.0,
            );
        }
        if fill.remainder_w > 0.0
            && let Some(divider_x) = fill.divider_x
        {
            // A remainder starting at 0 is the whole track of an empty gauge:
            // round both ends like the track, not like a tail meeting a fill.
            let r_left = if divider_x <= 0.0 {
                layout.rx
            } else {
                (layout.rx * 0.2).floor().max(0.0)
            };
            fill_round_rect(
                ox + layout.track_x + divider_x,
                y,
                fill.remainder_w,
                layout.track_h,
                r_left,
                0.24,
            );
        }
    }
}

fn fill_round_rect(x: f64, y: f64, w: f64, h: f64, radius: f64, alpha: f64) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let radius = radius.max(0.0).min(h * 0.5).min(w * 0.5);
    let rect = NSRect {
        origin: NSPoint::new(x, y),
        size: NSSize::new(w, h),
    };
    NSColor::colorWithWhite_alpha(0.0, alpha).setFill();
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, radius, radius).fill();
}

fn set_status_button_image(image: Option<&NSImage>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(button) = find_status_bar_button(mtm) else {
        return;
    };
    button.setImageScaling(NSImageScaling::ScaleNone);
    button.setImage(image);
}

fn find_status_bar_button(mtm: MainThreadMarker) -> Option<Retained<NSButton>> {
    let app = NSApplication::sharedApplication(mtm);
    let button_class = AnyClass::get(c"NSStatusBarButton")?;
    for window in app.windows().iter() {
        if let Some(root) = window.contentView()
            && let Some(button) = find_classed_button(&root, button_class)
        {
            return Some(button);
        }
    }
    None
}

fn find_classed_button(view: &NSView, class: &AnyClass) -> Option<Retained<NSButton>> {
    if view.class() == class {
        return view.retain().downcast().ok();
    }
    for sub in view.subviews().iter() {
        if let Some(button) = find_classed_button(&sub, class) {
            return Some(button);
        }
    }
    None
}

struct SingleInstance {
    // Held until an update hands over to the new tray, else for the process
    // lifetime, so the exclusive flock stays taken.
    file: File,
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // Release immediately even if a concurrently forked helper still
        // briefly holds a copy of the descriptor before exec.
        let _ = FileExt::unlock(&self.file);
    }
}

impl SingleInstance {
    /// A relaunch after an update races the old process's exit; keep
    /// retrying for a bounded time instead of silently quitting.
    fn acquire_waiting(wait: bool) -> Option<Self> {
        let deadline = Instant::now() + RELAUNCH_WAIT;
        loop {
            if let Some(instance) = Self::acquire() {
                return Some(instance);
            }
            if !wait || Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    fn acquire() -> Option<Self> {
        let dir = crate::cache::xdg_cache_dir().ok()?.join("ai-usagebar");
        std::fs::create_dir_all(&dir).ok()?;
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(dir.join("tray.lock"))
            .ok()?;
        file.try_lock_exclusive().ok()?;
        let _ = writeln!(&file, "{}", std::process::id());
        Some(Self { file })
    }
}

#[cfg(test)]
mod account_switch_tests {
    use super::*;

    #[test]
    fn prepares_only_explicit_inactive_desktop_profiles_and_blocks_concurrent_switches() {
        let mut accounts = vec![AccountSwitchFact {
            vendor: DESKTOP_VENDOR.into(),
            active: Some("one".into()),
            labels: vec!["one".into(), "two".into()],
            prepare_enabled: true,
            ..AccountSwitchFact::default()
        }];
        assert!(account_prepare_allowed(&accounts, DESKTOP_VENDOR, "two"));
        assert!(!account_prepare_allowed(&accounts, DESKTOP_VENDOR, "one"));
        assert!(!account_prepare_allowed(
            &accounts,
            DESKTOP_VENDOR,
            "unknown"
        ));
        assert!(!account_prepare_allowed(&accounts, "anthropic", "two"));
        accounts[0].preparing = true;
        assert!(!account_prepare_allowed(&accounts, DESKTOP_VENDOR, "two"));
        assert!(!account_switch_allowed(&accounts, DESKTOP_VENDOR, "two"));
        accounts[0].preparing = false;
        accounts[0].switching = true;
        assert!(!account_prepare_allowed(&accounts, DESKTOP_VENDOR, "two"));
        accounts[0].switching = false;
        accounts[0].prepare_enabled = false;
        assert!(!account_prepare_allowed(&accounts, DESKTOP_VENDOR, "two"));
        accounts[0].prepare_enabled = true;
        accounts[0].active = None;
        assert!(!account_prepare_allowed(&accounts, DESKTOP_VENDOR, "two"));
    }

    #[test]
    fn requires_known_inactive_account_and_serializes_switches() {
        let mut accounts = vec![
            AccountSwitchFact {
                vendor: DESKTOP_VENDOR.into(),
                active: Some("one".into()),
                labels: vec!["one".into(), "two".into()],
                ..AccountSwitchFact::default()
            },
            AccountSwitchFact {
                vendor: "anthropic".into(),
                ..AccountSwitchFact::default()
            },
        ];
        assert!(account_switch_allowed(&accounts, DESKTOP_VENDOR, "two"));
        assert!(!account_switch_allowed(&accounts, DESKTOP_VENDOR, "one"));
        assert!(!account_switch_allowed(
            &accounts,
            DESKTOP_VENDOR,
            "unknown"
        ));
        assert!(!account_switch_allowed(&accounts, "anthropic", "two"));
        accounts[0].switching = true;
        assert!(!account_switch_allowed(&accounts, DESKTOP_VENDOR, "two"));
    }
}

#[cfg(test)]
mod relaunch_tests {
    use super::*;

    #[test]
    fn a_job_launchd_restarts_starts_no_copy_of_its_own() {
        let copy = relaunch(std::path::Path::new("/usr/bin/true"), || true).unwrap();
        assert!(copy.is_none(), "a second tray was started");
    }

    #[test]
    fn a_tray_launchd_does_not_restart_starts_a_copy_that_waits_for_the_lock() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let (exe, seen) = (dir.path().join("tray"), dir.path().join("seen"));
        let script = format!(
            "#!/bin/sh\nprintf %s \"${RELAUNCH_ENV}\" > '{}'\n",
            seen.display()
        );
        std::fs::write(&exe, script).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();

        let mut copy = relaunch(&exe, || false)
            .unwrap()
            .expect("no copy was started");
        assert!(copy.wait().unwrap().success());
        assert_eq!(std::fs::read_to_string(&seen).unwrap(), "1");
    }

    #[test]
    fn a_missing_exe_returns_an_error_instead_of_none() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("does-not-exist");
        assert!(relaunch(&missing, || false).is_err());
    }
}

#[cfg(test)]
mod theme_tests {
    use super::*;

    #[test]
    fn an_explicit_theme_pins_the_window_appearance() {
        let light = json!({"cmd": "resize", "theme": "light", "system": false});
        let dark = json!({"cmd": "resize", "theme": "dark"});
        assert!(Theme::from_resize(&light) == Some(Theme::Light));
        assert!(Theme::from_resize(&dark) == Some(Theme::Dark));
    }

    #[test]
    fn the_system_theme_unpins_whatever_the_page_resolved() {
        // ASSERT: the resolved scheme is ignored. WKWebView reads it from the
        // pinned window, so a pin left from Light resolves System to light.
        for resolved in ["light", "dark"] {
            let value = json!({"cmd": "resize", "theme": resolved, "system": true});
            assert!(Theme::from_resize(&value) == Some(Theme::System));
        }
    }

    #[test]
    fn a_resize_without_a_theme_leaves_the_appearance_alone() {
        assert!(Theme::from_resize(&json!({"cmd": "resize", "height": 400})).is_none());
        assert!(Theme::from_resize(&json!({"theme": "sepia", "system": false})).is_none());
    }
}
