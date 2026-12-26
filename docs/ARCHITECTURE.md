# Architecture

`rdsh` is a fast Rust launcher for `dsh` (the DeepSeek Harness CLI).
Design rule: **port only the hot paths, delegate everything else**.
The reasoning behind this split is in [PHILOSOPHY.md](PHILOSOPHY.md).

## Big picture

![Runtime ownership](diagrams/runtime.svg)

[Editable Mermaid source](diagrams/runtime.mmd). Native CLI commands, hot-path
kernels, and the opt-in `native-tui` / `native-web` agent loop run in Rust/C/ASM;
delegated `rdsh` / `rdsh --profile` / `rdsh tui --backend dsh` runs hand
conversation and model execution to the original DSH runtime.
The Node dashboard is a separate optional entry point. Its Harness launcher
currently targets Windows/WSL; project mode is portable.
Dashboard-owned browser chrome follows the resolved rdsh locale. It does not
translate producer-supplied API values, task text, model output, paths, or IDs.

For the end-user sequence, see [installation, setup, usage, and recovery](USER-FLOW.md).

## Settings and authentication boundaries

![Settings ownership](diagrams/settings.svg)

[Editable Mermaid source](diagrams/settings.mmd). `$DSH_HOME/rdsh.json` is the
settings source of truth. The old context file only supplies missing context.
The setup server validates its per-launch key, Host, and Origin; the settings
plugin delegates authentication to the DSH connection service.
Ordinary commands fail on corrupt JSON. `settings init --force` is the explicit
operation that replaces the document with defaults. Pure `subagents plan`,
`task-outcomes` and native `cost-ledger` operations resolve their display language
from the explicit flag and process locale. `subagents plan` additionally reads
only its own `subagents` section for dispatch defaults, and falls back to the
built-in numbers when the document is missing or unreadable, so an unrelated
corrupt file cannot block a plan.
Cost-ledger validation, decimal arithmetic, JSON key order and schema output
match the in-process dashboard module; only CLI diagnostics are localized.
The dashboard keeps its synchronous JS ledger for stores, MCP schemas and budget
admission; its pure cost-ledger CLI bridge invokes Rust through a private file.

- Delegation is a verbatim `exec`: zero behavior change by construction.
  The `dsh` alias keeps arguments as OS strings through delegation, including
  non-UTF-8 bytes on Unix. Only recognized native command and profile names are
  inspected as UTF-8; native CLI values still use Clap's argument validation.
  The Linux [before/after output comparison](evidence/non-utf8-argv.json)
  records exit status, stderr and the exact delegated argument bytes.
- Optimizations must be output-identical (see `tests/regress.sh`).

## Worker-scope validation and policy

`worker-scope validate` reads declarations from stdin; `worker-scope policy`
evaluates write paths, read paths, intersections and shared files in a single
stdin batch. Probe paths that a declaration would reject (`..`, absolute
paths, reserved separators) are denied instead of matched, `forbidden_paths`
cut reads as well as writes, and an intersection is granted only when it
survives subtracting both sides' forbidden subtrees.
Both commands return compact canonical JSON without opening settings or
accessing sessions, credentials or models. Explicit language flags and process
locale select English, Chinese or Japanese help and CLI-owned diagnostics;
JSON field names, declaration error codes, path values and policy decisions do
not change with language. Parser and operating-system error details remain raw
beneath the localized context. Invalid input keeps the native failure status and
produces no JSON output. The input limit remains 2 MiB; each policy batch array
retains its 4096-item limit.

## Crate layout (`src/` and `native/`)

