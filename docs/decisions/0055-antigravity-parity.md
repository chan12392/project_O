# ADR-0055: Antigravity 제한 해제 — 다른 에이전트와 같게

- 상태: 채택 (대표 결정, 2026-12-11)
- 날짜: 2026-12-11
- 관련: ADR-0020(Antigravity 실행 보류 — 이 결정으로 대체), ADR-0042 §2·§3(터미널 카드·Antigravity 작업 에이전트 — 이 결정으로 대체)
- 코드: `crates/o-core/src/providers/agy.rs`, `crates/o-core/src/providers/models.rs`, `crates/o-core/src/run/runner/card.rs`, `src/core/terminal.ts`

## 배경

ADR-0020과 ADR-0042는 Google의 Antigravity 정책을 근거로 agy의 창 없는 실행·예약 실행·자동 조회를 보류하고, 작업 에이전트는 사람이 동의해야 켜지는 터미널 카드로만 허용했다. 이 제한이 풀려, agy만 따로 두던 동의 설정·약관 안내·경고·터미널 카드가 필요 없어졌다.

## 결정

1. Antigravity는 다른 에이전트와 같다.
   - 카드는 창 없이 `stream-json`으로 실행하고, 총괄이 `model`·`effort`를 정한다(ADR-0044). 후속 지시는 `--conversation <세션>`으로 이어 간다.
   - 총괄 채팅·예약 실행을 맡을 수 있다. 프로젝트에 `.agents/hooks.json`이 있으면 총괄을 맡지 않는 규칙(ADR-0008 개정 2)은 그대로다.
   - 모델 목록(`agy models`)과 사용량 조회를 다른 CLI처럼 돌리고, 하루 예산을 적용한다.
2. 없앤 것: 작업 에이전트 설정(`agyWorkers`), 동의·붙여넣기 확인, 약관 인용과 경고, `o agy` 명령과 Tauri `agy_get`·`agy_set`, 터미널 카드(`Provider::terminal_card`)와 그 완료 문서 규칙.
3. 남기는 것: 입력창의 "Antigravity · 터미널"로 공식 터미널 화면을 총괄로 직접 쓰는 길(ADR-0042 §1, `o term`).

## 결과

- 총괄 프롬프트와 정책 검사는 agy를 다른 프로바이더와 똑같이 다룬다. 동시 실행 상한·쿨다운·작업 폴더 검사는 공통 규칙을 따른다.
- 예전에 저장된 `agyWorkers` 설정은 읽지 않는다. `%LOCALAPPDATA%/project_O-term`의 옛 터미널 카드 기록은 제거 도우미가 계속 지운다.
