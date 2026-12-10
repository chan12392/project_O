# ADR-0054: 병합된 워크트리·브랜치 정리 (`o sweep`)

- 상태: 채택 (대표 요청, 2026-12-10)
- 날짜: 2026-12-10
- 관련: ADR-0021(핫픽스 흐름), ADR-0031(보호 브랜치), ADR-0053(가드 완화)
- 코드: `crates/o-core/src/sweep.rs`, `crates/o-cli/src/commands/sweep.rs`, `crates/o-core/tests/sweep.rs`

## 배경

카드·작업자 워크트리와 작업 브랜치(`<개인>-<주제>`)가 병합 뒤에도 남아 쌓였다. 규칙(사람마다 작업 브랜치 3개, 병합하면 바로 삭제)을 사람이 손으로 지켜야 했다. O_harness는 같은 일을 `branch_sweep`·`workers_cleanup`·`orca_cleanup`로 매시간 처리한다. 그 동작을 O에 옮긴다. Orca 정리도 비슷하게 들여온다.

## 결정

`o sweep [--apply] [--repo <폴더>] [--json]`을 둔다. 기본은 미리 보기이고, `--apply`일 때만 지운다. `--repo`를 빼면 O에 등록된 프로젝트의 저장소를 모두 보고, 없으면 현재 폴더의 저장소를 본다.

### 병합 판정

- 병합 대상: origin의 기본 브랜치(`origin/HEAD`, 없으면 `origin/main`·`origin/master`)와 `origin/test_2`·`origin/test_1`·`origin/staging` 중 있는 것. 정리 전에 `git fetch --prune origin`을 한다.
- 브랜치 끝 커밋이 병합 대상 중 하나에 들어 있거나, GitHub 저장소에서 병합된 PR(`gh pr list --state merged`, 최근 500개)의 head 커밋이면 병합된 것으로 본다. gh가 없거나 실패하면 PR 판정만 빠진다.

### 워크트리

연결된 워크트리마다 아래를 모두 만족할 때 지운다.

- 잠기지 않았고, 보호·개인·장기 브랜치(`main`·`master`·`staging`·`develop`)가 아니다.
- 살아 있는 O 실행의 카드 워크트리(`<상태 폴더>-worktrees/<runId>/…`)가 아니다.
- 변경이 없고, HEAD가 1시간 넘게 움직이지 않았고, 병합되었다(2026-12-11 개정: 2시간 → 1시간).
- 무시된 파일 중 빌드 결과·캐시(`node_modules`, `target`, `.grafly` 등 정해진 목록)가 아닌 것은 지우기 전에 보관 폴더로 옮긴다. 미리 보기에서는 옮길 파일 수를 보여 준다.
- `git worktree remove` 뒤 그 브랜치를 끝 커밋이 같을 때만 지운다(`update-ref -d <ref> <tip>`). 폴더가 이미 없는 워크트리는 기록만 정리한다(`worktree prune`).

### 로컬 브랜치

- 보호·개인·장기 브랜치, 워크트리에 체크아웃된 브랜치, origin에 아직 있는 브랜치는 보지 않는다.
- 1시간 넘게 움직이지 않았고 병합된 브랜치를 끝 커밋이 같을 때만 지운다.
- 병합되지 않은 브랜치는 건너뛰고 `o sweep --archive <브랜치>`를 안내한다. 이 명령은 origin에 없는 커밋을 묶음 파일(`git bundle`, 검증까지)과 복원 안내로 보관한 뒤 지운다.

### 보관 폴더

`~/Desktop/delete/project_O-sweep-<시각>`(바탕화면이 없으면 상태 폴더 옆 `project_O-archive`). 필요할 때만 만들고, `delete` 폴더가 없었으면 만든 뒤 그 경로를 출력에 알린다(2026-12-11 개정).

delete 폴더 위치는 사람이 바꿀 수 있다(2026-12-11 개정): 앱 설정 → 일반 → delete 폴더(폴더 고르기·기본으로), 또는 `o sweep --delete-folder <전체 경로>|default`. O 설정 파일(`settings.json`의 `deleteFolder`)에 두고, 전체 경로만 받으며 O 상태 폴더 안은 거부한다. 비우면 기본(바탕화면\delete)으로 돌아간다. 에이전트 안에서는 보기만 된다.

### 실행 주체

미리 보기는 누구나, 에이전트 안에서도 쓸 수 있다. `--apply`와 `--archive`는 사람 전용이다(에이전트 안이면 거부).

## 영향

- 병합 뒤 남은 워크트리·브랜치를 한 명령으로 정리한다. 지우는 조건이 보수적이어서(깨끗함·병합·쉰 시간·끝 커밋 비교) 진행 중인 작업은 건드리지 않는다.
- 원격 브랜치는 지우지 않는다. 예약 실행과 앱 화면 연결은 이번에 넣지 않았다.

## 되돌리기

`sweep.rs`와 CLI 명령을 지운다. 이미 지운 브랜치는 병합 대상 또는 보관 폴더의 묶음 파일(`restore.txt`)에서 되살린다.
