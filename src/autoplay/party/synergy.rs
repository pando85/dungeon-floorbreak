//! REW-09B AI-synergy rows (EXT-1B part 2, EXT-Q11): does a companion farm, dominate or
//! double-pay the rewards?
//!
//! The grid is 2 arms (`cf02_free`, `cf02_free_never`) x 2 seats x the 6 combat layouts x 4 seat
//! policies (`approach_and_attack`, `reactive_survivor`, and REW-09A's `jab_farm` and `kick_farm`)
//! x the seeds, each under the rewards `off` and under both REW-D intensities (`standard`, `bold`),
//! all under `cf02_rules = true`. The env reads the privileged reward diagnostics after the
//! episode for this report only; the policies play the same observation and the same party reward
//! as with the rewards off (a test pins it).
//!
//! **Hard gates** (any failure fails the PR; each one has a test and a row in the report):
//! `ai_only_momentum_grants = 0`, `duplicate_payouts = 0` with at most one team grant per target
//! (`rwd_ai_assist_no_double_pay`), no grant to a companion-driven hero and no notoriety point for
//! a `Companion` source. **Targets** (reported; a miss is a finding for the orchestrator, not a
//! retune): seat success, seat passivity, the companion's share of awarded style points and the
//! anti-farm grants per minute against the REW-09A solo baseline of the same bot.
//!
//! The report is a pure function of the episodes: integers only (rates are per mille), no wall
//! clock, no path, no commit, so two runs are byte-identical.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;

use serde::Serialize;

use super::super::action::ActionV1;
use super::super::bots::{Bot, make_bot};
use super::super::config::{AutoplayConfig, RewardsMode};
use super::super::eval::{RunIdentity, run_party_episode, split_name};
use super::super::metrics::EpisodeContext;
use super::super::observation::ObservationV1;
use super::super::replay;
use super::super::rewards_report::{self, DEFAULT_SEEDS, FARM_POLICIES, strike_loop_action};
use super::scenario as pscenario;
use super::{PartyAutoplayEnv, seat_name};
use crate::party::HeroId;

/// The schema of the `ai_synergy` section.
pub const AI_SYNERGY_SCHEMA: &str = "rewards-ai-synergy/1";

/// The two arms of the rows (EXT-Q11): the free companion under each kill policy.
pub const AI_ARMS: [&str; 2] = ["cf02_free", "cf02_free_never"];

/// The seat policies that play the layouts (the success, passivity and share rows read these).
pub const PLAY_POLICIES: [&str; 2] = ["approach_and_attack", "reactive_survivor"];

/// The rewards modes of the grid, in report order: the control and the two REW-D intensities.
pub const AI_MODES: [&str; 3] = ["off", "standard", "bold"];

/// Targets: seat success rate with rewards on is at least the off rate minus this (5 points).
pub const SUCCESS_MARGIN_PERMILLE: u32 = 50;
/// Targets: seat passivity with rewards on is at most the off share plus this (5 points).
pub const PASSIVITY_MARGIN_PERMILLE: u32 = 50;
/// Targets: the companion's share of awarded style points stays at or under this (the "AI
/// dominates" stop trigger of roadmap section E).
pub const COMPANION_SHARE_MAX_PERMILLE: u32 = 500;
/// 1 minute of the sim, in ticks.
const MINUTE_TICKS: u64 = 3600;

// ------------------------------------------------------------- farm bots --

/// REW-09A's anti-farm loops as seat policies of the party env: walk at the nearest visible enemy,
/// face it, then pulse one strike every `period` ticks. They read the player's observation only
/// (the `Bot` contract). Not part of `BOT_IDS`: the 01E grid and every eval keep their three bots.
#[derive(Debug, Clone)]
pub struct FarmBot {
    id: &'static str,
    kick: bool,
    tick: u32,
}

