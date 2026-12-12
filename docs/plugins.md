# Plugins and feature switches

A **profile** is a named directory under `$DSH_HOME/profiles/<name>` (such as `web`, `headless`, `acp`, or `desktop`) containing its own `package.json` plugin manifest and `cordis.patch.yml` configuration. A **plugin** is a JavaScript package attached to a profile to add agent tools, UI views, model adapters, or lifecycle hooks to `dsh` (the `@deepseek-ai/dsh` Node.js CLI).

See [recommended plugin sets](../plugins/recommended.md) for installation choices and [settings](RDSH-SETTINGS.md) for persistent preferences.
The package and feature lists come from [src/plugin_catalog.json](../src/plugin_catalog.json), [plugins/install.sh](../plugins/install.sh), [plugins/install-skills.sh](../plugins/install-skills.sh), and [src/rdsh_config.rs](../src/rdsh_config.rs).

## Installing and updating plugins

### Using the `rdsh plugins` CLI

```sh
rdsh plugins status [--profile <name>] [--plugins-dir <dir>] [--json]
rdsh plugins install [--profile <name>] [--recommended=none|starter|all|id,id] [--no-bundled] [--latest] [--plugins-dir <dir>] [--dry-run] [--json]
rdsh plugins update [--check] [--json]
```

- `rdsh plugins status` reports missing essential and recommended packages for a profile without writing anything.
- `rdsh plugins install` attaches absent essential packages and the selected recommended set (`starter` by default on `web` and `desktop`, `none` on `headless`). Release installs unpack bundled plugins into `$DSH_HOME/rdsh-plugins/current/plugins` when `--plugins-dir` is omitted.
- `rdsh plugins update` updates the release copy of bundled plugins (run with `--check` to inspect without modifying files). Set `RDSH_PLUGINS_SKIP_UPDATE=1` or `RDSH_PLUGINS_UPDATE_INTERVAL_HOURS` (default `24`) to control automatic background checks.
- The `desktop` profile is reserved for the Electron Desktop app and cannot be edited by `dsh plugin`. Use `rdsh desktop install` instead (see [desktop.md](desktop.md)).

### Using the checkout shell scripts

From a repository checkout, [plugins/install.sh](../plugins/install.sh) installs packages into `$DSH_HOME/profiles/<profile>/package.json`:

```sh
PROFILE=web ./plugins/install.sh [--recommended=all|starter|none|list|id,id] [--list]
```

Supported environment overrides for `plugins/install.sh`: `PROFILE`, `DRY_RUN`, `RECOMMENDED`, `SOUND`, `GITVIEW`, `COMPUTE`, `EASY_WORK`, `SUBAGENTS`, `SUBAGENT_ROUTE`, `UI_COMFORT`, `INTELLIGENT_UI`, `TRANSLATION`, and `RDSH_BIN`.

To install or refresh filesystem skills (the bundled `plugins/skills/rdsh-docs` skill and third-party `ponytail*` skills) under `$DSH_HOME/skills` while saving backups to `$DSH_HOME/skill-backups/`:

```sh
DSH_HOME=~/.dsh ./plugins/install-skills.sh
```

Set `DRY_RUN=1` to preview or `FORCE=1` to overwrite existing skill directories after backing them up.

## Essential plugins

`rdsh plugins install` and `plugins/install.sh` always attach the essential tier for the target profile.

### dsh-tool-present

Package `@deepseek-ai/dsh-tool-present` (npm, all profiles). Shows final deliverables as file cards.

### dsh-tool-ask-user

Package `@deepseek-ai/dsh-tool-ask-user` (npm, all profiles). Prompts the user mid-run.

### dsh-tool-str-replace-editor

Package `@deepseek-ai/dsh-tool-str-replace-editor` (npm, all profiles). Provides view, create, and `str_replace` file editing.

### dsh-skill-office

Package `@deepseek-ai/dsh-skill-office` (npm, all profiles). Provides Word, PowerPoint, Excel, and PDF conversion skills.

### dsh-hooks-claude-code

Package `@deepseek-ai/dsh-hooks-claude-code` (npm, all profiles). Loads an existing Claude Code `hooks.json`.

### dsh-tool-bash-persistent

