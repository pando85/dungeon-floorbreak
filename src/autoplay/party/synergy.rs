//! REW-09B AI-synergy rows (EXT-1B part 2, EXT-Q11): does a companion farm, dominate or
//! double-pay the rewards?
//!
//! The grid is 2 arms (`cf02_free`, `cf02_free_never`) x 2 seats x the 6 combat layouts x 5 seat
//! policies (`approach_and_attack`, `reactive_survivor`, the seeded `jittered_approach`, and
//! REW-09A's `jab_farm` and `kick_farm`)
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
use super::super::bots::{Bot, SplitMix64, make_bot};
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
/// `jittered_approach` is EXT-Q65's seeded perturbation: the scripted approach bot with a seeded
/// share of ticks replaced by random held actions, so the seeds give distinct trajectories.
pub const PLAY_POLICIES: [&str; 3] = [
    "approach_and_attack",
    "reactive_survivor",
    "jittered_approach",
];

/// The seat labels of the swap configuration (EXT-Q65): the human starts as one hero and swaps to
/// the other mid-episode at a seeded tick, so the first hero becomes companion-driven in the middle
/// of a chain (and a companion can finish a chain a human built, with a human helper).
pub const SWAP_SEATS: [&str; 2] = ["carl>donut", "donut>carl"];
/// The first swap tick and the step between swap ticks (the tick is `FIRST + STEP * (seed % 8)`).
const SWAP_FIRST_TICK: u64 = 30;
const SWAP_STEP_TICKS: u64 = 25;
/// The seat policies of the swap configuration: the play policies and the farm bots (a kick loop
/// is the policy most likely to build a chain worth finishing).
const SWAP_POLICIES: [&str; 5] = [
    "approach_and_attack",
    "reactive_survivor",
    "jittered_approach",
    "jab_farm",
    "kick_farm",
];
/// The intensities the swap configuration runs under (rewards on only).
const SWAP_MODES: [&str; 2] = ["standard", "bold"];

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

/// EXT-Q65: the seeded perturbation of the seat. The scripted approach bot plays every tick (so
/// its own state stays in step), and with a seeded 6 percent chance per tick a random legal action
/// is held for up to 12 ticks instead. A pure function of the seed: the same seed replays, other
/// seeds play other trajectories.
pub struct JitterBot {
    inner: Box<dyn Bot>,
    rng: SplitMix64,
    hold: u64,
    held: ActionV1,
}

impl JitterBot {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            inner: make_bot("approach_and_attack").map_err(|e| e.to_string())?,
            rng: SplitMix64::new(0),
            hold: 0,
            held: ActionV1::NOOP,
        })
    }
}

impl Bot for JitterBot {
    fn id(&self) -> &'static str {
        "jittered_approach"
    }

    fn reset(&mut self, seed: u64) {
        self.inner.reset(seed);
        self.rng = SplitMix64::new(seed ^ 0x6a17_7e55_0b07_0001);
        self.hold = 0;
        self.held = ActionV1::NOOP;
    }

    fn act(&mut self, obs: &ObservationV1) -> ActionV1 {
        let planned = self.inner.act(obs);
        if self.hold > 0 {
            self.hold -= 1;
            return self.held;
        }
        if self.rng.below(100) < 6 {
            self.held = ActionV1::new([
                self.rng.below(3) as u8,
                self.rng.below(2) as u8,
                self.rng.below(2) as u8,
                self.rng.below(2) as u8,
                0,
                0,
            ])
            .expect("in range");
            self.hold = self.rng.below(12);
            return self.held;
        }
        planned
    }
}

