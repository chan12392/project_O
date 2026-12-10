# 제품 목표와 현재 상태

> 2026-11-11 갱신: Antigravity의 창 없는 실행·예약 실행·자동 조회는 공급자 정책에 따라 보류 상태를 유지한다([ADR-0020](decisions/0020-antigravity-policy.md)). 다만 [ADR-0042 §3](decisions/0042-terminal-agents.md)에 따라 총괄은 사람이 직접 쓰는 터미널로, 작업 에이전트는 기본 켜짐으로 터미널 카드로 실행한다(2026-12-11, [ADR-0055](decisions/0055-antigravity-workers-on-by-default.md)).

> 2026-12-10 ADR-0052: project_O 프로필(`--profile`·`--clean`, `o agents doctor|login|setup`)을 없앴다. 모든 실행은 각 CLI의 평소 설정을 쓰며, 아래의 깨끗한 프로필·Codex 샌드박스 점검 서술은 그 이전 기록이다([ADR-0052](decisions/0052-remove-project-o-profile.md)).

기준: 2026-11-26, `origin/test_2` HEAD `291222b` (`Merge pull request #131 from chan12392/younchan-bundled-grafly`).
현재 상태는 이 기준의 코드와 문서를 직접 읽어 확인한 구현 현황이며, 실제 유료 계정·설치 앱의 전 구간 실사용 검증 완료를 뜻하지 않는다. 작성 중 `test_2`에 더해진 PR #135(`882a74d`)는 테스트 코드와 테스트 임시 폴더 정리라 아래 내용에 영향이 없다.

## 중심 목표: 토큰 사용 최적화

매번 다른 에이전트에게 일을 나누면 `AGENTS`·`USER`·`MEMORY`·개인 스킬·훅·MCP 등의 기본 컨텍스트가 다시 주입된다.
깨끗한 에이전트 프로필(`--profile project-o`, ADR-0052로 제거됨)과 프로젝트 세션 공유(`o context`, Dreaming Wiki·조정, 선택 스킬)를 결합해 각 작업에 필요한 컨텍스트만 읽히는 것이 중심 목표다.
여섯 기능은 이 목표를 지원한다. 시각화는 낭비·정체를 찾고, NextUP은 재탐색을 줄이며, 검토·예산·공유·분담은 같은 품질의 결과를 더 적은 토큰으로 얻도록 돕는다.

현재는 격리 프로필, FTS5 세션 공유 검색·주입, 선택 스킬·하네스·Wiki·반복 실패 조정, 하위 에이전트를 포함한 토큰 정산·비교 보고(`o tokens`)까지 구현돼 있다.
다만 2026-11-09 1차 실측([token-benchmark.md](token-benchmark.md))은 새 복제본이라 세션 공유 주입이 0건이었고, 당시 Codex 깨끗한 프로필의 Windows 샌드박스 문제(이후 [ADR-0040](decisions/0040-codex-profile-sandbox-readiness.md)으로 보완) 때문에 "깨끗한 프로필 + 세션 공유"의 통제 A/B 본 측정과 성공 기준 합의는 아직 남아 있다. 상세 실행안은 [token-ab-plan.md](token-ab-plan.md)에 정리했다.

## 공통 기반과 판단 기준

| 기반 | 현재 코드와 범위 |
|---|---|
| 계획·실행 | `crates/o-core/src/run/{plan,runner,workspaces,leases,input,followup,yolo}.rs`, `run/runner/{card,terminal_card}.rs`, `policy.rs`, `providers/`: 5개 프로바이더(Claude·Codex·Agy·OpenCode·Devin), 카드별 분리 작업 폴더·공용 빌드 캐시·자원 예약·죽은 실행기 정리([ADR-0039](decisions/0039-dead-runner-cleanup.md))·승인 입력 불변 전달([ADR-0049](decisions/0049-approved-execution-input.md)) |
| 기록·조회 | `crates/o-core/src/run/{store,index}.rs`, `usage/accounting.rs`, `context/mod.rs`, `dream.rs`: 실행별 `events.jsonl` 원본과 상태 폴더에 하나인 사용량 저널 `usage-journal.jsonl`, SQLite `o.db`(실행 색인·`context_fts`·`usage_snapshots`·`dream_index`) |
| 화면 상태 | `src/core/{snapshot,attention,events,lead,leadWork,limits,panes,plan,projects,usage}.ts` 순수 로직과 CLI 조회용 Rust `crates/o-core/src/run/snapshot.rs` |
| 앱 연결 | `app/src-tauri/src/commands/`는 `o-core`를 직접 호출, 개발 서버 `app/dev/liveRuns.ts`는 `o`를 호출(사람 전용 agy 설정·터미널 제어 제외), 화면은 `app/src/platform/backend/` 계약 사용 |
| 정책·가드 | `crates/o-guard/src/{rules,hook,scan}.rs`, `crates/o-core/src/policy.rs`, `sys/agent_job.rs`, `.github/workflows/{guard,branch-flow,merge-guard}.yml`과 5개 보호 브랜치 GitHub 규칙 집합([ADR-0031](decisions/0031-test1-approval-and-main-hotfix.md), [ADR-0038](decisions/0038-ci-release-gate-and-signing.md), [ADR-0043](decisions/0043-audit-2026-11-11-boundaries.md), [ADR-0046](decisions/0046-security-remediation.md)) |

