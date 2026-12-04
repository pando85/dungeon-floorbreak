//! The COMPANION-AI-01 01E report (EXT-1B part 1): the `never` against
//! `factual` comparison and the mechanical D-KILL recommendation.
//!
//! The grid is EXT-Q07: the six companion ids x the two seats x the six
//! combat layouts x the three seat policies x the seeds, all under
//! `cf02_rules = true`. The report is a pure function of the episodes (no
//! wall-clock time, no machine path, no commit), so two runs are
//! byte-identical. The CPU timing of the companion layer is measured in the
//! same run but lives in its own text file, because clock readings are not
//! reproducible.
//!
//! The D-KILL rule (EXT-Q08) reads the **Carl seat** (the EXT-1A finding of the
//! batch-21 note: with Donut seated AI Carl stays passive in the `cf02` sets,
//! so the kill policy would never be exercised) and only the policies
//! `approach_and_attack` and `reactive_survivor`. The spec text also says
//! "pools both seats"; that reading is printed beside the rule as an
//! informational variant (EXT-Q45) and never decides the recommendation.

use std::fmt::Write as _;

use serde::Serialize;

use super::super::bots::make_bot;
use super::super::config::AutoplayConfig;
use super::super::eval::{
    PartyArmFile, RunIdentity, party_invariants, run_party_episode, split_name,
};
use super::super::metrics::{EpisodeContext, EpisodeMetrics};
use super::super::replay;
use super::metrics::{ASSIST_WINDOW_TICKS, PartyArmSummary, arm_table};
use super::scenario::{self as pscenario, COMPANION_IDS};
use super::{PartyAutoplayEnv, seat_name};
use crate::combat_scene::{set_companion_timing, take_companion_timings};
use crate::party::HeroId;

/// The schema of `companion_01e.json`.
pub const REPORT_SCHEMA: &str = "companion-01e-report/1";

/// The two policies the D-KILL rule reads (EXT-Q08): `random_legal` is noise.
pub const DKILL_POLICIES: [&str; 2] = ["approach_and_attack", "reactive_survivor"];

/// Criterion (a): factual success rate may trail never by this much (2 points).
pub const SUCCESS_MARGIN: f64 = 0.02;
/// Criterion (b): at most this many steals per 100 defeats under factual.
pub const STEALS_PER_100_MAX: f64 = 5.0;
/// Criterion (c): the seat takes at least this share of the kills.
pub const SEAT_SHARE_MIN: f64 = 0.5;
/// Criterion (d): factual mean clear ticks <= never's times this.
pub const CLEAR_TICKS_FACTOR: f64 = 1.05;

/// The (factual, never) pairs the rule compares (EXT-Q08).
pub const DKILL_PAIRS: [(&str, &str); 2] = [
    ("cf02_free", "cf02_free_never"),
    ("companion_v0_factual", "companion_v0_never"),
];

/// Settings of one report run.
#[derive(Debug, Clone)]
pub struct GridOptions {
    /// First seed and number of seeds (inclusive range, EXT-Q07 uses 0..15).
    pub first_seed: u64,
    pub seeds: u32,
    pub max_ticks: u64,
    pub assets_root: std::path::PathBuf,
}

/// One arm and seat: every episode of the grid cell, in scenario, policy, seed order.
#[derive(Debug, Clone)]
pub struct GridRun {
    pub arm: &'static str,
    pub seat: HeroId,
    pub kill_policy: String,
    pub episodes: Vec<EpisodeMetrics>,
}

/// The companion layer's CPU time per active tick of one arm (both seats).
#[derive(Debug, Clone, PartialEq)]
pub struct ArmTiming {
    pub arm: &'static str,
    pub ticks: u64,
    pub mean_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
}

/// The whole grid: its runs and the timing samples.
#[derive(Debug, Clone)]
pub struct Grid {
    pub options: GridOptions,
    pub runs: Vec<GridRun>,
    pub timing: Vec<ArmTiming>,
}