/// A seat policy of the grid by id: a shipped bot, the seeded perturbation or a farm loop.
pub fn make_policy(id: &str) -> Result<Box<dyn Bot>, String> {
    if let Some(farm) = FarmBot::new(id) {
        return Ok(Box::new(farm));
    }
    if id == "jittered_approach" {
        return Ok(Box::new(JitterBot::new()?));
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
    /// Facts a companion finished with a human helper (the REW-Q10 data).
    pub companion_finish_with_human_helper: u32,
    /// EXT-AD-DRIVER: eligibilities refused because the hero was companion-driven at completion.
    pub driver_refused: u32,
    /// Episodes in which the human swapped heroes (the swap configuration).
    pub swaps: u32,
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
        self.companion_finish_with_human_helper += other.companion_finish_with_human_helper;
        self.driver_refused += other.driver_refused;
        self.swaps += other.swaps;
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
    /// Reward scopes the episodes opened (grants per scope is the like-for-like unit).
    pub scopes: u32,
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
    /// The effective sample: the distinct trajectories over all the episodes.
    pub distinct_trajectories: u32,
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

/// Grants per reward scope times 1000.
fn per_scope_milli(grants: u32, scopes: u32) -> u32 {
    (u64::from(grants) * 1000)
        .checked_div(u64::from(scopes))
        .unwrap_or(0) as u32
}

/// Grants per minute times 1000.
fn per_minute_milli(grants: u32, ticks: u64) -> u32 {
    if ticks == 0 {
        0
    } else {
        (u128::from(grants) * u128::from(MINUTE_TICKS) * 1000 / u128::from(ticks)) as u32
    }
}

/// The reward counters of one finished episode.
fn fill_rewards(
    one: &mut Cell,
    diag: &crate::autoplay::rewards::RewardDiagnostics,
    syn: &crate::rewards::runtime::SynergyStats,
) {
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
    one.companion_finish_with_human_helper = syn.companion_finish_with_human_helper;
    one.driver_refused = syn.driver_refused;
}

/// The swap configuration of one arm (EXT-Q65): the human starts as Carl and presses swap at a
/// seeded tick (`SWAP_FIRST_TICK + SWAP_STEP_TICKS * (seed % 8)`), so Carl becomes companion-driven
/// mid-episode, in the middle of whatever chain the human had built. The party sim is stepped
/// directly (the env strips the reserved swap index, AP-Q23), with the rewards on only. A chain
/// that completes while its hero is companion-driven is where the driver rule (EXT-AD-DRIVER)
/// acts, and the report counts those refusals.
fn run_swap_arm(options: &SynergyOptions, arm: &'static str, start: HeroId) -> PairResult {
    use crate::autoplay::env::CORRIDOR_LAYOUT;
    use crate::input::RawInput;
    let kit = crate::env_kit::EnvKit::load(&options.assets_root, CORRIDOR_LAYOUT)
        .map_err(|e| e.to_string())?;
    let mut cells: BTreeMap<(String, String), Cell> = BTreeMap::new();
    for entry in pscenario::roster(arm).map_err(|e| e.to_string())? {
        for mode in SWAP_MODES {
            let rewards = RewardsMode::parse(mode).map_err(|e| e.to_string())?;
            for policy in SWAP_POLICIES {
                let mut trajectories = BTreeSet::new();
                let mut cell = Cell::default();
                for index in 0..options.seeds {
                    let seed = options.first_seed.wrapping_add(u64::from(index));
                    let swap_tick = SWAP_FIRST_TICK + SWAP_STEP_TICKS * (seed % 8);
                    let mut sim = super::env::build_sim_with(&kit, entry.fixture, true, &rewards)
                        .map_err(|e| e.to_string())?;
                    let mut bot = make_policy(policy)?;
                    bot.reset(seed);
                    let mut one = Cell {
                        episodes: 1,
                        ..Cell::default()
                    };
                    let mut human = HeroId::Carl;
                    for tick in 1..=options.max_ticks {
                        // A Donut start is the env's own seat entry: a swap press on tick 1 with an
                        // idle policy; the swap back comes at the seeded tick.
                        let entry = start == HeroId::Donut && tick == 1;
                        let obs = super::observation::observe_v2(
                            &sim.scene,
                            &sim.combat,
                            &sim.party,
                            human,
                        )
                        .0
                        .as_v1();
                        let mut raw = RawInput {
                            swap: false,
                            ..bot.act(&obs).to_raw_input()
                        };
                        if entry {
                            raw = RawInput::NONE;
                        }
                        raw.swap = entry || tick == swap_tick;
                        // A named profile is installed per thread while the sim steps.
                        match rewards.tuning() {
                            Some(t) => crate::rewards::profiles::with_tuning(t, || {
                                sim.step_slots([raw, RawInput::NONE]);
                            }),
                            None => sim.step_slots([raw, RawInput::NONE]),
                        }
                        let now = sim.party.controlled_hero();
                        if now != human {
                            one.swaps += u32::from(tick > 1);
                            human = now;
                        }
                        one.ticks = tick;
                        if sim.combat.hero_defeated {
                            one.defeats = 1;
                            break;
                        }
                        if rewards_report::all_enemies_down(&sim.combat) {
                            one.successes = 1;
                            break;
                        }
                    }
                    trajectories.insert(sim.state_hash());
                    if let (Some(diag), Some(syn)) = (
                        crate::autoplay::rewards::reward_diagnostics(&sim.combat),
                        sim.combat
                            .rewards()
                            .map(crate::rewards::runtime::RewardsRuntime::synergy_stats),
                    ) {
                        fill_rewards(&mut one, &diag, &syn);
                    }
                    cell.add(&one);
                }
                cell.distinct_trajectories += trajectories.len() as u32;
                cells
                    .entry((policy.to_owned(), mode.to_owned()))
                    .or_default()
                    .add(&cell);
            }
        }
    }
    Ok(cells
        .into_iter()
        .map(|((policy, mode), cell)| (policy, mode, cell))
        .collect())
}

/// One unit of the grid: a seat run, or the swap configuration from a starting hero.
#[derive(Clone, Copy)]
enum Task {
    Seat(HeroId),
    Swap(HeroId),
}

impl Task {
    fn label(self) -> String {
        match self {
            Self::Seat(seat) => seat_name(seat).to_owned(),
            Self::Swap(HeroId::Carl) => SWAP_SEATS[0].to_owned(),
            Self::Swap(HeroId::Donut) => SWAP_SEATS[1].to_owned(),
        }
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
                        fill_rewards(&mut one, &diag, &syn);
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
                scopes: 0,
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
                row.scopes += e.reward.as_ref().map_or(0, |r| r.scopes);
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
    // The swap configuration is one more task per arm (EXT-Q65).
    let mut tasks: Vec<(&'static str, Task)> = pairs
        .iter()
        .map(|(arm, seat)| (*arm, Task::Seat(*seat)))
        .collect();
    for arm in AI_ARMS {
        for start in HeroId::ALL {
            tasks.push((arm, Task::Swap(start)));
        }
    }
    let results: Vec<PairResult> = std::thread::scope(|scope| {
        let handles: Vec<_> = tasks
            .iter()
            .map(|(arm, seat)| {
                let (identity, arm, seat) = (&identity, *arm, *seat);
                scope.spawn(move || match seat {
                    Task::Seat(seat) => run_pair(options, identity, arm, seat),
                    Task::Swap(start) => run_swap_arm(options, arm, start),
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("a grid thread does not panic"))
            .collect()
    });
    let mut cells = Vec::new();
    for ((arm, seat), result) in tasks.iter().zip(results) {
        for (policy, mode, cell) in result? {
            cells.push(CellRow {
                arm: (*arm).to_owned(),
                seat: seat.label(),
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
            position(&["carl", "donut", SWAP_SEATS[0], SWAP_SEATS[1]], &c.seat),
            position(&policies, &c.policy),
            position(&AI_MODES, &c.mode),
        )
    });
    let mut baseline = Vec::new();
    for mode in &AI_MODES[1..] {
        baseline.extend(solo_baseline(options, mode)?);
    }
    build(options, cells, baseline)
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
) -> Result<AiSynergyReport, String> {
    // A missing baseline row must fail the report, not pass as (0, 0).
    for policy in FARM_POLICIES {
        for mode in &AI_MODES[1..] {
            if !baseline
                .iter()
                .any(|b| b.policy == policy && b.mode == *mode)
            {
                return Err(format!(
                    "the solo baseline has no row for {policy} at {mode}: the anti-farm context is missing"
                ));
            }
        }
    }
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
                    let pooled = |policy: &str| {
                        sum(&cells, |c| {
                            c.arm == arm && c.seat == seat && c.mode == *mode && c.policy == policy
                        })
                    };
                    let farm = pooled(policy);
                    // EXT-Q64: like for like. The farm bot is read against the best play policy of
                    // the same cell (arm, seat, intensity: the same layouts, companion and
                    // episode length), in momentum grants per reward scope.
                    let best = PLAY_POLICIES
                        .iter()
                        .map(|p| pooled(p))
                        .max_by(|a, b| {
                            (u128::from(a.grants) * u128::from(b.scopes.max(1)))
                                .cmp(&(u128::from(b.grants) * u128::from(a.scopes.max(1))))
                        })
                        .unwrap_or_default();
                    // farm grants / farm scopes <= best grants / best scopes, by cross-multiplication.
                    let met = u128::from(farm.grants) * u128::from(best.scopes.max(1))
                        <= u128::from(best.grants) * u128::from(farm.scopes.max(1));
                    targets.push(TargetRow {
                        id: "anti_farm".to_owned(),
                        arm: arm.to_owned(),
                        seat: seat.to_owned(),
                        policy: policy.to_owned(),
                        mode: (*mode).to_owned(),
                        reference: per_scope_milli(best.grants, best.scopes),
                        value: per_scope_milli(farm.grants, farm.scopes),
                        rule: "grants per scope <= the best play policy of the same cell"
                            .to_owned(),
                        met,
                    });
                }
            }
        }
    }

    let all = sum(&cells, |_| true);
    let distinct = all.distinct_trajectories;
    let mut notes = vec![
        "Seats and layouts: a policy drives the seat, the game's own companion AI (cf02_free: factual kills, cf02_free_never: never) drives the other hero; seat success and passivity pool the three play policies over the six layouts and the seeds; the farm bots are exploit probes and are read only by the anti-farm rows. The seats `carl>donut` and `donut>carl` are the swap configuration (below), rewards on only, outside the targets.".to_owned(),
        format!(
            "Seeds (EXT-Q58, EXT-Q65): the env seed does not reach the sim, so the scripted policies (approach_and_attack, reactive_survivor, jab_farm, kick_farm) replay one trajectory per layout whatever the seed. `jittered_approach` (a seeded share of ticks replaced by random held actions) and the swap configuration (the swap tick comes from the seed) give the seeds an effect. The headline is therefore distinct trajectories: {distinct} in {} episodes ({} seeds per cell; the traj column). {distinct} is the sum of the per-cell distinct counts, so the same play can count once per mode and per cell.",
            all.episodes, options.seeds
        ),
        "Swap configuration (EXT-Q65): the human swaps to the other hero at a seeded tick (30 + 25 * (seed % 8)), so the first hero becomes companion-driven in the middle of a chain. The human can start as either hero (`carl>donut`, `donut>carl`), so a companion can also finish a chain the human built, with a human helper. A chain that completes while its hero is companion-driven grants nothing (EXT-AD-DRIVER) and is counted in the drvRef column. It runs under standard and bold with the rewards on, all five seat policies, 6 layouts, both arms.".to_owned(),
        "Grants: the grant counters count grants that went through. An eligibility of a hero the companion drove is refused by the driver rule (EXT-AD-DRIVER) and counted as a refusal, so the gates on a companion-driven hero and on an AI-only chain can fire only if that rule is bypassed (the runtime tests plant exactly that: a companion-only chain with min_human_points 0, a mid-chain swap under bold, an actor and a helper crossing on one fact).".to_owned(),
        "team_grants_per_defeated_target_max: the most grants (both heroes) set off by the facts of one target in one scope; the rule is at most 1 (rwd_ai_assist_no_double_pay).".to_owned(),
        "Notoriety: the real REW-06 counter (EXT-3, the EXT-Q24 rule) runs on every fact with the broadcast set live; notoriety_points_for_companion_source is the number of points it counted for a fact whose source was Companion. It cannot fire without bypassing that counter's own source test, so it is a regression guard, not evidence of an exercised path. REW-Q10 (does an AI finisher credit its human helper?): companion_finish_with_human_helper counts the facts that question is about; the helper earns no notoriety point from them (EXT-Q24) until the owner answers.".to_owned(),
        "Companion share: awarded style points (the actor's points by the actor's source, the helper's share by the helper hero's source), unweighted, pooled over the play policies.".to_owned(),
        "Anti-farm (EXT-Q64): like for like. A farm bot is read against the best play policy of the same cell (arm, seat, intensity: the same layouts, companion and episode length), in momentum grants per reward scope; the REW-09A arena baseline is informational (it is another layout set with 1800-tick episodes).".to_owned(),
        "Throughput: the grid's wall time is in rewards_ai_synergy_timing.txt (not reproducible); the EXT-Q44 gates run with the rewards on through autoplay benchmark --mode party_solo --rewards on.".to_owned(),
    ];
    let refused: u32 = cells.iter().map(|c| c.cell.driver_refused).sum();
    let swapped: u32 = cells.iter().map(|c| c.cell.swaps).sum();
    notes.push(if refused == 0 {
        format!(
            "Finding (EXT-Q65): the swap configuration swapped heroes in {swapped} episodes and the companion finished with a human helper in some, but the evaluator never made a companion-driven hero eligible, so the driver rule (EXT-AD-DRIVER) refused 0 eligibilities in this grid: the scripted seat policies do not build chains worth finishing in the short swap window. The refusal path is exercised by the runtime tests (a mid-chain swap under bold, a companion-only chain), not by this grid."
        )
    } else {
        format!("The driver rule (EXT-AD-DRIVER) refused {refused} eligibilities of a companion-driven hero in the swap configuration ({swapped} swapped episodes).")
    });
    // The owner note (informational): where the grid's per-minute farm rate exceeds the arena
    // baseline, say why that comparison is not like for like. Pooled over the arms and the two seats.
    for policy in FARM_POLICIES {
        for mode in &AI_MODES[1..] {
            let grid = sum(&cells, |c| {
                c.policy == policy && c.mode == *mode && (c.seat == "carl" || c.seat == "donut")
            });
            let Some(base) = baseline
                .iter()
                .find(|b| b.policy == policy && b.mode == *mode)
            else {
                continue;
            };
            if u128::from(grid.grants) * u128::from(base.ticks)
                > u128::from(base.grants) * u128::from(grid.ticks)
            {
                notes.push(format!(
                    "OWNER NOTE (informational, not a target): {policy} at {mode} earns {} grants per minute in the party grid ({} grants, {} ticks per episode over {} episodes) against {} in the REW-09A arena ({} grants, {} ticks per episode over {} episodes). The two are different rooms: the party grid plays six small layouts with the cf02_free or cf02_free_never companion (its episodes are clears of about {} ticks), the arena is one other layout with the CF02 assistant ({} ticks per episode). The cause is the layouts and the companion, not the episode length: per reward scope the grid earns {} against {} in the arena, so the gap is there on a per-scope reading too. The like-for-like row is the anti_farm target (the farm bot against the best play policy of the same cell); {mode} is not retuned.",
                    milli(per_minute_milli(grid.grants, grid.ticks)),
                    grid.grants,
                    grid.ticks / u64::from(grid.episodes.max(1)),
                    grid.episodes,
                    milli(per_minute_milli(base.grants, base.ticks)),
                    base.grants,
                    base.ticks / u64::from(base.episodes.max(1)),
                    base.episodes,
                    grid.ticks / u64::from(grid.episodes.max(1)),
                    base.ticks / u64::from(base.episodes.max(1)),
                    milli(per_scope_milli(grid.grants, grid.scopes)),
                    milli(per_scope_milli(base.grants, base.scopes)),
                ));
            }
        }
    }
    Ok(AiSynergyReport {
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
        distinct_trajectories: distinct,
        ticks: all.ticks,
        tuning_hash: format!("{:016x}", crate::rewards::TUNING_HASH),
        gates,
        targets,
        baseline,
        cells,
        notes,
    })
}

/// A per-minute or per-scope value times 1000 as `a.bbb`.
fn milli(value: u32) -> String {
    format!("{}.{:03}", value / 1000, value % 1000)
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
        "AI_SYNERGY {} arms={} seats={} layouts={} policies={} modes={} seeds={}..{} max_ticks={} distinct_trajectories={} episodes={} ticks={} tuning={}",
        report.schema,
        report.arms.join(","),
        report.seats.join(","),
        report.layouts.len(),
        report.policies.join(","),
        report.modes.join(","),
        report.first_seed,
        report.first_seed + u64::from(report.seeds) - 1,
        report.max_ticks,
        report.distinct_trajectories,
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
        "  units: seat_success, seat_passivity and companion_share are percent; anti_farm is momentum grants per reward scope (reference: the best play policy of the same arm, seat and intensity; the REW-09A arena baseline is informational, below)"
    );
    let on = |c: &&CellRow| c.mode != "off";
    let _ = writeln!(
        t,
        "REW-Q10 DATA (rewards on, all cells): {} facts were a companion finish with a human helper (the case REW-Q10 asks about; the human helper earns no notoriety point from them until the owner answers), {} facts were scored by a companion-driven actor, and the driver rule (EXT-AD-DRIVER) refused {} eligibilities of a companion-driven hero ({} episodes swapped heroes)",
        report
            .cells
            .iter()
            .filter(on)
            .map(|c| c.cell.companion_finish_with_human_helper)
            .sum::<u32>(),
        report
            .cells
            .iter()
            .filter(on)
            .map(|c| c.cell.companion_scoring_facts)
            .sum::<u32>(),
        report
            .cells
            .iter()
            .filter(on)
            .map(|c| c.cell.driver_refused)
            .sum::<u32>(),
        report.cells.iter().map(|c| c.cell.swaps).sum::<u32>()
    );
    let _ = writeln!(
        t,
        "SOLO BASELINE (REW-09A arena, informational: another layout set, 1800-tick episodes)"
    );
    for b in &report.baseline {
        let _ = writeln!(
            t,
            "  {:<10} {:<9} episodes {:>3} ticks {:>6} grants {:>3} scopes {:>3}  {}/min  {}/scope",
            b.policy,
            b.mode,
            b.episodes,
            b.ticks,
            b.grants,
            b.scopes,
            milli(per_minute_milli(b.grants, b.ticks)),
            milli(per_scope_milli(b.grants, b.scopes))
        );
    }
    let _ = writeln!(t, "CELLS (pooled over the layouts and seeds)");
    let _ = writeln!(
        t,
        "  {:<16} {:<10} {:<19} {:<9} {:>4} {:>4} {:>4} {:>7} {:>6} {:>6} {:>5} {:>5} {:>5} {:>6} {:>6} {:>6} {:>5}",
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
        "drvRef",
        "ptsH",
        "ptsC",
        "traj"
    );
    for c in &report.cells {
        let x = &c.cell;
        let _ = writeln!(
            t,
            "  {:<16} {:<10} {:<19} {:<9} {:>4} {:>4} {:>4} {:>7} {:>6} {:>6} {:>5} {:>6} {:>5} {:>6} {:>6} {:>6} {:>5}",
            c.arm,
            c.seat,
            c.policy,
            c.mode,
            x.episodes,
            x.successes,
            x.defeats,
            // The swap cells do not measure idle ticks: n/a, not 0.0.
            if c.seat.contains('>') {
                "n/a".to_owned()
            } else {
                pct(rate(x.idle_ticks, x.ticks))
            },
            x.facts,
            x.grants,
            x.duplicate_payouts,
            x.ai_only_grants,
            x.grants_to_companion_hero,
            x.driver_refused,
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
