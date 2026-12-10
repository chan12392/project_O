//! ADR-0052 removed the project_O profile: `--profile`, `--clean` and the profile's `o agents`
//! verbs must stop with a Korean reason instead of being ignored or read as a plan file.

use std::process::Command;

fn o(home: &std::path::Path, args: &[&str]) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_o"));
    command.args(args).env("LOCALAPPDATA", home);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command.output().unwrap();
    (output.status.success(), format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
}

#[test]
fn profile_options_and_verbs_are_refused_with_the_adr() {
    let home = std::env::temp_dir().join(format!("o-removed-options-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let cases: [&[&str]; 9] = [
        &["check", "--profile", "own", "plan.json"],
        &["check", "--profile=project-o", "plan.json"],
        &["check", "--clean", "plan.json"],
        &["usage", "--profile", "own"],
        &["graph", "deep", "--project", ".", "--profile", "own"],
        &["review", "7", "--clean"],
        &["agents", "doctor"],
        &["agents", "login", "claude"],
        &["agents", "status", "--clean"],
    ];
    for args in cases {
        let (ok, text) = o(&home, args);
        assert!(!ok, "{args:?} should fail: {text}");
        assert!(text.contains("삭제되었습니다(ADR-0052)"), "{args:?}: {text}");
    }
    let _ = std::fs::remove_dir_all(&home);
}