Package `@deepseek-ai/dsh-tool-bash-persistent` (npm, all profiles). Runs a persistent shell preserving working directory, environment variables, and background jobs.

### dsh-mcp-client

Package `@deepseek-ai/dsh-mcp-client` (npm, all profiles). Loads tools from external MCP servers.

### rdsh-settings

Bundled (`plugins/rdsh-settings/`, all profiles). Adds the `rdsh` section in DSH settings, Discord RPC presence (`/api/rdsh-discord`, `/api/rdsh-discord/icon`), and `$DSH_HOME/rdsh.json` config editing.

### rdsh-mobile-ui

Bundled (`plugins/rdsh-mobile-ui/`, all profiles). Provides a phone-width (`<= 767px`) Web chat layout adapted from `Smart-DSH`.

### dsh-mobile-maxxing

Bundled (`plugins/dsh-mobile-maxxing/`, all profiles). Provides an installable PWA, phone and tablet UX, in-app banners, and Web Push notifications.

### rdsh-answer-guard

Bundled (`plugins/rdsh-answer-guard/`, all profiles). Restates reasoning-only turns as visible reply text (`features.answer_guard`, `RDSH_LANG`).

### rdsh-web-search-searxng

Bundled (`plugins/rdsh-web-search-searxng/`, all profiles). Pins delegated `dsh` `web_search` to local `rustxng` or SearXNG via `RDSH_SEARXNG_URL` and `DSH_WEB_SEARCH_PROVIDER`.

### rdsh-update-banner

Bundled (`plugins/rdsh-update-banner/`, `web` profile only). Shows a dismissible Web UI update banner (`/api/rdsh-update/events`, `/api/rdsh-update/dismiss`, `/api/rdsh-update/dsh/run`).

### rdsh-web-cache

Bundled (`plugins/rdsh-web-cache/`, `web` profile only). Serves Rust-precompressed `/assets/*` bundles (`RDSH_WEB_ASSETS`, `RDSH_WEB_CACHE`) with `Cache-Control: immutable`.

### rdsh-no-feedback

Bundled (`plugins/rdsh-no-feedback/`, attached when `features.feedback` is `false`). Disables DSH message Like/Dislike buttons and `/feedback` commands.

### rdsh-no-feedback-client

Bundled (`plugins/rdsh-no-feedback-client/`, attached when `features.feedback` is `false`). Browser client half of `rdsh-no-feedback` that hides the sidebar Feedback row.

## Recommended plugins

Recommended plugins are add-on extensions selected by `--recommended` (or `RECOMMENDED`). Items marked starter are enabled by default for the `web` and `desktop` profiles.

### rdsh-compaction

ID `compaction`, bundled (`plugins/rdsh-compaction/`, opt-in). Applies Native Compaction policies (`rdsh-compaction.json`) and summary instructions for headless and Web presets (`RDSH_BIN`, `RDSH_DSH_COMPACTION_BASIC`).

### rdsh-llm-native

ID `llm-native`, bundled (`plugins/rdsh-llm-native/`, opt-in). Adds OpenAI Responses API (`/responses/compact`) and Anthropic `/messages` adapter routes configured through `cordis.patch.yml`.

### rdsh-translation

ID `translation`, bundled (`plugins/rdsh-translation/`, starter). Adds Japanese translation controls and preview in the Web UI (`RDSH_LANG`).

### rdsh-compute

ID `compute`, bundled (`plugins/rdsh-compute/`, opt-in). Provides an opt-in Node bridge to the `rdsh compute` stdio worker for pure token work (`RDSH_COMPUTE`, 1 MiB and 5s limits).

### rdsh-easy-work

ID `easy-work`, bundled (`plugins/rdsh-easy-work/`, opt-in). Provides a folder-first, reversible file organization workflow.

### rdsh-subagent-optimizer

ID `subagents`, bundled (`plugins/rdsh-subagent-optimizer/`, starter). Adds the bounded fresh-context exploration subagent tool (`rdsh_explore`).

### rdsh-ui-comfort

ID `ui-comfort`, bundled (`plugins/rdsh-ui-comfort/`, opt-in). Requires double Enter (1.5s window) to send Web chat messages and Ctrl/Cmd+Enter when editing goals.

