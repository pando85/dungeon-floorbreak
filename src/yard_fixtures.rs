//! ENEMY-2 scenario fixtures and pilots (`docs/01-design/floor-01-remaining-enemies.md` sections 7.6, 8.5, 10.2
//! and 12.4): the `yard` driven by scripted party inputs on the launched room, deterministic, seeded and
//! fixed-tick. Every fixture runs twice and must end on an identical state hash. Bevy-free.
//!
//! The scripts are **closed loops on the state** (the heroes' columns and the enemies' phases), never tick
//! counts. Where a row names an exact pivot the fixture writes that one position at setup, once; every other
//! step is an input. The uncontrolled hero of an isolated run is **parked** in the protected spawn (x 80) each
//! tick, so no companion or follower can add a second fighter.
//!
//! The pilots are the bot answers of the spec (sections 7.6 and 8.5): [`carl_direct`] and [`donut_mobile`] read
//! a [`YardSim`] and answer with legal raw inputs, one tick at a time. `enemy_eval` ([`crate::enemy_eval`]) and
//! the evidence pilot of `--yard-pilot` both call them.

use std::path::Path;

use crate::bomb_lobber::{Bard, BardState, YardAct};
use crate::carl_prog::CarlProgFlags;
use crate::combat::{CombatEvent, MoveId};
use crate::combat_scene::CombatState;
use crate::combat_scene::bomb_lobber::BombLobberEnemy;
use crate::combat_scene::sidecar_ram::SidecarRamEnemy;
use crate::corridor::SceneSim;
use crate::donut_prog::DonutProgFlags;
use crate::f01_late::Loadout;
use crate::f01_yard::{self, YardRun};
use crate::input::{RawInput, SlotInputs};
use crate::party::{HeroId, PROVISIONAL_TUNING, PadId, PartyState, PartyTuning};
use crate::prototype::{HERO_HALF_HEIGHT, Rect};
use crate::rest_fixtures::{BOT, Party};
use crate::sidecar_ram::{Chopper, RamState};

/// The fixed-tick budget of a room fixture.
pub const MAX_TICKS: u64 = 6000;
/// The seed of the fixtures' `--cf02-seed`.
pub const SEED: u64 = 0x0F01_7A2D_5EED;
/// Where an isolated run parks the uncontrolled hero (inside `protected_spawn`).
pub const PARK_X: f32 = 80.0;

/// One `Tell` as the scene saw it: the attacker, its idle body x range and the camera view the slot step read
/// (the in-view rule, ENEMY-AD-SEEN).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TellFact {
    pub tick: u64,
    pub enemy: u32,
    pub body: (f32, f32),
    pub view: (f32, f32),
}

/// A launched yard with a party, stepped the way the interactive scene steps it.
pub struct YardSim {
    pub run: YardRun,
    pub scene: SceneSim,
    pub combat: CombatState,
    pub party: PartyState,
    /// The uncontrolled hero parked in the protected spawn each tick (`None`: free).
    pub parked: Option<HeroId>,
    pub solo_donut: bool,
    /// What the scene looked like at each `Tell`, in log order.
    pub tell_log: Vec<TellFact>,
    /// The largest number of woken, living yard enemies seen at the end of a tick.
    pub max_living: usize,
    /// The most live bombs seen at the end of a tick, per run (one live bomb per Bard).
    pub max_bombs: usize,
    /// World y of the lane floor (the heroes' feet at tick 0).
    floor_y: f32,
}

/// How a fixture or an evaluator run builds its room.
#[derive(Debug, Clone)]
pub struct SimSetup {
    pub party: Party,
    pub parked: Option<HeroId>,
    pub carl: CarlProgFlags,
    pub donut: DonutProgFlags,
}

impl SimSetup {
    /// The room under the Story flags (Carl holds the thrown charge by the room's pin).
    pub fn story(party: Party, parked: Option<HeroId>) -> Self {
        let (carl, donut) = Loadout::Story.flags();
        Self {
            party,
            parked,
            carl,
            donut,
        }
    }
}

impl YardSim {
    /// The room under the Story flags.
    pub fn new(root: &Path, party: Party, parked: Option<HeroId>) -> Result<Self, String> {
        Self::build(root, &SimSetup::story(party, parked))
    }

