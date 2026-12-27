# rdsh

[English](README.md) · [日本語](README.ja.md) · [发布版本](https://github.com/jimoto-no-llm/rustdsh/releases) · [更新日志](CHANGELOG.md)

`rdsh` 是一款使用 Rust、C 和汇编构建的原生命令行工具，可在终端或浏览器中运行 AI 智能体。
你可以连接云端 API 或本机 Ollama 模型，管理 [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness)（`dsh`）的配置、插件和会话，也可以直接运行内置的 Rust 智能体而无需启动 DSH。

本项目由社区独立开发。

## 核心特性

- **原生 Rust + C11 + 汇编引擎**：控制字符扫描、UTF-8 计数与令牌估算等热路径在 Unix（x86_64 SSE2 / AArch64 NEON）使用手写汇编、在 Windows 使用 C11，并通过 `--no-default-features` 保持完全一致的纯 Rust 回退。
- **强化的密钥与进程安全边界**：提供恒定时间令牌比较、不可被优化消除的密钥内存清零、本地服务防转储（`PR_SET_DUMPABLE=0` / `RLIMIT_CORE=0`）、子进程 `CLOEXEC` 文件描述符防护，以及 Linux `bwrap` + `seccomp` 沙箱隔离。
- **内置智能体与 DSH 启动器**：既可通过 `rdsh tui` 使用 DSH 工具与插件，也可直接运行内置 Rust 循环（`rdsh native-tui` / `rdsh native-web`）与原生 GPUI 桌面应用（`apps/rdsh-desktop`）。
- **安全的原地更新**：校验固定摘要台账中的 SHA-256、验证 `rdsh --version`、保留 `.prev` 回滚备份并原子替换二进制，同时自动识别 musl/glibc 宿主环境。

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

也可以用 `cargo install rdsh`（需要 Rust 1.88+ 和 C 编译器；纯 Rust 构建请附加 `--no-default-features`）、[Linux x86_64 安装包](https://github.com/jimoto-no-llm/rustdsh/releases/latest)（`.deb` 或 `.rpm`）或[包管理器](docs/PACKAGE-MANAGERS.md)安装。

## 开始对话

如果安装时已打开设置页面，直接使用该页面。否则，请在新终端中运行以下命令：

```sh
rdsh setup --web
```

在“连接模型”中选择一种连接方式：使用已登录账户、在设置页面输入 API 密钥，或下载本机 Ollama 模型。
选好模型后点击“完成设置”，然后在工作目录中依次运行：

```sh
rdsh plugins install --recommended=starter
rdsh tui
```

`rdsh tui` 优先使用 DSH 的 `tui` 配置。首次安装若尚无该配置，会自动打开[内置终端界面](docs/DSH-TUI-BACKEND.md)并连接 DSH 的 `web` 配置。
要在浏览器中对话，请运行 `rdsh --profile web`。使用云端模型可能产生费用。
详细流程与故障恢复请参阅[使用与恢复指南](docs/USER-FLOW.md)和[日语新手安装指南](docs/SETUP.md)；启动失败时请先运行 [`rdsh doctor`](docs/DOCTOR.md)。

## 常用命令

| 操作 | 命令 |
| --- | --- |
| [诊断运行环境](docs/DOCTOR.md) | `rdsh doctor` |
| [查看模型连接](docs/PROVIDERS.md) | `rdsh provider list` |
| [检查插件](plugins/recommended.md) | `rdsh plugins status` |
| 查看会话 | `rdsh sessions` |
| [查看会话中共享的文件](docs/FILES.md) | `rdsh files list` |
| 临时使用简体中文 | `rdsh --language zh-CN settings show` |
| [设置界面语言](docs/RDSH-SETTINGS.md)（`auto` / `en` / `zh-CN` / `ja`） | `rdsh settings set general.language zh-CN` |
| [在终端中运行内置智能体](docs/NATIVE-TUI.md) | `rdsh native-tui --workspace .` |
| [在浏览器中运行内置智能体](docs/NATIVE-SUBSCRIPTION-ROUTES.md) | `rdsh native-web --workspace .` |

语言设置支持 `auto`、`en`、`zh-CN` 和 `ja`。模型输出、文件内容和 API 字段保留原文。

## 更新和卸载

重新运行安装脚本即可安全原地更新发行版（校验摘要台账、`rdsh --version` 检查及 `.prev` 原子替换）。用 `rdsh plugins update` 更新随附插件；Linux 上可按需开启[每日自动更新](docs/AUTO-UPDATE.md)（`rdsh update auto on`）。

卸载前请按顺序执行：

1. 若开启了每日自动更新，先运行 `rdsh update auto off`。
2. 若安装时用 `rdsh` 替换了 `dsh`，先用安装脚本的 `--restore`（Unix）或 `-Restore`（Windows）恢复原命令。
3. 删除 Unix 上的 `~/.local/bin/rdsh` 或 Windows 上的 `%LOCALAPPDATA%\rdsh\bin\rdsh.exe`（包管理器安装请使用对应包管理器卸载）。请保留 DSH 配置和凭据。

## 安全与隐私

请只使用可信的插件和配置。`--share-file` 只限制新增的 `rdsh_inspect` 工具，该工具只能读取指定文件，无法联网。
其他 DSH 工具保留原有权限。文件内容可能会发送给模型提供商。

会话遥测和 Discord 状态显示默认关闭。网页搜索和插件更新可能会[访问外部服务](docs/PRIVACY.md)。

### 受保护启动的兼容版本

受保护启动需要 Linux x86_64、`bubblewrap`、`prlimit` 和非特权用户命名空间。
DSH 和工具运行时必须使用下列版本中的同一版本：

`0.2.0-rc.2`、`0.2.1-alpha.1`、`0.2.1-alpha.3`、`0.2.1-rc.3`、
`0.2.1-rc.4`、`0.2.2-alpha.2`、`0.2.2-alpha.3`、`0.2.2-rc.1`、
`0.2.2-rc.2`、`0.2.2-rc.3`、`0.2.2-rc.4`、`0.2.2-rc.5`、`0.4.0-rc.1`。

如果版本未知、版本不一致、运行时被修改或加载了其他依赖副本，受保护启动会中止。
macOS 和 Windows 不支持受保护启动。详见[各功能兼容性](docs/DSH-COMPATIBILITY.md)和[审计记录](docs/evidence/dsh-rc5/README.md)。

## 相关文档

- [使用与恢复指南](docs/USER-FLOW.md) · [网页搜索](docs/WEB-SEARCH.md)
- [原生桌面应用](apps/rdsh-desktop/README.md) · [DSH Desktop 集成](docs/DESKTOP-INTEGRATION.md)
- [项目仪表板](dashboard/README.md) · [MCP 客户端](docs/MCP-CLIENTS.md) · [外部智能体](docs/AGENT-RUNNERS.md)
- [预算控制](docs/BUDGET-CONTROL.md) · [回复保护](plugins/rdsh-answer-guard/README.md)
- [架构设计](docs/ARCHITECTURE.md) · [性能基准](docs/BENCHMARKS.md) · [开发指南](docs/DEVELOPMENT.md)
- [获取帮助](SUPPORT.md) · [参与开发](CONTRIBUTING.md) · [行为准则](CODE_OF_CONDUCT.md) · [私下报告安全问题（英文）](SECURITY.md)

## 许可证与致谢

[MIT](LICENSE) · [贡献者和插件作者](README.md#credits) · [第三方许可证](THIRD_PARTY_LICENSES.md) · [声明](THIRD_PARTY_NOTICES.md)
