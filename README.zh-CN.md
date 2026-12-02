<img src="assets/icon.png" width="96" alt="rdsh icon">

# rustDSH

[![ci](https://github.com/jimoto-no-llm/rustdsh/actions/workflows/ci.yml/badge.svg)](https://github.com/jimoto-no-llm/rustdsh/actions/workflows/ci.yml)
[![dashboard](https://github.com/jimoto-no-llm/rustdsh/actions/workflows/dashboard.yml/badge.svg)](https://github.com/jimoto-no-llm/rustdsh/actions/workflows/dashboard.yml)
[![docs](https://github.com/jimoto-no-llm/rustdsh/actions/workflows/docs.yml/badge.svg)](https://github.com/jimoto-no-llm/rustdsh/actions/workflows/docs.yml)
[![codecov](https://codecov.io/gh/jimoto-no-llm/rustdsh/graph/badge.svg)](https://codecov.io/gh/jimoto-no-llm/rustdsh)
[![release](https://img.shields.io/github/v/release/jimoto-no-llm/rustdsh.svg)](https://github.com/jimoto-no-llm/rustdsh/releases)
[![crates.io](https://img.shields.io/crates/v/rdsh.svg)](https://crates.io/crates/rdsh)
[![license](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)
[![rust](https://img.shields.io/badge/rust-1.85%2B-orange.svg)](https://www.rust-lang.org/)

[English](README.md), [日本語](README.ja.md), 简体中文.

`rdsh`（`rustDSH`）是 DeepSeek Harness（`dsh`，即 `@deepseek-ai/dsh` Node.js AI 编程智能体）的 Rust 封装工具。它提供安装程序、内置 Rust 终端和浏览器界面、原生 GPUI 桌面客户端、本地项目仪表盘，以及随附的插件和 MCP 工具。

## 安装

### CLI

在 Linux、macOS 和 WSL 上，运行发布版安装脚本或从源码构建。

```sh
./install.sh --from-release
./install.sh
```

在 Windows PowerShell 中，运行 Windows 安装脚本。

```powershell
.\install.ps1 -FromRelease
.\install.ps1
```

两个安装脚本都会配置私有 `dsh` 运行时，并附带必需插件启动初始设置页面。也可以仅使用 `cargo install rdsh` 安装二进制文件。

运行 `./install.sh --help` 查看安装脚本参数。

### 桌面端

在 `apps/rdsh-desktop/` 中构建或安装原生 Rust GPUI 桌面应用。

```sh
cargo install --path apps/rdsh-desktop --locked
```

```sh
cd apps/rdsh-desktop
cargo run --release
```

在 macOS 上，执行 `cargo build --release` 后运行 `apps/rdsh-desktop/packaging/macos/bundle.sh` 即可构建 `.app` 应用包。在 Linux 上，运行 `rdsh desktop web-ui on` 可将原生客户端作为后台本地 Web 服务运行。

如需将随附插件附加到官方 Electron 版 DeepSeek Harness Desktop 应用，请为 `./install.sh` 传入 `--desktop`、为 `.\install.ps1` 传入 `-Desktop`，或运行 `rdsh desktop install`。未签名 Electron 分支的构建脚本位于 `desktop/`，详见 [docs/desktop.md](docs/desktop.md)。

### 更新

在 Linux、macOS 和 WSL 上重新运行 `./install.sh --from-release`（或 `./install.sh`），或在 Windows PowerShell 中重新运行 `.\install.ps1 -FromRelease`（或 `.\install.ps1`）。使用 `rdsh plugins update` 更新随附插件。

```sh
rdsh plugins update
rdsh update auto on
```

在 Linux 上，使用 `rdsh update auto status` 和 `rdsh update auto off` 检查或停止每日自动更新定时器。若通过 Cargo 安装，请重新运行 `cargo install rdsh --force` 或 `cargo install --path apps/rdsh-desktop --locked --force`。

### 卸载

如果曾使用 `--as-dsh` 或 `-AsDsh` 替换过 `dsh`，请先恢复原始二进制文件。

```sh
./install.sh --restore
```

```powershell
.\install.ps1 -Restore
```

使用 `rdsh update auto off` 和 `rdsh desktop web-ui off` 停止所有后台服务。随后删除已安装的二进制文件（Linux、macOS 和 WSL 为 `~/.local/bin/rdsh`，Windows 为 `%LOCALAPPDATA%\rdsh\bin\rdsh.exe`，或执行 `cargo uninstall rdsh` 与 `cargo uninstall rdsh-desktop`），并按需删除私有运行时和配置目录（`~/.local/share/rdsh`、`~/.config/rdsh` 和 `~/.dsh`）。

## 快速开始

```sh
rdsh setup --web
rdsh doctor
rdsh web
```

使用 `rdsh web` 或 `rdsh tui` 启动 `dsh` 界面。

使用 `rdsh native-web --workspace .` 或 `rdsh native-tui --workspace .` 直接运行内置 Rust 智能体循环与界面，无需启动 Node.js `dsh`（`native-tui` 也支持 `--backend dsh`）。

## 插件

通过 `rdsh plugins status`、`rdsh plugins install`、`rdsh plugins update` 以及 `plugins/install.sh` 进行管理（插件目录位于 [src/plugin_catalog.json](src/plugin_catalog.json)）。

- 必需随附插件包括 [`rdsh-settings`](docs/plugins.md#rdsh-settings)、[`rdsh-mobile-ui`](docs/plugins.md#rdsh-mobile-ui)、[`dsh-mobile-maxxing`](docs/plugins.md#dsh-mobile-maxxing)、[`rdsh-answer-guard`](docs/plugins.md#rdsh-answer-guard)、[`rdsh-web-search-searxng`](docs/plugins.md#rdsh-web-search-searxng)、[`rdsh-update-banner`](docs/plugins.md#rdsh-update-banner)、[`rdsh-web-cache`](docs/plugins.md#rdsh-web-cache)、[`rdsh-no-feedback`](docs/plugins.md#rdsh-no-feedback) 和 [`rdsh-no-feedback-client`](docs/plugins.md#rdsh-no-feedback-client)。
- 与之配套附加的必需上游 npm 包包括 [`@deepseek-ai/dsh-tool-present`](docs/plugins.md#dsh-tool-present)、[`@deepseek-ai/dsh-tool-ask-user`](docs/plugins.md#dsh-tool-ask-user)、[`@deepseek-ai/dsh-tool-str-replace-editor`](docs/plugins.md#dsh-tool-str-replace-editor)、[`@deepseek-ai/dsh-skill-office`](docs/plugins.md#dsh-skill-office)、[`@deepseek-ai/dsh-hooks-claude-code`](docs/plugins.md#dsh-hooks-claude-code)、[`@deepseek-ai/dsh-tool-bash-persistent`](docs/plugins.md#dsh-tool-bash-persistent) 和 [`@deepseek-ai/dsh-mcp-client`](docs/plugins.md#dsh-mcp-client)。
- 在 `web` 和 `desktop` 上默认启用的推荐入门插件包括随附的 [`rdsh-translation`](docs/plugins.md#rdsh-translation)、[`rdsh-subagent-optimizer`](docs/plugins.md#rdsh-subagent-optimizer) 和 [`dsh-intelligent-ui`](docs/plugins.md#dsh-intelligent-ui)，以及 GitHub 插件包 [`dsh-sound-notifications`](docs/plugins.md#dsh-sound-notifications) 和 [`dsh-gitview`](docs/plugins.md#dsh-gitview)。
- 推荐按需启用的随附插件包括 [`rdsh-compaction`](docs/plugins.md#rdsh-compaction)、[`rdsh-llm-native`](docs/plugins.md#rdsh-llm-native)、[`rdsh-compute`](docs/plugins.md#rdsh-compute)、[`rdsh-easy-work`](docs/plugins.md#rdsh-easy-work)、[`rdsh-ui-comfort`](docs/plugins.md#rdsh-ui-comfort) 和 [`rdsh-subagent-route`](docs/plugins.md#rdsh-subagent-route)。
- `plugins/` 下的扩展随附插件、补丁和技能包括 [`rdsh-agent-ui`](docs/plugins.md#rdsh-agent-ui)、[`rdsh-budget-guard`](docs/plugins.md#rdsh-budget-guard)、[`rdsh-devin-cli`](docs/plugins.md#rdsh-devin-cli)、[`rdsh-direct-models`](docs/plugins.md#rdsh-direct-models)、[`rdsh-llm-muse-code-subscription`](docs/plugins.md#rdsh-llm-muse-code-subscription)、[`rdsh-mcp-exposure`](docs/plugins.md#rdsh-mcp-exposure)、[`rdsh-mcp-oauth`](docs/plugins.md#rdsh-mcp-oauth)、[`rdsh-model-call`](docs/plugins.md#rdsh-model-call)、[`rdsh-ptc-catalog`](docs/plugins.md#rdsh-ptc-catalog)、[`rdsh-release-probe`](docs/plugins.md#rdsh-release-probe)、[`rdsh-session-cleanup`](docs/plugins.md#rdsh-session-cleanup)、[`rdsh-tui-admin`](docs/plugins.md#rdsh-tui-admin)、[`mcp-resource-artifacts`](docs/plugins.md#mcp-resource-artifacts)、[`workflow-board`](docs/plugins.md#workflow-board)，以及 [`rdsh-docs`](docs/plugins.md#rdsh-docs) 技能（位于 `plugins/skills/rdsh-docs/`，通过 `plugins/install-skills.sh` 安装）。详见 [docs/plugins.md](docs/plugins.md)。

## 文档

- [docs/plugins.md](docs/plugins.md) 介绍插件分级、源码检出安装脚本、扩展插件及 `rdsh features` 开关。
- [docs/desktop.md](docs/desktop.md) 介绍原生 GPUI 应用、`rdsh desktop` 命令及 Electron 分支构建脚本。
- [docs/dashboard.md](docs/dashboard.md) 介绍 `dashboard/` 模式、端口、CLI 适配器及 MCP 工具。
- [docs/development.md](docs/development.md) 介绍测试、打包脚本、图标生成及本地评估工具。
- [SECURITY.md](SECURITY.md) 介绍漏洞报告方式及 `--share-file` 隔离范围。
- [CHANGELOG.md](CHANGELOG.md)、[CONTRIBUTING.md](CONTRIBUTING.md) 和 [SUPPORT.md](SUPPORT.md) 介绍发布历史、贡献指南及支持渠道。

## 致谢

外部运行时 `@deepseek-ai/dsh`（MIT）以及 [src/plugin_catalog.json](src/plugin_catalog.json) 中列出的第三方插件包括 `kuraneko1` 的 `dsh-mobile-maxxing`、`cwd514` 的 `dsh-intelligent-ui` 与 `dsh-sound-notifications`、`yugapor` 的 `dsh-gitview`，以及基于 `hikarioyama` 的 `Smart-DSH` 改编的 `rdsh-mobile-ui`，均采用 MIT 许可证。

## 许可证

MIT 许可证。

详见 [LICENSE](LICENSE)、[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) 和 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