    /// Launch the room and build the party around it.
    pub fn build(root: &Path, setup: &SimSetup) -> Result<Self, String> {
        let SimSetup {
            party,
            parked,
            carl,
            donut,
        } = *setup;
        let run = f01_yard::launch(root)?;
        let mut scene = SceneSim::new_at(&run.kit, 360, run.fixture.carl_x)?;
        let combat = f01_yard::combat_for(&run, &mut scene, carl, donut, Some(SEED))?;
        let uncontrolled = match party {
            Party::Solo { uncontrolled } => uncontrolled,
            Party::TwoPlayer => BOT,
        };
        let tuning = PartyTuning {
            uncontrolled_hero: uncontrolled,
            ..PROVISIONAL_TUNING
        }
        .with_cf02_swap();
        let mut state = PartyState::new(tuning);
        if party == Party::TwoPlayer {
            state.pad_connected(PadId(1));
            state.pad_start_pressed(PadId(2));
        }
        let floor_y = scene.world.hero_foot_y();
        Ok(Self {
            run,
            scene,
            combat,
            party: state,
            parked,
            solo_donut: false,
            tell_log: Vec::new(),
            max_living: 0,
            max_bombs: 0,
            floor_y,
        })
    }

    /// One tick: the swap, the party routing, the scene drive and the combat step.
    pub fn step(&mut self, slots: SlotInputs) {
        let hurt = self.combat.hurt_ticks_of(self.party.controlled_hero()) > 0;
        self.party.request_swap(slots[0].swap, hurt);
        let hero = self.party.hero_inputs(slots);
        let drive = self.party.drive(true);
        self.scene.set_drive(drive);
        let restarts = self.combat.restarts;
        let seen = self.combat.events.len() as u64 + self.combat.dropped_events as u64;
        self.combat.step_party(&mut self.scene, hero);
        self.log_tells(seen);
        self.max_living = self.max_living.max(self.living_awake());
        self.max_bombs = self.max_bombs.max(self.combat.bombs().count());
        let respawned = self.combat.take_respawned();
        if self.combat.restarts != restarts || respawned {
            self.party.restart();
        }
        if let Some(id) = self.parked {
            let body = self.scene.world.body_mut(id);
            body.x = PARK_X;
            body.vx = 0.0;
        }
    }

    /// Woken, living enemies of the room: the goblins that are alive plus the woken Bard and Chopper.
    fn living_awake(&self) -> usize {
        let goblins = self.combat.enemies.iter().filter(|g| g.alive()).count();
        let slot = self
            .combat
            .slot_enemies()
            .iter()
            .filter(|e| {
                let Some(any) = e.as_any() else { return false };
                if let Some(b) = any.downcast_ref::<BombLobberEnemy>() {
                    return b.bard().awake();
                }
                any.downcast_ref::<SidecarRamEnemy>()
                    .is_some_and(|c| c.chopper().awake())
            })
            .count();
        goblins + slot
    }

    /// Record the `Tell`s logged since the event counter `seen`.
    fn log_tells(&mut self, seen: u64) {
        let from = seen.saturating_sub(self.combat.dropped_events as u64) as usize;
        let tells: Vec<(u64, u32)> = self.combat.events[from.min(self.combat.events.len())..]
            .iter()
            .filter_map(|e| match *e {
                CombatEvent::Yard {
                    tick,
                    enemy,
                    act: YardAct::Tell { .. },
                } => Some((tick, enemy)),
                _ => None,
            })
            .collect();
        for (tick, enemy) in tells {
            if let Some(body) = self.idle_body(enemy) {
                self.tell_log.push(TellFact {
                    tick,
                    enemy,
                    body,
                    view: self.scene.view_x(),
                });
            }
        }
    }

    /// The whole-body x range of yard enemy `id` (mirrored by its facing), `None` for an unknown id.
    pub fn idle_body(&self, id: u32) -> Option<(f32, f32)> {
        let t = crate::bomb_lobber::YardTuning::active();
        let e = self
            .combat
            .slot_enemies()
            .iter()
            .find(|e| e.target_id() == id)?;
        let any = e.as_any()?;
        let r = if let Some(b) = any.downcast_ref::<BombLobberEnemy>() {
            b.bard().idle_body(t, b.bard().x)
        } else {
            any.downcast_ref::<SidecarRamEnemy>()?.chopper().body(t)
        };
        Some((r.left, r.right()))
    }

