//! Headless throughput benchmark (AUTOPLAY-01B).
//!
//! Measures simulated ticks per second of the native loop, never frame
//! rendering. Every mode runs the same scenario for the same number of
//! episodes and `repeat` times; the report keeps the median, minimum and
//! maximum, plus the build profile and the CPU, so a number is never quoted
//! without its conditions. There is no target and no promised multiplier.
//!
//! Modes (each includes the work of the previous one unless noted):
//! - `raw_fixture_sim`: `FixtureSim::step` directly, no env, no observation.
//! - `env_step`: `AutoplayEnv::step`. The env also folds an internal
//!   observation into its diagnostics counters on every step, so this is not
//!   observation-free; `raw_fixture_sim` is the observation-free floor.
//! - `env_step_observe`: `env_step` plus the policy `observe()` every tick.
//! - `bot_loop`: bot decision, step and observe: the evaluation hot path.
//! - `reset`: `AutoplayEnv::reset` calls per second (not ticks).
//!
//! Construction cost is inside the timed region: `raw_fixture_sim` builds a
//! `FixtureSim` for every episode and the env modes call `env.reset` for every
//! episode. The reported median of an even `repeat` is the mean of the two
//! middle values.

use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;

use crate::combat_scene::FixtureSim;
use crate::env_kit::EnvKit;

use super::action::ActionV1;
use super::bots::{APPROACH_AND_ATTACK, Bot, SplitMix64, make_bot};
use super::config::AutoplayConfig;
use super::env::{AutoplayEnv, CORRIDOR_LAYOUT};
use super::scenario;

/// Desktop view height the headless fixture path uses (as in the env).
const VIEW_H: i32 = 360;
/// The real-time tick rate of the game.
pub const REAL_TIME_HZ: f64 = 60.0;

#[derive(Debug, Clone)]
pub struct BenchOptions {
    pub scenario: String,
    pub episodes: u32,
    pub repeat: u32,
    pub assets_root: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModeResult {
    pub mode: &'static str,
    /// Ticks (or resets for `reset`) executed per repetition.
    pub work_per_repeat: u64,
    pub per_second_median: f64,
    pub per_second_min: f64,
    pub per_second_max: f64,
    /// Median ticks per second divided by 60 (not meaningful for `reset`).
    pub real_time_factor_median: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BenchReport {
    pub schema: &'static str,
    pub build_profile: &'static str,
    pub cpu_model: String,
    pub os: &'static str,
    pub arch: &'static str,
    pub scenario: String,
    pub episodes: u32,
    pub repeat: u32,
    pub modes: Vec<ModeResult>,
    pub notes: Vec<&'static str>,
}

fn cpu_model() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|l| l.starts_with("model name"))
                .and_then(|l| l.split(':').nth(1))
                .map(|s| s.trim().to_string())
        })
        .unwrap_or_else(|| "unknown".into())
}

/// A fixed legal action stream: the same input for every mode.
fn driver_actions(len: usize) -> Vec<ActionV1> {
    let mut rng = SplitMix64::new(0x00be_9c4a);
    (0..len)
        .map(|_| {
            ActionV1::new([
                rng.below(3) as u8,
                rng.below(2) as u8,
                rng.below(2) as u8,
                rng.below(2) as u8,
                0,
                0,
            ])
            .expect("driver actions are in range")
        })
        .collect()
}

fn summarise(mode: &'static str, work: u64, rates: &mut [f64], per_tick: bool) -> ModeResult {
    rates.sort_by(f64::total_cmp);
    // Even repeat counts average the two middle values.
    let mid = rates.len() / 2;
    let median = if rates.len().is_multiple_of(2) {
        (rates[mid - 1] + rates[mid]) / 2.0
    } else {
        rates[mid]
    };
    ModeResult {
        mode,
        work_per_repeat: work,
        per_second_median: median,
        per_second_min: rates[0],
        per_second_max: rates[rates.len() - 1],
        real_time_factor_median: if per_tick { median / REAL_TIME_HZ } else { 0.0 },
    }
}

