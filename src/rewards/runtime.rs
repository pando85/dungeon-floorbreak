//! REW-02: the rewards of one run, Bevy-free.
//!
//! [`RewardsRuntime`] is what `CombatState` owns while rewards are on (ADR-0012:
//! the default of the game binary; a library fixture builds it only through
//! `with_rewards`, so every golden is unchanged). It joins the spectacle
//! evaluator (REW-01) and the momentum state (REW-02) and keeps the
//! counters the REW-09A report reads. It reads the combat event stream and
//! the authority of each hero; it never reads a pad slot, a gore preset, a CINE
//! moment or a viewer number, and it writes nothing back by itself: the scene
//! adapter asks it for a boost and tells it when the boost was spent.
//!
//! **Scope boundaries.** The evaluator cannot see a room relaunch (ticks and
//! target ids start again), so [`RewardsRuntime::new`] and
//! [`RewardsRuntime::room_relaunch`] emit a `RoomRelaunch` boundary, and the
//! combat stream's own `Restart`, `Respawn { checkpoint }` and `BossEngaged`
//! events are boundaries too. A boundary resets the evaluator's chains,
//! cooldown and receipts (a restart or relaunch also its defeated set) and
//! clears the momentum buffs of a retry.

use std::collections::{BTreeMap, BTreeSet};

use crate::combat::{CombatEvent, MoveId};
use crate::party::HeroId;
use crate::rewards::cards::{
    self, FelineTuning, RF_FELINE_FOLLOW_UP, RF_LAST_SECOND_PATCH, RF_WALL_DANCER, Refill,
    WallDancerTuning,
};
use crate::rewards::events::SourceAuthority;
use crate::rewards::events::{
    HeroSources, RejectReason, RewardInput, RewardRecord, ScopeCause, ScopeId, SuppressReason,
};
use crate::rewards::momentum::{HoldBoost, KickBoost, MomentumState, MomentumStats};
use crate::rewards::notoriety::TargetCounts;
use crate::rewards::snapshot::{ModifierSlot, RewardSnapshot, SnapshotError};
use crate::rewards::spectacle::SpectacleEvaluator;
use crate::rewards::sponsor::{self, Delivery, DeliveryResult, SponsorState};
use crate::rewards::stage::{FLOOR_F01, FloorModifierId};
use crate::rewards::{REWARD_RULES_VERSION, RewardsTuning, TUNING_HASH, momentum};

/// The version of the `REWARD_STATE` line format (the run-level line printed
/// next to `COMBAT_STATE` while rewards are on). Never reuse
/// `AUDIENCE_STATE` or `REWARD_STYLE_STATE`; a change of the line bumps this.
pub const REWARD_STATE_VERSION: u32 = 1;

/// The most kick launches the runtime tracks for the REW-09A counters.
const LAUNCH_TRACK_CAP: usize = 512;

/// The counters of the evaluator side (diagnostics; never an input).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StyleStats {
    pub facts: u32,
    pub eligible: u32,
    pub suppressed_cooldown: u32,
    pub rejected: u32,
    pub rejected_duplicate_event: u32,
    pub scopes: u32,
    /// Eligibilities of one hero in one scope beyond the first. The evaluator
    /// grants once per hero per scope, so this stays 0; it is the report's
    /// duplicate-payout detector.
    pub duplicate_payouts: u32,
}

/// EXT-1B part 2 (REW-09B AI-synergy rows): who earned what, read by the report only. Diagnostics:
/// never an input, never in the digest, never printed by the `REWARD_DIAG` line, so every existing
/// output is unchanged. Source indices are `[human, companion]`.
///
/// The grant counters below count **grants that went through**: an eligibility of a hero the
/// companion drove is refused by the driver rule (EXT-AD-DRIVER) and counted in
/// [`Self::driver_refused`] instead, so the gate counters can fire only if that rule is bypassed
/// (the runtime tests plant exactly that).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SynergyStats {
    /// Scored facts by the source that drove the actor.
    pub facts: [u32; 2],
    /// Awarded style points by source: the actor's points by the actor's source, the helper's
    /// share by who drove the helper hero **when its setup hit landed** (EXT-AD-DRIVER-ATTRIB: the
    /// evaluator records it on the fact; a swap may fall between the setup hit and the finish).
    pub points: [u32; 2],
    /// Facts a **companion finished with a human helper** (the REW-Q10 data: the human's setup
    /// hit was the helper of an AI-driven finish; EXT-Q24 credits that helper no notoriety point
    /// until the owner answers REW-Q10).
    pub companion_finish_with_human_helper: u32,
    /// Facts by a companion-driven actor that are not `PlainDefeat` and awarded points (what a
    /// notoriety rule keyed on `source` must exclude).
    pub companion_scoring_facts: u32,
    /// Facts the real notoriety counter (EXT-3, REW-06; `Notoriety::count_fact`, the EXT-Q24 rule)
    /// counted a point for, by the source that drove the actor. The second is the gate and must
    /// stay 0. Counted only while the broadcast is live in the room.
    pub notoriety_counted: [u32; 2],
    /// Momentum grants by the source driving the hero at that moment (`[1]` is a gate: the driver
    /// rule keeps it 0).
    pub grants: [u32; 2],
    /// EXT-AD-DRIVER: eligibilities refused because the hero was companion-driven when its chain
    /// completed (the chain grants nothing). Diagnostics only; the evaluator's own state is not
    /// touched, so the hero's scope eligibility is spent.
    pub driver_refused: u32,
    /// Gate: a grant from a chain whose every link was `SourceAuthority::Companion` (the hero had
    /// no human points when it became eligible).
    pub ai_only_grants: u32,
    /// Gate: the most grants (both heroes) one defeated or hit target set off in one scope.
    pub max_grants_per_target: u32,
}

/// What became of the kicks Carl landed on a living goblin, split by whether
/// the buff was on that kick (REW-09A: extra slams and contacts per buffed
/// kick).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LaunchStats {
    pub launches: u32,
    pub wall_slams: u32,
    pub body_contacts: u32,
}

#[derive(Debug, Clone, Copy, Default)]
struct Launch {
    buffed: bool,
}

/// REW-04: how often each supported floor modifier card did its effect in this
/// run (diagnostics for the report and the `REWARD_CARDS` line; never an input
/// and not part of the digest).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CardStats {
    /// RF-01: goblins kept down by a wall crash.
    pub wall_dancer: u32,
    /// RF-03: pounce holds extended.
    pub feline: u32,
    /// RF-05: hit points restored.
    pub patch: u32,
}

/// EXT-3: a sponsor supply live in this room (carried in by the rest room's
/// grant): which hero it is for, which row, and whether it was spent. A restart
/// of the room is a fresh attempt: it hands the supply back unspent, as the same
/// room relaunched from its carry does (EXT-Q26).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveSupply {
    pub hero: HeroId,
    pub row: String,
    pub spent: bool,
}

/// The supply a room is entered with, live and unspent (`None` when the sponsor
/// state holds none, or one for a hero that does not exist).
fn live_supply_of(state: &SponsorState) -> Option<LiveSupply> {
    let s = state.supply.as_ref()?;
    Some(LiveSupply {
        hero: crate::rewards::events::hero_from_index(u32::from(s.hero))?,
        row: s.row.clone(),
        spent: false,
    })
}

/// EXT-3: the CRT notice a delivery raised, as ids: the presentation looks the
/// lines up in the fan-concept layer ([`crate::rewards::lore`]); the simulation
/// never reads the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsorNotice {
    /// The sponsor id (`sponsor_a`).
    pub sponsor: String,
    /// A supply id, or the floor boon card's name.
    pub result: String,
    /// The room tick it was raised on.
    pub tick: u64,
}

/// EXT-3: what the sponsors did in this run (diagnostics; never an input).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SponsorStats {
    pub counted_facts: u32,
    pub counted_feats: u32,
    pub deliveries: u32,
    pub supplies_used: u32,
}

/// EXT-3: the room-side state of the sponsors: the room, the story gate, the
/// entry state a restart rolls back to, the per-target counts of the scope and
/// the live supply.
#[derive(Debug, Clone, Default)]
struct SponsorRt {
    room: Option<String>,
    /// The broadcast is live in this room (the story gate: after the corral).
    live: bool,
    /// The sponsor state the room was entered with.
    entry: Option<SponsorState>,
    targets: TargetCounts,
    delivered: bool,
    supply: Option<LiveSupply>,
    notice: Option<SponsorNotice>,
    stats: SponsorStats,
}

/// The rewards of one run.
#[derive(Debug, Clone)]
pub struct RewardsRuntime {
    eval: SpectacleEvaluator,
    momentum: MomentumState,
    stats: StyleStats,
    paid: BTreeSet<(ScopeId, usize)>,
    /// Carl's kick launches by move instance (bounded), for the counters.
    launches: BTreeMap<u32, Launch>,
    plain: LaunchStats,
    buffed: LaunchStats,
    /// REW-03: the floor-scoped state (the floor id, the stage receipts and the
    /// floor modifiers). Its momentum fields are not used (the live momentum is
    /// [`Self::momentum`]). The receipts are a run-layer fact and are **not** in
    /// [`Self::digest`]; the modifiers are, only when there is one (REW-C).
    floor: RewardSnapshot,
    /// RF-05: a human hero a damaging hit left on the last point, healed at the
    /// start of the next tick by the scene adapter (it holds the hero bodies).
    pending_patch: Option<HeroId>,
    cards: CardStats,
    /// EXT-3: the sponsors' room-side state.
    sp: SponsorRt,
    /// EXT-1B part 2: report-only counters (not in the digest).
    synergy: SynergyStats,
    /// Grants set off by each target of a scope, for [`SynergyStats::max_grants_per_target`].
    grants_by_target: BTreeMap<(ScopeId, u32), u32>,
    /// EXT-AD-DRIVER: a chain that completes while its hero is companion-driven grants nothing.
    /// Always on; only a test can switch it off to plant a violation.
    driver_check: bool,
}

