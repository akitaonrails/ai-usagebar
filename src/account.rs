//! Administrative commands for named Claude accounts.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use crate::anthropic::cli_account::{self, CliSwitchOpts, CliSwitchOutcome, KeychainStore};
use crate::claude_desktop::{self, Paths, SwitchOpts, SwitchPlan};
use crate::config::Config;
use crate::display::{sanitize_untrusted_line, sanitize_untrusted_path};
use crate::error::{AppError, Result};
use crate::widget::cli::AccountAction;

/// An error or note as one terminal-safe line.
///
/// Every message `account` prints reaches the terminal verbatim, and an
/// `AppError::Other` is whatever text its constructor assembled — a path, an
/// account label, a subprocess's stderr. Render through this at the `println!`
/// rather than trusting each constructor to have remembered.
fn printable(value: &dyn std::fmt::Display) -> String {
    sanitize_untrusted_line(&value.to_string())
}

struct Registered {
    config_path: PathBuf,
    credential_file: PathBuf,
    account_dir: PathBuf,
    credential_display: String,
    already_existed: bool,
    anthropic_enabled: bool,
}

impl Registered {
    fn supports_scoped_login(&self) -> bool {
        self.credential_file
            .file_name()
            .and_then(|name| name.to_str())
            == Some(".credentials.json")
    }
}

/// Run an administrative account command and return its process exit code.
#[must_use]
pub fn run(action: &AccountAction) -> i32 {
    match action {
        AccountAction::Add {
            label,
            no_login,
            desktop,
            email,
            yes,
            codex,
            adopt_current,
        } => {
            if *desktop {
                add_desktop(label, email.as_deref(), *yes)
            } else if *codex {
                add_codex(label, !no_login, *adopt_current)
            } else if *adopt_current {
                adopt_claude(label)
            } else {
                add(label, !no_login)
            }
        }
        AccountAction::Status { json } => status(*json),
        AccountAction::Switch {
            label,
            codex,
            desktop,
            cli,
            dry_run,
            yes,
            force,
            keep_bridge,
            backup_sessions,
            keep_backups,
            delete_conflict,
        } => switch(&SwitchArgs {
            label,
            codex: *codex,
            desktop: *desktop,
            cli: *cli,
            dry_run: *dry_run,
            yes: *yes,
            force: *force,
            delete_conflict: delete_conflict.clone(),
            opts: SwitchOpts {
                keep_bridge: *keep_bridge,
                backup_sessions: *backup_sessions,
                keep_backups: *keep_backups,
            },
        }),
        AccountAction::MergeHistory {
            data_dir,
            from,
            dry_run,
        } => merge_history(data_dir, from, *dry_run),
    }
}

/// Resolve as far as the filesystem allows, so a trailing slash, a `..`, or a
/// symlinked home cannot disguise one directory as another. Falls back to the
/// nearest existing ancestor plus the remainder, because the profile directory
/// may not exist yet on a first run.
fn resolved(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| {
        let mut rest = Vec::new();
        let mut cursor = path;
        loop {
            match (std::fs::canonicalize(cursor), cursor.parent()) {
                (Ok(base), _) => {
                    let mut out = base;
                    for part in rest.iter().rev() {
                        out.push(part);
                    }
                    return out;
                }
                (Err(_), Some(parent)) => {
                    if let Some(name) = cursor.file_name() {
                        rest.push(name.to_os_string());
                    }
                    cursor = parent;
                }
                (Err(_), None) => return path.to_path_buf(),
            }
        }
    })
}

/// Whether a Claude Desktop app is live on this exact profile.
///
/// Matched on the process's own `--user-data-dir` argument, which is unique
/// per profile. Never on the app name or bundle id: every side-by-side copy
/// keeps `CFBundleName = "Claude"` (Electron derives its helper-app names from
/// it), so a name match would conflate all of them and the original.
fn profile_in_use(data_dir: &Path) -> bool {
    let Ok(output) = std::process::Command::new("/bin/ps")
        .args(["-Awwo", "command"])
        .output()
    else {
        // Fail closed: if we cannot tell, do not write into a profile that may
        // have a second writer.
        return true;
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let candidates = [data_dir.to_path_buf(), resolved(data_dir)];
    ps_shows_user_data_dir(&text, &candidates)
}

/// Whether `ps` output shows a process launched against one of `candidates`.
///
/// `ps` prints arguments space-separated and unquoted, so a profile path
/// containing a space cannot be recovered by splitting a line on whitespace.
/// Doing that truncates the argument and reports a LIVE profile as idle — a
/// guard failing in the one direction that permits the corruption it exists to
/// prevent. So match the whole expected argument, and treat a prefix match as
/// in-use so the remaining ambiguity fails closed.
fn ps_shows_user_data_dir(text: &str, candidates: &[PathBuf]) -> bool {
    candidates
        .iter()
        .map(|dir| format!("--user-data-dir={}", dir.display()))
        .any(|needle| {
            text.lines().any(|line| {
                line.match_indices(&needle).any(|(at, _)| {
                    line[at + needle.len()..]
                        .chars()
                        .next()
                        .is_none_or(char::is_whitespace)
                })
            })
        })
}

/// A directory is a Claude Desktop profile if the app's own config lives in
/// it. Used to keep unrelated sibling directories out of the source set.
fn looks_like_profile(dir: &Path) -> bool {
    dir.join("config.json").is_file()
}

/// Whether a profile holds any history at all — at least one
/// `<account>/<org>` directory under its session root.
///
/// A profile the app has merely opened once already has a `config.json`, so
/// `looks_like_profile` alone keeps abandoned and never-signed-in profiles in
/// the default source set, where they contribute nothing and appear in every
/// report as noise. Named `--from` sources are not filtered: asking for a
/// specific source and being told it is empty is information.
fn has_history(dir: &Path) -> bool {
    let root = dir.join("claude-code-sessions");
    let Ok(accounts) = std::fs::read_dir(&root) else {
        return false;
    };
    accounts.flatten().any(|account| {
        std::fs::read_dir(account.path())
            .is_ok_and(|mut orgs| orgs.any(|org| org.is_ok_and(|org| org.path().is_dir())))
    })
}

/// Every other profile this machine knows: the default one, plus any sibling
/// of the target. The launcher should not have to know the topology, and a
/// sibling copy that has since gained history becomes a source automatically.
fn default_sources(target: &Path, default_profile: &Path) -> Vec<PathBuf> {
    let wanted = resolved(target);
    let mut out: Vec<PathBuf> = Vec::new();
    let mut push = |dir: PathBuf| {
        if resolved(&dir) != wanted
            && looks_like_profile(&dir)
            && has_history(&dir)
            && !out.iter().any(|seen| resolved(seen) == resolved(&dir))
        {
            out.push(dir);
        }
    };
    push(default_profile.to_path_buf());
    if let Some(parent) = target.parent()
        && let Ok(entries) = std::fs::read_dir(parent)
    {
        let mut siblings: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        siblings.sort();
        for sibling in siblings {
            push(sibling);
        }
    }
    out
}

/// Merge every account's history into whichever account `data_dir` is signed
/// into. Additive, and never for the default profile.
fn merge_history(data_dir: &Path, from: &[PathBuf], dry_run: bool) -> i32 {
    let config = config_or_default();
    let paths = match Paths::for_data_dir(data_dir.to_path_buf(), &config.anthropic) {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("error: {}", printable(&error));
            return 1;
        }
    };

    let Ok(default_paths) = Paths::resolve(&config.anthropic) else {
        eprintln!("error: cannot determine the default Claude Desktop profile");
        return 1;
    };
    if resolved(&paths.data_dir) == resolved(&default_paths.data_dir) {
        eprintln!(
            "error: {} is the default Claude Desktop profile — use `account switch` for it.\n       \
             This command is for relocated profiles launched with --user-data-dir.",
            sanitize_untrusted_path(&paths.data_dir)
        );
        return 1;
    }
    if !paths.available() {
        eprintln!(
            "error: no Claude Desktop profile at {}",
            sanitize_untrusted_path(&paths.data_dir)
        );
        return 1;
    }
    // A dry run writes nothing, so it is the one mode worth having while the
    // app is open — that is how you inspect a live profile without quitting it.
    if !dry_run && profile_in_use(&paths.data_dir) {
        eprintln!(
            "error: a Claude Desktop app is running on {} — quit it first.\n       \
             Two writers on one profile is how history gets corrupted.",
            sanitize_untrusted_path(&paths.data_dir)
        );
        return 1;
    }

    let _lock = if !dry_run {
        match crate::cache::acquire_lock(
            &paths.account_switch_lock(),
            claude_desktop::ACCOUNT_LOCK_TIMEOUT,
        ) {
            Ok(lock) => Some(lock),
            Err(error) => {
                eprintln!("error: {}", printable(&error));
                return 1;
            }
        }
    } else {
        None
    };

    let (account_uuid, org_uuid) = match claude_desktop::history_target(&paths) {
        Ok(target) => target,
        Err(error) => {
            eprintln!("error: {}", printable(&error));
            return 1;
        }
    };

    let explicit = !from.is_empty();
    let sources = if explicit {
        from.to_vec()
    } else {
        default_sources(&paths.data_dir, &default_paths.data_dir)
    };

    println!(
        "Merge history    into {}",
        sanitize_untrusted_path(&paths.data_dir)
    );
    for source in &sources {
        println!("  from            {}", sanitize_untrusted_path(source));
    }
    if sources.is_empty() {
        println!("  from            (no other profile found)");
    }
    // An explicitly named source that is not a profile is a mistake worth
    // failing on, not a silently empty contribution.
    let mut bad_sources = false;
    for source in &sources {
        if explicit && !looks_like_profile(source) {
            eprintln!(
                "error: {} is not a Claude Desktop profile (no config.json)",
                sanitize_untrusted_path(source)
            );
            bad_sources = true;
        }
    }
    if bad_sources {
        return 1;
    }

    let staged = claude_desktop::stage_history_sources(
        &paths,
        &sources,
        org_uuid.as_deref().map(|org| (account_uuid.as_str(), org)),
        dry_run,
    );
    println!(
        "  staged          {} index(es), {} registry(ies) from other profiles{}",
        staged.sessions,
        staged.registries,
        if dry_run { " (would place)" } else { "" }
    );

    let plan = match claude_desktop::plan_history_merge(&paths) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("error: {}", printable(&error));
            return 1;
        }
    };

    println!(
        "  account         {}",
        sanitize_untrusted_line(&plan.account_uuid)
    );
    match &plan.org_uuid {
        Some(org) => println!("  org             {}", sanitize_untrusted_line(org)),
        None => println!("  org             none yet — nothing to merge into"),
    }
    println!(
        "  sessions        {} new, {} updated",
        plan.sessions.copied.len(),
        plan.sessions.updated.len()
    );
    if let Some(scheduled) = &plan.scheduled {
        println!(
            "  schedules       {} added, {} updated, {} kept as conflicts",
            scheduled.added, scheduled.updated, scheduled.conflicts
        );
    }

    if dry_run {
        if staged.sessions > 0 || staged.registries > 0 {
            println!(
                "  note            the sessions/schedules counts above are PRE-staging; the \
                 union runs after those {} index(es) land",
                staged.sessions
            );
        }
        println!("  (dry run — nothing was changed)");
        return 0;
    }
    if plan.is_empty() {
        println!("  already up to date");
        return 0;
    }
    let code = match claude_desktop::apply_history_merge(&paths, &plan) {
        Ok(notes) => {
            for note in &notes {
                println!("  note: {}", sanitize_untrusted_line(note));
            }
            println!("  merged");
            0
        }
        Err(error) => {
            eprintln!("error: {}", printable(&error));
            1
        }
    };
    // Loud, and non-zero: a source we could not read is history that did not
    // arrive. Reporting it as a successful merge is the failure that hides.
    if staged.unreadable.is_empty() {
        code
    } else {
        eprintln!(
            "WARNING: {} source path(s) could not be read, so their history was NOT merged:",
            staged.unreadable.len()
        );
        for path in &staged.unreadable {
            eprintln!("  skipped  {}", sanitize_untrusted_path(path));
        }
        eprintln!("         This merge is incomplete. Re-run once those are readable.");
        1
    }
}

