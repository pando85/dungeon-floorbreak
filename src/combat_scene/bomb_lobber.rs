//! ENEMY-2: the Goblin Bomb Bard as an ENEMY-SLOT enemy, and the scene glue of its bomb
//! (`docs/01-design/floor-01-remaining-enemies.md` sections 7 and 13). The domain is [`crate::bomb_lobber`];
//! this module is the adapter (one [`SlotEnemy`] and the registry row, [`build`], registered in
//! [`crate::scene_enemy::SLOT_KINDS`]) and the **bomb yard**: the bookkeeping the scene, never an enemy, owns
//! (the Tuskling precedent):
//!
//! * the bomb is a [`BlastCharge`] of the scene's charge list with the enemy profile (it hurts heroes only: an
//!   enemy, a prop, a charge or a structure ignores it, so it never kills its own side and never chains) and
//!   the append-only owner kind [`OwnerKind::Enemy`]. Each Bard owns **one reserved charge slot** after the
//!   thrown-charge slot, so the charge list never grows past it and the thrown-charge slot index is unchanged;
//! * it flies and lands by the thrown stick's rules ([`crate::thrown_charge::step_stick_point`]), burns a
//!   90 tick fuse from the tick it leaves the hand and never detonates on contact;
//! * a push kick or an air kick whose active box overlaps the bomb's kick box returns it: the charge becomes the
//!   hero charge (the thrown stick's profile, [`OwnerKind::Returned`]), owned by the kicker, and flies off the
//!   kick. One return per bomb; the fuse never resets; a returned bomb is never a chain source.
//!
//! A state with no Bard (every room but the yard) never runs any of it: the yard is disabled and hashes
//! nothing.

use super::CombatState;
use crate::blast::{BlastCharge, OwnerKind};
use crate::bomb_lobber::{
    BARD_ID_BASE, BOMB_LOBBER_SOURCE, Bard, BardHit, BardSpawn, BombLaunch, YardKind, YardStep,
    YardTuning,
};
use crate::carl_prog::CarlProgTuning;
use crate::combat::{CombatEvent, DefeatCause, MoveId};
use crate::corridor::SceneSim;
use crate::prototype::Rect;
use crate::scene_enemy::{
    SlotBlast, SlotBuild, SlotContact, SlotDeathBody, SlotEnemy, SlotError, SlotHit, SlotHitResult,
    SlotOut, SlotStepCtx,
};
use crate::swarmer::{HitKind, SwarmCtx};
use crate::thrown_charge::{Stick, blast_profile, step_stick_point};

/// The registry key (the roster kind).
pub const KIND: &str = "bomb_lobber";

/// The species key of the death profile.
pub const SPECIES: &str = "bomb_lobber";

fn emit(out: &mut SlotOut, tick: u64, enemy: u32, step: &YardStep) {
    out.events.extend(
        step.acts
            .iter()
            .map(|&act| CombatEvent::Yard { tick, enemy, act }),
    );
}

/// One Bomb Bard in the slot.
#[derive(Debug, Clone)]
pub struct BombLobberEnemy {
    bard: Bard,
    id: u32,
    /// A bomb the Bard asked for on its last step: the scene's bomb yard takes it right after the slot step.
    pending: Option<BombLaunch>,
}