### rdsh-subagent-route

ID `subagent-route`, bundled (`plugins/rdsh-subagent-route/`, opt-in). Configures provider, model, and reasoning effort for new child subagents.

### dsh-sound-notifications

ID `sound`, GitHub (`github:cwd514/dsh-sound-notifications`, starter). Plays sound effects and triggers desktop notifications on turn completion.

### dsh-gitview

ID `gitview`, GitHub (`github:yugapor/dsh-gitview`, starter). Adds a Git status and diff panel in the Web sidebar.

### dsh-intelligent-ui

ID `intelligent-ui`, bundled (`plugins/dsh-intelligent-ui/`, starter). Adds interactive visual answers (`render_ui` tool) for charts, tables, comparisons, and forms.

## Additional bundled plugins, source patches, and skills

These directories are under `plugins/` and are installed manually with `dsh plugin --profile <name> add <path>`, applied to an upstream checkout, or installed by `plugins/install-skills.sh`.

### rdsh-agent-ui

Plugin (`plugins/rdsh-agent-ui/`). Renders in-conversation interactive cards, charts, tables, and choices via `/api/rdsh-agent-ui/surface` and `/api/rdsh-agent-ui/action`. Test command: `node --test plugins/rdsh-agent-ui/test/*.test.mjs`.

### rdsh-budget-guard

Plugin (`plugins/rdsh-budget-guard/`). Loopback model-call budget guard hook talking to `/api/budget/producer/*` on `127.0.0.1` (`0.2.0-rc.2`, `0.2.2-rc.5`).

### rdsh-devin-cli

Plugin (`plugins/rdsh-devin-cli/`). Approval-gated delegation to `~/.local/bin/devin` in the current workspace without model SDK dependencies. Test command: `npm test --prefix plugins/rdsh-devin-cli`.

### rdsh-direct-models

Plugin (`plugins/rdsh-direct-models/`). Official SDK and Claude CLI JSON turn bridge (`agy-sdk.mjs`, `agy-sdk.py`, `cursor-sdk.mjs`, `claude-cli.mjs`, `devin-tool.mjs`) used by `rdsh native-tui` and `rdsh native-web`. Test command: `npm test --prefix plugins/rdsh-direct-models`.

### rdsh-llm-muse-code-subscription

Plugin (`plugins/rdsh-llm-muse-code-subscription/`). Opt-in Muse Code subscription compatibility adapter for `@deepseek-ai/dsh-llm`. Test command: `npm test --prefix plugins/rdsh-llm-muse-code-subscription`.

### rdsh-mcp-exposure

Plugin (`plugins/rdsh-mcp-exposure/`). Exact-name versus pattern MCP tool exposure filtering (`direct`, `deferred`, `hidden`) and diagnostics. Test command: `npm test --prefix plugins/rdsh-mcp-exposure`.

### rdsh-mcp-oauth

Plugin (`plugins/rdsh-mcp-oauth/`). OAuth login and credential seam CLI for MCP servers (`node plugins/rdsh-mcp-oauth/cli.mjs verify-seam|install-seam|diagnose|login|finish`). Test command: `npm test --prefix plugins/rdsh-mcp-oauth`.

### rdsh-model-call

Plugin (`plugins/rdsh-model-call/`). Exposes the `model_call` tool delegating prompts through the DSH subagent workspace and permission runtime. Test command: `node --test plugins/rdsh-model-call/test/*.test.mjs`.

### rdsh-ptc-catalog

Plugin (`plugins/rdsh-ptc-catalog/`). Scope-bound SDK discovery and catalog presentation for `@deepseek-ai/dsh-tools` `0.2.2-rc.5` PTC runtime (refuses guarded native mode). Test command: `npm test --prefix plugins/rdsh-ptc-catalog`.

### rdsh-release-probe

Plugin (`plugins/rdsh-release-probe/`). Qualification-only Cordis plugin gated by `features.release_probe` and loopback `RDSH_RELEASE_PROBE_BASE`.

### rdsh-session-cleanup

Plugin (`plugins/rdsh-session-cleanup/`). Attaches `cleanupSessionResourcesAsync` cleanup for the `headless` profile (`@earendil-works/pi-ai`). Test command: `node --test plugins/rdsh-session-cleanup/test/*.test.mjs`.