pub(crate) fn timing_of(arm: &'static str, mut nanos: Vec<u32>) -> ArmTiming {
    nanos.sort_unstable();
    let n = nanos.len();
    if n == 0 {
        return ArmTiming {
            arm,
            ticks: 0,
            mean_us: 0.0,
            p99_us: 0.0,
            max_us: 0.0,
        };
    }
    let sum: u64 = nanos.iter().map(|v| u64::from(*v)).sum();
    // Nearest rank: the smallest sample with at least 99% of the samples at or below it.
    let rank = (n * 99).div_ceil(100).max(1) - 1;
    ArmTiming {
        arm,
        ticks: n as u64,
        mean_us: sum as f64 / n as f64 / 1000.0,
        p99_us: f64::from(nanos[rank]) / 1000.0,
        max_us: f64::from(nanos[n - 1]) / 1000.0,
    }
}

/// Run the whole grid. Every arm runs under `cf02_rules = true` (EXT-Q07).
pub fn run_grid(options: &GridOptions) -> Result<Grid, String> {
    if options.seeds == 0 {
        return Err("the grid needs at least one seed".into());
    }
    let identity = RunIdentity {
        commit: String::new(),
        kit_hash: replay::kit_content_hash(&options.assets_root).map_err(|e| e.to_string())?,
    };
    let mut runs = Vec::new();
    let mut timing = Vec::new();
    for arm in COMPANION_IDS {
        let kill_policy = pscenario::kill_policy_label(arm)
            .ok_or_else(|| format!("unknown companion {arm}"))?
            .to_string();
        let mut nanos: Vec<u32> = Vec::new();
        for seat in HeroId::ALL {
            set_companion_timing(true);
            let mut episodes = Vec::new();
            for entry in pscenario::roster(arm).map_err(|e| e.to_string())? {
                let mut config = AutoplayConfig::party_solo(entry.id, seat, arm);
                config.max_ticks = options.max_ticks;
                config.cf02_rules = true;
                let mut env = PartyAutoplayEnv::new(config, &options.assets_root)
                    .map_err(|e| e.to_string())?;
                for policy in super::super::bots::BOT_IDS {
                    let mut bot = make_bot(policy).map_err(|e| e.to_string())?;
                    for index in 0..options.seeds {
                        let seed = options.first_seed.wrapping_add(u64::from(index));
                        let ctx = EpisodeContext {
                            episode: index + 1,
                            scenario: entry.id.into(),
                            split: split_name(entry.split).into(),
                            policy: policy.into(),
                            requested_seed: seed,
                            replay: None,
                            action_hash: 0,
                            required_enemies: 0,
                        };
                        let (metrics, _) =
                            run_party_episode(&mut env, bot.as_mut(), seed, ctx, &identity, arm)
                                .map_err(|e| {
                                    format!(
                                        "{arm} {} {} {policy} seed {seed}: {e}",
                                        seat_name(seat),
                                        entry.id
                                    )
                                })?;
                        episodes.push(metrics);
                    }
                }
            }
            nanos.extend(take_companion_timings());
            set_companion_timing(false);
            runs.push(GridRun {
                arm,
                seat,
                kill_policy: kill_policy.clone(),
                episodes,
            });
        }
        timing.push(timing_of(arm, nanos));
    }
    Ok(Grid {
        options: options.clone(),
        runs,
        timing,
    })
}

// -------------------------------------------------------------- selection --

/// The episodes of `arm` on the given seats and policies, in grid order.
fn select<'a>(
    grid: &'a Grid,
    arm: &str,
    seats: &[HeroId],
    policies: &[&str],
) -> Vec<&'a EpisodeMetrics> {
    grid.runs
        .iter()
        .filter(|r| r.arm == arm && seats.contains(&r.seat))
        .flat_map(|r| r.episodes.iter())
        .filter(|e| policies.contains(&e.policy.as_str()))
        .collect()
}

// ------------------------------------------------------------ the D-KILL rule --

