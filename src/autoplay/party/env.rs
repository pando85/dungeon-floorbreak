//! [`PartyAutoplayEnv`]: the `party_solo` env (AP-Q22, AP-Q23, AP-Q29).
//!
//! The sim is a [`PartyFixtureSim`] stepped **only** through `step_slots`, the
//! interactive scene's own order (swap request, hero routing, scene drive,
//! combat step). The env never calls `SceneSim::step_party` or
//! `CombatState::step_party` itself, and never runs into a restart (the
//! episode ends on the defeating step), so `PartyState::restart`, which would
//! return control to Carl, is never reached.

use std::collections::BTreeSet;
use std::path::Path;

use crate::combat::CombatEvent;
use crate::combat_scene::CombatState;
use crate::combat_scene::GlanceRecord;
use crate::companion::events::CompanionEvent;
use crate::corridor::SceneSim;
use crate::env_kit::EnvKit;
use crate::input::{RawInput, SlotInputs};
use crate::party::HeroId;
use crate::party_scene::{PartyFixture, PartyFixtureSim};

use super::super::action::{ActionV1, UnavailableCounters};
use super::super::config::{AutoplayConfig, RewardsMode};
use super::super::env::{CORRIDOR_LAYOUT, Outcome, ResetInfo};
use super::super::error::AutoplayError;
use super::super::observation::ObsStats;
use super::AutoplayMode;
use super::metrics::{PartyAccumulator, PartyMetrics};
use super::observation::{ObservationV2, observe_v2};
use super::reward::{PartyRewardBreakdown, PartyRewardProfile, PartyRewardTracker};
use super::scenario::{self, PartyRosterEntry};

/// Desktop view height, the one the headless fixture path uses.
const VIEW_H: i32 = 360;

/// The result of one `step` (one to `action_repeat` real ticks). Like the v1
/// `StepOutcome` it carries nothing hidden (AP-Q08); the itemised reward is
/// the AP-Q32 party reward.
#[derive(Debug, Clone, PartialEq)]
pub struct PartyStepOutcome {
    /// Ticks executed by this call (less than `action_repeat` when the episode
    /// ended mid-bundle).
    pub ticks_executed: u32,
    /// Executed ticks of the episode so far: the env's own per-real-tick
    /// counter, the seat-entry tick included.
    pub tick: u64,
    /// `Some` when the episode is over: terminal or truncated.
    pub outcome: Option<Outcome>,
    /// Defeat and success were both true after the same tick (AP-Q09).
    pub simultaneous_clear: bool,
    /// Which hero's defeat ended the attempt (`Some` only on `Defeat`).
    pub defeated_hero: Option<HeroId>,
    /// The itemised reward of this call (AP-Q32); expose it in `info`.
    pub reward: PartyRewardBreakdown,
}

impl PartyStepOutcome {
    pub fn terminated(&self) -> bool {
        self.outcome.is_some_and(Outcome::terminated)
    }