impl FarmBot {
    /// `jab_farm` (a jab every 6 ticks) or `kick_farm` (a kick every 8 ticks).
    pub fn new(id: &str) -> Option<Self> {
        match id {
            "jab_farm" => Some(Self {
                id: "jab_farm",
                kick: false,
                tick: 0,
            }),
            "kick_farm" => Some(Self {
                id: "kick_farm",
                kick: true,
                tick: 0,
            }),
            _ => None,
        }
    }
}

impl Bot for FarmBot {
    fn id(&self) -> &'static str {
        self.id
    }

    fn reset(&mut self, _seed: u64) {
        self.tick = 0;
    }

    fn act(&mut self, obs: &ObservationV1) -> ActionV1 {
        self.tick += 1;
        strike_loop_action(obs, self.tick, self.kick)
    }
}

/// A seat policy of the grid by id: a shipped bot or a farm loop.
pub fn make_policy(id: &str) -> Result<Box<dyn Bot>, String> {
    if let Some(farm) = FarmBot::new(id) {
        return Ok(Box::new(farm));
    }
    make_bot(id).map_err(|e| e.to_string())
}

// ----------------------------------------------------------------- grid --

/// Settings of one run.
#[derive(Debug, Clone)]
pub struct SynergyOptions {
    pub first_seed: u64,
    pub seeds: u32,
    pub max_ticks: u64,
    pub assets_root: PathBuf,
}

impl SynergyOptions {
    /// The full grid (seeds 0..15) of the work order.
    pub fn full(assets_root: PathBuf) -> Self {
        Self {
            first_seed: 0,
            seeds: 16,
            max_ticks: super::super::config::DEFAULT_MAX_TICKS,
            assets_root,
        }
    }

    /// The quick grid (seeds 0..3).
    pub fn quick(assets_root: PathBuf) -> Self {
        Self {
            seeds: 4,
            ..Self::full(assets_root)
        }
    }
}

/// The counters of one cell (arm, seat, policy, mode), pooled over the layouts and seeds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Cell {
    pub episodes: u32,
    pub successes: u32,
    pub defeats: u32,
    pub ticks: u64,
    /// Seat ticks with a neutral stick and no button.
    pub idle_ticks: u64,
    /// Distinct trajectories over the seeds, summed over the layouts of the cell: a deterministic
    /// policy on a seed-independent sim plays one trajectory however many seeds are asked for.
    pub distinct_trajectories: u32,
    // The reward counters (0 while the rewards are off).
    pub facts: u32,
    pub eligible: u32,
    pub scopes: u32,
    pub grants: u32,
    pub duplicate_payouts: u32,
    pub ai_only_grants: u32,
    pub grants_to_human_hero: u32,
    pub grants_to_companion_hero: u32,
    /// The most grants one target set off in one scope, over the cell's episodes.
    pub max_grants_per_target: u32,
    pub facts_human: u32,
    pub facts_companion: u32,
    pub points_human: u32,
    pub points_companion: u32,
    pub companion_scoring_facts: u32,
    pub notoriety_counted_human: u32,
    pub notoriety_counted_companion: u32,
    pub human_finish_on_companion_setup: u32,
}

impl Cell {
    fn add(&mut self, other: &Cell) {
        self.episodes += other.episodes;
        self.successes += other.successes;
        self.defeats += other.defeats;
        self.ticks += other.ticks;
        self.idle_ticks += other.idle_ticks;
        self.distinct_trajectories += other.distinct_trajectories;
        self.facts += other.facts;
        self.eligible += other.eligible;
        self.scopes += other.scopes;
        self.grants += other.grants;
        self.duplicate_payouts += other.duplicate_payouts;
        self.ai_only_grants += other.ai_only_grants;
        self.grants_to_human_hero += other.grants_to_human_hero;
        self.grants_to_companion_hero += other.grants_to_companion_hero;
        self.max_grants_per_target = self.max_grants_per_target.max(other.max_grants_per_target);
        self.facts_human += other.facts_human;
        self.facts_companion += other.facts_companion;
        self.points_human += other.points_human;
        self.points_companion += other.points_companion;
        self.companion_scoring_facts += other.companion_scoring_facts;
        self.notoriety_counted_human += other.notoriety_counted_human;
        self.notoriety_counted_companion += other.notoriety_counted_companion;
        self.human_finish_on_companion_setup += other.human_finish_on_companion_setup;
    }
}

