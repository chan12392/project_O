# 토큰 절감 A/B 측정 실행안

기준: 2026-11-26, `origin/test_2` HEAD `291222b`.
이 문서는 [GOALS.md](GOALS.md)의 중심 목표("깨끗한 에이전트 프로필 + 필요한 세션 공유 컨텍스트 주입")를 현재 구현된 `o` 명령만으로 공정하게 검증하기 위한 **실행안**이다. 실제 유료 모델 호출과 측정은 대표님이 성공 기준과 대상 계획을 확정한 뒤 진행한다.

## 1. 배경과 1차 실측(2026-11-09)에서 확인된 보완점

2026-11-09 1차 실측([token-benchmark.md](token-benchmark.md))은 다음 두 이유로 본 A/B 판정에 쓰지 못했다.

1. **세션 공유 컨텍스트 미주입**: 회차마다 새 복제본 경로(`r1-a`·`r1-b`·`r2-b`·`r2-a`)에 이전 기록이 없어 `context::prepare`가 0건을 반환했고(`run.context` 이벤트 없음), B 실행이 `clean+context`가 아니라 `clean` 묶음으로 분류돼 `o tokens --compare`에서 제외됐다(`crates/o-core/src/context/tokens.rs`).
2. **Codex 깨끗한 프로필 샌드박스 실패**: 당시 `project_O-agents\codex\home\.codex`에 Windows 샌드박스 설정이 없어 B의 Codex 카드가 수정·명령 실행을 못 했다. 이후 [ADR-0040](decisions/0040-codex-profile-sandbox-readiness.md)으로 `o agents setup codex` 점검과 `<에이전트 루트>/codex/tmp` 분리가 구현됐다.

또한 현재 코드(`origin/test_2`)에서 실험 설계 시 반드시 반영해야 할 구현 사실은 다음과 같다.

- `o dispatch`는 실행 전 작업 폴더의 Git 상태가 깨끗해야 하며 카드별 분리 worktree(`project_O-worktrees/<runId>/<n>`)를 만든다(`crates/o-core/src/run/workspaces.rs`). 원본 복제본은 수정되지 않는다.
- `context::prepare`는 `o.db`의 `context_fts`에서 **`plan.project` 경로가 일치하는** 기록만 검색해 최대 1,500자(항목당 600자, 상위 6건)를 주입하고 `run.context`를 남긴다(`crates/o-core/src/context/mod.rs`).
- 같은 `plan.project` 경로로 A와 B를 연달아 돌리면, 먼저 끝난 A의 `card.end` 결과가 `context_fts`에 색인되어 뒤이은 B에 유입(오염)된다. 반대로 경로를 분리하되 사전 컨텍스트를 넣지 않으면 B에 주입이 0건이 된다.
- `runner.rs`는 공유 컨텍스트 외에 `.oskills/index.json`·`<home>/harness/`(`crates/o-core/src/skills.rs`), Dreaming 반복 실패 조정(`crates/o-core/src/tuning.rs`), Wiki 태그 안내(`crates/o-core/src/dream.rs`)도 프롬프트에 넣을 수 있으므로 측정 대상 복제본에서 이를 통제해야 한다.
- `o tokens --json`은 [ADR-0044](decisions/0044-usage-accounting-and-model-selection.md) 정산(`card.usage.settled`)을 투영해 하위 에이전트 사용량까지 반영하며, `unreportedCards`·`incompleteCards`·`lead`·`cachePercent`를 함께 보고한다.

## 2. 비교 조건 정의

| 묶음 | 실행 명령 | `o tokens` 그룹 | 카드가 받는 컨텍스트 |
|---|---|---|---|
| **A (기준선)** | `o dispatch --profile own --no-context --mode normal <plan-a.json>` | `normal` (기본 하네스) | 이 PC의 평소 CLI 설정(전역 `AGENTS`·`USER`·`MEMORY`·훅·스킬·MCP) + 작업카드. 공유 컨텍스트 없음 |
| **B (실험군)** | `o dispatch --profile project-o --mode normal <plan-b.json>` | `clean+context` (깨끗한+세션 공유) | O의 깨끗한 프로필 + 작업카드 + `context_fts`에서 자동 주입된 관련 컨텍스트(≤ 1,500자) + 필요 시 `o context` 읽기 |
| **B0 (선택 통제군)** | `o dispatch --profile project-o --no-context --mode normal <plan-b0.json>` | `clean` (깨끗한 에이전트) | 깨끗한 프로필만 적용(공유 없음). 프로필 효과와 공유 컨텍스트 효과를 분리해 보고 싶을 때만 추가 |

