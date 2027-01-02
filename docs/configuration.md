# Configuration reference

The config file is `$XDG_CONFIG_HOME/ai-usagebar/config.toml` on Linux
(`~/.config/ai-usagebar/config.toml` when `XDG_CONFIG_HOME` is unset) and
`~/Library/Application Support/ai-usagebar/config.toml` on macOS. If that file
does not exist, an existing `~/.config/ai-usagebar/config.toml` is read
instead; it is never moved. On Windows, use
`%APPDATA%\ai-usagebar\config\config.toml`. All fields are optional.
Claude, Codex, Z.AI, and
OpenRouter are enabled by default; other providers are opt-in. The commented
example shows the defaults and provider-specific settings.

For Antigravity credentials and supported integrations, see
[Google's Antigravity FAQ](https://antigravity.google/docs/faq).

Qwen Code uses the CLI’s `qwen-subscription` login. After signing in with `qwen`, set `enabled = true` under `[qwen]`. The provider reads and refreshes `~/.qwen/subscription_credentials.json`. Set `credentials_path` to use another location. Automatic detection leaves this provider disabled. Alibaba Cloud Bailian console sessions use `[modelstudio]`.

Muse Code subscription quotas use the official CLI's existing file-based
OAuth login. Enable `[muse-code] enabled = true`, optionally with a
`credentials_path`. It remains opt-in during detection. See
[Muse Code setup](muse-code.md) for paths, the five-minute request bound,
and Meta's idle-window missing-data limitation.

Both binaries accept `--config <PATH>` to use an alternate file instead of the
default location (`%APPDATA%\ai-usagebar\config\config.toml` on Windows). The file
must already exist; loads and the Settings overlay then read and write that
file for the whole process, so a test config never touches the real one:

```bash
ai-usagebar --vendor kimi --config ./config.test.toml --watch 5
ai-usagebar-tui --config ./config.test.toml
```

The macOS and Windows tray's **Add key** dialog checks a new API key with
the provider. If the check fails or cannot clear the provider's cache first,
it restores the previous key and enabled state, in both standard and inline
TOML provider tables. Other settings and comments are preserved, as are edits
you make while the check is running.

```toml
[ui]
# Which vendor the widget shows when --vendor is omitted, AND which tab
# is selected when the TUI opens. Defaults to anthropic when not set.
# Only a vendor that is enabled can be primary.
# primary = "anthropic"   # any vendor slug, e.g. anthropic | anthropic_api | openai | copilot
#                         # | ollama | zai | openrouter | deepseek | deepinfra | kimi | kilo | novita
#                         # | synthetic | deeprelay | mistral | moonshot | grok | supergrok | grokbot
#                         # | antigravity | cursor | minimax | kiro | nous | opencode-go | commandcode
#                         # | orcarouter | modelstudio | lyceum | martllm | explabs | fireworks | devin
#                         # | cline | muse-code | droid | venice | bf16 | openkodo
# Which vendors the Overview lists, in this order. The TUI tab bar leads with
# the same list; enabled vendors left off it follow in the canonical order.
# Omit for every enabled vendor. A repeated slug keeps its first occurrence;
# an empty list is set, and is not the same as omitting the key.
# `usage --json` includes `overview_vendors` only when this is set, so a
# frontend can order cards without reading this file.
# overview_vendors = ["anthropic", "openai", "supergrok"]
# Colour a provider's name when its official status page flags one of its
# components. false contacts no status page. Default true; see
# vendor-endpoints.md, "Service status".
# provider_status = true
# Accounts turned off one by one, by `usage --json` entry id. A listed account
# is not shown and not fetched; see "Turning one account off" below.
# hidden_accounts = ["openai@personal", "custom:example@work"]

[tray]
# The opt-in Linux tray (`--features linux-tray`) places the popover on
# Hyprland through `hyprctl`, including the cursor read at a click. This is
# that executable's absolute path; `~` is expanded, and it is never searched
# on PATH. With no key it is `/usr/bin/hyprctl`, as before. A path that does
# not exist simply leaves placement to the compositor; an empty or relative
# value is refused at load on Linux, and the tray falls back to
# its defaults (the reason goes to its stderr).
# hyprctl_binary = "/usr/bin/hyprctl"

[context]
enabled = false           # opt in, then press c in ai-usagebar-tui
# projects_path = "~/.claude/projects"
# context_window_tokens = 200000  # optional fallback denominator
# [context.model_context_window_tokens]
# "claude-opus-4-6" = 1000000    # exact model id overrides the fallback
# While enabled, `usage` (and the tray/Omarchy panels built on it) also shows
# the most recent Claude Code sessions on the Claude entry as a "Sessions"
# group: one row per session with its context health on the same severity
# colors as quota meters, plus the model and last-active time. Each Claude
# account whose sessions are working or waiting on you also gets an "Activity"
# row ("2 working · 1 waiting") and an `activity` field, read from the
# `sessions/` directory in that account's config directory.

# Quota-threshold desktop notifications. On by default at 97%: a window that
# crosses the threshold raises one notification per crossing (Linux uses
# notify-send; macOS uses Notification Center; Windows shows
# a toast). A window re-arms only when
# usage drops 7 points below the threshold (0% for thresholds of 7 or less)
# or its reset moves later, and
# banked reset credits (Codex, SuperGrok) notify 48h before they expire.
# [notifications]
# enabled = true    # false turns every quota/expiry notification off
# threshold = 97    # 1..=100; at 100 only an exhausted window notifies

[anthropic]
enabled = true
# credentials_path = "/home/you/.claude/.credentials.json"

[anthropic_api]
enabled = true             # disabled by default; requires organization report access
api_key_env = "ANTHROPIC_ADMIN_KEY"
# api_key = "..."         # authorized report credential; chmod 600 if inline
# monthly_limit = 1000     # optional positive, finite USD display limit

[openai]
enabled = true
# codex_auth_path = "/home/you/.codex/auth.json"

[copilot]
enabled = false           # opt in after `gh auth login --web`
# Uses `gh auth token`; GITHUB_COPILOT_TOKEN is an optional explicit override.
# [[copilot.accounts]]     # one entry per GitHub login, each with its own plan
# label = "work"           # --account work, and the cache subdir
# user = "my-work-login"   # the login from `gh auth status`, not an email
# show_default_account = true   # false hides the active-gh entry once named

[zai]
enabled = true
api_key_env = "ZAI_API_KEY"
# api_key = "..."          # used if ZAI_API_KEY is unset; chmod 600 the file!
# On macOS the key can instead stay in the login Keychain. Name its service
# in the top-level [keychain] table (`zai` here, or `"zai.work"` for a named
# account). It is checked after ZAI_API_KEY and the inline api_key:
#   [keychain]
#   zai = "MyZaiKey"
# Create the item with `security add-generic-password -a "$USER" -s MyZaiKey -w`.
# It is read by service name and by the account "$USER". The service name
# is stored in this file in plaintext; only the key stays in the Keychain.
# The popover's Add Key dialog accepts the same reference: type
# kc:MyZaiKey in the field and an accepted check writes the entry.
# plan_tier = "lite"       # lite | pro | max — display-only

[openrouter]
enabled = true
api_key_env = "OPENROUTER_API_KEY"
# api_key = "sk-or-v1-..."
# headline = "percent"          # "percent" | "amount"; see "Balance tanks" below
# show_default_account = false  # hide default when named accounts exist

# [[openrouter.accounts]]
# label = "work"
# api_key_env = "OPENROUTER_WORK_API_KEY"
# api_key = "sk-or-v1-..."      # optional fallback; chmod 600 if inline
# One entry per workspace; keys inside one workspace share its billing
# account, so the per-entry split is per login session, not per key within
# a bill. See docs/openrouter-accounts.md.

[deepseek]
enabled = true             # disabled by default; enable once you add an API key
api_key_env = "DEEPSEEK_API_KEY"
# api_key = "sk-..."       # used if DEEPSEEK_API_KEY is unset; chmod 600 the file!
# display_limit = 200      # tank size in USD; see "Balance tanks" below
# headline = "amount"      # "amount" | "percent"

[deepinfra]
enabled = true             # disabled by default; enable once you add an API key
api_key_env = "DEEPINFRA_API_KEY"
# api_key = "..."          # used if DEEPINFRA_API_KEY is unset; chmod 600 the file!
# display_limit = 50       # optional prepaid tank size in USD
# headline = "amount"      # "amount" | "percent"

[kimi]
enabled = true             # disabled by default; a Kimi Code CLI login is enough
# Log in with `kimi` and ai-usagebar reads the OAuth session the CLI already
# stored, refreshing it in place when it expires — no key to create or paste.
# An API key still wins when one is set; a Kimi For Coding subscription can
# issue one at kimi.com/code/console, and a platform key works too.
api_key_env = "KIMI_API_KEY"
# api_key = "sk-..."       # used if KIMI_API_KEY is unset; chmod 600 the file!
# credentials_path = "~/.kimi-code/credentials/kimi-code.json"  # CLI login file
# region = "auto"          # auto follows ~/.kimi-code/region
#                          # cn -> api.kimi.com | global -> api.kimi.ai

[minimax]
enabled = true             # disabled by default; enable once you add an API key
api_key_env = "MINIMAX_API_KEY"
# api_key = "..."          # used if MINIMAX_API_KEY is unset; chmod 600 the file!
# region = "global"        # global -> api.minimax.io | cn -> api.minimaxi.com

# --- Account-balance vendors (all opt-in) ---

[kilo]
enabled = true             # disabled by default; enable once you add an API key
api_key_env = "KILO_API_KEY"
# api_key = "..."          # used if KILO_API_KEY is unset; chmod 600 the file!
# organization_id = "org_..."   # team balance; omit for the personal balance
# display_limit = 200           # tank size in USD; see "Balance tanks" below
# headline = "amount"           # "amount" | "percent"

[novita]
enabled = true             # disabled by default; enable once you add an API key
api_key_env = "NOVITA_API_KEY"
# api_key = "..."          # used if NOVITA_API_KEY is unset; chmod 600 the file!
# display_limit = 200      # tank size in USD; see "Balance tanks" below
# headline = "amount"      # "amount" | "percent"

[lyceum]
enabled = true              # disabled by default; enable once you add an API key
api_key_env = "LYCEUM_API_KEY"
# api_key = "..."           # inline fallback; chmod 600 the file if used
# [[lyceum.accounts]]       # optional named API-key accounts
# label = "work"
# api_key_env = "LYCEUM_WORK_API_KEY"
# api_key = "..."

[martllm]
enabled = true              # disabled by default; enable after setting a key
api_key_env = "MARTLLM_API_KEY"
# api_key = "..."           # inline fallback; chmod 600 the file if used

[venice]
enabled = true              # disabled by default; use an inference key
api_key_env = "VENICE_API_KEY"
# api_key = "..."           # inline fallback; chmod 600 the file if used

[bf16]
enabled = true              # disabled by default; enable after setting a key
api_key_env = "BF16_API_KEY"
# api_key = "..."           # inline fallback; chmod 600 the file if used

[openkodo]
enabled = true              # disabled by default; enable after setting a key
api_key_env = "OPENKODO_API_KEY"
# api_key = "ok_live_..."   # inline fallback; chmod 600 the file if used

[fireworks]
enabled = true              # disabled by default
account_id = "my-account"    # explicit account ID from the Fireworks console
api_key_env = "FIREWORKS_API_KEY"
# api_key = "..."           # inline fallback; chmod 600 the file if used
# Rated USD cost so far in the current UTC month. Not an available balance.

[orcarouter]
enabled = true             # disabled by default; enable once you add an API key
api_key_env = "ORCAROUTER_API_KEY"
# api_key = "sk-orca-..."  # used if ORCAROUTER_API_KEY is unset; chmod 600 the file!

[explabs]
enabled = false            # opt in with an Experiential Labs API key
api_key_env = "EXPLABS_API_KEY"
# api_key = "..."          # inline fallback; chmod 600 the file if used
# Shows the wallet and daily Free core tokens or paid included credits when reported.

[ollama]
# Disabled by default; enable after minting a key at
# https://ollama.com/settings/keys (Bearer for https://ollama.com/api/balance).
enabled = true
api_key_env = "OLLAMA_API_KEY"
# api_key = "..."          # used if OLLAMA_API_KEY is unset; chmod 600 the file!

[deeprelay]
enabled = true             # disabled by default; enable once you add an API key
# The key needs the `billing:read` scope; the dashboard's default key has it.
api_key_env = "DEEPRELAY_API_KEY"
# api_key = "deeprelay_live_..."   # used if DEEPRELAY_API_KEY is unset; chmod 600!

[mistral]
enabled = true             # disabled by default; enable once you add a key
# Reads the monthly API and Vibe Code budgets. The key must be supplied
# explicitly: ai-usagebar never discovers credentials on its own.
api_key_env = "MISTRAL_API_KEY"
# api_key = "mst-..."      # used if MISTRAL_API_KEY is unset; chmod 600!

[moonshot]
enabled = true             # disabled by default; enable once you add an API key
api_key_env = "MOONSHOT_API_KEY"
# api_key = "sk-..."       # used if MOONSHOT_API_KEY is unset; chmod 600 the file!
# region = "global"        # global → api.moonshot.ai (USD) | cn → api.moonshot.cn (CNY)
# display_limit = 200      # tank size in the region's currency; see "Balance tanks"
# headline = "amount"      # "amount" | "percent"

[grok]
enabled = true             # disabled by default; enable once you add an API key
# The xAI *Management* key, NOT the inference key.
api_key_env = "XAI_MANAGEMENT_KEY"
# api_key = "..."          # used if XAI_MANAGEMENT_KEY is unset; chmod 600 the file!
# Required for organization-scoped keys; auto-resolved for team-scoped ones.
# team_id = "..."
# display_limit = 200      # tank size in USD; see "Balance tanks" below
# headline = "amount"      # "amount" | "percent"

[supergrok]
enabled = true             # disabled by default; enable once you've run `grok login`
# Included usage from the official Grok CLI's `/usage` billing call (overall
# % plus product slices, and additional usage when the document reports it).
# Distinct from `[grok]`, which is Management API prepaid dollars — that API
# does not report the SuperGrok weekly pool. See docs/grok.md.
# No API key of its own: billing uses the `key` already in auth.json
# (read-only, sent in an Authorization header, never copied or rewritten).
# Billing is the CLI's HTTPS endpoint, or `grok usage --json` and then its ACP
# process as fallbacks; remaining resets are a separate grok.com RPC that can
# fail on its own.
# Defaults to $GROK_HOME/bin/grok or ~/.grok/bin/grok (or ~/.local/bin/grok
# when symlinked into $GROK_HOME on a 2.x unified install). Override only when
# the trusted official binary was installed elsewhere.
# grok_binary = "/opt/grok/bin/grok"
# Cache-scope fingerprint inputs. config.toml is read as opaque bytes only;
# auth.json is also read for its billing `key`. Neither is copied or written.
# auth_path = "/home/you/.grok/auth.json"
# config_path = "/home/you/.grok/config.toml"

[grokbot]
enabled = false            # disabled by default; enable after signing in to the app
# Grok Bot desktop app's weekly included usage. The Management API balance
# and Grok Build subscription have separate providers, `[grok]` and `[supergrok]`.
# The desktop app supplies the sign-in. No API key is needed.
# ai-usagebar reads the session from the platform's default path
# ~/.config/Grok Bot/sand-secrets.json (Linux)
# ~/Library/Application Support/Grok Bot/sand-secrets.json (macOS)
# %APPDATA%\Grok Bot\sand-secrets.json (Windows)
# On Windows, the app's Local State file must be beside sand-secrets.json,
# even with a secrets_path override. Both files stay read-only.
# Refreshed tokens persist only in ai-usagebar's cache.
# secrets_path = "~/Library/Application Support/Grok Bot/sand-secrets.json"

[antigravity]
enabled = false            # opt in after signing in with Antigravity
# Antigravity is read locally first: the running desktop product or `agy`
# language server supplies quota over its loopback RPC. When that source is
# unavailable — including `agy` sessions whose CSRF token is not published —
# ai-usagebar asks `agy usage --json` on CLI 1.5.22+ or `agy -p "/quota"` on
# older versions (at most every two minutes). Otherwise the last usable
# reading is shown as stale.
# By default `agy` is discovered on `PATH` and in `~/.local/bin`. Set
# `agy_binary = "~/.local/bin/agy"` to pin the exact executable.
# The session is read-only from either the OS keyring or the CLI file:
# ~/.gemini/antigravity-cli/antigravity-oauth-token-unified (agy 1.5.30+)
# or ~/.gemini/antigravity-cli/antigravity-oauth-token (older versions).
# If both are found and cannot be confirmed as the same account, no new
# fallback reading is fetched. Sign out of agy and then sign back in.
# oauth_client_id = "<public installed-app client id>"
# oauth_client_secret = "<public installed-app client secret>"
# The OAuth client is needed only to refresh an expired saved session.
#
# Set ANTIGRAVITY_LS_ADDRESS=host:port only when automatic loopback discovery
# fails; discovered ports are still tried after this address.
#
# ide_language_server = false leaves the Antigravity IDE's language server out
# of discovery (default: true). Use it when the IDE is installed but its
# sign-in is managed separately — a signed-out IDE answers 401/403, which
# outranks and masks a working `agy` session (#405). No effect on Windows,
# where the IDE's server cannot be told apart from the 2.0 app's on disk.
#
# oauth_fallback = true opts in to the direct Google Cloud Code OAuth fallback
# (default: false). By default, only local/official sources are used (status
# line, loopback `language_server` RPC, and the `agy` quota command): ai-usagebar
# never sends OAuth requests to `cloudcode-pa.googleapis.com` (including plan
# lookups) or refreshes Google OAuth tokens. When no local source answers, the
# last cached reading is kept stale if available.
# Leave the fallback disabled unless your agreement with Google expressly
# permits third-party use of its saved OAuth credentials.

[cursor]
enabled = true             # disabled by default; enable once you've signed in to Cursor
# No API key: reads the session token the Cursor IDE already wrote to its own
# state.vscdb after you signed in there. No desktop IDE (headless machine)?
# Sign in to the cursor-agent CLI once instead — its own auth.json is the
# fallback when the IDE database is absent. It is also retried when Cursor
# rejects a 3.27.12+ opaque IDE token with HTTP 401; ordinary IDE JWTs remain
# authoritative.
# db_path = "/home/you/.config/Cursor/User/globalStorage/state.vscdb"
# agent_auth_path = "/home/you/.config/cursor/auth.json"

[kiro]
enabled = true             # disabled by default; enable once you've run `kiro-cli login`
# No API key: reads the AWS SSO OIDC or social-login (Google / GitHub) session
# kiro-cli already wrote to its own data.sqlite3 after you logged in there.
# db_path = "/home/you/.local/share/kiro-cli/data.sqlite3"

[opencode-go]
enabled = true             # disabled by default; enable once signed in or configured
# Reads auth.json, then OpenCode 2's opencode.db, under
# $XDG_DATA_HOME/opencode or ~/.local/share/opencode (read-only).
# The database must have an active opencode key or unexpired OAuth access token.
# OpenCode owns token refresh; renew an expired session in the CLI.
# An explicit key wins over both stores. If v1 and v2 coexist, auth.json
# keeps priority; use auth_paths with only opencode.db to select the v2 login.
# api_key = "..."                          # or export OPENCODE_GO_API_KEY
# auth_paths = ["/custom/opencode/opencode.db"]  # replaces the search list

[modelstudio]
enabled = false            # disabled by default; enable after `bl auth login --console`
# Alibaba Cloud Model Studio (Bailian) Token Plan. No API key: the credential
# is the official `bl` CLI's own console login in ~/.bailian/config.json,
# read-only. The region×site pair recorded there picks the console gateway
# (cn-beijing/ap-southeast-1 × domestic/international).
# config_dir = "/home/you/.bailian"   # or set BAILIAN_CONFIG_DIR at runtime

[devin]
enabled = false            # disabled by default; enable after signing in with Devin CLI
# Reuses the official Devin CLI credential file read-only. Defaults to
# %APPDATA%/devin/credentials.toml on Windows, or
# ${XDG_DATA_HOME:-~/.local/share}/devin/credentials.toml on Linux and macOS
# (the CLI's documented paths; macOS is untested here).
# An explicit credentials_path needs no home directory to resolve.
# credentials_path = "/home/you/.local/share/devin/credentials.toml"
# show_default_account = true
#
# [[devin.accounts]]
# label = "work"
# credentials_path = "~/.zapdevin/devin/credentials.toml"
[droid]
enabled = false            # disabled by default; enable after signing in with `droid` on Linux
# Factory Droid subscription quota. Reuses the login the official `droid` CLI
cli_renewal = true         # near expiry, let the `droid` CLI renew its own login
# cli_path = "/home/you/.local/bin/droid"   # default: `droid` on PATH
```

The CLI's access token lasts about a day and the CLI renews it only when it
runs. With `cli_renewal` on, a login within 10 minutes of expiry makes
ai-usagebar run `droid doctor --checks auth --timeout 10000` — the CLI's own
auth check, which renews and saves the session through Factory's sign-in
service without calling a model. It runs with stdin closed, its output
discarded, provider secrets removed from its environment, a 30-second limit,
and at most once every 15 minutes. If it is off or the CLI cannot renew
(signed out, offline, `droid` not on the bar's `PATH`), the bar keeps the last
reading and says to run `droid` once.

Droid remains opt-in when its CLI login is present. First-run detection and
`detect --all` do not enable it; set `enabled = true` explicitly to activate
the provider. It reports the Standard quota's 5-hour, weekly and monthly
windows plus the Droid Core bucket and the extra-usage balance. A window the
account has not started reads "Not started", and a Droid Core bucket that was
never used collapses to one "not used yet" row.

Devin remains opt-in when its CLI login is present. First-run detection and
`detect --all` do not enable it; set `enabled = true` explicitly to activate
the provider.

Devin reports daily and weekly remaining percentages, which ai-usagebar
converts to consumed percentages for consistent meters. A window whose reset
time arrives without a remaining percentage (the encoding omits zero values) is
shown as fully used. Its optional
`overageBalanceMicros` value is displayed as USD to six decimal places based on
the tested account; that currency interpretation is not a verified universal
contract. The existing CLI token is read only for the status request and cache
identity. ai-usagebar does not sign in, refresh, or rewrite Devin credentials.

For more than one Devin CLI login, add `[[devin.accounts]]` — a label and that
login's own `credentials.toml`:

```toml
[[devin.accounts]]
label = "work"
credentials_path = "~/.devin-work/devin/credentials.toml"
```

Create the second login with `XDG_DATA_HOME=~/.devin-work devin auth login` (or
a shell function / alias wrapping `XDG_DATA_HOME`) and point `credentials_path`
at the file it writes. Select it with `--account work`; each account keeps its own
isolated cache under `~/.cache/ai-usagebar/devin/<label>`. The singular
`credentials_path` remains the default account and appears alongside named
accounts unless `show_default_account = false`.

For more than one OpenRouter key, see the
[OpenRouter account guide](openrouter-accounts.md). The existing singular
`[openrouter]` key remains the default account and needs no migration. Z.AI,
DeepSeek, DeepInfra, Kilo, Novita, Moonshot, Grok, MiniMax, OrcaRouter, and Lyceum take the same
`[[<vendor>.accounts]]` array and `show_default_account` switch — see the
[API-key account guide](api-key-accounts.md).

### Turning one account off

`[ui] hidden_accounts` turns individual accounts off without touching the rest
of their configuration:

```toml
[ui]
hidden_accounts = ["openai@personal", "custom:example@work"]
```

Each item is the `id` of an entry in `ai-usagebar usage --json`: `<vendor>` for
a provider's default account, `<vendor>@<label>` for a named or discovered
account (`[[<vendor>.accounts]]`, `[anthropic] accounts_dir`, a Claude Desktop
profile), `custom:<group>@<account>` for a grouped `[[custom]]` source,
`custom:<id>` for an ungrouped one, and `antigravity@<id>` for an Antigravity
status-line session (a report entry only: the TUI has a single Antigravity
tab, which `antigravity` hides). Run `usage --json` before hiding anything to
read the ids.

A listed account:

- is left out of the TUI, `ai-usagebar usage`, `usage --json`, and every
  frontend that reads the report: the macOS and Windows tray popovers, GNOME,
  KDE, Omarchy, Linux Mint and the MCP server. No new JSON field is involved;
  the entry is simply absent.
- is not fetched. It is dropped before the report or the TUI asks any provider
  for anything, so it costs no usage request, no status-page lookup and no
  token refresh.
- keeps its config block, credentials and cache. Remove the id and the account
  is back, with nothing to set up again.

The TUI Settings overlay (`s`) edits the list: its **Accounts** section has one
on/off row for each named account, for the default account of a provider that
has named ones, and for anything the list already names. A provider with only
its default account has no row there; turn it off with its own `enabled`
switch. A save that toggles no account row leaves the list exactly as you
wrote it, and a toggle keeps the other ids on their lines, comments included.

Details worth knowing:

- The list is literal. Hiding every account of a provider leaves the provider
  enabled with no entry at all; a default account suppressed by
  `show_default_account = false` does not come back to fill the gap. With
  every account of every provider hidden, `usage` and `usage --json` fail
  with `every enabled account is listed in [ui] hidden_accounts`, and the TUI
  opens on a line that points at Settings.
- An id that matches no account does nothing, so a list can keep the id of an
  account whose provider is off for now.
- The bar widget is a direct request and still answers for a listed account:
  `ai-usagebar --vendor <vendor> [--account <label>]`, which a Waybar module
  and the GNOME top-bar text run, the same way a direct `--vendor` call still
  uses the default key under `show_default_account = false`. Point the module
  at another account, or remove it, to stop that request.
- The MCP `get_usage` tool reads the report, so a listed account is absent
  from it. Asked for a provider or account that is entirely hidden, it returns
  an error that names the key instead of a reading.
- The tray's **Add key** check still reaches a provider whose account is
  listed, because it verifies the key that was just typed.
- The tray popovers read the config on each refresh, so a change made in the
  TUI appears there at the next one. They have no control for this list yet.
- The standalone macOS menu bar (`macos/`) builds its own account lists and
  fetches each entry directly; it does not apply this list yet.

### Notifications

`[notifications]` controls the quota-threshold desktop alerts. They are on by
default at 97%: after a **fresh** fetch (never a cached or failed one), any
window at or above the threshold raises one notification — normal urgency
between the threshold and 99%, critical at 100% (exhausted). Linux delivers
via `notify-send` (`-a ai-usagebar -c quota`); macOS delivers through
Notification Center; Windows shows a native toast. On Linux, a critical (100%)
toast also asks for a 30-second
timeout, so it can expire where the daemon honours one: Omarchy's notification
plugin keeps critical toasts until they are dismissed and ignores the sender's
timeout, and
[omacom/omarchy#12964](https://github.com/omacom/omarchy/pull/12964) is what
makes it honour a requested one, capped at 30s. The macOS popover also exposes
the enable switch and
threshold in Preferences.

On Windows the toast comes from **AI Usage**, whether the tray, the TUI or
`usage` fetched the reading, and a critical one stays on screen longer.
Windows only shows toasts from an app it can name, so the first alert
registers that name for the current user, under
`HKCU\Software\Classes\AppUserModelId\AkitaOnRails.AiUsagebar`. If no alert
appears, check **Settings → System → Notifications** and Do Not Disturb.

One crossing is one notification. A key re-arms only when usage drops 7
percentage points below the threshold (97 → below 90; for thresholds of 7 or
less, when usage falls to 0%) or when the window's
reset advances by more than an hour and a half in one step. Smaller forward
moves update the comparison point, so a rolling reset that advances five
minutes per refresh does not trigger another alert after 95 minutes.
The dedupe state lives in
`~/.cache/ai-usagebar/notifications.json` behind the same file locking as the
vendor caches. Banked reset credits (Codex, SuperGrok) also notify once, 48
hours before each credit expires. Bodies carry only vendor-reported reset or
refill times — never a burn-rate estimate. For a partially refilling window
such as Synthetic's weekly budget, the alert names the regeneration amount
(for example, `regenerates 2% in 3h 00m`) rather than promising a full reset.
Each refill tick moves that instant later without opening a new window, so
such a window re-arms only on the 7-point drop.

Credit-expiry alerts include the configured account label for named accounts,
so the reminder identifies which account needs to redeem the credit.

Delivery is best-effort: a missing or failing notifier, an unwritable state
file, or lock contention is a silent skip that never affects the bar, the
report, or any exit code. Both fields are also editable in the TUI Settings
overlay (`s`).

### Balance tanks

DeepSeek, DeepInfra, Kilo, Novita, Moonshot and prepaid Grok report how much money is
**left** and nothing else. There is no denominator in those responses, so
there is nothing to draw a meter against and the row is a plain balance.

`display_limit` supplies that denominator yourself — the size of the tank, in
the currency that vendor already reports:

```toml
[deepseek]
display_limit = 200        # you topped up $200 and want to watch it burn down
```

The limit must be finite and greater than zero; anything else fails at load
with the offending section named. There is no built-in limit: leave it out
and nothing changes.

For DeepSeek, save a currency preference in the same configuration file:

```toml
[deepseek]
currency = "CNY"          # "USD" or "CNY", case-insensitive
```

It applies to the default and all named DeepSeek accounts in the tray, TUI,
reports, and widget, regardless of the environment used to launch them. An
explicit config value takes precedence over `DEEPSEEK_CURRENCY`; when config
omits it, the existing environment variable still works. Both accept
surrounding whitespace. Omit the setting and unset the variable to keep the
automatic USD-first selection with CNY as a fallback.

An explicit currency must be present in the API response; it is not converted
or replaced by the other currency. Changing it requires a new reading and
still honors any active rate-limit cooldown. Specify `display_limit` in the
units of the selected balance.

DeepInfra also shows the current calendar-month spend and the account's monthly
spending limit when the API supplies one. Its `display_limit` affects only the
prepaid-balance tank; it never replaces the provider's monthly limit.

It is a fallback, never an override: a vendor that states a limit of its own
keeps it. That is why **`[openrouter]` has no `display_limit` at all**. It
reports credits purchased against credits used (and a per-key limit when the key
has one), so there is nothing to fall back to — and in the one case where a tank
would not simply be ignored, a free-tier account that purchased nothing,
honouring it would be actively wrong: that row's percentage comes from the API,
not from the tank, so the bar would read `0%` for an account with money in it.
A free-tier OpenRouter account therefore keeps its dollar figure on the bar even
at the `"percent"` default. `[openrouter]` does take `headline`.

The Anthropic Admin API's `monthly_limit` is a separate, older setting and is
unaffected.

The percentage is **consumed**, matching every other meter in the app:

```
(display_limit - balance) / display_limit, clamped to 0–100
```

A balance above the cap reads as 0% used; the money figure is what says how far
above it sits.

`headline` is a separate choice: which of the two numbers goes on the bar.

| value       | bar        | detail line |
| ----------- | ---------- | ----------- |
| `"amount"`  | `$50.00`   | `75% of $200.00 used ($50.00 left)` |
| `"percent"` | `75%`      | `$50.00 of $200.00 left (75% used)` |

Balance vendors default to `"amount"`; `[openrouter]`, which always has a
denominator of its own, defaults to `"percent"`. Setting `display_limit` does
not switch the headline by itself, and choosing `"percent"` with no limit from
either source leaves the amount on the bar rather than inventing a percentage.

`[nous]` takes `headline` as well, and needs no `display_limit`: its plan's
monthly credits are already the percentage's denominator. `"amount"` puts the
credits still usable on the bar — the Portal's total usable credits, falling
back to top-up credits and then to subscription credits — and leaves the
consumed percentage in the meter, the severity colour and the detail line.

The Omarchy panel, the KDE plasmoid and the tray popover (Windows, macOS and
the opt-in Linux tray) read the metric's own `headline` field out of
`usage --json` rather than guessing from the row's label. In the popover, `"amount"` puts the money figure
under the meter and moves the percentage and the detail line to its hover text;
`"percent"` keeps the popover's used/left toggle. Waybar and GNOME build their
bar text from the per-vendor formats, so `headline` does not reach them.

### Antigravity CLI quota

If the desktop widget shows stale Antigravity usage, check which `agy`
executable the widget can find. Desktop apps can have a different `PATH`
from your shell. Set `agy_binary` under `[antigravity]` to select a specific
installation, then check that executable's `--version` output.

When the local server is unavailable, ai-usagebar selects one quota command
based on the CLI version.

- With a recognized version of 1.5.22 or later, it uses `agy usage --json`.
- With an older or unrecognized version, it uses
  `agy -p "/quota" --output-format json`. This was also the CLI command
  in ai-usagebar 1.58.0, regardless of the installed `agy` version.

The CLI fallback checks quota at most once every two minutes. If it fails,
ai-usagebar waits ten minutes before trying it again. During that wait
a usable previous reading appears as stale.

### Mistral

Mistral reads the monthly API and Vibe Code budgets from the billing routes the
official open-source `mistral-vibe` CLI uses. The documented Admin API is
Enterprise-only. The key must come from `MISTRAL_API_KEY` or an inline
`[mistral] api_key`; ai-usagebar never reads another app's credential store.
The key needs the `see_org_inference_usage` permission: a key without it can
still be valid but the budget read answers 403, which ai-usagebar reports as a
permission problem rather than a rejected credential.

The subscription read only names the plan and is best-effort; the budget read
is required. `vibe_budget` is always present; `api_budget` is optional because
some plans do not report a separate API allowance, and the panel then shows the
Vibe budget alone. Allowances are denominated in the response's `currency`
(USD or EUR on current accounts). Both budgets reset on the calendar-month
boundary the response reports, so no fixed window length is assumed.

### GitHub Copilot

GitHub Copilot uses the OAuth login managed by the official GitHub CLI. Run
`gh auth login --web`, then select **GitHub Copilot** under **Primary Provider**
in the Omarchy settings form and save; this enables `[copilot]` and sets it as
the primary provider. The normal fetch path runs only the fixed structured
command `gh auth token`. ai-usagebar never parses GitHub CLI configuration or
credential stores and never writes the OAuth token to its config or cache.
The helper runs asynchronously with a five-second deadline, so a slow or
wedged OS credential store cannot freeze the TUI.

If `gh` can't be found on `PATH` on macOS, ai-usagebar also checks
`/opt/homebrew/bin/gh` and `/usr/local/bin/gh`, preferring the prefix for the
app's architecture. This lets the tray find Homebrew without a shell's
environment. Set `[copilot] gh_binary` to a full path to use only that
executable, including when Homebrew is installed in a custom location.

`GITHUB_COPILOT_TOKEN` is an optional explicit environment override. It takes
precedence over `gh auth token`, which can be useful for a managed runtime that
provides its own short-lived token. Do not put that token in `config.toml`.

For more than one Codex login, add `[[openai.accounts]]` — a label and that
login's own `auth.json`, the same shape `[[anthropic.accounts]]` uses:

```toml
[[openai.accounts]]
label = "work"
codex_auth_path = "~/.config/ai-usagebar/accounts/work-codex/auth.json"
```

Create the second login with `CODEX_HOME=~/.codex-work codex login` and point
`codex_auth_path` at the file it writes. Select it with `--account work`; each
account caches separately under `~/.cache/ai-usagebar/openai/<label>`. The
singular `codex_auth_path` remains the default account and needs no migration.

ai-usagebar never searches for Codex logins. `[openai]` alone reads one file —
`codex_auth_path`, or `.codex/auth.json` in the home directory of the user
running ai-usagebar — and does not consult the `CODEX_HOME` environment
variable, so a detected Codex provider can still be missing logins: each
additional `CODEX_HOME` needs its own entry. With Windows and WSL on one
machine, each side has its own home. A Windows monitor does not see a login
made inside WSL, and a `\\wsl.localhost\...` path is not a dependable way
around that: the file can be readable while the fetch fails, because the mount
may not support the lock every fetch takes beside the credential file (see
[Credentials on WSL UNC paths](windows-build.md#credentials-on-wsl-unc-paths)).
Declare each login in the configuration of the ai-usagebar that runs on the
same side:

```toml
# One entry per additional CODEX_HOME on this side (Windows or WSL).
[[openai.accounts]]
label = "personal"
codex_auth_path = "~/.codex-personal/auth.json"

[[openai.accounts]]
label = "client"
codex_auth_path = "~/.codex-client/auth.json"
```

For more than one GitHub Copilot plan — a personal and a work account, say —
add `[[copilot.accounts]]`. ai-usagebar stores no token of its own here: `gh`
already keeps several logins per host, so an entry only needs that login's
name, as printed by `gh auth status`:

```toml
[[copilot.accounts]]
label = "work"
user = "my-work-login"
```

Each account resolves through `gh auth token --user <user>`, so signing in
stays entirely `gh`'s job (`gh auth login`, once per account). Select one with
`--account work`; each caches separately under
`~/.cache/ai-usagebar/copilot/<label>`. With no `accounts` array the behavior
is unchanged: whichever account `gh` has active. `show_default_account = false`
hides that unnamed entry once every account is named, and is ignored while the
array is empty.

Two deliberate limits. `GITHUB_COPILOT_TOKEN` names no account, so combining it
with `--account` is an error rather than a silent choice between the two — the
alternative is reporting one account's quota under another's label. And there
is no `hostname` field: `gh` can hold a GitHub Enterprise login, but the quota
endpoint (`api.github.com/copilot_internal/user`) is github.com-only, so the
field would promise support the fetch cannot deliver.

`ai-usagebar account add <label> --codex` writes that entry and runs the login
for you; `ai-usagebar account switch <label> --codex` makes a named login the
one the Codex CLI, desktop app and IDE extension use. See "Switch Codex" in
[claude-accounts.md](claude-accounts.md). Once every login is named, set
`[openai] show_default_account = false` so the active account is not listed a
second time as the unnamed default.

### Explicitly enable a provider

Run `ai-usagebar settings enable anthropic` to set `[anthropic].enabled = true`,
including when it was explicitly false. This is an explicit opt-in; automatic
detection continues to respect disabled providers. The command preserves other
settings, comments, and credentials, and supports `--config PATH` to edit an
existing alternate configuration. It does not sign in or select a primary
provider. Successful writes return `{"ok":true}`; failures exit nonzero.

See [Anthropic API setup and report permissions](anthropic-api.md) for supported key types and 401/403 troubleshooting.
