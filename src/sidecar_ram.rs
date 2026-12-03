//! ENEMY-2: the Goblin Copper Chopper (`sidecar_ram`) of the `yard` room
//! (`docs/01-design/floor-01-remaining-enemies.md` section 8, ENEMY-Q6, ENEMY-Q18, ENEMY-Q19). Pure, Bevy-free.
//!
//! An 8 HP lane charger: a 48 tick engine tell, a 220 px/s charge toward the target hero's column plus 128 px,
//! a 20 tick brake, a turn, a 72 tick rest (the punish window). **The ram is the only hitbox** (the crew is
//! baked into the sprite, the club has no box): 2 damage and a knock on a hero the ram box overlaps, once per
//! hero and charge. Heroes jump it (the ram box tops out at 28 px, below Carl's apex). The Chopper never brakes
//! for a solid: a crash solid met by the ram box (an intact static, an intact partition prop or its remnant, a
//! closed lock, the room's side bounds) wrecks it at any HP, an environment defeat credited to the target hero.
//!
//! In-view rule (ENEMY-AD-SEEN): it enters `Tell` only on a tick on which its whole body lies inside the view;
//! it waits parked, or creeps (no ram box), until it does.
//!
//! Tuning: [`crate::bomb_lobber::YardTuning`] (`assets/data/gameplay/enemy_yard_v0.json`, key `sidecar_ram`).

use crate::bomb_lobber::{CHOPPER_SOURCE_ID, YardAct, YardStep, YardTuning, blow_source};
use crate::boss::HeroBlow;
use crate::party::HeroId;
use crate::prototype::Rect;
use crate::slime::world_box;
use crate::swarmer::{HitKind, HitOutcome, SwarmCtx, WakeCause, body_in_view, nearest_hero};

/// The crash solid ids that are no prop index (spec section 8.2): a static `+ index`, a lock `+ index`, and the
/// room's side bounds.
pub const CRASH_STATIC_BASE: u16 = 0xFF00;
pub const CRASH_LOCK_BASE: u16 = 0xFE00;
pub const CRASH_WORLD_BOUND: u16 = 0xFFFF;

/// One solid the ram may crash into, standing now: its world rectangle, its id and the prop that owns it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrashFace {
    pub rect: Rect,
    /// A prop index, or a sentinel ([`CRASH_STATIC_BASE`], [`CRASH_LOCK_BASE`], [`CRASH_WORLD_BOUND`]).
    pub id: u16,
    /// The partition prop whose break the crash deals (its full `break_hits`).
    pub prop: Option<u16>,
}

/// The crash of this step (the scene credits the hero, logs the heavy defeat and breaks the prop).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RamCrash {
    /// The contact point: the face the ram front stopped at.
    pub x: f32,
    pub solid: u16,
    pub prop: Option<u16>,
    /// The hero the charge was aimed at (the credit).
    pub player: Option<u32>,
}

/// The Chopper's states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RamState {
    /// Waiting for the trigger and for its whole body to be in view.
    Parked,
    Tell,
    Charge,
    Brake,
    Turn,
    Rest,
    /// Out of view after a rest: it creeps toward the hero, no ram box.
    Creep,
    /// Wrecked (by a crash or by hits): no hurtbox.
    Down,
}

impl RamState {
    const fn code(self) -> u64 {
        match self {
            Self::Parked => 1,
            Self::Tell => 2,
            Self::Charge => 3,
            Self::Brake => 4,
            Self::Turn => 5,
            Self::Rest => 6,
            Self::Creep => 7,
            Self::Down => 8,
        }
    }
}

/// Where and how a Chopper spawns (one roster entry).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RamSpawn {
    pub index: u16,
    pub x: f32,
    pub floor_y: f32,
    pub trigger_x: Option<f32>,
    pub delay_ticks: u32,
    pub facing: i8,
}

fn dir_of(facing: i8) -> f32 {
    if facing >= 0 { 1.0 } else { -1.0 }
}