    pub fn truncated(&self) -> bool {
        self.outcome.is_some_and(Outcome::truncated)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    NeedsReset,
    Running,
    Over(Outcome),
}

/// One solo-party fight on the real party path. Each env owns its sim, kit
/// clone and counters; nothing is shared between envs (AP-Q13).
#[derive(Debug, Clone)]
pub struct PartyAutoplayEnv {
    config: AutoplayConfig,
    seat: HeroId,
    kit: EnvKit,
    fixture: &'static PartyFixture,
    initial_hash: u64,
    sim: PartyFixtureSim,
    phase: Phase,
    requested_seed: u64,
    previous_action: Option<ActionV1>,
    unavailable: UnavailableCounters,
    events: Vec<CombatEvent>,
    /// Events already in the log when `reset` returned (the entry tick's).
    reset_events: usize,
    defeated: BTreeSet<u32>,
    required: Vec<u32>,
    /// The per-real-tick counter (AP-Q31): incremented for every simulated
    /// tick, the entry tick included.
    ticks: u64,
    defeated_hero: Option<HeroId>,
    obs_stats: ObsStats,
    /// AP-Q32: the party reward of the episode (reset events are never paid).
    reward: PartyRewardTracker,
    /// AP-Q30: the party metrics accumulator, fed once per real tick (reset
    /// events included).
    acc: PartyAccumulator,
    /// Parity probes: `reset` is skipped, no entry and no swap stripping.
    raw_probe: bool,
}

/// The sim a roster fixture runs: `PartyFixtureSim::new` while `cf02_rules` is
/// off (byte-identical to the pinned construction), and the same construction
/// under `CombatState::with_cf02()` through `from_parts` while it is on (EXT-Q05).
#[cfg(test)]
pub(crate) fn build_sim(
    kit: &EnvKit,
    fixture: &'static PartyFixture,
    cf02_rules: bool,
) -> Result<PartyFixtureSim, AutoplayError> {
    build_sim_with(kit, fixture, cf02_rules, &RewardsMode::Off)
}

/// [`build_sim`] with the rewards switch (EXT-1B part 2): `off` builds exactly what it always
/// built, `on` or a profile enables the reward runtime on the finished state (the profile's tuning
/// is installed for the construction, so the runtime copies it; the env installs it again around
/// every step).
pub(crate) fn build_sim_with(
    kit: &EnvKit,
    fixture: &'static PartyFixture,
    cf02_rules: bool,
    rewards: &RewardsMode,
) -> Result<PartyFixtureSim, AutoplayError> {
    let mut sim = if !cf02_rules {
        PartyFixtureSim::new(kit, VIEW_H, fixture).map_err(AutoplayError::Sim)?
    } else {
        let mut scene =
            SceneSim::new_at(kit, VIEW_H, fixture.base.carl_x).map_err(AutoplayError::Sim)?;
        let combat = CombatState::new(fixture.base, kit, &scene)
            .map_err(AutoplayError::Sim)?
            .with_donut(fixture.donut)
            .with_story(crate::carl_prog_fixtures::story_setup(fixture.name()))
            .with_cf02();
        fixture.place_donut(&mut scene);
        PartyFixtureSim::from_parts(scene, combat, fixture)
    };
    if rewards.is_on() {
        under_tuning(rewards, || sim.combat.enable_rewards());
        // The notoriety gate needs a live broadcast (EXT-3: the story gate after the corral), or the
        // counter would count nothing and the gate would hold by silence. The room name is not an
        // opportunity room, so no sponsor delivery can touch the sim.
        sim.combat.rewards_enter_room("party_solo", true);
    }
    Ok(sim)
}

/// Run `body` with the rewards mode's profile installed on this thread (a no-op for `off` and `on`).
fn under_tuning<R>(rewards: &RewardsMode, body: impl FnOnce() -> R) -> R {
    match rewards.tuning() {
        Some(tuning) => crate::rewards::profiles::with_tuning(tuning, body),
        None => body(),
    }
}

impl PartyAutoplayEnv {
    /// Build an env for a roster scenario. `assets_root` is the directory
    /// holding `assets/levels/floor01/`.
    pub fn new(config: AutoplayConfig, assets_root: &Path) -> Result<Self, AutoplayError> {
        config.validate()?;
        let AutoplayMode::PartySolo {
            seat,
            companion_profile,
        } = config.mode.clone()
        else {
            return Err(AutoplayError::InvalidConfig(
                "mode solo is run by AutoplayEnv, not PartyAutoplayEnv (AP-Q22)".into(),
            ));
        };
        if config.max_ticks < 2 {
            return Err(AutoplayError::InvalidConfig(
                "party_solo max_ticks must be at least 2: the seat entry is env tick 1".into(),
            ));
        }
        let entry = scenario::lookup(&config.scenario_id, &companion_profile)?;
        Self::build(config, seat, assets_root, entry)
    }

