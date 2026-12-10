//! `o agents …`: the official agent CLIs — install and sign-in status, the official install and sign-in.
//! The clean test profiles were removed by ADR-0052; cards use each CLI with the person's own setup.

use std::path::Path;

use o_core::agents::{self, catalog, ActionResult};
use o_core::providers;
use o_core::run::plan::ProviderId;
use serde_json::json;

use super::{fail, help, Command};

pub const AGENTS: Command = Command {
    name: "agents",
    usage: "  o agents status [--json]   CLI별 설치·버전·로그인 상태 (사용자 CLI 설정 기준)
  o agents install <claude|codex|agy|opencode|devin> [--json]   공식 npm 패키지로 설치 (없으면 공식 안내)
  o agents open-login <claude|codex|agy|opencode|devin> [--json]   새 콘솔 창에서 공식 로그인
  o agents terminal [--json]   독립 터미널 열기
  o agents list [--all] [--json]   다른 에이전트 CLI 목록과 이 PC 감지(--version만 실행). --all 없이는 연결된 것만
  o agents models <opencode> [--project <폴더>] [--refresh] [--json]   그 CLI의 모델 목록 (작업카드 model 값)",
    run,
};

/// The `o agents` verbs that ADR-0052 removed with the project_O profile.
const REMOVED_VERBS: [&str; 5] = ["path", "login", "shell", "doctor", "setup"];

fn provider_arg(value: Option<&String>) -> Option<ProviderId> {
    let found = value.and_then(|v| ProviderId::parse(v));
    if found.is_none() {
        eprintln!("에이전트를 {} 중에서 지정하세요\n\n{}", ProviderId::ALL.map(ProviderId::as_str).join(", "), help());
    }
    found
}

fn run(home: &Path, args: &[String]) -> i32 {
    let (verb, rest) = match args.split_first() {
        Some((verb, rest)) => (verb.as_str(), rest),
        None => ("", &[][..]),
    };
    if REMOVED_VERBS.contains(&verb) {
        return fail(&format!("o agents {verb} 명령은 삭제되었습니다(ADR-0052). project_O 프로필이 없어져 각 CLI를 평소 설정 그대로 씁니다. 로그인은 o agents open-login <cli>, 상태는 o agents status로 봅니다."));
    }
    if let Err(error) = o_core::run::mode::reject_removed(rest) {
        return fail(&error);
    }
    if matches!(verb, "status" | "install" | "open-login") {
        o_core::sys::resolve::ensure_paths();
    }
    match verb {
        "status" => {
            let list = agents::status();
            if rest.iter().any(|a| a == "--json") {
                println!("{}", json!(list));
            } else {
                for a in &list {
                    let state = match (a.installed, a.logged_in) {
                        (false, _) => format!("설치 안 됨 — {}", a.install_hint),
                        (true, Some(true)) => "로그인됨".into(),
                        (true, Some(false)) => "로그인 안 됨".into(),
                        (true, None) => "로그인 상태 모름".into(),
                    };
                    println!("{:<6} {:<12} {}  {}", a.id.as_str(), a.version.as_deref().unwrap_or("-"), state, a.path.as_deref().unwrap_or(""));
                }
            }
            0
        }
        "install" => {
            let Some(provider) = provider_arg(rest.first()) else { return 1 };
            action(agents::install(provider), rest)
        }
        "open-login" => {
            let Some(provider) = provider_arg(rest.first()) else { return 1 };
            action(agents::open_login(provider), rest)
        }
        "terminal" => action(agents::open_terminal(), rest),
        "list" => {
            let all = rest.iter().any(|a| a == "--all");
            let list: Vec<_> = catalog::list().into_iter().filter(|e| all || e.status == "connected").collect();
            if rest.iter().any(|a| a == "--json") {
                println!("{}", json!(list));
            } else {
                for e in &list {
                    let found = match (&e.version, e.detected) {
                        (Some(v), _) => v.clone(),
                        (None, true) => "감지됨".into(),
                        (None, false) => "-".into(),
                    };
                    let status = match e.status {
                        "connected" => "연결됨".to_string(),
                        "planned" => format!("연결 예정({})", e.order.unwrap_or_default()),
                        _ => format!("지원 안 함 — {}", e.reason),
                    };
                    println!("{:<10} {:<24} {:<28} {status}", e.id, e.name, found);
                }
            }
            0
        }
        "models" => {
            let Some(provider) = provider_arg(rest.first()) else { return 1 };
            let cwd = rest.windows(2).find(|w| w[0] == "--project").map(|w| std::path::PathBuf::from(&w[1])).or_else(|| std::env::current_dir().ok()).unwrap_or_default();
            match providers::models::catalog(home, provider, &cwd, rest.iter().any(|a| a == "--refresh")) {
                Err(error) => fail(&error),
                Ok(catalog) => {
                    if rest.iter().any(|a| a == "--json") {
                        println!("{}", json!(catalog));
                    } else {
                        for m in &catalog.models {
                            println!("{}", m.id);
                        }
                        if let Some(error) = catalog.error { eprintln!("{error}"); }
                    }
                    0
                }
            }
        }
        _ => fail(help()),
    }
}

/// Prints an install or sign-in result: JSON for the app (exit 0 once printed), or words.
fn action(result: ActionResult, args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--json") {
        println!("{}", json!(result));
        return 0;
    }
    println!("{}", result.message);
    if !result.ok {
        if let Some(log) = &result.log {
            eprintln!("{log}");
        }
    }
    i32::from(!result.ok)
}