impl Default for RewardsRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl RewardsRuntime {
    /// A runtime on the pinned tuning, already past its room-entry boundary
    /// (see the module docs).
    pub fn new() -> Self {
        let tuning = RewardsTuning::active();
        let mut runtime = Self {
            eval: SpectacleEvaluator::new(tuning.clone()),
            momentum: MomentumState::new(tuning.momentum.clone()),
            stats: StyleStats::default(),
            paid: BTreeSet::new(),
            launches: BTreeMap::new(),
            plain: LaunchStats::default(),
            buffed: LaunchStats::default(),
            floor: RewardSnapshot::fresh(FLOOR_F01),
            pending_patch: None,
            cards: CardStats::default(),
            sp: SponsorRt {
                entry: Some(SponsorState::fresh()),
                ..SponsorRt::default()
            },
            synergy: SynergyStats::default(),
            grants_by_target: BTreeMap::new(),
            driver_check: true,
        };
        runtime.room_relaunch(0, HeroSources::BOTH_HUMAN);
        runtime
    }

    pub fn evaluator(&self) -> &SpectacleEvaluator {
        &self.eval
    }

    pub fn momentum(&self) -> &MomentumState {
        &self.momentum
    }

    pub fn style_stats(&self) -> StyleStats {
        self.stats
    }

    /// EXT-1B part 2: the report-only AI-synergy counters.
    pub const fn synergy_stats(&self) -> SynergyStats {
        self.synergy
    }

    pub fn momentum_stats(&self) -> MomentumStats {
        self.momentum.stats()
    }

    pub const fn plain_launches(&self) -> LaunchStats {
        self.plain
    }

    pub const fn buffed_launches(&self) -> LaunchStats {
        self.buffed
    }

    /// A room relaunch: ticks and target ids start again, so the evaluator
    /// starts a new attempt (no chain, cooldown, receipt or defeated target of
    /// the earlier room survives) and no buff carries over.
    pub fn room_relaunch(&mut self, tick: u64, sources: HeroSources) {
        self.launches.clear();
        self.feed(RewardInput::RoomRelaunch { tick }, sources);
    }

    /// Feed one combat event (the authority of each hero this tick comes from
    /// the party). Events the rules do not score do nothing.
    pub fn observe(&mut self, event: &CombatEvent, sources: HeroSources) {
        if let CombatEvent::HeroHurt {
            hero, health_left, ..
        } = *event
        {
            self.note_hero_hurt(hero, health_left, sources.get(hero));
        }
        self.observe_feat(event, sources);
        let Some(input) = RewardInput::from_combat(event) else {
            return;
        };
        self.count_launch_outcome(&input);
        if matches!(
            input,
            RewardInput::Restart { .. } | RewardInput::Respawn { .. }
        ) {
            self.launches.clear();
        }
        self.feed(input, sources);
    }

    fn feed(&mut self, input: RewardInput, sources: HeroSources) {
        let tick = input.tick();
        let records = self.eval.observe_input(input, sources);
        self.apply_records(tick, &records, sources);
    }

    /// Everything the runtime does with the evaluator's records: the report-only tallies, the
    /// counters, the scope boundaries, the notoriety and the momentum grants. Split from
    /// [`Self::feed`] so a test can hand it records the evaluator itself would never produce (a
    /// planted violation of a gate).
    fn apply_records(&mut self, tick: u64, records: &[RewardRecord], sources: HeroSources) {
        self.note_synergy(records, sources);
        for record in records {
            match *record {
                RewardRecord::Fact(fact) => {
                    self.stats.facts += 1;
                    // EXT-3 (REW-06): the domain-owned notoriety counts the same
                    // normalized fact (never a viewer number).
                    if self.floor.sponsor.notoriety.count_fact(
                        &fact,
                        self.sp.live,
                        &sponsor::tuning().notoriety,
                        &mut self.sp.targets,
                    ) {
                        self.sp.stats.counted_facts += 1;
                        self.synergy.notoriety_counted
                            [usize::from(fact.source == SourceAuthority::Companion)] += 1;
                    }
                }
                RewardRecord::Eligible(e) => {
                    self.stats.eligible += 1;
                    if !self.paid.insert((e.scope, e.hero.index())) {
                        self.stats.duplicate_payouts += 1;
                    }
                }
                RewardRecord::Suppressed {
                    reason: SuppressReason::Cooldown,
                    ..
                } => self.stats.suppressed_cooldown += 1,
                RewardRecord::Rejected { reason, .. } => {
                    self.stats.rejected += 1;
                    if reason == RejectReason::DuplicateEvent {
                        self.stats.rejected_duplicate_event += 1;
                    }
                }
                RewardRecord::ScopeStarted { cause, .. } => {
                    self.stats.scopes += 1;
                    // EXT-3: the per-target counts are scope-local, and a restart
                    // (or a relaunch) rolls the sponsor state back to the state the
                    // room was entered with (EXT-Q26); the supply it was entered
                    // with comes back unspent, as a relaunch from the carry has it.
                    self.sp.targets.clear();
                    if matches!(cause, ScopeCause::Restart | ScopeCause::RoomRelaunch) {
                        if let Some(entry) = &self.sp.entry {
                            self.floor.sponsor = entry.clone();
                            self.sp.supply = live_supply_of(entry);
                        }
                        self.sp.delivered = false;
                        self.sp.notice = None;
                    }
                    // REW-04: every scope boundary ends an encounter, so the
                    // encounter-scoped cards come back; a stage-scoped card
                    // (RF-05) stays spent, so a retry cannot pay it twice.
                    self.floor.refill_modifiers(Some(Refill::Encounter));
                    self.pending_patch = None;
                    if matches!(cause, ScopeCause::Restart | ScopeCause::RoomRelaunch) {
                        self.paid.clear();
                    }
                }
            }
        }
        self.grant_momentum(tick, records, sources);
    }

    /// Whether the driver rule (EXT-AD-DRIVER) refuses a grant to `hero`: the hero is driven by the
    /// companion at the tick its chain completed.
    fn driver_refuses(&self, hero: HeroId, sources: HeroSources) -> bool {
        self.driver_check && sources.get(hero) == SourceAuthority::Companion
    }

    /// EXT-AD-DRIVER: hand the records to the momentum state, minus the eligibilities of a hero the
    /// companion drives (they grant nothing and are counted).
    fn grant_momentum(&mut self, tick: u64, records: &[RewardRecord], sources: HeroSources) {
        let refused = |rt: &Self, r: &RewardRecord| matches!(r, RewardRecord::Eligible(e) if rt.driver_refuses(e.hero, sources));
        if records.iter().any(|r| refused(self, r)) {
            let granting: Vec<RewardRecord> = records
                .iter()
                .copied()
                .filter(|r| !refused(self, r))
                .collect();
            self.momentum.on_records(tick, &granting);
        } else {
            self.momentum.on_records(tick, records);
        }
    }

    /// Test only: switch the driver rule off, to plant the violation each gate counter must catch.
    #[cfg(test)]
    pub(crate) fn plant_no_driver_check(&mut self) {
        self.driver_check = false;
    }

    /// EXT-1B part 2: tally the records of one input by source (diagnostics only; reads nothing the
    /// rules do not already expose and writes nothing back).
    fn note_synergy(&mut self, records: &[RewardRecord], sources: HeroSources) {
        let index = |source: SourceAuthority| usize::from(source == SourceAuthority::Companion);
        let mut trigger: Option<u32> = None;
        for record in records {
            match *record {
                RewardRecord::Fact(fact) => {
                    let s = index(fact.source);
                    self.synergy.facts[s] += 1;
                    self.synergy.points[s] += u32::from(fact.awarded_points);
                    if let Some(helper_source) = fact.helper_source {
                        self.synergy.points[index(helper_source)] += u32::from(fact.helper_points);
                        // REW-Q10: a companion finisher whose helper (its setup hit) was driven by
                        // the human. Not the reverse (a human finisher on a companion's setup).
                        if fact.source == SourceAuthority::Companion
                            && helper_source == SourceAuthority::Human
                        {
                            self.synergy.companion_finish_with_human_helper += 1;
                        }
                    }
                    if fact.category != crate::rewards::StyleCategory::PlainDefeat
                        && fact.awarded_points > 0
                        && fact.source == SourceAuthority::Companion
                    {
                        self.synergy.companion_scoring_facts += 1;
                    }
                    trigger = Some(fact.target);
                }
                RewardRecord::Eligible(e) => {
                    if self.driver_refuses(e.hero, sources) {
                        self.synergy.driver_refused += 1;
                        continue;
                    }
                    self.synergy.grants[index(sources.get(e.hero))] += 1;
                    if self.eval.human_points(e.hero) == 0 {
                        self.synergy.ai_only_grants += 1;
                    }
                    if let Some(target) = trigger {
                        let n = self.grants_by_target.entry((e.scope, target)).or_insert(0);
                        *n += 1;
                        self.synergy.max_grants_per_target =
                            self.synergy.max_grants_per_target.max(*n);
                    }
                }
                _ => {}
            }
        }
    }

    /// Count what became of a tracked kick launch.
    fn count_launch_outcome(&mut self, input: &RewardInput) {
        let launch = match *input {
            RewardInput::WallSlam { launch, .. } | RewardInput::BodyContact { launch, .. } => {
                launch
            }
            _ => return,
        };
        let Some(info) = self.launches.get(&launch) else {
            return;
        };
        let stats = if info.buffed {
            &mut self.buffed
        } else {
            &mut self.plain
        };
        match input {
            RewardInput::WallSlam { .. } => stats.wall_slams += 1,
            _ => stats.body_contacts += 1,
        }
    }

    /// Advance the buff windows to `tick` (once per scene tick).
    pub fn expire(&mut self, tick: u64) {
        self.momentum.expire(tick);
    }

    /// The boost Carl's landing `move_id` gets at `tick`, if any. `cf02` says
    /// the run has `cf02_rules` (the follow and air kicks exist).
    pub fn kick_boost(&self, move_id: MoveId, cf02: bool, tick: u64) -> Option<KickBoost> {
        self.momentum.kick_boost(move_id, cf02, tick)
    }

    /// Whether `move_id` is a kick the momentum may buff in this run.
    pub fn kick_eligible(&self, move_id: MoveId, cf02: bool) -> bool {
        self.momentum.tuning().kick_eligible(move_id, cf02)
    }

