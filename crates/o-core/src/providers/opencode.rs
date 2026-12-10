//! OpenCode v2 (anomalyco, open source; ADR-0015): `opencode run --format json --standalone`,
//! the prompt on stdin. It never joins the background service (`--standalone`), so the
//! environment O started it with is the one that runs the card.
//!
//! Permissions live in OpenCode's config, not in `run` flags (`opencode run --help` has no
//! settings option): a card follows the person's own OpenCode permission rules (ADR-0052; the
//! project_O profile's deny-first `opencode.json` is gone). `--auto` (approve everything not
//! denied) is the YOLO flag and is never part of a card's launch with YOLO off.
//!
//! OpenCode uses its own configured providers (OpenCode Console/Go, OpenRouter, a person's
//! own API keys). A Claude subscription must not be connected to it (Anthropic does not
//! allow Claude.ai sign-in in third-party apps).
//! It has no usage probe, so the daily budget (ADR-0004) does not apply to it.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde_json::{Map, Value};

use super::stream::{error_text, is_limit_text, num, short, tool_summary};
use super::{strings, LaunchSpec, ModelChoice, Official, Provider, ReadLine, TeamChannel, TEAM_COMMAND};
use crate::agents::LoginState;
use crate::agents::catalog::connection;
use crate::context::CONTEXT_COMMAND;
use crate::run::events::StreamSignal;
use crate::run::plan::{Card, Plan};
use crate::sys::{proc, resolve::resolve_cli};

pub struct OpenCode;

/// `run --session` can create a missing id, so require the official list to contain it first.
pub fn check_session(cwd: &Path, session: &str) -> Result<(), String> {
    crate::sys::resolve::ensure_paths();
    let cli = resolve_cli("opencode").ok_or("OpenCode CLI를 찾지 못했습니다")?;
    let mut command = Command::new(cli.command);
    command.args(cli.prefix).args(["session", "list", "--format", "json", "--max-count", "10000", STANDALONE]).current_dir(cwd);
    let (status, output, _) = proc::capture(&mut command, Duration::from_secs(30)).map_err(|_| "OpenCode 세션 목록을 확인하지 못했습니다")?;
    if !status.success() || !session_in_list(&output, cwd, session) { return Err("기존 OpenCode 세션을 확인하지 못해 새 세션을 만들지 않았습니다".into()); }
    Ok(())
}

fn session_in_list(output: &str, cwd: &Path, session: &str) -> bool {
    let Some(folder) = cwd.canonicalize().ok() else { return false };
    serde_json::from_str::<Value>(output).ok().and_then(|v| v.as_array().cloned()).is_some_and(|entries| entries.iter().any(|item| {
        item.get("id").and_then(Value::as_str) == Some(session)
            && item.get("directory").and_then(Value::as_str).and_then(|path| Path::new(path).canonicalize().ok()).as_ref() == Some(&folder)
    }))
}

/// 공식 상태 명령의 연결 종류만 확인하며 출력은 저장하지 않는다.
pub fn check_auth() -> Result<(), String> {
    crate::sys::resolve::ensure_paths();
    let cli = resolve_cli("opencode").ok_or("OpenCode CLI를 찾지 못했습니다")?;
    let mut command = Command::new(cli.command);
    command.args(cli.prefix).args(["auth", "list", "--format", "json", STANDALONE]);
    let (status, output, _) = proc::capture(&mut command, Duration::from_secs(30)).map_err(|_| "OpenCode 연결 상태를 확인하지 못했습니다")?;
    if !status.success() { return Err("OpenCode 연결 상태를 확인하지 못했습니다".into()); }
    check_auth_list(&output)
}

pub fn check_auth_list(output: &str) -> Result<(), String> {
    let entries: Value = serde_json::from_str(output).map_err(|_| "OpenCode 연결 상태를 해석하지 못했습니다")?;
    let entries = entries.as_array().ok_or("OpenCode 연결 상태를 해석하지 못했습니다")?;
    for entry in entries {
        let id = entry.get("id").and_then(Value::as_str).ok_or("OpenCode 연결 상태를 해석하지 못했습니다")?.to_ascii_lowercase();
        let connections = entry.get("connections").and_then(Value::as_array).ok_or("OpenCode 연결 상태를 해석하지 못했습니다")?;
        if (id.contains("anthropic") || id.contains("claude")) && connections.iter().any(|connection| connection.get("method").and_then(Value::as_str) != Some("key")) {
            return Err("OpenCode의 Claude 구독 연결은 사용할 수 없습니다. 공식 연결 설정에서 해제해 주세요".into());
        }
    }
    Ok(())
}

