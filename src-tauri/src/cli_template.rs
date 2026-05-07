use std::str::FromStr;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{AppType, Provider};

pub const CLI_TEMPLATE_VERSION: u32 = 1;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TemplateDocument {
    #[serde(default = "default_version")]
    pub version: u32,
    pub app: String,
    pub provider: TemplateProvider,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TemplateProvider {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub settings_config: Value,
    #[serde(default)]
    pub website_url: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub icon_color: Option<String>,
}

fn default_version() -> u32 {
    CLI_TEMPLATE_VERSION
}

pub fn parse_template_str(source_name: &str, content: &str) -> Result<TemplateDocument, String> {
    serde_yaml::from_str::<TemplateDocument>(content)
        .map_err(|err| format!("failed to parse {source_name}: {err}"))
}

pub fn supported_template_app(app: &str) -> Result<AppType, String> {
    let app_type = AppType::from_str(app).map_err(|err| err.to_string())?;
    match app_type {
        AppType::Claude | AppType::Codex => Ok(app_type),
        _ => Err(format!(
            "unsupported app '{app}' for CLI template workflow; only claude and codex are supported"
        )),
    }
}

pub fn validate_template_document(document: &TemplateDocument) -> Result<AppType, String> {
    if document.version != CLI_TEMPLATE_VERSION {
        return Err(format!(
            "unsupported template version {}; expected {}",
            document.version, CLI_TEMPLATE_VERSION
        ));
    }

    let app_type = supported_template_app(&document.app)?;
    let provider = document.provider.clone().into_provider();
    validate_template_payload(&app_type, &provider)?;
    Ok(app_type)
}

pub fn export_provider_template(app_type: &AppType, provider: &Provider) -> Result<String, String> {
    ensure_supported_export_app(app_type)?;

    let document = TemplateDocument {
        version: CLI_TEMPLATE_VERSION,
        app: app_type.as_str().to_string(),
        provider: TemplateProvider::from_provider(provider),
    };

    let header = format!("# CC Switch {} template\n", export_app_label(app_type)?);
    let body = serde_yaml::to_string(&document)
        .map_err(|err| format!("failed to serialize template: {err}"))?;
    Ok(format!("{header}{body}"))
}

pub fn starter_template(app_type: &AppType, id: &str, name: &str) -> Result<String, String> {
    ensure_supported_export_app(app_type)?;

    match app_type {
        AppType::Claude => Ok(format!(
            "# CC Switch Claude template\nversion: 1\napp: claude\nprovider:\n  id: {id}\n  name: {name}\n  category: third_party\n  websiteUrl: https://example.com\n  settingsConfig:\n    env:\n      ANTHROPIC_BASE_URL: https://api.example.com/anthropic\n      ANTHROPIC_AUTH_TOKEN: \"\"\n      ANTHROPIC_MODEL: claude-sonnet-4-20250514\n"
        )),
        AppType::Codex => {
            let config = "model_provider = \"custom\"\nmodel = \"gpt-5.4\"\nmodel_reasoning_effort = \"high\"\ndisable_response_storage = true\n\n[model_providers.custom]\nname = \"custom\"\nbase_url = \"https://api.example.com/v1\"\nwire_api = \"responses\"\nrequires_openai_auth = true";
            Ok(format!(
                "# CC Switch Codex template\nversion: 1\napp: codex\nprovider:\n  id: {id}\n  name: {name}\n  category: third_party\n  websiteUrl: https://example.com\n  settingsConfig:\n    auth:\n      OPENAI_API_KEY: \"\"\n    config: |\n{}\n",
                indent_block(config, 6)
            ))
        }
        _ => unreachable!(),
    }
}

pub fn merge_template_provider(existing: Option<&Provider>, mut provider: Provider) -> Provider {
    if let Some(existing) = existing {
        if provider.website_url.is_none() {
            provider.website_url = existing.website_url.clone();
        }
        if provider.category.is_none() {
            provider.category = existing.category.clone();
        }
        if provider.notes.is_none() {
            provider.notes = existing.notes.clone();
        }
        if provider.icon.is_none() {
            provider.icon = existing.icon.clone();
        }
        if provider.icon_color.is_none() {
            provider.icon_color = existing.icon_color.clone();
        }

        provider.created_at = existing.created_at;
        provider.sort_index = existing.sort_index;
        provider.meta = existing.meta.clone();
        provider.in_failover_queue = existing.in_failover_queue;
    }

    provider
}

pub fn validate_template_payload(app_type: &AppType, provider: &Provider) -> Result<(), String> {
    if provider.id.trim().is_empty() {
        return Err("provider.id is required".to_string());
    }
    if provider.name.trim().is_empty() {
        return Err("provider.name is required".to_string());
    }

    match app_type {
        AppType::Claude => {
            let settings = provider
                .settings_config
                .as_object()
                .ok_or_else(|| "provider.settingsConfig must be a JSON object".to_string())?;
            let env = settings.get("env").ok_or_else(|| {
                "provider.settingsConfig.env is required for claude templates".to_string()
            })?;
            if !env.is_object() {
                return Err("provider.settingsConfig.env must be an object".to_string());
            }
        }
        AppType::Codex => {
            let settings = provider
                .settings_config
                .as_object()
                .ok_or_else(|| "provider.settingsConfig must be a JSON object".to_string())?;
            let auth = settings.get("auth").ok_or_else(|| {
                "provider.settingsConfig.auth is required for codex templates".to_string()
            })?;
            if !auth.is_object() {
                return Err("provider.settingsConfig.auth must be an object".to_string());
            }
            if let Some(config) = settings.get("config") {
                if !(config.is_string() || config.is_null()) {
                    return Err(
                        "provider.settingsConfig.config must be a string or null".to_string()
                    );
                }
            }
        }
        _ => {}
    }

    Ok(())
}

impl TemplateProvider {
    pub fn into_provider(self) -> Provider {
        Provider {
            id: self.id,
            name: self.name,
            settings_config: self.settings_config,
            website_url: self.website_url,
            category: self.category,
            created_at: None,
            sort_index: None,
            notes: self.notes,
            meta: None,
            icon: self.icon,
            icon_color: self.icon_color,
            in_failover_queue: false,
        }
    }

    fn from_provider(provider: &Provider) -> Self {
        Self {
            id: provider.id.clone(),
            name: provider.name.clone(),
            settings_config: provider.settings_config.clone(),
            website_url: provider.website_url.clone(),
            category: provider.category.clone(),
            notes: provider.notes.clone(),
            icon: provider.icon.clone(),
            icon_color: provider.icon_color.clone(),
        }
    }
}

fn ensure_supported_export_app(app_type: &AppType) -> Result<(), String> {
    match app_type {
        AppType::Claude | AppType::Codex => Ok(()),
        _ => Err(format!(
            "unsupported app '{}' for CLI template workflow; only claude and codex are supported",
            app_type.as_str()
        )),
    }
}

fn export_app_label(app_type: &AppType) -> Result<&'static str, String> {
    match app_type {
        AppType::Claude => Ok("Claude"),
        AppType::Codex => Ok("Codex"),
        _ => Err(format!(
            "unsupported app '{}' for CLI template workflow; only claude and codex are supported",
            app_type.as_str()
        )),
    }
}

fn indent_block(value: &str, spaces: usize) -> String {
    let prefix = " ".repeat(spaces);
    value
        .lines()
        .map(|line| format!("{prefix}{line}"))
        .collect::<Vec<_>>()
        .join("\n")
}