/// One criterion of the D-KILL rule with its measured values.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Criterion {
    pub id: &'static str,
    pub rule: &'static str,
    /// The factual arm's value (`null`: not measurable, which fails the criterion).
    pub factual: Option<f64>,
    /// The never arm's value.
    pub never: Option<f64>,
    /// The bound the factual value is held to.
    pub bound: Option<f64>,
    pub pass: bool,
}

/// What switching one pair from `never` to `factual` changes, episode by episode.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PairedChange {
    pub episodes: u64,
    /// Episodes whose final state hash is identical under both policies.
    pub identical: u64,
    pub differing: u64,
    /// Differing episodes whose outcome (success, defeat, timeout) changed.
    pub outcome_changed: u64,
    /// Mean of `factual ticks - never ticks` over the differing episodes.
    pub mean_tick_delta_differing: Option<f64>,
    pub factual_distinct_trajectories: u64,
    pub never_distinct_trajectories: u64,
}

/// The rule applied to one pair on one selection of episodes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PairVerdict {
    pub factual_arm: &'static str,
    pub never_arm: &'static str,
    pub factual: PartyArmSummary,
    pub never: PartyArmSummary,
    pub criteria: Vec<Criterion>,
    pub all_pass: bool,
    pub change: PairedChange,
}

/// One reading of the rule: a seat selection and a policy selection.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reading {
    pub name: &'static str,
    /// Whether this reading decides the recommendation.
    pub decides: bool,
    pub seats: Vec<&'static str>,
    pub policies: Vec<&'static str>,
    pub pairs: Vec<PairVerdict>,
    /// `factual` only if every pair passes every criterion.
    pub recommendation: &'static str,
}

fn distinct(eps: &[&EpisodeMetrics]) -> u64 {
    let mut seen = std::collections::BTreeSet::new();
    for e in eps {
        seen.insert((
            e.scenario.as_str(),
            e.policy.as_str(),
            e.trajectory_hash.as_str(),
        ));
    }
    seen.len() as u64
}

fn paired(factual: &[&EpisodeMetrics], never: &[&EpisodeMetrics]) -> PairedChange {
    let (mut identical, mut differing, mut outcome_changed) = (0u64, 0u64, 0u64);
    let mut delta_sum = 0i64;
    // Both selections come from the same grid order, so index i is the same
    // (seat, scenario, policy, seed) on both sides. This is a correctness invariant of the
    // pairing (a misaligned pair would silently compare two different episodes and print a
    // plausible number), so it is a real `assert!` in release builds too (the report is run
    // from a release binary), not a debug-only check.
    assert_eq!(
        factual.len(),
        never.len(),
        "the paired arms must have the same episodes"
    );
    for (f, n) in factual.iter().zip(never) {
        assert_eq!(
            (&f.scenario, &f.policy, f.requested_seed),
            (&n.scenario, &n.policy, n.requested_seed),
            "paired episodes must be the same scenario, policy and seed"
        );
        if f.final_state_hash == n.final_state_hash {
            identical += 1;
        } else {
            differing += 1;
            outcome_changed += u64::from(f.outcome != n.outcome);
            delta_sum += f.ticks as i64 - n.ticks as i64;
        }
    }
    PairedChange {
        episodes: factual.len() as u64,
        identical,
        differing,
        outcome_changed,
        mean_tick_delta_differing: (differing > 0).then(|| delta_sum as f64 / differing as f64),
        factual_distinct_trajectories: distinct(factual),
        never_distinct_trajectories: distinct(never),
    }
}