### rdsh-tui-admin

Plugin (`plugins/rdsh-tui-admin/`). Host administration schemas (`rdshTuiAdmin/catalog`, `rdshTuiAdmin/readSettingsDocument`, `rdshTuiAdmin/saveSettingsDocument`) for the Rust TUI. Test command: `node --test plugins/rdsh-tui-admin/test/*.test.mjs`.

### mcp-resource-artifacts

Source patch (`plugins/mcp-resource-artifacts/`). Verified DSH MCP resource artifact source patch (8 MiB and 16 MiB limits). Check or apply with `node plugins/mcp-resource-artifacts/source-patch.mjs --source <dir> --check|--apply`.

### workflow-board

Source patch (`plugins/workflow-board/`). Verified DSH workflow member board source patch (390px and 1440px responsive breakpoints). Check or apply with `node plugins/workflow-board/source-patch.mjs --source <dir> --check|--apply`.

### rdsh-docs

Skill (`plugins/skills/rdsh-docs/`). Bundled `dsh` filesystem skill with focused `rdsh` documentation references, installed into `$DSH_HOME/skills` by [plugins/install-skills.sh](../plugins/install-skills.sh). Test command: `node --test dashboard/test/rdsh-docs-skill.test.mjs`.

## Feature switches (`rdsh features`)

Feature flags are persisted in `$DSH_HOME/rdsh.json` under `"features"` and toggled with `rdsh features on <id>` or `rdsh features off <id>`. Run `rdsh features [--json]` to print effective states. The defaults below match `FEATURES` in [src/rdsh_config.rs](../src/rdsh_config.rs):

| Feature | Default | Purpose |
| --- | --- | --- |
| discord | off | Discord RPC presence, off by default (requires the DSH web service running) |
| telemetry | off | Allow delegated DSH to export session telemetry (OpenTelemetry) |
| update_check | on | Look for `rustdsh` updates and show the update banner |
| update_notifications | on | Push a notification when an update is found |
| sound | on | Allow the DSH sound notifications install (installer `SOUND=0` to skip) |
| gitview | on | Allow the DSH git panel install (installer `GITVIEW=0` to skip) |
| serve | off | Local read-only dashboard (`rdsh serve`) |
| search-web | on | SearXNG / `rustxng` web search (`rdsh search-web`, sidecar auto-installs on first use) |
| web_search_bridge | on | Pin delegated `dsh` `web_search` to the local `rustxng` / SearXNG engine when usable |
| context_engine | off | Experimental per-turn context engine (`rdsh context`) |
| dep_graph | on | Static code-dependency graph and change impact (`rdsh deps`) |
| models_sync | on | Refresh provider model catalogs from the daily auto-update run |
| compute | off | Allow the resident compute bridge (`RDSH_COMPUTE=1`) |
| budget_guard | on | Budget guard hook in the DSH plugin |
| answer_guard | on | Ask the model once more when a turn ends with reasoning only |
| feedback | off | DSH Like/Dislike and `/feedback` surface (default off, installs `rdsh-no-feedback`) |
| agent_tool_sandbox | off | Confine `rdsh_inspect` to explicitly shared files without network access or host writes. [Other DSH tools retain their permissions](../SECURITY.md) |
| release_probe | off | Run the release qualification probe when its environment is set |
| setup_web | on | `rdsh setup --web` local setup page |
| sessions_token_cache | on | Cache decompressed session token sizes |
| node_compile_cache | on | Node compile cache for delegated runs (`Node >= 22.1`) |
| web_gzip_level | on | Increase the DSH web server gzip level for a smaller first load |
| web_assets | on | Precompress web shell assets in Rust and serve the bundle with immutable caching |
| compaction_policy | off | Apply per-model compaction thresholds from `rdsh-compaction.json` to DSH at boot |
| zdr | off | Refuse a boot whose compaction would forward prompts to a route not verified as zero data retention |
| slim_lazy_plugins | on | Ask DSH to load plugins lazily in slim mode |
| slim_disable_voice | on | Disable DSH voice features in slim mode |
| slim_disable_auto_review | on | Disable DSH auto review in slim mode |