    /// Parity probe: any `&'static PartyFixture`, no roster validation, no pinned
    /// initial hash, no seat entry and no swap stripping (AP-Q35). The sim is
    /// fresh and running; drive it with [`Self::step_raw`]. Tests only.
    #[cfg(test)]
    pub(crate) fn new_unchecked(
        assets_root: &Path,
        fixture: &'static PartyFixture,
    ) -> Result<Self, AutoplayError> {
        let config = AutoplayConfig::party_solo(fixture.base.name, HeroId::Carl, "probe");
        let kit = EnvKit::load(assets_root, CORRIDOR_LAYOUT)
            .map_err(|e| AutoplayError::Sim(e.to_string()))?;
        let sim = PartyFixtureSim::new(&kit, VIEW_H, fixture).map_err(AutoplayError::Sim)?;
        let initial_hash = sim.state_hash();
        let required: Vec<u32> = (0..fixture.base.enemies.len() as u32).collect();
        let reward = PartyRewardTracker::new(
            PartyRewardProfile::by_id(&config.reward_id)?,
            HeroId::Carl,
            &required,
        );
        Ok(Self {
            config,
            seat: HeroId::Carl,
            kit,
            fixture,
            initial_hash,
            sim,
            phase: Phase::Running,
            requested_seed: 0,
            previous_action: None,
            unavailable: UnavailableCounters::default(),
            events: Vec::new(),
            reset_events: 0,
            defeated: BTreeSet::new(),
            required,
            ticks: 0,
            defeated_hero: None,
            obs_stats: ObsStats::default(),
            reward,
            acc: PartyAccumulator::new(HeroId::Carl),
            raw_probe: true,
        })
    }

    fn build(
        config: AutoplayConfig,
        seat: HeroId,
        assets_root: &Path,
        entry: PartyRosterEntry,
    ) -> Result<Self, AutoplayError> {
        scenario::validate_fixture(entry.fixture)?;
        let kit = EnvKit::load(assets_root, CORRIDOR_LAYOUT)
            .map_err(|e| AutoplayError::Sim(e.to_string()))?;
        let sim = build_sim_with(&kit, entry.fixture, config.cf02_rules, &config.rewards)?;
        let required: Vec<u32> = (0..entry.fixture.base.enemies.len() as u32).collect();
        let reward = PartyRewardTracker::new(
            PartyRewardProfile::by_id(&config.reward_id)?,
            seat,
            &required,
        );
        Ok(Self {
            config,
            seat,
            kit,
            fixture: entry.fixture,
            initial_hash: entry.initial_hash,
            sim,
            phase: Phase::NeedsReset,
            requested_seed: 0,
            previous_action: None,
            unavailable: UnavailableCounters::default(),
            events: Vec::new(),
            reset_events: 0,
            defeated: BTreeSet::new(),
            required,
            ticks: 0,
            defeated_hero: None,
            obs_stats: ObsStats::default(),
            reward,
            acc: PartyAccumulator::new(seat),
            raw_probe: false,
        })
    }

    /// Start a fresh episode: a brand new `PartyFixtureSim`, the pre-entry hash
    /// check (AP-Q11), the one seat-entry tick for **both** seats (AP-Q23) and
    /// the post-entry observation.
    pub fn reset(&mut self, seed: u64) -> Result<ResetInfo, AutoplayError> {
        let entry = [scenario::entry_slot(self.seat), RawInput::NONE];
        self.reset_with_entry(entry, seed)
    }

