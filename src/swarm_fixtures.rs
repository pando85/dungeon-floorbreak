//! ENEMY-1 scenario fixtures and pilots (`docs/01-design/floor-01-remaining-enemies.md` sections 9.5 and
//! 10): the `warren` driven by scripted party inputs on the launched room, deterministic, seeded and
//! fixed-tick. Every fixture runs twice and must end on an identical state hash. Bevy-free.
//!
//! The scripts are **closed loops on the state** (the heroes' columns and the enemies' phases), never tick
//! counts. Where a row names an exact pivot the fixture writes that one position at setup, once; every
//! other step is an input. The uncontrolled hero of an isolated run is **parked** in the protected spawn
//! (x 80) each tick, so no companion or follower can add a second fighter.
//!
//! The pilots are the bot answers of the spec (sections 3.5, 4.5, 5.5): [`carl_direct`] and
//! [`donut_mobile`] read a [`SwarmSim`] and answer with legal raw inputs, one tick at a time. `enemy_eval`
//! ([`crate::enemy_eval`]) and the evidence pilot of `--warren-pilot` both call them.

use std::path::Path;

use crate::carl_prog::CarlProgFlags;
use crate::combat::CombatEvent;
use crate::combat_scene::CombatState;
use crate::combat_scene::rat::RatEnemy;
use crate::combat_scene::swarmer::{ClutchEnemy, GuardEnemy, SwarmerEnemy};
use crate::corridor::SceneSim;
use crate::donut_prog::DonutProgFlags;
use crate::f01_late::Loadout;
use crate::f01_warren::{self, WarrenRun};
use crate::input::{RawInput, SlotInputs};
use crate::party::{HeroId, PROVISIONAL_TUNING, PadId, PartyState, PartyTuning};
use crate::prototype::{HERO_HALF_HEIGHT, Rect};
use crate::rat::{Rat, RatState};
use crate::rest_fixtures::{BOT, Party};
use crate::swarmer::{
    Clutch, Guard, GuardState, SwarmAct, SwarmKind, SwarmTuning, Swarmer, SwarmerState,
};

/// The fixed-tick budget of a room fixture.
pub const MAX_TICKS: u64 = 6000;
/// The seed of the fixtures' `--cf02-seed`.
pub const SEED: u64 = 0x0F01_7207_5EED;
/// Where an isolated run parks the uncontrolled hero (inside `protected_spawn`).
pub const PARK_X: f32 = 80.0;

/// One `Tell` as the scene saw it: the attacker, its idle hurtbox x range and the camera view the slot
/// step read (the in-view rule, ENEMY-AD-SEEN).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TellFact {
    pub tick: u64,
    pub enemy: u32,
    pub body: (f32, f32),
    pub view: (f32, f32),
}

/// A launched warren with a party, stepped the way the interactive scene steps it.
pub struct SwarmSim {
    pub run: WarrenRun,
    pub scene: SceneSim,
    pub combat: CombatState,
    pub party: PartyState,
    /// The uncontrolled hero parked in the protected spawn each tick (`None`: free).
    pub parked: Option<HeroId>,
    pub solo_donut: bool,
    /// What the scene looked like at each `Tell`, in log order.
    pub tell_log: Vec<TellFact>,
    /// The largest number of woken, living warren enemies seen at the end of a tick.
    pub max_living: usize,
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
    /// The ledger the run carries in from the refuge (`None`: the room's own empty start).
    pub carry: Option<crate::story_unlock::LedgerSnapshot>,
}

/// The ledger the refuge hands the warren in the floor run (ENEMY-Q10): Donut holds Light on Your Feet
/// (`jump_reach_boost`), granted by `f01_safe_room_reward_found`. The warren passes it through unchanged.
pub fn refuge_carry() -> crate::story_unlock::LedgerSnapshot {
    use crate::story_unlock::{LedgerSnapshot, SNAPSHOT_VERSION, SnapshotHeld, SnapshotReceipt};
    LedgerSnapshot {
        version: SNAPSHOT_VERSION,
        held: vec![SnapshotHeld {
            hero: 1,
            capability: "jump_reach_boost".to_owned(),
        }],
        receipts: vec![SnapshotReceipt {
            hero: 1,
            capability: "jump_reach_boost".to_owned(),
            tick: 600,
            source: "f01_safe_room_reward_found".to_owned(),
        }],
    }
}