/// The Copper Chopper.
#[derive(Debug, Clone)]
pub struct Chopper {
    index: u16,
    pub x: f32,
    pub foot_y: f32,
    pub facing: i8,
    pub state: RamState,
    pub hp: u16,
    trigger_x: Option<f32>,
    delay_ticks: u32,
    woke: bool,
    /// The tick the trigger fired (or a hit woke it): the first tell is allowed `first_tell_delay_ticks` later.
    wake_tick: u64,
    target: Option<HeroId>,
    attack_tick: u16,
    tell_start_tick: u64,
    /// The charge direction (+1 / -1) and its target column, locked on tell tick `tell_ticks - 1`.
    dir: i8,
    target_x: f32,
    /// Ticks left in the brake or the turn; ticks elapsed in the rest.
    timer: u16,
    hit_mask: u8,
    struck: bool,
    flash_left: u16,
    last_hit_tick: u64,
    /// `Some(contact x)` once it crashed (a wreck by hits has none).
    crashed: Option<f32>,
}

impl Chopper {
    pub fn new(t: &YardTuning, s: &RamSpawn) -> Self {
        Self {
            index: s.index,
            x: s.x,
            foot_y: s.floor_y,
            facing: s.facing,
            state: RamState::Parked,
            hp: t.sidecar_ram.hp,
            trigger_x: s.trigger_x,
            delay_ticks: s.delay_ticks,
            woke: false,
            wake_tick: 0,
            target: None,
            attack_tick: 0,
            tell_start_tick: 0,
            dir: s.facing,
            target_x: s.x,
            timer: 0,
            hit_mask: 0,
            struck: false,
            flash_left: 0,
            last_hit_tick: 0,
            crashed: None,
        }
    }

    pub fn alive(&self) -> bool {
        self.state != RamState::Down
    }

    /// Woken and alive: counts against the room's living cap.
    pub fn awake(&self) -> bool {
        self.alive() && self.woke
    }

    pub const fn index(&self) -> u16 {
        self.index
    }

    pub const fn attack_tick(&self) -> u16 {
        self.attack_tick
    }

    pub const fn tell_start_tick(&self) -> u64 {
        self.tell_start_tick
    }

    pub const fn flash_left(&self) -> u16 {
        self.flash_left
    }

    pub const fn last_hit_tick(&self) -> u64 {
        self.last_hit_tick
    }

    pub const fn timer(&self) -> u16 {
        self.timer
    }

    /// The charge direction (+1 / -1).
    pub const fn dir(&self) -> i8 {
        self.dir
    }

    pub const fn target_x(&self) -> f32 {
        self.target_x
    }

    /// The contact x when it crashed.
    pub const fn crashed(&self) -> Option<f32> {
        self.crashed
    }

    /// The ram box on a live tick (every `Charge` tick), `None` otherwise.
    pub fn live_ram_box(&self, t: &YardTuning) -> Option<Rect> {
        (self.state == RamState::Charge).then(|| self.ram_box_at(t, self.x))
    }

    fn ram_box_at(&self, t: &YardTuning, x: f32) -> Rect {
        world_box(&t.sidecar_ram.ram_box, x, self.dir, self.foot_y)
    }

    /// The hurtbox: every state but `Down`.
    pub fn hurtbox(&self, t: &YardTuning) -> Option<Rect> {
        (self.state != RamState::Down)
            .then(|| world_box(&t.sidecar_ram.hurt, self.x, self.facing, self.foot_y))
    }

    /// The whole body (the in-view rule reads it).
    pub fn body(&self, t: &YardTuning) -> Rect {
        world_box(&t.sidecar_ram.hurt, self.x, self.facing, self.foot_y)
    }