    /// `reset` with an explicit entry-tick input. Crate-private so a test can
    /// show a failed entry is a reset error (AP-Q23).
    pub(crate) fn reset_with_entry(
        &mut self,
        entry: SlotInputs,
        seed: u64,
    ) -> Result<ResetInfo, AutoplayError> {
        let mut sim = if self.raw_probe {
            PartyFixtureSim::new(&self.kit, VIEW_H, self.fixture).map_err(AutoplayError::Sim)?
        } else {
            build_sim_with(
                &self.kit,
                self.fixture,
                self.config.cf02_rules,
                &self.config.rewards,
            )?
        };
        let actual = sim.state_hash();
        // The roster pins are the `cf02_rules = false` construction; a
        // `cf02_rules = true` run records its own initial hash in the /2 header
        // and the verifier compares it (EXT-Q05).
        // The reward runtime is part of the state hash, so a rewards-on run has its own initial hash
        // too (recorded in the /2 header and compared by `verify`).
        if !self.raw_probe
            && !self.config.cf02_rules
            && !self.config.rewards.is_on()
            && actual != self.initial_hash
        {
            return Err(AutoplayError::InitialHashMismatch {
                expected: self.initial_hash,
                actual,
            });
        }
        let drained = sim.combat.take_new_events().len();
        self.sim = sim;
        self.phase = Phase::Running;
        self.requested_seed = seed;
        self.previous_action = None;
        self.unavailable = UnavailableCounters::default();
        self.events.clear();
        self.defeated.clear();
        self.ticks = 0;
        self.defeated_hero = None;
        self.obs_stats = ObsStats::default();
        self.reward = PartyRewardTracker::new(
            PartyRewardProfile::by_id(&self.config.reward_id)?,
            self.seat,
            &self.required,
        );
        self.acc = PartyAccumulator::new(self.seat);

        // Seat entry: slot 0 presses swap for Donut (the game's own
        // `request_swap` runs it and `hero_inputs`, after it, already routes
        // the tick to Donut); Carl's tick is idle. Slot 1 is always idle. The
        // entry is not a policy action: nothing counts it.
        self.tick(entry);
        if self.sim.party.controlled_hero() != self.seat {
            self.phase = Phase::NeedsReset;
            return Err(AutoplayError::SeatEntryFailed(format!(
                "controlled hero is {:?} after the entry tick, expected {:?}",
                self.sim.party.controlled_hero(),
                self.seat
            )));
        }
        if self.evaluate().0.is_some() {
            self.phase = Phase::NeedsReset;
            return Err(AutoplayError::SeatEntryFailed(
                "the episode ended on the entry tick".into(),
            ));
        }
        self.reset_events = self.events.len();
        self.record_observation();
        Ok(ResetInfo {
            scenario_id: self.config.scenario_id.clone(),
            requested_seed: seed,
            sim_seed: self.fixture.base.seed,
            seed_affects_sim: false,
            cf02_rules: self.config.cf02_rules,
            action_version: self.config.action_version,
            max_ticks: self.config.max_ticks,
            action_repeat: self.config.action_repeat,
            initial_hash: actual,
            event_cursor: drained,
            required_enemies: self.required.len(),
            reward_id: self.config.reward_id.clone(),
            observation_version: self.config.obs_version,
        })
    }

    /// Advance `action_repeat` real ticks (stopping at the end of the episode).
    /// The action is held across the bundle: one held button, not new presses.
    /// Index 5 (`swap`) is reserved and stripped: counted as an unavailable
    /// attempt, never forwarded (forwarding would change the seat, AP-Q23).
    pub fn step(&mut self, action: ActionV1) -> Result<PartyStepOutcome, AutoplayError> {
        match self.phase {
            Phase::NeedsReset => return Err(AutoplayError::NotReset),
            Phase::Over(outcome) => return Err(AutoplayError::EpisodeOver(outcome)),
            Phase::Running => {}
        }
        let raw = RawInput {
            swap: false,
            ..action.to_raw_input()
        };
        let mut ticks_executed = 0;
        let mut simultaneous_clear = false;
        let mut outcome = None;
        let first_new = self.events.len();
        for _ in 0..self.config.action_repeat {
            self.unavailable.record(self.previous_action, action);
            self.previous_action = Some(action);
            self.tick([raw, RawInput::NONE]);
            ticks_executed += 1;
            let (decided, both) = self.evaluate();
            simultaneous_clear = both;
            if decided.is_some() {
                outcome = decided;
                break;
            }
        }
        if let Some(outcome) = outcome {
            self.phase = Phase::Over(outcome);
            if outcome == Outcome::Defeat {
                self.defeated_hero = Some(self.sim.combat.defeated_hero);
            }
        }
        self.record_observation();
        let reward = self
            .reward
            .step(&self.events[first_new..], ticks_executed, outcome);
        Ok(PartyStepOutcome {
            ticks_executed,
            tick: self.ticks,
            outcome,
            simultaneous_clear,
            defeated_hero: self.defeated_hero,
            reward,
        })
    }

