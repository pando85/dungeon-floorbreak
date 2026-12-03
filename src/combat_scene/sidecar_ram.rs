//! ENEMY-2: the Goblin Copper Chopper as an ENEMY-SLOT enemy
//! (`docs/01-design/floor-01-remaining-enemies.md` section 8). The domain is [`crate::sidecar_ram`]; this
//! module is the adapter: one [`SlotEnemy`] and the registry row ([`build`], registered in
//! [`crate::scene_enemy::SLOT_KINDS`]).
//!
//! * a Chopper's target id is [`crate::bomb_lobber::CHOPPER_ID_BASE`] plus its roster index and its ram's
//!   `HeroBlow` source is [`crate::bomb_lobber::blow_source`] of [`crate::bomb_lobber::CHOPPER_SOURCE_ID`];
//! * the **crash solids** (spec section 8.2) come from the room: at build the adapter keeps the table of the
//!   sidecar's partition props (the standing wall and its remnant), locks and plain `solid` statics by their x
//!   extent, and each step turns the intact solids of the scene that match into [`CrashFace`]s;
//! * a crash is an environment defeat (`Impact`, heavy) credited to the target hero, and a crash into a
//!   partition prop offers the prop a shove that breaks it to its remnant;
//! * a hit never moves it (a vehicle); a blast with boss damage hurts it; a launched body does nothing.

use crate::bomb_lobber::{CHOPPER_ID_BASE, YardKind, YardStep, YardTuning};
use crate::combat::{CombatEvent, DefeatCause};
use crate::encounter::{PropKind, StaticKind};
use crate::env_hazard::HazardClass;
use crate::env_prop::Stimulus;
use crate::prototype::Rect;
use crate::scene_enemy::{
    SlotBlast, SlotBuild, SlotDeathBody, SlotEnemy, SlotError, SlotHit, SlotHitResult, SlotOut,
    SlotStepCtx, SlotStimulus,
};
use crate::sidecar_ram::{
    CRASH_LOCK_BASE, CRASH_STATIC_BASE, Chopper, CrashFace, RamSpawn, RamState,
};
use crate::swarmer::{HitKind, SwarmCtx};

/// The registry key (the roster kind).
pub const KIND: &str = "sidecar_ram";

/// The species key of the death profile.
pub const SPECIES: &str = "sidecar_ram";

/// One crash solid of the room, by its x extent (the layout's x is the world's).
#[derive(Debug, Clone, Copy, PartialEq)]
struct FaceDef {
    left: f32,
    width: f32,
    id: u16,
    prop: Option<u16>,
}

/// The crash solids of an encounter: the partition props (standing wall and remnant), the locks and the plain
/// `solid` statics. A prop, lock or static count of 256 or more is refused here, when the Chopper's table is built
/// (the id space of the sentinel bases below is 256 per kind); the encounter validator does not check it.
fn face_table(enc: &crate::encounter::Encounter) -> Result<Vec<FaceDef>, SlotError> {
    for (what, n) in [
        ("props", enc.props.len()),
        ("locks", enc.locks.len()),
        ("statics", enc.statics.len()),
    ] {
        if n >= 256 {
            return Err(SlotError::Build {
                kind: KIND,
                reason: format!(
                    "{n} {what}: the crash table's id space holds fewer than 256 of each"
                ),
            });
        }
    }
    let mut table: Vec<FaceDef> = Vec::new();
    let mut push = |left: i32, width: i32, id: u16, prop: Option<u16>| -> Result<(), SlotError> {
        let def = FaceDef {
            left: left as f32,
            width: width as f32,
            id,
            prop,
        };
        match table
            .iter()
            .find(|f| f.left == def.left && f.width == def.width)
        {
            // The same extent twice is the same face (a partition's wall and its remnant).
            Some(same) if same.id == def.id => Ok(()),
            Some(_) => Err(SlotError::Build {
                kind: KIND,
                reason: format!(
                    "two crash solids share the extent x {left} w {width}: the Chopper cannot tell them apart"
                ),
            }),
            None => {
                table.push(def);
                Ok(())
            }
        }
    };
    for (i, p) in enc.props.iter().enumerate() {
        if p.kind != PropKind::Partition {
            continue;
        }
        let id = u16::try_from(i).map_err(|_| SlotError::Build {
            kind: KIND,
            reason: "more than 65535 props".into(),
        })?;
        push(p.target.x, p.target.w, id, Some(id))?;
        if let Some(r) = p.remnant {
            push(r.x, r.w, id, Some(id))?;
        }
    }
    for (i, l) in enc.locks.iter().enumerate() {
        let id = CRASH_LOCK_BASE + u16::try_from(i).unwrap_or(0xFF);
        push(l.solid.x, l.solid.w, id, None)?;
    }
    for (i, s) in enc.statics.iter().enumerate() {
        if s.kind != StaticKind::Solid {
            continue;
        }
        let id = CRASH_STATIC_BASE + u16::try_from(i).unwrap_or(0xFF);
        push(s.rect.x, s.rect.w, id, None)?;
    }
    Ok(table)
}

/// One Copper Chopper in the slot.
#[derive(Debug, Clone)]
pub struct SidecarRamEnemy {
    chopper: Chopper,
    id: u32,
    table: Vec<FaceDef>,
}

