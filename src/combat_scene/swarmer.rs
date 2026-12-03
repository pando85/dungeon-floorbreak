//! ENEMY-1: the swarmers, the Brood Guardian and the egg clutch as ENEMY-SLOT enemies, and the scene glue of
//! the `warren` (`docs/01-design/floor-01-remaining-enemies.md` sections 4 to 6 and 13). The domain is
//! [`crate::swarmer`]; this module is the adapters (one [`SlotEnemy`] each, three registry rows registered in
//! [`crate::scene_enemy::SLOT_KINDS`]) and the **warren yard**: the bookkeeping the scene, never an enemy,
//! owns (spec section 13, the Tuskling precedent):
//!
//! * the **spawn**: a due clutch pushes one swarmer into the slot when the room's living slot enemies
//!   (rats, swarmers, the guard and the clutch itself, once woken) number fewer than the room's
//!   `max_living`, and the clutch's spawn total is under its cap;
//! * the **scatter fan-out**: the tick's slot defeats of a swarmer, the guard or the clutch, the guard's wall
//!   impact, a goblin `WallSlam` and a blast scatter every swarmer in reach, in slot order, through the
//!   swarmers' own hook;
//! * the **separation**: after all slot steps a swarmer that stepped into a lower-ranked neighbour's
//!   personal space holds its previous x, so a crowd is order-stable.
//!
//! A state with no swarm enemy (every room but the warren) never runs any of it: the yard is disabled and
//! hashes nothing.

use super::CombatState;
use crate::combat::{CombatEvent, DefeatCause};
use crate::corridor::SceneSim;
use crate::prototype::Rect;
use crate::scene_enemy::{
    SlotBlast, SlotBuild, SlotContact, SlotDeathBody, SlotEnemy, SlotError, SlotHit, SlotHitResult,
    SlotOut, SlotStepCtx,
};
use crate::swarmer::{
    CLUTCH_ID_BASE, Clutch, ClutchSpawn, GUARD_ID_BASE, Guard, GuardHit, GuardSpawn, HitKind,
    SPAWN_ID_BASE, Scattered, SwarmAct, SwarmCtx, SwarmKind, SwarmStep, SwarmTuning, Swarmer,
    SwarmerSpawn, nearest_hero, spawn_id,
};

/// The registry keys (the roster kinds).
pub const SWARMER_KIND: &str = "swarmer";
pub const GUARD_KIND: &str = "swarm_guard";
pub const CLUTCH_KIND: &str = "swarm_clutch";

/// The death species keys.
pub const SWARMER_SPECIES: &str = "swarmer";
pub const GUARD_SPECIES: &str = "swarm_guard";
pub const CLUTCH_SPECIES: &str = "swarm_clutch";

/// The `HeroBlow` source index of a clutch spawn: above every roster index.
pub const SPAWN_SOURCE_INDEX_BASE: u16 = 0x100;

/// The clutch's break radius: the break's own scatter radius (spec section 6.2).
pub const CLUTCH_BREAK_RADIUS_PX: f32 = 96.0;

fn emit(out: &mut SlotOut, tick: u64, enemy: u32, step: &SwarmStep) {
    out.events.extend(
        step.acts
            .iter()
            .map(|&act| CombatEvent::Swarm { tick, enemy, act }),
    );
}

fn sctx<'a>(ctx: &'a SlotStepCtx<'a>) -> SwarmCtx<'a> {
    SwarmCtx {
        tick: ctx.tick,
        heroes: &ctx.heroes,
        solids: ctx.solids,
        walls: ctx.room.walls,
        view_x: ctx.view_x,
        token_free: ctx.token_free,
    }
}

fn entry_of<'a>(
    b: &'a SlotBuild<'_>,
    kind: &'static str,
) -> Result<&'a crate::encounter::RosterEntry, SlotError> {
    let enc = b.encounter.ok_or_else(|| SlotError::Build {
        kind,
        reason: format!("a {kind} builds from a sidecar roster"),
    })?;
    enc.roster
        .get(b.entry.index)
        .ok_or_else(|| SlotError::Build {
            kind,
            reason: format!("roster index {} is out of range", b.entry.index),
        })
}

fn index_of(b: &SlotBuild<'_>, kind: &'static str) -> Result<u16, SlotError> {
    u16::try_from(b.entry.index).map_err(|_| SlotError::Build {
        kind,
        reason: "more than 65535 roster entries".into(),
    })
}