    /// One tick with `raw` on P1's slot.
    pub fn step1(&mut self, raw: RawInput) {
        self.step([raw, RawInput::default()]);
    }

    /// Make Donut the controlled hero (solo): the first tick presses the swap.
    pub fn swap_to_donut(&mut self) {
        self.step1(RawInput {
            swap: true,
            ..RawInput::NONE
        });
        self.solo_donut = true;
    }

    pub fn tick(&self) -> u64 {
        self.scene.world.tick
    }

    pub fn x_of(&self, id: HeroId) -> f32 {
        self.scene.world.body(id).x
    }

    pub fn foot_of(&self, id: HeroId) -> f32 {
        self.scene.world.body(id).y - HERO_HALF_HEIGHT
    }

    pub fn grounded(&self, id: HeroId) -> bool {
        self.scene.world.body(id).grounded
    }

    /// World y of the lane floor.
    pub fn floor(&self) -> f32 {
        self.floor_y
    }

    pub fn complete(&self) -> bool {
        self.scene.world.complete
    }

    pub fn hash(&self) -> u64 {
        self.combat.state_hash(&self.scene)
    }

    pub fn health(&self, id: HeroId) -> u8 {
        self.scene.world.body(id).health
    }

    /// A setup write: a hero stands at `x` facing `facing`, at rest.
    pub fn place(&mut self, id: HeroId, x: f32, facing: i8) {
        let body = self.scene.world.body_mut(id);
        body.x = x;
        body.vx = 0.0;
        body.facing = facing;
    }

    // ----------------------------------------------------------- the enemies

    /// The Bards, `(target id, machine)`.
    pub fn bards(&self) -> Vec<(u32, &Bard)> {
        self.combat.bards().collect()
    }

    pub fn chopper(&self) -> Option<&Chopper> {
        self.combat
            .slot_enemies()
            .iter()
            .find_map(|e| Some(e.as_any()?.downcast_ref::<SidecarRamEnemy>()?.chopper()))
    }

    /// Fixture hook: replace the Bard's machine (a setup write).
    pub fn set_bard(&mut self, bard: Bard) {
        for e in self.combat.slot_enemies_mut().iter_mut() {
            if let Some(b) = e
                .as_any_mut()
                .and_then(|a| a.downcast_mut::<BombLobberEnemy>())
            {
                *b = b.clone().with_bard(bard.clone());
            }
        }
    }

    /// Fixture hook: replace the Chopper's machine (a setup write).
    pub fn set_chopper(&mut self, chopper: Chopper) {
        for e in self.combat.slot_enemies_mut().iter_mut() {
            if let Some(c) = e
                .as_any_mut()
                .and_then(|a| a.downcast_mut::<SidecarRamEnemy>())
            {
                *c = c.clone().with_chopper(chopper.clone());
            }
        }
    }

    /// Every `Yard` act, `(tick, enemy id, act)`, in log order.
    pub fn acts(&self) -> Vec<(u64, u32, YardAct)> {
        self.combat
            .events
            .iter()
            .filter_map(|e| match *e {
                CombatEvent::Yard { tick, enemy, act } => Some((tick, enemy, act)),
                _ => None,
            })
            .collect()
    }

    pub fn hurts(&self) -> Vec<(u64, u32, HeroId)> {
        self.combat
            .events
            .iter()
            .filter_map(|e| match *e {
                CombatEvent::HeroHurt {
                    tick, source, hero, ..
                } => Some((tick, source, hero)),
                _ => None,
            })
            .collect()
    }

    pub fn defeats(&self) -> Vec<(u64, u32)> {
        self.combat
            .events
            .iter()
            .filter_map(|e| match *e {
                CombatEvent::EnemyDefeated { tick, target, .. } => Some((tick, target)),
                _ => None,
            })
            .collect()
    }

    pub fn hero_defeats(&self) -> usize {
        self.combat
            .events
            .iter()
            .filter(|e| matches!(e, CombatEvent::HeroDefeated { .. }))
            .count()
    }

