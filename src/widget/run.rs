//! The always-exits-0 orchestrator. Dispatches on `--vendor`, fetches a
//! snapshot, renders the right output mode, and prints. Catches every error
//! into a fallback `⚠` JSON / pretty line so Waybar never hides the module.

use std::io::Write;
use std::time::Duration;

use chrono::Utc;
use reqwest::Client;

use crate::anthropic::{self, creds::CredsTarget, fetch::FetchOutcome};
use crate::anthropic_api;
use crate::antigravity;
use crate::cache::{Cache, DEFAULT_TTL};
use crate::config::Config;
use crate::copilot;
use crate::cursor;
use crate::deepinfra;
use crate::deeprelay;
use crate::deepseek;
use crate::error::{AppError, Result};
use crate::explabs;
use crate::fireworks;
use crate::grok;
use crate::grokbot;
use crate::kilo;
use crate::kimi;
use crate::kiro;
use crate::lyceum;
use crate::martllm;
use crate::minimax;
use crate::mistral;
use crate::modelstudio;
use crate::moonshot;
use crate::novita;
use crate::ollama;
use crate::openai;
use crate::openrouter;
use crate::orcarouter;
use crate::outcome::fetch_api_keyed;
use crate::pango::escape;
use crate::supergrok;
use crate::synthetic;
use crate::theme::Theme;
use crate::vendor::{HTTP_CLIENT_TIMEOUT, RenderOpts, VendorId, VendorOutcome};
use crate::waybar::WaybarOutput;
use crate::widget::cli::{Cli, Vendor};
use crate::widget::pretty::print_pretty;
use crate::widget::render::{RenderInput, default_format, render_anthropic};
use crate::zai;

/// Entry point — runs to completion and ALWAYS returns Ok with exit code 0
/// in the caller. Mirrors claudebar's `die()` invariant.
pub async fn run(cli: Cli) -> i32 {
    // Scroll-cycle short-circuit: don't render, just bump state + signal waybar.
    if cli.cycle_next || cli.cycle_prev {
        return run_cycle(&cli).await;
    }
    if let Some(secs) = cli.watch {
        return run_watch(cli, secs).await;
    }
    run_once(&cli, &mut std::io::stdout()).await;
    0
}

/// Cycle to the next/prev enabled vendor and signal waybar to refresh.
/// Always exits 0 — Waybar swallows non-zero exits anyway.
async fn run_cycle(cli: &Cli) -> i32 {
    // Cycling against the *default* vendor set because the config failed to
    // parse would persist a selection the user never made. Do nothing instead;
    // the next render surfaces the config error through the `⚠` fallback.
    let Ok(config) = Config::load() else {
        return 0;
    };
    let enabled = config.enabled_vendors();
    if enabled.is_empty() {
        return 0;
    }
    // Starting point: current persisted vendor, else config.primary, else
    // anthropic. resolved_vendor() encodes that precedence, minus the
    // `cli.vendor` override (cycle commands ignore --vendor on purpose).
    let start = match config.ui.primary {
        Some(id) if enabled.contains(&id) => id,
        _ => enabled[0],
    };
    let delta = if cli.cycle_next { 1 } else { -1 };
    // Signalling after a *failed* persist told Waybar to re-render a selection
    // that was never written, so the bar redrew the same vendor and the scroll
    // looked like it had been swallowed. Only announce a change that happened.
    if crate::active::cycle(&enabled, start, delta).is_err() {
        return 0;
    }

    // Refresh the bar immediately. The Waybar module's `signal: 13` setting
    // means SIGRTMIN+13 re-runs the exec. SIGRTMIN is libc-dependent; the
    // shell-safe value on Linux glibc is signal 47 (= SIGRTMIN(34)+13).
    crate::waybar::request_refresh();
    0
}

/// `--watch` repaints in place, which only makes sense on a terminal. Piped or
/// redirected, the escape sequence is just garbage in the captured output.
/// Split out from the loop so the decision is testable without a real TTY.
fn should_clear_screen(stdout_is_tty: bool) -> bool {
    stdout_is_tty
}

async fn run_watch(cli: Cli, secs: u64) -> i32 {
    let interval = Duration::from_secs(secs.max(1));
    let clear = {
        use std::io::IsTerminal;
        should_clear_screen(std::io::stdout().is_terminal())
    };
    loop {
        if clear {
            // Clear screen + home cursor.
            print!("\x1b[2J\x1b[H");
        }
        let _ = std::io::stdout().flush();
        run_once(&cli, &mut std::io::stdout()).await;
        println!();
        eprintln!("(re-rendering every {secs}s — press Ctrl-C to exit)");
        tokio::select! {
            _ = tokio::time::sleep(interval) => continue,
            _ = tokio::signal::ctrl_c() => return 0,
        }
    }
}

async fn run_once(cli: &Cli, out: &mut impl Write) {
    let output = match build_output(cli).await {
        Ok(o) => o,
        Err(e) => fallback(&e, cli),
    };

    if cli.output_json() {
        let _ = out.write_all(output.to_json_line().as_bytes());
    } else {
        let _ = print_pretty(out, &output);
    }
    let _ = out.flush();
}

async fn build_output(cli: &Cli) -> Result<WaybarOutput> {
    // A broken config is reported through the `⚠` fallback (still exit 0)
    // rather than silently reverting to the default vendor set — otherwise a
    // typo'd section shows another account's usage with no diagnostic.
    let config = crate::config::RuntimeConfig::load()?;
    let vendor = cli.resolved_vendor(&config);
    validate_vendor_options(cli, vendor)?;
    if !dispatch_is_eligible(cli, &config, vendor) {
        return Err(AppError::Other(format!(
            "vendor {:?} is disabled in {}",
            vendor,
            crate::config::config_path_hint()
        )));
    }
    match vendor {
        Vendor::Anthropic => anthropic_output(cli, &config).await,
        Vendor::AnthropicApi => anthropic_api_output(cli, &config).await,
        Vendor::Openrouter => openrouter_output(cli, &config).await,
        Vendor::Openai => openai_output(cli, &config).await,
        Vendor::Copilot => copilot_output(cli, &config).await,
        Vendor::Zai => zai_output(cli, &config).await,
        Vendor::Deepseek => deepseek_output(cli, &config).await,
        Vendor::Deepinfra => deepinfra_output(cli, &config).await,
        Vendor::Kimi => kimi_output(cli, &config).await,
        Vendor::Kilo => kilo_output(cli, &config).await,
        Vendor::Novita => novita_output(cli, &config).await,
        Vendor::Synthetic => synthetic_output(cli, &config).await,
        Vendor::Moonshot => moonshot_output(cli, &config).await,
        Vendor::Grok => grok_output(cli, &config).await,
        Vendor::Supergrok => supergrok_output(cli, &config).await,
        Vendor::Grokbot => grokbot_output(cli, &config).await,
        Vendor::Antigravity => antigravity_output(cli, &config).await,
        Vendor::Cursor => cursor_output(cli, &config).await,
        Vendor::Minimax => minimax_output(cli, &config).await,
        Vendor::Kiro => kiro_output(cli, &config).await,
        Vendor::NousResearch => nous_output(cli).await,
        Vendor::OpenCodeGo => opencode_go_output(cli, &config).await,
        Vendor::CommandCode => commandcode_output(cli, &config).await,
        Vendor::Ollama => ollama_output(cli, &config).await,
        Vendor::OrcaRouter => orcarouter_output(cli, &config).await,
        Vendor::Lyceum => lyceum_output(cli, &config).await,
        Vendor::ExperientialLabs => explabs_output(cli, &config).await,
        Vendor::MartLlm => martllm_output(cli, &config).await,
        Vendor::Venice => venice_output(cli, &config).await,
        Vendor::Bf16 => bf16_output(cli, &config).await,
        Vendor::Nodecode => nodecode_output(cli, &config).await,
        Vendor::OpenKodo => openkodo_output(cli, &config).await,
        Vendor::Fireworks => fireworks_output(cli, &config).await,
        Vendor::ModelStudio => modelstudio_output(cli, &config).await,
        Vendor::Devin => devin_output(cli, &config).await,
        Vendor::Droid => droid_output(cli, &config).await,
        Vendor::MuseCode => muse_output(cli, &config).await,
        Vendor::Cline => cline_output(cli, &config).await,
        Vendor::DeepRelay => deeprelay_output(cli, &config).await,
        Vendor::Mistral => mistral_output(cli, &config).await,
    }
}

