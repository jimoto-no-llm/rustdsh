# rdsh

[日本語](README.ja.md) · [简体中文](README.zh-CN.md) · [Releases](https://github.com/jimoto-no-llm/rustdsh/releases) · [Changelog](CHANGELOG.md)

`rdsh` is a native Rust, C, and assembly CLI for running AI agents in a terminal or browser.
Use it to connect cloud APIs or local Ollama models, manage [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness) (`dsh`) profiles and plugins, run fast local context/search/token tools, or launch the built-in Rust agent without `dsh`.

This is an independent community project.

## Highlights

- **Native Rust + C11 + ASM engine**: hot text-sanitization, UTF-8 counting, and token-estimation paths use hand-tuned SSE2 (x86_64) and NEON (AArch64) assembly on Unix, portable C11 on Windows, and an identical pure-Rust fallback (`--no-default-features`).
- **Hardened secret & process boundaries**: constant-time token comparison, non-elidable secret zeroization, `PR_SET_DUMPABLE=0` / `RLIMIT_CORE=0` server hardening, close-on-exec FD hygiene, and opt-in Linux `bwrap` + `seccomp` tool isolation.
- **Built-in agent + DSH launcher**: run `rdsh tui` with DSH profiles and plugins, or run the standalone Rust agent loop (`rdsh native-tui`, `rdsh native-web`) and native GPUI desktop shell (`apps/rdsh-desktop`).
- **Safe in-place updates**: digest-pinned releases, atomic binary swaps with `.prev` rollback, musl/glibc auto-detection, and optional daily updates.

## Installation

The release installers put `rdsh` in your user account and prepare missing
[Node.js, pnpm, and DSH components](docs/AUTO-PROVISION.md). To skip runtime setup,
pass `--no-runtime` on Unix or `-NoRuntime` on Windows.

### Linux, macOS, or WSL

```sh
curl -fsSL https://github.com/jimoto-no-llm/rustdsh/releases/latest/download/install.sh | bash -s -- --from-release
```

### Windows PowerShell

```powershell
$f = Join-Path $env:TEMP 'rdsh-install.ps1'
Invoke-WebRequest -Uri https://github.com/jimoto-no-llm/rustdsh/releases/latest/download/install.ps1 -OutFile $f -UseBasicParsing
& $f -FromRelease
```

You can also install the CLI with `cargo install rdsh` (Rust 1.88+ and a C compiler;
pass `--no-default-features` for a pure-Rust build), a
[Linux x86_64 package](https://github.com/jimoto-no-llm/rustdsh/releases/latest)
(`.deb` or `.rpm`), or a [package manager](docs/PACKAGE-MANAGERS.md).

## First conversation

Use the setup page if the installer opened it. Otherwise, open a new terminal and run:

```sh
rdsh setup --web
```

In **Connect AI**, choose one connection: reuse an existing login, enter an API key
on the setup page, or download a local model with Ollama. Select a model and click
**Finish setup**. Then run these commands in your working directory:

```sh
rdsh plugins install --recommended=starter
rdsh tui
```

`rdsh tui` uses the installed DSH `tui` profile if present. On a fresh install it
opens the [built-in terminal UI](docs/DSH-TUI-BACKEND.md) with DSH's `web` profile.
To chat in your browser, run `rdsh --profile web`. Cloud providers may charge for requests.

For step-by-step walkthroughs, see [installation and recovery](docs/USER-FLOW.md)
and the [Japanese beginner setup guide](docs/SETUP.md).
If startup fails, run [`rdsh doctor`](docs/DOCTOR.md) to check the runtime and profiles.

## Common tasks

| Task | Command |
| --- | --- |
| [Diagnose runtime and profiles](docs/DOCTOR.md) | `rdsh doctor` |
| [Check configured providers](docs/PROVIDERS.md) | `rdsh provider list` |
| [Inspect plugins](plugins/recommended.md) | `rdsh plugins status` |
| List sessions | `rdsh sessions` |
| [List files shared in a session](docs/FILES.md) | `rdsh files list` |
| [Set interface language](docs/RDSH-SETTINGS.md) (`auto`, `en`, `zh-CN`, `ja`) | `rdsh settings set general.language en` |
| [Run the built-in Rust agent in a terminal](docs/NATIVE-TUI.md) | `rdsh native-tui --workspace .` |
| [Run the built-in Rust agent in a browser](docs/NATIVE-SUBSCRIPTION-ROUTES.md) | `rdsh native-web --workspace .` |

Native commands run the Rust-owned agent loop. For DSH tools and plugins
in the terminal, use `rdsh tui`.

## Updates and removal

To update an existing installation in place, rerun the installer; `install.sh` and
`sync-dsh.sh` verify SHA-256 digests against the pinned release ledger, check
`rdsh --version`, and swap the binary atomically with a `.prev` backup. Use
`rdsh plugins update` for bundled plugins. [Daily updates on Linux](docs/AUTO-UPDATE.md)
are optional (`rdsh update auto on`).

Before removing `rdsh`:

1. Disable any daily timer with `rdsh update auto off`.
2. If you installed it as `dsh`, restore the original binary first with `--restore` (Unix) or `-Restore` (Windows).
3. Remove `~/.local/bin/rdsh` on Unix or `%LOCALAPPDATA%\rdsh\bin\rdsh.exe` on Windows (or use your package manager). Keep your DSH profiles and credentials.

## Safety design

Treat plugins and profiles as trusted code. DSH tools retain their usual file
permissions. With `--share-file`, only the added `rdsh_inspect` tool gets a
read-only view of the named files without network access. File contents may
still reach your model provider.

Session telemetry and Discord presence are off by default. Web search and plugin
updates can contact external services. See [privacy settings](docs/PRIVACY.md).

### Protected delegated tools

Protected launch requires Linux x86_64, `bubblewrap`, `prlimit`, and unprivileged user
namespaces. DSH and its tool runtime must match one of these audited versions:

`0.2.0-rc.2`, `0.2.1-alpha.1`, `0.2.1-alpha.3`, `0.2.1-rc.3`,
`0.2.1-rc.4`, `0.2.2-alpha.2`, `0.2.2-alpha.3`, `0.2.2-rc.1`,
`0.2.2-rc.2`, `0.2.2-rc.3`, `0.2.2-rc.4`, `0.2.2-rc.5`, `0.4.0-rc.1`.

Protected launch rejects unknown, mismatched, modified, or unexpectedly resolved
runtimes. It is unavailable on macOS and Windows. See [compatibility by feature](docs/DSH-COMPATIBILITY.md)
and [the runtime audit](docs/evidence/dsh-rc5/README.md).

## Related documentation

- [Usage and recovery](docs/USER-FLOW.md) · [Web search](docs/WEB-SEARCH.md)
- [Native desktop app](apps/rdsh-desktop/README.md) · [DSH Desktop integration](docs/DESKTOP-INTEGRATION.md)
- [Project dashboard](dashboard/README.md) · [MCP clients](docs/MCP-CLIENTS.md) · [External agent runners](docs/AGENT-RUNNERS.md)
- [Architecture](docs/ARCHITECTURE.md) · [Benchmarks](docs/BENCHMARKS.md) · [Development](docs/DEVELOPMENT.md)
- [Support](SUPPORT.md) · [Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Report a security issue privately](SECURITY.md)

## Credits

Thanks to the DeepSeek Harness developers and the following contributors.

| Contribution | Credits |
| --- | --- |
| Icon | [PENTACoXIAN](https://x.com/PENTACoXIAN) |
| Security reviews and reports | [GrEarl](https://github.com/GrEarl), [PENTACoXIAN](https://x.com/PENTACoXIAN) |
| Development and testing | [StudioYebisu](https://github.com/yebisu0529-ship-it), [RNA4219](https://github.com/RNA4219), [eightman999](https://github.com/eightman999), [cyrne1-7208](https://github.com/cyrne1-7208) |
| AI access | [StudioYebisu](https://github.com/yebisu0529-ship-it), [Eureka](https://github.com/Eureka-COM) |
| Ideas and feedback | [@remydre8](https://x.com/remydre8) |

These third-party plugins and adaptations use the MIT license.

- [Smart-DSH](https://github.com/hikarioyama/Smart-DSH) by hikarioyama, adapted as [rdsh-mobile-ui](plugins/rdsh-mobile-ui/README.md)
- [dsh-mobile-maxxing](https://github.com/kuraneko1/dsh-mobile-maxxing) by [Ryu](https://github.com/kuraneko1) ([notices](plugins/dsh-mobile-maxxing/THIRD_PARTY_NOTICES.md))
- [dsh-intelligent-ui](https://github.com/cwd514/dsh-intelligent-ui) and [dsh-sound-notifications](https://github.com/cwd514/dsh-sound-notifications) by cwd514
- [dsh-gitview](https://github.com/yugapor/dsh-gitview) by yugapor

## License

[MIT](LICENSE) · [Third-party licenses](THIRD_PARTY_LICENSES.md) · [Notices](THIRD_PARTY_NOTICES.md)
