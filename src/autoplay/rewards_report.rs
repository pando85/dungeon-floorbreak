//! REW-09A: the rewards-disabled versus rewards-enabled seed-set report.
//!
//! Every (policy, seed) pair is played **twice on the real simulation** (the CF02
//! microarena, `cf02_arena_direct`, under `cf02_rules`, the solo party with the
//! CF02 assistant as Donut): once with the rewards off and once with them on.
//! The policies read the player's view only (`ObservationV2` projected to v1, plus
//! the non-privileged [`RewardObservationV1`]); the diagnostics are read after the
//! episode, for the report. Nothing here is a reward objective.
//!
//! The report answers the REW-09A questions that this build can measure:
//!
//! - extra wall slams and extra body contacts per **buffed** Carl kick (against
//!   the plain kicks of the same enabled runs, and against the disabled runs);
//! - clear time and clear rate, deaths, defeats;
//! - duplicate payouts (an eligibility of one hero twice in one scope) and the
//!   momentum counters (grants, refreshes, refusals, charges spent and expired,
//!   hold ticks added);
//! - the anti-farm bots (`jab_farm`, `kick_farm`): a multi-hit loop of one move
//!   and a kick loop must not pay beyond the per-scope cap.
//!
//! Not measured here (recorded in the report's `not_measured` list): style
//! category entropy over many encounters and the active modifier pick skew
//! (REW-04 has no picks yet), the AI-synergy rows (they need COMPANION-AI 01E
//! and AUTOPLAY-02a), and every human game-feel question.
//!
//! The report is deterministic: no wall clock, no path, integer rates only, so
//! two runs on one commit are byte-identical.

use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;

use super::action::ActionV1;
use super::bots::{Bot, make_bot};
use super::observation::{ENEMY_DX, ObservationV1, SELF_FACING};
use super::party::observation::observe_v2;
use super::rewards::{RewardDiagnostics, RewardObservationV1, observe_rewards, reward_diagnostics};
use crate::cf02_fixtures::CF02_ARENA_DIRECT;
use crate::combat::{CombatEvent, MoveId};
use crate::combat_scene::CombatState;
use crate::corridor::SceneSim;
use crate::env_kit::EnvKit;
use crate::input::RawInput;
use crate::party::HeroId;
use crate::party_scene::PartyFixtureSim;

/// The version of the report format and of its bot settings.
pub const REPORT_VERSION: u32 = 1;

/// The default seed set: `--cf02-seed` values (the temperament draws).
pub const DEFAULT_SEEDS: [u64; 16] = [1, 2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47];

/// The episode length: the fixture's own 1800 ticks (30 s).
pub const DEFAULT_MAX_TICKS: u64 = 1800;

const SPEED_VIEW_PX: f32 = 640.0;
const STRIKE_PX: f32 = 26.0;

/// The suffix of a **primed probe** row: the same policy, but both heroes start
/// the episode with a momentum buff (a forced grant at tick 0), so the buff's own
/// effect is measured on every seed instead of only on the few natural grants.
/// A probe is not a play result and is labelled `probe` in the report.
pub const PRIMED: &str = "+primed";

/// The policies of the report, in report order.
pub const POLICIES: [&str; 11] = [
    "approach_and_attack",
    "reactive_survivor",
    "random_legal",
    "buff_chaser",
    "pilot_direct",
    "jab_farm",
    "kick_farm",
    "idle",
    "approach_and_attack+primed",
    "buff_chaser+primed",
    "kick_farm+primed",
];

/// The anti-farm policies (a multi-hit loop of one move, and a kick loop).
pub const FARM_POLICIES: [&str; 2] = ["jab_farm", "kick_farm"];

