# Format placeholders

Use placeholders with `--format` and `--tooltip-format`. A placeholder the
active provider defines but has no value for (an absent window or metric)
expands to an empty string unless noted otherwise. A placeholder the provider
does not define at all is left as written, braces included.

Qwen Code (`--vendor qwen` or `qwen-code`, short name `qwn`) supplies `{qwn_plan}`, `{qwn_used_pct}`, `{qwn_remaining_pct}`, `{qwn_reset}`, `{qwn_status}` and `{qwn_credits}`. The subscription percentage and countdown also populate `{weekly_pct}` and `{weekly_reset}`. Session and elapsed fields are empty because the API supplies no window length.

Muse Code (`--vendor muse-code`, short name `msc`) supplies `{muse_plan}`,
`{muse_session_pct}`, `{muse_session_reset}`, `{muse_session_elapsed}`,
`{muse_session_pace}`, `{muse_session_pace_indicator}`, `{muse_weekly_pct}`,
`{muse_weekly_reset}`, `{muse_weekly_elapsed}`, `{muse_weekly_pace}`, and
`{muse_weekly_pace_indicator}`, plus the generic `{icon}`, `{plan}`,
`{vendor_short}`, `{session_pct}`, `{session_reset}`, `{session_elapsed}`,
`{weekly_pct}`, `{weekly_reset}`, and `{weekly_elapsed}`.
Percentages are used allowance; an omitted window expands to an empty string.

Synthetic (`--vendor synthetic`, short name `syn`) supplies
`{synthetic_pct}`, `{synthetic_reset}`, `{synthetic_requests}`, and
`{synthetic_limit}`, plus the generic `{icon}`, `{plan}`, `{vendor_short}`,
`{session_pct}`, `{session_reset}`, `{weekly_pct}`, and `{weekly_reset}`. The
percentage is the regenerating weekly credit window (`planWeeklyLimit` on
percentage-only plans, `weeklyTokenLimit` on credit-denominated plans); the
reset counts down to the next regeneration tick. `{synthetic_requests}` and
`{synthetic_limit}` carry the weekly credits used and budget when the plan
reports them, and expand to an empty string on percentage-only plans.

Mistral (`--vendor mistral`, short name `mis`) supplies
`{mistral_api_pct}`, `{mistral_api_reset}`, `{mistral_api_elapsed}`,
`{mistral_api_pace}`, `{mistral_api_pace_indicator}`, `{mistral_vibe_pct}`,
`{mistral_vibe_reset}`, `{mistral_vibe_elapsed}`, `{mistral_vibe_pace}`,
`{mistral_vibe_pace_indicator}`, `{mistral_api_budget}`,
`{mistral_vibe_budget}`, and `{mistral_payg}`, plus the generic `{icon}`,
`{plan}`, `{vendor_short}`, `{session_pct}`, `{session_reset}`,
`{session_elapsed}`, `{weekly_pct}`, `{weekly_reset}`, and
`{weekly_elapsed}`. The session aliases carry the API budget and the weekly
aliases the Vibe Code budget; both reset on the plan's calendar-month boundary.
The budget placeholders carry the monthly allowance in the plan's currency;
`{mistral_payg}` is `on` when either budget is covered by pay-as-you-go. The API
placeholders expand to an empty string on plans that do not report an
`api_budget` window.

DeepRelay (`--vendor deeprelay`, short name `drl`) supplies
`{deeprelay_pct}`, `{deeprelay_reset}`, `{deeprelay_elapsed}`,
`{deeprelay_pace}`, `{deeprelay_pace_indicator}`,
`{deeprelay_monthly_input_pct}`, `{deeprelay_monthly_input}` (the raw
`used / limit` in weighted tokens), `{deeprelay_monthly_output_pct}`,
`{deeprelay_monthly_output}`, `{deeprelay_weekly_input_pct}`,
`{deeprelay_weekly_input}`, `{deeprelay_weekly_output_pct}`,
`{deeprelay_weekly_output}`, `{deeprelay_weekly_pace}`,
`{deeprelay_weekly_pace_indicator}`, `{deeprelay_backstop_pct}`,
`{deeprelay_backstop}` (`$used / $ceiling`), `{deeprelay_balance}`,
`{deeprelay_payg}` (wallet-billed calls in the last 24 h), and
`{deeprelay_searches}`, plus the generic `{icon}`, `{plan}`, `{vendor_short}`,
`{session_pct}`, `{session_reset}`, `{session_elapsed}`, `{weekly_pct}`,
`{weekly_reset}`, and `{weekly_elapsed}`. `{deeprelay_pct}` is the **monthly**
meter closest to its ceiling, which is also the bar's headline; the generic
`session_*` aliases carry that same monthly window because DeepRelay has no
5-hour session, and `weekly_*` carries the rolling 7-day caps. The weekly caps
slide rather than reset, so every weekly reset placeholder is empty by design.

## Cross-provider formats

`{vendor_short}` identifies the active provider:

| Provider | Value | Provider | Value |
|---|---:|---|---:|
| Claude | `cld` | Codex | `gpt` |
| GitHub Copilot | `ghc` | Z.AI | `zai` |
| OpenRouter | `opr` | DeepSeek | `dsk` |
| DeepInfra | `dif` | | |
| Kimi | `kmi` | Kilo | `klo` |
| Novita | `nvt` | Moonshot | `msh` |
| Lyceum | `lyc` | Grok | `grk` |
| Anthropic API | `aac` | Antigravity | `agy` |
| Cursor | `cur` | MiniMax | `mmx` |
| Kiro CLI | `kir` | Nous Research | `nrs` |
| OpenCode Go | `ocg` | Command Code | `cmc` |
| Ollama Cloud | `oll` | SuperGrok | `sgk` |
| Devin | `dvn` | Cline | `cln` |
| Muse Code | `msc` | Synthetic | `syn` |
| Droid | `drd` | DeepRelay | `drl` |
| Mistral | `mis` | OpenKodo | `okd` |

The same codes ride the `ai-usagebar usage --json` report as each entry's
`short_name`, so a native frontend can draw a Waybar-style provider tag without
restating the table. Every account of one provider shares that provider's code.

Use `{session_pct}`, `{session_reset}`, `{weekly_pct}`, `{weekly_reset}`, and
`{icon}` (the provider's bar mark or short name) when one format must work across
providers. Providers without matching time
windows return neutral values. Cursor maps Cursor Models to the session slot
and Other Models to the weekly slot; both reset with the billing cycle. Kiro
has one pool, so it maps `kiro_pct` to both percentage slots, and Nous Research
maps `nous_pct` and `nous_renewal` the same way.

Claude and Codex also provide `*_elapsed`, `*_pace`, and `*_bar` families.
Z.AI, MiniMax, OpenCode Go, Kimi, and Cursor provide elapsed aliases plus provider-specific pace families.
Antigravity provides elapsed values plus `{session_model}`, `{weekly_model}`,
`{scoped_model}`, and `{extra_model}` for whichever of its four windows the
running product reports — a product that exposes only weekly buckets leaves the
5-hour placeholders empty rather than reporting a figure it never received.
Model and plan names are Pango-escaped at the placeholder boundary, so a name
containing `&` can never break the bar's markup (non-Pango consumers
see the escaped form, e.g. `&amp;`).
Provider-specific families such as `{oai_*}`, `{zai_*}`, `{or_*}`, and
`{orc_*}` exist only for their own provider. Any other provider prints them
literally (`{oai_weekly_pct}`), so a format shared across providers should use
the generic `{session_*}` and `{weekly_*}` placeholders described under
"Cross-provider formats".

## Shared and Claude placeholders

These are compatible with claudebar.

| Placeholder | Example |
|---|---|
| `{plan}` | `Ultra` |
| `{session_pct}`, `{session_reset}`, `{session_bar}`, `{session_elapsed}` | `62`, `1h 30m`, `█████████████░░░░░░░`, `58` |
| `{session_pace}`, `{session_pace_indicator}`, `{session_pace_pct}`, `{session_pace_pts}`, `{session_pace_delta}`, `{session_pace_abs_delta}` | `↑`, `↑`, `12% ahead`, `4pts ahead`, `4`, `4` |
| `{weekly_*}` | The same family for the seven-day window. |
| `{sonnet_*}` | The same family for the seven-day Sonnet window. Empty when absent. |
| `{scoped_model}`, `{scoped_pct}`, `{scoped_reset}`, `{scoped_elapsed}`, `{scoped_bar}` | `Fable`, `84`, `5d 2h`, `27`, `█████████████████░░░` |
| `{extra_spent}`, `{extra_limit}`, `{extra_pct}`, `{extra_bar}` | `$2.50`, `$50.00`, `5`, `█░░░░░░░░░░░░░░░░░░░` |
| `{resets_available}`, `{resets}` | `1`, `1 reset available` |

The scoped family describes the first model-specific weekly window. When that
window is absent, it returns neutral empty, `0`, or `—` values as appropriate.

A verified Ultra account has no five-hour limit, so it has no session window:
every `{session_*}` placeholder above expands to an empty string, and without
`--format` the bar shows `{weekly_pct}% · {weekly_reset}` instead. An
unverified Ultra account still has a temporary five-hour limit and fills them.

`{resets_available}` is the number of banked limit resets Claude is offering —
the ones the app shows under "Resets", which you redeem by hand rather than
waiting for `{session_reset}`. `{resets}` is the compact count (`1 reset
available`); it reads `0 resets available` when there is no grant, so gate the
row on `{resets_available}` if you only want it when there is one. The
per-grant labels and expiry dates appear in the default tooltip and in the TUI
panel. Claude only offers these during a campaign, and only to accounts it
selects — most of the time both are `0`.

## Codex

`{oai_plan}`, `{oai_session_pct}`, `{oai_session_reset}`,
`{oai_session_elapsed}`, `{oai_session_pace}`,
`{oai_session_pace_indicator}`, `{oai_weekly_*}`,
`{oai_code_review_pct}`, `{oai_credit_balance}`, `{oai_local_msgs}`,
`{oai_cloud_msgs}`, `{oai_resets_available}`, `{oai_resets}`,
`{oai_spend_pct}`, `{oai_spend_reset}`

`{oai_spend_pct}` shows the percentage of the individual spending limit used.
`{oai_spend_reset}` shows the time until it resets. Both are empty without
an individual limit. The default widget uses these values when neither
rolling window is available.