// =================================================================== swarmer

/// One swarmer in the slot.
#[derive(Debug, Clone)]
pub struct SwarmerEnemy {
    swarmer: Swarmer,
    id: u32,
}

/// The registry builder of `swarmer` (a roster swarmer; a clutch builds its own spawns).
pub fn build_swarmer(b: &SlotBuild<'_>) -> Result<Box<dyn SlotEnemy>, SlotError> {
    let entry = entry_of(b, SWARMER_KIND)?;
    let index = index_of(b, SWARMER_KIND)?;
    let swarmer = Swarmer::new(
        SwarmTuning::active(),
        &SwarmerSpawn {
            source_index: index,
            x: b.entry.x,
            floor_y: b.room.floor_y,
            home: entry.home as f32,
            trigger_x: entry.trigger_x.map(|x| x as f32),
            delay_ticks: b.entry.delay_ticks,
            facing: entry.facing,
            emerging: false,
        },
    );
    Ok(Box::new(SwarmerEnemy {
        swarmer,
        id: SwarmKind::Swarmer.target_id(b.entry.index),
    }))
}

impl SwarmerEnemy {
    /// The domain machine (the presenter and the fixtures read it).
    pub fn swarmer(&self) -> &Swarmer {
        &self.swarmer
    }

    /// A clutch spawn: `ordinal` of clutch `clutch_index`, emerging at `x` and facing `facing`.
    pub fn spawned(
        clutch_index: u8,
        ordinal: u8,
        x: f32,
        floor_y: f32,
        home: f32,
        facing: i8,
    ) -> Self {
        let source_index =
            SPAWN_SOURCE_INDEX_BASE + u16::from(clutch_index) * 8 + u16::from(ordinal);
        Self {
            swarmer: Swarmer::new(
                SwarmTuning::active(),
                &SwarmerSpawn {
                    source_index,
                    x,
                    floor_y,
                    home,
                    trigger_x: None,
                    delay_ticks: 0,
                    facing,
                    emerging: true,
                },
            ),
            id: spawn_id(clutch_index, ordinal),
        }
    }

    /// Fixture hook: the enemy with its machine replaced.
    #[must_use]
    pub fn with_swarmer(mut self, swarmer: Swarmer) -> Self {
        self.swarmer = swarmer;
        self
    }

    fn react(
        &mut self,
        kind: HitKind,
        damage: u16,
        tick: u64,
        cause: impl FnOnce() -> CombatEvent,
        out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        let t = SwarmTuning::active();
        let outcome = self.swarmer.hit(t, kind, damage)?;
        if kind == HitKind::Swat {
            out.events.push(CombatEvent::Swarm {
                tick,
                enemy: self.id,
                act: SwarmAct::Stun,
            });
        }
        if outcome.defeated {
            out.events.push(cause());
        }
        Some(SlotHitResult {
            hp_left: outcome.hp_left,
            defeated: outcome.defeated,
        })
    }
}