    /// The hurtbox of a hero.
    pub fn hurtbox(&self, id: HeroId) -> Rect {
        CombatState::hurtbox(&self.scene, id)
    }

    /// The pilots' read-only view of this room.
    pub fn view(&self) -> View<'_> {
        View {
            combat: &self.combat,
            scene: &self.scene,
            statics: &self.run.loaded.encounter.statics,
            exit_x: (self.run.loaded.encounter.exit.x + self.run.loaded.encounter.exit.w / 2)
                as f32,
        }
    }
}

// ----------------------------------------------------------------- inputs

pub fn press() -> RawInput {
    RawInput {
        attack: true,
        ..RawInput::NONE
    }
}

pub fn moving(dir: f32) -> RawInput {
    RawInput {
        move_x: dir,
        ..RawInput::NONE
    }
}

pub fn kick() -> RawInput {
    RawInput {
        physical: true,
        ..RawInput::NONE
    }
}

pub fn jump() -> RawInput {
    RawInput {
        jump: true,
        ..RawInput::NONE
    }
}

// ------------------------------------------------------------------- the view

/// A live bomb as a pilot sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BombView {
    pub charge: usize,
    pub x: f32,
    pub y: f32,
    pub landed: bool,
    pub returned: bool,
    /// Ticks until it detonates (0: this tick).
    pub fuse_left: u64,
}

/// A read-only view of a running yard: what the pilots read (a pure function of it). The fixtures build it
/// from a [`YardSim`]; the scene binary builds it from its own scene and combat state.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub combat: &'a CombatState,
    pub scene: &'a SceneSim,
    /// The sidecar's statics (the cart and the tank the pilots hop).
    pub statics: &'a [crate::encounter::StaticEntry],
    /// The column a pilot walks to once nothing is left: the middle of the exit.
    pub exit_x: f32,
}

impl View<'_> {
    pub fn x_of(&self, id: HeroId) -> f32 {
        self.scene.world.body(id).x
    }

    pub fn foot_of(&self, id: HeroId) -> f32 {
        self.scene.world.body(id).y - HERO_HALF_HEIGHT
    }

    pub fn hurt_of(&self, id: HeroId) -> Rect {
        CombatState::hurtbox(self.scene, id)
    }

    pub fn tick(&self) -> u64 {
        self.scene.world.tick
    }

    pub fn bards(&self) -> Vec<(u32, &Bard)> {
        self.combat.bards().collect()
    }

    pub fn chopper(&self) -> Option<&Chopper> {
        self.combat
            .slot_enemies()
            .iter()
            .find_map(|e| Some(e.as_any()?.downcast_ref::<SidecarRamEnemy>()?.chopper()))
    }

    /// The live bombs in the room.
    pub fn bombs(&self) -> Vec<BombView> {
        let tick = self.tick();
        self.combat
            .bombs()
            .map(|(charge, stick, returned)| BombView {
                charge,
                x: stick.x,
                y: stick.y,
                landed: stick.landed,
                returned,
                fuse_left: stick.detonate_tick.saturating_sub(tick),
            })
            .collect()
    }

    /// The living goblins, `(x, awake)`.
    pub fn goblins(&self) -> Vec<f32> {
        self.combat
            .enemies
            .iter()
            .filter(|g| g.alive())
            .map(|g| g.x)
            .collect()
    }

    /// Whether the room still holds a living Bard or goblin (beat Y1 is not cleared).
    pub fn y1_alive(&self) -> bool {
        !self.goblins().is_empty() || self.bards().iter().any(|(_, b)| b.alive())
    }
}

// ------------------------------------------------------------------ pilots

/// The action toward `dir`: a hero that does not face it first turns with a slow step (a press commits the
/// facing it was made with), then acts on the next tick.
fn turn_and(v: &View<'_>, hero: HeroId, dir: f32, raw: RawInput) -> RawInput {
    let facing = v.scene.world.body(hero).facing;
    if (dir >= 0.0) != (facing >= 0) {
        return moving(dir * 0.25);
    }
    raw
}

