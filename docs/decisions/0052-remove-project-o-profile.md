# ADR-0052: project_O 프로필 제거 — 카드·총괄은 늘 각 CLI의 평소 설정으로 돈다

- 상태: 채택 (대표 결정)
- 날짜: 2026-12-10
- 관련: [ADR-0013](0013-profile-and-budget-switches.md)(§1 대체), [ADR-0015](0015-opencode.md), [ADR-0016](0016-devin.md), [ADR-0017](0017-agent-spec.md), [ADR-0040](0040-codex-profile-sandbox-readiness.md)(전체 대체), [ADR-0043](0043-audit-2026-11-11-boundaries.md), [ADR-0046](0046-security-remediation.md), [ADR-0035](0035-api-key-env-pass-through.md), [ADR-0042](0042-terminal-agents.md)
- 코드: `crates/o-core/src/agents/`(`clean` 모듈 삭제), `crates/o-core/src/run/mode.rs`, `crates/o-core/src/run/runner.rs`·`runner/card.rs`, `crates/o-core/src/providers/`(`codex_sandbox.rs` 삭제), `crates/o-core/src/policy.rs`, `crates/o-cli/src/commands/`, `app/src-tauri/src/commands/`, 앱 설정 → 에이전트

## 배경

ADR-0013 §1은 카드·총괄·PR 검토를 기본으로 "project_O 프로필"(`%LOCALAPPDATA%/project_O-agents/<cli>/home`, 개인 훅·전역 지침·스킬·플러그인·MCP·메모리가 없는 깨끗한 프로필)로 돌리고, 끄면 사람의 평소 CLI 설정으로 돌게 했다. 실제로 써 보니 이 격리가 마찰이 됐다.

- CLI마다 프로필에 따로 로그인해야 했다(`o agents login`). 평소에 로그인돼 있어도 프로필에서는 "로그인 필요"로 카드가 시작하지 않았다.
- Windows의 Codex는 프로필에서 샌드박스 설정을 마치고 실제 명령 점검을 통과해야 카드를 맡았다(ADR-0040, 모델 호출 1번, 최대 약 7분, Codex 버전·설정이 바뀌면 다시 점검). 그 전에는 `profile-not-ready`로 거부됐다.
- Devin은 설정 폴더를 옮길 수 없어 프로필을 지원하지 못했고, 프로필 계획에서도 Devin만 평소 설정으로 돌며 환경 변수를 따로 제한했다(ADR-0016, ADR-0042 §5, ADR-0043 C4). Antigravity 터미널 카드도 프로필과 관계없이 평소 환경을 썼다.
- OpenCode는 프로필 안에 O가 만든 `opencode.json`을 두고, Claude 구독 연결 여부를 프로필 기준으로 검사했다.
- 깨끗한 환경(`env_clear`와 허용 목록)은 CLI마다 필요한 변수를 계속 더해야 했고(ADR-0035), Codex의 `TEMP` 문제처럼 원인을 찾기 어려운 실패를 만들었다(ADR-0040 개정 2).

대표 결정(2026-12-10): "O 프로필 없이 기존 사용자가 쓰는 에이전트들로 바로 쓰이게". 사람이 이미 설치·로그인해 쓰는 CLI를 그대로 카드와 총괄로 쓴다.

## 결정

### 1. 없애는 것

- 실행 설정의 프로필 선택: `Profile`, `RunMode.profile`, 앱 설정 → 에이전트의 "project_O 프로필 사용"과 입력창의 "project_O 프로필 / 내 설정" 칩.
- 모든 `o` 명령의 `--profile`과 `--clean`(`o dispatch`, `o check`, `o lead send|dispatch|models`, `o review`, `o usage`, `o graph deep`, `o schedule`, `o agents models`). 주면 옵션이 제거됐다는 한국어 오류(ADR-0052)로 실패한다. 조용히 무시하지 않는다. `o agents models`의 `--own`도 함께 없앤다.
- `agents::clean` 전체: 프로필 홈, 깨끗한 환경(`env_clear`와 남길 시스템 변수 목록, `ORCA_TERMINAL_ID`·`BEAKHO_RELEASE`·`CLAUDECODE` 등을 지우던 처리), 프로필 로그인·오염 검사(`doctor`)·점검, 상위 폴더 지시 파일 검사, 프로필 메시지 "로그인 필요(<id>)", 정책 규칙 "프로필 미지원"(`profile-unsupported`), 프로필 계획에서 Devin 카드의 환경을 시스템·홈·Devin 변수로 줄이던 처리(ADR-0043 C4).
- Codex 샌드박스 준비 점검(ADR-0040 전체): `providers/codex_sandbox.rs`, `sandbox-check.json`, 정책 규칙 `profile-not-ready`, 카드 시작 직전 재확인, 설정 화면의 "Codex 샌드박스 점검", `o agents setup codex`, 프로필 Codex의 `<에이전트 루트>/codex/tmp` 임시 폴더, 총괄 프롬프트의 "준비되지 않은 에이전트" 줄.
- `o agents path|login|shell|doctor|setup` 하위 명령. 남는 것은 `o agents status|install|open-login|terminal|list|models`(모두 `--clean`·`--own`·`--profile` 없이)다.
- 에이전트 목록(catalog)의 프로필 열(`profileSupported`, `profile`), 에이전트 상태 JSON의 `profile`·`profileUnsupported`·`profileNotReady`, `o dispatch`·`o review` JSON 출력의 `profile`·`clean`.
- Tauri 명령: `agents_status()`는 인자가 없고, `agent_login(id)`·`review(project, pr)`·`lead_dispatch(planId, yolo, expectedPlan)`·`lead_models(provider, project?, refresh?)`·`graph_deep(project, provider?, model?)`·`usage_refresh()`에서 `clean`/프로필 인자를 뺀다. `lead_send`·`schedule_create` 요청에도 `clean`이 없다. `agent_setup`은 없앤다.

