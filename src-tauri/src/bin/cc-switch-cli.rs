use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};
use toml::Value as TomlValue;

use cc_switch_lib::{
    export_provider_template, get_app_config_dir, get_claude_config_dir, get_claude_settings_path,
    get_codex_auth_path, get_codex_config_dir, get_codex_config_path, get_home_dir,
    merge_template_provider, parse_template_str, starter_template, validate_template_document,
    AppState, AppType, Database, Provider, ProviderService, TemplateDocument,
};

#[derive(Parser, Debug)]
#[command(name = "cc-switch-cli")]
#[command(about = "CC Switch companion CLI for Claude Code and Codex")]
#[command(arg_required_else_help = true)]
#[command(after_help = "Examples:\n  cc-switch-cli --list\n  cc-switch-cli --list zhizz-deepseek\n  cc-switch-cli --status\n  cc-switch-cli template init --app claude --output ./provider.yaml\n  cc-switch-cli apply --file ./provider.yaml --switch")]
struct Cli {
    #[arg(
        long,
        num_args = 0..=1,
        default_missing_value = "__all__",
        conflicts_with = "status",
        value_name = "PROVIDER",
        help = "List all providers, or list models for a specific provider"
    )]
    list: Option<String>,
    #[arg(
        long,
        action = ArgAction::SetTrue,
        conflicts_with = "list",
        help = "Show version, config paths, and current providers"
    )]
    status: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    #[command(about = "Create or export provider template YAML files")]
    Template(TemplateCommand),
    #[command(about = "Validate a provider template file")]
    Validate(FileCommand),
    #[command(about = "Create or update a provider from a template file")]
    Apply(ApplyCommand),
    #[command(about = "List saved providers or switch the active provider")]
    Providers(ProvidersCommand),
}

#[derive(Args, Debug)]
#[command(arg_required_else_help = true)]
struct TemplateCommand {
    #[command(subcommand)]
    command: TemplateSubcommand,
}

#[derive(Subcommand, Debug)]
enum TemplateSubcommand {
    #[command(about = "Write a starter template YAML file")]
    Init(TemplateInitCommand),
    #[command(about = "Export all providers for one app as template YAML files")]
    Export(TemplateExportCommand),
}

#[derive(Args, Debug)]
#[command(after_help = "Example:\n  cc-switch-cli template init --app claude --output ./provider.yaml --id my-provider --name \"My Provider\"")]
struct TemplateInitCommand {
    #[arg(
        long,
        value_enum,
        value_name = "claude|codex",
        help = "Target app for the new template"
    )]
    app: SupportedApp,
    #[arg(
        long,
        value_name = "provider.yaml",
        help = "Output path for the generated YAML file"
    )]
    output: PathBuf,
    #[arg(long, default_value = "example-provider", help = "Provider ID to write into the template")]
    id: String,
    #[arg(long, default_value = "Example Provider", help = "Provider display name to write into the template")]
    name: String,
    #[arg(long, help = "Overwrite the output file if it already exists")]
    force: bool,
}

#[derive(Args, Debug)]
#[command(after_help = "Example:\n  cc-switch-cli template export --app claude --output ./claude-templates")]
struct TemplateExportCommand {
    #[arg(
        long,
        value_enum,
        value_name = "claude|codex",
        help = "App that owns the provider"
    )]
    app: SupportedApp,
    #[arg(
        long,
        value_name = "export-dir",
        help = "Output directory for the exported YAML files"
    )]
    output: PathBuf,
    #[arg(long, help = "Overwrite exported files if they already exist")]
    force: bool,
}

#[derive(Args, Debug)]
struct FileCommand {
    #[arg(long, help = "Path to the template YAML file")]
    file: PathBuf,
}

#[derive(Args, Debug)]
#[command(after_help = "Example:\n  cc-switch-cli apply --file ./provider.yaml --switch")]
struct ApplyCommand {
    #[arg(long, help = "Path to the template YAML file")]
    file: PathBuf,
    #[arg(long, help = "Switch to the provider after creating or updating it")]
    switch: bool,
}

#[derive(Args, Debug)]
#[command(arg_required_else_help = true)]
struct ProvidersCommand {
    #[command(subcommand)]
    command: ProvidersSubcommand,
}

#[derive(Subcommand, Debug)]
enum ProvidersSubcommand {
    #[command(about = "List stored providers for one app")]
    List(ProvidersListCommand),
    #[command(about = "Switch the active provider for one app")]
    Use(ProvidersUseCommand),
}