| File | Role |
| ---- | ---- |
| `native/rdsh_native.{h,c}` | Portable C11 hot-path scanners, constant-time compare, non-elidable zeroization, and POSIX/Linux process hardening |
| `native/asm/rdsh_{x86_64,aarch64}.S` | Hand-tuned SSE2 (x86_64) and NEON (AArch64) Unix assembly kernels for control/ASCII scanning, UTF-8 lead counting, constant-time eq, and zeroization |
| `main.rs` | Crate root wiring; delegates immediately to `cli_dispatch::run()` |
| `cli_args.rs`, `cli_dispatch.rs` | Clap CLI schema, `--dry-run` / `--passthrough` handling, and command dispatch |
| `native_accel.rs`, `secure_mem.rs`, `proc_harden.rs` | Safe Rust FFI wrappers and identical pure-Rust fallbacks (`--no-default-features`) for the C/ASM engine |
| `dsh_args.rs` | dsh-compatible arg parsing, profile / patch / overlay handling |
| `passthrough.rs` | Verbatim `exec` delegation to the original `dsh` |
| `executable.rs` | Effective-user executable checks shared by discovery, Desktop and distro diagnostics |
| `desktop.rs`, `desktop_webui.rs` | Desktop runtime discovery, plugin installation, verification, and loopback WebUI helpers |
| `distro.rs` | Read-only optional dependency diagnostics for rpm-based hosts |
| `slim.rs` | Slim env for delegated boot (`NODE_COMPILE_CACHE`, node-tree lookup) |
| `tokens.rs` | SIMD-accelerated token estimation and budget pruning |
| `compact.rs`, `compaction_cli.rs` | Context compaction to a token budget and native compaction CLI |
| `compute.rs` | Opt-in bounded pure-compute worker over stdio NDJSON |
| `search.rs` | Fast multi-file recursive grep (hidden/vendor dirs skipped, 2 MB / 2,000,000-byte cap) |
| `inspect.rs`, `models.rs` | Config / session inspection and provider model catalog sync |
| `locale.rs`, `localized_format.rs` | English, Simplified Chinese, and Japanese CLI localization |
| `serve.rs`, `ui.html` | Loopback status page server and embedded UI |
| `guard.rs` | Stdin hook guard (`--deny` patterns and opt-in structured file policy) |
| `auth.rs` | OAuth state detection (`provider_needs()`), redacted/zeroized credentials, and credential import |
| `setup_web.rs` + `setup.html` | First-run setup flow |
| `update_auto.rs`, `rustxng_update.rs` | User systemd daily auto-update manager and verified sidecar updater |
| `websearch.rs`, `websearch/ollama.rs` | SearXNG or explicitly selected Ollama Web Search API |
| `rdsh_config.rs` | Unified settings, defaults, validation, legacy fallback |
| `local_http.rs` | Local HTTP framing, trust checks, constant-time auth, and per-launch token |
| `deps.rs` | Static code-dependency graph, persistent index, change impact |
| `context_hook.rs` | Hook-config wiring for `rdsh context inject` (idempotent) |
| `context.rs` | Context engine: assembly, memory store, injection, freshness snapshot |
| `token_handoff.rs` | Protected per-process bearer-token handoff files |
| `shutdown.rs` | Signal bridge for owned-server cleanup |
| `file_lock.rs` | Serialized configuration writes and platform lock ownership |
| `file_security.rs` | No-follow, directory-relative file reads within the selected root |
| `tool_security.rs` | Opt-in audited tool boundary and delegated runtime checks |
| `cost_ledger.rs` | Pure reported-cost declarations, reports, validation, public projection and schemas |
| `native_harness/` | Opt-in Rust-owned conversation loop (`native-tui` / `native-web`): proposal validation, approvals, tools, usage |
| `native_harness/tui/` | Rust TUI front end; `--backend dsh` attaches to its own DSH child over the host's internal Web-Remote protocol |

## Native harness: the documented exception

The design rule above ("port only the hot paths, delegate everything else") and
[PHILOSOPHY.md](PHILOSOPHY.md)'s non-goal (do not reimplement the agent loop in
Rust) have one explicit, opt-in exception: `src/native_harness/`. `native-web` and
`native-tui --backend native` run a Rust-side `model_call` loop. SDK and HTTP
providers only return proposals; Rust alone owns conversation state, validation of
the whole proposed batch, the approval gate, tool execution, redaction and usage
accounting. The delegated `rdsh`/`rdsh --profile`/`rdsh tui` paths are unchanged
and still hand the conversation to DSH.

`--backend dsh` keeps DSH as the reasoning runtime: the TUI starts one DSH child
with the Web profile (assembled through `assemble_boot`, so the ZDR guard, model
overlay, asset overlays, slim env, auth pre-boot and search bridge all apply) and
talks to it over the loopback Remote protocol. That protocol is **internal** to
DSH, not a published API: this repository verifies the coupling against DSH
`0.2.2-alpha.3` (`tests/dsh-tui-pty.py` replays the wire against a fixture; the
PTY suites are manual, see [DEVELOPMENT.md](DEVELOPMENT.md)). A DSH update can
change endpoints or frame shapes, so treat a host mismatch as a compatibility bug
rather than extending the Rust side with guessed commands.

## Optional Node dashboard (`dashboard/`)

Separate from the Rust launcher. Two modes, both loopback-bound:

- `project`: project metrics / tasks / Q&A / structured UI via seven project-scoped MCP tools.
- `harness`: launches the original Harness Web UI in a managed child process.

Phone access goes through Tailscale Serve (QR holds the access key).
See `dashboard/README.md`.

