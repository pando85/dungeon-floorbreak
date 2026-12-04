//! REW-01: the pure spectacle evaluator.
//!
//! It consumes the existing [`CombatEvent`] stream (through
//! [`RewardInput`]), scores skill facts with the integer rules of
//! `rewards_v0.json`, and reports a momentum **eligibility** per hero. It
//! applies nothing: REW-02 decides what an eligibility grants.
//!
//! Rules (spec sections 3, 4 and 9):
//! - **Attribution** is a [`HeroId`] only: a defeat through its cause and
//!   `instigator`, a hit through [`crate::combat::MoveId::hero`]. An unknown
//!   credit fails closed (no points).
//! - **Event ids** are derived (attempt, attempt-local tick, per-tick ordinal).
//! - **Chain** (decision REW-AD-CHAIN): per hero, a meaningful fact keeps the
//!   chain alive; a gap of `chain_window_ticks` (180) ends it and resets that
//!   hero's points, categories, human-point tally and repeat counts, so
//!   eligibility is **per chain** and spaced-out repeats can never add up.
//!   Inside a chain the same category scores 100%, 50%, then 20% (integer
//!   truncation, damping affects style points only). A plain defeat is neither
//!   damped nor a meaningful category; it adds to a live chain and never starts
//!   one.
//! - **Dedupe**: one credit per defeated target per attempt, one fact per
//!   dedupe key per scope, one fact per event id, a per-target point cap, a
//!   per-scope fact budget and a bounded receipt store.
//! - **Threshold**: 350 weighted points and 2 distinct meaningful categories
//!   inside one chain, once per hero per scope, never for a chain with no
//!   human-sourced points (the human tally is per chain too),
//!   never within `cooldown_ticks` of that hero's last eligibility.
//! - **Scope** (provisional M1): `Restart` starts a new attempt (everything,
//!   including the cooldown and the defeated set, starts again); `Respawn` and
//!   `BossEngaged` start a new segment (the accumulators and chains start
//!   again, the defeated set and the cooldown carry over). A room relaunch
//!   restarts ticks and target ids, so the wiring emits a `RoomRelaunch` input
//!   there (REW-02): the same reset as `Restart`, with its own scope cause.
//!
//! No float, no wall clock, no RNG: the same stream gives the same records.

use std::collections::{BTreeMap, BTreeSet};

use crate::combat::{CombatEvent, DefeatCause, MoveId};
use crate::party::HeroId;
use crate::rewards::events::{
    EventId, HeroSources, MomentumEligibility, RAM_STAMP_BIT, RejectReason, RewardInput,
    RewardRecord, ScopeCause, ScopeId, SourceAuthority, SpectacleFact, SuppressReason,
    credited_hero, hero_of_move,
};
use crate::rewards::{CATEGORY_COUNT, REWARD_RULES_VERSION, RewardsTuning, StyleCategory};

/// The version of the `REWARD_STYLE_STATE` line format. Never reuse
/// `AUDIENCE_STATE`; a change of the line bumps this.
pub const REWARD_STYLE_STATE_VERSION: u32 = 1;

/// The most targets whose last hits one scope tracks (a hard bound).
pub const HIT_TRACK_CAP: usize = 256;

/// A dedupe key: (kind, hero, a, b, c). Plain integers so the set is ordered
/// and replay-stable.
type FactKey = (u8, u8, u32, u32, u32);

const KEY_CHAINED: u8 = 1;
const KEY_WALL: u8 = 2;
const KEY_BODY: u8 = 3;
const KEY_SETUP: u8 = 4;

/// The last landed hit of one hero on one target.
type HitMark = (MoveId, u64, SourceAuthority);

/// What one hero accumulated in its current chain (REW-AD-CHAIN: eligibility
/// is per chain, so the points, categories and human tally all end with it).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct HeroScope {
    human_points: u32,
    companion_points: u32,
    /// Bit `StyleCategory::index` for every meaningful category scored.
    categories: u8,
    /// The tick of the last meaningful fact of this hero. `None` means no live
    /// chain.
    chain_last: Option<u64>,
    /// Per category: how many times it scored in the current chain.
    repeat: [u8; CATEGORY_COUNT],
    /// Scope-level flags: they survive the end of a chain.
    granted: bool,
    cooldown_reported: bool,
}

impl HeroScope {
    /// End the chain if `window` ticks passed since its last meaningful fact:
    /// the points, categories, human tally and repeat counts all reset. The
    /// grant and cooldown flags belong to the scope and stay.
    fn expire(&mut self, tick: u64, window: u64) {
        if self
            .chain_last
            .is_some_and(|last| tick.saturating_sub(last) >= window)
        {
            self.human_points = 0;
            self.companion_points = 0;
            self.categories = 0;
            self.chain_last = None;
            self.repeat = [0; CATEGORY_COUNT];
        }
    }

    /// Credit `points` by `source`. A meaningful fact starts or keeps the chain
    /// and counts its category. A plain defeat adds only to a chain that is
    /// live: it never starts one, so routine kills cannot pre-load a chain.
    fn credit(
        &mut self,
        tick: u64,
        bit: u8,
        meaningful: bool,
        source: SourceAuthority,
        points: u32,
    ) {
        if meaningful {
            self.chain_last = Some(tick);
            self.categories |= bit;
        } else if self.chain_last.is_none() {
            return;
        }
        match source {
            SourceAuthority::Human => self.human_points += points,
            SourceAuthority::Companion => self.companion_points += points,
        }
    }
}

/// Everything that restarts with a scope.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ScopeState {
    heroes: [HeroScope; 2],
    /// Per target: the last landed (move, tick, who drove the hero then) of
    /// each hero. The driver is recorded when the hit lands, so a later setup
    /// credits its helper with the authority of that moment.
    hits: BTreeMap<u32, [Option<HitMark>; 2]>,
    keys: BTreeSet<FactKey>,
    target_points: BTreeMap<u32, u32>,
    facts: u32,
}

/// The evaluator. One per run; feed it every combat event in stream order.
#[derive(Debug, Clone)]
pub struct SpectacleEvaluator {
    tuning: RewardsTuning,
    attempt: u32,
    segment: u32,
    /// The attempt-local tick of the last mapped event and its ordinal.
    last_tick: Option<u64>,
    ordinal: u16,
    /// Targets whose defeat was seen this attempt (also the "is it still
    /// living" test of a wall slam). Survives a respawn: defeated enemies stay
    /// defeated.
    defeated: BTreeSet<u32>,
    /// The ids that produced a fact this attempt (bounded by `receipt_cap`).
    receipts: BTreeSet<EventId>,
    /// The attempt-local tick of each hero's last eligibility.
    last_grant: [Option<u64>; 2],
    scope: ScopeState,
}

impl SpectacleEvaluator {
    pub fn new(tuning: RewardsTuning) -> Self {
        Self {
            tuning,
            attempt: 1,
            segment: 0,
            last_tick: None,
            ordinal: 0,
            defeated: BTreeSet::new(),
            receipts: BTreeSet::new(),
            last_grant: [None; 2],
            scope: ScopeState::default(),
        }
    }

    /// An evaluator on the pinned embedded tuning.
    pub fn with_active_tuning() -> Self {
        Self::new(RewardsTuning::active().clone())
    }

    pub fn tuning(&self) -> &RewardsTuning {
        &self.tuning
    }

    pub const fn attempt(&self) -> u32 {
        self.attempt
    }

    pub const fn scope_id(&self) -> ScopeId {
        ScopeId {
            attempt: self.attempt,
            segment: self.segment,
        }
    }

    /// The threshold total of `hero` in this scope (a companion's points weigh
    /// `companion_weight_pct`).
    pub fn weighted_points(&self, hero: HeroId) -> u32 {
        let hs = &self.scope.heroes[hero.index()];
        hs.human_points
            + hs.companion_points * u32::from(self.tuning.scoring.companion_weight_pct) / 100
    }

    pub fn human_points(&self, hero: HeroId) -> u32 {
        self.scope.heroes[hero.index()].human_points
    }

    /// The number of distinct meaningful categories `hero` scored this scope.
    pub fn category_count(&self, hero: HeroId) -> u8 {
        self.scope.heroes[hero.index()].categories.count_ones() as u8
    }

    pub fn has_category(&self, hero: HeroId, category: StyleCategory) -> bool {
        self.scope.heroes[hero.index()].categories & (1 << category.index()) != 0
    }

    /// Whether `hero` already got its eligibility in this scope.
    pub fn is_granted(&self, hero: HeroId) -> bool {
        self.scope.heroes[hero.index()].granted
    }

    pub fn facts_this_scope(&self) -> u32 {
        self.scope.facts
    }

    pub fn receipt_count(&self) -> usize {
        self.receipts.len()
    }

    /// Feed one combat event with the authority of each hero this tick. Events
    /// the rules do not score return no record.
    pub fn observe(&mut self, event: &CombatEvent, sources: HeroSources) -> Vec<RewardRecord> {
        match RewardInput::from_combat(event) {
            Some(input) => self.observe_input(input, sources),
            None => Vec::new(),
        }
    }