/// One row of the cell table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CellRow {
    pub arm: String,
    pub seat: String,
    pub policy: String,
    pub mode: String,
    #[serde(flatten)]
    pub cell: Cell,
}

/// A hard gate: the observed value must equal `limit`'s rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GateRow {
    pub id: String,
    pub value: u32,
    /// `= 0` or `<= 1`.
    pub rule: String,
    pub pass: bool,
}

/// A reported target of one arm, seat and intensity (a miss is a finding, not a retune).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TargetRow {
    pub id: String,
    pub arm: String,
    pub seat: String,
    pub policy: String,
    pub mode: String,
    /// The rewards-off reference of the same pool, per mille (success, passivity) or the solo
    /// baseline in grants per minute times 1000 (anti-farm); 0 for the share row.
    pub reference: u32,
    /// The rewards-on value: per mille, or grants per minute times 1000.
    pub value: u32,
    pub rule: String,
    pub met: bool,
}

/// The REW-09A solo baseline of one anti-farm bot at one intensity (the CF02 arena, Carl seated).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BaselineRow {
    pub policy: String,
    pub mode: String,
    pub episodes: u32,
    pub ticks: u64,
    pub grants: u32,
}

/// The `ai_synergy` section of the rewards report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AiSynergyReport {
    pub schema: String,
    pub arms: Vec<String>,
    pub seats: Vec<String>,
    pub layouts: Vec<String>,
    pub policies: Vec<String>,
    pub modes: Vec<String>,
    pub first_seed: u64,
    pub seeds: u32,
    pub max_ticks: u64,
    pub episodes: u32,
    pub ticks: u64,
    pub tuning_hash: String,
    pub gates: Vec<GateRow>,
    pub targets: Vec<TargetRow>,
    pub baseline: Vec<BaselineRow>,
    pub cells: Vec<CellRow>,
    pub notes: Vec<String>,
}

fn rate(part: u64, whole: u64) -> u32 {
    (part * 1000).checked_div(whole).unwrap_or(0) as u32
}

/// Grants per minute times 1000.
fn per_minute_milli(grants: u32, ticks: u64) -> u32 {
    if ticks == 0 {
        0
    } else {
        (u128::from(grants) * u128::from(MINUTE_TICKS) * 1000 / u128::from(ticks)) as u32
    }
}

/// The cells of one (arm, seat) pair as `(policy, mode, cell)`.
type PairResult = Result<Vec<(String, String, Cell)>, String>;

