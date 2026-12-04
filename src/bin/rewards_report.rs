//! REW-09A: the rewards-disabled versus rewards-enabled seed-set report.
//!
//! ```text
//! rewards_report [--seeds N] [--max-ticks N] [--policies a,b,c] [--out DIR] [--assets-root DIR]
//!                [--ai-synergy [--ai-quick]]
//! ```
//!
//! Plays every policy on every seed twice on the real CF02 microarena simulation
//! (rewards off, rewards on) and writes `rewards_report.json` and
//! `rewards_report.txt` under `--out` (default `target/rewards_report`). The
//! output carries no wall-clock time and no path, so two runs on one commit are
//! byte-identical. See `dungeon_floorbreak::autoplay::rewards_report`.
//!
//! `--ai-synergy` (EXT-1B part 2) adds the `ai_synergy` section: the REW-09B AI rows on the
//! `party_solo` env (2 arms x 2 seats x 6 layouts x 4 policies x seeds 0..15, rewards off and both
//! intensities); `--ai-quick` runs seeds 0..3. The section is appended to the report and its
//! wall-clock time goes to `rewards_ai_synergy_timing.txt` (not reproducible, so a separate file).
//! The exit code is 3 when a hard gate of the section fails.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dungeon_floorbreak::autoplay::party::synergy::{SynergyOptions, run_ai_synergy};
use dungeon_floorbreak::autoplay::rewards_report::{
    DEFAULT_MAX_TICKS, DEFAULT_SEEDS, POLICIES, render_json, render_text, run_report,
};

const USAGE: &str = "usage: rewards_report [--seeds N] [--max-ticks N] [--policies a,b,c] [--out DIR] [--assets-root DIR] [--ai-synergy [--ai-quick]]";

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(3),
        Err(error) => {
            eprintln!("rewards_report: {error}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool, String> {
    let mut seeds = DEFAULT_SEEDS.to_vec();
    let mut max_ticks = DEFAULT_MAX_TICKS;
    let mut policies: Vec<String> = POLICIES.iter().map(|p| (*p).to_owned()).collect();
    let mut out = PathBuf::from("target/rewards_report");
    let mut root: Option<PathBuf> = None;
    let (mut ai, mut ai_quick) = (false, false);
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
                            .unwrap_or_else(|| 53 + 4 * (i - 16))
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
            "--ai-synergy" => ai = true,
            "--ai-quick" => ai_quick = true,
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
    let mut report = run_report(&root, &ids, &seeds, max_ticks)?;
    let mut gates_hold = true;
    let mut timing = None;
    if ai {
        let options = if ai_quick {
            SynergyOptions::quick(root.clone())
        } else {
            SynergyOptions::full(root.clone())
        };
        let start = std::time::Instant::now();
        let section = run_ai_synergy(&options)?;
        let wall = start.elapsed().as_secs_f64();
        gates_hold = section.gates_hold();
        timing = Some(format!(
            "REWARDS_AI_SYNERGY timing (wall clock, not reproducible)\n  episodes {} ticks {} wall {:.1} s  {:.0} episodes/s  {:.0} ticks/s (4 grid threads, the farm baseline included)\n",
            section.episodes,
            section.ticks,
            wall,
            f64::from(section.episodes) / wall,
            section.ticks as f64 / wall
        ));
        report = report.with_ai_synergy(section);
    } else if ai_quick {
        return Err("--ai-quick needs --ai-synergy".into());
    }
    std::fs::create_dir_all(&out)
        .map_err(|e| format!("cannot create the output directory: {e}"))?;
    let json = out.join("rewards_report.json");
    let text = out.join("rewards_report.txt");
    std::fs::write(&json, render_json(&report))
        .map_err(|e| format!("cannot write the report: {e}"))?;
    let table = render_text(&report);
    std::fs::write(&text, &table).map_err(|e| format!("cannot write the report: {e}"))?;
    print!("{table}");
    if let Some(timing) = timing {
        let path = out.join("rewards_ai_synergy_timing.txt");
        std::fs::write(&path, &timing).map_err(|e| format!("cannot write the timing: {e}"))?;
        print!("{timing}");
    }
    println!(
        "REWARDS_REPORT_WRITTEN {} {}",
        json.display(),
        text.display()
    );
    if !gates_hold {
        eprintln!("rewards_report: an AI-synergy hard gate FAILED");
    }
    Ok(gates_hold)
}