Session and weekly families are empty when the API omits that window. The
default widget automatically uses weekly values for a weekly-only response. The
default tooltip shows ratio pace arrows on `Codex 5h` and `Codex weekly`
(honoring `--pace-tolerance`) and switches to point-delta arrows with elapsed
bar markers behind `--tooltip-pace-pts`.

When a response supplies only a relative reset interval, cached readings keep
the deadline anchored to their original timestamp. Reusing them during the
cache TTL, rate-limit backoff, or a failed refresh does not restart the countdown.
An explicit reset timestamp from the API takes priority.

`{oai_resets_available}` is the number of banked rate-limit reset credits —
the ones Codex lets you redeem by hand, not the automatic window rollover in
`{oai_session_reset}`. `{oai_resets}` is the compact count (`2 resets
available`). The panel lists each credit on its own row with title and
expiry. If the separate expiry request fails or times out, the usage and
credit count remain available. Accounts that have never earned one report `0`.

- `{oai_extra_limits}` lists Codex's *named* limits with their worst window
  (`GPT-5.3-Codex-Spark 34% · gpt-reserve 71%`), and is empty for an account
  that has none. These sit beside the headline window and can be the binding
  constraint while it still reads low.
- `{oai_unavailable_models}` names models the account cannot dispatch to right
  now, comma separated, and is empty when everything is reachable. This is what
  "Selected model is at capacity" looks like in the data — no percentage
  anywhere reflects it.

## GitHub Copilot

`{copilot_plan}`, `{copilot_reset}`, `{copilot_premium_pct}`,
`{copilot_premium_used}`, `{copilot_premium_limit}`, `{copilot_chat_pct}`,
`{copilot_chat_used}`, `{copilot_chat_limit}`, `{copilot_completions_pct}`,
`{copilot_completions_used}`, `{copilot_completions_limit}`

These represent the `premium_interactions`, `chat`, and `completions` quota
snapshots that GitHub reports. The default bar format is
`{copilot_premium_pct}% · {copilot_reset}`. `{session_*}` aliases Premium and
`{weekly_*}` aliases Chat so one cross-provider format can still render it;
both use Copilot's account-wide quota reset, not a weekly window. Missing
quota buckets expand to `—`.

## Z.AI

`{zai_plan}`, `{zai_session_pct}`, `{zai_session_reset}`,
`{zai_session_elapsed}`, `{zai_session_pace}`,
`{zai_session_pace_indicator}`, `{zai_weekly_pct}`, `{zai_weekly_reset}`,
`{zai_weekly_elapsed}`, `{zai_weekly_pace}`,
`{zai_weekly_pace_indicator}`, `{zai_mcp_pct}`, `{zai_mcp_reset}`,
`{zai_mcp_elapsed}`, `{zai_mcp_pace}`, `{zai_mcp_pace_indicator}`

`{session_elapsed}` and `{weekly_elapsed}` are cross-provider aliases. An
absent window returns empty values. A present window whose API response omits
its reset uses the shared neutral pacing values: elapsed `0` and arrow `→`.

## MiniMax

`{minimax_plan}`, `{minimax_session_pct}`, `{minimax_session_reset}`,
`{minimax_session_elapsed}`, `{minimax_session_pace}`,
`{minimax_session_pace_indicator}`, `{minimax_weekly_pct}`,
`{minimax_weekly_reset}`, `{minimax_weekly_elapsed}`,
`{minimax_weekly_pace}`, `{minimax_weekly_pace_indicator}`,
`{minimax_video_pct}`, `{minimax_video_reset}`, `{minimax_video_elapsed}`,
`{minimax_video_pace}`, `{minimax_video_pace_indicator}`,
`{minimax_video_weekly_pct}`, `{minimax_video_weekly_reset}`,
`{minimax_video_weekly_elapsed}`, `{minimax_video_weekly_pace}`,
`{minimax_video_weekly_pace_indicator}`

`{session_elapsed}` and `{weekly_elapsed}` alias the text pool. Optional video
windows return `—` when absent. As with Z.AI, a present window without a reset
uses elapsed `0` and the neutral `→` pace marker.

## OpenCode Go

`{ocg_plan}`, `{ocg_rolling_pct}`, `{ocg_rolling_reset}`,
`{ocg_rolling_elapsed}`, `{ocg_rolling_pace}`,
`{ocg_rolling_pace_indicator}`, `{ocg_weekly_pct}`, `{ocg_weekly_reset}`,
`{ocg_weekly_elapsed}`, `{ocg_weekly_pace}`,
`{ocg_weekly_pace_indicator}`, `{ocg_monthly_pct}`, `{ocg_monthly_reset}`,
`{ocg_rolling_status}`, `{ocg_weekly_status}`, `{ocg_monthly_status}`

`{session_elapsed}` and `{weekly_elapsed}` are cross-provider aliases for the
rolling (5h) and weekly (7d) windows. An absent window returns empty elapsed
and pace values. The monthly window keeps `pct`/`reset`/`status` but has no
pace family: its cycle follows the subscription date, so no fixed length is
exact. Rolling (5h) and weekly (7d) lengths are constants: the usage endpoint
reports only `percent` and `resetsAt`, never a duration.