/// A private server for this one command instead of the person's background service.
const STANDALONE: &str = "--standalone";

/// The YOLO flag (`opencode run --help`: "Auto-approve permissions that are not explicitly denied").
pub const YOLO: &[&str] = &["--auto"];

impl Provider for OpenCode {
    /// `run` with JSON events and a private server; the model as `provider/model`, the effort as
    /// its variant (`provider/model#high`, `opencode run --help`). OpenCode checks the variant;
    /// without a model there is no variant to name, so the effort is left to the CLI's default.
    fn launch(&self, card: &Card, _plan: &Plan, _team: &TeamChannel, prompt: String, env: BTreeMap<String, String>) -> LaunchSpec {
        let spec = connection("opencode").headless;
        let mut args = strings(spec.fixed);
        if let Some(model) = card.model.as_deref().filter(|m| !m.is_empty()) {
            let model = match card.effort.as_deref().filter(|e| !e.is_empty()) {
                Some(effort) => format!("{model}#{effort}"),
                None => model.to_string(),
            };
            args.extend([spec.model_flag.to_string(), model]);
        }
        LaunchSpec { bin: "opencode".into(), args, stdin: Some(prompt), env }
    }

    fn tool_note(&self) -> Option<String> {
        Some(format!(
            "권한은 이 PC의 OpenCode 설정을 따릅니다. 셸 명령은 {TEAM_COMMAND}·{CONTEXT_COMMAND} 외에는 쓰지 말고(이어 붙이기·파이프·리디렉션 없이), 파일 읽기·쓰기 도구를 우선 쓰세요."
        ))
    }

    fn searches_context(&self) -> bool {
        true
    }

    fn stream_reader(&self) -> ReadLine {
        let mut session = false;
        let mut answer = String::new();
        Box::new(move |data| read_stream(&mut session, &mut answer, data))
    }

    fn yolo_launch(&self, card: &Card, plan: &Plan, team: &TeamChannel, prompt: String, env: BTreeMap<String, String>) -> Option<LaunchSpec> {
        let mut spec = self.launch(card, plan, team, prompt, env);
        spec.args.extend(strings(YOLO));
        Some(spec)
    }

    fn daily_budget(&self) -> bool {
        false
    }

    // No `card_models`: `opencode models` loads project config and plugins in the folder it starts
    // in (#124), so the list comes only from `models::catalog`, which checks that folder first.

    // https://opencode.ai/v2/docs/ (v2 is the npm package @opencode/cli; v1's opencode-ai is another package)
    fn official(&self) -> Official {
        // No Windows installer script ("Windows package managers are not supported"): npm, or the page's zip.
        Official {
            name: "OpenCode",
            npm_package: Some("@opencode/cli"),
            script: "공식 안내(https://opencode.ai/v2/docs/)의 Windows zip을 받거나, Node.js를 설치한 뒤 npm install -g @opencode/cli",
            url: "https://opencode.ai/v2/docs/",
        }
    }

    fn login_args(&self) -> Option<&'static [&'static str]> {
        Some(&["auth", "login", STANDALONE])
    }

    /// The saved integrations, as JSON. Never `auth export`: it prints the secrets.
    fn status_args(&self) -> &'static [&'static str] {
        &["auth", "list", "--format", "json", STANDALONE]
    }

    fn read_login(&self, success: bool, stdout: &str, _stderr: &str) -> Option<LoginState> {
        read_auth_list(success, stdout)
    }
}

/// Project config OpenCode loads on its own: `opencode.json(c)` and `.opencode/` (its config and
/// auto-discovered `.opencode/plugins/`), "from the current directory to the filesystem root"
/// (opencode.ai/v2/docs/config). A plugin's setup runs when it loads (docs/build/plugins/server),
/// whatever the permission rules say, and no documented flag or variable turns this discovery off.
const PROJECT_CONFIG: [&str; 3] = ["opencode.json", "opencode.jsonc", ".opencode"];