/// A policy of the report: the player-view input of each tick.
enum Policy {
    /// One of the shipped AUTOPLAY bots, unchanged.
    Shipped(Box<dyn Bot>),
    /// The baseline approach-and-attack bot that turns its jab pulses into kicks
    /// while the buff cue is live (the report's reward-aware observation bot).
    BuffChaser {
        inner: Box<dyn Bot>,
    },
    JabFarm {
        tick: u32,
    },
    KickFarm {
        tick: u32,
    },
    /// The fixture's own scripted plan for the room (`Pilot::ArenaDirect`).
    Pilot,
    Idle,
}

impl Policy {
    fn new(id: &str, seed: u64) -> Result<Self, String> {
        let id = id.strip_suffix(PRIMED).unwrap_or(id);
        Ok(match id {
            "approach_and_attack" | "reactive_survivor" | "random_legal" => {
                let mut bot = make_bot(id).map_err(|e| e.to_string())?;
                bot.reset(seed);
                Self::Shipped(bot)
            }
            "buff_chaser" => {
                let mut inner = make_bot("approach_and_attack").map_err(|e| e.to_string())?;
                inner.reset(seed);
                Self::BuffChaser { inner }
            }
            "jab_farm" => Self::JabFarm { tick: 0 },
            "kick_farm" => Self::KickFarm { tick: 0 },
            "pilot_direct" => Self::Pilot,
            "idle" => Self::Idle,
            other => return Err(format!("unknown report policy {other:?}")),
        })
    }

    /// Carl's input for the next tick from the player's view.
    fn act(
        &mut self,
        obs: &ObservationV1,
        rewards: &RewardObservationV1,
        scripted: RawInput,
    ) -> RawInput {
        match self {
            Self::Shipped(bot) => bot.act(obs).to_raw_input(),
            Self::BuffChaser { inner } => {
                let action = inner.act(obs);
                // The cue is visible: while it is live, throw the kick instead of
                // the jab the baseline would pulse.
                if rewards.own_live() && action.primary() {
                    ActionV1::new([action.horizontal(), u8::from(action.jump()), 0, 1, 0, 0])
                        .expect("in range")
                        .to_raw_input()
                } else {
                    action.to_raw_input()
                }
            }
            Self::JabFarm { tick } => {
                *tick += 1;
                strike_loop(obs, *tick, 6, |_| Strike::Jab)
            }
            Self::KickFarm { tick } => {
                *tick += 1;
                strike_loop(obs, *tick, 8, |_| Strike::Kick)
            }
            Self::Pilot => scripted,
            Self::Idle => RawInput::default(),
        }
    }
}

/// The anti-farm loop of REW-09A as an ActionV1 for a party seat (EXT-1B part 2): the kick loop
/// pulses every 8 ticks, the jab loop every 6, exactly as the arena policies do.
pub(crate) fn strike_loop_action(obs: &ObservationV1, tick: u32, kick: bool) -> ActionV1 {
    let raw = if kick {
        strike_loop(obs, tick, 8, |_| Strike::Kick)
    } else {
        strike_loop(obs, tick, 6, |_| Strike::Jab)
    };
    let horizontal = if raw.move_x < 0.0 {
        0
    } else if raw.move_x > 0.0 {
        2
    } else {
        1
    };
    ActionV1::new([
        horizontal,
        0,
        u8::from(raw.attack),
        u8::from(raw.physical),
        0,
        0,
    ])
    .expect("in range")
}

#[derive(Clone, Copy)]
enum Strike {
    Jab,
    Kick,
}

/// Walk at the nearest visible enemy, face it, then pulse `strike` every
/// `period` ticks. `pick` chooses the strike of a pulse from the tick.
fn strike_loop(
    obs: &ObservationV1,
    tick: u32,
    period: u32,
    pick: impl Fn(u32) -> Strike,
) -> RawInput {
    let go = |dir: f32| RawInput {
        move_x: dir,
        ..RawInput::default()
    };
    if obs.enemy_mask[0] <= 0.0 {
        return go(1.0);
    }
    let dx_px = obs.enemies[0][ENEMY_DX] * SPEED_VIEW_PX;
    let toward = if dx_px < 0.0 { -1.0 } else { 1.0 };
    if dx_px.abs() > STRIKE_PX {
        return go(toward);
    }
    if (obs.own[SELF_FACING] < 0.0) != (dx_px < 0.0) {
        return go(toward);
    }
    if !tick.is_multiple_of(period) {
        return RawInput::default();
    }
    match pick(tick) {
        Strike::Jab => RawInput {
            attack: true,
            ..RawInput::default()
        },
        Strike::Kick => RawInput {
            physical: true,
            ..RawInput::default()
        },
    }
}