## Installers and services

- `install.sh` (Linux/macOS/WSL), `install.ps1` (Windows, incl. `-Wsl`).
- `sync-dsh.sh` + `systemd/rdsh-sync.*`: keep the upstream Harness in sync.
- `scripts/windows-web-supervisor.ps1`: opt-in bounded Web-host recovery on
  Windows; see [WINDOWS-WEB-SERVICE.md](WINDOWS-WEB-SERVICE.md).
- `plugins/`: Smart-DSH compat bundle, update banner, skill installer.

The optional [MCP exposure bundle](../plugins/rdsh-mcp-exposure/README.md)
adapts registration and prompt declarations in an authorized original DSH
composition. Connections and execution remain owned by the original MCP client
and ToolRuntime. The current guarded launcher rejects this bundle before any
registration or connection; its audited Native boundary is unchanged.

The optional [PTC catalog bundle](../plugins/rdsh-ptc-catalog/README.md) adds
scope-bound discovery and a declaration budget to an existing authorized DSH
PTC composition. It uses the original registry/renderers and public prompt
waterfall. The guarded rdsh launcher preserves DSH's selected mode and refuses
this bundle's activation before any registration or prompt wiring.

## Protected delegated tool runtime

`tool_security.rs` selects an exact matching DSH/tools pair from the 12 audited
versions in `AUDITED_ADAPTERS` (listed in [DSH-COMPATIBILITY.md](DSH-COMPATIBILITY.md))
and embeds the selected preload. The preload verifies the original
and patched runtime hashes and refuses a dependency resolving another tools
module. The launcher overwrites adapter/runtime environment overrides.
Protected delegation requires Linux x86_64, bubblewrap, prlimit and working user
namespaces. The actual-launcher matrix boots each official profile through Rust,
checks shared-file inspection and denied secrets, writes, network and namespaces,
and exercises original dispatcher and staged scheduler guards. The dashboard's
project-pinned release and individual plugin compatibility lists are separate.

## Original-binary discovery (`dsh` name)

When invoked as `dsh`, the lookup order is: `RDSH_ORIG_BIN` (legacy
`DSH_ORIG_BIN` still honored) → `~/.config/rdsh/origin` → sibling backups
(`dsh-orig`, `dsh.orig`, `dsh.real`) → `PATH` (self excluded) → newest
`~/.local/opt/node-v*` tree matching this OS/CPU.

Naming follows dsh convention (kebab-case commands/flags like `dump-config`);
the `DSH_` env namespace stays owned by dsh itself, rdsh-private keys live
under `RDSH_`. Slim also sets `NODE_COMPILE_CACHE` (Node >= 22.1 only, user
value wins, `RDSH_NODE_COMPILE_CACHE=0` opts out,
`RDSH_NODE_COMPILE_CACHE=<dir>` relocates the cache).

## Performance notes

- Token estimation: pure-ASCII input is one `len/4` step; non-ASCII keeps the
  exact scan (identical results).
- Search: sequential walk fixes order, files are grepped in parallel, hits merge
  back in walk order. Trees under 32 files keep the sequential path.
- `sessions --tokens`: Unix uses no-follow session opens and parallel zstd
  expansion (same numbers, order kept). Windows omits compressed histories
  until parent junctions can be rejected through safe handle-relative opens,
  so totals remain inexact.
- Release profile: `opt-level=3`, fat LTO, `strip`, `panic=abort`; published
  archives are roughly 1.8-2.3MB per platform. Binary size depends on target
  and build; `Cargo.toml` is the source of truth.

## Invariants for contributors

1. Keep delegated DSH launch paths (`rdsh`, `rdsh --profile`, `rdsh tui --backend dsh`) free of reimplemented DSH loop logic; opt-in native execution lives exclusively under `src/native_harness/`.
2. Delegation stays byte-identical (`--passthrough` is the reference).
3. Every optimization ships with a before/after output diff, and every C/ASM kernel ships with a bit-identical pure-Rust fallback (`--no-default-features`).
4. `doctor` must stay truthful: wrappers, shadowing, and auth state.

`doctor --json` has a narrower metadata-only contract: it shares runtime discovery
with delegation, reports the first effective PATH match, and neither reads
credentials nor launches external programs. See [the JSON contract](DOCTOR.md).
The plain-text command retains its auth summary and a bounded DSH version probe.

## Maintaining the diagrams

Each `.mmd` source declares its purpose, source paths, update triggers, and
verification date. Update the SVG beside it when its sources or boundaries change.
Runtime ownership, settings persistence, and the user journey are separate figures
so each can be reviewed against the relevant code.
