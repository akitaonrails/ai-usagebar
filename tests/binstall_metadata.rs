#[test]
fn apple_targets_resolve_to_macos_release_archives() {
    let manifest: toml::Value = toml::from_str(include_str!("../Cargo.toml")).unwrap();
    let metadata = &manifest["package"]["metadata"]["binstall"];
    let template = |target: &str| {
        metadata
            .get("overrides")
            .and_then(|overrides| overrides.get(target))
            .and_then(|entry| entry.get("pkg-url"))
            .unwrap_or(&metadata["pkg-url"])
            .as_str()
            .unwrap()
    };
    for arch in ["aarch64", "x86_64"] {
        let asset = |target: &str| {
            template(target)
                .rsplit('/')
                .next()
                .unwrap()
                .replace("{ target-arch }", arch)
        };
        assert_eq!(
            asset(&format!("{arch}-apple-darwin")),
            format!("ai-usagebar-macos-{arch}.tar.gz")
        );
        assert_eq!(
            asset(&format!("{arch}-unknown-linux-gnu")),
            format!("ai-usagebar-linux-{arch}.tar.gz")
        );
    }
    assert_eq!(metadata["pkg-fmt"].as_str(), Some("tgz"));
    assert_eq!(metadata["bin-dir"].as_str(), Some("{ bin }{ binary-ext }"));
}
