//! Obtain a GitHub OAuth token from the official GitHub CLI without handling
//! its credential files ourselves.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::error::{AppError, Result};
use crate::vendor::vendor_secret_env_vars_to_remove;

/// Where the GitHub CLI records a completed login. Its existence is the
/// cheapest honest answer to "is Copilot signed in": the token itself only
/// comes back from `gh auth token`, and a status list that runs a subprocess
/// per provider is not a status list.
///
/// This follows `gh`'s own documented precedence exactly, because a path we
/// invent is a wrong answer on somebody's machine: `GH_CONFIG_DIR`, then
/// `$XDG_CONFIG_HOME/gh`, then `%AppData%\GitHub CLI` on Windows, then
/// `~/.config/gh`.
pub fn default_hosts_path() -> Result<std::path::PathBuf> {
    hosts_path_with(
        |name| std::env::var_os(name).filter(|value| !value.is_empty()),
        crate::cache::home_dir()?,
    )
}

/// Test seam for [`default_hosts_path`]: the environment and the home
/// directory are the production inputs, so they are injected rather than read.
pub fn hosts_path_with(
    environment: impl Fn(&str) -> Option<std::ffi::OsString>,
    home: std::path::PathBuf,
) -> Result<std::path::PathBuf> {
    if let Some(dir) = environment("GH_CONFIG_DIR") {
        return Ok(std::path::PathBuf::from(dir).join("hosts.yml"));
    }
    if let Some(dir) = environment("XDG_CONFIG_HOME") {
        return Ok(std::path::PathBuf::from(dir).join("gh").join("hosts.yml"));
    }
    if cfg!(windows)
        && let Some(dir) = environment("AppData")
    {
        return Ok(std::path::PathBuf::from(dir)
            .join("GitHub CLI")
            .join("hosts.yml"));
    }
    Ok(home.join(".config").join("gh").join("hosts.yml"))
}

/// The deliberately narrow process description used to obtain the current
/// GitHub CLI OAuth token. Keeping it data makes the subprocess boundary
/// inspectable in tests and prevents a shell from entering this path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhAuthTokenCommand {
    pub program: std::path::PathBuf,
    /// Owned rather than `[&'static str; 2]` because a named account appends
    /// `--user <login>`. The shape stays fixed: `auth token` always, plus that
    /// one pair and nothing else. `user` is validated against GitHub's login
    /// grammar first, so a config value can never arrive here as a flag.
    pub args: Vec<String>,
    pub env_remove: Vec<&'static str>,
}

impl GhAuthTokenCommand {
    /// `gh` has no canonical install path across distributions, so unlike
    /// `grok` it is looked up on `PATH` by default. That makes the binary an
    /// ambient choice, which is why `[copilot] gh_binary` exists: point it at
    /// the trusted executable and the lookup stops being ambient. The
    /// resolver owns any platform fallback after this first attempt.
    pub fn standard(gh_binary: Option<&std::path::Path>) -> Self {
        Self {
            program: gh_binary.map_or_else(|| std::path::PathBuf::from("gh"), Into::into),
            args: vec!["auth".to_string(), "token".to_string()],
            // `gh auth token` must use its saved OAuth login, rather than an
            // arbitrary provider token inherited from this process.
            env_remove: vendor_secret_env_vars_to_remove(&[]),
        }
    }

    /// The same command for one named account: `gh auth token --user <login>`.
    ///
    /// `login` is validated before it reaches argv. That check is the security
    /// boundary this type exists for — `gh` is spawned without a shell, so the
    /// risk is not quoting but a config value that *looks like a flag*
    /// (`--hostname`, `-h`) and silently re-points the command at another
    /// account or option. Rejecting anything outside GitHub's login grammar
    /// closes that off by construction.
    pub fn for_user(gh_binary: Option<&std::path::Path>, login: &str) -> Result<Self> {
        validate_gh_login(login)?;
        let mut command = Self::standard(gh_binary);
        command.args.push("--user".to_string());
        command.args.push(login.to_string());
        Ok(command)
    }
}

