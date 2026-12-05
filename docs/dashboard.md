# Project and harness dashboard (`dashboard/`)

`dashboard/` (`rdsh-project-dashboard`) is a Node.js (`>= 22`) local web dashboard, project state store, and stdio MCP server operated through `dashboard/cli.mjs` (or installed as `rdsh-dashboard` on Windows via [dashboard/install-windows.ps1](../dashboard/install-windows.ps1)).

## Modes, default ports, and state directories

### Project mode

```sh
node dashboard/cli.mjs project --project /path/to/repo [--include-project /path/to/other ...] [--port N] [--no-tailscale] [--open]
```

- Computes a deterministic loopback port in `38100..39099` from the project ID (`38100 + parseInt(id.slice(0, 4), 16) % 1000`) when `--port` is omitted.
- Keeps project state under `~/.local/state/rdsh/dashboard/projects/<project-id>` on Linux and macOS, or `%LOCALAPPDATA%\rdsh\dashboard\projects\<project-id>` on Windows. Override the base directory with `RDSH_DASHBOARD_HOME`.
- Use `--no-tray` or `--tray` on Windows to control the tray launcher.

### Harness mode

```sh
node dashboard/cli.mjs harness [--port 38081] [--harness-port 3081] [--no-tailscale] [--open]
```

- Default dashboard port is `38081` and default `dsh` harness port is `3081`.
- Keeps harness state under `<RDSH_DASHBOARD_HOME>/harness` (or the OS default state home).

### CLI subcommands

- **Lifecycle and state**: `open`, `stop`, `project-id`, `project-move preview|apply|rollback`, `state-migrate inspect|dry-run|apply|rollback|clear-stale-lock`, `diagnostics`, `tunnel`, `revoke-events`.
- **Governance and execution control**: `set-contract`, `acceptance`, `plan`, `recipe`, `cli.mjs routing`, `integration`, `cli.mjs workers`, `cli.mjs agents`, `backup`, `release`.
- **Sessions, costs, and hardware**: `adapters`, `adapter-smoke`, `preflight`, `session-ledger`, `reply-consumer`, `run-history`, `retry-history`, `checkpoint`, `instruction`, `cost-ledger`, `budget`, `gpu`, `resources`, `subagents`.
- **Stdio MCP server**: `node dashboard/cli.mjs mcp --project /path/to/repo`.

### Environment variables

- `RDSH_DASHBOARD_HOME`: override the dashboard state root directory.
- `RDSH_DSH_MODULE_ROOT`: point tests or integrations to an installed `@deepseek-ai` `node_modules` directory.
- `RDSH_HARNESS_PROVIDER`: override the harness provider used in harness mode.
- `RDSH_LANG`: override UI/CLI locale (`en`, `zh-CN`, `ja`, alongside `LANG`, `LC_ALL`, `LC_MESSAGES`, or `--language`).
- `RDSH_BROWSER_PROFILE_DIRECTORY`: browser profile directory used by Windows browser helpers.
- `RDSH_TUNNEL_CLIENT`: path to the tunnel client binary for `rdsh-dashboard tunnel --project <dir> --tunnel-id <id>`.
- `RDSH_WSL_DISTRO`, `RDSH_WSL_HARNESS_BIN`: WSL distribution and harness executable path for Windows-to-WSL integrations.

## CLI adapter catalog

`dashboard/adapter-catalog.mjs` (and `rdsh adapter-catalog`) defines the fixed CLI adapter catalog and verified ACP wire versions:

| CLI | Protocol | Verified versions | Operations |
| --- | --- | --- | --- |
| DSH | `acp-stdio-v1` | `0.2.0-rc.2`, `0.2.2-rc.5` | `start` (`session/new`), `resume` (`session/resume`), `send` (`session/prompt`), `interrupt` (`session/cancel`), `stop` (cancel + EOF + kernel cleanup), `usage` (`session/update:usage_update`) |
| codex | unsupported | none | No implementation or verified CLI version |
| claude | unsupported | none | No implementation or verified CLI version |
| kimi | unsupported | none | No implementation or verified CLI version |

## MCP server (`rdsh-dashboard mcp`)

Run `node dashboard/cli.mjs mcp --project /path/to/repo` (or `rdsh-dashboard mcp --project ...`) to serve the project state over stdio MCP.

### MCP tools