/// A walking hero pushing toward a lane step (the cart, the tank, the stack) hops it.
pub fn with_hop_for(v: &View<'_>, hero: HeroId, mut raw: RawInput) -> RawInput {
    let body = v.scene.world.body(hero);
    if raw.move_x == 0.0 || !body.grounded {
        return raw;
    }
    let ahead = body.x + raw.move_x.signum() * 30.0;
    let step = |l: f32, r: f32| {
        let inside = ahead >= l && ahead <= r;
        let on_it = body.x >= l && body.x <= r;
        inside && !on_it
    };
    let near_static = v
        .statics
        .iter()
        .any(|st| step(st.rect.x as f32, st.rect.right() as f32));
    // The scrap stack (a partition prop standing 48 px tall) and its remnant are lane steps too.
    let near_stack = v.combat.env().is_some_and(|_| {
        v.scene.world.solids.iter().any(|b| {
            b.intact
                && b.rect.height >= 12.0
                && b.rect.top() <= v.floor() + 60.0
                && b.rect.top() > v.floor() + 8.0
                && step(b.rect.left, b.rect.right())
        })
    });
    raw.jump = near_static || near_stack;
    raw
}

impl View<'_> {
    /// World y of the lane floor.
    pub fn floor(&self) -> f32 {
        self.scene.world.hero_foot_y()
    }
}

/// Carl's melee clock: the running move and its tick, `None` when idle.
fn carl_move(v: &View<'_>) -> Option<(MoveId, u16)> {
    v.scene
        .world
        .hero
        .melee
        .current()
        .map(|m| (m.spec.id, m.tick))
}

/// A jab, or the chained haymaker when the jab is running and the chain window is open.
fn jab_or_haymaker(v: &View<'_>, dir: f32) -> RawInput {
    match carl_move(v) {
        None => turn_and(v, HeroId::Carl, dir, press()),
        Some((MoveId::Jab, tick)) if (4..=12).contains(&tick) => {
            turn_and(v, HeroId::Carl, dir, press())
        }
        Some(_) => RawInput::NONE,
    }
}

/// The ram gap of the Chopper toward `hero`: the ram box's front edge to the hero's near hurtbox edge, along the
/// charge direction (negative once the hero is inside the box).
fn ram_gap(c: &Chopper, hurt: Rect) -> f32 {
    let t = crate::bomb_lobber::YardTuning::active();
    let front = f32::from(t.sidecar_ram.ram_box.x1);
    if c.dir() >= 0 {
        hurt.left - (c.x + front)
    } else {
        (c.x - front) - hurt.right()
    }
}

/// The charge answer shared by both heroes (spec section 8.5): during `Charge`, jump on the first tick the ram
/// gap is between 16 and 40 px. `None` while the Chopper is not charging at this hero.
fn jump_the_ram(v: &View<'_>, me: HeroId, jump_input: RawInput) -> Option<RawInput> {
    let c = v.chopper().filter(|c| c.state == RamState::Charge)?;
    let hurt = v.hurt_of(me);
    let gap = ram_gap(c, hurt);
    let ahead = (c.x - v.x_of(me)) * f32::from(c.dir()) < 0.0;
    if !ahead || !v.scene.world.body(me).grounded {
        return Some(RawInput::NONE);
    }
    if (16.0..=40.0).contains(&gap) {
        Some(jump_input)
    } else {
        Some(RawInput::NONE)
    }
}

/// Where a hero waits for the Chopper: `64..=96` px in front of the stack's right face (x 1312 to 1344).
const WAIT_X: f32 = 1328.0;

/// The nearest live bomb that threatens `x` (a blast radius of 64 covers both the bomb's own 40 and a
/// returned bomb's 64, the kicker taking the reduced damage).
fn bomb_near(v: &View<'_>, x: f32, radius: f32) -> Option<BombView> {
    v.bombs()
        .into_iter()
        .filter(|b| (b.x - x).abs() < radius)
        .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
}