## OpenRouter

`{or_label}`, `{or_balance}`, `{or_total}`, `{or_used}`,
`{or_used_today}`, `{or_used_week}`, `{or_used_month}`,
`{or_consumed_pct}`, `{or_free_tier}`, `{or_limit}`,
`{or_limit_remaining}`, `{or_balance_bar}`

## OrcaRouter

`{orc_spend}`, `{orc_limit}`, `{orc_remaining}`, `{orc_consumed_pct}`,
`{orc_expires}`, `{orc_bar}`

These report the one-api compatible dashboard billing card. `{orc_spend}` is
cumulative usage (the API reports it in US cents; `275` renders as `$2.75`).

## Model Studio

`{mst_plan}`, `{mst_session_pct}`, `{mst_session_reset}`,
`{mst_session_elapsed}`, `{mst_session_pace}`,
`{mst_session_pace_indicator}`, `{mst_weekly_pct}`, `{mst_weekly_reset}`,
`{mst_weekly_elapsed}`, `{mst_weekly_pace}`,
`{mst_weekly_pace_indicator}`, `{mst_monthly_pct}`, `{mst_monthly_reset}`,
`{mst_monthly_elapsed}`, `{mst_monthly_pace}`,
`{mst_monthly_pace_indicator}`

The default bar format is `5h {mst_session_pct}% · 7d {mst_weekly_pct}%`, with
the `30d {mst_monthly_pct}%` window appended when the account reports it, and
`30d {mst_monthly_pct}%` as the whole bar for a monthly-only account (the
individual Token Plan's shape).
`{session_*}` and `{weekly_*}` are cross-provider aliases. The API has no plan
name, so `{mst_plan}` is always `Model Studio`. An absent window (no-data,
possibly unlimited) expands to the empty string — never `0%`. The percentages
are whole numbers: the wire carries ratios in `[0,1]` (`0.4217` → `42`).
`{mst_monthly_elapsed}`, `{mst_monthly_pace}` and
`{mst_monthly_pace_indicator}` are always empty: the monthly cycle length is
plan-dependent (28–31 days), so pacing would guess a denominator rather than
measure one.
`{orc_limit}` and `{orc_remaining}` render `unlimited` for unlimited-quota
keys — the API's `100000000` sentinel is collapsed to "no limit" rather than a
$100M wallet, and `{orc_consumed_pct}` renders `—`. `{orc_expires}` counts
down to the key's `access_until`, or `—` when it has no expiry.

## DeepSeek

`{ds_balance}`, `{ds_granted}`, `{ds_topped_up}`, `{ds_available}`

These report the `/user/balance` credit balance. USD is preferred when both
currencies are present; otherwise they use CNY.

## DeepInfra

`{dif_balance}`, `{dif_used_month}`, `{dif_limit}`, `{dif_period}`,
`{dif_consumed_pct}`

`{dif_balance}` is the general prepaid balance after recent uninvoiced usage.
`{dif_used_month}` converts `/payment/usage`'s cent-denominated `total_cost` to
US dollars. `{dif_limit}` is the monthly spending limit or `no limit`, and
`{dif_consumed_pct}` renders `—` when the account has no monthly limit.

## Kimi

`{kimi_plan}`, `{kimi_weekly_pct}`, `{kimi_weekly_used}`,
`{kimi_weekly_limit}`, `{kimi_weekly_remaining}`, `{kimi_weekly_reset}`,
`{kimi_weekly_elapsed}`, `{kimi_weekly_pace}`, `{kimi_weekly_pace_indicator}`,
`{kimi_window_pct}`, `{kimi_window_used}`, `{kimi_window_limit}`,
`{kimi_window_remaining}`, `{kimi_window_reset}`, `{kimi_window_elapsed}`,
`{kimi_window_pace}`, `{kimi_window_pace_indicator}`, `{kimi_monthly_pct}`,
`{kimi_monthly_reset}`

These cover the subscription quota and rolling five-hour window from
`api.kimi.com/coding/v1/usages`. The default format is
`5h {kimi_window_pct}% · 7d {kimi_weekly_pct}%`, shortest window first like
every other two-window vendor. Generic aliases are `{plan}` for the plan,
`{weekly_pct}` / `{weekly_reset}` / `{weekly_elapsed}` for weekly usage, and
`{session_pct}` / `{session_reset}` / `{session_elapsed}` for the five-hour
window. A present rolling or weekly window whose API response omits its reset
uses the shared neutral pacing values: elapsed `0` and arrow `→`; an absent
window returns empty elapsed and pace strings. `--pace-tolerance` controls the
ratio pace glyph, and `--tooltip-pace-pts` selects the point-delta glyph and
elapsed marker on the 5h and 7d tooltip rows. The order-date monthly pool has
no fixed length and stays unpaced. The TUI and usage report omit pace
details when the reset is missing or has already passed.

Accounts on the newer response shape have no weekly bucket — only the
combined monthly pool — so the weekly placeholders (`kimi_weekly_*` and the
`weekly_pct`/`weekly_reset`/`weekly_elapsed` aliases) render empty there, and
`{kimi_monthly_pct}` / `{kimi_monthly_reset}` carry the monthly pool
instead. On legacy-shape accounts the monthly placeholders render empty.
The default format follows the shape: newer-shape accounts get
`5h {kimi_window_pct}% · mo {kimi_monthly_pct}%`. When Kimi reports no rolling
five-hour window, the window placeholders (`kimi_window_*` and the
`session_pct`/`session_reset`/`session_elapsed` aliases) render empty, and the default format
shows only the long window the account has (`7d {kimi_weekly_pct}%` or
`mo {kimi_monthly_pct}%`).

The macOS menu bar reads the monthly placeholders into its **Monthly** quota
row and includes that pool when choosing the Overview headline.

## Grok Bot

`{gbt_plan}`, `{gbt_weekly_pct}`, `{gbt_weekly_reset}`, `{gbt_on_demand}`

These cover the desktop app's weekly included-usage pool from
`api2.cursor.sh/aiserver.v1.DashboardService/GetSandUsageStatus`
(Linux, macOS, Windows). The default format is `{gbt_weekly_pct}%`. Generic
aliases are `{plan}` and `{weekly_pct}` / `{weekly_reset}`. There is no 5-hour
session, so `{session_pct}` and its related placeholders remain empty.
`{weekly_elapsed}` aliases `{gbt_weekly_elapsed}`, the elapsed percentage of
the reported period. The period length comes from `currentPeriodStart` and
`nextResetTimestampUtc`; it is never assumed to be seven days.

`{gbt_weekly_pace}` and `{gbt_weekly_pace_pct}` expose the ratio glyph and
label, respecting `--pace-tolerance`. `{gbt_weekly_pace_indicator}`,
`{gbt_weekly_pace_pts}` and `{gbt_weekly_pace_delta}` expose the point-delta
glyph, label and signed difference. `--format-pace-color` colors these pace
values; `--tooltip-pace-pts` selects the point glyph and elapsed marker in
the tooltip. Missing or non-positive periods return empty elapsed aliases,
neutral pace placeholders and no marker.

`{gbt_on_demand}` renders `on`/`off` for pay-as-you-go past the included
pool.

An account with no included allowance (`hasNonZeroIncludedLimit: false`) is
a distinct state, not 0%: the weekly placeholders (`gbt_weekly_*` and the
`weekly_pct`/`weekly_reset` aliases) render empty there, and the tooltip
says "No included allowance" instead of drawing a meter.

## Kilo

`{kilo_balance}` is the remaining USD balance from
`api.kilo.ai/api/profile/balance`.

## Novita

`{nv_balance}`, `{nv_cash}`, `{nv_credit_limit}`, `{nv_owed}` report the USD
balance and its breakdown from `api.novita.ai/openapi/v1/billing/balance/detail`.

## Moonshot

`{km_balance}`, `{km_voucher}`, `{km_cash}`, `{currency}` report the account
balance from `api.moonshot.ai` or `api.moonshot.cn`. The global service uses
USD; the China service uses CNY.

## Grok

`{grok_balance}` is the prepaid USD balance from the xAI Management API.

## SuperGrok

`{sgk_plan}`, `{sgk_pct}`, `{sgk_reset}`, `{sgk_period}`, `{sgk_prepaid}`,
`{sgk_on_demand}`, `{sgk_resets_available}`, `{sgk_resets}`

- `{sgk_period}` is `Weekly`, `Monthly`, or `Current period`.
- The default bar format is `{sgk_pct}% · {sgk_reset}`.
- `{session_pct}` and `{weekly_pct}` remain aliases for `sgk_pct`.
- Per-product slices (Grok Build, Grok Chat, Grok Imagine, …) appear beside
  the overall meter everywhere: full meters in the TUI, one dim line each
  (no gauge, no severity colour, aligned percentages) in the tooltip and
  `--pretty` box, and metric rows in `usage --json`. They share the same
  reset as `{sgk_pct}` and do not have their own placeholders. In the report
  each slice carries `group: "Breakdown"` (absent on the overall meter), so a
  frontend can draw it under a heading; the Omarchy panel does exactly that.
- The prepaid line is shown only when the billing document reports credit —
  a `prepaidBalance` of zero draws no row, while `{sgk_prepaid}` still
  publishes the raw figure.
- `{sgk_on_demand}` is additional usage past the included pool (`onDemandUsed`
  / `onDemandCap` from the same billing document), as `$used / $cap` when a
  cap is set. It is `—` when both are absent or zero, and the tooltip, TUI,
  and `usage --json` omit the row in that case.
- `{plan}` is the subscription tier when Grok Build supplies one.
- `{sgk_resets_available}` is the number of banked resets you can redeem by
  hand, and `{sgk_resets}` the compact count (`1 reset available`). These are
  unrelated to `{sgk_reset}`, which is the current period's automatic rollover.

SuperGrok is the subscription path. It is separate from the Grok Management
API prepaid balance. Billing comes from the endpoint the official Grok CLI
uses for `/usage` (`cli-chat-proxy.grok.com/v1/billing`), with the CLI's
`grok usage --json` and then its `x.ai/billing` ACP extension as fallbacks
when that endpoint cannot be used (Grok Build 2.x's unified sign-in, or an
older build). That route is not published on docs.x.ai. See
[docs/grok.md](grok.md).

The HTTPS path reads the `key` from the login's `auth.json` and uses it inside
the outgoing `Authorization` headers of the billing request and, separately,
the remaining-resets RPC. ai-usagebar never copies, caches, refreshes, logs,
or writes that key back, and never echoes it in an error; account selection
and token rotation stay with Grok Build. The config file is read only as
opaque bytes for the one-way digest that keeps caches separate between logins.

The default executable is `$GROK_HOME/bin/grok`, or `~/.grok/bin/grok` when
`GROK_HOME` is unset. ai-usagebar does not search `PATH`. Set
`[supergrok] grok_binary` only when the trusted official binary lives elsewhere.

## Anthropic API

`{aapi_headline}`, `{aapi_spent}`, `{aapi_limit}`, `{aapi_pct}`, and
`{aapi_through}` report
spend from completed daily buckets in the Admin API `cost_report`.
`{aapi_through}` is the last fully covered UTC date in `YYYY-MM-DD` form (or
empty when the report has no dated bucket).

- With a positive finite `monthly_limit`, the headline looks like
  `$1.34 / $1000 · 0%`. The headline and `{aapi_limit}` keep cents for
  fractional limits, as in `$3.75 / $7.50 · 50%`.
- Without a limit, it looks like `$1.34/mo`.
- `{plan}`, `{session_pct}`, and `{weekly_pct}` are generic aliases. Both
  percentage aliases use spend versus limit.

This is spend, not prepaid balance. Anthropic does not expose prepaid balance
through the API. The
[Cost API documentation](https://platform.claude.com/docs/en/manage-claude/usage-cost-api)
also says that Priority Tier costs are omitted.

## Cursor

`{cursor_plan}`, `{cursor_auto_pct}`, `{cursor_api_pct}`,
`{cursor_total_pct}`, `{cursor_reset}`, `{cursor_elapsed}`,
`{cursor_on_demand}`, `{cursor_unlimited}`,
`{cursor_auto_pace}`, `{cursor_auto_pace_pct}`,
`{cursor_auto_pace_indicator}`, `{cursor_auto_pace_pts}`,
`{cursor_auto_pace_delta}`, `{cursor_api_pace}`, `{cursor_api_pace_pct}`,
`{cursor_api_pace_indicator}`, `{cursor_api_pace_pts}`,
`{cursor_api_pace_delta}`, `{cursor_credits}`

- `{cursor_auto_pct}` is the Cursor Models pool (Auto and Composer).
- `{cursor_api_pct}` is the Other Models pool (named and API models).
- `{cursor_total_pct}` is the overall included-usage headline.
- `{cursor_on_demand}` and `{cursor_unlimited}` return `on`/`off` and
  `yes`/`no`.
- `{cursor_credits}` is the spending-page grant, `$21.00/$25.00 remaining`,
  with the expiry when the grant has one. Several grants are joined with
  ` | `. The placeholder is empty when the account has no visible grant.
- `{session_pct}`, `{weekly_pct}`, and `{plan}` alias Cursor Models, Other
  Models, and `Cursor <Plan>`.
- `{cursor_elapsed}` is the elapsed percentage of the billing cycle, and
  `{session_elapsed}` / `{weekly_elapsed}` alias it. Both pools reset with the
  cycle, so the three always agree.
- `{cursor_auto_pace*}` and `{cursor_api_pace*}` pace each pool against that
  cycle. `{…_pace}` and `{…_pace_pct}` are the ratio glyph and label and respect
  `--pace-tolerance`; `{…_pace_indicator}`, `{…_pace_pts}` and `{…_pace_delta}`
  are the point-delta glyph, label and signed difference.
  `--format-pace-color` colors each pool by its own delta, and
  `--tooltip-pace-pts` selects the point glyph in the tooltip and draws the
  elapsed marker inside each pool's bar.

A pool can exceed 100%. The default format is
`{cursor_auto_pct}·{cursor_api_pct}%` and uses the worse pool's severity color.
That format string stays the two pools. The Omarchy chip adds the grant's
used percent after On-Demand, and the panel meters it the same way: remaining
dollars beside a bar of how much of the grant is spent. The row is titled
Credits, the spending card's own title. A grant Cursor names as a product
credit ("Cursor Grok 4.6 Credit", "Cloud Agent Credits") keeps that title.

The cycle length comes from `billingCycleStart` and `billingCycleEnd` and is
never assumed to be a month. When the API omits the start (older responses, and
caches written before it was stored), `{cursor_elapsed}` and its aliases are
empty, the pace placeholders are neutral and the tooltip draws no pace glyph.
An unlimited plan has no cap to pace, so every one of them is empty.

Cursor's dashboard also reports overage and per-member team spend; ai-usagebar
does not. Team payloads without `individualUsage.plan` fall back to the
dashboard's display messages and add `(team)` to the inferred plan. This path
has not been verified against a live team account.

## Kiro CLI

`{kiro_plan}`, `{kiro_pct}`, `{kiro_used}`, `{kiro_limit}`, `{kiro_reset}`

These describe the current credit cycle returned by
`AmazonCodeWhispererService.GetUsageLimits`, the same call used by kiro-cli's
`/usage` command. Raw credit counts keep two decimal places only when needed.
The default format is `{kiro_pct}%`; `{session_pct}` and `{weekly_pct}` alias
the same pool, and `{plan}` aliases the subscription title.

Kiro access tokens expire after roughly an hour. ai-usagebar refreshes AWS
Builder ID and IAM Identity Center sessions through the documented AWS SSO OIDC
`CreateToken` API, and Google or GitHub social logins through Kiro's desktop
auth `/refreshToken` endpoint, storing refreshed or rotated credentials in an
atomic, account-scoped `kiro/oauth.json` sidecar (mode `0600` on Unix).
kiro-cli's database is opened read-only and is never modified.

## Nous Research

`{nous_plan}`, `{nous_pct}`, `{nous_renewal}`, `{nous_credits_remaining}`,
`{nous_monthly_credits}`, `{nous_purchased_credits_remaining}`,
`{nous_top_up_credits_remaining}`, `{nous_total_usable_credits}`,
`{nous_rollover_credits}`, `{nous_balance}`, `{balance}`

These describe the Portal account the OAuth login reads. `{nous_pct}` is the
consumed share of the account's usage, a whole number held to 0..=100, and
which figure that is depends on the plan the Portal reports:

- **Plans with rolling limits** (the Portal's `usage_window`: today, this week,
  this month, and large models for the month) report consumption per window and
  leave the credit balances at zero. `{nous_pct}` is then the all-model window
  (`day`, `week`, or `month`) closest to its limit — the one that is actually
  blocking — and not the broadest window; model-subset caps such as `Large
  models (monthly)` (`top_tier`) render as their own row without driving the
  account-wide headline. The TUI panel, the Omarchy panel and the tooltip list
  every window separately with its own figure and countdown. `{nous_renewal}`
  counts down to that same headline window's reset, so the two halves of
  `{nous_pct}% · {nous_renewal}` describe one window.
- **Plans with a credit allocation** report no usage windows, and `{nous_pct}`
  is the consumed share of the monthly subscription-credit pool, computed from
  the subscription credits alone, never from top-up credits; it is `—` when the
  Portal omits the monthly allocation or the subscription credits remaining.
  `{nous_renewal}` then counts down to the end of the current period.

`{nous_renewal}` is `—` when neither a window reset nor a period end is stated.
The tooltip's `Renews` line always counts down to the subscription period,
whichever model the plan uses. The credit placeholders are plain
numbers without a currency symbol: whole credits print without decimals,
fractions keep up to six decimal places with trailing zeros trimmed, and a
value the Portal does not report is `—`. `{nous_top_up_credits_remaining}`
aliases `{nous_purchased_credits_remaining}`. `{nous_balance}` and its alias
`{balance}` report total usable credits formatted as USD (e.g. `$44.84`).

The default format is `{nous_pct}% · {nous_renewal}`; with no `format`
configured and no percentage available, the bar shows the renewal countdown
alone. The generic `{session_pct}` and `{weekly_pct}` alias `{nous_pct}`,
`{session_reset}` and `{weekly_reset}` alias `{nous_renewal}`, and `{plan}`
aliases `{nous_plan}` — so on a plan with rolling limits they carry the
headline window rather than a session or a week specifically. There are no
elapsed or pace placeholders.

## Command Code

`{cc_plan}`, `{cc_session_pct}`, `{cc_session_reset}`, `{cc_session_used}`,
`{cc_session_cap}`, `{cc_weekly_pct}`, `{cc_weekly_reset}`,
`{cc_weekly_used}`, `{cc_weekly_cap}`, `{cc_monthly_pct}`,
`{cc_monthly_reset}`, `{cc_monthly_used}`, `{cc_monthly_cap}`,
`{cc_credits}`, `{cc_credits_pool}`, `{cc_credits_spent}`,
`{cc_credits_reset}`

The rolling windows are priced in dollars, so the `*_used` and `*_cap`
placeholders expand to money rather than counts. The monthly family describes
the plan's credit allowance as a window: `{cc_monthly_used}` and
`{cc_credits_spent}` reflect only the plan's monthly pool. `{cc_credits}`
sums the spendable monthly, purchased, and free credits. An unknown plan or
missing monthly balance leaves the monthly spend and window at `—`.
The window resets at the subscription's billing period end, which is also
shown separately as `{cc_credits_reset}` when available.
`{session_pct}` and `{weekly_pct}` alias the 5-hour and weekly windows.


## Devin CLI

`{devin_daily_pct}`, `{devin_daily_reset}`, `{devin_daily_elapsed}`,
`{devin_daily_pace}`, `{devin_daily_pace_indicator}` and the corresponding
`devin_weekly_*` placeholders describe consumed daily and weekly quota. The
official CLI reports remaining percentages; ai-usagebar inverts them so higher
values consistently mean more quota used. `{weekly_pct}` and
`{weekly_reset}` alias the Devin weekly window. There is no 5-hour session, so
`{session_pct}` and its related placeholders remain empty. The optional
`{devin_overage_balance}` display uses the tested account's six-decimal USD
interpretation; its currency contract is not verified for all accounts.

## Droid (Factory)

`{droid_headline_pct}` is the busiest active Standard window — the figure the
`droid` CLI's `/limits` leads with. `{droid_session_*}`, `{droid_weekly_*}` and
`{droid_monthly_*}` describe the Standard 5-hour, weekly and monthly windows;
`{droid_core_session_*}`, `{droid_core_weekly_*}` and `{droid_core_monthly_*}`
the Droid Core bucket. Every family also has `_reset`, `_elapsed`, `_pace` and
`_pace_indicator` forms. A window the account has not started keeps its
percentage with an empty reset; an absent one expands to empty strings.
`{droid_extra_balance}` is `extraUsageBalanceCents` in dollars.
`{session_pct}`/`{session_reset}`/`{session_elapsed}` and the `weekly_*`
aliases map to the Standard 5-hour and weekly windows.

## Ollama Cloud

`{oll_session_pct}`, `{oll_session_reset}`, `{oll_session_pace}`,
`{oll_weekly_pct}`, `{oll_weekly_reset}`, `{oll_weekly_pace}`,
`{oll_monthly_pct}`, `{oll_monthly_reset}`, `{oll_monthly_pace}`,
`{oll_plan}`, `{oll_cost}`, `{oll_balance}`, `{oll_allowance}`, `{oll_purchased}`

The documented `/api/balance` endpoint automatically selects credit-based
monthly plans or legacy session/weekly plans. Credit plans default to
`{oll_balance} / {oll_allowance}` (remaining / included allowance, e.g.
`$45.00 / $60.00`); `{oll_purchased}` is the separate purchased credit balance.
These money placeholders include `$` and two decimal places and are empty
for legacy quota snapshots. `{oll_monthly_pct}` is the included allowance's
used percentage, excluding purchased credits; a zero allowance has no
percentage window. The monthly reset and pacing use the API's billing period.

Legacy plans keep `{oll_session_pct}% · {oll_weekly_pct}%w` as the default.
Their remaining percentages are converted to used percentages, with resets
preserved. All percentage placeholders are whole numbers clamped to 0..=100.
An absent window is empty, not a fabricated `0`; `{session_pct}` and
`{weekly_pct}` alias only the actual session and weekly windows.

`{oll_plan}` remains the config-supplied label. Historical `/api/usage` quota
caches remain readable, including monthly-only windows, activity cost, and
missing resets (`—`). The current usage-history response is not quota data
and is rejected. Live balance snapshots have no activity cost, so `{oll_cost}`
is `—`. See [ollama-setup.md](ollama-setup.md).

## MartLLM

`{ull_balance}` is available prepaid USD, `{ull_total}` is the full wallet
balance, and `{ull_held}` is the amount set aside for in-flight requests.
No quota percentage or reset is reported. The vendor short name is `ull`.

## Venice

`{ve_usd}`, `{ve_diem}`, and `{ve_credits}` show the three separate
balances. `{ve_access}` is `available` or `blocked`. The bar defaults to
`{ve_usd}`; the short name is `ven`. No percentage or reset is reported.

## BF16

`{bf16_balance}` is the available prepaid USD balance, and `{bf16_reserved}`
is the reserved USD balance when reported. `{bf16_tier}` is the account rate
tier, `{bf16_concurrency}` is live in-flight concurrency (`in_use/limit`), and
`{bf16_rpm}` is the requests-per-minute limit when reported. Optional fields
are empty when absent. The bar defaults to `{bf16_balance}`; the short name is
`bfa`. No percentage or reset is reported.

## OpenKodo

`{okd_5h_pct}`, `{okd_7d_pct}`, and `{okd_monthly_pct}` are the used shares of
the 5-hour window, the 7-day window, and the whole plan; each has a matching
`_reset`. The 5-hour and 7-day windows also have `_elapsed`, `_pace`, and
`_pace_indicator`, and fill the generic `{session_*}` and `{weekly_*}`
placeholders. The monthly period follows the subscription date, so it is not
paced. `{okd_plan}` is the plan name. A window the API does not report shows
`—`. The bar defaults to `{okd_5h_pct}% · {okd_5h_reset}`; the short name is
`okd`.

## Experiential Labs

`{explabs_balance}` is the prepaid USD wallet balance (negative when
overdrawn). `{explabs_pct}` and `{explabs_reset}` describe the reported
daily allowance and are empty when unavailable. The default bar shows its
percentage when available, otherwise the wallet balance. The vendor short
name is `xpl`.

## Fireworks

`{fw_monthly_cost}` is the rated USD cost month-to-date (UTC). There is no
balance, quota percentage, or reset. The vendor short name is `fwk`.

## Lyceum

`{lyceum_balance}`, `{lyceum_used}`, and `{lyceum_remaining}` are the USD
balance values returned by Lyceum, formatted with `$` and two decimal places.
Lyceum reports no quota percentage or reset, so the shared session/weekly
percentage placeholders are empty and reset placeholders are neutral.

## Cline

`{cline_5h_pct}`, `{cline_5h_reset}`, `{cline_7d_pct}`, `{cline_7d_reset}`,
`{cline_30d_pct}`, and `{cline_30d_reset}` carry the three ClinePass limits as
the percentage Cline reports and each open window's reset; `{cline_plan}` is
the plan name and `{cline_period_end}` the billing period's end. A limit the
account does not report leaves its placeholders empty rather than guessing a
figure.
