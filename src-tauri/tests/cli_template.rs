use serde_json::json;

use cc_switch_lib::{
    export_provider_template, merge_template_provider, parse_template_str,
    validate_template_document, AppType, Provider, ProviderMeta,
};

#[test]
fn validate_template_document_rejects_unknown_version() {
    let document = parse_template_str(
        "inline.yml",
        "version: 99\napp: claude\nprovider:\n  id: demo\n  name: Demo\n  settingsConfig:\n    env: {}\n",
    )
    .expect("parse template");

    let err = validate_template_document(&document).expect_err("version should be rejected");
    assert!(err.contains("unsupported template version"));
}

#[test]
fn export_provider_template_round_trips_codex_provider() {
    let provider = Provider {
        id: "codex-custom".to_string(),
        name: "Codex Custom".to_string(),
        settings_config: json!({
            "auth": { "OPENAI_API_KEY": "secret" },
            "config": "model_provider = \"custom\"\nmodel = \"gpt-5.4\""
        }),
        website_url: Some("https://example.com".to_string()),
        category: Some("third_party".to_string()),
        created_at: Some(123),
        sort_index: Some(5),
        notes: Some("keep this provider around".to_string()),
        meta: Some(ProviderMeta::default()),
        icon: Some("openai".to_string()),
        icon_color: Some("#00AA00".to_string()),
        in_failover_queue: false,
    };

    let content = export_provider_template(&AppType::Codex, &provider).expect("export template");
    let document = parse_template_str("codex.yml", &content).expect("parse exported template");
    let app_type = validate_template_document(&document).expect("validate exported template");
    let parsed_provider = document.provider.into_provider();

    assert_eq!(app_type, AppType::Codex);
    assert_eq!(parsed_provider.id, provider.id);
    assert_eq!(parsed_provider.name, provider.name);
    assert_eq!(parsed_provider.settings_config, provider.settings_config);
    assert_eq!(parsed_provider.website_url, provider.website_url);
    assert_eq!(parsed_provider.category, provider.category);
    assert_eq!(parsed_provider.notes, provider.notes);
    assert_eq!(parsed_provider.icon, provider.icon);
    assert_eq!(parsed_provider.icon_color, provider.icon_color);
}

#[test]
fn merge_template_provider_preserves_internal_and_omitted_fields() {
    let existing = Provider {
        id: "existing".to_string(),
        name: "Old Name".to_string(),
        settings_config: json!({
            "auth": { "OPENAI_API_KEY": "old" },
            "config": "old"
        }),
        website_url: Some("https://old.example.com".to_string()),
        category: Some("partner".to_string()),
        created_at: Some(123),
        sort_index: Some(7),
        notes: Some("old notes".to_string()),
        meta: Some(ProviderMeta {
            common_config_enabled: Some(true),
            ..ProviderMeta::default()
        }),
        icon: Some("legacy".to_string()),
        icon_color: Some("#112233".to_string()),
        in_failover_queue: true,
    };

    let template = Provider {
        id: "existing".to_string(),
        name: "New Name".to_string(),
        settings_config: json!({
            "auth": { "OPENAI_API_KEY": "new" },
            "config": "new"
        }),
        website_url: None,
        category: None,
        created_at: None,
        sort_index: None,
        notes: None,
        meta: None,
        icon: None,
        icon_color: None,
        in_failover_queue: false,
    };

    let merged = merge_template_provider(Some(&existing), template);

    assert_eq!(merged.name, "New Name");
    assert_eq!(merged.settings_config["auth"]["OPENAI_API_KEY"], "new");
    assert_eq!(merged.website_url, existing.website_url);
    assert_eq!(merged.category, existing.category);
    assert_eq!(merged.created_at, existing.created_at);
    assert_eq!(merged.sort_index, existing.sort_index);
    assert_eq!(merged.notes, existing.notes);
    assert_eq!(merged.icon, existing.icon);
    assert_eq!(merged.icon_color, existing.icon_color);
    assert_eq!(merged.in_failover_queue, existing.in_failover_queue);
    assert_eq!(
        merged
            .meta
            .as_ref()
            .and_then(|meta| meta.common_config_enabled),
        Some(true)
    );
}