    /// Carl's kick instance `instance` launched a living goblin; `buffed` says
    /// whether the boost was applied (and one charge is spent).
    pub fn note_kick_launch(&mut self, instance: u32, buffed: bool, tick: u64) {
        if self.launches.len() >= LAUNCH_TRACK_CAP {
            self.launches.pop_first();
        }
        self.launches.insert(instance, Launch { buffed });
        if buffed {
            self.buffed.launches += 1;
            self.momentum.spend_kick(tick);
        } else {
            self.plain.launches += 1;
        }
    }

    /// The boost Donut's pounce gets at `tick`, if any.
    pub fn hold_boost(&self, tick: u64) -> Option<HoldBoost> {
        self.momentum.hold_boost(tick)
    }

    /// Donut's buffed pounce grew a hold by `added` ticks.
    pub fn note_hold_extended(&mut self, tick: u64, added: u8) {
        self.momentum.spend_hold(tick, added);
    }

    /// QA probe (REW-09A) and tests: grant `hero` the momentum buff at `tick`
    /// without a chain, to measure what the buff does by itself. The game never
    /// calls it; a probe run is labelled as one in the report.
    #[doc(hidden)]
    pub fn probe_grant(&mut self, hero: crate::party::HeroId, tick: u64) {
        self.momentum.grant(hero, tick);
    }

    /// REW-03: the whole typed state at `tick`: the floor's stage receipts and
    /// modifiers and the live momentum (relative times).
    pub fn snapshot(&self, tick: u64) -> RewardSnapshot {
        let mut snap = self.floor.clone();
        snap.momentum = self.momentum.snapshot(tick);
        snap
    }

    /// REW-03: the floor-scoped state with an idle momentum: what a stage clear
    /// hands the next room (momentum is dropped at a stage clear). It needs no
    /// tick.
    pub fn floor_ledger(&self) -> RewardSnapshot {
        self.floor.clone()
    }

    /// REW-03: replace the state with `snapshot`, taken relative to `tick`. It
    /// **replaces** (never appends), so restoring the same snapshot twice, or
    /// after a respawn, never duplicates a receipt or a modifier. A snapshot
    /// that fails [`RewardSnapshot::validate`] changes nothing.
    pub fn restore(&mut self, snapshot: &RewardSnapshot, tick: u64) -> Result<(), SnapshotError> {
        snapshot.validate()?;
        self.floor = snapshot.clone();
        self.floor.momentum = [Default::default(); 2];
        self.pending_patch = None;
        self.momentum.restore(&snapshot.momentum, tick);
        // EXT-3: the sponsor state the room starts from, and the supply the rest
        // room handed on to it (live for this room only).
        self.sp.entry = Some(snapshot.sponsor.clone());
        self.sp.supply = live_supply_of(&snapshot.sponsor);
        self.sp.targets.clear();
        self.sp.delivered = false;
        self.sp.notice = None;
        Ok(())
    }

    /// The floor modifiers in force with their live charges (REW-C).
    pub fn floor_modifiers(&self) -> &[ModifierSlot] {
        &self.floor.modifiers
    }

    /// The live charges of the card `id`, 0 when it is not active.
    pub fn card_charges(&self, id: &str) -> u8 {
        self.floor
            .modifiers
            .iter()
            .find(|slot| slot.id.as_str() == id)
            .map_or(0, |slot| slot.charges)
    }

    fn spend_card(&mut self, id: &str) {
        if let Some(slot) = self
            .floor
            .modifiers
            .iter_mut()
            .find(|slot| slot.id.as_str() == id)
        {
            slot.charges = slot.charges.saturating_sub(1);
        }
    }

    /// The per-run counters of the card effects.
    pub const fn card_stats(&self) -> CardStats {
        self.cards
    }

    /// RF-01: the knobs while the card is active with a charge left.
    pub fn wall_dancer_ready(&self) -> Option<WallDancerTuning> {
        (self.card_charges(RF_WALL_DANCER) > 0).then(|| cards::catalogue().wall_dancer)
    }

    /// RF-01: a goblin was kept down; one charge is spent.
    pub fn note_wall_dancer(&mut self) {
        self.spend_card(RF_WALL_DANCER);
        self.cards.wall_dancer += 1;
    }

    /// RF-03: the knobs while the card is active with a charge left.
    pub fn feline_ready(&self) -> Option<FelineTuning> {
        (self.card_charges(RF_FELINE_FOLLOW_UP) > 0).then(|| cards::catalogue().feline_follow_up)
    }

    /// RF-03: a pounce hold grew; one charge is spent.
    pub fn note_feline(&mut self) {
        self.spend_card(RF_FELINE_FOLLOW_UP);
        self.cards.feline += 1;
    }

    /// RF-05: a hero was hurt. A **human-sourced** hero that the hit left on at
    /// most `at_or_below_hp` points (and above 0: a defeat is never undone) with
    /// the card active and a charge left is queued for the patch the scene
    /// adapter applies at the start of the next tick.
    fn note_hero_hurt(&mut self, hero: HeroId, health_left: u8, source: SourceAuthority) {
        if source != SourceAuthority::Human
            || self.pending_patch.is_some()
            || self.card_charges(RF_LAST_SECOND_PATCH) == 0
        {
            return;
        }
        let patch = cards::catalogue().last_second_patch;
        if health_left > 0 && health_left <= patch.at_or_below_hp {
            self.pending_patch = Some(hero);
        }
    }

    /// RF-05: the hero queued for a patch, if any (read once by the adapter).
    pub fn take_pending_patch(&mut self) -> Option<HeroId> {
        self.pending_patch.take()
    }

    /// RF-05: the adapter healed `healed` points; the stage charge is spent.
    pub fn note_patch(&mut self, healed: u8) {
        self.spend_card(RF_LAST_SECOND_PATCH);
        self.cards.patch += u32::from(healed);
    }

    /// Activate a floor modifier (REW-C's card choice), refused as a duplicate
    /// or at the two-modifier cap.
    pub fn add_floor_modifier(&mut self, id: FloorModifierId) -> Result<(), SnapshotError> {
        self.floor.add_floor_modifier(id)
    }

    // ---- EXT-3: the sponsors ----------------------------------------------

    /// EXT-3: tell the runtime which room it runs in and whether the broadcast is
    /// live there (the story gate: after the corral). Call it after
    /// [`Self::restore`]. Without it the sponsors count and deliver nothing.
    pub fn enter_room(&mut self, room: &str, broadcast_live: bool) {
        self.sp.room = Some(room.to_owned());
        self.sp.live = broadcast_live;
    }

    /// The broadcast is live in this room (the sponsors' story gate).
    pub fn broadcast_live(&self) -> bool {
        self.sp.live
    }

    /// The sponsor state of the floor so far.
    pub fn sponsor_state(&self) -> &SponsorState {
        &self.floor.sponsor
    }

    pub const fn sponsor_stats(&self) -> SponsorStats {
        self.sp.stats
    }

    /// EXT-3 (REW-06): an authored feat. A defeat the story data names
    /// (`pile_boss_f01_defeated`, `brute_boss_f01_defeated`) counts the feat
    /// weight for the credited hero, once per floor, when a human drove it and the
    /// broadcast is live.
    fn observe_feat(&mut self, event: &CombatEvent, sources: HeroSources) {
        use crate::story_unlock::EventMatch;
        let CombatEvent::EnemyDefeated {
            target,
            cause,
            instigator,
            ..
        } = *event
        else {
            return;
        };
        if !self.sp.live {
            return;
        }
        let Some(hero) = crate::rewards::events::credited_hero(cause, instigator) else {
            return;
        };
        let t = &sponsor::tuning().notoriety;
        let story = crate::story_unlock::StoryTable::active();
        for (k, feat) in t.feats.iter().enumerate() {
            let hit = story.events.iter().any(|row| {
                row.id == feat.id
                    && match row.matcher {
                        EventMatch::EnemyDefeatedBoss => target == crate::boss::BOSS_ENEMY_ID,
                        EventMatch::EnemyDefeated { target: want } => target == want,
                    }
            });
            if hit
                && self.floor.sponsor.notoriety.count_feat(
                    k,
                    hero,
                    sources.get(hero),
                    self.sp.live,
                    t,
                )
            {
                self.sp.stats.counted_feats += 1;
            }
        }
    }

    /// EXT-3 (REW-07): whether the delivery moment of this attempt has come: an
    /// opportunity room, the broadcast live, the delay passed, a receipt waiting
    /// and nothing delivered yet. The adapter reads the heroes' story only when
    /// it is.
    pub fn sponsor_due(&self, tick: u64) -> bool {
        let t = sponsor::tuning();
        !self.sp.delivered
            && self.sp.live
            && tick >= u64::from(t.delivery.delay_ticks)
            && self.sp.room.as_deref().is_some_and(|r| t.is_opportunity(r))
            && self.floor.sponsor.pending().next().is_some()
    }

    /// EXT-3 (REW-07): the delivery moment. In an authored opportunity room, once
    /// the delay after the room's entry has passed, the earliest pending receipt
    /// (if the cooldown and the floor cap allow) gets its one result: a supply
    /// for the next combat room, a boon the exit panel offers, or a capability.
    /// The story gate is never bypassed (a dark broadcast delivers nothing). It
    /// runs at most once per attempt.
    pub fn sponsor_tick(&mut self, tick: u64, held: &[(u8, String)]) -> Option<Delivery> {
        if !self.sponsor_due(tick) {
            return None;
        }
        let room = self.sp.room.clone()?;
        self.sp.delivered = true;
        let delivery = self.floor.plan_delivery(&room, held)?;
        self.floor.apply_delivery(&room, &delivery);
        self.sp.stats.deliveries += 1;
        let result = match &delivery.result {
            DeliveryResult::Supply { row } => row.clone(),
            DeliveryResult::BoonOffer { card } => cards::catalogue()
                .card(card.as_str())
                .map_or_else(|| card.as_str().to_owned(), |c| c.name.clone()),
            DeliveryResult::StoryCapability { row } => row.clone(),
        };
        self.sp.notice = Some(SponsorNotice {
            sponsor: delivery.sponsor.clone(),
            result,
            tick,
        });
        Some(delivery)
    }

    /// The notice the last delivery raised (presentation reads it once per room).
    pub fn sponsor_notice(&self) -> Option<&SponsorNotice> {
        self.sp.notice.as_ref()
    }