/// What one episode measured, from the event stream and the final state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Episode {
    pub policy: String,
    pub seed: u64,
    pub rewards: bool,
    pub ticks: u64,
    pub cleared: bool,
    pub clear_tick: Option<u64>,
    pub carl_defeated: bool,
    /// Enemies defeated (goblins and the llama).
    pub defeats: u32,
    /// Carl kicks (push, follow, air) that hit a living goblin.
    pub kicks_on_living: u32,
    pub wall_slams: u32,
    pub body_contacts: u32,
    pub reward: Option<EpisodeReward>,
}

/// The privileged reward counters of an enabled episode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EpisodeReward {
    pub facts: u32,
    pub eligible: u32,
    pub scopes: u32,
    pub grants: u32,
    pub refreshed: u32,
    pub refused_cap: u32,
    pub expired_unused: u32,
    pub duplicate_payouts: u32,
    pub kicks_spent: u32,
    pub holds_spent: u32,
    pub hold_ticks_added: u32,
    pub plain_launches: u32,
    pub plain_slams: u32,
    pub plain_contacts: u32,
    pub buffed_launches: u32,
    pub buffed_slams: u32,
    pub buffed_contacts: u32,
    /// Ticks of the episode the observation showed Carl's buff live (the cue
    /// the `buff_chaser` reads).
    pub own_cue_ticks: u32,
    pub digest: String,
}

impl EpisodeReward {
    fn from(diag: &RewardDiagnostics, own_cue_ticks: u32) -> Self {
        Self {
            facts: diag.style.facts,
            eligible: diag.style.eligible,
            scopes: diag.style.scopes,
            grants: diag.momentum.grants,
            refreshed: diag.momentum.refreshed,
            refused_cap: diag.momentum.refused_cap,
            expired_unused: diag.momentum.expired_unused,
            duplicate_payouts: diag.style.duplicate_payouts,
            kicks_spent: diag.momentum.kicks_spent,
            holds_spent: diag.momentum.holds_spent,
            hold_ticks_added: diag.momentum.hold_ticks_added,
            plain_launches: diag.plain_launches.launches,
            plain_slams: diag.plain_launches.wall_slams,
            plain_contacts: diag.plain_launches.body_contacts,
            buffed_launches: diag.buffed_launches.launches,
            buffed_slams: diag.buffed_launches.wall_slams,
            buffed_contacts: diag.buffed_launches.body_contacts,
            own_cue_ticks,
            digest: format!("{:016x}", diag.digest),
        }
    }
}

fn is_kick(move_id: MoveId) -> bool {
    matches!(
        move_id,
        MoveId::PushKick | MoveId::FollowKick | MoveId::AirKick
    )
}

pub(crate) fn all_enemies_down(combat: &CombatState) -> bool {
    combat.enemies.iter().all(|g| !g.alive()) && combat.llamas.iter().all(|l| l.health == 0)
}

/// Build the arena sim for `seed`, with the rewards on or off.
fn build(kit: &EnvKit, seed: u64, rewards: bool, primed: bool) -> Result<PartyFixtureSim, String> {
    let fixture = &CF02_ARENA_DIRECT;
    let scene = SceneSim::new_at(kit, 360, fixture.base.carl_x)?;
    let mut combat = CombatState::new(fixture.base, kit, &scene)?
        .with_donut(fixture.donut)
        .with_story(crate::carl_prog_fixtures::story_setup(fixture.name()))
        .with_demo(&crate::cf02::arena::RULES)
        .with_cf02()
        .with_cf02_seed(Some(seed));
    if rewards {
        combat.enable_rewards();
        if primed {
            // The probe: both heroes start with the buff (tick 0, 8 s window).
            for hero in HeroId::ALL {
                combat.probe_grant_momentum(hero, 0);
            }
        }
    }
    Ok(PartyFixtureSim::from_parts(scene, combat, fixture))
}

