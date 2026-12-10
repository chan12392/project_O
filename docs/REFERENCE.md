한국어: [REFERENCE.ko.md](REFERENCE.ko.md)

# project_O reference

The complete reference that used to be the README. For an overview, see the [README](../README.md).

A personal, local-only desktop app and `o` CLI for Windows that runs official AI coding-agent CLIs (Claude Code, Codex and others) under your own logins in one place — the workbench — and keeps every running session observable on a single screen — the control tower. In one line: Orca's chat UI, pointed at the agents you already pay for.

> A personal project, not affiliated with Anthropic, OpenAI, Google or Cognition. Claude, Codex, Gemini, Antigravity, Devin and other product names are trademarks of their respective owners.

> Status: the O CLI (work-card dispatch) and the automatic policy block run in Rust (`o.exe`). The screens are a React app built on the Orca design system and show this PC's real run records from either the dev server or the desktop app (`project_O.exe`, a Tauri 2 shell) ([ADR-0001](decisions/0001-stack-tauri-rust-core.md)).

![Workbench](screenshots/01-overview.png)

*The screen as it was before Antigravity execution was held ([ADR-0020](decisions/0020-antigravity-policy.md)).* Screenshots and architecture diagrams: [docs/screenshots/](screenshots/README.md).

## Before you start

- **Your own subscription, the official CLIs.** O runs each provider's official CLI (`claude`, `codex`, …) with the login you already made yourself. The subscription and the login are yours, and so is the responsibility for following each provider's terms of service and usage policies. O does not read or copy login files or tokens, and does not call provider servers directly. There is no way to register several accounts for one service and switch between them, and a service that hit its limit is blocked from being used again through another account, too. Antigravity is not run, following the provider's policy ([ADR-0020](decisions/0020-antigravity-policy.md)).
- **YOLO mode.** Off by default. When you turn it on, the lead and the cards are given each CLI's official option that disables its permission prompts, so agents edit files and run commands without asking ([ADR-0014](decisions/0014-yolo-mode.md)). Turn it on only for projects you trust.
- **Scheduled runs.** Only schedules you create run, through the Windows Task Scheduler, even while the app is closed. The lead runs read-only and cards run with normal permissions, and a run is dispatched only if it passes the daily usage budget and the automatic-run limit ([ADR-0019](decisions/0019-navigation-images-schedules.md)).
- **Supported operating systems.** Windows x64. macOS (Apple Silicon) is experimental and has to be built from source: it was checked on real hardware only once, with Codex only, and no distribution file exists ([ADR-0030](decisions/0030-macos-owned-worker-observation.md), [verification record](macos-verification-2026-11-05.md)). Scheduled runs work on Windows only. The app is not supported on Linux.

## Install