fn homebrew_gh_paths() -> &'static [&'static str] {
    // Finder and login items need not inherit the shell's Homebrew PATH.
    // Try only the standard bin links, preferring this binary's architecture.
    if !cfg!(target_os = "macos") {
        &[]
    } else if cfg!(target_arch = "aarch64") {
        &["/opt/homebrew/bin/gh", "/usr/local/bin/gh"]
    } else {
        &["/usr/local/bin/gh", "/opt/homebrew/bin/gh"]
    }
}

fn command_attempts<'a>(
    first: GhAuthTokenCommand,
    fallbacks: &'a [impl AsRef<Path> + 'a],
) -> impl Iterator<Item = GhAuthTokenCommand> + 'a {
    std::iter::once(first.clone()).chain(fallbacks.iter().map(move |path| GhAuthTokenCommand {
        program: PathBuf::from(path.as_ref()),
        ..first.clone()
    }))
}

fn auth_token_attempts<'a>(
    gh_binary: Option<&Path>,
    login: Option<&str>,
    fallbacks: &'a [impl AsRef<Path> + 'a],
) -> Result<impl Iterator<Item = GhAuthTokenCommand> + 'a> {
    let first = match login {
        Some(login) => GhAuthTokenCommand::for_user(gh_binary, login)?,
        None => GhAuthTokenCommand::standard(gh_binary),
    };
    // A configured helper runs exactly as requested, with no fallback.
    Ok(command_attempts(
        first,
        if gh_binary.is_none() { fallbacks } else { &[] },
    ))
}

/// GitHub's own login grammar: 1-39 characters of ASCII alphanumerics and
/// single hyphens, never leading or trailing. Anything else — a flag, a path,
/// a space, a shell metacharacter, an empty string — is refused with the
/// offending value quoted, because the usual cause is a typo in `config.toml`.
fn validate_gh_login(login: &str) -> Result<()> {
    let bad = |why: &str| {
        Err(AppError::Other(format!(
            "GitHub Copilot: {login:?} is not a valid GitHub login ({why}). \
             Use the account's login name, as shown by `gh auth status`."
        )))
    };
    if login.is_empty() || login.len() > 39 {
        return bad("1 to 39 characters");
    }
    if !login
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return bad("letters, digits and hyphens only");
    }
    if login.starts_with('-') || login.ends_with('-') || login.contains("--") {
        return bad("no leading, trailing or repeated hyphens");
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhAuthTokenOutput {
    pub success: bool,
    pub stdout: Vec<u8>,
}

/// Injectable command boundary. Tests supply a fake runner, so they never
/// execute `gh`, inspect a real GitHub config directory, or use ambient env.
pub trait GhAuthTokenRunner {
    fn run(&self, command: &GhAuthTokenCommand) -> io::Result<GhAuthTokenOutput>;
}

pub struct SystemGhAuthTokenRunner;

const GH_AUTH_TOKEN_TIMEOUT: Duration = Duration::from_secs(5);

impl GhAuthTokenRunner for SystemGhAuthTokenRunner {
    fn run(&self, command: &GhAuthTokenCommand) -> io::Result<GhAuthTokenOutput> {
        let mut process = Command::new(&command.program);
        process
            .args(&command.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for variable in &command.env_remove {
            process.env_remove(variable);
        }
        // Same reason as the SuperGrok ACP child: no console window from the
        // tray, or the popover loses focus and closes.
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            process.creation_flags(crate::process::CREATE_NO_WINDOW);
        }
        let output = process.output()?;
        Ok(GhAuthTokenOutput {
            success: output.status.success(),
            stdout: output.stdout,
        })
    }
}

impl SystemGhAuthTokenRunner {
    /// Run the credential helper without parking a current-thread runtime.
    /// The owned task deliberately outlives a cancelled caller: it still
    /// enforces the deadline, kills the child, and reaps it instead of leaving
    /// an orphaned `gh` process behind.
    async fn run_async(
        &self,
        command: GhAuthTokenCommand,
        timeout: Duration,
    ) -> io::Result<GhAuthTokenOutput> {
        tokio::spawn(async move { run_system_async(command, timeout).await })
            .await
            .map_err(|error| io::Error::other(format!("gh credential task failed: {error}")))?
    }
}

async fn run_system_async(
    command: GhAuthTokenCommand,
    timeout: Duration,
) -> io::Result<GhAuthTokenOutput> {
    use tokio::io::AsyncReadExt;

    let mut process = tokio::process::Command::new(&command.program);
    process
        .args(&command.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    for variable in &command.env_remove {
        process.env_remove(variable);
    }
    #[cfg(windows)]
    {
        process.creation_flags(crate::process::CREATE_NO_WINDOW);
    }
    let mut child = process.spawn()?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("gh stdout pipe was unavailable"))?;
    let mut bytes = Vec::new();
    let completion = async {
        let ((), status) = tokio::try_join!(
            async {
                stdout.read_to_end(&mut bytes).await?;
                Ok::<(), io::Error>(())
            },
            child.wait()
        )?;
        Ok::<_, io::Error>((status, bytes))
    };
    match tokio::time::timeout(timeout, completion).await {
        Ok(result) => {
            let (status, stdout) = result?;
            Ok(GhAuthTokenOutput {
                success: status.success(),
                stdout,
            })
        }
        Err(_) => {
            // `kill` waits on Windows; the explicit `wait` is still required
            // on Unix to reap the child. Ignore AlreadyExited races and keep
            // the timeout diagnosis stable.
            let _ = child.kill().await;
            let _ = child.wait().await;
            Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "gh auth token exceeded its deadline",
            ))
        }
    }
}