    /// EXT-3 `sup_patch`: the hero's first damaging hit of this room (while the
    /// supply is live and unspent) deals 0 damage but keeps its hurt reaction
    /// and knockback. Returns whether this hit is absorbed; one use.
    pub fn supply_absorbs_hit(&mut self, hero: HeroId) -> bool {
        self.take_supply("sup_patch", hero)
    }

    /// EXT-3 `sup_quick_fuse`: Carl's first thrown-charge recharge of this room
    /// takes the shortened recharge. Returns it (one use).
    pub fn supply_quick_fuse(&mut self) -> Option<u16> {
        self.take_supply("sup_quick_fuse", HeroId::Carl)
            .then(|| sponsor::tuning().quick_fuse_recharge_ticks)
    }

    /// EXT-3 `sup_spark`: whether Donut's first Magic Missile of this room is
    /// free (live, unspent). Reading it spends nothing.
    pub fn supply_spark_ready(&self) -> bool {
        self.supply_ready("sup_spark", HeroId::Donut)
    }

    /// EXT-3 `sup_spark`: Donut's free missile was cast (one use).
    pub fn supply_spark_cast(&mut self) -> bool {
        self.take_supply("sup_spark", HeroId::Donut)
    }

    fn supply_ready(&self, row: &str, hero: HeroId) -> bool {
        self.sp
            .supply
            .as_ref()
            .is_some_and(|s| s.row == row && s.hero == hero && !s.spent)
    }

    fn take_supply(&mut self, row: &str, hero: HeroId) -> bool {
        if !self.supply_ready(row, hero) {
            return false;
        }
        if let Some(live) = self.sp.supply.as_mut() {
            live.spent = true;
        }
        self.sp.stats.supplies_used += 1;
        true
    }

    /// The supply live in this room, if any.
    pub fn live_supply(&self) -> Option<&LiveSupply> {
        self.sp.supply.as_ref()
    }

    /// EXT-3: the sponsors' state, printed next to `REWARD_STATE` **only when
    /// there is some** (`REWARD_SPONSOR v1 rules=1 carl=P/C/X dnt=P/C/X feats=..
    /// receipts=.. grants=.. pending=.. live_supply=..`): `P` points, `C`
    /// categories, `X` the crossed milestones mask.
    pub fn sponsor_line(&self) -> Option<String> {
        let sp = &self.floor.sponsor;
        if sp.is_fresh() && self.sp.supply.is_none() {
            return None;
        }
        let n = &sp.notoriety;
        let hero = |h: usize| {
            format!(
                "{}/{}/{}",
                n.heroes[h].points,
                n.heroes[h].category_count(),
                n.heroes[h].crossed
            )
        };
        let supply = self.sp.supply.as_ref().map_or_else(
            || "none".to_owned(),
            |s| format!("{}:{}", s.row, if s.spent { "spent" } else { "live" }),
        );
        Some(format!(
            "REWARD_SPONSOR v1 rules={} carl={} donut={} feats={} receipts={} grants={} pending={} live_supply={}",
            sponsor::SPONSOR_RULES_VERSION,
            hero(0),
            hero(1),
            n.feats,
            sp.receipts.len(),
            sp.grants.len(),
            sp.pending().count(),
            supply
        ))
    }