/// The first OpenCode project config a run in `cwd` would load, nearest folder first (#37).
/// A name that can't be checked (anything but "not found") counts as found: fail closed.
pub fn project_config(cwd: &Path) -> Option<std::path::PathBuf> {
    cwd.ancestors().flat_map(|dir| PROJECT_CONFIG.map(|name| dir.join(name))).find(|path| match fs::symlink_metadata(path) {
        Ok(_) => !install_folder_only(path),
        Err(e) => e.kind() != io::ErrorKind::NotFound,
    })
}

/// OpenCode's install script puts its binary in `~/.opencode/bin`: a `.opencode` holding only
/// that is not project config. Anything else in it, or a folder that can't be read, still counts.
fn install_folder_only(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == ".opencode")
        && std::fs::read_dir(path).is_ok_and(|entries| entries.into_iter().all(|entry| entry.is_ok_and(|e| e.file_name() == "bin")))
}

/// Why a card without YOLO does not start where `project_config` found something.
pub fn project_config_refusal(found: &Path) -> String {
    format!(
        "{}이 있어 OpenCode 카드를 시작하지 않았습니다 (프로젝트 설정·플러그인이 권한 규칙과 별개로 실행될 수 있음). 그 파일을 치우거나 다른 에이전트를 고르세요",
        found.to_string_lossy()
    )
}

/// `opencode auth list --format json`: integrations, each with its saved connections. Only the
/// count is kept (names and labels can name the account). A Claude sign-in connected to OpenCode
/// is named in the detail: Anthropic does not allow it in third-party apps.
pub fn read_auth_list(success: bool, stdout: &str) -> Option<LoginState> {
    let list = serde_json::from_str::<Value>(stdout.trim()).ok()?;
    let list = list.as_array()?;
    let connections = |entry: &Value| entry.get("connections").and_then(Value::as_array).map_or(0, Vec::len);
    let count: usize = list.iter().map(connections).sum();
    if !success && count == 0 {
        return None;
    }
    let claude = list.iter().any(|entry| {
        let id = entry.get("id").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
        (id.contains("anthropic") || id.contains("claude")) && connections(entry) > 0
    });
    let detail = match (count, claude) {
        (0, _) => "로그인 안 됨 — o agents open-login opencode".to_string(),
        (n, false) => format!("로그인됨 (OpenCode 연결 {n}개)"),
        (n, true) => format!("로그인됨 (OpenCode 연결 {n}개) — 주의: Anthropic(Claude) 연결이 있습니다. Claude 구독 로그인은 약관상 OpenCode에 쓰면 안 됩니다"),
    };
    Some(LoginState { logged_in: Some(count > 0), detail })
}

/// `opencode models` lines: `provider/model`, nothing else.
pub fn parse_models(stdout: &str) -> Vec<ModelChoice> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|line| line.contains('/') && !line.contains(char::is_whitespace))
        .map(|id| ModelChoice { id: id.to_string(), label: id.to_string(), hint: None })
        .collect()
}

