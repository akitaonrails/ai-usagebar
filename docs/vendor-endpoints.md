# Vendor endpoints and live tests

Some providers do not publish a stable usage API. ai-usagebar keeps its parsers
defensive and includes opt-in live tests for catching response changes.

## Support matrix

| Vendor | Endpoint | What you see | Native desktop selector (v0.13) |
|---|---|---|---|
| **Claude** | `api.anthropic.com/api/oauth/usage` (undocumented) | Session (5h; none on a verified Ultra account, which has no five-hour limit), Weekly (7d), model-scoped weekly (e.g. Fable), Extra usage $, cloud session credits + usage-credit balance when the account reports them | Yes |
| **Codex** | `chatgpt.com/backend-api/wham/usage`, plus `…/wham/rate-limit-reset-credits` when any are banked (undocumented; both used by the official `codex` CLI) | Codex 5h and/or weekly, individual spending limit, Code-review weekly, named extra limits with their own windows, models currently at capacity, Credits, banked reset credits + expiry | Yes |
| **Cline** | `api.cline.bot` `/api/v1/users/me/plan` (plan name, billing period) + `/api/v1/users/me/plan/usage-limits` (undocumented; the same calls the web dashboard makes) | ClinePass's three limits — 5 hours, weekly, monthly — as the percentage Cline reports, with the reset time of each open window | No — widget/TUI only |
| **GitHub Copilot** | `api.github.com/copilot_internal/user` (private; used by VS Code) | Premium requests, Chat, and Completions quota %, counts when supplied, plan, reset | Yes |
| **Z.AI** | `api.z.ai/api/monitor/usage/quota/limit` (undocumented) | Session 5h, Weekly 7d, MCP tools monthly | Yes |
| **OpenRouter** | `openrouter.ai/api/v1/{credits,key}` plus `/activity` (documented; `/activity` requires a [management key](openrouter-accounts.md#recent-models-activity-optional-management-key), not the inference key) | Balance, today/week/month spend, free vs paid tier, recent models | Yes |
| **DeepSeek** | `api.deepseek.com/user/balance` (documented) | Balance, granted, topped-up credits | Yes |
| **DeepInfra** | `api.deepinfra.com/payment/checklist` and `/payment/usage?from=current` (documented) | Available prepaid balance, current-month spend, optional monthly limit | No — widget/TUI only |
| **Kimi** | `api.kimi.com\|.ai/coding/v1/usages` (undocumented; community-confirmed), plus `auth.kimi.com\|.ai/api/oauth/token` to refresh a Kimi Code CLI login | Weekly subscription quota + 5h rolling rate-limit window; newer accounts return a `usages` ratio map instead of the weekly block, and only the combined monthly pool (`limit_month_total`) is read from it | No — widget/TUI only; desktop protocol and marker parity are future work |
| **MiniMax** | `api.minimax.io/v1/token_plan/remains` (official Token Plan quota route) | Token Plan rolling interval window + weekly, per model bucket (text, video) | No — widget/TUI only |
| **Kilo** | `api.kilo.ai/api/profile/balance` (undocumented; extension-internal) | Remaining credit balance ($) | No — widget/TUI only |
| **MartLLM** | [`api.martllm.com/v1/balance`](https://martllm.com/openapi.json) (documented) | Prepaid USD available, total and held; no quota window | No — synthetic response tests |
| **Venice** | [`api.venice.ai/api/v1/api_keys/rate_limits`](https://docs.venice.ai/api-reference/endpoint/api_keys/rate_limits) (documented) | USD, DIEM, bundled credits, and inference-key access status; no quota window | Balance on the macOS menu bar; full details in the shared report |
| **BF16** | [`api.bf16.ai/v1/me`](https://bf16.ai) (documented) | Available prepaid USD balance, optional reserved USD, account tier, live concurrency (`in_use/limit`), and RPM limit; no quota window | Balance on the macOS menu bar; full details in the shared report |
| **OpenKodo** | [`api.openkodo.ai/api/plugin/usage`](https://openkodo.ai/docs/api) (documented for quota plugins) | 5-hour, 7-day and monthly plan shares with resets; estimated 5-hour requests per model | No — fixture tests from the documented response |
| **Experiential Labs** | [`api.experientiallabs.ai/api/v1/credits`](https://docs.experientiallabs.ai/reference/openrouter-get-credits) (documented) | Wallet in USD; current shared Free core token pool or paid daily included-credit allowance when reported | No — synthetic response tests |
| **Fireworks** | [`api.fireworks.ai/v1/accounts/{account_id}/billing/summary`](https://docs.fireworks.ai/api-reference/get-billing-summary) (documented) | Rated USD cost from top-level billing line items for the current UTC month; no balance or quota window. | No — synthetic response tests |
| **Lyceum** | `api.lyceum.technology/api/v2/external/billing/credits` (documented) | Available USD balance and amount used; no percentage quota or reset window | No — widget/TUI only |
| **Novita** | `api.novita.ai/openapi/v1/billing/balance/detail` (documented) | Remaining credit balance ($) | No — widget/TUI only |
| **Synthetic** | `api.synthetic.new/v2/quotas` (documented) | Weekly regenerating credit budget: percent remaining + next regen tick | No — widget/TUI only |
| **Moonshot** | `api.moonshot.ai\|.cn/v1/users/me/balance` (documented) | Account balance ($ on `.ai`, ¥ on `.cn`) | No — widget/TUI only |
| **Grok (xAI)** | `management-api.x.ai/v1/billing/teams/{team}/prepaid/balance` (Management API; documented) | Prepaid credit balance ($) | No — widget/TUI only |
| **SuperGrok** | `cli-chat-proxy.grok.com/v1/billing?format=credits` with the Grok CLI login's key — the call the official CLI makes for `/usage` — falling back to the CLI's `grok usage --json` (Grok Build 2.x unified sign-in) and then its `x.ai/billing` ACP extension; `grok.com` `ConsumerUiSvc/GetRemainingResets` for banked resets | Current weekly/monthly included-credit %, per-product slices (`GrokBuild` / `GrokChat` / `GrokImagine` / …), additional usage (`onDemandUsed` / `onDemandCap`) when non-zero, prepaid top-up balance, reset, banked resets + expiry. Not the docs.x.ai Management API. | No — widget/TUI only |
| **Grok Bot** | `api2.cursor.sh/aiserver.v1.DashboardService/GetSandUsageStatus` (Connect-RPC, POST `{}`; undocumented, captured from the desktop app) with the app's own OAuth session, refreshed at `api2.cursor.sh/oauth/token` | Weekly included-usage pool % + reset, plan label, on-demand eligibility flag | No — widget/TUI only; Linux (`~/.config/Grok Bot/sand-secrets.json`), macOS (`~/Library/Application Support/Grok Bot/sand-secrets.json`) and Windows (`%APPDATA%\Grok Bot\sand-secrets.json`) |
| **Anthropic API** | `api.anthropic.com/v1/organizations/cost_report` (Admin API; documented) | Month-to-date spend ($, excludes Priority Tier), optional spend-vs-limit % | No — widget/TUI only |
| **Google Antigravity** | A loopback RPC on the local Antigravity product's own port, discovered from `/proc` (Linux), `lsof` (macOS), or the process/TCP tables (Windows). When no product is running, or `agy` requires its undiscoverable CSRF token: `agy usage --json` on 1.5.22+ or `agy -p "/quota" --output-format json` on older versions (at most every two minutes), using the saved session (see below); only when `[antigravity] oauth_fallback` is explicitly enabled, `POST https://cloudcode-pa.googleapis.com/v1internal:retrieveUserQuotaSummary` (fallback `daily-cloudcode-pa.googleapis.com`) and `…:loadCodeAssist` for the plan (daily first), with the saved Google OAuth session (see below), refreshed at `https://oauth2.googleapis.com/token` | Whichever quota windows the account reports — Gemini and third-party pools, 5-hour and weekly | Yes |
| **Cursor** | `cursor.com/api/usage-summary` (undocumented; the dashboard's own frontend), plus `POST api2.cursor.sh/aiserver.v1.DashboardService/GetClientVisibleCreditGrants` (Connect-RPC, body `{}`) for the spending-page credit balance | Two included-usage pools this billing cycle — Cursor Models (Auto/Composer) % and Other Models (named/API) % — plus plan, reset, on-demand spend/limit when available, and any visible credit grant (`$remaining/$total`, expiry). A failed grant call leaves the pools up | Yes |
| **Kiro CLI** | `codewhisperer.<region>.amazonaws.com` `GetUsageLimits` (undocumented; the same call kiro-cli's own `/usage` slash command makes) | Single credit pool this cycle — used/limit/%, plan, reset | No — widget/TUI only |
| **Nous Research** | `portal.nousresearch.com/api/oauth/account` (OAuth-authenticated Portal account response) | Rolling usage windows (today / week / month / large models) when the plan has them, otherwise subscription usage %; subscription credits, top-up/purchased credits, total usable credits, renewal | Yes |
| **OpenCode Go** | `opencode.ai/zen/go/v1/usage` | Rolling, weekly, and monthly `percent` windows with absolute reset timestamps. The key comes from config/env, or read-only from the official OpenCode CLI's `auth.json` or OpenCode 2 `opencode.db` (active key/unexpired OAuth access token) | Yes |
| **Command Code** | `api.commandcode.ai` `/alpha/billing/credits` + `/alpha/billing/subscriptions` (undocumented; the same calls the official `commandcode` CLI's `/usage` makes) | 5-hour and weekly rolling spend, monthly plan spend derived from the monthly balance, and total remaining credits across monthly, purchased, and free pools | No — widget/TUI only |
| **Ollama Cloud** | `ollama.com/api/balance` (documented) | Automatically detected monthly included credit balance/allowance ($), used %, billing reset and purchased credits, **or** legacy 5-hour session and weekly used % with resets; config-supplied plan label | No — widget/TUI only |
| **OrcaRouter** | `api.orcarouter.ai/v1/dashboard/billing/{usage,subscription}` (one-api compatible; the structs are named verbatim in OrcaRouter's docs) | Credit card — cumulative spend (US cents on the wire), total credit limit, remaining, key expiry; unlimited keys report the `100000000` sentinel and render spend-only | No — widget/TUI only |
| **Alibaba Cloud Model Studio** | Console gateway `POST https://{host}/cli/api.json?action={action}&product=sfm_bailian&api=zeldaHttp.apikeyMgr.%2Ftokenplan%2Fpersonal%2Fapi%2Fv2%2Fusage` (undocumented console gateway, reconstructed from the official open-source `bl` CLI), with the console session `bl auth login --console` stored in `~/.bailian/config.json`. Host×action by region×site: `bailian-cs.console.aliyun.com`/`bailian-cs.console.alibabacloud.com` + `BroadScopeAspnGateway` (cn-beijing), `modelstudio-cs.console.aliyun.com`/`bailian-singapore-cs.alibabacloud.com` + `IntlBroadScopeAspnGateway` (ap-southeast-1) | Token Plan 5-hour, weekly and monthly percentage windows with epoch-ms resets; an absent window is no-data (possibly unlimited), never 0%, and the monthly one declares no exact cycle length | No — widget/TUI only |
| **Devin CLI** | `server.codeium.com/exa.seat_management_pb.SeatManagementService/GetUserStatus` (Connect-RPC JSON POST with the official CLI's request metadata; undocumented) | Daily and weekly quota remaining percentages converted to consumed percentages, Unix-second resets, and optional overage balance | No — widget/TUI only |
| **Droid (Factory)** | `api.factory.ai/api/billing/limits` (undocumented; the same route the `droid` CLI's `/limits` view reads) | Standard quota — 5-hour, weekly and monthly `usedPercent` windows with resets — plus the Droid Core bucket and the extra-usage balance | No — widget/TUI only |
| **Qwen Code** | `GET https://api.qwen.ai/api/v1/usage` with the CLI OAuth bearer. Rotating refresh grants use `POST https://auth.qwen.ai/api/oauth/token`. | Subscription remaining percentage, reset time, member tier, status and credit alerts | Widget/TUI and generic report |
| **Muse Code** | `POST api.meta.ai/muse-code/key`, OAuth bearer from the official CLI's existing `providers.meta.access_token`, `x-api-version: 1.0.0`, body `{"onboard":false}` (undocumented; live verified) | Subscription session/weekly used percentages, Unix-second resets, and plan. Meta can omit both windows while the session is idle; absence is unknown, with a previous observation marked stale | Widget/TUI and generic report |
| **DeepRelay** | `api.deeprelay.ai/v1/billing/subscription`, plus `/v1/billing/balance` only for a pay-as-you-go account or after wallet-billed calls (documented; scope `billing:read`) | Monthly input/output weighted-token allowances and the rolling 7-day caps (which slide, so they have no reset date), the per-period dollar usage ceiling, included web searches, and the pay-as-you-go wallet when it matters. Token figures are weighted by each model's usage factor; the API is OpenAI-compatible but only the billing routes are read | No — widget/TUI only |
| **Mistral** | `api.mistral.ai/v1/billing/{budget,subscription}` (undocumented; the routes the official open-source `mistral-vibe` CLI uses) | Monthly API and Vibe Code budget percentages, allowances in the response's `currency`, reset, plan, and pay-as-you-go flags. The subscription read is best-effort; `vibe_budget` is required and `api_budget` is optional, so a missing one is not 0%. The key comes from `MISTRAL_API_KEY` or an inline `api_key` only; it needs the `see_org_inference_usage` permission. 403 is a permission problem, not a rejected key | No — widget/TUI only |

When Antigravity uses the Cloud Code fallback, the TUI labels the source
`Google API`.

The saved Google OAuth session gates both fallback paths: `agy` and, when
enabled, Cloud Code. It may come from the OS keyring or the CLI token file
(`~/.gemini/antigravity-cli/antigravity-oauth-token-unified`, or
`antigravity-oauth-token` before agy 1.5.30). The lookup uses keyring service
`gemini`, account `antigravity-unified` then `antigravity`, and per generation
the keyring before the CLI file. When both sign-ins are found, they must both
parse and name the same account before a new fallback fetch runs.

If a local product's RPC listener confirms it requires a
CSRF token it did not publish, a bare unauthorized reply from its own
auxiliary listener does not prevent fallback. A separate product's auth
failure, a rejection after sending a discovered token, or an explicit
`ANTIGRAVITY_LS_ADDRESS` rejection still takes priority.


## Providers evaluated and not added

Requests for a new provider come down to one question: **is the quota reachable
with a credential the user already has, obtained the way this project obtains
credentials?** Every supported vendor uses one of three: an API key the user
holds, an OAuth file an official CLI wrote (`~/.codex/auth.json`, kiro-cli's
`data.sqlite3`, Cursor's `state.vscdb`), or an official CLI invoked for a token
(`gh auth token`). Application stores are never rewritten unless the vendor
owns the file, browser sessions are never scraped, and no vendor asks the user
to paste a session cookie. Where a read-only CLI or desktop store holds a
short-lived OAuth token that rotates on refresh and the tool provides no
non-interactive CLI renewal command (`kiro`, `grok-bot`, `antigravity`),
rotated tokens are persisted only to an atomic, mode-`0600`,
account-fingerprinted `oauth.json` sidecar inside ai-usagebar's cache
directory.

| Provider | Status | Why |
|---|---|---|
| **Xiaomi MiMo** (Token Plan) | Not implementable | The quota routes (`platform.xiaomimimo.com/api/v1/tokenPlan/{usage,detail}`) authenticate with a Xiaomi Account **web SSO session**, not the plan's API key. The API key reaches only the inference gateway, which exposes no quota surface and returns no rate-limit headers. The effective session credential is an HttpOnly cookie, so there is no CLI-written file to read — only a browser profile. Waiting on Xiaomi to expose quota to API keys. (#146) |


## Stability notes

| Provider | Status |
|---|---|
| Claude | Undocumented usage endpoint, but used by the official `claude` CLI. Less fragile than a scraped web page. |
| Cline | Two undocumented routes the dashboard calls. `usage-limits` returns `{data:{limits:[{type:five_hour|weekly|monthly, percentUsed, resetsAt?}]}}`; the windows are fixed (they open at the first charge), not rolling, so they must not be re-derived from the charge ledger — that was tried first and disagreed with the dashboard. |
| Codex | Undocumented ChatGPT usage endpoint used by the official `codex` CLI. Windows are identified by duration instead of response position. |
| GitHub Copilot | Private endpoint used by VS Code. It requires a GitHub OAuth token and VS Code-compatible client headers; ai-usagebar gets it from the official `gh auth token` command after `gh auth login --web`. A non-empty `GITHUB_COPILOT_TOKEN` is an optional explicit override. GitHub CLI/editor/browser credentials are never parsed, copied, or stored. |
| Z.AI | Reverse-engineered from a third-party plugin. Treat this as the most fragile integration. |
| Synthetic | Documented `/v2/quotas` endpoint. Invalid limits, request counts, or renewal timestamps are schema errors and follow the shared stale-cache fallback; invalid responses never replace the last good quota. |
| DeepRelay | The wallet is required for a pay-as-you-go account: wallet errors retain the last good balance as stale, or surface the error without a usable cache, and HTTP 429 uses the shared backoff. Previously cached pay-as-you-go payloads without a wallet are refetched after any backoff expires. For subscribers, the wallet remains supplementary and its failure leaves the plan figures available. |
| Kimi | Community-confirmed `/coding/v1/usages` route used by third-party quota tools. Drift is possible. The refresh grant is the Kimi Code CLI's own documented-by-behaviour device-flow token endpoint, using the CLI's public client id. |
| Cursor | Undocumented endpoint called by Cursor's dashboard, behind Vercel's WAF: the request sends the full browser header set (client hints, `sec-fetch-*`), and a 403 there can be an edge block on a non-browser TLS fingerprint rather than a credential verdict (#410). Its shape may change with Cursor pricing. |
| MiniMax | The Token Plan route is official, but no formal response schema is published. |
| Kiro CLI | `GetUsageLimits` is the same undocumented CodeWhisperer operation used by kiro-cli's `/usage` command. AWS SSO OIDC `CreateToken` (Builder ID / IAM Identity Center, `kirocli:odic:token`) is documented; social logins (Google / GitHub, `kirocli:social:token`) refresh against Kiro's desktop auth service (`/refreshToken`). When both rows exist in `data.sqlite3`, the valid session with the strictly newer `expires_at` wins, failing closed on an ambiguous tie. Because `data.sqlite3` is kiro-cli's live WAL database (opened strictly `SQLITE_OPEN_READ_ONLY`), `kiro-cli` offers no non-interactive auth-renewal command, and either refresh endpoint may rotate `refreshToken` when renewing the ~1-hour `accessToken`, refreshed credentials are persisted only to an atomic, mode-`0600` `kiro/oauth.json` sidecar in ai-usagebar's cache directory, keyed by a SHA-1 account fingerprint (superseded whenever `data.sqlite3` has a newer expiry, and never written to `payload.json` or error output). |
| Grok Bot | Undocumented Connect-RPC dashboard call, captured live from the desktop app (#206). The request omits `x-cursor-checksum` (Cursor's machine checksum cannot be reproduced); if the server starts requiring it, the fetch fails closed onto the cache. Auth is the app's own session: OSCrypt `v10`/`v11` blobs in `sand-secrets.json` — Linux one-round PBKDF2, trying both the `secret-tool` item and Chromium's `"peanuts"` default because the app's Secret Service backend decides which one it encrypts with, macOS 1003-round Keychain item `Grok Bot Safe Storage` / `Grok Bot Key`. Refreshed through Cursor's public installed-app OAuth client; rotations persist only to ai-usagebar's vendor cache, never to the app's file. On Windows, the signed-in user's `v10` session requires the desktop app's `Local State` file beside `sand-secrets.json` (#234). App-bound `v20` sessions are unsupported. |
| Command Code | Undocumented `/alpha/*` routes called by the official `commandcode` CLI. The `alpha` path segment is the vendor's own signal that these may move. Windows are read by name (`fiveHour`, `weekly`) rather than by position, and `windowLimits` is accepted both at the top level and beside the ledger, so the most likely reshuffles are already tolerated. |
| Ollama Cloud | Undocumented, but the route the official settings page itself calls. Auth is a static Bearer key minted at ollama.com/settings/keys — unrelated to the CLI's Ed25519 registry key, which ai-usagebar never reads. `usage` is a fraction (0..1), not a percent; the parser clamps it to a bounded percent. Two response shapes are live-verified under the same `"pro"` plan label — `session` + `weekly`, or `monthly` alone — never combined; the parser accepts either. |
| OpenCode Go | Official usage endpoint. Config/env API keys take precedence over the CLI stores: legacy `auth.json`, then OpenCode 2's `opencode.db` under `$XDG_DATA_HOME/opencode` or `~/.local/share/opencode`. JSON accepts `api`/`zen` entries; SQLite accepts the active `opencode` row with type `key` or an unexpired `oauth` access token (expiry is milliseconds). Reads committed WAL data with a read-only connection. Refresh belongs to OpenCode; neither store is written and no credential is copied/cached. `[opencode-go] auth_paths` exclusively overrides the ordered file list. Verified on Linux with OpenCode 2.0.32 against the same usage endpoint; the response schema is unchanged. |
| Mistral | Undocumented billing routes used by the official open-source `mistral-vibe` CLI (`vibe/app_server/_billing.py`). Auth is an API key supplied by `MISTRAL_API_KEY` or `[mistral] api_key`; the documented Admin API is Enterprise-only and `/billing/budget` requires the `see_org_inference_usage` permission (403 when missing). `vibe_budget` is required and `api_budget` is optional; they are independent monthly allowances in the response's `currency`, and a missing budget is not 0%. The subscription read only names the plan and is best-effort. HTTP 401/403 retains matching cached budgets as stale with the fixed authentication diagnostic; without usable cached budgets, 403 explains the required billing permission. ai-usagebar never reads OpenCode's credential store. |
| Model Studio | Undocumented console gateway, reconstructed from the official open-source `bl` CLI — the request shape (URL, form body, `cornerstoneParam` context) and the tolerant double-`DataV2` unwrap follow its source, so a CLI update is the drift signal to watch. Percentages arrive as ratios in [0,1] and resets as epoch milliseconds; anything outside that contract is reported as schema drift rather than a figure. The monthly window (`per1MonthPercentage`/`per1MonthResetTime`) is read alongside the 5-hour and weekly ones — accounts differ, and the individual Token Plan reports only the monthly quota, so exactly that window must not be dropped. The monthly cycle length is plan-dependent, so it declares no exact window duration and renders without pacing. Auth is the CLI's own console token in `~/.bailian/config.json`, read-only; AK/SK refresh is out of scope, and a `NotLogined` errorCode surfaces as the `bl auth login --console` re-auth hint. |
| Droid (Factory) | Undocumented `GET /api/billing/limits` on `api.factory.ai` with the `droid` CLI's own login as a bearer token. On Linux the CLI seals its session JSON into `~/.factory/auth.v2.keyring` (`iv_b64:tag_b64:ciphertext_b64`, AES-256-GCM with a 16-byte IV) under a 256-bit key stored as the Secret Service item `service="Factory CLI" account="auth-encryption-key"` — read with a read-only `secret-tool lookup`, never in argv. Only the `access_token` JWT and `active_organization_id` are used: the `refresh_token` is never read or stored, and ai-usagebar never renews or writes the token. Within 10 minutes of expiry it runs `droid doctor --checks auth` (opt-out `[droid] cli_renewal = false`, at most every 15 minutes) so the CLI renews its own session; when that does not help, an expired JWT or a 401 reports "run `droid` once". Other `auth.v2.*` stores (`auth.v2.file`, `auth.v2.key`, `auth.v2.loginkeychain`) and non-Linux platforms are unsupported and fail closed. `windowEnd: null` marks a window the account has not started; it keeps its percentage with no reset. The cache keeps normalized windows plus a truncated SHA-256 fingerprint of the organization id (of the token when the login names none), so the daily token rotation does not discard it; never the token or the raw response. |
| Devin CLI | Undocumented Connect-RPC method used by the official CLI. The request metadata carries the client version the CLI records in `devin/cli/cached_version.json` under the cache directory (`%LOCALAPPDATA%` on Windows, `${XDG_CACHE_HOME:-~/.cache}` elsewhere); the endpoint accepts any SemVer `N.N.N`, so an absent or non-`N.N.N` record falls back to `0.0.0`. The binary is never run for its version: that would be a `PATH` lookup on every refresh. The response is protobuf JSON, which omits zero-valued fields, so a window whose reset timestamp arrives without a remaining percentage is read as exhausted (0% remaining) rather than dropped; a live response with the daily quota used up confirmed the omission. Daily/weekly values are remaining percentages and are inverted for the common consumed-usage model. The overage balance's six-decimal USD display matches one tested account only; its universal currency meaning is unverified. Auth is a credential file an official CLI wrote, like Model Studio's `~/.bailian/config.json`, Kiro's database and Codex's `auth.json`: the CLI's own `credentials.toml` at its documented location (`%APPDATA%/devin/` on Windows, `${XDG_DATA_HOME:-~/.local/share}/devin/` on Linux and macOS; Windows and Linux are tested, macOS is not), read-only. Only `windsurf_api_key` and the optional API origin are read; the key is held in memory, sent as the `metadata.apiKey` field of the JSON request body to the fixed Cognition host over a client that rejects every redirect, and never refreshed, written back or cached. The cache keeps normalized quota fields plus a truncated SHA-256 login fingerprint, never the response or key. |

Codex's known five-hour and seven-day windows are matched by their reported
duration, not by `primary_window` or `secondary_window` position. This handles
both the normal response and the temporary
[weekly-only response](https://github.com/openai/codex/issues/32707) without a
config switch.

### Banked resets

Codex and SuperGrok both let you *earn* quota resets and redeem them by hand,
which is a different thing from the window rollover in the table above. Both
report them behind a second endpoint, and both are read-only here:
ai-usagebar shows what you have and when it lapses, and never redeems one. The
redemption identifier each provider returns beside the expiry
(`credits[].id`, `tokens[].token_id`) is skipped during parsing rather than
parsed and dropped, so it reaches neither the cache nor the screen.

| Provider | Endpoint | Notes |
|---|---|---|
| Codex | `GET chatgpt.com/backend-api/wham/rate-limit-reset-credits` | Called only when the usage response's `rate_limit_reset_credits.available_count` is non-zero. The count always comes from the usage response — that is the one consistent with the quota figures beside it. A failure of this call costs the expiry date and nothing else. |
| SuperGrok | `POST grok.com/prod_mc_billing.ConsumerUiSvc/GetRemainingResets` | gRPC-Web (`application/grpc-web+proto`) with the Grok Build login's own bearer key — the same key `direct.rs` uses, in one outgoing header, never copied or cached. The response is a `repeated ConsumerResetToken` whose `validity_end` is the expiry; a hand-written bounded protobuf reader takes the count and that field, skipping everything else by wire type. gRPC reports failure in a trailer *behind* HTTP 200, so the trailer's `grpc-status` is checked before any count is believed. |

Neither is documented, and both are more fragile than the usage endpoints they
accompany. Both fail quietly by design: a broken reset call leaves the rest of
the vendor's snapshot exactly as it was.

### Service status

Five providers, on four status pages, have a public, unauthenticated JSON
summary. For those, ai-usagebar reads what the page currently flags as abnormal
and gives the provider's name the colour the page itself uses. No credential,
account label or usage figure is sent: the request is a plain `GET` with an
`Accept` header. `[ui] provider_status = false` turns it off: no status page is
contacted and no entry carries an `incident`.

| Provider | Endpoint | Components read |
|---|---|---|
| Claude | `GET status.claude.com/api/v2/summary.json` | `Claude Code`, `Claude API` |
| Anthropic API | same request | `Claude API`, `Claude Console` |
| Codex | `GET status.openai.com/api/v2/summary.json` | `Codex in ChatGPT Desktop`, `Login` |
| Cursor | `GET status.x.ai/api/compat/summary.json` (where `status.cursor.com` redirects) | `IDE`, `Grok Build and Cursor: CLI`, `Grok Build and Cursor: cursor.com`, `Third-party Model Providers` |
| GitHub Copilot | `GET www.githubstatus.com/api/v2/summary.json` | `Copilot`, `Copilot AI Model Providers` |

Components are matched by name, one by one, never by fragment: each of these
pages lists far more than one product, and a neighbour's trouble (claude.ai,
Cowork, GitHub Actions) does not colour the provider. An open incident counts
when it affects one of those components; an incident that names no component
counts only when its title names the product, as whole words (`IDE`, not the
"ide" in "identified"). OpenAI's page lists two components called `Login`, one
for the API platform and one for ChatGPT, and its summary gives nothing to tell
them apart, so either one marks Codex.

A component renamed by its page stops matching and the mark silently goes
away, which is the safe direction. `make status-pages-test` (and `make smoke`)
run `status_page_components_live`, which checks every name against the live
pages and fails naming the one that is gone. It stays out of `make test` and
CI so the normal test gate remains offline and hermetic.

The mark follows the status the page shows for the component, in Statuspage's
own vocabulary and colours:

| `severity` | Colour |
|---|---|
| `degraded_performance` | yellow |
| `partial_outage` | orange |
| `major_outage` | red |
| `under_maintenance` | blue |

The worst status among the provider's components wins. An open incident with
none of the provider's components flagged (the page lists none for it, or
already shows them operational again) contributes its declared impact on the
same scale: `critical` red, `major` orange, `maintenance` blue, anything else
yellow. A declared `none`, which the page draws in black, contributes nothing.
The impact is not used otherwise, because it is often higher than what the page
shows for the component. The title is the open incident's name, or the
component and its status when no open incident for it flags anything.

`url` is the status page's own address, a constant of the build, not a link
taken from the response: the page shows its open incident first, and what a
click opens never depends on the page's text.

The response is cached on disk for 5 minutes per status page, shared by every
account of that provider, and accounts refreshing together share one request.
The request has its own 4-second timeout and overlaps the usage requests
instead of following them: the TUI shows each result as it arrives, and a
report asks every page at once while it takes the usage readings, so it waits
only for the slower of the two and pages that do not answer cost it one
timeout between them. A failed request is recorded on disk and not repeated for
5 minutes, by any process, so an unreachable status page costs one timeout and
not one per `usage --json` run. While that lasts the provider has no mark: an
older cached answer is never shown in its place. The key check the tray runs
after a key is saved asks no status page.

An unreachable status page, a non-2xx answer or a body that does not parse all
mean "no mark", never "all clear": the absence of a mark is not a claim that
the provider is healthy. Every other provider has no status source here and is
never marked.

## Run the live tests

```bash
make smoke
```

Claude, Codex, Z.AI, and OpenRouter tests require their normal credentials or
API keys. Devin is opt-in and can be exercised with
`cargo test --test live devin_live -- --ignored --nocapture`; it reads the
existing CLI credential file without changing it and prints only normalized
quota values. `DEVIN_CREDENTIALS_PATH` may point the test at an explicit file
(for example, a read-only mounted copy in an isolated container).
Droid is also opt-in: `cargo test --test live droid_live -- --ignored --nocapture`
reads the Linux keyring login read-only and prints only normalized values.
Command Code needs no key of its own — it reuses whichever local
agent harness is signed in, and skips when none is. Kimi is optional: its test
prints a skip reason when `KIMI_API_KEY` is unset (the smoke test covers the
API-key path; a subscription login is exercised by `ai-usagebar --vendor kimi`).

To test only Kimi:

```bash
cargo test --test live kimi_live -- --ignored --nocapture
```

The tests validate the fields used by ai-usagebar and report which part of a
response changed.

## Muse Code subscription quota

The previous inference-only evaluation is superseded by the CLI login response,
verified with a real existing OAuth login and standing key. The key endpoint
also supplies an inference key, which this provider discards; it bounds every
request to once per login per five minutes, rejects redirects, and caches only
quota fields plus a login fingerprint. File-based logins are supported;
Keychain-only logins are not read. Missing quota while idle is unknown, not
zero. See [setup and endpoint research](muse-code.md) and [#413](https://github.com/akitaonrails/ai-usagebar/issues/413).