- `o tokens --compare`는 `normal`(A)과 `clean+context`(B) 두 묶음만 대조한다. B0을 함께 돌린 경우 `o tokens --compare`에서는 "비교에서 뺀 기록"으로 표시되고, 전체 3~4개 묶음 수치는 `o tokens` 및 `o tokens --json`의 `groups`에서 확인한다.

## 3. 사전 준비와 통제 체크리스트

실제 측정 전 아래 명령으로 환경을 확인하고 결과를 측정 기록 폴더(예: `C:\o-bench\results\<날짜>\`)에 저장한다. **측정 구간 동안 같은 PC에서 다른 O 실행이나 총괄 대화를 돌리지 않는다.**

```powershell
# 1) O CLI·프로필·오염·상위 폴더 지시 점검 (홈 폴더 밖 테스트 경로에서 실행)
o agents status --clean --json
o agents doctor --json

# 2) Windows Codex 깨끗한 프로필 샌드박스 준비 확인
#    위 status --clean 결과에 profileNotReady가 있으면 측정 시작 전에 사람이 1회 실행(모델 호출 1회)
#    o agents setup codex --json

# 3) 예산·자동 전환·YOLO·과금 모드 확인 (측정 중 임의 변경 금지, 상태만 기록)
o budget --cached --json
o fallback --json
o yolo --json
o billing --json

# 4) 현재 실행 환경의 정확한 모델 ID 확인 (계획 JSON의 model을 빈 칸으로 두지 않음)
o agents models claude --json
o agents models codex --json
```

통제 조건:

1. **경로 위치**: 모든 테스트 복제본은 사용자 홈 폴더(`C:\Users\<사용자>`) 밖에 둔다(예: `C:\o-bench\p1-r1-a`, `C:\o-bench\p1-r1-b`, ...). `o agents doctor --json`의 `insideHome`이 `false`, `ancestorInstructions`가 빈 배열이어야 한다.
2. **셸 환경**: 2026-11-09에 확인된 `cmd.exe`의 `=ExitCode` 환경변수 오류를 피하기 위해 `pwsh` 또는 Git Bash에서 실행한다.
3. **자동 전환·예산·YOLO 고정**:
   - `o fallback`은 `enabled: false` 상태여야 한다(실행 중 프로바이더가 바뀌면 A/B 비교 무효).
   - `o dispatch`에 `--mode normal`을 명시해 YOLO 설정에 흔들리지 않게 한다.
   - `o budget`이 켜져 있는 상태에서 `Behind`/`FarBehind`로 `effort`가 자동 하향되면 문맥 절감과 섞인다. 실행 전 `o budget --cached`에서 여유(`Pace::Ok`) 또는 꺼짐(`Pace::Off`)을 확인하고, 실행 후 `o events <runId>`에 `card.budget` 이벤트가 0건인지 검증한다.
4. **외부 프롬프트 요인 통제**: 테스트 저장소에 `.oskills/`가 없도록 하고(의도적 테스트 제외), 새 복제본 경로에는 Dreaming 반복 실패(`o dream changes`)와 Wiki 문서가 비어 있음을 확인한다.
5. **컨텍스트 시딩 방식 (오염 방지 + `run.context` 보장)**:
   - 각 회차의 A·B는 **같은 시작 커밋을 체크아웃한 별도 복제본 경로**를 사용한다(예: 1회차 `p1-r1-a`·`p1-r1-b`, 2회차 `p1-r2-b`·`p1-r2-a`). 이렇게 해야 A의 `card.end`가 B의 `context_fts`에 섞이지 않고, 1회차 B의 결과가 2회차 B에 누적되지도 않는다.
   - 각 **B 복제본 경로**에만 측정 시작 전 동일한 사전 컨텍스트 메모 묶음(과제와 관련된 이전 결정·규약·주의사항 3~5건, 총 1,500~2,500자 분량 중 관련 조각이 1,500자 상한으로 선별되도록 구성)을 `o context add --project <B경로> "<메모>"`로 넣는다.
   - `o context "<카드 task 핵심어>" --project <B경로> --json`으로 매 B 복제본에서 동일한 검색 결과(`hits.length >= 1`)가 나오는지 실행 전에 검증한다.
   - **참고**: `o context add`는 `kind: "note"`(`files: ""`)를 생성해 추가 LLM 호출 0회로 모든 회차의 컨텍스트를 100% 동일하게 고정할 수 있다. 실제 `card.end`(`kind: "result"`, `files` 포함) 경로의 회귀까지 검증하려면 본 측정과 별개로 1회 사전 확인을 둔다.

## 4. 대상 계획 3개 제안

각 계획의 `project` 경로만 회차별 복제본 경로로 치환하고, `cards`(id·provider·role·task·model·effort·depends_on·resources)는 A와 B가 바이트 단위로 동일하게 고정한다. 아래 `model` 값은 예시 자리표시자이며, 실제 실행 전 `o agents models`로 확인한 최신 유효 ID로 고정한다.

### 계획 1: 소규모 버그 수정 + 단위 테스트 (2카드 병렬, Claude + Codex)

- **목적**: 하네스 고정비 비중이 큰 짧은 과제에서 깨끗한 프로필 + 공유 컨텍스트의 기본 효과를 확인하고, 2026-11-09 `invtrack` 실측과 직접 대조.
- **저장소 특성**: 홈 밖 소규모 Python 또는 TypeScript 패키지(150~300줄, 기존 테스트 8~10개 중 1개 실패).
- **사전 컨텍스트 시딩(B 전용, 3건)**: 패키지 코딩 규약(예: 정수/소수 반올림 규칙), 기존 오류 처리 방식, 테스트 실행·네이밍 규칙.
- **카드 구성** (`resources` 분리로 병렬 실행):
  - `fix` (`codex`, `effort: "low"`): 실패하는 기존 함수 버그 수정 + 회귀 테스트 1개 추가.
  - `feature` (`claude`, `effort: "low"`): 새 유틸리티 파일 1개 + 단위 테스트 3개 + README 절 추가.
- **검증 기준**: 각 카드 worktree의 변경을 기준 커밋에 합친 임시 폴더에서 자동 테스트(`pytest` 또는 `npm test`) 전량 통과, 과제 범위 외 파일 수정 없음.

### 계획 2: 중규모 다중 모듈 기능 추가 + 테스트 (2카드 순차 `depends_on`, Claude + Codex)

- **목적**: 짧은 과제 편향(20~65초)을 줄이고, 파일 탐색과 모듈 경계 이해가 필요한 중규모 과제(1,000~3,000줄, 파일 15~30개)에서 토큰과 품질을 검증.
- **저장소 특성**: 여러 모듈·설정 규약·에러 타입이 있는 중간 규모 Rust/TS/Python 저장소.
- **사전 컨텍스트 시딩(B 전용, 4건)**: 모듈 경계·금지 의존 방향, 공용 에러/반환 스키마, 기존 유사 기능의 구현 위치, 테스트 fixture 규칙.
- **카드 구성** (`depends_on`으로 2단계 인계 검증):
  - `core` (`claude`, `effort: "medium"`): 새 기능의 코어 모듈과 공용 인터페이스 구현.
  - `tests-cli` (`codex`, `effort: "medium"`, `depends_on: ["core"]`): 선행 구현을 연결하는 진입점과 통합 테스트 추가.
- **검증 기준**: 전체 테스트·타입 검사 통과, `o changes <runId> <cardId>` 기준 금지 경로/범위 외 수정 0건.

### 계획 3 (선택): 과거 결정 의존 회귀 수정 + `o context` 추가 조회 유도 (2카드, 동일·교차 프로바이더)

- **목적**: 단순 하네스 제거가 아니라 **세션 공유 컨텍스트 자체의 재탐색 절감과 정확도 유지**를 집중 검증.
- **저장소 특성**: 코드만 봐서는 의도가 바로 드러나지 않는 과거 설계 결정(예: 호환성 예외, 특정 입력 정규화 규칙, 거부해야 할 경계 조건)이 3~4개 존재하는 저장소.
- **사전 컨텍스트 시딩(B 전용, 5건)**: 핵심 결정 2건은 `card.task` 핵심어로 바로 주입(≤ 1,500자)되고, 세부 결정 3건은 카드가 `o context "<키워드>"`로 추가 조회할 수 있게 배치.
- **카드 구성**:
  - `audit-fix-a` (`claude`, `effort: "medium"`): 경계 조건 버그 2건 수정 및 테스트 추가.
  - `audit-fix-b` (`codex`, `effort: "medium"`): 호환성 회귀 1건 수정 및 테스트 추가.
- **검증 기준**: 숨은 설계 결정을 깨뜨리지 않고 사전 준비한 비공개 검증 테스트 전량 통과 + B 카드가 `o context`로 추가 조회했는지 `card.tool` 이벤트로 확인.

### 계획 JSON 템플릿 (`crates/o-core/src/run/plan.rs` 계약 기준)

```json
{
  "title": "AB-P1-R1-B",
  "project": "C:/o-bench/p1-r1-b",
  "cards": [
    {
      "id": "fix",
      "provider": "codex",
      "role": "버그 수정",
      "model": "<o agents models codex 확인값>",
      "effort": "low",
      "task": "<고정된 작업 지시문>",
      "resources": [
        { "kind": "project-path", "key": "src/core", "mode": "write" }
      ]
    },
    {
      "id": "feature",
      "provider": "claude",
      "role": "기능 추가",
      "model": "<o agents models claude 확인값>",
      "effort": "low",
      "task": "<고정된 작업 지시문>",
      "resources": [
        { "kind": "project-path", "key": "src/alerts", "mode": "write" }
      ]
    }
  ]
}
```

## 5. 정확한 실행 절차 (현재 구현된 `o` 명령만 사용)

각 계획마다 **1회차 A→B, 2회차 B→A** 순서로 교차 실행해 프롬프트 캐시·시간대 편향을 상쇄한다(3회차 진행 시 A→B 추가). 한 번에 하나의 실행만 돌리고 완료 뒤 다음 실행을 시작한다.

### 단계 1. 복제본과 기준 시각 기록

```powershell
$BenchSince = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
# 동일 시작 커밋에서 회차별 깨끗한 복제본 생성 (예: p1-r1-a, p1-r1-b, p1-r2-b, p1-r2-a)
# 각 복제본의 git rev-parse HEAD 와 git status --porcelain(비어 있음)을 기록
```

### 단계 2. B 복제본에만 사전 컨텍스트 시딩 및 검증

```powershell
o context add --project C:/o-bench/p1-r1-b "<고정 메모 1>"
o context add --project C:/o-bench/p1-r1-b "<고정 메모 2>"
o context add --project C:/o-bench/p1-r1-b "<고정 메모 3>"

# 각 카드의 task 핵심어로 실제 검색·주입 여부를 사전 확인
o context "<fix 카드 핵심어>" --project C:/o-bench/p1-r1-b --json
o context "<feature 카드 핵심어>" --project C:/o-bench/p1-r1-b --json
```

(2회차 B 복제본 `C:/o-bench/p1-r2-b`에도 동일한 메모를 같은 순서로 넣는다.)

### 단계 3. 정책 사전 검사 (`o check`)

```powershell
o check --profile own --no-context --mode normal --json C:/o-bench/plans/p1-r1-a.json
o check --profile project-o --mode normal --json C:/o-bench/plans/p1-r1-b.json
```

`ok: true`, 위반 0건, 예상치 못한 알림 없음을 확인한다.

### 단계 4. 1회차 A→B 실행 및 완료 대기

```powershell
# A 실행 (기본 하네스, 공유 컨텍스트 끔)
$RunA1 = (o dispatch --profile own --no-context --mode normal C:/o-bench/plans/p1-r1-a.json | ConvertFrom-Json).runId
o events $RunA1 --follow > "C:/o-bench/results/$RunA1.events.jsonl"
o status $RunA1
o changes $RunA1 fix > "C:/o-bench/results/$RunA1.fix.changes.json"
o changes $RunA1 feature > "C:/o-bench/results/$RunA1.feature.changes.json"

# B 실행 (깨끗한 프로필 + 공유 컨텍스트 켬)
$RunB1 = (o dispatch --profile project-o --mode normal C:/o-bench/plans/p1-r1-b.json | ConvertFrom-Json).runId
o events $RunB1 --follow > "C:/o-bench/results/$RunB1.events.jsonl"
o status $RunB1
o changes $RunB1 fix > "C:/o-bench/results/$RunB1.fix.changes.json"
o changes $RunB1 feature > "C:/o-bench/results/$RunB1.feature.changes.json"
```

2회차는 **B2 → A2** 순서로 같은 절차를 반복한다(`p1-r2-b` 먼저, 그다음 `p1-r2-a`).

### 단계 5. 결과 검증과 토큰 집계

1. 각 실행의 분리된 worktree(`o status <runId>`가 출력하는 `작업 폴더` 경로)에서 변경을 검토하고, 각 계획의 자동 테스트를 실행해 통과/실패와 범위 외 변경을 기록한다.
2. 각 `$Run.events.jsonl`에서 다음을 확인한다:
   - B 실행마다 `run.context` 이벤트가 존재하고 `cardIds`에 대상 카드가 포함됐는지.
   - `card.budget` 또는 `card.fallback` 이벤트가 발생하지 않았는지(발생 시 통제 이탈 회차로 분리 표시).
   - `card.end` 상태가 모두 `done`인지, `card.usage.settled`의 `complete`가 `true`인지.
3. 토큰 보고서를 수집하고 원본 이벤트와 대조한다:

```powershell
# A(기본 하네스) vs B(깨끗+세션 공유) 비교표
o tokens --compare --since $BenchSince

# 전체 모드별·실행별·카드별·총괄·누락 현황 (원본 저장)
o tokens --since $BenchSince --json > "C:/o-bench/results/tokens-report.json"

# 종료 시점 구독 창 기록
o budget --cached --json > "C:/o-bench/results/budget-after.json"
```

## 6. 기록할 항목

| 영역 | 필수 기록 항목 | 출처 |
|---|---|---|
| 실행 식별 | 계획 번호, 회차·순서(A→B/B→A), 묶음(A/B/B0), `runId`, `cardId`, 시작 커밋 SHA, 계획 JSON SHA-256, `o` 버전·커밋, CLI 버전, `provider`·`model`·`effort` | `o status`, `o agents status --clean --json`, 계획 파일 |
| 환경·통제 | `o agents doctor --json` 결과, `o budget --cached` 전/후, `o fallback`/`o yolo`/`o billing` 상태, 실행 간격(캐시 보온 여부), `card.budget`/`card.fallback` 발생 여부 | 사전/사후 명령 출력, `events.jsonl` |
| 컨텍스트 | B에 시딩한 메모 건수·글자 수, `run.context`의 `cards`·`chars`·`cardIds`, 카드 중 `o context` 도구 호출 횟수(`card.tool`), `card.guides` 유무 | `events.jsonl` |
| 토큰 | 카드별·프로바이더별 `input`(비캐시, 캐시 쓰기 포함), `cached`, `output`, `total`, 전체 입력(`input + cached`), `unreportedCards`, `incompleteCards`, `cachePercent`, 하위 에이전트 정산 여부 | `o tokens --json` 및 `events.jsonl` 대조 |
| 품질·재작업 | `card.end` 상태, 자동 테스트 통과/실패 건수, 범위 외 파일 수정 여부, 사람 수정 횟수·줄 수, 재시도 횟수 및 재시도 토큰 | worktree 테스트, `o changes`, 수동 점검 |
| 시간·부대 비용 | 카드별·실행별 완료 시간(초), 실패·차단된 시도, 총괄 턴 사용량(총괄이 개입한 경우), 한도·쿨다운 발생 여부 | `events.jsonl`, `o tokens --json`의 `lead` |

- **절감률 산식**: `1 - B / A` (또는 `(B - A) / A`). **비캐시 입력(`input`)**, **전체 입력(`input + cached`)**, **총 보고 토큰(`total`)** 세 지표를 각각 보고한다. A가 0이거나 `unreportedCards`·`incompleteCards`가 있는 표본은 절감률 확정 계산에서 제외하고 누락 사유를 적는다.

## 7. 예상 호출 수와 대략의 사용량

사전 시딩에 `o context add`(0회 호출)를 쓰고, `o agents setup codex`가 이미 통과 상태라고 가정한 추정치다.

| 규모안 | 구성 | 총 실행 수 | 총 카드 호출 수 | 예상 총 토큰(추정) | 비고 |
|---|---|---:|---:|---|---|
| **최소안** | 계획 1·2 × 2회차 (A→B, B→A) | 8실행 | **16카드** (Claude 8, Codex 8) | 약 250만~450만 토큰 | 소규모+중규모 최소 검증 |
| **표준안 (권장)** | 계획 1·2·3 × 2회차 (A→B, B→A) | 12실행 | **24카드** (Claude 12, Codex 12) | 약 400만~750만 토큰 | 컨텍스트 조회 효과까지 포함 |
| **분리 통제 추가** | 표준안 + 계획 2에 B0(`clean`, 2회) | 14실행 | **28카드** (Claude 14, Codex 14) | 약 480만~880만 토큰 | 프로필 효과와 공유 효과 분리 |
| **정밀안** | 계획 1·2·3 × 3회차 + B0 2회 | 20실행 | **40카드** (Claude 20, Codex 20) | 약 650만~1,250만 토큰 | 분산·캐시 편향 정밀 확인 |

- **추정 근거와 한계**: 2026-11-09 소규모 2카드 실측([token-benchmark.md](token-benchmark.md))에서 카드당 합계는 약 12만~20만 토큰(대부분 캐시 읽기, 새 입력은 1.5만~3.0만, 출력은 0.1만~0.25만)이었다. 중규모·결정 의존 과제는 탐색량이 늘어 카드당 약 20만~40만 토큰으로 추정했으나 **실측 전 추정치**다.
- **구독 한도 영향**: 2026-11-09 4카드 실행에서 Claude 주간 창은 +2%p 이내(진행 세션 포함), Codex는 1%p 미만 변동이었다. 다만 토큰 합계와 구독 차감률의 환산식은 공급자 비공개이므로, 표준안(24카드)을 한 번에 돌리지 말고 계획 1 → 계획 2 → 계획 3 순으로 구간별 `o budget --cached`를 확인하며 진행하는 것이 안전하다.
- `o agents setup codex` 재점검이 필요한 경우 Codex 모델 호출 1회가 추가된다.

## 8. 대표님이 정해야 할 성공 기준 (선택지와 권장값)

측정 실행 전에 아래 다섯 항목을 확정한다. 기준을 먼저 정해야 실측 후 사후 해석을 피할 수 있다.

| 결정 항목 | 선택지 A (보수적/최소) | 선택지 B (**권장**) | 선택지 C (엄격/정밀) |
|---|---|---|---|
| **1. 최소 절감률** (`1 - B/A`) | 새 입력 ≥ 15%, 총합 ≥ 10% | **새 입력 ≥ 25%, 총합 ≥ 15%** | 새 입력 ≥ 40%, 총합 ≥ 30% |
| **2. 허용 재작업·품질** | 테스트 통과율 동등, 경미한 수동 수정 1건 이내, 완료 시간 +30% 이내 | **테스트 통과율 동등(B ≥ A), 사람 수정·재시도 증가 0건, 범위 외 변경 0건, 완료 시간 +20% 이내** | 테스트 통과율 동등, 수정·재시도 0건, 완료 시간 B ≤ A(+10% 이내) |
| **3. 반복 횟수와 계획 수** | 계획 2개 × 2회차 (8실행 · 16카드) | **계획 3개 × 2회차 (12실행 · 24카드)** (계획 1→2→3 단계 실행) | 계획 3개 × 3회차 + B0 통제군 (20실행 · 40카드) |
| **4. 프로바이더별 판정** | 전체 카드 평균 단일 판정 | **Claude·Codex 각각 별도 판정** (한쪽 실패·역전 시 전체 성공으로 보지 않음) | 프로바이더별·계획별 모두 기준 충족 |
| **5. 컨텍스트 시딩 방식** | 사전 시드 실행 1회(`kind: result`, 추가 호출 발생) | **`o context add` 고정 메모 (0회 추가 호출, 회차 간 완전 동일 조건)** | `o context add` 본 측정 + 별도 1회 `result` 경로 연기 확인 |

권장값의 근거:

- **최소 절감률(새 입력 ≥ 25%, 총합 ≥ 15%)**: 2026-11-09 소규모 과제에서 Claude 깨끗한 프로필 단독이 새 입력 -37%, 총합 -31%를 기록했으나 과제가 짧아 고정비 비중이 컸다. 중규모 과제까지 포함하면 캐시 읽기 비중이 커져 총합 절감폭은 줄어드는 반면, 비캐시 새 입력 절감은 유지될 가능성이 높으므로 두 지표를 함께 기준에 둔다.
- **허용 재작업(수정·재시도 증가 0건)**: 토큰이 줄어도 프로젝트 규약을 놓쳐 테스트가 깨지거나 사람이 다시 고쳐야 하면 중심 목표 달성이 아니다.
- **프로바이더별 분리 판정**: 2026-11-09에서 Claude(-31%)와 Codex(실패로 +16%)를 합친 -8%가 의미 없는 숫자가 된 교훈을 반영했다.
- **불완전 표본 처리**: 어느 한 회차라도 `unreportedCards`·`incompleteCards`·`card.budget`·`card.fallback`이 발생하면 해당 회차는 무효로 기록하고, 원인을 해결한 뒤 그 쌍(A·B)을 다시 실행한다.
