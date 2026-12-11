# ADR-0056: 거울 동기화와 읽기 전용 거울 폴더 제거

- 상태: 채택 (대표 요청, 2026-12-11)
- 날짜: 2026-12-11
- 관련: ADR-0001(`o sync-mirror` 도입), ADR-0002·0043·0046(거울 보안 보완), ADR-0003(test_2 거울), ADR-0053(가드 완화)
- 대체: 위 ADR들의 거울·거울 동기화 부분

## 배경

보호 브랜치(`test_1`·`test_1_hotfix`·`test_2`·`main_hotfix`·`main`)가 체크아웃된 폴더를 "읽기 전용 거울"로 두고, 예약 작업이 5분마다 `o sync-mirror`로 `origin/test_2`에 fast-forward했다. 가드는 거울 안의 파일 수정과 허용 목록 밖의 셸 명령을 막았고, O 정책은 거울을 프로젝트 폴더로 받지 않았다.

실제로는 팀원마다 PC에 거울 폴더·예약 작업을 따로 설치해야 했고, 가드의 거울 규칙(경로 계산·명령 허용 목록)이 가장 복잡한 부분이 되었다. 보호 브랜치는 GitHub 규칙 집합·git 훅·CI·에이전트 훅의 커밋·push 차단으로 이미 지켜진다.

## 결정

거울 동기화와 거울 개념을 모두 없앤다.

- `o sync-mirror` 명령, `o-core`의 `sys::mirror`, `scripts/install-mirror-sync.ps1`을 지운다.
- 가드(`o hook`)의 거울 규칙을 지운다: `GitProbe::is_mirror`, 거울 안 파일 수정·셸 명령 제한, 다른 폴더에서 거울 경로를 가리키는 명령의 제한. 보호 브랜치 폴더도 보통 폴더다.
- O 정책의 `read-only-project`(거울은 프로젝트로 쓸 수 없음)를 지운다.
- 그대로 두는 것: 보호 브랜치 커밋·push·전환·옮기기 차단, 보호 브랜치의 작업 폴더를 에이전트가 만들지 않는 규칙, 대표 전용 병합, git 훅·CI·규칙 집합. 읽기 전용 명령 목록(`READ_ONLY_COMMANDS`)은 가드 파일과 O 상태 폴더 판정에만 쓴다.
- 앱의 데이터 제거(`/PURGE`)는 예전 버전이 설치한 `project_O mirror sync (…)` 예약 작업을 계속 지운다.

## 영향

- 각자 PC의 예약 작업 `project_O mirror sync (test_2)`와 거울 워크트리(예: `orca/workspaces/project_O/test_2`)는 더 이상 갱신되지 않는다. 필요 없으면 사람이 직접 지운다(예약 작업 삭제, `git worktree remove`).
- `test_2`를 함께 돌려 보려면 자기 폴더에서 `origin/test_2`를 받아 확인한다.
- AGENTS.md의 "작업 폴더" 절을 지웠다.

## 되돌리기

이 커밋을 되돌린다. 거울 폴더와 예약 작업은 각자 PC에서 다시 설정한다.
