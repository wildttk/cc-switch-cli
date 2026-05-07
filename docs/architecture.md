# CC Switch Architecture Note

This note is a developer-focused companion to the shorter architecture summary in the main README. It describes the runtime structure, main data flows, and the design choices that shape the codebase.

## System Overview

CC Switch is a desktop monolith built with:

- React 18 + TypeScript renderer
- Tauri 2 shell and IPC bridge
- Rust backend services
- SQLite as the main application data store
- JSON and live CLI config files as device-level or generated state

The most important architectural decision is that the app does **not** treat external CLI config files as its main database. Instead, CC Switch keeps its own source of truth, then syncs or regenerates live config files when required.

## Runtime Layers

```mermaid
flowchart LR
    subgraph UI[React Renderer]
        MAIN[src/main.tsx]
        APP[src/App.tsx]
        COMP[Feature components]
        QUERY[TanStack Query hooks]
        API[Typed invoke wrappers in src/lib/api]
    end

    subgraph TAURI[Tauri Shell]
        RUN[src-tauri/src/lib.rs run/setup]
        CMD[Tauri command registry]
        EVENTS[Tauri events]
        TRAY[Tray and deep link integration]
    end

    subgraph BACKEND[Rust Backend]
        STORE[AppState]
        SRV[Domain services]
        PROV[ProviderService]
        MCP[McpService]
        PROXY[ProxyService]
        CFG[ConfigService]
    end

    subgraph DATA[Persistence and External State]
        DB[(SQLite cc-switch.db)]
        SETTINGS[settings.json]
        LIVE[Live CLI configs]
        WS[OpenClaw workspace and memory files]
    end

    MAIN --> APP --> COMP --> QUERY --> API --> CMD
    RUN --> CMD
    RUN --> TRAY
    CMD --> STORE
    STORE --> PROV
    STORE --> PROXY
    PROV --> DB
    MCP --> DB
    PROXY --> DB
    CFG --> DB
    PROV --> LIVE
    MCP --> LIVE
    CFG --> LIVE
    CMD --> WS
    CMD --> EVENTS
    EVENTS --> APP
    TRAY --> EVENTS
```

## Frontend Design

The renderer is a single-window React app rooted in `src/`.

- `src/main.tsx` boots the app, installs the query client, theme provider, update provider, and early Tauri event listeners.
- `src/App.tsx` is the application shell. It owns top-level view state, app selection, global listeners, and cross-feature coordination.
- `src/lib/api/` contains typed wrappers around Tauri `invoke()` calls. This is the frontend boundary to the Rust backend.
- `src/lib/query/` contains TanStack Query hooks and mutations, which provide cache invalidation and refresh behavior across the app.
- `src/components/` is organized mostly by product feature: providers, proxy, settings, sessions, skills, prompts, MCP, OpenClaw, workspace, and shared UI primitives.

The frontend intentionally avoids direct filesystem or platform logic. Even seemingly small operations, such as reading a config directory or switching providers, go through the typed backend API.

## Backend Design

The backend composition root is `src-tauri/src/lib.rs`.

It is responsible for:

- Tauri startup and plugin registration
- single-instance behavior
- deep link handling
- tray menu creation and updates
- logging and updater setup
- the full command registry via `tauri::generate_handler!`

The backend runtime state is intentionally small:

- `src-tauri/src/store.rs` exposes `AppState`
- `AppState` holds the database handle and `ProxyService`

Most behavior sits in service modules rather than in Tauri commands:

- `ProviderService`: provider CRUD, switching, backfill, live sync
- `McpService`: unified MCP management and app sync
- `ProxyService`: local proxy, takeover mode, hot-switching, failover
- `ConfigService`: import/export, backup, live sync helpers
- additional services for prompts, skills, usage stats, speed tests, sessions, and WebDAV sync

The Tauri commands are deliberately thin adapters. Their job is to decode parameters, call a service, and return a serializable result.

## Data Model And Storage

CC Switch uses a split storage model:

### SQLite: syncable application state

The main database lives at `~/.cc-switch/cc-switch.db`.

Core tables include:

- `providers`
- `provider_endpoints`
- `mcp_servers`
- `prompts`
- `skills`
- `settings`
- `proxy_config`
- `provider_health`
- `proxy_request_logs`
- usage rollups and pricing tables