### 2. 그대로 두는 것 (프로필 격리가 아닌 장치)

- Claude 카드의 `--setting-sources user`와 실행 설정으로 주입하는 O 가드 훅, 프로젝트 MCP 제외(ADR-0035 개정 2, ADR-0046 §1).
- Codex 기본 모드의 훅 끄기와 프로젝트/상위 프로젝트 `.codex/config.toml` 거부(빈 내용과 협업 불리언 3개만 허용, ADR-0046 §1).
- YOLO가 아닌 OpenCode 카드는 작업 폴더나 그 상위에 `opencode.json(c)`·`.opencode/`가 있으면 시작하지 않는다(ADR-0015 개정, #37). 이 거부는 원래 프로필과 관계없이 YOLO 여부만 본다.
- OpenCode에 Claude 구독 로그인을 연결해 쓰지 않는다는 규칙(ADR-0015).
- YOLO(ADR-0014)와 총괄 승인 동작(ADR-0008), `policy.rs`의 `LIMITS`, 하루 사용 예산(ADR-0004·ADR-0013 §2), API 과금 모드와 CLI별 인증 변수 이름 목록(ADR-0035), `--no-context`.
- 로그인 상태는 각 CLI의 상태 명령으로만 보고(설정의 "연결됨"), 로그인은 새 콘솔 창의 공식 명령, 설치는 공식 npm 패키지와 설치 안내 목록으로 한다. O는 로그인 파일을 만들거나 읽지 않는다.

### 3. 옛 기록과의 호환

- 옛 기록은 계속 읽는다: `profile`이 든 `run.mode` 이벤트, `"profile":"project-o"`·`clean`이 든 총괄 기록, 실행 폴더의 `clean` 표식, `clean`이 든 예약, `usage.json`의 `profile`, localStorage `project-o.settings`의 `clean`. 읽을 때 무시한다.
- `o tokens`는 옛 실행을 지금처럼 `clean` 표식으로 묶는다. 새 실행에는 그 표식이 생기지 않는다.
- project_O 프로필로 기록된 옛 총괄·카드의 CLI 세션은 이어 가지 않고 새 세션으로 시작한다(평소 설정에는 그 세션이 없다).
- `%LOCALAPPDATA%/project_O-agents` 폴더는 O가 지우지 않고 그대로 둔다. 필요 없으면 사람이 직접 지운다.

## 영향

- 카드·총괄·PR 검토·그래프 Deep·사용량·모델 조회가 모두 사람의 평소 CLI 설정으로 돈다. 그 사람의 개인 훅·스킬·플러그인·MCP·메모리·전역 지시가 카드에도 적용된다. 예외는 O가 계속 강제하는 것뿐이다: Claude 카드의 `--setting-sources user`와 O 가드 훅(프로젝트 설정·훅·MCP 제외), Codex 기본 모드의 훅 끔과 프로젝트 `.codex/config.toml` 거부, OpenCode 프로젝트 설정 거부, 총괄의 승인·읽기 전용 경로.
- 환경 변수는 예전 "내 설정"처럼 O가 물려받은 환경을 그대로 넘긴다(실행별 변수만 더함). API 과금 경고·구독만 모드는 이 환경을 기준으로 판단한다(ADR-0035).
- 카드를 쓰기 전에 CLI마다 프로필 로그인이나 Codex 샌드박스 점검을 할 필요가 없다. Windows Codex 카드는 평소 Codex 설정의 샌드박스 상태를 그대로 따른다. 평소 설정에서 샌드박스가 동작하지 않으면 O는 미리 막지 않는다.
- Devin 카드에 따로 붙던 "평소 프로필로 실행" 안내와 환경 제한이 사라진다. 이제 모든 카드가 같은 조건이다.
- OpenCode의 권한 규칙을 담던 프로필 `opencode.json`이 없어지므로, OpenCode 카드의 권한은 그 사람의 평소 OpenCode 설정을 따른다.
- 토큰 A/B 측정(`--profile own` 대 `--profile project-o`/`--clean`, [token-benchmark.md](../token-benchmark.md), [token-ab-plan.md](../token-ab-plan.md))은 새 실행으로는 더 할 수 없다. 공유 컨텍스트 효과만 `--no-context` 유무로 비교할 수 있다.
- 깨끗한 프로필이 주던 테스트 격리(개인 하네스 없는 CLI)는 O가 더 이상 제공하지 않는다. 필요하면 각 CLI의 공식 방법으로 사람이 따로 준비한다.

## 되돌리기

- 이 변경을 `git revert`로 되돌린다. 프로필 홈(`%LOCALAPPDATA%/project_O-agents`)과 그 안의 로그인은 지우지 않았으므로 되돌린 뒤 그대로 다시 쓸 수 있다. Codex 샌드박스 점검 기록은 버전·설정이 바뀌었으면 다시 점검해야 한다.
- 되돌리는 사이에 만든 새 실행에는 `clean` 표식이 없으므로 `o tokens`에서 "기본 하네스" 쪽으로 묶인다.
