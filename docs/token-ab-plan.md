# 토큰 절감 A/B 측정 실행안

> 2026-12-10 ADR-0052: project_O 프로필(`--profile`·`--clean`, `o agents doctor|login|setup`)을 없앴다. 이 실행안의 프로필 축(`--profile own`/`project-o`)과 `o agents setup codex` 점검은 더 이상 실행할 수 없다. 남은 비교 축은 세션 공유 주입(`--no-context` 유무)이다([ADR-0052](decisions/0052-remove-project-o-profile.md)).

기준: 2026-11-26, `origin/test_2` HEAD `291222b`.
이 문서는 [GOALS.md](GOALS.md)의 중심 목표("깨끗한 에이전트 프로필 + 필요한 세션 공유 컨텍스트 주입")를 현재 구현된 `o` 명령만으로 공정하게 검증하기 위한 **실행안**이다. 실제 유료 모델 호출과 측정은 대표님이 성공 기준과 대상 계획을 확정한 뒤 진행한다.

## 1. 배경과 1차 실측(2026-11-09)에서 확인된 보완점

2026-11-09 1차 실측([token-benchmark.md](token-benchmark.md))은 다음 두 이유로 본 A/B 판정에 쓰지 못했다.

1. **세션 공유 컨텍스트 미주입**: 회차마다 새 복제본 경로(`r1-a`·`r1-b`·`r2-b`·`r2-a`)에 이전 기록이 없어 `context::prepare`가 0건을 반환했고(`run.context` 이벤트 없음), B 실행이 `clean+context`가 아니라 `clean` 묶음으로 분류돼 `o tokens --compare`에서 제외됐다(`crates/o-core/src/context/tokens.rs`).
2. **Codex 깨끗한 프로필 샌드박스 실패**: 당시 `project_O-agents\codex\home\.codex`에 Windows 샌드박스 설정이 없어 B의 Codex 카드가 수정·명령 실행을 못 했다. 이후 [ADR-0040](decisions/0040-codex-profile-sandbox-readiness.md)으로 `o agents setup codex` 점검과 `<에이전트 루트>/codex/tmp` 분리가 구현됐다.

또한 현재 코드(`origin/test_2`)에서 실험 설계 시 반드시 반영해야 할 구현 사실은 다음과 같다.

- `o dispatch`는 실행 전 작업 폴더의 Git 상태가 깨끗해야 하며 카드별 분리 worktree(`%LOCALAPPDATA%\project_O-worktrees\<runId>\<n>`, **사용자 홈 폴더 안**)를 만든다(`crates/o-core/src/run/workspaces.rs`). 분리된 결과는 원본 복제본에 자동 반영되지 않는다.
- `context::prepare`는 `o.db`의 `context_fts`에서 **`plan.project` 경로가 일치하는** 기록만 `card.task`로 검색해 카드당 상위 6건 안에서 최대 1,500자(머리말·구획 표시·안내문 포함, 항목당 600자)를 주입하고 `run.context`를 남긴다(`crates/o-core/src/context/mod.rs`). 그래서 실제로 들어가는 항목은 보통 2~3건이다.
- 같은 `plan.project` 경로로 A와 B를 연달아 돌리면, 먼저 끝난 A의 `card.end` 결과가 `context_fts`에 색인되어 뒤이은 B에 유입(오염)된다. 반대로 경로를 분리하되 사전 컨텍스트를 넣지 않으면 B에 주입이 0건이 된다.
- `runner.rs`는 공유 컨텍스트 외에 `.oskills/index.json`·`<home>/harness/`(`crates/o-core/src/skills.rs`), Dreaming 반복 실패 조정(`crates/o-core/src/tuning.rs`), Wiki 태그 안내(`crates/o-core/src/dream.rs`)도 프롬프트에 넣을 수 있다. `--no-context`는 이 네 가지를 끄지 않으므로 측정 대상 복제본에서 따로 통제해야 한다.
- `o tokens --json`은 [ADR-0044](decisions/0044-usage-accounting-and-model-selection.md) 정산(`card.usage.settled`)을 투영해 하위 에이전트 사용량까지 반영하며, `unreportedCards`·`incompleteCards`·`lead`·`cachePercent`를 함께 보고한다.
- **중요 제약 (Codex 정산 `complete: false`)**: `crates/o-core/src/usage/accounting.rs`(190–204행)는 Codex 세션 트리를 정상 수집해도 공식 rollout 형식이 전체 자손 목록의 완전성을 보장하지 않는다는 이유로 항상 `complete: false`로 정산한다. 그 결과 `crates/o-core/src/context/tokens.rs`(200–202행, 309행)에서 모든 Codex 카드는 `incompleteCards`로 분류되어 `groups`와 `o tokens --compare` 평균에서 제외된다(개별 실행의 `runs[].cards[]`와 `events.jsonl`의 `card.usage.settled`에는 숫자가 기록된다).
  - 따라서 현행 코드 그대로 측정할 때 **`o tokens --compare`의 확정 판정은 Claude 카드에만 적용**되며, **Codex 카드는 `runs[].cards[]`·`events.jsonl` 기반의 탐색적(부분 집계) 참고 비교로 분리**해야 한다. Codex까지 확정 판정에 포함하려면 측정 전에 Codex 완전성 확인 또는 집계 경로 보완을 선결 조건으로 마쳐야 한다.