| Tool | Purpose |
| --- | --- |
| `dashboard_report_provider_status` | Record an agent-reported provider/CLI status event (`rate_limited`, `quota_exhausted`, `authentication_failed`, `"unknown"`) |
| `dashboard_check_worker_start` | Check the live Linux sandbox profile for a review or implementation worker |
| `dashboard_update_metrics` | Report cumulative metric snapshots, observations, `cost_scope`, and `cost_report` entries |
| `dashboard_upsert_task` | Create or update a task, milestone contract, blocker, outcome, attention notice, or `policy_decision_id` reference |
| `dashboard_ask_question` | Place a consultation or versioned typed decision card (`create`, `revise`, `cancel`) for human review |
| `dashboard_publish_event` | Publish a `progress`, `artifact`, or `note` event (references paths without reading file contents) |
| `dashboard_present_ui` | Render structured UI blocks (cards, tables, charts, choices, forms, diffs, approvals) in the dashboard |
| `dashboard_get_feedback` | Fetch durable human answers and `ui_action` clicks after a sequence cursor (`after`) |
| `dashboard_get_state` | Fetch current provider status reports, metrics, tasks, questions, events, decision log, and cost ledger |
| `dashboard_check_task_contract` | Preflight repository, `cwd`, and `write_paths` against the current task contract |
| `dashboard_check_operation` | Parse and audit an `rdsh.operation.v1` request (`file.read`, `file.write`, `process.exec`, `network.request`) |
| `dashboard_request_approval` | Create a pending versioned approval request bound to an operation, worker role, expiry, and USD/attempt limits |
| `dashboard_check_approval` | Match an existing human approval against an exact operation and retry/cost reservation |
| `dashboard_claim_approval` | Atomically reserve one approved attempt and declared cost without executing the operation |
| `dashboard_execute_approved_operation` | Atomically consume a claimed approval and run the exact operation inside the OS sandbox |
| `dashboard_create_handoff` | Create a durable source-linked handoff packet for a `task_id` |
| `dashboard_get_handoff` | Read the latest durable handoff packet and check source-reference drift |
| `dashboard_record_review` | Record an independent review worker report bound to `base_sha` and `head_sha` |
| `dashboard_get_review_evidence` | Fetch stored review reports and their current or stale status |

### MCP resources

- `dashboard://state`: full project dashboard state JSON.
- `dashboard://feedback`: durable human answers and UI action events.
- `dashboard://handoff`: latest durable task handoff packet JSON.
- `dashboard://acceptance`: acceptance criteria and verification evidence summary.

## Handoff packets

`dashboard_create_handoff` and `dashboard_get_handoff` (backed by [dashboard/handoffs.mjs](../dashboard/handoffs.mjs)) persist per-task handoff snapshots using `schema: 1` and a 1 MiB (`1024 * 1024` bytes) payload cap:

- Sections included: `purpose`, `remaining`, `constraints`, `decisions`, `deliverables`, `verification`, and `next_step`.
- Unrecorded fields stay marked "unknown". Handoff creation skips arbitrary event artifact paths and skips rerunning tests.
- Registered acceptance evidence is summarized read-only for integrity metadata (`evidence_id`, `scope`, `status`, `freshness`, `eligible_pass`, `command_integrity`) without copying private file contents.
- Every `source_refs` item records a SHA-256 fingerprint against `dashboard://state`, `dashboard://feedback`, or `dashboard://acceptance` so later lookups detect changed or absent references.

## HTTP API, remote access, and tests

The local dashboard server ([dashboard/server.mjs](../dashboard/server.mjs)) binds to `127.0.0.1` by default and exposes JSON endpoints including `/api/state`, `/api/live`, `/api/qr.svg`, `/api/approvals/request`, `/api/approvals/decide`, `/api/approvals/execute`, `/api/contracts/update`, `/api/contracts/check`, `/api/policy/check`, `/api/workers/check`, `/api/handoff/create`, `/api/handoff`, `/api/acceptance`, `/api/projects/overview`, `/api/projects/search`, `/api/events/revoke`, and `/api/stop`.

- Pass `--no-tailscale` to disable Tailscale Serve integration, or use `rdsh-dashboard revoke-events --project <dir>` to invalidate active event tokens.
- Run the dashboard test suite (includes `rdsh-agent-ui`, `rdsh-subagent-optimizer`, and `rdsh-easy-work` tests):

```sh
cd dashboard
npm ci
npm test
```

- Run the DSH runtime integration test against an existing `@deepseek-ai` install:

```sh
RDSH_DSH_MODULE_ROOT=/path/to/node_modules/@deepseek-ai node --test dashboard/test/dsh-runtime.integration.mjs
```