    /// A landed hit or blast. A vehicle: no knock, no slide, no interruption. `None`: it takes no hit now.
    pub fn hit(
        &mut self,
        t: &YardTuning,
        tick: u64,
        kind: HitKind,
        damage: u16,
        out: &mut YardStep,
    ) -> Option<HitOutcome> {
        if !self.alive() || kind == HitKind::Swat || damage == 0 {
            return None;
        }
        self.hp = self.hp.saturating_sub(damage);
        self.flash_left = t.sidecar_ram.flash_ticks;
        self.last_hit_tick = tick;
        if self.hp == 0 {
            self.state = RamState::Down;
            self.attack_tick = 0;
            return Some(HitOutcome {
                hp_left: 0,
                defeated: true,
            });
        }
        out.acts.push(YardAct::Hit {
            hp_left: u8::try_from(self.hp).unwrap_or(u8::MAX),
        });
        if self.state == RamState::Parked && !self.woke {
            self.woke = true;
            self.wake_tick = tick;
            out.acts.push(YardAct::Wake {
                cause: WakeCause::Hit,
            });
        }
        Some(HitOutcome {
            hp_left: self.hp,
            defeated: false,
        })
    }

    /// One scene tick. `faces` are the crash solids standing now.
    pub fn step(
        &mut self,
        t: &YardTuning,
        ctx: &SwarmCtx<'_>,
        faces: &[CrashFace],
        out: &mut YardStep,
    ) -> Option<RamCrash> {
        self.flash_left = self.flash_left.saturating_sub(1);
        match self.state {
            RamState::Down => None,
            RamState::Parked => {
                self.step_parked(t, ctx, out);
                None
            }
            RamState::Tell => {
                self.step_tell(t, ctx, out);
                None
            }
            RamState::Charge => self.step_charge(t, ctx, faces, out),
            RamState::Brake => {
                self.step_brake(t, ctx, faces);
                None
            }
            RamState::Turn => {
                self.step_turn(ctx);
                None
            }
            RamState::Rest => {
                self.step_rest(t, ctx, out);
                None
            }
            RamState::Creep => {
                self.step_creep(t, ctx, faces, out);
                None
            }
        }
    }

    fn step_parked(&mut self, t: &YardTuning, ctx: &SwarmCtx<'_>, out: &mut YardStep) {
        if !self.woke {
            let crossed = self
                .trigger_x
                .is_some_and(|tx| ctx.heroes.iter().any(|h| h.present && h.x >= tx));
            if !crossed {
                return;
            }
            self.woke = true;
            self.wake_tick = ctx.tick;
            out.acts.push(YardAct::Wake {
                cause: WakeCause::Proximity,
            });
        }
        let ready_at = self.wake_tick
            + u64::from(t.sidecar_ram.first_tell_delay_ticks)
            + u64::from(self.delay_ticks);
        if ctx.tick >= ready_at && body_in_view(self.body(t), ctx.view_x) {
            self.begin_tell(ctx, out);
        }
    }

    /// Begin a tell toward the nearest hero (the first tick of `Tell`; the `Warning` cue rides the act).
    fn begin_tell(&mut self, ctx: &SwarmCtx<'_>, out: &mut YardStep) {
        self.state = RamState::Tell;
        self.attack_tick = 0;
        self.tell_start_tick = ctx.tick;
        self.hit_mask = 0;
        self.struck = false;
        self.target = nearest_hero(ctx.heroes, self.x).map(|h| h.id);
        self.face_target(ctx);
        if let Some(target) = self.target {
            out.acts.push(YardAct::Tell { target });
        }
        out.tell_started = true;
    }

    fn face_target(&mut self, ctx: &SwarmCtx<'_>) {
        let hero = self
            .target
            .and_then(|id| ctx.heroes.iter().find(|h| h.id == id && h.present).copied())
            .or_else(|| nearest_hero(ctx.heroes, self.x));
        if let Some(h) = hero {
            if h.x > self.x {
                self.facing = 1;
            } else if h.x < self.x {
                self.facing = -1;
            }
        }
    }