impl SlotEnemy for SwarmerEnemy {
    fn kind(&self) -> &'static str {
        SWARMER_KIND
    }

    fn target_id(&self) -> u32 {
        self.id
    }

    fn box_clone(&self) -> Box<dyn SlotEnemy> {
        Box::new(self.clone())
    }

    fn alive(&self) -> bool {
        self.swarmer.alive()
    }

    fn hp(&self) -> u16 {
        self.swarmer.hp
    }

    fn hurt_rects(&self) -> Vec<Rect> {
        self.swarmer
            .hurtbox(SwarmTuning::active())
            .into_iter()
            .collect()
    }

    fn contact_rect(&self) -> Option<Rect> {
        self.swarmer.hurtbox(SwarmTuning::active())
    }

    fn holds_token(&self) -> bool {
        self.swarmer.holds_token()
    }

    fn death_body(&self) -> Option<SlotDeathBody> {
        Some(SlotDeathBody {
            x: self.swarmer.x,
            ground_y: self.swarmer.foot_y,
            facing: self.swarmer.facing,
            species: SWARMER_SPECIES,
        })
    }

    fn step(&mut self, ctx: &SlotStepCtx<'_>, out: &mut SlotOut) {
        if !self.alive() {
            return;
        }
        let mut step = SwarmStep::default();
        self.swarmer
            .step(SwarmTuning::active(), &sctx(ctx), &mut step);
        emit(out, ctx.tick, self.id, &step);
        out.tell_started |= step.tell_started;
        out.blows.extend(step.blows);
    }

    fn apply_hit(&mut self, hit: &SlotHit, tick: u64, out: &mut SlotOut) -> Option<SlotHitResult> {
        let (id, h) = (self.id, *hit);
        let kind = HitKind::of(hit.source);
        if hit.damage == 0 && kind != HitKind::Swat {
            return None;
        }
        self.react(kind, hit.damage, tick, || h.defeat_event(tick, id), out)
    }

    fn apply_blast(
        &mut self,
        blast: &SlotBlast,
        tick: u64,
        out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        let damage = u16::from(blast.charge.profile.boss_damage);
        if damage == 0 {
            return None;
        }
        let (id, b) = (self.id, *blast);
        self.react(
            HitKind::Blast,
            damage,
            tick,
            || CombatEvent::enemy_defeated(tick, id, b.cause(), b.charge.owner, None),
            out,
        )
    }

    fn apply_contact(
        &mut self,
        contact: &SlotContact,
        tick: u64,
        out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        if !self.alive() || contact.speed < crate::combat_scene::rat::CONTACT_MIN_PX_S {
            return None;
        }
        let (id, instigator) = (self.id, contact.instigator);
        self.react(
            HitKind::Melee,
            1,
            tick,
            || CombatEvent::enemy_defeated(tick, id, DefeatCause::Melee, instigator, None),
            out,
        )
    }

    fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        mix(0x5357_524d_0002);
        mix(u64::from(self.id));
        self.swarmer.mix_into(mix);
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

// ===================================================================== guard

/// The Brood Guardian in the slot.
#[derive(Debug, Clone)]
pub struct GuardEnemy {
    guard: Guard,
    id: u32,
}

/// The registry builder of `swarm_guard`.
pub fn build_guard(b: &SlotBuild<'_>) -> Result<Box<dyn SlotEnemy>, SlotError> {
    let entry = entry_of(b, GUARD_KIND)?;
    let index = index_of(b, GUARD_KIND)?;
    let guard = Guard::new(
        SwarmTuning::active(),
        &GuardSpawn {
            index,
            x: b.entry.x,
            floor_y: b.room.floor_y,
            home: entry.home as f32,
            trigger_x: entry.trigger_x.map(|x| x as f32),
            delay_ticks: b.entry.delay_ticks,
            facing: entry.facing,
        },
    );
    Ok(Box::new(GuardEnemy {
        guard,
        id: SwarmKind::Guard.target_id(b.entry.index),
    }))
}

impl GuardEnemy {
    /// The domain machine (the presenter and the fixtures read it).
    pub fn guard(&self) -> &Guard {
        &self.guard
    }

    /// Fixture hook: the enemy with its machine replaced.
    #[must_use]
    pub fn with_guard(mut self, guard: Guard) -> Self {
        self.guard = guard;
        self
    }

    fn landed(
        &mut self,
        landed: GuardHit,
        tick: u64,
        cause: impl FnOnce() -> CombatEvent,
        out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        let mut step = SwarmStep::default();
        let outcome = self
            .guard
            .hit(SwarmTuning::active(), tick, landed, &mut step)?;
        emit(out, tick, self.id, &step);
        if outcome.defeated {
            out.events.push(cause());
        }
        Some(SlotHitResult {
            hp_left: outcome.hp_left,
            defeated: outcome.defeated,
        })
    }
}

