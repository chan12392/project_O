<p align="center">
  <img src="docs/assets/readme/hero.svg" alt="project_O — 官方 AI 编程智能体 CLI 的工作台与控制塔" width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue.svg" alt="Apache-2.0"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-0078D6?logo=windows&logoColor=white" alt="Windows x64">
  <img src="https://img.shields.io/badge/core-Rust-B7410E?logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/app-Tauri%202%20%2B%20React%2019-24C8DB?logo=tauri&logoColor=white" alt="Tauri 2 + React 19">
  <a href="https://github.com/chan12392/project_O/releases"><img src="https://img.shields.io/github/v/release/chan12392/project_O?include_prereleases&label=release" alt="Latest release"></a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.ko.md">한국어</a> · <b>简体中文</b>
</p>

<p align="center">
  <a href="#亮点">亮点</a> •
  <a href="#安装">安装</a> •
  <a href="#工作方式">工作方式</a> •
  <a href="#默认安全">安全</a> •
  <a href="#从源码构建">从源码构建</a> •
  <a href="docs/REFERENCE.md">完整参考（英文）</a>
</p>

---

**project_O** 是一个 Windows 本地桌面应用和 `o` CLI。它用**你自己的登录**运行你已经在用的**官方**编程智能体
CLI（Claude Code、Codex 等），让主控智能体把请求拆成并行执行的任务卡，并在一个界面上显示所有会话。

<p align="center">
  <img src="docs/screenshots/01-overview.png" alt="project_O 工作台" width="100%">
</p>

> 个人项目，与 Anthropic、OpenAI、Google 或 Cognition 无关。各产品名称均为其所有者的商标。

## 亮点

- **工作台。** 与主控智能体对话，它会规划任务卡；必须由人按下*运行*后才会分发。
- **控制塔。** 在聊天、办公室、仪表盘和看板视图中查看每张运行中任务卡的输出、用量和状态。
- **你的订阅，官方 CLI。** O 从不读取或复制登录文件和令牌，也不直接调用服务商的服务器。
- **不会被误调高的策略上限。** 每个计划最多 8 张卡、最多 6 个并发运行、触发服务商限额后的冷却，以及每日用量预算。
- **仅本地运行。** 没有服务器。运行记录保存在 `%LOCALAPPDATA%/project_O`。

<p align="center">
  <img src="docs/assets/readme/by-the-numbers.svg" alt="数字看 project_O" width="100%">
</p>

## 安装

从 [Releases](https://github.com/chan12392/project_O/releases) 下载 `project_O_<版本>_x64-setup.exe`。
另行安装智能体 CLI（Claude Code、Codex），并用各 CLI 的官方命令登录——首次运行向导会提供帮助。
安装程序没有代码签名，首次运行时 SmartScreen 会显示“未知发布者”。详见 [docs/INSTALL.md](docs/INSTALL.md)。

支持 Windows x64。macOS（Apple Silicon）为实验性，仅支持从源码构建；不支持 Linux。

## 工作方式

<p align="center">
  <img src="docs/assets/readme/how-it-works.svg" alt="project_O 的工作方式" width="100%">
</p>

```
用户 ─▶ 主控智能体 ─(O 技能)─▶ o dispatch plan.json
                                │ 策略检查（任何违规都会阻止整个计划）
                                ├─▶ codex exec --json
                                └─▶ claude -p --output-format stream-json
                                      ▼
                   %LOCALAPPDATA%/project_O/runs/<runId>/events.jsonl ─▶ 聊天 · 办公室 · 仪表盘
```

| 组成 | 作用 |
| --- | --- |
| `crates/o-core` | 计划、策略、运行官方 CLI、解析输出流、运行记录、用量 |
| `crates/o-guard` | 服务商策略规则、智能体钩子（`o hook`）和仓库扫描（`o scan`） |
| `crates/o-cli` | 唯一的 `o` 命令 |
| `app/` | Tauri 2 外壳（`project_O.exe`）中的 React 19 + Tailwind 4 界面 |

## 默认安全

<p align="center">
  <img src="docs/assets/readme/guard.svg" alt="O guard 会阻止的操作" width="100%">
</p>

- **O guard** —— 智能体钩子、git 钩子和 CI 共用一套规则，阻止访问凭据、直接调用服务商服务器、
  关闭权限确认的选项，以及向受保护分支提交或推送。
- **由人批准。** 默认模式下主控只读取；文件修改、命令执行和网络请求需逐一批准。
- **YOLO 模式**默认关闭，只应在可信项目中开启。
- **如实说明局限。** O 不是安全沙箱：以同一 Windows 用户运行的程序可以绕过它。请同时启用各 CLI 自身的沙箱和权限设置。

安全问题请按 [SECURITY.md](SECURITY.md) 中的方式报告。

## 界面

| | |
| --- | --- |
| <img src="docs/screenshots/03-lead-working.png" alt="工作中的主控"> | <img src="docs/screenshots/04-office-team.png" alt="办公室视图"> |
| <img src="docs/screenshots/06-dashboard.png" alt="仪表盘"> | <img src="docs/screenshots/08-board.png" alt="看板"> |

更多截图：[docs/screenshots](docs/screenshots/README.md)。

## 从源码构建

需要 Rust（stable）和 Node.js 22.18 或更高版本。

```sh
cargo install --path crates/o-cli   # 安装 o.exe
npm install                         # 接入 git 钩子（.githooks → o scan）
cargo test --workspace
npm test
cd app && npm install && npm run tauri dev
```

## 文档

- [完整参考](docs/REFERENCE.md) —— 所有命令、每日预算、干净的智能体配置（英文；[한국어](docs/REFERENCE.ko.md)）
- [架构](docs/ARCHITECTURE.md) · [目标](docs/GOALS.md) · [决策记录](docs/decisions/)
- [贡献](CONTRIBUTING.md) · [安全](SECURITY.md) · [第三方声明](THIRD_PARTY_NOTICES.md)

## 许可证

[Apache-2.0](LICENSE)。设计系统遵循 [Orca](https://github.com/stablyai/orca)（MIT）；第三方组件保留各自的许可证。
