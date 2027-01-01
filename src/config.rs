//! Config file at `~/.config/ai-usagebar/config.toml`.
//!
//! Layout:
//! ```toml
//! [anthropic]  enabled = true
//! [openai]     enabled = true   # Codex OAuth from ~/.codex/auth.json
//! [copilot]    enabled = false  # GitHub CLI OAuth, or an explicit env override
//! [zai]        enabled = true
//! [openrouter] enabled = true
//! [deepseek]   enabled = false
//! [deepinfra]  enabled = false
//! [kimi]       enabled = false
//! [grokbot]    enabled = false  # Grok Bot desktop app's own session
//! [modelstudio] enabled = false # `bl` CLI's own console login (Token Plan)
//! [[custom]]   id = "mytool"   # user-defined HTTP provider, static token
//! ```
//!
//! Every field is optional with sensible defaults — missing config file is
//! treated as "use defaults". API keys are read from env vars (the relevant
//! `*_api_key_env` field lets the user override which env var name).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, PermissionsExt};

use serde::{Deserialize, Serialize};

use crate::anthropic::creds::CredsTarget;
use crate::balance::{DisplayPrefs, Headline};
use crate::cache::Cache;
use crate::error::{AppError, Result};
use crate::vendor::VendorId;

/// A misspelled section name is silently ignored without this: `[openrouer]`
/// leaves OpenRouter on its defaults and the user sees the wrong vendor set
/// with no diagnostic. Denying unknown keys is deliberately applied at the
/// *section* level only — the set of sections is small and stable, whereas
/// denying unknown keys inside every section would hard-fail configs that
/// carry a field from a future or removed version.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub ui: UiConfig,
    pub tray: TrayConfig,
    pub context: ContextConfig,
    pub anthropic: AnthropicConfig,
    pub anthropic_api: AnthropicApiConfig,
    pub openai: OpenAiConfig,
    pub copilot: CopilotConfig,
    pub zai: ZaiConfig,
    pub openrouter: OpenRouterConfig,
    pub deepseek: DeepseekConfig,
    pub deepinfra: DeepInfraConfig,
    pub kimi: KimiConfig,
    pub kilo: KiloConfig,
    pub novita: NovitaConfig,
    pub synthetic: SyntheticConfig,
    pub moonshot: MoonshotConfig,
    pub grok: GrokConfig,
    pub supergrok: SuperGrokConfig,
    pub grokbot: GrokbotConfig,
    pub antigravity: AntigravityConfig,
    pub cursor: CursorConfig,
    pub minimax: MinimaxConfig,
    pub kiro: KiroConfig,
    pub nous: NousConfig,
    #[serde(rename = "opencode-go")]
    pub opencode_go: OpenCodeGoConfig,
    pub commandcode: CommandCodeConfig,
    pub ollama: OllamaConfig,
    pub orcarouter: OrcaRouterConfig,
    pub modelstudio: ModelStudioConfig,
    pub lyceum: LyceumConfig,
    pub devin: DevinConfig,
    pub droid: DroidConfig,
    #[serde(rename = "muse-code")]
    pub muse: MuseConfig,
    /// Quota-threshold desktop notifications (`[notifications]`).
    pub notifications: NotificationsConfig,
    /// User-defined providers, one `[[custom]]` table each.
    pub custom: Vec<CustomProviderConfig>,
    pub cline: ClineConfig,
    pub deeprelay: DeepRelayConfig,
    pub explabs: ExperientialLabsConfig,
    pub martllm: MartLlmConfig,
    pub venice: VeniceConfig,
    pub bf16: Bf16Config,
    pub openkodo: OpenKodoConfig,
    pub fireworks: FireworksConfig,
    pub mistral: MistralConfig,
    /// Generic macOS Keychain source for vendor API keys: vendor slug (or
    /// `"vendor.label"` for a named `[[vendor.accounts]]` entry) → the
    /// *service name* of a login-Keychain generic-password item the user
    /// created. Consulted only after the env var and the inline `api_key`
    /// missed, so it never masks either. Off macOS the entries are validated,
    /// but they are never read and do not count as a configured credential.
    #[serde(default)]
    pub keychain: std::collections::BTreeMap<String, String>,
}

/// UI / dispatch preferences. Currently just `primary` — which vendor the
/// widget shows when `--vendor` is omitted, and which TUI tab is selected
/// at startup.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UiConfig {
    /// `None` → fall back to anthropic for backward compatibility.
    pub primary: Option<VendorId>,
    /// Which vendors the Overview shows (the TUI's first tab and the macOS
    /// menu-bar's top section), in this order. The TUI tab bar leads with the
    /// same list; enabled vendors left off it follow in the canonical order.
    /// `None` → every enabled vendor, in the canonical order.
    pub overview_vendors: Option<Vec<VendorId>>,
    /// Layout style for vendor navigation in the TUI: sidebar | navbar | none.
    pub vendor_box: Option<VendorBoxStyle>,
    /// Whether to ask each provider's official status page what it flags as
    /// abnormal and colour the provider's name with it. `None` → on.
    pub provider_status: Option<bool>,
    /// Accounts turned off one by one, by the id `usage --json` gives their
    /// entry (`openai@personal`, `anthropic`, `custom:example@work`). A listed
    /// account is left out of the TUI and the report and is not fetched; its
    /// config block, credentials and cache are untouched. An id that matches
    /// no account does nothing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden_accounts: Vec<String>,
}

impl UiConfig {
    /// `false` only when `[ui] provider_status = false`: no status page is
    /// contacted and no entry carries an `incident`.
    pub fn provider_status(&self) -> bool {
        self.provider_status.unwrap_or(true)
    }

    pub fn vendor_box(&self) -> VendorBoxStyle {
        self.vendor_box.unwrap_or_default()
    }

    /// Whether `[ui] hidden_accounts` lists this report entry id.
    pub fn is_account_hidden(&self, id: &str) -> bool {
        self.hidden_accounts.iter().any(|hidden| hidden == id)
    }
}

/// Tray preferences the host process needs before the WebView is up: shortcut,
/// polling, updates, and the macOS menu-bar summary. Screen-only preferences
/// (theme, density, time format) live in the popover's own storage instead.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct TrayConfig {
    /// Global shortcut that toggles the popover, in the canonical
    /// "Ctrl+Shift+U" spelling. `None` → no shortcut registered.
    pub shortcut: Option<String>,
    /// How often the tray re-reads every provider, in minutes: 1, 5, 10, 15, 30 or 60.
    /// The footer's Refresh is always immediate. `None` → 5.
    pub refresh_minutes: Option<u64>,
    /// Popover width in logical points, for whichever style is active. `None` →
    /// each style's own width. The tray holds a set value to three quarters
    /// and three times that width and to the screen; see `tray::style`.
    pub width: Option<u16>,
    /// What the tray does when a newer release is published.
    pub updates: Option<UpdateMode>,
    /// macOS menu-bar presentation: `icon`, `bars` (default), `provider`
    /// (logos) or `quattro` (selected provider's logo, short name and value).
    pub menu_bar_style: Option<String>,
    /// Whether the `name` style draws the short name beside the logo.
    /// `None` → shown. A provider with no logo shows its name regardless.
    pub menu_bar_short_name: Option<bool>,
    /// Absolute path of `hyprctl` used by the opt-in Linux tray on Hyprland.
    /// `None` → `/usr/bin/hyprctl`. Never searched on `PATH`.
    pub hyprctl_binary: Option<PathBuf>,
}

/// Poll intervals the tray offers, in minutes. The provider cache TTL is
/// 60 s regardless; this only decides how often the tray asks.
pub const TRAY_REFRESH_MINUTES: [u64; 6] = [1, 5, 10, 15, 30, 60];
const DEFAULT_TRAY_REFRESH_MINUTES: u64 = 5;
/// Only used when `[tray] hyprctl_binary` is absent: the historical fixed path.
pub const DEFAULT_HYPRCTL: &str = "/usr/bin/hyprctl";

/// Quota-threshold desktop notifications. On by default at 97%: the bar's
/// whole job is to make an exhausted window visible before a request fails,
/// and a notification is that signal for a window you are not looking at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct NotificationsConfig {
    pub enabled: bool,
    /// Percentage of a quota window at which a notification fires (1..=100;
    /// 100 means only an exhausted window notifies).
    pub threshold: u8,
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            threshold: 97,
        }
    }
}

impl TrayConfig {
    pub fn refresh_minutes(&self) -> u64 {
        self.refresh_minutes.unwrap_or(DEFAULT_TRAY_REFRESH_MINUTES)
    }

    pub fn updates(&self) -> UpdateMode {
        self.updates.unwrap_or_default()
    }

    pub fn menu_bar_short_name(&self) -> bool {
        self.menu_bar_short_name.unwrap_or(true)
    }

    pub fn hyprctl_binary(&self) -> PathBuf {
        self.hyprctl_binary
            .clone()
            .unwrap_or_else(|| PathBuf::from(DEFAULT_HYPRCTL))
    }
}

/// How the tray handles a newer release: install it unattended, show a
/// banner with an Install button, or never check in the background.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateMode {
    Auto,
    #[default]
    Notify,
    Off,
}

impl UpdateMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Notify => "notify",
            Self::Off => "off",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "notify" => Some(Self::Notify),
            "off" => Some(Self::Off),
            _ => None,
        }
    }
}

/// Presentation style of the TUI vendor navigation box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VendorBoxStyle {
    /// Vertical sidebar box on wide terminals; falls back to top navbar on narrow terminals.
    #[default]
    Sidebar,
    /// Horizontal navbar strip above the dashboard detail panel.
    Navbar,
    /// Completely hide vendor navigation (dashboards expand to fill full width).
    None,
}

/// Where the context view docks in the dashboard body. `v` cycles it while the
/// overlay is open; the config value is what it opens with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ContextLayout {
    /// Takes the whole body, the way a vendor panel does.
    #[default]
    Full,
    /// Beside the dashboard.
    Split,
    /// Below the dashboard.
    Bottom,
}

impl ContextLayout {
    pub fn next(self) -> Self {
        match self {
            ContextLayout::Full => ContextLayout::Split,
            ContextLayout::Split => ContextLayout::Bottom,
            ContextLayout::Bottom => ContextLayout::Full,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ContextLayout::Full => "full",
            ContextLayout::Split => "split",
            ContextLayout::Bottom => "bottom",
        }
    }
}

/// Optional local Claude Code context-window monitor. This is deliberately
/// separate from vendors: sessions are discovered from local transcripts and
/// change while the TUI is running, whereas vendor tabs are config-declared
/// account identities.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ContextConfig {
    /// Keep the filesystem scanner completely dormant unless explicitly
    /// enabled. The `c` key and its footer hint are hidden while disabled.
    pub enabled: bool,
    /// Override Claude Code's normal `~/.claude/projects` transcript root.
    pub projects_path: Option<PathBuf>,
    /// Optional fallback denominator. When absent, sessions without an exact
    /// model override show their input-token count without inventing a %.
    pub context_window_tokens: Option<u64>,
    /// Exact Claude model id -> context-window size. This takes precedence
    /// over `context_window_tokens`, which keeps mixed 200K/1M histories safe.
    pub model_context_window_tokens: BTreeMap<String, u64>,
    /// Where the view opens: full | split | bottom.
    pub layout: ContextLayout,
}

impl ContextConfig {
    pub fn window_tokens_for(&self, model: Option<&str>) -> Option<u64> {
        model
            .and_then(|model| self.model_context_window_tokens.get(model).copied())
            .filter(|tokens| *tokens > 0)
            .or_else(|| self.context_window_tokens.filter(|tokens| *tokens > 0))
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AnthropicConfig {
    pub enabled: bool,
    /// Override the credentials file path (defaults to `~/.claude/.credentials.json`).
    /// This is the *default* account; extra subscriptions go in `accounts`.
    pub credentials_path: Option<PathBuf>,
    /// Extra Anthropic accounts beyond the default, each selected on the CLI
    /// with `--account <label>` (issue #14). Empty by default, so existing
    /// single-account configs are byte-for-byte unchanged.
    pub accounts: Vec<AnthropicAccount>,
    /// Directory to auto-discover extra accounts from, in Claude Code's own
    /// `CLAUDE_CONFIG_DIR` layout: each immediate subdirectory becomes an
    /// account labeled by the subdirectory name. The credentials may live in
    /// that directory's `.credentials.json` or in the macOS Keychain, so
    /// discovery intentionally does not probe for the credentials file.
    /// Merged with `accounts` (explicit wins on a label clash); each is
    /// refreshed independently.
    pub accounts_dir: Option<PathBuf>,
    /// Whether the default (unnamed) Claude account gets its own tab. Defaults
    /// to `true` for back-compat. Set `false` when every account is managed
    /// explicitly (via `accounts`/`accounts_dir`) so the ambient
    /// Keychain/`~/.claude` login doesn't add a redundant "Claude" tab. Ignored
    /// when there are no named accounts, so Anthropic never loses its only tab.
    pub show_default_account: bool,
    /// Display name for the default (unnamed) Claude account, e.g. `home`,
    /// so its tab reads `Claude · home` as a named account's does. Display
    /// only: the default account's credentials, cache and `--account` selection
    /// are unchanged. Unset (or blank) keeps the plain `Claude` label.
    pub default_label: Option<String>,
    /// Where the Claude **Desktop app**'s saved account profiles live. Defaults
    /// to `~/.claude-acc/profiles`, the store claude-acc
    /// (<https://github.com/ohmaseclaro/claude-acc>) creates — `account switch`
    /// reads and writes that layout so the two tools stay interchangeable.
    /// Unrelated to `accounts_dir`, which is the `claude` CLI's own accounts.
    pub desktop_profiles_dir: Option<PathBuf>,
    /// Explicit trusted official Claude Code CLI/wrapper for a manual, isolated
    /// preparation turn. None disables the action; never resolved via PATH.
    pub desktop_prepare_binary: Option<PathBuf>,
}

impl Default for AnthropicConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            credentials_path: None,
            accounts: Vec::new(),
            accounts_dir: None,
            show_default_account: true,
            default_label: None,
            desktop_profiles_dir: None,
            desktop_prepare_binary: None,
        }
    }
}

/// One extra Anthropic account beyond the default (issue #14). The default
/// account stays the singular `[anthropic] credentials_path`; each entry here
/// is an additional subscription selected on the CLI with `--account <label>`.
///
/// ```toml
/// [[anthropic.accounts]]
/// label = "work"
/// credentials_path = "~/.config/ai-usagebar/accounts/work/.credentials.json"
/// ```
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct AnthropicAccount {
    /// Stable name used on the CLI (`--account <label>`) and as the cache
    /// subdir (`~/.cache/ai-usagebar/anthropic/<label>`).
    pub label: String,
    /// OAuth credentials file for this account (same JSON shape Claude Code
    /// writes). Token refreshes are written back here, so each account keeps
    /// itself alive independently.
    pub credentials_path: PathBuf,
}

impl AnthropicAccount {
    /// The `CLAUDE_CONFIG_DIR` this account occupies — the credential file's
    /// own directory. Claude Code hashes exactly this path for the account's
    /// Keychain item, so it is also the account's identity for
    /// [`crate::anthropic::keychain`].
    pub fn config_dir(&self) -> PathBuf {
        self.credentials_path
            .parent()
            .map_or_else(|| self.credentials_path.clone(), Path::to_path_buf)
    }

    /// Whether this account's own slot still holds a credential: its
    /// credentials file, or on macOS its `CLAUDE_CONFIG_DIR`-scoped Keychain
    /// item — where `claude` actually keeps a login there, never writing the
    /// file. `account switch` empties exactly this slot when it moves the
    /// account into the CLI's default one. The file is asked first because it
    /// costs no subprocess. An unreadable Keychain is an `Err`, not "empty".
    pub fn holds_own_credential(&self) -> Result<bool> {
        self.holds_own_credential_with(crate::anthropic::creds::keychain_has_claude_for)
    }

    /// [`holds_own_credential`](AnthropicAccount::holds_own_credential) with the
    /// Keychain lookup injected, so the file-then-Keychain order is testable
    /// without a real Keychain.
    pub(crate) fn holds_own_credential_with(
        &self,
        keychain_has_claude_for: impl Fn(&Path) -> Result<bool>,
    ) -> Result<bool> {
        if self.credentials_path.exists() {
            return Ok(true);
        }
        keychain_has_claude_for(&self.config_dir())
    }
}

/// The two ambient lookups that decide a named account's credential target:
/// the CLI's default credential path and "does this account's own slot still
/// hold a credential". Injected so target selection is testable without a
/// real `$HOME` or Keychain; production uses [`CredentialProbes::system`].
pub(crate) struct CredentialProbes<'a> {
    pub(crate) default_path: &'a dyn Fn() -> Result<PathBuf>,
    pub(crate) holds_own_credential: &'a dyn Fn(&AnthropicAccount) -> Result<bool>,
    /// Whether the macOS Keychain holds a `CLAUDE_CONFIG_DIR`-scoped item
    /// for a directory — the only thing that makes a named account whose
    /// file *is* the default file a distinct holder from the default slot.
    pub(crate) keychain_has_claude_for: &'a dyn Fn(&Path) -> Result<bool>,
}

impl CredentialProbes<'static> {
    /// The real lookups: `~/.claude/.credentials.json`,
    /// [`AnthropicAccount::holds_own_credential`], and the macOS Keychain's
    /// per-directory item lookup.
    pub(crate) fn system() -> Self {
        Self {
            default_path: &crate::anthropic::creds::default_path,
            holds_own_credential: &AnthropicAccount::holds_own_credential,
            keychain_has_claude_for: &crate::anthropic::creds::keychain_has_claude_for,
        }
    }
}

fn normalized_default_label(raw: &str) -> Option<String> {
    let label = crate::display::sanitize_untrusted_line(raw);
    let label = label.trim();
    (!label.is_empty()).then(|| label.to_string())
}

impl AnthropicConfig {
    /// `default_label` as a single trimmed line, or `None` when unset or blank.
    /// Display only. Validation rejects control characters on load, so the
    /// line collapse here is a second guard for values built in code.
    pub fn resolved_default_label(&self) -> Option<String> {
        self.default_label
            .as_deref()
            .and_then(normalized_default_label)
    }

    /// Every extra account: the explicit `[[anthropic.accounts]]` entries plus
    /// any auto-discovered under [`accounts_dir`](AnthropicConfig::accounts_dir).
    /// Explicit entries take precedence on a label clash. This is what tabs and
    /// `--account` enumerate, so a discovered account behaves exactly like a
    /// hand-written one (own cache subdir, independent refresh).
    pub fn all_accounts(&self) -> Vec<AnthropicAccount> {
        let mut out = self.accounts.clone();
        if let Some(dir) = &self.accounts_dir {
            for acct in discover_accounts(dir) {
                if !out.iter().any(|a| a.label == acct.label) {
                    out.push(acct);
                }
            }
        }
        out
    }

    /// Find an extra account by label (explicit or discovered), or error listing
    /// the known labels so a typo fails loudly instead of silently hitting the
    /// default. Returns an owned account because discovered entries are
    /// synthesized, not stored.
    pub fn account(&self, label: &str) -> Result<AnthropicAccount> {
        validate_account_label(label)?;
        let all = self.all_accounts();
        all.iter().find(|a| a.label == label).cloned().ok_or_else(|| {
            let known: Vec<&str> = all.iter().map(|a| a.label.as_str()).collect();
            AppError::Credentials(format!(
                "anthropic account {label:?} not found in [[anthropic.accounts]] or accounts_dir; \
                 known labels: {known:?}"
            ))
        })
    }

    /// Resolve a named account to the credentials target + isolated cache it
    /// fetches through: [`CredsTarget::Named`], which on macOS prefers the
    /// Keychain item scoped to the file's own directory (that is where
    /// `CLAUDE_CONFIG_DIR=<dir> claude` actually writes) and falls back to
    /// the file elsewhere — never a *different* account's item, since the
    /// hash is per-directory, so issue #15's cross-account concern doesn't
    /// apply. Plus an `anthropic/<label>` cache subdir. Shared by the widget
    /// (`--account`) and the TUI's per-account tab (#14, #17) so both resolve
    /// accounts identically; the widget layers its `--cache-dir` override on
    /// top of the cache returned here.
    pub fn account_target(&self, label: &str) -> Result<(CredsTarget, Cache)> {
        self.account_target_with(label, self.active_cli_label().as_deref())
    }

    /// The named account the `claude` CLI is signed into right now, if any —
    /// the `cli_active` that [`account_target_with`] takes. Reads
    /// `~/.claude.json`, so tests inject the label instead.
    ///
    /// [`account_target_with`]: AnthropicConfig::account_target_with
    pub fn active_cli_label(&self) -> Option<String> {
        crate::anthropic::cli_account::home_claude_json()
            .ok()
            .and_then(|path| {
                crate::anthropic::cli_account::resolve_active_label(&path, &self.all_accounts())
            })
    }

    /// What the default (unlabelled) Claude entry reads: config
    /// `credentials_path` as an explicit strict read, otherwise the platform
    /// default, which alone gets the macOS Keychain fallback.
    pub fn default_creds_target(&self) -> CredsTarget {
        match self.credentials_path.clone() {
            Some(path) => CredsTarget::Explicit(path),
            None => {
                CredsTarget::Default(crate::anthropic::creds::default_path().unwrap_or_default())
            }
        }
    }

    /// The pure half of [`account_target`](AnthropicConfig::account_target),
    /// with "which account the `claude` CLI is signed into" injected — the same
    /// shape as `Cli::resolve_vendor_with`. The cache depends on the label
    /// alone, so it cannot move when the credential target does: the tab keeps
    /// its identity and its cached usage across a switch.
    pub fn account_target_with(
        &self,
        label: &str,
        cli_active: Option<&str>,
    ) -> Result<(CredsTarget, Cache)> {
        let target = self.account_creds_target(label, cli_active, &CredentialProbes::system())?;
        let cache = Cache::for_vendor_account("anthropic", label)?;
        Ok((target, cache))
    }

    /// The pre-#607 entry point, kept for library callers. It decides with
    /// `exists` alone (is the account's credentials file there?), exactly as it
    /// did before, so on macOS it misses a `CLAUDE_CONFIG_DIR` login that lives
    /// only in the scoped Keychain item.
    #[deprecated(
        note = "probes only the credentials file and misses a macOS Keychain-only login; use `account_target_with`"
    )]
    pub fn account_target_probing(
        &self,
        label: &str,
        cli_active: Option<&str>,
        exists: impl Fn(&Path) -> bool,
    ) -> Result<(CredsTarget, Cache)> {
        self.account_target_probing_in(
            label,
            cli_active,
            exists,
            &crate::anthropic::creds::default_path,
            || Cache::for_vendor_account("anthropic", label),
        )
    }

    /// Main's `account_target_probing` body, with the two ambient lookups
    /// injected: `default_path` stands in for `creds::default_path()` and
    /// `make_cache` for `Cache::for_vendor_account`, so tests resolve neither
    /// from the real `$HOME`/`$XDG` environment. The account is looked up once,
    /// then the cache is built, then the probe and the default path, in main's
    /// order.
    fn account_target_probing_in(
        &self,
        label: &str,
        cli_active: Option<&str>,
        exists: impl Fn(&Path) -> bool,
        default_path: &dyn Fn() -> Result<PathBuf>,
        make_cache: impl FnOnce() -> Result<Cache>,
    ) -> Result<(CredsTarget, Cache)> {
        let account = self.account(label)?;
        let cache = make_cache()?;
        if cli_active == Some(label) && !exists(&account.credentials_path) {
            return Ok((CredsTarget::Default(default_path()?), cache));
        }
        Ok((
            CredsTarget::Named {
                config_dir: account.config_dir(),
                path: account.credentials_path,
            },
            cache,
        ))
    }

    /// The pure core: which credential target a named account reads.
    ///
    /// When `label` *is* the live CLI login, `account switch` has moved its
    /// credential into the default slot **and removed it from the named
    /// one** — so reading the default keeps exactly one live lineage, and a
    /// refresh here cannot invalidate the credential `claude` is using (or the
    /// other way round). That only holds while the named slot really is empty,
    /// which is why it is probed rather than assumed: a `CLAUDE_CONFIG_DIR`
    /// layout keeps a live credential in every directory, and two of those
    /// directories can hold the *same* account, which is what
    /// `resolve_active_label` matches on. Believing the marker there sent every
    /// fetch for that label to `~/.claude/.credentials.json` — a slot the user
    /// never logs into, whose refresh token had expired, so a working account
    /// reported "run `claude` to re-auth" while its own file sat live and
    /// unread next to it. On macOS that directory's login lives only in the
    /// scoped Keychain item, so the probe asks the Keychain too: probing the
    /// file alone read the default Keychain item instead, and when that held
    /// another account the tab showed that account's plan and quota. For the
    /// same reason a probe error propagates rather than counting as "empty".
    ///
    /// Only the live account is probed; every other account reads its own
    /// slot without a Keychain round trip.
    pub(crate) fn account_creds_target(
        &self,
        label: &str,
        cli_active: Option<&str>,
        probes: &CredentialProbes<'_>,
    ) -> Result<CredsTarget> {
        let account = self.account(label)?;
        if cli_active == Some(label) {
            let default = (probes.default_path)()?;
            if crate::anthropic::cli_account::same_credentials_path(
                &account.credentials_path,
                &default,
            ) {
                // The named slot IS the default slot: a plain `claude` login
                // writes the unhashed Keychain item, not this file, so the
                // file left behind can be a dead shadow whose refresh token
                // rotated away while the default item stayed live — the
                // account then reports `stale` for days (observed 2026-12-27:
                // file expired 25/12, default item refreshed 27/12, tab stuck
                // on 429). Only a `CLAUDE_CONFIG_DIR`-scoped Keychain item
                // makes this slot a distinct holder; without one, the
                // `Default` target's Keychain-first read is the live lineage
                // (and its file fallback is the same file, so nothing is
                // lost). A locked Keychain errors out instead of guessing.
                if !(probes.keychain_has_claude_for)(&account.config_dir())? {
                    return Ok(CredsTarget::Default(default));
                }
            } else if !(probes.holds_own_credential)(&account)? {
                return Ok(CredsTarget::Default(default));
            }
        }
        Ok(CredsTarget::Named {
            config_dir: account.config_dir(),
            path: account.credentials_path,
        })
    }
}

/// The label doubles as a cache subdirectory name
/// (`~/.cache/ai-usagebar/anthropic/<label>/`), which nests inside the default
/// account's cache dir — so path separators, control characters, or reserved
/// cache sidecar names would escape, spoof terminal output, or collide with the
/// cache layout (`usage.json`, `.stale`, …).
pub fn validate_account_label(label: &str) -> Result<()> {
    validate_account_label_for("anthropic", label)
}

fn validate_account_label_for(vendor: &str, label: &str) -> Result<()> {
    const RESERVED: [&str; 4] = ["usage.json", ".stale", ".last_error", ".fetch.lock"];
    let bad = label.is_empty()
        || label == "."
        || label == ".."
        || label.contains(['/', '\\'])
        || label.contains(':')
        || label.chars().any(char::is_control)
        || RESERVED.contains(&label);
    if bad {
        return Err(AppError::Credentials(format!(
            "invalid {vendor} account label {label:?}: must be a non-empty name \
             without path separators, drive prefixes, control characters, or reserved cache names"
        )));
    }
    Ok(())
}

/// Discover accounts under `accounts_dir` in the `CLAUDE_CONFIG_DIR` layout:
/// each immediate subdirectory becomes an account labeled by the subdirectory
/// name. Best-effort: an unreadable directory or unusable label is skipped
/// silently rather than failing the whole config — discovery is convenience,
/// while an explicit `[[anthropic.accounts]]` entry stays authoritative. The
/// fetch path resolves credentials from either `.credentials.json` or the macOS
/// Keychain. Sorted by label so the tab order is stable across runs.
fn discover_accounts(accounts_dir: &std::path::Path) -> Vec<AnthropicAccount> {
    let Ok(entries) = std::fs::read_dir(accounts_dir) else {
        return Vec::new();
    };
    let mut found: Vec<AnthropicAccount> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_dir() {
                return None;
            }
            let label = path.file_name()?.to_str()?.to_string();
            validate_account_label(&label).ok()?;
            Some(AnthropicAccount {
                label,
                credentials_path: path.join(".credentials.json"),
            })
        })
        .collect();
    found.sort_by(|a, b| a.label.cmp(&b.label));
    found
}

/// Render a path with `$HOME` collapsed back to `~`, matching the style the docs
/// and existing `[[anthropic.accounts]]` entries use. Pure so it's testable;
/// paths outside home are returned verbatim.
pub fn tildify(path: &Path, home: &Path) -> String {
    path.strip_prefix(home)
        .map(|rest| {
            let rendered = rest.display().to_string();
            // Config paths use the same portable `~/...` spelling on every
            // platform. A Windows `~\...` would not be expanded by the loader.
            #[cfg(windows)]
            let rendered = rendered.replace('\\', "/");
            format!("~/{rendered}")
        })
        .unwrap_or_else(|_| path.display().to_string())
}

/// Where a newly-registered account's credentials file lives by default: next
/// to `config.toml`, under `accounts/<label>/.credentials.json`. Returns the
/// absolute path (for `mkdir`) — tilde-render it with [`tildify`] for display
/// and for the value written into config.
pub fn default_account_credentials_path(config_path: &Path, label: &str) -> PathBuf {
    let base = config_path.parent().unwrap_or_else(|| Path::new("."));
    base.join("accounts").join(label).join(".credentials.json")
}

/// Append a `[[anthropic.accounts]]` entry to a parsed config document, in
/// place. Pure over a `toml_edit` document so the validation, duplicate check,
/// and formatting are testable without disk. Preserves the rest of the file
/// (comments, key order, other sections) — only the new array-of-tables entry
/// is added. Errors on an invalid label or a label that already exists.
pub fn add_anthropic_account_to_doc(
    doc: &mut toml_edit::DocumentMut,
    label: &str,
    credentials_path: &str,
) -> Result<()> {
    use toml_edit::{Item, Table, value};

    validate_account_label(label)?;

    let anthropic = doc
        .entry("anthropic")
        .or_insert_with(|| Item::Table(Table::new()));
    let anthropic = anthropic
        .as_table_mut()
        .ok_or_else(|| AppError::Other("[anthropic] in config.toml is not a table".into()))?;

    if anthropic
        .get("default_label")
        .and_then(Item::as_str)
        .and_then(normalized_default_label)
        .as_deref()
        == Some(label)
    {
        return Err(AppError::Other(format!(
            "anthropic account {label:?} is already used as [anthropic] default_label"
        )));
    }

    let accounts = anthropic
        .entry("accounts")
        .or_insert_with(|| Item::ArrayOfTables(toml_edit::ArrayOfTables::new()));
    let accounts = accounts.as_array_of_tables_mut().ok_or_else(|| {
        AppError::Other("[[anthropic.accounts]] in config.toml is not an array of tables".into())
    })?;

    let exists = accounts
        .iter()
        .any(|t| t.get("label").and_then(Item::as_str) == Some(label));
    if exists {
        return Err(AppError::Credentials(format!(
            "anthropic account {label:?} already exists in config.toml"
        )));
    }

    let mut table = Table::new();
    table["label"] = value(label);
    table["credentials_path"] = value(credentials_path);
    accounts.push(table);
    Ok(())
}

/// Where a newly-registered Codex account's `auth.json` lives by default:
/// `~/.codex-<label>/auth.json`, the `CODEX_HOME` the docs have always
/// suggested for a second login.
pub fn default_codex_auth_path(home: &Path, label: &str) -> PathBuf {
    home.join(format!(".codex-{label}")).join("auth.json")
}

/// Append a `[[openai.accounts]]` entry to a parsed config document, in place.
/// The Codex counterpart of [`add_anthropic_account_to_doc`], with the same
/// guarantees: only the new entry is added, and an invalid or duplicate label
/// is an error.
pub fn add_openai_account_to_doc(
    doc: &mut toml_edit::DocumentMut,
    label: &str,
    codex_auth_path: &str,
) -> Result<()> {
    use toml_edit::{Item, Table, value};

    validate_account_label_for("openai", label)?;

    let openai = doc
        .entry("openai")
        .or_insert_with(|| Item::Table(Table::new()));
    let openai = openai
        .as_table_mut()
        .ok_or_else(|| AppError::Other("[openai] in config.toml is not a table".into()))?;

    let accounts = openai
        .entry("accounts")
        .or_insert_with(|| Item::ArrayOfTables(toml_edit::ArrayOfTables::new()));
    let accounts = accounts.as_array_of_tables_mut().ok_or_else(|| {
        AppError::Other("[[openai.accounts]] in config.toml is not an array of tables".into())
    })?;

    if accounts
        .iter()
        .any(|t| t.get("label").and_then(Item::as_str) == Some(label))
    {
        return Err(AppError::Credentials(format!(
            "openai account {label:?} already exists in config.toml"
        )));
    }

    let mut table = Table::new();
    table["label"] = value(label);
    table["codex_auth_path"] = value(codex_auth_path);
    accounts.push(table);
    Ok(())
}

/// Set or update a boolean field in a TOML section, preserving comments and
/// formatting of unaffected nodes. Shared by the Settings overlay and
/// [`enable_vendors_in`] so both writers shape `enabled = true` identically.
pub(crate) fn set_bool(
    doc: &mut toml_edit::DocumentMut,
    section: &str,
    key: &str,
    new_value: bool,
) -> Result<()> {
    let table = doc
        .entry(section)
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .ok_or_else(|| AppError::Other(format!("config.toml: [{section}] is not a table")))?;

    if let Some(item) = table.get_mut(key)
        && let Some(v) = item.as_value_mut()
    {
        // Keep a trailing `# comment` on the line being rewritten: the value
        // is the only thing that changed, and the note beside it is the
        // user's.
        let suffix = v.decor().suffix().cloned();
        *v = toml_edit::Value::from(new_value);
        v.decor_mut().set_prefix(" ");
        if let Some(suffix) = suffix {
            v.decor_mut().set_suffix(suffix);
        }
        return Ok(());
    }
    table.insert(key, toml_edit::value(new_value));
    Ok(())
}

/// Set, replace or remove a scalar field in a TOML section, preserving
/// comments and formatting of unaffected nodes. `None` removes the key so a
/// cleared preference does not linger as an empty string. The value keeps
/// its own TOML type on disk — an integer preference such as
/// `refresh_minutes` must not be quoted, or `Config::load_from` rejects it.
pub(crate) fn set_value(
    doc: &mut toml_edit::DocumentMut,
    section: &str,
    key: &str,
    new_value: Option<toml_edit::Value>,
) -> Result<()> {
    let table = doc
        .entry(section)
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .ok_or_else(|| AppError::Other(format!("config.toml: [{section}] is not a table")))?;

    let Some(mut new_value) = new_value else {
        table.remove(key);
        return Ok(());
    };
    if let Some(item) = table.get_mut(key)
        && let Some(v) = item.as_value_mut()
    {
        let suffix = v.decor().suffix().cloned();
        new_value.decor_mut().set_prefix(" ");
        if let Some(suffix) = suffix {
            new_value.decor_mut().set_suffix(suffix);
        }
        *v = new_value;
        return Ok(());
    }
    table.insert(key, toml_edit::Item::Value(new_value));
    Ok(())
}

/// Write one `[tray]` preference into the config at `path`, creating the
/// file when it doesn't exist and leaving every other line as it was.
/// `None` removes the key. The value keeps the TOML type it is given
/// (`"notify"` stays a string, `5` stays an integer). The tray host is the
/// only writer.
pub fn set_tray_value(path: &Path, key: &str, value: Option<toml_edit::Value>) -> Result<()> {
    edit_config_document(path, |doc| set_value(doc, "tray", key, value))
}

/// Persist one validated notification preference without disturbing other
/// config sections or their comments.
pub fn set_notification_value(path: &Path, key: &str, value: toml_edit::Value) -> Result<()> {
    match key {
        "enabled" if value.as_bool().is_some() => {}
        "threshold" if value.as_integer().is_some_and(|n| (1..=100).contains(&n)) => {}
        _ => {
            return Err(AppError::Other(format!(
                "invalid notification preference: {key}"
            )));
        }
    }
    edit_config_document(path, |doc| {
        set_value(doc, "notifications", key, Some(value))
    })
}

/// Flip one provider's `enabled` switch in the config at `path`, creating the
/// file and the provider's section when either doesn't exist and leaving every
/// other line — comments, keys, unrelated sections — exactly as it was
/// (#244). An unchanged document is not rewritten. This is the whitelisted
/// writer the settings surfaces go through; the slug is validated inside
/// [`set_vendor_enabled_in_doc`], so no caller can create an arbitrary
/// section or reach a `[[custom]]` entry from here.
pub fn set_vendor_enabled(path: &Path, slug: &str, enabled: bool) -> Result<()> {
    edit_config_document(path, |doc| set_vendor_enabled_in_doc(doc, slug, enabled))
}

/// The validated core of [`set_vendor_enabled`], over an already-open
/// document: strictly `slug → VendorId → config_section()` — never a
/// caller-chosen section name — then the shared comment-preserving
/// [`set_bool`] both the Settings overlay and `enable_vendors_in` use.
pub fn set_vendor_enabled_in_doc(
    doc: &mut toml_edit::DocumentMut,
    slug: &str,
    enabled: bool,
) -> Result<()> {
    let Some(vendor) = VendorId::from_slug(slug) else {
        return Err(AppError::Other(format!(
            "unknown provider {slug:?}: not a built-in vendor"
        )));
    };
    set_bool(doc, vendor.config_section(), "enabled", enabled)
}

/// Turn individual accounts on or off in `[ui] hidden_accounts`, over an
/// already-open document: `(id, false)` adds the id, `(id, true)` removes it.
///
/// The list is edited in place. An update that changes nothing (no updates,
/// hiding an id already listed, showing one that is not) leaves the document
/// as it was, so a save that touched no account row rewrites nothing. Every
/// other id keeps its place, its line and the comment beside it. The key is
/// removed only when this call takes the last id out; an empty list the user
/// wrote stays.
///
/// ```
/// use ai_usagebar::config::set_hidden_accounts_in_doc;
///
/// let mut doc: toml_edit::DocumentMut = "[ui]\n".parse().unwrap();
/// let hide = [("openai@work".to_string(), false)];
/// set_hidden_accounts_in_doc(&mut doc, &hide).unwrap();
/// assert_eq!(doc.to_string(), "[ui]\nhidden_accounts = [\"openai@work\"]\n");
/// ```
pub fn set_hidden_accounts_in_doc(
    doc: &mut toml_edit::DocumentMut,
    updates: &[(String, bool)],
) -> Result<()> {
    for (id, visible) in updates {
        if *visible {
            show_account_in_doc(doc, id)?;
        } else {
            hide_account_in_doc(doc, id)?;
        }
    }
    Ok(())
}

/// `[ui] hidden_accounts` as an editable array; `None` when the key is absent.
fn hidden_accounts_array_mut(
    doc: &mut toml_edit::DocumentMut,
) -> Result<Option<&mut toml_edit::Array>> {
    let Some(item) = doc
        .get_mut("ui")
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|ui| ui.get_mut("hidden_accounts"))
    else {
        return Ok(None);
    };
    let found = item.type_name();
    item.as_array_mut().map(Some).ok_or_else(|| {
        AppError::Other(format!(
            "config.toml: [ui] hidden_accounts is {found}, expected an array of account ids"
        ))
    })
}

/// Add `id` to `[ui] hidden_accounts`, creating the key when it is absent.
fn hide_account_in_doc(doc: &mut toml_edit::DocumentMut, id: &str) -> Result<()> {
    let Some(list) = hidden_accounts_array_mut(doc)? else {
        let list: toml_edit::Array = std::iter::once(id).collect();
        let list = toml_edit::Value::Array(list);
        return set_value(doc, "ui", "hidden_accounts", Some(list));
    };
    if !list.iter().any(|listed| listed.as_str() == Some(id)) {
        push_array_item_on_its_own_line(list, id);
    }
    Ok(())
}

/// Take `id` out of `[ui] hidden_accounts`, and the key with it when that was
/// its last id.
fn show_account_in_doc(doc: &mut toml_edit::DocumentMut, id: &str) -> Result<()> {
    let Some(list) = hidden_accounts_array_mut(doc)? else {
        return Ok(());
    };
    let listed_before = list.len();
    let position = |list: &toml_edit::Array| {
        let mut items = list.iter();
        items.position(|listed| listed.as_str() == Some(id))
    };
    while let Some(index) = position(list) {
        remove_array_item_with_its_comment(list, index);
    }
    let emptied = list.is_empty() && listed_before > 0;
    // Not through `set_value`: the table is known to exist here, and nothing
    // else in it changes.
    if emptied
        && let Some(ui) = doc
            .get_mut("ui")
            .and_then(toml_edit::Item::as_table_like_mut)
    {
        ui.remove("hidden_accounts");
    }
    Ok(())
}

/// Array decor split at its first line break. toml_edit keeps the comment
/// that follows an item on the same line in the decor of whatever comes next
/// (the next item's prefix, or the array's trailing text), so the first half
/// belongs to the item before and the second half to what follows.
fn array_decor_at_first_line_break(decor: &str) -> (&str, &str) {
    decor
        .find('\n')
        .map_or((decor, ""), |at| decor.split_at(at))
}

/// The same-line comment at the head of a piece of array decor, or nothing.
fn array_decor_same_line_comment(decor: &str) -> &str {
    let (same_line, _) = array_decor_at_first_line_break(decor);
    if same_line.contains('#') {
        same_line
    } else {
        ""
    }
}

fn array_item_prefix(item: &toml_edit::Value) -> String {
    let prefix = item.decor().prefix().and_then(|raw| raw.as_str());
    prefix.unwrap_or_default().to_owned()
}

/// The text between an array's last item and its closing bracket. With a
/// trailing comma toml_edit keeps it as the array's trailing text; without
/// one it is the last item's suffix. `last` is that item.
fn array_closing_decor(list: &toml_edit::Array, last: &toml_edit::Value) -> String {
    let suffix = last.decor().suffix().and_then(|raw| raw.as_str());
    let trailing = list.trailing().as_str();
    format!(
        "{}{}",
        suffix.unwrap_or_default(),
        trailing.unwrap_or_default()
    )
}

/// The prefix for the item that follows a removed one: the comment of the
/// item before the gap, then the following item's own lines. `removed` and
/// `following` are the two prefixes as they were.
fn array_item_prefix_after_removal(removed: &str, following: &str) -> String {
    if !following.contains('\n') {
        // Same line as the removed item: it takes that item's position.
        return removed.to_owned();
    }
    let own_lines = array_decor_at_first_line_break(following).1;
    format!("{}{own_lines}", array_decor_same_line_comment(removed))
}

/// The text before the closing bracket after the last item was removed: the
/// comment of the item that is last now, then the line break before the
/// bracket. `removed` is the removed item's prefix, `closing` the text that
/// stood between it and the bracket.
fn array_closing_after_removal(removed: &str, closing: &str) -> String {
    let comment = array_decor_same_line_comment(removed);
    if closing.contains('\n') {
        let line_break = array_decor_at_first_line_break(closing).1;
        return format!("{comment}{line_break}");
    }
    if comment.is_empty() {
        return closing.to_owned();
    }
    // A comment runs to the end of its line: the bracket needs its own.
    format!("{comment}\n")
}

/// Remove `list[index]` together with the comment on its line. A plain
/// `Array::remove` would hand that comment to the item before it and drop the
/// comment that item had.
fn remove_array_item_with_its_comment(list: &mut toml_edit::Array, index: usize) {
    let removed = list.remove(index);
    let prefix = array_item_prefix(&removed);
    if let Some(following) = list.get_mut(index) {
        let kept = array_item_prefix_after_removal(&prefix, &array_item_prefix(following));
        following.decor_mut().set_prefix(kept);
        return;
    }
    let closing = array_closing_decor(list, &removed);
    list.set_trailing(array_closing_after_removal(&prefix, &closing));
}

/// The decor for an id appended to a list: `(its prefix, the text between it
/// and the closing bracket)`. `last_prefix` is the prefix of the item that was
/// last, `closing` the text that stood between that item and the bracket.
fn array_decor_for_appended_item(last_prefix: &str, closing: &str) -> (String, String) {
    if !closing.contains('\n') {
        // A list on one line: the new id follows the last one.
        return (" ".to_owned(), closing.to_owned());
    }
    let indent = last_prefix
        .rfind('\n')
        .map_or("\n", |at| &last_prefix[at..]);
    let comment = array_decor_same_line_comment(closing);
    let line_break = array_decor_at_first_line_break(closing).1;
    (format!("{comment}{indent}"), line_break.to_owned())
}

/// Append `id` to `list`. In a list written over several lines the new id gets
/// a line of its own, indented like the last one and placed after that item's
/// comment; a plain `Array::push` would put it on the last item's line, ahead
/// of the comment.
fn push_array_item_on_its_own_line(list: &mut toml_edit::Array, id: &str) {
    let Some(last) = list.iter().last() else {
        return list.push(id);
    };
    let closing = array_closing_decor(list, last);
    let (prefix, closing) = array_decor_for_appended_item(&array_item_prefix(last), &closing);
    // The text that closed the list moves behind the new last item.
    if let Some(last) = list.iter_mut().last() {
        last.decor_mut().set_suffix("");
    }
    let mut item = toml_edit::Value::from(id);
    item.decor_mut().set_prefix(prefix);
    list.push_formatted(item);
    list.set_trailing(closing);
}

/// A TOML error as `line L, column C: message`. `toml` and `toml_edit` both
/// quote the offending source line in their `Display`, and in `config.toml`
/// that line can hold an inline `api_key`: one missing quote around a key put
/// the key in the widget's tooltip, in `usage --json` and on stderr. The
/// position is enough to find the mistake.
pub(crate) fn toml_error_summary(
    input: &str,
    span: Option<std::ops::Range<usize>>,
    message: &str,
) -> String {
    let message = message.trim_end();
    match span.and_then(|range| input.get(..range.start)) {
        Some(before) => {
            let line = before.matches('\n').count() + 1;
            let line_start = before.rfind('\n').map_or(0, |i| i + 1);
            let column = before[line_start..].chars().count() + 1;
            format!("line {line}, column {column}: {message}")
        }
        None => message.to_string(),
    }
}

/// Read `path` into a `toml_edit` document with comments intact. A missing
/// file is an empty document, so a writer can create the config from nothing;
/// any other I/O failure or a parse error is reported rather than clobbered.
pub(crate) fn read_config_document(path: &Path) -> Result<toml_edit::DocumentMut> {
    let original = match std::fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(AppError::io_at(path, error)),
    };
    if original.trim().is_empty() {
        return Ok(toml_edit::DocumentMut::new());
    }
    original.parse().map_err(|e: toml_edit::TomlError| {
        let summary = toml_error_summary(&original, e.span(), e.message());
        AppError::Other(format!("config.toml not parseable: {summary}"))
    })
}

/// Persist an edited config document: parent dir created, atomic
/// tempfile-and-rename write, and `chmod 600` on Unix because the file may
/// carry inline credentials. The one write path for every config editor;
/// production writers reach it only through [`edit_config_document`], which
/// holds the cross-process lock across the read-modify-write.
pub(crate) fn write_config_document(path: &Path, doc: &toml_edit::DocumentMut) -> Result<()> {
    let bytes = doc.to_string();
    crate::cache::atomic_write(path, bytes.as_bytes())?;

    #[cfg(unix)]
    {
        if let Ok(meta) = std::fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o600);
            let _ = std::fs::set_permissions(path, perms);
        }
    }
    Ok(())
}

/// How long a config edit waits for another process's save before failing:
/// long enough to ride out a normal save (milliseconds), short enough that a
/// wedged lock never makes a settings surface hang.
pub(crate) const CONFIG_LOCK_TIMEOUT: Duration = Duration::from_secs(5);

/// The file every config save locks: `<config>.lock` beside the config
/// itself (`~/.config/ai-usagebar/config.toml.lock`), the same sibling-lock
/// pattern the vendor caches use for their `.fetch.lock`. Its content is
/// unused — only the flock matters.
pub(crate) fn config_lock_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.toml");
    path.with_file_name(format!("{name}.lock"))
}

/// One cross-process-locked read-modify-write of the config at `path`: take
/// the exclusive flock on [`config_lock_path`], read the document, run
/// `edit`, and — only when `edit` returned `Ok` and the document actually
/// changed — persist it through [`write_config_document`]. A failed `edit`
/// writes nothing, and the lock is released on the guard's drop, success or
/// failure.
///
/// Every config writer goes through here — the tray's key check, the TUI's
/// settings save, the CLI's `settings` commands — so their read-modify-write
/// cycles queue on the same lock instead of clobbering each other: a save
/// that lands between another writer's read and its rename used to be
/// silently overwritten by that writer's stale document. When the wait
/// outlives [`CONFIG_LOCK_TIMEOUT`] the edit fails with "config.toml is
/// being saved by another process; try again." and the file is left
/// untouched.
///
/// The lock is held only across the read-modify-write, never across a fetch
/// or other long work, and `edit` must not take the lock again (no
/// reentrance — the exclusive flock would block the caller until its own
/// timeout). An edit that leaves the document empty removes the file:
/// [`read_config_document`] maps a missing file to the empty document, so
/// the two are the same config, and persisting "nothing" leaves nothing
/// behind — the key check's restore relies on it to take back a file the
/// check created.
pub(crate) fn edit_config_document<T>(
    path: &Path,
    edit: impl FnOnce(&mut toml_edit::DocumentMut) -> Result<T>,
) -> Result<T> {
    edit_config_document_within(path, CONFIG_LOCK_TIMEOUT, edit)
}

/// [`edit_config_document`] with the lock timeout injected — the seam the
/// tests use to exercise the timeout without waiting five seconds.
fn edit_config_document_within<T>(
    path: &Path,
    timeout: Duration,
    edit: impl FnOnce(&mut toml_edit::DocumentMut) -> Result<T>,
) -> Result<T> {
    // `acquire_lock`'s I/O failures carry their path; it reports only the
    // lock timeout as `AppError::Other`. That timeout is this operation's
    // "another process is saving right now".
    let _guard = match crate::cache::acquire_lock(&config_lock_path(path), timeout) {
        Ok(guard) => guard,
        Err(AppError::Other(message)) if message.starts_with("cache lock timeout") => {
            return Err(AppError::Other(
                "config.toml is being saved by another process; try again.".to_string(),
            ));
        }
        Err(error) => return Err(error),
    };
    let mut doc = read_config_document(path)?;
    let before = doc.to_string();
    let value = edit(&mut doc)?;
    if doc.to_string() != before {
        if doc.to_string().trim().is_empty() {
            // Nothing is left in the config, not even a comment: remove the
            // file. A missing file and an empty one load identically, so a
            // reader sees nothing change — but the file the edit's own earlier
            // write created is gone, which is what the key check's restore
            // wants. A file that still holds the user's comments is written.
            match std::fs::remove_file(path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    return Err(error.into());
                }
                _ => {}
            }
        } else {
            write_config_document(path, &doc)?;
        }
    }
    Ok(value)
}

/// Flip `enabled = true` for each vendor's section in the config at `path`,
/// creating the file when it doesn't exist and leaving every other line —
/// comments, keys, unrelated sections — exactly as it was. Never writes
/// `false`: `config.toml` stays the user's source of truth and this only ever
/// widens it. A document that comes out textually unchanged (every vendor
/// already enabled) is not rewritten, so an idempotent call doesn't touch the
/// file's mtime or race a concurrent editor.
pub fn enable_vendors_in(path: &Path, vendors: &[VendorId]) -> Result<Vec<VendorId>> {
    edit_config_document(path, |doc| {
        let written: Vec<VendorId> = vendors
            .iter()
            .copied()
            .filter(|vendor| !is_explicitly_disabled(doc, *vendor))
            .collect();
        for vendor in &written {
            set_bool(doc, vendor.config_section(), "enabled", true)?;
        }
        Ok(written)
    })
}

/// Whether the config *says* `enabled = false` for this vendor, as opposed to
/// not mentioning it.
///
/// This is the durable record of a user having turned a vendor off. `detect`
/// also keeps a set of vendors it has already considered, but that lives in the
/// cache directory, which is by convention safe to delete — so it cannot be the
/// only thing standing between "the user opted out" and re-enabling a provider
/// (and resuming requests to it) behind their back. The config file is the one
/// place that outlives a cache wipe, so the explicit `false` is honored here,
/// at the write, where no caller can route around it.
fn is_explicitly_disabled(doc: &toml_edit::DocumentMut, vendor: VendorId) -> bool {
    doc.get(vendor.config_section())
        .and_then(|section| section.get("enabled"))
        .and_then(|enabled| enabled.as_bool())
        == Some(false)
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct OpenAiConfig {
    pub enabled: bool,
    /// Override the Codex auth file path (defaults to `~/.codex/auth.json`).
    pub codex_auth_path: Option<PathBuf>,
    /// Extra Codex logins, each its own `auth.json`. Same shape as
    /// [`AnthropicAccount`] and for the same reason: Codex is an OAuth vendor,
    /// so an account *is* a credential file, and `openai::creds::write_back`
    /// refreshes into whichever one it read.
    #[serde(default)]
    pub accounts: Vec<OpenAiAccount>,
    /// Whether the default (unnamed) Codex login gets its own tab. Defaults to
    /// `true`. Set `false` once every login is a named account — typically
    /// after `account add <label> --codex --adopt-current` — so the default
    /// `~/.codex/auth.json` does not also appear as a second copy of whichever
    /// account is active. Ignored when there are no named accounts.
    pub show_default_account: bool,
    /// Reserved, and inert: names the env var an API-key-only path *would*
    /// read (admin key → `/v1/organization/costs`). Nothing consumes it —
    /// OpenAI usage comes solely from Codex OAuth. Kept because that path is
    /// still intended, not for back-compat: `[openai]` doesn't deny unknown
    /// fields, so an existing `admin_key_env` would load either way. See
    /// `config.example.toml`, which ships it commented out so nobody sets it
    /// expecting an effect.
    pub admin_key_env: String,
}

/// One extra Codex login.
///
/// ```toml
/// [[openai.accounts]]
/// label = "work"
/// codex_auth_path = "~/.config/ai-usagebar/accounts/work-codex/auth.json"
/// ```
///
/// A second login is made with `CODEX_HOME=~/.codex-work codex login`; point
/// `codex_auth_path` at the `auth.json` it writes.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct OpenAiAccount {
    /// Stable name used on the CLI (`--account <label>`) and as the cache
    /// subdir (`~/.cache/ai-usagebar/openai/<label>`).
    pub label: String,
    /// Codex OAuth file for this account. Refreshed tokens are written back
    /// here, so each account keeps itself alive independently.
    pub codex_auth_path: PathBuf,
}

impl OpenAiConfig {
    /// The auth file for `label`, or the singular/default one when `label` is
    /// `None`. An unknown label is an error rather than a silent fall back to
    /// the default account, which would report the wrong login's usage.
    pub fn resolve_auth_path(&self, label: Option<&str>) -> Result<PathBuf> {
        let Some(label) = label else {
            return match &self.codex_auth_path {
                Some(path) => Ok(path.clone()),
                None => crate::openai::creds::default_path(),
            };
        };
        self.accounts
            .iter()
            .find(|account| account.label == label)
            .map(|account| account.codex_auth_path.clone())
            .ok_or_else(|| {
                AppError::Credentials(format!(
                    "no OpenAI account named {label:?}. Add it under \
                     [[openai.accounts]], or drop --account to use the default login."
                ))
            })
    }

    /// The auth file a fetch for `label` reads. Unlike
    /// [`resolve_auth_path`](OpenAiConfig::resolve_auth_path), this follows
    /// `account switch --codex`: the active account's login has been moved
    /// into the default slot, so it is read there. The answer holds only while
    /// no switch runs, so a fetch asks it under the credentials lock; see
    /// [`fetch_snapshot_routed`](crate::openai::fetch_snapshot_routed).
    pub fn fetch_auth_path(&self, label: Option<&str>) -> Result<PathBuf> {
        let Some(label) = label else {
            return self.resolve_auth_path(None);
        };
        let default = self.resolve_auth_path(None)?;
        let active = crate::openai::account::resolve_active_label(&default, &self.accounts);
        self.fetch_auth_path_probing(label, active.as_deref(), Path::exists)
    }

    /// The pure core of [`fetch_auth_path`](OpenAiConfig::fetch_auth_path),
    /// with the active label and the file probe injected. The own file is
    /// probed rather than assumed gone: an account signed in again under its
    /// own `CODEX_HOME` keeps reading that file.
    pub fn fetch_auth_path_probing(
        &self,
        label: &str,
        active: Option<&str>,
        exists: impl Fn(&Path) -> bool,
    ) -> Result<PathBuf> {
        let own = self.resolve_auth_path(Some(label))?;
        if active == Some(label) && !exists(&own) {
            return self.resolve_auth_path(None);
        }
        Ok(own)
    }
}

impl Default for OpenAiConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            codex_auth_path: None,
            accounts: Vec::new(),
            show_default_account: true,
            admin_key_env: "OPENAI_ADMIN_KEY".to_string(),
        }
    }
}

/// GitHub Copilot quota from the private endpoint used by VS Code. The token
/// comes from an explicit environment override or the official GitHub CLI;
/// this app never reads, copies, or writes GitHub credential stores.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct CopilotConfig {
    pub enabled: bool,
    /// Path to the official GitHub CLI. Unset tries `PATH`, then standard
    /// Homebrew locations on macOS. Set it to pin one executable.
    pub gh_binary: Option<PathBuf>,
    /// Extra Copilot accounts beyond whichever one `gh` has active, each
    /// selected with `--account <label>` (issue #378). Empty by default, so an
    /// existing single-account config behaves exactly as before.
    pub accounts: Vec<CopilotAccount>,
    /// Whether the default (unnamed) Copilot account gets its own tab.
    /// Defaults to `true` for back-compat. Set `false` once every account is
    /// named, so the ambient active `gh` login does not also appear as a
    /// duplicate of whichever one it happens to be. Ignored when there are no
    /// named accounts, so Copilot never loses its only tab.
    pub show_default_account: bool,
}

impl Default for CopilotConfig {
    fn default() -> Self {
        Self {
            // Unlike Claude and Codex, Copilot stays opt-in: enabling it
            // spawns `gh` on every refresh.
            enabled: false,
            gh_binary: None,
            accounts: Vec::new(),
            show_default_account: true,
        }
    }
}

/// One named Copilot account, resolved through the GitHub CLI's own
/// multi-account support rather than by storing a token here.
///
/// ```toml
/// [[copilot.accounts]]
/// label = "work"
/// user = "my-work-login"
/// ```
///
/// Sign the second account in with `gh auth login` (gh keeps both on the same
/// host); `gh auth status` lists the login names. `user` is that login name,
/// not an email, and is validated against GitHub's login grammar before it
/// reaches the command line.
///
/// There is deliberately no `hostname` field yet. `gh` supports GitHub
/// Enterprise hosts, but the quota endpoint
/// (`https://api.github.com/copilot_internal/user`) is github.com-only, so
/// accepting a hostname would promise GHES support the fetch cannot keep.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct CopilotAccount {
    /// Stable name used on the CLI (`--account <label>`) and as the cache
    /// subdir (`~/.cache/ai-usagebar/copilot/<label>`).
    pub label: String,
    /// The GitHub login this account signs in as, passed to
    /// `gh auth token --user <user>`.
    pub user: String,
}

impl CopilotConfig {
    /// The GitHub login for `label`, or `None` for the default account.
    /// An unknown label is an error rather than a silent fall back to the
    /// active `gh` account, which would report the wrong account's quota.
    pub fn resolve_user(&self, label: Option<&str>) -> Result<Option<&str>> {
        let Some(label) = label else {
            return Ok(None);
        };
        self.accounts
            .iter()
            .find(|account| account.label == label)
            .map(|account| Some(account.user.as_str()))
            .ok_or_else(|| {
                let known = self
                    .accounts
                    .iter()
                    .map(|account| account.label.as_str())
                    .collect::<Vec<_>>();
                AppError::Other(if known.is_empty() {
                    format!(
                        "copilot: no account {label:?} — [copilot] has no accounts array; \
                         add [[copilot.accounts]] with label and user"
                    )
                } else {
                    format!(
                        "copilot: no account {label:?}; known labels: {}",
                        known.join(", ")
                    )
                })
            })
    }

    pub fn resolve_token(&self, label: Option<&str>) -> Result<String> {
        self.resolve_token_with(
            |name| std::env::var_os(name),
            &crate::copilot::credentials::SystemGhAuthTokenRunner,
            label,
        )
    }

    /// Async report path: environment overrides remain immediate; the `gh`
    /// credential helper has its own deadline and never blocks the reactor.
    pub async fn resolve_token_async(&self, label: Option<&str>) -> Result<String> {
        let user = self.resolve_user(label)?;
        if let Some(value) = std::env::var_os("GITHUB_COPILOT_TOKEN") {
            let token = value.into_string().map_err(|_| {
                AppError::Credentials(
                    "GitHub Copilot: GITHUB_COPILOT_TOKEN is not valid UTF-8.".into(),
                )
            })?;
            if !token.is_empty() {
                if let Some(label) = label {
                    return Err(AppError::Credentials(format!(
                        "GitHub Copilot: GITHUB_COPILOT_TOKEN is set, so it is unclear whether \
                         --account {label:?} should use that token or {user:?}'s `gh` login. \
                         Unset the variable to use named accounts."
                    )));
                }
                return Ok(token);
            }
        }
        crate::copilot::credentials::resolve_async(self.gh_binary.as_deref(), user).await
    }

    fn resolve_token_with(
        &self,
        environment: impl Fn(&str) -> Option<std::ffi::OsString>,
        runner: &impl crate::copilot::credentials::GhAuthTokenRunner,
        label: Option<&str>,
    ) -> Result<String> {
        let user = self.resolve_user(label)?;
        if let Some(value) = environment("GITHUB_COPILOT_TOKEN") {
            let token = value.into_string().map_err(|_| {
                AppError::Credentials(
                    "GitHub Copilot: GITHUB_COPILOT_TOKEN is not valid UTF-8.".into(),
                )
            })?;
            if !token.is_empty() {
                // The override names no account, so pairing it with
                // `--account` would report one account's quota under another
                // one's label. Refuse instead of guessing which was meant.
                if let Some(label) = label {
                    return Err(AppError::Credentials(format!(
                        "GitHub Copilot: GITHUB_COPILOT_TOKEN is set, so it is unclear whether \
                         --account {label:?} should use that token or {user:?}'s `gh` login. \
                         Unset the variable to use named accounts."
                    )));
                }
                return Ok(token);
            }
        }
        crate::copilot::credentials::resolve_with(runner, self.gh_binary.as_deref(), user)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct NousConfig {
    pub enabled: bool,
    /// Which number goes on the bar: the consumed percentage of the monthly
    /// allocation (`percent`, the default) or the credits still usable
    /// (`amount`). See [`DisplayPrefs`].
    pub headline: Headline,
}

impl Default for NousConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            // A plan-usage vendor keeps its percentage; only [nous] can now
            // ask for the credits balance instead.
            headline: Headline::Percent,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct OpenCodeGoConfig {
    pub enabled: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// Override the search list for the official OpenCode CLI's `auth.json`
    /// and OpenCode 2's `opencode.db`
    /// (`$XDG_DATA_HOME/opencode` or `~/.local/share/opencode`), for a
    /// non-standard install. The key is read read-only, never copied.
    pub auth_paths: Option<Vec<PathBuf>>,
}

/// Cline reads the OAuth credential the Cline CLI maintains in
/// `~/.cline/data/settings/providers.json`, so it needs no API key of its own;
/// `api_key`/`api_key_env` exist for a machine without the CLI, where a key
/// from app.cline.bot stands in. `auth_paths` overrides the search list for a
/// non-standard install.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct ClineConfig {
    pub enabled: bool,
    pub auth_paths: Option<Vec<PathBuf>>,
    pub api_key_env: String,
    pub api_key: Option<String>,
}

impl Default for ClineConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            auth_paths: None,
            api_key_env: crate::cline::creds::API_KEY_ENV.to_string(),
            api_key: None,
        }
    }
}

/// Command Code reads the OAuth credential from the official CLI or pi, so it
/// has no API key of its own. `auth_paths` overrides that search list for a
/// non-standard install. It is disabled until explicitly enabled or detected
/// from a local credential.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct CommandCodeConfig {
    pub enabled: bool,
    pub auth_paths: Option<Vec<PathBuf>>,
}

/// Ollama Cloud (`ollama.com/api/balance`). Disabled by default: the local
/// `ollama` daemon is the product most users reach for, and it has no quota
/// route to query. Cloud quota is opt-in, with the key taken from
/// `OLLAMA_API_KEY` (or `api_key` as a fallback for `chmod 600` configs).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct OllamaConfig {
    pub enabled: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// Display label for the plan row. The API itself does not report a plan
    /// name; "pro" is what an Ollama Cloud Pro account shows in the UI.
    pub plan: String,
}

impl Default for OllamaConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key_env: "OLLAMA_API_KEY".to_string(),
            api_key: None,
            plan: "pro".to_string(),
        }
    }
}

/// OrcaRouter (`api.orcarouter.ai/v1/dashboard/billing/*`, one-api
/// compatible). Opt-in like DeepSeek/Kilo: needs an explicit API key.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct OrcaRouterConfig {
    pub enabled: bool,
    /// Extra accounts beyond the default key (#221's array, generalized).
    /// Each account gets a separate aggregate-view entry and cache directory.
    pub accounts: Vec<ApiKeyAccount>,
    /// Whether aggregate views include the default (unnamed) key when named
    /// accounts exist. Ignored when `accounts` is empty so OrcaRouter never
    /// loses its only tab.
    pub show_default_account: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
}

impl Default for OrcaRouterConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            accounts: Vec::new(),
            show_default_account: true,
            api_key_env: "ORCAROUTER_API_KEY".to_string(),
            api_key: None,
        }
    }
}

/// Alibaba Cloud Model Studio (Token Plan) — a local-login vendor, like
/// Grok Bot: the credential is the official `bl` CLI's own console-login file
/// (`~/.bailian/config.json`, read-only; AK/SK refresh is out of scope).
/// No API key exists, so there is no `api_key_env`. The `BAILIAN_CONFIG_DIR`
/// environment variable overrides the directory at runtime; `config_dir`
/// here overrides it in config, and wins.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ModelStudioConfig {
    /// Opt-in (defaults to `false`), like every vendor riding a local CLI's
    /// session.
    pub enabled: bool,
    /// Override for the `bl` CLI's config directory (default `~/.bailian`),
    /// mirroring `[grokbot] secrets_path`.
    pub config_dir: Option<PathBuf>,
}

/// Muse Code subscription quota from the CLI's existing file-based login.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct MuseConfig {
    pub enabled: bool,
    pub credentials_path: Option<PathBuf>,
}

/// One named Devin account.
///
/// ```toml
/// [[devin.accounts]]
/// label = "work"
/// credentials_path = "~/.zapdevin/devin/credentials.toml"
/// ```
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct DevinAccount {
    /// Stable name used on the CLI (`--account <label>`) and as the cache
    /// subdir (`~/.cache/ai-usagebar/devin/<label>`).
    pub label: String,
    /// Devin CLI credentials file for this account.
    pub credentials_path: PathBuf,
}

/// Devin CLI quota — reuses its existing credentials file read-only.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct DevinConfig {
    pub enabled: bool,
    /// Override the CLI credential path; the default is the CLI's documented
    /// `%APPDATA%\devin\credentials.toml` on Windows and
    /// `${XDG_DATA_HOME:-~/.local/share}/devin/credentials.toml` elsewhere.
    pub credentials_path: Option<PathBuf>,
    /// Extra Devin logins, each its own `credentials.toml`.
    #[serde(default)]
    pub accounts: Vec<DevinAccount>,
    /// Whether the default (unnamed) Devin login gets its own tab. Defaults to
    /// `true`. Set `false` once every login is a named account. Ignored when
    /// there are no named accounts, so Devin never loses its only tab.
    pub show_default_account: bool,
}

impl Default for DevinConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            credentials_path: None,
            accounts: Vec::new(),
            show_default_account: true,
        }
    }
}

impl DevinConfig {
    /// The credentials file for `label`, or the default path when `label` is
    /// `None`.
    pub fn resolve_credentials_path(&self, label: Option<&str>) -> Result<PathBuf> {
        let Some(label) = label else {
            return crate::devin::credentials_path(self);
        };
        self.accounts
            .iter()
            .find(|account| account.label == label)
            .map(|account| account.credentials_path.clone())
            .ok_or_else(|| {
                AppError::Credentials(format!(
                    "no Devin account named {label:?}. Add it under \
                     [[devin.accounts]], or drop --account to use the default login."
                ))
            })
    }
}

/// Factory Droid (`droid` CLI) quota — reuses the login the CLI keeps in the
/// Linux Secret Service keyring, read-only. The provider is opt-in and takes
/// no key: it only reads the CLI's documented `~/.factory` store.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct DroidConfig {
    pub enabled: bool,
    /// When the login is about to expire, run `droid doctor --checks auth`
    /// so the CLI renews it itself (at most every 15 minutes). Off by
    /// default — renewal is opt-in; an expired login is left to the user,
    /// who runs `droid` once.
    pub cli_renewal: bool,
    /// The `droid` executable for that renewal; `droid` on `PATH` by default.
    pub cli_path: Option<PathBuf>,
}

impl Default for OpenCodeGoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key_env: "OPENCODE_GO_API_KEY".to_string(),
            api_key: None,
            auth_paths: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct ZaiConfig {
    pub enabled: bool,
    /// Extra accounts beyond the default key (#221's array, generalized).
    /// Each account gets a separate aggregate-view entry and cache directory.
    pub accounts: Vec<ApiKeyAccount>,
    /// Whether aggregate views include the default (unnamed) key when named
    /// accounts exist. Ignored when `accounts` is empty so Z.AI never
    /// loses its only tab.
    pub show_default_account: bool,
    /// Env var name to read the key from (env wins over `api_key`).
    pub api_key_env: String,
    /// Inline key (fallback when the env var is unset). Chmod 600 your
    /// config file if you put a real key here.
    pub api_key: Option<String>,
    /// Optional plan tier label (lite/pro/max) — display-only.
    pub plan_tier: Option<String>,
}

impl Default for ZaiConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            accounts: Vec::new(),
            show_default_account: true,
            api_key_env: "ZAI_API_KEY".to_string(),
            api_key: None,
            plan_tier: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct OpenRouterConfig {
    pub enabled: bool,
    /// Extra OpenRouter accounts beyond the default key. Each account gets a
    /// separate aggregate-view entry and cache directory.
    pub accounts: Vec<ApiKeyAccount>,
    /// Whether aggregate views include the default (unnamed) key when named
    /// accounts exist. Ignored when `accounts` is empty so OpenRouter never
    /// loses its only tab.
    pub show_default_account: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// Env var name for the optional OpenRouter *management* key. Only the
    /// `GET /api/v1/activity` call (recent models) uses it; when it resolves
    /// to nothing, that request is skipped instead of fired at a 401. The
    /// regular inference key is never sent to `/activity`.
    pub management_api_key_env: String,
    /// Which number goes on the bar. OpenRouter states its own denominator —
    /// credits purchased — so it is a quota vendor and defaults to `percent`.
    /// See [`DisplayPrefs`].
    ///
    /// There is deliberately **no** `display_limit` here. A setting that is
    /// accepted and then always ignored is a footgun, and the one case where it
    /// would not be ignored — a free-tier account whose `total_credits` is 0 —
    /// is the case where honouring it would be wrong: the percentage on the bar
    /// comes from `OpenRouterSnapshot::consumed_pct`, which is 0 without
    /// credits, so a tank would name the headline `percent` and then show 0%
    /// for an account with money in it.
    pub headline: Headline,
}

impl Default for OpenRouterConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            accounts: Vec::new(),
            show_default_account: true,
            api_key_env: "OPENROUTER_API_KEY".to_string(),
            api_key: None,
            management_api_key_env: "OPENROUTER_MANAGEMENT_API_KEY".to_string(),
            headline: Headline::Percent,
        }
    }
}

/// One named API-key account — the shape every `[[<vendor>.accounts]]` array
/// shares. OpenRouter shipped it first (#221); the other API-key vendors
/// follow the same array. The default account continues to use the singular
/// `api_key_env` / `api_key` fields under the vendor's own section.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct ApiKeyAccount {
    /// Stable CLI/report label and account-scoped cache subdirectory.
    pub label: String,
    /// Optional environment variable containing this account's key.
    #[serde(default)]
    pub api_key_env: Option<String>,
    /// Inline fallback when the account environment variable is unset.
    #[serde(default)]
    pub api_key: Option<String>,
    /// Optional environment variable containing this account's OpenRouter
    /// management key (unlocks the recent-models activity). Only OpenRouter
    /// consults it.
    #[serde(default)]
    pub management_api_key_env: Option<String>,
    /// Monthly USD spend limit for this account's organization. Only
    /// `[[anthropic_api.accounts]]` consults it: each Console organization has
    /// its own limit, so a named account falls back to the section-wide
    /// `[anthropic_api] monthly_limit` only when it sets none (see
    /// [`Config::anthropic_api_monthly_limit`]).
    #[serde(default)]
    pub monthly_limit: Option<f64>,
}

/// The `[[<slug>.accounts]]` lookup behind every API-key vendor: find a named
/// account or fail loudly instead of falling back to the default key (which
/// would show the wrong account's usage).
fn api_key_account<'a>(
    slug: &str,
    accounts: &'a [ApiKeyAccount],
    label: &str,
) -> Result<&'a ApiKeyAccount> {
    validate_account_label_for(slug, label)?;
    accounts
        .iter()
        .find(|account| account.label == label)
        .ok_or_else(|| {
            let known: Vec<&str> = accounts
                .iter()
                .map(|account| account.label.as_str())
                .collect();
            AppError::Credentials(format!(
                "{slug} account {label:?} not found in [[{slug}.accounts]]; \
                 known labels: {known:?}"
            ))
        })
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct DeepseekConfig {
    pub enabled: bool,
    /// Extra accounts beyond the default key (#221's array, generalized).
    /// Each account gets a separate aggregate-view entry and cache directory.
    pub accounts: Vec<ApiKeyAccount>,
    /// Whether aggregate views include the default (unnamed) key when named
    /// accounts exist. Ignored when `accounts` is empty so DeepSeek never
    /// loses its only tab.
    pub show_default_account: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// Tank size in the currency `/user/balance` reports, so the remaining
    /// balance can be drawn as a meter. See [`DisplayPrefs`].
    pub display_limit: Option<f64>,
    /// Which number goes on the bar. See [`DisplayPrefs`].
    pub headline: Headline,
}

impl Default for DeepseekConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            accounts: Vec::new(),
            show_default_account: true,
            api_key_env: "DEEPSEEK_API_KEY".to_string(),
            api_key: None,
            display_limit: None,
            headline: Headline::Amount,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct DeepInfraConfig {
    pub enabled: bool,
    pub accounts: Vec<ApiKeyAccount>,
    pub show_default_account: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// Optional prepaid tank size in USD for rendering the balance as a meter.
    pub display_limit: Option<f64>,
    pub headline: Headline,
}

impl Default for DeepInfraConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            accounts: Vec::new(),
            show_default_account: true,
            api_key_env: "DEEPINFRA_API_KEY".to_string(),
            api_key: None,
            display_limit: None,
            headline: Headline::Amount,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct KimiConfig {
    pub enabled: bool,
    pub api_key_env: String,
    /// Optional: with no key set, the vendor falls back to the Kimi Code CLI's
    /// own OAuth login, which is what a subscriber already has locally.
    pub api_key: Option<String>,
    /// Override for kimi-code's credential file (default
    /// `~/.kimi-code/credentials/kimi-code.json`), mirroring `[cursor] db_path`
    /// and `[kiro] db_path`. Useful with a relocated `KIMI_CODE_HOME`.
    pub credentials_path: Option<PathBuf>,
    /// `"auto"` follows kimi-code's own install marker (`~/.kimi-code/region`);
    /// `"cn"` pins `api.kimi.com` / `auth.kimi.com`, `"global"` pins
    /// `api.kimi.ai` / `auth.kimi.ai`. A token minted by one deployment means
    /// nothing to the other, so this picks the instance, not a currency.
    pub region: String,
}

impl Default for KimiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key_env: "KIMI_API_KEY".to_string(),
            api_key: None,
            credentials_path: None,
            region: "auto".to_string(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct KiloConfig {
    pub enabled: bool,
    /// Extra accounts beyond the default key (#221's array, generalized).
    /// Each account gets a separate aggregate-view entry and cache directory.
    pub accounts: Vec<ApiKeyAccount>,
    /// Whether aggregate views include the default (unnamed) key when named
    /// accounts exist. Ignored when `accounts` is empty so Kilo never
    /// loses its only tab.
    pub show_default_account: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// Optional Kilo organization id — scopes the balance to a team via the
    /// `x-kilocode-organizationid` header. Omit for the personal balance.
    pub organization_id: Option<String>,
    /// Tank size in USD, so the remaining balance can be drawn as a meter.
    /// See [`DisplayPrefs`].
    pub display_limit: Option<f64>,
    /// Which number goes on the bar. See [`DisplayPrefs`].
    pub headline: Headline,
}

impl Default for KiloConfig {
    fn default() -> Self {
        // Opt-in like DeepSeek: requires an explicit API key, so it defaults to
        // disabled and never affects existing installs.
        Self {
            enabled: false,
            accounts: Vec::new(),
            show_default_account: true,
            api_key_env: "KILO_API_KEY".to_string(),
            api_key: None,
            organization_id: None,
            display_limit: None,
            headline: Headline::Amount,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct NovitaConfig {
    pub enabled: bool,
    /// Extra accounts beyond the default key (#221's array, generalized).
    /// Each account gets a separate aggregate-view entry and cache directory.
    pub accounts: Vec<ApiKeyAccount>,
    /// Whether aggregate views include the default (unnamed) key when named
    /// accounts exist. Ignored when `accounts` is empty so Novita never
    /// loses its only tab.
    pub show_default_account: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// Tank size in USD, so the available balance can be drawn as a meter.
    /// Novita's `credit_limit` is a credit line, not a spend cap, so it is not
    /// a denominator. See [`DisplayPrefs`].
    pub display_limit: Option<f64>,
    /// Which number goes on the bar. See [`DisplayPrefs`].
    pub headline: Headline,
}

impl Default for NovitaConfig {
    fn default() -> Self {
        // Opt-in like DeepSeek/Kilo/Novita: needs an explicit API key.
        Self {
            enabled: false,
            accounts: Vec::new(),
            show_default_account: true,
            api_key_env: "NOVITA_API_KEY".to_string(),
            api_key: None,
            display_limit: None,
            headline: Headline::Amount,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct SyntheticConfig {
    pub enabled: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// Optional plan tier label (go/standard/big) — display-only. The
    /// quotas API carries no tier identifier, so the label is manual.
    pub plan_tier: Option<String>,
}

impl Default for SyntheticConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key_env: "SYNTHETIC_API_KEY".into(),
            api_key: None,
            plan_tier: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct LyceumConfig {
    pub enabled: bool,
    pub accounts: Vec<ApiKeyAccount>,
    pub show_default_account: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
}
impl Default for LyceumConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            accounts: Vec::new(),
            show_default_account: true,
            api_key_env: "LYCEUM_API_KEY".into(),
            api_key: None,
        }
    }
}

/// DeepRelay's monthly plan meters (`GET /v1/billing/subscription`).
///
/// Key-only and opt-in: the key needs the `billing:read` scope, which the
/// dashboard's default key carries.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct DeepRelayConfig {
    pub enabled: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
}
impl Default for DeepRelayConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key_env: "DEEPRELAY_API_KEY".into(),
            api_key: None,
        }
    }
}

/// Experiential Labs wallet and plan usage (`GET /api/v1/credits`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct ExperientialLabsConfig {
    pub enabled: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
}

impl Default for ExperientialLabsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key_env: VendorId::ExperientialLabs.api_key_env().into(),
            api_key: None,
        }
    }
}

/// MartLLM's prepaid wallet (`GET /v1/balance`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct MartLlmConfig {
    pub enabled: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
}

impl Default for MartLlmConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key_env: VendorId::MartLlm.api_key_env().into(),
            api_key: None,
        }
    }
}

/// Venice's balances exposed by the inference-key rate-limits endpoint.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct VeniceConfig {
    pub enabled: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
}

impl Default for VeniceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key_env: VendorId::Venice.api_key_env().into(),
            api_key: None,
        }
    }
}

/// BF16 prepaid balance, tier, and concurrency (`GET /v1/me`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Bf16Config {
    pub enabled: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
}

impl Default for Bf16Config {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key_env: VendorId::Bf16.api_key_env().into(),
            api_key: None,
        }
    }
}

/// OpenKodo's documented plan-usage endpoint.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct OpenKodoConfig {
    pub enabled: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
}

impl Default for OpenKodoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key_env: VendorId::OpenKodo.api_key_env().into(),
            api_key: None,
        }
    }
}

/// Fireworks' account billing-summary endpoint.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct FireworksConfig {
    pub enabled: bool,
    pub account_id: Option<String>,
    pub api_key_env: String,
    pub api_key: Option<String>,
}

impl Default for FireworksConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            account_id: None,
            api_key_env: VendorId::Fireworks.api_key_env().into(),
            api_key: None,
        }
    }
}

/// Mistral's monthly API and Vibe Code budgets (`GET /v1/billing/budget`).
///
/// Key-only and opt-in. The key comes from `MISTRAL_API_KEY` or an inline
/// `api_key`; ai-usagebar never discovers credentials on its own, so the
/// configuring agent (or the user) supplies the key.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct MistralConfig {
    pub enabled: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
}
impl Default for MistralConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key_env: "MISTRAL_API_KEY".into(),
            api_key: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct MinimaxConfig {
    pub enabled: bool,
    /// Extra accounts beyond the default key (#221's array, generalized).
    /// Each account gets a separate aggregate-view entry and cache directory.
    pub accounts: Vec<ApiKeyAccount>,
    /// Whether aggregate views include the default (unnamed) key when named
    /// accounts exist. Ignored when `accounts` is empty so MiniMax never
    /// loses its only tab.
    pub show_default_account: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// `"global"` → api.minimax.io; `"cn"` → api.minimaxi.com. Unlike
    /// Moonshot's, this does not change the unit — MiniMax reports quota as a
    /// percentage either way. It picks the *instance*: a key issued for one
    /// host is rejected by the other (`status_code 2049`), so pointing this at
    /// the wrong region reads as an invalid key rather than an empty plan.
    pub region: String,
}

impl Default for MinimaxConfig {
    fn default() -> Self {
        // Opt-in like the other API-key vendors: needs an explicit key.
        Self {
            enabled: false,
            accounts: Vec::new(),
            show_default_account: true,
            api_key_env: "MINIMAX_API_KEY".to_string(),
            api_key: None,
            region: "global".to_string(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct MoonshotConfig {
    pub enabled: bool,
    /// Extra accounts beyond the default key (#221's array, generalized).
    /// Each account gets a separate aggregate-view entry and cache directory.
    pub accounts: Vec<ApiKeyAccount>,
    /// Whether aggregate views include the default (unnamed) key when named
    /// accounts exist. Ignored when `accounts` is empty so Moonshot never
    /// loses its only tab.
    pub show_default_account: bool,
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// `"global"` → api.moonshot.ai (USD); `"cn"` → api.moonshot.cn (CNY).
    pub region: String,
    /// Tank size in the currency the chosen region reports — USD for `global`,
    /// CNY for `cn`. See [`DisplayPrefs`].
    pub display_limit: Option<f64>,
    /// Which number goes on the bar. See [`DisplayPrefs`].
    pub headline: Headline,
}

impl Default for MoonshotConfig {
    fn default() -> Self {
        // Opt-in like DeepSeek/Kilo/Novita: needs an explicit API key.
        Self {
            enabled: false,
            accounts: Vec::new(),
            show_default_account: true,
            api_key_env: "MOONSHOT_API_KEY".to_string(),
            api_key: None,
            region: "global".to_string(),
            display_limit: None,
            headline: Headline::Amount,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct GrokConfig {
    pub enabled: bool,
    /// Extra accounts beyond the default key (#221's array, generalized).
    /// Each account gets a separate aggregate-view entry and cache directory.
    pub accounts: Vec<ApiKeyAccount>,
    /// Whether aggregate views include the default (unnamed) key when named
    /// accounts exist. Ignored when `accounts` is empty so Grok never
    /// loses its only tab.
    pub show_default_account: bool,
    /// Env var for the xAI **Management** key (distinct from the inference key).
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// Optional team id. When absent, it's auto-resolved from the management
    /// key via `/auth/management-keys/validation`.
    pub team_id: Option<String>,
    /// Tank size in USD for the prepaid credit balance. See [`DisplayPrefs`].
    pub display_limit: Option<f64>,
    /// Which number goes on the bar. See [`DisplayPrefs`].
    pub headline: Headline,
}

impl Default for GrokConfig {
    fn default() -> Self {
        // Opt-in: needs a management key (and, for prepaid, a team).
        Self {
            enabled: false,
            accounts: Vec::new(),
            show_default_account: true,
            api_key_env: "XAI_MANAGEMENT_KEY".to_string(),
            api_key: None,
            team_id: None,
            display_limit: None,
            headline: Headline::Amount,
        }
    }
}

/// SuperGrok subscription auth — no API key of its own. Billing and banked
/// resets use the `key` already in Grok Build's `auth.json` (read-only).
/// Login, issuer, proxy, and token rotation stay inside Grok Build.
///
/// Opt-in like Cursor/Kiro (`enabled` defaults to `false`): it requires a
/// separate official executable and signed-in session, so it stays off until
/// the user explicitly turns it on.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct SuperGrokConfig {
    pub enabled: bool,
    /// Trusted official Grok Build executable. Defaults to its canonical
    /// `$GROK_HOME/bin/grok` (or `~/.grok/bin/grok`) installation path instead
    /// of searching PATH, where unrelated programs can share the name.
    pub grok_binary: PathBuf,
    /// Opaque auth/config files used only to fingerprint the active cache
    /// scope. Their contents are never parsed or copied to the cache.
    pub auth_path: Option<PathBuf>,
    pub config_path: Option<PathBuf>,
}

impl Default for SuperGrokConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            grok_binary: default_grok_binary(),
            auth_path: None,
            config_path: None,
        }
    }
}

/// Grok Bot — the desktop app's weekly included-usage pool, from its own
/// Connect-RPC dashboard call. Distinct from `[grok]` (Management API prepaid
/// dollars) and `[supergrok]` (Grok Build subscription). No API key: the
/// credential is the app's own session in `sand-secrets.json` (read-only).
/// Supported on Linux, macOS and Windows.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct GrokbotConfig {
    /// Opt-in (defaults to `false`), like every vendor riding a local app's
    /// session.
    pub enabled: bool,
    /// Override for the app's credential file (default
    /// `~/.config/Grok Bot/sand-secrets.json` on Linux,
    /// `~/Library/Application Support/Grok Bot/sand-secrets.json` on macOS,
    /// `%APPDATA%\Grok Bot\sand-secrets.json` on Windows). On Windows,
    /// `Local State` must be in the same directory.
    pub secrets_path: Option<PathBuf>,
}

pub(crate) fn default_grok_binary() -> PathBuf {
    let executable = if cfg!(windows) { "grok.exe" } else { "grok" };
    let grok_home = std::env::var_os("GROK_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| crate::cache::home_dir().ok().map(|home| home.join(".grok")));
    grok_home
        .map(|home| home.join("bin").join(executable))
        .unwrap_or_else(|| PathBuf::from(executable))
}

/// Antigravity reads its quota from a usable local Antigravity product. When no
/// product is up — or `agy` requires the CSRF token it does not publish — it
/// falls back to the Google session Antigravity saved in the OS keyring and
/// talks to Cloud Code directly. Renewing that session needs Antigravity's
/// OAuth client id and secret, which are not shipped in source: set them here
/// (they are public installed-app credentials) or the fallback only lasts as
/// long as the saved access token does.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AntigravityConfig {
    pub enabled: bool,
    /// Exact `agy` executable to run for quota and saved-session renewal.
    /// Unset preserves discovery on `PATH` and in `~/.local/bin`.
    pub agy_binary: Option<PathBuf>,
    /// OAuth client id used to refresh the keyring session.
    pub oauth_client_id: Option<String>,
    /// OAuth client secret paired with `oauth_client_id`. An
    /// installed-app secret is not confidential by Google's definition, but
    /// it is still treated as an inline credential for file-permission purposes.
    pub oauth_client_secret: Option<String>,
    /// Probe the Antigravity IDE's own language server as a quota source
    /// (default true). Set false when the IDE is installed but its sign-in is
    /// managed separately: a signed-out IDE language server answers 401/403,
    /// which outranks and masks a working `agy` session (#405).
    pub ide_language_server: bool,
    /// Fall back to Google's Cloud Code API using the saved OAuth session
    /// (default false). Disabled by default so ai-usagebar only uses
    /// local/official sources (status line, loopback `language_server` RPC,
    /// and the `agy` quota command), never sending direct requests to
    /// `cloudcode-pa.googleapis.com` or refreshing Google OAuth tokens unless
    /// explicitly opted in.
    pub oauth_fallback: bool,
}

impl Default for AntigravityConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            agy_binary: None,
            oauth_client_id: None,
            oauth_client_secret: None,
            ide_language_server: true,
            oauth_fallback: false,
        }
    }
}

/// Cursor reads its quota through a session token the Cursor IDE already
/// wrote to its local `state.vscdb` — no API key, but (unlike Antigravity)
/// there is a real on-disk path that can need overriding (e.g. a portable or
/// non-default Cursor install), mirroring `openai.codex_auth_path`.
///
/// Opt-in like DeepSeek/Kilo/etc (`enabled` defaults to `false`, matching
/// `bool::default()`): reads an undocumented endpoint via a session token
/// scraped from a local IDE file, so it stays off until the user explicitly
/// turns it on.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct CursorConfig {
    pub enabled: bool,
    /// Override Cursor's local state database path (defaults to the
    /// platform-standard `.../User/globalStorage/state.vscdb` — see
    /// `cursor::db::default_db_path`).
    pub db_path: Option<PathBuf>,
    /// Override the headless `cursor-agent` CLI's own login file (defaults to
    /// `.../cursor/auth.json` — see `cursor::db::default_agent_auth_path`).
    /// Used as a fallback when `db_path` doesn't exist, so a text-only
    /// machine that never runs the desktop IDE still gets usage.
    pub agent_auth_path: Option<PathBuf>,
}

/// Kiro CLI reads its quota through the AWS SSO OIDC or social-login session
/// kiro-cli already wrote to its own local `data.sqlite3` — no API key, but
/// (like Cursor) a real on-disk path that can need overriding.
///
/// Opt-in like Cursor/DeepSeek/Kilo/etc (`enabled` defaults to `false`):
/// calls a reverse-engineered CodeWhisperer endpoint via a session token
/// scraped from a local CLI database, so it stays off until the user
/// explicitly turns it on.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct KiroConfig {
    pub enabled: bool,
    /// Override kiro-cli's local database path (defaults to the
    /// platform-standard `.../kiro-cli/data.sqlite3` — see
    /// `kiro::db::default_db_path`).
    pub db_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AnthropicApiConfig {
    pub enabled: bool,
    /// Extra Console organizations beyond the default key. An Admin key
    /// belongs to exactly one organization, so a second organization needs a
    /// second key. Each account gets its own tab, report entry
    /// (`anthropic_api@<label>`) and cache directory; the fetch's
    /// organization fingerprint keeps one account's cache from answering for
    /// another.
    pub accounts: Vec<ApiKeyAccount>,
    /// Whether aggregate views include the default (unnamed) key when named
    /// accounts exist. Ignored when `accounts` is empty so the section never
    /// loses its only tab.
    pub show_default_account: bool,
    /// Env var for a Console key authorized to read organization cost reports.
    /// This is separate from the Claude Code OAuth login.
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// Monthly USD spend limit, used only for the spend-vs-limit % display. The
    /// API exposes neither this limit nor the remaining prepaid balance.
    pub monthly_limit: Option<f64>,
}

impl Default for AnthropicApiConfig {
    fn default() -> Self {
        // Opt-in: needs an explicit organization report credential.
        Self {
            enabled: false,
            accounts: Vec::new(),
            show_default_account: true,
            api_key_env: "ANTHROPIC_ADMIN_KEY".to_string(),
            api_key: None,
            monthly_limit: None,
        }
    }
}

/// A user-defined HTTP provider: one GET with a static token, projected onto
/// the shared report shape through RFC 6901 JSON Pointers.
///
/// Everything a built-in vendor hard-codes is a field here, which is why this
/// type validates so much more than the others: a typo in `[deepseek]` hits a
/// fixed endpoint and fails loudly, while a typo here quietly sends the user's
/// key to the wrong host. The `id` doubles as the cache directory name and the
/// `--vendor` selector, so it is held to the character class of the built-in
/// slugs.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, remote = "Self")]
pub struct CustomProviderConfig {
    /// `[a-z0-9][a-z0-9_-]{0,31}`; unique, and never a built-in vendor's slug.
    pub id: String,
    /// Display name, 1 to 48 characters. Defaults to `id`.
    pub name: String,
    /// Exactly three lowercase ASCII letters, unique across built-in vendors
    /// and other custom providers — it is the `{vendor_short}` bar tag.
    pub short_name: String,
    /// A built-in vendor slug whose mark supporting frontends may use.
    /// `None` preserves the custom provider's `short_name` tag.
    pub brand: Option<String>,
    /// Optional service group slug (`[a-z0-9][a-z0-9_-]{0,31}`). Must be set
    /// together with `account` so participating entries share one category with
    /// account tabs (`custom:<group>@<account>`) while keeping their own `id`,
    /// endpoint, credentials, and cache directory.
    pub group: Option<String>,
    /// Optional account label paired with `group`.
    pub account: Option<String>,
    pub enabled: bool,
    /// `https://` unless `allow_http`; never carries `user:pass@`.
    pub url: String,
    pub allow_http: bool,
    /// Env var read first; `""` means the inline `api_key` is the only source.
    pub api_key_env: String,
    pub api_key: Option<String>,
    /// The header that carries the key.
    pub auth_header: String,
    /// Sent as `"<scheme> <key>"`; `""` sends the bare key.
    pub auth_scheme: String,
    /// Extra non-secret headers.
    pub headers: BTreeMap<String, String>,
    /// Literal plan label.
    pub plan: Option<String>,
    /// Pointer to the plan label in the response; wins over `plan`.
    pub plan_path: Option<String>,
    /// Must be within `10..=3600`.
    pub cache_ttl_secs: u64,
    pub metrics: Vec<CustomMetricSpec>,
    pub texts: Vec<CustomTextSpec>,
}

impl Default for CustomProviderConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            short_name: String::new(),
            brand: None,
            group: None,
            account: None,
            enabled: false,
            url: String::new(),
            allow_http: false,
            api_key_env: String::new(),
            api_key: None,
            auth_header: "Authorization".to_string(),
            auth_scheme: "Bearer".to_string(),
            headers: BTreeMap::new(),
            plan: None,
            plan_path: None,
            cache_ttl_secs: 60,
            metrics: Vec::new(),
            texts: Vec::new(),
        }
    }
}

/// `name` defaults to `id`, which a per-field serde default cannot express (a
/// default sees no sibling field). The derive is routed through
/// `remote = "Self"` so the fill-in happens here, on every parse path, rather
/// than only in `Config::load_from`.
impl<'de> Deserialize<'de> for CustomProviderConfig {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        let mut this = Self::deserialize(deserializer)?;
        if this.name.is_empty() {
            this.name = this.id.clone();
        }
        Ok(this)
    }
}

impl Serialize for CustomProviderConfig {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        Self::serialize(self, serializer)
    }
}

/// One percentage row. Either `percent` alone, or `used` and `limit`
/// together — never a mix, so a row cannot show a percentage from one field
/// and a footnote from another.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct CustomMetricSpec {
    pub label: String,
    pub used: Option<String>,
    pub limit: Option<String>,
    pub percent: Option<String>,
    /// Pointer to an RFC 3339 string or a Unix epoch (seconds or milliseconds).
    pub resets_at: Option<String>,
    /// Window length for pacing, at least 60.
    pub window_secs: Option<u64>,
    /// Three-letter uppercase currency code used to format `used` and `limit` as money.
    pub currency: Option<String>,
}

/// One free-text row: a string, number, or boolean at `value`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct CustomTextSpec {
    pub label: String,
    pub value: String,
    /// Three-letter uppercase currency code used to format numeric values as money.
    pub currency: Option<String>,
}

/// The optional `scale` of every `[[custom]]` row, keyed by provider `id`.
///
/// `scale` is written on the row in `config.toml`, but it is not a field of
/// [`CustomMetricSpec`] or [`CustomTextSpec`]: the app reads it alongside those
/// public types without changing their struct literals or `Eq` impls.
#[derive(Clone, Default)]
pub(crate) struct CustomScales {
    by_provider: BTreeMap<String, CustomRowScales>,
}

/// The `scale` factors of one provider's rows, keyed by row label (labels are
/// unique within `metrics` and within `texts`). Empty when no row sets one.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct CustomRowScales {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    metrics: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    texts: BTreeMap<String, f64>,
}

static NO_SCALES: CustomRowScales = CustomRowScales {
    metrics: BTreeMap::new(),
    texts: BTreeMap::new(),
};

impl CustomScales {
    fn from_fields(custom: Vec<CustomRuntimeFields>) -> Result<Self> {
        fn scaled(
            section: &str,
            kind: &str,
            rows: Vec<CustomRuntimeRow>,
        ) -> Result<BTreeMap<String, f64>> {
            rows.into_iter()
                .filter_map(|row| Some((row.label, row.scale?)))
                .map(|(label, scale)| {
                    validate_scale(section, &format!("{kind} {label:?}"), scale)?;
                    Ok((label, scale))
                })
                .collect()
        }

        let mut by_provider = BTreeMap::new();
        for provider in custom {
            let section = format!("[[custom]] id = {:?}", provider.id);
            let rows = CustomRowScales {
                metrics: scaled(&section, "metric", provider.metrics)?,
                texts: scaled(&section, "text", provider.texts)?,
            };
            if !rows.is_empty() {
                by_provider.insert(provider.id, rows);
            }
        }
        Ok(Self { by_provider })
    }

    /// The scales of the provider with this `id`; empty when it has none.
    pub(crate) fn for_provider(&self, id: &str) -> &CustomRowScales {
        self.by_provider.get(id).unwrap_or(&NO_SCALES)
    }

    /// Sets the `scale` of the metric labelled `label` on provider `id`.
    #[cfg(test)]
    pub(crate) fn set_metric(&mut self, id: &str, label: &str, scale: f64) {
        let rows = self.by_provider.entry(id.to_string()).or_default();
        rows.metrics.insert(label.to_string(), scale);
    }

    /// Sets the `scale` of the text row labelled `label` on provider `id`.
    #[cfg(test)]
    pub(crate) fn set_text(&mut self, id: &str, label: &str, scale: f64) {
        let rows = self.by_provider.entry(id.to_string()).or_default();
        rows.texts.insert(label.to_string(), scale);
    }
}

impl CustomRowScales {
    pub(crate) fn metric(&self, label: &str) -> Option<f64> {
        self.metrics.get(label).copied()
    }

    pub(crate) fn text(&self, label: &str) -> Option<f64> {
        self.texts.get(label).copied()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.metrics.is_empty() && self.texts.is_empty()
    }
}

/// Optional `fetched_at_path` and `stale_after_secs` rules for `[[custom]]`
/// providers, loaded from `config.toml` alongside the public config without
/// modifying `CustomProviderConfig` struct literals or trait impls.
#[derive(Clone, Default)]
pub(crate) struct CustomFreshness {
    by_provider: BTreeMap<String, CustomProviderFreshness>,
}

/// One custom provider's reported-freshness rule. Empty when neither key is set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct CustomProviderFreshness {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fetched_at_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) stale_after_secs: Option<u64>,
}

static NO_FRESHNESS: CustomProviderFreshness = CustomProviderFreshness {
    fetched_at_path: None,
    stale_after_secs: None,
};

impl CustomFreshness {
    fn from_fields(custom: &[CustomRuntimeFields]) -> Result<Self> {
        let mut by_provider = BTreeMap::new();
        for provider in custom {
            let section = format!("[[custom]] id = {:?}", provider.id);
            let bad = |msg: String| AppError::Other(format!("config.toml: {section}: {msg}"));
            if let Some(pointer) = &provider.fetched_at_path {
                validate_pointer(&section, "fetched_at_path", pointer)?;
            }
            if let Some(secs) = provider.stale_after_secs {
                if provider.fetched_at_path.is_none() {
                    return Err(bad("stale_after_secs requires fetched_at_path".to_string()));
                }
                if secs < 10 {
                    return Err(bad(format!(
                        "stale_after_secs must be at least 10, got {secs}"
                    )));
                }
            }
            let rule = CustomProviderFreshness {
                fetched_at_path: provider.fetched_at_path.clone(),
                stale_after_secs: provider.stale_after_secs,
            };
            if !rule.is_empty() {
                by_provider.insert(provider.id.clone(), rule);
            }
        }
        Ok(Self { by_provider })
    }

    pub(crate) fn for_provider(&self, id: &str) -> &CustomProviderFreshness {
        self.by_provider.get(id).unwrap_or(&NO_FRESHNESS)
    }
}

impl CustomProviderFreshness {
    pub(crate) fn is_empty(&self) -> bool {
        self.fetched_at_path.is_none() && self.stale_after_secs.is_none()
    }
}

impl CustomProviderConfig {
    /// The TOML locator for error messages: `[[custom]] id = "mytool"`.
    pub fn section_label(&self) -> String {
        format!("[[custom]] id = {:?}", self.id)
    }

    /// Stable report id: `custom:<group>@<account>` when grouped, otherwise
    /// `custom:<id>`. Cache directories and `--vendor` lookup still key on `id`.
    pub fn report_id(&self) -> String {
        match (self.group.as_deref(), self.account.as_deref()) {
            (Some(group), Some(account)) => format!("custom:{group}@{account}"),
            _ => format!("custom:{}", self.id),
        }
    }

    /// Env var (when `api_key_env` is set) → inline `api_key` → a
    /// `Credentials` error that names the section and never the key.
    pub fn resolve_api_key(&self) -> Result<String> {
        if let Some(key) = optional_api_key(&self.api_key_env, self.api_key.as_deref()) {
            return Ok(key);
        }
        let advice = if self.api_key_env.is_empty() {
            "set `api_key`, or name an environment variable in `api_key_env`".to_string()
        } else {
            format!("export {} or set `api_key`", self.api_key_env)
        };
        Err(AppError::Credentials(format!(
            "custom {}: no API key. Either {advice} under {} in {}.",
            self.id,
            self.section_label(),
            config_path_hint()
        )))
    }

    pub fn cache_ttl(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.cache_ttl_secs)
    }

    /// Every rule that serde cannot express, each naming the section. Runs
    /// for disabled entries too: a broken entry is a broken config, and the
    /// day it is enabled is the wrong day to find out.
    fn validate(&self, index: usize) -> Result<()> {
        if !is_valid_custom_id(&self.id) {
            return Err(AppError::Other(format!(
                "[[custom]] entry #{}: id {:?} must match [a-z0-9][a-z0-9_-]{{0,31}}",
                index + 1,
                self.id
            )));
        }
        let section = self.section_label();
        let bad = |msg: String| AppError::Other(format!("{section}: {msg}"));

        if VendorId::all().iter().any(|v| v.slug() == self.id) {
            return Err(bad(format!("id {:?} is a built-in vendor", self.id)));
        }
        let name_len = self.name.chars().count();
        if name_len == 0 || name_len > 48 || self.name.chars().any(char::is_control) {
            return Err(bad(
                "name must be 1 to 48 characters without control characters".into(),
            ));
        }
        if self.short_name.len() != 3 || !self.short_name.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err(bad(format!(
                "short_name {:?} must be exactly 3 lowercase ASCII letters",
                self.short_name
            )));
        }
        if let Some(brand) = &self.brand
            && !VendorId::all().iter().any(|v| v.slug() == brand)
        {
            return Err(bad(format!(
                "brand {brand:?} must name a built-in vendor (it borrows that \
                 vendor's mark); leave it unset to keep the short_name tag"
            )));
        }
        match (self.group.as_deref(), self.account.as_deref()) {
            (None, None) => {}
            (Some(_), None) | (None, Some(_)) => {
                return Err(bad(
                    "`group` and `account` must be set together on a [[custom]] entry".into(),
                ));
            }
            (Some(group), Some(account)) => {
                if !is_valid_custom_id(group) {
                    return Err(bad(format!(
                        "group {group:?} must match [a-z0-9][a-z0-9_-]{{0,31}}"
                    )));
                }
                if account.contains('@') {
                    return Err(bad(format!("account {account:?} must not contain '@'")));
                }
                validate_account_label_for(&section, account)?;
            }
        }
        let url = reqwest::Url::parse(&self.url)
            .map_err(|_| bad(format!("url {:?} is not a valid URL", self.url)))?;
        match url.scheme() {
            "https" => {}
            "http" if self.allow_http => {}
            "http" => {
                return Err(bad(
                    "url must use https:// (set allow_http = true to permit http://)".into(),
                ));
            }
            other => return Err(bad(format!("url scheme {other:?} is not http or https"))),
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(bad("url must not carry credentials (user:pass@)".into()));
        }
        if url.host_str().is_none() {
            return Err(bad("url has no host".into()));
        }
        if !self.api_key_env.is_empty() && !is_valid_env_var_name(&self.api_key_env) {
            // The value is not repeated: one that is not a variable name is
            // most likely a key pasted into the wrong field, and a config
            // error reaches every frontend.
            return Err(bad(
                "api_key_env is not a valid environment variable name".into()
            ));
        }
        validate_header_name(&section, "auth_header", &self.auth_header)?;
        if reqwest::header::HeaderValue::from_str(&format!("{} k", self.auth_scheme)).is_err() {
            return Err(bad(
                "auth_scheme contains characters that are not valid in an HTTP header".into(),
            ));
        }
        for (name, value) in &self.headers {
            validate_header_name(&section, "headers", name)?;
            if name.eq_ignore_ascii_case(&self.auth_header) {
                return Err(bad(format!(
                    "headers must not repeat auth_header {:?}",
                    self.auth_header
                )));
            }
            if reqwest::header::HeaderValue::from_str(value).is_err() {
                return Err(bad(format!(
                    "header {name:?} has a value that is not valid in an HTTP header"
                )));
            }
        }
        if let Some(plan) = &self.plan {
            validate_custom_label(&section, "plan", plan)?;
        }
        if let Some(pointer) = &self.plan_path {
            validate_pointer(&section, "plan_path", pointer)?;
        }
        if !(10..=3600).contains(&self.cache_ttl_secs) {
            return Err(bad(format!(
                "cache_ttl_secs must be between 10 and 3600, got {}",
                self.cache_ttl_secs
            )));
        }
        if self.metrics.is_empty() && self.texts.is_empty() {
            return Err(bad(
                "needs at least one [[custom.metrics]] or [[custom.texts]] entry".into(),
            ));
        }
        let mut metric_labels = HashSet::new();
        for metric in &self.metrics {
            validate_custom_label(&section, "metric label", &metric.label)?;
            if !metric_labels.insert(metric.label.as_str()) {
                return Err(bad(format!("duplicate metric label {:?}", metric.label)));
            }
            let pair = (metric.used.is_some(), metric.limit.is_some());
            let well_formed = if metric.percent.is_some() {
                pair == (false, false)
            } else {
                pair == (true, true)
            };
            if !well_formed {
                return Err(bad(format!(
                    "metric {:?} must set `percent`, or both `used` and `limit` (not a mix)",
                    metric.label
                )));
            }
            if metric.currency.is_some() && metric.percent.is_some() {
                return Err(bad(format!(
                    "metric {:?} cannot combine `currency` with `percent`",
                    metric.label
                )));
            }
            if let Some(currency) = &metric.currency {
                validate_currency(&section, &format!("metric {:?}", metric.label), currency)?;
            }
            for (field, pointer) in [
                ("used", &metric.used),
                ("limit", &metric.limit),
                ("percent", &metric.percent),
                ("resets_at", &metric.resets_at),
            ] {
                if let Some(pointer) = pointer {
                    validate_pointer(&section, field, pointer)?;
                }
            }
            if let Some(secs) = metric.window_secs
                && secs < 60
            {
                return Err(bad(format!(
                    "metric {:?} window_secs must be at least 60, got {secs}",
                    metric.label
                )));
            }
        }
        let mut text_labels = HashSet::new();
        for text in &self.texts {
            validate_custom_label(&section, "text label", &text.label)?;
            if !text_labels.insert(text.label.as_str()) {
                return Err(bad(format!("duplicate text label {:?}", text.label)));
            }
            validate_pointer(&section, "value", &text.value)?;
            if let Some(currency) = &text.currency {
                validate_currency(&section, &format!("text {:?}", text.label), currency)?;
            }
        }
        Ok(())
    }
}

fn is_valid_custom_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    let Some(&first) = bytes.first() else {
        return false;
    };
    bytes.len() <= 32
        && (first.is_ascii_lowercase() || first.is_ascii_digit())
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

fn validate_pointer(section: &str, field: &str, pointer: &str) -> Result<()> {
    if !pointer.starts_with('/') || pointer.chars().any(char::is_control) {
        return Err(AppError::Other(format!(
            "{section}: {field} {pointer:?} must be an RFC 6901 JSON Pointer starting with '/'"
        )));
    }
    Ok(())
}

fn validate_custom_label(section: &str, field: &str, label: &str) -> Result<()> {
    let len = label.chars().count();
    if len == 0 || len > 64 || label.chars().any(char::is_control) {
        return Err(AppError::Other(format!(
            "{section}: {field} {label:?} must be 1 to 64 characters without control characters"
        )));
    }
    Ok(())
}

fn validate_currency(section: &str, context: &str, currency: &str) -> Result<()> {
    if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(AppError::Other(format!(
            "{section}: {context} currency {currency:?} must be a 3-letter uppercase code (e.g. \"USD\")"
        )));
    }
    Ok(())
}

fn validate_scale(section: &str, context: &str, scale: f64) -> Result<()> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(AppError::Other(format!(
            "{section}: {context} scale must be a positive, finite number, got {scale}"
        )));
    }
    Ok(())
}

fn validate_header_name(section: &str, field: &str, name: &str) -> Result<()> {
    if name.is_empty() || reqwest::header::HeaderName::from_bytes(name.as_bytes()).is_err() {
        return Err(AppError::Other(format!(
            "{section}: {field} {name:?} is not a valid HTTP header name"
        )));
    }
    Ok(())
}

/// Resolve an API key for a vendor: a valid env-var name wins, then inline
/// config, then a clear error naming both fields. Used by every API-key vendor.
pub fn resolve_api_key(
    vendor_label: &str,
    env_var_name: &str,
    inline: Option<&str>,
) -> crate::error::Result<String> {
    let section = match vendor_label {
        "OpenCode Go" => "[opencode-go]".to_string(),
        _ => format!("[{}]", vendor_label.to_lowercase()),
    };
    resolve_api_key_in_section(vendor_label, &section, env_var_name, inline)
}

/// The env-then-inline lookup without the "or fail" ending, for vendors where
/// an absent API key is a legitimate state rather than an error — Kimi accepts
/// a Kimi Code CLI subscription login instead.
pub fn optional_api_key(env_var_name: &str, inline: Option<&str>) -> Option<String> {
    optional_api_key_with(env_var_name, inline, |name| std::env::var(name).ok())
}

fn optional_api_key_with(
    env_var_name: &str,
    inline: Option<&str>,
    environment: impl FnOnce(&str) -> Option<String>,
) -> Option<String> {
    if is_valid_env_var_name(env_var_name)
        && let Some(v) = environment(env_var_name)
        && !v.is_empty()
    {
        return Some(v);
    }
    inline.filter(|v| !v.is_empty()).map(str::to_string)
}

fn resolve_api_key_in_section(
    vendor_label: &str,
    section: &str,
    env_var_name: &str,
    inline: Option<&str>,
) -> crate::error::Result<String> {
    if let Some(key) = optional_api_key(env_var_name, inline) {
        return Ok(key);
    }
    let valid_env_name = is_valid_env_var_name(env_var_name);
    let advice = if valid_env_name {
        "set an API key in a valid environment variable or set `api_key`"
    } else {
        "fix the invalid `api_key_env` with a valid environment variable name or set `api_key`"
    };
    Err(crate::error::AppError::Credentials(format!(
        "{vendor_label}: no API key. Either {advice} under {section} in {}.",
        config_path_hint()
    )))
}

pub(crate) fn is_valid_env_var_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Application settings loaded together with the library's public config.
/// File-only preferences can evolve without changing existing struct literals.
#[derive(Clone, Default)]
pub struct RuntimeConfig {
    config: Config,
    pub(crate) preferences: RuntimePreferences,
}

#[derive(Clone, Default)]
pub(crate) struct RuntimePreferences {
    pub(crate) deepseek_currency: Option<crate::deepseek::types::CurrencyPreference>,
    pub(crate) custom_scales: CustomScales,
    pub(crate) custom_freshness: CustomFreshness,
}

impl std::ops::Deref for RuntimeConfig {
    type Target = Config;

    fn deref(&self) -> &Config {
        &self.config
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RuntimeConfigFields {
    deepseek: DeepseekRuntimeFields,
    custom: Vec<CustomRuntimeFields>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct DeepseekRuntimeFields {
    currency: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CustomRuntimeFields {
    id: String,
    fetched_at_path: Option<String>,
    stale_after_secs: Option<u64>,
    metrics: Vec<CustomRuntimeRow>,
    texts: Vec<CustomRuntimeRow>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CustomRuntimeRow {
    label: String,
    scale: Option<f64>,
}

fn parse_config_toml<T: serde::de::DeserializeOwned>(input: &str) -> Result<T> {
    toml::from_str(input).map_err(|mut error| {
        let span = error.span();
        // Retain the field path and position without quoting source lines.
        error.set_input(None);
        let summary = toml_error_summary(input, span, &error.to_string());
        AppError::Other(format!("config.toml: {summary}"))
    })
}

impl RuntimeConfig {
    /// Load the resolved config file or use defaults when it is absent.
    pub fn load() -> Result<Self> {
        let Some(path) = resolved_path() else {
            return Ok(Self::default());
        };
        Self::load_from(&path)
    }

    /// Read the public config and application preferences from one file snapshot.
    pub fn load_from(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(s) => {
                let mut config: Config = parse_config_toml(&s)?;
                let fields: RuntimeConfigFields = parse_config_toml(&s)?;
                let deepseek_currency = fields
                    .deepseek
                    .currency
                    .as_deref()
                    .map(crate::deepseek::types::CurrencyPreference::from_config_value)
                    .transpose()?;
                // `~` is shell syntax, not path syntax: `PathBuf` keeps it
                // literally, so a documented `credentials_path = "~/..."`
                // silently pointed at a directory named `~`.
                config.expand_paths();
                config.validate()?;
                let custom_freshness = CustomFreshness::from_fields(&fields.custom)?;
                let custom_scales = CustomScales::from_fields(fields.custom)?;
                #[cfg(unix)]
                config.protect_inline_secrets(path)?;
                // A custom provider's token variable is as secret as any
                // built-in one; subprocesses (`gh`, `grok`, `claude`) must
                // not inherit it. Nor a named account's, or a renamed one.
                crate::vendor::register_secret_env_vars(&config.custom_secret_env_vars());
                crate::vendor::register_secret_env_vars(&config.provider_secret_env_vars());
                Ok(Self {
                    config,
                    preferences: RuntimePreferences {
                        deepseek_currency,
                        custom_scales,
                        custom_freshness,
                    },
                })
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(AppError::io_at(path, e)),
        }
    }
}

impl Config {
    /// Load the resolved config file or use defaults when it is absent.
    pub fn load() -> Result<Self> {
        RuntimeConfig::load().map(|loaded| loaded.config)
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        RuntimeConfig::load_from(path).map(|loaded| loaded.config)
    }

    fn expand_paths(&mut self) {
        expand_tilde_opt(&mut self.context.projects_path);
        expand_tilde_opt(&mut self.anthropic.credentials_path);
        expand_tilde_opt(&mut self.anthropic.accounts_dir);
        expand_tilde_opt(&mut self.anthropic.desktop_profiles_dir);
        expand_tilde_opt(&mut self.anthropic.desktop_prepare_binary);
        expand_tilde_opt(&mut self.openai.codex_auth_path);
        expand_tilde_opt(&mut self.antigravity.agy_binary);
        expand_tilde_opt(&mut self.cursor.db_path);
        expand_tilde_opt(&mut self.cursor.agent_auth_path);
        expand_tilde_opt(&mut self.kiro.db_path);
        expand_tilde_opt(&mut self.kimi.credentials_path);
        expand_tilde_opt(&mut self.grokbot.secrets_path);
        expand_tilde_opt(&mut self.modelstudio.config_dir);
        expand_tilde_opt(&mut self.devin.credentials_path);
        expand_tilde_opt(&mut self.muse.credentials_path);
        self.supergrok.grok_binary = expand_tilde(&self.supergrok.grok_binary);
        expand_tilde_opt(&mut self.supergrok.auth_path);
        expand_tilde_opt(&mut self.supergrok.config_path);
        expand_tilde_opt(&mut self.copilot.gh_binary);
        expand_tilde_opt(&mut self.tray.hyprctl_binary);
        if let Some(paths) = &mut self.cline.auth_paths {
            for path in paths {
                *path = expand_tilde(path);
            }
        }
        for account in &mut self.anthropic.accounts {
            account.credentials_path = expand_tilde(&account.credentials_path);
        }
        for account in &mut self.openai.accounts {
            account.codex_auth_path = expand_tilde(&account.codex_auth_path);
        }
        for account in &mut self.devin.accounts {
            account.credentials_path = expand_tilde(&account.credentials_path);
        }
        if let Some(paths) = &mut self.commandcode.auth_paths {
            for path in paths {
                *path = expand_tilde(path);
            }
        }
        if let Some(paths) = &mut self.opencode_go.auth_paths {
            for path in paths {
                *path = expand_tilde(path);
            }
        }
        expand_tilde_opt(&mut self.droid.cli_path);
    }

    /// Explicitly enumerate every inline credential field. Adding a new
    /// credential vendor must add it here so its config receives the same
    /// protection.
    #[cfg(unix)]
    fn has_inline_secrets(&self) -> bool {
        [
            self.zai.api_key.as_deref(),
            self.openrouter.api_key.as_deref(),
            self.deepseek.api_key.as_deref(),
            self.deepinfra.api_key.as_deref(),
            self.kimi.api_key.as_deref(),
            self.kilo.api_key.as_deref(),
            self.novita.api_key.as_deref(),
            self.synthetic.api_key.as_deref(),
            self.minimax.api_key.as_deref(),
            self.moonshot.api_key.as_deref(),
            self.grok.api_key.as_deref(),
            self.anthropic_api.api_key.as_deref(),
            self.opencode_go.api_key.as_deref(),
            self.ollama.api_key.as_deref(),
            self.orcarouter.api_key.as_deref(),
            self.lyceum.api_key.as_deref(),
            self.antigravity.oauth_client_secret.as_deref(),
            self.cline.api_key.as_deref(),
            self.deeprelay.api_key.as_deref(),
            self.explabs.api_key.as_deref(),
            self.martllm.api_key.as_deref(),
            self.venice.api_key.as_deref(),
            self.bf16.api_key.as_deref(),
            self.openkodo.api_key.as_deref(),
            self.fireworks.api_key.as_deref(),
            self.mistral.api_key.as_deref(),
        ]
        .into_iter()
        .chain(
            Self::API_KEY_ACCOUNT_VENDORS
                .into_iter()
                .flat_map(|id| self.api_key_accounts(id).unwrap_or(&[]))
                .map(|account| account.api_key.as_deref()),
        )
        .chain(self.custom.iter().map(|c| c.api_key.as_deref()))
        .any(|key| key.is_some_and(|key| !key.is_empty()))
    }

    fn custom_secret_env_vars(&self) -> Vec<String> {
        self.custom
            .iter()
            .filter(|c| !c.api_key_env.is_empty())
            .map(|c| c.api_key_env.clone())
            .collect()
    }

    /// The variables built-in providers read keys from under names that
    /// `VENDOR_SECRET_ENV_VARS` cannot list: a renamed `api_key_env` or
    /// OpenRouter `management_api_key_env`, and each named account's
    /// (`DEEPSEEK_WORK_API_KEY`). Default names come back too and are skipped
    /// by the registration, as are empty ones.
    fn provider_secret_env_vars(&self) -> Vec<String> {
        let renamed = VendorId::all().iter().map(|&id| self.api_key_env_for(id));
        let management = std::iter::once(self.openrouter.management_api_key_env.as_str());
        let accounts = Self::API_KEY_ACCOUNT_VENDORS
            .into_iter()
            .flat_map(|id| self.api_key_accounts(id).unwrap_or(&[]))
            .flat_map(|account| [&account.api_key_env, &account.management_api_key_env])
            .filter_map(|name| name.as_deref());
        renamed
            .chain(management)
            .chain(accounts)
            .map(str::to_string)
            .collect()
    }

    /// The `[[custom]]` providers that are switched on, in config order.
    pub fn enabled_custom(&self) -> impl Iterator<Item = &CustomProviderConfig> {
        self.custom.iter().filter(|c| c.enabled)
    }

    /// A `[[custom]]` provider by `id`, enabled or not.
    pub fn custom_by_id(&self, id: &str) -> Option<&CustomProviderConfig> {
        self.custom.iter().find(|c| c.id == id)
    }

    #[cfg(unix)]
    fn protect_inline_secrets(&self, path: &Path) -> Result<()> {
        if !self.has_inline_secrets() {
            return Ok(());
        }

        let metadata = std::fs::metadata(path).map_err(|_| {
            AppError::Credentials(format!(
                "config at {} contains inline credentials but its permissions could not be checked; fix permissions or move credentials to environment variables",
                path.display()
            ))
        })?;
        if inline_key_permission_decision(metadata.mode()) == InlineKeyPermissionDecision::Tighten {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(|_| {
                AppError::Credentials(format!(
                    "config at {} contains inline credentials but is group/other-readable and could not be tightened to 0600; fix permissions or move credentials to environment variables",
                    path.display()
                ))
            })?;
        }
        Ok(())
    }

    pub fn is_enabled(&self, id: VendorId) -> bool {
        match id {
            VendorId::Anthropic => self.anthropic.enabled,
            VendorId::AnthropicApi => self.anthropic_api.enabled,
            VendorId::Openai => self.openai.enabled,
            VendorId::Copilot => self.copilot.enabled,
            VendorId::Zai => self.zai.enabled,
            VendorId::Openrouter => self.openrouter.enabled,
            VendorId::Deepseek => self.deepseek.enabled,
            VendorId::Deepinfra => self.deepinfra.enabled,
            VendorId::Kimi => self.kimi.enabled,
            VendorId::Kilo => self.kilo.enabled,
            VendorId::Novita => self.novita.enabled,
            VendorId::Synthetic => self.synthetic.enabled,
            VendorId::Moonshot => self.moonshot.enabled,
            VendorId::Grok => self.grok.enabled,
            VendorId::Supergrok => self.supergrok.enabled,
            VendorId::Grokbot => self.grokbot.enabled,
            VendorId::Antigravity => self.antigravity.enabled,
            VendorId::Cursor => self.cursor.enabled,
            VendorId::Minimax => self.minimax.enabled,
            VendorId::Kiro => self.kiro.enabled,
            VendorId::NousResearch => self.nous.enabled,
            VendorId::Cline => self.cline.enabled,
            VendorId::OpenCodeGo => self.opencode_go.enabled,
            VendorId::CommandCode => self.commandcode.enabled,
            VendorId::Ollama => self.ollama.enabled,
            VendorId::OrcaRouter => self.orcarouter.enabled,
            VendorId::ModelStudio => self.modelstudio.enabled,
            VendorId::Lyceum => self.lyceum.enabled,
            VendorId::Devin => self.devin.enabled,
            VendorId::Droid => self.droid.enabled,
            VendorId::MuseCode => self.muse.enabled,
            VendorId::DeepRelay => self.deeprelay.enabled,
            VendorId::ExperientialLabs => self.explabs.enabled,
            VendorId::MartLlm => self.martllm.enabled,
            VendorId::Venice => self.venice.enabled,
            VendorId::Bf16 => self.bf16.enabled,
            VendorId::OpenKodo => self.openkodo.enabled,
            VendorId::Fireworks => self.fireworks.enabled,
            VendorId::Mistral => self.mistral.enabled,
        }
    }

    /// The environment variable this provider's API key is read from, honoring
    /// a per-vendor `api_key_env` override; `""` for a provider that takes no
    /// key. Matching on [`VendorId`] rather than on a section name is
    /// deliberate: a new key vendor that nobody adds here fails to compile,
    /// where a `_ =>` arm over `&str` sections would silently hand back the
    /// wrong default and report the provider as unconfigured for ever.
    pub fn api_key_env_for(&self, id: VendorId) -> &str {
        match id {
            VendorId::AnthropicApi => &self.anthropic_api.api_key_env,
            VendorId::Zai => &self.zai.api_key_env,
            VendorId::Openrouter => &self.openrouter.api_key_env,
            VendorId::Deepseek => &self.deepseek.api_key_env,
            VendorId::Deepinfra => &self.deepinfra.api_key_env,
            VendorId::Kimi => &self.kimi.api_key_env,
            VendorId::Kilo => &self.kilo.api_key_env,
            VendorId::Novita => &self.novita.api_key_env,
            VendorId::Synthetic => &self.synthetic.api_key_env,
            VendorId::Moonshot => &self.moonshot.api_key_env,
            VendorId::Grok => &self.grok.api_key_env,
            VendorId::Minimax => &self.minimax.api_key_env,
            VendorId::OpenCodeGo => &self.opencode_go.api_key_env,
            VendorId::Ollama => &self.ollama.api_key_env,
            VendorId::OrcaRouter => &self.orcarouter.api_key_env,
            VendorId::Lyceum => &self.lyceum.api_key_env,
            VendorId::DeepRelay => &self.deeprelay.api_key_env,
            VendorId::ExperientialLabs => &self.explabs.api_key_env,
            VendorId::MartLlm => &self.martllm.api_key_env,
            VendorId::Venice => &self.venice.api_key_env,
            VendorId::Bf16 => &self.bf16.api_key_env,
            VendorId::OpenKodo => &self.openkodo.api_key_env,
            VendorId::Fireworks => &self.fireworks.api_key_env,
            VendorId::Mistral => &self.mistral.api_key_env,
            VendorId::Cline => &self.cline.api_key_env,
            // Fixed names: OAuth-first providers whose environment override is
            // not user-renameable, and the providers with no key at all.
            VendorId::Anthropic
            | VendorId::Openai
            | VendorId::Copilot
            | VendorId::Supergrok
            | VendorId::Grokbot
            | VendorId::Antigravity
            | VendorId::Cursor
            | VendorId::Kiro
            | VendorId::NousResearch
            | VendorId::CommandCode
            | VendorId::ModelStudio
            | VendorId::Devin
            | VendorId::MuseCode
            | VendorId::Droid => id.api_key_env(),
        }
    }

    /// A non-empty inline `api_key` from this provider's config section. An
    /// empty string counts as unset, the same way the vendors' own
    /// `resolve_api_key` treats it.
    pub fn inline_api_key(&self, id: VendorId) -> Option<&str> {
        let raw = match id {
            VendorId::AnthropicApi => self.anthropic_api.api_key.as_deref(),
            VendorId::Zai => self.zai.api_key.as_deref(),
            VendorId::Openrouter => self.openrouter.api_key.as_deref(),
            VendorId::Deepseek => self.deepseek.api_key.as_deref(),
            VendorId::Deepinfra => self.deepinfra.api_key.as_deref(),
            VendorId::Kimi => self.kimi.api_key.as_deref(),
            VendorId::Kilo => self.kilo.api_key.as_deref(),
            VendorId::Novita => self.novita.api_key.as_deref(),
            VendorId::Synthetic => self.synthetic.api_key.as_deref(),
            VendorId::Moonshot => self.moonshot.api_key.as_deref(),
            VendorId::Grok => self.grok.api_key.as_deref(),
            VendorId::Minimax => self.minimax.api_key.as_deref(),
            VendorId::OpenCodeGo => self.opencode_go.api_key.as_deref(),
            VendorId::Ollama => self.ollama.api_key.as_deref(),
            VendorId::OrcaRouter => self.orcarouter.api_key.as_deref(),
            VendorId::Lyceum => self.lyceum.api_key.as_deref(),
            VendorId::DeepRelay => self.deeprelay.api_key.as_deref(),
            VendorId::ExperientialLabs => self.explabs.api_key.as_deref(),
            VendorId::MartLlm => self.martllm.api_key.as_deref(),
            VendorId::Venice => self.venice.api_key.as_deref(),
            VendorId::Bf16 => self.bf16.api_key.as_deref(),
            VendorId::OpenKodo => self.openkodo.api_key.as_deref(),
            VendorId::Fireworks => self.fireworks.api_key.as_deref(),
            VendorId::Mistral => self.mistral.api_key.as_deref(),
            VendorId::Cline => self.cline.api_key.as_deref(),
            VendorId::Anthropic
            | VendorId::Openai
            | VendorId::Copilot
            | VendorId::Supergrok
            | VendorId::Grokbot
            | VendorId::Antigravity
            | VendorId::Cursor
            | VendorId::Kiro
            | VendorId::NousResearch
            | VendorId::CommandCode
            | VendorId::ModelStudio
            | VendorId::Devin
            | VendorId::MuseCode
            | VendorId::Droid => None,
        };
        raw.filter(|key| !key.is_empty())
    }

    /// The API-key vendors that take a `[[<vendor>.accounts]]` array —
    /// OpenRouter's (#221), generalized. Kimi is left out on purpose: its
    /// fallback is the Kimi Code CLI's single OAuth login, not a key.
    pub const API_KEY_ACCOUNT_VENDORS: [VendorId; 12] = [
        VendorId::AnthropicApi,
        VendorId::Zai,
        VendorId::Openrouter,
        VendorId::Deepseek,
        VendorId::Deepinfra,
        VendorId::Kilo,
        VendorId::Novita,
        VendorId::Moonshot,
        VendorId::Grok,
        VendorId::Minimax,
        VendorId::OrcaRouter,
        VendorId::Lyceum,
    ];

    /// Every vendor whose key resolution goes through
    /// [`Config::resolve_account_api_key_for`] — the shared chain the
    /// `[keychain]` table serves both the account-array vendors and the
    /// single-key vendors the widget and TUI route the same way.
    pub const KEYCHAIN_VENDORS: [VendorId; 21] = [
        VendorId::AnthropicApi,
        VendorId::Zai,
        VendorId::Openrouter,
        VendorId::Deepseek,
        VendorId::Deepinfra,
        VendorId::Kilo,
        VendorId::Novita,
        VendorId::Moonshot,
        VendorId::Grok,
        VendorId::Minimax,
        VendorId::OrcaRouter,
        VendorId::Lyceum,
        VendorId::Synthetic,
        VendorId::DeepRelay,
        VendorId::ExperientialLabs,
        VendorId::MartLlm,
        VendorId::Venice,
        VendorId::Bf16,
        VendorId::OpenKodo,
        VendorId::Fireworks,
        VendorId::Mistral,
    ];

    /// The named `[[<vendor>.accounts]]` array, or `None` for a vendor that
    /// has no such array (see [`Self::API_KEY_ACCOUNT_VENDORS`]).
    pub fn api_key_accounts(&self, id: VendorId) -> Option<&[ApiKeyAccount]> {
        match id {
            VendorId::AnthropicApi => Some(&self.anthropic_api.accounts),
            VendorId::Zai => Some(&self.zai.accounts),
            VendorId::Openrouter => Some(&self.openrouter.accounts),
            VendorId::Deepseek => Some(&self.deepseek.accounts),
            VendorId::Deepinfra => Some(&self.deepinfra.accounts),
            VendorId::Kilo => Some(&self.kilo.accounts),
            VendorId::Novita => Some(&self.novita.accounts),
            VendorId::Moonshot => Some(&self.moonshot.accounts),
            VendorId::Grok => Some(&self.grok.accounts),
            VendorId::Minimax => Some(&self.minimax.accounts),
            VendorId::OrcaRouter => Some(&self.orcarouter.accounts),
            VendorId::Lyceum => Some(&self.lyceum.accounts),
            _ => None,
        }
    }

    /// Whether the default key keeps its tab next to the named accounts.
    /// `true` for every vendor without an accounts array.
    pub fn show_default_api_key_account(&self, id: VendorId) -> bool {
        match id {
            VendorId::AnthropicApi => self.anthropic_api.show_default_account,
            VendorId::Zai => self.zai.show_default_account,
            VendorId::Openrouter => self.openrouter.show_default_account,
            VendorId::Deepseek => self.deepseek.show_default_account,
            VendorId::Deepinfra => self.deepinfra.show_default_account,
            VendorId::Kilo => self.kilo.show_default_account,
            VendorId::Novita => self.novita.show_default_account,
            VendorId::Moonshot => self.moonshot.show_default_account,
            VendorId::Grok => self.grok.show_default_account,
            VendorId::Minimax => self.minimax.show_default_account,
            VendorId::OrcaRouter => self.orcarouter.show_default_account,
            VendorId::Lyceum => self.lyceum.show_default_account,
            _ => true,
        }
    }

    /// The default key, or one named `[[<vendor>.accounts]]` key, for a vendor
    /// in [`Self::API_KEY_ACCOUNT_VENDORS`]. The default path is exactly the
    /// single-key resolution each vendor always had, error text included. A
    /// label for a vendor without the array fails loudly rather than falling
    /// back to the default key, which would show the wrong account's usage.
    pub fn resolve_account_api_key_for(&self, id: VendorId, label: Option<&str>) -> Result<String> {
        // Off macOS there is no Keychain to ask, so a `[keychain]` entry
        // changes nothing and the usual missing-key error is returned.
        let lookup: Option<&KeychainLookup> = if crate::keychain::SUPPORTED {
            Some(&crate::keychain::read_generic_password)
        } else {
            None
        };
        self.resolve_account_api_key_for_with(id, label, lookup)
    }

    /// [`Self::resolve_account_api_key_for`] with the Keychain lookup
    /// injected, so the `[keychain]` tier is unit-testable without a real
    /// Keychain (the hermeticity invariant).
    pub(crate) fn resolve_account_api_key_for_with(
        &self,
        id: VendorId,
        label: Option<&str>,
        keychain: Option<&KeychainLookup>,
    ) -> Result<String> {
        // The missing-key error predates `display_name()`; keep the historic
        // labels for Z.AI and Anthropic API while taking the TOML section
        // directly from `config_section()`.
        let name = match id {
            VendorId::Zai => "Zai",
            VendorId::AnthropicApi => "Anthropic_API",
            other => other.display_name(),
        };
        let slug = id.config_section();
        let Some(label) = label else {
            return resolve_api_key_in_section(
                name,
                &format!("[{slug}]"),
                self.api_key_env_for(id),
                self.inline_api_key(id),
            )
            .or_else(|error| {
                // Env and inline both missed: the `[keychain]` table's entry
                // for this vendor's default account is the last source.
                self.keychain_api_key(slug, keychain, error)
            });
        };
        let account = api_key_account(slug, self.api_key_accounts(id).unwrap_or(&[]), label)?;
        // Names the account and its array section; never a configured value.
        resolve_api_key_in_section(
            &format!("{name} account {label:?}"),
            &format!("[[{slug}.accounts]]"),
            account.api_key_env.as_deref().unwrap_or(""),
            account.api_key.as_deref(),
        )
        .or_else(|error| {
            // Same last-resort tier for the named account, keyed
            // `"vendor.label"` so it can never resolve another account's —
            // or the default's — key (the issues #14/#15 rule).
            self.keychain_api_key(&format!("{slug}.{label}"), keychain, error)
        })
    }

    /// The `[keychain]` service-name entry for a vendor's default account
    /// (`label = None`, keyed `<section>`) or a named account (keyed
    /// `<section>.<label>`), if configured. This only looks at the config
    /// and reads no Keychain item, so the catalog can count a configured
    /// entry without spawning `security` at frontend start.
    pub fn keychain_entry(&self, id: VendorId, label: Option<&str>) -> Option<&str> {
        let section = id.config_section();
        match label {
            Some(label) => self.keychain.get(&format!("{section}.{label}")),
            None => self.keychain.get(section),
        }
        .map(String::as_str)
    }

    /// The `[keychain]` tier for `key` (`<slug>` or `<slug>.<label>`).
    ///
    /// When no entry is declared, or this platform has no Keychain (`lookup`
    /// is `None`), the caller's `missing` error is returned unchanged, so
    /// users who did not opt in see what they always saw. A declared entry
    /// gets a Keychain error in every failing case, because `missing` says
    /// "export ZAI_API_KEY" and never mentions the table the user
    /// configured. If the item is absent, the error names the service and
    /// the command that creates it. A locked Keychain or a denied ACL
    /// returns the lookup's error as is.
    fn keychain_api_key(
        &self,
        key: &str,
        lookup: Option<&KeychainLookup>,
        missing: AppError,
    ) -> Result<String> {
        let (Some(service), Some(lookup)) = (self.keychain.get(key), lookup) else {
            return Err(missing);
        };
        match lookup(service)? {
            Some(value) if !value.is_empty() => Ok(value),
            _ => Err(AppError::Credentials(format!(
                "[keychain] {key} names the Keychain item {service:?}, but the login \
                 Keychain has no generic-password item with that service for account \
                 $USER. Create it with `security add-generic-password -a \"$USER\" -s \
                 <service> -w`, or correct the name in config.toml."
            ))),
        }
    }

    /// The optional OpenRouter *management* key for the default or a named
    /// account. `None` means none is configured, in which case the caller
    /// skips the `/api/v1/activity` request rather than firing a doomed 401 —
    /// the regular inference key is never sent there. A named account only
    /// resolves a management key when it names its own
    /// `management_api_key_env`; it never inherits the default account's.
    pub fn openrouter_management_key(&self, label: Option<&str>) -> Option<String> {
        let env_name = match label {
            Some(label) => api_key_account("openrouter", &self.openrouter.accounts, label)
                .ok()?
                .management_api_key_env
                .as_deref()?,
            None => self.openrouter.management_api_key_env.as_str(),
        };
        optional_api_key(env_name, None)
    }

    /// The monthly USD limit for the default or a named Anthropic API
    /// account. Each Console organization has its own spend limit, so a named
    /// account's own `monthly_limit` wins and the section-wide value is only
    /// the fallback; the default account always uses the section-wide one.
    pub fn anthropic_api_monthly_limit(&self, label: Option<&str>) -> Option<f64> {
        label
            .and_then(|label| {
                self.anthropic_api
                    .accounts
                    .iter()
                    .find(|account| account.label == label)
            })
            .and_then(|account| account.monthly_limit)
            .or(self.anthropic_api.monthly_limit)
    }

    /// Bar-number settings for one vendor.
    ///
    /// Only the prepaid-balance vendors declare these; everything else keeps
    /// the quota shape ([`DisplayPrefs::default`]) and is unaffected.
    pub fn display_prefs(&self, vendor: VendorId) -> DisplayPrefs {
        match vendor {
            VendorId::Deepseek => {
                DisplayPrefs::balance(self.deepseek.display_limit, self.deepseek.headline)
            }
            VendorId::Deepinfra => {
                DisplayPrefs::balance(self.deepinfra.display_limit, self.deepinfra.headline)
            }
            VendorId::Kilo => DisplayPrefs::balance(self.kilo.display_limit, self.kilo.headline),
            VendorId::Novita => {
                DisplayPrefs::balance(self.novita.display_limit, self.novita.headline)
            }
            VendorId::Moonshot => {
                DisplayPrefs::balance(self.moonshot.display_limit, self.moonshot.headline)
            }
            VendorId::Grok => DisplayPrefs::balance(self.grok.display_limit, self.grok.headline),
            // No tank: OpenRouter reports its own credits. See
            // [`OpenRouterConfig::headline`].
            VendorId::Openrouter => DisplayPrefs::balance(None, self.openrouter.headline),
            // No user tank: the percentage's own denominator is the plan's
            // monthly allocation, so only the headline choice applies.
            VendorId::NousResearch => DisplayPrefs::balance(None, self.nous.headline),
            _ => DisplayPrefs::default(),
        }
    }

    pub fn enabled_vendors(&self) -> Vec<VendorId> {
        VendorId::all()
            .iter()
            .copied()
            .filter(|id| self.is_enabled(*id))
            .collect()
    }

    /// Validate cross-entry constraints that serde cannot express. Account
    /// labels are both CLI selectors and TUI tab identities, so duplicates
    /// would make either destination ambiguous.
    pub fn validate(&self) -> Result<()> {
        if let Some(account_id) = &self.fireworks.account_id {
            crate::fireworks::validate_account_id(account_id)?;
        }
        for (key, service) in &self.keychain {
            if let Err(reason) = crate::keychain::validate_service_name(service) {
                return Err(AppError::Other(format!(
                    "[keychain] {key:?}: the Keychain service name {reason}"
                )));
            }
            let (section, label) = match key.split_once('.') {
                Some((section, label)) => (section, Some(label)),
                None => (key.as_str(), None),
            };
            let Some(id) = Self::KEYCHAIN_VENDORS
                .into_iter()
                .find(|id| id.config_section() == section)
            else {
                let served: Vec<&str> = Self::KEYCHAIN_VENDORS
                    .iter()
                    .map(|id| id.config_section())
                    .collect();
                return Err(AppError::Other(format!(
                    "[keychain] {key:?}: {section:?} is not a vendor section this table \
                     serves, so the entry would never be read (it serves: {})",
                    served.join(", ")
                )));
            };
            if let Some(label) = label
                && !self
                    .api_key_accounts(id)
                    .is_some_and(|accounts| accounts.iter().any(|a| a.label == label))
            {
                return Err(AppError::Other(format!(
                    "[keychain] {key:?}: no [[{section}.accounts]] entry labeled {label:?}"
                )));
            }
        }
        if let Some(minutes) = self.tray.refresh_minutes
            && !TRAY_REFRESH_MINUTES.contains(&minutes)
        {
            return Err(AppError::Other(format!(
                "[tray] refresh_minutes must be one of 1, 5, 10, 15, 30 or 60, got {minutes}"
            )));
        }
        if !(1..=100).contains(&self.notifications.threshold) {
            return Err(AppError::Other(format!(
                "[notifications] threshold must be between 1 and 100, got {}",
                self.notifications.threshold
            )));
        }
        if self.context.context_window_tokens == Some(0) {
            return Err(AppError::Other(
                "[context] context_window_tokens must be greater than zero".into(),
            ));
        }
        for (model, tokens) in &self.context.model_context_window_tokens {
            if model.trim().is_empty() {
                return Err(AppError::Other(
                    "[context] model_context_window_tokens keys must not be empty".into(),
                ));
            }
            if *tokens == 0 {
                return Err(AppError::Other(format!(
                    "[context] model_context_window_tokens entry {model:?} must be greater than zero"
                )));
            }
        }
        if let Some(limit) = self.anthropic_api.monthly_limit
            && (!limit.is_finite() || limit <= 0.0)
        {
            return Err(AppError::Other(
                "[anthropic_api] monthly_limit must be finite and greater than zero; \
                 remove it to show spend without a limit"
                    .into(),
            ));
        }
        for account in &self.anthropic_api.accounts {
            if let Some(limit) = account.monthly_limit
                && (!limit.is_finite() || limit <= 0.0)
            {
                return Err(AppError::Other(format!(
                    "[[anthropic_api.accounts]] {:?} monthly_limit must be finite and \
                     greater than zero; remove it to use the [anthropic_api] value",
                    account.label
                )));
            }
        }
        // Same rule as `monthly_limit` above: a tank size that cannot divide is
        // a typo, and silently ignoring it would draw a meter the user never
        // asked for — or none, with no diagnostic either way.
        for (section, limit) in [
            ("deepseek", self.deepseek.display_limit),
            ("deepinfra", self.deepinfra.display_limit),
            ("kilo", self.kilo.display_limit),
            ("novita", self.novita.display_limit),
            ("moonshot", self.moonshot.display_limit),
            ("grok", self.grok.display_limit),
        ] {
            if let Some(limit) = limit
                && (!limit.is_finite() || limit <= 0.0)
            {
                return Err(AppError::Other(format!(
                    "[{section}] display_limit must be finite and greater than zero; \
                     remove it to show the balance without a limit"
                )));
            }
        }
        if crate::kimi::oauth::Region::parse(&self.kimi.region).is_none()
            && !self.kimi.region.eq_ignore_ascii_case("auto")
        {
            return Err(AppError::Other(format!(
                "[kimi] region must be \"auto\", \"cn\", or \"global\", got {:?}",
                self.kimi.region
            )));
        }
        if !self.minimax.region.eq_ignore_ascii_case("global")
            && !self.minimax.region.eq_ignore_ascii_case("cn")
        {
            return Err(AppError::Other(format!(
                "[minimax] region must be \"global\" or \"cn\", got {:?}",
                self.minimax.region
            )));
        }
        // Only Linux uses this executable. A shared config should not
        // reject a Unix path when read by a Windows or macOS host.
        if cfg!(target_os = "linux")
            && let Some(path) = &self.tray.hyprctl_binary
        {
            if path.as_os_str().is_empty() {
                return Err(AppError::Other(
                    "[tray] hyprctl_binary must not be empty".into(),
                ));
            }
            // A bare name would make `Command` search PATH.
            if !path.is_absolute() {
                return Err(AppError::Other(
                    "[tray] hyprctl_binary must be an absolute path".into(),
                ));
            }
        }
        if self.supergrok.grok_binary.as_os_str().is_empty() {
            return Err(AppError::Other(
                "[supergrok] grok_binary must not be empty".into(),
            ));
        }
        if self
            .antigravity
            .agy_binary
            .as_ref()
            .is_some_and(|path| path.as_os_str().is_empty())
        {
            return Err(AppError::Other(
                "[antigravity] agy_binary must not be empty".into(),
            ));
        }
        let mut labels = HashSet::new();
        for account in &self.anthropic.accounts {
            validate_account_label(&account.label)?;
            if !labels.insert(&account.label) {
                return Err(AppError::Credentials(format!(
                    "duplicate anthropic account label {:?}",
                    account.label
                )));
            }
        }
        if let Some(raw) = &self.anthropic.default_label {
            if raw.chars().any(char::is_control) {
                return Err(AppError::Other(
                    "[anthropic] default_label must be a single line without control characters"
                        .into(),
                ));
            }
            if let Some(label) = self.anthropic.resolved_default_label()
                && labels.contains(&label)
            {
                return Err(AppError::Other(format!(
                    "[anthropic] default_label {label:?} collides with an [[anthropic.accounts]] label"
                )));
            }
        }
        let mut openai_labels = HashSet::new();
        for account in &self.openai.accounts {
            validate_account_label_for("openai", &account.label)?;
            if !openai_labels.insert(&account.label) {
                return Err(AppError::Credentials(format!(
                    "duplicate openai account label {:?}",
                    account.label
                )));
            }
        }
        let mut devin_labels = HashSet::new();
        for account in &self.devin.accounts {
            validate_account_label_for("devin", &account.label)?;
            if !devin_labels.insert(&account.label) {
                return Err(AppError::Credentials(format!(
                    "duplicate devin account label {:?}",
                    account.label
                )));
            }
        }
        // Every `[[<vendor>.accounts]]` array follows OpenRouter's rules: labels
        // become cache subdirectories, stay unique as CLI selectors and tab
        // identities, and each entry names a key source.
        for id in Self::API_KEY_ACCOUNT_VENDORS {
            let slug = id.config_section();
            let mut labels = HashSet::new();
            for account in self.api_key_accounts(id).unwrap_or(&[]) {
                validate_account_label_for(slug, &account.label)?;
                // `monthly_limit` lives on the shared account type but only the
                // Anthropic API reads it; elsewhere it would be silently ignored.
                if id != VendorId::AnthropicApi && account.monthly_limit.is_some() {
                    return Err(AppError::Other(format!(
                        "[[{slug}.accounts]] {:?}: monthly_limit is only supported \
                         on [[anthropic_api.accounts]]",
                        account.label
                    )));
                }
                if !labels.insert(&account.label) {
                    return Err(AppError::Credentials(format!(
                        "duplicate {slug} account label {:?}",
                        account.label
                    )));
                }
                let has_env = account
                    .api_key_env
                    .as_deref()
                    .is_some_and(|name| !name.is_empty());
                let has_inline = account
                    .api_key
                    .as_deref()
                    .is_some_and(|key| !key.is_empty());
                let has_keychain = self.keychain_entry(id, Some(&account.label)).is_some();
                if !has_env && !has_inline && !has_keychain {
                    return Err(AppError::Credentials(format!(
                        "{slug} account {:?} must set api_key_env or api_key (or [keychain])",
                        account.label
                    )));
                }
            }
        }
        self.validate_custom()
    }

    /// Per-entry rules live on `CustomProviderConfig`; the cross-entry ones —
    /// `id` and `short_name` uniqueness, including against the built-in
    /// vendors — need the whole list and live here.
    fn validate_custom(&self) -> Result<()> {
        let mut ids = HashSet::new();
        let mut short_names: HashSet<&str> =
            VendorId::all().iter().map(|v| v.short_name()).collect();
        let mut group_accounts = HashSet::new();
        let mut group_names: std::collections::HashMap<&str, &str> =
            std::collections::HashMap::new();
        for (index, custom) in self.custom.iter().enumerate() {
            custom.validate(index)?;
            if !ids.insert(custom.id.as_str()) {
                return Err(AppError::Other(format!(
                    "{}: duplicate id",
                    custom.section_label()
                )));
            }
            if !short_names.insert(custom.short_name.as_str()) {
                return Err(AppError::Other(format!(
                    "{}: short_name {:?} is already used by a built-in vendor or another [[custom]] entry",
                    custom.section_label(),
                    custom.short_name
                )));
            }
            if let (Some(group), Some(account)) =
                (custom.group.as_deref(), custom.account.as_deref())
            {
                if !group_accounts.insert((group, account)) {
                    return Err(AppError::Other(format!(
                        "{}: duplicate account {:?} in custom group {:?}",
                        custom.section_label(),
                        account,
                        group
                    )));
                }
                if let Some(&existing_name) = group_names.get(group) {
                    if existing_name != custom.name {
                        return Err(AppError::Other(format!(
                            "{}: group {:?} already uses display name {:?} (got {:?})",
                            custom.section_label(),
                            group,
                            existing_name,
                            custom.name
                        )));
                    }
                } else {
                    group_names.insert(group, custom.name.as_str());
                }
            }
        }
        for custom in &self.custom {
            if custom.group.is_none() && group_names.contains_key(custom.id.as_str()) {
                return Err(AppError::Other(format!(
                    "{}: ungrouped id {:?} collides with custom group {:?}",
                    custom.section_label(),
                    custom.id,
                    custom.id
                )));
            }
        }
        Ok(())
    }
}

/// The `[keychain]` reader, passed in so tests never touch a real Keychain.
/// It takes a service name and returns the item's value, `Ok(None)` when no
/// such item exists, or `Err` when the Keychain could not answer.
/// Production uses [`crate::keychain::read_generic_password`].
pub(crate) type KeychainLookup = dyn Fn(&str) -> Result<Option<String>>;

#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InlineKeyPermissionDecision {
    Ok,
    Tighten,
}

#[cfg(unix)]
fn inline_key_permission_decision(mode: u32) -> InlineKeyPermissionDecision {
    if mode & 0o077 == 0 {
        InlineKeyPermissionDecision::Ok
    } else {
        InlineKeyPermissionDecision::Tighten
    }
}

pub fn default_path() -> Option<PathBuf> {
    let proj = directories::ProjectDirs::from("", "", "ai-usagebar")?;
    Some(proj.config_dir().join("config.toml"))
}

/// The Unix-conventional location, which is what every doc, the config
/// example, and both desktop integrations have always pointed at. On Linux it
/// *is* [`default_path`]; on macOS `ProjectDirs` resolves to
/// `~/Library/Application Support/…` instead, so the two diverge.
fn legacy_xdg_path() -> Option<PathBuf> {
    let home = crate::cache::home_dir().ok()?;
    Some(home.join(".config").join("ai-usagebar").join("config.toml"))
}

/// The config file actually in effect.
///
/// A `--config` override (see [`set_override_path`]) wins outright so a test
/// run never touches the real file. Otherwise [`default_path`] stays
/// canonical, but on macOS a file at the documented
/// `~/.config/ai-usagebar/config.toml` is honored when the canonical one does
/// not exist — otherwise everyone who followed the README (and both desktop
/// integrations, which read that path) silently got defaults. The legacy file
/// is never moved or rewritten: it may hold API keys, and relocating a secret
/// behind the user's back is not this tool's business.
pub fn resolved_path() -> Option<PathBuf> {
    if let Some(path) = override_path() {
        return Some(path);
    }
    let canonical = default_path();
    if let Some(p) = &canonical
        && p.exists()
    {
        return canonical;
    }
    if let Some(legacy) = legacy_xdg_path()
        && legacy.exists()
    {
        return Some(legacy);
    }
    canonical
}

static PATH_OVERRIDE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Point every config load, save, and hint at one explicit file — the
/// `--config` flag. Takes precedence over the canonical and legacy locations.
/// The file does not have to exist yet: loads treat it as defaults while
/// Settings saves create it. Process-wide, so call it once at startup before
/// any config is read.
pub fn set_override_path(path: &std::path::Path) {
    if let Ok(mut slot) = PATH_OVERRIDE.lock() {
        *slot = Some(path.to_path_buf());
    }
}

/// Drop the override again. Used only by tests so they can restore the
/// process-wide state they changed.
#[doc(hidden)]
pub fn clear_override_path() {
    if let Ok(mut slot) = PATH_OVERRIDE.lock() {
        *slot = None;
    }
}

fn override_path() -> Option<PathBuf> {
    PATH_OVERRIDE.lock().ok().and_then(|slot| slot.clone())
}

/// Value of a `--config=PATH` argument, split at the OS-string level so a
/// path with bytes Windows/Unix can store but UTF-8 cannot represent (an
/// undecodable filename on Unix, a lone surrogate on Windows) survives
/// intact instead of being mangled by `to_string_lossy`. `None` when the
/// argument is not in that form. Used by both binaries' argv pre-parsers.
#[doc(hidden)]
pub fn config_flag_value(arg: &std::ffi::OsStr) -> Option<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        let rest = arg.as_bytes().strip_prefix(b"--config=")?;
        Some(std::ffi::OsString::from_vec(rest.to_vec()).into())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        const PREFIX: &[u16] = &[
            b'-' as u16,
            b'-' as u16,
            b'c' as u16,
            b'o' as u16,
            b'n' as u16,
            b'f' as u16,
            b'i' as u16,
            b'g' as u16,
            b'=' as u16,
        ];
        let wide: Vec<u16> = arg.encode_wide().collect();
        let rest = wide.strip_prefix(PREFIX)?;
        Some(std::ffi::OsString::from_wide(rest).into())
    }
    #[cfg(not(any(unix, windows)))]
    {
        Some(PathBuf::from(arg.to_str()?.strip_prefix("--config=")?))
    }
}

/// Expand a leading `~` (or `~/`) against the user's home directory. Anything
/// else — including `~user` — is left untouched.
fn expand_tilde(p: &std::path::Path) -> PathBuf {
    let Some(s) = p.to_str() else {
        return p.to_path_buf();
    };
    let rest = if s == "~" {
        ""
    } else if let Some(r) = s.strip_prefix("~/") {
        r
    } else {
        return p.to_path_buf();
    };
    match crate::cache::home_dir() {
        Ok(home) if rest.is_empty() => home,
        Ok(home) => home.join(rest),
        Err(_) => p.to_path_buf(),
    }
}

fn expand_tilde_opt(p: &mut Option<PathBuf>) {
    if let Some(inner) = p.as_ref() {
        *p = Some(expand_tilde(inner));
    }
}

/// Resolved `config.toml` path as a string for user-facing messages. Uses the
/// platform's config dir (`directories::ProjectDirs`), so it reads correctly on
/// Linux, macOS, and Windows instead of hard-coding the Unix `~/.config` path.
/// Falls back to the bare filename if the path can't be resolved.
pub fn config_path_hint() -> String {
    resolved_path()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "config.toml".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[cfg(unix)]
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    fn write_toml(s: &str) -> NamedTempFile {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(s.as_bytes()).unwrap();
        f.flush().unwrap();
        f
    }

    /// The back-compat guarantee #134 asks for: a config with no
    /// `[[openai.accounts]]` resolves exactly what it resolved before, whether
    /// it sets `codex_auth_path` or leaves it to the default.
    #[test]
    fn openai_without_accounts_resolves_the_singular_path() {
        let explicit = OpenAiConfig {
            codex_auth_path: Some(PathBuf::from("/tmp/codex/auth.json")),
            ..OpenAiConfig::default()
        };
        assert_eq!(
            explicit.resolve_auth_path(None).unwrap(),
            PathBuf::from("/tmp/codex/auth.json")
        );

        let bare = OpenAiConfig::default();
        assert_eq!(
            bare.resolve_auth_path(None).unwrap(),
            crate::openai::creds::default_path().unwrap(),
            "no codex_auth_path must still mean ~/.codex/auth.json"
        );
    }

    /// Each named account resolves its own file, and the default login is still
    /// reachable alongside them.
    #[test]
    fn openai_named_accounts_resolve_their_own_auth_file() {
        let config: Config = toml::from_str(
            r#"
            [openai]
            codex_auth_path = "/tmp/personal/auth.json"
            [[openai.accounts]]
            label = "work"
            codex_auth_path = "/tmp/work/auth.json"
            "#,
        )
        .unwrap();

        assert_eq!(
            config.openai.resolve_auth_path(Some("work")).unwrap(),
            PathBuf::from("/tmp/work/auth.json")
        );
        assert_eq!(
            config.openai.resolve_auth_path(None).unwrap(),
            PathBuf::from("/tmp/personal/auth.json")
        );
    }

    /// An unknown label must fail rather than quietly fall back to the default
    /// login — reporting the wrong subscription's usage is worse than an error.
    #[test]
    fn an_unknown_openai_account_is_an_error_not_a_fallback() {
        let config = OpenAiConfig {
            codex_auth_path: Some(PathBuf::from("/tmp/personal/auth.json")),
            accounts: vec![OpenAiAccount {
                label: "work".into(),
                codex_auth_path: PathBuf::from("/tmp/work/auth.json"),
            }],
            ..OpenAiConfig::default()
        };
        let err = config
            .resolve_auth_path(Some("nope"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("nope"), "{err}");
        assert!(err.contains("[[openai.accounts]]"), "{err}");
    }

    fn two_codex_accounts() -> OpenAiConfig {
        OpenAiConfig {
            codex_auth_path: Some(PathBuf::from("/tmp/codex/auth.json")),
            accounts: vec![
                OpenAiAccount {
                    label: "main".into(),
                    codex_auth_path: PathBuf::from("/tmp/codex-main/auth.json"),
                },
                OpenAiAccount {
                    label: "work".into(),
                    codex_auth_path: PathBuf::from("/tmp/codex-work/auth.json"),
                },
            ],
            ..OpenAiConfig::default()
        }
    }

    #[test]
    fn the_active_codex_account_is_read_from_the_default_slot() {
        let config = two_codex_accounts();
        assert_eq!(
            config
                .fetch_auth_path_probing("work", Some("work"), |_| false)
                .unwrap(),
            PathBuf::from("/tmp/codex/auth.json")
        );
        assert_eq!(
            config
                .fetch_auth_path_probing("main", Some("work"), |_| false)
                .unwrap(),
            PathBuf::from("/tmp/codex-main/auth.json")
        );
    }

    #[test]
    fn an_active_codex_account_with_its_own_file_keeps_reading_it() {
        let config = two_codex_accounts();
        assert_eq!(
            config
                .fetch_auth_path_probing("work", Some("work"), |_| true)
                .unwrap(),
            PathBuf::from("/tmp/codex-work/auth.json")
        );
    }

    #[test]
    fn adding_an_openai_account_keeps_the_rest_of_the_file() {
        let mut doc: toml_edit::DocumentMut = "# mine\n[zai]\nenabled = true\n".parse().unwrap();
        add_openai_account_to_doc(&mut doc, "work", "~/.codex-work/auth.json").unwrap();
        let text = doc.to_string();
        assert!(
            text.starts_with("# mine\n[zai]\nenabled = true\n"),
            "{text}"
        );
        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed.openai.accounts[0].label, "work");
        assert!(add_openai_account_to_doc(&mut doc, "work", "x").is_err());
        assert!(add_openai_account_to_doc(&mut doc, "../x", "x").is_err());
    }

    #[test]
    fn defaults_enable_only_the_four_core_vendors() {
        let c = Config::default();
        assert!(c.is_enabled(VendorId::Anthropic));
        assert!(c.is_enabled(VendorId::Openai));
        assert!(c.is_enabled(VendorId::Zai));
        assert!(c.is_enabled(VendorId::Openrouter));
        for opt_in in [
            VendorId::AnthropicApi,
            VendorId::Copilot,
            VendorId::Deepseek,
            VendorId::Kimi,
            VendorId::Kilo,
            VendorId::Novita,
            VendorId::Moonshot,
            VendorId::Grok,
            VendorId::Supergrok,
            VendorId::Grokbot,
            VendorId::Cursor,
            VendorId::Minimax,
            VendorId::Kiro,
            VendorId::CommandCode,
            VendorId::OrcaRouter,
            VendorId::ModelStudio,
            VendorId::Devin,
            VendorId::Droid,
            VendorId::Mistral,
        ] {
            assert!(!c.is_enabled(opt_in), "{opt_in:?}");
        }
        assert_eq!(c.enabled_vendors().len(), 4);
    }

    #[test]
    fn commandcode_is_opt_in_when_loading_existing_configs() {
        let absent: Config = toml::from_str("[openai]\nenabled = true\n").unwrap();
        assert!(!absent.is_enabled(VendorId::CommandCode));

        let opted_in: Config = toml::from_str("[commandcode]\nenabled = true\n").unwrap();
        assert!(opted_in.is_enabled(VendorId::CommandCode));

        let opted_out: Config = toml::from_str("[commandcode]\nenabled = false\n").unwrap();
        assert!(!opted_out.is_enabled(VendorId::CommandCode));
    }

    #[test]
    fn new_provider_defaults_are_opt_in_and_use_exact_auth_contracts() {
        let config = Config::default();
        assert!(!config.is_enabled(VendorId::NousResearch));
        assert!(!config.is_enabled(VendorId::OpenCodeGo));
        assert_eq!(config.opencode_go.api_key_env, "OPENCODE_GO_API_KEY");
        assert!(config.opencode_go.api_key.is_none());
        assert!(!config.is_enabled(VendorId::Copilot));
        assert!(!config.is_enabled(VendorId::Mistral));
        assert_eq!(config.mistral.api_key_env, "MISTRAL_API_KEY");
        assert!(config.mistral.api_key.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn inline_credentials_are_protected() {
        let mut config = Config::default();
        config.opencode_go.api_key = Some("<redacted>".to_string());
        assert!(config.has_inline_secrets());
    }

    #[test]
    fn antigravity_oauth_client_overrides_parse() {
        let config: Config = toml::from_str(
            "[antigravity]
enabled = true
oauth_client_id = \"test-client\"
oauth_client_secret = \"test-client-secret\"
",
        )
        .unwrap();
        assert!(config.antigravity.enabled);
        assert_eq!(
            config.antigravity.oauth_client_id.as_deref(),
            Some("test-client")
        );
        assert_eq!(
            config.antigravity.oauth_client_secret.as_deref(),
            Some("test-client-secret")
        );
        let bare: Config = toml::from_str(
            "[antigravity]
enabled = true
",
        )
        .unwrap();
        assert!(bare.antigravity.oauth_client_id.is_none());
        assert!(bare.antigravity.oauth_client_secret.is_none());
    }

    /// #405: the IDE language-server opt-out parses, and the default keeps
    /// probing it so discovery is unchanged for everyone else.
    #[test]
    fn antigravity_ide_language_server_defaults_to_probing() {
        assert!(Config::default().antigravity.ide_language_server);
        let bare: Config = toml::from_str(
            "[antigravity]
enabled = true
",
        )
        .unwrap();
        assert!(bare.antigravity.ide_language_server);
        let opted_out: Config = toml::from_str(
            "[antigravity]
enabled = true
ide_language_server = false
",
        )
        .unwrap();
        assert!(!opted_out.antigravity.ide_language_server);
    }

    #[test]
    fn antigravity_oauth_fallback_defaults_to_disabled() {
        assert!(!Config::default().antigravity.oauth_fallback);
        let bare: Config = toml::from_str(
            "[antigravity]
enabled = true
",
        )
        .unwrap();
        assert!(!bare.antigravity.oauth_fallback);
        let opted_in: Config = toml::from_str(
            "[antigravity]
enabled = true
oauth_fallback = true
",
        )
        .unwrap();
        assert!(opted_in.antigravity.oauth_fallback);
    }

    #[test]
    fn antigravity_agy_binary_is_optional_and_tilde_expanded() {
        assert!(Config::default().antigravity.agy_binary.is_none());
        let file = write_toml(
            r#"
            [antigravity]
            enabled = true
            agy_binary = "~/bin/agy"
            "#,
        );
        let config = Config::load_from(file.path()).unwrap();
        assert_eq!(
            config.antigravity.agy_binary,
            Some(crate::cache::home_dir().unwrap().join("bin/agy"))
        );
    }

    #[test]
    fn antigravity_agy_binary_must_not_be_empty() {
        let file = write_toml(
            r#"
            [antigravity]
            agy_binary = ""
            "#,
        );
        let error = Config::load_from(file.path()).unwrap_err().to_string();
        assert!(error.contains("[antigravity] agy_binary must not be empty"));
    }

    #[cfg(unix)]
    #[test]
    fn antigravity_inline_oauth_secret_receives_config_file_protection() {
        let mut config = Config::default();
        config.antigravity.oauth_client_id = Some("test-client".into());
        assert!(!config.has_inline_secrets());
        config.antigravity.oauth_client_secret = Some("<redacted>".into());
        assert!(config.has_inline_secrets());
    }

    #[cfg(unix)]
    #[test]
    fn openrouter_named_inline_keys_receive_config_file_protection() {
        let mut config = Config::default();
        config.openrouter.accounts.push(ApiKeyAccount {
            label: "work".into(),
            api_key_env: None,
            api_key: Some("<redacted>".into()),
            management_api_key_env: None,
            monthly_limit: None,
        });
        assert!(config.has_inline_secrets());
    }

    #[cfg(unix)]
    #[test]
    fn every_named_inline_api_key_receives_config_file_protection() {
        for vendor in Config::API_KEY_ACCOUNT_VENDORS {
            let section = vendor.config_section();
            let config: Config = toml::from_str(&format!(
                "[[{section}.accounts]]\nlabel = \"work\"\napi_key = \"<redacted>\"\n"
            ))
            .unwrap();
            assert!(config.has_inline_secrets(), "{vendor:?}");
        }
    }

    /// `has_inline_secrets` lists the fields by hand, and Ollama's was missed
    /// once. Walk every vendor instead: whatever `inline_api_key` resolves as
    /// a key must also put the config file under 0600 protection.
    #[cfg(unix)]
    #[test]
    fn every_inline_api_key_receives_config_file_protection() {
        for &vendor in VendorId::all() {
            let section = vendor.config_section();
            let config: Config =
                toml::from_str(&format!("[{section}]\napi_key = \"<redacted>\"\n")).unwrap();
            if config.inline_api_key(vendor).is_some() {
                assert!(config.has_inline_secrets(), "{vendor:?}");
            }
        }
    }

    #[test]
    fn missing_file_uses_defaults() {
        let path = std::path::Path::new("/tmp/does-not-exist-ai-usagebar-test");
        let c = Config::load_from(path).unwrap();
        assert!(c.is_enabled(VendorId::Anthropic));
    }

    #[test]
    fn parses_full_config() {
        let f = write_toml(
            r#"
            [anthropic]
            enabled = true

            [openai]
            enabled = false
            admin_key_env = "MY_ADMIN_KEY"

            [zai]
            enabled = true
            api_key_env = "MY_ZAI"
            plan_tier = "pro"

            [openrouter]
            enabled = false
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        assert!(c.is_enabled(VendorId::Anthropic));
        assert!(!c.is_enabled(VendorId::Openai));
        assert!(c.is_enabled(VendorId::Zai));
        assert!(!c.is_enabled(VendorId::Openrouter));
        assert_eq!(c.openai.admin_key_env, "MY_ADMIN_KEY");
        assert_eq!(c.zai.api_key_env, "MY_ZAI");
        assert_eq!(c.zai.plan_tier.as_deref(), Some("pro"));
        assert!(c.openrouter.accounts.is_empty());
        assert!(c.openrouter.show_default_account);
    }

    #[test]
    fn partial_config_falls_back_to_defaults() {
        let f = write_toml(
            r#"[openai]
enabled = false
"#,
        );
        let c = Config::load_from(f.path()).unwrap();
        assert!(!c.is_enabled(VendorId::Openai));
        // Other vendors keep their defaults.
        assert!(c.is_enabled(VendorId::Anthropic));
        assert_eq!(c.openai.admin_key_env, "OPENAI_ADMIN_KEY");
    }

    #[test]
    fn malformed_toml_returns_error() {
        let f = write_toml("this is not = = valid");
        assert!(Config::load_from(f.path()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn load_from_tightens_world_readable_config_with_inline_api_key() {
        let file = write_toml("[zai]\napi_key = \"test-inline-key\"\n");
        std::fs::set_permissions(file.path(), std::fs::Permissions::from_mode(0o644)).unwrap();

        Config::load_from(file.path()).unwrap();

        assert_eq!(
            std::fs::metadata(file.path()).unwrap().mode() & 0o777,
            0o600
        );
    }

    #[cfg(unix)]
    #[test]
    fn load_from_leaves_world_readable_config_without_inline_api_keys_unchanged() {
        let file = write_toml("[zai]\napi_key_env = \"TEST_ZAI_API_KEY\"\n");
        std::fs::set_permissions(file.path(), std::fs::Permissions::from_mode(0o644)).unwrap();

        Config::load_from(file.path()).unwrap();

        assert_eq!(
            std::fs::metadata(file.path()).unwrap().mode() & 0o777,
            0o644
        );
    }

    #[cfg(unix)]
    #[test]
    fn inline_key_permission_decision_requires_tightening_for_group_or_other_bits() {
        assert_eq!(
            inline_key_permission_decision(0o600),
            InlineKeyPermissionDecision::Ok
        );
        assert_eq!(
            inline_key_permission_decision(0o640),
            InlineKeyPermissionDecision::Tighten
        );
        assert_eq!(
            inline_key_permission_decision(0o604),
            InlineKeyPermissionDecision::Tighten
        );
    }

    #[test]
    fn monthly_limit_is_rejected_on_other_api_key_accounts() {
        let config: Config = toml::from_str(
            "[[deepseek.accounts]]\nlabel = \"work\"\napi_key_env = \"DS_WORK\"\nmonthly_limit = 5\n",
        )
        .unwrap();
        let err = config.validate().unwrap_err().to_string();
        assert!(
            err.contains("only supported on [[anthropic_api.accounts]]"),
            "{err}"
        );
    }

    #[test]
    fn anthropic_api_monthly_limit_must_be_positive_and_finite() {
        for value in ["0", "-1", "inf", "nan"] {
            let file = write_toml(&format!("[anthropic_api]\nmonthly_limit = {value}\n"));
            let error = Config::load_from(file.path()).unwrap_err().to_string();
            assert!(error.contains("monthly_limit"), "value {value}: {error}");
        }

        let file = write_toml("[anthropic_api]\nmonthly_limit = 1000\n");
        assert_eq!(
            Config::load_from(file.path())
                .unwrap()
                .anthropic_api
                .monthly_limit,
            Some(1000.0)
        );
    }

    #[test]
    fn display_limit_must_be_positive_and_finite_on_every_balance_vendor() {
        // `[openrouter]` is absent on purpose: it has no `display_limit`.
        for section in ["deepseek", "kilo", "novita", "moonshot", "grok"] {
            for value in ["0", "-1", "inf", "nan"] {
                let file = write_toml(&format!("[{section}]\ndisplay_limit = {value}\n"));
                let error = Config::load_from(file.path()).unwrap_err().to_string();
                assert!(
                    error.contains(&format!("[{section}] display_limit")),
                    "{section} = {value}: {error}"
                );
            }
            let file = write_toml(&format!("[{section}]\ndisplay_limit = 200\n"));
            let config = Config::load_from(file.path()).unwrap();
            assert_eq!(
                config.display_prefs(vendor_of(section)).display_limit,
                Some(200.0),
                "{section}"
            );
        }
    }

    /// No baked-in tank: a vendor nobody configured has no denominator.
    #[test]
    fn display_limit_is_absent_until_the_user_states_one() {
        let config = Config::default();
        for vendor in VendorId::all() {
            assert_eq!(
                config.display_prefs(*vendor).display_limit,
                None,
                "{vendor:?}"
            );
        }
    }

    /// A balance vendor headlines its money; a vendor with a denominator of its
    /// own headlines the percentage. Everything else keeps the quota default.
    #[test]
    fn the_default_headline_follows_the_kind_of_vendor() {
        let config = Config::default();
        for vendor in [
            VendorId::Deepseek,
            VendorId::Kilo,
            VendorId::Novita,
            VendorId::Moonshot,
            VendorId::Grok,
        ] {
            assert_eq!(
                config.display_prefs(vendor).headline,
                Headline::Amount,
                "{vendor:?}"
            );
        }
        assert_eq!(
            config.display_prefs(VendorId::Openrouter).headline,
            Headline::Percent
        );
        assert_eq!(
            config.display_prefs(VendorId::Anthropic),
            DisplayPrefs::default()
        );
    }

    #[test]
    fn the_headline_is_configurable_per_vendor_and_a_typo_is_loud() {
        let file = write_toml("[deepseek]\nheadline = \"percent\"\n");
        assert_eq!(
            Config::load_from(file.path())
                .unwrap()
                .display_prefs(VendorId::Deepseek)
                .headline,
            Headline::Percent
        );

        let file = write_toml("[openrouter]\nheadline = \"amount\"\n");
        assert_eq!(
            Config::load_from(file.path())
                .unwrap()
                .display_prefs(VendorId::Openrouter)
                .headline,
            Headline::Amount
        );

        let file = write_toml("[deepseek]\nheadline = \"dollars\"\n");
        let error = Config::load_from(file.path()).unwrap_err().to_string();
        assert!(error.contains("headline"), "{error}");
    }

    #[test]
    fn deepseek_currency_survives_loading_and_unrelated_settings_edits() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        use crate::deepseek::types::CurrencyPreference::{Cny, Usd};
        for (currency, expected) in [("USD", Usd), ("cny", Cny), (" CnY ", Cny)] {
            let section = format!(
                "[deepseek]\ncurrency = {currency:?} # balance units\ndisplay_limit = 200\n"
            );
            std::fs::write(&path, &section).unwrap();
            let loaded = RuntimeConfig::load_from(&path).unwrap();
            assert_eq!(loaded.preferences.deepseek_currency, Some(expected));

            set_tray_value(&path, "refresh_minutes", Some(10.into())).unwrap();
            assert!(std::fs::read_to_string(&path).unwrap().contains(&section));
            let reloaded = RuntimeConfig::load_from(&path).unwrap();
            assert_eq!(reloaded.preferences.deepseek_currency, Some(expected));
            assert_eq!(reloaded.deepseek.display_limit, Some(200.0));
            assert_eq!(reloaded.tray.refresh_minutes(), 10);
        }
    }

    #[test]
    fn deepseek_currency_rejects_unsupported_config_values() {
        for currency in ["", " ", "EUR", "auto", "CNYY"] {
            let file = write_toml(&format!("[deepseek]\ncurrency = {currency:?}\n"));
            let error = Config::load_from(file.path()).unwrap_err().to_string();
            assert!(error.contains("[deepseek] currency"), "{error}");
        }
    }

    #[test]
    fn deepseek_currency_rejects_non_string_without_quoting_the_config() {
        let file = write_toml("[deepseek]\napi_key = 'test-only-inline-value'\ncurrency = 42\n");
        let error = Config::load_from(file.path()).unwrap_err().to_string();
        assert!(error.contains("deepseek.currency"), "{error}");
        assert!(!error.contains("test-only-inline-value"), "{error}");
    }

    #[test]
    fn deepseek_without_currency_has_no_explicit_preference() {
        let file = write_toml("[deepseek]\nenabled = true\n");
        let loaded = RuntimeConfig::load_from(file.path()).unwrap();
        assert_eq!(loaded.preferences.deepseek_currency, None);
        assert!(loaded.deepseek.enabled);
    }

    /// `[openrouter]` has no tank at all. The API reports credits purchased, so
    /// there is nothing to fall back to — and in the one case where a tank
    /// would not be ignored (a free-tier account with `total_credits == 0`)
    /// honouring it would put "0%" on the bar for an account with money in it,
    /// because the percentage comes from the snapshot, not from the tank.
    #[test]
    fn openrouter_has_no_display_limit_to_be_ignored() {
        let file = write_toml("[openrouter]\ndisplay_limit = 200\nheadline = \"percent\"\n");
        let config = Config::load_from(file.path()).unwrap();
        let prefs = config.display_prefs(VendorId::Openrouter);
        assert_eq!(prefs.display_limit, None);
        assert_eq!(prefs.headline, Headline::Percent);
    }

    /// Setting a tank does not move the money off the bar by itself; the two
    /// are independent choices.
    #[test]
    fn a_display_limit_alone_leaves_the_headline_where_it_was() {
        let file = write_toml("[deepseek]\ndisplay_limit = 200\n");
        let prefs = Config::load_from(file.path())
            .unwrap()
            .display_prefs(VendorId::Deepseek);
        assert_eq!(prefs.display_limit, Some(200.0));
        assert_eq!(prefs.headline, Headline::Amount);
    }

    fn vendor_of(section: &str) -> VendorId {
        VendorId::all()
            .iter()
            .copied()
            .find(|vendor| vendor.config_section() == section)
            .unwrap_or_else(|| panic!("no vendor for [{section}]"))
    }

    #[test]
    fn minimax_region_accepts_only_known_instances() {
        for region in ["global", "GLOBAL", "cn", "CN"] {
            let file = write_toml(&format!("[minimax]\nregion = {region:?}\n"));
            assert_eq!(
                Config::load_from(file.path()).unwrap().minimax.region,
                region
            );
        }

        for region in ["", "china", "us"] {
            let file = write_toml(&format!("[minimax]\nregion = {region:?}\n"));
            let error = Config::load_from(file.path()).unwrap_err().to_string();
            assert!(error.contains("[minimax] region"), "{error}");
        }
    }

    #[test]
    fn kimi_region_accepts_auto_and_both_deployments() {
        for region in ["auto", "AUTO", "cn", "mainland-cn", "global"] {
            let file = write_toml(&format!("[kimi]\nregion = {region:?}\n"));
            assert_eq!(Config::load_from(file.path()).unwrap().kimi.region, region);
        }

        for region in ["", "us", "oversea"] {
            let file = write_toml(&format!("[kimi]\nregion = {region:?}\n"));
            let error = Config::load_from(file.path()).unwrap_err().to_string();
            assert!(error.contains("[kimi] region"), "{error}");
        }
    }

    #[test]
    fn kimi_defaults_to_auto_region_and_no_credential_override() {
        let defaults = KimiConfig::default();
        assert_eq!(defaults.region, "auto");
        assert_eq!(defaults.credentials_path, None);
        assert!(!defaults.enabled);
    }

    #[test]
    fn kimi_credentials_path_expands_a_tilde() {
        let file = write_toml("[kimi]\ncredentials_path = \"~/kimi/creds.json\"\n");
        let path = Config::load_from(file.path())
            .unwrap()
            .kimi
            .credentials_path
            .unwrap();
        assert!(!path.starts_with("~"), "{}", path.display());
        assert!(path.ends_with("kimi/creds.json"), "{}", path.display());
    }

    #[test]
    fn grokbot_is_opt_in_and_takes_no_api_key() {
        let defaults = GrokbotConfig::default();
        assert!(!defaults.enabled);
        assert_eq!(defaults.secrets_path, None);
        // No key surface of any kind: the app's own session is the login.
        let config = Config::default();
        assert_eq!(config.api_key_env_for(VendorId::Grokbot), "");
        assert_eq!(config.inline_api_key(VendorId::Grokbot), None);

        let file = write_toml("[grokbot]\nenabled = true\n");
        let config = Config::load_from(file.path()).unwrap();
        assert!(config.is_enabled(VendorId::Grokbot));
        assert!(config.enabled_vendors().contains(&VendorId::Grokbot));
    }

    #[test]
    fn grokbot_secrets_path_expands_a_tilde() {
        let file = write_toml("[grokbot]\nsecrets_path = \"~/gb/secrets.json\"\n");
        let path = Config::load_from(file.path())
            .unwrap()
            .grokbot
            .secrets_path
            .unwrap();
        assert!(!path.starts_with("~"), "{}", path.display());
        assert!(path.ends_with("gb/secrets.json"), "{}", path.display());
    }

    #[test]
    fn modelstudio_is_opt_in_and_takes_no_api_key() {
        let defaults = ModelStudioConfig::default();
        assert!(!defaults.enabled);
        assert_eq!(defaults.config_dir, None);
        // No key surface of any kind: the bl CLI's console session is the login.
        let config = Config::default();
        assert_eq!(config.api_key_env_for(VendorId::ModelStudio), "");
        assert_eq!(config.inline_api_key(VendorId::ModelStudio), None);

        let file = write_toml("[modelstudio]\nenabled = true\n");
        let config = Config::load_from(file.path()).unwrap();
        assert!(config.is_enabled(VendorId::ModelStudio));
        assert!(config.enabled_vendors().contains(&VendorId::ModelStudio));
    }

    #[test]
    fn modelstudio_config_dir_expands_a_tilde() {
        let file = write_toml("[modelstudio]\nconfig_dir = \"~/bl\"\n");
        let path = Config::load_from(file.path())
            .unwrap()
            .modelstudio
            .config_dir
            .unwrap();
        assert!(!path.starts_with("~"), "{}", path.display());
        assert!(path.ends_with("bl"), "{}", path.display());
    }

    #[test]
    fn droid_is_opt_in_and_takes_no_api_key() {
        let defaults = DroidConfig::default();
        assert!(!defaults.enabled);
        assert!(!defaults.cli_renewal);
        assert_eq!(defaults.cli_path, None);

        let config = Config::default();
        assert_eq!(config.api_key_env_for(VendorId::Droid), "");
        assert_eq!(config.inline_api_key(VendorId::Droid), None);

        let file = write_toml("[droid]\nenabled = true\n");
        let config = Config::load_from(file.path()).unwrap();
        assert!(config.is_enabled(VendorId::Droid));
        assert!(config.enabled_vendors().contains(&VendorId::Droid));
    }

    #[test]
    fn devin_is_opt_in_and_takes_no_api_key() {
        let defaults = DevinConfig::default();
        assert!(!defaults.enabled);
        assert_eq!(defaults.credentials_path, None);

        let config = Config::default();
        assert_eq!(config.api_key_env_for(VendorId::Devin), "");
        assert_eq!(config.inline_api_key(VendorId::Devin), None);

        let file = write_toml("[devin]\nenabled = true\n");
        let config = Config::load_from(file.path()).unwrap();
        assert!(config.is_enabled(VendorId::Devin));
        assert!(config.enabled_vendors().contains(&VendorId::Devin));
    }

    #[test]
    fn devin_credentials_path_expands_a_tilde() {
        let file = write_toml("[devin]\ncredentials_path = \"~/devin/credentials.toml\"\n");
        let path = Config::load_from(file.path())
            .unwrap()
            .devin
            .credentials_path
            .unwrap();
        assert!(!path.starts_with("~"), "{}", path.display());
        assert!(
            path.ends_with("devin/credentials.toml"),
            "{}",
            path.display()
        );
    }

    #[test]
    fn devin_without_accounts_resolves_the_singular_path() {
        let explicit = DevinConfig {
            credentials_path: Some(PathBuf::from("/tmp/devin/credentials.toml")),
            ..DevinConfig::default()
        };
        assert_eq!(
            explicit.resolve_credentials_path(None).unwrap(),
            PathBuf::from("/tmp/devin/credentials.toml")
        );
    }

    #[test]
    fn devin_named_accounts_resolve_their_own_credentials_file() {
        let config: Config = toml::from_str(
            r#"
            [devin]
            credentials_path = "/tmp/personal/credentials.toml"
            [[devin.accounts]]
            label = "work"
            credentials_path = "/tmp/work/credentials.toml"
            "#,
        )
        .unwrap();

        assert_eq!(
            config.devin.resolve_credentials_path(Some("work")).unwrap(),
            PathBuf::from("/tmp/work/credentials.toml")
        );
        assert_eq!(
            config.devin.resolve_credentials_path(None).unwrap(),
            PathBuf::from("/tmp/personal/credentials.toml")
        );
    }

    #[test]
    fn devin_named_accounts_reject_an_unregistered_label() {
        let config = DevinConfig {
            accounts: vec![crate::config::DevinAccount {
                label: "work".into(),
                credentials_path: PathBuf::from("/tmp/work/credentials.toml"),
            }],
            ..DevinConfig::default()
        };
        let err = config
            .resolve_credentials_path(Some("nope"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("nope"), "{err}");
        assert!(err.contains("[[devin.accounts]]"), "{err}");
    }

    #[test]
    fn devin_account_credentials_paths_are_tilde_expanded_on_load() {
        let f = write_toml(
            r#"
            [[devin.accounts]]
            label = "work"
            credentials_path = "~/.devin-work/credentials.toml"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        let home = crate::cache::home_dir().unwrap();
        assert_eq!(
            c.devin.accounts[0].credentials_path,
            home.join(".devin-work/credentials.toml")
        );
    }

    #[test]
    fn devin_rejects_duplicate_account_labels() {
        let f = write_toml(
            r#"
            [[devin.accounts]]
            label = "work"
            credentials_path = "/tmp/work1/credentials.toml"
            [[devin.accounts]]
            label = "work"
            credentials_path = "/tmp/work2/credentials.toml"
            "#,
        );
        let err = Config::load_from(f.path()).unwrap_err().to_string();
        assert!(
            err.contains("duplicate devin account label \"work\""),
            "{err}"
        );
    }

    #[test]
    fn devin_rejects_invalid_account_labels() {
        let f = write_toml(
            r#"
            [[devin.accounts]]
            label = "../bad"
            credentials_path = "/tmp/bad/credentials.toml"
            "#,
        );
        assert!(Config::load_from(f.path()).is_err());
    }

    #[test]
    fn fireworks_requires_an_explicit_account_and_never_enables_itself() {
        let vendor = VendorId::Fireworks;
        let defaults = Config::default();
        assert!(!defaults.is_enabled(vendor));
        assert!(!vendor.auto_detectable());
        assert_eq!(defaults.api_key_env_for(vendor), "FIREWORKS_API_KEY");
        let config = Config::load_from(
            write_toml("[fireworks]\nenabled = true\naccount_id = 'my-account'\napi_key_env = ''\napi_key = 'test-key'\n").path(),
        ).unwrap();
        assert!(config.is_enabled(vendor));
        #[cfg(unix)]
        assert!(config.has_inline_secrets());
        assert_eq!(config.fireworks.account_id.as_deref(), Some("my-account"));
        assert_eq!(
            config.resolve_account_api_key_for(vendor, None).unwrap(),
            "test-key"
        );
        let invalid = write_toml("[fireworks]\naccount_id = 'not/a-segment'\n");
        assert!(Config::load_from(invalid.path()).is_err());
    }

    #[test]
    fn venice_is_opt_in_and_resolves_its_inline_key() {
        let vendor = VendorId::Venice;
        assert!(!Config::default().is_enabled(vendor));
        assert!(!vendor.auto_detectable());
        assert_eq!(Config::default().api_key_env_for(vendor), "VENICE_API_KEY");
        let config: Config = toml::from_str(
            "[venice]\nenabled = true\napi_key_env = \"\"\napi_key = \"example-key\"",
        )
        .unwrap();
        assert!(config.is_enabled(vendor));
        assert_eq!(
            config.resolve_account_api_key_for(vendor, None).unwrap(),
            "example-key"
        );
        #[cfg(unix)]
        assert!(config.has_inline_secrets());
    }

    #[test]
    fn bf16_is_opt_in_and_resolves_its_inline_key() {
        let vendor = VendorId::Bf16;
        assert!(!Config::default().is_enabled(vendor));
        assert!(!vendor.auto_detectable());
        assert_eq!(Config::default().api_key_env_for(vendor), "BF16_API_KEY");
        let config: Config =
            toml::from_str("[bf16]\nenabled = true\napi_key_env = \"\"\napi_key = \"example-key\"")
                .unwrap();
        assert!(config.is_enabled(vendor));
        assert_eq!(
            config.resolve_account_api_key_for(vendor, None).unwrap(),
            "example-key"
        );
        #[cfg(unix)]
        assert!(config.has_inline_secrets());
    }

    #[test]
    fn openkodo_is_opt_in_and_resolves_its_inline_key() {
        let vendor = VendorId::OpenKodo;
        assert!(!Config::default().is_enabled(vendor));
        assert!(!vendor.auto_detectable());
        assert_eq!(
            Config::default().api_key_env_for(vendor),
            "OPENKODO_API_KEY"
        );
        let config: Config = toml::from_str(
            "[openkodo]\nenabled = true\napi_key_env = \"\"\napi_key = \"example-key\"",
        )
        .unwrap();
        assert!(config.is_enabled(vendor));
        assert_eq!(
            config.resolve_account_api_key_for(vendor, None).unwrap(),
            "example-key"
        );
        #[cfg(unix)]
        assert!(config.has_inline_secrets());
    }

    #[test]
    fn martllm_is_opt_in_and_resolves_its_inline_key() {
        let vendor = VendorId::MartLlm;
        let defaults = Config::default();
        assert!(!defaults.is_enabled(vendor));
        assert_eq!(defaults.api_key_env_for(vendor), "MARTLLM_API_KEY");
        let file =
            write_toml("[martllm]\nenabled = true\napi_key_env = \"\"\napi_key = \"test-key\"\n");
        let config = Config::load_from(file.path()).unwrap();
        assert!(config.is_enabled(vendor));
        #[cfg(unix)]
        assert!(config.has_inline_secrets());
        assert_eq!(
            config.resolve_account_api_key_for(vendor, None).unwrap(),
            "test-key"
        );
    }

    #[test]
    fn lyceum_is_opt_in_and_uses_shared_api_key_account_resolution() {
        let defaults = LyceumConfig::default();
        assert!(!defaults.enabled);
        assert_eq!(defaults.api_key_env, "LYCEUM_API_KEY");
        let override_file = write_toml("[lyceum]\napi_key_env = \"LYCEUM_CUSTOM_TEST_KEY\"\n");
        let override_config = Config::load_from(override_file.path()).unwrap();
        assert_eq!(
            override_config.api_key_env_for(VendorId::Lyceum),
            "LYCEUM_CUSTOM_TEST_KEY"
        );
        let file = write_toml(
            r#"[lyceum]
enabled = true
api_key_env = ""
api_key = "synthetic-inline"
[[lyceum.accounts]]
label = "work"
api_key = "synthetic-account"
"#,
        );
        let config = Config::load_from(file.path()).unwrap();
        assert!(config.is_enabled(VendorId::Lyceum));
        assert_eq!(config.api_key_env_for(VendorId::Lyceum), "");
        assert_eq!(
            config
                .resolve_account_api_key_for(VendorId::Lyceum, None)
                .unwrap(),
            "synthetic-inline"
        );
        assert_eq!(
            config
                .resolve_account_api_key_for(VendorId::Lyceum, Some("work"))
                .unwrap(),
            "synthetic-account"
        );
    }

    #[test]
    fn optional_api_key_reports_absence_instead_of_failing() {
        assert_eq!(
            optional_api_key("9INVALID", Some("inline")),
            Some("inline".to_string())
        );
        assert_eq!(optional_api_key("9INVALID", None), None);
        assert_eq!(optional_api_key("9INVALID", Some("")), None);
    }

    #[test]
    fn optional_api_key_prefers_env_and_falls_through_to_inline() {
        let from_env = |name: &str| (name == "TEST_API_KEY").then(|| "from-env".to_string());
        assert_eq!(
            optional_api_key_with("TEST_API_KEY", Some("from-config"), from_env),
            Some("from-env".to_string())
        );
        assert_eq!(
            optional_api_key_with("TEST_API_KEY", Some("from-config"), |_| None),
            Some("from-config".to_string())
        );
        assert_eq!(
            optional_api_key_with("TEST_API_KEY", Some("from-config"), |_| {
                Some(String::new())
            }),
            Some("from-config".to_string())
        );
        assert_eq!(optional_api_key_with("TEST_API_KEY", None, |_| None), None);
    }

    #[test]
    fn context_monitor_is_opt_in_and_window_sizes_are_explicit() {
        let defaults = Config::default();
        assert!(!defaults.context.enabled);
        assert_eq!(
            defaults.context.window_tokens_for(Some("claude-test")),
            None
        );

        let file = write_toml(
            r#"
            [context]
            enabled = true
            context_window_tokens = 200000

            [context.model_context_window_tokens]
            claude-opus-1m = 1000000
            "claude exact id" = 300000
            "#,
        );
        let config = Config::load_from(file.path()).unwrap();
        assert!(config.context.enabled);
        assert_eq!(
            config.context.window_tokens_for(Some("claude-opus-1m")),
            Some(1_000_000)
        );
        assert_eq!(
            config.context.window_tokens_for(Some("claude exact id")),
            Some(300_000)
        );
        assert_eq!(
            config.context.window_tokens_for(Some("another-model")),
            Some(200_000)
        );
    }

    #[test]
    fn context_layout_defaults_to_full_and_parses_each_variant() {
        assert_eq!(Config::default().context.layout, ContextLayout::Full);
        for (text, want) in [
            ("full", ContextLayout::Full),
            ("split", ContextLayout::Split),
            ("bottom", ContextLayout::Bottom),
        ] {
            let file = write_toml(&format!("[context]\nlayout = \"{text}\"\n"));
            assert_eq!(Config::load_from(file.path()).unwrap().context.layout, want);
        }
        let file = write_toml("[context]\nlayout = \"floating\"\n");
        assert!(
            Config::load_from(file.path()).is_err(),
            "an unknown layout must be rejected, not silently defaulted"
        );
    }

    #[test]
    fn provider_status_is_on_unless_switched_off() {
        assert!(Config::default().ui.provider_status());
        let on = write_toml("[ui]\nprovider_status = true\n");
        assert!(Config::load_from(on.path()).unwrap().ui.provider_status());
        let off = write_toml("[ui]\nprovider_status = false\n");
        assert!(!Config::load_from(off.path()).unwrap().ui.provider_status());
    }

    #[test]
    fn vendor_box_defaults_to_sidebar_and_parses_each_variant() {
        assert_eq!(Config::default().ui.vendor_box(), VendorBoxStyle::Sidebar);
        for (text, want) in [
            ("sidebar", VendorBoxStyle::Sidebar),
            ("navbar", VendorBoxStyle::Navbar),
            ("none", VendorBoxStyle::None),
        ] {
            let file = write_toml(&format!("[ui]\nvendor_box = \"{text}\"\n"));
            assert_eq!(
                Config::load_from(file.path()).unwrap().ui.vendor_box(),
                want
            );
        }
        let file = write_toml("[ui]\nvendor_box = \"floating\"\n");
        assert!(
            Config::load_from(file.path()).is_err(),
            "an unknown vendor_box style must be rejected, not silently defaulted"
        );
    }

    #[test]
    fn context_window_sizes_must_be_nonzero_and_model_ids_nonempty() {
        for source in [
            "[context]\ncontext_window_tokens = 0\n",
            "[context.model_context_window_tokens]\nclaude = 0\n",
            "[context.model_context_window_tokens]\n\" \" = 200000\n",
        ] {
            let file = write_toml(source);
            let error = Config::load_from(file.path()).unwrap_err().to_string();
            assert!(error.contains("context"), "{error}");
        }
    }

    // serial guard for env-var manipulation tests so they don't race
    fn env_guard() -> std::sync::MutexGuard<'static, ()> {
        static M: std::sync::Mutex<()> = std::sync::Mutex::new(());
        M.lock().unwrap_or_else(|p| p.into_inner())
    }

    #[test]
    fn resolve_api_key_prefers_env_over_inline() {
        let _g = env_guard();
        // Use a unique env var name so we don't clobber test parallelism.
        let var = "AI_USAGEBAR_TEST_ENV_WINS";
        // SAFETY: tests are single-threaded under env_guard.
        unsafe { std::env::set_var(var, "from-env") };
        let got = resolve_api_key("Zai", var, Some("from-inline")).unwrap();
        unsafe { std::env::remove_var(var) };
        assert_eq!(got, "from-env");
    }

    #[test]
    fn resolve_api_key_falls_back_to_inline() {
        let _g = env_guard();
        let var = "AI_USAGEBAR_TEST_INLINE_FALLBACK";
        unsafe { std::env::remove_var(var) };
        let got = resolve_api_key("Zai", var, Some("inline-key")).unwrap();
        assert_eq!(got, "inline-key");
    }

    #[test]
    fn copilot_token_prefers_explicit_environment_over_gh_cli() {
        struct NeverRun;
        impl crate::copilot::credentials::GhAuthTokenRunner for NeverRun {
            fn run(
                &self,
                _: &crate::copilot::credentials::GhAuthTokenCommand,
            ) -> std::io::Result<crate::copilot::credentials::GhAuthTokenOutput> {
                panic!("environment override must not invoke gh")
            }
        }

        let token = CopilotConfig::default()
            .resolve_token_with(
                |name| (name == "GITHUB_COPILOT_TOKEN").then(|| "from-environment".into()),
                &NeverRun,
                None,
            )
            .unwrap();
        assert_eq!(token, "from-environment");
    }

    /// `--account` names a `gh` login; `GITHUB_COPILOT_TOKEN` names nothing.
    /// Honoring both would label one account's quota with another's name, so
    /// the combination is refused rather than silently resolved either way.
    #[test]
    fn copilot_rejects_an_environment_override_combined_with_a_named_account() {
        struct NeverRun;
        impl crate::copilot::credentials::GhAuthTokenRunner for NeverRun {
            fn run(
                &self,
                _: &crate::copilot::credentials::GhAuthTokenCommand,
            ) -> std::io::Result<crate::copilot::credentials::GhAuthTokenOutput> {
                panic!("the conflict must be refused before gh runs")
            }
        }
        let config = CopilotConfig {
            accounts: vec![CopilotAccount {
                label: "work".into(),
                user: "octocat".into(),
            }],
            ..CopilotConfig::default()
        };
        let error = config
            .resolve_token_with(
                |name| (name == "GITHUB_COPILOT_TOKEN").then(|| "from-environment".into()),
                &NeverRun,
                Some("work"),
            )
            .unwrap_err()
            .to_string();
        assert!(error.contains("GITHUB_COPILOT_TOKEN is set"), "{error}");
        assert!(error.contains("work"), "{error}");
    }

    /// An unknown label must not fall back to the active `gh` account: that
    /// would report some other account's quota under the requested name.
    #[test]
    fn copilot_unknown_account_label_errors_listing_the_known_ones() {
        let config = CopilotConfig {
            accounts: vec![CopilotAccount {
                label: "work".into(),
                user: "octocat".into(),
            }],
            ..CopilotConfig::default()
        };
        assert_eq!(config.resolve_user(None).unwrap(), None);
        assert_eq!(config.resolve_user(Some("work")).unwrap(), Some("octocat"));
        let error = config
            .resolve_user(Some("personal"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("personal"), "{error}");
        assert!(error.contains("work"), "{error}");

        // With no accounts array at all, say so instead of listing nothing.
        let error = CopilotConfig::default()
            .resolve_user(Some("work"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("no accounts array"), "{error}");
    }

    /// Back-compat: an existing single-account config keeps the default tab
    /// and resolves exactly as before.
    #[test]
    fn copilot_defaults_keep_the_unnamed_account_visible() {
        let config = CopilotConfig::default();
        assert!(config.show_default_account);
        assert!(config.accounts.is_empty());
        assert!(!config.enabled, "Copilot stays opt-in");
    }

    #[test]
    fn copilot_token_uses_injected_gh_cli_and_hides_failure_output() {
        struct FailedGh;
        impl crate::copilot::credentials::GhAuthTokenRunner for FailedGh {
            fn run(
                &self,
                _: &crate::copilot::credentials::GhAuthTokenCommand,
            ) -> std::io::Result<crate::copilot::credentials::GhAuthTokenOutput> {
                Ok(crate::copilot::credentials::GhAuthTokenOutput {
                    success: false,
                    stdout: b"never-echo-gh-output".to_vec(),
                })
            }
        }
        let error = CopilotConfig::default()
            .resolve_token_with(|_| None, &FailedGh, None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("gh auth login --web"));
        assert!(!error.contains("never-echo-gh-output"));
    }

    #[test]
    fn resolve_api_key_errors_when_both_missing() {
        let _g = env_guard();
        let var = "AI_USAGEBAR_TEST_BOTH_MISSING";
        unsafe { std::env::remove_var(var) };
        let err = resolve_api_key("Zai", var, None).unwrap_err();
        match err {
            crate::error::AppError::Credentials(msg) => {
                assert!(
                    msg.contains("api_key"),
                    "error should suggest config field: {msg}"
                );
            }
            other => panic!("expected Credentials error, got {other:?}"),
        }
    }

    #[test]
    fn resolve_api_key_uses_exact_opencode_go_section_name() {
        let _g = env_guard();
        unsafe { std::env::remove_var("OPENCODE_GO_API_KEY") };
        let err = resolve_api_key("OpenCode Go", "OPENCODE_GO_API_KEY", None).unwrap_err();
        let message = err.to_string();
        assert!(
            message.contains("[opencode-go]"),
            "wrong section hint: {message}"
        );
        assert!(
            !message.contains("[opencode go]"),
            "wrong section hint: {message}"
        );
    }

    fn path_override_guard() -> std::sync::MutexGuard<'static, ()> {
        static M: std::sync::Mutex<()> = std::sync::Mutex::new(());
        M.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Serializes the override tests *and* guarantees the process-wide
    /// override is dropped when the test ends — including via a panic, which
    /// a bare set/clear pair does not survive. A leaked override makes every
    /// later test in this process resolve a deleted temp file, turning one
    /// failure into a cascade of confusing sibling failures.
    struct ScopedPathOverride {
        _serial: std::sync::MutexGuard<'static, ()>,
    }

    impl Drop for ScopedPathOverride {
        fn drop(&mut self) {
            clear_override_path();
        }
    }

    fn scoped_path_override() -> ScopedPathOverride {
        ScopedPathOverride {
            _serial: path_override_guard(),
        }
    }

    #[test]
    fn override_path_wins_over_canonical_and_legacy() {
        let _scoped = scoped_path_override();
        let file = NamedTempFile::new().unwrap();
        set_override_path(file.path());
        assert_eq!(resolved_path().as_deref(), Some(file.path()));
        assert_eq!(config_path_hint(), file.path().display().to_string());
        clear_override_path();
        // The usual locations decide again once the override is gone.
        let p = resolved_path().expect("a config path must resolve");
        assert!(p.ends_with("config.toml"));
    }

    #[test]
    fn scoped_override_guard_clears_the_override_on_panic() {
        // Silence the simulated failure's hook output; the assertion below is
        // the real report.
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _scoped = scoped_path_override();
            set_override_path(std::path::Path::new("panicked-override.toml"));
            panic!("simulated mid-test failure");
        }))
        .is_err();
        std::panic::set_hook(hook);
        assert!(panicked, "the simulated failure must run");
        let _serial = path_override_guard();
        assert!(
            override_path().is_none(),
            "a panicking test must not leak the override into siblings"
        );
    }

    #[test]
    fn config_path_hint_ends_with_config_toml() {
        let _g = path_override_guard();
        // Platform-resolved (Linux/macOS/Windows), but always ends in the
        // config filename — the trailing segment is what messages rely on.
        assert!(config_path_hint().ends_with("config.toml"));
    }

    #[test]
    fn config_flag_value_splits_the_equals_form() {
        use std::ffi::OsStr;
        assert_eq!(
            config_flag_value(OsStr::new("--config=work.toml")).as_deref(),
            Some(std::path::Path::new("work.toml"))
        );
        assert_eq!(
            config_flag_value(OsStr::new("--config=")).as_deref(),
            Some(std::path::Path::new(""))
        );
        assert_eq!(config_flag_value(OsStr::new("--config")), None);
        assert_eq!(config_flag_value(OsStr::new("--config-file")), None);
        assert_eq!(config_flag_value(OsStr::new("account")), None);
    }

    /// The `--config=PATH` form must preserve a path the platform can store
    /// but UTF-8 cannot represent — `to_string_lossy` would replace the bad
    /// bytes with U+FFFD and produce a false "config file not found".
    #[cfg(unix)]
    #[test]
    fn config_flag_value_keeps_undecodable_bytes_intact() {
        use std::ffi::OsString;
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        let raw = OsString::from_vec(b"--config=caf\xe9.toml".to_vec());
        let value = config_flag_value(&raw).expect("prefix matches");
        assert_eq!(value.as_os_str().as_bytes(), b"caf\xe9.toml");
    }

    #[cfg(windows)]
    #[test]
    fn config_flag_value_keeps_lone_surrogates_intact() {
        use std::ffi::OsString;
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let mut wide: Vec<u16> = "--config=".encode_utf16().collect();
        wide.push(0xDC00); // lone low surrogate: not valid Unicode
        wide.extend("x.toml".encode_utf16());
        let raw = OsString::from_wide(&wide);
        let value = config_flag_value(&raw).expect("prefix matches");
        let mut expected = vec![0xDC00u16];
        expected.extend("x.toml".encode_utf16());
        assert_eq!(
            value.as_os_str().encode_wide().collect::<Vec<_>>(),
            expected
        );
    }

    #[test]
    fn resolve_api_key_treats_empty_env_as_unset() {
        let _g = env_guard();
        let var = "AI_USAGEBAR_TEST_EMPTY_ENV";
        unsafe { std::env::set_var(var, "") };
        let got = resolve_api_key("OpenRouter", var, Some("inline")).unwrap();
        unsafe { std::env::remove_var(var) };
        assert_eq!(got, "inline");
    }

    #[test]
    fn resolve_api_key_rejects_invalid_env_var_name_without_leaking_it() {
        let _g = env_guard();
        // Simulates a user accidentally pasting the key into api_key_env.
        let bad = "sk-kimi-very-real-looking-pasted-secret";
        let err = resolve_api_key("Kimi", bad, None).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("invalid") && msg.contains("api_key_env"),
            "error should explain misconfiguration: {msg}"
        );
        assert!(
            !msg.contains(bad),
            "error must not echo the misconfigured value: {msg}"
        );
        assert!(msg.contains("valid environment variable name"));
        assert!(
            msg.contains("[kimi]"),
            "error should point at the lowercase TOML section: {msg}"
        );
    }

    #[test]
    fn resolve_api_key_invalid_env_name_falls_back_to_inline() {
        let _g = env_guard();
        let got = resolve_api_key("Kimi", "sk-pasted-secret", Some("inline-key")).unwrap();
        assert_eq!(got, "inline-key");
    }

    #[test]
    fn resolve_api_key_never_leaks_valid_looking_configured_env_name() {
        let _g = env_guard();
        // This is syntactically a valid environment variable name, but could
        // be a pasted secret and must not be reflected in the error.
        let pasted_secret = "sk_pasted_secret";
        unsafe { std::env::remove_var(pasted_secret) };
        let err = resolve_api_key("Kimi", pasted_secret, None).unwrap_err();
        assert!(
            !err.to_string().contains(pasted_secret),
            "error must not echo configured api_key_env values"
        );
    }

    #[test]
    fn is_valid_env_var_name_rules() {
        // Valid: alphabetic or underscore first, then alnum/underscore.
        for valid in ["KIMI_API_KEY", "_PRIVATE", "a", "Z9", "MY_ZAI_2"] {
            assert!(is_valid_env_var_name(valid), "{valid} should be valid");
        }
        // Invalid: empty, digit-first, or shell-illegal characters.
        for invalid in ["", "9LIVES", "sk-kimi", "MY KEY", "A.B", "sk/k"] {
            assert!(
                !is_valid_env_var_name(invalid),
                "{invalid} should be invalid"
            );
        }
    }

    #[test]
    fn config_parses_with_inline_api_key_and_primary() {
        let f = write_toml(
            r#"
            [ui]
            primary = "openrouter"

            [zai]
            enabled = true
            api_key_env = "MY_ZAI"
            api_key = "sk-zai-inline"

            [openrouter]
            enabled = true
            api_key = "sk-or-inline"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        assert_eq!(c.ui.primary, Some(VendorId::Openrouter));
        assert_eq!(c.zai.api_key.as_deref(), Some("sk-zai-inline"));
        assert_eq!(c.openrouter.api_key.as_deref(), Some("sk-or-inline"));
    }

    #[test]
    fn openrouter_named_accounts_preserve_the_default_contract() {
        let f = write_toml(
            r#"
            [openrouter]
            enabled = true
            api_key_env = "AI_USAGEBAR_TEST_OR_DEFAULT"
            api_key = "default-inline"
            show_default_account = false

            [[openrouter.accounts]]
            label = "work"
            api_key_env = "OPENROUTER_WORK_API_KEY"

            [[openrouter.accounts]]
            label = "personal"
            api_key = "personal-inline"
            "#,
        );
        let _g = env_guard();
        unsafe { std::env::remove_var("AI_USAGEBAR_TEST_OR_DEFAULT") };
        let config = Config::load_from(f.path()).unwrap();
        assert!(!config.openrouter.show_default_account);
        assert_eq!(config.openrouter.accounts.len(), 2);
        assert_eq!(
            config
                .resolve_account_api_key_for(VendorId::Openrouter, None)
                .unwrap(),
            "default-inline"
        );
        assert_eq!(
            config
                .resolve_account_api_key_for(VendorId::Openrouter, Some("personal"))
                .unwrap(),
            "personal-inline"
        );
    }

    #[test]
    fn openrouter_named_accounts_reject_ambiguous_or_unsafe_labels() {
        for source in [
            r#"
            [[openrouter.accounts]]
            label = "work"
            api_key = "one"
            [[openrouter.accounts]]
            label = "work"
            api_key = "two"
            "#,
            r#"
            [[openrouter.accounts]]
            label = "../work"
            api_key = "one"
            "#,
            r#"
            [[openrouter.accounts]]
            label = "work"
            "#,
        ] {
            let f = write_toml(source);
            assert!(Config::load_from(f.path()).is_err(), "accepted {source}");
        }
    }

    #[test]
    fn openrouter_unknown_account_never_falls_back_to_default_key() {
        let mut config = Config::default();
        config.openrouter.api_key = Some("default-secret".into());
        config.openrouter.accounts.push(ApiKeyAccount {
            label: "work".into(),
            api_key_env: None,
            api_key: Some("work-secret".into()),
            management_api_key_env: None,
            monthly_limit: None,
        });
        let message = config
            .resolve_account_api_key_for(VendorId::Openrouter, Some("missing"))
            .unwrap_err()
            .to_string();
        assert!(message.contains("missing") && message.contains("work"));
        assert!(!message.contains("default-secret"));
        assert!(!message.contains("work-secret"));
    }

    #[test]
    fn openrouter_account_key_errors_do_not_echo_configured_values() {
        let mut config = Config::default();
        config.openrouter.accounts.push(ApiKeyAccount {
            label: "work".into(),
            api_key_env: Some("sk_pasted_secret".into()),
            api_key: None,
            management_api_key_env: None,
            monthly_limit: None,
        });
        let _g = env_guard();
        unsafe { std::env::remove_var("sk_pasted_secret") };
        let message = config
            .resolve_account_api_key_for(VendorId::Openrouter, Some("work"))
            .unwrap_err()
            .to_string();
        assert!(message.contains("[[openrouter.accounts]]"));
        assert!(!message.contains("sk_pasted_secret"));
    }

    #[test]
    fn openrouter_management_key_resolves_per_account_and_never_inherits() {
        let mut config = Config::default();
        config.openrouter.accounts = vec![
            ApiKeyAccount {
                label: "work".into(),
                api_key_env: None,
                api_key: Some("work-key".into()),
                management_api_key_env: Some("AI_USAGEBAR_TEST_OR_MGMT_WORK".into()),
                monthly_limit: None,
            },
            ApiKeyAccount {
                label: "plain".into(),
                api_key_env: None,
                api_key: Some("plain-key".into()),
                management_api_key_env: None,
                monthly_limit: None,
            },
        ];
        let _g = env_guard();
        unsafe { std::env::remove_var("OPENROUTER_MANAGEMENT_API_KEY") };
        unsafe { std::env::set_var("AI_USAGEBAR_TEST_OR_MGMT_WORK", "mgmt-work") };

        // The default account reads OPENROUTER_MANAGEMENT_API_KEY — unset here.
        assert_eq!(config.openrouter_management_key(None), None);
        // A named account with its own var resolves it.
        assert_eq!(
            config.openrouter_management_key(Some("work")).as_deref(),
            Some("mgmt-work")
        );
        // A named account without one resolves nothing, even when the default
        // account's var is set — accounts never inherit across identities.
        unsafe { std::env::set_var("OPENROUTER_MANAGEMENT_API_KEY", "mgmt-default") };
        assert_eq!(
            config.openrouter_management_key(None).as_deref(),
            Some("mgmt-default")
        );
        assert_eq!(config.openrouter_management_key(Some("plain")), None);
        // An unknown label resolves nothing rather than the default's key.
        assert_eq!(config.openrouter_management_key(Some("typo")), None);

        // The [openrouter] override renames the default account's var.
        config.openrouter.management_api_key_env = "AI_USAGEBAR_TEST_OR_MGMT_DEFAULT".into();
        unsafe { std::env::set_var("AI_USAGEBAR_TEST_OR_MGMT_DEFAULT", "mgmt-renamed") };
        assert_eq!(
            config.openrouter_management_key(None).as_deref(),
            Some("mgmt-renamed")
        );
        unsafe { std::env::remove_var("OPENROUTER_MANAGEMENT_API_KEY") };
        unsafe { std::env::remove_var("AI_USAGEBAR_TEST_OR_MGMT_WORK") };
        unsafe { std::env::remove_var("AI_USAGEBAR_TEST_OR_MGMT_DEFAULT") };
    }

    #[test]
    fn anthropic_api_accounts_parse_with_their_own_monthly_limit() {
        let config: Config = toml::from_str(
            r#"
[anthropic_api]
enabled = true
monthly_limit = 1000

[[anthropic_api.accounts]]
label = "work"
api_key_env = "ANTHROPIC_WORK_ADMIN_KEY"
monthly_limit = 500

[[anthropic_api.accounts]]
label = "side"
api_key = "sk-ant-admin01-side"
"#,
        )
        .unwrap();
        config.validate().unwrap();
        let accounts = config.api_key_accounts(VendorId::AnthropicApi).unwrap();
        assert_eq!(accounts.len(), 2);
        assert_eq!(accounts[0].label, "work");
        assert_eq!(accounts[0].monthly_limit, Some(500.0));
        assert_eq!(accounts[1].monthly_limit, None);
    }

    #[test]
    fn anthropic_api_account_limit_falls_back_to_the_section_limit() {
        let mut config = Config::default();
        config.anthropic_api.monthly_limit = Some(1000.0);
        config.anthropic_api.accounts = vec![
            ApiKeyAccount {
                label: "work".into(),
                api_key_env: None,
                api_key: Some("k".into()),
                management_api_key_env: None,
                monthly_limit: Some(500.0),
            },
            ApiKeyAccount {
                label: "side".into(),
                api_key_env: None,
                api_key: Some("k".into()),
                management_api_key_env: None,
                monthly_limit: None,
            },
        ];
        assert_eq!(config.anthropic_api_monthly_limit(None), Some(1000.0));
        assert_eq!(
            config.anthropic_api_monthly_limit(Some("work")),
            Some(500.0)
        );
        assert_eq!(
            config.anthropic_api_monthly_limit(Some("side")),
            Some(1000.0)
        );
    }

    #[test]
    fn anthropic_api_account_monthly_limit_must_be_positive_and_finite() {
        for value in ["0", "-5", "nan"] {
            let config: Config = toml::from_str(&format!(
                "[[anthropic_api.accounts]]\nlabel = \"work\"\napi_key = \"k\"\n\
                 monthly_limit = {value}\n"
            ))
            .unwrap();
            let message = config.validate().unwrap_err().to_string();
            assert!(message.contains("monthly_limit"), "{value}: {message}");
        }
    }

    #[test]
    fn anthropic_api_without_accounts_keeps_the_single_key_behavior() {
        let config: Config =
            toml::from_str("[anthropic_api]\nenabled = true\nmonthly_limit = 42\n").unwrap();
        config.validate().unwrap();
        assert!(config.anthropic_api.accounts.is_empty());
        assert!(config.show_default_api_key_account(VendorId::AnthropicApi));
        assert_eq!(config.anthropic_api_monthly_limit(None), Some(42.0));
    }

    #[test]
    fn anthropic_api_accounts_resolve_distinct_keys_and_missing_key_names_the_section() {
        let _g = env_guard();
        unsafe { std::env::set_var("AI_USAGEBAR_TEST_ANT_WORK", "sk-ant-admin01-work") };
        let mut config = Config::default();
        config.anthropic_api.api_key = Some("sk-ant-admin01-default".into());
        config.anthropic_api.api_key_env = "AI_USAGEBAR_TEST_ANT_UNSET".into();
        config.anthropic_api.accounts = vec![ApiKeyAccount {
            label: "work".into(),
            api_key_env: Some("AI_USAGEBAR_TEST_ANT_WORK".into()),
            api_key: None,
            management_api_key_env: None,
            monthly_limit: None,
        }];
        let id = VendorId::AnthropicApi;
        assert_eq!(
            config.resolve_account_api_key_for(id, None).unwrap(),
            "sk-ant-admin01-default"
        );
        assert_eq!(
            config
                .resolve_account_api_key_for(id, Some("work"))
                .unwrap(),
            "sk-ant-admin01-work"
        );
        let unknown = config
            .resolve_account_api_key_for(id, Some("nope"))
            .unwrap_err()
            .to_string();
        assert!(unknown.contains("[[anthropic_api.accounts]]"), "{unknown}");
        unsafe { std::env::remove_var("AI_USAGEBAR_TEST_ANT_WORK") };
    }

    #[test]
    fn every_api_key_account_vendor_validates_its_array_like_openrouter() {
        for vendor in Config::API_KEY_ACCOUNT_VENDORS {
            let section = vendor.config_section();
            let parse = |accounts: &str| -> Result<Config> {
                let config: Config =
                    toml::from_str(&format!("[{section}]\nenabled = true\n{accounts}")).unwrap();
                config.validate().map(|()| config)
            };
            let config = parse(&format!(
                "[[{section}.accounts]]\nlabel = \"work\"\napi_key = \"k\"\n"
            ))
            .unwrap();
            assert_eq!(
                config.api_key_accounts(vendor).unwrap().len(),
                1,
                "{vendor:?}"
            );
            assert!(config.show_default_api_key_account(vendor), "{vendor:?}");

            let duplicate = parse(&format!(
                "[[{section}.accounts]]\nlabel = \"work\"\napi_key = \"a\"\n\
                 [[{section}.accounts]]\nlabel = \"work\"\napi_key = \"b\"\n"
            ))
            .unwrap_err()
            .to_string();
            assert!(
                duplicate.contains(&format!("duplicate {section} account label")),
                "{duplicate}"
            );

            let keyless = parse(&format!("[[{section}.accounts]]\nlabel = \"work\"\n"))
                .unwrap_err()
                .to_string();
            assert!(
                keyless.contains("must set api_key_env or api_key"),
                "{keyless}"
            );

            // A label becomes a cache subdirectory, so a path is refused.
            assert!(
                parse(&format!(
                    "[[{section}.accounts]]\nlabel = \"../x\"\napi_key = \"k\"\n"
                ))
                .is_err(),
                "{vendor:?}"
            );
        }
    }

    #[test]
    fn every_api_key_account_vendor_accepts_keychain_only_accounts() {
        for vendor in Config::API_KEY_ACCOUNT_VENDORS {
            let section = vendor.config_section();
            let valid = write_toml(&format!(
                "[{section}]\nenabled = true\n\
                 [[{section}.accounts]]\nlabel = \"work\"\n\
                 [keychain]\n\"{section}.work\" = \"WorkKey\"\n"
            ));
            let config = Config::load_from(valid.path()).unwrap();
            let lookup = |service: &str| -> Result<Option<String>> {
                assert_eq!(service, "WorkKey");
                Ok(Some("kc-secret".into()))
            };
            let resolved = config
                .resolve_account_api_key_for_with(vendor, Some("work"), Some(&lookup))
                .unwrap();
            assert_eq!(resolved, "kc-secret", "{vendor:?}");

            // A default-slot Keychain entry must never satisfy a keyless named account.
            let file = write_toml(&format!(
                "[{section}]\nenabled = true\n\
                 [[{section}.accounts]]\nlabel = \"work\"\n\
                 [keychain]\n{section} = \"DefaultKey\"\n"
            ));
            let err = Config::load_from(file.path()).unwrap_err().to_string();
            let has_msg = err.contains("must set api_key_env or api_key");
            assert!(has_msg, "{err}");

            // Having one Keychain-backed account must not mask another keyless account.
            let file = write_toml(&format!(
                "[{section}]\nenabled = true\n\
                 [[{section}.accounts]]\nlabel = \"work\"\n\
                 [[{section}.accounts]]\nlabel = \"personal\"\n\
                 [keychain]\n\"{section}.work\" = \"WorkKey\"\n"
            ));
            let err = Config::load_from(file.path()).unwrap_err().to_string();
            assert!(err.contains("\"personal\""), "{err}");
            let has_msg = err.contains("must set api_key_env or api_key");
            assert!(has_msg, "{err}");
        }
    }

    #[test]
    fn named_api_key_accounts_resolve_their_own_key_and_never_the_default() {
        let mut config = Config::default();
        config.deepseek.api_key_env.clear();
        config.deepseek.api_key = Some("default-key".into());
        config.deepseek.accounts.push(ApiKeyAccount {
            label: "work".into(),
            api_key_env: Some("AI_USAGEBAR_TEST_DEEPSEEK_WORK".into()),
            api_key: Some("work-inline".into()),
            management_api_key_env: None,
            monthly_limit: None,
        });
        let _g = env_guard();
        unsafe { std::env::set_var("AI_USAGEBAR_TEST_DEEPSEEK_WORK", "work-env") };
        let resolve = |label| config.resolve_account_api_key_for(VendorId::Deepseek, label);
        assert_eq!(resolve(None).unwrap(), "default-key");
        assert_eq!(resolve(Some("work")).unwrap(), "work-env", "env wins");
        unsafe { std::env::remove_var("AI_USAGEBAR_TEST_DEEPSEEK_WORK") };
        assert_eq!(resolve(Some("work")).unwrap(), "work-inline");

        let unknown = resolve(Some("typo")).unwrap_err().to_string();
        assert!(unknown.contains("[[deepseek.accounts]]"), "{unknown}");
        assert!(
            unknown.contains("\"work\""),
            "lists known labels: {unknown}"
        );
        assert!(!unknown.contains("default-key"), "{unknown}");
    }

    #[test]
    fn the_default_key_error_keeps_each_vendors_historic_wording() {
        let mut config = Config::default();
        config.zai.api_key_env.clear();
        config.minimax.api_key_env.clear();
        let zai = config
            .resolve_account_api_key_for(VendorId::Zai, None)
            .unwrap_err()
            .to_string();
        let expected = resolve_api_key("Zai", "", None).unwrap_err().to_string();
        assert_eq!(zai, expected);
        assert!(zai.contains("[zai]"), "{zai}");
        let minimax = config
            .resolve_account_api_key_for(VendorId::Minimax, None)
            .unwrap_err()
            .to_string();
        assert_eq!(
            minimax,
            resolve_api_key("MiniMax", "", None)
                .unwrap_err()
                .to_string()
        );
    }

    #[test]
    fn missing_key_errors_name_each_vendors_config_section() {
        let mut config = Config::default();
        config.explabs.api_key_env.clear();
        config.ollama.api_key_env.clear();
        config.anthropic_api.api_key_env.clear();
        for (vendor, section) in [
            (VendorId::ExperientialLabs, "[explabs]"),
            (VendorId::Ollama, "[ollama]"),
            (VendorId::AnthropicApi, "[anthropic_api]"),
        ] {
            let err = config
                .resolve_account_api_key_for_with(vendor, None, None)
                .unwrap_err()
                .to_string();
            let expected = format!("under {section} in ");
            assert!(err.contains(&expected), "{vendor:?}: {err}");
        }
        let err = config
            .resolve_account_api_key_for_with(VendorId::AnthropicApi, None, None)
            .unwrap_err()
            .to_string();
        let prefix = "credentials error: Anthropic_API: ";
        assert!(err.starts_with(prefix), "{err}");
    }

    #[test]
    fn enabled_vendors_preserves_canonical_order() {
        // DeepSeek and Kimi are disabled by default (require explicit API key
        // config), so they are absent from the enabled list unless enabled.
        let c = Config::default();
        assert_eq!(
            c.enabled_vendors(),
            vec![
                VendorId::Anthropic,
                VendorId::Openai,
                VendorId::Zai,
                VendorId::Openrouter,
            ]
        );
    }

    #[test]
    fn deepseek_appears_when_enabled() {
        let f = write_toml(
            r#"
            [deepseek]
            enabled = true
            api_key = "sk-test"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        assert!(c.is_enabled(VendorId::Deepseek));
        assert!(c.enabled_vendors().contains(&VendorId::Deepseek));
        assert_eq!(c.deepseek.api_key.as_deref(), Some("sk-test"));
    }

    #[test]
    fn tilde_paths_are_expanded_on_load() {
        // `PathBuf` keeps `~` literally, so the documented
        // `credentials_path = "~/..."` used to resolve to a directory named
        // `~` relative to the process's cwd.
        let f = write_toml(
            r#"
            [context]
            projects_path = "~/.claude/projects"

            [anthropic]
            credentials_path = "~/.claude/.credentials.json"

            [[anthropic.accounts]]
            label = "work"
            credentials_path = "~/work.json"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        let home = crate::cache::home_dir().unwrap();

        assert_eq!(c.context.projects_path, Some(home.join(".claude/projects")));
        let got = c.anthropic.credentials_path.unwrap();
        assert_eq!(got, home.join(".claude/.credentials.json"));
        assert!(!got.to_string_lossy().contains('~'));
        assert_eq!(
            c.anthropic.accounts[0].credentials_path,
            home.join("work.json")
        );
    }

    #[test]
    fn absolute_and_relative_paths_are_left_alone() {
        let f = write_toml(
            r#"
            [anthropic]
            credentials_path = "/etc/creds.json"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        assert_eq!(
            c.anthropic.credentials_path.unwrap(),
            std::path::Path::new("/etc/creds.json")
        );

        // `~user` is not ours to interpret.
        let f2 = write_toml(
            r#"
            [anthropic]
            credentials_path = "~someone/creds.json"
            "#,
        );
        let c2 = Config::load_from(f2.path()).unwrap();
        assert_eq!(
            c2.anthropic.credentials_path.unwrap(),
            std::path::Path::new("~someone/creds.json")
        );
    }

    #[test]
    fn resolved_path_is_the_canonical_one_and_names_the_config_file() {
        let _g = path_override_guard();
        // Hermetic: only asserts the shape, never which file happens to exist
        // on the machine running the tests.
        let p = resolved_path().expect("a config path must resolve");
        assert!(p.ends_with("config.toml"));
        let canonical = default_path().unwrap();
        let legacy = legacy_xdg_path().unwrap();
        assert!(
            p == canonical || p == legacy,
            "resolved to an unexpected location: {}",
            p.display()
        );
    }

    #[test]
    fn misspelled_section_is_rejected_not_ignored() {
        // The regression this guards: `[openrouer]` used to parse fine, leave
        // OpenRouter on its defaults, and give the user no hint at all.
        let f = write_toml(
            r#"
            [openrouer]
            enabled = true
            api_key = "sk-or-v1-typo"
            "#,
        );
        let err = Config::load_from(f.path()).unwrap_err().to_string();
        assert!(
            err.contains("openrouer"),
            "error should name the typo: {err}"
        );
    }

    #[test]
    fn invalid_toml_is_an_error_not_silent_defaults() {
        let f = write_toml("[zai\nenabled = true\n");
        assert!(Config::load_from(f.path()).is_err());
    }

    /// A missing quote is the commonest way to break the file, and the line
    /// it breaks can be an inline key: the error must point at that line
    /// without repeating it.
    #[test]
    fn a_parse_error_names_the_line_without_quoting_it() {
        let f = write_toml("[openrouter]\nenabled = true\napi_key = sk-or-v1-unquoted\n");
        let err = Config::load_from(f.path()).unwrap_err().to_string();
        assert!(err.contains("line 3,"), "{err}");
        assert!(!err.contains("sk-or-v1-unquoted"), "{err}");
    }

    /// The writers read the same file through `toml_edit`, whose errors quote
    /// the line too.
    #[test]
    fn a_writer_parse_error_names_the_line_without_quoting_it() {
        let (_dir, path) =
            crate::cache::closed_temp_file("config.toml", Some("[zai]\napi_key = zk-unquoted\n"));
        let err = read_config_document(&path).unwrap_err().to_string();
        assert!(err.contains("line 2,"), "{err}");
        assert!(!err.contains("zk-unquoted"), "{err}");
    }

    #[test]
    fn toml_error_summary_keeps_the_position_and_the_message() {
        let input = "a = 1\nkey = sk-secret\n";
        assert_eq!(
            toml_error_summary(input, Some(12..21), "string values must be quoted\n"),
            "line 2, column 7: string values must be quoted"
        );
        assert_eq!(toml_error_summary(input, None, "bad"), "bad");
    }

    #[test]
    fn a_missing_file_is_still_just_defaults() {
        // Absence stays the legitimate "use defaults" case — only real parse
        // and I/O failures are errors.
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope").join("config.toml");
        let c = Config::load_from(&missing).unwrap();
        assert!(c.is_enabled(VendorId::Anthropic));
    }

    #[test]
    fn kimi_appears_when_enabled() {
        let f = write_toml(
            r#"
            [kimi]
            enabled = true
            api_key = "sk-test"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        assert!(c.is_enabled(VendorId::Kimi));
        assert!(c.enabled_vendors().contains(&VendorId::Kimi));
        assert_eq!(c.kimi.api_key.as_deref(), Some("sk-test"));
    }

    #[test]
    fn enabled_deepseek_and_kimi_appear_in_canonical_order_ending_with_them() {
        let f = write_toml(
            r#"
            [deepseek]
            enabled = true
            api_key = "sk-ds"

            [kimi]
            enabled = true
            api_key = "sk-kimi"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        assert_eq!(
            c.enabled_vendors(),
            vec![
                VendorId::Anthropic,
                VendorId::Openai,
                VendorId::Zai,
                VendorId::Openrouter,
                VendorId::Deepseek,
                VendorId::Kimi,
            ]
        );
    }

    #[test]
    fn parses_anthropic_accounts_and_looks_them_up() {
        let f = write_toml(
            r#"
            [anthropic]
            enabled = true

            [[anthropic.accounts]]
            label = "personal"
            credentials_path = "/creds/personal.json"

            [[anthropic.accounts]]
            label = "work"
            credentials_path = "/creds/work.json"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        assert_eq!(c.anthropic.accounts.len(), 2);
        let work = c.anthropic.account("work").unwrap();
        assert_eq!(work.credentials_path, PathBuf::from("/creds/work.json"));
        // A typo names the offending label and lists the known ones.
        let err = format!("{:?}", c.anthropic.account("missing").unwrap_err());
        assert!(err.contains("missing") && err.contains("work"), "{err}");
    }

    #[test]
    fn default_label_rejects_control_characters_and_blank_is_unset() {
        for bad in ["\\nhome", "ho\\tme", "a\\u001b[31mb"] {
            let f = write_toml(&format!("[anthropic]\ndefault_label = \"{bad}\"\n"));
            let err = Config::load_from(f.path()).unwrap_err().to_string();
            assert!(err.contains("default_label"), "{bad:?}: {err}");
        }
        let f = write_toml("[anthropic]\ndefault_label = \"  home  \"\n");
        let cfg = Config::load_from(f.path()).unwrap();
        assert_eq!(
            cfg.anthropic.resolved_default_label().as_deref(),
            Some("home")
        );
        let f = write_toml("[anthropic]\ndefault_label = \"   \"\n");
        let cfg = Config::load_from(f.path()).unwrap();
        assert_eq!(cfg.anthropic.resolved_default_label(), None);
    }

    #[test]
    fn default_label_colliding_with_a_named_account_is_rejected() {
        let f = write_toml(
            r#"
            [anthropic]
            default_label = "work"

            [[anthropic.accounts]]
            label = "work"
            credentials_path = "/creds/work.json"
            "#,
        );
        let err = Config::load_from(f.path()).unwrap_err().to_string();
        assert!(err.contains("default_label \"work\" collides"), "{err}");
        // Labels compare case-sensitively, as duplicate account labels do.
        let f = write_toml(
            r#"
            [anthropic]
            default_label = "Work"

            [[anthropic.accounts]]
            label = "work"
            credentials_path = "/creds/work.json"
            "#,
        );
        assert!(Config::load_from(f.path()).is_ok());
    }

    #[test]
    fn duplicate_anthropic_account_labels_are_rejected_on_load() {
        let f = write_toml(
            r#"
            [[anthropic.accounts]]
            label = "work"
            credentials_path = "/creds/work-one.json"

            [[anthropic.accounts]]
            label = "work"
            credentials_path = "/creds/work-two.json"
            "#,
        );
        let err = Config::load_from(f.path()).unwrap_err().to_string();
        assert!(
            err.contains("duplicate anthropic account label \"work\""),
            "{err}"
        );
    }

    #[test]
    fn account_label_rejects_path_like_names() {
        let cfg = AnthropicConfig::default();
        for bad in [
            "",
            ".",
            "..",
            "a/b",
            r"a\b",
            "C:work",
            "line\nbreak",
            "tab\tname",
            "usage.json",
            ".stale",
            ".last_error",
            ".fetch.lock",
        ] {
            let err = cfg.account(bad).unwrap_err();
            assert!(
                format!("{err:?}").contains("invalid anthropic account label"),
                "{bad:?} should be rejected as a label"
            );
        }
    }

    #[test]
    fn anthropic_accounts_default_to_empty() {
        // No [[anthropic.accounts]] → the single default account, empty list,
        // nothing to migrate (issue #14, back-compat rule 1).
        assert!(Config::default().anthropic.accounts.is_empty());
        assert!(Config::default().anthropic.accounts_dir.is_none());
    }

    // --- accounts_dir: CLAUDE_CONFIG_DIR-style auto-discovery ----------------
    // All hermetic: discovery reads a TempDir, never the user's real config.

    /// Create `<root>/<label>/.credentials.json` (contents irrelevant here —
    /// discovery keys on the file existing, the fetch path parses it).
    fn seed_account_dir(root: &std::path::Path, label: &str) {
        let dir = root.join(label);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".credentials.json"), "{}").unwrap();
    }

    #[test]
    fn discovers_account_dirs_in_claude_config_dir_layout() {
        let td = tempfile::tempdir().unwrap();
        seed_account_dir(td.path(), "work");
        seed_account_dir(td.path(), "personal");
        // Keychain-backed macOS logins may not write .credentials.json; their
        // config directories are still account entries.
        std::fs::create_dir_all(td.path().join("keychain-only")).unwrap();
        // A loose file (not a dir) is ignored.
        std::fs::write(td.path().join("stray.json"), "{}").unwrap();

        let cfg = AnthropicConfig {
            accounts_dir: Some(td.path().to_path_buf()),
            ..Default::default()
        };
        let all = cfg.all_accounts();
        let labels: Vec<&str> = all.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(labels, vec!["keychain-only", "personal", "work"]);
        assert_eq!(
            all[2].credentials_path,
            td.path().join("work").join(".credentials.json")
        );
    }

    #[test]
    fn explicit_account_wins_over_a_discovered_one_with_the_same_label() {
        let td = tempfile::tempdir().unwrap();
        seed_account_dir(td.path(), "work");
        let cfg = AnthropicConfig {
            accounts: vec![AnthropicAccount {
                label: "work".into(),
                credentials_path: "/explicit/work.json".into(),
            }],
            accounts_dir: Some(td.path().to_path_buf()),
            ..Default::default()
        };
        let all = cfg.all_accounts();
        assert_eq!(all.len(), 1, "no duplicate label");
        assert_eq!(
            all[0].credentials_path,
            std::path::Path::new("/explicit/work.json"),
            "explicit entry wins"
        );
        // A discovered account is still reachable through `account()`.
        seed_account_dir(td.path(), "other");
        assert_eq!(cfg.account("other").unwrap().label, "other");
    }

    #[test]
    fn missing_accounts_dir_is_silently_empty_not_an_error() {
        let cfg = AnthropicConfig {
            accounts_dir: Some("/nonexistent/ai-usagebar-accounts".into()),
            ..Default::default()
        };
        assert!(cfg.all_accounts().is_empty());
    }

    #[test]
    fn openai_account_auth_paths_are_tilde_expanded_on_load() {
        let f = write_toml(
            r#"
            [[openai.accounts]]
            label = "work"
            codex_auth_path = "~/.codex-work/auth.json"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        let home = crate::cache::home_dir().unwrap();
        assert_eq!(
            c.openai.accounts[0].codex_auth_path,
            home.join(".codex-work/auth.json")
        );
    }

    #[test]
    fn accounts_dir_is_tilde_expanded_on_load() {
        let f = write_toml(
            r#"
            [anthropic]
            accounts_dir = "~/.config/ai-usagebar/accounts"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        let home = crate::cache::home_dir().unwrap();
        assert_eq!(
            c.anthropic.accounts_dir,
            Some(home.join(".config/ai-usagebar/accounts"))
        );
    }

    #[test]
    fn desktop_profiles_dir_is_tilde_expanded_on_load() {
        let f = write_toml(
            r#"
            [anthropic]
            desktop_profiles_dir = "~/.claude-acc/profiles"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        let home = crate::cache::home_dir().unwrap();
        assert_eq!(
            c.anthropic.desktop_profiles_dir,
            Some(home.join(".claude-acc/profiles"))
        );
    }

    const FAKE_DEFAULT_CREDS: &str = "/nonexistent-home/.claude/.credentials.json";

    fn fake_default_path() -> Result<PathBuf> {
        Ok(PathBuf::from(FAKE_DEFAULT_CREDS))
    }

    /// Target selection with no real `$HOME`, cache dir or Keychain. The
    /// Keychain-scoped probe defaults to "no scoped item", which only matters
    /// for an account whose file *is* the default file; tests for that case
    /// pass their own through [`probes_with_keychain`].
    fn probes<'a>(
        holds_own_credential: &'a dyn Fn(&AnthropicAccount) -> Result<bool>,
    ) -> CredentialProbes<'a> {
        probes_with_keychain(holds_own_credential, &|_| Ok(false))
    }

    fn probes_with_keychain<'a>(
        holds_own_credential: &'a dyn Fn(&AnthropicAccount) -> Result<bool>,
        keychain_has_claude_for: &'a dyn Fn(&Path) -> Result<bool>,
    ) -> CredentialProbes<'a> {
        CredentialProbes {
            default_path: &fake_default_path,
            holds_own_credential,
            keychain_has_claude_for,
        }
    }

    #[test]
    fn the_live_cli_account_is_read_from_the_default_credential_slot() {
        let cfg = AnthropicConfig {
            accounts: vec![
                AnthropicAccount {
                    label: "work".into(),
                    credentials_path: "/tmp/accounts/work/.credentials.json".into(),
                },
                AnthropicAccount {
                    label: "personal".into(),
                    credentials_path: "/tmp/accounts/personal/.credentials.json".into(),
                },
            ],
            ..Default::default()
        };
        let not_probed =
            |_: &AnthropicAccount| -> Result<bool> { panic!("only the live account is probed") };

        let idle = cfg
            .account_creds_target("work", Some("personal"), &probes(&not_probed))
            .unwrap();
        assert!(
            matches!(&idle, CredsTarget::Named { config_dir, .. }
                if config_dir == Path::new("/tmp/accounts/work")),
            "{idle:?}"
        );

        // Same label, but it is the login `claude` itself is using, and
        // `account switch` emptied its own slot: one lineage.
        let live = cfg
            .account_creds_target("work", Some("work"), &probes(&|_| Ok(false)))
            .unwrap();
        assert!(
            matches!(&live, CredsTarget::Default(path) if path == Path::new(FAKE_DEFAULT_CREDS)),
            "{live:?}"
        );
        // The cache no longer passes through target selection at all:
        // `account_target_with` builds it from the label alone, so a switch
        // cannot orphan the tab's usage history.
    }

    #[test]
    fn the_live_cli_account_keeps_its_own_slot_while_that_slot_holds_a_credential() {
        // Two CLAUDE_CONFIG_DIRs can hold the same account, and each keeps its
        // own live credential — `resolve_active_label` matches the account, not
        // the lineage. Reading the default slot then hands back a credential
        // the user never logs into. On macOS that own slot is the scoped
        // Keychain item `claude` writes instead of the file; probing only the
        // file sent the account to the default item, which can hold a
        // different account.
        let cfg = AnthropicConfig {
            accounts: vec![AnthropicAccount {
                label: "personal".into(),
                credentials_path: "/tmp/accounts/personal/.credentials.json".into(),
            }],
            ..Default::default()
        };

        let present = cfg
            .account_creds_target(
                "personal",
                Some("personal"),
                &probes(&|account| {
                    assert_eq!(account.label, "personal");
                    Ok(true)
                }),
            )
            .unwrap();
        assert!(
            matches!(&present, CredsTarget::Named { path, config_dir }
                if path == Path::new("/tmp/accounts/personal/.credentials.json")
                    && config_dir == Path::new("/tmp/accounts/personal")),
            "{present:?}"
        );

        // Emptied by `account switch`: the credential really did move.
        let moved = cfg
            .account_creds_target("personal", Some("personal"), &probes(&|_| Ok(false)))
            .unwrap();
        assert!(
            matches!(&moved, CredsTarget::Default(path) if path == Path::new(FAKE_DEFAULT_CREDS)),
            "{moved:?}"
        );
    }

    #[test]
    fn a_live_account_on_the_default_file_reads_the_default_keychain_item() {
        // The 2026-12-27 regression. A named account pointing at the default
        // file (`~/.claude/.credentials.json`) is the account a plain `claude`
        // login uses, so its live credential sits in the unhashed Keychain
        // item. The file left behind is a dead shadow (refresh token rotated
        // away), yet mere file existence made `holds_own_credential` true and
        // the tab read the shadow, reporting `stale · 1d ago` on 429s while
        // the default item had been refreshed that morning. With no
        // `CLAUDE_CONFIG_DIR`-scoped item, the `Default` target's
        // Keychain-first read is the only live lineage.
        let cfg = AnthropicConfig {
            accounts: vec![AnthropicAccount {
                label: "personal".into(),
                credentials_path: FAKE_DEFAULT_CREDS.into(),
            }],
            ..Default::default()
        };
        let target = cfg
            .account_creds_target(
                "personal",
                Some("personal"),
                &probes_with_keychain(
                    // The dead shadow file exists — the old probe said
                    // "own slot", and that was the bug.
                    &|_| Ok(true),
                    &|asked| {
                        assert_eq!(asked, Path::new("/nonexistent-home/.claude"));
                        Ok(false)
                    },
                ),
            )
            .unwrap();
        assert!(
            matches!(&target, CredsTarget::Default(path) if path == Path::new(FAKE_DEFAULT_CREDS)),
            "{target:?}"
        );
    }

    #[test]
    fn a_default_file_account_with_a_scoped_keychain_item_keeps_its_own_slot() {
        // Same shape as above, but the user *does* log in with
        // `CLAUDE_CONFIG_DIR=<default dir> claude`: the scoped item is then a
        // distinct, live holder, and the unhashed default item may belong to
        // another login. The scoped item must win.
        let cfg = AnthropicConfig {
            accounts: vec![AnthropicAccount {
                label: "personal".into(),
                credentials_path: FAKE_DEFAULT_CREDS.into(),
            }],
            ..Default::default()
        };
        let target = cfg
            .account_creds_target(
                "personal",
                Some("personal"),
                &probes_with_keychain(&|_| Ok(true), &|_| Ok(true)),
            )
            .unwrap();
        assert!(
            matches!(&target, CredsTarget::Named { path, config_dir }
                if path == Path::new(FAKE_DEFAULT_CREDS)
                    && config_dir == Path::new("/nonexistent-home/.claude")),
            "{target:?}"
        );
    }

    #[test]
    fn a_default_file_account_with_an_unreadable_keychain_is_reported() {
        // A locked Keychain is not "no scoped item": guessing either target
        // would read a credential that may belong to another account.
        let cfg = AnthropicConfig {
            accounts: vec![AnthropicAccount {
                label: "personal".into(),
                credentials_path: FAKE_DEFAULT_CREDS.into(),
            }],
            ..Default::default()
        };
        let error = cfg
            .account_creds_target(
                "personal",
                Some("personal"),
                &probes_with_keychain(&|_| Ok(true), &|_| {
                    Err(AppError::Credentials("keychain locked".into()))
                }),
            )
            .unwrap_err();
        assert!(error.to_string().contains("keychain locked"), "{error}");
    }

    #[test]
    fn an_unreadable_slot_is_reported_not_read_from_the_default() {
        // A locked or access-denied Keychain is not an empty slot: falling back
        // would read the default item, which can belong to another account.
        let cfg = AnthropicConfig {
            accounts: vec![AnthropicAccount {
                label: "personal".into(),
                credentials_path: "/tmp/accounts/personal/.credentials.json".into(),
            }],
            ..Default::default()
        };

        let error = cfg
            .account_creds_target(
                "personal",
                Some("personal"),
                &probes(&|_| Err(AppError::Credentials("keychain locked".into()))),
            )
            .unwrap_err();
        assert!(error.to_string().contains("keychain locked"), "{error}");
    }

    #[test]
    fn a_live_account_whose_login_is_only_in_its_keychain_item_reads_its_own_slot() {
        // The reported bug. `CLAUDE_CONFIG_DIR=<dir> claude` on macOS writes the
        // scoped `Claude Code-credentials-<hash>` item and no credentials file.
        let home = tempfile::TempDir::new().unwrap();
        let config_dir = home.path().join("personal");
        let creds = config_dir.join(".credentials.json");
        let cfg = AnthropicConfig {
            accounts: vec![AnthropicAccount {
                label: "personal".into(),
                credentials_path: creds.clone(),
            }],
            ..Default::default()
        };
        assert!(!creds.exists(), "the file must be absent for this case");

        let scoped_item = |asked: &Path| -> Result<bool> { Ok(asked == config_dir) };
        let holds = |account: &AnthropicAccount| account.holds_own_credential_with(scoped_item);
        let target = cfg
            .account_creds_target("personal", Some("personal"), &probes(&holds))
            .unwrap();
        assert!(
            matches!(&target, CredsTarget::Named { path, config_dir: dir }
                if path == &creds && dir == &config_dir),
            "read {target:?} instead of the account's own Keychain item"
        );

        // Main's decision for the same input, kept verbatim in the private seam
        // behind the deprecated file-only entry point: no file, so it read the
        // default slot, which on the reporter's Mac held a different account.
        let (before, _) = cfg
            .account_target_probing_in(
                "personal",
                Some("personal"),
                Path::exists,
                &fake_default_path,
                || Ok(Cache::at(PathBuf::from("/nonexistent/cache"))),
            )
            .unwrap();
        assert!(matches!(before, CredsTarget::Default(_)), "{before:?}");
    }

    #[test]
    fn the_default_entry_reads_config_credentials_path_strictly() {
        let cfg = AnthropicConfig {
            credentials_path: Some("/tmp/claude-home/.credentials.json".into()),
            ..Default::default()
        };

        assert!(
            matches!(&cfg.default_creds_target(), CredsTarget::Explicit(path)
                if path == Path::new("/tmp/claude-home/.credentials.json")),
        );
        // Without one, the platform default — the only target with a Keychain fallback.
        assert!(matches!(
            AnthropicConfig::default().default_creds_target(),
            CredsTarget::Default(_)
        ));
    }

    #[test]
    fn the_live_cli_accounts_own_file_is_probed_on_disk() {
        // `account_creds_target` proves the decision; only the entry point
        // proves that the shipping probes look at the file at all. Passes on
        // main too. Here it also pins the order: an existing file wins before
        // any Keychain lookup, so this test never spawns `security(1)`.
        let creds = NamedTempFile::new().unwrap();
        let cfg = AnthropicConfig {
            accounts: vec![AnthropicAccount {
                label: "personal".into(),
                credentials_path: creds.path().to_path_buf(),
            }],
            ..Default::default()
        };
        let (target, _) = cfg
            .account_target_with("personal", Some("personal"))
            .unwrap();
        assert!(
            matches!(&target, CredsTarget::Named { path, .. } if path == creds.path()),
            "read {target:?} instead of the account's own file"
        );
    }

    #[test]
    fn no_live_cli_account_keeps_every_account_on_its_own_slot() {
        let cfg = AnthropicConfig {
            accounts: vec![AnthropicAccount {
                label: "work".into(),
                credentials_path: "/tmp/accounts/work/.credentials.json".into(),
            }],
            ..Default::default()
        };
        let (target, _) = cfg.account_target_with("work", None).unwrap();
        assert!(matches!(target, CredsTarget::Named { .. }), "{target:?}");
    }

    #[test]
    fn the_probing_seam_behind_the_deprecated_entry_point_keeps_its_file_only_decision() {
        let cfg = AnthropicConfig {
            accounts: vec![AnthropicAccount {
                label: "personal".into(),
                credentials_path: "/tmp/accounts/personal/.credentials.json".into(),
            }],
            ..Default::default()
        };

        let (present, _) = cfg
            .account_target_probing_in(
                "personal",
                Some("personal"),
                |path| {
                    assert_eq!(path, Path::new("/tmp/accounts/personal/.credentials.json"));
                    true
                },
                &fake_default_path,
                || Ok(Cache::at(PathBuf::from("/nonexistent/cache"))),
            )
            .unwrap();
        assert!(matches!(present, CredsTarget::Named { .. }), "{present:?}");

        let (moved, _) = cfg
            .account_target_probing_in(
                "personal",
                Some("personal"),
                |_| false,
                &fake_default_path,
                || Ok(Cache::at(PathBuf::from("/nonexistent/cache"))),
            )
            .unwrap();
        assert!(matches!(moved, CredsTarget::Default(_)), "{moved:?}");

        // Not the live login: the probe is never consulted.
        let (idle, _) = cfg
            .account_target_probing_in(
                "personal",
                None,
                |_| panic!("only the live account is probed"),
                &fake_default_path,
                || Ok(Cache::at(PathBuf::from("/nonexistent/cache"))),
            )
            .unwrap();
        assert!(matches!(idle, CredsTarget::Named { .. }), "{idle:?}");
    }

    /// The shipped example, which `make install` puts in
    /// `share/ai-usagebar/config.example.toml`. Repo-relative, so this stays
    /// hermetic — it never touches the user's real config.
    fn config_example() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config.example.toml")
    }

    #[test]
    fn shipped_example_parses_as_a_real_config() {
        // The example is documentation users copy verbatim, but nothing used
        // to parse it — so a renamed section or field could rot there
        // unnoticed, and `deny_unknown_fields` would reject the copy on the
        // user's machine instead of in CI.
        let c = Config::load_from(&config_example()).unwrap();
        assert!(!c.context.enabled);
        assert!(c.is_enabled(VendorId::Anthropic));
        assert!(c.is_enabled(VendorId::Openai));
        assert!(!c.is_enabled(VendorId::AnthropicApi));
        assert!(!c.is_enabled(VendorId::Deepseek));
        assert!(!c.is_enabled(VendorId::Kimi));
        assert!(!c.is_enabled(VendorId::Kilo));
        assert!(!c.is_enabled(VendorId::Novita));
        assert!(!c.is_enabled(VendorId::Moonshot));
        assert!(!c.is_enabled(VendorId::Grok));
        assert!(!c.is_enabled(VendorId::Cursor));
        assert!(!c.is_enabled(VendorId::Minimax));
    }

    #[test]
    fn shipped_example_does_not_advertise_admin_key_env_as_working() {
        // The regression: the example shipped an *uncommented*
        // `admin_key_env = "OPENAI_ADMIN_KEY"`, indistinguishable from a live
        // setting. Nothing reads it, so a user could set it, skip
        // `codex login`, and wait for usage that never arrives.
        let text = std::fs::read_to_string(config_example()).unwrap();
        let live: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| l.contains("admin_key_env") && !l.starts_with('#'))
            .collect();
        assert!(
            live.is_empty(),
            "admin_key_env must stay commented out while it is inert: {live:?}"
        );
        // Still documented, though — silently dropping it would leave users
        // who already set it with no explanation of why it does nothing.
        assert!(
            text.contains("admin_key_env") && text.contains("RESERVED"),
            "the example should keep describing admin_key_env as reserved"
        );
    }

    #[test]
    fn admin_key_env_is_accepted_but_changes_nothing() {
        // The field survives because the API-key-only path is still intended.
        // What has to hold today is narrower: setting it loads without error
        // and moves nothing the code actually acts on.
        let f = write_toml(
            r#"
            [openai]
            admin_key_env = "SOME_ADMIN_KEY"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        assert_eq!(c.openai.admin_key_env, "SOME_ADMIN_KEY");
        // Nothing else moved: OpenAI still resolves through Codex OAuth only.
        let default = OpenAiConfig::default();
        assert_eq!(c.openai.enabled, default.enabled);
        assert_eq!(c.openai.codex_auth_path, default.codex_auth_path);
        assert_eq!(c.enabled_vendors(), Config::default().enabled_vendors());
    }

    #[test]
    fn config_example_documents_every_vendor_without_secrets() {
        let raw = std::fs::read_to_string(config_example()).unwrap();
        let cfg = Config::load_from(&config_example()).unwrap();
        // Every vendor the binary can dispatch needs a documented section, or
        // users have no way to discover how to turn it on.
        for id in VendorId::all() {
            let section = id.slug();
            assert!(
                raw.contains(&format!("[{section}]")),
                "config.example.toml has no [{section}] section"
            );
        }

        // The example must not ship anything enabled-by-key-only, and must not
        // carry a real secret.
        assert!(!cfg.anthropic_api.enabled && cfg.anthropic_api.api_key.is_none());
        assert!(!cfg.kilo.enabled && cfg.kilo.api_key.is_none());
        assert!(!cfg.novita.enabled && cfg.novita.api_key.is_none());
        assert!(!cfg.moonshot.enabled && cfg.moonshot.api_key.is_none());
        assert!(!cfg.grok.enabled && cfg.grok.api_key.is_none());
        assert!(!cfg.supergrok.enabled);
        assert_eq!(cfg.supergrok.grok_binary, default_grok_binary());
        assert_eq!(
            cfg.supergrok
                .grok_binary
                .file_name()
                .and_then(|p| p.to_str()),
            Some(if cfg!(windows) { "grok.exe" } else { "grok" })
        );
        assert!(cfg.supergrok.auth_path.is_none());
        assert!(cfg.supergrok.config_path.is_none());
        assert!(!cfg.cursor.enabled && cfg.cursor.db_path.is_none());
        assert!(!cfg.kiro.enabled && cfg.kiro.db_path.is_none());
    }

    /// The Linux tray keeps its historical fixed path when the key is absent,
    /// so an existing config starts placing the popover exactly as before.
    #[test]
    fn tray_hyprctl_binary_defaults_to_usr_bin() {
        let file = write_toml("[tray]\n");
        let config = Config::load_from(file.path()).unwrap();
        assert_eq!(config.tray.hyprctl_binary, None);
        assert_eq!(
            config.tray.hyprctl_binary(),
            PathBuf::from("/usr/bin/hyprctl")
        );
    }

    /// `write_toml` keeps the fixture off the real config path; `~` is expanded
    /// by the same seam as `grok_binary`, with no need to read this machine's
    /// home directory to prove the literal prefix is gone.
    #[cfg(target_os = "linux")]
    #[test]
    fn tray_hyprctl_binary_expands_tilde_and_refuses_empty() {
        let file = write_toml("[tray]\nhyprctl_binary = \"~/bin/hyprctl\"\n");
        let config = Config::load_from(file.path()).unwrap();
        let path = config.tray.hyprctl_binary();
        assert!(path.is_absolute(), "{path:?}");
        assert_ne!(path, PathBuf::from("~/bin/hyprctl"));
        assert_eq!(path.file_name().and_then(|p| p.to_str()), Some("hyprctl"));

        let file = write_toml("[tray]\nhyprctl_binary = \"\"\n");
        let error = Config::load_from(file.path()).unwrap_err().to_string();
        assert!(
            error.contains("[tray] hyprctl_binary must not be empty"),
            "{error}"
        );

        for relative in ["hyprctl", "bin/hyprctl"] {
            let file = write_toml(&format!("[tray]\nhyprctl_binary = \"{relative}\"\n"));
            let error = Config::load_from(file.path()).unwrap_err().to_string();
            assert!(
                error.contains("[tray] hyprctl_binary must be an absolute path"),
                "{relative}: {error}"
            );
        }
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn a_linux_tray_path_can_be_shared_with_other_platforms() {
        let file = write_toml("[tray]\nhyprctl_binary = \"/usr/bin/hyprctl\"\n");
        assert!(Config::load_from(file.path()).is_ok());
    }

    #[test]
    fn supergrok_binary_must_not_be_empty() {
        let file = write_toml(
            r#"
            [supergrok]
            enabled = true
            grok_binary = ""
            "#,
        );
        let error = Config::load_from(file.path()).unwrap_err().to_string();
        assert!(error.contains("grok_binary must not be empty"));
    }

    #[test]
    fn supergrok_paths_are_tilde_expanded() {
        let file = write_toml(
            r#"
            [supergrok]
            grok_binary = "~/bin/grok"
            auth_path = "~/.grok/auth.json"
            config_path = "~/.grok/config.toml"
            "#,
        );
        let config = Config::load_from(file.path()).unwrap();
        let home = crate::cache::home_dir().unwrap();
        assert_eq!(config.supergrok.grok_binary, home.join("bin/grok"));
        assert_eq!(
            config.supergrok.auth_path,
            Some(home.join(".grok/auth.json"))
        );
        assert_eq!(
            config.supergrok.config_path,
            Some(home.join(".grok/config.toml"))
        );
    }

    /// `config.example.toml` documents `auth_paths = ["~/.commandcode/auth.json"]`;
    /// `gh_binary` is the Copilot counterpart of `grok_binary` above.
    #[test]
    fn commandcode_and_copilot_paths_are_tilde_expanded() {
        let file = write_toml(
            r#"
            [commandcode]
            auth_paths = ["~/.commandcode/auth.json", "/etc/commandcode/auth.json"]

            [copilot]
            gh_binary = "~/bin/gh"
            "#,
        );
        let config = Config::load_from(file.path()).unwrap();
        let home = crate::cache::home_dir().unwrap();
        assert_eq!(
            config.commandcode.auth_paths,
            Some(vec![
                home.join(".commandcode/auth.json"),
                PathBuf::from("/etc/commandcode/auth.json"),
            ])
        );
        assert_eq!(config.copilot.gh_binary, Some(home.join("bin/gh")));
    }

    #[test]
    fn opencode_go_and_droid_paths_are_tilde_expanded() {
        let file = write_toml(
            r#"
            [opencode-go]
            auth_paths = ["~/.local/share/opencode/opencode.db", "/etc/opencode/auth.json"]

            [droid]
            cli_path = "~/.local/bin/droid"
            "#,
        );
        let config = Config::load_from(file.path()).unwrap();
        let home = crate::cache::home_dir().unwrap();
        assert_eq!(
            config.opencode_go.auth_paths,
            Some(vec![
                home.join(".local/share/opencode/opencode.db"),
                PathBuf::from("/etc/opencode/auth.json"),
            ])
        );
        assert_eq!(config.droid.cli_path, Some(home.join(".local/bin/droid")));
    }

    #[test]
    fn kiro_db_path_is_tilde_expanded() {
        let f = write_toml(
            r#"
            [kiro]
            db_path = "~/kiro-data.sqlite3"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        let home = crate::cache::home_dir().unwrap();
        assert_eq!(c.kiro.db_path, Some(home.join("kiro-data.sqlite3")));
    }

    #[test]
    fn kiro_appears_when_enabled() {
        let f = write_toml(
            r#"
            [kiro]
            enabled = true
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        assert!(c.is_enabled(VendorId::Kiro));
        assert!(c.enabled_vendors().contains(&VendorId::Kiro));
    }

    #[test]
    fn cursor_db_path_is_tilde_expanded() {
        let f = write_toml(
            r#"
            [cursor]
            db_path = "~/cursor-state.vscdb"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        let home = crate::cache::home_dir().unwrap();
        assert_eq!(c.cursor.db_path, Some(home.join("cursor-state.vscdb")));
    }

    #[test]
    fn cursor_agent_auth_path_is_tilde_expanded() {
        let f = write_toml(
            r#"
            [cursor]
            agent_auth_path = "~/cursor-agent-auth.json"
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        let home = crate::cache::home_dir().unwrap();
        assert_eq!(
            c.cursor.agent_auth_path,
            Some(home.join("cursor-agent-auth.json"))
        );
    }

    #[test]
    fn cursor_appears_when_enabled() {
        let f = write_toml(
            r#"
            [cursor]
            enabled = true
            "#,
        );
        let c = Config::load_from(f.path()).unwrap();
        assert!(c.is_enabled(VendorId::Cursor));
        assert!(c.enabled_vendors().contains(&VendorId::Cursor));
    }

    #[test]
    fn add_account_appends_and_preserves_existing() {
        let mut doc: toml_edit::DocumentMut = r#"
# keep me
[anthropic]
enabled = true

[[anthropic.accounts]]
label = "personal"
credentials_path = "~/.config/ai-usagebar/accounts/personal/.credentials.json"
"#
        .parse()
        .unwrap();
        add_anthropic_account_to_doc(
            &mut doc,
            "work",
            "~/.config/ai-usagebar/accounts/work/.credentials.json",
        )
        .unwrap();
        let rendered = doc.to_string();
        assert!(rendered.contains("# keep me"), "comment must survive");
        // Round-trips through the real loader with both accounts intact and ordered.
        let f = write_toml(&rendered);
        let c = Config::load_from(f.path()).unwrap();
        let labels: Vec<&str> = c
            .anthropic
            .accounts
            .iter()
            .map(|a| a.label.as_str())
            .collect();
        assert_eq!(labels, vec!["personal", "work"]);
    }

    #[test]
    fn add_account_to_empty_doc_is_loadable() {
        let mut doc = toml_edit::DocumentMut::new();
        add_anthropic_account_to_doc(&mut doc, "solo", "~/x/.credentials.json").unwrap();
        let f = write_toml(&doc.to_string());
        let c = Config::load_from(f.path()).unwrap();
        assert_eq!(c.anthropic.accounts.len(), 1);
        assert_eq!(c.anthropic.accounts[0].label, "solo");
    }

    #[test]
    fn add_account_rejects_duplicate_label() {
        let mut doc: toml_edit::DocumentMut = r#"
[[anthropic.accounts]]
label = "work"
credentials_path = "~/w/.credentials.json"
"#
        .parse()
        .unwrap();
        assert!(
            add_anthropic_account_to_doc(&mut doc, "work", "~/other/.credentials.json").is_err(),
            "a duplicate label must be rejected, not appended"
        );
    }

    #[test]
    fn add_account_rejects_bad_label() {
        let mut doc = toml_edit::DocumentMut::new();
        assert!(add_anthropic_account_to_doc(&mut doc, "a/b", "~/x/.credentials.json").is_err());
        assert!(add_anthropic_account_to_doc(&mut doc, "", "~/x/.credentials.json").is_err());
    }

    #[test]
    fn tildify_collapses_home_only() {
        let home = Path::new("/Users/me");
        assert_eq!(tildify(&home.join("a/b"), home), "~/a/b");
        assert_eq!(tildify(Path::new("/etc/hosts"), home), "/etc/hosts");
    }

    #[test]
    fn default_account_credentials_path_nests_under_config_dir() {
        let cfg = Path::new("/home/u/.config/ai-usagebar/config.toml");
        assert_eq!(
            default_account_credentials_path(cfg, "work"),
            Path::new("/home/u/.config/ai-usagebar/accounts/work/.credentials.json"),
        );
    }
    // ----- [[custom]] providers -----

    const CUSTOM_BLOCK: &str = r#"
[[custom]]
id = "mytool"
name = "My Tool"
short_name = "myt"
enabled = true
url = "https://api.example.test/v1/usage"
api_key_env = "MYTOOL_API_KEY"
auth_header = "Authorization"
auth_scheme = "Bearer"
plan = "Pro"
cache_ttl_secs = 120
[custom.headers]
X-Org = "org_1"
[[custom.metrics]]
label = "Requests"
used = "/requests/used"
limit = "/requests/limit"
resets_at = "/requests/reset"
window_secs = 3600
[[custom.texts]]
label = "Tier"
value = "/tier"
"#;

    fn custom_with(from: &str, to: &str) -> String {
        assert!(CUSTOM_BLOCK.contains(from), "fixture has no {from:?}");
        CUSTOM_BLOCK.replace(from, to)
    }

    fn custom_error(toml: &str) -> String {
        Config::load_from(write_toml(toml).path())
            .unwrap_err()
            .to_string()
    }

    fn assert_custom_rejected(toml: &str, needle: &str) {
        let msg = custom_error(toml);
        assert!(msg.contains(needle), "expected {needle:?} in: {msg}");
        assert!(
            msg.contains("[[custom]]"),
            "the error must locate the section: {msg}"
        );
    }

    #[test]
    fn custom_block_parses_every_field() {
        let config = Config::load_from(write_toml(CUSTOM_BLOCK).path()).unwrap();
        assert_eq!(config.custom.len(), 1);
        let c = &config.custom[0];
        assert_eq!(c.id, "mytool");
        assert_eq!(c.name, "My Tool");
        assert_eq!(c.short_name, "myt");
        assert_eq!(
            c.brand, None,
            "a custom provider has no mark unless it asks"
        );
        assert!(c.enabled);
        assert_eq!(c.url, "https://api.example.test/v1/usage");
        assert!(!c.allow_http);
        assert_eq!(c.api_key_env, "MYTOOL_API_KEY");
        assert_eq!(c.api_key, None);
        assert_eq!(c.auth_header, "Authorization");
        assert_eq!(c.auth_scheme, "Bearer");
        assert_eq!(c.headers.get("X-Org").map(String::as_str), Some("org_1"));
        assert_eq!(c.plan.as_deref(), Some("Pro"));
        assert_eq!(c.plan_path, None);
        assert_eq!(c.cache_ttl(), std::time::Duration::from_secs(120));
        assert_eq!(c.metrics.len(), 1);
        assert_eq!(c.metrics[0].label, "Requests");
        assert_eq!(c.metrics[0].used.as_deref(), Some("/requests/used"));
        assert_eq!(c.metrics[0].limit.as_deref(), Some("/requests/limit"));
        assert_eq!(c.metrics[0].percent, None);
        assert_eq!(c.metrics[0].currency, None);
        assert_eq!(c.metrics[0].resets_at.as_deref(), Some("/requests/reset"));
        assert_eq!(c.metrics[0].window_secs, Some(3600));
        assert_eq!(c.texts.len(), 1);
        assert_eq!(c.texts[0].label, "Tier");
        assert_eq!(c.texts[0].value, "/tier");
        assert_eq!(c.texts[0].currency, None);
        assert_eq!(c.section_label(), r#"[[custom]] id = "mytool""#);
    }

    #[test]
    fn custom_defaults_are_the_documented_ones_and_name_falls_back_to_id() {
        let config: Config = toml::from_str(
            r#"
            [[custom]]
            id = "bare"
            short_name = "bre"
            url = "https://example.test/u"
            [[custom.metrics]]
            label = "Q"
            percent = "/pct"
            "#,
        )
        .unwrap();
        let c = &config.custom[0];
        assert_eq!(c.name, "bare", "name must default to id on a plain parse");
        assert!(!c.enabled);
        assert!(!c.allow_http);
        assert_eq!(c.api_key_env, "");
        assert_eq!(c.auth_header, "Authorization");
        assert_eq!(c.auth_scheme, "Bearer");
        assert_eq!(c.cache_ttl_secs, 60);
        assert!(config.validate().is_ok());
        assert!(Config::default().custom.is_empty());
    }

    #[test]
    fn custom_brand_names_a_builtin_vendor_and_nothing_else() {
        let config = Config::load_from(
            write_toml(&custom_with(
                r#"short_name = "myt""#,
                "short_name = \"myt\"\nbrand = \"opencode-go\"",
            ))
            .path(),
        )
        .unwrap();
        assert_eq!(config.custom[0].brand.as_deref(), Some("opencode-go"));

        // The mark is borrowed from a vendor, so only a vendor can name one.
        // A free-form slug here would reach the frontend as artwork it does
        // not ship and draw nothing at all.
        for brand in ["opencode", "OpenCode-Go", "mytool", ""] {
            assert_custom_rejected(
                &custom_with(
                    r#"short_name = "myt""#,
                    &format!("short_name = \"myt\"\nbrand = {brand:?}"),
                ),
                "must name a built-in vendor",
            );
        }
    }

    #[test]
    fn custom_rejects_a_malformed_id() {
        let long = "a".repeat(33);
        for id in ["", "My Tool", "-lead", "UPPER", long.as_str()] {
            let msg = custom_error(&custom_with(r#"id = "mytool""#, &format!("id = {id:?}")));
            assert!(msg.contains("[[custom]] entry #1"), "{id:?}: {msg}");
            assert!(msg.contains("must match"), "{id:?}: {msg}");
        }
    }

    #[test]
    fn custom_rejects_a_builtin_slug_as_id() {
        assert_custom_rejected(
            &custom_with(r#"id = "mytool""#, r#"id = "deepseek""#),
            "is a built-in vendor",
        );
        assert_custom_rejected(
            &custom_with(r#"id = "mytool""#, r#"id = "opencode-go""#),
            "is a built-in vendor",
        );
    }

    #[test]
    fn custom_rejects_duplicate_ids() {
        let twice = format!(
            "{}{}",
            CUSTOM_BLOCK,
            custom_with(r#"short_name = "myt""#, r#"short_name = "myu""#)
        );
        assert_custom_rejected(&twice, "duplicate id");
    }

    #[test]
    fn custom_rejects_a_name_over_48_chars() {
        let long = "n".repeat(49);
        assert_custom_rejected(
            &custom_with(r#"name = "My Tool""#, &format!("name = {long:?}")),
            "name must be 1 to 48 characters",
        );
    }

    #[test]
    fn custom_rejects_a_short_name_that_is_not_three_lowercase_letters() {
        for short in ["my", "myto", "MYT", "m1t"] {
            assert_custom_rejected(
                &custom_with(r#"short_name = "myt""#, &format!("short_name = {short:?}")),
                "exactly 3 lowercase ASCII letters",
            );
        }
    }

    #[test]
    fn custom_rejects_a_short_name_taken_by_a_builtin_or_another_entry() {
        assert_custom_rejected(
            &custom_with(r#"short_name = "myt""#, r#"short_name = "dsk""#),
            "already used by a built-in vendor",
        );
        let twice = format!(
            "{}{}",
            CUSTOM_BLOCK,
            custom_with(r#"id = "mytool""#, r#"id = "othertool""#)
        );
        assert_custom_rejected(&twice, "already used by a built-in vendor");
    }

    #[test]
    fn custom_rejects_http_unless_allowed() {
        let plain = custom_with(
            r#"url = "https://api.example.test/v1/usage""#,
            r#"url = "http://localhost:8080/usage""#,
        );
        assert_custom_rejected(&plain, "url must use https://");
        let allowed = plain.replace(
            r#"url = "http://localhost:8080/usage""#,
            "url = \"http://localhost:8080/usage\"\nallow_http = true",
        );
        assert!(
            Config::load_from(write_toml(&allowed).path()).is_ok(),
            "allow_http must permit http://"
        );
    }

    #[test]
    fn custom_rejects_a_url_with_userinfo_or_a_bad_scheme_or_garbage() {
        assert_custom_rejected(
            &custom_with(
                r#"url = "https://api.example.test/v1/usage""#,
                r#"url = "https://user:pw@api.example.test/v1/usage""#,
            ),
            "must not carry credentials",
        );
        assert_custom_rejected(
            &custom_with(
                r#"url = "https://api.example.test/v1/usage""#,
                r#"url = "not a url""#,
            ),
            "is not a valid URL",
        );
        assert_custom_rejected(
            &custom_with(
                r#"url = "https://api.example.test/v1/usage""#,
                r#"url = "ftp://api.example.test/v1/usage""#,
            ),
            "is not http or https",
        );
    }

    #[test]
    fn custom_rejects_an_invalid_api_key_env() {
        assert_custom_rejected(
            &custom_with(
                r#"api_key_env = "MYTOOL_API_KEY""#,
                r#"api_key_env = "1BAD-NAME""#,
            ),
            "is not a valid environment variable name",
        );
        let none = custom_with(r#"api_key_env = "MYTOOL_API_KEY""#, r#"api_key_env = """#);
        assert!(
            Config::load_from(write_toml(&none).path()).is_ok(),
            "an empty api_key_env means inline-only and is valid"
        );
    }

    /// A value that is not a variable name is most likely a key pasted into
    /// the wrong field, and this error fails the whole config load: it names
    /// the field and never repeats the value.
    #[test]
    fn custom_invalid_api_key_env_is_not_repeated() {
        let msg = custom_error(&custom_with(
            r#"api_key_env = "MYTOOL_API_KEY""#,
            r#"api_key_env = "sk-live-pasted-secret""#,
        ));
        assert!(msg.contains("api_key_env"), "{msg}");
        assert!(!msg.contains("sk-live-pasted-secret"), "{msg}");
    }

    #[test]
    fn custom_rejects_an_invalid_auth_header_name() {
        assert_custom_rejected(
            &custom_with(
                r#"auth_header = "Authorization""#,
                r#"auth_header = "X Api Key""#,
            ),
            "auth_header \"X Api Key\" is not a valid HTTP header name",
        );
    }

    #[test]
    fn custom_rejects_a_control_char_in_auth_scheme() {
        assert_custom_rejected(
            &custom_with(
                r#"auth_scheme = "Bearer""#,
                "auth_scheme = \"Bearer\\u0007\"",
            ),
            "auth_scheme contains characters that are not valid",
        );
        let bare = custom_with(r#"auth_scheme = "Bearer""#, r#"auth_scheme = """#);
        assert!(
            Config::load_from(write_toml(&bare).path()).is_ok(),
            "an empty scheme (bare key) is valid"
        );
    }

    #[test]
    fn custom_rejects_a_bad_extra_header() {
        assert_custom_rejected(
            &custom_with(r#"X-Org = "org_1""#, r#"authorization = "Bearer other""#),
            "headers must not repeat auth_header",
        );
        assert_custom_rejected(
            &custom_with(r#"X-Org = "org_1""#, r#""X Org" = "org_1""#),
            "is not a valid HTTP header name",
        );
        assert_custom_rejected(
            &custom_with(r#"X-Org = "org_1""#, "X-Org = \"org\\u0001\""),
            "has a value that is not valid in an HTTP header",
        );
    }

    #[test]
    fn custom_rejects_cache_ttl_outside_10_to_3600() {
        for ttl in ["9", "3601"] {
            assert_custom_rejected(
                &custom_with("cache_ttl_secs = 120", &format!("cache_ttl_secs = {ttl}")),
                "cache_ttl_secs must be between 10 and 3600",
            );
        }
    }

    #[test]
    fn custom_rejects_an_entry_with_no_metrics_or_texts() {
        let toml = r#"
[[custom]]
id = "empty"
short_name = "emp"
url = "https://example.test/u"
"#;
        assert_custom_rejected(toml, "at least one [[custom.metrics]] or [[custom.texts]]");
    }

    #[test]
    fn custom_rejects_a_metric_mixing_percent_with_used_or_limit() {
        assert_custom_rejected(
            &custom_with(
                r#"limit = "/requests/limit""#,
                "limit = \"/requests/limit\"\npercent = \"/requests/pct\"",
            ),
            "must set `percent`, or both `used` and `limit`",
        );
        assert_custom_rejected(
            &custom_with("limit = \"/requests/limit\"\n", ""),
            "must set `percent`, or both `used` and `limit`",
        );
    }

    #[test]
    fn custom_rejects_a_pointer_without_a_leading_slash() {
        assert_custom_rejected(
            &custom_with(r#"used = "/requests/used""#, r#"used = "requests.used""#),
            "used \"requests.used\" must be an RFC 6901 JSON Pointer",
        );
        assert_custom_rejected(
            &custom_with(r#"value = "/tier""#, r#"value = "tier""#),
            "value \"tier\" must be an RFC 6901 JSON Pointer",
        );
        assert_custom_rejected(
            &custom_with(r#"plan = "Pro""#, r#"plan_path = "plan""#),
            "plan_path \"plan\" must be an RFC 6901 JSON Pointer",
        );
        assert_custom_rejected(
            &custom_with(
                r#"resets_at = "/requests/reset""#,
                "resets_at = \"/re\\u001bset\"",
            ),
            "resets_at",
        );
    }

    #[test]
    fn custom_rejects_a_label_outside_1_to_64_chars() {
        let long = "l".repeat(65);
        assert_custom_rejected(
            &custom_with(r#"label = "Requests""#, &format!("label = {long:?}")),
            "metric label",
        );
        assert_custom_rejected(
            &custom_with(r#"label = "Tier""#, r#"label = """#),
            "text label \"\" must be 1 to 64 characters",
        );
    }

    #[test]
    fn custom_rejects_window_secs_under_60() {
        assert_custom_rejected(
            &custom_with("window_secs = 3600", "window_secs = 59"),
            "window_secs must be at least 60",
        );
    }

    #[test]
    fn custom_rejects_duplicate_metric_and_text_labels() {
        let metric_twice = custom_with(
            "window_secs = 3600\n",
            "window_secs = 3600\n[[custom.metrics]]\nlabel = \"Requests\"\npercent = \"/pct\"\n",
        );
        assert_custom_rejected(&metric_twice, "duplicate metric label \"Requests\"");
        let text_twice =
            format!("{CUSTOM_BLOCK}[[custom.texts]]\nlabel = \"Tier\"\nvalue = \"/other\"\n");
        assert_custom_rejected(&text_twice, "duplicate text label \"Tier\"");
    }

    #[test]
    fn custom_metric_and_text_parse_currency() {
        let toml = custom_with(
            "window_secs = 3600\n",
            "window_secs = 3600\ncurrency = \"USD\"\n",
        )
        .replace(
            "value = \"/tier\"\n",
            "value = \"/tier\"\ncurrency = \"EUR\"\n",
        );
        let config = Config::load_from(write_toml(&toml).path()).unwrap();
        assert_eq!(config.custom[0].metrics[0].currency.as_deref(), Some("USD"));
        assert_eq!(config.custom[0].texts[0].currency.as_deref(), Some("EUR"));
    }

    #[test]
    fn custom_metric_and_text_parse_scale() {
        // A TOML integer is as good as a float here.
        let toml = custom_with("window_secs = 3600\n", "window_secs = 3600\nscale = 100\n")
            .replace("value = \"/tier\"\n", "value = \"/tier\"\nscale = 0.01\n");
        let config = RuntimeConfig::load_from(write_toml(&toml).path()).unwrap();
        let custom = &config.custom[0];
        let scales = config.preferences.custom_scales.for_provider(&custom.id);
        assert_eq!(scales.metric(&custom.metrics[0].label), Some(100.0));
        assert_eq!(scales.text(&custom.texts[0].label), Some(0.01));
        // The rows themselves keep their 1.x shape and know nothing of it.
        assert_eq!(
            Config::load_from(write_toml(CUSTOM_BLOCK).path())
                .unwrap()
                .custom,
            config.custom
        );
    }

    #[test]
    fn custom_row_types_keep_their_1x_shape_and_eq() {
        // `scale` lives in `CustomScales` so these stay buildable with an
        // exhaustive struct literal and keep `Eq`. A new field fails here.
        fn assert_eq_impl<T: Eq>() {}
        assert_eq_impl::<CustomProviderConfig>();
        assert_eq_impl::<CustomMetricSpec>();
        assert_eq_impl::<CustomTextSpec>();
        let _ = CustomMetricSpec {
            label: String::new(),
            used: None,
            limit: None,
            percent: None,
            resets_at: None,
            window_secs: None,
            currency: None,
        };
        let _ = CustomTextSpec {
            label: String::new(),
            value: String::new(),
            currency: None,
        };
    }

    #[test]
    fn custom_scales_are_empty_without_a_scale_key() {
        let config = RuntimeConfig::load_from(write_toml(CUSTOM_BLOCK).path()).unwrap();
        assert!(
            config
                .preferences
                .custom_scales
                .for_provider(&config.custom[0].id)
                .is_empty()
        );
        assert!(config.preferences.custom_scales.by_provider.is_empty());
    }

    #[test]
    fn unrelated_settings_edits_keep_custom_scale_and_its_comment() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let source = custom_with(
            "window_secs = 3600\n",
            "window_secs = 3600\nscale = 0.01 # API sends cents\n",
        );
        std::fs::write(&path, source).unwrap();
        set_tray_value(&path, "refresh_minutes", Some(10.into())).unwrap();
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("scale = 0.01 # API sends cents")
        );
        let loaded = RuntimeConfig::load_from(&path).unwrap();
        let rows = loaded.preferences.custom_scales.for_provider("mytool");
        assert_eq!(rows.metric("Requests"), Some(0.01));
        assert_eq!(loaded.tray.refresh_minutes(), 10);
    }

    #[test]
    fn a_scale_that_is_not_a_number_is_a_located_parse_error() {
        let toml = custom_with(
            "window_secs = 3600\n",
            "window_secs = 3600\nscale = \"x\"\n",
        );
        let msg = custom_error(&toml);
        assert!(msg.starts_with("config.toml: line "), "{msg}");
    }

    #[test]
    fn custom_freshness_loads_via_runtime_preferences_without_changing_public_types() {
        let config = RuntimeConfig::load_from(write_toml(CUSTOM_BLOCK).path()).unwrap();
        assert!(config.preferences.custom_freshness.by_provider.is_empty());

        let toml = custom_with(
            r#"plan = "Pro""#,
            "plan = \"Pro\"\nfetched_at_path = \"/updated_at\"\nstale_after_secs = 900",
        );
        let loaded = RuntimeConfig::load_from(write_toml(&toml).path()).unwrap();
        let rule = loaded.preferences.custom_freshness.for_provider("mytool");
        assert_eq!(rule.fetched_at_path.as_deref(), Some("/updated_at"));
        assert_eq!(rule.stale_after_secs, Some(900));
    }

    #[test]
    fn custom_freshness_validates_pointer_and_stale_after_secs() {
        let load_err = |toml: &str| match RuntimeConfig::load_from(write_toml(toml).path()) {
            Ok(_) => panic!("expected config rejection"),
            Err(err) => err.to_string(),
        };
        let bad_ptr = custom_with(r#"plan = "Pro""#, r#"fetched_at_path = "updated_at""#);
        assert!(
            load_err(&bad_ptr)
                .contains("fetched_at_path \"updated_at\" must be an RFC 6901 JSON Pointer")
        );
        let ctrl_ptr = custom_with(r#"plan = "Pro""#, "fetched_at_path = \"/up\\u001bdated\"");
        assert!(load_err(&ctrl_ptr).contains("fetched_at_path"));
        let orphan_stale = custom_with(r#"plan = "Pro""#, "stale_after_secs = 60");
        assert!(load_err(&orphan_stale).contains("stale_after_secs requires fetched_at_path"));
        let too_small = custom_with(
            r#"plan = "Pro""#,
            "fetched_at_path = \"/updated_at\"\nstale_after_secs = 5",
        );
        assert!(load_err(&too_small).contains("stale_after_secs must be at least 10, got 5"));
    }

    #[test]
    fn custom_rejects_a_scale_that_is_not_positive_and_finite() {
        for scale in ["0", "-1.5", "inf", "nan"] {
            let metric = custom_with(
                "window_secs = 3600\n",
                &format!("window_secs = 3600\nscale = {scale}\n"),
            );
            assert_custom_rejected(&metric, "metric \"Requests\" scale must be");
            let text = custom_with(
                "value = \"/tier\"\n",
                &format!("value = \"/tier\"\nscale = {scale}\n"),
            );
            assert_custom_rejected(&text, "text \"Tier\" scale must be");
        }
    }

    #[test]
    fn custom_rejects_an_invalid_currency_code() {
        let toml = custom_with(
            "window_secs = 3600\n",
            "window_secs = 3600\ncurrency = \"usd\"\n",
        );
        assert_custom_rejected(
            &toml,
            "metric \"Requests\" currency \"usd\" must be a 3-letter uppercase code",
        );

        let toml = custom_with(
            "value = \"/tier\"\n",
            "value = \"/tier\"\ncurrency = \"USDT\"\n",
        );
        assert_custom_rejected(
            &toml,
            "text \"Tier\" currency \"USDT\" must be a 3-letter uppercase code",
        );
    }

    #[test]
    fn custom_rejects_a_metric_mixing_currency_with_percent() {
        let toml = r#"
            [[custom]]
            id = "bare"
            short_name = "bre"
            url = "https://example.test/u"
            [[custom.metrics]]
            label = "Quota"
            percent = "/pct"
            currency = "USD"
        "#;
        assert_custom_rejected(
            toml,
            "metric \"Quota\" cannot combine `currency` with `percent`",
        );
    }

    #[test]
    fn enabled_custom_and_custom_by_id_select_entries() {
        let two = format!(
            "{}{}",
            CUSTOM_BLOCK,
            custom_with(r#"id = "mytool""#, r#"id = "off""#)
                .replace(r#"short_name = "myt""#, r#"short_name = "off""#)
                .replace("enabled = true", "enabled = false")
        );
        let config = Config::load_from(write_toml(&two).path()).unwrap();
        let enabled: Vec<&str> = config.enabled_custom().map(|c| c.id.as_str()).collect();
        assert_eq!(enabled, ["mytool"]);
        assert_eq!(
            config.custom_by_id("off").map(|c| c.name.as_str()),
            Some("My Tool")
        );
        assert!(config.custom_by_id("nope").is_none());
    }

    #[cfg(unix)]
    #[test]
    fn has_inline_secrets_sees_a_custom_inline_key() {
        let without: Config = toml::from_str(CUSTOM_BLOCK).unwrap();
        assert!(!without.has_inline_secrets());
        let with: Config = toml::from_str(&custom_with(
            r#"api_key_env = "MYTOOL_API_KEY""#,
            "api_key_env = \"MYTOOL_API_KEY\"\napi_key = \"sk-inline\"",
        ))
        .unwrap();
        assert!(with.has_inline_secrets());
    }

    #[test]
    fn custom_resolve_api_key_prefers_env_then_inline_then_errors_without_the_key() {
        let var = "AI_USAGEBAR_CUSTOM_TEST_KEY_51C2";
        let mut spec = CustomProviderConfig {
            id: "mytool".into(),
            api_key_env: var.into(),
            api_key: Some("sk-inline-secret".into()),
            ..CustomProviderConfig::default()
        };
        unsafe { std::env::set_var(var, "sk-env-secret") };
        let from_env = spec.resolve_api_key();
        unsafe { std::env::remove_var(var) };
        assert_eq!(from_env.unwrap(), "sk-env-secret");

        assert_eq!(spec.resolve_api_key().unwrap(), "sk-inline-secret");

        spec.api_key = Some(String::new());
        let err = spec.resolve_api_key().unwrap_err();
        assert!(matches!(err, AppError::Credentials(_)), "{err:?}");
        let msg = err.to_string();
        assert!(msg.contains(r#"[[custom]] id = "mytool""#), "{msg}");
        assert!(msg.contains(var), "{msg}");
        assert!(!msg.contains("secret"), "{msg}");

        spec.api_key_env = String::new();
        let msg = spec.resolve_api_key().unwrap_err().to_string();
        assert!(msg.contains("set `api_key`"), "{msg}");
    }

    #[test]
    fn loading_a_config_registers_custom_env_vars_for_scrubbing() {
        let var = "AI_USAGEBAR_CUSTOM_SCRUB_TEST_9B1D";
        assert!(!crate::vendor::vendor_secret_env_vars_to_remove(&[]).contains(&var));
        let file = write_toml(&custom_with("MYTOOL_API_KEY", var));
        Config::load_from(file.path()).unwrap();
        assert!(
            crate::vendor::vendor_secret_env_vars_to_remove(&[]).contains(&var),
            "a custom provider's env var must be scrubbed from subprocesses"
        );
    }

    #[test]
    fn loading_a_config_registers_account_and_renamed_env_vars_for_scrubbing() {
        let account = "AI_USAGEBAR_ACCOUNT_SCRUB_TEST_4C2E";
        let renamed = "AI_USAGEBAR_RENAMED_SCRUB_TEST_7A3F";
        let before = crate::vendor::vendor_secret_env_vars_to_remove(&[]);
        assert!(!before.contains(&account));
        assert!(!before.contains(&renamed));
        let file = write_toml(&format!(
            "[zai]\napi_key_env = \"{renamed}\"\n\
             [[deepseek.accounts]]\nlabel = \"work\"\napi_key_env = \"{account}\"\n"
        ));
        Config::load_from(file.path()).unwrap();
        let after = crate::vendor::vendor_secret_env_vars_to_remove(&[]);
        assert!(after.contains(&account), "a named account's key variable");
        assert!(after.contains(&renamed), "a renamed api_key_env");
    }

    #[test]
    fn loading_a_config_registers_openrouter_management_env_vars_for_scrubbing() {
        let renamed = "AI_USAGEBAR_MGMT_RENAMED_SCRUB_TEST_5D1B";
        let account = "AI_USAGEBAR_MGMT_ACCOUNT_SCRUB_TEST_8E6C";
        let before = crate::vendor::vendor_secret_env_vars_to_remove(&[]);
        assert!(!before.contains(&renamed));
        assert!(!before.contains(&account));
        let file = write_toml(&format!(
            "[openrouter]\nmanagement_api_key_env = \"{renamed}\"\n\
             [[openrouter.accounts]]\nlabel = \"work\"\napi_key_env = \"OR_WORK_KEY\"\n\
             management_api_key_env = \"{account}\"\n"
        ));
        Config::load_from(file.path()).unwrap();
        let after = crate::vendor::vendor_secret_env_vars_to_remove(&[]);
        assert!(after.contains(&renamed), "a renamed management_api_key_env");
        assert!(
            after.contains(&account),
            "an account's management_api_key_env"
        );
    }

    /// `[cline] api_key_env` is read by the fetch, so the shared resolver has
    /// to answer the same name: the catalog reports and probes it, and the
    /// scrub list is built from it. Cline's arm sat with the fixed-name
    /// providers, so a renamed variable configured the fetch alone.
    #[test]
    fn loading_a_config_resolves_and_scrubs_a_renamed_cline_env_var() {
        let renamed = "AI_USAGEBAR_CLINE_RENAMED_SCRUB_TEST_2F8A";
        assert!(!crate::vendor::vendor_secret_env_vars_to_remove(&[]).contains(&renamed));
        let file = write_toml(&format!("[cline]\napi_key_env = \"{renamed}\"\n"));
        let config = Config::load_from(file.path()).unwrap();
        assert_eq!(config.api_key_env_for(VendorId::Cline), renamed);
        assert!(
            crate::vendor::vendor_secret_env_vars_to_remove(&[]).contains(&renamed),
            "a renamed Cline key variable must be scrubbed from subprocesses"
        );
    }

    /// `VendorId::config_section` is what every by-name config writer uses;
    /// this proves each section name is one the parser actually recognizes
    /// (the `deny_unknown_fields` on `Config` makes a misspelling fail loudly)
    /// and lands on that vendor's `enabled` switch.
    #[test]
    fn every_config_section_parses_to_its_vendors_enabled_switch() {
        for vendor in VendorId::all() {
            let text = format!(
                "[{}]
enabled = true
",
                vendor.config_section()
            );
            let config: Config = toml::from_str(&text)
                .unwrap_or_else(|e| panic!("{}: {e}", vendor.config_section()));
            assert!(config.is_enabled(*vendor), "{}", vendor.config_section());
            let others = VendorId::all()
                .iter()
                .filter(|other| *other != vendor && config.is_enabled(**other))
                .count();
            assert_eq!(
                others,
                Config::default().enabled_vendors().len()
                    - usize::from(Config::default().is_enabled(*vendor)),
                "[{}] enabled a different vendor",
                vendor.config_section()
            );
        }
    }

    #[test]
    fn tray_section_parses_and_defaults_to_notify() {
        let file = write_toml("[tray]\nshortcut = \"Ctrl+Shift+U\"\nupdates = \"auto\"\n");
        let config = Config::load_from(file.path()).unwrap();
        assert_eq!(config.tray.shortcut.as_deref(), Some("Ctrl+Shift+U"));
        assert_eq!(config.tray.updates(), UpdateMode::Auto);

        let empty = Config::load_from(write_toml("[ui]\n").path()).unwrap();
        assert_eq!(empty.tray, TrayConfig::default());
        assert_eq!(empty.tray.updates(), UpdateMode::Notify);
        assert_eq!(UpdateMode::parse(" Off "), Some(UpdateMode::Off));
        assert_eq!(UpdateMode::parse("weekly"), None);
        assert_eq!(UpdateMode::Auto.as_str(), "auto");
    }

    #[test]
    fn tray_ignores_removed_menu_bar_keys_for_back_compatibility() {
        let legacy = write_toml(
            "[tray]\nmenu_bar_show_all = false\nmenu_bar_hide_value = true\nmenu_bar_names = \"short\"\nmenu_bar_provider = \"anthropic\"\nmenu_bar_window = \"weekly\"\n",
        );
        let config = Config::load_from(legacy.path()).unwrap();
        assert_eq!(config.tray, TrayConfig::default());
    }

    #[test]
    fn tray_section_rejects_a_misspelled_mode() {
        let file = write_toml("[tray]\nupdates = \"sometimes\"\n");
        assert!(Config::load_from(file.path()).is_err());
    }

    #[test]
    fn tray_width_is_unset_by_default_and_loads_whatever_is_set() {
        assert_eq!(Config::default().tray.width, None);
        let unset = Config::load_from(write_toml("[tray]\nrefresh_minutes = 5\n").path()).unwrap();
        assert_eq!(unset.tray.width, None);
        // Every value loads, 0 included: the tray, which knows the style and
        // the screen, is what holds it to the limits. A width outside them
        // must not be what makes the whole config an error.
        for width in [0, 1, 350, 65535] {
            let file = write_toml(&format!("[tray]\nwidth = {width}\n"));
            assert_eq!(
                Config::load_from(file.path()).unwrap().tray.width,
                Some(width)
            );
        }
    }

    #[test]
    fn tray_refresh_minutes_defaults_to_five_and_parses() {
        let empty = Config::load_from(write_toml("[ui]\n").path()).unwrap();
        assert_eq!(empty.tray.refresh_minutes, None);
        assert_eq!(empty.tray.refresh_minutes(), 5);

        let file = write_toml("[tray]\nrefresh_minutes = 10\n");
        let config = Config::load_from(file.path()).unwrap();
        assert_eq!(config.tray.refresh_minutes(), 10);
    }

    #[test]
    fn tray_refresh_minutes_rejects_values_outside_the_menu() {
        for minutes in ["3", "0", "120"] {
            let file = write_toml(&format!("[tray]\nrefresh_minutes = {minutes}\n"));
            let error = Config::load_from(file.path()).unwrap_err().to_string();
            assert!(error.contains("[tray] refresh_minutes"), "{error}");
            assert!(error.contains("1, 5, 10, 15, 30 or 60"), "{error}");
        }
    }

    #[test]
    fn notifications_default_on_at_97_and_parse_overrides() {
        let empty = Config::load_from(write_toml("[ui]\n").path()).unwrap();
        assert!(empty.notifications.enabled);
        assert_eq!(empty.notifications.threshold, 97);

        let file = write_toml("[notifications]\nenabled = false\nthreshold = 100\n");
        let config = Config::load_from(file.path()).unwrap();
        assert!(!config.notifications.enabled);
        assert_eq!(config.notifications.threshold, 100);
    }

    #[test]
    fn notifications_threshold_rejects_values_outside_1_to_100() {
        for threshold in ["0", "101", "255"] {
            let file = write_toml(&format!("[notifications]\nthreshold = {threshold}\n"));
            let error = Config::load_from(file.path()).unwrap_err().to_string();
            assert!(
                error.contains("[notifications] threshold must be between 1 and 100"),
                "threshold {threshold}: {error}"
            );
        }
        // The boundaries themselves are valid.
        for threshold in ["1", "50", "100"] {
            let file = write_toml(&format!("[notifications]\nthreshold = {threshold}\n"));
            let config = Config::load_from(file.path()).unwrap();
            assert_eq!(config.notifications.threshold.to_string(), threshold);
        }
    }

    #[test]
    fn notification_preferences_round_trip_without_changing_other_sections() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "# keep this\n[tray]\nrefresh_minutes = 10\n").unwrap();
        set_notification_value(&path, "enabled", false.into()).unwrap();
        set_notification_value(&path, "threshold", 85i64.into()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# keep this\n[tray]\nrefresh_minutes = 10"));
        let config = Config::load_from(&path).unwrap();
        assert!(!config.notifications.enabled);
        assert_eq!(config.notifications.threshold, 85);
        assert!(set_notification_value(&path, "threshold", 101i64.into()).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }

    /// #244's whitelist: a real slug round-trips onto that vendor's `enabled`
    /// switch (creating the section when the config never had one) while the
    /// rest of the file is untouched, and a slug that names no built-in vendor
    /// is refused without writing anything.
    #[test]
    fn vendor_enabled_round_trips_and_rejects_unknown_slugs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "# keep\n[zai]\nenabled = true # mine\n").unwrap();

        set_vendor_enabled(&path, "zai", false).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# keep\n"), "{text}");
        assert!(text.contains("enabled = false # mine"), "{text}");
        assert!(!config_enabled(&path, VendorId::Zai));

        set_vendor_enabled(&path, "grok", true).unwrap();
        let config = Config::load_from(&path).unwrap();
        assert!(config.is_enabled(VendorId::Grok));
        assert!(
            !config.is_enabled(VendorId::Deepseek),
            "only the named vendor moves; untouched opt-in vendors stay off"
        );
        assert!(
            config.is_enabled(VendorId::Openai),
            "an untouched default-on vendor is not switched off either"
        );

        for bad in ["", "custom", "not-a-vendor", "anthropic "] {
            let error = set_vendor_enabled(&path, bad, true)
                .unwrap_err()
                .to_string();
            assert!(error.contains("unknown provider"), "{bad}: {error}");
        }
        // A refused write leaves the file byte-for-byte alone.
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("enabled = false # mine")
        );
    }

    /// The doc-level core only ever lands on the vendor's own section, and an
    /// idempotent call does not rewrite the file.
    #[test]
    fn set_vendor_enabled_in_doc_targets_the_section_and_stays_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[grok]\nenabled = true\napi_key = \"k\"\n").unwrap();
        let before = std::fs::metadata(&path).unwrap().modified().unwrap();

        set_vendor_enabled(&path, "grok", true).unwrap();

        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[grok]\nenabled = true\napi_key = \"k\"\n"
        );
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            before
        );

        let mut doc = toml_edit::DocumentMut::new();
        set_vendor_enabled_in_doc(&mut doc, "opencode-go", true).unwrap();
        assert_eq!(doc.to_string(), "[opencode-go]\nenabled = true\n");
        assert!(set_vendor_enabled_in_doc(&mut doc, "mytool", true).is_err());
    }

    fn config_enabled(path: &std::path::Path, vendor: VendorId) -> bool {
        Config::load_from(path).unwrap().is_enabled(vendor)
    }

    #[test]
    fn menu_bar_short_name_defaults_on_and_persists_as_a_bool() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[tray]\n").unwrap();
        assert!(Config::load_from(&path).unwrap().tray.menu_bar_short_name());

        set_tray_value(&path, "menu_bar_short_name", Some(false.into())).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "[tray]\nmenu_bar_short_name = false\n");
        assert!(!Config::load_from(&path).unwrap().tray.menu_bar_short_name());
    }

    #[test]
    fn set_tray_value_writes_refresh_minutes_as_an_integer() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[tray]\nrefresh_minutes = 5 # mine\n").unwrap();

        set_tray_value(&path, "refresh_minutes", Some(10i64.into())).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "[tray]\nrefresh_minutes = 10 # mine\n");
        assert_eq!(Config::load_from(&path).unwrap().tray.refresh_minutes(), 10);

        set_tray_value(&path, "refresh_minutes", None).unwrap();
        assert_eq!(Config::load_from(&path).unwrap().tray.refresh_minutes(), 5);
    }

    #[test]
    fn set_tray_value_creates_replaces_and_removes_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[ui]\n# primary = \"anthropic\"\n").unwrap();

        set_tray_value(&path, "shortcut", Some("Ctrl+Shift+U".into())).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# primary = \"anthropic\""), "{text}");
        assert!(
            text.contains("[tray]\nshortcut = \"Ctrl+Shift+U\""),
            "{text}"
        );

        set_tray_value(&path, "shortcut", Some("Alt+F5".into())).unwrap();
        set_tray_value(&path, "updates", Some("off".into())).unwrap();
        let config = Config::load_from(&path).unwrap();
        assert_eq!(config.tray.shortcut.as_deref(), Some("Alt+F5"));
        assert_eq!(config.tray.updates(), UpdateMode::Off);

        set_tray_value(&path, "shortcut", None).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("shortcut"), "{text}");
        assert!(text.contains("updates = \"off\""), "{text}");

        // Idempotent removal does not rewrite the file.
        let mtime = std::fs::metadata(&path).unwrap().modified().unwrap();
        set_tray_value(&path, "shortcut", None).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), mtime);
    }

    #[test]
    fn set_value_keeps_the_trailing_comment_when_replacing() {
        let mut doc: toml_edit::DocumentMut =
            "[tray]\nshortcut = \"Ctrl+U\" # mine\n".parse().unwrap();
        set_value(&mut doc, "tray", "shortcut", Some("Alt+U".into())).unwrap();
        assert_eq!(doc.to_string(), "[tray]\nshortcut = \"Alt+U\" # mine\n");
    }

    #[test]
    fn set_value_updates_fields_in_a_toml_inline_table() {
        let mut doc: toml_edit::DocumentMut =
            "tray = { shortcut = \"Ctrl+U\" } # mine\n".parse().unwrap();
        set_value(&mut doc, "tray", "shortcut", Some("Alt+U".into())).unwrap();
        assert_eq!(doc.to_string(), "tray = { shortcut = \"Alt+U\" } # mine\n");
    }

    #[test]
    fn enable_vendors_in_creates_a_missing_config() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("sub").join("config.toml");

        enable_vendors_in(&path, &[VendorId::Grok]).unwrap();

        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[grok]
enabled = true
"
        );
        assert!(Config::load_from(&path).unwrap().is_enabled(VendorId::Grok));
    }

    #[test]
    fn enable_vendors_in_keeps_comments_and_appends_the_new_section() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        let original = "# my settings
[zai]
api_key = \"x\" # keep
enabled = false
";
        std::fs::write(&path, original).unwrap();

        enable_vendors_in(&path, &[VendorId::Grok, VendorId::OpenCodeGo]).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with(
                "# my settings
"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "api_key = \"x\" # keep
"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "[grok]
enabled = true
"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "[opencode-go]
enabled = true
"
            ),
            "{text}"
        );
        let config = Config::load_from(&path).unwrap();
        assert!(
            !config.is_enabled(VendorId::Zai),
            "never widens to false, never flips others"
        );
        assert!(config.is_enabled(VendorId::Grok));
        assert!(config.is_enabled(VendorId::OpenCodeGo));
    }

    #[test]
    fn enable_vendors_in_leaves_an_explicit_false_alone() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        let original = "[grok]
enabled = false # off
api_key = \"k\"
";
        std::fs::write(&path, original).unwrap();

        // `enabled = false` in the file is the user having said no. Only the
        // automatic path goes through here — the Settings overlay writes with
        // `set_bool` — so nothing a person does by hand is blocked by this.
        let written = enable_vendors_in(&path, &[VendorId::Grok]).unwrap();

        assert!(written.is_empty(), "{written:?}");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            original,
            "the file must not be rewritten at all"
        );
    }

    #[test]
    fn enable_vendors_in_adds_the_switch_when_the_config_never_mentioned_it() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[grok]\napi_key = \"k\"\n").unwrap();

        let written = enable_vendors_in(&path, &[VendorId::Grok]).unwrap();

        assert_eq!(written, vec![VendorId::Grok]);
        assert!(Config::load_from(&path).unwrap().is_enabled(VendorId::Grok));
    }

    #[test]
    fn enable_vendors_in_enables_a_toml_inline_table() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "grok = { api_key = \"k\" }\n").unwrap();

        let written = enable_vendors_in(&path, &[VendorId::Grok]).unwrap();

        assert_eq!(written, vec![VendorId::Grok]);
        assert!(Config::load_from(&path).unwrap().is_enabled(VendorId::Grok));
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("grok = {"));
    }

    #[test]
    fn enable_vendors_in_is_textually_idempotent() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        let original = "[grok]
enabled = true

# trailing
";
        std::fs::write(&path, original).unwrap();
        let before = std::fs::metadata(&path).unwrap().modified().unwrap();

        enable_vendors_in(&path, &[VendorId::Grok]).unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            before,
            "an unchanged document must not be rewritten"
        );
    }

    #[test]
    fn enable_vendors_in_with_nothing_to_enable_leaves_a_missing_file_missing() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");

        enable_vendors_in(&path, &[]).unwrap();

        assert!(!path.exists());
    }

    /// The whole point of the lock: two processes (here, threads) doing
    /// read-modify-write on the same file must serialize, so no increment is
    /// lost. Fifty increments each, one hundred in the end — an unlocked
    /// read-modify-write races and comes up short.
    #[test]
    fn edit_config_document_serializes_concurrent_increments_without_loss() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[counter]\ncount = 0\n").unwrap();

        let handles: Vec<_> = (0..2)
            .map(|_| {
                let path = path.clone();
                std::thread::spawn(move || -> Result<()> {
                    for _ in 0..50 {
                        // Exercise serialization even if the hosted Windows
                        // runner is slow to sync 50 successive writes. The
                        // user-facing timeout is checked separately below.
                        edit_config_document_within(&path, Duration::from_secs(30), |doc| {
                            let count = doc
                                .get("counter")
                                .and_then(|table| table.get("count"))
                                .and_then(|value| value.as_integer())
                                .unwrap_or(0);
                            set_value(
                                doc,
                                "counter",
                                "count",
                                Some(toml_edit::Value::from(count + 1)),
                            )
                        })?;
                    }
                    Ok(())
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap().unwrap();
        }

        let doc = read_config_document(&path).unwrap();
        let count = doc
            .get("counter")
            .and_then(|table| table.get("count"))
            .and_then(|value| value.as_integer())
            .unwrap();
        assert_eq!(count, 100, "no increment may be lost");
    }

    /// A lock held past the timeout (100 ms here; the production timeout is
    /// [`CONFIG_LOCK_TIMEOUT`]) fails with the retry message and leaves the
    /// file byte-for-byte untouched — and the next edit after the holder
    /// drops the lock goes through.
    #[test]
    fn edit_config_document_times_out_and_leaves_the_file_untouched() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        let original = "[ui]\nprimary = \"zai\"\n";
        std::fs::write(&path, original).unwrap();
        let lock_path = config_lock_path(&path);

        let held = crate::cache::acquire_lock(&lock_path, Duration::from_secs(30)).unwrap();
        let error = edit_config_document_within(&path, Duration::from_millis(100), |doc| {
            set_value(doc, "tray", "updates", Some(toml_edit::Value::from("auto")))
        })
        .expect_err("a lock held past the timeout must fail the edit");
        assert_eq!(
            error.user_message(),
            "config.toml is being saved by another process; try again."
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        drop(held);

        edit_config_document(&path, |doc| {
            set_value(doc, "tray", "updates", Some(toml_edit::Value::from("auto")))
        })
        .unwrap();
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains(r#"updates = "auto""#)
        );
        assert!(lock_path.exists(), "the lock file lives beside the config");
    }

    /// A failed edit writes nothing: the file keeps its original bytes, and
    /// the lock is released so the next edit goes through.
    #[test]
    fn edit_config_document_writes_nothing_when_the_edit_fails() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        let original = "[ui]\nprimary = \"zai\"\n";
        std::fs::write(&path, original).unwrap();

        let error = edit_config_document(&path, |_doc| -> Result<()> {
            Err(AppError::Other("the edit refused".into()))
        })
        .expect_err("a failed edit must fail the call");
        assert_eq!(error.user_message(), "the edit refused");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

        // The lock did not stick: a follow-up edit under the lock succeeds.
        set_vendor_enabled(&path, "deepseek", true).unwrap();
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("enabled = true")
        );
    }

    /// An edit that leaves the document empty removes the file: the empty
    /// document is the missing file's twin, and the key check's restore uses
    /// this to take back a file the check created.
    #[test]
    fn edit_config_document_removes_the_file_when_the_document_is_left_empty() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[ui]\nprimary = \"zai\"\n").unwrap();

        edit_config_document(&path, |doc| {
            doc.clear();
            Ok(())
        })
        .unwrap();
        assert!(
            !path.exists(),
            "an emptied config must not linger as an empty file"
        );
    }

    /// A config that holds only the user's comments is not an empty one: an
    /// edit that adds a section and takes it back (the key check's write and
    /// restore) leaves the file in place, byte for byte.
    #[test]
    fn edit_config_document_keeps_a_file_that_still_holds_comments() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        let original = "# my notes\n# [zai]\n# enabled = true\n";
        std::fs::write(&path, original).unwrap();

        edit_config_document(&path, |doc| {
            doc["zai"] = toml_edit::table();
            doc["zai"]["api_key"] = toml_edit::value("candidate");
            Ok(())
        })
        .unwrap();
        edit_config_document(&path, |doc| {
            doc.remove("zai");
            Ok(())
        })
        .unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    }

    /// An unchanged document is not rewritten (the writers' old
    /// before/after rule, now inside the lock): the file's mtime is
    /// untouched.
    #[test]
    fn edit_config_document_skips_the_write_when_the_document_is_unchanged() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[deepseek]\nenabled = true\n").unwrap();
        let before = std::fs::metadata(&path).unwrap().modified().unwrap();

        set_vendor_enabled(&path, "deepseek", true).unwrap();

        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            before,
            "an unchanged document must not be rewritten"
        );
    }
    /// The `[keychain]` tier: last after env and inline, injected lookup —
    /// never a real Keychain (the hermeticity invariant).
    #[test]
    fn keychain_tier_is_used_only_after_env_and_inline() {
        let _g = env_guard();
        let var = "AI_USAGEBAR_TEST_KEYCHAIN_ZAI";
        unsafe { std::env::remove_var(var) };
        let mut cfg = Config::default();
        cfg.zai.api_key_env = var.to_string();
        cfg.keychain.insert("zai".into(), "MyZaiKey".into());

        let lookup = |service: &str| Ok((service == "MyZaiKey").then(|| "kc-key".to_string()));

        // Neither env nor inline: the Keychain entry resolves.
        assert_eq!(
            cfg.resolve_account_api_key_for_with(VendorId::Zai, None, Some(&lookup))
                .unwrap(),
            "kc-key"
        );

        // Inline wins, and the Keychain is not read at all in that case.
        let unreachable = |_: &str| -> Result<Option<String>> {
            panic!("the Keychain must not be read when env or inline resolved")
        };
        cfg.zai.api_key = Some("inline-key".into());
        assert_eq!(
            cfg.resolve_account_api_key_for_with(VendorId::Zai, None, Some(&unreachable))
                .unwrap(),
            "inline-key"
        );

        // Env beats both.
        unsafe { std::env::set_var(var, "env-key") };
        assert_eq!(
            cfg.resolve_account_api_key_for_with(VendorId::Zai, None, Some(&unreachable))
                .unwrap(),
            "env-key"
        );
        unsafe { std::env::remove_var(var) };
    }

    /// With no entry, or on a platform without a Keychain, the error text is
    /// identical to what it was before the `[keychain]` table existed.
    #[test]
    fn keychain_tier_is_inert_without_an_entry_or_a_keychain() {
        let _g = env_guard();
        let var = "AI_USAGEBAR_TEST_KEYCHAIN_INERT";
        unsafe { std::env::remove_var(var) };
        let mut cfg = Config::default();
        cfg.zai.api_key_env = var.to_string();
        let expected = resolve_api_key("Zai", var, None).unwrap_err().to_string();
        let unreachable = |_: &str| -> Result<Option<String>> {
            panic!("no entry is declared, so nothing may be read")
        };

        let err = cfg
            .resolve_account_api_key_for_with(VendorId::Zai, None, Some(&unreachable))
            .unwrap_err();
        assert_eq!(err.to_string(), expected);

        // Declared, but off macOS (no lookup): still the historical error.
        cfg.keychain.insert("zai".into(), "MyZaiKey".into());
        let err = cfg
            .resolve_account_api_key_for_with(VendorId::Zai, None, None)
            .unwrap_err();
        assert_eq!(err.to_string(), expected);
    }

    /// A declared entry never falls back to "export ZAI_API_KEY". A missing
    /// item names the service and the command that creates it, and a locked
    /// or denied Keychain returns the lookup's error.
    #[test]
    fn keychain_tier_failures_name_the_keychain_not_the_env_var() {
        let _g = env_guard();
        let var = "AI_USAGEBAR_TEST_KEYCHAIN_MISSING";
        unsafe { std::env::remove_var(var) };
        let mut cfg = Config::default();
        cfg.zai.api_key_env = var.to_string();
        cfg.keychain.insert("zai".into(), "MyZaiKey".into());

        let err = cfg
            .resolve_account_api_key_for_with(VendorId::Zai, None, Some(&|_| Ok(None)))
            .unwrap_err();
        assert!(matches!(err, AppError::Credentials(_)), "{err}");
        let text = err.to_string();
        assert!(text.contains("\"MyZaiKey\""), "{text}");
        assert!(text.contains("security add-generic-password"), "{text}");
        assert!(!text.contains(var), "{text}");

        let err = cfg
            .resolve_account_api_key_for_with(
                VendorId::Zai,
                None,
                Some(&|_| Err(AppError::Credentials("Keychain is locked".into()))),
            )
            .unwrap_err();
        assert!(err.to_string().contains("Keychain is locked"), "{err}");
    }

    #[test]
    fn keychain_named_account_gets_only_its_own_entry() {
        let _g = env_guard();
        let mut cfg = Config::default();
        cfg.zai.accounts = vec![ApiKeyAccount {
            label: "work".into(),
            api_key_env: None,
            api_key: None,
            management_api_key_env: None,
            monthly_limit: None,
        }];
        cfg.keychain.insert("zai".into(), "DefaultZaiKey".into());
        cfg.keychain.insert("zai.work".into(), "WorkZaiKey".into());

        // Its own entry, never the default account's (issues #14/#15 rule).
        assert_eq!(
            cfg.resolve_account_api_key_for_with(
                VendorId::Zai,
                Some("work"),
                Some(&|s| Ok((s == "WorkZaiKey").then(|| "work-key".to_string())))
            )
            .unwrap(),
            "work-key"
        );

        // Without its own entry, a named account errors — it must not fall
        // through to the default account's Keychain key.
        cfg.keychain.remove("zai.work");
        let err = cfg
            .resolve_account_api_key_for_with(
                VendorId::Zai,
                Some("work"),
                Some(&|_| Ok(Some("default-key".to_string()))),
            )
            .unwrap_err();
        assert!(err.to_string().contains("account \"work\""), "{}", err);
    }

    #[test]
    fn keychain_table_rejects_unknown_sections_and_labels() {
        let mut cfg = Config::default();
        cfg.keychain.insert("cursor".into(), "Svc".into());
        let err = cfg.validate().unwrap_err();
        assert!(err.to_string().contains("would never be read"), "{}", err);

        let mut cfg = Config::default();
        cfg.keychain.insert("zai.ghost".into(), "Svc".into());
        let err = cfg.validate().unwrap_err();
        assert!(err.to_string().contains("labeled \"ghost\""), "{}", err);

        // These are the names the Add Key dialog refuses too.
        for bad in ["  ", " Svc", "Svc\n", "S\u{1b}vc"] {
            let mut cfg = Config::default();
            cfg.keychain.insert("zai".into(), bad.into());
            let err = cfg.validate().unwrap_err();
            assert!(err.to_string().contains("service name"), "{}", err);
        }

        // A valid default entry and a valid named one both pass.
        let mut cfg = Config::default();
        cfg.zai.accounts = vec![ApiKeyAccount {
            label: "work".into(),
            api_key_env: Some("AI_USAGEBAR_TEST_KEYCHAIN_WORK".into()),
            api_key: None,
            management_api_key_env: None,
            monthly_limit: None,
        }];
        cfg.keychain.insert("zai".into(), "Svc".into());
        cfg.keychain.insert("zai.work".into(), "SvcWork".into());
        cfg.validate().unwrap();
    }

    #[test]
    fn custom_provider_group_and_account_validation() {
        let make = |id: &str, short: &str, name: &str, group: Option<&str>, acct: Option<&str>| {
            CustomProviderConfig {
                id: id.into(),
                name: name.into(),
                short_name: short.into(),
                group: group.map(str::to_owned),
                account: acct.map(str::to_owned),
                enabled: true,
                url: "https://api.example.com/usage".into(),
                api_key: Some("secret".into()),
                metrics: vec![CustomMetricSpec {
                    label: "Quota".into(),
                    percent: Some("/pct".into()),
                    ..Default::default()
                }],
                ..Default::default()
            }
        };

        let cfg_with = |custom: Vec<CustomProviderConfig>| Config {
            custom,
            ..Default::default()
        };

        // Valid grouped pair sharing a display name.
        let cfg = cfg_with(vec![
            make(
                "gem_personal",
                "gmp",
                "Gemini",
                Some("gemini"),
                Some("personal"),
            ),
            make("gem_work", "gmw", "Gemini", Some("gemini"), Some("work")),
        ]);
        cfg.validate().unwrap();
        assert_eq!(cfg.custom[0].report_id(), "custom:gemini@personal");
        assert_eq!(cfg.custom[1].report_id(), "custom:gemini@work");

        // Incomplete pair: group without account, and account without group.
        assert!(
            cfg_with(vec![make("g1", "gaa", "Gemini", Some("gemini"), None)])
                .validate()
                .is_err()
        );
        assert!(
            cfg_with(vec![make("g1", "gab", "Gemini", None, Some("personal"))])
                .validate()
                .is_err()
        );

        // Duplicate (group, account).
        assert!(
            cfg_with(vec![
                make("g1", "gac", "Gemini", Some("gemini"), Some("work")),
                make("g2", "gad", "Gemini", Some("gemini"), Some("work")),
            ])
            .validate()
            .is_err()
        );

        // Conflicting display names within the same group.
        assert!(
            cfg_with(vec![
                make("g1", "gae", "Gemini", Some("gemini"), Some("personal")),
                make("g2", "gaf", "Google Gemini", Some("gemini"), Some("work")),
            ])
            .validate()
            .is_err()
        );

        // Invalid group slug or '@' in account.
        assert!(
            cfg_with(vec![make(
                "g1",
                "gag",
                "Gemini",
                Some("Bad Group"),
                Some("work")
            )])
            .validate()
            .is_err()
        );
        assert!(
            cfg_with(vec![make(
                "g1",
                "gah",
                "Gemini",
                Some("gemini"),
                Some("a@b")
            )])
            .validate()
            .is_err()
        );

        // Ungrouped id colliding with a group slug.
        assert!(
            cfg_with(vec![
                make("gemini", "gai", "Gemini Solo", None, None),
                make("gem_work", "gaj", "Gemini", Some("gemini"), Some("work")),
            ])
            .validate()
            .is_err()
        );
    }

    #[test]
    fn hidden_accounts_default_to_none_and_stay_out_of_a_serialized_config() {
        let cfg: Config = toml::from_str("[ui]\nprimary = \"openai\"\n").unwrap();
        assert!(cfg.ui.hidden_accounts.is_empty());
        assert!(!cfg.ui.is_account_hidden("openai"));
        assert!(
            !toml::to_string(&cfg).unwrap().contains("hidden_accounts"),
            "an unset list must not appear in a serialized config"
        );
    }

    #[test]
    fn is_account_hidden_matches_whole_ids_only() {
        let cfg: Config = toml::from_str(
            "[ui]\nhidden_accounts = [\"openai@personal\", \"custom:example@work\", \"not an id\"]\n",
        )
        .unwrap();
        cfg.validate()
            .expect("an id that names no account is not a config error");
        assert!(cfg.ui.is_account_hidden("openai@personal"));
        assert!(cfg.ui.is_account_hidden("custom:example@work"));
        // Neither the provider nor a sibling account is caught by a prefix.
        assert!(!cfg.ui.is_account_hidden("openai"));
        assert!(!cfg.ui.is_account_hidden("openai@personal-2"));
        assert!(!cfg.ui.is_account_hidden("custom:example"));
    }

    #[test]
    fn set_hidden_accounts_edits_only_its_own_key() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        let original = "# keep comment\n[ui]\nprimary = \"openai\"\n\n[openai]\nenabled = true\n[[openai.accounts]]\nlabel = \"personal\"\ncodex_auth_path = \"/nonexistent/personal-auth.json\"\n";
        std::fs::write(&path, original).unwrap();

        edit_config_document(&path, |doc| {
            set_hidden_accounts_in_doc(
                doc,
                &[
                    ("openai@personal".to_string(), false),
                    ("custom:example@work".to_string(), false),
                    // Hiding twice lists the id once.
                    ("openai@personal".to_string(), false),
                ],
            )
        })
        .unwrap();

        let cfg = Config::load_from(&path).unwrap();
        assert_eq!(
            cfg.ui.hidden_accounts,
            vec!["openai@personal", "custom:example@work"]
        );
        assert_eq!(cfg.openai.accounts.len(), 1, "the account block stays");

        // Showing one keeps the other, in place.
        edit_config_document(&path, |doc| {
            set_hidden_accounts_in_doc(doc, &[("openai@personal".to_string(), true)])
        })
        .unwrap();
        let cfg = Config::load_from(&path).unwrap();
        assert_eq!(cfg.ui.hidden_accounts, vec!["custom:example@work"]);

        // Showing the last one removes the key and nothing else.
        edit_config_document(&path, |doc| {
            set_hidden_accounts_in_doc(doc, &[("custom:example@work".to_string(), true)])
        })
        .unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    }

    #[test]
    fn showing_an_account_in_a_config_without_ui_adds_no_section() {
        let mut doc: toml_edit::DocumentMut = "[openai]\nenabled = true\n".parse().unwrap();
        set_hidden_accounts_in_doc(&mut doc, &[("openai@personal".to_string(), true)]).unwrap();
        assert_eq!(doc.to_string(), "[openai]\nenabled = true\n");
    }
    /// A list the user laid out by hand, one id per line with a note beside
    /// each. A Settings save reaches the setter on every save, so "nothing to
    /// change" has to mean "nothing written".
    const HAND_FORMATTED_HIDDEN_ACCOUNTS: &str = "[ui]
hidden_accounts = [
    \"openai@personal\", # on holiday
    # back next quarter
    \"custom:example@work\", # until March
] # reviewed monthly
primary = \"openai\"
";

    fn hidden_accounts_after(source: &str, updates: &[(&str, bool)]) -> String {
        let mut doc: toml_edit::DocumentMut = source.parse().unwrap();
        let updates: Vec<(String, bool)> = updates
            .iter()
            .map(|(id, visible)| ((*id).to_string(), *visible))
            .collect();
        set_hidden_accounts_in_doc(&mut doc, &updates).unwrap();
        doc.to_string()
    }

    #[test]
    fn an_update_that_changes_nothing_leaves_the_document_as_it_was() {
        let unchanged: [&[(&str, bool)]; 3] = [
            // A save that touched no account row, and `settings apply`, which
            // carries none.
            &[],
            // Hiding what is already hidden.
            &[("openai@personal", false)],
            // Showing what is not listed.
            &[("openai@work", true)],
        ];
        for updates in unchanged {
            assert_eq!(
                hidden_accounts_after(HAND_FORMATTED_HIDDEN_ACCOUNTS, updates),
                HAND_FORMATTED_HIDDEN_ACCOUNTS,
                "{updates:?}"
            );
        }
    }

    #[test]
    fn an_empty_list_the_user_wrote_is_not_removed() {
        let explicit = "[ui]\nhidden_accounts = []\n";
        assert_eq!(hidden_accounts_after(explicit, &[]), explicit);
        assert_eq!(
            hidden_accounts_after(explicit, &[("openai@work", true)]),
            explicit
        );
        assert_eq!(
            hidden_accounts_after(explicit, &[("openai@work", false)]),
            "[ui]\nhidden_accounts = [\"openai@work\"]\n"
        );
    }

    #[test]
    fn hiding_one_more_account_keeps_the_layout_and_comments_of_the_others() {
        assert_eq!(
            hidden_accounts_after(HAND_FORMATTED_HIDDEN_ACCOUNTS, &[("openai@work", false)]),
            "[ui]
hidden_accounts = [
    \"openai@personal\", # on holiday
    # back next quarter
    \"custom:example@work\", # until March
    \"openai@work\",
] # reviewed monthly
primary = \"openai\"
"
        );
        // A one-line list stays on one line.
        assert_eq!(
            hidden_accounts_after(
                "[ui]\nhidden_accounts = [\"openai@personal\"] # note\n",
                &[("openai@work", false)]
            ),
            "[ui]\nhidden_accounts = [\"openai@personal\", \"openai@work\"] # note\n"
        );
    }

    #[test]
    fn showing_an_account_takes_its_own_comment_and_leaves_its_neighbours() {
        // The first of two: its note goes with it, the other keeps its own
        // line, the comment above it and the note beside it.
        assert_eq!(
            hidden_accounts_after(HAND_FORMATTED_HIDDEN_ACCOUNTS, &[("openai@personal", true)]),
            "[ui]
hidden_accounts = [
    # back next quarter
    \"custom:example@work\", # until March
] # reviewed monthly
primary = \"openai\"
"
        );
        // The last of two: the one before it keeps its note.
        assert_eq!(
            hidden_accounts_after(
                HAND_FORMATTED_HIDDEN_ACCOUNTS,
                &[("custom:example@work", true)]
            ),
            "[ui]
hidden_accounts = [
    \"openai@personal\", # on holiday
] # reviewed monthly
primary = \"openai\"
"
        );
        // The middle of three on one line, and a repeated id.
        assert_eq!(
            hidden_accounts_after(
                "[ui]\nhidden_accounts = [\"a@1\", \"b@2\", \"c@3\", \"b@2\"]\n",
                &[("b@2", true)]
            ),
            "[ui]\nhidden_accounts = [\"a@1\", \"c@3\"]\n"
        );
        // Both: the key goes, the rest of the section stays.
        assert_eq!(
            hidden_accounts_after(
                HAND_FORMATTED_HIDDEN_ACCOUNTS,
                &[("openai@personal", true), ("custom:example@work", true)]
            ),
            "[ui]\nprimary = \"openai\"\n"
        );
    }

    /// Without a comma after the last id, toml_edit keeps the text before the
    /// closing bracket on that last item instead of on the array. The edits
    /// have to find it there, or a new id lands after the line break and a
    /// removal pulls the bracket up a line.
    #[test]
    fn a_list_without_a_trailing_comma_is_edited_in_place_too() {
        let source = "[ui]
hidden_accounts = [
    \"openai@personal\", # on holiday
    \"custom:example@work\" # until March
]
";
        let one_more = "[ui]
hidden_accounts = [
    \"openai@personal\", # on holiday
    \"custom:example@work\", # until March
    \"openai@work\"
]
";
        assert_eq!(
            hidden_accounts_after(source, &[("openai@work", false)]),
            one_more
        );
        assert_eq!(
            hidden_accounts_after(one_more, &[("openai@work", true)]),
            source
        );
        assert_eq!(
            hidden_accounts_after(source, &[("custom:example@work", true)]),
            "[ui]\nhidden_accounts = [\n    \"openai@personal\" # on holiday\n]\n"
        );
        assert_eq!(
            hidden_accounts_after(source, &[("openai@personal", true)]),
            "[ui]\nhidden_accounts = [\n    \"custom:example@work\" # until March\n]\n"
        );
        // No comments, and a one-line list padded with spaces.
        assert_eq!(
            hidden_accounts_after(
                "[ui]\nhidden_accounts = [\n    \"a@1\",\n    \"b@2\"\n]\n",
                &[("b@2", true)]
            ),
            "[ui]\nhidden_accounts = [\n    \"a@1\"\n]\n"
        );
        let padded = "[ui]\nhidden_accounts = [ \"a@1\", \"b@2\" ]\n";
        assert_eq!(
            hidden_accounts_after(padded, &[("c@3", false)]),
            "[ui]\nhidden_accounts = [ \"a@1\", \"b@2\", \"c@3\" ]\n"
        );
        assert_eq!(
            hidden_accounts_after(padded, &[("b@2", true)]),
            "[ui]\nhidden_accounts = [ \"a@1\" ]\n"
        );
    }

    #[test]
    fn a_hidden_accounts_key_that_is_not_a_list_is_reported_not_overwritten() {
        let source = "[ui]\nhidden_accounts = \"openai@personal\"\n";
        let mut doc: toml_edit::DocumentMut = source.parse().unwrap();
        // No update, no opinion: the config loader is what rejects the file.
        set_hidden_accounts_in_doc(&mut doc, &[]).unwrap();
        for visible in [false, true] {
            let error =
                set_hidden_accounts_in_doc(&mut doc, &[("openai@work".to_string(), visible)])
                    .unwrap_err()
                    .to_string();
            assert!(
                error.contains("[ui] hidden_accounts is string, expected an array"),
                "{error}"
            );
        }
        assert_eq!(doc.to_string(), source);
    }
}
