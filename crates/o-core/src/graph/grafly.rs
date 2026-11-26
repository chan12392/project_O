//! Non-LLM grafly operations; never invoke its Deep, vision or local Brain modes.
use std::{ffi::OsStr, io::Read, path::{Path, PathBuf}, process::{Command, ExitStatus, Stdio}, thread, time::{Duration, Instant}};
use serde::Serialize;
use serde_json::{json, Value};
use crate::sys::{proc::Contained, resolve::{extra_paths, resolve_in, CliCommand}};

const CHECK_ARGS: &[&str] = &["check", "--json", "--read-only"];

fn build_args(project: &str) -> [&str; 2] {
    ["build", project]
}

fn ask_args(query: &str) -> [&str; 5] {
    ["ask", "--json", "--read-only", "--", query]
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub installed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

fn bundled_cli(dir: &Path) -> Option<CliCommand> {
    let package = dir.join("grafly");
    let node = package.join(format!("node{}", std::env::consts::EXE_SUFFIX));
    let script = package.join("dist/entry.js");
    (node.is_file() && script.is_file()).then(|| CliCommand {
        command: node,
        prefix: vec![script.to_string_lossy().into_owned()],
    })
}

fn cli_from(exe_dir: Option<&Path>, path: &OsStr, extra: impl IntoIterator<Item = PathBuf>) -> Option<CliCommand> {
    if let Some(cli) = exe_dir.and_then(bundled_cli) {
        return Some(cli);
    }
    let bundled_shim = exe_dir.map(|dir| dir.join("grafly.cmd"));
    resolve_in("grafly", path, extra, bundled_shim.as_deref())
}

fn cli() -> Option<CliCommand> {
    let exe = std::env::current_exe().ok();
    let exe_dir = exe.as_deref().and_then(Path::parent);
    if let Some(cli) = exe_dir.and_then(bundled_cli) {
        return Some(cli);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    cli_from(exe_dir, &path, extra_paths())
}

fn command(args: &[&str], project: Option<&str>) -> Result<Command, String> {
    let cli = cli().ok_or("grafly가 설치되어 있지 않습니다")?;
    Ok(command_for(cli, args, project))
}

fn command_for(cli: CliCommand, args: &[&str], project: Option<&str>) -> Command {
    let mut command = Command::new(cli.command);
    command.args(cli.prefix).args(args);
    if let Some(project) = project { command.current_dir(project); }
    command
        .env("GRAFLY_NO_AUTO_INDEX", "1")
        .env("GRAFLY_NO_AUTO_DEEP", "1")
        .env("GRAFLY_NO_BRAIN", "1");
    command
}

fn run(args: &[&str], project: Option<&str>, timeout: Duration) -> Result<(bool, String, String), String> {
    let (status, out, err) = capture(&mut command(args, project)?, timeout)?;
    Ok((status.success(), out, err))
}

pub(super) fn capture(command: &mut Command, timeout: Duration) -> Result<(ExitStatus, String, String), String> {
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = Contained::spawn(command).map_err(|e| format!("실행 실패: {e}"))?;
    let child_stdout = child.child.stdout.take().ok_or("출력 파이프 없음")?;
    let child_stderr = child.child.stderr.take().ok_or("오류 파이프 없음")?;
    let out = thread::spawn(move || bounded_output(child_stdout));
    let err = thread::spawn(move || bounded_output(child_stderr));
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
            Ok(None) => return Err("실패 (시간 초과)".into()),
            Err(e) => return Err(format!("실행 실패: {e}")),
        }
    };
    drop(child);
    let out = out.join().map_err(|_| "출력 읽기 실패")??;
    let err = err.join().map_err(|_| "오류 출력 읽기 실패")??;
    Ok((status, out, err))
}