/// Run every mode and return the report.
pub fn run(options: &BenchOptions) -> Result<BenchReport, String> {
    if options.episodes == 0 || options.repeat == 0 {
        return Err("--episodes and --repeat must be at least 1".into());
    }
    let entry = scenario::lookup(&options.scenario).map_err(|e| e.to_string())?;
    let config = AutoplayConfig::new(entry.id);
    let max_ticks = config.max_ticks as usize;
    let mut env = AutoplayEnv::new(config, &options.assets_root).map_err(|e| e.to_string())?;
    let kit = EnvKit::load(&options.assets_root, CORRIDOR_LAYOUT).map_err(|e| e.to_string())?;
    let actions = driver_actions(max_ticks);
    let err = |e: super::error::AutoplayError| e.to_string();

    // Pass 0 records the ticks every episode runs, so every mode does the
    // same work.
    let mut episode_ticks: Vec<u64> = Vec::new();
    for e in 0..options.episodes {
        env.reset(u64::from(e)).map_err(err)?;
        for action in &actions {
            if env.step(*action).map_err(err)?.outcome.is_some() {
                break;
            }
        }
        episode_ticks.push(env.tick_count());
    }
    let total_ticks: u64 = episode_ticks.iter().sum();

    let mut modes = Vec::new();

    let mut rates = Vec::new();
    for _ in 0..options.repeat {
        let start = Instant::now();
        let mut hash = 0;
        for ticks in &episode_ticks {
            let mut sim = FixtureSim::new(&kit, VIEW_H, entry.fixture)?;
            for action in actions.iter().take(*ticks as usize) {
                sim.step(action.to_raw_input());
            }
            hash ^= sim.state_hash();
        }
        black_box(hash);
        rates.push(total_ticks as f64 / start.elapsed().as_secs_f64());
    }
    modes.push(summarise("raw_fixture_sim", total_ticks, &mut rates, true));

    let mut rates = Vec::new();
    for _ in 0..options.repeat {
        let start = Instant::now();
        for e in 0..options.episodes {
            env.reset(u64::from(e)).map_err(err)?;
            for action in &actions {
                if env.step(*action).map_err(err)?.outcome.is_some() {
                    break;
                }
            }
        }
        black_box(env.state_hash());
        rates.push(total_ticks as f64 / start.elapsed().as_secs_f64());
    }
    modes.push(summarise("env_step", total_ticks, &mut rates, true));

    let mut rates = Vec::new();
    for _ in 0..options.repeat {
        let start = Instant::now();
        let mut sink = 0.0f32;
        for e in 0..options.episodes {
            env.reset(u64::from(e)).map_err(err)?;
            for action in &actions {
                let done = env.step(*action).map_err(err)?.outcome.is_some();
                sink += env.observe().own[0];
                if done {
                    break;
                }
            }
        }
        black_box(sink);
        rates.push(total_ticks as f64 / start.elapsed().as_secs_f64());
    }
    modes.push(summarise("env_step_observe", total_ticks, &mut rates, true));

    // The bot loop plays its own episodes, so it counts its own ticks.
    let mut bot: Box<dyn Bot> = make_bot(APPROACH_AND_ATTACK).map_err(err)?;
    let mut rates = Vec::new();
    let mut bot_ticks = 0;
    for _ in 0..options.repeat {
        let start = Instant::now();
        let mut ticks = 0;
        for e in 0..options.episodes {
            env.reset(u64::from(e)).map_err(err)?;
            bot.reset(u64::from(e));
            let mut obs = env.observe();
            loop {
                let step = env.step(bot.act(&obs)).map_err(err)?;
                if step.outcome.is_some() {
                    break;
                }
                obs = env.observe();
            }
            ticks += env.tick_count();
        }
        bot_ticks = ticks;
        rates.push(ticks as f64 / start.elapsed().as_secs_f64());
    }
    modes.push(summarise("bot_loop", bot_ticks, &mut rates, true));

    let resets = u64::from(options.episodes).max(100);
    let mut rates = Vec::new();
    for _ in 0..options.repeat {
        let start = Instant::now();
        for e in 0..resets {
            env.reset(e).map_err(err)?;
        }
        rates.push(resets as f64 / start.elapsed().as_secs_f64());
    }
    modes.push(summarise("reset", resets, &mut rates, false));

    Ok(BenchReport {
        schema: "autoplay-bench/1",
        build_profile: if cfg!(debug_assertions) {
            "debug (debug_assertions on: not a throughput number)"
        } else {
            "release (debug_assertions off)"
        },
        cpu_model: cpu_model(),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        scenario: entry.id.to_string(),
        episodes: options.episodes,
        repeat: options.repeat,
        modes,
        notes: vec![
            "Simulated ticks per second of the native loop on one thread; frame rendering is not measured.",
            "env_step includes the env's internal per-step observation bookkeeping; raw_fixture_sim is the observation-free floor.",
            "Single process, single thread; wall-clock numbers vary with machine load.",
            "Per-episode setup is timed: raw_fixture_sim includes FixtureSim::new and the env modes include env.reset. An even repeat reports the mean of the two middle values as the median.",
            "Tool versions (rustc, Bevy) are not embedded in this report; they are recorded in the PR body and Cargo.lock.",
        ],
    })
}

