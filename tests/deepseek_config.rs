use std::process::Command;

use ai_usagebar::balance::Headline;
use ai_usagebar::config::DeepseekConfig;

#[test]
fn deepseek_config_keeps_its_public_struct_shape() {
    let config = DeepseekConfig {
        enabled: true,
        accounts: Vec::new(),
        show_default_account: true,
        api_key_env: "TEST_DEEPSEEK_KEY".into(),
        api_key: None,
        display_limit: None,
        headline: Headline::Amount,
    };
    assert!(config.enabled);
}

#[test]
fn frontend_entry_points_report_an_invalid_persisted_currency() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.toml");
    std::fs::write(
        &config_path,
        r#"
[anthropic]
enabled = false
[openai]
enabled = false
[zai]
enabled = false
[openrouter]
enabled = false
[deepseek]
currency = "EUR"
"#,
    )
    .unwrap();

    let command = |binary| {
        let mut command = Command::new(binary);
        command
            .env_clear()
            .env("HOME", dir.path())
            .env("USERPROFILE", dir.path())
            .env("XDG_CACHE_HOME", dir.path())
            .arg("--config")
            .arg(&config_path);
        // Windows can need this for normal process/DLL initialization.
        #[cfg(windows)]
        if let Some(root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", root);
        }
        command
    };
    let widget = command(env!("CARGO_BIN_EXE_ai-usagebar"))
        .args(["--vendor", "deepseek", "--json"])
        .output()
        .unwrap();
    assert!(widget.status.success(), "{widget:?}");
    let widget: serde_json::Value = serde_json::from_slice(&widget.stdout).unwrap();
    assert_eq!(widget["text"], "⚠");
    assert!(
        widget["tooltip"]
            .as_str()
            .unwrap()
            .contains("[deepseek] currency must be USD or CNY"),
        "{widget}"
    );

    let report = command(env!("CARGO_BIN_EXE_ai-usagebar"))
        .args(["usage", "--json"])
        .output()
        .unwrap();
    let tui = command(env!("CARGO_BIN_EXE_ai-usagebar-tui"))
        .output()
        .unwrap();
    for output in [report, tui] {
        assert!(!output.status.success(), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("[deepseek] currency must be USD or CNY"),
            "{output:?}"
        );
    }
}