## 2. 비교 조건 정의

| 묶음 | 실행 명령 | `o tokens` 그룹 | 카드가 받는 컨텍스트 |
|---|---|---|---|
| **A (기준선)** | `o dispatch --profile own --no-context --mode normal <plan-a.json>` | `normal` (기본 하네스) | 이 PC의 평소 CLI 설정(전역 `AGENTS`·`USER`·`MEMORY`·훅·스킬·MCP) + 작업카드. 공유 컨텍스트 없음 |
| **B (실험군)** | `o dispatch --profile project-o --mode normal <plan-b.json>` | `clean+context` (깨끗한+세션 공유) | O의 깨끗한 프로필 + 작업카드 + `context_fts`에서 자동 주입된 관련 컨텍스트(≤ 1,500자) + 필요 시 `o context` 읽기 |
| **B0 (선택 통제군)** | `o dispatch --profile project-o --no-context --mode normal <plan-b0.json>` | `clean` (깨끗한 에이전트) | 깨끗한 프로필만 적용(공유 없음). 프로필 효과와 공유 컨텍스트 효과를 분리해 보고 싶을 때만 추가 |

- `o tokens --compare`는 `normal`(A)과 `clean+context`(B) 두 묶음만 대조한다. B0을 함께 돌린 경우 `o tokens --compare`에서는 "비교에서 뺀 기록"으로 표시되고, 전체 3~4개 묶음 수치는 `o tokens` 및 `o tokens --json`의 `groups`에서 확인한다.

## 3. 사전 준비와 통제 체크리스트