fn validate_vendor_options(cli: &Cli, vendor: Vendor) -> Result<()> {
    if cli.account.is_some()
        && !matches!(
            vendor,
            Vendor::Anthropic | Vendor::Openai | Vendor::Copilot | Vendor::Devin
        )
        && !Config::API_KEY_ACCOUNT_VENDORS.contains(&vendor.to_id())
    {
        let api_key_vendors = Config::API_KEY_ACCOUNT_VENDORS
            .iter()
            .map(|vendor| vendor.display_name())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(AppError::Other(format!(
            "--account is supported only for Claude, Codex (OpenAI), GitHub Copilot, Devin, \
                 and the API-key vendors with a [[<vendor>.accounts]] array: {api_key_vendors}"
        )));
    }
    if cli.desktop && vendor != Vendor::Anthropic {
        return Err(AppError::Other(
            "--desktop is supported only for Claude accounts".into(),
        ));
    }
    Ok(())
}

/// Config and persisted selections may only dispatch enabled vendors. An
/// explicit `--vendor` is an intentional CLI opt-in, including for vendors
/// that default to disabled (such as Kimi).
fn dispatch_is_eligible(cli: &Cli, config: &Config, vendor: Vendor) -> bool {
    cli.has_explicit_vendor() || config.is_enabled(vendor.to_id())
}

/// Nous Research authenticates with the independent OAuth credential store.
async fn nous_output(cli: &Cli) -> Result<WaybarOutput> {
    let store = crate::nous::credentials::CredentialStore::default();
    let endpoints = crate::nous::fetch::Endpoints::default();
    nous_output_with(cli, &store, &endpoints).await
}