/// A config that fails to parse must not blank out the account report: the
/// menu bar polls `account status` while the file is being edited. Read-only
/// status can safely fall back to the conventional account locations.
fn config_or_default() -> Config {
    Config::load().unwrap_or_else(|error| {
        eprintln!(
            "ai-usagebar account: using defaults, config.toml did not parse: {}",
            printable(&error)
        );
        Config::default()
    })
}

/// Read-only status can degrade while a config is mid-edit; commands that
/// change credentials or Desktop state cannot. Falling back there could select
/// the default profile store instead of the user's configured one.
fn config_for_mutation(loaded: Result<Config>) -> Result<Config> {
    loaded.map_err(|error| {
        AppError::Other(format!(
            "refusing to change account state because config.toml did not parse: {error}"
        ))
    })
}

fn status(json: bool) -> i32 {
    let config = config_or_default();
    let accounts = config.anthropic.all_accounts();
    let paths = Paths::resolve(&config.anthropic)
        .ok()
        .filter(Paths::available);

    // A Desktop profile captured without an e-mail can still be named: the
    // same account signed into the CLI records one, keyed by the same UUID.
    let emails_by_uuid: Vec<(String, String)> = accounts
        .iter()
        .filter_map(|account| {
            let marker = cli_account::marker_path(&account.config_dir());
            Some((
                cli_account::account_uuid_in(&marker)?,
                cli_account::account_email_in(&marker)?,
            ))
        })
        .collect();
    let email_for = |uuid: &str| -> Option<&str> {
        emails_by_uuid
            .iter()
            .find(|(known, _)| known == uuid)
            .map(|(_, email)| email.as_str())
    };

    let desktop = paths.as_ref().map(|paths| {
        let profiles = claude_desktop::load_profiles(&paths.profiles_dir);
        let sessions_root = paths.sessions_root();
        let active_uuid = claude_desktop::active_account_uuid(&paths.config_json());
        let active_label = active_uuid
            .as_deref()
            .and_then(|uuid| claude_desktop::label_for_uuid(&profiles, uuid))
            .map(str::to_string);
        let rows: Vec<serde_json::Value> = profiles
            .iter()
            .map(|profile| {
                serde_json::json!({
                    "label": profile.label,
                    "email": profile
                        .email
                        .as_deref()
                        .or_else(|| email_for(&profile.account_uuid)),
                    "account_uuid": profile.account_uuid,
                    "org_uuid": profile.org_uuid,
                    "has_credentials": profile.has_credentials,
                    "has_desktop_state": profile.has_desktop_state,
                    "sessions": claude_desktop::session_count(&sessions_root, profile),
                    "active": Some(&profile.label) == active_label.as_ref(),
                })
            })
            .collect();
        // Routines one account deleted that another still holds. Reported here
        // so the macOS menu bar can ask before it starts a switch, then pass
        // the answer back with `--delete-conflict`.
        let named = |uuid: &str| {
            claude_desktop::label_for_uuid(&profiles, uuid)
                .unwrap_or(uuid)
                .to_string()
        };
        let conflicts: Vec<serde_json::Value> = claude_desktop::merge::deletion_candidates(
            &sessions_root,
            &claude_desktop::load_synced(&paths.synced_path()),
        )
        .iter()
        .map(|candidate| {
            serde_json::json!({
                "key": candidate.external_key(),
                "id": candidate.id,
                "kind": candidate.kind.label(),
                "summary": candidate.summary,
                "deleted_by": named(&candidate.deleted_by),
                "still_in": candidate.still_in.iter().map(|uuid| named(uuid)).collect::<Vec<_>>(),
            })
        })
        .collect();
        serde_json::json!({
            "available": true,
            "data_dir": paths.data_dir,
            "profiles_dir": paths.profiles_dir,
            "active_label": active_label,
            "active_account_uuid": active_uuid,
            "profiles": rows,
            "deletion_conflicts": conflicts,
        })
    });

    let home = cli_account::home_claude_json().ok();
    let cli_active = home
        .as_deref()
        .and_then(|home| cli_account::resolve_active_label(home, &accounts));
    let cli_rows: Vec<serde_json::Value> = accounts
        .iter()
        .map(|account| {
            let marker = cli_account::marker_path(&account.config_dir());
            serde_json::json!({
                "label": account.label,
                "email": cli_account::account_email_in(&marker),
                "account_uuid": cli_account::account_uuid_in(&marker),
                "config_dir": account.config_dir(),
                "active": Some(&account.label) == cli_active.as_ref(),
            })
        })
        .collect();
    let cli = serde_json::json!({
        "active_label": cli_active,
        "active_account_uuid": home.as_deref().and_then(cli_account::account_uuid_in),
        "accounts": cli_rows,
    });

    let desktop_labels = crate::tui::app::desktop_profile_labels(&config);
    let usage_accounts = claude_usage_accounts(&config, &desktop_labels);
    let report = serde_json::json!({
        "desktop": desktop,
        "cli": cli,
        "codex": codex_status(&config),
        "usage_accounts": usage_accounts,
    });
    if json {
        println!("{report}");
        return 0;
    }
    print_status(&report);
    0
}

/// The `usage_accounts` half of `account status --json`: the Claude accounts
/// of the TUI's tab list, so the standalone macOS menu bar consumes that
/// exact enumeration instead of duplicating profile paths and CLI/Desktop
/// dedup policy in Swift. `desktop_labels` are the saved Desktop profiles that
/// have credentials.
///
/// Taken before `[ui] hidden_accounts` applies: the menu bar does not know
/// that key, and a Claude list emptied by it would make the menu bar's own
/// `show_default_account` rule bring the default entry back.
fn claude_usage_accounts(config: &Config, desktop_labels: &[String]) -> Vec<serde_json::Value> {
    crate::tui::app::build_tabs(config, desktop_labels)
        .into_iter()
        .filter(|tab| tab.vendor_id() == Some(crate::vendor::VendorId::Anthropic))
        .filter_map(|tab| {
            Some(serde_json::json!({
                "label": tab.account?,
                "desktop": tab.desktop,
            }))
        })
        .collect()
}

/// The `codex` half of `account status --json`: which `[[openai.accounts]]`
/// entry `~/.codex/auth.json` belongs to. Public so the tray reads the same
/// answer the CLI prints.
pub fn codex_status(config: &Config) -> serde_json::Value {
    let default = config.openai.resolve_auth_path(None).ok();
    let accounts = &config.openai.accounts;
    let active = default
        .as_deref()
        .and_then(|default| crate::openai::account::resolve_active_label(default, accounts));
    let rows: Vec<serde_json::Value> = accounts
        .iter()
        .map(|account| {
            serde_json::json!({
                "label": account.label,
                "codex_auth_path": account.codex_auth_path,
                "signed_in": default.as_deref().is_some_and(|default| {
                    crate::openai::account::has_login(default, accounts, account)
                }),
                "active": Some(&account.label) == active.as_ref(),
            })
        })
        .collect();
    serde_json::json!({
        "default_path": default,
        "active_label": active,
        "accounts": rows,
    })
}

/// The file `account switch --codex` moves logins into: the Codex CLI's
/// default. A `[openai] codex_auth_path` pointing anywhere else only changes
/// what ai-usagebar reads, so moving logins there would not change the account
/// Codex uses; the switch refuses rather than report a switch that did not
/// happen.
fn codex_switch_slot(config: &Config) -> Result<PathBuf> {
    codex_switch_slot_with(config, crate::openai::creds::default_path()?)
}

fn codex_switch_slot_with(config: &Config, codex_default: PathBuf) -> Result<PathBuf> {
    match &config.openai.codex_auth_path {
        Some(path) if *path != codex_default => Err(AppError::Credentials(format!(
            "[openai] codex_auth_path points at {}, not the {} the Codex CLI, desktop app and \
             IDE extension use; remove it to switch Codex accounts",
            sanitize_untrusted_path(path),
            sanitize_untrusted_path(&codex_default)
        ))),
        _ => Ok(codex_default),
    }
}

fn print_status(report: &serde_json::Value) {
    for line in status_lines(report) {
        println!("{line}");
    }
}