/// Play one episode of `policy` on `seed`.
pub fn run_episode(
    kit: &EnvKit,
    policy: &str,
    seed: u64,
    rewards: bool,
    max_ticks: u64,
) -> Result<Episode, String> {
    let mut sim = build(kit, seed, rewards, policy.ends_with(PRIMED))?;
    let mut policy_state = Policy::new(policy, seed)?;
    let mut episode = Episode {
        policy: policy.to_owned(),
        seed,
        rewards,
        ticks: 0,
        cleared: false,
        clear_tick: None,
        carl_defeated: false,
        defeats: 0,
        kicks_on_living: 0,
        wall_slams: 0,
        body_contacts: 0,
        reward: None,
    };
    let mut own_cue_ticks = 0u32;
    for tick in 1..=max_ticks {
        let (obs, _) = observe_v2(&sim.scene, &sim.combat, &sim.party, HeroId::Carl);
        let reward_obs = observe_rewards(&sim.combat, sim.scene.world.tick + 1, HeroId::Carl);
        if reward_obs.own_live() {
            own_cue_ticks += 1;
        }
        let scripted = if matches!(policy_state, Policy::Pilot) {
            CF02_ARENA_DIRECT.inputs(sim.scene.world.tick + 1, &sim.combat, &sim.scene)[0]
        } else {
            RawInput::default()
        };
        let mut raw = policy_state.act(&obs.as_v1(), &reward_obs, scripted);
        // The report never swaps (AP-Q23): the seat is Carl for the whole run.
        raw.swap = false;
        let before = sim.combat.events.len() + sim.combat.dropped_events;
        sim.step_slots([raw, RawInput::default()]);
        episode.ticks = tick;
        let total = sim.combat.events.len() + sim.combat.dropped_events;
        let fresh = total - before;
        let start = sim.combat.events.len().saturating_sub(fresh);
        for event in &sim.combat.events[start..] {
            match *event {
                CombatEvent::Hit {
                    move_id,
                    health_left,
                    ..
                } if is_kick(move_id) && health_left > 0 => episode.kicks_on_living += 1,
                CombatEvent::WallSlam { .. } => episode.wall_slams += 1,
                CombatEvent::BodyContact { .. } => episode.body_contacts += 1,
                CombatEvent::EnemyDefeated { .. } => episode.defeats += 1,
                _ => {}
            }
        }
        if sim.combat.hero_defeated {
            episode.carl_defeated = true;
            break;
        }
        if all_enemies_down(&sim.combat) {
            episode.cleared = true;
            episode.clear_tick = Some(tick);
            break;
        }
    }
    episode.reward =
        reward_diagnostics(&sim.combat).map(|d| EpisodeReward::from(&d, own_cue_ticks));
    Ok(episode)
}

/// One side (rewards off or on) of one policy, summed over the seed set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Side {
    pub episodes: u32,
    pub cleared: u32,
    /// The sum of clear ticks of the cleared episodes.
    pub clear_tick_sum: u64,
    /// The mean clear tick of the cleared episodes (0 when none cleared).
    pub clear_tick_mean: u64,
    pub carl_defeated: u32,
    pub defeats: u32,
    pub kicks_on_living: u32,
    pub wall_slams: u32,
    pub body_contacts: u32,
    /// Wall slams and body contacts per 1000 kicks on a living goblin.
    pub slams_per_1000_kicks: u32,
    pub contacts_per_1000_kicks: u32,
}