/// Apply criteria (a) to (d) of EXT-Q08 to one pair. A criterion that cannot be
/// measured (no defeats, no kills, no successful episode) fails: the
/// conservative reading is `never`.
pub fn judge(factual: &PartyArmSummary, never: &PartyArmSummary) -> Vec<Criterion> {
    let a_bound = never.success_rate - SUCCESS_MARGIN;
    let a = Criterion {
        id: "a",
        rule: "factual success rate >= never success rate - 2 percentage points",
        factual: Some(factual.success_rate),
        never: Some(never.success_rate),
        bound: Some(a_bound),
        pass: factual.success_rate + 1e-9 >= a_bound,
    };
    let b = Criterion {
        id: "b",
        rule: "steals <= 5 per 100 defeats (factual arm)",
        factual: factual.steals_per_100_defeats,
        never: never.steals_per_100_defeats,
        bound: Some(STEALS_PER_100_MAX),
        pass: factual
            .steals_per_100_defeats
            .is_some_and(|v| v <= STEALS_PER_100_MAX),
    };
    let c = Criterion {
        id: "c",
        rule: "seat kill share >= 50% (factual arm)",
        factual: factual.seat_kill_share,
        never: never.seat_kill_share,
        bound: Some(SEAT_SHARE_MIN),
        pass: factual.seat_kill_share.is_some_and(|v| v >= SEAT_SHARE_MIN),
    };
    let measurable = factual.successes > 0 && never.successes > 0;
    let d_bound = never.mean_clear_ticks * CLEAR_TICKS_FACTOR;
    let d = Criterion {
        id: "d",
        rule: "factual mean clear ticks <= never mean clear ticks x 1.05",
        factual: (factual.successes > 0).then_some(factual.mean_clear_ticks),
        never: (never.successes > 0).then_some(never.mean_clear_ticks),
        bound: (never.successes > 0).then_some(d_bound),
        pass: measurable && factual.mean_clear_ticks <= d_bound + 1e-9,
    };
    vec![a, b, c, d]
}

fn reading(
    grid: &Grid,
    name: &'static str,
    decides: bool,
    seats: &[HeroId],
    policies: &[&'static str],
) -> Reading {
    let pairs: Vec<PairVerdict> = DKILL_PAIRS
        .iter()
        .map(|(factual_arm, never_arm)| {
            let f = select(grid, factual_arm, seats, policies);
            let n = select(grid, never_arm, seats, policies);
            let factual = PartyArmSummary::of(factual_arm, &f);
            let never = PartyArmSummary::of(never_arm, &n);
            let criteria = judge(&factual, &never);
            PairVerdict {
                factual_arm,
                never_arm,
                all_pass: criteria.iter().all(|c| c.pass),
                change: paired(&f, &n),
                factual,
                never,
                criteria,
            }
        })
        .collect();
    let recommendation = if pairs.iter().all(|p| p.all_pass) {
        "factual"
    } else {
        "never"
    };
    Reading {
        name,
        decides,
        seats: seats.iter().map(|s| seat_name(*s)).collect(),
        policies: policies.to_vec(),
        pairs,
        recommendation,
    }
}

// ------------------------------------------------------------------ report --

/// One arm and seat row of the report (pooled over scenarios and policies),
/// with the numbers the arm table does not carry.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArmRow {
    pub summary: PartyArmSummary,
    pub arm: &'static str,
    pub seat: &'static str,
    pub kill_policy: String,
    pub by_policy: Vec<PartyArmSummary>,
    /// Distinct (scenario, policy, trajectory) triples over the episodes: the
    /// real sample size, since a deterministic policy repeats one trajectory.
    pub distinct_trajectories: u64,
    /// `Mana(CastRejected)` events of the companion hero (EXT-Q10).
    pub companion_dry_presses: u64,
    /// The same on the two biscuit layouts only.
    pub companion_dry_presses_biscuit: u64,
    pub invariants: Vec<(String, bool)>,
}

/// The EXT-Q10 verification: AI-started presses that end in `Mana(CastRejected)`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EmptyPressCheck {
    pub biscuit_layouts: Vec<&'static str>,
    pub episodes: u64,
    /// Companion-hero dry presses across the whole grid.
    pub dry_presses_all_layouts: u64,
    /// Companion-hero dry presses on the biscuit layouts (the gate: must be 0).
    pub dry_presses_biscuit: u64,
    pub pass: bool,
}

/// The machine-readable report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub schema: &'static str,
    pub cf02_rules: bool,
    pub assist_window_ticks: u64,
    pub first_seed: u64,
    pub seeds: u32,
    pub max_ticks: u64,
    pub episodes_total: u64,
    pub arms: Vec<ArmRow>,
    /// The decision reading first (Carl seat), then the informational ones.
    pub readings: Vec<Reading>,
    pub recommendation: &'static str,
    pub empty_press: EmptyPressCheck,
}