/// Render the status report. Separate from printing it so the rendering — the
/// half with the fallbacks for absent fields, and the note about a live login
/// nothing here accounts for — can be read back in a test.
fn status_lines(report: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    match &report["desktop"] {
        serde_json::Value::Null => {
            out.push("Claude Desktop   not found (macOS only)".to_string());
        }
        desktop => {
            out.push(format!(
                "Claude Desktop   {}",
                desktop["data_dir"].as_str().unwrap_or("?")
            ));
            let profiles = desktop["profiles"]
                .as_array()
                .map_or(&[][..], Vec::as_slice);
            if profiles.is_empty() {
                out.push(format!(
                    "  no saved accounts in {} — capture one with \
                     `ai-usagebar account add <label> --desktop`",
                    desktop["profiles_dir"].as_str().unwrap_or("?")
                ));
            }
            for profile in profiles {
                out.push(format!(
                    "  {:<12} {:<28} sessions={:<5} creds={:<4} state={:<4}{}",
                    profile["label"].as_str().unwrap_or("?"),
                    profile["email"].as_str().unwrap_or("(email unknown)"),
                    profile["sessions"].as_u64().unwrap_or(0),
                    yes_no(&profile["has_credentials"]),
                    yes_no(&profile["has_desktop_state"]),
                    active_tag(&profile["active"]),
                ));
            }
        }
    }

    out.push(String::new());
    out.push("Claude Code      the `claude` CLI's default login".to_string());
    let accounts = report["cli"]["accounts"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    if accounts.is_empty() {
        out.push(
            "  no named accounts — add one with `ai-usagebar account add <label>`".to_string(),
        );
    }
    for account in accounts {
        out.push(format!(
            "  {:<12} {:<28}{}",
            account["label"].as_str().unwrap_or("?"),
            account["email"].as_str().unwrap_or("(email unknown)"),
            active_tag(&account["active"]),
        ));
    }
    if report["cli"]["active_label"].is_null() && !accounts.is_empty() {
        out.push(
            "  note: the live CLI login belongs to no account listed here, so its \
             saved copies may be stale."
                .to_string(),
        );
    }

    let codex = report["codex"]["accounts"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    if !codex.is_empty() {
        out.push(String::new());
        out.push(format!(
            "Codex            {}",
            sanitize_untrusted_line(
                report["codex"]["default_path"]
                    .as_str()
                    .unwrap_or("~/.codex/auth.json")
            )
        ));
        for account in codex {
            out.push(format!(
                "  {:<12} {:<28}{}",
                sanitize_untrusted_line(account["label"].as_str().unwrap_or("?")),
                if account["signed_in"].as_bool().unwrap_or(false) {
                    "signed in"
                } else {
                    "not signed in"
                },
                active_tag(&account["active"]),
            ));
        }
        if report["codex"]["active_label"].is_null() {
            out.push(
                "  note: ~/.codex belongs to no account listed here; register it with \
                 `ai-usagebar account add <label> --codex --adopt-current`."
                    .to_string(),
            );
        }
    }
    out
}

fn yes_no(value: &serde_json::Value) -> &'static str {
    if value.as_bool().unwrap_or(false) {
        "yes"
    } else {
        "no"
    }
}

fn active_tag(value: &serde_json::Value) -> &'static str {
    if value.as_bool().unwrap_or(false) {
        "  [active]"
    } else {
        ""
    }
}

/// Capture a Claude Desktop account. Unlike the CLI half, this cannot happen
/// quietly in the background: the app has one login slot, so the only way to
/// obtain a second account's credential is to sign it out and have the user
/// sign back in as the account being saved.
fn add_desktop(label: &str, email: Option<&str>, assume_yes: bool) -> i32 {
    let shown = sanitize_untrusted_line(label);
    if let Err(error) = crate::config::validate_account_label(label) {
        eprintln!("ai-usagebar account add: {}", printable(&error));
        return 1;
    }
    let config = match config_for_mutation(Config::load()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("ai-usagebar account add: {}", printable(&error));
            return 1;
        }
    };
    let paths = match Paths::resolve(&config.anthropic) {
        Ok(paths) if paths.available() => paths,
        Ok(paths) => {
            eprintln!(
                "ai-usagebar account add: no Claude Desktop app data at {} (macOS only)",
                sanitize_untrusted_path(&paths.data_dir)
            );
            return 1;
        }
        Err(error) => {
            eprintln!("ai-usagebar account add: {}", printable(&error));
            return 1;
        }
    };

    let profiles = claude_desktop::load_profiles(&paths.profiles_dir);
    let active = claude_desktop::active_account_uuid(&paths.config_json())
        .and_then(|uuid| claude_desktop::label_for_uuid(&profiles, &uuid).map(str::to_string));

    println!("Capturing a Claude Desktop account as {shown:?}.");
    println!("  The app will close and reopen at its login screen, where you sign in as the");
    println!("  account you want to save. Nothing else on this machine is touched.");
    match &active {
        Some(previous) => println!(
            "  Your current account ({previous:?}) is saved first, so switching back is intact."
        ),
        None => println!(
            "  Your current login is copied to {} first and restored if you cancel.",
            sanitize_untrusted_path(&paths.prelogin_dir())
        ),
    }
    if !assume_yes && !confirm("  Close Claude and start the login?") {
        println!("Aborted (pass -y to skip this prompt).");
        return 1;
    }
    // Cosmetic, and the only chance to ask: once the app is signed out this
    // process is polling, not reading stdin.
    let email = email
        .map(str::to_string)
        .or_else(|| ask("  E-mail for this account (optional, for display): "));
    println!("  Waiting for sign-in (up to five minutes); press Ctrl-C to cancel and restore.");

    let mut notes = Vec::new();
    let outcome = claude_desktop::capture::capture_profile(
        &paths,
        label,
        email.as_deref(),
        &claude_desktop::app::DesktopApp,
        claude_desktop::capture::WaitOpts::default(),
        &mut notes,
    );
    for note in &notes {
        println!("  note: {}", printable(&note));
    }
    match outcome {
        Err(error) => {
            eprintln!("ai-usagebar account add: {}", printable(&error));
            1
        }
        Ok(claude_desktop::capture::CaptureOutcome::TimedOut) => {
            eprintln!(
                "No login detected in time — your previous account was restored. \
                 Re-run when you are ready to sign in."
            );
            1
        }
        Ok(claude_desktop::capture::CaptureOutcome::Cancelled) => {
            eprintln!("Capture cancelled — your previous account was restored.");
            1
        }
        Ok(claude_desktop::capture::CaptureOutcome::AlreadySaved(existing)) => {
            println!(
                "That account is already saved as {existing:?} — nothing new to add. \
                 You are left signed into it."
            );
            0
        }
        Ok(claude_desktop::capture::CaptureOutcome::Captured(captured)) => {
            println!(
                "  seeded         {} session(s) and {} routine(s) from your other accounts",
                captured.seeded_sessions, captured.seeded_routines
            );
            println!();
            println!(
                "Added Claude Desktop account {label:?}. Switch to it with:\n\
                 \n  ai-usagebar account switch {label} --desktop\n"
            );
            0
        }
    }
}

struct SwitchArgs<'a> {
    label: &'a str,
    /// Switch the Codex login instead of either Claude identity.
    codex: bool,
    desktop: bool,
    cli: bool,
    dry_run: bool,
    yes: bool,
    force: bool,
    /// Routine ids an already-answered dialog confirmed for deletion. Non-empty
    /// means the decision is made and nothing is prompted.
    delete_conflict: Vec<String>,
    opts: SwitchOpts,
}

fn switch(args: &SwitchArgs) -> i32 {
    let config = match config_for_mutation(Config::load()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("ai-usagebar account switch: {}", printable(&error));
            return 1;
        }
    };
    if args.codex {
        return switch_codex(&config, args);
    }
    // Neither flag means both surfaces. A label that only exists on one side is
    // then a skip, not a failure: the two namespaces are independent and may
    // legitimately hold different sets of accounts.
    let both = !args.desktop && !args.cli;
    let mut failed = false;
    let mut acted = false;

    if args.desktop || both {
        match switch_desktop(&config, args, both) {
            Ok(true) => acted = true,
            Ok(false) => {}
            Err(error) => {
                eprintln!("ai-usagebar account switch: {}", printable(&error));
                failed = true;
            }
        }
    }
    if args.cli || both {
        if acted {
            println!();
        }
        match switch_cli(&config, args, both) {
            Ok(true) => acted = true,
            Ok(false) => {}
            Err(error) => {
                eprintln!("ai-usagebar account switch: {}", printable(&error));
                failed = true;
            }
        }
    }

    if !acted && !failed {
        eprintln!(
            "ai-usagebar account switch: nothing to do for {:?}. \
             Run `ai-usagebar account status` to see the known accounts.",
            args.label
        );
        return 1;
    }
    i32::from(failed)
}

/// `Ok(false)` means "this surface does not know that label, and the other one
/// might" — reported as a note rather than an error.
fn switch_desktop(config: &Config, args: &SwitchArgs, tolerant: bool) -> Result<bool> {
    let paths = Paths::resolve(&config.anthropic)?;
    if !paths.available() {
        if !tolerant {
            return Err(AppError::Other(format!(
                "no Claude Desktop app data at {} (macOS only)",
                sanitize_untrusted_path(&paths.data_dir)
            )));
        }
        return Ok(false);
    }

    // Keep planning and mutation in one process-wide transaction. Two menu or
    // terminal switches planned against the same live identity must not race.
    let _lock = crate::cache::acquire_lock(
        &paths.account_switch_lock(),
        claude_desktop::ACCOUNT_LOCK_TIMEOUT,
    )?;

    let plan = match claude_desktop::plan_switch(&paths, args.label, args.opts.clone()) {
        Ok(plan) => plan,
        Err(error) if tolerant => {
            println!("Claude Desktop   skipped: {}", printable(&error));
            return Ok(false);
        }
        Err(error) => return Err(error),
    };
    let mut plan = plan;
    print_plan(&plan);

    if args.dry_run {
        // Report the conflicts, but never ask: a dry run must not leave the
        // user having made a decision that was then thrown away.
        resolve_deletions(&paths, &mut plan, args, false);
        println!("  (dry run — nothing was changed)");
        return Ok(true);
    }
    resolve_deletions(&paths, &mut plan, args, std::io::stdin().is_terminal());
    if !args.yes
        && !confirm(&format!(
            "  Quit and relaunch the Claude Desktop app as {:?}?",
            plan.target.label
        ))
    {
        println!("  aborted (pass -y to skip this prompt)");
        return Ok(false);
    }

    let notes = claude_desktop::apply_switch(&paths, &plan, &claude_desktop::app::DesktopApp)?;
    for note in &notes {
        println!("  note: {}", printable(&note));
    }
    println!(
        "  switched — the app is reopening as {:?}.",
        plan.target.label
    );
    Ok(true)
}

/// How many conflicts to spell out before summarising the rest. A switch after
/// a big clean-up should not scroll the decision off the screen.
const DELETION_PREVIEW: usize = 10;

/// Ask what to do about schedules an account deleted that others still hold.
///
/// Deleting is deliberately reachable only from an answered prompt: `-y` skips
/// the quit confirmation, but must not silently erase routines, and a
/// non-interactive run (the menu bar's subprocess, a pipe) keeps everything and
/// says so. Keeping is always the recoverable choice — the task simply comes
/// back, and the prompt returns next time.
fn resolve_deletions(paths: &Paths, plan: &mut SwitchPlan, args: &SwitchArgs, interactive: bool) {
    if plan.deletions.is_empty() {
        return;
    }
    if !args.delete_conflict.is_empty() {
        // The caller already asked — the macOS menu bar's dialog, or a script
        // that listed `deletion_conflicts` from `account status --json`.
        plan.confirmed_deletions = authorized_deletions(&plan.deletions, &args.delete_conflict);
        println!(
            "  deletions       deleting {} of {} conflict(s) everywhere, as chosen",
            plan.confirmed_deletions.len(),
            plan.deletions.len()
        );
        return;
    }
    let profiles = claude_desktop::load_profiles(&paths.profiles_dir);
    let name = |uuid: &str| {
        claude_desktop::label_for_uuid(&profiles, uuid)
            .unwrap_or(uuid)
            .to_string()
    };

    println!();
    println!(
        "Deleted elsewhere  {} item(s) deleted in one account, still present in another",
        plan.deletions.len()
    );
    for (index, candidate) in plan.deletions.iter().take(DELETION_PREVIEW).enumerate() {
        let others: Vec<String> = candidate.still_in.iter().map(|uuid| name(uuid)).collect();
        println!(
            "  {:>2}. {:<7} {:<34} deleted in {}, still in {}",
            index + 1,
            candidate.kind.label(),
            candidate.summary,
            name(&candidate.deleted_by),
            others.join(", ")
        );
    }
    if plan.deletions.len() > DELETION_PREVIEW {
        println!(
            "      … and {} more",
            plan.deletions.len() - DELETION_PREVIEW
        );
    }

    if !interactive {
        println!(
            "  Keeping all of them (no terminal to ask). Re-run the switch from a \
             terminal to decide."
        );
        return;
    }

    println!();
    println!("  [k] keep them all (default)      — they stay, and this asks again next time");
    println!("  [d] delete them everywhere       — removed from every account");
    println!("  [c] choose individually");
    println!(
        "      (a deleted chat loses only its index — the transcript in \
         ~/.claude/projects stays)"
    );
    let answer = ask("> ").unwrap_or_default().to_ascii_lowercase();
    match answer.as_str() {
        "d" | "delete" => {
            plan.confirmed_deletions = plan.deletions.iter().map(|c| c.key()).collect();
            println!(
                "  deleting {} item(s) everywhere",
                plan.confirmed_deletions.len()
            );
        }
        "c" | "choose" => choose_deletions_individually(plan, &name),
        _ => println!("  keeping all of them"),
    }
}