impl SlotEnemy for GuardEnemy {
    fn kind(&self) -> &'static str {
        GUARD_KIND
    }

    fn target_id(&self) -> u32 {
        self.id
    }

    fn box_clone(&self) -> Box<dyn SlotEnemy> {
        Box::new(self.clone())
    }

    fn alive(&self) -> bool {
        self.guard.alive()
    }

    fn hp(&self) -> u16 {
        self.guard.hp
    }

    fn hurt_rects(&self) -> Vec<Rect> {
        self.guard
            .hurtbox(SwarmTuning::active())
            .into_iter()
            .collect()
    }

    fn death_body(&self) -> Option<SlotDeathBody> {
        Some(SlotDeathBody {
            x: self.guard.x,
            ground_y: self.guard.foot_y,
            facing: self.guard.facing,
            species: GUARD_SPECIES,
        })
    }

    fn step(&mut self, ctx: &SlotStepCtx<'_>, out: &mut SlotOut) {
        if !self.alive() {
            return;
        }
        let mut step = SwarmStep::default();
        self.guard
            .step(SwarmTuning::active(), &sctx(ctx), &mut step);
        emit(out, ctx.tick, self.id, &step);
        out.blows.extend(step.blows);
        if let Some(impact) = step.wall_impact
            && impact.defeated
        {
            // A wall impact kill is the kicker's: Melee, heavy by the kick that slid it.
            out.events.push(CombatEvent::enemy_defeated(
                ctx.tick,
                self.id,
                DefeatCause::Melee,
                Some(impact.player),
                impact.spec,
            ));
        }
    }

    fn apply_hit(&mut self, hit: &SlotHit, tick: u64, out: &mut SlotOut) -> Option<SlotHitResult> {
        let (id, h) = (self.id, *hit);
        let landed = GuardHit {
            kind: HitKind::of(hit.source),
            damage: hit.damage,
            way: hit.facing,
            player: hit.player,
            spec: Some(hit.spec),
        };
        self.landed(landed, tick, || h.defeat_event(tick, id), out)
    }

    fn apply_blast(
        &mut self,
        blast: &SlotBlast,
        tick: u64,
        out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        let damage = u16::from(blast.charge.profile.boss_damage);
        if damage == 0 {
            return None;
        }
        let (id, b) = (self.id, *blast);
        let landed = GuardHit {
            kind: HitKind::Blast,
            damage,
            way: blast.away,
            player: blast.charge.owner.unwrap_or(0),
            spec: None,
        };
        self.landed(
            landed,
            tick,
            || CombatEvent::enemy_defeated(tick, id, b.cause(), b.charge.owner, None),
            out,
        )
    }

    /// A launched body deals the guard no damage and no flinch (spec section 5.3).
    fn apply_contact(
        &mut self,
        _contact: &SlotContact,
        _tick: u64,
        _out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        None
    }

    fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        mix(0x4752_4452_0002);
        mix(u64::from(self.id));
        self.guard.mix_into(mix);
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

// =================================================================== clutch

/// The egg clutch in the slot.
#[derive(Debug, Clone)]
pub struct ClutchEnemy {
    clutch: Clutch,
    id: u32,
}

/// The registry builder of `swarm_clutch`.
pub fn build_clutch(b: &SlotBuild<'_>) -> Result<Box<dyn SlotEnemy>, SlotError> {
    let entry = entry_of(b, CLUTCH_KIND)?;
    let index = index_of(b, CLUTCH_KIND)?;
    let enc = b.encounter.expect("checked by entry_of");
    let clutch_index = enc.roster[..b.entry.index]
        .iter()
        .filter(|r| r.kind == crate::encounter::RosterKind::Swarm(SwarmKind::Clutch))
        .count();
    let clutch_index = u8::try_from(clutch_index).map_err(|_| SlotError::Build {
        kind: CLUTCH_KIND,
        reason: "more than 255 clutches".into(),
    })?;
    let clutch = Clutch::new(
        SwarmTuning::active(),
        &ClutchSpawn {
            index,
            clutch_index,
            x: b.entry.x,
            floor_y: b.room.floor_y,
            trigger_x: entry.trigger_x.map(|x| x as f32),
            delay_ticks: b.entry.delay_ticks,
            max_living: enc.max_living,
        },
    );
    Ok(Box::new(ClutchEnemy {
        clutch,
        id: SwarmKind::Clutch.target_id(b.entry.index),
    }))
}

impl ClutchEnemy {
    /// The domain machine (the presenter and the fixtures read it).
    pub fn clutch(&self) -> &Clutch {
        &self.clutch
    }

    /// Fixture hook: the enemy with its machine replaced.
    #[must_use]
    pub fn with_clutch(mut self, clutch: Clutch) -> Self {
        self.clutch = clutch;
        self
    }