/// `opencode run --format json` (v2.1.4, recorded in `crates/o-core/tests/providers.rs`): one
/// event per line, each with `type` and `sessionID`: `step_start`, `tool_use` (a finished tool
/// call), `step_finish` (the step's tokens), `text` (an answer part) and `error`. There is no
/// closing event and the last step's `step_finish` may not come, so every answer text is the
/// card's result so far (the runner keeps the last) and the exit code says whether it ended well.
fn read_stream(session: &mut bool, answer: &mut String, data: &Map<String, Value>) -> Vec<StreamSignal> {
    let mut out = Vec::new();
    if !*session {
        if let Some(id) = data.get("sessionID").and_then(Value::as_str).filter(|id| !id.is_empty()) {
            *session = true;
            out.push(StreamSignal::Session { session_id: id.to_string() });
        }
    }
    let part = data.get("part").and_then(Value::as_object);
    match data.get("type").and_then(Value::as_str) {
        Some("text") => {
            if let Some(text) = part.and_then(|p| p.get("text")).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()) {
                out.push(StreamSignal::Message { text: text.to_string() });
                if !answer.is_empty() { answer.push('\n'); }
                answer.push_str(text);
                out.push(StreamSignal::Final { ok: true, text: answer.clone() });
            }
        }
        Some("tool_use") => {
            if let Some(part) = part {
                let name = part.get("tool").and_then(Value::as_str).unwrap_or("tool");
                let state = part.get("state").and_then(Value::as_object);
                let input = state.and_then(|s| s.get("input"));
                let mut summary = tool_summary(input);
                if summary.is_empty() {
                    let path = input.and_then(|i| i.get("path").or_else(|| i.get("filePath"))).and_then(Value::as_str);
                    summary = path.map(short).unwrap_or_default();
                }
                let failed = state.and_then(|s| s.get("status")).and_then(Value::as_str) == Some("error");
                let call = summary.clone();
                if failed {
                    summary = short(&format!("거부·실패 {summary}"));
                }
                out.push(StreamSignal::Tool { name: name.to_string(), summary });
                if failed {
                    let error = state.and_then(|s| s.get("error")).map(crate::sys::js::js_string).unwrap_or_default();
                    out.push(StreamSignal::ToolError { name: name.to_string(), summary: call, error: error_text(&error) });
                }
            }
        }
        Some("step_finish") => {
            if let Some(tokens) = part.and_then(|p| p.get("tokens")).and_then(Value::as_object) {
                let cache = tokens.get("cache").and_then(Value::as_object);
                out.push(StreamSignal::Usage {
                    input: num(tokens.get("input")) + num(cache.and_then(|c| c.get("write"))),
                    cached: num(cache.and_then(|c| c.get("read"))),
                    output: num(tokens.get("output")) + num(tokens.get("reasoning")),
                    complete: super::stream::reported(&[tokens.get("input"), cache.and_then(|c| c.get("write")), cache.and_then(|c| c.get("read")), tokens.get("output"), tokens.get("reasoning")]),
                });
            }
        }
        Some("error") => {
            let error = data.get("error");
            let message = error.and_then(|e| e.get("message")).and_then(Value::as_str).unwrap_or_default();
            let kind = error.and_then(|e| e.get("type")).and_then(Value::as_str).unwrap_or_default();
            let text = if message.is_empty() { kind.to_string() } else { message.to_string() };
            if is_limit_text(&format!("{kind} {message}")) {
                out.push(StreamSignal::Limit { until: String::new() });
            }
            out.push(StreamSignal::Final { ok: false, text: if text.is_empty() { "OpenCode 오류".into() } else { text } });
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod session_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_an_existing_session_in_the_workspace_passes() {
        let cwd = std::env::temp_dir().canonicalize().unwrap();
        let list = json!([{ "id": "ses_123", "directory": cwd }]).to_string();
        assert!(session_in_list(&list, &cwd, "ses_123"));
        assert!(!session_in_list(&list, &cwd, "ses_missing"));
        assert!(!session_in_list("{}", &cwd, "ses_123"));
    }

    #[test]
    fn project_config_is_refused_before_the_cli_starts() {
        let root = std::env::temp_dir().join(format!("o-opencode-config-{}", std::process::id()));
        let project = root.join("project");
        fs::create_dir_all(&project).unwrap();
        fs::write(root.join("opencode.json"), "{}").unwrap();
        assert_eq!(project_config(&project), Some(root.join("opencode.json")));
        fs::remove_file(root.join("opencode.json")).unwrap();
        fs::remove_dir(project).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn the_install_folder_is_not_project_config() {
        let root = std::env::temp_dir().join(format!("o-opencode-install-{}", std::process::id()));
        let project = root.join("project");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(root.join(".opencode").join("bin")).unwrap();
        assert!(project_config(&project).is_none_or(|found| !found.starts_with(&root)));
        fs::create_dir_all(root.join(".opencode").join("plugin")).unwrap();
        assert_eq!(project_config(&project), Some(root.join(".opencode")));
        fs::remove_dir_all(root).unwrap();
    }
}