/// The enabled side's reward counters, summed over the seed set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RewardSums {
    pub eligible: u32,
    pub scopes: u32,
    pub grants: u32,
    pub refreshed: u32,
    pub refused_cap: u32,
    pub expired_unused: u32,
    pub duplicate_payouts: u32,
    pub kicks_spent: u32,
    pub holds_spent: u32,
    pub hold_ticks_added: u32,
    pub plain_launches: u32,
    pub plain_slams: u32,
    pub plain_contacts: u32,
    pub buffed_launches: u32,
    pub buffed_slams: u32,
    pub buffed_contacts: u32,
    pub own_cue_ticks: u32,
    /// Slams and contacts per 1000 launches, plain and buffed, and the extra
    /// (buffed minus plain; may be negative, which means no extra effect).
    pub plain_slams_per_1000: u32,
    pub buffed_slams_per_1000: u32,
    pub extra_slams_per_1000_buffed_kicks: i64,
    pub plain_contacts_per_1000: u32,
    pub buffed_contacts_per_1000: u32,
    pub extra_contacts_per_1000_buffed_kicks: i64,
}

/// One policy: the disabled side, the enabled side and the reward sums.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PolicyReport {
    pub policy: String,
    pub farm: bool,
    /// A primed probe row (a forced grant at tick 0), not a play result.
    pub probe: bool,
    /// The grants the probe forced (two per enabled episode, one per hero) and
    /// that `rewards.grants` includes; 0 on a play row.
    pub forced_grants: u32,
    pub disabled: Side,
    pub enabled: Side,
    pub rewards: RewardSums,
    /// Enabled clear time minus disabled clear time (ticks, of the mean).
    pub clear_tick_mean_delta: i64,
    /// The per-seed digests of the enabled episodes, in seed order: the report's
    /// reproducibility witness.
    pub enabled_digests: Vec<String>,
}

fn per_1000(count: u32, of: u32) -> u32 {
    if of == 0 {
        0
    } else {
        (u64::from(count) * 1000 / u64::from(of)) as u32
    }
}

fn side(episodes: &[&Episode]) -> Side {
    let mut s = Side::default();
    for e in episodes {
        s.episodes += 1;
        s.cleared += u32::from(e.cleared);
        s.clear_tick_sum += e.clear_tick.unwrap_or(0);
        s.carl_defeated += u32::from(e.carl_defeated);
        s.defeats += e.defeats;
        s.kicks_on_living += e.kicks_on_living;
        s.wall_slams += e.wall_slams;
        s.body_contacts += e.body_contacts;
    }
    s.clear_tick_mean = if s.cleared == 0 {
        0
    } else {
        s.clear_tick_sum / u64::from(s.cleared)
    };
    s.slams_per_1000_kicks = per_1000(s.wall_slams, s.kicks_on_living);
    s.contacts_per_1000_kicks = per_1000(s.body_contacts, s.kicks_on_living);
    s
}

fn sums(episodes: &[&Episode]) -> RewardSums {
    let mut r = RewardSums::default();
    for e in episodes {
        let Some(x) = &e.reward else { continue };
        r.eligible += x.eligible;
        r.scopes += x.scopes;
        r.grants += x.grants;
        r.refreshed += x.refreshed;
        r.refused_cap += x.refused_cap;
        r.expired_unused += x.expired_unused;
        r.duplicate_payouts += x.duplicate_payouts;
        r.kicks_spent += x.kicks_spent;
        r.holds_spent += x.holds_spent;
        r.hold_ticks_added += x.hold_ticks_added;
        r.plain_launches += x.plain_launches;
        r.plain_slams += x.plain_slams;
        r.plain_contacts += x.plain_contacts;
        r.buffed_launches += x.buffed_launches;
        r.buffed_slams += x.buffed_slams;
        r.buffed_contacts += x.buffed_contacts;
        r.own_cue_ticks += x.own_cue_ticks;
    }
    r.plain_slams_per_1000 = per_1000(r.plain_slams, r.plain_launches);
    r.buffed_slams_per_1000 = per_1000(r.buffed_slams, r.buffed_launches);
    r.plain_contacts_per_1000 = per_1000(r.plain_contacts, r.plain_launches);
    r.buffed_contacts_per_1000 = per_1000(r.buffed_contacts, r.buffed_launches);
    if r.buffed_launches > 0 {
        r.extra_slams_per_1000_buffed_kicks =
            i64::from(r.buffed_slams_per_1000) - i64::from(r.plain_slams_per_1000);
        r.extra_contacts_per_1000_buffed_kicks =
            i64::from(r.buffed_contacts_per_1000) - i64::from(r.plain_contacts_per_1000);
    }
    r
}