#[derive(Args, Debug)]
struct ProvidersListCommand {
    #[arg(long, value_enum, help = "App whose providers should be listed")]
    app: SupportedApp,
}

#[derive(Args, Debug)]
struct ProvidersUseCommand {
    #[arg(long, value_enum, help = "App whose active provider should be changed")]
    app: SupportedApp,
    #[arg(long, help = "Provider ID to switch to")]
    id: String,
}

#[derive(Clone, Debug, ValueEnum)]
enum SupportedApp {
    Claude,
    Codex,
}

impl SupportedApp {
    fn to_app_type(&self) -> AppType {
        match self {
            SupportedApp::Claude => AppType::Claude,
            SupportedApp::Codex => AppType::Codex,
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let cli = Cli::parse();

    if let Some(list_value) = cli.list.as_deref() {
        return if list_value == "__all__" {
            run_list_providers()
        } else {
            run_list_provider_models(list_value)
        };
    }

    if cli.status {
        return run_status();
    }

    match cli.command {
        Some(Command::Template(cmd)) => run_template_command(cmd),
        Some(Command::Validate(cmd)) => run_validate_command(cmd),
        Some(Command::Apply(cmd)) => run_apply_command(cmd),
        Some(Command::Providers(cmd)) => run_providers_command(cmd),
        None => Err("no command provided; use --help to see available commands".to_string()),
    }
}

fn run_list_providers() -> Result<(), String> {
    let state = init_state()?;

    for (index, app_type) in [AppType::Claude, AppType::Codex].into_iter().enumerate() {
        if index > 0 {
            println!();
        }

        let providers =
            ProviderService::list(&state, app_type.clone()).map_err(|e| e.to_string())?;
        let current_id =
            ProviderService::current(&state, app_type.clone()).map_err(|e| e.to_string())?;

        println!("{}:", app_type.as_str());

        if providers.is_empty() {
            println!("  current: <none>");
            println!("  providers: []");
            continue;
        }

        if current_id.trim().is_empty() {
            println!("  current: <none>");
        } else {
            let current_name = providers
                .get(&current_id)
                .map(provider_display_name)
                .unwrap_or("<missing>");
            println!("  current: {} *", current_name);
        }
        println!("  providers:");

        for provider in providers.values() {
            let selected_suffix = if provider.id == current_id { " *" } else { "" };
            println!(
                "    - name: {}{}",
                yaml_string(provider_display_name(provider)),
                selected_suffix
            );
        }
    }

    Ok(())
}

fn run_list_provider_models(query: &str) -> Result<(), String> {
    let state = init_state()?;
    let mut matches = Vec::new();

    for app_type in [AppType::Claude, AppType::Codex] {
        let providers =
            ProviderService::list(&state, app_type.clone()).map_err(|e| e.to_string())?;
        let current_id =
            ProviderService::current(&state, app_type.clone()).map_err(|e| e.to_string())?;

        for provider in providers.values() {
            if provider.id == query || provider_display_name(provider) == query {
                matches.push((app_type.clone(), current_id.clone(), provider.clone()));
            }
        }
    }

    if matches.is_empty() {
        return Err(format!("provider '{}' not found", query));
    }

    for (index, (app_type, current_id, provider)) in matches.into_iter().enumerate() {
        if index > 0 {
            println!();
        }

        let models = provider_model_entries(&app_type, &provider);
        println!("provider:");
        println!("  app: {}", app_type.as_str());
        let selected_suffix = if provider.id == current_id { " *" } else { "" };
        println!(
            "  name: {}{}",
            yaml_string(provider_display_name(&provider)),
            selected_suffix
        );
        println!("  models:");
        if models.is_empty() {
            println!("    - {}", yaml_string("<unset>"));
        } else {
            for model in models {
                println!("    - {}", yaml_string(&model));
            }
        }
    }

    Ok(())
}

fn run_status() -> Result<(), String> {
    let state = init_state()?;
    let executable = std::env::current_exe()
        .map_err(|e| format!("failed to resolve current executable: {e}"))?;
    let app_config_dir = get_app_config_dir();
    let db_path = app_config_dir.join("cc-switch.db");

    println!("version: {}", env!("CARGO_PKG_VERSION"));
    println!("executable: {}", executable.display());
    println!("home: {}", get_home_dir().display());
    println!("app config dir: {}", app_config_dir.display());
    println!("database: {}", db_path.display());
    println!("claude config dir: {}", get_claude_config_dir().display());
    println!(
        "claude settings path: {}",
        get_claude_settings_path().display()
    );
    println!("codex config dir: {}", get_codex_config_dir().display());
    println!("codex auth path: {}", get_codex_auth_path().display());
    println!("codex config path: {}", get_codex_config_path().display());

    for app_type in [AppType::Claude, AppType::Codex] {
        let current_id =
            ProviderService::current(&state, app_type.clone()).map_err(|e| e.to_string())?;
        if current_id.trim().is_empty() {
            println!("current {} provider: <none>", app_type.as_str());
        } else {
            let current_name = state
                .db
                .get_provider_by_id(&current_id, app_type.as_str())
                .map_err(|e| e.to_string())?
                .map(|provider| provider_display_name(&provider).to_string())
                .unwrap_or_else(|| "<missing>".to_string());
            println!("current {} provider: {}", app_type.as_str(), current_name);
        }
    }

    Ok(())
}

fn run_template_command(cmd: TemplateCommand) -> Result<(), String> {
    match cmd.command {
        TemplateSubcommand::Init(init) => {
            let app_type = init.app.to_app_type();
            let content = starter_template(&app_type, &init.id, &init.name)?;
            write_output_file(&init.output, &content, init.force)?;
            println!("wrote template: {}", init.output.display());
            Ok(())
        }
        TemplateSubcommand::Export(export) => {
            let state = init_state()?;
            let app_type = export.app.to_app_type();
            let providers =
                ProviderService::list(&state, app_type.clone()).map_err(|e| e.to_string())?;
            if providers.is_empty() {
                return Err(format!("no providers configured for {}", app_type.as_str()));
            }

            ensure_output_directory(&export.output)?;

            let mut providers = providers.into_values().collect::<Vec<_>>();
            providers.sort_by(|left, right| left.id.cmp(&right.id));
            let mut used_file_stems = HashMap::new();

            let mut exported = 0usize;
            for provider in providers {
                let file_name = export_file_name(&provider, &mut used_file_stems);
                let output_path = export.output.join(file_name);
                let content = export_provider_template(&app_type, &provider)?;
                write_output_file(&output_path, &content, export.force)?;
                println!(
                    "exported {} provider '{}' to {}",
                    app_type.as_str(),
                    provider_display_name(&provider),
                    output_path.display()
                );
                exported += 1;
            }

            println!(
                "exported {} {} provider template(s) to {}",
                exported,
                app_type.as_str(),
                export.output.display()
            );
            Ok(())
        }
    }
}

fn run_validate_command(cmd: FileCommand) -> Result<(), String> {
    let state = init_state()?;
    let parsed = parse_template_file(&cmd.file)?;
    let app_type = validate_template_document(&parsed)?;
    let provider = parsed.provider.into_provider();
    ProviderService::prepare_for_storage(&state, app_type.clone(), provider)
        .map_err(|e| e.to_string())?;
    println!("template is valid for {}", app_type.as_str());
    Ok(())
}

fn run_apply_command(cmd: ApplyCommand) -> Result<(), String> {
    let state = init_state()?;
    let parsed = parse_template_file(&cmd.file)?;
    let app_type = validate_template_document(&parsed)?;
    let provider = parsed.provider.into_provider();
    let existing = state
        .db
        .get_provider_by_id(&provider.id, app_type.as_str())
        .map_err(|e| e.to_string())?;
    let provider = merge_template_provider(existing.as_ref(), provider);
    let action = if existing.is_some() {
        "updated"
    } else {
        "created"
    };

    let current_id =
        ProviderService::current(&state, app_type.clone()).map_err(|e| e.to_string())?;
    let provider_id = provider.id.clone();

    ProviderService::upsert_without_switch(&state, app_type.clone(), provider)
        .map_err(|e| e.to_string())?;

    if cmd.switch {
        ProviderService::switch(&state, app_type.clone(), &provider_id)
            .map_err(|e| e.to_string())?;
        println!(
            "{action} and switched {} provider '{}'",
            app_type.as_str(),
            provider_id
        );
    } else {
        if current_id == provider_id {
            println!(
                "{action} provider '{}' for {}, but it is also current; run 'providers use' or apply with --switch to sync live config",
                provider_id,
                app_type.as_str()
            );
        } else {
            println!(
                "{action} provider '{}' for {}",
                provider_id,
                app_type.as_str()
            );
        }
    }

    Ok(())
}

fn run_providers_command(cmd: ProvidersCommand) -> Result<(), String> {
    match cmd.command {
        ProvidersSubcommand::List(list) => {
            let state = init_state()?;
            let app_type = list.app.to_app_type();
            let providers =
                ProviderService::list(&state, app_type.clone()).map_err(|e| e.to_string())?;
            let current_id =
                ProviderService::current(&state, app_type.clone()).map_err(|e| e.to_string())?;

            if providers.is_empty() {
                println!("no providers configured for {}", app_type.as_str());
                return Ok(());
            }

            for provider in providers.values() {
                let marker = if provider.id == current_id { "*" } else { " " };
                println!("{} {}\t{}", marker, provider.id, provider.name);
            }

            Ok(())
        }
        ProvidersSubcommand::Use(use_cmd) => {
            let state = init_state()?;
            let app_type = use_cmd.app.to_app_type();
            ProviderService::switch(&state, app_type.clone(), &use_cmd.id)
                .map_err(|e| e.to_string())?;
            println!("switched {} to '{}'", app_type.as_str(), use_cmd.id);
            Ok(())
        }
    }
}

fn init_state() -> Result<AppState, String> {
    let db = Arc::new(Database::init().map_err(|e| e.to_string())?);
    Ok(AppState::new(db))
}

fn parse_template_file(path: &Path) -> Result<TemplateDocument, String> {
    let content =
        fs::read_to_string(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    parse_template_str(&path.display().to_string(), &content)
}

fn provider_model_entries(app_type: &AppType, provider: &Provider) -> Vec<String> {
    match app_type {
        AppType::Claude => {
            let env = provider
                .settings_config
                .get("env")
                .and_then(|value| value.as_object());
            let mut models = Vec::new();

            if let Some(primary) = env
                .and_then(|map| map.get("ANTHROPIC_MODEL"))
                .and_then(|value| value.as_str())
            {
                models.push(primary.to_string());
            }

            for key in [
                ("haiku", "ANTHROPIC_DEFAULT_HAIKU_MODEL"),
                ("sonnet", "ANTHROPIC_DEFAULT_SONNET_MODEL"),
                ("opus", "ANTHROPIC_DEFAULT_OPUS_MODEL"),
            ] {
                if let Some(value) = env
                    .and_then(|map| map.get(key.1))
                    .and_then(|value| value.as_str())
                {
                    let value = value.to_string();
                    if !models.contains(&value) {
                        models.push(value);
                    }
                }
            }

            models
        }
        AppType::Codex => provider
            .settings_config
            .get("config")
            .and_then(|value| value.as_str())
            .and_then(extract_codex_model)
            .map(|model| vec![model])
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn provider_display_name(provider: &Provider) -> &str {
    let name = provider.name.trim();
    if name.is_empty() {
        provider.id.as_str()
    } else {
        provider.name.as_str()
    }
}

fn yaml_string(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{}\"", escaped)
}

fn extract_codex_model(config_text: &str) -> Option<String> {
    toml::from_str::<TomlValue>(config_text)
        .ok()?
        .get("model")?
        .as_str()
        .map(ToOwned::to_owned)
}

fn ensure_output_directory(path: &Path) -> Result<(), String> {
    if path.exists() && !path.is_dir() {
        return Err(format!(
            "output path exists and is not a directory: {}",
            path.display()
        ));
    }

    fs::create_dir_all(path)
        .map_err(|e| format!("failed to create directory {}: {e}", path.display()))
}

fn safe_file_stem(value: &str) -> String {
    let sanitized = value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
                ch
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string();

    if sanitized.is_empty() {
        "provider".to_string()
    } else {
        sanitized
    }
}

fn export_file_name(provider: &Provider, used_file_stems: &mut HashMap<String, usize>) -> String {
    let preferred_name = provider.name.trim();
    let base_name = if preferred_name.is_empty() {
        "provider"
    } else {
        preferred_name
    };

    let stem = safe_file_stem(base_name);
    let counter = used_file_stems.entry(stem.clone()).or_insert(0);
    *counter += 1;

    if *counter == 1 {
        format!("{}.yaml", stem)
    } else {
        format!("{}-{}.yaml", stem, counter)
    }
}

fn write_output_file(path: &Path, content: &str, force: bool) -> Result<(), String> {
    if path.exists() && !force {
        return Err(format!(
            "output file already exists: {} (use --force to overwrite)",
            path.display()
        ));
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create directory {}: {e}", parent.display()))?;
    }

    fs::write(path, content).map_err(|e| format!("failed to write {}: {e}", path.display()))
}