impl SimSetup {
    /// The room under the Story flags, entered from the refuge (its ledger carried in).
    pub fn story(party: Party, parked: Option<HeroId>) -> Self {
        let (carl, donut) = Loadout::Story.flags();
        Self {
            party,
            parked,
            carl,
            donut,
            carry: Some(refuge_carry()),
        }
    }
}

impl SwarmSim {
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
            ..
        } = *setup;
        let run = f01_warren::launch(root)?;
        let mut scene = SceneSim::new_at(&run.kit, 360, run.fixture.carl_x)?;
        let mut combat = f01_warren::combat_for(&run, &mut scene, carl, donut, Some(SEED))?;
        if let Some(snapshot) = &setup.carry {
            combat
                .carry_story(snapshot)
                .map_err(|e| format!("the refuge's ledger is not accepted: {e}"))?;
        }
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
        self.max_living = self.max_living.max(self.combat.swarm_living());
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

    /// Record the `Tell`s logged since the event counter `seen`.
    fn log_tells(&mut self, seen: u64) {
        let from = seen.saturating_sub(self.combat.dropped_events as u64) as usize;
        let tells: Vec<(u64, u32)> = self.combat.events[from.min(self.combat.events.len())..]
            .iter()
            .filter_map(|e| match *e {
                CombatEvent::Swarm {
                    tick,
                    enemy,
                    act: SwarmAct::Tell { .. },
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

    /// The idle hurtbox x range of enemy `id` (mirrored by its facing), `None` for an unknown id.
    pub fn idle_body(&self, id: u32) -> Option<(f32, f32)> {
        let t = SwarmTuning::active();
        let slot = self.combat.slot_enemies();
        let e = slot.iter().find(|e| e.target_id() == id)?;
        let any = e.as_any()?;
        let (x, facing, b) = if let Some(r) = any.downcast_ref::<RatEnemy>() {
            (r.rat().x, r.rat().facing, t.rat.hurt_idle)
        } else if let Some(s) = any.downcast_ref::<SwarmerEnemy>() {
            (s.swarmer().x, s.swarmer().facing, t.swarmer.hurt_idle)
        } else {
            let g = any.downcast_ref::<GuardEnemy>()?;
            (g.guard().x, g.guard().facing, t.swarm_guard.hurt_idle)
        };
        let (x0, x1) = (f32::from(b.x0), f32::from(b.x1));
        Some(if facing >= 0 {
            (x + x0, x + x1)
        } else {
            (x - x1, x - x0)
        })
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

    /// The rats, `(roster index, machine)`.
    pub fn rats(&self) -> Vec<(usize, &Rat)> {
        self.combat
            .slot_enemies()
            .iter()
            .enumerate()
            .filter_map(|(i, e)| Some((i, e.as_any()?.downcast_ref::<RatEnemy>()?.rat())))
            .collect()
    }

    /// The swarmers (roster ones and clutch spawns), `(target id, machine)`.
    pub fn swarmers(&self) -> Vec<(u32, &Swarmer)> {
        self.combat.swarmers().collect()
    }

    pub fn guard(&self) -> Option<&Guard> {
        self.combat
            .slot_enemies()
            .iter()
            .find_map(|e| Some(e.as_any()?.downcast_ref::<GuardEnemy>()?.guard()))
    }

    pub fn clutch(&self) -> Option<&Clutch> {
        self.combat
            .slot_enemies()
            .iter()
            .find_map(|e| Some(e.as_any()?.downcast_ref::<ClutchEnemy>()?.clutch()))
    }

    /// Fixture hook: replace the guard's machine (a setup write).
    pub fn set_guard(&mut self, guard: Guard) {
        self.with_slot_mut(|e| {
            if let Some(g) = e.as_any_mut().and_then(|a| a.downcast_mut::<GuardEnemy>()) {
                *g = g.clone().with_guard(guard.clone());
            }
        });
    }

    fn with_slot_mut(&mut self, f: impl FnMut(&mut Box<dyn crate::scene_enemy::SlotEnemy>)) {
        self.combat.slot_enemies_mut().iter_mut().for_each(f);
    }

    /// Every living warren enemy of the slot.
    pub fn living(&self) -> Vec<u32> {
        self.combat
            .slot_enemies()
            .iter()
            .filter(|e| e.alive())
            .map(|e| e.target_id())
            .collect()
    }

    /// Every `Swarm` act, `(tick, enemy id, act)`, in log order.
    pub fn acts(&self) -> Vec<(u64, u32, SwarmAct)> {
        self.combat
            .events
            .iter()
            .filter_map(|e| match *e {
                CombatEvent::Swarm { tick, enemy, act } => Some((tick, enemy, act)),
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
}

/// Whether a rat is in a state a pilot reads as a threat in front.
pub fn rat_in_lunge(r: &Rat) -> bool {
    r.state == RatState::Lunge
}

/// Whether the guard is mid attack (armored).
pub fn guard_attacking(g: &Guard) -> bool {
    matches!(g.state, GuardState::Tell | GuardState::Strike)
}

/// Whether a swarmer is mid attack.
pub fn swarmer_attacking(s: &Swarmer) -> bool {
    matches!(s.state, SwarmerState::Tell | SwarmerState::Strike)
}

/// Which kind a slot target id belongs to.
pub fn kind_of(id: u32) -> Option<SwarmKind> {
    use crate::swarmer::{
        CLUTCH_ID_BASE, GUARD_ID_BASE, ID_BLOCK_END, RAT_ID_BASE, SWARMER_ID_BASE,
    };
    Some(match id {
        i if (RAT_ID_BASE..SWARMER_ID_BASE).contains(&i) => SwarmKind::Rat,
        // A clutch spawn (`SPAWN_ID_BASE..GUARD_ID_BASE`) is a swarmer too.
        i if (SWARMER_ID_BASE..GUARD_ID_BASE).contains(&i) => SwarmKind::Swarmer,
        i if (GUARD_ID_BASE..CLUTCH_ID_BASE).contains(&i) => SwarmKind::Guard,
        i if (CLUTCH_ID_BASE..ID_BLOCK_END).contains(&i) => SwarmKind::Clutch,
        _ => return None,
    })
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

pub fn stomp() -> RawInput {
    RawInput {
        physical: true,
        down: true,
        ..RawInput::NONE
    }
}

pub fn kick() -> RawInput {
    RawInput {
        physical: true,
        ..RawInput::NONE
    }
}

// ------------------------------------------------------------------- the view

/// A read-only view of a running warren: what the pilots read (a pure function of it). The fixtures build it
/// from a [`SwarmSim`]; the scene binary builds it from its own scene and combat state.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub combat: &'a CombatState,
    pub scene: &'a SceneSim,
    /// The sidecar's statics (the banks the pilots hop).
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

    /// World y of the lane floor: the feet of the first slot enemy (they all stand on it).
    pub fn floor(&self) -> f32 {
        self.combat
            .slot_enemies()
            .first()
            .and_then(|e| e.death_body())
            .map_or_else(|| self.scene.world.hero_foot_y(), |b| b.ground_y)
    }

    /// The rats, `(roster index, machine)`.
    pub fn rats(&self) -> Vec<(usize, &Rat)> {
        self.combat
            .slot_enemies()
            .iter()
            .enumerate()
            .filter_map(|(i, e)| Some((i, e.as_any()?.downcast_ref::<RatEnemy>()?.rat())))
            .collect()
    }

    /// The swarmers (roster ones and clutch spawns), `(target id, machine)`.
    pub fn swarmers(&self) -> Vec<(u32, &Swarmer)> {
        self.combat.swarmers().collect()
    }

    pub fn guard(&self) -> Option<&Guard> {
        self.combat
            .slot_enemies()
            .iter()
            .find_map(|e| Some(e.as_any()?.downcast_ref::<GuardEnemy>()?.guard()))
    }

    pub fn clutch(&self) -> Option<&Clutch> {
        self.combat
            .slot_enemies()
            .iter()
            .find_map(|e| Some(e.as_any()?.downcast_ref::<ClutchEnemy>()?.clutch()))
    }
}

impl SwarmSim {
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

// ------------------------------------------------------------------ pilots

/// What a pilot sees of one living enemy.
#[derive(Debug, Clone, Copy)]
struct Seen {
    kind: SwarmKind,
    x: f32,
    /// The pivot's signed x offset from the hero.
    dx: f32,
    /// The state-dependent facts a pilot needs.
    lunging: bool,
    awake: bool,
}

fn seen_of(v: &View<'_>, hero_x: f32) -> Vec<Seen> {
    let mut out = Vec::new();
    for (_, r) in v.rats() {
        if r.alive() {
            out.push(Seen {
                kind: SwarmKind::Rat,
                x: r.x,
                dx: r.x - hero_x,
                lunging: rat_in_lunge(r),
                awake: r.awake(),
            });
        }
    }
    for (_, s) in v.swarmers() {
        if s.alive() {
            out.push(Seen {
                kind: SwarmKind::Swarmer,
                x: s.x,
                dx: s.x - hero_x,
                lunging: false,
                awake: s.awake(),
            });
        }
    }
    if let Some(g) = v.guard().filter(|g| g.alive()) {
        out.push(Seen {
            kind: SwarmKind::Guard,
            x: g.x,
            dx: g.x - hero_x,
            lunging: false,
            awake: g.awake(),
        });
    }
    if let Some(c) = v.clutch().filter(|c| c.alive()) {
        out.push(Seen {
            kind: SwarmKind::Clutch,
            x: c.x,
            dx: c.x - hero_x,
            lunging: false,
            awake: c.awake(),
        });
    }
    out
}

/// A walking hero pushing toward a lane step (a bank) hops it.
pub fn with_hop_for(v: &View<'_>, hero: HeroId, mut raw: RawInput) -> RawInput {
    let body = v.scene.world.body(hero);
    if raw.move_x == 0.0 || !body.grounded {
        return raw;
    }
    let ahead = body.x + raw.move_x.signum() * 30.0;
    let near = v.statics.iter().any(|st| {
        let (l, r) = (st.rect.x as f32, st.rect.right() as f32);
        let inside = ahead >= l && ahead <= r;
        let on_it = body.x >= l && body.x <= r;
        inside && !on_it
    });
    raw.jump = near;
    raw
}

/// Whether a hero stands on a lane step (a bank) rather than on the lane floor.
fn on_step(v: &View<'_>, hero: HeroId) -> bool {
    v.foot_of(hero) > v.floor() + 8.0
}

/// Whether a standing lane step (a bank) lies between `x` and `tx` (a walker on the far side cannot reach).
fn step_between(v: &View<'_>, x: f32, tx: f32) -> bool {
    let (lo, hi) = if x <= tx { (x, tx) } else { (tx, x) };
    v.statics.iter().any(|st| {
        let (l, r) = (st.rect.x as f32, st.rect.right() as f32);
        st.rect.h >= 16 && l > lo && r < hi
    })
}

/// The action toward `dir`: a hero that does not face it first turns with a slow step (a press commits the
/// facing it was made with), then acts on the next tick.
fn turn_and(v: &View<'_>, hero: HeroId, dir: f32, raw: RawInput) -> RawInput {
    let facing = v.scene.world.body(hero).facing;
    if (dir >= 0.0) != (facing >= 0) {
        return moving(dir * 0.25);
    }
    raw
}

/// Carl's melee clock: the running move and its tick, `None` when idle.
fn carl_move(v: &View<'_>) -> Option<(crate::combat::MoveId, u16)> {
    v.scene
        .world
        .hero
        .melee
        .current()
        .map(|m| (m.spec.id, m.tick))
}

/// A jab, or the chained haymaker when the jab is running and the chain window is open.
fn jab_or_haymaker(v: &View<'_>, dir: f32, haymaker: bool) -> RawInput {
    match carl_move(v) {
        None => turn_and(v, HeroId::Carl, dir, press()),
        Some((crate::combat::MoveId::Jab, tick)) if haymaker && (4..=12).contains(&tick) => {
            turn_and(v, HeroId::Carl, dir, press())
        }
        Some(_) => RawInput::NONE,
    }
}

/// Carl alone against the warren (`carl_direct`, spec sections 3.5, 4.5, 5.5): a closed loop on the state
/// that stomps what is low and near, kicks a lunging rat, jabs the guard's armored tell and hits it between
/// its strikes (backing off before each shove), breaks the clutch and walks the lane. A pure function of
/// the finished state.
pub fn carl_direct(v: &View<'_>) -> RawInput {
    let me = HeroId::Carl;
    let body = v.scene.world.body(me);
    let x = body.x;
    let busy = v.scene.world.hero.melee.busy();
    // ENEMY-Q31: a press held through the hurt stun never has a fresh edge when it ends, so release it.
    if v.combat.hurt_ticks_of(me) > 0 {
        return RawInput::NONE;
    }
    let seen = seen_of(v, x);
    let guard_window = v.guard().is_some_and(|g| {
        g.alive()
            && matches!(g.state, GuardState::Tell | GuardState::Strike)
            && g.attack_tick() <= SwarmTuning::active().swarm_guard.strike_end + 2
            && (g.x - x).abs() < 64.0
    });
    let nearest = |pred: &dyn Fn(&Seen) -> bool| {
        seen.iter()
            .filter(|s| pred(s))
            .min_by(|a, b| a.dx.abs().total_cmp(&b.dx.abs()))
            .copied()
    };
    // The guard's armored window: nothing but backing off (or jabbing the tell) counts.
    if let Some(g) = v.guard().filter(|g| g.alive() && g.awake()) {
        let dir = if g.x >= x { 1.0 } else { -1.0 };
        let dist = (g.x - x).abs();
        if guard_window {
            let a = g.attack_tick();
            if g.state == GuardState::Tell && a <= 18 && dist <= 56.0 && body.grounded {
                return jab_or_haymaker(v, dir, false);
            }
            return if dist < 66.0 {
                moving(-dir)
            } else {
                RawInput::NONE
            };
        }
    }
    // The low ones first: a rat or a swarmer within reach of the stomp.
    if let Some(t) = nearest(&|s| {
        matches!(s.kind, SwarmKind::Rat | SwarmKind::Swarmer) && s.awake && !step_between(v, x, s.x)
    }) {
        let dir = if t.dx >= 0.0 { 1.0 } else { -1.0 };
        let dist = t.dx.abs();
        if !busy && body.grounded {
            if t.lunging && dist <= 44.0 {
                return turn_and(v, me, dir, kick());
            }
            if dist <= 56.0 {
                return turn_and(v, me, dir, stomp());
            }
        }
        if dist <= 120.0 && !guard_window && !on_step(v, me) {
            // Let it come: hold the column.
            return RawInput::NONE;
        }
    }
    // The guard and the clutch of the nest.
    if let Some(g) = v.guard().filter(|g| g.alive() && g.awake()) {
        let dir = if g.x >= x { 1.0 } else { -1.0 };
        let dist = (g.x - x).abs();
        if !body.grounded {
            // In the air (a hop of a bank): keep the push.
            return moving(dir);
        }
        if dist <= 58.0 {
            return jab_or_haymaker(v, dir, true);
        }
        if !busy {
            return with_hop_for(v, me, moving(dir));
        }
        return RawInput::NONE;
    }
    if let Some(c) = v.clutch().filter(|c| c.alive() && c.awake()) {
        let dir = if c.x >= x { 1.0 } else { -1.0 };
        let dist = (c.x - x).abs();
        if !body.grounded {
            return moving(dir);
        }
        if !busy && dist <= 38.0 {
            return turn_and(v, me, dir, kick());
        }
        if !busy && dist > 34.0 {
            return with_hop_for(v, me, moving(dir));
        }
        return RawInput::NONE;
    }
    // Nothing left in reach: walk the lane to the exit (hopping the banks).
    let exit = v.exit_x;
    if x < exit {
        with_hop_for(v, me, moving(1.0))
    } else {
        RawInput::NONE
    }
}

/// Donut alone against the warren (`donut_mobile`, spec sections 3.5, 4.5, 5.5): pounces what is low and
/// near, casts at the guard and the clutch from range (her bolts fly over the vermin), backs away from the
/// guard's armored window and walks the lane. A pure function of the finished state.
pub fn donut_mobile(v: &View<'_>) -> RawInput {
    let me = HeroId::Donut;
    let body = v.scene.world.body(me);
    let x = body.x;
    let busy = v.combat.donut_move_view().is_some() || v.combat.donut_cast().is_some();
    let seen = seen_of(v, x);
    let nearest = |pred: &dyn Fn(&Seen) -> bool| {
        seen.iter()
            .filter(|s| pred(s))
            .min_by(|a, b| a.dx.abs().total_cmp(&b.dx.abs()))
            .copied()
    };
    // The guard's armored window first: nothing but backing away counts.
    if let Some(g) = v.guard().filter(|g| g.alive() && g.awake()) {
        let dist = (g.x - x).abs();
        let dir = if g.x >= x { 1.0 } else { -1.0 };
        if guard_attacking(g) && dist < 90.0 {
            return moving(-dir);
        }
    }
    // The low ones: a pounce from a pace away.
    if let Some(t) = nearest(&|s| {
        matches!(s.kind, SwarmKind::Rat | SwarmKind::Swarmer) && s.awake && !step_between(v, x, s.x)
    }) {
        let dir = if t.dx >= 0.0 { 1.0 } else { -1.0 };
        let dist = t.dx.abs();
        if !body.grounded {
            return RawInput::NONE;
        }
        if !busy && (8.0..=60.0).contains(&dist) {
            return turn_and(v, me, dir, kick());
        }
        if dist <= 130.0 && !on_step(v, me) {
            return RawInput::NONE;
        }
    }
    // The guard and the clutch: bolts from range, a kite when the guard closes in.
    let nest = v
        .guard()
        .filter(|g| g.alive() && g.awake())
        .map(|g| (g.x, true))
        .or_else(|| {
            v.clutch()
                .filter(|c| c.alive() && c.awake())
                .map(|c| (c.x, false))
        });
    if let Some((tx, is_guard)) = nest {
        let dir = if tx >= x { 1.0 } else { -1.0 };
        let dist = (tx - x).abs();
        if !body.grounded {
            return moving(dir);
        }
        if is_guard && dist < 70.0 {
            return moving(-dir);
        }
        if dist <= 210.0 {
            if !busy {
                return turn_and(v, me, dir, press());
            }
            return RawInput::NONE;
        }
        return with_hop_for(v, me, moving(dir));
    }
    let exit = v.exit_x;
    if x < exit {
        with_hop_for(v, me, moving(1.0))
    } else {
        RawInput::NONE
    }
}

// ------------------------------------------------------------ evidence pilots

/// The evidence pilots of `--warren-pilot` (window captures and headless runs of the warren).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pilot {
    /// Carl fights the warren with `carl_direct`, then walks to the exit.
    Carl,
    /// The first tick swaps to Donut, who plays `donut_mobile`, then walks to the exit.
    Donut,
    /// Evidence only: Carl walks in as `carl_direct` does, then stands still while a woken enemy closes on
    /// him (its tell and its attack land on camera) until the first hit, and fights as `carl_direct` after.
    Bait,
    /// Evidence only (the Scatterer's bite clip): `Bait` for the rats, then Carl stands idle (no bot) once a woken
    /// Scatterer is within `BITE_HOLD_RANGE` and he is on the floor, so its tell and bite land on camera.
    Bite,
    /// Evidence only (the Guardian's wall-impact clip, the F-W7 geometry): after `wall_setup` the guard rests 17 px
    /// from the left bank with Carl facing it; Carl push-kicks it into the bank once.
    Wall,
}

/// Where the wall pilot's Carl starts and the way he faces (the F-W7 position, 61 px from the guard).
pub const WALL_START: (f32, i8) = (1445.0, -1);

/// The wall clip's setup (F-W7): the guard at rest 17 px from the left bank, a Scatterer near the wall. A setup
/// write of a fixture, applied to the freshly launched room (Carl is launched at [`WALL_START`]).
pub fn wall_setup(combat: &mut CombatState) {
    let t = SwarmTuning::active();
    let swarmer_id = SwarmKind::Swarmer.target_id(5);
    for e in combat.slot_enemies_mut().iter_mut() {
        if let Some(g) = e.as_any_mut().and_then(|a| a.downcast_mut::<GuardEnemy>()) {
            let guard = g.guard().clone().resting_at(t, 1384.0, 1);
            *g = g.clone().with_guard(guard);
        } else if e.target_id() == swarmer_id
            && let Some(s) = e
                .as_any()
                .and_then(|a| a.downcast_ref::<SwarmerEnemy>())
                .cloned()
        {
            let moved = s.swarmer().clone().hunting_at(1400.0, 1);
            *e = Box::new(s.with_swarmer(moved));
        }
    }
}

/// The bait pilot holds still while the nearest woken enemy is a rat within this many px and Carl is at full
/// health (4): the first rat's tell and bite land on camera, then `carl_direct` plays the rest of the room.
pub const BAIT_HOLD_RANGE: f32 = 140.0;
pub const BAIT_FULL_HEALTH: u8 = 4;

impl Pilot {
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "carl" => Ok(Self::Carl),
            "donut" => Ok(Self::Donut),
            "bait" => Ok(Self::Bait),
            "bite" => Ok(Self::Bite),
            "wall" => Ok(Self::Wall),
            other => Err(format!(
                "unknown --warren-pilot {other:?} (carl, donut, bait, bite or wall)"
            )),
        }
    }
}

fn bait_holds(v: &View<'_>) -> bool {
    let body = v.scene.world.body(HeroId::Carl);
    seen_of(v, body.x)
        .iter()
        .filter(|s| s.awake)
        .min_by(|a, b| a.dx.abs().total_cmp(&b.dx.abs()))
        .is_some_and(|s| {
            s.kind == SwarmKind::Rat
                && body.health >= BAIT_FULL_HEALTH
                && s.dx.abs() <= BAIT_HOLD_RANGE
        })
}

/// How near a woken Scatterer must be before the bite pilot goes idle.
pub const BITE_HOLD_RANGE: f32 = 60.0;

/// The bite pilot's idle: the nearest woken enemy is a Scatterer within [`BITE_HOLD_RANGE`] and Carl stands on
/// the floor (on a bank the low bite cannot reach him) and has taken at most the rat's bite: one Scatterer bite.
fn bite_idles(v: &View<'_>) -> bool {
    let body = v.scene.world.body(HeroId::Carl);
    let on_bank = v
        .statics
        .iter()
        .any(|st| body.x >= st.rect.x as f32 - 16.0 && body.x <= st.rect.right() as f32 + 16.0);
    !on_bank
        && body.health >= BAIT_FULL_HEALTH - 1
        && seen_of(v, body.x)
            .iter()
            .filter(|s| s.awake)
            .min_by(|a, b| a.dx.abs().total_cmp(&b.dx.abs()))
            .is_some_and(|s| s.kind == SwarmKind::Swarmer && s.dx.abs() <= BITE_HOLD_RANGE)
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
        Pilot::Bite if bite_idles(v) || bait_holds(v) => RawInput::NONE,
        Pilot::Bite => carl_direct(v),
        // F-W7: one push kick at a time until the guard has taken the kick and the impact.
        Pilot::Wall if v.scene.world.hero.melee.busy() || v.guard().is_none_or(|g| g.hp < 6) => {
            RawInput::NONE
        }
        Pilot::Wall => kick(),
    }
}

#[cfg(test)]
mod tests;