This database is the main source of truth for cross-feature state.

### JSON: device-level settings

Device-local settings such as UI preferences, directory overrides, and active-provider preferences are stored outside the database in JSON settings files. This avoids mixing portable state with machine-specific state.

### Live CLI config files: generated outputs

External CLI configs for Claude Code, Codex, Gemini CLI, OpenCode, and OpenClaw are treated as synchronized outputs.

That enables the app to:

- preserve internal consistency
- back up and restore user data safely
- support cross-app views such as provider switching and unified MCP
- recover from partial live-file damage more reliably than a file-only architecture

## Internal API Shape

There is no internal REST or GraphQL API. The app uses Tauri IPC.

The call chain is typically:

1. React component or hook
2. typed wrapper in `src/lib/api/`
3. Tauri command in `src-tauri/src/commands/`
4. service in `src-tauri/src/services/`
5. database and/or live file sync

This gives the project a clear seam between UI and native logic without introducing a separate server process.

## Main Product Domains

The codebase is organized primarily by feature domain rather than by technical layer alone.

- Providers: presets, CRUD, switching, import from live config, terminal launch
- Proxy: local proxy server, takeover mode, hot-switching, failover, request logs, pricing
- MCP: unified MCP server management across supported apps
- Prompts: prompt presets and live-file activation
- Skills: install, enable, sync, backup, repository management
- Sessions: browse and reopen conversation history across supported tools
- OpenClaw workspace: bounded editing for workspace agent files and daily memory files
- Sync and backup: config export/import, WebDAV sync, DB backups
- Managed auth: GitHub Copilot and other account-backed auth flows

The benefit of this design is that each major feature has a predictable cross-layer slice: UI, frontend API wrapper, backend command, service, and persistence.

## Example Workflow: Provider Switching

Provider switching is a good example of how the system works.

### Normal mode

1. The UI triggers a mutation through `useSwitchProviderMutation`.
2. The mutation calls `providersApi.switch()`.
3. The Tauri command forwards to `ProviderService::switch()`.
4. The service validates the target provider.
5. If needed, it backfills the current live config into the previously active provider record.
6. It updates both device-level current-provider settings and database current-provider state.
7. It writes the target provider to the appropriate live config files.
8. It re-syncs MCP state.
9. The frontend refreshes through query invalidation and provider-switched events.

### Proxy takeover mode

When proxy takeover is active and the proxy server is running, provider switching follows a different path.

Instead of performing a normal live-file rewrite, the system hot-switches the logical target inside the proxy-controlled state. It still updates current-provider state, but it avoids clobbering takeover-managed live configs.

This split is one of the most important behavior boundaries in the app.

## Design Strengths

- Clear boundary between renderer and native logic
- SQLite-backed source of truth enables sync, backup, and analytics
- Thin command layer keeps business logic concentrated in services
- Feature-oriented module structure is easy to navigate
- Live config generation allows strong recovery and corruption protection
- Query-driven frontend state avoids ad hoc refresh logic in most cases

## Current Pressure Points

- `src/App.tsx` acts as a large shell and coordination point for many features
- `src-tauri/src/lib.rs` contains a very broad command registry
- frontend and backend domain types are mirrored manually rather than generated from a shared schema

None of these are fatal, but they are the most likely places to feel growth pressure as the product expands.

## Key Files To Read First

If you need to understand the codebase quickly, start here:

- `src/main.tsx`
- `src/App.tsx`
- `src/lib/api/index.ts`
- `src/lib/query/queries.ts`
- `src/lib/query/mutations.ts`
- `src-tauri/src/lib.rs`
- `src-tauri/src/store.rs`
- `src-tauri/src/services/mod.rs`
- `src-tauri/src/services/provider/mod.rs`
- `src-tauri/src/services/proxy.rs`
- `src-tauri/src/database/mod.rs`
- `src-tauri/src/database/schema.rs`

## Short Summary

CC Switch is best understood as a desktop control plane for multiple AI coding tools.

Its architecture is centered on a local SQLite source of truth, a typed Tauri IPC boundary, and Rust service modules that synchronize state out to the live configuration files used by external CLIs. That design is what makes unified provider switching, MCP management, proxy takeover, skills, sessions, and OpenClaw workspace features possible inside one app.