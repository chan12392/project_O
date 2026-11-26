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

1. **별도 병렬 job `dependencies` 추가**: `guard.yml`에 `dependencies` job을 분리한다. PR에서는 기준 브랜치의 검사기와 잠금 파일 스냅샷(`Cargo.lock`, `tests/glib-variant/Cargo.lock`, `package.json`, `package-lock.json`, `app/package.json`, `app/package-lock.json`, `scripts/prepare-grafly.ps1`)을 보존한 뒤 `--base` 비교를 수행해 기준 브랜치 기존 경보(`PRE-EXISTING ON BASE`)와 PR 신규 경보(`NEW IN PR`)를 구분해 출력하되, **취약점이 하나라도 있으면 항상 실패**한다. `release.yml`은 `guard.yml` 전체를 `needs: checks`로 부르므로 경보가 남은 상태의 릴리스를 계속 막는다.
2. **`policy` job 순서 조정 및 통합/승격 구분**: 규칙 집합의 필수 검사 이름(`policy`, `windows`)은 바꾸지 않는다. `policy`에서는 `o scan`·라이선스·Linux glib 회귀·Rust 테스트·clippy·화면 테스트를 모두 실행한 뒤 마지막 단계(`if: !cancelled() && steps.setup_node.outcome == 'success'`)에서 공급망 검사를 실행한다.
   - `test_2`·개인 브랜치 대상 통합 PR에서는 `--base <스냅샷> --allow-base-advisories`로 실행해 **PR이 새로 들여온 경보와 모든 무결성·네트워크·구조 오류(glib 해시·패치 변조, `cargo metadata` 실패, OSV/npm 오류 등)는 계속 차단**하고, 기준 브랜치에 이미 있던 경보는 `PRE-EXISTING ON BASE` 경고(`::warning::`)로 표시한다(병렬 `dependencies` job은 여전히 빨간색으로 남아 경보를 무시할 수 없다).
   - `test_1`·`test_1_hotfix`·`main`·`main_hotfix` 대상 승격 PR과 `workflow_call`(릴리스)·`workflow_dispatch`에서는 `--allow-base-advisories` 없이 엄격 모드로 실행해 기준 브랜치 경보가 상위 브랜치나 릴리스로 넘어가지 못하게 막는다.
3. **비교 기준의 보수성**: Rust 경보는 잠금 파일별 `(lockfile, name, version)` 집합으로, npm 경보는 잠금 파일 바이트 동일성 또는 `(name, via 경보 키, node별 버전)`으로 비교한다. 기준에 없는 잠금 파일이나 변경된 버전의 취약점은 `NEW IN PR`로 취급한다. `--allow-base-advisories`는 `--base` 없이 단독으로 쓸 수 없다.