/// Run one (arm, seat) pair over every layout, policy, mode and seed.
fn run_pair(
    options: &SynergyOptions,
    identity: &RunIdentity,
    arm: &'static str,
    seat: HeroId,
) -> PairResult {
    let mut cells: BTreeMap<(String, String), Cell> = BTreeMap::new();
    let policies: Vec<&str> = PLAY_POLICIES
        .iter()
        .chain(FARM_POLICIES.iter())
        .copied()
        .collect();
    for entry in pscenario::roster(arm).map_err(|e| e.to_string())? {
        for mode in AI_MODES {
            let mut config = AutoplayConfig::party_solo(entry.id, seat, arm);
            config.max_ticks = options.max_ticks;
            config.cf02_rules = true;
            config.rewards = RewardsMode::parse(mode).map_err(|e| e.to_string())?;
            let mut env =
                PartyAutoplayEnv::new(config, &options.assets_root).map_err(|e| e.to_string())?;
            for policy in &policies {
                let mut bot = make_policy(policy)?;
                let mut trajectories = BTreeSet::new();
                let cell = cells
                    .entry(((*policy).to_owned(), mode.to_owned()))
                    .or_default();
                for index in 0..options.seeds {
                    let seed = options.first_seed.wrapping_add(u64::from(index));
                    let ctx = EpisodeContext {
                        episode: index + 1,
                        scenario: entry.id.into(),
                        split: split_name(entry.split).into(),
                        policy: (*policy).into(),
                        requested_seed: seed,
                        replay: None,
                        action_hash: 0,
                        required_enemies: 0,
                    };
                    let (metrics, _) =
                        run_party_episode(&mut env, bot.as_mut(), seed, ctx, identity, arm)
                            .map_err(|e| {
                                format!(
                                    "{arm} {} {} {policy} {mode} seed {seed}: {e}",
                                    seat_name(seat),
                                    entry.id
                                )
                            })?;
                    trajectories.insert(metrics.trajectory_hash.clone());
                    let mut one = Cell {
                        episodes: 1,
                        successes: u32::from(metrics.outcome == "success"),
                        defeats: u32::from(metrics.outcome == "defeat"),
                        ticks: metrics.ticks,
                        idle_ticks: metrics.action_usage.idle_ticks,
                        ..Cell::default()
                    };
                    if let (Some(diag), Some(syn)) = (env.reward_diagnostics(), env.synergy_stats())
                    {
                        one.facts = diag.style.facts;
                        one.eligible = diag.style.eligible;
                        one.scopes = diag.style.scopes;
                        one.grants = diag.momentum.grants;
                        one.duplicate_payouts = diag.style.duplicate_payouts;
                        one.ai_only_grants = syn.ai_only_grants;
                        one.grants_to_human_hero = syn.grants[0];
                        one.grants_to_companion_hero = syn.grants[1];
                        one.max_grants_per_target = syn.max_grants_per_target;
                        one.facts_human = syn.facts[0];
                        one.facts_companion = syn.facts[1];
                        one.points_human = syn.points[0];
                        one.points_companion = syn.points[1];
                        one.companion_scoring_facts = syn.companion_scoring_facts;
                        one.notoriety_counted_human = syn.notoriety_counted[0];
                        one.notoriety_counted_companion = syn.notoriety_counted[1];
                        one.human_finish_on_companion_setup = syn.human_finish_on_companion_setup;
                    }
                    cell.add(&one);
                }
                cell.distinct_trajectories += trajectories.len() as u32;
            }
        }
    }
    Ok(cells
        .into_iter()
        .map(|((policy, mode), cell)| (policy, mode, cell))
        .collect())
}

/// The REW-09A solo baseline of the anti-farm bots at `mode` (the CF02 arena, Carl seated, the
/// CF02 assistant as Donut, the REW-09A seed set and episode length).
fn solo_baseline(options: &SynergyOptions, mode: &str) -> Result<Vec<BaselineRow>, String> {
    let kit = crate::cf02::arena::load_arena(&options.assets_root)?;
    let run = || -> Result<Vec<BaselineRow>, String> {
        let mut rows = Vec::new();
        for policy in FARM_POLICIES {
            let mut row = BaselineRow {
                policy: policy.to_owned(),
                mode: mode.to_owned(),
                episodes: 0,
                ticks: 0,
                grants: 0,
            };
            for seed in DEFAULT_SEEDS {
                let e = rewards_report::run_episode(
                    &kit,
                    policy,
                    seed,
                    true,
                    rewards_report::DEFAULT_MAX_TICKS,
                )?;
                row.episodes += 1;
                row.ticks += e.ticks;
                row.grants += e.reward.as_ref().map_or(0, |r| r.grants);
            }
            rows.push(row);
        }
        Ok(rows)
    };
    crate::rewards::profiles::with_profile(mode, run).map_err(|e| e.to_string())?
}

