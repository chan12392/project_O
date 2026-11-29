<p align="center">
  <img src="docs/assets/readme/hero.svg" alt="project_O — 공식 AI 코딩 에이전트 CLI를 위한 작업대와 관제탑" width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue.svg" alt="Apache-2.0"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-0078D6?logo=windows&logoColor=white" alt="Windows x64">
  <img src="https://img.shields.io/badge/core-Rust-B7410E?logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/app-Tauri%202%20%2B%20React%2019-24C8DB?logo=tauri&logoColor=white" alt="Tauri 2 + React 19">
  <a href="https://github.com/chan12392/project_O/releases"><img src="https://img.shields.io/github/v/release/chan12392/project_O?include_prereleases&label=release" alt="Latest release"></a>
</p>

<p align="center">
  <a href="README.md">English</a> · <b>한국어</b> · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="#특징">특징</a> •
  <a href="#설치">설치</a> •
  <a href="#동작-방식">동작 방식</a> •
  <a href="#기본이-안전">안전</a> •
  <a href="#소스에서-빌드">소스에서 빌드</a> •
  <a href="docs/REFERENCE.ko.md">전체 레퍼런스</a>
</p>

---

**project_O**는 Windows용 로컬 데스크톱 앱이자 `o` CLI입니다. 이미 쓰고 있는 Claude Code, Codex 같은
**공식** 코딩 에이전트 CLI를 **사용자 본인의 로그인**으로 실행하고, 총괄 에이전트가 요청을 작업 카드로 나눠
병렬로 돌리며, 돌고 있는 모든 세션을 한 화면에서 보여 줍니다.

<p align="center">
  <img src="docs/screenshots/01-overview.png" alt="project_O 작업대" width="100%">
</p>

> 개인 프로젝트이며 Anthropic, OpenAI, Google, Cognition과 관계가 없습니다. 각 제품명은 해당 회사의 상표입니다.

## 특징

- **작업대.** 총괄 에이전트와 대화하면 작업 카드를 계획하고, 사람이 *실행*을 눌러야 전달됩니다.
- **관제탑.** 실행 중인 카드의 출력, 사용량, 상태를 채팅·오피스·대시보드·보드 화면에서 한눈에 봅니다.
- **내 구독, 공식 CLI.** O는 로그인 파일이나 토큰을 읽거나 복사하지 않고, 공급자 서버를 직접 호출하지 않습니다.
- **실수로 올릴 수 없는 정책 한도.** 계획당 카드 8개, 동시 실행 6개, 한도에 걸린 서비스의 대기 시간, 하루 사용 예산.
- **로컬 전용.** 서버가 없습니다. 실행 기록은 `%LOCALAPPDATA%/project_O`에만 남습니다.

<p align="center">
  <img src="docs/assets/readme/by-the-numbers.svg" alt="수치로 보는 project_O" width="100%">
</p>

## 설치

[Releases](https://github.com/chan12392/project_O/releases)에서 `project_O_<버전>_x64-setup.exe`를 받습니다.
에이전트 CLI(Claude Code, Codex)는 따로 설치하고 각 CLI의 공식 명령으로 로그인합니다. 첫 실행 안내가 도와줍니다.
설치 파일은 코드 서명이 없어 처음 실행할 때 SmartScreen이 "알 수 없는 게시자"를 표시합니다.
자세한 내용: [docs/INSTALL.md](docs/INSTALL.md).

Windows x64를 지원합니다. macOS(Apple Silicon)는 실험 단계로 소스 빌드만 되고, Linux는 지원하지 않습니다.

## 동작 방식

<p align="center">
  <img src="docs/assets/readme/how-it-works.svg" alt="project_O 동작 방식" width="100%">
</p>

```
사용자 ─▶ 총괄 에이전트 ─(O 스킬)─▶ o dispatch plan.json
                                    │ 정책 검사 (위반이 하나라도 있으면 계획 전체를 막음)
                                    ├─▶ codex exec --json
                                    └─▶ claude -p --output-format stream-json
                                          ▼
                       %LOCALAPPDATA%/project_O/runs/<runId>/events.jsonl ─▶ 채팅 · 오피스 · 대시보드
```

| 구성 | 역할 |
| --- | --- |
| `crates/o-core` | 계획, 정책, 공식 CLI 실행, 출력 해석, 실행 기록, 사용량 |
| `crates/o-guard` | 공급자 정책 규칙, 에이전트 훅(`o hook`), 저장소 검사(`o scan`) |
| `crates/o-cli` | 단일 `o` 명령 |
| `app/` | Tauri 2 셸(`project_O.exe`) 안의 React 19 + Tailwind 4 화면 |

## 기본이 안전

<p align="center">
  <img src="docs/assets/readme/guard.svg" alt="O 가드가 막는 것" width="100%">
</p>

- **O 가드** — 에이전트 훅, git 훅, CI가 같은 규칙으로 인증 정보 접근, 공급자 서버 직접 호출,
  권한 확인을 끄는 옵션, 보호 브랜치 커밋·push를 막습니다.
- **사람이 승인.** 기본 모드에서 총괄은 읽기만 하고, 파일 수정·명령 실행·웹 요청은 하나씩 승인합니다.
- **YOLO 모드**는 기본으로 꺼져 있으며 믿을 수 있는 프로젝트에서만 켭니다.
- **한계도 그대로.** O는 보안 샌드박스가 아닙니다. 같은 Windows 사용자 권한으로 도는 프로그램은 우회할 수 있으니
  각 CLI의 샌드박스와 권한 설정을 함께 쓰세요.

보안 문제는 [SECURITY.md](SECURITY.md)의 방법으로 알려 주세요.

## 화면

| | |
| --- | --- |
| <img src="docs/screenshots/03-lead-working.png" alt="작업 중인 총괄"> | <img src="docs/screenshots/04-office-team.png" alt="오피스 화면"> |
| <img src="docs/screenshots/06-dashboard.png" alt="대시보드"> | <img src="docs/screenshots/08-board.png" alt="보드"> |

화면 더 보기: [docs/screenshots](docs/screenshots/README.md).

## 소스에서 빌드

Rust(stable)와 Node.js 22.18 이상이 필요합니다.

```sh
cargo install --path crates/o-cli   # o.exe 설치
npm install                         # git 훅 연결 (.githooks → o scan)
cargo test --workspace
npm test
cd app && npm install && npm run tauri dev
```

## 문서

- [전체 레퍼런스](docs/REFERENCE.ko.md) — 모든 명령, 하루 사용 예산, 깨끗한 에이전트 프로필 ([English](docs/REFERENCE.md))
- [구조](docs/ARCHITECTURE.md) · [목표](docs/GOALS.md) · [결정 기록](docs/decisions/)
- [기여](CONTRIBUTING.ko.md) · [보안](SECURITY.md) · [제3자 고지](THIRD_PARTY_NOTICES.md)

## 라이선스

[Apache-2.0](LICENSE). 디자인 시스템은 [Orca](https://github.com/stablyai/orca)(MIT)를 따르며, 제3자 구성 요소는 각자의 라이선스를 유지합니다.
