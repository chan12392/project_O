# ADR-0050: glib 보안 백포트와 정기 의존성 검사

- 상태: 채택
- 날짜: 2026-11-12
- 범위: 공급망 F9, Linux Tauri 의존 경로, PR·정기 검사

## 배경

glib 0.18.5의 `VariantStrIter`가 C out-pointer를 불변 참조로 전달한다. 최적화 시 NULL 포인터를 읽을 수 있다([RUSTSEC-2024-0429](https://rustsec.org/advisories/RUSTSEC-2024-0429.html)). 수정 배포는 0.20.0부터지만 현재 안정 Tauri/GTK3/WebKitGTK는 glib 0.18에 묶여 있다. Windows에 없는 의존성이라는 이유로 Linux 결함을 남겨 두지 않는다.

## 결정

1. 공식 glib 0.18.5 crate를 출처·해시·MIT 라이선스와 함께 보관하고 [공식 커밋](https://github.com/gtk-rs/gtk-rs-core/commit/b5a4071e439bef2b5eea76c3aa25e5ae84839e34)의 두 줄 수정만 적용한다. Cargo `[patch.crates-io]`로 사용하며 버전 숫자는 바꾸지 않는다. [소스와 유지 절차](../../vendor/README.md)를 둔다.
2. `npm run check:dependencies`는 루트·앱의 npm audit(개발 의존성 포함)와 [OSV 공식 API](https://google.github.io/osv.dev/post-v1-querybatch/)의 RustSec/GHSA 자료를 사용한다. Python 3.11+ 표준 라이브러리만 사용하며 추가 감사 도구 설치는 필요 없다. 두 Cargo.lock의 모든 플랫폼 의존성을 확인한다.
3. glib 전체 소스 해시, 실제 Cargo patch 선택, 두 lock의 버전·로컬 출처를 확인해야 해당 glib 0.18.5의 두 경보 ID만 `BACKPORTED`로 보고한다. glib 자체도 0.18.5로 계속 조회한다. 새 경보·다른 버전·다른 출처·소스 변경은 통과시키지 않는다. 포괄 ignore 목록은 두지 않는다.
4. HTTP 실패·시간 초과·잘못된 응답·누락된 배치·반복 페이지·npm 실패는 종료 코드 1이다. RustSec의 `unmaintained`는 별도 출력하고, 실제 취약점과 `unsound`는 실패한다. 유지보수 중단 경고를 취약점 수정으로 집계하지 않는다. 예외로 잠금 파일에서 개발 의존성으로만 잡히고 `fixAvailable`이 없는 npm 경보는 `DEV-ONLY, NO FIX`로 출력하고 실패로 세지 않는다 — 앱 빌드 도구(vite·tinyglobby·fdir)가 끌어오는 picomatch 4.0.7(GHSA-fc5q-39xc-vjpf)처럼 패치판이 아직 나오지 않은 경보로 모든 PR이 빨간색이 되는 것을 막기 위해서다. 운영 코드에 닿는 경보와 버전을 올려 고칠 수 있는 경보는 그대로 실패한다.
5. PR의 필수 `policy` job에서 검사한다. 기존 기준 브랜치 검사기 보존 방식을 따른다. 최초 도입 시 기준에 파일이 없을 때만 PR 파일로 시작하고, 이후에는 기준의 검사기를 실행한다. `.github/` PR 작성자·보호 브랜치 규칙은 바꾸지 않는다.
6. 별도 read-only workflow가 매주 월요일 02:23 UTC에 검사한다. 기본 브랜치에 반영된 뒤 일정이 활성화된다. 자동 PR·경보 닫기·릴리스·상태 수정은 하지 않는다. Dependabot 기본 PR 브랜치 이름은 현재 팀 브랜치 규칙과 맞지 않으므로 자동 버전 PR 설정은 추가하지 않는다. 기존 보안 경보는 유지하고 수정은 개인 작업 브랜치에서 검토한다.
7. Linux GLib 라이브러리를 사용하는 별도 fixture를 일반·opt-level 2 test 프로필로 PR·정기 CI에서 실행한다. 실제 Iterator의 정상·경계 동작을 검사하며 제품 코드를 복제하지 않는다.

## 영향과 남은 확인

출처 보관에 약 1.72 MB와 121개 파일이 필요하다. 새 경보는 기존 버전으로 계속 감시하므로 백포트 이후 추가 보안 수정은 직접 검토해야 한다. 호환 공식 경로로 옮길 때 패치·검사기·fixture를 함께 제거한다. 잠금 버전 기반 Dependabot 경보는 자동으로 닫히지 않을 수 있다.

현재 Windows 작업 환경에는 Linux 실행 수단이 없어 Linux 바이너리 실행 결과를 주장하지 않는다. 작성한 CI를 원격 실행하지 않았으며 실행 검증·정기 일정 활성화는 통합 후 남는다. 검증 결과는 [작업 보고서](../reports/2026-11-12-dependency-security.md)에 기록한다.

## 개정 1 (2026-11-26): 공급망 검사와 Linux 테스트 분리, 기준·PR 경보 구분

### 배경

2026-11-26 기준 브랜치(`test_2`)에 이미 잠겨 있던 크레이트에 새 RustSec 경보(`cookie` `RUSTSEC-2026-0594`, `url` `RUSTSEC-2026-0592`)가 등재되자, `guard.yml`의 `policy` job에서 `npm·Rust 공급망 검사` 단계가 먼저 실패해 뒤따르는 Linux glib 회귀·Rust 테스트·clippy·화면 테스트가 모두 건너뛰어졌다. 의존성과 무관한 PR 여러 개가 Linux 검증 결과조차 얻지 못한 채 동시에 막혔다.

### 결정

규칙 집합 4개(`main`, `test_1`, `test_2`, 핫픽스)의 필수 검사는 `policy`(이 워크플로)와 `check`(`branch-flow.yml`) 두 개다. `windows`와 아래 `audit`·`linux`는 필수 검사가 아니다. `windows`는 대표가 규칙 집합에 더해야 병합을 막는다(ADR-0038). 필수 검사 이름 `policy`는 그대로 두고, 그 내용을 job 셋으로 나눈다.

1. **`audit`: 기준 도구로만 판정하는 job**
   - 기준 브랜치 커밋을 먼저 체크아웃해 검사기를 `$RUNNER_TEMP`에 보존한다. 보존하는 것은 `o` 빌드, 라이선스 검사기, `scripts/check-dependencies.py`, 그리고 잠금 파일 스냅샷(`Cargo.lock`, `tests/glib-variant/Cargo.lock`, `package.json`, `package-lock.json`, `app/package.json`, `app/package-lock.json`, `scripts/prepare-grafly.ps1`)이다.
   - 그다음 PR 커밋을 그대로 체크아웃해 `o scan`, 라이선스, 공급망을 판정한다. 이 러너에서는 PR의 코드를 빌드·설치·실행하지 않는다. 그래서 판정은 커밋된 manifest·잠금 파일 원본을 보며, 테스트 빌드가 `Cargo.lock`을 고친 뒤의 상태가 아니다.
   - 공급망 판정 단계는 맨 앞에서 PR 트리의 프로젝트 설정 파일을 찾고, 있으면 그 단계에서 바로 중단한다. 파일 목록 조회가 실패해도 중단한다. 대상은 어느 위치든 `.cargo` 항목 자체(디렉터리 심볼릭 링크 포함)와 그 아래 파일, `.npmrc`, `rust-toolchain`, `rust-toolchain.toml`이다. 루트와 `app`의 `npm-shrinkwrap.json`도 거부한다. npm은 이 파일을 우선하지만 역할·동일성 판정은 `package-lock.json`을 읽기 때문이다. 검사기도 같은 이유로 이 파일을 거부한다. 검사기가 PR 트리에서 돌리는 `cargo metadata`·`npm audit`가 이 파일들을 읽어 rustc·래퍼·소스 교체·툴체인·레지스트리·스크립트를 바꿀 수 있기 때문이다. 환경변수 몇 개를 덮는 방식으로는 Cargo의 자식 프로세스와 외부 도구까지 막지 못한다. 저장소에는 이런 파일이 없으므로, 판정은 커밋된 manifest·잠금 파일과 러너 자신의 사용자 설정만 읽는다. 러너 설정은 PR이 쓸 수 없다. 이런 설정이 필요해지면 ADR로 허용 규칙을 정한다.
2. **`linux`: PR 자신의 테스트 job**
   - 별도 러너에서 Linux glib 회귀, Rust 테스트·clippy(`--locked`), 화면 테스트·타입 검사, 공급망 검사기 단위 테스트(`npm run test:dependencies`)를 돌린다.
   - `audit`와 병렬이라, 공급망 경보가 테스트 실행을 건너뛰게 하지 않는다. `windows`의 `cargo test`·`clippy`에도 `--locked`를 붙인다.
3. **`policy`: 필수 관문 job**
   - `needs: [audit, linux]`, `if: always()`다. 이 job은 PR 코드를 실행하지 않으므로 포크 PR이든 실행 취소든 항상 평가되고, 둘 다 `success`일 때만 통과한다.
   - GitHub은 건너뛴 필수 검사를 충족으로 본다. 그래서 `policy` 자체는 건너뛰지 않는다. `audit`·`linux`의 실패·건너뜀(포크 PR)·취소는 모두 `policy` 실패다.
4. **공급망 판정 모드**
   - `test_2`·개인 브랜치 대상 통합 PR은 `--base <스냅샷> --allow-base-advisories`로 판정한다.
     - **PR이 새로 들여온 경보와 모든 무결성·네트워크·구조 오류는 차단한다.** 예: glib 해시·패치 변조, `cargo metadata --locked` 실패, OSV/npm 오류.
     - 기준 브랜치에 이미 있던 경보는 `PRE-EXISTING ON BASE` 경고(`::warning::` 주석)로 PR에 표시한다.
   - `test_1`·`test_1_hotfix`·`main`·`main_hotfix` 대상 승격 PR은 `--base`만 쓴 엄격 모드다. 기존 경보에 표시는 붙지만 모두 실패로 판정한다.
   - `workflow_call`(릴리스)·`workflow_dispatch`는 비교 없는 엄격 모드로 판정한다. 그래서 기준 경보가 상위 브랜치나 릴리스로 넘어가지 못한다. `release.yml`은 `guard.yml` 전체를 `needs: checks`로 부르므로, 경보가 남은 상태의 게시도 막는다.
   - 검사기는 첫 줄에 `MODE: ...`(비교 모드와 기준 경로)를 출력하고, 워크플로는 단계 요약에 판정 모드를 적는다. 병합 뒤 실행 로그에서 비교 모드가 실제로 돌았는지 확인할 수 있다.
5. **신뢰된 검사기가 없을 때**: PR의 검사기로 조용히 넘어가지 않는다.
   - 기준에 검사기가 없으면 실패한다(`::error::`). 2026-11-26 기준 `test_1`·`test_1_hotfix`·`main`·`main_hotfix`에 검사기가 없다.
   - 예외 경로는 두지 않는다. 검사기를 처음 들여오는 승격 PR(예: `test_2` → `test_1`, `test_1` → `main`)은 브랜치마다 한 번 `policy`가 실패한다. 대표가 `linux`·`windows` 결과를 확인하고 관리자 권한으로 병합하며, 그 뒤로는 기준에 검사기가 있다. head의 검사기를 대신 쓰는 경로는 head 이름만으로는 신뢰를 확인할 수 없고, 합성 병합 트리의 파일을 실행하게 되어 없앴다.
   - 기준 검사기가 비교 옵션을 모르는 예전 판이면, 옵션을 넘기지 않는다. 대신 `LEGACY` 경고와 함께 전체 엄격 모드로 판정한다. 이 개정이 기준에 병합되기 전까지 `test_2` 대상 PR이 여기에 해당한다.
6. **비교 기준의 보수성**
   - Rust 경보는 잠금 파일별 `(lockfile, name, version)` 집합으로 비교한다.
   - npm 경보는 잠금 파일이 바이트까지 같으면 모두 기존 경보로 본다. 다르면 `(패키지, 경보, 설치 위치, 잠긴 버전, 역할)` 단위로 비교해, PR 쪽 단위가 모두 기준에 있을 때만 기존 경보로 본다. 역할은 잠금 파일이 개발 전용(`dev: true`)으로 표시한 사본이면 `dev`, 아니면 `prod`다.
     - 같은 패키지의 경보 A+B 가운데 A만 남은 부분 개선도 기존 경보로 인정한다.
     - 기준에서 개발 전용·수정 없음으로 경고만 하던 경보도 기준에 있던 것으로 센다.
     - 기준에서 개발 전용이던 사본이 PR에서 운영 의존성(`prod`)이 되면 새 노출(`NEW IN PR`)이다. 반대 방향(`prod` → `dev`)은 기존 경보로 본다.
   - 기준에 없는 잠금 파일, 다른 잠금 파일에서 옮겨 온 크레이트, 바뀐 버전의 취약점은 `NEW IN PR`로 본다. `--allow-base-advisories`는 `--base` 없이 쓸 수 없다.

### 한계

- 비교 모드는 기준 브랜치의 검사기로 돈다. 그래서 이 개정이 기준에 병합되기 전 실행(이 개정의 PR 포함)은 `LEGACY` 엄격 모드다. 비교 경로가 CI에서 처음 도는 것은 병합 뒤다. 그 전에는 단위 테스트로만 확인한다.
- PR 쪽 잠금 파일과 manifest는 판정의 입력이다. 프로젝트 설정 파일은 거부하지만, manifest 자체로 해석 결과를 바꾸는 것(예: `[patch]`, git 의존성)은 검사기의 출처·잠금 검사가 잡는 만큼만 막는다.
- `guard.yml`은 `pull_request` 이벤트로 PR 쪽 파일이 돈다. 이 워크플로를 고치는 PR은 대표가 열어야 `check`를 통과한다는 기존 규칙(AGENTS.md)에 기댄다.