    fn step_tell(&mut self, t: &YardTuning, ctx: &SwarmCtx<'_>, out: &mut YardStep) {
        let c = &t.sidecar_ram;
        self.attack_tick += 1;
        let a = self.attack_tick;
        if a < c.tell_ticks {
            self.face_target(ctx);
        }
        if a == c.tell_ticks - 1 {
            // The target point is locked on the last tell tick.
            let hero_x = self
                .target
                .and_then(|id| ctx.heroes.iter().find(|h| h.id == id && h.present))
                .or_else(|| ctx.heroes.iter().find(|h| h.present))
                .map(|h| h.x);
            self.dir = self.facing;
            self.target_x = hero_x.unwrap_or(self.x) + dir_of(self.dir) * f32::from(c.overshoot_px);
        }
        if a >= c.tell_ticks {
            self.state = RamState::Charge;
            self.attack_tick = 0;
            self.hit_mask = 0;
            out.acts.push(YardAct::Charge {
                target_x: self.target_x.round() as i32,
            });
        }
    }

    /// The crash face the ram box `ram` overlaps, nearest the Chopper in the charge direction, or the side
    /// bound it passed.
    fn crash_face(
        &self,
        ram: Rect,
        ctx: &SwarmCtx<'_>,
        faces: &[CrashFace],
    ) -> Option<(f32, u16, Option<u16>)> {
        let forward = self.dir >= 0;
        let mut best: Option<(f32, u16, Option<u16>)> = None;
        for f in faces {
            if !f.rect.overlaps(ram) {
                continue;
            }
            let at = if forward { f.rect.left } else { f.rect.right() };
            let nearer = best.is_none_or(|(b, _, _)| if forward { at < b } else { at > b });
            if nearer {
                best = Some((at, f.id, f.prop));
            }
        }
        let bound = if forward {
            (ram.right() > ctx.walls.1).then_some(ctx.walls.1)
        } else {
            (ram.left < ctx.walls.0).then_some(ctx.walls.0)
        };
        if let Some(at) = bound {
            let nearer = best.is_none_or(|(b, _, _)| if forward { at < b } else { at > b });
            if nearer {
                best = Some((at, CRASH_WORLD_BOUND, None));
            }
        }
        best
    }

    fn step_charge(
        &mut self,
        t: &YardTuning,
        ctx: &SwarmCtx<'_>,
        faces: &[CrashFace],
        out: &mut YardStep,
    ) -> Option<RamCrash> {
        let c = &t.sidecar_ram;
        let dir = dir_of(self.dir);
        let mut next = self.x + dir * c.charge_px_tick;
        let ram = self.ram_box_at(t, next);
        let crash = self.crash_face(ram, ctx, faces);
        // The ram hits every vulnerable hero its box overlaps, once per hero and charge (also on the crash tick).
        for h in ctx.heroes.iter() {
            let bit = 1u8 << h.id.index();
            if !h.present || !h.vulnerable || self.hit_mask & bit != 0 || !ram.overlaps(h.hurt) {
                continue;
            }
            self.hit_mask |= bit;
            self.struck = true;
            out.acts.push(YardAct::RamHit { target: h.id });
            out.blows.push(HeroBlow {
                hero: h.id,
                source: blow_source(CHOPPER_SOURCE_ID, self.index),
                damage: c.ram_damage,
                from_x: self.x,
                knock_vx: dir * c.ram_knock_vx,
                knock_vy: c.ram_knock_vy,
            });
        }
        if let Some((face, solid, prop)) = crash {
            // Flush against the face: the ram front edge (`x1` px ahead of the pivot) meets it.
            let front = f32::from(c.ram_box.x1);
            next = if dir > 0.0 {
                face - front
            } else {
                face + front
            };
            self.x = next;
            self.state = RamState::Down;
            self.attack_tick = 0;
            self.crashed = Some(face);
            self.hp = 0;
            out.acts.push(YardAct::Crash {
                x: face.round() as i32,
                solid,
            });
            return Some(RamCrash {
                x: face,
                solid,
                prop,
                player: self.target.map(|h| h.index() as u32),
            });
        }
        self.x = next;
        if dir * (self.x - self.target_x) >= 0.0 {
            self.state = RamState::Brake;
            self.timer = c.brake_ticks;
        }
        None
    }

