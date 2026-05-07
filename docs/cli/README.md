# CC Switch CLI

`cc-switch-cli` is a companion command-line interface for managing Claude and Codex providers stored by CC Switch.

It works against the same local CC Switch database and generated config files as the desktop app, but it does not require the GUI process to be running.

For downstream maintenance and release workflow notes, see [CLI Development Notes](DEVELOPMENT.md).

## Command Summary

```text
cc-switch-cli --list [PROVIDER]
cc-switch-cli --status
cc-switch-cli template init --app <claude|codex> --output <FILE> [--id <ID>] [--name <NAME>] [--force]
cc-switch-cli template export --app <claude|codex> --output <DIR> [--force]
cc-switch-cli validate --file <FILE>
cc-switch-cli apply --file <FILE> [--switch]
cc-switch-cli providers list --app <claude|codex>
cc-switch-cli providers use --app <claude|codex> --id <ID>
```

## Global Commands

### `--list`

Lists configured providers in a YAML-like format.

Examples:

```bash
./docker-out/bin/cc-switch-cli --list
./docker-out/bin/cc-switch-cli --list zhizz-deepseek
```

Behavior:

- `--list` with no value prints provider summaries for Claude and Codex.
- `--list <provider>` prints the matching provider and its configured models.
- A selected provider is marked with `*` on the `name:` line.
- Matching accepts either the provider ID or the provider display name.

Example output:

```yaml
claude:
  current: zhizz-deepseek *
  providers:
    - name: "Claude Official"
    - name: "zhizz-deepseek" *

provider:
  app: claude
  name: "zhizz-deepseek" *
  models:
    - "deepseek-chat"
    - "deepseek-reasoner"
```

### `--status`

Prints runtime information for the CLI and the local CC Switch installation.

Example:

```bash
./docker-out/bin/cc-switch-cli --status
```

Output includes:

- CLI version
- executable path
- home directory
- CC Switch app config directory
- SQLite database path
- Claude config directory and settings path
- Codex config directory, auth path, and config path
- current Claude provider
- current Codex provider

## Template Workflow

The template commands use a YAML document format for creating, exporting, validating, and applying provider definitions.

Typical workflow:

1. Run `template init` to generate a starter YAML file.
2. Edit the file with your real endpoint, model, and credentials.
3. Run `validate` to check the template.
4. Run `apply` to create or update the provider.
5. Add `--switch` to `apply` if you want to activate it immediately.

### `template init`

Creates a starter YAML template file without reading the database.

Examples:

```bash
./docker-out/bin/cc-switch-cli template init --app claude --output ./provider.yaml
./docker-out/bin/cc-switch-cli template init --app codex --output ./provider.yaml --id zhizz-demo --name "Zhizz Demo"
```

Arguments:

- `--app`: required; must be `claude` or `codex`
- `--output`: required; output YAML file path
- `--id`: optional; defaults to `example-provider`
- `--name`: optional; defaults to `Example Provider`
- `--force`: optional; overwrite an existing file

Behavior:

- Creates parent directories automatically if needed.
- Refuses to overwrite an existing file unless `--force` is set.
- Generates different starter payloads for Claude and Codex.

Claude starter templates include a `settingsConfig.env` block, for example:

```yaml
version: 1
app: claude
provider:
  id: example-provider
  name: Example Provider
  category: third_party
  websiteUrl: https://example.com
  settingsConfig:
    env:
      ANTHROPIC_BASE_URL: https://api.example.com/anthropic
      ANTHROPIC_AUTH_TOKEN: ""
      ANTHROPIC_MODEL: claude-sonnet-4-20250514
```

Codex starter templates include `settingsConfig.auth` and a TOML `settingsConfig.config` block.

### `template export`

Exports every provider for one app from the CC Switch database into YAML template files.

Examples:

```bash
./docker-out/bin/cc-switch-cli template export --app claude --output ./claude-templates
./docker-out/bin/cc-switch-cli template export --app codex --output ./codex-templates --force
```

Arguments:

- `--app`: required; must be `claude` or `codex`
- `--output`: required; output directory for the exported YAML files
- `--force`: optional; overwrite existing exported files in that directory

Behavior:

- Reads all providers for the selected app from the local CC Switch database.
- Writes one YAML file per provider into the output directory.
- Uses the provider name as the base filename, sanitized for filesystem-safe YAML names.
- If multiple providers share the same name, numeric suffixes are added to avoid collisions.
- Creates the output directory automatically if it does not exist.
- Fails if the selected app has no saved providers.

Warning:

- Exported templates may contain live credentials or tokens if those are stored in the provider settings.
- Review the exported file before sharing it.

## Template Validation And Apply

### `validate`

Validates a template file and checks that its payload is structurally acceptable for storage.

Example:

```bash
./docker-out/bin/cc-switch-cli validate --file ./provider.yaml
```

Validation rules include:

- `version` must be `1`
- `app` must be `claude` or `codex`
- `provider.id` must be non-empty
- `provider.name` must be non-empty
- Claude templates must contain `provider.settingsConfig.env`
- Codex templates must contain `provider.settingsConfig.auth`
- Codex `provider.settingsConfig.config` must be a string or `null`

### `apply`

Creates or updates a provider from a validated template file.

Examples:

```bash
./docker-out/bin/cc-switch-cli apply --file ./provider.yaml
./docker-out/bin/cc-switch-cli apply --file ./provider.yaml --switch
```

Behavior:

- Reads and validates the template.
- Creates the provider if the ID does not exist yet.
- Updates the provider if the ID already exists.
- Preserves some existing metadata when updating, such as `created_at`, `sort_index`, `meta`, and failover state.
- If `--switch` is provided, the CLI also activates that provider.
- Without `--switch`, changing the stored provider does not automatically rewrite the live CLI config unless it was switched.

## Provider Commands

### `providers list`

Lists stored providers for one app in a simple text format.

Example:

```bash
./docker-out/bin/cc-switch-cli providers list --app claude
```

Behavior:

- Prints one provider per line.
- Marks the current provider with `*`.
- Shows provider ID and provider name.

### `providers use`

Switches the active provider for one app.

Example:

```bash
./docker-out/bin/cc-switch-cli providers use --app claude --id zhizz-deepseek
```

Behavior:

- Updates the current provider in the CC Switch state.
- Triggers the same provider switch workflow used by the desktop app.

## Notes

- The CLI currently supports template workflows only for `claude` and `codex`.
- The CLI reads from the same database as the GUI, usually `~/.cc-switch/cc-switch.db`.
- For most tools, switching providers affects future CLI sessions; you may need to restart the target CLI process or terminal.