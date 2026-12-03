//! ENEMY-1: run the headless gate table of the Floor 1 enemy rooms on the real party simulation and
//! write `summary.json` and `report.txt` (`docs/01-design/floor-01-remaining-enemies.md` section 10).
//!
//! ```text
//! cargo run --release --locked --bin enemy_eval -- --out target/enemy-eval [--assets-root DIR]
//! ```
//!
//! `--room warren` (the default) runs the warren rows WE-1 to WE-11, `--room yard` the yard rows YE-1 to YE-12.
//! The output ends with the summary line `ENEMY_EVAL n/n`. The exit code is 1 when a row fails or the evaluation
//! cannot run.

use std::path::PathBuf;
use std::process::ExitCode;

use dungeon_floorbreak::enemy_eval;

fn main() -> ExitCode {
    let mut out = PathBuf::from("target/enemy-eval");
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut room = String::from("warren");
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => out = args.next().map(PathBuf::from).unwrap_or(out),
            "--assets-root" => root = args.next().map(PathBuf::from).unwrap_or(root),
            "--room" => room = args.next().unwrap_or(room),
            other => {
                eprintln!(
                    "unknown argument {other}; usage: enemy_eval --out DIR [--assets-root DIR] [--room warren|yard]"
                );
                return ExitCode::from(2);
            }
        }
    }
    if room == "yard" {
        return yard(&root, &out);
    }
    if room != "warren" {
        eprintln!("unknown room {room}; use warren or yard");
        return ExitCode::from(2);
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

/// ENEMY-2: the yard rows.
fn yard(root: &std::path::Path, out: &std::path::Path) -> ExitCode {
    match enemy_eval::yard::evaluate(root) {
        Ok(evaluation) => {
            let passes = evaluation.gate_passes();
            if let Err(e) = enemy_eval::yard::write_to(&evaluation, out) {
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
