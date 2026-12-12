# rdsh

[English](README.md) · [日本語](README.ja.md) · [发布版本](https://github.com/jimoto-no-llm/rustdsh/releases) · [更新日志](CHANGELOG.md)

`rdsh` 是一款用 Rust 编写的命令行工具，可以在终端或浏览器中运行 AI 智能体。
你可以连接云端 API 或本机的 Ollama 模型，管理 [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness)（`dsh`）的配置、插件和会话。
也可以直接运行内置的 Rust 智能体，无需启动 DSH。

本项目由社区独立开发。

## 安装

安装脚本会为当前用户安装 `rdsh`，并[补齐 Node.js、pnpm 和 DSH](docs/AUTO-PROVISION.md)。
如需跳过运行环境的安装，在 Unix 上添加 `--no-runtime`，在 Windows 上添加 `-NoRuntime`。

### Linux、macOS 或 WSL

```sh
curl -fsSL https://github.com/jimoto-no-llm/rustdsh/releases/latest/download/install.sh | bash -s -- --from-release
```

### Windows PowerShell

```powershell
$f = Join-Path $env:TEMP 'rdsh-install.ps1'
Invoke-WebRequest -Uri https://github.com/jimoto-no-llm/rustdsh/releases/latest/download/install.ps1 -OutFile $f -UseBasicParsing
& $f -FromRelease
```

也可以用 `cargo install rdsh`（需要 Rust 1.85 或更高版本）、[Linux x86_64 安装包](https://github.com/jimoto-no-llm/rustdsh/releases/latest)（`.deb` 或 `.rpm`）或[包管理器](docs/PACKAGE-MANAGERS.md)安装。

## 开始对话

如果安装时已打开设置页面，直接使用该页面。否则，请在新终端中运行以下命令。

```sh
rdsh setup --web
```

在“连接模型”中选择一种连接方式。可以使用已登录的账户、在设置页面中输入 API 密钥，或下载模型并用 Ollama 在本机运行。
选好模型后，点击“完成设置”。在工作目录中依次运行以下命令。

```sh
rdsh plugins install --recommended=starter
rdsh tui
```

`rdsh tui` 优先使用 DSH 的 `tui` 配置。首次安装时如果没有该配置，命令会启动[内置终端界面](docs/DSH-TUI-BACKEND.md)，并使用 DSH 的 `web` 配置。
要在浏览器中对话，请运行 `rdsh --profile web`。使用云端模型可能产生费用。

## 常用命令

| 操作 | 命令 |
| --- | --- |
| [诊断运行环境](docs/DOCTOR.md) | `rdsh doctor` |
| [查看模型连接](docs/PROVIDERS.md) | `rdsh provider list` |
| [检查插件](plugins/recommended.md) | `rdsh plugins status` |
| 查看会话 | `rdsh sessions` |
| [查看会话中共享的文件](docs/FILES.md) | `rdsh files list` |
| 临时使用简体中文 | `rdsh --language zh-CN settings show` |
| [将默认语言设为简体中文](docs/RDSH-SETTINGS.md) | `rdsh settings set general.language zh-CN` |
| [在终端中运行内置智能体](docs/NATIVE-TUI.md) | `rdsh native-tui --workspace .` |
| [在浏览器中运行内置智能体](docs/NATIVE-SUBSCRIPTION-ROUTES.md) | `rdsh native-web --workspace .` |

语言设置支持 `auto`、`en`、`zh-CN` 和 `ja`。模型输出、文件内容和 API 字段保留原文。

## 更新和卸载

重新运行安装脚本即可更新发行版。用 `rdsh plugins update` 更新随附插件。
如果开启了 [Linux 每日自动更新](docs/AUTO-UPDATE.md)，卸载前请运行 `rdsh update auto off`。

如果安装时用 `rdsh` 替换了 `dsh`，先用安装脚本的 `--restore` 或 `-Restore` 恢复原命令。
然后删除 Unix 上的 `~/.local/bin/rdsh` 或 Windows 上的 `%LOCALAPPDATA%\rdsh\bin\rdsh.exe`。
通过包管理器安装的用户请使用原包管理器卸载。请保留 DSH 配置和凭据。

## 安全与隐私

请只使用可信的插件和配置。`--share-file` 只限制新增的 `rdsh_inspect` 工具，该工具只能读取指定文件，无法联网。
其他 DSH 工具保留原有权限。文件内容可能会发送给模型提供商。

会话遥测和 Discord 状态显示默认关闭。网页搜索和插件更新可能会[访问外部服务](docs/PRIVACY.md)。

### 受保护启动的兼容版本

受保护启动需要 Linux x86_64、bubblewrap、prlimit 和非特权用户命名空间。
DSH 和工具运行时必须使用下列版本中的同一版本。

`0.2.0-rc.2`、`0.2.1-alpha.1`、`0.2.1-alpha.3`、`0.2.1-rc.3`、
`0.2.1-rc.4`、`0.2.2-alpha.2`、`0.2.2-alpha.3`、`0.2.2-rc.1`、
`0.2.2-rc.2`、`0.2.2-rc.3`、`0.2.2-rc.4`、`0.2.2-rc.5`。

如果版本未知、版本不一致、运行时被修改或加载了其他依赖副本，受保护启动会中止。
macOS 和 Windows 不支持受保护启动。详见[各功能兼容性](docs/DSH-COMPATIBILITY.md)和[审计记录](docs/evidence/dsh-rc5/README.md)。

## 相关文档

- [桌面应用](apps/rdsh-desktop/README.md)和 [DSH Desktop 集成](docs/DESKTOP-INTEGRATION.md)
- [项目仪表板](dashboard/README.md)、[MCP 客户端](docs/MCP-CLIENTS.md)和[外部智能体](docs/AGENT-RUNNERS.md)
- [预算控制](docs/BUDGET-CONTROL.md)和[回复保护](plugins/rdsh-answer-guard/README.md)
- [获取帮助](SUPPORT.md)、[参与开发](CONTRIBUTING.md)和[私下报告安全问题](SECURITY.md)

## 许可证与致谢

[MIT](LICENSE) · [贡献者和插件作者](README.md#credits) · [第三方许可证](THIRD_PARTY_LICENSES.md) · [声明](THIRD_PARTY_NOTICES.md)
