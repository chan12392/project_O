//! ADR-0052: the project_O profile is gone. Its options are refused with a message saying so,
//! and records written before it still read.
use o_core::lead::LeadEvent;
use o_core::run::events::OEvent;
use o_core::run::mode::{reject_removed, removed_flag, take_flags, RunMode};

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn flags_keep_the_context_on_unless_turned_off() {
    let (default, rest) = take_flags(&args(&["plan.json"])).unwrap();
    assert_eq!(default, RunMode { context: true, yolo: false });
    assert_eq!(rest, ["plan.json"]);
    let (no_context, rest) = take_flags(&args(&["--no-context", "plan.json"])).unwrap();
    assert_eq!(no_context, RunMode { context: false, yolo: false });
    assert_eq!(rest, ["plan.json"]);
    // The unreleased `--efficiency` switch is gone: it is left for the command to refuse.
    assert_eq!(take_flags(&args(&["--efficiency", "on"])).unwrap().1, ["--efficiency", "on"]);
}

#[test]
fn removed_profile_options_are_refused_with_a_reason() {
    for removed in [&["--profile", "own"][..], &["--profile", "project-o"], &["--profile=own"], &["--clean"], &["plan.json", "--clean"]] {
        let error = take_flags(&args(removed)).unwrap_err();
        assert!(error.contains("삭제되었습니다(ADR-0052)"), "{removed:?}: {error}");
        assert!(reject_removed(&args(removed)).is_err());
    }
    assert!(removed_flag("--clean").unwrap().starts_with("--clean 옵션은"));
    assert!(removed_flag("--profile=project-o").unwrap().starts_with("--profile 옵션은"));
    assert_eq!(removed_flag("--no-context"), None);
    assert_eq!(removed_flag("--profiles"), None);
    assert!(reject_removed(&args(&["plan.json", "--no-context"])).is_ok());
}

#[test]
fn old_records_with_a_profile_still_read() {
    let mode: RunMode = serde_json::from_str(r#"{"profile":"project-o","context":true,"yolo":false}"#).unwrap();
    assert_eq!(mode, RunMode { context: true, yolo: false });
    assert_eq!(serde_json::to_value(mode).unwrap(), serde_json::json!({"context":true,"yolo":false}));

    let event: OEvent = serde_json::from_str(r#"{"t":"run.mode","at":"2026-12-01T00:00:00Z","runId":"r","profile":"project-o","context":false}"#).unwrap();
    assert!(matches!(&event, OEvent::RunMode { context: false, yolo: false, .. }));
    // Kept as written, so an old record round-trips unchanged; nothing reads it.
    assert!(serde_json::to_string(&event).unwrap().contains(r#""profile":"project-o""#));

    let user: LeadEvent = serde_json::from_str(r#"{"t":"lead.user","at":"t","text":"hi","provider":"claude","profile":"project-o"}"#).unwrap();
    assert!(matches!(user, LeadEvent::User { .. }));
    assert!(!serde_json::to_string(&user).unwrap().contains("profile"));

    let dispatch: LeadEvent = serde_json::from_str(r#"{"t":"lead.dispatch","at":"t","planId":"p","runId":"r","profile":"project-o","clean":true}"#).unwrap();
    assert!(matches!(dispatch, LeadEvent::Dispatch { clean: true, .. }));

    let session: LeadEvent = serde_json::from_str(r#"{"t":"lead.session","at":"t","provider":"codex","sessionId":"s","clean":true}"#).unwrap();
    assert!(matches!(session, LeadEvent::Session { clean: Some(true), .. }));
}