async fn nous_output_with(
    cli: &Cli,
    store: &crate::nous::credentials::CredentialStore,
    endpoints: &crate::nous::fetch::Endpoints,
) -> Result<WaybarOutput> {
    let account = match fetch_nous_account(store, endpoints).await {
        Ok(account) => account,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    let snapshot = account.clone();
    // Nous keeps no cache of its own, so every read is a live one.
    let outcome =
        crate::outcome::Outcome::fresh(crate::usage::VendorSnapshot::NousResearch(account));
    let theme = theme_from_cli(cli);
    Ok(crate::nous::vendor::render(
        &outcome,
        &snapshot,
        &theme,
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn fetch_nous_account(
    store: &crate::nous::credentials::CredentialStore,
    endpoints: &crate::nous::fetch::Endpoints,
) -> Result<crate::nous::AccountSnapshot> {
    let client = http_client()?;
    let account =
        crate::nous::fetch::fetch_account_with_refresh(&client, store, endpoints, Utc::now())
            .await?;
    Ok(account)
}

async fn opencode_go_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let api_key = crate::opencode_go::creds::resolve_key(
        &config.opencode_go.api_key_env,
        config.opencode_go.api_key.as_deref(),
        config.opencode_go.auth_paths.as_deref(),
    )?;
    let client = http_client()?;
    let cache = vendor_cache(cli, "opencode-go")?.redacting(&api_key);
    let endpoints = crate::opencode_go::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async {
            crate::opencode_go::fetch::fetch_snapshot(
                &client,
                &api_key,
                &cache,
                &endpoints,
                DEFAULT_TTL,
            )
            .await
        },
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    Ok(crate::opencode_go::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

/// Cline reuses the credential the Cline CLI maintains; see
/// [`crate::cline::creds`] for why this never refreshes it.
async fn cline_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let credential = crate::cline::creds::resolve(
        config.cline.auth_paths.as_deref(),
        &config.cline.api_key_env,
        config.cline.api_key.as_deref(),
    )?;
    let client = http_client()?;
    let cache = vendor_cache(cli, "cline")?;
    let endpoints = crate::cline::fetch::Endpoints::default();
    let outcome = match crate::cline::fetch::fetch_snapshot(
        &client,
        &credential,
        &cache,
        &endpoints,
        DEFAULT_TTL,
        Utc::now(),
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    Ok(crate::cline::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

/// Command Code has no API key of its own: it reuses the OAuth credential a
/// local agent harness already holds, so there is nothing to resolve from
/// config beyond an optional override of where to look.
async fn commandcode_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let credential = crate::commandcode::creds::resolve(config.commandcode.auth_paths.as_deref())?;
    let client = http_client()?;
    let cache = vendor_cache(cli, "commandcode")?;
    let endpoints = crate::commandcode::fetch::Endpoints::default();
    let outcome = match crate::commandcode::fetch::fetch_snapshot(
        &client,
        &credential.token,
        &cache,
        &endpoints,
        DEFAULT_TTL,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    Ok(crate::commandcode::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

/// Ollama Cloud: Bearer key against `ollama.com/api/balance`. The local
/// `ollama` daemon at 127.0.0.1:11434 has no quota route and is never
/// contacted; the Ed25519 key the CLI keeps in `~/.ollama/id_ed25519` is a
/// registry credential, not a quota one, and is never read.
async fn ollama_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let api_key = crate::config::resolve_api_key(
        "Ollama",
        &config.ollama.api_key_env,
        config.ollama.api_key.as_deref(),
    )?;
    let client = http_client()?;
    let cache = vendor_cache(cli, "ollama")?.redacting(&api_key);
    let endpoints = ollama::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async {
            ollama::fetch_snapshot(
                &client,
                &api_key,
                &config.ollama.plan,
                &cache,
                &endpoints,
                DEFAULT_TTL,
            )
            .await
        },
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    Ok(ollama::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

/// OrcaRouter: Bearer key against the one-api compatible dashboard billing
/// endpoints — spend in US cents, total credit limit, key expiry.
async fn orcarouter_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::OrcaRouter)?;
    let client = http_client()?;
    let endpoints = orcarouter::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async {
            orcarouter::fetch_snapshot(&client, &api_key, &cache, &endpoints, DEFAULT_TTL).await
        },
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    Ok(orcarouter::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

/// Antigravity authenticates through whichever local product is running (the
/// 2.0 app, the `agy` CLI, or the IDE) — there is no API key to resolve. With
/// none running, the CLI can provide quota. When those paths fail without an
/// auth rejection, a single live `agy` status-line snapshot can supply the
/// widget. Direct Google OAuth is opt-in.
async fn antigravity_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let client = http_client()?;
    let cache = vendor_cache(cli, "antigravity")?;
    let oauth = antigravity::cloud::OauthClient::from_config(
        config.antigravity.oauth_client_id.as_deref(),
        config.antigravity.oauth_client_secret.as_deref(),
    );
    let now = chrono::Utc::now();
    let outcome = match antigravity::fetch::fetch_snapshot_with_policy(
        &client,
        &cache,
        DEFAULT_TTL,
        oauth.as_ref(),
        config.antigravity.agy_binary.as_deref(),
        config.antigravity.ide_language_server,
        config.antigravity.oauth_fallback,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => {
            let accounts = antigravity::statusline::active_accounts().unwrap_or_default();
            match antigravity::fetch::statusline_fallback_outcome(&e, &accounts, &config.ui, now) {
                Some(o) => o,
                None => return Err(e),
            }
        }
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(antigravity::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        now,
    ))
}

/// Cursor authenticates via a session token the Cursor IDE already wrote to
/// its local `state.vscdb` — no API key to resolve, but (unlike Antigravity)
/// a real on-disk path that can be overridden, mirroring OpenAI's
/// `codex_auth_path`.
async fn cursor_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let client = http_client()?;
    let cache = vendor_cache(cli, "cursor")?;
    let db_path = match config.cursor.db_path.as_deref() {
        Some(p) => p.to_path_buf(),
        None => cursor::db::default_db_path()?,
    };
    let agent_auth_path = match config.cursor.agent_auth_path.as_deref() {
        Some(p) => p.to_path_buf(),
        None => cursor::db::default_agent_auth_path()?,
    };
    let endpoints = cursor::fetch::Endpoints::default();
    let outcome = match cursor::fetch_snapshot(
        &client,
        &db_path,
        &agent_auth_path,
        &cache,
        &endpoints,
        DEFAULT_TTL,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(cursor::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

/// Kiro CLI authenticates via the AWS SSO OIDC or social-login session kiro-cli
/// already wrote to its own local `data.sqlite3` — no API key to resolve, but
/// (like Cursor) a real on-disk path that can be overridden.
async fn kiro_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let client = http_client()?;
    let cache = vendor_cache(cli, "kiro")?;
    let db_path = match config.kiro.db_path.as_deref() {
        Some(p) => p.to_path_buf(),
        None => kiro::db::default_db_path()?,
    };
    let outcome = match kiro::fetch_snapshot(&client, &db_path, &cache, DEFAULT_TTL).await {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(kiro::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn grok_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (key, cache) = api_key_target(cli, config, VendorId::Grok)?;
    let client = http_client()?;
    let endpoints = grok::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async {
            grok::fetch_snapshot(
                &client,
                &key,
                &cache,
                &endpoints,
                DEFAULT_TTL,
                config.grok.team_id.as_deref(),
            )
            .await
        },
        &key,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(grok::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

/// SuperGrok reads billing over the Grok CLI's `/usage` HTTPS endpoint (or, as a
/// fallback, its ACP process). The login's `key` is used only inside one
/// outgoing Authorization header — never cached, refreshed, or written back.
async fn supergrok_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let cache = vendor_cache(cli, "supergrok")?;
    let scope_paths = supergrok::scope::ScopePaths::with_overrides(
        config.supergrok.auth_path.as_deref(),
        config.supergrok.config_path.as_deref(),
    )?;
    let outcome = match supergrok::fetch_snapshot(
        &config.supergrok.grok_binary,
        &scope_paths,
        &cache,
        DEFAULT_TTL,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(supergrok::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn moonshot_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Moonshot)?;
    let client = http_client()?;
    let (endpoints, currency) = moonshot::fetch::Endpoints::for_region(&config.moonshot.region);
    let outcome = match fetch_api_keyed(
        async {
            moonshot::fetch_snapshot(&client, &api_key, &cache, &endpoints, DEFAULT_TTL, currency)
                .await
        },
        &api_key,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(moonshot::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn minimax_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Minimax)?;
    let client = http_client()?;
    let endpoints = minimax::fetch::Endpoints::for_region(&config.minimax.region);
    let outcome = match fetch_api_keyed(
        async { minimax::fetch_snapshot(&client, &api_key, &cache, &endpoints, DEFAULT_TTL).await },
        &api_key,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(minimax::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn novita_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Novita)?;
    let client = http_client()?;
    let endpoints = novita::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async { novita::fetch_snapshot(&client, &api_key, &cache, &endpoints, DEFAULT_TTL).await },
        &api_key,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(novita::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn synthetic_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Synthetic)?;
    let client = http_client()?;
    let endpoints = synthetic::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async {
            synthetic::fetch_snapshot(
                &client,
                &api_key,
                &cache,
                &endpoints,
                DEFAULT_TTL,
                config.synthetic.plan_tier.as_deref(),
            )
            .await
        },
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    Ok(synthetic::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn deeprelay_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::DeepRelay)?;
    let client = http_client()?;
    let endpoints = deeprelay::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async {
            deeprelay::fetch_snapshot(&client, &api_key, &cache, &endpoints, DEFAULT_TTL).await
        },
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    Ok(deeprelay::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn mistral_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Mistral)?;
    let client = http_client()?;
    let endpoints = mistral::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async { mistral::fetch_snapshot(&client, &api_key, &cache, &endpoints, DEFAULT_TTL).await },
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    Ok(mistral::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn lyceum_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Lyceum)?;
    let client = http_client()?;
    let outcome = match fetch_api_keyed(
        async { lyceum::fetch::fetch_snapshot(&client, &api_key, &cache, DEFAULT_TTL).await },
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: crate::vendor::VendorOutcome = outcome.into();
    Ok(lyceum::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn explabs_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::ExperientialLabs)?;
    let client = http_client()?;
    let outcome = match fetch_api_keyed(
        explabs::fetch_snapshot(&client, &api_key, &cache, DEFAULT_TTL),
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    Ok(explabs::render(
        &outcome,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn martllm_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::MartLlm)?;
    let client = http_client()?;
    let outcome = match fetch_api_keyed(
        martllm::fetch_snapshot(&client, &api_key, &cache, DEFAULT_TTL),
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    Ok(martllm::render(
        &outcome,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn venice_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Venice)?;
    let client = http_client()?;
    let outcome = match fetch_api_keyed(
        crate::venice::fetch_snapshot(&client, &api_key, &cache, DEFAULT_TTL),
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    Ok(crate::venice::vendor::render(
        &outcome,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn bf16_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Bf16)?;
    let client = http_client()?;
    let outcome = match fetch_api_keyed(
        crate::bf16::fetch_snapshot(&client, &api_key, &cache, DEFAULT_TTL),
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    Ok(crate::bf16::vendor::render(
        &outcome,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn nodecode_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Nodecode)?;
    let client = http_client()?;
    let outcome = match fetch_api_keyed(
        crate::nodecode::fetch_snapshot(&client, &api_key, &cache, DEFAULT_TTL),
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    Ok(crate::nodecode::vendor::render(
        &outcome,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn openkodo_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::OpenKodo)?;
    let client = http_client()?;
    let outcome = match fetch_api_keyed(
        crate::openkodo::fetch_snapshot(&client, &api_key, &cache, DEFAULT_TTL),
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    Ok(crate::openkodo::vendor::render(
        &outcome,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn fireworks_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (key, cache) = api_key_target(cli, config, VendorId::Fireworks)?;
    let account = config.fireworks.account_id.as_deref().unwrap_or_default();
    let client = http_client()?;
    let outcome = match fetch_api_keyed(
        fireworks::fetch_snapshot(&client, &key, account, &cache, DEFAULT_TTL),
        &key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    Ok(fireworks::render(
        &outcome,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn kilo_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Kilo)?;
    let client = http_client()?;
    let endpoints = kilo::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async {
            kilo::fetch_snapshot(
                &client,
                &api_key,
                &cache,
                &endpoints,
                DEFAULT_TTL,
                config.kilo.organization_id.as_deref(),
            )
            .await
        },
        &api_key,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(kilo::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn anthropic_api_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (key, cache) = api_key_target(cli, config, VendorId::AnthropicApi)?;
    let client = http_client()?;
    let endpoints = anthropic_api::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async {
            anthropic_api::fetch_snapshot(
                &client,
                &key,
                &cache,
                &endpoints,
                DEFAULT_TTL,
                config.anthropic_api_monthly_limit(cli.account.as_deref()),
            )
            .await
        },
        &key,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(anthropic_api::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

/// The cache for the Codex login `--account` names, kept to one identity the
/// way [`api_key_target`] does for a key. The default login keeps the historical
/// vendor-root cache; each named account is isolated below `openai/<label>`, so
/// two ChatGPT subscriptions never serve each other's usage from a warm cache.
///
/// The login's path is resolved inside the fetch, under its lock, because
/// `account switch --codex` can move it between two looks.
/// Each named Copilot account gets its own cache subdir, so a label switch
/// never serves the previous account's figures. The payload already carries a
/// token-hash marker, so a stale cache is refused rather than misattributed;
/// the subdir keeps both accounts warm instead of one evicting the other.
fn copilot_cache(cli: &Cli) -> Result<Cache> {
    Ok(match (cli.cache_dir.as_deref(), cli.account.as_deref()) {
        (Some(root), Some(label)) => Cache::at(root.join("copilot").join(label)),
        (Some(root), None) => Cache::at(root.join("copilot")),
        (None, Some(label)) => Cache::for_vendor_account("copilot", label)?,
        (None, None) => Cache::for_vendor("copilot")?,
    })
}

fn openai_cache(cli: &Cli) -> Result<Cache> {
    Ok(match (cli.cache_dir.as_deref(), cli.account.as_deref()) {
        (Some(root), Some(label)) => Cache::at(root.join("openai").join(label)),
        (Some(root), None) => Cache::at(root.join("openai")),
        (None, Some(label)) => Cache::for_vendor_account("openai", label)?,
        (None, None) => Cache::for_vendor("openai")?,
    })
}

async fn openai_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let client = http_client()?;
    let label = cli.account.as_deref();
    let route = || config.openai.fetch_auth_path(label);
    let cache = openai_cache(cli)?;
    let endpoints = openai::fetch::Endpoints::default();
    let outcome = match openai::fetch_snapshot_routed(
        &client,
        route,
        &cache,
        &endpoints,
        DEFAULT_TTL,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(openai::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn copilot_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let label = cli.account.as_deref();
    let token = config.copilot.resolve_token_async(label).await?;
    let client = http_client()?;
    let cache = copilot_cache(cli)?;
    let endpoints = copilot::fetch::Endpoints::default();
    let outcome =
        match copilot::fetch_snapshot(&client, &token, &cache, &endpoints, DEFAULT_TTL).await {
            Ok(outcome) => outcome,
            Err(error) if error.is_transient() => {
                return Ok(WaybarOutput::loading(cli.icon.as_deref()));
            }
            Err(error) => return Err(error),
        };
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    Ok(copilot::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

async fn zai_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    zai_output_with(cli, config, &zai::fetch::Endpoints::default()).await
}

/// [`zai_output`] with the endpoints redirected — the seam a hermetic test
/// points at a mock server, the way `nous_output_with` does.
async fn zai_output_with(
    cli: &Cli,
    config: &Config,
    endpoints: &zai::fetch::Endpoints,
) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Zai)?;
    let client = http_client()?;
    let outcome = match fetch_api_keyed(
        async {
            zai::fetch_snapshot(
                &client,
                &api_key,
                &cache,
                endpoints,
                DEFAULT_TTL,
                config.zai.plan_tier.as_deref(),
            )
            .await
        },
        &api_key,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(zai::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn openrouter_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Openrouter)?;
    let management_key = config.openrouter_management_key(cli.account.as_deref());
    let client = http_client()?;
    let endpoints = openrouter::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async {
            openrouter::fetch_snapshot(
                &client,
                &api_key,
                management_key.as_deref(),
                &cache,
                &endpoints,
                DEFAULT_TTL,
            )
            .await
        },
        &api_key,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);

    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(openrouter::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

/// Resolve an OpenRouter key and its cache as one identity. The unnamed key
/// keeps the historical vendor-root cache; each named key is isolated below
/// `openrouter/<label>` so fresh data can never cross accounts.
/// Key and cache for an API-key vendor, honoring `--account` and
/// `--cache-dir`: a named account reads its own `[[<vendor>.accounts]]` key and
/// caches under `<slug>/<label>`; the default key keeps the vendor-root cache.
fn api_key_target(cli: &Cli, config: &Config, vendor: VendorId) -> Result<(String, Cache)> {
    let label = cli.account.as_deref();
    let api_key = config.resolve_account_api_key_for(vendor, label)?;
    let slug = vendor.slug();
    let cache = match (cli.cache_dir.as_deref(), label) {
        (Some(root), Some(label)) => Cache::at(root.join(slug).join(label)),
        (Some(root), None) => Cache::at(root.join(slug)),
        (None, Some(label)) => Cache::for_vendor_account(slug, label)?,
        (None, None) => Cache::for_vendor(slug)?,
    }
    // The fetch goes out with this key and a provider's answer can quote it
    // back: the cache redacts it at the first point of writing, so the key
    // never reaches `.last_error` or the payload a successful answer writes.
    .redacting(&api_key);
    Ok((api_key, cache))
}

async fn deepseek_output(cli: &Cli, config: &crate::config::RuntimeConfig) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Deepseek)?;
    let client = http_client()?;
    let endpoints = deepseek::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async {
            deepseek::fetch::fetch_configured_snapshot(
                &client,
                &api_key,
                &cache,
                &endpoints,
                DEFAULT_TTL,
                config.preferences.deepseek_currency,
            )
            .await
        },
        &api_key,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(deepseek::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn deepinfra_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (api_key, cache) = api_key_target(cli, config, VendorId::Deepinfra)?;
    let client = http_client()?;
    let endpoints = deepinfra::fetch::Endpoints::default();
    let outcome = match fetch_api_keyed(
        async {
            deepinfra::fetch::fetch_snapshot(&client, &api_key, &cache, &endpoints, DEFAULT_TTL)
                .await
        },
        &api_key,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };

    let theme = theme_from_cli(cli);
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(deepinfra::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn kimi_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let (auth, endpoints) = kimi::resolve_auth(&config.kimi)?;
    // The API key is the value the user entered and the only one a provider
    // answer could echo back. The Kimi Code CLI's OAuth token is not exposed
    // by `Auth` — `bearer_token` resolves it at fetch time and refreshes
    // rotate it — so that variant carries an empty (no-op) secret.
    let secret = match &auth {
        kimi::fetch::Auth::ApiKey(key) => key.clone(),
        kimi::fetch::Auth::KimiCode(_) => String::new(),
    };
    let client = http_client()?;
    let cache = vendor_cache(cli, "kimi")?.redacting(&secret);
    let outcome = match fetch_api_keyed(
        async {
            kimi::fetch::fetch_snapshot_with_auth(&client, &auth, &cache, &endpoints, DEFAULT_TTL)
                .await
        },
        &secret,
    )
    .await
    {
        Ok(o) => o,
        Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
        Err(e) => return Err(e),
    };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(kimi::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

/// Grok Bot has no key of its own: the desktop app's session is the login, so
/// the only config input is where that file lives.
async fn grokbot_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let creds = grokbot::resolve_credentials(&config.grokbot)?;
    let client = http_client()?;
    let cache = vendor_cache(cli, "grokbot")?;
    let endpoints = grokbot::fetch::Endpoints::default();
    let outcome =
        match grokbot::fetch::fetch_snapshot_with(&client, &creds, &cache, &endpoints, DEFAULT_TTL)
            .await
        {
            Ok(o) => o,
            Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
            Err(e) => return Err(e),
        };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(grokbot::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

/// Model Studio has no key of its own: the `bl` CLI's console session is the
/// login, and its region/site pair picks the gateway.
async fn modelstudio_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let creds = modelstudio::resolve_credentials(&config.modelstudio)?;
    let client = http_client()?;
    let cache = vendor_cache(cli, "modelstudio")?;
    let endpoints = modelstudio::fetch::Endpoints::for_gateway(creds.region, creds.site);
    let outcome =
        match modelstudio::fetch_snapshot_with(&client, &creds, &cache, &endpoints, DEFAULT_TTL)
            .await
        {
            Ok(o) => o,
            Err(e) if e.is_transient() => return Ok(WaybarOutput::loading(cli.icon.as_deref())),
            Err(e) => return Err(e),
        };

    let theme = theme_from_cli(cli);
    let snap = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(modelstudio::vendor::render(
        &vendor_outcome,
        &snap,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn muse_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let cache = vendor_cache(cli, "muse-code")?;
    let outcome = match crate::muse::fetch::fetch_snapshot(&config.muse, &cache).await {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    let snap = outcome.snapshot.clone();
    let outcome: VendorOutcome = outcome.into();
    Ok(crate::muse::vendor::render(
        &outcome,
        &snap,
        &theme_from_cli(cli),
        &RenderOpts::from_cli(cli),
        Utc::now(),
    ))
}

fn devin_cache(cli: &Cli) -> Result<Cache> {
    Ok(match (cli.cache_dir.as_deref(), cli.account.as_deref()) {
        (Some(root), Some(label)) => Cache::at(root.join("devin").join(label)),
        (Some(root), None) => Cache::at(root.join("devin")),
        (None, Some(label)) => Cache::for_vendor_account("devin", label)?,
        (None, None) => Cache::for_vendor("devin")?,
    })
}

async fn devin_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let creds_path = config
        .devin
        .resolve_credentials_path(cli.account.as_deref())?;
    let mut devin_cfg = config.devin.clone();
    devin_cfg.credentials_path = Some(creds_path);
    let cache = devin_cache(cli)?;
    let outcome = match crate::devin::fetch::fetch_snapshot(&devin_cfg, &cache, DEFAULT_TTL).await {
        Ok(outcome) => outcome,
        Err(error) if error.is_transient() => {
            return Ok(WaybarOutput::loading(cli.icon.as_deref()));
        }
        Err(error) => return Err(error),
    };
    let theme = theme_from_cli(cli);
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(crate::devin::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn droid_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let cache = vendor_cache(cli, "droid")?;
    let outcome =
        match crate::droid::fetch::fetch_snapshot(&config.droid, &cache, DEFAULT_TTL).await {
            Ok(outcome) => outcome,
            Err(error) if error.is_transient() => {
                return Ok(WaybarOutput::loading(cli.icon.as_deref()));
            }
            Err(error) => return Err(error),
        };
    let theme = theme_from_cli(cli);
    let snapshot = outcome.snapshot.clone();
    let vendor_outcome: VendorOutcome = outcome.into();
    let opts = RenderOpts::from_cli(cli);
    Ok(crate::droid::vendor::render(
        &vendor_outcome,
        &snapshot,
        &theme,
        &opts,
        chrono::Utc::now(),
    ))
}

async fn anthropic_output(cli: &Cli, config: &Config) -> Result<WaybarOutput> {
    let client = http_client()?;
    let (creds_target, cache) = anthropic_target(cli, config)?;
    let endpoints = anthropic::fetch::Endpoints::default();
    let outcome =
        match anthropic::fetch_snapshot(&client, &creds_target, &cache, &endpoints, DEFAULT_TTL)
            .await
        {
            Ok(o) => o,
            Err(e) if e.is_transient() => {
                // Mirror claudebar's `loading_network` path.
                return Ok(WaybarOutput::loading(cli.icon.as_deref()));
            }
            Err(e) => return Err(e),
        };

    let theme = theme_from_cli(cli);
    let sessions = tooltip_sessions(&creds_target, &crate::context::activity::SystemProbe);

    Ok(render_with_theme(&outcome, &theme, cli, sessions.as_ref()))
}

/// The live sessions of the account this module shows, read from the same
/// target its quota was fetched from, so `--account work` reports work's
/// sessions (#356). `None` for a target with no config directory (Desktop).
fn tooltip_sessions(
    target: &CredsTarget,
    probe: &impl crate::context::activity::ProcessProbe,
) -> Option<crate::context::activity::SessionActivity> {
    target
        .config_dir()
        .map(|dir| crate::context::activity::scan_dir(&dir, probe))
}

fn render_with_theme(
    outcome: &FetchOutcome,
    theme: &Theme,
    cli: &Cli,
    claude_sessions: Option<&crate::context::activity::SessionActivity>,
) -> WaybarOutput {
    let format_owned = cli
        .format
        .clone()
        .unwrap_or_else(|| default_format(&outcome.snapshot).to_string());
    let input = RenderInput {
        outcome,
        theme,
        format: &format_owned,
        tooltip_format: cli.tooltip_format.as_deref(),
        icon: cli.icon.as_deref(),
        pace_tolerance: cli.pace_tolerance,
        format_pace_color: cli.format_pace_color,
        tooltip_pace_pts: cli.tooltip_pace_pts,
        now: Utc::now(),
        claude_sessions,
    };
    render_anthropic(&input)
}

pub(crate) fn http_client() -> Result<Client> {
    Client::builder()
        .timeout(HTTP_CLIENT_TIMEOUT)
        .redirect(crate::vendor::same_origin_redirect_policy())
        .build()
        .map_err(|e| AppError::Other(format!("http client init: {e}")))
}

fn vendor_cache(cli: &Cli, vendor: &str) -> Result<Cache> {
    match cli.cache_dir.as_deref() {
        Some(p) => Ok(Cache::at(p.join(vendor))),
        None => Cache::for_vendor(vendor),
    }
}

/// Resolve the Anthropic credentials target + cache for this run, honoring
/// `--account` (issue #14). `--cache-dir` still overrides the cache location;
/// `--account <label>` selects a configured extra account (its credentials
/// file and an `anthropic/<label>` cache subdir); with neither, the default
/// account behaves byte-identically to before.
fn anthropic_target(cli: &Cli, config: &Config) -> Result<(CredsTarget, Cache)> {
    match cli.account.as_deref() {
        // `--account <label> --desktop`: read the Claude Desktop app's own token
        // for that saved profile (the menu bar's overview path). `--cache-dir`
        // still relocates the cache for scripted/multi-monitor setups.
        Some(label) if cli.desktop => {
            let (target, default_cache) =
                crate::anthropic::desktop_creds::account_target(config, label)?;
            let cache = match cli.cache_dir.as_deref() {
                Some(p) => Cache::at(p.join("anthropic").join(label)),
                None => default_cache,
            };
            Ok((target, cache))
        }
        Some(label) => named_account_target(cli, config, label),
        None => Ok((
            anthropic_default_creds(cli, config)?,
            vendor_cache(cli, "anthropic")?,
        )),
    }
}

/// A configured extra account (`--account <label>`): its own credential slot
/// (credentials file, or its macOS Keychain item; the default slot when it is
/// the live CLI login and its own slot is empty) and an isolated
/// `anthropic/<label>` cache. `--account` conflicts with `--creds-path`, so no
/// explicit path overrides the account's slot.
fn named_account_target(cli: &Cli, config: &Config, label: &str) -> Result<(CredsTarget, Cache)> {
    let (creds, default_cache) = config.anthropic.account_target(label)?;
    // `--cache-dir` still wins for scripted/multi-monitor setups; otherwise use
    // the account's default `anthropic/<label>` cache from account_target.
    let cache = match cli.cache_dir.as_deref() {
        Some(p) => Cache::at(p.join("anthropic").join(label)),
        None => default_cache,
    };
    Ok((creds, cache))
}

/// Default-account credentials: `--creds-path` wins, then the singular
/// `[anthropic] credentials_path`, then the platform default file. This is the
/// pre-#14 resolution, kept intact so default output never changes. Only the
/// platform-default file is a `Default` target (eligible for the macOS
/// Keychain fallback); the two overrides are explicit user choices, read
/// strictly.
fn anthropic_default_creds(cli: &Cli, config: &Config) -> Result<CredsTarget> {
    if let Some(p) = cli.creds_path.as_deref() {
        return Ok(CredsTarget::Explicit(p.to_path_buf()));
    }
    if let Some(p) = config.anthropic.credentials_path.as_deref() {
        return Ok(CredsTarget::Explicit(p.to_path_buf()));
    }
    Ok(CredsTarget::Default(anthropic::creds::default_path()?))
}

fn theme_from_cli(cli: &Cli) -> Theme {
    Theme::default().merged_with_omarchy().with_overrides(
        cli.color_low.clone(),
        cli.color_mid.clone(),
        cli.color_high.clone(),
        cli.color_critical.clone(),
    )
}

/// Fallback output when everything goes wrong — always renders a `⚠` widget.
fn fallback(err: &AppError, _cli: &Cli) -> WaybarOutput {
    let tooltip = match err {
        AppError::Credentials(m) => format!("Credentials error.\n{m}"),
        AppError::Permission(m) => m.clone(),
        AppError::Http { status, .. } if matches!(status, 401 | 403) => {
            format!("HTTP {status}\n{}", crate::error::AUTH_FAILURE_MESSAGE)
        }
        AppError::Http { status, body } => format!("HTTP {status}\n{body}"),
        AppError::Schema(m) => format!("API schema drift.\n{m}"),
        AppError::Io { path, source } => format!("I/O error at {}.\n{source}", path.display()),
        AppError::Other(m) | AppError::Transport(m) => m.clone(),
        AppError::Json(e) => format!("JSON error: {e}"),
        AppError::Toml(e) => format!("TOML error: {e}"),
        AppError::IoBare(e) => format!("I/O error: {e}"),
        AppError::WithPlan { source, .. } => return fallback(source, _cli),
    };
    // Tooltips are Pango markup. Escape error text before serializing it so an
    // error cannot inject markup; serde still produces valid one-line JSON.
    // `escape` also runs `display::sanitize_untrusted_field`, which is what
    // bounds and de-controls the vendor body this tooltip can carry.
    WaybarOutput::error(&escape(&tooltip))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use crate::anthropic::fetch::FetchOutcome;
    use crate::usage::{AnthropicSnapshot, UsageWindow};

    fn cli_default() -> Cli {
        // clap's Default isn't derived for us; build from parse_from with no
        // args to get the canonical defaults.
        use clap::Parser;
        Cli::parse_from(["ai-usagebar"])
    }

    fn dummy_outcome() -> FetchOutcome {
        FetchOutcome {
            snapshot: AnthropicSnapshot {
                plan: "Test".into(),
                session: Some(UsageWindow {
                    utilization_pct: 25,
                    resets_at: None,
                    window_duration: chrono::Duration::hours(5),
                }),
                weekly: UsageWindow {
                    utilization_pct: 10,
                    resets_at: None,
                    window_duration: chrono::Duration::days(7),
                },
                sonnet: None,
                scoped: vec![],
                extra: None,
                reset_credits: Default::default(),
                cloud_credits: None,
                usage_credits: None,
            },
            stale: false,
            last_error: None,
            cache_age: None,
        }
    }

    /// #356: the tooltip reads the sessions of the account whose quota it
    /// shows — a named account's own directory, not `~/.claude`.
    #[test]
    fn tooltip_sessions_come_from_the_shown_accounts_directory() {
        struct Running;
        impl crate::context::activity::ProcessProbe for Running {
            fn is_running(&self, _pid: u32, _start_time: Option<&str>) -> bool {
                true
            }
        }
        let work = tempfile::TempDir::new().unwrap();
        std::fs::create_dir(work.path().join("sessions")).unwrap();
        std::fs::write(
            work.path().join("sessions").join("4242.json"),
            r#"{"pid": 4242, "kind": "interactive", "status": "waiting"}"#,
        )
        .unwrap();
        let target = CredsTarget::Named {
            path: work.path().join(".credentials.json"),
            config_dir: work.path().to_path_buf(),
        };

        let sessions = tooltip_sessions(&target, &Running).expect("a config directory");
        assert_eq!((sessions.working, sessions.waiting), (0, 1));

        // A credential file with no directory around it names no sessions.
        let bare = CredsTarget::Explicit("credentials.json".into());
        assert!(tooltip_sessions(&bare, &Running).is_none());
    }

    #[test]
    fn render_with_theme_uses_cli_overrides() {
        let cli = {
            let mut c = cli_default();
            c.format = Some("test:{session_pct}".into());
            c.color_low = Some("#123456".into());
            c
        };
        let outcome = dummy_outcome();
        let theme = Theme::default().with_overrides(cli.color_low.clone(), None, None, None);
        let out = render_with_theme(&outcome, &theme, &cli, None);
        // Bar text should contain our format substitution, wrapped in the
        // overridden low-color span.
        assert!(out.text.contains("test:25"));
        assert!(out.text.contains("#123456"));
    }

    #[test]
    fn fallback_wraps_credentials_error_in_warning() {
        let err = AppError::Credentials("missing token".into());
        let out = fallback(&err, &cli_default());
        assert_eq!(out.text, "⚠");
        assert!(out.tooltip.contains("missing token"));
    }

    /// A vendor body reaches this tooltip verbatim on a cold cache — nothing
    /// on the way has been through `Cache::write_last_error`. What protects it
    /// is that `pango::escape` runs `sanitize_untrusted_field` first, so bidi
    /// overrides (which reorder the text around them and survive XML escaping)
    /// and a body up to the 2 MiB `MAX_BODY_BYTES` ceiling are both handled.
    /// That is load-bearing and easy to lose if `escape` is ever reduced to
    /// plain XML escaping, so pin it here at the sink that depends on it.
    #[test]
    fn fallback_strips_control_characters_and_caps_a_hostile_body() {
        let hostile = "start\u{202E}reordered\u{1B}[31m".to_string()
            + &"A".repeat(crate::display::MAX_UNTRUSTED_FIELD_CHARS);
        let out = fallback(
            &AppError::Http {
                status: 500,
                body: hostile,
            },
            &cli_default(),
        );

        assert_eq!(out.text, "\u{26a0}");
        assert!(!out.tooltip.contains('\u{202E}'), "bidi override survived");
        assert!(!out.tooltip.contains('\u{1B}'), "escape sequence survived");
        assert!(
            out.tooltip.chars().count() <= crate::display::MAX_UNTRUSTED_FIELD_CHARS,
            "uncapped tooltip of {} chars",
            out.tooltip.chars().count()
        );
        // The diagnostic itself still survives the cleaning.
        assert!(out.tooltip.contains("HTTP 500"), "{}", out.tooltip);
    }

    #[test]
    fn watch_only_clears_the_screen_on_a_terminal() {
        // Redirected to a file or piped, the clear-screen escape is garbage in
        // the captured output.
        assert!(should_clear_screen(true));
        assert!(!should_clear_screen(false));
    }

    #[test]
    fn a_failed_cycle_persist_is_not_announced_to_waybar() {
        // Signalling after a failed persist made Waybar re-render the *same*
        // vendor, so the scroll looked swallowed. An empty vendor set is the
        // reachable failure: `cycle_at` errors and nothing is written.
        let td = tempfile::TempDir::new().unwrap();
        let path = td.path().join("active_vendor");
        let r = crate::active::cycle_at(&path, &[], crate::vendor::VendorId::Anthropic, 1);
        assert!(r.is_err());
        assert!(
            crate::active::read_from(&path).is_none(),
            "a failed cycle must not have persisted anything"
        );
    }

    #[test]
    fn fallback_reports_a_broken_config_without_breaking_exit_0() {
        // Propagating the config error must still land in the `⚠` fallback —
        // Waybar hides modules that exit non-zero, so a broken config has to
        // be *visible*, not fatal.
        let toml_err = toml::from_str::<Config>("[zai\nenabled = true\n").unwrap_err();
        let out = fallback(&AppError::Toml(toml_err), &cli_default());
        assert_eq!(out.text, "⚠");
        assert!(out.tooltip.contains("TOML error"));
    }

    #[test]
    fn fallback_escapes_pango_and_keeps_valid_json() {
        let out = fallback(
            &AppError::Other("bad <markup> & value".into()),
            &cli_default(),
        );
        assert_eq!(out.tooltip, "bad &lt;markup&gt; &amp; value");
        let json: serde_json::Value = serde_json::from_str(out.to_json_line().trim()).unwrap();
        assert_eq!(json["text"], "⚠");
        assert_eq!(json["tooltip"], "bad &lt;markup&gt; &amp; value");
    }

    #[test]
    fn fallback_does_not_expose_authentication_response_bodies() {
        let out = fallback(
            &AppError::Http {
                status: 401,
                body: "PANCEA user@example.test <credential>&token".into(),
            },
            &cli_default(),
        );
        assert!(out.tooltip.contains(crate::error::AUTH_FAILURE_MESSAGE));
        assert!(!out.tooltip.contains("PANCEA"));
        assert!(!out.tooltip.contains("user@example.test"));
        assert!(!out.tooltip.contains("&amp;token"));
    }

    #[test]
    fn explicit_kimi_is_eligible_when_disabled_in_config() {
        use clap::Parser;
        let cli = Cli::parse_from(["ai-usagebar", "--vendor", "kimi"]);
        let config = Config::default();
        let vendor = cli.resolve_vendor_with(&config, None);
        assert_eq!(vendor, Vendor::Kimi);
        assert!(dispatch_is_eligible(&cli, &config, vendor));
    }

    #[test]
    fn implicit_disabled_vendor_is_not_dispatch_eligible() {
        let cli = cli_default();
        let config = Config::default();
        assert!(!dispatch_is_eligible(&cli, &config, Vendor::Kimi));
        // Normal implicit resolution avoids that disabled vendor entirely.
        assert_eq!(cli.resolve_vendor_with(&config, None), Vendor::Anthropic);
    }

    // --- issue #14: multi-account Anthropic target resolution ---------------
    // All hermetic: paths are only *resolved*, never opened, and every cache
    // uses an explicit --cache-dir (Cache::at) so no test touches real XDG.

    fn cli_with(account: Option<&str>, creds: Option<&str>, cache: Option<&str>) -> Cli {
        let mut c = cli_default();
        c.account = account.map(str::to_string);
        c.creds_path = creds.map(PathBuf::from);
        c.cache_dir = cache.map(PathBuf::from);
        c
    }

    fn config_with_account(label: &str, creds: &str) -> Config {
        let mut config = Config::default();
        config
            .anthropic
            .accounts
            .push(crate::config::AnthropicAccount {
                label: label.into(),
                credentials_path: creds.into(),
            });
        config
    }

    #[test]
    fn default_account_target_is_unchanged() {
        // No --account: creds come from --creds-path and the cache stays at the
        // vendor root (…/anthropic) — byte-identical to the pre-#14 path. An
        // explicit --creds-path is a strict (non-Keychain) target.
        let cli = cli_with(None, Some("/tmp/creds.json"), Some("/tmp/cache"));
        let (creds, cache) = anthropic_target(&cli, &Config::default()).unwrap();
        assert_eq!(
            creds,
            CredsTarget::Explicit(PathBuf::from("/tmp/creds.json"))
        );
        assert_eq!(cache.dir(), std::path::Path::new("/tmp/cache/anthropic"));
    }

    #[test]
    fn default_account_without_overrides_is_keychain_eligible() {
        // No --account, no --creds-path, no config path → the platform-default
        // location, the only target eligible for the macOS Keychain fallback.
        let cli = cli_with(None, None, Some("/tmp/cache"));
        let (creds, _cache) = anthropic_target(&cli, &Config::default()).unwrap();
        assert!(matches!(creds, CredsTarget::Default(_)));
    }

    #[test]
    fn named_account_uses_its_creds_and_label_subdir() {
        // A named account's file is read strictly first; the Keychain fallback
        // (if the file is missing/unusable) is scoped to its own directory, so
        // it can never silently read a *different* account's item (#15).
        let config = config_with_account("work", "/creds/work.json");
        let cli = cli_with(Some("work"), None, Some("/tmp/cache"));
        let (creds, cache) = anthropic_target(&cli, &config).unwrap();
        assert_eq!(
            creds,
            CredsTarget::Named {
                path: PathBuf::from("/creds/work.json"),
                config_dir: PathBuf::from("/creds"),
            }
        );
        assert_eq!(
            cache.dir(),
            std::path::Path::new("/tmp/cache/anthropic/work")
        );
    }

    #[test]
    fn unknown_account_errors_listing_known_labels() {
        let config = config_with_account("work", "/creds/work.json");
        let cli = cli_with(Some("nope"), None, Some("/tmp/cache"));
        let err = anthropic_target(&cli, &config).unwrap_err();
        let msg = format!("{err:?}");
        assert!(msg.contains("nope"), "names the bad label: {msg}");
        assert!(msg.contains("work"), "lists known labels: {msg}");
    }

    #[test]
    fn account_conflicts_with_creds_path() {
        use clap::Parser;
        let res = Cli::try_parse_from(["ai-usagebar", "--account", "work", "--creds-path", "/x"]);
        assert!(res.is_err(), "--account and --creds-path must conflict");
    }

    #[test]
    fn openrouter_named_account_uses_its_key_and_cache_subdir() {
        let mut config = Config::default();
        config
            .openrouter
            .accounts
            .push(crate::config::ApiKeyAccount {
                label: "work".into(),
                api_key_env: None,
                api_key: Some("work-key".into()),
                management_api_key_env: None,
                monthly_limit: None,
            });
        config
            .openrouter
            .accounts
            .push(crate::config::ApiKeyAccount {
                label: "personal".into(),
                api_key_env: None,
                api_key: Some("personal-key".into()),
                management_api_key_env: None,
                monthly_limit: None,
            });
        let root = tempfile::tempdir().unwrap();
        let root_str = root.path().to_str().unwrap();
        let cli = cli_with(Some("work"), None, Some(root_str));
        let (key, cache) = api_key_target(&cli, &config, VendorId::Openrouter).unwrap();
        assert_eq!(key, "work-key");
        assert_eq!(cache.dir(), root.path().join("openrouter/work"));
        cache.write_payload(b"work-only").unwrap();

        let personal_cli = cli_with(Some("personal"), None, Some(root_str));
        let (personal_key, personal_cache) =
            api_key_target(&personal_cli, &config, VendorId::Openrouter).unwrap();
        assert_eq!(personal_key, "personal-key");
        assert!(
            personal_cache.maybe_payload().unwrap().is_none(),
            "a named account must not reuse another account's fresh cache"
        );
    }

    #[test]
    fn openrouter_default_target_keeps_the_original_cache_path() {
        let mut config = Config::default();
        config.openrouter.api_key_env.clear();
        config.openrouter.api_key = Some("default-key".into());
        let cli = cli_with(None, None, Some("/tmp/cache"));
        let (key, cache) = api_key_target(&cli, &config, VendorId::Openrouter).unwrap();
        assert_eq!(key, "default-key");
        assert_eq!(cache.dir(), std::path::Path::new("/tmp/cache/openrouter"));
    }

    #[test]
    fn account_flag_rejects_unrelated_vendors() {
        let cli = cli_with(Some("work"), None, Some("/tmp/cache"));
        for vendor in [Vendor::Cursor, Vendor::Kimi, Vendor::Kiro] {
            assert!(validate_vendor_options(&cli, vendor).is_err(), "{vendor:?}");
        }
        assert!(validate_vendor_options(&cli, Vendor::Anthropic).is_ok());
        assert!(validate_vendor_options(&cli, Vendor::Openai).is_ok());
        // Copilot joined the named-account vendors in #378.
        assert!(validate_vendor_options(&cli, Vendor::Copilot).is_ok());
        // Devin named accounts select a credentials file via [[devin.accounts]].
        assert!(validate_vendor_options(&cli, Vendor::Devin).is_ok());
    }

    #[test]
    fn account_flag_accepts_every_api_key_account_vendor() {
        let cli = cli_with(Some("work"), None, Some("/tmp/cache"));
        let accepted: Vec<_> = <Vendor as clap::ValueEnum>::value_variants()
            .iter()
            .filter(|vendor| validate_vendor_options(&cli, **vendor).is_ok())
            .map(|vendor| vendor.to_id())
            .filter(|id| {
                !matches!(
                    id,
                    VendorId::Anthropic | VendorId::Openai | VendorId::Copilot | VendorId::Devin
                )
            })
            .collect();
        assert_eq!(accepted, Config::API_KEY_ACCOUNT_VENDORS);
    }

    #[test]
    fn account_flag_error_lists_every_api_key_account_vendor() {
        let cli = cli_with(Some("work"), None, Some("/tmp/cache"));
        let err = validate_vendor_options(&cli, Vendor::Ollama)
            .unwrap_err()
            .to_string();
        for vendor in Config::API_KEY_ACCOUNT_VENDORS {
            assert!(
                err.contains(vendor.display_name()),
                "expected {err} to list {}",
                vendor.display_name()
            );
        }
    }

    #[test]
    fn deepseek_named_account_uses_its_key_and_cache_subdir() {
        let mut config = Config::default();
        config.deepseek.api_key_env.clear();
        config.deepseek.api_key = Some("default-key".into());
        config.deepseek.accounts.push(crate::config::ApiKeyAccount {
            label: "work".into(),
            api_key_env: None,
            api_key: Some("work-key".into()),
            management_api_key_env: None,
            monthly_limit: None,
        });
        let root = tempfile::tempdir().unwrap();
        let root_str = root.path().to_str().unwrap();

        let cli = cli_with(Some("work"), None, Some(root_str));
        let (key, cache) = api_key_target(&cli, &config, VendorId::Deepseek).unwrap();
        assert_eq!(key, "work-key");
        assert_eq!(cache.dir(), root.path().join("deepseek/work"));

        // The default key keeps the vendor-root cache it always had.
        let default_cli = cli_with(None, None, Some(root_str));
        let (key, cache) = api_key_target(&default_cli, &config, VendorId::Deepseek).unwrap();
        assert_eq!(key, "default-key");
        assert_eq!(cache.dir(), root.path().join("deepseek"));

        // An unknown label fails instead of falling back to the default key.
        let unknown = cli_with(Some("typo"), None, Some(root_str));
        let err = api_key_target(&unknown, &config, VendorId::Deepseek)
            .unwrap_err()
            .to_string();
        assert!(err.contains("[[deepseek.accounts]]"), "{err}");
        assert!(
            !err.contains("work-key") && !err.contains("default-key"),
            "{err}"
        );
    }

    #[test]
    fn desktop_flag_remains_claude_only() {
        let mut cli = cli_with(Some("work"), None, Some("/tmp/cache"));
        cli.desktop = true;
        assert!(validate_vendor_options(&cli, Vendor::Openrouter).is_err());
        assert!(validate_vendor_options(&cli, Vendor::Anthropic).is_ok());
    }

    #[tokio::test]
    async fn nous_output_returns_loading_on_transient_failure_and_propagates_auth_error() {
        use crate::nous::credentials::{CredentialDocument, CredentialStore, NousCredential};
        use crate::nous::fetch::Endpoints;

        let mut server = mockito::Server::new_async().await;
        let transient_mock = server
            .mock("GET", "/account")
            .with_status(503)
            .create_async()
            .await;
        let root = tempfile::TempDir::new().unwrap();
        let store = CredentialStore::at(root.path().join("config").join("credentials.json"));
        store
            .write(&CredentialDocument::new(Some(NousCredential {
                client_id: "hermes-cli".into(),
                access_token: "test-access-token".into(),
                refresh_token: "test-refresh-token".into(),
                expires_at: Utc::now() + chrono::Duration::hours(1),
            })))
            .unwrap();
        let endpoints = Endpoints {
            account: format!("{}/account", server.url()),
            token: format!("{}/token", server.url()),
        };
        let mut cli = cli_default();
        cli.icon = Some("N".into());

        let res = nous_output_with(&cli, &store, &endpoints).await;
        let out = res.unwrap();
        let expected = WaybarOutput::loading(Some("N"));
        assert_eq!(out.text, expected.text);
        assert_eq!(out.tooltip, expected.tooltip);
        assert_eq!(out.class, expected.class);
        transient_mock.assert_async().await;

        let auth_mock = server
            .mock("GET", "/account")
            .with_status(401)
            .create_async()
            .await;
        let res = nous_output_with(&cli, &store, &endpoints).await;
        let err = res.unwrap_err();
        assert!(!err.is_transient(), "{err:?}");
        assert_eq!(fallback(&err, &cli).text, "⚠");
        auth_mock.assert_async().await;
    }

    /// The widget-side twin of the report's regression (review F1-A): the
    /// widget builds its own cache and runs its own fetch, so a Z.AI in-band
    /// failure — a 200 whose `msg` quotes the key — must leave the key in
    /// neither the cache's `.last_error` nor the text the widget prints. The
    /// seams: `--cache-dir` relocates the cache, and `zai_output_with`
    /// points the fetch at the mock server.
    #[tokio::test]
    async fn zai_in_band_failure_quoting_the_key_leaves_no_key_in_the_widget() {
        let key = "test-key-value";
        let mut server = mockito::Server::new_async().await;
        server
            .mock("GET", "/api/monitor/usage/quota/limit")
            .with_status(200)
            .with_body(format!(
                r#"{{"code":401,"msg":"bad key {key}","data":null,"success":false}}"#
            ))
            .create_async()
            .await;

        let root = tempfile::TempDir::new().unwrap();
        let mut config = Config::default();
        config.zai.api_key_env.clear();
        config.zai.api_key = Some(key.into());
        let cli = cli_with(None, None, Some(root.path().to_str().unwrap()));

        let endpoints = zai::fetch::Endpoints {
            quota: format!("{}/api/monitor/usage/quota/limit", server.url()),
        };
        let err = zai_output_with(&cli, &config, &endpoints)
            .await
            .unwrap_err();

        // The cache's first point of writing never held the key.
        let persisted =
            std::fs::read_to_string(root.path().join("zai").join(".last_error")).unwrap();
        assert!(
            !persisted.contains(key),
            "the key reached .last_error: {persisted}"
        );
        assert!(persisted.contains("[key]"), "{persisted}");
        // Neither does the text the widget prints for that error.
        let out = fallback(&err, &cli);
        assert!(!out.text.contains(key), "{}", out.text);
        assert!(!out.tooltip.contains(key), "{}", out.tooltip);
        assert!(out.tooltip.contains("[key]"), "{}", out.tooltip);
    }

    fn statusline_account(
        suffix: &str,
        updated_at: chrono::DateTime<Utc>,
    ) -> antigravity::statusline::AccountSession {
        antigravity::statusline::AccountSession {
            id_suffix: suffix.into(),
            masked_email: format!("{suffix}@example.com"),
            snapshot: crate::usage::AntigravitySnapshot {
                plan: "Antigravity Starter Quota".into(),
                account: suffix.into(),
                source: crate::usage::AntigravitySource::Statusline,
                session: None,
                weekly: Some(crate::usage::UsageWindow {
                    utilization_pct: 14,
                    resets_at: None,
                    window_duration: chrono::Duration::days(7),
                }),
                third_party_session: None,
                third_party_weekly: None,
                model_pools: Vec::new(),
            },
            updated_at,
        }
    }

    #[test]
    fn antigravity_statusline_fallback_uses_single_fresh_or_stale_session() {
        let now = Utc::now();
        let ui = crate::config::UiConfig::default();
        let csrf_err = AppError::Credentials("CSRF token unavailable".into());

        let fresh = statusline_account("acc1", now);
        let outcome = antigravity::fetch::statusline_fallback_outcome(
            &csrf_err,
            std::slice::from_ref(&fresh),
            &ui,
            now,
        )
        .unwrap();
        assert!(!outcome.stale);
        assert!(!outcome.off_the_wire());
        assert_eq!(outcome.snapshot.plan, "Antigravity Starter Quota");
        assert_eq!(
            outcome.snapshot.weekly.as_ref().unwrap().utilization_pct,
            14
        );
        assert!(outcome.cache_age.is_some());

        let stale = statusline_account(
            "acc1",
            now - antigravity::statusline::STALE_AFTER - chrono::Duration::seconds(1),
        );
        let outcome = antigravity::fetch::statusline_fallback_outcome(
            &csrf_err,
            std::slice::from_ref(&stale),
            &ui,
            now,
        )
        .unwrap();
        assert!(outcome.stale);
    }

    #[test]
    fn antigravity_statusline_fallback_skips_ambiguous_hidden_or_auth_errors() {
        let now = Utc::now();
        let ui = crate::config::UiConfig::default();
        let csrf_err = AppError::Credentials("CSRF token unavailable".into());
        let switched_err = AppError::Credentials(
            "Antigravity's sign-in changed while reading quota; refresh to read the current account"
                .into(),
        );
        let auth_err = AppError::Http {
            status: 401,
            body: "unauthorized".into(),
        };
        let one = statusline_account("acc1", now);
        let two = statusline_account("acc2", now);

        assert!(
            antigravity::fetch::statusline_fallback_outcome(&csrf_err, &[], &ui, now).is_none()
        );
        assert!(
            antigravity::fetch::statusline_fallback_outcome(
                &csrf_err,
                &[one.clone(), two.clone()],
                &ui,
                now,
            )
            .is_none()
        );
        assert!(
            antigravity::fetch::statusline_fallback_outcome(
                &auth_err,
                std::slice::from_ref(&one),
                &ui,
                now
            )
            .is_none()
        );
        assert!(
            antigravity::fetch::statusline_fallback_outcome(
                &switched_err,
                std::slice::from_ref(&one),
                &ui,
                now,
            )
            .is_none()
        );

        let hidden_second = crate::config::UiConfig {
            hidden_accounts: vec!["antigravity@acc2".into()],
            ..Default::default()
        };
        let picked = antigravity::fetch::statusline_fallback_outcome(
            &csrf_err,
            &[one.clone(), two],
            &hidden_second,
            now,
        )
        .unwrap();
        assert_eq!(picked.snapshot.account, "acc1");

        let hidden_only = crate::config::UiConfig {
            hidden_accounts: vec!["antigravity@acc1".into()],
            ..Default::default()
        };
        assert!(
            antigravity::fetch::statusline_fallback_outcome(&csrf_err, &[one], &hidden_only, now)
                .is_none()
        );
    }
}