    fn landed(
        &mut self,
        kind: HitKind,
        damage: u16,
        tick: u64,
        cause: impl FnOnce() -> CombatEvent,
        out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        let mut step = SwarmStep::default();
        let outcome = self.clutch.hit(tick, kind, damage, &mut step)?;
        emit(out, tick, self.id, &step);
        if outcome.defeated {
            out.events.push(cause());
        }
        Some(SlotHitResult {
            hp_left: outcome.hp_left,
            defeated: outcome.defeated,
        })
    }
}

impl SlotEnemy for ClutchEnemy {
    fn kind(&self) -> &'static str {
        CLUTCH_KIND
    }

    fn target_id(&self) -> u32 {
        self.id
    }

    fn box_clone(&self) -> Box<dyn SlotEnemy> {
        Box::new(self.clone())
    }

    fn alive(&self) -> bool {
        self.clutch.alive()
    }

    fn hp(&self) -> u16 {
        self.clutch.hp
    }

    fn hurt_rects(&self) -> Vec<Rect> {
        self.clutch
            .hurtbox(SwarmTuning::active())
            .into_iter()
            .collect()
    }

    fn death_body(&self) -> Option<SlotDeathBody> {
        Some(SlotDeathBody {
            x: self.clutch.x,
            ground_y: self.clutch.foot_y,
            facing: 1,
            species: CLUTCH_SPECIES,
        })
    }

    fn step(&mut self, ctx: &SlotStepCtx<'_>, out: &mut SlotOut) {
        if !self.alive() {
            return;
        }
        let mut step = SwarmStep::default();
        self.clutch
            .step(SwarmTuning::active(), &sctx(ctx), &mut step);
        emit(out, ctx.tick, self.id, &step);
    }

    fn apply_hit(&mut self, hit: &SlotHit, tick: u64, out: &mut SlotOut) -> Option<SlotHitResult> {
        let (id, h) = (self.id, *hit);
        self.landed(
            HitKind::of(hit.source),
            hit.damage,
            tick,
            || h.defeat_event(tick, id),
            out,
        )
    }

    fn apply_blast(
        &mut self,
        blast: &SlotBlast,
        tick: u64,
        out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        let damage = u16::from(blast.charge.profile.boss_damage);
        if damage == 0 {
            return None;
        }
        let (id, b) = (self.id, *blast);
        self.landed(
            HitKind::Blast,
            damage,
            tick,
            || CombatEvent::enemy_defeated(tick, id, b.cause(), b.charge.owner, None),
            out,
        )
    }

    /// A launched body has no effect on the clutch.
    fn apply_contact(
        &mut self,
        _contact: &SlotContact,
        _tick: u64,
        _out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        None
    }

    fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        mix(0x434c_5443_0002);
        mix(u64::from(self.id));
        self.clutch.mix_into(mix);
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

// ================================================================== the yard

/// The warren's scene bookkeeping. Disabled (and unhashed) until a swarm enemy is installed in the slot.
#[derive(Debug, Clone, Default)]
pub(super) struct SwarmYard {
    /// A swarm enemy is in the slot.
    enabled: bool,
    /// How many of the combat log's events the fan-out has read.
    cursor: usize,
}

impl SwarmYard {
    pub(super) fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        if !self.enabled {
            return;
        }
        mix(0x5357_5944_0001); // "SWYD"
        mix(self.cursor as u64);
    }
}

/// Whether a slot enemy is a swarm kind.
fn is_swarm_kind(kind: &str) -> bool {
    SwarmKind::from_kind(kind).is_some()
}

/// A stimulus that scatters the swarmers in reach: the point and the radius in px.
#[derive(Debug, Clone, Copy)]
struct Stimulus {
    x: f32,
    radius: f32,
}

impl CombatState {
    /// Called once the slot is installed: turn the yard on when a swarm kind is in it.
    pub(super) fn swarm_detect(&mut self) {
        self.swarm.enabled = self.slot.enemies.iter().any(|e| is_swarm_kind(e.kind()));
        self.swarm.cursor = self.events.len();
    }

    /// A new attempt: the yard reads the log from here on.
    pub(super) fn swarm_reset(&mut self) {
        self.swarm.cursor = self.events.len();
    }

    /// A checkpoint respawn: the swarmers a clutch pushed into the room leave with it (the clutch is back at
    /// its spawn state with no spawn counted).
    pub(super) fn swarm_respawn(&mut self) {
        if !self.swarm.enabled {
            return;
        }
        self.slot
            .enemies
            .retain(|e| !(e.target_id() >= SPAWN_ID_BASE && e.target_id() < GUARD_ID_BASE));
        self.swarm.cursor = self.events.len();
    }

