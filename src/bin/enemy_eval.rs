//! ENEMY-1: run the headless gate table of the Floor 1 enemy rooms on the real party simulation and
//! write `summary.json` and `report.txt` (`docs/01-design/floor-01-remaining-enemies.md` section 10).
//!
//! ```text
//! cargo run --release --locked --bin enemy_eval -- --out target/enemy-eval [--assets-root DIR]
//! ```
//!
//! The warren rows WE-1 to WE-11 (ENEMY-2 adds the yard rows). The output ends with the summary line
//! `ENEMY_EVAL n/n`. The exit code is 1 when a row fails or the evaluation cannot run.

use std::path::PathBuf;
use std::process::ExitCode;

use dungeon_floorbreak::enemy_eval;

fn main() -> ExitCode {
    let mut out = PathBuf::from("target/enemy-eval");
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => out = args.next().map(PathBuf::from).unwrap_or(out),
            "--assets-root" => root = args.next().map(PathBuf::from).unwrap_or(root),
            other => {
                eprintln!(
                    "unknown argument {other}; usage: enemy_eval --out DIR [--assets-root DIR]"
                );
                return ExitCode::from(2);
            }
        }
    }
    match enemy_eval::evaluate(&root) {
        Ok(evaluation) => {
            let passes = evaluation.gate_passes();
            if let Err(e) = enemy_eval::write_to(&evaluation, &out) {
                eprintln!("enemy_eval: {e}");
                return ExitCode::FAILURE;
            }
            print!("{}", evaluation.text());
            println!("wrote {}", out.display());
            if passes {
                ExitCode::SUCCESS
            } else {
                eprintln!("enemy_eval: a gate row fails (see report.txt)");
                ExitCode::FAILURE
            }
        }
        Err(e) => {
            eprintln!("enemy_eval: {e}");
            ExitCode::FAILURE
        }
    }
}
