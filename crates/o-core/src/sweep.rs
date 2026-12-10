//! 정리 (ADR-0054): merged work branches and worktrees that finished work left behind, found and
//! removed the way O_harness does it (branch_sweep, workers_cleanup, orca_cleanup).
//!
//! - A **worktree** goes when it is a linked worktree, clean, unused for an hour, not on a
//!   protected or personal branch, not a live O run's checkout, and its commit is already in a
//!   merge target (origin's default branch, test_2, test_1 or staging) or is the head of a merged
//!   pull request. Ignored files git would delete with it (other than build output and the
//!   rebuildable grafly index) are moved to the archive folder first.
//! - A **branch** goes when it is checked out nowhere, origin no longer has it, it was unused for
//!   an hour, and its tip is in a merge target or heads a merged pull request (squash merges too).
//!   Deletion is compare-and-delete: a branch that moved since the check stays.
//! - `archive_branch` drops one branch that is not merged after saving the commits origin lacks
//!   as a verified bundle in the archive folder, with a restore line.
//!
//! Nothing is removed without `apply`; the default is a preview.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::run::store::{resolved_path, run_is_live, user_home};
use crate::sys::proc;

/// A branch touched within the hour may be about to get a worktree.
pub const BRANCH_IDLE_SECS: u64 = 3600;
/// A worktree whose HEAD moved within the hour may still be in use.
pub const WORKTREE_IDLE_SECS: u64 = 3600;
/// Besides origin's default branch, work merged into these counts as merged.
const MERGE_BRANCHES: [&str; 3] = ["origin/test_2", "origin/test_1", "origin/staging"];
/// Long-lived branches that are never swept, besides the protected and personal ones.
const KEEP_BRANCHES: [&str; 4] = ["main", "master", "staging", "develop"];
const PULL_LIMIT: &str = "500";
/// Ignored output git may drop with a worktree: it is rebuilt from source.
const DISPOSABLE_DIRS: [&str; 36] = [
    "node_modules", "bower_components", ".pnpm-store", ".yarn", "dist", "build", "out", ".next", ".nuxt",
    ".svelte-kit", ".angular", ".expo", ".output", ".vite", ".turbo", ".parcel-cache", ".cache", "target",
    ".gradle", ".dart_tool", "Pods", "vendor", "_build", ".terraform", "DerivedData", ".build", ".venv",
    "venv", "__pycache__", ".pytest_cache", ".mypy_cache", ".ruff_cache", ".tox", "coverage", ".nyc_output", ".grafly",
];
const DISPOSABLE_FILES: [&str; 4] = [".DS_Store", "Thumbs.db", "desktop.ini", ".eslintcache"];
const DISPOSABLE_SUFFIXES: [&str; 4] = [".pyc", ".pyo", ".tsbuildinfo", ".log"];

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// "worktree" or "branch".
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// "planned", "removed", "deleted" or "skipped".
    pub result: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Where the work landed: a merge target or a merged pull request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merged: Option<String>,
    /// Ignored files moved to the archive folder (or to be moved, in a preview).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub preserved: Vec<String>,
}