fn bounded_output(mut pipe: impl Read) -> Result<String, String> {
    const MAX_OUTPUT: u64 = 16 * 1024 * 1024;
    let mut bytes = Vec::new();
    pipe.by_ref().take(MAX_OUTPUT + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    let _ = std::io::copy(&mut pipe, &mut std::io::sink());
    if bytes.len() as u64 > MAX_OUTPUT { return Err("프로세스 출력이 16 MiB를 넘었습니다".into()); }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn success(outcome: (bool, String, String)) -> Result<String, String> {
    let (ok, out, err) = outcome;
    if ok { Ok(out) } else { Err(format!("grafly 실행 실패: {}", if err.trim().is_empty() { out.trim() } else { err.trim() })) }
}

pub fn status() -> Status {
    static STATUS: std::sync::OnceLock<Status> = std::sync::OnceLock::new();
    STATUS.get_or_init(status_uncached).clone()
}

fn status_uncached() -> Status {
    if cli().is_none() { return Status { installed: false, version: None }; }
    match run(&["--version"], None, Duration::from_secs(10)) {
        Ok((true, out, _)) => Status { installed: true, version: out.lines().next().map(str::to_owned) },
        _ => Status { installed: true, version: None },
    }
}

pub fn build(home: &Path, project: &str) -> Result<Value, String> {
    super::check_project(home, project)?;
    let (ok, out, err) = run(&build_args(project), Some(project), Duration::from_secs(600))?;
    let output = if err.trim().is_empty() { out } else { format!("{out}\n{err}") };
    let lines: Vec<_> = output.lines().collect();
    Ok(json!({"ok": ok, "output": lines[lines.len().saturating_sub(20)..].join("\n")}))
}

pub fn check(home: &Path, project: &str) -> Result<Value, String> {
    super::check_project(home, project)?;
    let (ok, out, err) = run(CHECK_ARGS, Some(project), Duration::from_secs(60))?;
    let value: Value = serde_json::from_str(&out).map_err(|e| format!("grafly check: {e}: {err}"))?;
    Ok(json!({"fresh": ok, "result": value}))
}

pub fn ask(home: &Path, project: &str, query: &str) -> Result<Value, String> {
    super::check_project(home, project)?;
    if query.trim().is_empty() { return Err("검색어가 비었습니다".into()); }
    let out = success(run(&ask_args(query), Some(project), Duration::from_secs(60))?)?;
    serde_json::from_str(&out).map_err(|e| format!("grafly ask: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_command_reports_output_and_preserves_status() {
        assert_eq!(success((true, "answer".into(), String::new())).unwrap(), "answer");
        assert!(success((false, "".into(), "problem".into())).unwrap_err().contains("problem"));
    }
    #[test]
    fn empty_query_is_rejected() {
        let home = std::env::temp_dir().join("o-graph-empty-query-home");
        assert!(ask(&home, ".", "").is_err());
    }
    #[test]
    fn command_keeps_query_one_argument_and_disables_auto_deep_and_local_brain() {
        let cli = CliCommand { command: "grafly".into(), prefix: vec![] };
        let ask_cmd = command_for(cli.clone(), &ask_args("a; b"), None);
        let args: Vec<_> = ask_cmd.get_args().map(|v| v.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["ask", "--json", "--read-only", "--", "a; b"]);

        let check_cmd = command_for(cli.clone(), CHECK_ARGS, Some("."));
        let check_args: Vec<_> = check_cmd.get_args().map(|v| v.to_string_lossy().into_owned()).collect();
        assert_eq!(check_args, ["check", "--json", "--read-only"]);

        let build_cmd = command_for(cli, &build_args("."), Some("."));
        let build_args_vec: Vec<_> = build_cmd.get_args().map(|v| v.to_string_lossy().into_owned()).collect();
        assert_eq!(build_args_vec, ["build", "."]);
        assert!(!build_args_vec.iter().any(|arg| arg == "--deep" || arg == "--vision"));

        for cmd in [&ask_cmd, &check_cmd, &build_cmd] {
            for key in ["GRAFLY_NO_AUTO_INDEX", "GRAFLY_NO_AUTO_DEEP", "GRAFLY_NO_BRAIN"] {
                assert!(cmd.get_envs().any(|(k, v)| k == key && v.is_some_and(|v| v == "1")), "missing {key}");
            }
            assert!(!cmd.get_envs().any(|(k, v)| k == "OPENAI_API_KEY" && v.is_none()));
        }
    }
    #[test]
    fn bundled_cli_requires_both_node_and_entry_and_uses_the_bundled_node() {
        let dir = std::env::temp_dir().join(format!("o-grafly-bundle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let package = dir.join("grafly");
        std::fs::create_dir_all(package.join("dist")).unwrap();
        let node = package.join(format!("node{}", std::env::consts::EXE_SUFFIX));
        let entry = package.join("dist/entry.js");
        std::fs::write(&entry, "").unwrap();
        assert!(bundled_cli(&dir).is_none());
        std::fs::write(&node, "").unwrap();
        let cli = bundled_cli(&dir).unwrap();
        assert_eq!(cli.command, node);
        assert_eq!(cli.prefix, [entry.to_string_lossy().into_owned()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn incomplete_bundle_skips_own_shim_and_falls_back_to_path_grafly() {
        let root = std::env::temp_dir().join(format!("o-grafly-fallback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let install_dir = root.join("install");
        let fallback_dir = root.join("fallback");
        let node_dir = root.join("node");
        std::fs::create_dir_all(install_dir.join("grafly/dist")).unwrap();
        std::fs::create_dir_all(&fallback_dir).unwrap();
        std::fs::create_dir_all(&node_dir).unwrap();

        // Install dir sits first on PATH (as `own_folder_first_on_path` arranges) and holds `grafly.cmd`.
        std::fs::write(
            install_dir.join("grafly.cmd"),
            "@echo off\r\n\"%~dp0grafly\\node.exe\" \"%~dp0grafly\\dist\\entry.js\" %*\r\n",
        )
        .unwrap();

        let bundled_pkg = install_dir.join("grafly");
        let bundled_node = bundled_pkg.join(format!("node{}", std::env::consts::EXE_SUFFIX));
        let bundled_entry = bundled_pkg.join("dist/entry.js");
        let global_node = node_dir.join(format!("node{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&global_node, "").unwrap();

        let expected_fallback = if cfg!(windows) {
            let entry = fallback_dir.join(r"node_modules\grafly\dist\entry.js");
            std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
            std::fs::write(&entry, "").unwrap();
            std::fs::write(
                fallback_dir.join("grafly.cmd"),
                "@echo off\r\n\"%dp0%\\node_modules\\grafly\\dist\\entry.js\" %*\r\n",
            )
            .unwrap();
            CliCommand {
                command: global_node.clone(),
                prefix: vec![entry.to_string_lossy().into_owned()],
            }
        } else {
            let bin = fallback_dir.join("grafly");
            std::fs::write(&bin, "#!/bin/sh\nexit 0\n").unwrap();
            CliCommand { command: bin, prefix: Vec::new() }
        };

        let path = std::env::join_paths([&install_dir, &fallback_dir, &node_dir]).unwrap();

        // 1. Missing bundled node (entry.js and grafly.cmd still present): must fall back to PATH grafly.
        std::fs::write(&bundled_entry, "").unwrap();
        assert_eq!(cli_from(Some(&install_dir), &path, []), Some(expected_fallback.clone()));

        // 2. Missing bundled entry.js (node and grafly.cmd still present): must also fall back to PATH grafly.
        std::fs::remove_file(&bundled_entry).unwrap();
        std::fs::write(&bundled_node, "").unwrap();
        assert_eq!(cli_from(Some(&install_dir), &path, []), Some(expected_fallback));

        // 3. Complete bundle takes precedence over PATH grafly.
        std::fs::write(&bundled_entry, "").unwrap();
        assert_eq!(
            cli_from(Some(&install_dir), &path, []),
            Some(CliCommand {
                command: bundled_node,
                prefix: vec![bundled_entry.to_string_lossy().into_owned()],
            })
        );
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn output_read_is_bounded() {
        assert_eq!(bounded_output(&b"ok"[..]).unwrap(), "ok");
        assert!(bounded_output(std::io::repeat(0).take(16 * 1024 * 1024 + 1)).is_err());
    }
}