/// Carl alone against the yard (`carl_direct`, spec sections 7.6 and 8.5): jabs the goblins that reach him,
/// rushes the Bard (a hit cancels its tell), kicks a landed bomb back toward the Bard when it lies in front of
/// him and steps out of the ring otherwise, then waits in front of the stack and jumps the Chopper's charge.
/// A pure function of the finished state.
pub fn carl_direct(v: &View<'_>) -> RawInput {
    let me = HeroId::Carl;
    let body = v.scene.world.body(me);
    let x = body.x;
    let busy = v.scene.world.hero.melee.busy();
    // ENEMY-Q31: a press held through the hurt stun never has a fresh edge when it ends, so release it.
    if v.combat.hurt_ticks_of(me) > 0 {
        return RawInput::NONE;
    }
    // The Chopper's charge first: the jump window decides everything.
    if let Some(raw) = jump_the_ram(v, me, jump()) {
        return raw;
    }
    // A live bomb: kick it back toward the Bard, or leave the ring.
    if let Some(b) = bomb_near(v, x, 72.0) {
        let dx = b.x - x;
        let dir_to = if dx >= 0.0 { 1.0 } else { -1.0 };
        if !b.returned {
            // A bomb in front of Carl (east, toward the Bard) within the kick's reach: kick it.
            if body.grounded && (6.0..=30.0).contains(&dx) && !busy && body.facing > 0 {
                return kick();
            }
            if body.grounded && (6.0..=30.0).contains(&dx) && !busy {
                return turn_and(v, me, 1.0, kick());
            }
            // Too late to line it up, or on the wrong side: leave the ring (away from the bomb).
            if b.fuse_left < 24 || dx < 0.0 {
                return with_hop_for(v, me, moving(-dir_to));
            }
            // East of Carl and in time: step to it.
            if dx > 30.0 {
                return moving(1.0);
            }
            return with_hop_for(v, me, moving(-dir_to));
        }
        // A returned bomb is flying away east: keep out of its ring.
        if (b.x - x).abs() < 70.0 {
            return with_hop_for(v, me, moving(-dir_to));
        }
    }
    // The goblins that reach him.
    let goblin = v
        .goblins()
        .into_iter()
        .map(|gx| (gx - x, gx))
        .filter(|(dx, _)| dx.abs() < 70.0)
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
    if let Some((dx, _)) = goblin {
        let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
        if body.grounded && dx.abs() <= 44.0 {
            return jab_or_haymaker(v, dir);
        }
        if !busy {
            return moving(dir);
        }
        return RawInput::NONE;
    }
    // The Bard: rush it and hit it (a hit before the bomb leaves cancels the throw).
    if let Some((_, b)) = v.bards().into_iter().find(|(_, b)| b.alive() && b.awake()) {
        let dx = b.x - x;
        let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
        if body.grounded && dx.abs() <= 40.0 {
            return jab_or_haymaker(v, dir);
        }
        if !busy {
            return with_hop_for(v, me, moving(dir));
        }
        return RawInput::NONE;
    }
    // Y1 not yet woken (a sleeping Bard or goblin ahead): walk on.
    if v.y1_alive() {
        return with_hop_for(v, me, moving(1.0));
    }
    // Y2: the Chopper. Wait in front of the stack, facing it, and let the charge come.
    if let Some(c) = v.chopper().filter(|c| c.alive()) {
        if !body.grounded {
            return moving(1.0);
        }
        if x < WAIT_X - 8.0 {
            return with_hop_for(v, me, moving(1.0));
        }
        if x > WAIT_X + 40.0 && c.state != RamState::Charge {
            return moving(-1.0);
        }
        // Facing the Chopper (east) while it tells, charges and rests.
        if body.facing < 0 {
            return moving(0.25);
        }
        // A wrecked-by-hits fallback: while it rests next to Carl, hit it.
        if c.state == RamState::Rest && (c.x - x).abs() < 90.0 && !busy {
            return turn_and(v, me, 1.0, press());
        }
        return RawInput::NONE;
    }
    // Nothing left in reach: walk the lane to the exit (hopping the tank).
    if x < v.exit_x {
        with_hop_for(v, me, moving(1.0))
    } else {
        RawInput::NONE
    }
}