    /// Feed one mapped input; its id is derived from the stream.
    pub fn observe_input(&mut self, input: RewardInput, sources: HeroSources) -> Vec<RewardRecord> {
        let id = self.next_id(input.tick());
        self.process(id, input, sources)
    }

    /// Process an input under an explicit id. A replayed event (its id already
    /// produced a fact) and an event of a finished attempt are refused, so a
    /// reload cannot pay twice.
    pub fn process(
        &mut self,
        id: EventId,
        input: RewardInput,
        sources: HeroSources,
    ) -> Vec<RewardRecord> {
        let mut out = Vec::new();
        if id.attempt != self.attempt {
            out.push(RewardRecord::Rejected {
                id,
                reason: RejectReason::StaleAttempt,
            });
            return out;
        }
        match input {
            RewardInput::Restart { .. } => self.restart(id, ScopeCause::Restart, &mut out),
            RewardInput::RoomRelaunch { .. } => {
                self.restart(id, ScopeCause::RoomRelaunch, &mut out)
            }
            RewardInput::Respawn { .. } => self.new_segment(id, ScopeCause::Respawn, &mut out),
            RewardInput::BossEngaged { .. } => {
                self.new_segment(id, ScopeCause::BossEngaged, &mut out)
            }
            RewardInput::Hit {
                move_id,
                target,
                damage,
                ..
            } => self.on_hit(id, move_id, target, damage, sources, &mut out),
            RewardInput::Defeat {
                target,
                cause,
                instigator,
                ..
            } => self.on_defeat(id, target, cause, instigator, sources, &mut out),
            RewardInput::WallSlam {
                launch,
                goblin,
                instigator,
                ..
            } => self.on_wall_slam(id, launch, goblin, instigator, sources, &mut out),
            RewardInput::BodyContact {
                launch,
                source,
                target,
                instigator,
                ..
            } => self.on_body_contact(id, launch, source, target, instigator, sources, &mut out),
        }
        out
    }

    fn next_id(&mut self, tick: u64) -> EventId {
        if self.last_tick == Some(tick) {
            self.ordinal = self.ordinal.saturating_add(1);
        } else {
            self.last_tick = Some(tick);
            self.ordinal = 0;
        }
        EventId {
            attempt: self.attempt,
            tick,
            ordinal: self.ordinal,
        }
    }

    // ------------------------------------------------------------- scope --

    fn restart(&mut self, id: EventId, cause: ScopeCause, out: &mut Vec<RewardRecord>) {
        self.attempt += 1;
        self.segment = 0;
        self.last_tick = None;
        self.ordinal = 0;
        self.defeated.clear();
        self.receipts.clear();
        self.last_grant = [None; 2];
        self.scope = ScopeState::default();
        out.push(RewardRecord::ScopeStarted {
            id,
            scope: self.scope_id(),
            cause,
        });
    }

    fn new_segment(&mut self, id: EventId, cause: ScopeCause, out: &mut Vec<RewardRecord>) {
        self.segment += 1;
        self.scope = ScopeState::default();
        out.push(RewardRecord::ScopeStarted {
            id,
            scope: self.scope_id(),
            cause,
        });
    }

    // -------------------------------------------------------------- facts --

    fn reject(id: EventId, reason: RejectReason, out: &mut Vec<RewardRecord>) {
        out.push(RewardRecord::Rejected { id, reason });
    }

    fn on_hit(
        &mut self,
        id: EventId,
        move_id: MoveId,
        target: u32,
        damage: u8,
        sources: HeroSources,
        out: &mut Vec<RewardRecord>,
    ) {
        let Some(hero) = hero_of_move(move_id) else {
            return Self::reject(id, RejectReason::UnknownInstigator, out);
        };
        if damage == 0 || self.defeated.contains(&target) {
            return Self::reject(id, RejectReason::HarmlessContact, out);
        }
        let window = u64::from(self.tuning.scoring.chain_window_ticks);
        let me = hero.index();
        let tracked = self.scope.hits.contains_key(&target);
        if !tracked && self.scope.hits.len() >= HIT_TRACK_CAP {
            return Self::reject(id, RejectReason::Budget, out);
        }
        let entry = self.scope.hits.entry(target).or_insert([None; 2]);
        let previous_own = entry[me];
        let previous_other = entry[1 - me];
        entry[me] = Some((move_id, id.tick, sources.get(hero)));

        if let Some((prev_move, prev_tick, _)) = previous_own
            && prev_move != move_id
            && id.tick.saturating_sub(prev_tick) < window
        {
            let key = (
                KEY_CHAINED,
                me as u8,
                target,
                prev_move as u32,
                move_id as u32,
            );
            self.award(
                id,
                StyleCategory::ChainedImpact,
                target,
                hero,
                None,
                key,
                sources,
                out,
            );
        }
        if let Some((_, other_tick, other_source)) = previous_other
            && id.tick.saturating_sub(other_tick) < window
        {
            let helper = hero.other();
            let key = (KEY_SETUP, me as u8, target, helper.index() as u32, 0);
            self.award(
                id,
                StyleCategory::HeroSetup,
                target,
                hero,
                Some((helper, other_source)),
                key,
                sources,
                out,
            );
        }
    }

    fn on_defeat(
        &mut self,
        id: EventId,
        target: u32,
        cause: DefeatCause,
        instigator: Option<u32>,
        sources: HeroSources,
        out: &mut Vec<RewardRecord>,
    ) {
        // One authoritative defeat per target per attempt, credited or not.
        if !self.defeated.insert(target) {
            return Self::reject(id, RejectReason::DuplicateTarget, out);
        }
        let Some(hero) = credited_hero(cause, instigator) else {
            return Self::reject(id, RejectReason::UnknownInstigator, out);
        };
        let category = match cause {
            DefeatCause::Melee => StyleCategory::PlainDefeat,
            DefeatCause::ShoreBlock { .. }
            | DefeatCause::ShoreBlockEdge { .. }
            | DefeatCause::DropHazard { .. }
            | DefeatCause::Environment { .. } => StyleCategory::TerrainDefeat,
            DefeatCause::Explosion { .. } => StyleCategory::BlastDefeat,
        };
        let key = (0, hero.index() as u8, target, 0, 0);
        self.award(id, category, target, hero, None, key, sources, out);
    }