impl Item {
    fn new(kind: &str, path: Option<String>, branch: Option<String>) -> Item {
        Item { kind: kind.into(), path, branch, result: "skipped".into(), reason: None, merged: None, preserved: Vec::new() }
    }
    fn skip(mut self, reason: impl Into<String>) -> Item {
        self.result = "skipped".into();
        self.reason = Some(reason.into());
        self
    }
    fn done(mut self, result: &str) -> Item {
        self.result = result.into();
        self
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoReport {
    pub repo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub items: Vec<Item>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub applied: bool,
    pub repos: Vec<RepoReport>,
    /// The folder this run moved files and bundles into, when it did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive: Option<String>,
    /// The `delete` folder the archive went into, when this sweep had to make it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made_delete_folder: Option<String>,
}

fn git_command(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    command.current_dir(dir).args(args).env("LC_ALL", "C");
    proc::hide_window(&mut command);
    command
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = git_command(dir, args).output().map_err(|e| format!("git을 실행하지 못했습니다: {e}"))?;
    if !out.status.success() {
        let message = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let first = args.first().copied().unwrap_or_default();
        return Err(if message.is_empty() { format!("git {first} 실패") } else { message });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

/// The exit code alone (merge-base --is-ancestor, show-ref --quiet).
fn git_code(dir: &Path, args: &[&str]) -> Option<i32> {
    git_command(dir, args).output().ok().and_then(|out| out.status.code())
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Seconds since the reference last moved by its reflog; no reflog counts as long idle.
fn idle_secs(dir: &Path, reference: &str) -> u64 {
    let stamp = git(dir, &["reflog", "-1", "--date=unix", "--format=%gd", reference]).unwrap_or_default();
    let moved = stamp.split_once('{').and_then(|(_, rest)| rest.split_once('}')).and_then(|(n, _)| n.parse::<u64>().ok());
    moved.map_or(u64::MAX, |at| now_secs().saturating_sub(at))
}

/// Never swept: the protected branches, the personal ones and the usual long-lived names.
pub fn kept_branch(name: &str) -> bool {
    KEEP_BRANCHES.contains(&name) || o_guard::PERSONAL_BRANCHES.contains(&name) || o_guard::rules::READ_ONLY_BRANCHES.contains(&name)
}

fn remote_exists(repo: &Path, reference: &str) -> bool {
    git_code(repo, &["show-ref", "--verify", "--quiet", &format!("refs/remotes/{reference}")]) == Some(0)
}

/// origin's default branch (or origin/main, origin/master) and the integration branches it has.
pub fn merge_targets(repo: &Path) -> Vec<String> {
    let mut targets = Vec::new();
    match git(repo, &["rev-parse", "--abbrev-ref", "origin/HEAD"]) {
        Ok(head) if !head.is_empty() && head != "origin/HEAD" => targets.push(head),
        _ => targets.extend(["origin/main", "origin/master"].into_iter().find(|r| remote_exists(repo, r)).map(String::from)),
    }
    for reference in MERGE_BRANCHES {
        if !targets.iter().any(|t| t == reference) && remote_exists(repo, reference) {
            targets.push(reference.to_string());
        }
    }
    targets
}

fn is_ancestor(repo: &Path, commit: &str, target: &str) -> bool {
    git_code(repo, &["merge-base", "--is-ancestor", commit, target]) == Some(0)
}

/// Head commit to number of origin's merged pull requests; empty off GitHub, without gh, or when
/// gh fails (then no branch counts as merged by a pull request).
fn merged_pull_heads(repo: &Path) -> HashMap<String, u64> {
    let url = git(repo, &["remote", "get-url", "origin"]).unwrap_or_default();
    if !url.contains("github.com") {
        return HashMap::new();
    }
    let mut command = Command::new("gh");
    command.current_dir(repo).args(["pr", "list", "-R", url.as_str(), "--state", "merged", "--limit", PULL_LIMIT, "--json", "number,headRefOid"]);
    proc::hide_window(&mut command);
    let Ok(out) = command.output() else { return HashMap::new() };
    if !out.status.success() {
        return HashMap::new();
    }
    let Ok(pulls) = serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout) else { return HashMap::new() };
    pulls.iter().filter_map(|pull| Some((pull.get("headRefOid")?.as_str()?.to_string(), pull.get("number")?.as_u64()?))).collect()
}

/// Where the commit landed: the first merge target holding it, else the merged pull request it heads.
fn landed(repo: &Path, commit: &str, targets: &[String], pulls: &HashMap<String, u64>) -> Option<String> {
    targets.iter().find(|target| is_ancestor(repo, commit, target)).cloned()
        .or_else(|| pulls.get(commit).map(|number| format!("PR #{number}")))
}

fn disposable(entry: &str) -> bool {
    let directory = entry.ends_with('/');
    let mut parts: Vec<&str> = entry.split('/').filter(|p| !p.is_empty()).collect();
    let name = parts.pop().unwrap_or_default();
    if parts.iter().any(|p| DISPOSABLE_DIRS.contains(p)) {
        return true;
    }
    if directory {
        return DISPOSABLE_DIRS.contains(&name);
    }
    DISPOSABLE_FILES.contains(&name) || DISPOSABLE_SUFFIXES.iter().any(|s| name.ends_with(s))
}

/// The key in `<O home>/settings.json` for where sweeps move things before deleting them.
pub const DELETE_FOLDER_KEY: &str = "deleteFolder";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeleteFolderReport {
    /// Where the next sweep moves files and bundles.
    pub path: String,
    /// The folder used when none is set: the Desktop's `delete` folder.
    pub default: String,
    /// Whether the person chose `path` (Settings → 일반, `o sweep --delete-folder`).
    pub custom: bool,
    /// Whether the folder is there yet; a sweep makes it when it first moves something.
    pub exists: bool,
}

/// Desktop/delete, or `<O home>-archive` beside O's state folder on a machine with no Desktop.
pub fn default_delete_folder(home: &Path) -> PathBuf {
    let desktop = user_home().join("Desktop");
    if desktop.is_dir() {
        desktop.join("delete")
    } else {
        let name = home.file_name().map_or_else(|| "project_O".to_string(), |n| n.to_string_lossy().into_owned());
        home.with_file_name(format!("{name}-archive"))
    }
}

fn chosen_delete_folder(home: &Path) -> Option<PathBuf> {
    let value = crate::usage::budget::read_settings(home).get(DELETE_FOLDER_KEY)?.as_str()?.trim().to_string();
    let path = PathBuf::from(value);
    path.is_absolute().then_some(path)
}

/// The delete folder: the person's choice when it is a full path, else [`default_delete_folder`].
pub fn delete_folder(home: &Path) -> PathBuf {
    chosen_delete_folder(home).unwrap_or_else(|| default_delete_folder(home))
}

pub fn delete_folder_report(home: &Path) -> DeleteFolderReport {
    let path = delete_folder(home);
    DeleteFolderReport {
        exists: path.is_dir(),
        path: path.to_string_lossy().into_owned(),
        default: default_delete_folder(home).to_string_lossy().into_owned(),
        custom: chosen_delete_folder(home).is_some(),
    }
}

/// Saves the delete folder; `None` or an empty path goes back to the default. The path must be
/// full, and not inside O's state folder (whose contents O manages itself).
pub fn set_delete_folder(home: &Path, path: Option<&str>) -> Result<DeleteFolderReport, String> {
    let value = match path.map(str::trim).filter(|p| !p.is_empty()) {
        None => serde_json::Value::Null,
        Some(p) => {
            let chosen = PathBuf::from(p);
            if !chosen.is_absolute() {
                return Err(format!("delete 폴더는 전체 경로로 적습니다: {p}"));
            }
            if chosen.starts_with(home) {
                return Err(format!("O 상태 폴더 안에는 둘 수 없습니다: {p}"));
            }
            serde_json::Value::from(chosen.to_string_lossy().into_owned())
        }
    };
    crate::usage::budget::write_setting(home, DELETE_FOLDER_KEY, value)?;
    Ok(delete_folder_report(home))
}

/// Ignored files in a worktree that are not rebuildable output: git would delete them with it.
pub fn keep_worthy_ignored(path: &Path) -> Result<Vec<String>, String> {
    let listed = git(path, &["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory", "--no-empty-directory"])?;
    let mut entries: Vec<String> = listed.split('\0').filter(|e| !e.is_empty() && !disposable(e)).map(String::from).collect();
    entries.sort();
    Ok(entries)
}

/// The archive folder: <delete folder>/project_O-sweep-<time>; see [`delete_folder`]. Made when first needed; a `delete` folder that wasn't there is made too and
/// named in the report.
pub struct Archive {
    root: PathBuf,
    made: bool,
    made_base: bool,
}

impl Archive {
    pub fn new(home: &Path) -> Archive {
        let base = delete_folder(home);
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        Archive { root: base.join(format!("project_O-sweep-{stamp}")), made: false, made_base: false }
    }
    fn folder(&mut self, name: &str) -> Result<PathBuf, String> {
        let mut target = self.root.join(name);
        let mut n = 1;
        while target.exists() {
            target = self.root.join(format!("{name}.{n}"));
            n += 1;
        }
        if !self.made && self.root.parent().is_some_and(|base| !base.exists()) {
            self.made_base = true;
        }
        fs::create_dir_all(&target).map_err(|e| format!("보관 폴더를 만들지 못했습니다: {e}"))?;
        self.made = true;
        Ok(target)
    }
    pub fn used(&self) -> Option<String> {
        self.made.then(|| self.root.to_string_lossy().into_owned())
    }
    /// The `delete` folder, when this archive had to make it.
    pub fn made_base(&self) -> Option<String> {
        self.made_base.then(|| self.root.parent().map(|p| p.to_string_lossy().into_owned())).flatten()
    }
}

fn copy_all(source: &Path, target: &Path) -> std::io::Result<()> {
    let meta = fs::symlink_metadata(source)?;
    if meta.is_dir() {
        fs::create_dir_all(target)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_all(&entry.path(), &target.join(entry.file_name()))?;
        }
    } else {
        fs::copy(source, target)?;
    }
    Ok(())
}

/// Moves a file or folder: a rename, or a copy then removal across drives.
fn move_path(source: &Path, target: &Path) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if fs::rename(source, target).is_ok() {
        return Ok(());
    }
    copy_all(source, target).map_err(|e| format!("{} 보관 실패: {e}", source.display()))?;
    let removed = if source.is_dir() { fs::remove_dir_all(source) } else { fs::remove_file(source) };
    removed.map_err(|e| format!("{} 원본 정리 실패: {e}", source.display()))
}

struct Linked {
    path: PathBuf,
    head: String,
    branch: Option<String>,
    locked: bool,
    prunable: bool,
}

fn linked_worktrees(repo: &Path) -> Result<Vec<Linked>, String> {
    let listed = git(repo, &["worktree", "list", "--porcelain"])?;
    let mut all = Vec::new();
    for block in listed.split("\n\n") {
        let mut linked = Linked { path: PathBuf::new(), head: String::new(), branch: None, locked: false, prunable: false };
        for line in block.lines() {
            if let Some(path) = line.strip_prefix("worktree ") {
                linked.path = PathBuf::from(path);
            } else if let Some(head) = line.strip_prefix("HEAD ") {
                linked.head = head.to_string();
            } else if let Some(branch) = line.strip_prefix("branch refs/heads/") {
                linked.branch = Some(branch.to_string());
            } else if line.starts_with("locked") {
                linked.locked = true;
            } else if line.starts_with("prunable") {
                linked.prunable = true;
            }
        }
        if !linked.path.as_os_str().is_empty() {
            all.push(linked);
        }
    }
    // The first entry is the main worktree.
    Ok(all.into_iter().skip(1).collect())
}

/// The O run whose isolated checkout this is (<state>-worktrees/<run>/<n>).
fn o_run_of(home: &Path, path: &Path) -> Option<String> {
    let name = home.file_name()?.to_string_lossy().into_owned();
    let parent = PathBuf::from(resolved_path(&home.with_file_name(format!("{name}-worktrees")).to_string_lossy()));
    let path = PathBuf::from(resolved_path(&path.to_string_lossy()));
    let run = path.strip_prefix(&parent).ok()?.components().next()?;
    Some(run.as_os_str().to_string_lossy().into_owned())
}

/// Compare-and-delete a local branch: one that moved since the tip was read stays.
fn delete_branch(repo: &Path, branch: &str, tip: &str) -> Result<(), String> {
    git(repo, &["update-ref", "-d", &format!("refs/heads/{branch}"), tip]).map(|_| ())
}

fn sweep_worktrees(home: &Path, repo: &Path, apply: bool, targets: &[String], pulls: &HashMap<String, u64>, archive: &mut Archive) -> Result<Vec<Item>, String> {
    let mut items = Vec::new();
    for linked in linked_worktrees(repo)? {
        let shown = linked.path.to_string_lossy().into_owned();
        let item = Item::new("worktree", Some(shown.clone()), linked.branch.clone());
        if linked.locked {
            items.push(item.skip("잠긴 워크트리"));
            continue;
        }
        if linked.prunable || !linked.path.is_dir() {
            if apply {
                git(repo, &["worktree", "prune"])?;
                items.push(Item { reason: Some("폴더가 이미 없어 기록만 정리".into()), ..item.done("removed") });
            } else {
                items.push(Item { reason: Some("폴더가 이미 없음(기록만 정리)".into()), ..item.done("planned") });
            }
            continue;
        }
        if linked.branch.as_deref().is_some_and(kept_branch) {
            items.push(item.skip("보호·개인·장기 브랜치"));
            continue;
        }
        if let Some(run) = o_run_of(home, &linked.path) {
            if run_is_live(home, &run) {
                items.push(item.skip(format!("O 실행 {run}이 아직 진행 중")));
                continue;
            }
        }
        match git(&linked.path, &["status", "--porcelain"]) {
            Ok(status) if !status.is_empty() => {
                items.push(item.skip("커밋하지 않은 변경이 있음"));
                continue;
            }
            Err(error) => {
                items.push(item.skip(format!("상태 확인 실패: {error}")));
                continue;
            }
            Ok(_) => {}
        }
        let idle = idle_secs(&linked.path, "HEAD");
        if idle < WORKTREE_IDLE_SECS {
            items.push(item.skip(format!("{}분 전에 사용됨", idle / 60)));
            continue;
        }
        if targets.is_empty() {
            items.push(item.skip("origin의 병합 대상 브랜치를 찾지 못함"));
            continue;
        }
        let Some(merged) = landed(repo, &linked.head, targets, pulls) else {
            items.push(item.skip(format!("{}에 없는 커밋이 있음", targets.join("·"))));
            continue;
        };
        let keep = match keep_worthy_ignored(&linked.path) {
            Ok(keep) => keep,
            Err(error) => {
                items.push(item.skip(format!("무시된 파일 확인 실패: {error}")));
                continue;
            }
        };
        let item = Item { merged: Some(merged), preserved: keep.clone(), ..item };
        if !apply {
            items.push(item.done("planned"));
            continue;
        }
        if !keep.is_empty() {
            let name = linked.path.file_name().map_or_else(|| "worktree".to_string(), |n| n.to_string_lossy().into_owned());
            let folder = match archive.folder(&name) {
                Ok(folder) => folder,
                Err(error) => {
                    items.push(item.skip(error));
                    continue;
                }
            };
            let moved = keep.iter().map(|entry| entry.trim_end_matches('/')).find_map(|entry| move_path(&linked.path.join(entry), &folder.join(entry)).err());
            if let Some(error) = moved {
                items.push(item.skip(error));
                continue;
            }
        }
        // Index caches nest past Windows' 260-character limit.
        if let Err(error) = git(repo, &["-c", "core.longpaths=true", "worktree", "remove", shown.as_str()]) {
            items.push(item.skip(format!("워크트리 제거 실패: {error}")));
            continue;
        }
        let mut item = item.done("removed");
        if let Some(branch) = &linked.branch {
            if let Err(error) = delete_branch(repo, branch, &linked.head) {
                item.reason = Some(format!("브랜치는 남김: {error}"));
            }
        }
        items.push(item);
    }
    Ok(items)
}

fn sweep_branches(repo: &Path, apply: bool, targets: &[String], pulls: &HashMap<String, u64>) -> Result<Vec<Item>, String> {
    let checked: HashSet<String> = git(repo, &["worktree", "list", "--porcelain"])?
        .lines()
        .filter_map(|l| l.strip_prefix("branch refs/heads/"))
        .map(String::from)
        .collect();
    let on_origin: HashSet<String> = git(repo, &["ls-remote", "--heads", "origin"])
        .map_err(|e| format!("origin 브랜치 목록을 읽지 못했습니다: {e}"))?
        .lines()
        .filter_map(|l| l.split_once("refs/heads/").map(|(_, b)| b.to_string()))
        .collect();
    let mut items = Vec::new();
    for line in git(repo, &["for-each-ref", "--format=%(objectname) %(refname:short)", "refs/heads"])?.lines() {
        let Some((tip, branch)) = line.split_once(' ') else { continue };
        if kept_branch(branch) || checked.contains(branch) || on_origin.contains(branch) {
            continue;
        }
        let item = Item::new("branch", None, Some(branch.to_string()));
        let idle = idle_secs(repo, &format!("refs/heads/{branch}"));
        if idle < BRANCH_IDLE_SECS {
            items.push(item.skip(format!("{}분 전에 사용됨", idle / 60)));
            continue;
        }
        let Some(merged) = landed(repo, tip, targets, pulls) else {
            items.push(item.skip("병합 대상에도, 병합된 PR에도 없는 커밋 (보관 후 삭제: o sweep --archive)"));
            continue;
        };
        let item = Item { merged: Some(merged), ..item };
        if !apply {
            items.push(item.done("planned"));
        } else if let Err(error) = delete_branch(repo, branch, tip) {
            items.push(item.skip(error));
        } else {
            items.push(item.done("deleted"));
        }
    }
    Ok(items)
}

/// One repository: fetch, then worktrees, then the branches they freed.
pub fn sweep_repo(home: &Path, repo: &Path, apply: bool, archive: &mut Archive) -> RepoReport {
    let mut report = RepoReport { repo: repo.to_string_lossy().into_owned(), error: None, items: Vec::new() };
    // Offline still sweeps against the remote refs already fetched.
    let _ = git(repo, &["fetch", "--quiet", "--prune", "origin"]);
    let targets = merge_targets(repo);
    let pulls = merged_pull_heads(repo);
    match sweep_worktrees(home, repo, apply, &targets, &pulls, archive) {
        Ok(items) => report.items.extend(items),
        Err(error) => report.error = Some(error),
    }
    if targets.is_empty() {
        report.error.get_or_insert_with(|| "origin의 병합 대상 브랜치를 찾지 못해 브랜치는 보지 않았습니다".into());
        return report;
    }
    match sweep_branches(repo, apply, &targets, &pulls) {
        Ok(items) => report.items.extend(items),
        Err(error) => {
            report.error.get_or_insert(error);
        }
    }
    report
}

/// The main checkout of the repository holding the path.
pub fn repo_root(path: &Path) -> Option<PathBuf> {
    let common = PathBuf::from(git(path, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).ok()?);
    if common.file_name().is_some_and(|n| n == ".git") { common.parent().map(Path::to_path_buf) } else { None }
}

/// The registered O projects that are Git repositories, one entry per repository.
pub fn known_repos(home: &Path) -> Vec<PathBuf> {
    let Ok(listing) = crate::projects::list(home, &user_home()) else { return Vec::new() };
    let mut seen = HashSet::new();
    listing
        .projects
        .iter()
        .filter(|p| !p.missing)
        .filter_map(|p| repo_root(Path::new(&p.path)))
        .filter(|root| seen.insert(resolved_path(&root.to_string_lossy()).to_lowercase()))
        .collect()
}

pub fn run(home: &Path, repos: &[PathBuf], apply: bool) -> Report {
    let mut archive = Archive::new(home);
    let reports = repos.iter().map(|repo| sweep_repo(home, repo, apply, &mut archive)).collect();
    Report { applied: apply, repos: reports, archive: archive.used(), made_delete_folder: archive.made_base() }
}

/// Drops one local branch after saving the commits origin lacks as a verified bundle, with a
/// restore line beside it. A branch checked out in a worktree is refused.
pub fn archive_branch(home: &Path, repo: &Path, branch: &str) -> Result<serde_json::Value, String> {
    let reference = format!("refs/heads/{branch}");
    let tip = git(repo, &["rev-parse", "--verify", "--quiet", &format!("{reference}^{{commit}}")]).map_err(|_| format!("로컬 브랜치 {branch}가 없습니다"))?;
    if kept_branch(branch) {
        return Err(format!("{branch}는 보호·개인·장기 브랜치라 정리하지 않습니다"));
    }
    let checked = git(repo, &["worktree", "list", "--porcelain"])?;
    let line = format!("branch {reference}");
    if checked.lines().any(|l| l == line) {
        return Err(format!("{branch}가 워크트리에 체크아웃되어 있습니다. 워크트리를 먼저 정리하세요"));
    }
    let unique: u64 = git(repo, &["rev-list", "--count", tip.as_str(), "--not", "--remotes"])?.trim().parse().unwrap_or(0);
    let mut result = serde_json::json!({ "branch": branch, "tip": tip, "commits": unique });
    let mut archive = Archive::new(home);
    if unique > 0 {
        let safe = branch.replace(['/', '\\'], "_");
        let folder = archive.folder(&safe)?;
        let bundle = folder.join(format!("{safe}.bundle")).to_string_lossy().into_owned();
        git(repo, &["bundle", "create", bundle.as_str(), reference.as_str(), "--not", "--remotes"])?;
        git(repo, &["bundle", "verify", bundle.as_str()]).map_err(|e| format!("묶음 파일 검증 실패: {e}"))?;
        let restore = format!("repo: {0}\nbranch: {branch}\ntip: {tip}\ngit -C {0:?} fetch {bundle:?} {reference}:{reference}\n", repo.display().to_string());
        fs::write(folder.join("restore.txt"), restore).map_err(|e| format!("복원 안내를 쓰지 못했습니다: {e}"))?;
        result["bundle"] = serde_json::json!(bundle);
    }
    delete_branch(repo, branch, &tip)?;
    result["archive"] = serde_json::json!(archive.used());
    if let Some(made) = archive.made_base() {
        result["madeDeleteFolder"] = serde_json::json!(made);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_output_and_the_index_are_disposable_but_notes_are_not() {
        for entry in ["node_modules/", "app/node_modules/", "target/", ".grafly/", "a/b.pyc", "x.log", "Thumbs.db"] {
            assert!(disposable(entry), "{entry}");
        }
        for entry in ["TASK.md", ".env", "notes/", "data.db"] {
            assert!(!disposable(entry), "{entry}");
        }
    }

    #[test]
    fn protected_personal_and_long_lived_branches_are_kept() {
        for branch in ["main", "test_2", "test_1_hotfix", "younchan", "eunmi", "staging", "develop"] {
            assert!(kept_branch(branch), "{branch}");
        }
        assert!(!kept_branch("younchan-session-resume"));
    }
}