/// Which of this plan's deletions the caller's `--delete-conflict` keys
/// authorize.
///
/// Only keys naming a conflict *this* plan actually found are honoured. The
/// keys are opaque and carry the deleting account and the holders, so an answer
/// given against an older observation — a menu-bar dialog left open, a script
/// working from a previous `account status --json` — cannot authorize the
/// deletion of a later item that happens to reuse the same id. An unrecognised
/// key is dropped rather than treated as a match.
fn authorized_deletions(
    deletions: &[claude_desktop::merge::DeletionCandidate],
    requested: &[String],
) -> BTreeSet<claude_desktop::merge::DeletionKey> {
    let known: BTreeMap<String, claude_desktop::merge::DeletionKey> = deletions
        .iter()
        .map(|candidate| (candidate.external_key(), candidate.key()))
        .collect();
    requested
        .iter()
        .filter_map(|key| known.get(key).cloned())
        .collect()
}

/// Read a "numbers to KEEP" answer as a set of 1-based indices.
///
/// `Err` carries every token that names nothing in the list, and the caller
/// keeps everything when it does. Acting on the readable half of a mistyped
/// answer would delete whatever the unreadable half meant to save, and guessing
/// which item that was is not worth erasing one over.
fn parse_keep_list(
    answer: &str,
    count: usize,
) -> std::result::Result<BTreeSet<usize>, Vec<String>> {
    let valid = 1..=count;
    let unknown: Vec<String> = answer
        .split_whitespace()
        .filter(|token| !matches!(token.parse::<usize>(), Ok(n) if valid.contains(&n)))
        .map(str::to_string)
        .collect();
    if !unknown.is_empty() {
        return Err(unknown);
    }
    Ok(answer
        .split_whitespace()
        .filter_map(|token| token.parse::<usize>().ok())
        .collect())
}

/// Pick which to keep by number; everything unlisted goes. Asking for the
/// keepers rather than the doomed makes the destructive answer the one you have
/// to type deliberately, and a blank line the harmless one.
fn choose_deletions_individually(plan: &mut SwitchPlan, name: &impl Fn(&str) -> String) {
    println!();
    for (index, candidate) in plan.deletions.iter().enumerate() {
        println!(
            "  {:>2}. {:<34} deleted in {}",
            index + 1,
            candidate.summary,
            name(&candidate.deleted_by)
        );
    }
    println!();
    println!("  Numbers to KEEP, space separated (blank = keep none, deletes all):");
    let picked = ask("> ").unwrap_or_default();
    let keep = match parse_keep_list(&picked, plan.deletions.len()) {
        Ok(keep) => keep,
        Err(unknown) => {
            println!("  {unknown:?} is not in the list — keeping everything instead.");
            return;
        }
    };
    plan.confirmed_deletions = plan
        .deletions
        .iter()
        .enumerate()
        .filter(|(index, _)| !keep.contains(&(index + 1)))
        .map(|(_, candidate)| candidate.key())
        .collect();
    println!(
        "  keeping {}, deleting {} everywhere",
        keep.len(),
        plan.confirmed_deletions.len()
    );
}

fn print_plan(plan: &SwitchPlan) {
    for line in plan_lines(plan) {
        println!("{line}");
    }
}

/// Render what a switch would do, before anything is touched. Separate from
/// printing it because this is the text a user reads to decide whether to go
/// ahead with a destructive operation: it has to be exact about what is
/// skipped, what is only kept locally, and whether a rollback exists.
fn plan_lines(plan: &SwitchPlan) -> Vec<String> {
    let mut out = Vec::new();
    let email = plan.target.email.as_deref().unwrap_or("email unknown");
    out.push(format!(
        "Claude Desktop   → {} ({email})",
        plan.target.label
    ));
    if let Some(outgoing) = &plan.outgoing {
        out.push(format!(
            "  saving          {outgoing}'s credential and browser state first"
        ));
    }
    match plan.target.org_uuid {
        Some(_) => {
            let (new_routines, edited_routines, conflicts) =
                plan.scheduled.as_ref().map_or((0, 0, 0), |merge| {
                    (merge.added, merge.updated, merge.conflicts)
                });
            out.push(format!(
                "  history         {} new + {} refreshed session(s)",
                plan.sessions.copied.len(),
                plan.sessions.updated.len(),
            ));
            out.push(format!(
                "  routines        {new_routines} new + {edited_routines} edited elsewhere"
            ));
            if conflicts > 0 {
                out.push(format!(
                    "  routine conflicts {conflicts} kept local (edit the desired copy to resolve)"
                ));
            }
        }
        None => {
            out.push("  history         skipped (no org recorded for this account yet)".to_string())
        }
    }
    out.push("  credential      swap to the saved Desktop login".to_string());
    out.push(format!(
        "  browser state   {}",
        if plan.restores_desktop_state {
            "restore this account's cookies and local storage"
        } else {
            "none saved yet"
        }
    ));
    if !plan.opts.keep_bridge {
        out.push("  remote bridge   clear (a stale session id breaks /remote-control)".to_string());
    }
    if !plan.archive_members.is_empty() {
        out.push(format!(
            "  rollback        {}",
            sanitize_untrusted_path(&plan.archive)
        ));
    }
    out
}

fn switch_cli(config: &Config, args: &SwitchArgs, tolerant: bool) -> Result<bool> {
    let accounts = config.anthropic.all_accounts();
    if tolerant && !accounts.iter().any(|a| a.label == args.label) {
        println!(
            "Claude Code      skipped: no account {:?} configured",
            args.label
        );
        return Ok(false);
    }
    let home = cli_account::home_claude_json()?;
    let outcome = cli_account::switch_cli_account(
        &home,
        &accounts,
        args.label,
        CliSwitchOpts {
            force: args.force,
            dry_run: args.dry_run,
        },
        &KeychainStore,
    )?;

    println!("Claude Code      → {}", args.label);
    match outcome {
        CliSwitchOutcome::AlreadyActive => {
            println!("  already the CLI's default login; nothing to do");
        }
        CliSwitchOutcome::RemovedDuplicate => {
            println!("  already active; removed its redundant named credential copy");
        }
        CliSwitchOutcome::WouldRemoveDuplicate => {
            println!("  would remove its redundant named credential copy");
            println!("  (dry run — nothing was changed)");
        }
        CliSwitchOutcome::RepairedActive => {
            println!("  repaired the empty default credential slot from its saved login");
        }
        CliSwitchOutcome::WouldSwitch { outgoing } => {
            print_cli_capture(outgoing.as_deref());
            println!("  (dry run — nothing was changed)");
        }
        CliSwitchOutcome::Switched { outgoing } => {
            // Same reason as the Codex switch: the unnamed account's cache is
            // keyed by the default login slot, which now holds someone else.
            if let Ok(cache) = crate::cache::Cache::for_vendor("anthropic") {
                cache.forget();
            }
            print_cli_capture(outgoing.as_deref());
            println!(
                "  switched — plain `claude` now signs in as {:?}.",
                args.label
            );
        }
    }
    Ok(true)
}

fn print_cli_capture(outgoing: Option<&str>) {
    match outgoing {
        Some(label) => println!(
            "  saving          {}'s credential back into its own account",
            sanitize_untrusted_line(label)
        ),
        None => println!("  saving          nothing to save (--force discarded the live login)"),
    }
}

fn confirm(prompt: &str) -> bool {
    matches!(
        ask(&format!("{prompt} [y/N] "))
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "y" | "yes"
    )
}

/// One line from the terminal, or `None` when there isn't one — piped input and
/// the menu bar's subprocess both land here, and neither can answer.
fn ask(prompt: &str) -> Option<String> {
    use std::io::IsTerminal;

    if !std::io::stdin().is_terminal() {
        return None;
    }
    print!("{prompt}");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).ok()?;
    let answer = answer.trim().to_string();
    (!answer.is_empty()).then_some(answer)
}

fn add(label: &str, login: bool) -> i32 {
    let shown = sanitize_untrusted_line(label);
    let registration = match register(label) {
        Ok(registration) => registration,
        Err(error) => {
            eprintln!(
                "ai-usagebar account: could not add {shown:?}: {}",
                printable(&error)
            );
            return 1;
        }
    };

    if registration.already_existed {
        println!(
            "Claude account {shown:?} is already configured in {}.",
            sanitize_untrusted_path(&registration.config_path)
        );
    } else {
        println!(
            "Added Claude account {shown:?} to {}.",
            sanitize_untrusted_path(&registration.config_path)
        );
        println!(
            "  credentials_path = {}",
            sanitize_untrusted_line(&registration.credential_display)
        );
    }
    if !registration.anthropic_enabled {
        println!("  note: [anthropic] is disabled; set enabled = true for this account to appear.");
    }
    println!();

    if !registration.supports_scoped_login() {
        if login {
            eprintln!(
                "Automatic login requires this account's credentials_path to end in \
                 .credentials.json; it currently points to {}. Update that entry or \
                 keep managing its credential file manually.",
                sanitize_untrusted_path(&registration.credential_file)
            );
            return 1;
        }
        println!("Registration kept unchanged; interactive login was not requested.");
        return 0;
    }

    if !login {
        print!("{}", manual_login_hint(&registration.account_dir));
        return 0;
    }

    // After a CLI account has been moved into the default Keychain slot, a
    // scoped login for that same active label would recreate a second copy of
    // its rotating refresh-token lineage. Reauthenticate it in the one live
    // slot instead, or switch away before recreating its named slot.
    #[cfg(target_os = "macos")]
    if cli_label_is_active(&registration.config_path, label) {
        eprintln!(
            "Cannot open an isolated login for {label:?} while it is the active plain `claude` \
             login; that would duplicate its rotating credential. Run plain `claude` to \
             reauthenticate it, or switch the CLI to another account first."
        );
        return 1;
    }

    println!(
        "Opening `claude` for {label:?} with an isolated CLAUDE_CONFIG_DIR; your \
         default Claude login is untouched."
    );
    println!();
    match login_claude_account(&registration.account_dir) {
        LoginOutcome::NotFound => {
            eprintln!("`claude` was not found on PATH. The account remains registered.\n");
            eprint!("{}", manual_login_hint(&registration.account_dir));
            1
        }
        LoginOutcome::Failed(code) => {
            eprintln!(
                "`claude` exited with status {code}. The account remains registered; retry with:\n"
            );
            eprint!("{}", manual_login_hint(&registration.account_dir));
            1
        }
        LoginOutcome::Ok => {
            // Touch metadata only: rewriting the pre-login contents here would
            // clobber config edits made while the interactive command ran.
            if let Err(error) = restamp_config(&registration.config_path) {
                eprintln!(
                    "warning: login finished, but config.toml could not be touched for live reload: {}",
                    printable(&error)
                );
            }
            println!();
            println!(
                "`claude` finished for {label:?}; the menu bar / TUI will refresh momentarily."
            );
            0
        }
    }
}

