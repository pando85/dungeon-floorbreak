//! REW-09A: the rewards-disabled versus rewards-enabled seed-set report.
//!
//! ```text
//! rewards_report [--seeds N] [--max-ticks N] [--policies a,b,c] [--out DIR] [--assets-root DIR]
//! ```
//!
//! Plays every policy on every seed twice on the real CF02 microarena simulation
//! (rewards off, rewards on) and writes `rewards_report.json` and
//! `rewards_report.txt` under `--out` (default `target/rewards_report`). The
//! output carries no wall-clock time and no path, so two runs on one commit are
//! byte-identical. See `dungeon_floorbreak::autoplay::rewards_report`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dungeon_floorbreak::autoplay::rewards_report::{
    DEFAULT_MAX_TICKS, DEFAULT_SEEDS, POLICIES, render_json, render_text, run_report,
};

const USAGE: &str = "usage: rewards_report [--seeds N] [--max-ticks N] [--policies a,b,c] [--out DIR] [--assets-root DIR]";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rewards_report: {error}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), String> {
    let mut seeds = DEFAULT_SEEDS.to_vec();
    let mut max_ticks = DEFAULT_MAX_TICKS;
    let mut policies: Vec<String> = POLICIES.iter().map(|p| (*p).to_owned()).collect();
    let mut out = PathBuf::from("target/rewards_report");
    let mut root: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--seeds" => {
                let n: usize = value("--seeds")?
                    .parse()
                    .map_err(|_| "--seeds takes a count".to_owned())?;
                if n == 0 || n > 64 {
                    return Err("--seeds is 1..=64".into());
                }
                // The first N of a deterministic sequence: the default set, then
                // 53, 57, 61, ... (the seed only picks the temperament draws).
                seeds = (0..n as u64)
                    .map(|i| {
                        DEFAULT_SEEDS
                            .get(i as usize)
                            .copied()
                            .unwrap_or(53 + 4 * (i - 16))
                    })
                    .collect();
            }
            "--max-ticks" => {
                max_ticks = value("--max-ticks")?
                    .parse()
                    .map_err(|_| "--max-ticks takes a tick count".to_owned())?;
                if max_ticks == 0 {
                    return Err("--max-ticks is at least 1".into());
                }
            }
            "--policies" => {
                policies = value("--policies")?.split(',').map(str::to_owned).collect();
            }
            "--out" => out = PathBuf::from(value("--out")?),
            "--assets-root" => root = Some(PathBuf::from(value("--assets-root")?)),
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    let root = root.unwrap_or_else(|| {
        if Path::new("assets/levels/floor01").exists() {
            PathBuf::from(".")
        } else {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        }
    });
    let ids: Vec<&str> = policies.iter().map(String::as_str).collect();
    let report = run_report(&root, &ids, &seeds, max_ticks)?;
    std::fs::create_dir_all(&out)
        .map_err(|e| format!("cannot create the output directory: {e}"))?;
    let json = out.join("rewards_report.json");
    let text = out.join("rewards_report.txt");
    std::fs::write(&json, render_json(&report))
        .map_err(|e| format!("cannot write the report: {e}"))?;
    let table = render_text(&report);
    std::fs::write(&text, &table).map_err(|e| format!("cannot write the report: {e}"))?;
    print!("{table}");
    println!(
        "REWARDS_REPORT_WRITTEN {} {}",
        json.display(),
        text.display()
    );
    Ok(())
}