/// The whole report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub report_version: u32,
    pub scenario: String,
    pub rules: String,
    pub reward_rules_version: u32,
    pub momentum_rules_version: u32,
    pub tuning_hash: String,
    pub seeds: Vec<u64>,
    pub max_ticks: u64,
    pub policies: Vec<PolicyReport>,
    pub not_measured: Vec<String>,
    /// EXT-1B part 2: the AI-synergy rows. Appended last and absent while it is `None`, so a report
    /// without it keeps every byte it had; with it, only this key is added and the AI line of
    /// `not_measured` (which this section now answers) is dropped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ai_synergy: Option<super::party::synergy::AiSynergyReport>,
}

/// The `not_measured` line the AI-synergy section answers.
const AI_NOT_MEASURED: &str = "AI-synergy rows (need COMPANION-AI 01E and AUTOPLAY-02a)";

impl Report {
    /// Attach the AI-synergy section (EXT-1B part 2) and drop the line it answers.
    pub fn with_ai_synergy(mut self, ai: super::party::synergy::AiSynergyReport) -> Self {
        self.not_measured.retain(|line| line != AI_NOT_MEASURED);
        self.ai_synergy = Some(ai);
        self
    }

    pub fn policy(&self, id: &str) -> Option<&PolicyReport> {
        self.policies.iter().find(|p| p.policy == id)
    }
}

/// Run the report: every policy of `policies` on every seed, rewards off and on.
pub fn run_report(
    root: &Path,
    policies: &[&str],
    seeds: &[u64],
    max_ticks: u64,
) -> Result<Report, String> {
    let kit = crate::cf02::arena::load_arena(root)?;
    let mut out = Vec::new();
    for &policy in policies {
        let mut off = Vec::new();
        let mut on = Vec::new();
        for &seed in seeds {
            off.push(run_episode(&kit, policy, seed, false, max_ticks)?);
            on.push(run_episode(&kit, policy, seed, true, max_ticks)?);
        }
        let off_refs: Vec<&Episode> = off.iter().collect();
        let on_refs: Vec<&Episode> = on.iter().collect();
        let disabled = side(&off_refs);
        let enabled = side(&on_refs);
        let delta = enabled.clear_tick_mean as i64 - disabled.clear_tick_mean as i64;
        out.push(PolicyReport {
            policy: policy.to_owned(),
            farm: FARM_POLICIES.contains(&policy.trim_end_matches(PRIMED)),
            probe: policy.ends_with(PRIMED),
            forced_grants: if policy.ends_with(PRIMED) {
                2 * seeds.len() as u32
            } else {
                0
            },
            disabled,
            enabled,
            rewards: sums(&on_refs),
            clear_tick_mean_delta: delta,
            enabled_digests: on
                .iter()
                .filter_map(|e| e.reward.as_ref().map(|r| r.digest.clone()))
                .collect(),
        });
    }
    Ok(Report {
        report_version: REPORT_VERSION,
        scenario: CF02_ARENA_DIRECT.name().to_owned(),
        rules: "cf02_rules, solo party, the CF02 assistant as Donut".to_owned(),
        reward_rules_version: crate::rewards::REWARD_RULES_VERSION,
        momentum_rules_version: crate::rewards::momentum::MOMENTUM_RULES_VERSION,
        tuning_hash: format!("{:016x}", crate::rewards::TUNING_HASH),
        seeds: seeds.to_vec(),
        max_ticks,
        policies: out,
        not_measured: vec![
            "style category entropy over many encounters (one arena run per episode)".to_owned(),
            "active modifier pick skew (REW-04 has no picks yet)".to_owned(),
            "AI-synergy rows (need COMPANION-AI 01E and AUTOPLAY-02a)".to_owned(),
            "fun, motivation and fairness (the owner's game-feel review)".to_owned(),
        ],
        ai_synergy: None,
    })
}