const BISCUIT_LAYOUTS: [&str; 2] = ["ap2a_two_goblins_biscuit", "ap2a_two_goblins_wide_biscuit"];

fn companion_key(seat: HeroId) -> &'static str {
    seat_name(seat.other())
}

/// Build the report from a finished grid.
pub fn build_report(grid: &Grid) -> Report {
    let mut arms = Vec::new();
    let (mut dry_all, mut dry_biscuit) = (0u64, 0u64);
    let mut episodes_total = 0u64;
    for run in &grid.runs {
        let label = format!("{} {} cf02=on", run.arm, seat_name(run.seat));
        let refs: Vec<&EpisodeMetrics> = run.episodes.iter().collect();
        let by_policy: Vec<PartyArmSummary> = super::super::bots::BOT_IDS
            .iter()
            .map(|p| {
                let rows: Vec<&EpisodeMetrics> =
                    run.episodes.iter().filter(|e| e.policy == *p).collect();
                PartyArmSummary::of(&format!("{label} / {p}"), &rows)
            })
            .collect();
        let key = companion_key(run.seat);
        let (mut dry, mut biscuit) = (0u64, 0u64);
        for e in &run.episodes {
            let Some(p) = e.party.as_ref() else { continue };
            let n = u64::from(p.heroes.get(key).map_or(0, |h| h.dry_presses));
            dry += n;
            if BISCUIT_LAYOUTS.contains(&e.scenario.as_str()) {
                biscuit += n;
            }
        }
        dry_all += dry;
        dry_biscuit += biscuit;
        episodes_total += run.episodes.len() as u64;
        let summary = PartyArmSummary::of(&label, &refs);
        let file = PartyArmFile {
            schema: String::new(),
            companion: run.arm.into(),
            seat: seat_name(run.seat).into(),
            cf02_rules: true,
            kill_policy: run.kill_policy.clone(),
            pooled: summary.clone(),
            by_policy: by_policy.clone(),
        };
        arms.push(ArmRow {
            invariants: party_invariants(&file, &run.episodes),
            distinct_trajectories: distinct(&refs),
            companion_dry_presses: dry,
            companion_dry_presses_biscuit: biscuit,
            kill_policy: run.kill_policy.clone(),
            arm: run.arm,
            seat: seat_name(run.seat),
            by_policy,
            summary,
        });
    }
    let readings = vec![
        reading(
            grid,
            "decision: Carl seat, approach_and_attack + reactive_survivor",
            true,
            &[HeroId::Carl],
            &DKILL_POLICIES,
        ),
        reading(
            grid,
            "informational: both seats pooled (the spec's literal wording), the same two policies",
            false,
            &HeroId::ALL,
            &DKILL_POLICIES,
        ),
        reading(
            grid,
            "informational: Carl seat, all three policies (random_legal included)",
            false,
            &[HeroId::Carl],
            &super::super::bots::BOT_IDS,
        ),
    ];
    let recommendation = readings[0].recommendation;
    Report {
        schema: REPORT_SCHEMA,
        cf02_rules: true,
        assist_window_ticks: ASSIST_WINDOW_TICKS,
        first_seed: grid.options.first_seed,
        seeds: grid.options.seeds,
        max_ticks: grid.options.max_ticks,
        episodes_total,
        arms,
        readings,
        recommendation,
        empty_press: EmptyPressCheck {
            biscuit_layouts: BISCUIT_LAYOUTS.to_vec(),
            episodes: episodes_total,
            dry_presses_all_layouts: dry_all,
            dry_presses_biscuit: dry_biscuit,
            pass: dry_biscuit == 0,
        },
    }
}

fn fmt_opt(v: Option<f64>, digits: usize, scale: f64, suffix: &str) -> String {
    v.map_or_else(
        || "n/a".to_string(),
        |v| format!("{:.digits$}{suffix}", v * scale),
    )
}

