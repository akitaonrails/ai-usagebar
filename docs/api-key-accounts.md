# API-key account guide

Every provider that reads a plain API key from its config section can report
several keys side by side, without separate config or cache roots. The
section's existing `api_key_env` / `api_key` stays the default account; each
extra key is one `[[<vendor>.accounts]]` entry.

The array works for these sections:

| Section | Provider |
|---|---|
| `[anthropic_api]` | Anthropic API (Claude Console Admin key, one per organization) |
| `[zai]` | Z.AI |
| `[openrouter]` | OpenRouter — see also the [OpenRouter account guide](openrouter-accounts.md) |
| `[deepseek]` | DeepSeek |
| `[deepinfra]` | DeepInfra |
| `[kilo]` | Kilo |
| `[novita]` | Novita |
| `[moonshot]` | Moonshot |
| `[grok]` | Grok (xAI management key) |
| `[minimax]` | MiniMax |
| `[orcarouter]` | OrcaRouter |
| `[lyceum]` | Lyceum |

Kimi is not on the list: its fallback is the Kimi Code CLI's single OAuth
login, not a second key. Claude and Codex have their own account arrays — see
the [Claude account guide](claude-accounts.md) and `[[openai.accounts]]` in
[configuration](configuration.md).

## Add named accounts

Add one entry per extra key to your [config file](configuration.md):

```toml
[deepseek]
enabled = true
api_key_env = "DEEPSEEK_API_KEY"

[[deepseek.accounts]]
label = "work"
api_key_env = "DEEPSEEK_WORK_API_KEY"

[[deepseek.accounts]]
label = "personal"
api_key = "sk-personal"
```

An account can use `api_key_env`, an inline `api_key`, or both. The environment
variable wins when both are set. On macOS a `[keychain]` entry (keyed `vendor`
for the default key or `"vendor.label"` for an account) is the last resort
after both. If you store any key inline, ai-usagebar
tightens the config file to mode `0600` on Unix.

Labels cannot be empty, contain path separators, drive prefixes, or control
characters, or use a reserved cache filename. Duplicate labels within one
section are rejected, and so is an entry with no key source. A label that is
not in the array is an error — it never falls back to the default key, which
would show another account's usage.

## What an entry separates, and what it shares

An entry is a key. Each one gets its own TUI tab, `usage` report entry
(`deepseek@work`), and cache directory, so one key's fresh data is never shown
for another.

The cache directory follows the label, not the key, so each cached reading
also records a one-way fingerprint of the key that read it. Replacing the key
behind a label, through the environment, the configuration, the TUI, or an
existing Keychain item, requires a new reading: the previous key's figures
cannot become the replacement's stale fallback. A failure with the same key
still keeps its own last good reading, marked stale. On Grok a pinned
`team_id` stands in for the key, since every account then reads that team.

For DeepSeek, Z.AI, DeepInfra, Kilo, Novita, Moonshot, and Lyceum, changing
the resolved key or usage source also stops carrying forward that source's
errors and rate-limit timer. On upgrade, older readings without this
identity are refreshed. If one already has an active HTTP 429 timer, the
app waits for that timer without showing the unidentified reading.

Everything else in the section applies to every account of that provider:

- `currency` (`[deepseek]`) — one USD or CNY preference for all its accounts;
  when omitted, `DEEPSEEK_CURRENCY` is used, then automatic USD-first selection.
- `region` (`[moonshot]`, `[minimax]`) — keys from two regions cannot share one
  section, because a key issued for one host is rejected by the other.
- `organization_id` (`[kilo]`) — every account reads the same organization's
  balance; leave it unset for personal balances.
- `team_id` (`[grok]`) — leave it unset so each management key resolves its
  own team; a pinned id is sent with every account's key.
- `display_limit` and `headline` — one tank size and bar number for the
  provider.
- `monthly_limit` (`[anthropic_api]`) — the section value is only the
  fallback: an entry may set its own `monthly_limit`, since each Console
  organization has its own spend limit.

On OpenRouter, keys created inside one workspace share that workspace's
billing account; the [OpenRouter account guide](openrouter-accounts.md#what-one-entry-separates)
explains what that means for the split.

## Anthropic API: one Admin key per organization

An Admin key belongs to a single Console organization, so reading a second
organization takes a second key:

```toml
[anthropic_api]
enabled = true
api_key_env = "ANTHROPIC_ADMIN_KEY"
monthly_limit = 1000            # fallback for accounts that set none

[[anthropic_api.accounts]]
label = "work"
api_key_env = "ANTHROPIC_WORK_ADMIN_KEY"
monthly_limit = 500             # this organization's own limit
```

The report entry is `anthropic_api@work`. The fetch keys its cache on an
organization fingerprint, and each account also has its own cache directory,
so one organization's numbers are never served for another.

## Select an account

Named accounts appear automatically as separate TUI tabs, `usage` report
entries, and entries in the native integrations. Select one directly in the
widget:

```bash
ai-usagebar --vendor deepseek --account work
```

The default account keeps the original `~/.cache/ai-usagebar/<vendor>/` cache.
Named accounts use `~/.cache/ai-usagebar/<vendor>/<label>/`.

To omit the unnamed account from aggregate views when all keys are named:

```toml
[deepseek]
show_default_account = false
```

This setting does not disable direct access to the default key. When no named
accounts exist, the default entry remains visible.

`ai-usagebar detect` counts a named key as a credential, so a provider whose
keys are all named is still switched on.

## Use a named account in Waybar

```jsonc
"custom/deepseek-work": {
    "exec": "ai-usagebar --vendor deepseek --account work",
    "return-type": "json",
    "interval": 300,
    "tooltip": true
}
```

The Settings panel edits the default key. Add or change named account entries
in `config.toml`; saving other settings preserves them.