실제 측정 전 아래 명령으로 환경을 확인하고 결과를 측정 기록 폴더(예: `C:\o-bench\results\<날짜>\`)에 저장한다. 이 절차는 **사람의 터미널**에서 실행한다(에이전트 안에서는 `o dispatch`가 거절된다). **측정 구간 동안 같은 PC에서 다른 O 실행이나 총괄 대화를 돌리지 않는다.**

```powershell
# 1) O CLI·프로필·오염·상위 폴더 지시 점검 (홈 폴더 밖 테스트 경로에서 실행)
o agents status --clean --json
o agents doctor --json

# 2) Windows Codex 깨끗한 프로필 샌드박스 준비 확인
#    위 status --clean 결과에 profileNotReady가 있으면 측정 시작 전에 사람이 1회 실행(모델 호출 1회)
#    o agents setup codex --json

# 3) 예산·자동 전환·YOLO·과금 모드·RAM 상한 확인 (측정 중 임의 변경 금지, 상태 기록)
o budget --cached --json
o fallback --json
o yolo --json
o billing --json
o ram --json

# 4) 평소 설정(A) 쪽 로그인 상태 확인. B 쪽은 1)의 --clean 결과.
#    두 프로필이 같은 계정·구독인지는 사람이 직접 확인해 기록한다(계정명은 결과 파일에 남기지 않음)
o agents status --json

# 5) 실행 환경의 정확한 모델 ID 확인 (계획 JSON의 model을 빈 칸으로 두지 않음)
#    기본은 project_O 프로필, --own은 평소 설정. 두 목록에 모두 있는 ID를 고른다
o agents models claude --json
o agents models claude --own --json
o agents models codex --json
o agents models codex --own --json
```

통제 조건:

1. **경로 위치와 상위 지시 파일**:
   - 테스트 복제본은 사용자 홈 폴더(`C:\Users\<사용자>`) 밖에 둔다(예: `C:\o-bench\p1-r1-a`, `C:\o-bench\p1-r1-b`, ...). 복제본에서 실행한 `o agents doctor --json`은 `insideHome: false`, `ancestorInstructions: []`여야 한다.
   - 카드는 복제본이 아니라 홈 안의 분리 worktree에서 돌기 때문에 위 확인만으로는 부족하다. 첫 실행 뒤 그 실행의 카드 작업 폴더에서 `o agents doctor --json`을 한 번 더 실행해 `ancestorInstructions: []`를 확인한다(여기서는 `insideHome: true`가 정상이며, 실제 홈 폴더의 지시 파일은 깨끗한 Claude 프로필이 제외한다). 파일이 나오면 그 계획의 실행은 무효로 하고 원인을 치운 뒤 다시 한다.
   - `clean: false`는 계정에서 자동 동기화된 기본 스킬만으로도 나올 수 있다(2026-11-09에 확인). `issues` 내용을 기록하고, 훅·MCP·전역 지시 파일이 원인이면 측정을 시작하지 않는다.
2. **셸 환경**: PowerShell 7(`pwsh`)에서 실행한다. 2026-11-09에 카드 시작을 막았던 `=ExitCode` 환경변수 거부는 현재 코드에서 해소됐다(`crates/o-core/src/sys/win_launch.rs`). 설치된 `o`가 이 기준보다 오래됐으면 갱신한 뒤 측정한다.
3. **자동 전환·예산·YOLO·RAM 고정**:
   - `o fallback --json`은 `enabled: false`여야 한다(실행 중 프로바이더가 바뀌면 A/B 비교 무효).
   - `o dispatch`에 `--mode normal`을 명시해 YOLO 설정에 흔들리지 않게 한다. 일반 모드의 Claude 카드는 테스트를 실행하지 못할 수 있으므로(2026-11-09에 A·B 동일) 테스트는 실행 뒤 사람이 돌린다.
   - 하루 예산이 켜진 채 `behind`/`farBehind`가 되면 `effort`가 자동으로 낮아져 문맥 절감과 섞인다. 실행 전 `o budget --cached --json`의 프로바이더별 `state`가 `ok` 또는 `off`인지 확인한다. `unknown`이면 먼저 `o budget --json`으로 조회를 시도하고, 조건을 완전히 고정하려면 대표님이 측정 동안 `o budget --off`로 끈 뒤 끝나면 되돌린다. 실행 후 `card.budget` 이벤트가 0건인지 검증한다.
   - RAM 상한(`o ram`, 기본 켜짐 70%)에 걸리면 카드가 대기해(`card.queued`) 완료 시간이 달라진다. 대기가 생긴 회차는 완료 시간 비교에서 뺀다.
4. **외부 프롬프트 요인 통제**: 테스트 저장소에 `.oskills/`를 두지 않고 `<home>/harness/`에 선택될 항목이 없게 하며, 실행 후 `card.guides` 이벤트가 0건인지 확인한다. `o dream changes`에 새 복제본 경로의 항목이 없는지, `o dream find --kind external`에 프로젝트가 지정되지 않은 자료가 있는지(있으면 모든 프로젝트의 Wiki 안내 대상이 되어 A·B에 함께 영향) 확인해 기록한다.
5. **컨텍스트 시딩 방식 (오염 방지 + `run.context` 보장)**:
   - 각 회차의 A·B는 **같은 시작 커밋을 체크아웃한 별도 복제본 경로**를 사용한다(예: 1회차 `p1-r1-a`·`p1-r1-b`, 2회차 `p1-r2-b`·`p1-r2-a`). 이렇게 해야 A의 `card.end`가 B의 `context_fts`에 섞이지 않고, 1회차 B의 결과가 2회차 B에 누적되지도 않는다.
   - 각 **B 복제본 경로**에만 측정 시작 전 동일한 사전 컨텍스트 메모 묶음(과제와 관련된 이전 결정·규약·주의사항 3~5건, 총 1,500~2,500자)을 같은 순서로 `o context add --project <B경로> "<메모>"`에 넣는다. 한 카드에는 1,500자 안에서 검색 순위가 높은 것만 주입되고 나머지는 카드가 `o context`로 찾아야 한다.
   - 실행 전에 **카드의 `task` 전문**으로 `o context "<task 전문>" --project <B경로> --limit 6 --json`을 돌려, 모든 카드에서 `hits`가 1건 이상이고 B 복제본마다 같은 메모가 같은 순서로 나오는지 확인한다(주입 검색은 `card.task`, 상위 6건. CLI의 `--limit` 기본값은 5).
   - 메모를 지우는 `o` 명령은 확인되지 않았다. 메모를 잘못 넣었으면 새 복제본 경로를 만들어 다시 시딩한다.
   - **참고**: `o context add`는 `kind: "note"`(`files: ""`)를 만들어 추가 LLM 호출 없이 모든 회차의 컨텍스트를 같게 고정한다. 실제 `card.end`(`kind: "result"`, `files` 포함) 경로까지 검증하려면 본 측정과 별개로 1회 사전 확인을 둔다.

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
- **사전 컨텍스트 시딩(B 전용, 5건)**: 핵심 결정 2건은 `card.task` 검색으로 바로 주입(≤ 1,500자)되고, 세부 결정 3건은 카드가 `o context "<키워드>"`로 추가 조회하도록 배치. 무엇이 주입되는지는 검색 순위로 정해지므로 §5 단계 2의 사전 확인으로 문구를 맞춘다.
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

# 각 카드의 task 전문으로 주입 대상 검색을 사전 확인
foreach ($card in (Get-Content C:/o-bench/plans/p1-r1-b.json -Raw | ConvertFrom-Json).cards) {
  o context $card.task --project C:/o-bench/p1-r1-b --limit 6 --json
}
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

B 첫 실행이 끝나면 `o status $RunB1`이 출력한 Claude 카드의 작업 폴더로 이동해 `o agents doctor --json`을 실행하고 결과를 저장한다(§3 1번).

2회차는 **B2 → A2** 순서로 같은 절차를 반복한다(`p1-r2-b` 먼저, 그다음 `p1-r2-a`).

### 단계 5. 결과 검증과 토큰 집계

1. 각 실행의 분리된 worktree(`o status <runId>`가 출력하는 `작업 폴더` 경로)에서 변경을 검토하고, 각 계획의 자동 테스트를 실행해 통과/실패와 범위 외 변경을 기록한다.
2. 각 `$Run.events.jsonl`에서 다음을 확인한다:
   - B 실행마다 `run.context` 이벤트가 있고 `cardIds`에 **모든 카드**가 들어 있는지. 빠진 카드는 `clean+context`가 아니라 `clean`으로 분류되므로 그 쌍은 무효다.
   - `card.budget`·`card.fallback`·`card.guides` 이벤트가 없는지(있으면 통제 이탈 회차로 분리 표시).
   - `card.end` 상태가 모두 `done`인지.
   - 정산 상태 확인(카드마다 마지막 `revision`의 `card.usage.settled`, 프로바이더별 구분):
     - **Claude 카드**: `complete: true`이고 `o tokens --json`의 `incompleteCards`에 없어야 한다(확정 비교 대상).
     - **Codex 카드**: 현행 `accounting.rs`에서는 정상 수집해도 `complete: false`라 `incompleteCards`에 들어가고 `o tokens --compare` 평균에서 빠진다. 탐색적 비교에 쓸 수 있는 카드는 `reported: true`이고 `reason`이 **정확히** `확인된 세션 트리 집계입니다. CLI가 전체 하위 목록의 완전성을 보장하지 않습니다`인 것뿐이다. 다른 사유(세션 파일 중복·변경, 해석할 수 없는 기록, 부모 기록 없음, 집계 실패, 세션 ID 누락, 누적값 감소 등)는 불완전 표본으로 뺀다. `reason`은 `events.jsonl`에만 있고 `o tokens --json`의 카드 항목에는 없다. 정상 사유의 `complete: false` 때문에 회차를 재실행하지 않는다.
3. 토큰 보고서를 수집하고 원본 이벤트와 대조한다:

```powershell
# A(기본 하네스) vs B(깨끗+세션 공유) 묶음 평균표. complete: true 카드만 들어가며(현행 코드에서는 Claude),
# 모든 계획이 섞인 평균이고 "차이" 열은 (B−A)/A라서 음수가 절감이다 — 교차 확인용
o tokens --compare --since $BenchSince

# 전체 모드별·실행별·카드별(runs[].cards[]의 Codex 포함)·총괄·누락 현황 (원본 저장)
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
| 토큰 | 카드별·프로바이더별 `input`(비캐시, 캐시 쓰기 포함), `cached`, `output`, 총합(`input + cached + output`), 전체 입력(`input + cached`), `unreportedCards`, `incompleteCards`, `summary.cachePercent`, 정산의 `complete`·`scope`·`reason` | `o tokens --json` 및 `events.jsonl` 대조 |
| 품질·재작업 | `card.end` 상태, 자동 테스트 통과/실패 건수, 범위 외 파일 수정 여부, 사람 수정 횟수·줄 수, 재시도 횟수 및 재시도 토큰 | worktree 테스트, `o changes`, 수동 점검 |
| 시간·부대 비용 | 카드별·실행별 완료 시간(초), 실패·차단된 시도, 총괄 턴 사용량(총괄이 개입한 경우), 한도·쿨다운 발생 여부 | `events.jsonl`, `o tokens --json`의 `lead` |

- **절감률 산식**: `1 - B / A`(양수가 절감). `o tokens --compare`의 "차이" 열 `(B - A) / A`와는 부호가 반대다. **비캐시 입력(`input`)**, **전체 입력(`input + cached`)**, **총합(`input + cached + output`)** 세 지표를 각각 보고한다.
- **판정 단위**: `(계획, 회차, 카드)`가 같은 A·B 카드를 한 쌍으로 묶는다. 양쪽이 모두 유효한 쌍만 모아 프로바이더별로 `1 - ΣB / ΣA`를 계획별과 전체로 계산한다. 어느 한쪽이 미보고(`unreportedCards`)·불완전·통제 이탈이거나 A가 0이면 그 쌍을 빼고 사유를 적는다. §8의 최소 절감률은 Claude 전체 값에 적용하고, 계획별 값이 음수(증가)인 계획이 있으면 함께 보고한다. Codex는 현행 `accounting.rs`의 자손 완전성 제약이 해소되기 전까지 **탐색적(부분 집계) 참고 수치**로만 따로 적는다.

## 7. 예상 호출 수와 대략의 사용량

사전 시딩에 `o context add`(0회 호출)를 쓰고, `o agents setup codex`가 이미 통과 상태라고 가정한 추정치다.

| 규모안 | 구성 | 총 실행 수 | 총 카드 호출 수 | 예상 총 토큰(추정) | 비고 |
|---|---|---:|---:|---|---|
| **최소안** | 계획 1·2 × 2회차 (A→B, B→A) | 8실행 | **16카드** (Claude 8, Codex 8) | 약 260만~500만 토큰 | 소규모+중규모 최소 검증 |
| **표준안 (권장)** | 계획 1·2·3 × 2회차 (A→B, B→A) | 12실행 | **24카드** (Claude 12, Codex 12) | 약 420만~820만 토큰 | 컨텍스트 조회 효과까지 포함 |
| **분리 통제 추가** | 표준안 + 계획 2에 B0(`clean`, 2회) | 14실행 | **28카드** (Claude 14, Codex 14) | 약 500만~990만 토큰 | 프로필 효과와 공유 효과 분리 |
| **정밀안** | 계획 1·2·3 × 3회차 + B0 2회 | 20실행 | **40카드** (Claude 20, Codex 20) | 약 700만~1,400만 토큰 | 분산·캐시 편향 정밀 확인 |

- **추정 근거와 한계**: 2026-11-09 소규모 실측(2카드 계획 4실행·8카드, [token-benchmark.md](token-benchmark.md))에서 카드당 합계는 약 12만~23만 토큰(대부분 캐시 읽기, 새 입력은 약 1.5만~3.0만, 출력은 약 0.06만~0.23만)이었다. 위 표는 계획 1을 카드당 12만~23만, 중규모·결정 의존 과제(계획 2·3)를 카드당 20만~40만으로 놓고 더한 **실측 전 추정치**다. 그 실측은 하위 에이전트 정산(ADR-0044) 이전이라 하위 에이전트를 쓰면 더 커질 수 있다.
- **구독 한도 영향**: 2026-11-09 실측(8카드) 전후로 Claude 주간 창은 34% → 36%(측정을 진행한 세션의 사용분 포함), Codex는 51% → 51%(정수 단위라 변화가 보이지 않음)였다. 토큰 합계와 구독 차감률의 환산식은 확인되지 않았으므로, 표준안(24카드)을 한 번에 돌리지 말고 계획 1 → 계획 2 → 계획 3 순으로 구간마다 `o budget --json`을 확인하며 진행한다.
- `o agents setup codex` 재점검이 필요한 경우 Codex 모델 호출 1회가 추가된다.

## 8. 대표님이 정해야 할 성공 기준 (선택지와 권장값)

측정 실행 전에 아래 다섯 항목을 확정한다. 기준을 먼저 정해야 실측 후 사후 해석을 피할 수 있다.

| 결정 항목 | 선택지 A (보수적/최소) | 선택지 B (**권장**) | 선택지 C (엄격/정밀) |
|---|---|---|---|
| **1. 최소 절감률** (`1 - B/A`) | 새 입력 ≥ 15%, 총합 ≥ 10% | **새 입력 ≥ 25%, 총합 ≥ 15%** | 새 입력 ≥ 40%, 총합 ≥ 30% |
| **2. 허용 재작업·품질** | 테스트 통과율 동등, 경미한 수동 수정 1건 이내, 완료 시간 +30% 이내 | **테스트 통과율 동등(B ≥ A), 사람 수정·재시도 증가 0건, 범위 외 변경 0건, 완료 시간 +20% 이내** | 테스트 통과율 동등, 수정·재시도 0건, 완료 시간 B ≤ A(+10% 이내) |
| **3. 반복 횟수와 계획 수** | 계획 2개 × 2회차 (8실행 · 16카드) | **계획 3개 × 2회차 (12실행 · 24카드)** (계획 1→2→3 단계 실행) | 계획 3개 × 3회차 + B0 통제군 (20실행 · 40카드) |
| **4. 프로바이더별 판정과 Codex 제약 처리** | 현행 코드로 Claude만 확정 측정(계획에서 Codex 카드를 빼고 다시 구성, 호출 약 절반) | **1차는 Claude 확정 판정(`o tokens --compare`) + Codex 탐색적(부분 집계) 분리 보고** (한쪽 실패·역전 시 전체 성공으로 보지 않음) | **선결 조건**: Codex 완전성 확인·집계 경로를 먼저 구현한 뒤 Claude·Codex 모두 `o tokens --compare`로 확정 판정 |
| **5. 컨텍스트 시딩 방식** | 사전 시드 실행 1회(`kind: result`, 추가 호출 발생) | **`o context add` 고정 메모 (0회 추가 호출, 회차 간 완전 동일 조건)** | `o context add` 본 측정 + 별도 1회 `result` 경로 연기 확인 |

권장값의 근거:

- **최소 절감률(새 입력 ≥ 25%, 총합 ≥ 15%)**: 2026-11-09 소규모 과제에서 Claude 깨끗한 프로필 단독이 새 입력 -37%, 총합 -31%를 기록했으나 과제가 짧아 고정비 비중이 컸다. 중규모 과제까지 포함하면 캐시 읽기 비중이 커져 총합 절감폭은 줄어드는 반면, 비캐시 새 입력 절감은 유지될 가능성이 높으므로 두 지표를 함께 기준에 둔다.
- **허용 재작업(수정·재시도 증가 0건)**: 토큰이 줄어도 프로젝트 규약을 놓쳐 테스트가 깨지거나 사람이 다시 고쳐야 하면 중심 목표 달성이 아니다.
- **프로바이더별 분리 판정과 Codex 제약 처리**: 2026-11-09에서 Claude(-31%)와 Codex(실패로 +16%)를 합친 -8%가 의미 없는 숫자가 된 교훈을 반영했다. 동시에 현행 `accounting.rs`에서 Codex가 항상 `complete: false`로 정산돼 `o tokens --compare`에서 제외되는 구조적 제약을 고려해, 선결 코드 변경 없이 1차 검증을 진행할 때는 Claude 확정 판정과 Codex 탐색적(부분 집계) 보고를 분리한다. Codex까지 확정 판정이 필요하면 선택지 C처럼 정산 완전성 경로 보완을 선결 조건으로 둔다.
- **무효·재실행 기준**: Claude 카드의 `unreportedCards`·`incompleteCards`, Codex 카드의 **실제 집계 문제**(`reported: false`이거나 `reason`이 §5의 정상 문구와 다름), B 카드의 컨텍스트 미주입, 또는 `card.budget`·`card.fallback`·`card.guides` 발생 회차만 무효로 기록하고 원인을 해결한 뒤 그 쌍(A·B)을 다시 실행한다. Codex의 정상 트리 수집에 따른 구조적 `complete: false`는 무효·재실행 사유가 아니다.