/// The deterministic text of the report (`companion_01e.txt`).
pub fn report_text(report: &Report) -> String {
    let mut t = String::new();
    let _ = writeln!(
        t,
        "COMPANION-AI-01 01E report: the never against factual comparison (EXT-1B part 1)"
    );
    let _ = writeln!(
        t,
        "Not in this report: no ordered comparison and no order metrics (deferred with 01D, EXT-Q03); no AI Carl push kick and no predicted-indirect-kill penalty (EXT-Q09); no reward or REW-09B rows (EXT-1B part 2)."
    );
    let _ = writeln!(
        t,
        "Advice for the owner's D-KILL, not a default change: cf02_free keeps factual and companion_v0 keeps never until the owner answers."
    );
    let _ = writeln!(
        t,
        "Grid: {} arms x 2 seats x 6 layouts x 3 policies x {} seeds ({}..{}) = {} episodes, cf02_rules on, max_ticks {}, assist window {} ticks.",
        COMPANION_IDS.len(),
        report.seeds,
        report.first_seed,
        report.first_seed + u64::from(report.seeds) - 1,
        report.episodes_total,
        report.max_ticks,
        report.assist_window_ticks
    );
    let _ = writeln!(
        t,
        "The simulation has no RNG: the seed only feeds random_legal, so the other two policies repeat one trajectory per layout (see distinct below). Scripted baselines, not human skill.\n"
    );

    let _ = writeln!(
        t,
        "1. Arm table, per arm and seat (pooled over layouts and policies)"
    );
    let rows: Vec<PartyArmSummary> = report.arms.iter().map(|a| a.summary.clone()).collect();
    t.push_str(&arm_table(&rows));
    let _ = writeln!(t, "\n   by policy");
    let rows: Vec<PartyArmSummary> = report
        .arms
        .iter()
        .flat_map(|a| a.by_policy.iter().cloned())
        .collect();
    t.push_str(&arm_table(&rows));
    let _ = writeln!(
        t,
        "legend: seat_ks = seat kill share %, c_dir / c_ind = companion direct / indirect kills (ai_indirect_kills), s_ast / c_ast = assists each way, stl/100 = steals per 100 defeats, glance = kill-policy glances, s_hurt = seat HeroHurt per episode, pr/min = companion presses per minute, regroup = regroups per episode, boss/cine = boss_ai_kills / cine_companion_moments."
    );
    let _ = writeln!(
        t,
        "\n   distinct trajectories (of the episodes of the arm and seat)"
    );
    for a in &report.arms {
        let _ = writeln!(
            t,
            "   {:<24} {:<5} kill_policy {:<8} {:>4} of {}",
            a.arm, a.seat, a.kill_policy, a.distinct_trajectories, a.summary.episodes
        );
    }

    let _ = writeln!(t, "\n2. D-KILL recommendation rule (EXT-Q08)");
    for r in &report.readings {
        let _ = writeln!(
            t,
            "\n   {} [{}]",
            r.name,
            if r.decides {
                "decides"
            } else {
                "informational"
            }
        );
        for p in &r.pairs {
            let _ = writeln!(
                t,
                "   pair {} (factual) against {} (never), {} + {} episodes",
                p.factual_arm, p.never_arm, p.factual.episodes, p.never.episodes
            );
            for c in &p.criteria {
                let pct = matches!(c.id, "a" | "c");
                let (scale, suffix, digits) = if pct { (100.0, "%", 1) } else { (1.0, "", 1) };
                let _ = writeln!(
                    t,
                    "     {} ({}): factual {}, never {}, bound {} -> {}",
                    c.id,
                    c.rule,
                    fmt_opt(c.factual, digits, scale, suffix),
                    fmt_opt(c.never, digits, scale, suffix),
                    fmt_opt(c.bound, digits, scale, suffix),
                    if c.pass { "PASS" } else { "FAIL" }
                );
            }
            let ch = &p.change;
            let _ = writeln!(
                t,
                "     what factual changes: {} of {} paired episodes end in a different state ({} identical), {} changed outcome, mean ticks {} on the differing ones; distinct trajectories factual {} against never {}",
                ch.differing,
                ch.episodes,
                ch.identical,
                ch.outcome_changed,
                ch.mean_tick_delta_differing
                    .map_or_else(|| "n/a".to_string(), |d| format!("{d:+.1}")),
                ch.factual_distinct_trajectories,
                ch.never_distinct_trajectories
            );
            let _ = writeln!(
                t,
                "     pair verdict: {}",
                if p.all_pass {
                    "all criteria pass"
                } else {
                    "a criterion fails"
                }
            );
        }
        let _ = writeln!(t, "   reading recommendation: {}", r.recommendation);
    }
    let _ = writeln!(
        t,
        "\n   D-KILL recommendation (decision reading): {}",
        report.recommendation
    );

    let _ = writeln!(t, "\n3. empty_press after the biscuit (EXT-Q10)");
    let e = &report.empty_press;
    let _ = writeln!(
        t,
        "   Mana(CastRejected) of the companion hero, over {} episodes: {} on the biscuit layouts ({}), {} on all layouts -> {}",
        e.episodes,
        e.dry_presses_biscuit,
        e.biscuit_layouts.join(", "),
        e.dry_presses_all_layouts,
        if e.pass { "PASS (0)" } else { "FAIL" }
    );

    let _ = writeln!(t, "\n4. Attribution invariants (EXT-1A), per arm and seat");
    for a in &report.arms {
        let failed: Vec<&str> = a
            .invariants
            .iter()
            .filter(|(_, ok)| !ok)
            .map(|(n, _)| n.as_str())
            .collect();
        let _ = writeln!(
            t,
            "   {:<24} {:<5} {} ({} checks)",
            a.arm,
            a.seat,
            if failed.is_empty() {
                "PASS".to_string()
            } else {
                format!("FAIL: {}", failed.join("; "))
            },
            a.invariants.len()
        );
    }
    t
}