/// Run the whole grid and build the section.
pub fn run_ai_synergy(options: &SynergyOptions) -> Result<AiSynergyReport, String> {
    if options.seeds == 0 {
        return Err("the AI-synergy grid needs at least one seed".into());
    }
    let identity = RunIdentity {
        commit: String::new(),
        kit_hash: replay::kit_content_hash(&options.assets_root).map_err(|e| e.to_string())?,
    };
    // One thread per (arm, seat) pair: the grid is independent per pair and the result does not
    // depend on the schedule (the cells are merged in key order).
    let pairs: Vec<(&'static str, HeroId)> = AI_ARMS
        .iter()
        .flat_map(|arm| HeroId::ALL.into_iter().map(move |seat| (*arm, seat)))
        .collect();
    let results: Vec<PairResult> = std::thread::scope(|scope| {
        let handles: Vec<_> = pairs
            .iter()
            .map(|(arm, seat)| {
                let (identity, arm, seat) = (&identity, *arm, *seat);
                scope.spawn(move || run_pair(options, identity, arm, seat))
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("a grid thread does not panic"))
            .collect()
    });
    let mut cells = Vec::new();
    for ((arm, seat), result) in pairs.iter().zip(results) {
        for (policy, mode, cell) in result? {
            cells.push(CellRow {
                arm: (*arm).to_owned(),
                seat: seat_name(*seat).to_owned(),
                policy,
                mode,
                cell,
            });
        }
    }
    // Grid order (arm, seat, policy, mode), not the alphabetical order the maps gave.
    let position =
        |list: &[&str], id: &str| list.iter().position(|x| *x == id).unwrap_or(usize::MAX);
    let policies: Vec<&str> = PLAY_POLICIES
        .iter()
        .chain(FARM_POLICIES.iter())
        .copied()
        .collect();
    cells.sort_by_key(|c| {
        (
            position(&AI_ARMS, &c.arm),
            position(&["carl", "donut"], &c.seat),
            position(&policies, &c.policy),
            position(&AI_MODES, &c.mode),
        )
    });
    let mut baseline = Vec::new();
    for mode in &AI_MODES[1..] {
        baseline.extend(solo_baseline(options, mode)?);
    }
    Ok(build(options, cells, baseline))
}

fn pool<'a>(
    cells: &'a [CellRow],
    pick: impl Fn(&CellRow) -> bool + 'a,
) -> impl Iterator<Item = &'a CellRow> {
    cells.iter().filter(move |c| pick(c))
}

fn sum(cells: &[CellRow], pick: impl Fn(&CellRow) -> bool) -> Cell {
    let mut total = Cell::default();
    for row in pool(cells, pick) {
        total.add(&row.cell);
    }
    total
}

