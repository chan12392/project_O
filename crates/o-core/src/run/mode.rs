//! How a run's cards are set up (ADR-0013, ADR-0052): the shared context section
//! (`context::prepare`, ADR-0005) and YOLO (ADR-0014). Every card and lead runs each CLI with
//! the person's own setup: the project_O profile (`--profile`, `--clean`) was removed by
//! ADR-0052, and those flags now fail with a message saying so. Records written before it may
//! still carry a `profile`; it is read and ignored. `LIMITS` and the guard rules apply the same
//! either way. Pure.

use serde::{Deserialize, Serialize};

/// What a run's cards get, captured in `RunInput`; the folder markers and `run.mode` record it for readers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SavedRunMode")]
pub struct RunMode {
    /// Earlier work of the project injected into each card's prompt (ADR-0005).
    pub context: bool,
    /// YOLO 모드 (ADR-0014): the cards (and the lead turn) run without permission prompts.
    /// Resolved from `--mode` or the saved switch (`run::yolo`), never from the plan; saved
    /// as the run folder's `yolo` marker.
    pub yolo: bool,
}

/// `RunMode` as saved, with the `profile` a record from before ADR-0052 may hold (ignored).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedRunMode {
    #[serde(default, rename = "profile")]
    _profile: Option<serde::de::IgnoredAny>,
    context: bool,
    yolo: bool,
}

impl From<SavedRunMode> for RunMode {
    fn from(saved: SavedRunMode) -> RunMode {
        RunMode { context: saved.context, yolo: saved.yolo }
    }
}

impl Default for RunMode {
    /// The shared context on, YOLO off.
    fn default() -> RunMode {
        RunMode { context: true, yolo: false }
    }
}

/// Why a removed option (`--profile`, `--profile=…`, `--clean`) is refused (ADR-0052); `None` for any other argument.
pub fn removed_flag(arg: &str) -> Option<String> {
    let name = if arg == "--clean" || arg == "--profile" {
        arg
    } else if arg.starts_with("--profile=") {
        "--profile"
    } else {
        return None;
    };
    Some(format!(
        "{name} 옵션은 삭제되었습니다(ADR-0052). project_O 프로필이 없어져 카드·총괄·검토는 항상 각 CLI의 내 설정으로 실행합니다. 이 옵션을 빼고 다시 실행하세요."
    ))
}

/// The first removed option in `args` (`removed_flag`), as an error.
pub fn reject_removed(args: &[String]) -> Result<(), String> {
    match args.iter().find_map(|arg| removed_flag(arg)) {
        Some(why) => Err(why),
        None => Ok(()),
    }
}

/// `--no-context` taken out of `args`: the run mode it makes (context on when unnamed) and the
/// arguments left, in order. A removed option (`--profile`, `--clean`) is an error.
pub fn take_flags(args: &[String]) -> Result<(RunMode, Vec<String>), String> {
    reject_removed(args)?;
    let mut no_context = false;
    let mut rest = Vec::new();
    for arg in args {
        if arg == "--no-context" {
            no_context = true;
        } else {
            rest.push(arg.clone());
        }
    }
    Ok((RunMode { context: !no_context, yolo: false }, rest))
}