    /// One tick with explicit slot inputs forwarded verbatim (swap and slot 1
    /// included) and no terminal checks: parity with the party goldens
    /// (AP-Q35). Not part of the policy API.
    #[cfg(test)]
    pub(crate) fn step_raw(&mut self, slots: SlotInputs) {
        assert!(self.phase != Phase::NeedsReset, "step_raw before reset");
        self.tick(slots);
    }

    /// Step the real sim once and drain the tick's events into the episode log.
    fn tick(&mut self, slots: SlotInputs) {
        let sim = &mut self.sim;
        under_tuning(&self.config.rewards, || sim.step_slots(slots));
        self.ticks += 1;
        let first_new = self.events.len();
        self.events
            .extend_from_slice(self.sim.combat.take_new_events());
        for event in &self.events[first_new..] {
            if let CombatEvent::EnemyDefeated { target, .. } = event {
                self.defeated.insert(*target);
            }
        }
        // Diagnostics: drained every tick so the logs stay bounded and stamped
        // with this env tick. Never hashed, never read back by the sim.
        let glances: Vec<GlanceRecord> = self.sim.combat.take_glances();
        let companion: Vec<CompanionEvent> = self.sim.combat.take_companion_events();
        let ally = self.seat.other();
        let ally_offscreen = self
            .sim
            .scene
            .is_offscreen(self.sim.scene.world.body(ally).x, 0.0);
        self.acc.on_tick(
            self.ticks,
            &self.events[first_new..],
            &glances,
            &companion,
            self.sim.combat.companion_driven(),
            ally_offscreen,
        );
    }

    /// Terminal decision after a tick (AP-Q29): defeat > success > abandoned,
    /// then the time limit. The second value is `simultaneous_clear`.
    fn evaluate(&self) -> (Option<Outcome>, bool) {
        let defeat = self.sim.combat.hero_defeated;
        let success = self.required.iter().all(|id| self.defeated.contains(id));
        let abandoned = self.sim.scene.world.complete;
        let outcome = if defeat {
            Some(Outcome::Defeat)
        } else if success {
            Some(Outcome::Success)
        } else if abandoned {
            Some(Outcome::Abandoned)
        } else if self.ticks >= self.config.max_ticks {
            Some(Outcome::Timeout)
        } else {
            None
        };
        (outcome, defeat && success)
    }

    /// The policy input for the current state: the seat's ObservationV2. Pure.
    pub fn observe(&self) -> ObservationV2 {
        observe_v2(
            &self.sim.scene,
            &self.sim.combat,
            &self.sim.party,
            self.seat,
        )
        .0
    }

    /// Fold the current observation's counters into the episode totals. Called
    /// once per `reset` and per `step`, never by `observe` itself.
    fn record_observation(&mut self) {
        let (_, stats) = observe_v2(
            &self.sim.scene,
            &self.sim.combat,
            &self.sim.party,
            self.seat,
        );
        self.obs_stats.add(stats);
    }

    pub fn config(&self) -> &AutoplayConfig {
        &self.config
    }

    /// The policy's hero for the whole episode.
    pub fn seat(&self) -> HeroId {
        self.seat
    }