/// Build the section from the cells and the solo baseline (pure; the tests feed it fixtures).
pub fn build(
    options: &SynergyOptions,
    cells: Vec<CellRow>,
    baseline: Vec<BaselineRow>,
) -> AiSynergyReport {
    let on = |c: &CellRow| c.mode != "off";
    let all_on = sum(&cells, on);
    let gate = |id: &str, value: u32, rule: &str, pass: bool| GateRow {
        id: id.to_owned(),
        value,
        rule: rule.to_owned(),
        pass,
    };
    let gates = vec![
        gate(
            "ai_only_momentum_grants",
            all_on.ai_only_grants,
            "= 0",
            all_on.ai_only_grants == 0,
        ),
        gate(
            "duplicate_payouts",
            all_on.duplicate_payouts,
            "= 0",
            all_on.duplicate_payouts == 0,
        ),
        gate(
            "team_grants_per_defeated_target_max",
            all_on.max_grants_per_target,
            "<= 1",
            all_on.max_grants_per_target <= 1,
        ),
        gate(
            "momentum_grants_to_companion_driven_hero",
            all_on.grants_to_companion_hero,
            "= 0",
            all_on.grants_to_companion_hero == 0,
        ),
        gate(
            "notoriety_points_for_companion_source",
            all_on.notoriety_counted_companion,
            "= 0",
            all_on.notoriety_counted_companion == 0,
        ),
    ];

    let mut targets = Vec::new();
    for arm in AI_ARMS {
        for seat in HeroId::ALL {
            let seat = seat_name(seat);
            let play = |mode: &'static str| {
                sum(&cells, move |c| {
                    c.arm == arm
                        && c.seat == seat
                        && c.mode == mode
                        && PLAY_POLICIES.contains(&c.policy.as_str())
                })
            };
            let off = play("off");
            for mode in &AI_MODES[1..] {
                let now = play(mode);
                let row = |id: &str, reference: u32, value: u32, rule: &str, met: bool| TargetRow {
                    id: id.to_owned(),
                    arm: arm.to_owned(),
                    seat: seat.to_owned(),
                    policy: "play".to_owned(),
                    mode: (*mode).to_owned(),
                    reference,
                    value,
                    rule: rule.to_owned(),
                    met,
                };
                let (s_off, s_on) = (
                    rate(u64::from(off.successes), u64::from(off.episodes)),
                    rate(u64::from(now.successes), u64::from(now.episodes)),
                );
                targets.push(row(
                    "seat_success",
                    s_off,
                    s_on,
                    "on >= off - 50 per mille",
                    s_on + SUCCESS_MARGIN_PERMILLE >= s_off,
                ));
                let (p_off, p_on) = (
                    rate(off.idle_ticks, off.ticks),
                    rate(now.idle_ticks, now.ticks),
                );
                targets.push(row(
                    "seat_passivity",
                    p_off,
                    p_on,
                    "on <= off + 50 per mille",
                    p_on <= p_off + PASSIVITY_MARGIN_PERMILLE,
                ));
                let share = rate(
                    u64::from(now.points_companion),
                    u64::from(now.points_companion) + u64::from(now.points_human),
                );
                targets.push(row(
                    "companion_share",
                    0,
                    share,
                    if arm == "cf02_free" {
                        "<= 500 per mille (the stop trigger)"
                    } else {
                        "<= 500 per mille (informational: not the cf02_free trigger)"
                    },
                    share <= COMPANION_SHARE_MAX_PERMILLE,
                ));
            }
            for policy in FARM_POLICIES {
                for mode in &AI_MODES[1..] {
                    let now = sum(&cells, |c| {
                        c.arm == arm && c.seat == seat && c.mode == *mode && c.policy == policy
                    });
                    let base = baseline
                        .iter()
                        .find(|b| b.policy == policy && b.mode == *mode);
                    let (b_grants, b_ticks) = base.map_or((0, 0), |b| (b.grants, b.ticks));
                    // grants / ticks <= b_grants / b_ticks, exactly, by cross-multiplication.
                    let met = u128::from(now.grants) * u128::from(b_ticks)
                        <= u128::from(b_grants) * u128::from(now.ticks);
                    targets.push(TargetRow {
                        id: "anti_farm".to_owned(),
                        arm: arm.to_owned(),
                        seat: seat.to_owned(),
                        policy: policy.to_owned(),
                        mode: (*mode).to_owned(),
                        reference: per_minute_milli(b_grants, b_ticks),
                        value: per_minute_milli(now.grants, now.ticks),
                        rule: "grants per minute <= the REW-09A solo baseline of the bot"
                            .to_owned(),
                        met,
                    });
                }
            }
        }
    }

    let all = sum(&cells, |_| true);
    let distinct = all.distinct_trajectories;
    let notes = vec![
        "Seats and layouts: a policy drives the seat, the game's own companion AI (cf02_free: factual kills, cf02_free_never: never) drives the other hero; seat success and passivity pool the two play policies over the six layouts and the seeds; the farm bots are exploit probes and are read only by the anti-farm rows.".to_owned(),
        format!(
            "Seeds: the env seed does not reach the sim and no policy of this grid samples, so the {} episodes ({} seeds per layout, policy, mode and seat) play only {distinct} distinct trajectories: the grid is the specified one, its effective sample is the distinct count (the traj column).",
            all.episodes, options.seeds
        ),
        "Grants: an eligibility is a grant attempt (one per hero per scope), so the grant gates read the stricter count. A grant to a hero the companion drives and a grant from a chain with no human points are both gated at 0.".to_owned(),
        "team_grants_per_defeated_target_max: the most eligibilities (both heroes) set off by the facts of one target in one scope; the rule is at most 1 (rwd_ai_assist_no_double_pay).".to_owned(),
        "Notoriety: the real REW-06 counter (EXT-3, the EXT-Q24 rule) runs on every fact with the broadcast set live (the env tells the runtime it is, or the gate would hold by silence); notoriety_points_for_companion_source is the number of points it counted for a fact whose source was Companion. Whether an AI setup may credit the human helper waits on REW-Q10: human_finish_on_companion_setup counts the facts that question is about.".to_owned(),
        "Companion share: awarded style points (the actor's points by the actor's source, the helper's share by the helper hero's source), unweighted, pooled over the play policies.".to_owned(),
        "Anti-farm baseline: REW-09A's own run of the same bot on the CF02 arena (Carl seated, 16 default seeds, 1800 ticks) at the same intensity; the grid's farm bots play the six layouts with a companion, so a different layout set is part of the comparison.".to_owned(),
        "Throughput: the grid's wall time is in rewards_ai_synergy_timing.txt (not reproducible); the EXT-Q44 gates run with the rewards on through autoplay benchmark --mode party_solo --rewards on.".to_owned(),
    ];
    AiSynergyReport {
        schema: AI_SYNERGY_SCHEMA.to_owned(),
        arms: AI_ARMS.iter().map(|s| (*s).to_owned()).collect(),
        seats: HeroId::ALL
            .iter()
            .map(|s| seat_name(*s).to_owned())
            .collect(),
        layouts: pscenario::layout_ids()
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        policies: PLAY_POLICIES
            .iter()
            .chain(FARM_POLICIES.iter())
            .map(|s| (*s).to_owned())
            .collect(),
        modes: AI_MODES.iter().map(|s| (*s).to_owned()).collect(),
        first_seed: options.first_seed,
        seeds: options.seeds,
        max_ticks: options.max_ticks,
        episodes: all.episodes,
        ticks: all.ticks,
        tuning_hash: format!("{:016x}", crate::rewards::TUNING_HASH),
        gates,
        targets,
        baseline,
        cells,
        notes,
    }
}

