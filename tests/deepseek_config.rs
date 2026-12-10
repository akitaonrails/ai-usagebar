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