/// The registry builder of `sidecar_ram`.
pub fn build(b: &SlotBuild<'_>) -> Result<Box<dyn SlotEnemy>, SlotError> {
    let enc = b.encounter.ok_or_else(|| SlotError::Build {
        kind: KIND,
        reason: "a sidecar_ram builds from a sidecar roster".into(),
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
    let chopper = Chopper::new(
        YardTuning::active(),
        &RamSpawn {
            index,
            x: b.entry.x,
            floor_y: b.room.floor_y,
            trigger_x: entry.trigger_x.map(|x| x as f32),
            delay_ticks: b.entry.delay_ticks,
            facing: entry.facing,
        },
    );
    Ok(Box::new(SidecarRamEnemy {
        chopper,
        id: YardKind::Chopper.target_id(b.entry.index),
        table: face_table(enc)?,
    }))
}

impl SidecarRamEnemy {
    /// The domain machine (the presenter and the fixtures read it).
    pub fn chopper(&self) -> &Chopper {
        &self.chopper
    }

    /// Fixture hook: the enemy with its machine replaced.
    #[must_use]
    pub fn with_chopper(mut self, chopper: Chopper) -> Self {
        self.chopper = chopper;
        self
    }

    /// The crash solids standing now: the intact solids of the scene that the ram can meet (above the floor,
    /// under the ram's top) and the room's table knows.
    fn faces(&self, t: &YardTuning, solids: &[crate::prototype::Block]) -> Vec<CrashFace> {
        let foot = self.chopper.foot_y;
        let top = foot + f32::from(t.sidecar_ram.ram_box.y1);
        solids
            .iter()
            .filter(|b| b.intact && b.rect.top() > foot + 0.5 && b.rect.bottom < top)
            .filter_map(|b| {
                self.table
                    .iter()
                    .find(|f| f.left == b.rect.left && f.width == b.rect.width)
                    .map(|f| CrashFace {
                        rect: b.rect,
                        id: f.id,
                        prop: f.prop,
                    })
            })
            .collect()
    }

    fn react(
        &mut self,
        kind: HitKind,
        damage: u16,
        tick: u64,
        cause: impl FnOnce() -> CombatEvent,
        out: &mut SlotOut,
    ) -> Option<SlotHitResult> {
        let mut step = YardStep::default();
        let outcome = self
            .chopper
            .hit(YardTuning::active(), tick, kind, damage, &mut step)?;
        out.events
            .extend(step.acts.iter().map(|&act| CombatEvent::Yard {
                tick,
                enemy: self.id,
                act,
            }));
        if outcome.defeated {
            out.events.push(cause());
        }
        Some(SlotHitResult {
            hp_left: outcome.hp_left,
            defeated: outcome.defeated,
        })
    }
}

impl SlotEnemy for SidecarRamEnemy {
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
        self.chopper.alive()
    }

    fn hp(&self) -> u16 {
        self.chopper.hp
    }

    fn hurt_rects(&self) -> Vec<Rect> {
        self.chopper
            .hurtbox(YardTuning::active())
            .into_iter()
            .collect()
    }

    fn death_body(&self) -> Option<SlotDeathBody> {
        Some(SlotDeathBody {
            x: self.chopper.x,
            ground_y: self.chopper.foot_y,
            facing: self.chopper.facing,
            species: SPECIES,
        })
    }

    fn step(&mut self, ctx: &SlotStepCtx<'_>, out: &mut SlotOut) {
        if !self.alive() {
            return;
        }
        let t = YardTuning::active();
        let sctx = SwarmCtx {
            tick: ctx.tick,
            heroes: &ctx.heroes,
            solids: ctx.solids,
            walls: ctx.room.walls,
            view_x: ctx.view_x,
            token_free: ctx.token_free,
        };
        let faces = self.faces(t, ctx.solids);
        let mut step = YardStep::default();
        let crash = self.chopper.step(t, &sctx, &faces, &mut step);
        out.events
            .extend(step.acts.iter().map(|&act| CombatEvent::Yard {
                tick: ctx.tick,
                enemy: self.id,
                act,
            }));
        out.blows.extend(step.blows);
        if let Some(crash) = crash {
            // A crash wrecks it at any HP: an environment defeat (Impact, heavy), credited to the hero it
            // charged. A partition prop takes the crash as a shove and breaks to its remnant.
            out.events.push(CombatEvent::enemy_defeated(
                ctx.tick,
                self.id,
                DefeatCause::Environment {
                    player: crash.player,
                    prop: crash.solid,
                    class: HazardClass::Impact,
                },
                crash.player,
                None,
            ));
            if let Some(prop) = crash.prop {
                out.env_stimuli.push(SlotStimulus {
                    prop,
                    stimulus: Stimulus::Shove {
                        shove_id: self.id,
                        impulse_px_s: (t.sidecar_ram.charge_px_tick * 60.0).round() as u16,
                        source: self.id,
                        credit: crash.player,
                    },
                });
            }
        }
    }

    fn apply_hit(&mut self, hit: &SlotHit, tick: u64, out: &mut SlotOut) -> Option<SlotHitResult> {
        let (id, h) = (self.id, *hit);
        self.react(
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
        self.react(
            HitKind::Blast,
            damage,
            tick,
            || CombatEvent::enemy_defeated(tick, id, b.cause(), b.charge.owner, None),
            out,
        )
    }

    fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        mix(0x4348_4f50_0002);
        mix(u64::from(self.id));
        self.chopper.mix_into(mix);
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

/// Whether a slot target id is a Chopper's.
pub const fn is_chopper_id(id: u32) -> bool {
    id >= CHOPPER_ID_BASE && id < crate::bomb_lobber::ID_BLOCK_END
}

/// Whether the Chopper is mid-charge (a fixture helper).
pub fn charging(c: &Chopper) -> bool {
    c.state == RamState::Charge
}

#[cfg(test)]
mod tests;