#[cfg(target_os = "macos")]
fn cli_label_is_active(config_path: &Path, label: &str) -> bool {
    let Ok(config) = Config::load_from(config_path) else {
        return false;
    };
    let Ok(home) = cli_account::home_claude_json() else {
        return false;
    };
    cli_account::resolve_active_label(&home, &config.anthropic.all_accounts()).as_deref()
        == Some(label)
}

enum LoginOutcome {
    Ok,
    Failed(i32),
    NotFound,
}

fn claude_login_command(account_dir: &Path) -> std::process::Command {
    let mut command = std::process::Command::new("claude");
    command.env("CLAUDE_CONFIG_DIR", account_dir);
    for var in crate::vendor::vendor_secret_env_vars_to_remove(&[]) {
        command.env_remove(var);
    }
    command
}

fn login_claude_account(account_dir: &Path) -> LoginOutcome {
    let mut command = claude_login_command(account_dir);

    match command.status() {
        Ok(status) if status.success() => LoginOutcome::Ok,
        Ok(status) => LoginOutcome::Failed(status.code().unwrap_or(-1)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => LoginOutcome::NotFound,
        Err(_) => LoginOutcome::Failed(-1),
    }
}

fn register(label: &str) -> Result<Registered> {
    let config_path = crate::config::resolved_path()
        .or_else(crate::config::default_path)
        .ok_or_else(|| {
            AppError::Other("could not resolve a config.toml path (no home directory?)".into())
        })?;
    let home = crate::cache::home_dir().ok();
    register_at(&config_path, label, home.as_deref())
}

fn register_at(config_path: &Path, label: &str, home: Option<&Path>) -> Result<Registered> {
    // Honor an existing explicit or accounts_dir-discovered account. In
    // particular, do not send a re-login to a different default directory.
    let (existing, anthropic_enabled) = if config_path.exists() {
        let config = Config::load_from(config_path)?;
        let existing = config
            .anthropic
            .all_accounts()
            .into_iter()
            .find(|account| account.label == label);
        (existing, config.anthropic.enabled)
    } else {
        (None, true)
    };
    let already_existed = existing.is_some();
    let credential_file = existing.map_or_else(
        || crate::config::default_account_credentials_path(config_path, label),
        |account| account.credentials_path,
    );
    let account_dir = credential_file
        .parent()
        .ok_or_else(|| AppError::Other("account credentials path has no parent directory".into()))?
        .to_path_buf();
    let credential_display = home.map_or_else(
        || credential_file.display().to_string(),
        |home| crate::config::tildify(&credential_file, home),
    );

    let prepare_directory = || -> Result<()> {
        let directory_was_missing = !account_dir.exists();
        std::fs::create_dir_all(&account_dir)
            .map_err(|error| AppError::io_at(&account_dir, error))?;
        if !already_existed || directory_was_missing {
            restrict_account_dir(&account_dir)?;
        }
        Ok(())
    };
    if !already_existed {
        // Validate against the locked document before creating a directory
        // that accounts_dir could discover even if registration failed.
        crate::config::edit_config_document(config_path, |doc| {
            crate::config::add_anthropic_account_to_doc(doc, label, &credential_display)?;
            prepare_directory()
        })?;
    } else if credential_file.file_name().and_then(|name| name.to_str())
        == Some(".credentials.json")
    {
        prepare_directory()?;
    }

    Ok(Registered {
        config_path: config_path.to_path_buf(),
        credential_file,
        account_dir,
        credential_display,
        already_existed,
        anthropic_enabled,
    })
}

/// `account switch --codex`: move a Codex login into `~/.codex/auth.json`.
fn switch_codex(config: &Config, args: &SwitchArgs) -> i32 {
    use crate::openai::account::{SwitchOpts as CodexSwitchOpts, SwitchOutcome, switch_account};

    let outcome = codex_switch_slot(config).and_then(|default| {
        switch_account(
            &default,
            &config.openai.accounts,
            args.label,
            CodexSwitchOpts {
                force: args.force,
                dry_run: args.dry_run,
            },
        )
    });
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(error) => {
            eprintln!("ai-usagebar account switch: {}", printable(&error));
            return 1;
        }
    };
    let shown = sanitize_untrusted_line(args.label);
    println!("Codex            → {shown}");
    match outcome {
        SwitchOutcome::AlreadyActive => {
            println!("  already the active Codex login; nothing to do");
        }
        SwitchOutcome::WouldSwitch { outgoing } => {
            print_cli_capture(outgoing.as_deref());
            println!("  (dry run — nothing was changed)");
        }
        SwitchOutcome::Switched { outgoing } => {
            // The unnamed account's cache is keyed by the default slot, not by
            // who is signed in there, so it now holds the previous login's
            // usage. Named accounts keep their own caches.
            if let Ok(cache) = crate::cache::Cache::for_vendor("openai") {
                cache.forget();
            }
            print_cli_capture(outgoing.as_deref());
            println!(
                "  switched — the Codex CLI, desktop app and IDE extension now sign in as {shown:?}; \
                 restart any Codex session that was already open."
            );
        }
    }
    0
}

struct RegisteredCodex {
    config_path: PathBuf,
    auth_path: PathBuf,
    display: String,
    already_existed: bool,
}

enum CodexLoginOutcome {
    Ok,
    Failed(i32),
    NotFound,
    StartFailed(std::io::Error),
}

/// `account add <label> --codex`: register the account, then either adopt the
/// live `~/.codex` login or sign a new one in under the account's own
/// `CODEX_HOME`.
fn add_codex(label: &str, login: bool, adopt: bool) -> i32 {
    let config_path = crate::config::resolved_path().or_else(crate::config::default_path);
    let home = crate::cache::home_dir();
    let (config, home) = match (config_path, home) {
        (Some(config), Ok(home)) => (config, home),
        (None, _) => {
            let shown = sanitize_untrusted_line(label);
            eprintln!(
                "ai-usagebar account: could not add Codex account {shown:?}: \
                 could not resolve a config.toml path (no home directory?)"
            );
            return 1;
        }
        (_, Err(error)) => {
            let shown = sanitize_untrusted_line(label);
            eprintln!(
                "ai-usagebar account: could not add Codex account {shown:?}: {}",
                printable(&error)
            );
            return 1;
        }
    };
    add_codex_at(&config, &home, label, login, adopt, run_codex_login)
}

fn add_codex_at(
    config_path: &Path,
    home: &Path,
    label: &str,
    login: bool,
    adopt: bool,
    run_login: impl FnOnce(&Path) -> CodexLoginOutcome,
) -> i32 {
    let shown = sanitize_untrusted_line(label);
    let registration = match register_codex_at(config_path, label, home) {
        Ok(registration) => registration,
        Err(error) => {
            eprintln!(
                "ai-usagebar account: could not add Codex account {shown:?}: {}",
                printable(&error)
            );
            return 1;
        }
    };
    if registration.already_existed {
        println!(
            "Codex account {shown:?} is already configured in {}.",
            sanitize_untrusted_path(&registration.config_path)
        );
    } else {
        println!(
            "Added Codex account {shown:?} to {}.",
            sanitize_untrusted_path(&registration.config_path)
        );
        println!(
            "  codex_auth_path = {}",
            sanitize_untrusted_line(&registration.display)
        );
    }
    println!();

    let codex_home = registration
        .auth_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let default_auth_path = home.join(".codex").join("auth.json");
    if adopt {
        let adopted = Config::load_from(&registration.config_path).and_then(|config| {
            let default = codex_switch_slot_with(&config, default_auth_path)?;
            let account = config
                .openai
                .accounts
                .iter()
                .find(|account| account.label == label)
                .ok_or_else(|| AppError::Other(format!("{label:?} vanished from config.toml")))?;
            crate::openai::account::adopt_current(&default, &config.openai.accounts, account)
        });
        return match adopted {
            Ok(()) => {
                println!(
                    "The current Codex login is now {shown:?}; `account switch <label> --codex` \
                     saves it here before switching away."
                );
                0
            }
            Err(error) => {
                eprintln!(
                    "ai-usagebar account: could not adopt the current Codex login: {}",
                    printable(&error)
                );
                1
            }
        };
    }
    let login_command = format!(
        "CODEX_HOME='{}' codex login",
        sanitize_untrusted_path(&codex_home).replace('\'', "'\\''")
    );
    if !login {
        println!("Sign in later with:\n\n  {login_command}\n");
        return 0;
    }

    // After a Codex account has been adopted or switched into the default
    // `auth.json` slot, an isolated `CODEX_HOME` login for that same active
    // label would create a second live copy of its rotating refresh token and
    // block subsequent switches. Reauthenticate it in the default slot instead,
    // or switch Codex to another account first.
    if codex_label_is_active(&registration.config_path, &default_auth_path, label) {
        eprintln!(
            "Cannot open an isolated login for {shown:?} while it is the active Codex login; \
             that would leave two live copies of its rotating credential. Run plain \
             `codex login` to reauthenticate it, or switch Codex to another account first."
        );
        return 1;
    }

    println!("Opening `codex login` for {shown:?}; your default Codex login is untouched.");
    println!();
    match run_login(&codex_home) {
        CodexLoginOutcome::Ok => {
            let _ = restamp_config(&registration.config_path);
            0
        }
        CodexLoginOutcome::Failed(code) => {
            eprintln!(
                "`codex login` exited with status {code}. The account remains registered; retry with:\n\n  {login_command}\n"
            );
            1
        }
        CodexLoginOutcome::NotFound => {
            eprintln!(
                "`codex` was not found on PATH. The account remains registered; sign in with:\n\n  {login_command}\n"
            );
            1
        }
        CodexLoginOutcome::StartFailed(error) => {
            eprintln!("could not start `codex login`: {}", printable(&error));
            1
        }
    }
}