/// The CPU timing text (`companion_01e_timing.txt`): wall-clock readings of this
/// run, so it is **not** reproducible and not part of the byte-identity check.
pub fn timing_text(grid: &Grid) -> String {
    let mut t = String::new();
    let _ = writeln!(
        t,
        "01E CPU profiling (EXT-1B part 1): the companion layer per active tick, no gate."
    );
    let _ = writeln!(
        t,
        "Wall-clock readings of one run of this build on one thread: not reproducible, not part of the byte-identical report."
    );
    let _ = writeln!(
        t,
        "The timed region is `CombatState::companion_inputs`: the director step plus the nav follow, the off-screen regroup and the autonomy layer that feed it. Both seats of the arm are pooled."
    );
    let _ = writeln!(
        t,
        "{:<24} {:>10} {:>10} {:>10} {:>10}",
        "arm", "ticks", "mean us", "p99 us", "max us"
    );
    for a in &grid.timing {
        if a.ticks == 0 {
            let _ = writeln!(
                t,
                "{:<24} {:>10} {:>10} {:>10} {:>10}",
                a.arm, 0, "n/a", "n/a", "n/a"
            );
        } else {
            let _ = writeln!(
                t,
                "{:<24} {:>10} {:>10.2} {:>10.2} {:>10.2}",
                a.arm, a.ticks, a.mean_us, a.p99_us, a.max_us
            );
        }
    }
    let _ = writeln!(
        t,
        "(follow_and_jump_bot has no companion layer: it never enters the timed region.)"
    );
    t
}

/// `companion_01e_arms.csv`: one row per arm and seat, then one per policy.
pub fn arms_csv(report: &Report) -> String {
    let mut csv = String::from(super::metrics::PARTY_AGGREGATE_CSV_HEADER);
    csv.push('\n');
    for a in &report.arms {
        csv.push_str(&a.summary.csv_row());
        csv.push('\n');
        for p in &a.by_policy {
            csv.push_str(&p.csv_row());
            csv.push('\n');
        }
    }
    csv
}