    fn step_brake(&mut self, t: &YardTuning, ctx: &SwarmCtx<'_>, faces: &[CrashFace]) {
        let c = &t.sidecar_ram;
        // Linear to 0 over the brake; a solid in the way stops it flush (no crash at brake speed).
        let v = c.charge_px_tick * f32::from(self.timer) / f32::from(c.brake_ticks);
        let next = self.x + dir_of(self.dir) * v;
        let body = world_box(&c.hurt, next, self.facing, self.foot_y);
        let blocked = faces.iter().any(|f| f.rect.overlaps(body))
            || body.left < ctx.walls.0
            || body.right() > ctx.walls.1;
        if !blocked {
            self.x = next;
        }
        self.timer = self.timer.saturating_sub(1);
        if self.timer == 0 {
            self.state = RamState::Turn;
            self.timer = c.turn_ticks;
        }
    }

    fn step_turn(&mut self, ctx: &SwarmCtx<'_>) {
        self.timer = self.timer.saturating_sub(1);
        if self.timer == 0 {
            if let Some(h) = nearest_hero(ctx.heroes, self.x) {
                if h.x > self.x {
                    self.facing = 1;
                } else if h.x < self.x {
                    self.facing = -1;
                }
            }
            self.state = RamState::Rest;
            self.timer = 0;
        }
    }

    fn step_rest(&mut self, t: &YardTuning, ctx: &SwarmCtx<'_>, out: &mut YardStep) {
        let c = &t.sidecar_ram;
        self.timer = self.timer.saturating_add(1);
        if self.timer < c.rest_ticks {
            return;
        }
        if body_in_view(self.body(t), ctx.view_x) {
            self.begin_tell(ctx, out);
        } else {
            self.state = RamState::Creep;
            out.acts.push(YardAct::Creep);
        }
    }

    fn step_creep(
        &mut self,
        t: &YardTuning,
        ctx: &SwarmCtx<'_>,
        faces: &[CrashFace],
        out: &mut YardStep,
    ) {
        let c = &t.sidecar_ram;
        if body_in_view(self.body(t), ctx.view_x) {
            self.begin_tell(ctx, out);
            return;
        }
        let Some(h) = nearest_hero(ctx.heroes, self.x) else {
            return;
        };
        if h.x > self.x {
            self.facing = 1;
        } else if h.x < self.x {
            self.facing = -1;
        }
        let dir = dir_of(self.facing);
        let next = self.x + dir * c.creep_px_tick;
        let body = world_box(&c.hurt, next, self.facing, self.foot_y);
        // No ram box at creep speed; a crash solid ahead holds it there (and the side bounds).
        let ram = world_box(&c.ram_box, next, self.facing, self.foot_y);
        let blocked = faces
            .iter()
            .any(|f| f.rect.overlaps(ram) || f.rect.overlaps(body))
            || body.left < ctx.walls.0
            || body.right() > ctx.walls.1;
        if !blocked {
            self.x = next;
        }
    }

    /// Fold the whole state into a state hash.
    pub fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        mix(0x4348_4f50_0001); // "CHOP"
        mix(u64::from(self.index));
        mix(self.state.code());
        mix(u64::from(self.hp));
        mix(self.facing as i64 as u64);
        mix(u64::from(self.x.to_bits()));
        mix(u64::from(self.foot_y.to_bits()));
        mix(self.trigger_x.map_or(0, |v| u64::from(v.to_bits()) + 1));
        mix(u64::from(self.delay_ticks));
        mix(u64::from(self.woke));
        mix(self.wake_tick);
        mix(self.target.map_or(0, |h| h.index() as u64 + 1));
        mix(u64::from(self.attack_tick));
        mix(self.tell_start_tick);
        mix(self.dir as i64 as u64);
        mix(u64::from(self.target_x.to_bits()));
        mix(u64::from(self.timer));
        mix(u64::from(self.hit_mask));
        mix(u64::from(self.struck));
        mix(u64::from(self.flash_left));
        mix(self.last_hit_tick);
        mix(self.crashed.map_or(0, |v| u64::from(v.to_bits()) + 1));
    }
}

#[cfg(test)]
mod tests;