fn codex_label_is_active(config_path: &Path, default_path: &Path, label: &str) -> bool {
    let Ok(config) = Config::load_from(config_path) else {
        return false;
    };
    let default = config
        .openai
        .codex_auth_path
        .as_deref()
        .unwrap_or(default_path);
    crate::openai::account::resolve_active_label(default, &config.openai.accounts).as_deref()
        == Some(label)
}

fn run_codex_login(codex_home: &Path) -> CodexLoginOutcome {
    match codex_login_command(codex_home).status() {
        Ok(status) if status.success() => CodexLoginOutcome::Ok,
        Ok(status) => CodexLoginOutcome::Failed(status.code().unwrap_or(-1)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => CodexLoginOutcome::NotFound,
        Err(error) => CodexLoginOutcome::StartFailed(error),
    }
}

fn codex_login_command(codex_home: &Path) -> std::process::Command {
    let mut command = std::process::Command::new("codex");
    command.arg("login").env("CODEX_HOME", codex_home);
    for var in crate::vendor::vendor_secret_env_vars_to_remove(&[]) {
        command.env_remove(var);
    }
    command
}

fn register_codex_at(config_path: &Path, label: &str, home: &Path) -> Result<RegisteredCodex> {
    let existing = if config_path.exists() {
        Config::load_from(config_path)?
            .openai
            .accounts
            .into_iter()
            .find(|account| account.label == label)
    } else {
        None
    };
    let already_existed = existing.is_some();
    let auth_path = existing.map_or_else(
        || crate::config::default_codex_auth_path(home, label),
        |account| account.codex_auth_path,
    );
    let display = crate::config::tildify(&auth_path, home);
    if !already_existed {
        let dir = auth_path
            .parent()
            .ok_or_else(|| AppError::Other("codex_auth_path has no parent directory".into()))?;
        // Validate the label and locked document before creating `~/.codex-<label>`,
        // matching Claude's `register_at` so rejected or path-separator labels never
        // touch the filesystem.
        crate::config::edit_config_document(config_path, |doc| {
            crate::config::add_openai_account_to_doc(doc, label, &display)?;
            if !dir.exists() {
                std::fs::create_dir_all(dir).map_err(|error| AppError::io_at(dir, error))?;
                restrict_account_dir(dir)?;
            }
            Ok(())
        })?;
    }
    Ok(RegisteredCodex {
        config_path: config_path.to_path_buf(),
        auth_path,
        display,
        already_existed,
    })
}

/// `account add <label> --adopt-current`: register a Claude account for the
/// login plain `claude` already uses, without signing in again.
fn adopt_claude(label: &str) -> i32 {
    let shown = sanitize_untrusted_line(label);
    let registration = match register(label) {
        Ok(registration) => registration,
        Err(error) => {
            eprintln!(
                "ai-usagebar account: could not add {shown:?}: {}",
                printable(&error)
            );
            return 1;
        }
    };
    if !registration.already_existed {
        println!(
            "Added Claude account {shown:?} to {}.",
            sanitize_untrusted_path(&registration.config_path)
        );
    }
    let adopted = Config::load_from(&registration.config_path).and_then(|config| {
        let accounts = config.anthropic.all_accounts();
        let account = accounts
            .iter()
            .find(|account| account.label == label)
            .ok_or_else(|| AppError::Other(format!("{label:?} vanished from config.toml")))?;
        cli_account::adopt_current(
            &cli_account::home_claude_json()?,
            &accounts,
            account,
            &KeychainStore,
        )
    });
    match adopted {
        Ok(()) => {
            println!(
                "The current `claude` login is now {shown:?}; `account switch <label>` saves it \
                 here before switching away."
            );
            0
        }
        Err(error) => {
            eprintln!(
                "ai-usagebar account: could not adopt the current Claude login: {}",
                printable(&error)
            );
            1
        }
    }
}

fn restamp_config(path: &Path) -> Result<()> {
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|error| AppError::io_at(path, error))?;
    let times = std::fs::FileTimes::new().set_modified(std::time::SystemTime::now());
    file.set_times(times)
        .map_err(|error| AppError::io_at(path, error))
}

#[cfg(unix)]
fn restrict_account_dir(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
        .map_err(|error| AppError::io_at(path, error))
}

#[cfg(not(unix))]
fn restrict_account_dir(_path: &Path) -> Result<()> {
    Ok(())
}

fn manual_login_hint(account_dir: &Path) -> String {
    format!(
        "Sign in later with:\n\n  {}\n\nThe account appears automatically after login.\n",
        shell_login_command(account_dir)
    )
}

#[cfg(not(windows))]
fn shell_login_command(account_dir: &Path) -> String {
    let escaped = account_dir.display().to_string().replace('\'', "'\\''");
    format!("CLAUDE_CONFIG_DIR='{escaped}' claude")
}