    /// Executed ticks of the episode: the env's own per-real-tick counter,
    /// the entry tick included (never `combat.elapsed` or `world.tick`).
    pub fn tick_count(&self) -> u64 {
        self.ticks
    }

    /// The episode outcome once it is over.
    pub fn outcome(&self) -> Option<Outcome> {
        match self.phase {
            Phase::Over(outcome) => Some(outcome),
            _ => None,
        }
    }

    pub fn unavailable_counters(&self) -> UnavailableCounters {
        self.unavailable
    }

    /// Privileged: the party state hash (diagnostics, never a policy input).
    pub fn state_hash(&self) -> u64 {
        self.sim.state_hash()
    }

    /// Privileged: observation-side counters (clamps, unknown modes, overflow).
    pub fn obs_stats(&self) -> ObsStats {
        self.obs_stats
    }

    /// Privileged: the pre-entry initial hash this env pins (AP-Q23).
    pub fn initial_hash(&self) -> u64 {
        self.initial_hash
    }

    /// Privileged, crate-internal: every combat event of this episode in
    /// order, the entry tick's included (they are the first
    /// [`Self::reset_event_count`] entries).
    pub fn episode_events(&self) -> &[CombatEvent] {
        &self.events
    }

    /// Events drained as reset events (the entry tick's): folded into metrics,
    /// never into a step reward.
    pub fn reset_event_count(&self) -> usize {
        self.reset_events
    }

    /// The episode return so far: the sum of the itemised step rewards (AP-Q32).
    pub fn episode_return(&self) -> f64 {
        self.reward.total()
    }

    /// The reward profile of this env.
    pub fn reward_profile(&self) -> &PartyRewardProfile {
        self.reward.profile()
    }

    /// The seat hero's foot position (privileged: the terminal position of the
    /// episode metrics).
    pub fn seat_position(&self) -> (f32, f32) {
        let body = self.sim.scene.world.body(self.seat);
        (body.x, body.y - crate::prototype::HERO_HALF_HEIGHT)
    }

    /// The party metrics of the episode so far (AP-Q30), closed against the
    /// env's own defeated hero. Privileged diagnostics.
    pub fn party_metrics(&self, companion_id: &str) -> PartyMetrics {
        let kill_policy = scenario::kill_policy_label(companion_id).unwrap_or("n/a");
        self.acc.finish(
            companion_id,
            kill_policy,
            self.config.cf02_rules,
            self.defeated_hero,
        )
    }

    /// Privileged and report-only (EXT-1B part 2): the reward diagnostics of the episode, `None`
    /// while the rewards are off. Never an observation, never part of the policy reward: no
    /// function of the observation or of the party reward takes it (a source scan pins that).
    pub fn reward_diagnostics(&self) -> Option<crate::autoplay::rewards::RewardDiagnostics> {
        crate::autoplay::rewards::reward_diagnostics(&self.sim.combat)
    }

    /// Privileged and report-only (EXT-1B part 2): who earned what, `None` while the rewards are off.
    pub fn synergy_stats(&self) -> Option<crate::rewards::runtime::SynergyStats> {
        self.sim
            .combat
            .rewards()
            .map(crate::rewards::runtime::RewardsRuntime::synergy_stats)
    }

    /// The wrapped sim, read-only (tests).
    #[cfg(test)]
    pub(crate) fn sim(&self) -> &PartyFixtureSim {
        &self.sim
    }

    /// The wrapped sim, mutable (tests that build leakage pairs).
    #[cfg(test)]
    pub(crate) fn sim_mut(&mut self) -> &mut PartyFixtureSim {
        &mut self.sim
    }
}

#[cfg(test)]
impl PartyAutoplayEnv {
    /// Mark every required hostile defeated (terminal-precedence tests).
    pub(crate) fn mark_all_defeated(&mut self) {
        self.defeated.extend(self.required.iter().copied());
    }
}