/// Donut alone against the yard (`donut_mobile`, spec sections 7.6 and 8.5): bolts at the Bard from 160 to
/// 240 px, pounces a goblin that reaches her, moves 48 px off a landed bomb, then waits in front of the stack
/// and jumps the Chopper's charge with her own jump. A pure function of the finished state.
pub fn donut_mobile(v: &View<'_>) -> RawInput {
    let me = HeroId::Donut;
    let body = v.scene.world.body(me);
    let x = body.x;
    let busy = v.combat.donut_move_view().is_some() || v.combat.donut_cast().is_some();
    if let Some(raw) = jump_the_ram(v, me, jump()) {
        return raw;
    }
    // A live bomb: move 48 px off it (her ring is the bomb's 40 px).
    if let Some(b) = bomb_near(v, x, 64.0) {
        let dir_from = if x >= b.x { 1.0 } else { -1.0 };
        return with_hop_for(v, me, moving(dir_from));
    }
    // A goblin that reaches her: a pounce from a pace away.
    let goblin = v
        .goblins()
        .into_iter()
        .map(|gx| (gx - x, gx))
        .filter(|(dx, _)| dx.abs() < 90.0)
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
    if let Some((dx, _)) = goblin {
        let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
        if body.grounded && (8.0..=60.0).contains(&dx.abs()) && !busy {
            return turn_and(v, me, dir, kick());
        }
        if dx.abs() < 40.0 {
            return moving(-dir);
        }
        return RawInput::NONE;
    }
    // The Bard: bolts from 160 to 240 px.
    if let Some((_, b)) = v.bards().into_iter().find(|(_, b)| b.alive() && b.awake()) {
        let dx = b.x - x;
        let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
        let dist = dx.abs();
        if !body.grounded {
            return moving(dir);
        }
        if dist > 240.0 {
            return with_hop_for(v, me, moving(dir));
        }
        if dist < 150.0 {
            return moving(-dir);
        }
        if !busy {
            return turn_and(v, me, dir, press());
        }
        return RawInput::NONE;
    }
    if v.y1_alive() {
        return with_hop_for(v, me, moving(1.0));
    }
    if let Some(c) = v.chopper().filter(|c| c.alive()) {
        if !body.grounded {
            return moving(1.0);
        }
        if x < WAIT_X - 8.0 {
            return with_hop_for(v, me, moving(1.0));
        }
        if x > WAIT_X + 40.0 && c.state != RamState::Charge {
            return moving(-1.0);
        }
        if body.facing < 0 {
            return moving(0.25);
        }
        return RawInput::NONE;
    }
    if x < v.exit_x {
        with_hop_for(v, me, moving(1.0))
    } else {
        RawInput::NONE
    }
}

// ------------------------------------------------------------ evidence pilots

/// The evidence pilots of `--yard-pilot` (window captures and headless runs of the yard).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pilot {
    /// Carl fights the yard with `carl_direct`, then walks to the exit.
    Carl,
    /// The first tick swaps to Donut, who plays `donut_mobile`, then walks to the exit.
    Donut,
    /// Evidence only: Carl walks in as `carl_direct` does, then stands still while the Bard tells, throws and
    /// the bomb bursts on camera, and fights as `carl_direct` after.
    Bait,
}

impl Pilot {
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "carl" => Ok(Self::Carl),
            "donut" => Ok(Self::Donut),
            "bait" => Ok(Self::Bait),
            other => Err(format!(
                "unknown --yard-pilot {other:?} (carl, donut or bait)"
            )),
        }
    }
}

/// The bait pilot holds still while a woken Bard is within this many px and a bomb has not burst yet.
pub const BAIT_HOLD_RANGE: f32 = 260.0;

fn bait_holds(v: &View<'_>) -> bool {
    let x = v.scene.world.body(HeroId::Carl).x;
    v.bards().iter().any(|(_, b)| {
        b.alive() && b.awake() && b.thrown() == 0 && (b.x - x).abs() <= BAIT_HOLD_RANGE
    }) && v.scene.world.body(HeroId::Carl).health >= 4
}

/// The pilot's input for this tick: a pure function of the finished state.
pub fn pilot(kind: Pilot, v: &View<'_>) -> RawInput {
    match kind {
        Pilot::Carl => carl_direct(v),
        Pilot::Donut if v.scene.world.tick == 0 => RawInput {
            swap: true,
            ..RawInput::NONE
        },
        Pilot::Donut => donut_mobile(v),
        Pilot::Bait if bait_holds(v) => RawInput::NONE,
        Pilot::Bait => carl_direct(v),
    }
}

/// Whether a Bard is in a state a pilot reads as busy throwing.
pub fn bard_throwing(b: &Bard) -> bool {
    matches!(b.state, BardState::Tell | BardState::Throw)
}

#[cfg(test)]
mod tests;