- [ADR-0012](decisions/0012-remove-approval-waits.md)(2026-11-02)에 따라 기존 ADR의 별도 B 승인 대기는 해제됐다. 현재 공용 경계 결정은 `docs/decisions/`의 ADR-0001~0051에 기록돼 있다(0024·0048번 파일은 없고 0028번은 두 개다. 일부 초기 문서인 ADR-0002·0004·0005·0006은 헤더 표기가 `제안`으로 남아 있고, ADR-0018·0025·0026·0028 일부는 초안/부분 구현 상태다).
- 새 공용 경계 변경(기술 스택, 공용 데이터 모델, 프로바이더 연결, 라우팅 단위, 화면 최상위 구조, `rules.rs`·`LIMITS` 완화)은 [AGENTS.md](../AGENTS.md)의 ADR 규칙을 따른다.
- [DESIGN.md](DESIGN.md)는 초기 설계 초안이며 현재 구현의 증거로 쓰지 않는다. 모듈 지도는 [ARCHITECTURE.md](ARCHITECTURE.md)에 있다.

## 1. AI오피스

> 여러 LLM을 사용하거나 단일 LLM 사용자의 에이전트 및 서브에이전트 시각화.

현재 있는 것:

- **5개 프로바이더 연결**: `crates/o-core/src/run/plan.rs`, `crates/o-core/src/providers/{mod,claude,codex,opencode,devin,agy}.rs`에 Claude·Codex·OpenCode·Devin·Antigravity(동의 후 터미널 카드)가 등록돼 있으며 단일·복수 프로바이더 계획을 모두 실행할 수 있다.
- **사무실·대시보드·분할 화면 시각화**:
  - `app/src/features/office/Office.tsx`: 선택한 실행의 총괄(또는 세션 메인 대화)과 카드(또는 서브에이전트)를 캐릭터로 표시하고 상태에 따라 책상·복도·휴게 공간으로 배치한다. 7장 이상이면 요약 줄(`CardSummary`)로 접어 표시한다.
  - `app/src/features/work/{WorkDashboard,AgentPanes}.tsx`, `src/core/panes.ts`: 작업 흐름·활동·토큰 카드와 1·2·4칸 팀 분할 화면을 제공한다.
  - `app/src/features/chat/{CardTranscript,TeamChat}.tsx`: 카드 기록과 실행 내 팀 대화를 표시한다.
  - `app/src/features/sidebar/WorkspaceOptions.tsx`, `app/src/data/sidebarView.ts`: 프로젝트별 브랜치 묶음·정렬·예약 숨김·표시 개수 옵션을 제공한다([ADR-0045](decisions/0045-sidebar-view-and-card-count.md), [ADR-0047](decisions/0047-branch-grouped-workspaces.md)).
- **단일 Claude Code 세션·서브에이전트 읽기 전용 시각화**: `crates/o-core/src/sessions.rs`, `crates/o-cli/src/commands/{sessions,runs}.rs`(`o sessions`, `o runs --sessions`)가 Claude 설정 폴더(`CLAUDE_CONFIG_DIR`, 없으면 `~/.claude`)와 깨끗한 프로필의 `projects` 아래 메인 대화·`subagents/agent-*.jsonl`을 합성 실행(`session-<id>`)으로 변환한다. `Office.tsx`에서 메인 대화를 총괄 자리에, 각 서브에이전트를 캐릭터로 표시한다(링크·정션은 따라가지 않음).
- **코드·지식 그래프 3D 시각화**: `crates/o-core/src/graph/`, `crates/o-core/src/dream.rs`, `app/src/features/{graph,wiki,dreaming}/`에서 Grafly 기반 코드 그래프와 Dreaming 지식 그래프를 3D로 표시한다([ADR-0033](decisions/0033-graph-tab.md), [ADR-0041](decisions/0041-dreaming.md), [ADR-0051](decisions/0051-bundled-grafly.md)).
- **실시간 폴링**: `app/src/data/useLiveRuns.ts`가 최근 실행 50개(설정 시 Claude Code 세션 포함)를 보이는 동안 2초, 숨김 상태에서 15초 간격으로 읽는다. 데스크톱 앱은 실제 기록만 표시하며 데모로 전환하지 않는다.
- **카드 내 서브에이전트 안내와 사용량 집계**: Claude(`Agent 도구`)·Codex(`서브에이전트 도구`) 카드가 자체 서브에이전트를 쓸 수 있도록 안내하며([ADR-0037](decisions/0037-parallel-cards-and-subagents.md), `crates/o-core/src/providers/{claude,codex}.rs`), 하위 에이전트 토큰 사용량은 [ADR-0044](decisions/0044-usage-accounting-and-model-selection.md)로 정산한다(`crates/o-core/src/usage/{accounting,codex_tree}.rs`).

남은 것:

1. **O 카드 내부 서브에이전트 트리 시각화 부재**: `crates/o-core/src/run/events.rs`에는 여전히 `card.session`만 있고 O 카드와 그 내부 서브에이전트 간의 부모·자식 관계 이벤트가 없다. 사용량 정산은 가능하지만, O 실행 카드 안에서 뜬 서브에이전트를 사무실 캐릭터나 트리로 표시하지는 못한다.
2. **Claude Code 외 외부 CLI 세션 관측 부재**: `crates/o-core/src/sessions.rs`는 Claude Code transcript만 읽는다. Codex·OpenCode·Devin·Antigravity·Orca의 외부 세션은 사무실에 수집하지 않는다.
3. **세션 캐시 재작성 감지 한계(옛 O2)**: `crates/o-core/src/sessions.rs`의 `fold_file`은 `size >= entry.offset`과 `offset - 1` 위치의 `\n` 여부만 검사하므로, 같은 크기 이상으로 통째로 교체된 transcript를 이어 읽기로 오판할 수 있다.
4. **미확인 사항**: 실제 설치 앱에서 다수 프로바이더·서브에이전트 동시 실행 시의 사무실 UI 렌더링 성능과 레이아웃은 이 문서 갱신 작업에서 직접 실행 확인하지 않았다.

## 2. NextUP

> 여러 프로젝트를 관리하기에 진행하다 멈춘 작업, 다음에 하면 좋을 작업을 추천.

현재 있는 것:

- **전체 프로젝트 통합 NextUp과 규칙 기반 추천**: `src/core/attention.ts`의 `nextUp`, `nextUpByProject`, `recommend`와 `app/src/features/work/{AllNextUp,NextUp,WorkDashboard}.tsx`가 여러 프로젝트의 실행과 Claude Code 세션을 한 화면에서 비교해 보여 준다.
  - `nextUp`: 미응답 총괄 질문·승인 요청(취소된 메시지 제외, `--reply-to` 매칭), 완료 카드의 PR 링크, 24시간 내 완료 실행, 대기 카드, 실패·중지·한도·10분 이상 무응답(`SILENT_MS`) 카드를 분류한다.
  - `recommend`: 멈춘 작업(실패·무응답·한도·중지) → 미응답 질문 → 검토 대기 PR(같은 PR을 보고한 여러 카드는 하나로 묶음) → `IDLE_DAYS=3`일 이상 손대지 않은 미완료 프로젝트 순으로 한 줄 이유와 함께 최대 5건을 추천한다.
- **프로젝트 등록과 격리**: `crates/o-core/src/projects.rs`([ADR-0009](decisions/0009-project-registry.md)), `app/src/data/projects.ts`가 프로젝트 루트와 등록 폴더(`projects.json`) 기준으로 실행·세션·총괄 대화를 묶는다. 읽기 전용 Claude Code 세션 티켓에는 O 명령을 내지 않는다(`src/core/attention.ts`의 `needsAction`·`ticketCommand`).
- **티켓 조작과 후속 지시 경로**: 티켓에서 기록·대화 열기, PR 외부 링크, 답할 티켓의 답장 명령(`o msg send ... --reply-to`)·무응답 티켓의 중지 명령(`o stop`) 복사, 처리 표시를 지원한다. 기존 카드 세션·작업 폴더를 이어가는 후속 지시는 `o followup <runId> <cardId>`(`crates/o-cli/src/commands/followup.rs`, `crates/o-core/src/run/followup.rs`, [ADR-0022](decisions/0022-agent-session-continuations.md))와, "기록 열기"로 들어간 카드 기록 화면의 입력창(`app/src/features/chat/CardTranscript.tsx`; Antigravity 터미널 카드와 외부 세션은 제외)으로 보낼 수 있다.

남은 것:

1. **최근 50개 실행 밖의 오래 멈춘 작업 누락 가능성**: `app/src/data/useLiveRuns.ts`의 `RUN_LIMIT = 50`과 `o runs` 기본 `--limit 50`(`crates/o-cli/src/commands/runs.rs`) 범위 안에서만 NextUp과 추천을 계산한다.
2. **NextUp 티켓에서 바로 재개하는 경로 없음**: `AllNextUp.tsx`·`NextUp.tsx`에는 기록·프로젝트 열기, PR 링크, 명령 복사, 처리 표시만 있다. 후속 지시는 카드 기록 화면으로 한 번 더 들어가 직접 써야 하며, 티켓에서 재시도 카드를 실행하거나 목표 5의 `o context` 검색 결과로 최소 재개 자료를 묶어 주는 경로는 없다.
3. **의미·의존성·예산 기반 후속 작업 추천 부재**: 현재 `recommend`는 상태와 경과 시간 기반의 순수 규칙 추천이며, 작업 의미·예산 여유·이슈 우선순위를 판단해 새 후속 작업을 제안하지 않는다.
4. **로컬 처리 표시 한계**: `app/src/features/work/NextUp.tsx`의 `useHandled`는 브라우저 저장소(`project-o-handled`)에 최대 500개(`HANDLED_MAX`)만 보관하며 `o.db`나 실행 상태를 바꾸지 않는다.

## 3. AI와 인간의 공동 작업

> AI와 인간이 한 프로젝트에서 같이 작업 (에이전트 PR을 인간이 검토, 인간 PR을 에이전트가 검토).

현재 있는 것:

- **`o review` 교차 검토 CLI와 앱 UI**([ADR-0006](decisions/0006-pr-cross-review.md)): `crates/o-core/src/review.rs`, `crates/o-cli/src/commands/review.rs`, `app/src/features/work/ReviewRequest.tsx`가 구현·통합됐다.
  - 공식 `gh pr view`/`gh pr diff`로 PR을 읽고, O 실행 기록(최근 300개)과 PR 본문 표식으로 작성 주체(에이전트/사람)를 판별해 검토자를 고른 뒤(`choose_provider`: Claude 작성 → Codex, 그 외 → Claude, `--provider`로 지정 가능) 파일 수정·승인·병합을 하지 말라고 지시한 1장 검토 카드를 실행한다.
  - 읽기 전후 `headRefOid` 일치와 로컬 작업 트리 청결 여부(`local_tree`)를 확인하고, 정책 위반 줄은 생략(`redact`)하며, 프롬프트 전체를 `LIMITS.max_task_chars`(20,000자) 안에 맞춘다. 검토 카드에는 공유 컨텍스트를 주입하지 않는다.
  - 검토문은 카드가 쓸 수 없는 `<home>/reviews/<runId>.md`에 저장하고, `--post` 시 게시 직전 head 변경이 없을 때만 `gh pr comment`로 댓글을 남긴다(승인·병합 불가, `review.posted` 기록).
  - 앱에서 카드 기록의 PR 옆 "에이전트 검토 요청" 버튼(`CardTranscript.tsx`)과 프로젝트 작업 대시보드의 "사람이 올린 PR 검토 맡기기" 입력 폼(`WorkDashboard.tsx`)을 제공한다.
- **팀 대화·질문·승인 경계**: `crates/o-core/src/run/{team,team_command,msg_relay}.rs`, `o msg`가 질문(`--question`), 사람 전용 승인 요청(`--approval`), 확인(`ack`), 대기(`wait`), 취소(`cancel`)와 Codex 카드 우편함 중계를 지원한다([ADR-0026](decisions/0026-durable-team-messages.md), [ADR-0028](decisions/0028-team-question-references.md), [ADR-0043](decisions/0043-audit-2026-11-11-boundaries.md)).
- **GitHub 이슈·로컬 발견 연결**: `crates/o-core/src/issues.rs`, `crates/o-cli/src/commands/issues.rs`, `app/src/features/work/IssuesPanel.tsx`에서 `o issues search|record|list|classify|resolve|reopen`으로 GitHub 이슈를 조회하고 로컬 `issues.db`에 발견을 추적한다([ADR-0027](decisions/0027-issue-findings.md), GitHub 쓰기 없음).
- **브랜치·병합 보호 체계**: 에이전트 훅(`crates/o-guard/src/hook.rs`), git 훅(`.githooks/`, `crates/o-guard/src/scan.rs`), CI(`.github/workflows/{guard,branch-flow,merge-guard}.yml`)와 5개 보호 브랜치(`test_2`, `test_1_hotfix`, `test_1`, `main_hotfix`, `main`)의 GitHub 규칙 집합이 적용돼 있다([ADR-0012](decisions/0012-remove-approval-waits.md), [ADR-0021](decisions/0021-test1-hotfix-branch.md), [ADR-0031](decisions/0031-test1-approval-and-main-hotfix.md), [ADR-0038](decisions/0038-ci-release-gate-and-signing.md), [ADR-0046](decisions/0046-security-remediation.md)). PR 교차 검토는 선택 사항이다([ADR-0012](decisions/0012-remove-approval-waits.md)). 2026-11-26에 GitHub API로 조회한 규칙 집합 4개(5개 브랜치)는 모두 활성이고, 필수 검사는 `policy`·`check`다. `windows`는 필수 검사에 들어 있지 않다.

남은 것:

1. **PR 실시간 상태의 NextUp 동기화 부재**: `src/core/attention.ts`의 `prOf`는 여전히 카드 로그·결과에서 PR URL을 탐지할 뿐, GitHub의 실제 열림·병합·닫힘·리뷰 상태를 조회해 반영하지 않는다. 이미 병합되거나 닫힌 PR도 로컬에서 처리 표시하지 않으면 검토 티켓으로 남는다.
2. **새 커밋·인간 검토 완료 추적 미연동**: `o review --post`가 게시 직전 head 변경을 막기는 하지만, 에이전트 PR에 새 커밋이 올라온 뒤 이전 검토와 구분해 재검토를 띄우거나 사람의 검토 완료 상태를 NextUp에 자동 반영하는 경로는 없다.
3. **필수 검사 `check` 미실행**: `branch-flow.yml`의 마지막 실행은 2026-11-11이고, PR #136에도 `check`가 붙지 않아 병합 상태가 BLOCKED다. 기본 브랜치 `main`의 파일은 `pull_request`, `test_2`의 파일은 `pull_request_target`만 선언한다. 원인 설명과 조치안은 작성 시점에 열려 있는 PR #137에 있다(병합 전).
4. **미확인 사항**: 실제 GitHub PR에 대한 `o review --post` 실행과 댓글 게시는 이 문서 갱신 작업에서 실행 확인하지 않았다.

## 4. 사용량 최적화

> 하루 사용 예산을 주간의 12~14%로, 남은 시간을 계산해 effort 자동 조절.

현재 있는 것:

- **하루 사용 예산과 effort 자동 조절**([ADR-0004](decisions/0004-daily-usage-budget.md), [ADR-0013](decisions/0013-profile-and-budget-switches.md)): `crates/o-core/src/usage/budget.rs`, `crates/o-cli/src/commands/budget.rs`, `crates/o-core/src/policy.rs`(`daily-budget`), `crates/o-core/src/run/runner.rs`, `app/src/features/usage/UsagePanel.tsx`("오늘" 고리)가 구현·통합됐다.
  - 로컬 하루(자정~자정, 주간 초기화가 먼저 오면 그 시각까지) 동안 주간 한도의 12·13(기본)·14%를 하루 예산으로 배분한다(`o budget --percent 12|13|14`, 기본 켜짐, `--on|--off`).
  - 남은 예산 비율(`remaining_share`)과 남은 시간 비율(`time_share`)을 비교해 속도가 빠르면 `Behind`(1단계 낮춤), 매우 빠르면 `FarBehind`(2단계 낮춤, 최저 `low`, 상향 없음)으로 카드 시작 직전 effort를 조정하고 `card.budget` 이벤트를 남긴다. 예산 초과(`Over`) 시 새 카드를 `daily-budget`으로 거부한다.
  - `o.db`의 `usage_snapshots`에 스냅샷을 쌓고, 자정 전 기록 부재와 당일 주간 초기화 전환도 처리한다(`budget::group_spend`).
- **구독 창 조회·수집 범위**: `crates/o-core/src/usage/probe.rs`와 `crates/o-core/src/providers/`에서 Codex는 `usage_windows`로 조회(실행 프로필 로그인 기준, 10분 초과 시 `refresh_if_stale`)하고, Claude는 실행 스트림 `quota` 이벤트로 수집한다. Antigravity 자동 조회는 보류돼 `agy::Agy::usage_windows`가 `Err(AGY_UNAVAILABLE)`를 반환하며 `daily_budget()`은 `false`다([ADR-0020](decisions/0020-antigravity-policy.md)). OpenCode·Devin도 `daily_budget() == false`("예산 적용 안 됨")다.
- **동시 실행 상한·카드 수 정책·과금 보호**: `crates/o-core/src/policy.rs`의 `LIMITS`는 계획당 8장, 전체 동시 6개, Claude·Codex 각 3개, Agy·OpenCode·Devin 각 2개이며 날짜별 카드 수 상한은 없다([ADR-0045](decisions/0045-sidebar-view-and-card-count.md)). RAM 상태 확인 `o ram`(`crates/o-cli/src/commands/ram.rs`)과 API 과금 모드 `o billing --warn|--subscription`(`crates/o-core/src/agents/billing.rs`, [ADR-0035](decisions/0035-api-key-env-pass-through.md))이 있다.
- **하위 에이전트 사용량 정산과 구독 한도 자동 전환**([ADR-0044](decisions/0044-usage-accounting-and-model-selection.md)):
  - `crates/o-core/src/usage/{accounting,codex_tree,reconcile}.rs`, `o tokens reconcile`로 Claude `modelUsage` 전체 트리와 Codex `CODEX_HOME` 자식 세션 사용량을 정산 이벤트(`card.usage.settled`, `lead.usage.settled`)로 기록·보정한다.
  - `crates/o-core/src/usage/fallback.rs`, `o fallback`(기본 OFF): 확인된 구독 한도(`subscription_limits`)에 한해 사용자가 지정한 타 프로바이더·모델로 작업당 최대 1회 전환하고 `card.fallback`/`lead.fallback`을 기록한다(예산 초과·일반 429·프로필 오류는 전환하지 않음).

남은 것:

1. **오래 대기한 카드의 사용량 재조회 부재(옛 B3)**: `crates/o-core/src/run/runner.rs`는 `run_detached` 진입 시 1회 `budget::refresh_if_stale`를 실행하고, 이후 슬롯·선행 작업을 기다린 카드가 시작할 때는 `budget::assess_now`(저장 스냅샷 조회)만 호출해 대기 중 변한 Codex 사용량을 다시 조회하지 않는다.
2. **프로바이더별 관측 공백**: Claude는 별도 무비용 조회(`usage_windows`)가 없어 실행 스트림에서 `quota`를 받기 전에는 주간 기록이 `Unknown`으로 남는다. OpenCode·Devin·Antigravity에는 하루 예산이 적용되지 않는다.
3. **하위 집계 완전성 및 실계정 검증 한계**: `crates/o-core/src/usage/accounting.rs`는 Codex rollout 형식이 전체 자손 목록의 완전성을 증명하지 못하므로 정상 수집 시에도 `complete: false`로 정산한다. 이 때문에 `crates/o-core/src/context/tokens.rs`에서 Codex 카드는 `incompleteCards`에 포함돼 `groups`·`o tokens --compare` 평균에서 제외된다(개별 실행의 `runs[].cards[]`와 `events.jsonl`에는 남음). 또한 Claude 초기화 모델 조회·실제 구독 한도 전환은 fixture 회귀 검사만 마쳤으며 실계정 조합 검증은 남아 있다([2026-11-12-usage-accounting.md](reports/2026-11-12-usage-accounting.md)).
4. **예산 소진 예측·난이도 기반 조정 부재**: 현재 속도로 언제 한도에 닿는지 사전 예측하거나, 작업 난이도에 따라 effort를 차등 배분·상향하는 기능은 없다.

## 5. 세션 공유

> 세션 컨텍스트를 따로 관리해 모든 에이전트가 프로젝트 전체 세션에서 필요한 부분만 읽고 빠르게 작업.

현재 있는 것:

- **FTS5 프로젝트 컨텍스트 검색과 카드 자동 주입**([ADR-0005](decisions/0005-shared-session-context.md)): `crates/o-core/src/context/mod.rs`, `crates/o-cli/src/commands/context.rs`가 구현·통합됐다.
  - `o.db`의 `context_fts`(FTS5 `unicode61`, 한국어 조사 제거 접두 일치 + bm25)에 완료 카드 결과(`result`), 팀 대화(`message`), 수동 메모(`o context add`, `note`)를 색인한다.
  - 실행 시작 시 `context::prepare`가 `card.task`로 같은 프로젝트 상위 6건을 검색해 비신뢰 참고 자료 구획(`<<<O_CONTEXT_BEGIN>>>`~`<<<O_CONTEXT_END>>>`, 전체 1,500자·항목당 600자 상한)으로 주입하고 `run.context`를 남긴다(`--no-context`로 끌 수 있음).
  - Claude·Codex·OpenCode 카드는 실행 중 `o context "<질문>"`(읽기 전용, 자기 실행 프로젝트로 강제 고정), `--result`(선행 카드 결과 검증 분할 읽기), `--lead-result`(긴 총괄 답변 원문 읽기)을 쓸 수 있다.
  - 옛 한계 **C2는 해소됨**: `context_seen`이 `events`·`bytes`·`prefix_hash`를 함께 보관하고 `still_starts_with`로 재작성을 감지해 처음부터 다시 색인한다(`crates/o-core/src/context/mod.rs`).
- **(ADR-0052로 제거됨) 깨끗한 에이전트 프로필과 Codex 샌드박스 준비 검증**([ADR-0013](decisions/0013-profile-and-budget-switches.md), [ADR-0040](decisions/0040-codex-profile-sandbox-readiness.md), [ADR-0046](decisions/0046-security-remediation.md)): `crates/o-core/src/agents/clean.rs`, `crates/o-core/src/providers/codex_sandbox.rs`, `o agents doctor|status|setup codex`. 기본 실행이 `--profile project-o`이며, Windows Codex는 `sandbox-check.json`(버전·config 해시 일치) 통과 전까지 `profile-not-ready`로 차단하고 별도 `<에이전트 루트>/codex/tmp`를 사용한다.
- **선택적 스킬·하네스·Dreaming Wiki·반복 실패 조정**([ADR-0041](decisions/0041-dreaming.md)):
  - `crates/o-core/src/skills.rs`: `.oskills/index.json`과 `<home>/harness/`에서 태스크 키워드·`$이름`으로 최대 5건을 선택해 주입(`card.guides`).
  - `crates/o-core/src/dream.rs`, `o dream`, `o context --wiki [태그]`·`--wiki-read <문서>`: 외부 자료·작업 성공/실패·도구 오류·배운 것(`o msg send --to wiki`)을 태그 색인(`dream_index`)해 카드가 필요한 문서만 한 번에 하나씩 열람한다.
  - `crates/o-core/src/tuning.rs`: 최근 30일 반복 실패를 프로젝트 카드 프롬프트에 자동 추가하고 `o dream changes|revert|restore`로 되돌릴 수 있다.
- **토큰 보고·비교**: `crates/o-core/src/context/tokens.rs`, `crates/o-cli/src/commands/tokens.rs`(`o tokens [--project] [--since] [--compare] [--json]`, `o tokens reconcile`)가 모드별(4개 조합) 카드당 평균, 실행·카드·프로바이더별 합계, 총괄 부대 비용, 미보고·불완전 카드 수, 입력 캐시 비율을 보고한다. 앱의 `app/src/features/usage/TokenCard.tsx`는 그중 방식별 카드당 평균, 완전하게 보고된 합계·캐시 비율, 미보고·일부 누락 수, 총괄 현황을 표시한다.

남은 것:

1. **깨끗한 프로필 + 세션 공유의 통제 A/B 본 측정 미완료**(ADR-0052 이후 프로필 축은 새로 잴 수 없고 세션 공유 `--no-context` 축만 남음): 2026-11-09 실측([token-benchmark.md](token-benchmark.md))은 새 복제본(주입 0건)이라 깨끗한 프로필 단독만 측정됐고 Codex B도 당시 샌드박스 미설정으로 작업을 못 했다. 실제 컨텍스트 주입이 켜진 본 A/B 측정과 성공 기준 확정이 남아 있다([token-ab-plan.md](token-ab-plan.md)).
2. **앱·`o runs`의 FTS 비동기화(옛 C3 유지)**: `crates/o-core/src/run/store.rs`의 `read_runs`는 `index::ingest`만 호출하고 `context::sync`를 호출하지 않는다. 방금 끝난 카드 결과는 다음 실행의 `context::prepare`나 카드 밖 `o context` 호출 때 검색에 반영된다.
3. **키워드 검색 한계**: FTS5 조사 제거 접두 검색 기반이며 의미 검색·자동 요약·오래된 결정의 만료/충돌 정리는 없다.
4. **프로바이더 격리·검색 제약**: Antigravity·Devin 카드는 `searches_context() == false`라 실행 중 `o context`를 호출하지 못한다. ADR-0052 이후에는 모든 프로바이더가 평소 설정으로 실행되므로 사용자 하네스(훅·스킬·MCP·전역 지시)가 카드에 그대로 적용된다.

## 6. 하네스

> 총괄 에이전트 설정, 총괄이 각 에이전트에게 임무 분담(O CLI가 자동 분배), 서브에이전트와 다르게 동작.

