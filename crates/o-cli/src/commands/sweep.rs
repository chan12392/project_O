//! `o sweep [--apply] [--repo <폴더>] [--json]`: O 카드·작업자 워크트리와 병합된 로컬 브랜치 정리
//! (ADR-0054). 기본은 미리 보기이고, `--apply`일 때만 지운다. `o sweep --archive <브랜치>`는
//! origin에 없는 커밋을 묶음 파일로 보관한 뒤 그 브랜치를 지운다.

use std::path::{Path, PathBuf};

use o_core::sweep;

use super::{fail, help, Command};

pub const SWEEP: Command = Command {
    name: "sweep",
    usage: "  o sweep [--apply] [--repo <폴더>] [--json]
                             병합이 끝난 워크트리와 로컬 브랜치 정리 (기본 미리 보기, --apply로 실행 — ADR-0054)
                             워크트리: 깨끗하고 1시간 넘게 쉬었고 test_2·test_1·병합된 PR에 들어간 것
                             브랜치: origin에서 지워졌고 1시간 넘게 쉬었고 병합된 것 (보호·개인 브랜치 제외)
                             무시된 파일 중 지워도 되는 것(빌드 결과 등) 밖은 delete 폴더에 먼저 옮김 (없으면 만들고 경로 안내)
                             --repo를 빼면 O에 등록된 프로젝트 저장소 전체, 없으면 현재 폴더의 저장소
  o sweep --archive <브랜치> [--repo <폴더>]
                             병합되지 않은 브랜치의 커밋을 묶음 파일로 보관한 뒤 지움 (사람만)
  o sweep --delete-folder [<전체 경로>|default] [--json]
                             delete 폴더 위치 보기·바꾸기 (기본 바탕화면\\delete, 앱 설정 → 일반과 같음)",
    run: sweep_main,
};

fn sweep_main(home: &Path, args: &[String]) -> i32 {
    if args.first().map(String::as_str) == Some("--delete-folder") {
        return delete_folder_main(home, &args[1..]);
    }
    let (mut apply, mut as_json) = (false, false);
    let mut repos: Vec<PathBuf> = Vec::new();
    let mut archive: Option<String> = None;
    let mut items = args.iter();
    while let Some(arg) = items.next() {
        match arg.as_str() {
            "--apply" => apply = true,
            "--json" => as_json = true,
            "--repo" => match items.next() {
                Some(dir) => repos.push(PathBuf::from(dir)),
                None => return fail("--repo 뒤에 폴더를 씁니다"),
            },
            "--archive" => match items.next() {
                Some(branch) => archive = Some(branch.clone()),
                None => return fail("--archive 뒤에 브랜치 이름을 씁니다"),
            },
            other => return fail(&format!("알 수 없는 인자: {other}\n\n{}", help())),
        }
    }
    // Previewing is free; removing worktrees and branches is the person's call.
    if (apply || archive.is_some()) && super::inside_agent() {
        return fail("에이전트 안에서는 정리를 실행할 수 없습니다. 미리 보기(o sweep)만 쓸 수 있습니다. 사용자가 실행해 주세요.");
    }
    let mut roots = Vec::new();
    for dir in &repos {
        match sweep::repo_root(dir) {
            Some(root) => roots.push(root),
            None => return fail(&format!("Git 저장소가 아닙니다: {}", dir.display())),
        }
    }
    if let Some(branch) = archive {
        let repo = match roots.first().cloned().or_else(current_repo) {
            Some(repo) => repo,
            None => return fail("저장소를 찾지 못했습니다. --repo로 지정하세요"),
        };
        return match sweep::archive_branch(home, &repo, &branch) {
            Ok(result) => {
                if as_json {
                    println!("{}", serde_json::to_string_pretty(&result).unwrap_or_default());
                } else {
                    match result.get("bundle").and_then(|b| b.as_str()) {
                        Some(bundle) => println!("{branch} 지움 — 커밋 {}개를 보관: {bundle}", result["commits"]),
                        None => println!("{branch} 지움 — origin에 없는 커밋이 없어 보관하지 않았습니다"),
                    }
                    if let Some(made) = result.get("madeDeleteFolder").and_then(|m| m.as_str()) {
                        println!("delete 폴더가 없어 새로 만들었습니다: {made}");
                    }
                }
                0
            }
            Err(error) => fail(&error),
        };
    }
    if roots.is_empty() {
        roots = sweep::known_repos(home);
    }
    if roots.is_empty() {
        roots.extend(current_repo());
    }
    if roots.is_empty() {
        return fail("정리할 저장소가 없습니다. --repo로 지정하세요");
    }
    let report = sweep::run(home, &roots, apply);
    if as_json {
        println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
        return 0;
    }
    print_report(&report);
    0
}