impl BenchReport {
    pub fn to_text(&self) -> String {
        let mut text = format!(
            "AUTOPLAY-01B benchmark: scenario {}, {} episodes x {} repeats\n  build: {}\n  cpu: {} ({} {})\n",
            self.scenario,
            self.episodes,
            self.repeat,
            self.build_profile,
            self.cpu_model,
            self.os,
            self.arch
        );
        for m in &self.modes {
            let unit = if m.mode == "reset" {
                "resets/s"
            } else {
                "ticks/s"
            };
            text.push_str(&format!(
                "  {:<18} median {:>12.0} {unit} (min {:.0}, max {:.0}, work {} per repeat){}\n",
                m.mode,
                m.per_second_median,
                m.per_second_min,
                m.per_second_max,
                m.work_per_repeat,
                if m.mode == "reset" {
                    String::new()
                } else {
                    format!(", {:.0}x real time", m.real_time_factor_median)
                }
            ));
        }
        text
    }
}

// ---------------------------------------------------------------- party --

/// Settings of the `party_solo` throughput check (EXT-1A acceptance).
#[derive(Debug, Clone)]
pub struct PartyBenchOptions {
    pub episodes: u32,
    pub repeat: u32,
    pub seat: crate::party::HeroId,
    pub cf02_rules: bool,
    /// EXT-1B part 2: run the party arms with the rewards on (`off` is the EXT-Q44 setting). Both
    /// sides of the raw-ratio comparison get it, like with like.
    pub rewards: super::config::RewardsMode,
    pub assets_root: PathBuf,
}

/// EXT-Q44: the env must reach this share of the raw party sim it wraps, per arm.
pub const Q44_RAW_RATIO_MIN: f64 = 0.65;
/// EXT-Q44: the release floor of env ticks per second, per arm.
pub const Q44_RELEASE_FLOOR_TICKS_PER_SECOND: f64 = 200_000.0;