Download `project_O_<version>_x64-setup.exe` from [Releases](https://github.com/chan12392/project_O/releases). A `test_1-<date>-<commit>` tag is a prerelease (test build) that `release.yml` creates automatically from the `test_1` branch. The installer is not code signed, so the first start shows SmartScreen's "unknown publisher". Install the agent CLIs (Claude Code, Codex) separately and log in with each CLI's own official command — the app's first-run guide helps. Install folder, uninstall and update notices: [docs/INSTALL.md](INSTALL.md).

## Security model (summary)

- **O guard.** Agent hooks (`o hook`, wired as Claude Code and Codex project hooks), git hooks (`o scan`) and CI apply the same rules to block access to credential files and tokens, direct calls to provider servers, options that disable a CLI's permission prompts, and commits or pushes on protected branches. The rules themselves are in `crates/o-guard/src/rules.rs`.
- **Policy limits.** `o dispatch` and the app do not let a card choose its executable, arguments, environment variables or account, and they refuse to dispatch a plan that exceeds the limits: 8 cards per plan, 6 concurrent runs (at most 3 per provider for Claude and Codex, 2 for the others), a cooldown after a provider hits its limit, and the daily usage budget ([ADR-0045](decisions/0045-sidebar-view-and-card-count.md), `crates/o-core/src/policy.rs`). There is no way to raise a limit through settings or environment variables.
- **A person approves.** In the default mode the lead only reads and searches immediately; file edits, command execution and web requests each have to be allowed by a person in the app. The lead's plan is dispatched only after a person presses "run" (exceptions: scheduled runs, and follow-up instructions to work that was already approved — [ADR-0022](decisions/0022-agent-session-continuations.md)).
- **What it cannot stop.** O is not a security sandbox. A program running with the same Windows user rights can erase O's markers or start a separate process and get around it. Under YOLO the O guard hook is injected into Claude only; the same hook has not been confirmed for Codex. Use each CLI's own sandbox and permission settings alongside O.

The full table is in [AGENTS.md](../AGENTS.md) ("프로바이더 정책 자동 차단"). Report security problems through the method in [SECURITY.md](../SECURITY.md), not in a public issue.

## Contributing

How to contribute from outside, the development environment and the check commands: [CONTRIBUTING.md](../CONTRIBUTING.md) (한국어: [CONTRIBUTING.ko.md](../CONTRIBUTING.ko.md)). The team's branch and merge rules are in [AGENTS.md](../AGENTS.md).

## Layout

| Folder | Contents |
|---|---|
| `crates/o-guard` | Provider policy rules, agent hook (`o hook`), repository scan (`o scan`) |
| `crates/o-core` | Plans, events and policy; running the official CLIs and parsing their streams; run records; the parallel runner; usage lookups |
| `crates/o-cli` | The single `o` command (`o.exe`) |
| `app/` | Screens (Vite + React 19 + Tailwind 4). Record folding and next-step logic live in `src/core/*.ts` |
| `app/src-tauri` | Desktop shell (Tauri 2, crate `project-o` → `project_O.exe`). Uses `o-core` directly |
| `skills/o/` | The O skill the lead agent uses |

- Team rules, branch flow and policy blocks (for team members and agents): [AGENTS.md](../AGENTS.md)
- How to contribute: [CONTRIBUTING.md](../CONTRIBUTING.md)
- Module structure, data flow, checklist for adding a feature: [docs/ARCHITECTURE.md](ARCHITECTURE.md)
- Design draft: [docs/DESIGN.md](DESIGN.md)
- Product goals and current state: [docs/GOALS.md](GOALS.md)
- Decision records: [docs/decisions/](decisions/)

## Getting started

Rust (stable) and Node.js 22.18 or later.

```sh
cargo install --path crates/o-cli   # install o.exe (`o` from anywhere)
npm install                         # wire up the git hooks (.githooks → o scan)
cargo test --workspace              # policy, hooks, runner, stream parsing, team chat tests
npm test                            # screen logic tests
o scan --all                        # policy scan over every file
```

The git hooks and the agent hooks call the `o` on your PATH. After changing `o`, reinstall it with `cargo install --path crates/o-cli`.

## Screens (`app/`)

```sh
cd app
npm install
npm run dev        # http://localhost:1430 — this PC's O run records (replays demo records when there are none)
npm run check      # TypeScript
```

### Desktop app (`project_O.exe`)

The Tauri 2 shell in `app/src-tauri`. It shows the same screens in a window and reads run records, usage and agent CLI state directly through `o-core`, using Tauri commands instead of the dev server's `/api`: `runs`, `usage`, `usage_refresh`, `agents_status`, `agent_install`, `agent_login`, `agent_setup`, `open_external`, `about`, `review`.

```sh
cd app
npm install
npm run tauri build -- --no-bundle   # builds the screens (dist), then target/release/project_O.exe
npm run tauri dev                    # dev: http://localhost:1430 + window
```

Windows installer (NSIS, includes `o.exe`): [docs/INSTALL.md](INSTALL.md) — `pwsh scripts/build-installer.ps1`, or the `test_1` prerelease.

- Installing an agent runs the official npm package from the app (`npm install -g @anthropic-ai/claude-code`, `npm install -g @openai/codex`) only when the package exists and npm is on the PATH. Without npm it opens each company's official install instructions.
- Logging in opens the official command in a new console window (`claude auth login`, `codex login`). Antigravity is not run from Project O, following the provider's policy.
- Cards and the lead run each CLI with this PC's usual settings and sign-in. The separate project_O profile was removed ([ADR-0052](decisions/0052-remove-project-o-profile.md)).
- The same actions from the CLI: `o agents status --json`, `o agents install <id>`, `o agents open-login <id>`, `o about --json`.

`?source=demo` replays records and `?source=live` picks the live ones. The dev server's `/api` shells out to `o runs --json` and `o usage`, and accepts only this PC's address and same-origin requests.

The design system follows Orca (MIT): the tokens are in `app/src/styles/orca-theme.css` (a verbatim copy — do not edit it, extract it again instead), with the Geist font, Tailwind 4 and lucide icons. Sources and licences: [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).

The project's licence is [Apache-2.0](../LICENSE). Third-party components keep their own licences.

## O CLI

The lead agent (for example a Claude Code session) splits a request into work cards and hands them over; O checks the policy and then runs each official CLI in the background, in parallel. The lead decides which agent and model does which card.

```
user ─▶ lead Claude ─(O skill)─▶ o dispatch plan.json
                                   │ policy check (any violation blocks the whole plan, exit code 2)
                                   ├─▶ codex exec --json
                                   └─▶ claude -p --output-format stream-json
                                         ▼
                      %LOCALAPPDATA%/project_O/runs/<runId>/events.jsonl ─▶ chat · office · dashboard
```

Every run leaves an `events.jsonl` (an append-only source record), and the screens and `o status` read it through `%LOCALAPPDATA%/project_O/o.db` (a SQLite index). The index fetches only the lines appended since the last read, and it also holds the day's run count, the cooldown and the blocked records. A card (an agent CLI) writes only inside its own run folder.

| Command | What it does |
|---|---|
| `o check plan.json` | Policy check only |
| `o dispatch [--no-context] plan.json` | Checks, then runs in the background and prints the runId. Each CLI runs with this PC's usual settings ([ADR-0052](decisions/0052-remove-project-o-profile.md)) |
| `o status [runId]` | Per-card status |
| `o events <runId> [--follow]` | Normalised events (JSONL) |
| `o stop <runId>` | Stop a run |
| `o msg send / read / post` | Team chat: cards message each other and the lead (`lead`) |
| `o review <PR number\|URL> [--provider P] [--model M] [--effort E] [--post] [--dry-run]` | Reads a PR of the repository in the current folder with `gh` and reviews it as one card (no file changes). `--post` posts the review as a PR comment — it does not approve or merge ([ADR-0006](decisions/0006-pr-cross-review.md)) |
| `o usage [--json] [--cached]` | Subscription limits for the supported CLIs (Antigravity lookup held) |
| `o budget [--json] [--cached] [--percent 12\|13\|14] [--on\|--off]` | Each agent's daily usage budget (12–14% of the weekly limit), speed and effort adjustment, budget on and off (below) |
| `o runs --json` | Every run record (for the screens) |
| `o hook` / `o scan --all\|--staged\|--pre-push` | Agent hook / policy scan |
| `o sync-mirror <folder>` | Fast-forwards a mirror (the team uses `test_2`; other protected branches work too) — for the scheduled task |
| `o agents status\|install\|open-login` / `o about` | Agent CLI install and login state, official install and login windows / version and folder locations (the same actions as the desktop app) |
| `o yolo [--on\|--off] [--bypass on\|off]` | YOLO mode and its auto-run limits; allowing permission-bypass switches (person only, [ADR-0053](decisions/0053-guard-relaxed-to-o-harness.md)) |
| `o sweep [--apply] [--repo <folder>] [--json]` / `o sweep --archive <branch>` / `o sweep --delete-folder [<full path>|default]` | Preview and clean up merged, idle worktrees and local branches (`--apply`, `--archive` and changing the delete folder are person only; the delete folder defaults to Desktop\delete and can also be set in Settings → General; [ADR-0054](decisions/0054-sweep-merged-worktrees-and-branches.md)) |

### Daily usage budget ([ADR-0004](decisions/0004-daily-usage-budget.md), [ADR-0013](decisions/0013-profile-and-budget-switches.md))

Each agent (provider) spends, per day, only 13% of its weekly (`seven_day`) limit — set in Settings → Agents, or with `o budget --percent 12|13|14`; the value is `dailyBudgetPercent` in `%LOCALAPPDATA%/project_O/settings.json`.

- Used today = the weekly usage rate now minus the weekly usage rate at 0:00 today. It is computed from the snapshots O writes to `usage_snapshots` in `o.db` every time usage is read (`o usage`, the app's refresh, `o budget`, the lookup right before a run, the reports during a Claude run). If the weekly limit reset today, counting starts at the reset.
- The speed is checked right before a card starts. If the remaining budget ratio is smaller than the remaining time ratio (until midnight, or until the weekly reset when that comes first), effort is lowered one step; if it is smaller than half of it, two steps. It is never lowered below `low` and never raised. A card without effort is treated as `medium` and lowered. The change is recorded as a `card.budget` event; plan.json stays as it was.
- No new card goes to an agent whose budget is spent (policy `daily-budget`). An agent without a weekly record is not adjusted.
- It can be turned off (Settings → Agents → daily usage budget, `o budget --off`; `dailyBudgetEnabled` in `settings.json`). With the budget off, nothing is blocked and no effort is lowered for it, and the number and the "today" ring read "budget off". Subscription limits, cooldown and `LIMITS` are unchanged.
- `o _run` first refreshes the stored record of a supported provider when it is more than 10 minutes old. `o dispatch` does not refresh and checks against the stored record.

### Agent settings

Cards, the lead, reviews, Graph Deep and usage lookups run each CLI with the person's usual settings and sign-in. The old clean agent profiles (`--profile`, `--clean`, `o agents path|login|shell|doctor|setup`) were removed; the old options now fail with a removal error ([ADR-0052](decisions/0052-remove-project-o-profile.md)).

The plan format and how the lead agent uses it are in [skills/o/SKILL.md](../skills/o/SKILL.md). To use it from Claude Code, copy or link this folder to `~/.claude/skills/o`.