현재 있는 것:

- **프로젝트 총괄 채팅·다중 탭·전체 총괄**([ADR-0008](decisions/0008-lead-chat.md), [ADR-0018](decisions/0018-lead-work-graph.md), [ADR-0032](decisions/0032-overall-lead.md), [ADR-0034](decisions/0034-lead-tabs.md), [ADR-0036](decisions/0036-overall-design-and-review.md)): `crates/o-core/src/lead/`, `crates/o-cli/src/commands/lead.rs`, `app/src/features/chat/{LeadThread,LeadTabs,LeadApprovalCard,LeadWork,Composer}.tsx`.
  - 프로젝트당 최대 4개 총괄 탭(`leads/open.json`) 중 직접 수정 담당(`writer`)은 1개, 나머지는 읽기 전용이다.
  - 일반 모드에서는 읽기·검색만 바로 실행하고 쓰기·명령·웹 요청은 가드 선검사 후 건별 승인 카드(`lead/approvals.rs`, `o _lead-approve`, Codex `app-server` `on-request`, 10분 제한, `o lead decide`)로 사람에게 묻는다. 도구 진행 단계는 `lead/steps.rs`·`LeadWork.tsx`에 표시된다.
  - 전체 총괄(`lead/overall.rs`, `--overall`)은 프로젝트 루트에서 전체 현황을 보고 설계(`o-design`)·요청 전달 제안(`o-forward`, 사람의 `o lead forward`로만 전달)·프로젝트 계획 검토(`o-review`, 승인 시 실행·보완 최대 2회)를 수행한다.
- **카드 질문 자동 전달·복구·후속 지시**([ADR-0022](decisions/0022-agent-session-continuations.md), [ADR-0028](decisions/0028-lead-and-card-questions.md), [ADR-0029](decisions/0029-card-lead-wakeup.md)): `crates/o-core/src/run/runner.rs`(`monitor_lead`), `crates/o-core/src/lead/{worker_reply,recovery}.rs`, `o _lead-watch`, `o lead wake|retry`가 카드의 질문(`--question`)을 분배한 열린 총괄 탭에 전달하고 답을 돌려준다(승인 요청 `--approval`은 사람 결정 대기). `o followup`·`o-followup`으로 분배한 카드의 세션과 작업 폴더를 이어 후속 지시를 보낼 수 있다.
- **병렬 실행·격리·안정성·예약·YOLO**:
  - `o dispatch`와 `o lead dispatch`가 카드별 분리 작업 폴더(`crates/o-core/src/run/workspaces.rs`, Git worktree·`depends_on` 코드 인계·공용 `CARGO_TARGET_DIR` 캐시·종료 후 빌드 산출물 정리, [ADR-0025](decisions/0025-parallel-handoff.md), [ADR-0047](decisions/0047-branch-grouped-workspaces.md)), 자원 예약(`run/leases.rs`), 죽은 실행기 자동 정리·Windows Job Object(`run/job_watch.rs`, `o resources`, [ADR-0039](decisions/0039-dead-runner-cleanup.md)), 승인 입력 불변 전달(`run/input.rs`, [ADR-0049](decisions/0049-approved-execution-input.md))을 수행한다.
  - YOLO 모드와 자동 실행 한도(`run/yolo.rs`, `o yolo`, [ADR-0014](decisions/0014-yolo-mode.md)), Windows 예약 실행(`crates/o-core/src/schedule.rs`, `o schedule`, [ADR-0019](decisions/0019-navigation-images-schedules.md)), 공식 CLI 설치·로그인·모델 목록(`crates/o-core/src/agents/`, `providers/models.rs`)이 연결돼 있다.
- **터미널 에이전트**([ADR-0042](decisions/0042-terminal-agents.md)): `crates/o-core/src/term/mod.rs`, `o term`, `o agy`, `app/src/features/terminal/`이 Antigravity 총괄 터미널(계획 파일 감시)과 동의 후 터미널 카드 실행을 제공한다.

남은 것:

1. **총괄 답변 본문 스트리밍 부재**: 도구 진행 단계(`lead.step`, `LeadWork.tsx`)는 중간에 표시되지만, `crates/o-core/src/lead/event.rs`의 답변 이벤트는 완료된 `lead.reply`뿐이라 답변 텍스트 자체의 실시간 스트리밍 표시는 없다.
2. **실패 카드 재시도 계획 제안 없음**: 수동 후속 지시(`o followup`)와 구독 한도 시 1회 자동 전환(`o fallback`)은 있으나, 일반 실패 카드에 대해 총괄이 재시도 계획을 자동 제안하고 원클릭으로 다시 맡기는 흐름은 코드에서 찾지 못했다(`o lead retry`는 카드 재실행이 아니라 상태 불명 메시지의 복구다).
3. **터미널 총괄 vs 앱 총괄 비교 미실행**: 같은 요청을 터미널 총괄(`skills/o/SKILL.md`)과 앱 총괄(`o lead`)에 맡겼을 때의 계획 품질과 토큰 비용 비교는 아직 수행하지 않았다.
4. **프로바이더·OS 경계 한계**: OpenCode·Devin은 총괄을 지원하지 않으며([ADR-0015](decisions/0015-opencode.md), [ADR-0016](decisions/0016-devin.md)), 비-Windows 환경의 자손 종료 증명·실제 공급자 검증과 OS 수준 완전 에이전트 격리는 부분 구현·미검증 상태다([ADR-0025](decisions/0025-parallel-handoff.md), [ADR-0030](decisions/0030-macos-owned-worker-observation.md), [ADR-0046](decisions/0046-security-remediation.md), [ADR-0049](decisions/0049-approved-execution-input.md)).