/// `login` selects one of several `gh` accounts; `None` keeps the historical
/// behavior of using whichever account `gh` has active.
pub fn resolve_with(
    runner: &impl GhAuthTokenRunner,
    gh_binary: Option<&std::path::Path>,
    login: Option<&str>,
) -> Result<String> {
    resolve_with_fallbacks(runner, gh_binary, login, homebrew_gh_paths())
}

fn resolve_with_fallbacks(
    runner: &impl GhAuthTokenRunner,
    gh_binary: Option<&Path>,
    login: Option<&str>,
    fallbacks: &[impl AsRef<Path>],
) -> Result<String> {
    let output = auth_token_attempts(gh_binary, login, fallbacks)?
        .map(|command| runner.run(&command))
        .find(|result| !helper_missing(result))
        .unwrap_or_else(missing_helper);
    token_from_result(output, login, gh_binary.is_some())
}

/// Async production counterpart to [`resolve_with`]. The command and output
/// interpretation stay identical; only the child wait gains reactor safety
/// and a bounded lifetime.
pub async fn resolve_async(
    gh_binary: Option<&std::path::Path>,
    login: Option<&str>,
) -> Result<String> {
    let attempts = auth_token_attempts(gh_binary, login, homebrew_gh_paths())?;
    let output = run_async_attempts(attempts).await;
    token_from_result(output, login, gh_binary.is_some())
}

async fn run_async_attempts(
    attempts: impl Iterator<Item = GhAuthTokenCommand>,
) -> io::Result<GhAuthTokenOutput> {
    for command in attempts {
        let result = SystemGhAuthTokenRunner
            .run_async(command, GH_AUTH_TOKEN_TIMEOUT)
            .await;
        if !helper_missing(&result) {
            return result;
        }
    }
    missing_helper()
}

