# Sources for the README figures

Measured on **2026-11-29** (Asia/Seoul, UTC+09:00) on Windows 11 x64, build 26300. The source snapshot is `d193d54e44d2dfefd72c8198e63f5faf5c553499`. The commands below use PowerShell at the repository root, Git 2.53.0.windows.2 and Cargo 1.97.1.

## Numbers in the figures

| Measure | Result | Figures | Counting unit |
| --- | ---: | --- | --- |
| Connected agent CLIs | **5** | Hero, architecture, numbers | Entries in `ProviderId::ALL` with a launch recipe in the agent catalog |
| Provider-policy patterns | **8** | Hero, numbers, guard | Rules returned by `code_rules()`, one count per rule ID |
| Rust test declarations | **769** | Numbers | Standalone `#[test]` attributes in tracked Rust files across the four workspace members |
| Architecture decision documents | **50** | Numbers | Tracked, numbered Markdown files in `docs/decisions`, excluding the template |
| Rust workspace crates | **4** | Numbers | Cargo workspace members, including the desktop shell |
| Protected project_O branches | **5** | Guard | Branches in `READ_ONLY_BRANCHES` |

### Reproduce the counts

Run these commands in a checkout of the source snapshot.

```powershell
Select-String 'pub const ALL: \[ProviderId;' crates/o-core/src/run/plan.rs
# 5 entries: Claude, Codex, Agy, OpenCode, Devin
(Select-String 'connection: Some\(' crates/o-core/src/agents/catalog.rs).Count
# 5 launch recipes

(Select-String '(^\s*|vec!\[)rule\(' crates/o-guard/src/rules.rs).Count
# 8 rule constructors: 4 credential + 3 backend + 1 permission-bypass

(git grep -h -E '^[[:space:]]*#\[test\][[:space:]]*$' -- ':(glob)crates/*/**/*.rs' ':(glob)app/src-tauri/**/*.rs' | Measure-Object).Count
# 769 declarations: o-core 596, o-cli 93, o-guard 44, desktop shell 36

(git ls-files 'docs/decisions/[0-9][0-9][0-9][0-9]-*.md' ':!docs/decisions/0000-template.md' | Measure-Object).Count
# 50 documents. Two different documents use the 0028 prefix.

(cargo metadata --format-version 1 --no-deps --offline | ConvertFrom-Json).workspace_members.Count
# 4: o-guard, o-core, o-cli, project-o

Select-String '^pub const READ_ONLY_BRANCHES' crates/o-guard/src/rules.rs
# 5: test_1, test_1_hotfix, test_2, main_hotfix, main
```

The Rust figure is a source inventory. It includes platform-gated declarations and carries no test-run result. Cargo excludes the vendored dependency from the workspace. [Workspace manifest](../../../Cargo.toml)

## Sources by figure

- **Hero.** The product definition covers the Windows workbench, control tower and local data. Each official CLI handles its own provider connection and login. The portrait embeds the bundled desktop icon. [Product design, sections 0–2](../../DESIGN.md) · [Original icon](../../../app/src-tauri/icons/128x128@2x.png)
- **How it works.** The Tauri 2/React shell and Rust CLI share `o-core`. The catalog supplies official agent recipes. Antigravity uses the terminal, with worker cards off until enabled and acknowledged. [ADR-0001](../../decisions/0001-stack-tauri-rust-core.md) · [Agent catalog](../../../crates/o-core/src/agents/catalog.rs) · [ADR-0042, section 3](../../decisions/0042-terminal-agents.md) · [Antigravity settings](../../../crates/o-core/src/agents/agy.rs)
- **Run records and control tower.** The store appends to each run’s `events.jsonl`. The SQLite index in `o.db` reads new events, and the work dashboard presents running cards and work requiring attention. [Run store](../../../crates/o-core/src/run/store.rs) · [Run index](../../../crates/o-core/src/run/index.rs) · [Work dashboard](../../../app/src/features/work/WorkDashboard.tsx)
- **By the numbers.** Five measures use the definitions and commands above. Counting ADR files preserves both decision documents numbered 0028. [Decision documents](../../decisions/) · [Provider IDs](../../../crates/o-core/src/run/plan.rs)
- **O guard.** The guard diagram groups the eight provider-policy patterns by their three rule lists. A separate branch check covers direct commits and pushes. Agent project hooks inspect supported requests, Git hooks check staged changes and push targets, and the pull-request workflow scans the repository with the base revision’s checker. [Rule definitions and protected branches](../../../crates/o-guard/src/rules.rs) · [Agent hook](../../../crates/o-guard/src/hook.rs) · [Git hooks](../../../.githooks/) · [CI policy job](../../../.github/workflows/guard.yml)

## Rendering check

All four SVGs were rasterized locally with MuPDF 1.23.0 at 840 pixels wide and visually checked for clipping, label spacing and arrow direction. Each has an opaque background, an accessible title and description, and a visible measurement date. Text contrast against the figure backgrounds is at least 6.5 to 1.

```powershell
mutool draw -q -w 840 -o hero-preview.png docs/assets/readme/hero.svg
```