    fn on_wall_slam(
        &mut self,
        id: EventId,
        launch: u32,
        goblin: u32,
        instigator: Option<u32>,
        sources: HeroSources,
        out: &mut Vec<RewardRecord>,
    ) {
        let Some(hero) = instigator.and_then(crate::rewards::events::hero_from_index) else {
            return Self::reject(id, RejectReason::UnknownInstigator, out);
        };
        // A body that was already dead only crumples against the wall.
        if self.defeated.contains(&goblin) {
            return Self::reject(id, RejectReason::HarmlessContact, out);
        }
        let key = (KEY_WALL, hero.index() as u8, launch, goblin, 0);
        self.award(
            id,
            StyleCategory::WallImpact,
            goblin,
            hero,
            None,
            key,
            sources,
            out,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn on_body_contact(
        &mut self,
        id: EventId,
        launch: u32,
        source: u32,
        target: u32,
        instigator: Option<u32>,
        sources: HeroSources,
        out: &mut Vec<RewardRecord>,
    ) {
        if launch & RAM_STAMP_BIT != 0 {
            return Self::reject(id, RejectReason::EnemyDriven, out);
        }
        let Some(hero) = instigator.and_then(crate::rewards::events::hero_from_index) else {
            return Self::reject(id, RejectReason::UnknownInstigator, out);
        };
        if source == target || self.defeated.contains(&target) {
            return Self::reject(id, RejectReason::HarmlessContact, out);
        }
        let key = (KEY_BODY, hero.index() as u8, launch, target, 0);
        self.award(
            id,
            StyleCategory::BodyContact,
            target,
            hero,
            None,
            key,
            sources,
            out,
        );
    }

    // ------------------------------------------------------------- award --

    #[allow(clippy::too_many_arguments)]
    fn award(
        &mut self,
        id: EventId,
        category: StyleCategory,
        target: u32,
        actor: HeroId,
        helper: Option<(HeroId, SourceAuthority)>,
        key: FactKey,
        sources: HeroSources,
        out: &mut Vec<RewardRecord>,
    ) {
        let s = &self.tuning.scoring;
        let (budget, receipt_cap) = (u32::from(s.scope_fact_budget), usize::from(s.receipt_cap));
        let (window, cap) = (
            u64::from(s.chain_window_ticks),
            u32::from(s.per_target_cap_points),
        );
        let (fresh_bonus, share) = (
            u32::from(s.fresh_category_bonus),
            u32::from(s.duo_helper_share_pct),
        );
        let rule = *self.tuning.rule(category);

        if self.receipts.contains(&id) {
            return Self::reject(id, RejectReason::DuplicateEvent, out);
        }
        if self.scope.facts >= budget || self.receipts.len() >= receipt_cap {
            return Self::reject(id, RejectReason::Budget, out);
        }
        if self.scope.keys.contains(&key) {
            return Self::reject(id, RejectReason::DuplicateFact, out);
        }
        let used = self.scope.target_points.get(&target).copied().unwrap_or(0);
        if used >= cap {
            return Self::reject(id, RejectReason::TargetCap, out);
        }

        let bit = 1u8 << category.index();
        let a = actor.index();
        let repeat = {
            let hs = &mut self.scope.heroes[a];
            // REW-AD-CHAIN: a chain that ended takes its points, categories and
            // human tally with it before this fact is scored.
            hs.expire(id.tick, window);
            if rule.meaningful && hs.chain_last.is_none() {
                hs.chain_last = Some(id.tick);
            }
            if rule.damped {
                let n = hs.repeat[category.index()];
                hs.repeat[category.index()] = n.saturating_add(1);
                n
            } else {
                0
            }
        };
        let pct = if rule.damped {
            u32::from(self.tuning.damping_pct(repeat))
        } else {
            100
        };
        let damped = u32::from(rule.points) * pct / 100;
        let hs = &mut self.scope.heroes[a];
        let fresh = if rule.meaningful && hs.categories != 0 && hs.categories & bit == 0 {
            fresh_bonus
        } else {
            0
        };
        let awarded = (damped + fresh).min(cap - used);
        hs.credit(id.tick, bit, rule.meaningful, sources.get(actor), awarded);

        let helper_points = match helper {
            Some((h, helper_source)) => {
                let points = awarded * share / 100;
                let hh = &mut self.scope.heroes[h.index()];
                hh.expire(id.tick, window);
                // The helper is labelled with who drove it when its setup hit
                // landed, not who drives it now.
                hh.credit(id.tick, bit, rule.meaningful, helper_source, points);
                points
            }
            None => 0,
        };

        self.scope.keys.insert(key);
        *self.scope.target_points.entry(target).or_insert(0) += awarded;
        self.scope.facts += 1;
        self.receipts.insert(id);

        out.push(RewardRecord::Fact(SpectacleFact {
            id,
            scope: self.scope_id(),
            category,
            target,
            actor,
            helper: helper.map(|(h, _)| h),
            helper_source: helper.map(|(_, source)| source),
            source: sources.get(actor),
            base_points: rule.points,
            awarded_points: awarded as u16,
            helper_points: helper_points as u16,
        }));
        self.check_threshold(actor, id, out);
        if let Some((h, _)) = helper {
            self.check_threshold(h, id, out);
        }
    }

    fn check_threshold(&mut self, hero: HeroId, id: EventId, out: &mut Vec<RewardRecord>) {
        let s = &self.tuning.scoring;
        let (threshold, min_cats) = (
            u32::from(s.threshold_points),
            u32::from(s.threshold_min_categories),
        );
        let (min_human, cooldown) = (u32::from(s.min_human_points), u64::from(s.cooldown_ticks));
        let total = self.weighted_points(hero);
        let hs = &mut self.scope.heroes[hero.index()];
        if hs.granted
            || total < threshold
            || hs.categories.count_ones() < min_cats
            || hs.human_points < min_human
        {
            return;
        }
        let last = self.last_grant[hero.index()];
        if last.is_some_and(|g| id.tick.saturating_sub(g) < cooldown) {
            if !hs.cooldown_reported {
                hs.cooldown_reported = true;
                out.push(RewardRecord::Suppressed {
                    id,
                    hero,
                    reason: SuppressReason::Cooldown,
                });
            }
            return;
        }
        hs.granted = true;
        let categories = hs.categories.count_ones() as u8;
        self.last_grant[hero.index()] = Some(id.tick);
        out.push(RewardRecord::Eligible(MomentumEligibility {
            id,
            scope: self.scope_id(),
            hero,
            points: total,
            categories,
        }));
    }

    // ------------------------------------------------------------- digest --

    /// A full-state FNV-1a digest. It is the reward digest: separate from
    /// `AUDIENCE_STATE`, `COMBAT_STATE` and every legacy golden.
    pub fn digest(&self) -> u64 {
        let mut h = Fnv::new();
        h.mix(u64::from(REWARD_STYLE_STATE_VERSION));
        h.mix(u64::from(REWARD_RULES_VERSION));
        h.mix(u64::from(self.attempt));
        h.mix(u64::from(self.segment));
        h.mix(self.last_tick.unwrap_or(u64::MAX));
        h.mix(u64::from(self.ordinal));
        h.mix(self.defeated.len() as u64);
        for t in &self.defeated {
            h.mix(u64::from(*t));
        }
        h.mix(self.receipts.len() as u64);
        for id in &self.receipts {
            h.mix(u64::from(id.attempt));
            h.mix(id.tick);
            h.mix(u64::from(id.ordinal));
        }
        for g in self.last_grant {
            h.mix(g.unwrap_or(u64::MAX));
        }
        for hs in &self.scope.heroes {
            h.mix(u64::from(hs.human_points));
            h.mix(u64::from(hs.companion_points));
            h.mix(u64::from(hs.categories));
            h.mix(hs.chain_last.unwrap_or(u64::MAX));
            for r in hs.repeat {
                h.mix(u64::from(r));
            }
            h.mix(u64::from(hs.granted));
            h.mix(u64::from(hs.cooldown_reported));
        }
        h.mix(u64::from(self.scope.facts));
        h.mix(self.scope.hits.len() as u64);
        for (target, per_hero) in &self.scope.hits {
            h.mix(u64::from(*target));
            for entry in per_hero {
                match entry {
                    Some((mv, tick, source)) => {
                        h.mix(*mv as u64 + 1);
                        h.mix(*tick);
                        h.mix(u64::from(matches!(source, SourceAuthority::Companion)));
                    }
                    None => h.mix(0),
                }
            }
        }
        h.mix(self.scope.keys.len() as u64);
        for (k, hero, a, b, c) in &self.scope.keys {
            for v in [*k as u64, *hero as u64, *a as u64, *b as u64, *c as u64] {
                h.mix(v);
            }
        }
        h.mix(self.scope.target_points.len() as u64);
        for (target, points) in &self.scope.target_points {
            h.mix(u64::from(*target));
            h.mix(u64::from(*points));
        }
        h.finish()
    }

    /// The versioned fixture line, printed instead of `AUDIENCE_STATE`:
    /// `REWARD_STYLE_STATE v1 rules=1 tuning=<hash|custom> attempt=.. segment=..
    /// carl=<weighted>/<categories>/<granted> donut=.. facts=.. digest=<hex>`.
    pub fn style_state_line(&self) -> String {
        let tuning = if self.tuning == *RewardsTuning::active() {
            format!("{:016x}", crate::rewards::TUNING_HASH)
        } else {
            "custom".to_string()
        };
        let hero = |hero: HeroId| {
            format!(
                "{}/{}/{}",
                self.weighted_points(hero),
                self.category_count(hero),
                u8::from(self.is_granted(hero))
            )
        };
        format!(
            "REWARD_STYLE_STATE v{} rules={} tuning={} attempt={} segment={} carl={} donut={} facts={} digest={:016x}",
            REWARD_STYLE_STATE_VERSION,
            REWARD_RULES_VERSION,
            tuning,
            self.attempt,
            self.segment,
            hero(HeroId::Carl),
            hero(HeroId::Donut),
            self.scope.facts,
            self.digest()
        )
    }
}

/// FNV-1a 64 over little-endian words (the hash the repository already uses).
struct Fnv(u64);

impl Fnv {
    const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn mix(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.0 ^= u64::from(byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    const fn finish(&self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::ForceTier;
    use crate::env_hazard::HazardClass;

    const BOTH: HeroSources = HeroSources::BOTH_HUMAN;

    fn evaluator() -> SpectacleEvaluator {
        SpectacleEvaluator::with_active_tuning()
    }

    fn tuned(edit: impl FnOnce(&mut RewardsTuning)) -> SpectacleEvaluator {
        let mut t = RewardsTuning::active().clone();
        edit(&mut t);
        SpectacleEvaluator::new(t)
    }

    fn hit(tick: u64, mv: MoveId, target: u32) -> CombatEvent {
        CombatEvent::Hit {
            tick,
            move_id: mv,
            instance: tick as u32,
            target,
            damage: 1,
            health_left: 2,
            hit_stop: 0,
        }
    }

    fn defeat(tick: u64, target: u32, cause: DefeatCause, instigator: Option<u32>) -> CombatEvent {
        CombatEvent::EnemyDefeated {
            tick,
            target,
            cause,
            force: cause.default_force(),
            instigator,
        }
    }

    fn melee(tick: u64, target: u32, hero: u32) -> CombatEvent {
        defeat(tick, target, DefeatCause::Melee, Some(hero))
    }

    fn shore(tick: u64, target: u32, player: u32) -> CombatEvent {
        defeat(tick, target, DefeatCause::ShoreBlock { player }, None)
    }

    fn blast(tick: u64, target: u32, charge: u32, player: Option<u32>) -> CombatEvent {
        defeat(
            tick,
            target,
            DefeatCause::Explosion {
                charge,
                player,
                point_blank: false,
            },
            None,
        )
    }

    fn wall(tick: u64, launch: u32, goblin: u32, hero: Option<u32>) -> CombatEvent {
        CombatEvent::WallSlam {
            tick,
            launch,
            goblin,
            instigator: hero,
        }
    }

    fn body(tick: u64, launch: u32, source: u32, target: u32, hero: Option<u32>) -> CombatEvent {
        CombatEvent::BodyContact {
            tick,
            launch,
            source,
            target,
            instigator: hero,
        }
    }

    fn feed(ev: &mut SpectacleEvaluator, events: &[CombatEvent]) -> Vec<RewardRecord> {
        feed_with(ev, events, BOTH)
    }

    fn feed_with(
        ev: &mut SpectacleEvaluator,
        events: &[CombatEvent],
        sources: HeroSources,
    ) -> Vec<RewardRecord> {
        events.iter().flat_map(|e| ev.observe(e, sources)).collect()
    }

    fn facts(records: &[RewardRecord]) -> Vec<SpectacleFact> {
        records
            .iter()
            .filter_map(|r| match r {
                RewardRecord::Fact(f) => Some(*f),
                _ => None,
            })
            .collect()
    }

    fn eligible(records: &[RewardRecord]) -> Vec<MomentumEligibility> {
        records
            .iter()
            .filter_map(|r| match r {
                RewardRecord::Eligible(e) => Some(*e),
                _ => None,
            })
            .collect()
    }

    fn rejects(records: &[RewardRecord]) -> Vec<RejectReason> {
        records
            .iter()
            .filter_map(|r| match r {
                RewardRecord::Rejected { reason, .. } => Some(*reason),
                _ => None,
            })
            .collect()
    }

    /// A four-category chain of `hero` worth 440 points (70 + 100 + 100 + 170)
    /// on fresh targets `base..base + 5`, all inside one chain window.
    fn full_chain(t: u64, base: u32, hero: u32) -> Vec<CombatEvent> {
        let (jab, kick) = if hero == 0 {
            (MoveId::Jab, MoveId::Haymaker)
        } else {
            (MoveId::Swat, MoveId::Pounce)
        };
        vec![
            hit(t, jab, base),
            hit(t + 8, kick, base),
            wall(t + 20, base + 100, base + 1, Some(hero)),
            body(t + 30, base + 100, base + 2, base + 3, Some(hero)),
            shore(t + 40, base + 4, hero),
        ]
    }

    // ----------------------------------------------------------- scoring --

    #[test]
    fn a_category_mix_reaches_the_threshold_and_is_eligible_once() {
        let mut ev = evaluator();
        let records = feed(&mut ev, &full_chain(10, 1, 0));
        let f = facts(&records);
        let pts: Vec<(StyleCategory, u16)> =
            f.iter().map(|f| (f.category, f.awarded_points)).collect();
        assert_eq!(
            pts,
            vec![
                (StyleCategory::ChainedImpact, 70),
                (StyleCategory::WallImpact, 100),
                (StyleCategory::BodyContact, 100),
                (StyleCategory::TerrainDefeat, 170),
            ]
        );
        let granted = eligible(&records);
        assert_eq!(granted.len(), 1);
        assert_eq!(granted[0].hero, HeroId::Carl);
        assert_eq!(granted[0].points, 440);
        assert_eq!(granted[0].categories, 4);
        assert!(ev.is_granted(HeroId::Carl));
        assert!(!ev.is_granted(HeroId::Donut));
        // More points in the same scope never grant a second time.
        let again = feed(&mut ev, &full_chain(60, 20, 0));
        assert!(eligible(&again).is_empty());
    }

    #[test]
    fn the_legacy_arithmetic_stays_below_the_threshold() {
        // Spec section 5: jab to haymaker 70, the damped repeat 35, a shore-block
        // kill 170 and three plain defeats 60 make 335 of 350 points.
        let mut ev = evaluator();
        let mut records = Vec::new();
        records.extend(feed(
            &mut ev,
            &[hit(10, MoveId::Jab, 1), hit(14, MoveId::Haymaker, 1)],
        ));
        records.extend(feed(
            &mut ev,
            &[hit(30, MoveId::Jab, 2), hit(34, MoveId::Haymaker, 2)],
        ));
        records.extend(feed(&mut ev, &[shore(50, 3, 0)]));
        records.extend(feed(
            &mut ev,
            &[melee(60, 1, 0), melee(70, 2, 0), melee(80, 4, 0)],
        ));
        let pts: Vec<u16> = facts(&records).iter().map(|f| f.awarded_points).collect();
        assert_eq!(pts, vec![70, 35, 170, 20, 20, 20]);
        assert_eq!(ev.weighted_points(HeroId::Carl), 335);
        assert_eq!(ev.category_count(HeroId::Carl), 2);
        assert!(eligible(&records).is_empty());
    }

    #[test]
    fn a_plain_defeat_never_counts_as_a_meaningful_category() {
        // A low threshold isolates the category rule from the points rule.
        let mut ev = tuned(|t| t.scoring.threshold_points = 30);
        // Plain defeats alone never start a chain, so they bank nothing.
        let r = feed(&mut ev, &[melee(5, 1, 0), melee(9, 2, 0), melee(12, 3, 0)]);
        assert_eq!(facts(&r).len(), 3, "the defeats are still facts");
        assert_eq!(ev.weighted_points(HeroId::Carl), 0);
        assert_eq!(ev.category_count(HeroId::Carl), 0);
        // One meaningful category is one short, however many plain defeats
        // join the live chain.
        let r = feed(
            &mut ev,
            &[
                hit(20, MoveId::Jab, 7),
                hit(24, MoveId::Haymaker, 7),
                melee(30, 4, 0),
                melee(34, 5, 0),
                melee(38, 6, 0),
            ],
        );
        assert_eq!(ev.category_count(HeroId::Carl), 1);
        assert_eq!(ev.weighted_points(HeroId::Carl), 130);
        assert!(eligible(&r).is_empty());
        // The second meaningful category completes it.
        let r = feed(&mut ev, &[wall(40, 900, 8, Some(0))]);
        assert_eq!(eligible(&r).len(), 1);
    }

    #[test]
    fn no_single_target_or_single_kill_can_satisfy_the_threshold() {
        // Everything one target can yield: a chained pair, a hero setup, a wall
        // slam, a body contact, a terrain defeat and a plain one.
        let mut ev = evaluator();
        let target = 5;
        let records = feed(
            &mut ev,
            &[
                hit(10, MoveId::Jab, target),
                hit(14, MoveId::Haymaker, target),
                hit(18, MoveId::Swat, target),
                wall(20, 900, target, Some(0)),
                body(22, 901, 99, target, Some(0)),
                shore(24, target, 0),
            ],
        );
        let on_target: u32 = facts(&records)
            .iter()
            .map(|f| u32::from(f.awarded_points))
            .sum();
        assert!(
            on_target <= 300,
            "one target yields at most its cap, got {on_target}"
        );
        assert!(eligible(&records).is_empty());
        assert!(rejects(&records).contains(&RejectReason::TargetCap) || on_target == 300);
        assert!(ev.weighted_points(HeroId::Carl) < 350);
    }

    #[test]
    fn repeats_are_damped_100_50_20_and_a_plain_defeat_is_not() {
        let mut ev = evaluator();
        // Five different wall slams inside one chain (a slam every 10 ticks).
        let slams: Vec<CombatEvent> = (0..5)
            .map(|i| wall(10 + 10 * i as u64, 500 + i, 20 + i, Some(0)))
            .collect();
        let pts: Vec<u16> = facts(&feed(&mut ev, &slams))
            .iter()
            .map(|f| f.awarded_points)
            .collect();
        assert_eq!(pts, vec![100, 50, 20, 20, 20]);
        // Plain defeats are never damped.
        let defeats: Vec<CombatEvent> = (0..4).map(|i| melee(80 + i as u64, 40 + i, 0)).collect();
        let pts: Vec<u16> = facts(&feed(&mut ev, &defeats))
            .iter()
            .map(|f| f.awarded_points)
            .collect();
        assert_eq!(pts, vec![20, 20, 20, 20]);
    }

    #[test]
    fn damping_truncates_to_integers() {
        // 70 at 20% is 14; with a 33% row 100 -> 33, never a float.
        let mut ev = tuned(|t| t.scoring.damping_pct = vec![100, 33]);
        let slams = [wall(10, 500, 20, Some(0)), wall(15, 501, 21, Some(0))];
        let pts: Vec<u16> = facts(&feed(&mut ev, &slams))
            .iter()
            .map(|f| f.awarded_points)
            .collect();
        assert_eq!(pts, vec![100, 33]);
    }

    #[test]
    fn the_chain_expires_after_exactly_180_ticks() {
        // Last meaningful fact at tick 14, a second pair of hits afterwards.
        let second = |first: u64, second: u64| {
            let mut ev = evaluator();
            feed(
                &mut ev,
                &[hit(10, MoveId::Jab, 1), hit(14, MoveId::Haymaker, 1)],
            );
            let r = feed(
                &mut ev,
                &[hit(first, MoveId::Jab, 2), hit(second, MoveId::Haymaker, 2)],
            );
            facts(&r)[0].awarded_points
        };
        // Gap 179 since tick 14: still the same chain, the repeat is damped.
        assert_eq!(second(190, 193), 35);
        // Gap 180: the chain ended, the repeat scores in full again.
        assert_eq!(second(191, 194), 70);
        assert_eq!(second(300, 304), 70);
    }

    #[test]
    fn two_hits_more_than_the_window_apart_are_not_a_chained_impact() {
        let mut ev = evaluator();
        let r = feed(
            &mut ev,
            &[hit(10, MoveId::Jab, 1), hit(190, MoveId::Haymaker, 1)],
        );
        assert!(facts(&r).is_empty());
        let r = feed(&mut ev, &[hit(369, MoveId::Jab, 1)]);
        assert_eq!(
            facts(&r).len(),
            1,
            "179 ticks after the last hit still chains"
        );
    }

    #[test]
    fn the_same_sequence_on_the_same_target_scores_once() {
        let mut ev = evaluator();
        let r = feed(
            &mut ev,
            &[
                hit(10, MoveId::Jab, 1),
                hit(14, MoveId::Haymaker, 1),
                hit(30, MoveId::Jab, 1),
                hit(34, MoveId::Haymaker, 1),
            ],
        );
        // jab -> haymaker, then haymaker -> jab, then jab -> haymaker (duplicate).
        let pts: Vec<u16> = facts(&r).iter().map(|f| f.awarded_points).collect();
        assert_eq!(pts, vec![70, 35]);
        assert!(rejects(&r).contains(&RejectReason::DuplicateFact));
    }

    #[test]
    fn an_explosion_credits_each_target_once() {
        let mut ev = evaluator();
        let r = feed(
            &mut ev,
            &[
                blast(10, 1, 0, Some(0)),
                blast(10, 2, 0, Some(0)),
                // The same target again (a second charge, a chain): one credit.
                blast(14, 1, 1, Some(0)),
            ],
        );
        let f = facts(&r);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].category, StyleCategory::BlastDefeat);
        assert_eq!(f[0].awarded_points, 100);
        assert_eq!(f[1].awarded_points, 50, "the second target is damped");
        assert_eq!(rejects(&r), vec![RejectReason::DuplicateTarget]);
        // The explanatory EnvironmentKill logs no second credit.
        let env = CombatEvent::EnvironmentKill {
            tick: 14,
            target: 1,
            prop: 0,
            class: HazardClass::Blast,
            player: Some(0),
        };
        assert!(ev.observe(&env, BOTH).is_empty());
    }

    #[test]
    fn a_wall_slam_scores_a_living_goblin_but_not_a_dead_body_or_a_plain_contact() {
        let mut ev = evaluator();
        // A living goblin slammed into the wall takes damage: a wall impact.
        let r = feed(&mut ev, &[wall(10, 700, 4, Some(0))]);
        assert_eq!(facts(&r)[0].category, StyleCategory::WallImpact);
        // The lethal kick's body then hits the wall: it only crumples.
        let r = feed(&mut ev, &[melee(20, 5, 0), wall(22, 701, 5, Some(0))]);
        assert_eq!(rejects(&r), vec![RejectReason::HarmlessContact]);
        // The legacy living contact ("no damage") is not an input at all.
        let contact = CombatEvent::GoblinContact {
            tick: 30,
            launch: 702,
            source: 5,
            target: 6,
        };
        assert!(ev.observe(&contact, BOTH).is_empty());
        // A kill by the wall (the slam, then the defeat) credits both once.
        let r = feed(&mut ev, &[wall(40, 703, 7, Some(1)), melee(40, 7, 1)]);
        let cats: Vec<StyleCategory> = facts(&r).iter().map(|f| f.category).collect();
        assert_eq!(
            cats,
            vec![StyleCategory::WallImpact, StyleCategory::PlainDefeat]
        );
    }

    #[test]
    fn a_body_contact_needs_a_living_target_and_a_hero_not_an_enemy_ram() {
        let mut ev = evaluator();
        let r = feed(&mut ev, &[body(10, 700, 4, 5, Some(0))]);
        assert_eq!(facts(&r)[0].category, StyleCategory::BodyContact);
        // The same launch and target again: one fact.
        let r = feed(&mut ev, &[body(12, 700, 4, 5, Some(0))]);
        assert_eq!(rejects(&r), vec![RejectReason::DuplicateFact]);
        // An Engineer's ram bowl is an enemy's action, even with an instigator.
        let ram = RAM_STAMP_BIT | 3;
        let r = feed(&mut ev, &[body(20, ram, 9, 6, Some(0))]);
        assert_eq!(rejects(&r), vec![RejectReason::EnemyDriven]);
        // A target that is already dead was not knocked down.
        let r = feed(&mut ev, &[melee(30, 8, 0), body(31, 701, 4, 8, Some(0))]);
        assert!(rejects(&r).contains(&RejectReason::HarmlessContact));
        // A body touching itself is nothing.
        let r = feed(&mut ev, &[body(40, 702, 9, 9, Some(0))]);
        assert_eq!(rejects(&r), vec![RejectReason::HarmlessContact]);
    }

    #[test]
    fn authored_anticipation_and_story_events_score_nothing() {
        let mut ev = evaluator();
        let before = ev.digest();
        let quiet = [
            CombatEvent::GoblinTell { tick: 1, goblin: 0 },
            CombatEvent::BossTell {
                tick: 2,
                mv: crate::boss::BossMove::Pound,
                target: HeroId::Carl,
            },
            CombatEvent::LedgerFact {
                tick: 3,
                fact: "broadcast",
            },
            CombatEvent::CapabilityGranted {
                tick: 4,
                hero: 0,
                capability: "dynamite",
            },
            CombatEvent::HeroHurt {
                tick: 5,
                source: 0,
                health_left: 1,
                hero: HeroId::Carl,
            },
            CombatEvent::RamBonk {
                tick: 6,
                goblin: 1,
                instigator: Some(0),
            },
            CombatEvent::GoblinContact {
                tick: 7,
                launch: 1,
                source: 0,
                target: 1,
            },
        ];
        assert!(feed(&mut ev, &quiet).is_empty());
        assert_eq!(ev.digest(), before, "not even an id was consumed");
        assert_eq!(ev.weighted_points(HeroId::Carl), 0);
    }

    #[test]
    fn an_unknown_instigator_fails_closed() {
        let mut ev = evaluator();
        let r = feed(
            &mut ev,
            &[
                defeat(5, 1, DefeatCause::Melee, None),
                defeat(6, 2, DefeatCause::Melee, Some(7)),
                blast(7, 3, 0, None),
                defeat(
                    8,
                    4,
                    DefeatCause::Environment {
                        player: None,
                        prop: 0,
                        class: HazardClass::Steam,
                    },
                    None,
                ),
                wall(9, 800, 5, None),
                body(10, 801, 6, 7, Some(3)),
            ],
        );
        assert!(facts(&r).is_empty());
        assert_eq!(
            rejects(&r),
            vec![RejectReason::UnknownInstigator; 6],
            "no points for a credit nobody can name"
        );
        // Their targets still count as defeated, so no one can claim them later.
        let r = feed(&mut ev, &[melee(20, 1, 0)]);
        assert_eq!(rejects(&r), vec![RejectReason::DuplicateTarget]);
    }

    #[test]
    fn a_hero_setup_credits_the_finisher_and_gives_the_helper_a_share_once() {
        let mut ev = evaluator();
        let r = feed(
            &mut ev,
            &[hit(10, MoveId::Jab, 5), hit(40, MoveId::Pounce, 5)],
        );
        let f = facts(&r);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].category, StyleCategory::HeroSetup);
        assert_eq!(
            (f[0].actor, f[0].helper),
            (HeroId::Donut, Some(HeroId::Carl))
        );
        assert_eq!((f[0].awarded_points, f[0].helper_points), (140, 70));
        // Both heroes have a contribution; the team payout is 1.5x, not 2x.
        assert_eq!(ev.weighted_points(HeroId::Donut), 140);
        assert_eq!(ev.weighted_points(HeroId::Carl), 70);
        assert!(ev.has_category(HeroId::Carl, StyleCategory::HeroSetup));
        assert!(ev.has_category(HeroId::Donut, StyleCategory::HeroSetup));
        // The same setup on the same target does not pay again.
        let r = feed(&mut ev, &[hit(60, MoveId::Pounce, 5)]);
        assert!(facts(&r).is_empty());
        assert_eq!(rejects(&r), vec![RejectReason::DuplicateFact]);
    }

    #[test]
    fn two_heroes_build_separate_accumulators_and_both_can_be_eligible() {
        let mut ev = evaluator();
        let mut stream = full_chain(10, 1, 0);
        stream.extend(full_chain(100, 50, 1));
        let r = feed(&mut ev, &stream);
        let heroes: Vec<HeroId> = eligible(&r).iter().map(|e| e.hero).collect();
        assert_eq!(heroes, vec![HeroId::Carl, HeroId::Donut]);
    }

    // ------------------------------------------------- pad swap and sources --

    #[test]
    fn a_pad_swap_never_moves_credit_to_another_hero() {
        // The same event stream, the human on Carl and then on Donut. Only the
        // source labels differ: attribution is by hero, never by slot.
        let stream = full_chain(10, 1, 0);
        let mut a = evaluator();
        let ra = feed_with(
            &mut a,
            &stream,
            HeroSources::new(SourceAuthority::Human, SourceAuthority::Companion),
        );
        let mut b = evaluator();
        let rb = feed_with(
            &mut b,
            &stream,
            HeroSources::new(SourceAuthority::Companion, SourceAuthority::Human),
        );
        let heroes = |r: &[RewardRecord]| facts(r).iter().map(|f| f.actor).collect::<Vec<_>>();
        assert_eq!(heroes(&ra), vec![HeroId::Carl; 4]);
        assert_eq!(heroes(&ra), heroes(&rb));
        assert_eq!(a.weighted_points(HeroId::Donut), 0);
        assert_eq!(b.weighted_points(HeroId::Donut), 0);
        // Carl as a companion earns only the weighted share and is not eligible.
        assert_eq!(a.weighted_points(HeroId::Carl), 440);
        assert_eq!(b.weighted_points(HeroId::Carl), 220);
        assert_eq!(eligible(&ra).len(), 1);
        assert!(eligible(&rb).is_empty());
    }

    #[test]
    fn a_swap_mid_chain_keeps_the_hero_and_splits_the_points_by_source() {
        let mut ev = evaluator();
        let chain = full_chain(10, 1, 0);
        let first = feed_with(
            &mut ev,
            &chain[..2],
            HeroSources::new(SourceAuthority::Companion, SourceAuthority::Human),
        );
        let second = feed_with(&mut ev, &chain[2..], HeroSources::BOTH_HUMAN);
        assert_eq!(facts(&first)[0].source, SourceAuthority::Companion);
        assert!(
            facts(&second)
                .iter()
                .all(|f| f.source == SourceAuthority::Human)
        );
        assert_eq!(ev.human_points(HeroId::Carl), 370);
        // 370 human + 70 companion at 50% = 405: eligible after the swap.
        assert_eq!(ev.weighted_points(HeroId::Carl), 405);
        assert_eq!(eligible(&second).len(), 1);
    }

    #[test]
    fn a_companion_only_chain_never_becomes_eligible() {
        let companion = HeroSources::new(SourceAuthority::Companion, SourceAuthority::Companion);
        let mut ev = tuned(|t| t.scoring.companion_weight_pct = 100);
        let mut stream = full_chain(10, 1, 0);
        stream.extend(full_chain(100, 50, 0));
        let r = feed_with(&mut ev, &stream, companion);
        assert!(
            ev.weighted_points(HeroId::Carl) >= 350,
            "the points are factual"
        );
        assert!(
            eligible(&r).is_empty(),
            "but an AI-only chain is never eligible"
        );
        assert_eq!(ev.human_points(HeroId::Carl), 0);
        // One human fact of enough weight, in the same chain, unlocks it: a
        // first blast defeat is worth 100 undamped.
        let r = feed(&mut ev, &[blast(150, 90, 0, Some(0))]);
        assert_eq!(eligible(&r).len(), 1);
    }

    #[test]
    fn the_human_tally_belongs_to_the_chain() {
        // A human chain, then (200 ticks later) a companion-only chain that is
        // large enough: the human points of the first chain do not carry over.
        let mut ev = tuned(|t| t.scoring.companion_weight_pct = 100);
        let r = feed(&mut ev, &[blast(10, 1, 0, Some(0))]);
        assert_eq!(ev.human_points(HeroId::Carl), 100);
        assert!(eligible(&r).is_empty());
        let companion = HeroSources::new(SourceAuthority::Companion, SourceAuthority::Companion);
        let r = feed_with(&mut ev, &full_chain(400, 10, 0), companion);
        assert_eq!(ev.human_points(HeroId::Carl), 0);
        assert!(ev.weighted_points(HeroId::Carl) >= 350);
        assert!(eligible(&r).is_empty());
    }

    #[test]
    fn the_helper_is_labelled_with_the_driver_when_the_setup_hit_landed() {
        // Carl (human) lands the setup hit; the human then swaps to Donut and
        // Carl becomes the companion before Donut's finishing hit.
        let mut ev = evaluator();
        let before = HeroSources::new(SourceAuthority::Human, SourceAuthority::Companion);
        let after = HeroSources::new(SourceAuthority::Companion, SourceAuthority::Human);
        feed_with(&mut ev, &[hit(10, MoveId::Jab, 5)], before);
        let r = feed_with(&mut ev, &[hit(40, MoveId::Pounce, 5)], after);
        assert_eq!(facts(&r)[0].source, SourceAuthority::Human, "Donut now");
        // Carl's 70 helper points are human (his driver at tick 10), not companion.
        assert_eq!(ev.human_points(HeroId::Carl), 70);
        assert_eq!(ev.weighted_points(HeroId::Carl), 70);
        assert_eq!(ev.human_points(HeroId::Donut), 140);
    }

    // ------------------------------------------------------- ids and scope --

    #[test]
    fn event_ids_are_attempt_tick_and_per_tick_ordinal() {
        let mut ev = evaluator();
        let r = feed(
            &mut ev,
            &[
                hit(5, MoveId::Jab, 1),
                hit(5, MoveId::Pounce, 2),
                melee(5, 9, 0),
                melee(6, 10, 0),
            ],
        );
        let ids: Vec<EventId> = facts(&r).iter().map(|f| f.id).collect();
        assert_eq!(
            ids,
            vec![
                EventId {
                    attempt: 1,
                    tick: 5,
                    ordinal: 2
                },
                EventId {
                    attempt: 1,
                    tick: 6,
                    ordinal: 0
                },
            ]
        );
        // After a Restart the attempt counts up and the ticks start again.
        let r = feed(
            &mut ev,
            &[CombatEvent::Restart { tick: 6, deaths: 1 }, melee(1, 9, 0)],
        );
        match r[0] {
            RewardRecord::ScopeStarted { id, scope, cause } => {
                assert_eq!(id.attempt, 1, "the Restart closes the old attempt");
                assert_eq!(
                    scope,
                    ScopeId {
                        attempt: 2,
                        segment: 0
                    }
                );
                assert_eq!(cause, ScopeCause::Restart);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            facts(&r)[0].id,
            EventId {
                attempt: 2,
                tick: 1,
                ordinal: 0
            }
        );
    }

    #[test]
    fn a_replayed_event_and_a_stale_attempt_never_pay_twice() {
        let mut ev = evaluator();
        let input = RewardInput::Defeat {
            tick: 5,
            target: 1,
            cause: DefeatCause::ShoreBlock { player: 0 },
            instigator: None,
        };
        let id = EventId {
            attempt: 1,
            tick: 5,
            ordinal: 0,
        };
        assert_eq!(facts(&ev.process(id, input, BOTH)).len(), 1);
        // The same id again (a replay): the target was credited, and the id too.
        let replay = ev.process(id, input, BOTH);
        assert_eq!(rejects(&replay), vec![RejectReason::DuplicateTarget]);
        // A restart, then the old attempt's events are stale.
        feed(&mut ev, &[CombatEvent::Restart { tick: 9, deaths: 1 }]);
        let stale = ev.process(id, input, BOTH);
        assert_eq!(rejects(&stale), vec![RejectReason::StaleAttempt]);
        assert_eq!(ev.weighted_points(HeroId::Carl), 0);
        // A fresh attempt may credit the same target again (a reset attempt).
        let fresh = EventId {
            attempt: 2,
            tick: 5,
            ordinal: 0,
        };
        assert_eq!(facts(&ev.process(fresh, input, BOTH)).len(), 1);
        // A re-fed id (same event id, another input shape) hits the receipt.
        let other = RewardInput::Defeat {
            tick: 5,
            target: 2,
            cause: DefeatCause::ShoreBlock { player: 0 },
            instigator: None,
        };
        assert_eq!(
            rejects(&ev.process(fresh, other, BOTH)),
            vec![RejectReason::DuplicateEvent]
        );
    }

    #[test]
    fn respawn_and_boss_engaged_start_a_segment_and_keep_the_defeated_set() {
        let mut ev = evaluator();
        feed(&mut ev, &full_chain(10, 1, 0));
        assert!(ev.is_granted(HeroId::Carl));
        assert_eq!(
            ev.scope_id(),
            ScopeId {
                attempt: 1,
                segment: 0
            }
        );
        let r = feed(
            &mut ev,
            &[CombatEvent::Respawn {
                tick: 100,
                checkpoint: 1,
            }],
        );
        assert!(matches!(
            r[0],
            RewardRecord::ScopeStarted {
                cause: ScopeCause::Respawn,
                ..
            }
        ));
        assert_eq!(
            ev.scope_id(),
            ScopeId {
                attempt: 1,
                segment: 1
            }
        );
        assert_eq!(
            ev.weighted_points(HeroId::Carl),
            0,
            "the accumulator started again"
        );
        assert!(!ev.is_granted(HeroId::Carl));
        // Defeated enemies stay defeated after a respawn: no second credit.
        let r = feed(&mut ev, &[shore(110, 5, 0)]);
        assert_eq!(rejects(&r), vec![RejectReason::DuplicateTarget]);
        let r = feed(&mut ev, &[CombatEvent::BossEngaged { tick: 200 }]);
        assert!(matches!(
            r[0],
            RewardRecord::ScopeStarted {
                cause: ScopeCause::BossEngaged,
                ..
            }
        ));
        assert_eq!(
            ev.scope_id(),
            ScopeId {
                attempt: 1,
                segment: 2
            }
        );
    }

    #[test]
    fn a_restart_resets_everything_including_the_cooldown() {
        let mut ev = evaluator();
        feed(&mut ev, &full_chain(10, 1, 0));
        feed(
            &mut ev,
            &[CombatEvent::Restart {
                tick: 300,
                deaths: 1,
            }],
        );
        assert_eq!(ev.attempt(), 2);
        assert_eq!(ev.receipt_count(), 0);
        assert_eq!(ev.weighted_points(HeroId::Carl), 0);
        // The same targets can be played again in the new attempt and the
        // 1800-tick cooldown of the finished attempt does not carry over.
        let r = feed(&mut ev, &full_chain(10, 1, 0));
        assert_eq!(eligible(&r).len(), 1);
    }

    #[test]
    fn the_cooldown_blocks_a_second_eligibility_for_1800_ticks() {
        let mut ev = evaluator();
        let r = feed(&mut ev, &full_chain(10, 1, 0));
        assert_eq!(eligible(&r)[0].id.tick, 50);
        // A new segment 100 ticks later: the same points arrive at tick 170.
        feed(
            &mut ev,
            &[CombatEvent::Respawn {
                tick: 120,
                checkpoint: 1,
            }],
        );
        let r = feed(&mut ev, &full_chain(130, 20, 0));
        assert!(eligible(&r).is_empty());
        let held: Vec<_> = r
            .iter()
            .filter(|r| matches!(r, RewardRecord::Suppressed { .. }))
            .collect();
        assert_eq!(held.len(), 1, "reported once per scope");
        assert!(matches!(
            held[0],
            RewardRecord::Suppressed {
                hero: HeroId::Carl,
                reason: SuppressReason::Cooldown,
                ..
            }
        ));
        // The chain is per scope and per chain: the suppressed chain is lost.
        // A new chain whose threshold fact lands 1799 ticks after the first
        // eligibility (tick 50) is still inside; one at 1800 is released.
        let late = |t: u64| {
            let mut ev = evaluator();
            feed(&mut ev, &full_chain(10, 1, 0));
            feed(
                &mut ev,
                &[CombatEvent::Respawn {
                    tick: 1000,
                    checkpoint: 1,
                }],
            );
            eligible(&feed(&mut ev, &full_chain(t, 20, 0))).len()
        };
        assert_eq!(late(1809), 0, "the threshold fact is at tick 1849");
        assert_eq!(late(1810), 1, "the threshold fact is at tick 1850");
    }

    // ----------------------------------------------- REW-AD-CHAIN: per chain --

    /// One routine kill: a jab into a haymaker on a fresh target, then the kill.
    fn routine_kill(t: u64, target: u32) -> Vec<CombatEvent> {
        vec![
            hit(t, MoveId::Jab, target),
            hit(t + 6, MoveId::Haymaker, target),
            melee(t + 8, target, 0),
        ]
    }

    #[test]
    fn routine_play_is_never_eligible() {
        // rwd_routine_goblin_no_momentum: one jab-haymaker kill every 5 s
        // (300 ticks) plus one wall slam in the middle, for a long fight.
        let mut ev = evaluator();
        let mut stream = Vec::new();
        for i in 0..40u32 {
            stream.extend(routine_kill(10 + 300 * i as u64, i));
        }
        stream.push(wall(10 + 300 * 20 + 100, 900, 100, Some(0)));
        stream.sort_by_key(|e| RewardInput::from_combat(e).unwrap().tick());
        let r = feed(&mut ev, &stream);
        assert!(eligible(&r).is_empty());
        assert!(!ev.is_granted(HeroId::Carl));
        assert!(
            ev.weighted_points(HeroId::Carl) < 350,
            "got {}",
            ev.weighted_points(HeroId::Carl)
        );
        // A single routine kill is a chained pair and a plain defeat: 90.
        let mut one = evaluator();
        feed(&mut one, &routine_kill(10, 1));
        assert_eq!(one.weighted_points(HeroId::Carl), 90);
        assert_eq!(one.category_count(HeroId::Carl), 1);
    }

    #[test]
    fn slow_repeats_never_add_up() {
        // Four wall slams and a jab-haymaker pair, each 200 ticks apart (more
        // than the 180-tick window): spaced-out facts are separate chains.
        let mut ev = evaluator();
        let stream = vec![
            wall(10, 700, 1, Some(0)),
            wall(210, 701, 2, Some(0)),
            hit(410, MoveId::Jab, 3),
            hit(412, MoveId::Haymaker, 3),
            wall(612, 702, 4, Some(0)),
            wall(812, 703, 5, Some(0)),
        ];
        let r = feed(&mut ev, &stream);
        assert!(eligible(&r).is_empty());
        // Every chain started again at the full 100% of its first fact.
        let pts: Vec<u16> = facts(&r).iter().map(|f| f.awarded_points).collect();
        assert_eq!(pts, vec![100, 100, 70, 100, 100]);
        assert_eq!(ev.weighted_points(HeroId::Carl), 100, "only the live chain");
        assert_eq!(ev.category_count(HeroId::Carl), 1);
    }

    #[test]
    fn the_same_slams_inside_one_chain_still_score_the_damped_total() {
        // The contrast: the same four slams 20 ticks apart are one chain.
        let mut ev = evaluator();
        let slams: Vec<CombatEvent> = (0..4)
            .map(|i| wall(10 + 20 * i as u64, 700 + i, 1 + i, Some(0)))
            .collect();
        let pts: Vec<u16> = facts(&feed(&mut ev, &slams))
            .iter()
            .map(|f| f.awarded_points)
            .collect();
        assert_eq!(pts, vec![100, 50, 20, 20]);
    }

    #[test]
    fn a_chain_that_ends_resets_points_categories_and_repeats_but_not_the_grant() {
        let mut ev = evaluator();
        feed(&mut ev, &full_chain(10, 1, 0));
        assert!(ev.is_granted(HeroId::Carl));
        assert_eq!(ev.category_count(HeroId::Carl), 4);
        // 200 ticks after the last fact (tick 50) the chain is over.
        let r = feed(&mut ev, &[wall(250, 900, 60, Some(0))]);
        assert_eq!(facts(&r)[0].awarded_points, 100, "repeat count reset");
        assert_eq!(ev.weighted_points(HeroId::Carl), 100);
        assert_eq!(ev.category_count(HeroId::Carl), 1);
        assert!(ev.is_granted(HeroId::Carl), "once per scope still holds");
        // A plain defeat after the chain ended banks nothing and starts nothing.
        let mut ev = evaluator();
        feed(&mut ev, &[wall(10, 700, 1, Some(0))]);
        feed(&mut ev, &[melee(300, 2, 0)]);
        assert_eq!(ev.weighted_points(HeroId::Carl), 0);
    }

    #[test]
    fn the_budget_and_the_receipt_store_are_bounded() {
        let mut ev = tuned(|t| {
            t.scoring.scope_fact_budget = 4;
            t.scoring.receipt_cap = 6;
        });
        let defeats: Vec<CombatEvent> = (0..10).map(|i| melee(5 + i as u64, 100 + i, 0)).collect();
        let r = feed(&mut ev, &defeats);
        assert_eq!(facts(&r).len(), 4);
        assert_eq!(
            rejects(&r)
                .iter()
                .filter(|x| **x == RejectReason::Budget)
                .count(),
            6
        );
        assert_eq!(ev.facts_this_scope(), 4);
        // A new segment has a new budget, the attempt keeps its receipts (6 cap).
        feed(
            &mut ev,
            &[CombatEvent::Respawn {
                tick: 40,
                checkpoint: 1,
            }],
        );
        let more: Vec<CombatEvent> = (0..10).map(|i| melee(50 + i as u64, 200 + i, 0)).collect();
        let r = feed(&mut ev, &more);
        assert_eq!(facts(&r).len(), 2, "6 receipts in all");
        assert_eq!(ev.receipt_count(), 6);
        // The hit tracker is bounded too.
        let mut ev = evaluator();
        let hits: Vec<CombatEvent> = (0..300).map(|i| hit(5, MoveId::Jab, i)).collect();
        let r = feed(&mut ev, &hits);
        assert_eq!(
            rejects(&r)
                .iter()
                .filter(|x| **x == RejectReason::Budget)
                .count(),
            300 - HIT_TRACK_CAP
        );
    }

    #[test]
    fn a_hit_that_did_nothing_scores_nothing() {
        let mut ev = evaluator();
        let glance = CombatEvent::Hit {
            tick: 5,
            move_id: MoveId::Jab,
            instance: 1,
            target: 1,
            damage: 0,
            health_left: 3,
            hit_stop: 0,
        };
        let r = feed(&mut ev, &[glance, hit(8, MoveId::Haymaker, 1)]);
        assert!(
            facts(&r).is_empty(),
            "a zero-damage hit is not a chain link"
        );
        assert_eq!(rejects(&r), vec![RejectReason::HarmlessContact]);
    }

    #[test]
    fn the_fresh_category_bonus_is_data_and_shipped_off() {
        assert_eq!(evaluator().tuning().scoring.fresh_category_bonus, 0);
        let mut ev = tuned(|t| t.scoring.fresh_category_bonus = 40);
        let r = feed(
            &mut ev,
            &[
                hit(10, MoveId::Jab, 1),
                hit(14, MoveId::Haymaker, 1),
                wall(20, 700, 2, Some(0)),
                body(24, 701, 9, 3, Some(0)),
            ],
        );
        let pts: Vec<u16> = facts(&r).iter().map(|f| f.awarded_points).collect();
        // The first category earns no bonus; each later fresh one earns 40.
        assert_eq!(pts, vec![70, 140, 140]);
    }

    // ----------------------------------------------------- presentation --

    #[test]
    fn presentation_has_no_authority_over_the_score() {
        // The same stream with every force tier a defeat can carry.
        let run = |force: ForceTier| {
            let mut ev = evaluator();
            let defeat = CombatEvent::EnemyDefeated {
                tick: 20,
                target: 5,
                cause: DefeatCause::ShoreBlock { player: 0 },
                force,
                instigator: None,
            };
            feed(&mut ev, &[hit(10, MoveId::Jab, 5), defeat]);
            ev.style_state_line()
        };
        let routine = run(ForceTier::Routine);
        assert_eq!(routine, run(ForceTier::Heavy));
        assert_eq!(routine, run(ForceTier::Catastrophic));
    }

    #[test]
    fn the_domain_reads_no_presentation_module() {
        // The scoring source never names gore, CINE, HUD, audience or audio
        // presentation: the dependency is one way, from combat facts to rewards.
        let forbidden = [
            ["death", "_present"].concat(),
            ["gore", "_"].concat(),
            ["crate::", "cine"].concat(),
            ["crate::", "hud"].concat(),
            ["crate::", "audio"].concat(),
            ["Audience", "State"].concat(),
            ["bevy", "::"].concat(),
        ];
        for (name, source) in [
            ("events", include_str!("events.rs")),
            ("spectacle", include_str!("spectacle.rs")),
            ("mod", include_str!("mod.rs")),
        ] {
            let production = source.split("#[cfg(test)]").next().unwrap();
            // The module docs may mention them; code lines may not.
            for line in production
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
            {
                for word in &forbidden {
                    assert!(
                        !line.contains(word.as_str()),
                        "{name}: `{word}` in `{line}`"
                    );
                }
            }
        }
    }

    // ------------------------------------------------------- determinism --

    /// A tiny seeded generator (xorshift64*), so the fixture is replay-stable.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }

        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    struct RunStats {
        facts: u32,
        eligible: u32,
        suppressed: u32,
        rejected: u32,
        scopes: u32,
    }

    struct Run {
        ev: SpectacleEvaluator,
        log: u64,
        stats: RunStats,
    }

    /// A seeded synthetic run: hits, defeats of every cause, wall slams, body
    /// contacts (some ram bowls), respawns, boss gates and restarts, with the
    /// authority of each hero flipping now and then.
    fn synthetic_run(seed: u64, events: usize) -> Run {
        const MOVES: [MoveId; 8] = [
            MoveId::Jab,
            MoveId::Haymaker,
            MoveId::PushKick,
            MoveId::Swat,
            MoveId::Pounce,
            MoveId::MagicMissile,
            MoveId::Stomp,
            MoveId::FollowKick,
        ];
        let mut rng = Rng(seed);
        let mut ev = evaluator();
        let mut sources = BOTH;
        let (mut tick, mut roll) = (1u64, 0u64);
        let mut log = Fnv::new();
        let mut stats = RunStats::default();
        for _ in 0..events {
            tick += rng.below(24);
            if rng.below(16) == 0 {
                sources = HeroSources::new(
                    if rng.below(2) == 0 {
                        SourceAuthority::Human
                    } else {
                        SourceAuthority::Companion
                    },
                    if rng.below(2) == 0 {
                        SourceAuthority::Human
                    } else {
                        SourceAuthority::Companion
                    },
                );
            }
            let target = rng.below(40) as u32;
            let hero = rng.below(5).min(2) as u32; // 2 is an unknown credit
            let event = match rng.below(14) {
                0..=4 => hit(tick, MOVES[rng.below(8) as usize], target),
                5 => melee(tick, target, hero),
                6 => shore(tick, target, hero),
                7 => blast(
                    tick,
                    target,
                    rng.below(4) as u32,
                    if hero == 2 { None } else { Some(hero) },
                ),
                8 => wall(tick, 1000 + roll as u32, target, Some(hero)),
                9 => {
                    roll += 1;
                    let launch = if rng.below(5) == 0 {
                        RAM_STAMP_BIT | roll as u32
                    } else {
                        2000 + roll as u32
                    };
                    body(tick, launch, rng.below(24) as u32, target, Some(hero))
                }
                10 if rng.below(20) == 0 => CombatEvent::Respawn {
                    tick,
                    checkpoint: 1,
                },
                11 if rng.below(20) == 0 => CombatEvent::BossEngaged { tick },
                12 if rng.below(40) == 0 => {
                    let restart = CombatEvent::Restart { tick, deaths: 1 };
                    tick = 0;
                    restart
                }
                _ => CombatEvent::GoblinTell {
                    tick,
                    goblin: target,
                },
            };
            for record in ev.observe(&event, sources) {
                match record {
                    RewardRecord::Fact(_) => stats.facts += 1,
                    RewardRecord::Eligible(_) => stats.eligible += 1,
                    RewardRecord::Suppressed { .. } => stats.suppressed += 1,
                    RewardRecord::Rejected { .. } => stats.rejected += 1,
                    RewardRecord::ScopeStarted { .. } => stats.scopes += 1,
                }
                for byte in format!("{record:?}").bytes() {
                    log.mix(u64::from(byte));
                }
            }
        }
        // Close on a scripted chain of one hero so the printed state is not just
        // the aftermath of a boundary.
        for event in full_chain(tick + 300, 500, 1) {
            for record in ev.observe(&event, sources) {
                for byte in format!("{record:?}").bytes() {
                    log.mix(u64::from(byte));
                }
            }
        }
        Run {
            ev,
            log: log.finish(),
            stats,
        }
    }

    #[test]
    fn a_fixed_seed_replays_to_the_same_records_and_state() {
        for seed in [1u64, 7, 0x00C0_FFEE] {
            let (a, b) = (synthetic_run(seed, 3000), synthetic_run(seed, 3000));
            assert_eq!(a.log, b.log, "seed {seed}: the record logs differ");
            assert_eq!(a.stats, b.stats);
            let (a, b) = (a.ev, b.ev);
            assert_eq!(a.digest(), b.digest());
            assert_eq!(a.style_state_line(), b.style_state_line());
            assert!(a.receipt_count() <= usize::from(a.tuning().scoring.receipt_cap));
            assert!(a.facts_this_scope() <= u32::from(a.tuning().scoring.scope_fact_budget));
        }
        let (one, two) = (synthetic_run(1, 3000), synthetic_run(2, 3000));
        assert_ne!(one.log, two.log, "different seeds must differ");
        let eligible: u32 = [1u64, 7, 0x00C0_FFEE]
            .iter()
            .map(|s| synthetic_run(*s, 3000).stats.eligible)
            .sum();
        assert!(eligible > 0, "the synthetic runs exercise the threshold");
    }

    // `records=` in the fixture hashes the Debug text of every record, so a new field on a record
    // (`helper_source`, EXT-AD-DRIVER-ATTRIB) moves it; the `REWARD_STYLE_STATE` lines (state and
    // digest) are unchanged.
    const FIXTURE: &str = include_str!("fixtures/reward_style_state_v1.txt");

    fn fixture_text() -> String {
        let mut out = String::new();
        for seed in [1u64, 7, 0x00C0_FFEE] {
            let run = synthetic_run(seed, 3000);
            let st = run.stats;
            out.push_str(&format!(
                "# seed={seed} events=3000 facts={} eligible={} suppressed={} rejected={} scopes={} records={:016x}\n",
                st.facts, st.eligible, st.suppressed, st.rejected, st.scopes, run.log
            ));
            out.push_str(&run.ev.style_state_line());
            out.push('\n');
        }
        out
    }

    #[test]
    fn the_versioned_reward_style_state_fixture_matches() {
        // Fails when the rules, the tuning or the line format change without
        // regenerating src/rewards/fixtures/reward_style_state_v1.txt (and
        // bumping REWARD_RULES_VERSION or REWARD_STYLE_STATE_VERSION).
        let actual = fixture_text();
        assert_eq!(
            FIXTURE, actual,
            "regenerate the fixture with the text below:\n{actual}"
        );
        assert!(
            FIXTURE
                .lines()
                .filter(|l| l.starts_with("REWARD_STYLE_STATE v1 "))
                .count()
                == 3
        );
        assert!(!FIXTURE.contains("AUDIENCE_STATE"));
    }
}