/// `o sweep --delete-folder [<경로>|default] [--json]`: shows the folder, or (people only) changes it.
fn delete_folder_main(home: &Path, args: &[String]) -> i32 {
    let as_json = args.iter().any(|a| a == "--json");
    let values: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    if values.len() > 1 {
        return fail("--delete-folder 뒤에는 경로 하나 또는 default만 씁니다");
    }
    let report = match values.first() {
        None => sweep::delete_folder_report(home),
        Some(value) => {
            if super::inside_agent() {
                return fail("에이전트 안에서는 delete 폴더를 바꿀 수 없습니다. 사용자가 실행해 주세요.");
            }
            let path = (value.as_str() != "default").then_some(value.as_str());
            match sweep::set_delete_folder(home, path) {
                Ok(report) => report,
                Err(error) => return fail(&error),
            }
        }
    };
    if as_json {
        println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
    } else {
        let note = if report.custom { "직접 고른 폴더" } else { "기본값" };
        println!("delete 폴더: {} ({note})", report.path);
        if !report.exists {
            println!("아직 없습니다. 정리하며 처음 옮길 때 만들고 경로를 알려 드립니다.");
        }
        if report.custom {
            println!("기본값: {} (되돌리기: o sweep --delete-folder default)", report.default);
        }
    }
    0
}

fn current_repo() -> Option<PathBuf> {
    std::env::current_dir().ok().and_then(|dir| sweep::repo_root(&dir))
}

fn label(result: &str) -> String {
    match result {
        "planned" => "정리 예정",
        "removed" => "워크트리 지움",
        "deleted" => "브랜치 지움",
        _ => "건너뜀",
    }
    .to_string()
}

fn print_report(report: &sweep::Report) {
    let mut acted = 0;
    for repo in &report.repos {
        println!("저장소 {}", repo.repo);
        if let Some(error) = &repo.error {
            println!("  ! {error}");
        }
        for item in &repo.items {
            let name = item.branch.clone().or_else(|| item.path.clone()).unwrap_or_default();
            let mut line = format!("  [{}] {} {name}", label(item.result.as_str()), item.kind);
            if let Some(merged) = &item.merged {
                line.push_str(&format!(" (병합: {merged})"));
            }
            if let Some(reason) = &item.reason {
                line.push_str(&format!(" — {reason}"));
            }
            if !item.preserved.is_empty() {
                line.push_str(&format!(" / 보관할 파일 {}개", item.preserved.len()));
            }
            if item.result != "skipped" {
                acted += 1;
            }
            println!("{line}");
        }
        if repo.items.is_empty() {
            println!("  정리할 것이 없습니다");
        }
    }
    if let Some(archive) = &report.archive {
        println!("보관 폴더: {archive}");
        if let Some(made) = &report.made_delete_folder {
            println!("delete 폴더가 없어 새로 만들었습니다: {made}");
        }
    }
    if !report.applied && acted > 0 {
        println!("미리 보기입니다. 실제로 지우려면 o sweep --apply");
    }
}