    /// A full-state FNV-1a digest: the evaluator's and the momentum's. The
    /// counters are diagnostics and are not part of it. The floor modifiers join
    /// it **only when one is active** (REW-03), so a run without one keeps the
    /// digest it always had; the stage receipts never do (a run-layer fact).
    pub fn digest(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        let mut mix = |value: u64| {
            for byte in value.to_le_bytes() {
                h ^= u64::from(byte);
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        for value in [
            u64::from(REWARD_STATE_VERSION),
            self.eval.digest(),
            self.momentum.digest(),
        ] {
            mix(value);
        }
        if !self.floor.modifiers.is_empty() {
            mix(0x5245_5746_4c4d_0002); // "REWFLM", format 2 (id and charges)
            for slot in &self.floor.modifiers {
                mix(crate::donut_mana::content_hash(slot.id.as_str()));
                mix(u64::from(slot.charges));
            }
        }
        if let Some(hero) = self.pending_patch {
            mix(0x5245_5750_4154_0001); // "REWPAT"
            mix(hero.index() as u64);
        }
        // EXT-3: the sponsor state joins the digest only when there is any (a run
        // without a counted fact keeps the digest it always had).
        let sponsor = &self.floor.sponsor;
        if !sponsor.is_fresh() {
            mix(0x5245_5753_504e_0001); // "REWSPN", format 1
            sponsor.notoriety.mix_into(&mut mix);
            mix(sponsor.receipts.len() as u64);
            for r in &sponsor.receipts {
                mix(r.id.0);
                mix(r.tick);
            }
            mix(sponsor.grants.len() as u64);
            for g in &sponsor.grants {
                mix(g.receipt.0);
            }
            mix(u64::from(sponsor.supply.is_some()));
            mix(u64::from(sponsor.boon.is_some()));
        }
        if let Some(live) = &self.sp.supply {
            mix(0x5245_5753_5550_0001); // "REWSUP"
            mix(live.hero.index() as u64);
            mix(crate::donut_mana::content_hash(&live.row));
            mix(u64::from(live.spent));
        }
        h
    }

    /// REW-04: the active floor modifiers and what they did, printed next to
    /// `REWARD_STATE` **only while a card is active** (`REWARD_CARDS v1
    /// rules=1 active=RF-01:1,RF-05:0 wall_dancer=.. feline=.. patch=..`).
    pub fn cards_line(&self) -> Option<String> {
        if self.floor.modifiers.is_empty() {
            return None;
        }
        let active: Vec<String> = self
            .floor
            .modifiers
            .iter()
            .map(|slot| format!("{}:{}", slot.id.as_str(), slot.charges))
            .collect();
        Some(format!(
            "REWARD_CARDS v1 rules={} active={} wall_dancer={} feline={} patch={}",
            cards::CARD_RULES_VERSION,
            active.join(","),
            self.cards.wall_dancer,
            self.cards.feline,
            self.cards.patch
        ))
    }

    /// The versioned run line, printed next to `COMBAT_STATE` while rewards are
    /// on: `REWARD_STATE v1 rules=2 momentum_rules=1 tuning=<hash> rewards=on
    /// facts=.. eligible=.. grants=.. kicks=.. holds=.. style=<hex> digest=<hex>`.
    /// A run with rewards off prints none (identity).
    pub fn state_line(&self) -> String {
        let m = self.momentum.stats();
        format!(
            "REWARD_STATE v{} rules={} momentum_rules={} tuning={:016x} rewards=on facts={} eligible={} grants={} kicks={} holds={} style={:016x} digest={:016x}",
            REWARD_STATE_VERSION,
            REWARD_RULES_VERSION,
            momentum::MOMENTUM_RULES_VERSION,
            TUNING_HASH,
            self.stats.facts,
            self.stats.eligible,
            m.grants,
            m.kicks_spent,
            m.holds_spent,
            self.eval.digest(),
            self.digest()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::{DefeatCause, ForceTier};
    use crate::party::HeroId;

    const BOTH: HeroSources = HeroSources::BOTH_HUMAN;

    fn hit(tick: u64, mv: MoveId, target: u32) -> CombatEvent {
        CombatEvent::Hit {
            tick,
            move_id: mv,
            instance: 1,
            target,
            damage: 1,
            health_left: 2,
            hit_stop: 0,
        }
    }

    fn slam(tick: u64, launch: u32, goblin: u32) -> CombatEvent {
        CombatEvent::WallSlam {
            tick,
            launch,
            goblin,
            instigator: Some(0),
        }
    }

    fn contact(tick: u64, launch: u32, source: u32, target: u32) -> CombatEvent {
        CombatEvent::BodyContact {
            tick,
            launch,
            source,
            target,
            instigator: Some(0),
        }
    }

    fn defeat(tick: u64, target: u32) -> CombatEvent {
        CombatEvent::EnemyDefeated {
            tick,
            target,
            cause: DefeatCause::Melee,
            force: ForceTier::Routine,
            instigator: Some(0),
        }
    }

    /// A chain that crosses the threshold for Carl at about tick `t0 + 40`: a
    /// jab then a kick on one goblin (chained impact), a wall slam and a body
    /// contact.
    fn carl_chain(rt: &mut RewardsRuntime, t0: u64) {
        rt.observe(&hit(t0, MoveId::Jab, 1), BOTH);
        rt.observe(&hit(t0 + 10, MoveId::PushKick, 1), BOTH);
        rt.observe(&slam(t0 + 20, 7, 1), BOTH);
        rt.observe(&contact(t0 + 30, 7, 1, 2), BOTH);
        rt.observe(&slam(t0 + 40, 8, 3), BOTH);
        rt.observe(&contact(t0 + 50, 8, 3, 4), BOTH);
    }

    #[test]
    fn a_routine_kill_grants_no_momentum() {
        let mut rt = RewardsRuntime::new();
        for (i, t) in [10_u64, 400, 800].into_iter().enumerate() {
            rt.observe(&hit(t, MoveId::Jab, i as u32), BOTH);
            rt.observe(&defeat(t + 1, i as u32), BOTH);
        }
        assert_eq!(rt.style_stats().eligible, 0);
        assert!(!rt.momentum().live(HeroId::Carl, 900));
        assert_eq!(rt.momentum_stats().grants, 0);
    }

    #[test]
    fn a_real_chain_grants_one_buff_per_hero_per_scope() {
        let mut rt = RewardsRuntime::new();
        carl_chain(&mut rt, 100);
        assert_eq!(rt.style_stats().eligible, 1, "{:?}", rt.style_stats());
        assert!(rt.momentum().live(HeroId::Carl, 160));
        assert_eq!(rt.momentum().charges(HeroId::Carl, 160), 2);
        // The same hero's next chain in the same scope pays nothing more (the
        // per-encounter cap), however good it is.
        carl_chain(&mut rt, 300);
        assert_eq!(rt.momentum_stats().grants, 1);
        assert_eq!(rt.style_stats().duplicate_payouts, 0);
    }

    #[test]
    fn the_buff_is_not_the_other_heros_and_not_a_pads() {
        let mut rt = RewardsRuntime::new();
        carl_chain(&mut rt, 100);
        assert!(rt.momentum().live(HeroId::Carl, 200));
        assert!(!rt.momentum().live(HeroId::Donut, 200));
        // Whoever drives Carl, the buff stays Carl's: the same stream with Carl
        // driven by the companion earns (almost) the same, and a hero switch
        // later does not move it.
        let other = HeroSources::new(
            crate::rewards::events::SourceAuthority::Companion,
            crate::rewards::events::SourceAuthority::Human,
        );
        assert!(rt.hold_boost(200).is_none());
        let mut second = RewardsRuntime::new();
        second.observe(&hit(100, MoveId::Jab, 1), other);
        assert_eq!(second.style_stats().eligible, 0);
    }

    #[test]
    fn an_ai_only_chain_pays_nothing_but_a_mixed_chain_does() {
        let ai = HeroSources::new(
            crate::rewards::events::SourceAuthority::Companion,
            crate::rewards::events::SourceAuthority::Human,
        );
        let mut rt = RewardsRuntime::new();
        let mut t = 100;
        // A companion Carl alone: lots of style, no human points.
        for _ in 0..2 {
            rt.observe(&hit(t, MoveId::Jab, 1), ai);
            rt.observe(&hit(t + 10, MoveId::PushKick, 1), ai);
            rt.observe(&slam(t + 20, 7, 1), ai);
            rt.observe(&contact(t + 30, 7, 1, 2), ai);
            rt.observe(&slam(t + 40, 8, 3), ai);
            rt.observe(&contact(t + 50, 8, 3, 4), ai);
            t += 600;
        }
        assert_eq!(rt.momentum_stats().grants, 0);
        assert_eq!(rt.style_stats().eligible, 0);
        // The human opens the chain, the companion finishes it: the evaluator makes Carl
        // eligible (his own human points are in the chain), but he is companion-driven at the
        // moment the chain completes, so EXT-AD-DRIVER grants nothing and counts the refusal.
        let mut mixed = RewardsRuntime::new();
        mixed.observe(&hit(100, MoveId::Jab, 1), BOTH);
        mixed.observe(&hit(110, MoveId::PushKick, 1), BOTH);
        mixed.observe(&slam(120, 7, 1), BOTH);
        mixed.observe(&contact(130, 7, 1, 2), BOTH);
        // The companion's terrain finish counts at its weight (half).
        let finish = CombatEvent::EnemyDefeated {
            tick: 140,
            target: 3,
            cause: DefeatCause::ShoreBlock { player: 0 },
            force: ForceTier::Catastrophic,
            instigator: None,
        };
        mixed.observe(&finish, ai);
        assert_eq!(mixed.style_stats().eligible, 1, "the chain completed");
        assert_eq!(mixed.momentum_stats().grants, 0);
        assert!(!mixed.momentum().live(HeroId::Carl, 160));
        assert_eq!(mixed.synergy_stats().driver_refused, 1);
        assert_eq!(mixed.synergy_stats().grants, [0, 0]);
        // The same chain completed while the human drives Carl is paid, once.
        let mut human = RewardsRuntime::new();
        human.observe(&hit(100, MoveId::Jab, 1), BOTH);
        human.observe(&hit(110, MoveId::PushKick, 1), BOTH);
        human.observe(&slam(120, 7, 1), BOTH);
        human.observe(&contact(130, 7, 1, 2), BOTH);
        human.observe(&finish, BOTH);
        assert_eq!(human.momentum_stats().grants, 1);
        assert!(human.momentum().live(HeroId::Carl, 160));
        assert_eq!(human.synergy_stats().driver_refused, 0);
    }

    #[test]
    fn a_room_relaunch_is_a_scope_boundary() {
        // The earlier room ends at a high tick with a live chain, a spent
        // cooldown and a defeated target; the next room is a new process whose
        // ticks start again at 1.
        let mut rt = RewardsRuntime::new();
        carl_chain(&mut rt, 1700);
        assert!(rt.momentum().live(HeroId::Carl, 1760));
        rt.observe(&hit(1760, MoveId::Jab, 5), BOTH);
        rt.observe(&defeat(1761, 5), BOTH);
        let before = rt.evaluator().attempt();
        rt.room_relaunch(0, BOTH);
        assert_eq!(rt.evaluator().attempt(), before + 1);
        // No stale buff, chain, cooldown or defeated set leaks.
        assert!(!rt.momentum().live(HeroId::Carl, 1));
        assert_eq!(rt.evaluator().weighted_points(HeroId::Carl), 0);
        assert!(!rt.evaluator().is_granted(HeroId::Carl));
        // The leak this guards: with the stale `chain_last` of 1760 a new
        // room's tick 10 would not end the chain (10 - 1760 saturates to 0)
        // and the old points would add to the new room's. After the boundary a
        // fresh chain scores alone, and the old cooldown (tick 1750) does not
        // suppress a new eligibility at tick 60.
        carl_chain(&mut rt, 1);
        assert_eq!(
            rt.style_stats().eligible,
            2,
            "the new room's chain pays on its own: {:?}",
            rt.style_stats()
        );
        assert_eq!(rt.style_stats().suppressed_cooldown, 0);
        // The same target id of the old room (5) is scoreable again.
        rt.observe(&hit(100, MoveId::Jab, 5), BOTH);
        rt.observe(&defeat(101, 5), BOTH);
        assert_eq!(rt.style_stats().duplicate_payouts, 0);
    }

    #[test]
    fn without_the_boundary_the_stale_chain_does_leak() {
        // The control of the test above: the bare evaluator, with no boundary
        // between two rooms, lets the stale chain of tick 1710 survive a new
        // room's tick 10 (10 - 1710 saturates to 0, so the window never ends).
        let mut leaky = SpectacleEvaluator::with_active_tuning();
        leaky.observe(&hit(1700, MoveId::Jab, 1), BOTH);
        leaky.observe(&hit(1710, MoveId::PushKick, 1), BOTH);
        let before = leaky.weighted_points(HeroId::Carl);
        assert!(before > 0);
        leaky.observe(&hit(10, MoveId::Jab, 9), BOTH);
        assert_eq!(leaky.weighted_points(HeroId::Carl), before);
        // With the boundary the chain is gone.
        leaky.observe_input(RewardInput::RoomRelaunch { tick: 0 }, BOTH);
        assert_eq!(leaky.weighted_points(HeroId::Carl), 0);
    }

    #[test]
    fn the_other_boundaries_restart_respawn_and_boss_engaged_clear_a_retry() {
        for boundary in [
            CombatEvent::Restart { tick: 9, deaths: 1 },
            CombatEvent::Respawn {
                tick: 9,
                checkpoint: 1,
            },
        ] {
            let mut rt = RewardsRuntime::new();
            carl_chain(&mut rt, 100);
            assert!(rt.momentum().live(HeroId::Carl, 160));
            rt.observe(&boundary, BOTH);
            assert!(
                !rt.momentum().live(HeroId::Carl, 161),
                "{boundary:?} clears the buff"
            );
            // The retry pays once again, not twice.
            carl_chain(&mut rt, 300);
            assert_eq!(rt.style_stats().duplicate_payouts, 0, "{boundary:?}");
        }
        let mut rt = RewardsRuntime::new();
        carl_chain(&mut rt, 100);
        let scopes = rt.style_stats().scopes;
        assert!(rt.momentum().live(HeroId::Carl, 160));
        rt.observe(&CombatEvent::BossEngaged { tick: 200 }, BOTH);
        assert_eq!(rt.style_stats().scopes, scopes + 1);
        assert!(
            !rt.momentum().live(HeroId::Carl, 201),
            "REW-AD-BOSS: the boss gate ends the buff"
        );
    }

    #[test]
    fn buffed_and_plain_kick_launches_are_counted_apart() {
        let mut rt = RewardsRuntime::new();
        rt.note_kick_launch(7, false, 5);
        rt.observe(&slam(9, 7, 1), BOTH);
        assert_eq!(rt.plain_launches().launches, 1);
        assert_eq!(rt.plain_launches().wall_slams, 1);
        assert_eq!(rt.buffed_launches().launches, 0);
        carl_chain(&mut rt, 100);
        rt.note_kick_launch(20, true, 200);
        rt.observe(&contact(210, 20, 1, 2), BOTH);
        rt.observe(&slam(215, 20, 2), BOTH);
        assert_eq!(rt.buffed_launches().launches, 1);
        assert_eq!(rt.buffed_launches().body_contacts, 1);
        assert_eq!(rt.buffed_launches().wall_slams, 1);
        assert_eq!(rt.momentum_stats().kicks_spent, 1);
    }

    #[test]
    fn the_state_line_is_versioned_and_reproducible() {
        let run = || {
            let mut rt = RewardsRuntime::new();
            carl_chain(&mut rt, 100);
            rt.state_line()
        };
        let a = run();
        assert_eq!(a, run());
        assert!(
            a.starts_with("REWARD_STATE v1 rules=2 momentum_rules=1 tuning="),
            "{a}"
        );
        assert!(a.contains(" rewards=on "), "{a}");
        // It is a different line (and digest) from the style line and from a
        // run that saw nothing.
        let empty = RewardsRuntime::new().state_line();
        assert_ne!(a, empty);
    }

    // ---- REW-03: snapshot, restore and the lifetimes --------------------------

    use crate::rewards::snapshot::RewardSnapshot;
    use crate::rewards::stage::{FLOOR_F01, FloorModifierId};

    fn rf(id: &str) -> FloorModifierId {
        FloorModifierId::new(id).unwrap()
    }

    /// The reward state a room starts from after two stages and one modifier.
    fn carried() -> RewardSnapshot {
        let mut snap = RewardSnapshot::fresh(FLOOR_F01)
            .at_stage_clear("act1_chase")
            .unwrap()
            .1
            .at_stage_clear("act1_shore")
            .unwrap()
            .1;
        snap.add_floor_modifier(rf("RF-01")).unwrap();
        snap
    }

    #[test]
    fn a_fresh_runtime_holds_nothing_and_its_digest_is_the_legacy_one() {
        let rt = RewardsRuntime::new();
        assert_eq!(rt.floor_ledger(), RewardSnapshot::fresh(FLOOR_F01));
        assert!(rt.floor_modifiers().is_empty());
        // Carrying receipts into a room moves no hash: the receipts are a
        // run-layer fact and the modifier list is empty.
        let mut restored = RewardsRuntime::new();
        let mut no_modifier = carried();
        no_modifier.modifiers.clear();
        restored.restore(&no_modifier, 0).unwrap();
        assert_eq!(restored.digest(), rt.digest());
        assert_eq!(restored.state_line(), rt.state_line());
        // An active modifier is the typed slot REW-C will use, and it does join
        // the digest.
        restored.add_floor_modifier(rf("RF-01")).unwrap();
        assert_ne!(restored.digest(), rt.digest());
    }

    #[test]
    fn snapshot_and_restore_round_trip_the_whole_state_at_any_tick() {
        let mut rt = RewardsRuntime::new();
        rt.restore(&carried(), 0).unwrap();
        carl_chain(&mut rt, 100);
        assert!(rt.momentum().live(HeroId::Carl, 160));
        let snap = rt.snapshot(160);
        assert_eq!(snap.stages.len(), 2);
        assert_eq!(snap.modifiers, vec![ModifierSlot::fresh(rf("RF-01"))]);
        assert_eq!(snap.momentum[0].charges, 2);
        assert_eq!(snap.momentum[0].ticks_left, 470);
        assert!(snap.momentum[1].charges == 0);
        snap.validate().unwrap();
        // Restored at another tick (another attempt, another clock), the same
        // window is left.
        let mut other = RewardsRuntime::new();
        other.restore(&snap, 5).unwrap();
        assert_eq!(other.momentum().charges(HeroId::Carl, 5), 2);
        assert_eq!(other.momentum().ticks_left(HeroId::Carl, 5), 470);
        assert!(!other.momentum().live(HeroId::Carl, 5 + 470));
        assert_eq!(other.snapshot(5), snap);
        // Restore replaces: doing it twice is the same as once.
        other.restore(&snap, 5).unwrap();
        assert_eq!(other.snapshot(5), snap);
        assert_eq!(other.floor_ledger().stages.len(), 2);
    }

    #[test]
    fn a_respawn_or_restart_never_duplicates_a_receipt_or_a_modifier() {
        for boundary in [
            CombatEvent::Respawn {
                tick: 9,
                checkpoint: 1,
            },
            CombatEvent::Restart { tick: 9, deaths: 1 },
            CombatEvent::BossEngaged { tick: 9 },
        ] {
            let mut rt = RewardsRuntime::new();
            rt.restore(&carried(), 0).unwrap();
            carl_chain(&mut rt, 100);
            let before = rt.floor_ledger();
            rt.observe(&boundary, BOTH);
            // The death after a stage clear: the floor state is as it was, the
            // buff is gone, nothing was added.
            assert_eq!(rt.floor_ledger(), before, "{boundary:?}");
            assert!(!rt.momentum().live(HeroId::Carl, 161), "{boundary:?}");
            // Re-applying the same carry (a relaunch of the room) is idempotent.
            rt.restore(&carried(), 0).unwrap();
            assert_eq!(rt.floor_ledger(), carried(), "{boundary:?}");
            assert_eq!(rt.floor_ledger().stages.len(), 2);
            // A modifier cannot be granted twice.
            assert!(rt.add_floor_modifier(rf("RF-01")).is_err());
            assert_eq!(rt.floor_modifiers(), &[ModifierSlot::fresh(rf("RF-01"))]);
        }
    }

    #[test]
    fn a_bad_snapshot_changes_nothing() {
        let mut rt = RewardsRuntime::new();
        rt.restore(&carried(), 0).unwrap();
        let before = rt.snapshot(0);
        let mut forged = carried();
        forged.stages[1].receipt = crate::rewards::stage::ClearReceipt(1);
        assert!(rt.restore(&forged, 0).is_err());
        let mut buff = carried();
        buff.momentum[0].charges = 9;
        assert!(rt.restore(&buff, 0).is_err());
        assert_eq!(rt.snapshot(0), before);
    }

    #[test]
    fn a_mixed_swap_owner_keeps_each_buff_with_its_hero() {
        // Donut's buff, snapshotted and restored into a fresh runtime, is still
        // Donut's, whoever drives which hero afterwards.
        let mut rt = RewardsRuntime::new();
        rt.probe_grant(HeroId::Donut, 40);
        let snap = rt.snapshot(40);
        assert_eq!(snap.momentum[0].charges, 0);
        assert_eq!(snap.momentum[1].charges, 1);
        let mut other = RewardsRuntime::new();
        other.restore(&snap, 40).unwrap();
        let swapped = HeroSources::new(
            crate::rewards::events::SourceAuthority::Companion,
            crate::rewards::events::SourceAuthority::Human,
        );
        other.observe(&hit(41, MoveId::Jab, 1), swapped);
        assert!(other.hold_boost(41).is_some());
        assert!(other.momentum().charges(HeroId::Carl, 41) == 0);
        // Spending it once spends it for good: a second restore of the spent
        // state carries no charge, so a restore cannot pay twice.
        other.note_hold_extended(41, 6);
        let spent = other.snapshot(41);
        assert_eq!(spent.momentum[1].charges, 0);
        let mut third = RewardsRuntime::new();
        third.restore(&spent, 41).unwrap();
        assert!(third.hold_boost(41).is_none());
    }

    /// The lifetime table of `stage.rs` is what the runtime does: the carry a
    /// stage clear hands on and what a floor exit leaves are read back through
    /// `restore` and compared with `RewardItem::survives`.
    #[test]
    fn the_lifetime_table_is_the_runtimes_behaviour() {
        use crate::rewards::stage::{Boundary, RewardItem};
        let mut rt = RewardsRuntime::new();
        rt.restore(&carried(), 0).unwrap();
        carl_chain(&mut rt, 100);
        assert!(rt.momentum().live(HeroId::Carl, 160));
        // A stage clear: what the next room starts from.
        let (_, after_stage) = rt.floor_ledger().at_stage_clear("warren").unwrap();
        let mut next = RewardsRuntime::new();
        next.restore(&after_stage, 0).unwrap();
        assert_eq!(
            next.momentum().live(HeroId::Carl, 1),
            RewardItem::MomentumBuff.survives(Boundary::StageClear)
        );
        assert_eq!(
            !next.floor_modifiers().is_empty(),
            RewardItem::FloorModifier.survives(Boundary::StageClear)
        );
        assert_eq!(
            next.floor_ledger().stages.len() == 3,
            RewardItem::StageReceipt.survives(Boundary::StageClear)
        );
        // The floor exit: everything is removed.
        let (_, after_exit) = after_stage.at_floor_exit();
        let mut gone = RewardsRuntime::new();
        gone.restore(&after_exit, 0).unwrap();
        assert_eq!(
            !gone.floor_modifiers().is_empty(),
            RewardItem::FloorModifier.survives(Boundary::FloorExit)
        );
        assert_eq!(
            !gone.floor_ledger().stages.is_empty(),
            RewardItem::StageReceipt.survives(Boundary::FloorExit)
        );
        assert_eq!(gone.floor_ledger(), RewardSnapshot::fresh(FLOOR_F01));
        assert_eq!(gone.digest(), RewardsRuntime::new().digest());
    }

    fn hurt(tick: u64, hero: HeroId, health_left: u8) -> CombatEvent {
        CombatEvent::HeroHurt {
            tick,
            source: 0,
            health_left,
            hero,
        }
    }

    fn with_cards(ids: &[&str]) -> RewardsRuntime {
        let mut snap = RewardSnapshot::fresh(FLOOR_F01)
            .at_stage_clear("corral")
            .unwrap()
            .1;
        for id in ids {
            snap.add_floor_modifier(rf(id)).unwrap();
        }
        let mut rt = RewardsRuntime::new();
        rt.restore(&snap, 0).unwrap();
        rt
    }

    #[test]
    fn a_card_is_ready_only_while_active_with_a_charge_and_spends_once() {
        let mut rt = with_cards(&["RF-01", "RF-03"]);
        assert!(rt.wall_dancer_ready().is_some() && rt.feline_ready().is_some());
        rt.note_wall_dancer();
        assert!(rt.wall_dancer_ready().is_none(), "one use per encounter");
        assert_eq!(rt.card_charges("RF-01"), 0);
        assert!(rt.feline_ready().is_some());
        // The encounter boundary refills it (a restart, a respawn, the boss gate).
        rt.observe(&CombatEvent::Restart { tick: 9, deaths: 1 }, BOTH);
        assert!(rt.wall_dancer_ready().is_some());
        // A card that is not active is never ready.
        let none = with_cards(&[]);
        assert!(none.wall_dancer_ready().is_none() && none.feline_ready().is_none());
        assert_eq!(rt.card_stats().wall_dancer, 1);
    }

    #[test]
    fn the_last_second_patch_queues_only_a_human_hero_left_on_the_last_point() {
        let mut rt = with_cards(&["RF-05"]);
        // A hit that leaves 2 HP, a defeat and a companion-driven hero queue nothing.
        rt.observe(&hurt(10, HeroId::Carl, 2), BOTH);
        assert_eq!(rt.take_pending_patch(), None);
        rt.observe(&hurt(11, HeroId::Carl, 0), BOTH);
        assert_eq!(rt.take_pending_patch(), None, "a defeat is never undone");
        let companion = HeroSources::new(SourceAuthority::Human, SourceAuthority::Companion);
        rt.observe(&hurt(12, HeroId::Donut, 1), companion);
        assert_eq!(rt.take_pending_patch(), None, "the companion never gets it");
        // A human hero left on 1 HP is queued, once, in either seat.
        rt.observe(&hurt(13, HeroId::Donut, 1), BOTH);
        assert_eq!(rt.take_pending_patch(), Some(HeroId::Donut));
        rt.observe(&hurt(14, HeroId::Carl, 1), BOTH);
        rt.note_patch(1);
        assert_eq!(rt.card_charges("RF-05"), 0);
        assert_eq!(rt.card_stats().patch, 1);
        rt.take_pending_patch();
        // Spent for the stage: a later hit queues nothing, even after a restart.
        rt.observe(&hurt(20, HeroId::Carl, 1), BOTH);
        assert_eq!(rt.take_pending_patch(), None);
        rt.observe(
            &CombatEvent::Restart {
                tick: 30,
                deaths: 1,
            },
            BOTH,
        );
        rt.observe(&hurt(31, HeroId::Carl, 1), BOTH);
        assert_eq!(rt.take_pending_patch(), None, "a retry cannot pay twice");
        // Without the card nothing queues.
        let mut none = with_cards(&["RF-01"]);
        none.observe(&hurt(10, HeroId::Carl, 1), BOTH);
        assert_eq!(none.take_pending_patch(), None);
    }

    #[test]
    fn a_card_state_joins_the_digest_and_the_cards_line_only_while_one_is_active() {
        let plain = RewardsRuntime::new();
        assert!(plain.cards_line().is_none());
        let mut a = with_cards(&["RF-01"]);
        assert_ne!(a.digest(), plain.digest());
        let before = a.digest();
        a.note_wall_dancer();
        assert_ne!(a.digest(), before, "a spent charge is state");
        let line = a.cards_line().unwrap();
        assert!(line.starts_with("REWARD_CARDS v1 rules=1 active=RF-01:0 wall_dancer=1"));
        assert!(!line.contains('\n'));
        // The state line is the one rewards-on goldens know.
        assert_eq!(plain.state_line(), RewardsRuntime::new().state_line());
    }
    /// EXT-1B part 2 (`rwd_ai_assist_no_double_pay`): a companion's setup and a human's finish on one
    /// target pay the human hero once and the companion's hero never, and a replay of the same
    /// events pays nothing again; the report-only counters see the split by source.
    #[test]
    fn rwd_ai_assist_no_double_pay() {
        use crate::rewards::events::SourceAuthority;
        let ai_donut = HeroSources::new(SourceAuthority::Human, SourceAuthority::Companion);
        let mut rt = RewardsRuntime::new();
        // The companion Donut sets goblin 1 up, the human Carl finishes the chain on it.
        rt.observe(&hit(90, MoveId::Pounce, 1), ai_donut);
        carl_chain(&mut rt, 100);
        let syn = rt.synergy_stats();
        assert_eq!(
            rt.momentum_stats().grants,
            1,
            "{:?} {syn:?}",
            rt.style_stats()
        );
        assert_eq!(syn.grants, [1, 0], "one grant, for the human hero");
        assert_eq!(syn.ai_only_grants, 0, "the chain had human points");
        assert!(syn.max_grants_per_target <= 1, "{syn:?}");
        assert_eq!(rt.style_stats().duplicate_payouts, 0);
        assert!(rt.momentum().live(HeroId::Carl, 160));
        assert!(
            !rt.momentum().live(HeroId::Donut, 160),
            "no buff for the AI hero"
        );
        // The same events again are duplicates: no second fact, no second grant.
        let (facts, grants) = (rt.style_stats().facts, rt.momentum_stats().grants);
        carl_chain(&mut rt, 100);
        assert_eq!(rt.style_stats().facts, facts);
        assert_eq!(rt.momentum_stats().grants, grants);
        assert_eq!(rt.style_stats().duplicate_payouts, 0);
    }

    /// The tally by source: a companion-driven Carl scores facts and points but earns no grant, no
    /// AI-only grant and no notoriety point under the real EXT-Q24 counter (broadcast live).
    #[test]
    fn the_synergy_tally_splits_points_by_source_and_counts_no_ai_grant() {
        use crate::rewards::events::SourceAuthority;
        let ai_carl = HeroSources::new(SourceAuthority::Companion, SourceAuthority::Human);
        let mut rt = RewardsRuntime::new();
        rt.enter_room("test_room", true);
        carl_chain(&mut rt, 100);
        let human_only = rt.synergy_stats();
        assert_eq!(human_only.facts[1], 0);
        assert!(human_only.points[0] > 0 && human_only.points[1] == 0);
        assert!(human_only.notoriety_counted[0] > 0 && human_only.notoriety_counted[1] == 0);
        let mut companion = RewardsRuntime::new();
        companion.enter_room("test_room", true);
        for t in [100_u64, 800] {
            companion.observe(&hit(t, MoveId::Jab, 1), ai_carl);
            companion.observe(&hit(t + 10, MoveId::PushKick, 1), ai_carl);
            companion.observe(&slam(t + 20, 7, 1), ai_carl);
            companion.observe(&contact(t + 30, 7, 1, 2), ai_carl);
        }
        let syn = companion.synergy_stats();
        assert!(syn.facts[1] > 0 && syn.facts[0] == 0, "{syn:?}");
        assert!(syn.points[1] > 0 && syn.points[0] == 0, "{syn:?}");
        assert!(syn.companion_scoring_facts > 0);
        assert_eq!(
            syn.notoriety_counted,
            [0, 0],
            "a Companion source counts for nobody"
        );
        assert_eq!(syn.grants, [0, 0]);
        assert_eq!(syn.ai_only_grants, 0);
        assert_eq!(companion.momentum_stats().grants, 0);
        // The counters are not part of the digest: the same stream with the tally unread digests alike.
        let mut again = RewardsRuntime::new();
        carl_chain(&mut again, 100);
        assert_eq!(again.digest(), {
            let mut other = RewardsRuntime::new();
            carl_chain(&mut other, 100);
            other.digest()
        });
    }

    // ---- EXT-AD-DRIVER and the planted violations (EXT-1B follow-up) -------------------------
    //
    // Each gate counter of the AI-synergy report must be able to fire in the runtime, not only in
    // the report layer. The driver rule (a chain that completes while its hero is companion-driven
    // grants nothing) keeps `grants[1]` and `ai_only_grants` at 0, so these tests plant the
    // violation the rule normally prevents (`plant_no_driver_check`) and show the counter move;
    // the same stream with the rule on shows the refusal instead.

    fn terrain_finish(tick: u64, target: u32) -> CombatEvent {
        CombatEvent::EnemyDefeated {
            tick,
            target,
            cause: DefeatCause::ShoreBlock { player: 0 },
            force: ForceTier::Catastrophic,
            instigator: None,
        }
    }

    fn donut_contact(tick: u64, launch: u32, source: u32, target: u32) -> CombatEvent {
        CombatEvent::BodyContact {
            tick,
            launch,
            source,
            target,
            instigator: Some(1),
        }
    }

    /// A tuning like `bold` but with no human-points floor: the planted knob.
    fn no_floor_tuning() -> &'static crate::rewards::RewardsTuning {
        crate::rewards::profiles::tuning_with(&[
            ("scoring.min_human_points", 0.into()),
            ("scoring.threshold_points", 250.into()),
            ("scoring.per_target_cap_points", 240.into()),
        ])
        .expect("a valid tuning")
    }

    fn companion_only_chain(rt: &mut RewardsRuntime, sources: HeroSources) {
        rt.observe(&hit(100, MoveId::Jab, 1), sources);
        rt.observe(&hit(110, MoveId::PushKick, 1), sources);
        rt.observe(&slam(120, 7, 1), sources);
        rt.observe(&contact(130, 7, 1, 2), sources);
        rt.observe(&slam(140, 8, 3), sources);
        rt.observe(&contact(150, 8, 3, 4), sources);
        rt.observe(&terrain_finish(160, 5), sources);
    }

    /// Planted 1: a companion-only chain with `min_human_points` 0. The evaluator now makes the
    /// companion-driven hero eligible from companion points alone.
    #[test]
    fn a_planted_companion_only_chain_fires_the_ai_only_and_companion_hero_counters() {
        use crate::rewards::events::SourceAuthority::{Companion, Human};
        let ai_carl = HeroSources::new(Companion, Human);
        crate::rewards::profiles::with_tuning(no_floor_tuning(), || {
            let mut planted = RewardsRuntime::new();
            planted.plant_no_driver_check();
            companion_only_chain(&mut planted, ai_carl);
            let syn = planted.synergy_stats();
            assert_eq!(syn.ai_only_grants, 1, "{syn:?} {:?}", planted.style_stats());
            assert_eq!(
                syn.grants,
                [0, 1],
                "the grant went to the companion-driven hero"
            );
            assert_eq!(planted.momentum_stats().grants, 1);
            // The driver rule on (the shipped behaviour): the chain completes and grants nothing.
            let mut real = RewardsRuntime::new();
            companion_only_chain(&mut real, ai_carl);
            assert_eq!(
                real.style_stats().eligible,
                1,
                "the evaluator still sees a chain"
            );
            assert_eq!(real.synergy_stats().driver_refused, 1);
            assert_eq!(real.synergy_stats().ai_only_grants, 0);
            assert_eq!(real.synergy_stats().grants, [0, 0]);
            assert_eq!(real.momentum_stats().grants, 0);
            assert!(!real.momentum().live(HeroId::Carl, 170));
        });
    }

    fn mid_chain_swap(rt: &mut RewardsRuntime) {
        use crate::rewards::events::SourceAuthority::{Companion, Human};
        let ai_carl = HeroSources::new(Companion, Human);
        // The human opens Carl's chain ...
        rt.observe(&hit(100, MoveId::Jab, 1), BOTH);
        rt.observe(&hit(110, MoveId::PushKick, 1), BOTH);
        rt.observe(&slam(120, 7, 1), BOTH);
        assert_eq!(
            rt.style_stats().eligible,
            0,
            "not yet over the bold threshold"
        );
        // ... swaps to Donut, and Carl's terrain finish completes it as a companion.
        rt.observe(&terrain_finish(140, 3), ai_carl);
    }

    /// Planted 2: a mid-chain swap under `bold`. The chain was built by the human and completes
    /// while Carl is companion-driven.
    #[test]
    fn a_planted_mid_chain_swap_under_bold_fires_the_companion_hero_counter() {
        crate::rewards::profiles::with_profile("bold", || {
            let mut planted = RewardsRuntime::new();
            planted.plant_no_driver_check();
            mid_chain_swap(&mut planted);
            let syn = planted.synergy_stats();
            assert_eq!(syn.grants, [0, 1], "{syn:?}");
            assert_eq!(syn.ai_only_grants, 0, "the chain had human points");
            // The shipped behaviour: refused, counted, no buff.
            let mut real = RewardsRuntime::new();
            mid_chain_swap(&mut real);
            assert_eq!(real.style_stats().eligible, 1);
            assert_eq!(real.synergy_stats().driver_refused, 1);
            assert_eq!(real.synergy_stats().grants, [0, 0]);
            assert_eq!(real.momentum_stats().grants, 0);
            assert!(!real.momentum().live(HeroId::Carl, 150));
        })
        .unwrap();
    }

    /// Planted 3: two human heroes (2P) whose actor and helper both cross the threshold on one
    /// fact. The per-target counter reads 2 (a 2P pair is paid per hero by design; the AI grid's
    /// gate is at most 1 because one hero is always the companion).
    #[test]
    fn a_planted_actor_and_helper_crossing_on_one_fact_fires_the_team_grants_per_target_counter() {
        crate::rewards::profiles::with_profile("bold", || {
            let mut rt = RewardsRuntime::new();
            // Carl: a chained impact on goblin 1, a body contact and a plain defeat (190).
            rt.observe(&hit(100, MoveId::Jab, 1), BOTH);
            rt.observe(&hit(110, MoveId::PushKick, 1), BOTH);
            rt.observe(&contact(115, 7, 1, 2), BOTH);
            rt.observe(&hit(118, MoveId::Jab, 9), BOTH);
            rt.observe(&defeat(120, 9), BOTH);
            // Donut: a chained impact on goblin 5 and a body contact (170).
            rt.observe(&hit(125, MoveId::Swat, 5), BOTH);
            rt.observe(&hit(130, MoveId::Pounce, 5), BOTH);
            rt.observe(&donut_contact(135, 11, 5, 6), BOTH);
            assert_eq!(rt.style_stats().eligible, 0, "neither is over 250 yet");
            // One fact: Donut pounces on goblin 1, which Carl set up. Donut gets 140, Carl's helper
            // share is 70, and both cross.
            rt.observe(&hit(140, MoveId::Pounce, 1), BOTH);
            let syn = rt.synergy_stats();
            assert_eq!(syn.grants, [2, 0], "{syn:?} {:?}", rt.style_stats());
            assert_eq!(syn.max_grants_per_target, 2, "{syn:?}");
            assert_eq!(
                rt.style_stats().duplicate_payouts,
                0,
                "each hero is paid once"
            );
        })
        .unwrap();
    }

    // ---- the two counters a test cannot plant through the evaluator, and the REW-Q10 direction ----
    //
    // `duplicate_payouts` is planted through `apply_records` with a double eligibility the evaluator
    // itself would never produce. `notoriety_points_for_companion_source` **cannot be planted at the
    // runtime level**: the runtime increments it only when `Notoriety::count_fact` returns true, and
    // `count_fact` rejects a non-Human source before anything else, so a planted violation would
    // mean editing the rule under test. The guard test below feeds a Companion-source fact through
    // the whole runtime path and shows nothing counts, and the same fact with a Human source counts
    // (so the guard is not an artefact of a dark broadcast); the rule's own test is
    // `notoriety::tests::a_companion_fact_counts_for_nobody_not_even_the_human_helper`.

    fn eligibility(tick: u64, hero: HeroId) -> RewardRecord {
        use crate::rewards::events::{EventId, MomentumEligibility};
        RewardRecord::Eligible(MomentumEligibility {
            id: EventId {
                attempt: 1,
                tick,
                ordinal: 0,
            },
            scope: ScopeId {
                attempt: 1,
                segment: 0,
            },
            hero,
            points: 350,
            categories: 2,
        })
    }

    /// Planted: one hero made eligible twice in one scope. The evaluator's once-per-scope flag
    /// prevents it; the runtime's own paid-set counter must see it.
    #[test]
    fn a_planted_double_eligibility_fires_the_duplicate_payouts_counter() {
        let mut rt = RewardsRuntime::new();
        rt.apply_records(100, &[eligibility(100, HeroId::Carl)], BOTH);
        assert_eq!(
            rt.style_stats().duplicate_payouts,
            0,
            "the first payout is fine"
        );
        rt.apply_records(101, &[eligibility(101, HeroId::Carl)], BOTH);
        assert_eq!(
            rt.style_stats().duplicate_payouts,
            1,
            "{:?}",
            rt.style_stats()
        );
        // The other hero in the same scope is its own payout.
        rt.apply_records(102, &[eligibility(102, HeroId::Donut)], BOTH);
        assert_eq!(rt.style_stats().duplicate_payouts, 1);
    }

    fn scored_fact(source: crate::rewards::events::SourceAuthority) -> RewardRecord {
        use crate::rewards::events::{EventId, SpectacleFact};
        RewardRecord::Fact(SpectacleFact {
            id: EventId {
                attempt: 1,
                tick: 100,
                ordinal: 0,
            },
            scope: ScopeId {
                attempt: 1,
                segment: 0,
            },
            category: crate::rewards::StyleCategory::WallImpact,
            target: 5,
            actor: HeroId::Carl,
            helper: None,
            helper_source: None,
            source,
            base_points: 100,
            awarded_points: 100,
            helper_points: 0,
        })
    }

    /// The guard (see the section note): a Companion-source fact through the whole runtime path
    /// counts for nobody; the same fact with a Human source counts one point for the actor.
    #[test]
    fn a_companion_source_fact_through_the_runtime_counts_no_notoriety_and_a_human_one_does() {
        use crate::rewards::events::SourceAuthority::{Companion, Human};
        let mut rt = RewardsRuntime::new();
        rt.enter_room("test_room", true);
        rt.apply_records(100, &[scored_fact(Companion)], BOTH);
        assert_eq!(rt.synergy_stats().notoriety_counted, [0, 0]);
        assert_eq!(rt.sponsor_state().notoriety.total_points(), 0);
        assert_eq!(
            rt.synergy_stats().companion_scoring_facts,
            1,
            "the fact was seen"
        );
        rt.apply_records(101, &[scored_fact(Human)], BOTH);
        assert_eq!(rt.synergy_stats().notoriety_counted, [1, 0]);
        assert_eq!(rt.sponsor_state().notoriety.total_points(), 1);
    }

    /// REW-Q10 direction pin: the metric counts a **companion finisher with a human helper**, and
    /// not the reverse (a human finisher on a companion's setup). Flip it and this fails.
    #[test]
    fn the_rew_q10_metric_is_a_companion_finish_with_a_human_helper_and_not_the_reverse() {
        use crate::rewards::events::SourceAuthority::{Companion, Human};
        // Carl (human) sets goblin 1 up, the companion Donut finishes it: the REW-Q10 case.
        let ai_donut = HeroSources::new(Human, Companion);
        let mut case = RewardsRuntime::new();
        case.observe(&hit(100, MoveId::Jab, 1), ai_donut);
        case.observe(&hit(130, MoveId::Pounce, 1), ai_donut);
        assert_eq!(case.synergy_stats().companion_finish_with_human_helper, 1);
        assert_eq!(
            case.synergy_stats().facts,
            [0, 1],
            "the finisher is the companion"
        );
        // The reverse: the companion Carl sets it up and the human Donut finishes.
        let ai_carl = HeroSources::new(Companion, Human);
        let mut reverse = RewardsRuntime::new();
        reverse.observe(&hit(100, MoveId::Jab, 1), ai_carl);
        reverse.observe(&hit(130, MoveId::Pounce, 1), ai_carl);
        assert_eq!(
            reverse.synergy_stats().facts,
            [1, 0],
            "the finisher is the human"
        );
        assert_eq!(
            reverse.synergy_stats().companion_finish_with_human_helper,
            0
        );
        // Two humans, or two companions: no REW-Q10 case either.
        for sources in [BOTH, HeroSources::new(Companion, Companion)] {
            let mut rt = RewardsRuntime::new();
            rt.observe(&hit(100, MoveId::Jab, 1), sources);
            rt.observe(&hit(130, MoveId::Pounce, 1), sources);
            assert_eq!(rt.synergy_stats().companion_finish_with_human_helper, 0);
        }
    }

    /// EXT-AD-DRIVER-ATTRIB: the helper is labelled by who drove it when its setup hit landed, not
    /// by who drives it now. A swap falls between the setup hit and the finish. Diagnostics only:
    /// the evaluator's own points and grants are what they were.
    #[test]
    fn a_swap_between_the_setup_hit_and_the_finish_labels_the_helper_by_its_setup_driver() {
        use crate::rewards::events::SourceAuthority::{Companion, Human};
        // Carl is the companion when he sets goblin 1 up (the human plays Donut) ...
        let ai_carl = HeroSources::new(Companion, Human);
        // ... then the human swaps to Carl, and Donut, now the companion, finishes it.
        let ai_donut = HeroSources::new(Human, Companion);
        let mut rt = RewardsRuntime::new();
        rt.observe(&hit(100, MoveId::Jab, 1), ai_carl);
        rt.observe(&hit(130, MoveId::Pounce, 1), ai_donut);
        let syn = rt.synergy_stats();
        // Donut's 140 and Carl's helper share of 70 are both companion points: Carl was the
        // companion when he set it up, although the human drives him at the finish.
        assert_eq!(syn.points, [0, 210], "{syn:?}");
        // So this is a companion finish with a *companion* helper: not a REW-Q10 case.
        assert_eq!(syn.companion_finish_with_human_helper, 0, "{syn:?}");
        // The other way round: the human sets Carl's hit up as Carl, swaps to Donut, and Donut
        // (human now) finishes while Carl is the companion: both are human points, and it is not
        // a companion finish.
        let mut other = RewardsRuntime::new();
        other.observe(
            &hit(100, MoveId::Jab, 1),
            HeroSources::new(Human, Companion),
        );
        other.observe(
            &hit(130, MoveId::Pounce, 1),
            HeroSources::new(Companion, Human),
        );
        assert_eq!(
            other.synergy_stats().points,
            [210, 0],
            "{:?}",
            other.synergy_stats()
        );
        assert_eq!(other.synergy_stats().companion_finish_with_human_helper, 0);
        // The evaluator's own accounting is untouched by the attribution: Donut's 140 points are
        // companion points, weighted at half.
        assert_eq!(rt.evaluator().weighted_points(HeroId::Donut), 70);
    }
}
