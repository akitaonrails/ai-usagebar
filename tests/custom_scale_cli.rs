// The report uses the OS cache resolver. Linux's XDG environment lets the
// subprocess use only the fixture's cache, even for the full report.
#![cfg(target_os = "linux")]

use std::process::Command;

#[test]
fn configured_scale_reaches_the_report_and_its_cache() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let mut server = mockito::Server::new();
    let usage = server
        .mock("GET", "/usage")
        .match_header("authorization", "Bearer test-custom-key")
        .with_body(r#"{"used":9,"limit":40}"#)
        .expect(2)
        .create();
    let source = format!(
        r#"
        [ui]
        provider_status = false
        [notifications]
        enabled = false
        [anthropic]
        enabled = false
        [openai]
        enabled = false
        [zai]
        enabled = false
        [openrouter]
        enabled = false

        [[custom]]
        id = "test"
        name = "Test"
        short_name = "qzt"
        enabled = true
        url = "{}/usage"
        allow_http = true
        api_key_env = "TEST_CUSTOM_KEY"
        cache_ttl_secs = 600

        [[custom.metrics]]
        label = "Spend"
        used = "/used"
        limit = "/limit"
        "#,
        server.url()
    );
    let report = || {
        let output = Command::new(env!("CARGO_BIN_EXE_ai-usagebar"))
            .env_clear()
            .env("HOME", dir.path())
            .env("XDG_CACHE_HOME", dir.path().join("cache"))
            .env("TEST_CUSTOM_KEY", "test-custom-key")
            .args(["usage", "--json", "--config"])
            .arg(&path)
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output.stderr);
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };

    std::fs::write(&path, format!("{source}scale = 0.01\n")).unwrap();
    let first = report();
    let cached = report();
    for document in [&first, &cached] {
        let entry = &document["entries"][0];
        assert_eq!(entry["id"], "custom:test", "{document}");
        assert_eq!(entry["metrics"][0]["percent"], 23, "{document}");
        assert_eq!(entry["metrics"][0]["detail"], "0.09 of 0.4", "{document}");
    }

    std::fs::write(&path, source).unwrap();
    let unscaled = report();
    let reading = &unscaled["entries"][0]["metrics"][0];
    assert_eq!(reading["percent"], 23, "{unscaled}");
    assert_eq!(reading["detail"], "9 of 40", "{unscaled}");
    usage.assert();
}