/// The registry builder of `bomb_lobber`.
pub fn build(b: &SlotBuild<'_>) -> Result<Box<dyn SlotEnemy>, SlotError> {
    let enc = b.encounter.ok_or_else(|| SlotError::Build {
        kind: KIND,
        reason: "a bomb_lobber builds from a sidecar roster".into(),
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
    let bard = Bard::new(
        YardTuning::active(),
        &BardSpawn {
            index,
            x: b.entry.x,
            floor_y: b.room.floor_y,
            home: entry.home as f32,
            trigger_x: entry.trigger_x.map(|x| x as f32),
            delay_ticks: b.entry.delay_ticks,
            facing: entry.facing,
        },
    );
    Ok(Box::new(BombLobberEnemy {
        bard,
        id: YardKind::Bard.target_id(b.entry.index),
        pending: None,
    }))
}

impl BombLobberEnemy {
    /// The domain machine (the presenter and the fixtures read it).
    pub fn bard(&self) -> &Bard {
        &self.bard
    }

    /// Fixture hook: the enemy with its machine replaced.
    #[must_use]
    pub fn with_bard(mut self, bard: Bard) -> Self {
        self.bard = bard;
        self
    }

    fn landed(
        &mut self,
        landed: BardHit,
        tick: u64,
        cause: impl FnOnce() -> CombatEvent,
        out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        let mut step = YardStep::default();
        let outcome = self
            .bard
            .hit(YardTuning::active(), tick, landed, &mut step)?;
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

impl SlotEnemy for BombLobberEnemy {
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
        self.bard.alive()
    }

    fn hp(&self) -> u16 {
        self.bard.hp
    }

    fn hurt_rects(&self) -> Vec<Rect> {
        self.bard
            .hurtbox(YardTuning::active())
            .into_iter()
            .collect()
    }

    /// A launched body meets the same body (`apply_contact`).
    fn contact_rect(&self) -> Option<Rect> {
        self.bard.hurtbox(YardTuning::active())
    }

    fn death_body(&self) -> Option<SlotDeathBody> {
        Some(SlotDeathBody {
            x: self.bard.x,
            ground_y: self.bard.foot_y,
            facing: self.bard.facing,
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
        let mut step = YardStep::default();
        self.bard.step(YardTuning::active(), &sctx, &mut step);
        emit(out, ctx.tick, self.id, &step);
        if let Some(launch) = step.throw {
            self.pending = Some(launch);
        }
        if let Some(impact) = step.wall_impact
            && impact.defeated
        {
            // A wall impact kill is the kicker's: Melee, heavy by the kick that knocked it.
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
        let landed = BardHit {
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
        // Its own unreturned bomb never reaches it (profile `boss_damage` 0); a returned one (4) kills it.
        let damage = u16::from(blast.charge.profile.boss_damage);
        if damage == 0 {
            return None;
        }
        let (id, b) = (self.id, *blast);
        let landed = BardHit {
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

    /// A launched body at the contact speed or more: 1 damage and a flinch (spec section 7.4).
    fn apply_contact(
        &mut self,
        contact: &SlotContact,
        tick: u64,
        out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        if !self.alive() || contact.speed < YardTuning::active().bomb_lobber.contact_min_px_s {
            return None;
        }
        let (id, instigator) = (self.id, contact.instigator);
        let landed = BardHit {
            kind: HitKind::Melee,
            damage: 1,
            way: contact.push,
            player: instigator.unwrap_or(0),
            spec: None,
        };
        self.landed(
            landed,
            tick,
            || CombatEvent::enemy_defeated(tick, id, DefeatCause::Melee, instigator, None),
            out,
        )
    }

    fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        mix(0x424F_4D42_0002);
        mix(u64::from(self.id));
        self.bard.mix_into(mix);
        match self.pending {
            Some(l) => {
                mix(1);
                mix(u64::from(l.x.to_bits()));
                mix(u64::from(l.y.to_bits()));
            }
            None => mix(0),
        }
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

// ================================================================== the yard

/// One Bard's reserved charge slot and the bomb in it.
#[derive(Debug, Clone)]
struct BombSlot {
    /// The Bard's slot target id.
    bard: u32,
    /// The index of its charge in the scene's charge list.
    charge: usize,
    /// The live bomb's flight (`None`: no bomb in the room).
    stick: Option<Stick>,
}

/// The bomb yard's bookkeeping. Disabled (and unhashed) until a Bard is installed in the slot.
#[derive(Debug, Clone, Default)]
pub(super) struct LobYard {
    enabled: bool,
    slots: Vec<BombSlot>,
}

impl LobYard {
    pub(super) fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        if !self.enabled {
            return;
        }
        mix(0x424D_5944_0001); // "BMYD"
        for slot in &self.slots {
            mix(u64::from(slot.bard));
            match slot.stick {
                Some(s) => {
                    mix(1);
                    mix(u64::from(s.x.to_bits()));
                    mix(u64::from(s.y.to_bits()));
                    mix(u64::from(s.vx.to_bits()));
                    mix(u64::from(s.vy.to_bits()));
                    mix(u64::from(s.landed));
                    mix(s.detonate_tick);
                }
                None => mix(0),
            }
        }
    }
}

/// An inert charge: it never fires (`detonated`, no tick) and draws nothing.
fn inert_charge() -> BlastCharge {
    let mut charge = BlastCharge::new(0.0, 0.0, u64::MAX, None);
    charge.detonated = true;
    charge
}

impl CombatState {
    /// Called once the slot is installed: turn the bomb yard on when a Bard is in it, and reserve its slots.
    pub(super) fn bomb_detect(&mut self) {
        self.bomb.enabled = self.slot.enemies.iter().any(|e| e.kind() == KIND);
        self.bomb_reserve();
    }

    /// (Re)reserve the charge slots after a reset: the thrown-charge slot as an inert placeholder (it is created
    /// on the first throw otherwise, and the Bards' slots must come after it), then one slot per Bard in slot
    /// order. Every caller guarantees the charge list ends at the thrown-charge slot.
    pub(super) fn bomb_reserve(&mut self) {
        if !self.bomb.enabled {
            return;
        }
        let dynamite = self.dynamite_slot();
        self.charges.truncate(dynamite);
        self.charges.push(inert_charge());
        let bards: Vec<u32> = self
            .slot
            .enemies
            .iter()
            .filter(|e| e.kind() == KIND)
            .map(|e| e.target_id())
            .collect();
        self.bomb.slots = bards
            .into_iter()
            .map(|bard| {
                let charge = self.charges.len();
                self.charges.push(inert_charge());
                BombSlot {
                    bard,
                    charge,
                    stick: None,
                }
            })
            .collect();
    }

    /// Whether charge `index` is a Bard's reserved bomb slot (the presenter draws the VFX-01 bomb there).
    pub fn is_bomb_slot(&self, index: usize) -> bool {
        self.bomb.slots.iter().any(|s| s.charge == index)
    }

    /// The live bombs: `(charge index, flight, returned)` (the presenter and the fixtures read them).
    pub fn bombs(&self) -> impl Iterator<Item = (usize, &Stick, bool)> {
        self.bomb.slots.iter().filter_map(|s| {
            let stick = s.stick.as_ref()?;
            let returned = matches!(
                self.charges.get(s.charge)?.owner_kind,
                OwnerKind::Returned { .. }
            );
            Some((s.charge, stick, returned))
        })
    }

    /// The Bards in the slot (alive or not), for the presenter and the fixtures.
    pub fn bards(&self) -> impl Iterator<Item = (u32, &Bard)> {
        self.slot.enemies.iter().filter_map(|e| {
            let any = e.as_any()?;
            any.downcast_ref::<BombLobberEnemy>()
                .map(|b| (b.id, &b.bard))
        })
    }

    /// One tick of the bomb yard, after the slot step: the burst notice, the new bombs, then every live bomb's
    /// flight. The detonation is the scene's own `step_charges`, later in the same tick.
    pub(super) fn step_bombs(&mut self, scene: &SceneSim, tick: u64) {
        if !self.bomb.enabled {
            return;
        }
        let t = YardTuning::active();
        // ---- bombs that burst on an earlier tick: the Bard rests
        let mut bursts: Vec<(u32, u64)> = Vec::new();
        for slot in &mut self.bomb.slots {
            if slot.stick.is_some() && self.charges.get(slot.charge).is_some_and(|c| c.detonated) {
                bursts.push((slot.bard, self.charges[slot.charge].detonate_tick));
                slot.stick = None;
            }
        }
        for (bard, at) in bursts {
            if let Some(b) = self.bard_mut(bard) {
                b.bard.on_burst(t, at);
            }
        }
        // ---- the bombs the Bards asked for on this tick's step
        let mut launches: Vec<(usize, u32, BombLaunch)> = Vec::new();
        for (i, slot) in self.bomb.slots.iter().enumerate() {
            let id = slot.bard;
            if let Some(b) = self.bard_mut_ref(id)
                && let Some(launch) = b.pending
            {
                launches.push((i, id, launch));
            }
        }
        for (i, id, launch) in launches {
            if let Some(b) = self.bard_mut(id) {
                b.pending = None;
            }
            let detonate = tick + u64::from(t.bomb_lobber.bomb_fuse_ticks);
            let slot = &mut self.bomb.slots[i];
            slot.stick = Some(Stick {
                x: launch.x,
                y: launch.y,
                vx: launch.vx,
                vy: launch.vy,
                landed: false,
                detonate_tick: detonate,
            });
            self.charges[slot.charge] = BlastCharge::new(launch.x, launch.y, detonate, None)
                .with_profile(t.bomb_lobber.bomb_profile.profile())
                .with_owner_kind(OwnerKind::Enemy {
                    source: BOMB_LOBBER_SOURCE,
                    enemy: id,
                });
        }
        // ---- flight (a bomb thrown this tick flies from the next one)
        let x_range = (0.0, self.x_max);
        for slot in &mut self.bomb.slots {
            let Some(stick) = slot.stick.as_mut() else {
                continue;
            };
            if stick.detonate_tick == tick + u64::from(t.bomb_lobber.bomb_fuse_ticks) {
                continue;
            }
            step_stick_point(stick, &scene.world.solids, x_range);
            if let Some(charge) = self.charges.get_mut(slot.charge) {
                charge.x = stick.x;
                charge.foot_y = stick.y;
            }
        }
    }

    fn bard_mut(&mut self, id: u32) -> Option<&mut BombLobberEnemy> {
        let index = self.slot.index_of(id)?;
        self.slot.enemies[index]
            .as_any_mut()?
            .downcast_mut::<BombLobberEnemy>()
    }

    fn bard_mut_ref(&self, id: u32) -> Option<&BombLobberEnemy> {
        let index = self.slot.index_of(id)?;
        self.slot.enemies[index]
            .as_any()?
            .downcast_ref::<BombLobberEnemy>()
    }

    /// Carl's active melee box against the live bombs (called from the slot strike): a push kick or an air kick
    /// that overlaps a bomb's kick box returns it. Jab, haymaker, stomp, dive stomp, bolt, swat and pounce do
    /// nothing to a bomb.
    pub(super) fn bomb_kick(
        &mut self,
        boxed: Rect,
        move_id: MoveId,
        player: u32,
        facing: i8,
        tick: u64,
    ) {
        if !self.bomb.enabled || !matches!(move_id, MoveId::PushKick | MoveId::AirKick) {
            return;
        }
        let t = YardTuning::active();
        let k = &t.bomb_lobber.bomb_kick_box;
        let mut returned: Vec<(u32, usize)> = Vec::new();
        for slot in &mut self.bomb.slots {
            let Some(stick) = slot.stick.as_mut() else {
                continue;
            };
            let Some(charge) = self.charges.get_mut(slot.charge) else {
                continue;
            };
            if charge.detonated || !matches!(charge.owner_kind, OwnerKind::Enemy { .. }) {
                continue;
            }
            let kick_box = Rect {
                left: stick.x + f32::from(k.x0),
                bottom: stick.y + f32::from(k.y0),
                width: f32::from(k.x1 - k.x0),
                height: f32::from(k.y1 - k.y0),
            };
            if !boxed.overlaps(kick_box) {
                continue;
            }
            // The hero charge, the kicker's: its credit, its self-damage rule and its kill (spec section 7.1).
            charge.owner = Some(player);
            charge.owner_kind = OwnerKind::Returned { player };
            charge.profile = blast_profile(CarlProgTuning::active());
            stick.vx = f32::from(facing) * t.bomb_lobber.return_vx_px_s;
            stick.vy = t.bomb_lobber.return_vy_px_s;
            stick.landed = false;
            returned.push((slot.bard, slot.charge));
        }
        for (bard, _) in returned {
            self.log(CombatEvent::Yard {
                tick,
                enemy: bard,
                act: crate::bomb_lobber::YardAct::BombReturned {
                    player: u8::try_from(player).unwrap_or(u8::MAX),
                },
            });
        }
    }
}

/// Whether a slot target id is a Bard's.
pub const fn is_bard_id(id: u32) -> bool {
    id >= BARD_ID_BASE && id < crate::bomb_lobber::CHOPPER_ID_BASE
}

#[cfg(test)]
mod tests;