## 이전 통합 한계(2026-11-02)의 현재 상태

2026-11-02 기준 문서에 있던 네 병렬 브랜치(`<개인>-budget`, `-context`, `-office-nextup`, `-pr-review`)는 모두 `test_2`에 통합됐고, 당시 기록된 남은 한계의 현재 상태는 다음과 같다.

| 항목 | 2026-11-02 기록 | 2026-11-26 현재 (`origin/test_2`) | 근거 경로 |
|---|---|---|---|
| 컨텍스트 C2 | FTS 진행을 이벤트 개수로만 판단해 재작성 실행의 옛 결과가 남음 | **해소됨** — `context_seen`이 `bytes`·`prefix_hash`를 기록하고 `still_starts_with`로 재작성 시 처음부터 재색인 | `crates/o-core/src/context/mod.rs` |
| 컨텍스트 C3 | 앱·`o runs`의 색인 갱신이 FTS까지 동기화하지 않음 | **남음** — `store::read_runs`는 `index::ingest`만 호출 | `crates/o-core/src/run/store.rs` |
| 세션 O2 | 같은 크기 이상으로 통째로 바뀐 transcript를 이어 읽기로 오판 가능 | **남음** — `fold_file`이 `size >= offset`과 `offset - 1`의 `\n`만 확인 | `crates/o-core/src/sessions.rs` |
| 예산 B3 | 슬롯 대기 뒤 시작하는 카드가 사용량을 재조회하지 않음 | **남음** — `run_detached` 시작 시 1회 `refresh_if_stale`, 카드 루프는 저장 스냅샷(`assess_now`)만 확인 | `crates/o-core/src/run/runner.rs`, `usage/budget.rs` |
| 토큰 비교 | `o tokens --compare`는 기술 통계이며 통제 실험이 아님 | **유지(설계상)** — 통제 A/B 실행 절차와 성공 기준안을 별도 문서로 분리 | `crates/o-core/src/context/tokens.rs`, [token-ab-plan.md](token-ab-plan.md) |

## 토큰 최적화 측정 계약 요약

- `o tokens`는 실행·총괄 기록의 `card.usage`·`card.usage.settled`·`lead.usage`·`lead.usage.settled` 이벤트(`o.db`에 색인한 것)를 정산 투영(`crates/o-core/src/usage/accounting.rs`)해 `input`(캐시 생성 포함 비캐시 입력), `cached`(캐시 읽기), `output`을 집계한다(`crates/o-core/src/context/tokens.rs`). `usage-journal.jsonl`은 정산을 이벤트 전달 전에 보존하는 원본이며, 전달이 끊긴 기록은 `o tokens reconcile`로 복구한다([ADR-0044](decisions/0044-usage-accounting-and-model-selection.md)).
- 미보고 카드(`unreportedCards`)와 불완전·불명 카드(`incompleteCards`)는 0으로 간주하지 않고 평균과 요약 합계에서 제외해 별도 표시한다. 현재 Codex 카드는 `accounting.rs`의 자손 완전성 제약으로 항상 `complete: false`가 되어 `o tokens --compare` 평균에서 제외되므로, 확정 비교와 탐색적 부분 집계를 구분해 다룬다.
- `o tokens --compare`는 `normal`(기본 하네스·공유 없음)과 `clean+context`(깨끗한 프로필·실제 컨텍스트 주입 발생) 두 묶음의 기술 통계다. 절감 효과 판정을 위한 통제 절차, 대상 계획 제안, 예상 사용량, 대표님이 정해야 할 성공 기준 선택지는 [token-ab-plan.md](token-ab-plan.md)를 따른다.

## 다음 우선순위

1. [token-ab-plan.md](token-ab-plan.md)의 성공 기준(최소 절감률·허용 재작업·반복 횟수)을 대표님이 확정한 뒤, 깨끗한 프로필 + 실제 세션 공유 컨텍스트 주입의 통제 A/B 본 측정을 실행하고 결과를 [token-benchmark.md](token-benchmark.md)에 기록한다.
2. 남아 있는 코어 경계 한계(컨텍스트 C3, 세션 O2, 예산 B3, Codex 하위 집계·실계정 전환 검증)를 우선순위에 따라 정리한다.
3. 사용자 흐름 연결을 보강한다: NextUp에서 50개 밖 오래 멈춘 작업 조회와 재개(`o followup`·`o context`) 연결, PR 실시간 상태 동기화, 실패 카드 재시도 계획 제안.
4. O 카드 내부 서브에이전트의 부모·자식 이벤트 계약과 사무실 트리 시각화를 설계·연결한다.

---

이 문서 갱신은 `origin/test_2`(`291222b`) 코드와 `docs/decisions/`·`docs/reports/`·`docs/ARCHITECTURE.md`·`docs/token-benchmark.md` 대조에 근거한다. 실제 유료 CLI 호출, A/B 측정, 설치 앱 UI 실행은 이 문서 작업에서 수행하지 않았다.
