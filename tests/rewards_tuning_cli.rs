//! REW-09B: the `autoplay rewards-tuning` pass, exercised as separate processes on the real
//! game binary (`floor01_scene`, headless and silent).

use std::path::PathBuf;
use std::process::{Command, Output};

fn autoplay(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_autoplay"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("FLOORBREAK_AUDIO", "off")
        .env("FLOORBREAK_SAVE", "off")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("the autoplay binary runs")
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("rewards-tuning-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The 1-seed quick grid: the full 20-room run in every condition on the real binary, twice, and
/// the two reports are byte-identical (the harness is deterministic and its output has no clock
/// and no path).
#[test]
fn the_quick_grid_is_deterministic_and_passes_at_the_standard_profile() {
    let scene = env!("CARGO_BIN_EXE_floor01_scene");
    let mut reports = Vec::new();
    for round in ["a", "b"] {
        let out = scratch(round);
        let run = autoplay(&[
            "rewards-tuning",
            "--quick",
            "--jobs",
            "4",
            "--scene-bin",
            scene,
            "--out",
            out.to_str().unwrap(),
        ]);
        assert!(
            run.status.success(),
            "the quick pass failed: {}\n{}",
            text(&run.stderr),
            text(&run.stdout)
        );
        let txt = std::fs::read(out.join("rewards_tuning.txt")).unwrap();
        let json = std::fs::read(out.join("rewards_tuning.json")).unwrap();
        assert_eq!(
            txt,
            run.stdout[..txt.len()].to_vec(),
            "stdout is the text report"
        );
        reports.push((txt, json));
    }
    assert_eq!(reports[0], reports[1], "two runs are byte-identical");
    let report = text(&reports[0].0);
    assert!(report.starts_with("REWARDS_TUNING v1 seeds=1 rooms=20 conditions=9"));
    for id in ["AC1", "AC2", "AC3", "AC4", "AC5", "AC6"] {
        assert!(report.contains(id), "{id}");
    }
    assert!(
        !report.contains("FAIL"),
        "no acceptance row fails at the quick grid:\n{report}"
    );
    let json: serde_json::Value = serde_json::from_slice(&reports[0].1).unwrap();
    assert_eq!(json["rooms"].as_array().unwrap().len(), 20);
    // 2 policies x 9 conditions, one seed each.
    assert_eq!(json["groups"].as_array().unwrap().len(), 18);
    let dirty = ["/home", "/work", "/tmp"];
    assert!(
        dirty.iter().all(|p| !text(&reports[0].1).contains(p)),
        "no local path"
    );
}

#[test]
fn a_missing_game_binary_and_an_unknown_option_are_refused() {
    let out = scratch("refused");
    let missing = autoplay(&[
        "rewards-tuning",
        "--quick",
        "--scene-bin",
        "/nonexistent/floor01_scene",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(!missing.status.success());
    assert!(
        text(&missing.stderr).contains("does not exist"),
        "{}",
        text(&missing.stderr)
    );
    let unknown = autoplay(&[
        "rewards-tuning",
        "--bogus",
        "1",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(!unknown.status.success());
    assert!(text(&unknown.stderr).contains("unknown option --bogus"));
}
