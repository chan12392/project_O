<p align="center">
  <img src="docs/assets/readme/hero.svg" alt="project_O — a workbench and control tower for official AI coding-agent CLIs" width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue.svg" alt="Apache-2.0"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-0078D6?logo=windows&logoColor=white" alt="Windows x64">
  <img src="https://img.shields.io/badge/core-Rust-B7410E?logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/app-Tauri%202%20%2B%20React%2019-24C8DB?logo=tauri&logoColor=white" alt="Tauri 2 + React 19">
  <a href="https://github.com/chan12392/project_O/releases"><img src="https://img.shields.io/github/v/release/chan12392/project_O?include_prereleases&label=release" alt="Latest release"></a>
</p>

<p align="center">
  <b>English</b> · <a href="README.ko.md">한국어</a> · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="#highlights">Highlights</a> •
  <a href="#install">Install</a> •
  <a href="#how-it-works">How it works</a> •
  <a href="#safety-by-default">Safety</a> •
  <a href="#build-from-source">Build from source</a> •
  <a href="docs/REFERENCE.md">Full reference</a>
</p>

---

**project_O** is a local desktop app and `o` CLI for Windows. It runs the **official** coding-agent
CLIs you already use — Claude Code, Codex and others — under **your own logins**, lets a lead agent
split a request into work cards that run in parallel, and keeps every session visible on one screen.

<p align="center">
  <img src="docs/screenshots/01-overview.png" alt="project_O workbench" width="100%">
</p>

> A personal project, not affiliated with Anthropic, OpenAI, Google or Cognition. Product names are
> trademarks of their respective owners.

## Highlights

- **Workbench.** Talk to a lead agent; it plans work cards, and a person presses *run* before anything is dispatched.
- **Control tower.** Every running card, its stream, usage and status on one screen — chat, office, dashboard and board views.
- **Your subscription, the official CLIs.** O never reads or copies login files or tokens and never calls provider servers directly.
- **Policy limits you cannot raise by accident.** At most 8 cards per plan and 6 concurrent runs, cooldowns after a provider limit, and a daily usage budget.
- **Local only.** No server. Run records stay in `%LOCALAPPDATA%/project_O`.

<p align="center">
  <img src="docs/assets/readme/by-the-numbers.svg" alt="project_O by the numbers" width="100%">
</p>

## Install

Download `project_O_<version>_x64-setup.exe` from [Releases](https://github.com/chan12392/project_O/releases).
Install the agent CLIs (Claude Code, Codex) separately and log in with each CLI's own official
command — the first-run guide helps. The installer is not code-signed, so SmartScreen shows
"unknown publisher" the first time. Details: [docs/INSTALL.md](docs/INSTALL.md).

Windows x64 is supported. macOS (Apple Silicon) is experimental and source-only; Linux is not supported.

## How it works

<p align="center">
  <img src="docs/assets/readme/how-it-works.svg" alt="How project_O works" width="100%">
</p>

```
user ─▶ lead agent ─(O skill)─▶ o dispatch plan.json
                                  │ policy check (any violation blocks the whole plan)
                                  ├─▶ codex exec --json
                                  └─▶ claude -p --output-format stream-json
                                        ▼
                     %LOCALAPPDATA%/project_O/runs/<runId>/events.jsonl ─▶ chat · office · dashboard
```

| Part | What it is |
| --- | --- |
| `crates/o-core` | Plans, policy, running the official CLIs, stream parsing, run records, usage |
| `crates/o-guard` | Provider-policy rules, the agent hook (`o hook`) and repository scan (`o scan`) |
| `crates/o-cli` | The single `o` command |
| `app/` | React 19 + Tailwind 4 screens in a Tauri 2 shell (`project_O.exe`) |

## Safety by default

<p align="center">
  <img src="docs/assets/readme/guard.svg" alt="What the O guard blocks" width="100%">
</p>

- **O guard** — agent hooks, git hooks and CI share one rule set that blocks credential access,
  direct provider calls, options that disable permission prompts, and commits or pushes to protected branches.
- **A person approves.** In the default mode the lead only reads; edits, commands and web requests are approved one by one.
- **YOLO mode** is off by default and should be used only on trusted projects.
- **Honest limits.** O is not a security sandbox: a process running as the same Windows user can get around it.
  Keep each CLI's own sandbox and permission settings on.

Report security problems as described in [SECURITY.md](SECURITY.md).

## Screens

| | |
| --- | --- |
| <img src="docs/screenshots/03-lead-working.png" alt="Lead agent at work"> | <img src="docs/screenshots/04-office-team.png" alt="Office view"> |
| <img src="docs/screenshots/06-dashboard.png" alt="Dashboard"> | <img src="docs/screenshots/08-board.png" alt="Board"> |

More screenshots: [docs/screenshots](docs/screenshots/README.md).

## Build from source

Rust (stable) and Node.js 22.18 or later.

```sh
cargo install --path crates/o-cli   # install o.exe
npm install                         # wire git hooks (.githooks → o scan)
cargo test --workspace
npm test
cd app && npm install && npm run tauri dev
```

## Documentation

- [Full reference](docs/REFERENCE.md) — every command, daily budget, clean agent profiles ([한국어](docs/REFERENCE.ko.md))
- [Architecture](docs/ARCHITECTURE.md) · [Goals](docs/GOALS.md) · [Decision records](docs/decisions/)
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Third-party notices](THIRD_PARTY_NOTICES.md)

## License

[Apache-2.0](LICENSE). The design system follows [Orca](https://github.com/stablyai/orca) (MIT); third-party components keep their own licences.
