//! `o sweep` against a throwaway repository with a local bare origin (ADR-0054).

use std::path::{Path, PathBuf};
use std::process::Command;

use o_core::sweep;

const OLD: &str = "2020-01-01T00:00:00+0000";

fn git_at(dir: &Path, date: Option<&str>, args: &[&str]) -> String {
    let mut command = Command::new("git");
    command.current_dir(dir).args(args).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@example.invalid");
    if let Some(date) = date {
        command.env("GIT_COMMITTER_DATE", date).env("GIT_AUTHOR_DATE", date);
    }
    let out = command.output().expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn git(dir: &Path, args: &[&str]) -> String {
    git_at(dir, None, args)
}

fn find(report: &sweep::Report, kind: &str, branch: &str) -> Option<sweep::Item> {
    report.repos[0].items.iter().find(|item| item.kind == kind && item.branch.as_deref() == Some(branch)).cloned()
}

fn result_of(report: &sweep::Report, kind: &str, branch: &str) -> String {
    find(report, kind, branch).map(|item| item.result).unwrap_or_default()
}

fn has_branch(repo: &Path, name: &str) -> bool {
    git(repo, &["for-each-ref", "--format=%(refname:short)", "refs/heads"]).lines().any(|b| b == name)
}

#[test]
fn sweep_previews_then_removes_only_merged_idle_work() {
    let base = std::env::temp_dir().join(format!("o-sweep-{}-{}", std::process::id(), chrono::Utc::now().timestamp_nanos_opt().unwrap()));
    let home = base.join("state");
    std::fs::create_dir_all(&home).unwrap();
    let origin = base.join("origin.git");
    let work = base.join("work");
    git(&base, &["init", "--quiet", "--bare", "-b", "main", origin.to_str().unwrap()]);
    git(&base, &["clone", "--quiet", origin.to_str().unwrap(), work.to_str().unwrap()]);
    std::fs::write(work.join("a.txt"), "a").unwrap();
    git(&work, &["add", "a.txt"]);
    git_at(&work, Some(OLD), &["commit", "--quiet", "-m", "a"]);
    git(&work, &["push", "--quiet", "origin", "HEAD:main", "HEAD:test_2"]);
    git(&work, &["remote", "set-head", "origin", "main"]);

    // Merged and idle; merged but just made; idle but holding work origin lacks.
    git_at(&work, Some(OLD), &["branch", "younchan-done"]);
    git(&work, &["branch", "younchan-fresh"]);
    let tree = git(&work, &["rev-parse", "HEAD^{tree}"]);
    let wip = git_at(&work, Some(OLD), &["commit-tree", tree.as_str(), "-p", "HEAD", "-m", "wip"]);
    git_at(&work, Some(OLD), &["branch", "younchan-wip", wip.as_str()]);
    // A clean, merged, idle linked worktree.
    let linked: PathBuf = base.join("wt");
    git_at(&work, Some(OLD), &["worktree", "add", "--quiet", "-b", "younchan-wt", linked.to_str().unwrap()]);

    let preview = sweep::run(&home, std::slice::from_ref(&work), false);
    assert!(!preview.applied);
    assert_eq!(preview.repos[0].error, None, "{preview:?}");
    assert_eq!(result_of(&preview, "branch", "younchan-done"), "planned", "{preview:?}");
    assert_eq!(result_of(&preview, "branch", "younchan-fresh"), "skipped");
    assert_eq!(result_of(&preview, "branch", "younchan-wip"), "skipped");
    assert_eq!(result_of(&preview, "worktree", "younchan-wt"), "planned", "{preview:?}");
    assert!(linked.exists(), "a preview changes nothing");
    assert!(has_branch(&work, "younchan-done"));

    let applied = sweep::run(&home, std::slice::from_ref(&work), true);
    assert_eq!(result_of(&applied, "branch", "younchan-done"), "deleted", "{applied:?}");
    assert_eq!(result_of(&applied, "worktree", "younchan-wt"), "removed", "{applied:?}");
    assert!(!linked.exists());
    assert!(!has_branch(&work, "younchan-done"));
    assert!(!has_branch(&work, "younchan-wt"));
    for kept in ["main", "younchan-fresh", "younchan-wip"] {
        assert!(has_branch(&work, kept), "{kept} missing");
    }
    assert_eq!(applied.archive, None, "nothing needed keeping");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn delete_folder_is_a_setting_with_the_desktop_default() {
    let base = std::env::temp_dir().join(format!("o-sweep-folder-{}", std::process::id()));
    let home = base.join("project_O");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&home).unwrap();
    let first = sweep::delete_folder_report(&home);
    assert!(!first.custom);
    assert_eq!(first.path, first.default);
    assert_eq!(sweep::delete_folder(&home), sweep::default_delete_folder(&home));

    let chosen = base.join("keep");
    let saved = sweep::set_delete_folder(&home, Some(&chosen.to_string_lossy())).unwrap();
    assert!(saved.custom && !saved.exists);
    assert_eq!(sweep::delete_folder(&home), chosen);

    assert!(sweep::set_delete_folder(&home, Some("relative/keep")).is_err());
    assert!(sweep::set_delete_folder(&home, Some(&home.join("inside").to_string_lossy())).is_err());
    assert_eq!(sweep::delete_folder(&home), chosen, "a refused path leaves the setting alone");

    let reset = sweep::set_delete_folder(&home, None).unwrap();
    assert!(!reset.custom);
    assert_eq!(reset.path, reset.default);
    let _ = std::fs::remove_dir_all(&base);
}