/// The report as pretty JSON.
pub fn render_json(report: &Report) -> String {
    let mut text = serde_json::to_string_pretty(report).expect("the report serializes");
    text.push('\n');
    text
}

/// The report as a short text table.
pub fn render_text(report: &Report) -> String {
    let mut t = String::new();
    let _ = writeln!(
        t,
        "REWARDS_REPORT v{} scenario={} seeds={} max_ticks={} rules={} momentum_rules={} tuning={}",
        report.report_version,
        report.scenario,
        report.seeds.len(),
        report.max_ticks,
        report.reward_rules_version,
        report.momentum_rules_version,
        report.tuning_hash
    );
    let _ = writeln!(
        t,
        "{:<20} {:>9} {:>9} {:>10} {:>10} {:>7} {:>6} {:>7} {:>7} {:>9} {:>9}",
        "policy",
        "clear_off",
        "clear_on",
        "tick_off",
        "tick_on",
        "grants",
        "dupes",
        "kicksB",
        "kicksP",
        "xSlam/1k",
        "xCont/1k"
    );
    for p in &report.policies {
        let _ = writeln!(
            t,
            "{:<20} {:>9} {:>9} {:>10} {:>10} {:>7} {:>6} {:>7} {:>7} {:>9} {:>9}",
            match (p.farm, p.probe) {
                (true, _) => format!("{} (farm)", p.policy),
                (false, true) => format!("{} (probe)", p.policy),
                _ => p.policy.clone(),
            },
            format!("{}/{}", p.disabled.cleared, p.disabled.episodes),
            format!("{}/{}", p.enabled.cleared, p.enabled.episodes),
            p.disabled.clear_tick_mean,
            p.enabled.clear_tick_mean,
            p.rewards.grants,
            p.rewards.duplicate_payouts,
            p.rewards.buffed_launches,
            p.rewards.plain_launches,
            p.rewards.extra_slams_per_1000_buffed_kicks,
            p.rewards.extra_contacts_per_1000_buffed_kicks
        );
    }
    let _ = writeln!(
        t,
        "probe rows start both heroes with a forced buff (2 forced grants per episode, counted in grants)"
    );
    let _ = writeln!(t, "not measured:");
    for line in &report.not_measured {
        let _ = writeln!(t, "  - {line}");
    }
    if let Some(ai) = &report.ai_synergy {
        t.push_str(&super::party::synergy::render_text(ai));
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    const SEEDS: [u64; 3] = [1, 3, 7];

    #[test]
    fn the_report_is_deterministic_and_rewards_off_changes_nothing_about_a_policy() {
        let a = run_report(&root(), &["approach_and_attack"], &SEEDS, 900).unwrap();
        let b = run_report(&root(), &["approach_and_attack"], &SEEDS, 900).unwrap();
        assert_eq!(render_json(&a), render_json(&b), "byte-identical reports");
        let p = a.policy("approach_and_attack").unwrap();
        assert_eq!(p.disabled.episodes, 3);
        assert_eq!(p.enabled.episodes, 3);
        // The disabled side has no reward state at all.
        assert_eq!(p.enabled_digests.len(), 3);
        let off = run_episode(
            &crate::cf02::arena::load_arena(&root()).unwrap(),
            "idle",
            1,
            false,
            30,
        )
        .unwrap();
        assert!(off.reward.is_none());
    }

    #[test]
    fn a_report_reads_the_player_view_and_records_the_cue_ticks() {
        let kit = crate::cf02::arena::load_arena(&root()).unwrap();
        let on = run_episode(&kit, "buff_chaser", 3, true, 1800).unwrap();
        let reward = on.reward.as_ref().expect("rewards on");
        // The kick counters are consistent: a buffed launch is a landed kick.
        assert!(reward.buffed_launches + reward.plain_launches <= on.kicks_on_living);
        assert!(reward.kicks_spent <= reward.buffed_launches);
        assert!(reward.grants >= reward.kicks_spent.div_ceil(2));
        if reward.grants > 0 {
            assert!(
                reward.own_cue_ticks > 0 || reward.expired_unused > 0 || reward.holds_spent > 0
            );
        }
    }

    #[test]
    fn the_anti_farm_bots_never_pay_beyond_the_per_scope_cap() {
        let report = run_report(&root(), &FARM_POLICIES, &SEEDS, 1800).unwrap();
        for p in &report.policies {
            let r = &p.rewards;
            assert!(p.farm);
            assert_eq!(r.duplicate_payouts, 0, "{}: no duplicate payout", p.policy);
            // One grant per hero per scope at most, every charge accounted.
            assert!(r.grants <= r.scopes * 2, "{}: {r:?}", p.policy);
            assert!(r.kicks_spent <= 2 * r.grants, "{}: {r:?}", p.policy);
            assert!(r.holds_spent <= r.grants, "{}: {r:?}", p.policy);
        }
        // A jab-only multi-hit loop never reaches two categories, so it pays
        // nothing at all.
        let jab = report.policy("jab_farm").unwrap();
        assert_eq!(jab.rewards.grants, 0, "{:?}", jab.rewards);
        assert_eq!(jab.rewards.buffed_launches, 0);
    }

    #[test]
    fn a_primed_probe_measures_the_buff_and_counts_its_forced_grants() {
        let report = run_report(&root(), &["kick_farm+primed"], &SEEDS, 900).unwrap();
        let p = report.policy("kick_farm+primed").unwrap();
        assert!(p.probe && p.farm);
        assert_eq!(p.forced_grants, 2 * SEEDS.len() as u32);
        // Each episode starts with Carl's two charges: kicks spend them, the
        // launches are counted as buffed, and a forced grant is no duplicate.
        assert!(p.rewards.grants >= p.forced_grants);
        assert!(p.rewards.buffed_launches >= 1, "{:?}", p.rewards);
        assert!(p.rewards.buffed_launches <= 2 * SEEDS.len() as u32);
        assert_eq!(p.rewards.duplicate_payouts, 0);
        // The disabled side of the same policy has no buff and no cue.
        assert_eq!(p.disabled.episodes, SEEDS.len() as u32);
    }

    #[test]
    fn the_idle_control_scores_nothing_either_way() {
        let report = run_report(&root(), &["idle"], &[1], 300).unwrap();
        let p = report.policy("idle").unwrap();
        assert_eq!(p.rewards.grants, 0);
        assert_eq!(p.enabled.kicks_on_living, 0);
        assert_eq!(p.disabled.wall_slams, p.enabled.wall_slams);
    }

    #[test]
    fn the_text_and_json_render_every_policy_once() {
        let report = run_report(&root(), &["idle", "jab_farm"], &[1], 200).unwrap();
        let text = render_text(&report);
        assert!(text.starts_with("REWARDS_REPORT v1 "));
        assert!(text.contains("jab_farm (farm)") && text.contains("idle"));
        assert!(text.contains("probe rows start both heroes"));
        let json: serde_json::Value = serde_json::from_str(&render_json(&report)).unwrap();
        assert_eq!(json["policies"].as_array().unwrap().len(), 2);
        assert!(json["not_measured"].as_array().unwrap().len() >= 3);
    }
}