    /// The living enemies of the warren (woken and alive): the cap the clutch spawns under.
    pub fn swarm_living(&self) -> usize {
        self.slot
            .enemies
            .iter()
            .filter(|e| swarm_awake(e.as_ref()))
            .count()
    }

    /// The swarmers in the slot (alive or not), for the presenter and the fixtures.
    pub fn swarmers(&self) -> impl Iterator<Item = (u32, &Swarmer)> {
        self.slot.enemies.iter().filter_map(|e| {
            let any = e.as_any()?;
            any.downcast_ref::<SwarmerEnemy>()
                .map(|s| (s.id, &s.swarmer))
        })
    }

    /// One tick of the warren's scene half, after the slot step: the scatter fan-out, the separation and the
    /// clutch spawn.
    pub(super) fn step_swarm(&mut self, scene: &SceneSim, tick: u64) {
        if !self.swarm.enabled {
            return;
        }
        let t = SwarmTuning::active();
        let heroes = self.slot_hero_views(scene);
        // ---- the scatter stimuli of the events since the last read
        let mut stimuli: Vec<Stimulus> = Vec::new();
        for event in &self.events[self.swarm.cursor.min(self.events.len())..] {
            match *event {
                CombatEvent::EnemyDefeated { target, .. } => {
                    let radius = match target {
                        id if (CLUTCH_ID_BASE..crate::swarmer::ID_BLOCK_END).contains(&id) => {
                            Some(CLUTCH_BREAK_RADIUS_PX)
                        }
                        id if (GUARD_ID_BASE..CLUTCH_ID_BASE).contains(&id) => {
                            Some(f32::from(t.swarmer.scatter_ally_px))
                        }
                        id if (crate::swarmer::SWARMER_ID_BASE..GUARD_ID_BASE).contains(&id) => {
                            Some(f32::from(t.swarmer.scatter_ally_px))
                        }
                        _ => None,
                    };
                    if let (Some(radius), Some(body)) = (radius, self.slot_death_body(target)) {
                        stimuli.push(Stimulus { x: body.x, radius });
                    }
                }
                CombatEvent::Swarm {
                    act: SwarmAct::GuardWallImpact { x },
                    ..
                } => stimuli.push(Stimulus {
                    x: x as f32,
                    radius: f32::from(t.swarmer.scatter_slam_px),
                }),
                CombatEvent::WallSlam { goblin, .. } => {
                    if let Some(g) = self.enemies.get(goblin as usize) {
                        stimuli.push(Stimulus {
                            x: g.x,
                            radius: f32::from(t.swarmer.scatter_slam_px),
                        });
                    }
                }
                _ => {}
            }
        }
        // ---- fan out, in slot order
        for stimulus in stimuli {
            self.swarm_scatter_all(&heroes, stimulus.x, stimulus.radius, tick);
        }
        // ---- separation: a higher-ranked walker holds its previous x when it stepped into a lower one
        self.swarm_separate(t);
        // ---- the clutch spawns
        self.swarm_spawns(&heroes, tick);
        self.swarm.cursor = self.events.len();
    }

    /// A blast went off at `centre`: every swarmer within `outer_radius + scatter_blast_extra_px` scatters (the
    /// ones in reach of the blast are hit first by `apply_blast`).
    pub(super) fn swarm_blast_scatter(
        &mut self,
        scene: &SceneSim,
        centre_x: f32,
        outer_radius: f32,
        tick: u64,
    ) {
        if !self.swarm.enabled {
            return;
        }
        let radius = outer_radius + f32::from(SwarmTuning::active().swarmer.scatter_blast_extra_px);
        let heroes = self.slot_hero_views(scene);
        self.swarm_scatter_all(&heroes, centre_x, radius, tick);
        self.swarm.cursor = self.events.len();
    }