#[cfg(windows)]
fn shell_login_command(account_dir: &Path) -> String {
    let escaped = account_dir.display().to_string().replace('\'', "''");
    format!("$env:CLAUDE_CONFIG_DIR = '{escaped}'; claude")
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::claude_desktop::merge::{ConflictKind, DeletionCandidate};

    fn candidate(id: &str, deleted_by: &str, still_in: &[&str]) -> DeletionCandidate {
        DeletionCandidate {
            kind: ConflictKind::Chat,
            id: id.to_string(),
            deleted_by: deleted_by.to_string(),
            still_in: still_in.iter().map(|s| s.to_string()).collect(),
            summary: format!("chat {id}"),
        }
    }

    fn rendered(report: serde_json::Value) -> String {
        status_lines(&report).join("\n")
    }

    fn plan_fixture() -> SwitchPlan {
        SwitchPlan {
            target: claude_desktop::ProfileMeta {
                label: "work".into(),
                email: Some("w@example.test".into()),
                account_uuid: "acct-1".into(),
                org_uuid: Some("org-1".into()),
                has_credentials: true,
                has_desktop_state: true,
            },
            outgoing: Some("personal".into()),
            sessions: Default::default(),
            scheduled: None,
            tokens: claude_desktop::SavedTokens {
                token_cache: Some("{}".into()),
                token_cache_v2: Some("{}".into()),
            },
            archive: std::path::PathBuf::from("/archives/rollback.tar"),
            archive_members: vec!["a".into()],
            restores_desktop_state: true,
            opts: Default::default(),
            deletions: Vec::new(),
            confirmed_deletions: Default::default(),
            prior_synced: Default::default(),
        }
    }

    #[test]
    fn a_plan_names_the_target_the_outgoing_account_and_the_rollback() {
        let out = plan_lines(&plan_fixture()).join("\n");

        assert!(out.contains("work (w@example.test)"), "{out}");
        assert!(
            out.contains("saving          personal's credential"),
            "{out}"
        );
        assert!(out.contains("restore this account's cookies"), "{out}");
        assert!(
            out.contains("rollback        /archives/rollback.tar"),
            "{out}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn plan_lines_sanitizes_untrusted_archive_path() {
        let mut plan = plan_fixture();
        plan.archive = PathBuf::from("/archives/\x1b[2Krollback.tar");
        let out = plan_lines(&plan).join("\n");
        assert!(!out.contains('\u{1b}'), "escape sequence leaked: {out}");
        assert!(
            out.contains("rollback        /archives/[2Krollback.tar"),
            "{out}"
        );
    }

    /// Without an org there is no history folder to merge into, so the plan
    /// must say the history step is skipped rather than quietly claim zero
    /// sessions were copied — those read the same to a user and mean very
    /// different things.
    #[test]
    fn a_plan_without_an_org_says_history_is_skipped_not_empty() {
        let mut plan = plan_fixture();
        plan.target.org_uuid = None;

        let out = plan_lines(&plan).join("\n");

        assert!(out.contains("skipped (no org recorded"), "{out}");
        assert!(!out.contains("new + 0 refreshed"), "{out}");
    }

    /// Nothing saved yet, no rollback to offer, and no previous account to
    /// preserve: every optional line has to be absent rather than empty.
    #[test]
    fn a_plan_omits_the_lines_that_do_not_apply() {
        let mut plan = plan_fixture();
        plan.outgoing = None;
        plan.restores_desktop_state = false;
        plan.archive_members.clear();

        let out = plan_lines(&plan).join("\n");

        assert!(!out.contains("saving"), "{out}");
        assert!(!out.contains("rollback"), "{out}");
        assert!(out.contains("none saved yet"), "{out}");
    }

    /// A routine edited in two accounts is kept local rather than merged, and
    /// the count only appears when there is one — a "0 kept local" line reads
    /// like something went wrong.
    #[test]
    fn routine_conflicts_are_reported_only_when_there_are_some() {
        let mut plan = plan_fixture();
        plan.scheduled = Some(claude_desktop::merge::ScheduledMerge {
            target: std::path::PathBuf::from("/scheduled.json"),
            bytes: Vec::new(),
            added: 2,
            updated: 1,
            conflicts: 3,
            canonical_routines: Default::default(),
        });

        let out = plan_lines(&plan).join("\n");
        assert!(
            out.contains("routines        2 new + 1 edited elsewhere"),
            "{out}"
        );
        assert!(out.contains("routine conflicts 3 kept local"), "{out}");

        plan.scheduled.as_mut().unwrap().conflicts = 0;
        assert!(!plan_lines(&plan).join("\n").contains("routine conflicts"));
    }

    /// The bridge line describes a *destructive* default — the stale session id
    /// is cleared unless the user opted out — so it must track the flag.
    #[test]
    fn the_bridge_line_tracks_the_keep_bridge_flag() {
        let mut plan = plan_fixture();
        assert!(
            plan_lines(&plan)
                .join("\n")
                .contains("remote bridge   clear"),
            "clearing is the default and must be announced"
        );

        plan.opts.keep_bridge = true;
        assert!(!plan_lines(&plan).join("\n").contains("remote bridge"));
    }

    /// `usage_accounts` is what the standalone macOS menu bar builds its
    /// Claude list from, and that menu bar does not apply
    /// `[ui] hidden_accounts`. Emptied by the key, the list would make its
    /// `show_default_account` rule show (and fetch) the default entry again.
    #[test]
    fn status_usage_accounts_are_listed_before_hidden_accounts_applies() {
        let mut config = Config::default();
        config.anthropic.show_default_account = false;
        config.anthropic.accounts = vec![crate::config::AnthropicAccount {
            label: "work".into(),
            credentials_path: "/creds/work.json".into(),
        }];
        let desktop_labels = ["personal".to_string()];
        let listed = serde_json::json!([
            {"label": "work", "desktop": false},
            {"label": "personal", "desktop": true},
        ]);
        assert_eq!(
            serde_json::Value::from(claude_usage_accounts(&config, &desktop_labels)),
            listed
        );

        config.ui.hidden_accounts = vec!["anthropic@work".into(), "anthropic@personal".into()];
        // The TUI's own list has no Claude tab left.
        assert!(
            crate::tui::app::tabs_from_config(&config)
                .iter()
                .all(|tab| tab.vendor_id() != Some(crate::vendor::VendorId::Anthropic))
        );
        assert_eq!(
            serde_json::Value::from(claude_usage_accounts(&config, &desktop_labels)),
            listed
        );
    }

    #[test]
    fn status_reports_both_halves_and_marks_the_active_account() {
        let out = rendered(serde_json::json!({
            "desktop": {
                "data_dir": "/data",
                "profiles_dir": "/profiles",
                "profiles": [{
                    "label": "work", "email": "w@example.test", "sessions": 12,
                    "has_credentials": true, "has_desktop_state": false, "active": true,
                }],
            },
            "cli": {
                "active_label": "personal",
                "accounts": [{"label": "personal", "email": "p@example.test", "active": true}],
            },
        }));

        assert!(out.contains("Claude Desktop   /data"), "{out}");
        assert!(out.contains("work"), "{out}");
        assert!(out.contains("sessions=12"), "{out}");
        assert!(out.contains("creds=yes"), "{out}");
        assert!(out.contains("state=no"), "{out}");
        assert_eq!(out.matches("[active]").count(), 2, "{out}");
    }

    /// Desktop is macOS-only and the report is `null` elsewhere; the CLI half
    /// still has to render.
    #[test]
    fn status_without_desktop_still_reports_the_cli() {
        let out = rendered(serde_json::json!({
            "desktop": null,
            "cli": {"active_label": null, "accounts": []},
        }));

        assert!(out.contains("not found (macOS only)"), "{out}");
        assert!(out.contains("no named accounts"), "{out}");
    }

    /// Every field is absent. Nothing here may panic or invent a value — the
    /// report is assembled from a filesystem that can be in any state.
    #[test]
    fn status_fills_in_placeholders_rather_than_panicking_on_an_empty_report() {
        let out = rendered(serde_json::json!({
            "desktop": {"profiles": [{}]},
            "cli": {"accounts": [{}]},
        }));

        assert!(out.contains("Claude Desktop   ?"), "{out}");
        assert!(out.contains("(email unknown)"), "{out}");
        assert!(out.contains("sessions=0"), "{out}");
        assert!(out.contains("creds=no"), "{out}");
        assert!(
            !out.contains("[active]"),
            "absent must not read as active: {out}"
        );
    }

    /// The warning that matters: saved copies are stale when the live login is
    /// not one of the accounts listed. It must appear only when there *are*
    /// accounts to be stale — an empty list is a fresh install, not a problem.
    #[test]
    fn the_stale_copies_note_appears_only_when_an_unlisted_login_is_live() {
        let note = "saved copies may be stale";
        let with_accounts = serde_json::json!({
            "desktop": null,
            "cli": {"active_label": null, "accounts": [{"label": "work"}]},
        });
        assert!(rendered(with_accounts).contains(note));

        let live_login_is_listed = serde_json::json!({
            "desktop": null,
            "cli": {"active_label": "work", "accounts": [{"label": "work"}]},
        });
        assert!(!rendered(live_login_is_listed).contains(note));

        let fresh_install = serde_json::json!({
            "desktop": null,
            "cli": {"active_label": null, "accounts": []},
        });
        assert!(!rendered(fresh_install).contains(note));
    }

    #[test]
    fn only_keys_naming_a_current_conflict_authorize_a_deletion() {
        let deletions = vec![
            candidate("chat-a", "acct-1", &["acct-2"]),
            candidate("chat-b", "acct-1", &["acct-2"]),
        ];
        let asked_for = vec![deletions[1].external_key()];

        let confirmed = authorized_deletions(&deletions, &asked_for);

        assert_eq!(confirmed.len(), 1);
        assert!(confirmed.contains(&deletions[1].key()));
        assert!(
            !confirmed.contains(&deletions[0].key()),
            "authorizing one conflict must not authorize its neighbour"
        );
    }

    /// The key carries the account topology observed when the question was
    /// asked. A dialog left open while the accounts changed underneath answers
    /// about a conflict that no longer exists, and must delete nothing — even
    /// though an item with that same id is still in front of us.
    #[test]
    fn a_key_from_a_stale_observation_deletes_nothing() {
        let asked_when = [candidate("chat-a", "acct-1", &["acct-2"])];
        let answer = vec![asked_when[0].external_key()];
        // Same id, but a third account now holds a copy too.
        let now = [candidate("chat-a", "acct-1", &["acct-2", "acct-3"])];

        assert!(
            authorized_deletions(&now, &answer).is_empty(),
            "a verdict about an older topology must not carry over"
        );
    }

    #[test]
    fn an_unrecognised_key_is_dropped_rather_than_matched() {
        let deletions = [candidate("chat-a", "acct-1", &["acct-2"])];
        let confirmed = authorized_deletions(&deletions, &["not-a-key".to_string(), String::new()]);
        assert!(confirmed.is_empty());
    }

    #[test]
    fn a_keep_list_keeps_exactly_what_it_names() {
        assert_eq!(parse_keep_list("1 3", 3).unwrap(), BTreeSet::from([1, 3]));
        // Order and repetition do not matter; the answer is a set.
        assert_eq!(parse_keep_list("3 1 3", 3).unwrap(), BTreeSet::from([1, 3]));
        // Blank keeps nothing — the documented way to delete them all.
        assert!(parse_keep_list("   ", 3).unwrap().is_empty());
    }

    /// A typo here erases whatever the unreadable token meant to save, so the
    /// whole answer is refused rather than half-applied.
    #[test]
    fn a_keep_list_naming_anything_unknown_is_refused_whole() {
        for (answer, count) in [("1 x", 3), ("0", 3), ("4", 3), ("-1", 3), ("1.5", 3)] {
            let unknown = parse_keep_list(answer, count)
                .expect_err(&format!("{answer:?} should have been refused"));
            assert!(!unknown.is_empty(), "{answer:?}");
        }
        // Including when the readable half would have kept something: the
        // refusal has to win, or `2` gets deleted on behalf of a typo.
        assert_eq!(parse_keep_list("1 tow", 3).unwrap_err(), vec!["tow"]);
    }

    #[test]
    fn an_empty_list_accepts_only_an_empty_answer() {
        assert!(parse_keep_list("", 0).unwrap().is_empty());
        assert!(parse_keep_list("1", 0).is_err());
    }

    #[test]
    fn mutation_commands_never_fall_back_after_a_config_error() {
        let error = config_for_mutation(Err(AppError::Other("broken config".into())))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("refusing to change account state"),
            "{error}"
        );
        assert!(error.contains("broken config"), "{error}");
    }

    #[test]
    fn registration_uses_isolated_standard_layout() {
        let temporary = tempfile::TempDir::new().unwrap();
        let config_path = temporary.path().join("config.toml");
        let registration = register_at(&config_path, "work", Some(temporary.path())).unwrap();

        assert!(!registration.already_existed);
        assert_eq!(
            registration.credential_file,
            temporary.path().join("accounts/work/.credentials.json")
        );
        assert!(registration.supports_scoped_login());
        let written = std::fs::read_to_string(config_path).unwrap();
        assert!(written.contains("label = \"work\""));
        assert!(written.contains("credentials_path = \"~/accounts/work/.credentials.json\""));
    }

    #[test]
    fn registration_rejects_the_default_label_before_changing_anything() {
        let temporary = tempfile::TempDir::new().unwrap();
        let config_path = temporary.path().join("config.toml");
        let original = "[anthropic]\ndefault_label = \"  work  \"\n";
        std::fs::write(&config_path, original).unwrap();

        let Err(error) = register_at(&config_path, "work", None) else {
            panic!("registration accepted a label that would make config.toml unloadable");
        };
        assert!(error.to_string().contains("default_label"), "{error}");
        assert_eq!(std::fs::read_to_string(&config_path).unwrap(), original);
        assert!(!temporary.path().join("accounts/work").exists());

        // Match the case-sensitive comparison used when loading the file.
        register_at(&config_path, "Work", None).unwrap();
        let config = Config::load_from(&config_path).unwrap();
        assert_eq!(config.anthropic.accounts[0].label, "Work");
    }

    #[test]
    fn codex_registration_uses_a_codex_home_per_account() {
        let temporary = tempfile::TempDir::new().unwrap();
        let config_path = temporary.path().join("config.toml");
        let registration = register_codex_at(&config_path, "work", temporary.path()).unwrap();

        assert!(!registration.already_existed);
        assert_eq!(
            registration.auth_path,
            temporary.path().join(".codex-work/auth.json")
        );
        assert!(temporary.path().join(".codex-work").is_dir());
        let written = std::fs::read_to_string(&config_path).unwrap();
        assert!(written.contains("[[openai.accounts]]"), "{written}");
        assert!(
            written.contains("codex_auth_path = \"~/.codex-work/auth.json\""),
            "{written}"
        );

        let again = register_codex_at(&config_path, "work", temporary.path()).unwrap();
        assert!(again.already_existed);
        assert_eq!(std::fs::read_to_string(&config_path).unwrap(), written);
    }

    #[test]
    fn codex_registration_validates_label_before_creating_directories() {
        let temporary = tempfile::TempDir::new().unwrap();
        let config_path = temporary.path().join("config.toml");
        let keep = temporary.path().join("keep");
        std::fs::create_dir(&keep).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&keep, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        for bad in ["a/b", "x/../keep"] {
            assert!(register_codex_at(&config_path, bad, temporary.path()).is_err());
        }
        assert!(!config_path.exists());
        assert!(!temporary.path().join(".codex-a").exists());
        assert!(!temporary.path().join(".codex-x").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&keep).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o755);
        }
    }

    #[test]
    fn a_codex_switch_only_targets_the_file_codex_reads() {
        let codex_default = PathBuf::from("/home/me/.codex/auth.json");
        let mut config = Config::default();
        assert_eq!(
            codex_switch_slot_with(&config, codex_default.clone()).unwrap(),
            codex_default
        );
        config.openai.codex_auth_path = Some(codex_default.clone());
        assert_eq!(
            codex_switch_slot_with(&config, codex_default.clone()).unwrap(),
            codex_default
        );
        config.openai.codex_auth_path = Some(PathBuf::from("/tmp/mirror/auth.json"));
        let error = codex_switch_slot_with(&config, codex_default).unwrap_err();
        assert!(error.to_string().contains("codex_auth_path"), "{error}");
    }

    #[test]
    fn add_codex_refuses_isolated_login_while_account_is_active() {
        let temporary = tempfile::TempDir::new().unwrap();
        let home = temporary.path();
        let config_path = home.join("config.toml");
        let default_auth = home.join(".codex").join("auth.json");
        let work_auth = home.join(".codex-work").join("auth.json");
        let personal_auth = home.join(".codex-personal").join("auth.json");
        let work_login = r#"{"tokens":{"account_id":"acct-work"}}"#;

        std::fs::create_dir_all(default_auth.parent().unwrap()).unwrap();
        std::fs::write(&default_auth, work_login).unwrap();
        std::fs::write(
            &config_path,
            format!(
                "[[openai.accounts]]\nlabel = \"work\"\ncodex_auth_path = {:?}\n\n\
                 [[openai.accounts]]\nlabel = \"personal\"\ncodex_auth_path = {:?}\n",
                work_auth.display().to_string(),
                personal_auth.display().to_string()
            ),
        )
        .unwrap();

        let adopt_exit = add_codex_at(&config_path, home, "work", false, true, |_| {
            panic!("adopt must not run isolated login")
        });
        assert_eq!(adopt_exit, 0);

        let mut login_called = false;
        let active_exit = add_codex_at(&config_path, home, "work", true, false, |_| {
            login_called = true;
            CodexLoginOutcome::Ok
        });
        assert_eq!(active_exit, 1);
        assert!(!login_called);
        assert!(!work_auth.exists());

        let mut no_login_called = false;
        let no_login_exit = add_codex_at(&config_path, home, "work", false, false, |_| {
            no_login_called = true;
            CodexLoginOutcome::Ok
        });
        assert_eq!(no_login_exit, 0);
        assert!(!no_login_called);

        let mut login_dir = None;
        let inactive_exit = add_codex_at(&config_path, home, "personal", true, false, |dir| {
            login_dir = Some(dir.to_path_buf());
            CodexLoginOutcome::Ok
        });
        assert_eq!(inactive_exit, 0);
        assert_eq!(login_dir.as_deref(), personal_auth.parent());
    }

    #[test]
    fn codex_label_is_active_respects_configured_codex_auth_path() {
        let temporary = tempfile::TempDir::new().unwrap();
        let home = temporary.path();
        let config_path = home.join("config.toml");
        let default_auth = home.join(".codex").join("auth.json");
        let custom_dir = home.join("custom");
        let custom_default = custom_dir.join("auth.json");
        let work_dir = home.join(".codex-work");
        let work_auth = work_dir.join("auth.json");
        let work_login = r#"{"tokens":{"account_id":"acct-work"}}"#;
        let other_login = r#"{"tokens":{"account_id":"acct-other"}}"#;

        std::fs::create_dir_all(&custom_dir).unwrap();
        std::fs::write(&custom_default, work_login).unwrap();
        std::fs::create_dir_all(&work_dir).unwrap();
        std::fs::write(
            work_dir.join(".auth.json.ai-usagebar-account.json"),
            r#"{"account_id":"acct-work"}"#,
        )
        .unwrap();
        std::fs::write(
            &config_path,
            format!(
                "[openai]\ncodex_auth_path = {:?}\n\n\
                 [[openai.accounts]]\nlabel = \"work\"\ncodex_auth_path = {:?}\n",
                custom_default.display().to_string(),
                work_auth.display().to_string()
            ),
        )
        .unwrap();

        assert!(codex_label_is_active(&config_path, &default_auth, "work"));
        assert!(!codex_label_is_active(
            &config_path,
            &default_auth,
            "personal"
        ));

        std::fs::write(&custom_default, other_login).unwrap();
        assert!(!codex_label_is_active(&config_path, &default_auth, "work"));
    }

    #[test]
    fn status_lines_list_codex_accounts_and_flag_an_unmanaged_login() {
        let report = serde_json::json!({
            "desktop": null,
            "cli": {"accounts": [], "active_label": null},
            "codex": {
                "default_path": "/home/me/.codex/auth.json",
                "active_label": null,
                "accounts": [{"label": "work", "signed_in": true, "active": false}],
            },
        });
        let lines = status_lines(&report).join("\n");
        assert!(
            lines.contains("Codex            /home/me/.codex/auth.json"),
            "{lines}"
        );
        assert!(lines.contains("work"), "{lines}");
        assert!(lines.contains("--adopt-current"), "{lines}");
    }

    #[cfg(unix)]
    #[test]
    fn registration_restricts_the_account_directory() {
        use std::os::unix::fs::PermissionsExt;

        let temporary = tempfile::TempDir::new().unwrap();
        let config_path = temporary.path().join("config.toml");
        let registration = register_at(&config_path, "work", None).unwrap();
        let mode = std::fs::metadata(registration.account_dir)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700);
    }

    #[test]
    fn existing_account_keeps_its_configured_path() {
        let temporary = tempfile::TempDir::new().unwrap();
        let config_path = temporary.path().join("config.toml");
        let credentials = temporary.path().join("custom/work.json");
        std::fs::write(
            &config_path,
            format!(
                "[[anthropic.accounts]]\nlabel = \"work\"\ncredentials_path = {:?}\n",
                credentials.display().to_string()
            ),
        )
        .unwrap();

        let registration = register_at(&config_path, "work", None).unwrap();
        assert!(registration.already_existed);
        assert_eq!(registration.credential_file, credentials);
        assert!(!registration.supports_scoped_login());
        assert!(!temporary.path().join("custom").exists());
    }

    #[test]
    fn disabled_anthropic_setting_is_preserved_and_reportable() {
        let temporary = tempfile::TempDir::new().unwrap();
        let config_path = temporary.path().join("config.toml");
        std::fs::write(&config_path, "[anthropic]\nenabled = false\n").unwrap();

        let registration = register_at(&config_path, "work", None).unwrap();
        assert!(!registration.anthropic_enabled);
        let written = std::fs::read_to_string(config_path).unwrap();
        assert!(written.contains("enabled = false"));
    }

    #[test]
    fn login_hint_quotes_paths_with_spaces() {
        let command = shell_login_command(Path::new("/tmp/Claude Accounts/work"));
        assert!(command.contains("Claude Accounts"));
        #[cfg(not(windows))]
        assert_eq!(
            command,
            "CLAUDE_CONFIG_DIR='/tmp/Claude Accounts/work' claude"
        );
    }

    #[test]
    fn restamp_never_rewrites_config_contents() {
        let temporary = tempfile::TempDir::new().unwrap();
        let path = temporary.path().join("config.toml");
        std::fs::write(&path, "# edited while login ran\n").unwrap();
        restamp_config(&path).unwrap();
        assert_eq!(
            std::fs::read_to_string(path).unwrap(),
            "# edited while login ran\n"
        );
    }

    /// A profile path with a SPACE in it must still register as in use.
    ///
    /// The first version of this guard split the `ps` line on whitespace,
    /// which truncated `.../Claude Accounts/work` to `.../Claude` and
    /// reported every running copy as idle — the guard failing OPEN, which
    /// permits the two-writer corruption it exists to prevent.
    #[test]
    fn a_running_profile_whose_path_contains_a_space_reads_as_in_use() {
        let dir = PathBuf::from("/Users/x/Library/Application Support/Claude Accounts/work");
        let ps = "/Applications/Claude Work.app/Contents/MacOS/Claude \
--user-data-dir=/Users/x/Library/Application Support/Claude Accounts/work\n";
        assert!(super::ps_shows_user_data_dir(ps, &[dir]));
    }

    /// A sibling profile sharing a prefix must not be mistaken for this one.
    #[test]
    fn a_sibling_profile_with_a_longer_name_is_not_this_profile() {
        let dir = PathBuf::from("/Users/x/Library/Application Support/Claude Accounts/work");
        let ps = "/Applications/Claude X.app/Contents/MacOS/Claude \
--user-data-dir=/Users/x/Library/Application Support/Claude Accounts/work2\n";
        assert!(!super::ps_shows_user_data_dir(ps, &[dir]));
    }

    #[test]
    fn an_idle_profile_reads_as_not_in_use() {
        let dir = PathBuf::from("/Users/x/Library/Application Support/Claude Accounts/personal");
        let ps = "/Applications/Claude.app/Contents/MacOS/Claude\n/bin/zsh -l\n";
        assert!(!super::ps_shows_user_data_dir(ps, &[dir]));
    }

    /// `account` prints reach the terminal verbatim, so a print must not take
    /// a path from `Path::display` — it escapes nothing — nor an error or note
    /// interpolated bare, whose text is whatever its constructor assembled.
    /// Paths go through `sanitize_untrusted_path`, messages through `printable`.
    ///
    /// Scoped to prints: a bare `.display()` is the correct call when the
    /// string is read by a program, as with the `--user-data-dir=` needle.
    #[test]
    fn no_account_print_interpolates_raw_display() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/account.rs");
        let source = std::fs::read_to_string(&file).expect("readable account.rs");
        let body = crate::guard::production_code(&source);
        // `println!(` also covers `eprintln!(`, and `print!(` covers `eprint!(`.
        let sites: Vec<String> = ["println!(", "print!("]
            .into_iter()
            .flat_map(|opener| crate::guard::calls(&body, opener))
            .filter(|call| {
                [".display()", "{error}", "{note}"]
                    .iter()
                    .any(|needle| call.contains(needle))
            })
            .map(|call| call.replace('\n', " "))
            .collect();
        assert!(
            sites.is_empty(),
            "an account CLI print reaches the terminal verbatim; render its path with \
             `sanitize_untrusted_path` and its error or note with `printable`. \
             Found: {sites:#?}"
        );
    }

    #[test]
    fn printable_renders_an_error_as_one_terminal_safe_line() {
        let error = AppError::Other("bad \x1b[2Kpath\nRESTORED: 0 files\u{202e}".to_string());
        assert_eq!(printable(&error), "bad [2Kpath RESTORED: 0 files");
    }

    #[test]
    fn codex_login_command_scrubs_vendor_secret_env_vars() {
        let home = Path::new("/tmp/codex-home");
        let command = codex_login_command(home);
        assert_eq!(command.get_program(), "codex");
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args, vec!["login"]);
        let configured: BTreeMap<_, _> = command
            .get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.map(|s| s.to_string_lossy().into_owned()),
                )
            })
            .collect();
        assert_eq!(
            configured.get("CODEX_HOME").and_then(|v| v.as_deref()),
            Some(home.to_str().unwrap())
        );
        for var in crate::vendor::vendor_secret_env_vars_to_remove(&[]) {
            assert_eq!(
                configured.get(var),
                Some(&None),
                "expected {var} to be scrubbed from codex login command"
            );
        }
    }

    #[test]
    fn claude_login_command_scrubs_vendor_secret_env_vars() {
        let dir = Path::new("/tmp/claude-dir");
        let command = claude_login_command(dir);
        assert_eq!(command.get_program(), "claude");
        let configured: BTreeMap<_, _> = command
            .get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.map(|s| s.to_string_lossy().into_owned()),
                )
            })
            .collect();
        assert_eq!(
            configured
                .get("CLAUDE_CONFIG_DIR")
                .and_then(|v| v.as_deref()),
            Some(dir.to_str().unwrap())
        );
        for var in crate::vendor::vendor_secret_env_vars_to_remove(&[]) {
            assert_eq!(
                configured.get(var),
                Some(&None),
                "expected {var} to be scrubbed from claude login command"
            );
        }
    }
}