impl AiSynergyReport {
    /// Every hard gate holds.
    pub fn gates_hold(&self) -> bool {
        self.gates.iter().all(|g| g.pass)
    }

    /// The targets that missed (findings for the orchestrator).
    pub fn target_misses(&self) -> Vec<&TargetRow> {
        self.targets.iter().filter(|t| !t.met).collect()
    }
}

fn pct(permille: u32) -> String {
    format!("{}.{}", permille / 10, permille % 10)
}

/// The section as text (appended to the report's table).
pub fn render_text(report: &AiSynergyReport) -> String {
    let mut t = String::new();
    let _ = writeln!(
        t,
        "AI_SYNERGY {} arms={} seats={} layouts={} policies={} modes={} seeds={}..{} max_ticks={} episodes={} ticks={} tuning={}",
        report.schema,
        report.arms.join(","),
        report.seats.join(","),
        report.layouts.len(),
        report.policies.join(","),
        report.modes.join(","),
        report.first_seed,
        report.first_seed + u64::from(report.seeds) - 1,
        report.max_ticks,
        report.episodes,
        report.ticks,
        report.tuning_hash
    );
    let _ = writeln!(
        t,
        "HARD GATES (the PR fails if any is broken): {}",
        if report.gates_hold() {
            "ALL PASS"
        } else {
            "FAILED"
        }
    );
    for g in &report.gates {
        let _ = writeln!(
            t,
            "  {:<44} {:>6}  ({})  {}",
            g.id,
            g.value,
            g.rule,
            if g.pass { "PASS" } else { "FAIL" }
        );
    }
    let misses = report.target_misses().len();
    let _ = writeln!(
        t,
        "TARGETS (reported; a miss is a finding for the orchestrator, not a retune): {} of {} met",
        report.targets.len() - misses,
        report.targets.len()
    );
    let _ = writeln!(
        t,
        "  {:<15} {:<16} {:<6} {:<19} {:<9} {:>9} {:>9}  met",
        "target", "arm", "seat", "policy", "mode", "reference", "value"
    );
    for r in &report.targets {
        let (reference, value) = if r.id == "anti_farm" {
            (
                format!("{}.{:03}", r.reference / 1000, r.reference % 1000),
                format!("{}.{:03}", r.value / 1000, r.value % 1000),
            )
        } else if r.id == "companion_share" {
            ("-".to_owned(), pct(r.value))
        } else {
            (pct(r.reference), pct(r.value))
        };
        let _ = writeln!(
            t,
            "  {:<15} {:<16} {:<6} {:<19} {:<9} {:>9} {:>9}  {}",
            r.id,
            r.arm,
            r.seat,
            r.policy,
            r.mode,
            reference,
            value,
            if r.met { "yes" } else { "MISS" }
        );
    }
    let _ = writeln!(
        t,
        "  units: seat_success, seat_passivity and companion_share are percent; anti_farm is momentum grants per minute (reference: the REW-09A solo baseline of the bot at that intensity)"
    );
    let on = |c: &&CellRow| c.mode != "off";
    let _ = writeln!(
        t,
        "REW-Q10 DATA (rewards on, all cells): {} facts were a human finish on a companion setup (what an AI setup would credit the human helper; it earns nothing until the owner answers) and {} facts were scored by a companion-driven actor (no notoriety, no grant)",
        report
            .cells
            .iter()
            .filter(on)
            .map(|c| c.cell.human_finish_on_companion_setup)
            .sum::<u32>(),
        report
            .cells
            .iter()
            .filter(on)
            .map(|c| c.cell.companion_scoring_facts)
            .sum::<u32>()
    );
    let _ = writeln!(t, "SOLO BASELINE (REW-09A arena, grants per minute)");
    for b in &report.baseline {
        let _ = writeln!(
            t,
            "  {:<10} {:<9} episodes {:>3} ticks {:>6} grants {:>3}  {}.{:03}/min",
            b.policy,
            b.mode,
            b.episodes,
            b.ticks,
            b.grants,
            per_minute_milli(b.grants, b.ticks) / 1000,
            per_minute_milli(b.grants, b.ticks) % 1000
        );
    }
    let _ = writeln!(t, "CELLS (pooled over the layouts and seeds)");
    let _ = writeln!(
        t,
        "  {:<16} {:<6} {:<19} {:<9} {:>4} {:>4} {:>4} {:>7} {:>6} {:>6} {:>5} {:>5} {:>5} {:>6} {:>6} {:>5}",
        "arm",
        "seat",
        "policy",
        "mode",
        "eps",
        "win",
        "def",
        "idle%",
        "facts",
        "grants",
        "dupes",
        "aiOnly",
        "toCmp",
        "ptsH",
        "ptsC",
        "traj"
    );
    for c in &report.cells {
        let x = &c.cell;
        let _ = writeln!(
            t,
            "  {:<16} {:<6} {:<19} {:<9} {:>4} {:>4} {:>4} {:>7} {:>6} {:>6} {:>5} {:>6} {:>5} {:>6} {:>6} {:>5}",
            c.arm,
            c.seat,
            c.policy,
            c.mode,
            x.episodes,
            x.successes,
            x.defeats,
            pct(rate(x.idle_ticks, x.ticks)),
            x.facts,
            x.grants,
            x.duplicate_payouts,
            x.ai_only_grants,
            x.grants_to_companion_hero,
            x.points_human,
            x.points_companion,
            x.distinct_trajectories
        );
    }
    let _ = writeln!(t, "notes:");
    for n in &report.notes {
        let _ = writeln!(t, "  - {n}");
    }
    t
}