/// One arm of the party throughput report.
#[derive(Debug, Clone, Serialize)]
pub struct PartyArmBench {
    pub companion: &'static str,
    pub env_step: ModeResult,
    /// The wrapped `PartyFixtureSim::step_slots` alone, for the same ticks of the
    /// same episodes with the same actions (no env, observation, reward or metrics).
    pub raw_party_sim: ModeResult,
    /// Party `env_step` ticks per second divided by the `solo` one.
    pub ratio_to_solo: f64,
    /// Party `env_step` divided by the raw party sim it wraps: the harness cost
    /// alone (observation bookkeeping, reward, metrics, CINE feed and logs).
    pub ratio_to_raw_party: f64,
    /// EXT-Q44 gate 1: `ratio_to_raw_party >= 0.65`.
    pub q44_raw_ratio_pass: bool,
    /// EXT-Q44 gate 2: the env median is at least 200k ticks/s. Only a release
    /// build can pass it (`null` in a build with `debug_assertions` on).
    pub q44_release_floor_pass: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PartyBenchReport {
    pub schema: &'static str,
    pub build_profile: &'static str,
    pub cpu_model: String,
    pub os: &'static str,
    pub arch: &'static str,
    pub solo_scenario: &'static str,
    pub party_scenario: &'static str,
    pub seat: &'static str,
    pub cf02_rules: bool,
    /// The rewards switch of the party arms; absent while it is `off`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub rewards: String,
    pub episodes: u32,
    pub repeat: u32,
    pub solo_env_step: ModeResult,
    pub arms: Vec<PartyArmBench>,
    pub notes: Vec<&'static str>,
}

/// Measure `party_solo` env steps per second against the `solo` env on the
/// layout-matched scenario (`ap2a_two_goblins_wide` against `ap_two_goblins_wide`),
/// for every companion id, with the same fixed legal action stream. Each env
/// counts its own executed ticks, so a party episode that ends earlier is not
/// credited ticks it never ran. Construction (`reset`) is inside the timed region.
pub fn run_party(options: &PartyBenchOptions) -> Result<PartyBenchReport, String> {
    use super::party::{PartyAutoplayEnv, scenario as pscenario, seat_name};
    if options.episodes == 0 || options.repeat == 0 {
        return Err("--episodes and --repeat must be at least 1".into());
    }
    const SOLO: &str = "ap_two_goblins_wide";
    const PARTY: &str = "ap2a_two_goblins_wide";
    let err = |e: super::error::AutoplayError| e.to_string();
    let config = AutoplayConfig::new(SOLO);
    let actions = driver_actions(config.max_ticks as usize);
    let mut solo = AutoplayEnv::new(config, &options.assets_root).map_err(err)?;

    let mut rates = Vec::new();
    let mut solo_ticks = 0;
    for _ in 0..options.repeat {
        let start = Instant::now();
        let mut ticks = 0;
        for e in 0..options.episodes {
            solo.reset(u64::from(e)).map_err(err)?;
            for action in &actions {
                if solo.step(*action).map_err(err)?.outcome.is_some() {
                    break;
                }
            }
            ticks += solo.tick_count();
        }
        black_box(solo.state_hash());
        solo_ticks = ticks;
        rates.push(ticks as f64 / start.elapsed().as_secs_f64());
    }
    let solo_result = summarise("solo_env_step", solo_ticks, &mut rates, true);

    let mut arms = Vec::new();
    let kit = EnvKit::load(&options.assets_root, CORRIDOR_LAYOUT).map_err(|e| e.to_string())?;
    for companion in pscenario::COMPANION_IDS {
        let mut config = AutoplayConfig::party_solo(PARTY, options.seat, companion);
        config.cf02_rules = options.cf02_rules;
        config.rewards = options.rewards.clone();
        let mut env = PartyAutoplayEnv::new(config, &options.assets_root).map_err(err)?;
        let mut rates = Vec::new();
        let mut work = 0;
        let mut episode_ticks: Vec<u64> = Vec::new();
        for _ in 0..options.repeat {
            let start = Instant::now();
            let mut ticks = 0;
            episode_ticks.clear();
            for e in 0..options.episodes {
                env.reset(u64::from(e)).map_err(err)?;
                for action in &actions {
                    if env.step(*action).map_err(err)?.outcome.is_some() {
                        break;
                    }
                }
                ticks += env.tick_count();
                episode_ticks.push(env.tick_count());
            }
            black_box(env.state_hash());
            work = ticks;
            rates.push(ticks as f64 / start.elapsed().as_secs_f64());
        }
        let result = summarise("party_env_step", work, &mut rates, true);
        // The same ticks of the same episodes on the bare party sim: the seat
        // entry tick (a swap press for Donut), then the policy actions with the
        // reserved swap stripped, slot 1 idle, exactly as the env forwards them.
        let entry = pscenario::lookup(PARTY, companion).map_err(err)?;
        let mut raw_rates = Vec::new();
        for _ in 0..options.repeat {
            let start = Instant::now();
            let mut hash = 0;
            for ticks in &episode_ticks {
                let mut sim = super::party::env::build_sim_with(
                    &kit,
                    entry.fixture,
                    options.cf02_rules,
                    &options.rewards,
                )
                .map_err(err)?;
                sim.step_slots([
                    pscenario::entry_slot(options.seat),
                    crate::input::RawInput::NONE,
                ]);
                for action in actions.iter().take(ticks.saturating_sub(1) as usize) {
                    let raw = crate::input::RawInput {
                        swap: false,
                        ..action.to_raw_input()
                    };
                    sim.step_slots([raw, crate::input::RawInput::NONE]);
                }
                hash ^= sim.state_hash();
            }
            black_box(hash);
            raw_rates.push(work as f64 / start.elapsed().as_secs_f64());
        }
        let raw = summarise("raw_party_sim", work, &mut raw_rates, true);
        let ratio_to_raw_party = result.per_second_median / raw.per_second_median;
        arms.push(PartyArmBench {
            companion,
            ratio_to_solo: result.per_second_median / solo_result.per_second_median,
            q44_raw_ratio_pass: ratio_to_raw_party >= Q44_RAW_RATIO_MIN,
            q44_release_floor_pass: (!cfg!(debug_assertions))
                .then_some(result.per_second_median >= Q44_RELEASE_FLOOR_TICKS_PER_SECOND),
            ratio_to_raw_party,
            raw_party_sim: raw,
            env_step: result,
        });
    }
    Ok(PartyBenchReport {
        schema: "autoplay-party-bench/1",
        build_profile: if cfg!(debug_assertions) {
            "debug (debug_assertions on: not a throughput number)"
        } else {
            "release (debug_assertions off)"
        },
        cpu_model: cpu_model(),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        solo_scenario: SOLO,
        party_scenario: PARTY,
        seat: seat_name(options.seat),
        cf02_rules: options.cf02_rules,
        rewards: match &options.rewards {
            super::config::RewardsMode::Off => String::new(),
            mode => mode.name().to_owned(),
        },
        episodes: options.episodes,
        repeat: options.repeat,
        solo_env_step: solo_result,
        arms,
        notes: vec![
            "Simulated ticks per second of the native loop on one thread; frame rendering is not measured.",
            "Every env plays the same fixed legal action stream and counts its own executed ticks; reset is inside the timed region.",
            "The party env also feeds the party metrics accumulator, the CINE adapter and the glance and companion logs every tick.",
            "ratio_to_solo compares two different sims (the party step runs two heroes, the follower or the companion AI and the nav); ratio_to_raw_party is the harness cost alone.",
            "Single process, single thread; wall-clock numbers vary with machine load.",
        ],
    })
}

impl PartyBenchReport {
    pub fn to_text(&self) -> String {
        let mut text = format!(
            "AUTOPLAY-02a party throughput: {} (party) against {} (solo), seat {}, cf02_rules {}{}, {} episodes x {} repeats\n  build: {}\n  cpu: {} ({} {})\n",
            self.party_scenario,
            self.solo_scenario,
            self.seat,
            self.cf02_rules,
            if self.rewards.is_empty() {
                String::new()
            } else {
                format!(", rewards {}", self.rewards)
            },
            self.episodes,
            self.repeat,
            self.build_profile,
            self.cpu_model,
            self.os,
            self.arch
        );
        text.push_str(&format!(
            "  {:<22} median {:>12.0} ticks/s (min {:.0}, max {:.0}, work {} per repeat)\n",
            "solo env_step",
            self.solo_env_step.per_second_median,
            self.solo_env_step.per_second_min,
            self.solo_env_step.per_second_max,
            self.solo_env_step.work_per_repeat
        ));
        for arm in &self.arms {
            text.push_str(&format!(
                "  {:<22} median {:>12.0} ticks/s (min {:.0}, max {:.0}, work {} per repeat)  ratio to solo {:.3}, raw party sim {:.0} ticks/s, ratio to raw party sim {:.3}, Q44 raw-ratio gate (>= 0.65) {}, Q44 release floor (>= 200000 ticks/s) {}\n",
                arm.companion,
                arm.env_step.per_second_median,
                arm.env_step.per_second_min,
                arm.env_step.per_second_max,
                arm.env_step.work_per_repeat,
                arm.ratio_to_solo,
                arm.raw_party_sim.per_second_median,
                arm.ratio_to_raw_party,
                if arm.q44_raw_ratio_pass { "PASS" } else { "FAIL" },
                match arm.q44_release_floor_pass {
                    Some(true) => "PASS",
                    Some(false) => "FAIL",
                    None => "n/a (not a release build)",
                }
            ));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::{PartyBenchOptions, run_party, summarise};

    /// The party throughput report covers every companion id with finite, positive
    /// rates and both ratios (a debug build: the numbers are not a throughput claim).
    #[test]
    fn the_party_benchmark_reports_every_companion_with_finite_ratios() {
        let report = run_party(&PartyBenchOptions {
            episodes: 1,
            repeat: 1,
            seat: crate::party::HeroId::Donut,
            cf02_rules: true,
            rewards: super::super::config::RewardsMode::Off,
            assets_root: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        })
        .unwrap();
        assert_eq!(report.arms.len(), 6);
        assert!(report.solo_env_step.per_second_median > 0.0);
        for arm in &report.arms {
            assert!(arm.env_step.per_second_median > 0.0, "{}", arm.companion);
            assert!(
                arm.raw_party_sim.per_second_median > 0.0,
                "{}",
                arm.companion
            );
            assert!(arm.ratio_to_solo.is_finite() && arm.ratio_to_raw_party.is_finite());
            assert_eq!(
                arm.env_step.work_per_repeat,
                arm.raw_party_sim.work_per_repeat
            );
        }
        assert!(report.to_text().contains("ratio to raw party sim"));
        assert!(
            run_party(&PartyBenchOptions {
                episodes: 0,
                repeat: 1,
                seat: crate::party::HeroId::Carl,
                cf02_rules: false,
                rewards: super::super::config::RewardsMode::Off,
                assets_root: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")),
            })
            .is_err()
        );
    }

    #[test]
    fn the_median_of_an_even_repeat_averages_the_middle_values() {
        let mut even = [4.0, 1.0, 3.0, 2.0];
        assert_eq!(summarise("m", 1, &mut even, true).per_second_median, 2.5);
        let mut odd = [5.0, 1.0, 3.0];
        assert_eq!(summarise("m", 1, &mut odd, true).per_second_median, 3.0);
    }
}
