# rdsh

[日本語](README.ja.md) · [简体中文](README.zh-CN.md) · [Releases](https://github.com/jimoto-no-llm/rustdsh/releases) · [Changelog](CHANGELOG.md)

`rdsh` is a Rust CLI for running AI agents in a terminal or browser.
Use it to connect a cloud API or local Ollama model, manage [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness) (`dsh`) profiles and plugins, and inspect sessions.
You can also run the built-in Rust agent without `dsh`.

This is an independent community project.

## Installation

The release installers put `rdsh` in your user account and prepare missing
[Node.js, pnpm and DSH components](docs/AUTO-PROVISION.md). To skip runtime setup,
pass `--no-runtime` on Unix or `-NoRuntime` on Windows.

### Linux, macOS or WSL

```sh
curl -fsSL https://github.com/jimoto-no-llm/rustdsh/releases/latest/download/install.sh | bash -s -- --from-release
```

### Windows PowerShell

```powershell
$f = Join-Path $env:TEMP 'rdsh-install.ps1'
Invoke-WebRequest -Uri https://github.com/jimoto-no-llm/rustdsh/releases/latest/download/install.ps1 -OutFile $f -UseBasicParsing
& $f -FromRelease
```

You can also install the CLI with `cargo install rdsh` (Rust 1.85+), a
[Linux x86_64 package](https://github.com/jimoto-no-llm/rustdsh/releases/latest)
(`.deb` or `.rpm`), or a [package manager](docs/PACKAGE-MANAGERS.md).

## First conversation

Use the setup page if the installer opened it. Otherwise, open a new terminal and run

```sh
rdsh setup --web
```

In **Connect AI**, choose one connection. Use an existing login, enter an API key
on the setup page, or download a local model with Ollama. Select a model and click
**Finish setup**. Then run these commands in the directory you want to work in.

```sh
rdsh plugins install --recommended=starter
rdsh tui
```

`rdsh tui` uses the installed DSH `tui` profile if present. On a fresh install it
opens the [built-in terminal UI](docs/DSH-TUI-BACKEND.md) with DSH's `web` profile.
To chat in your browser, run `rdsh --profile web`. Cloud providers may charge for requests.

For step-by-step help, see the [setup guide in Japanese](docs/SETUP.md).
If startup fails, run [`rdsh doctor`](docs/DOCTOR.md) to check the runtime and profiles.

## Common tasks

| Task | Command |
| --- | --- |
| Check configured [providers](docs/PROVIDERS.md) | `rdsh provider list` |
| Inspect [plugins](plugins/recommended.md) | `rdsh plugins status` |
| List sessions | `rdsh sessions` |
| List [files shared in a session](docs/FILES.md) | `rdsh files list` |
| Set the [interface language](docs/RDSH-SETTINGS.md) | `rdsh settings set general.language en` |
| Run the [Rust agent in a terminal](docs/NATIVE-TUI.md) | `rdsh native-tui --workspace .` |
| Run the [Rust agent in a browser](docs/NATIVE-SUBSCRIPTION-ROUTES.md) | `rdsh native-web --workspace .` |

The native commands run the Rust agent loop. For DSH tools and plugins
in the terminal, use `rdsh tui`.

- [Desktop app](apps/rdsh-desktop/README.md) and [DSH Desktop integration](docs/DESKTOP-INTEGRATION.md)
- [Project dashboard](dashboard/README.md) and [MCP clients](docs/MCP-CLIENTS.md)
- [Architecture](docs/ARCHITECTURE.md), [benchmarks](docs/BENCHMARKS.md) and [development](docs/DEVELOPMENT.md)

## Updates and removal

To update a release install, rerun the installer. Use `rdsh plugins update` for
bundled plugins. [Daily updates on Linux](docs/AUTO-UPDATE.md) are optional.

Before removing `rdsh`, disable any daily timer with `rdsh update auto off`.
If you installed it as `dsh`, run the installer with `--restore` or `-Restore` first.
Remove `~/.local/bin/rdsh` on Unix or `%LOCALAPPDATA%\rdsh\bin\rdsh.exe` on Windows.
For package installs, use the same package manager. Keep your DSH profiles and credentials.

## Safety Design

Treat plugins and profiles as trusted code. DSH tools retain their usual file
permissions. With `--share-file`, only the added `rdsh_inspect` tool gets a
read-only view of the named files without network access. File contents may
still reach your model provider.

Session telemetry and Discord presence are off by default. Web search and plugin
updates can contact external services. See [privacy settings](docs/PRIVACY.md).

### Protected delegated tools

Protected launch requires Linux x86_64, bubblewrap, prlimit and unprivileged user
namespaces. DSH and its tool runtime must match one of these audited versions.

`0.2.0-rc.2`, `0.2.1-alpha.1`, `0.2.1-alpha.3`, `0.2.1-rc.3`,
`0.2.1-rc.4`, `0.2.2-alpha.2`, `0.2.2-alpha.3`, `0.2.2-rc.1`,
`0.2.2-rc.2`, `0.2.2-rc.3`, `0.2.2-rc.4`, `0.2.2-rc.5`.

Protected launch rejects unknown, mismatched, modified or unexpectedly resolved
runtimes. It is unavailable on macOS and Windows. See [compatibility by feature](docs/DSH-COMPATIBILITY.md)
and [the runtime audit](docs/evidence/dsh-rc5/README.md).

## Community

[Support](SUPPORT.md) · [Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Report a security issue privately](SECURITY.md)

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