    fn swarm_scatter_all(
        &mut self,
        heroes: &[crate::boss::HeroView; 2],
        from_x: f32,
        radius: f32,
        tick: u64,
    ) {
        let t = SwarmTuning::active();
        let mut logged: Vec<(u32, SwarmAct)> = Vec::new();
        for enemy in &mut self.slot.enemies {
            let id = enemy.target_id();
            let Some(sw) = enemy
                .as_any_mut()
                .and_then(|a| a.downcast_mut::<SwarmerEnemy>())
            else {
                continue;
            };
            if !sw.swarmer.alive() || (sw.swarmer.x - from_x).abs() > radius {
                continue;
            }
            let hero_x = nearest_hero(heroes, sw.swarmer.x).map(|h| h.x);
            if sw.swarmer.scatter(t, from_x, hero_x) == Scattered::Started {
                logged.push((
                    id,
                    SwarmAct::Scatter {
                        from_x: from_x as i32,
                    },
                ));
            }
        }
        for (enemy, act) in logged {
            self.log(CombatEvent::Swarm { tick, enemy, act });
        }
    }

    fn swarm_separate(&mut self, t: &SwarmTuning) {
        let sep = f32::from(t.swarmer.separation_px);
        // (id, x) of every live swarmer, then the walkers in ascending id: a walker that stepped into a
        // lower-id neighbour's personal space holds its previous x (the lower id holds, the other waits).
        let mut all: Vec<(u32, f32)> = self
            .swarmers()
            .filter(|(_, s)| s.alive())
            .map(|(id, s)| (id, s.x))
            .collect();
        all.sort_by_key(|&(id, _)| id);
        for k in 0..all.len() {
            let (id, now) = all[k];
            let Some(index) = self.slot.index_of(id) else {
                continue;
            };
            let Some(sw) = self.slot.enemies[index]
                .as_any_mut()
                .and_then(|a| a.downcast_mut::<SwarmerEnemy>())
            else {
                continue;
            };
            if !sw.swarmer.is_walker() {
                continue;
            }
            let prev = sw.swarmer.prev_x();
            let moved_closer = all[..k]
                .iter()
                .any(|&(_, ox)| (now - ox).abs() < sep && (now - ox).abs() < (prev - ox).abs());
            if moved_closer {
                sw.swarmer.hold_at(prev);
                all[k].1 = prev;
            }
        }
    }

    fn swarm_spawns(&mut self, heroes: &[crate::boss::HeroView; 2], tick: u64) {
        let t = SwarmTuning::active();
        let mut living = self.swarm_living();
        let mut spawns: Vec<SwarmerEnemy> = Vec::new();
        let mut events: Vec<CombatEvent> = Vec::new();
        for enemy in &mut self.slot.enemies {
            let id = enemy.target_id();
            let Some(c) = enemy
                .as_any_mut()
                .and_then(|a| a.downcast_mut::<ClutchEnemy>())
            else {
                continue;
            };
            if !c.clutch.may_spawn(t, living) {
                continue;
            }
            let toward = nearest_hero(heroes, c.clutch.x)
                .map_or(1, |h| if h.x >= c.clutch.x { 1 } else { -1 });
            let ordinal = c.clutch.mark_spawned(tick);
            let x = c.clutch.x + f32::from(toward) * f32::from(t.swarm_clutch.spawn_dx_px);
            spawns.push(SwarmerEnemy::spawned(
                c.clutch.clutch_index(),
                ordinal,
                x,
                c.clutch.foot_y,
                c.clutch.x,
                toward,
            ));
            events.push(CombatEvent::Swarm {
                tick,
                enemy: id,
                act: SwarmAct::ClutchSpawn { ordinal },
            });
            living += 1;
        }
        for e in events {
            self.log(e);
        }
        for s in spawns {
            // The spawn takes the first id of its row: an id already in the slot is a bug, never a silent drop.
            debug_assert!(self.slot.index_of(s.id).is_none());
            self.slot.enemies.push(Box::new(s));
        }
    }
}

/// Woken and alive, for the cap.
fn swarm_awake(e: &dyn SlotEnemy) -> bool {
    let Some(any) = e.as_any() else {
        return false;
    };
    if let Some(r) = any.downcast_ref::<super::rat::RatEnemy>() {
        return r.rat().awake();
    }
    if let Some(s) = any.downcast_ref::<SwarmerEnemy>() {
        return s.swarmer.awake();
    }
    if let Some(g) = any.downcast_ref::<GuardEnemy>() {
        return g.guard.awake();
    }
    if let Some(c) = any.downcast_ref::<ClutchEnemy>() {
        return c.clutch.awake();
    }
    false
}

#[cfg(test)]
mod tests;
