//! ENEMY-1: the Dungeon Rat as an ENEMY-SLOT enemy
//! (`docs/01-design/floor-01-remaining-enemies.md` section 3). The domain is [`crate::rat`]; this module is
//! the adapter: one [`SlotEnemy`] and the registry row ([`build`], registered in
//! [`crate::scene_enemy::SLOT_KINDS`]).
//!
//! * a rat's target id is [`crate::swarmer::RAT_ID_BASE`] plus its roster index and its `HeroBlow` source is
//!   [`crate::swarmer::blow_source`] of the roster index;
//! * it never supplies the `boss` feed;
//! * a hit goes through the domain's reaction table: any damaging hit defeats it (a jab or a haymaker never
//!   reaches its 12 px body), a swat flips it for 30 ticks with no damage, a blast with boss damage defeats it
//!   (cause `Explosion`), a launched body at 120 px/s or more defeats it (cause `Melee`, credited to the
//!   instigator).

use crate::combat::{CombatEvent, DefeatCause};
use crate::prototype::Rect;
use crate::rat::{Rat, RatSpawn};
use crate::scene_enemy::{
    HitSource, SlotBlast, SlotBuild, SlotContact, SlotDeathBody, SlotEnemy, SlotError, SlotHit,
    SlotHitResult, SlotOut, SlotStepCtx,
};
use crate::swarmer::{HitKind, SwarmCtx, SwarmKind, SwarmStep, SwarmTuning};

/// The registry key (the roster kind).
pub const KIND: &str = "rat";

/// The species key of the death profile.
pub const SPECIES: &str = "rat";

/// A launched body this fast (px/s) defeats a rat.
pub const CONTACT_MIN_PX_S: f32 = 120.0;

/// One rat in the slot.
#[derive(Debug, Clone)]
pub struct RatEnemy {
    rat: Rat,
    id: u32,
}

/// The registry builder of `rat`.
pub fn build(b: &SlotBuild<'_>) -> Result<Box<dyn SlotEnemy>, SlotError> {
    let enc = b.encounter.ok_or_else(|| SlotError::Build {
        kind: KIND,
        reason: "a rat builds from a sidecar roster".into(),
    })?;
    let entry = enc
        .roster
        .get(b.entry.index)
        .ok_or_else(|| SlotError::Build {
            kind: KIND,
            reason: format!("roster index {} is out of range", b.entry.index),
        })?;
    let index = u16::try_from(b.entry.index).map_err(|_| SlotError::Build {
        kind: KIND,
        reason: "more than 65535 roster entries".into(),
    })?;
    let rat = Rat::new(
        SwarmTuning::active(),
        &RatSpawn {
            index,
            x: b.entry.x,
            floor_y: b.room.floor_y,
            home: entry.home as f32,
            trigger_x: entry.trigger_x.map(|x| x as f32),
            delay_ticks: b.entry.delay_ticks,
            facing: entry.facing,
            corridor: entry.corridor.map(|(a, b)| (a as f32, b as f32)),
        },
    );
    Ok(Box::new(RatEnemy {
        rat,
        id: SwarmKind::Rat.target_id(b.entry.index),
    }))
}

impl RatEnemy {
    /// The domain machine (the presenter and the fixtures read it).
    pub fn rat(&self) -> &Rat {
        &self.rat
    }

    /// Fixture hook: the enemy with its machine replaced.
    #[must_use]
    pub fn with_rat(mut self, rat: Rat) -> Self {
        self.rat = rat;
        self
    }

    fn emit(&self, out: &mut SlotOut, tick: u64, step: &SwarmStep) {
        out.events
            .extend(step.acts.iter().map(|&act| CombatEvent::Swarm {
                tick,
                enemy: self.id,
                act,
            }));
    }

    fn react(
        &mut self,
        kind: HitKind,
        damage: u16,
        cause: impl FnOnce() -> CombatEvent,
        out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        let outcome = self.rat.hit(SwarmTuning::active(), kind, damage)?;
        if outcome.defeated {
            out.events.push(cause());
        }
        Some(SlotHitResult {
            hp_left: outcome.hp_left,
            defeated: outcome.defeated,
        })
    }
}

impl SlotEnemy for RatEnemy {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn target_id(&self) -> u32 {
        self.id
    }

    fn box_clone(&self) -> Box<dyn SlotEnemy> {
        Box::new(self.clone())
    }

    fn alive(&self) -> bool {
        self.rat.alive()
    }

    fn hp(&self) -> u16 {
        self.rat.hp
    }

    fn hurt_rects(&self) -> Vec<Rect> {
        self.rat
            .hurtbox(SwarmTuning::active())
            .into_iter()
            .collect()
    }

    /// A launched body meets the same body (`apply_contact`).
    fn contact_rect(&self) -> Option<Rect> {
        self.rat.hurtbox(SwarmTuning::active())
    }

    fn holds_token(&self) -> bool {
        self.rat.holds_token()
    }

    fn death_body(&self) -> Option<SlotDeathBody> {
        Some(SlotDeathBody {
            x: self.rat.x,
            ground_y: self.rat.foot_y,
            facing: self.rat.facing,
            species: SPECIES,
        })
    }

    fn step(&mut self, ctx: &SlotStepCtx<'_>, out: &mut SlotOut) {
        if !self.alive() {
            return;
        }
        let sctx = SwarmCtx {
            tick: ctx.tick,
            heroes: &ctx.heroes,
            solids: ctx.solids,
            walls: ctx.room.walls,
            view_x: ctx.view_x,
            token_free: ctx.token_free,
        };
        let mut step = SwarmStep::default();
        self.rat.step(SwarmTuning::active(), &sctx, &mut step);
        self.emit(out, ctx.tick, &step);
        out.tell_started |= step.tell_started;
        out.blows.extend(step.blows);
    }

    fn apply_hit(&mut self, hit: &SlotHit, tick: u64, out: &mut SlotOut) -> Option<SlotHitResult> {
        let (id, h) = (self.id, *hit);
        let kind = HitKind::of(hit.source);
        // A hit of no damage is only a swat.
        if hit.damage == 0 && !matches!(hit.source, HitSource::DonutSwat) {
            return None;
        }
        self.react(kind, hit.damage, || h.defeat_event(tick, id), out)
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
        if !self.alive() || contact.speed < CONTACT_MIN_PX_S {
            return None;
        }
        let (id, instigator) = (self.id, contact.instigator);
        self.react(
            HitKind::Melee,
            1,
            || CombatEvent::enemy_defeated(tick, id, DefeatCause::Melee, instigator, None),
            out,
        )
    }

    fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        mix(0x5241_5453_0002);
        mix(u64::from(self.id));
        self.rat.mix_into(mix);
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

#[cfg(test)]
mod tests;