fn helper_missing(result: &io::Result<GhAuthTokenOutput>) -> bool {
    result
        .as_ref()
        .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

fn missing_helper() -> io::Result<GhAuthTokenOutput> {
    Err(io::ErrorKind::NotFound.into())
}

fn token_from_result(
    result: io::Result<GhAuthTokenOutput>,
    login: Option<&str>,
    pinned: bool,
) -> Result<String> {
    let output = match result {
        Ok(output) => output,
        Err(error) if error.kind() == io::ErrorKind::NotFound && pinned => {
            return Err(AppError::Credentials(
                "GitHub Copilot: GitHub CLI was not found at the configured path. Check `[copilot] gh_binary`."
                    .into(),
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(login_error(
                "GitHub CLI (`gh`) is not installed. Install it, then run",
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::TimedOut => {
            return Err(AppError::Other(
                "GitHub Copilot: timed out while asking `gh` for the saved login token; try again."
                    .into(),
            ));
        }
        Err(_) => return Err(login_error("GitHub CLI could not be started. Run")),
    };
    token_from_output(output, login)
}

fn token_from_output(output: GhAuthTokenOutput, login: Option<&str>) -> Result<String> {
    if !output.success {
        return match login {
            Some(login) => Err(AppError::Credentials(format!(
                "GitHub Copilot: `gh` has no token for {login:?}. Check the login name \
                 against `gh auth status`, then `gh auth login --web` for that account."
            ))),
            None => Err(login_error("GitHub CLI is not logged in. Run")),
        };
    }
    String::from_utf8(output.stdout)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| login_error("GitHub CLI returned no OAuth token. Run"))
}

fn login_error(prefix: &str) -> AppError {
    AppError::Credentials(format!(
        "GitHub Copilot: {prefix} `gh auth login --web`, then select GitHub Copilot as the primary provider in Settings."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[cfg(unix)]
    fn executable_script(body: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fake-gh");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        (dir, path)
    }

    #[cfg(unix)]
    #[tokio::test(flavor = "current_thread")]
    async fn a_slow_helper_does_not_stall_the_reactor_and_is_timed_out() {
        // Use shell builtins only: hermetic builders such as Nix do not
        // expose `/bin/sleep`, which would make this fixture exit immediately
        // and test the non-zero-status path instead of the deadline.
        let (_dir, helper) = executable_script("while :; do :; done");
        let command = GhAuthTokenCommand::standard(Some(&helper));
        let start = std::time::Instant::now();
        let (timer_elapsed, result) = tokio::join!(
            async {
                tokio::time::sleep(Duration::from_millis(20)).await;
                start.elapsed()
            },
            SystemGhAuthTokenRunner.run_async(command, Duration::from_millis(80))
        );
        assert!(
            timer_elapsed < Duration::from_millis(60),
            "timer took {timer_elapsed:?}"
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn async_resolution_keeps_normal_and_named_account_argv() {
        let dir = tempfile::tempdir().unwrap();
        let helper = dir.path().join("fake-gh");
        let args = dir.path().join("args");
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(
            &helper,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\nprintf 'async-token\\n'\n",
                args.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o700)).unwrap();

        assert_eq!(
            resolve_async(Some(&helper), Some("octocat-work"))
                .await
                .unwrap(),
            "async-token"
        );
        assert_eq!(
            std::fs::read_to_string(args).unwrap(),
            "auth\ntoken\n--user\noctocat-work\n"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn async_resolution_uses_a_fallback_when_the_primary_cannot_be_found() {
        let (dir, helper) = executable_script(
            r#"test "$#" -eq 4 && test "$1" = auth && test "$2" = token &&
               test "$3" = --user && test "$4" = octocat ||
               exit 1
               printf 'fallback-token\n'"#,
        );
        let missing = dir.path().join("missing-gh");
        let first = GhAuthTokenCommand::for_user(Some(&missing), "octocat").unwrap();
        let fallbacks = [helper];
        let output = run_async_attempts(command_attempts(first, &fallbacks))
            .await
            .unwrap();
        assert_eq!(
            token_from_output(output, Some("octocat")).unwrap(),
            "fallback-token"
        );
    }

    struct FakeRunner {
        result: io::Result<GhAuthTokenOutput>,
        command: RefCell<Option<GhAuthTokenCommand>>,
    }

    impl GhAuthTokenRunner for FakeRunner {
        fn run(&self, command: &GhAuthTokenCommand) -> io::Result<GhAuthTokenOutput> {
            *self.command.borrow_mut() = Some(command.clone());
            self.result
                .as_ref()
                .map(Clone::clone)
                .map_err(|error| io::Error::new(error.kind(), "fake gh failure"))
        }
    }

    #[test]
    fn only_an_unpinned_not_found_falls_through_to_the_next_helper() {
        struct Attempts {
            results: RefCell<std::vec::IntoIter<io::Result<GhAuthTokenOutput>>>,
            calls: RefCell<Vec<GhAuthTokenCommand>>,
        }

        impl GhAuthTokenRunner for Attempts {
            fn run(&self, command: &GhAuthTokenCommand) -> io::Result<GhAuthTokenOutput> {
                self.calls.borrow_mut().push(command.clone());
                self.results.borrow_mut().next().expect("unexpected retry")
            }
        }

        let install_locations = ["/opt/homebrew/bin/gh", "/usr/local/bin/gh"];
        let missing = || Err(io::ErrorKind::NotFound.into());
        let token = || {
            Ok(GhAuthTokenOutput {
                success: true,
                stdout: b"test-token".to_vec(),
            })
        };
        let signed_out = Ok(GhAuthTokenOutput {
            success: false,
            stdout: Vec::new(),
        });
        let pinned = Path::new("/fake/pinned/gh");
        for (override_path, results, programs, expected) in [
            (None, vec![token()], vec!["gh"], Ok("test-token")),
            (
                None,
                vec![missing(), missing(), token()],
                vec!["gh", install_locations[0], install_locations[1]],
                Ok("test-token"),
            ),
            (
                None,
                vec![missing(), missing(), missing()],
                vec!["gh", install_locations[0], install_locations[1]],
                Err("not installed"),
            ),
            (
                None,
                vec![Err(io::ErrorKind::PermissionDenied.into())],
                vec!["gh"],
                Err("could not be started"),
            ),
            (
                None,
                vec![missing(), signed_out],
                vec!["gh", install_locations[0]],
                Err("no token for"),
            ),
            (
                Some(pinned),
                vec![missing()],
                vec!["/fake/pinned/gh"],
                Err("Check `[copilot] gh_binary`"),
            ),
        ] {
            let runner = Attempts {
                results: RefCell::new(results.into_iter()),
                calls: RefCell::new(Vec::new()),
            };
            let result =
                resolve_with_fallbacks(&runner, override_path, Some("octocat"), &install_locations);
            match expected {
                Ok(token) => assert_eq!(result.unwrap(), token),
                Err(message) => assert!(
                    result.unwrap_err().to_string().contains(message),
                    "expected {message}"
                ),
            }
            let calls = runner.calls.into_inner();
            assert_eq!(
                calls
                    .iter()
                    .map(|call| call.program.as_path())
                    .collect::<Vec<_>>(),
                programs.into_iter().map(Path::new).collect::<Vec<_>>(),
            );
            for call in calls {
                assert_eq!(call.args, ["auth", "token", "--user", "octocat"]);
                assert!(call.env_remove.contains(&"GH_TOKEN"));
                assert!(call.env_remove.contains(&"GITHUB_TOKEN"));
                assert!(call.env_remove.contains(&"GITHUB_COPILOT_TOKEN"));
            }
        }
    }

    #[test]
    fn homebrew_fallback_is_only_enabled_on_macos() {
        let paths = homebrew_gh_paths();
        if cfg!(target_os = "macos") {
            assert_eq!(paths.len(), 2);
            let primary = if cfg!(target_arch = "aarch64") {
                "/opt/homebrew/bin/gh"
            } else {
                "/usr/local/bin/gh"
            };
            assert_eq!(paths[0], primary);
            assert_ne!(paths[0], paths[1]);
        } else {
            assert!(paths.is_empty());
        }
    }

    #[test]
    fn runs_only_fixed_gh_auth_token_command_and_returns_trimmed_token() {
        let runner = FakeRunner {
            result: Ok(GhAuthTokenOutput {
                success: true,
                stdout: b"test-github-oauth-token\n".to_vec(),
            }),
            command: RefCell::new(None),
        };

        assert_eq!(
            resolve_with(&runner, None, None).unwrap(),
            "test-github-oauth-token"
        );
        let command = runner.command.into_inner().unwrap();
        assert_eq!(command.program, std::path::Path::new("gh"));
        assert_eq!(command.args, ["auth", "token"]);
        assert!(command.env_remove.contains(&"ZAI_API_KEY"));
        assert!(command.env_remove.contains(&"GITHUB_COPILOT_TOKEN"));
        assert!(command.env_remove.contains(&"GH_TOKEN"));
        assert!(command.env_remove.contains(&"GITHUB_TOKEN"));
    }

    /// The whole point of keeping this command as data: a named account must
    /// expand the argv by exactly one flag pair and nothing else.
    #[test]
    fn a_named_account_appends_only_user_to_the_fixed_argv() {
        let runner = FakeRunner {
            result: Ok(GhAuthTokenOutput {
                success: true,
                stdout: b"work-token\n".to_vec(),
            }),
            command: RefCell::new(None),
        };
        assert_eq!(
            resolve_with(&runner, None, Some("octocat-work")).unwrap(),
            "work-token"
        );
        let command = runner.command.into_inner().unwrap();
        assert_eq!(command.args, ["auth", "token", "--user", "octocat-work"]);
        // Env scrubbing is not weakened by the account path.
        assert!(command.env_remove.contains(&"GH_TOKEN"));
        assert!(command.env_remove.contains(&"GITHUB_TOKEN"));
        assert!(command.env_remove.contains(&"GITHUB_COPILOT_TOKEN"));
    }

    /// `gh` is spawned without a shell, so the risk is not quoting — it is a
    /// config value that reads as a *flag* and re-points the command at
    /// another option or account. GitHub's login grammar excludes every such
    /// value, so validation happens before argv is built.
    #[test]
    fn a_login_outside_githubs_grammar_never_reaches_argv() {
        for bad in [
            "--hostname",           // a flag
            "-u",                   // a short flag
            "octocat --hostname x", // smuggled second flag
            "octo cat",             // whitespace
            "octo/cat",             // path separator
            "octo;cat",             // shell metacharacter
            "octo@cat",             // an email, the likely typo
            "",                     // empty
            "-octocat",             // leading hyphen
            "octocat-",             // trailing hyphen
            "octo--cat",            // repeated hyphen
            "ã",                    // non-ASCII
        ] {
            let error = GhAuthTokenCommand::for_user(None, bad)
                .expect_err(&format!("{bad:?} must be refused"))
                .to_string();
            assert!(
                error.contains("not a valid GitHub login"),
                "{bad:?}: {error}"
            );
        }
        // A realistic login still works, including digits and inner hyphens.
        let command = GhAuthTokenCommand::for_user(None, "octo-cat-99").unwrap();
        assert_eq!(command.args, ["auth", "token", "--user", "octo-cat-99"]);
        // 39 characters is GitHub's maximum; 40 is not.
        assert!(GhAuthTokenCommand::for_user(None, &"a".repeat(39)).is_ok());
        assert!(GhAuthTokenCommand::for_user(None, &"a".repeat(40)).is_err());
    }

    /// A signed-out *named* account must not be told to run `gh auth login`
    /// as though nothing were signed in — the usual cause is a mistyped login
    /// while another account works fine.
    #[test]
    fn a_signed_out_named_account_names_the_account_in_the_error() {
        let runner = FakeRunner {
            result: Ok(GhAuthTokenOutput {
                success: false,
                stdout: b"never-echo-gh-output".to_vec(),
            }),
            command: RefCell::new(None),
        };
        let error = resolve_with(&runner, None, Some("octocat"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("octocat"), "{error}");
        assert!(error.contains("gh auth status"), "{error}");
        assert!(!error.contains("never-echo-gh-output"), "{error}");
    }

    /// `gh`'s own precedence, in order. A path we invent instead is a wrong
    /// answer on somebody's machine: an XDG user's login would read as absent
    /// and report Copilot as never signed in.
    #[test]
    fn hosts_path_follows_the_github_cli_precedence() {
        use std::ffi::OsString;
        use std::path::PathBuf;
        let home = PathBuf::from("/home/u");
        let only = |wanted: &'static str, value: &'static str| {
            move |name: &str| (name == wanted).then(|| OsString::from(value))
        };

        assert_eq!(
            hosts_path_with(only("GH_CONFIG_DIR", "/cfg/gh"), home.clone()).unwrap(),
            PathBuf::from("/cfg/gh/hosts.yml"),
            "GH_CONFIG_DIR is used verbatim, with no `gh` segment appended"
        );
        assert_eq!(
            hosts_path_with(only("XDG_CONFIG_HOME", "/xdg"), home.clone()).unwrap(),
            PathBuf::from("/xdg/gh/hosts.yml")
        );
        assert_eq!(
            hosts_path_with(|_| None, home.clone()).unwrap(),
            home.join(".config").join("gh").join("hosts.yml"),
            "with nothing set, the home convention"
        );

        // GH_CONFIG_DIR outranks XDG_CONFIG_HOME.
        let both = |name: &str| match name {
            "GH_CONFIG_DIR" => Some(OsString::from("/cfg/gh")),
            "XDG_CONFIG_HOME" => Some(OsString::from("/xdg")),
            _ => None,
        };
        assert_eq!(
            hosts_path_with(both, home.clone()).unwrap(),
            PathBuf::from("/cfg/gh/hosts.yml")
        );

        // `AppData` is Windows-only and ranks below XDG, so it must not
        // capture a Linux or macOS machine that happens to have it set.
        let appdata =
            hosts_path_with(only("AppData", "C:/Users/u/AppData/Roaming"), home.clone()).unwrap();
        if cfg!(windows) {
            assert_eq!(
                appdata,
                PathBuf::from("C:/Users/u/AppData/Roaming/GitHub CLI/hosts.yml")
            );
        } else {
            assert_eq!(appdata, home.join(".config").join("gh").join("hosts.yml"));
        }
    }

    #[test]
    fn a_configured_gh_binary_replaces_the_path_lookup() {
        let pinned = std::path::Path::new("/opt/github/bin/gh");
        assert_eq!(
            GhAuthTokenCommand::standard(Some(pinned)).program,
            pinned,
            "a pinned binary must be used verbatim"
        );
        assert_eq!(
            GhAuthTokenCommand::standard(None).program,
            std::path::Path::new("gh"),
            "unset still means the PATH lookup"
        );
        // The rest of the boundary is fixed either way.
        for command in [
            GhAuthTokenCommand::standard(Some(pinned)),
            GhAuthTokenCommand::standard(None),
        ] {
            assert_eq!(command.args, ["auth", "token"]);
            assert!(command.env_remove.contains(&"GITHUB_TOKEN"));
        }
    }

    #[test]
    fn login_failure_never_echoes_gh_output() {
        let runner = FakeRunner {
            result: Ok(GhAuthTokenOutput {
                success: false,
                stdout: b"private-token-or-error".to_vec(),
            }),
            command: RefCell::new(None),
        };

        let error = resolve_with(&runner, None, None).unwrap_err().to_string();
        assert!(error.contains("gh auth login --web"));
        assert!(!error.contains("private-token-or-error"));
    }
}
