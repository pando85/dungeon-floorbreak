//! Donut's swat, pounce, Magic Missile and mana inside the combat scene
//! (WORK-023, HUD-DEBT-02): the thin adapter between the Bevy-free domains
//! ([`crate::donut_moves`], [`crate::donut_mana`]) and [`CombatState`].
//!
//! A child module of `combat_scene`, so it reads and writes the combat state
//! directly while living in its own file. Nothing here runs unless the party is
//! live and `PartyTuning::donut_moves` is on; every piece of state it adds is
//! mixed into the hash only while it is non-default, so every legacy golden
//! (fixtures, party, boss, story) stays byte-identical whenever Donut's
//! abilities are locked or unused.
//!
//! Step order inside a tick (the same every tick): Carl, **Donut**, the scene's
//! physics, the goblins. Donut's step runs before her motion is integrated, as
//! the domain's tick contract asks: the pounce's launch impulse of tick 10 is
//! applied by the same tick's integration.

use super::companion::{Glance, MarkKind, llama_id};
use super::{
    BOSS_ENEMY_ID, CombatEvent, CombatState, DefeatCause, Goblin, GoblinMode, HeroId, InputFrame,
    RawInput, Rect, SceneSim, TICK_SECONDS, solid_at,
};
use crate::boss::BossHit;
use crate::combat::{DONUT_POUNCE, DONUT_SWAT, MAGIC_MISSILE, MoveId, MoveSpec};
use crate::companion::view::StableEntityId;
use crate::corridor::PartyStepCtx;
use crate::donut_mana::{
    DonutMana, DonutSetup, EmptyPress, ManaTuning, RestartKind, StartState, UnlockTrigger,
};
use crate::donut_moves::{
    CancelCause, DONUT_HERO, DonutMoveTuning, DonutMoves, HitStopSplit, LightGuard, MoveEvent,
    MoveKind, MoveView, StepInput, TargetKind, TargetState, TargetView, route_primary,
};
use crate::llama::{LlamaMode, LlamaTargets};
use crate::prototype::{BodyDrive, HERO_HALF_HEIGHT, HERO_HALF_WIDTH};

/// The Magic Missile cast: the bolt spawns on cast tick 4 (the release), the
/// cast ends on tick 16, which is also the re-fire tick (ANIM-DONUT-03).
pub const CAST_RELEASE_TICK: u16 = 4;
pub const CAST_TOTAL_TICKS: u16 = 16;
/// A Primary press made during a cast is remembered this long (Carl's value).
const CAST_BUFFER_TICKS: u64 = 6;
/// Where the bolt appears relative to Donut's pivot: 27 px ahead, 19 px up
/// (ANIM-DONUT-03 section 3, on the idle base).
pub(crate) const BOLT_SPAWN_FORWARD: f32 = 27.0;
pub(crate) const BOLT_SPAWN_UP: f32 = 19.0;
/// The bolt's hit box is 8 x 6, centred 4 px ahead of its pivot.
const BOLT_BOX_W: f32 = 8.0;
const BOLT_BOX_H: f32 = 6.0;
const BOLT_BOX_AHEAD: f32 = 4.0;

/// FA-Q14: the box swept on a bolt's spawn tick, from `front` (Donut's front
/// edge) to the near edge of the spawn box; `None` when the spawn box already
/// starts at or before it.
fn spawn_sweep_rect(front: f32, bolt: &Bolt) -> Option<Rect> {
    let spawn = bolt.rect();
    let (near, far) = if bolt.dir >= 0 {
        (front, spawn.left)
    } else {
        (spawn.right(), front)
    };
    (far > near).then_some(Rect {
        left: near,
        bottom: spawn.bottom,
        width: far - near,
        height: spawn.height,
    })
}

/// A cast in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cast {
    pub instance: u32,
    /// Ticks since the cast started (0 on its first tick).
    pub age: u16,
}

/// A Magic Missile bolt in flight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bolt {
    pub instance: u32,
    pub x: f32,
    pub y: f32,
    pub dir: i8,
    pub travelled: f32,
}

impl Bolt {
    /// The hit box: 8 x 6 at +4 px ahead of the bolt's pivot.
    pub fn rect(&self) -> Rect {
        let cx = self.x + f32::from(self.dir) * BOLT_BOX_AHEAD;
        Rect {
            left: cx - BOLT_BOX_W * 0.5,
            bottom: self.y - BOLT_BOX_H * 0.5,
            width: BOLT_BOX_W,
            height: BOLT_BOX_H,
        }
    }
}

/// CF02-C2 (Q55, cancel C6): Donut's bail-out, the cat hop. A Jump during her
/// swat recovery or her pounce landing recovery (the existing Q10-09 and Q10-13
/// windows) cancels the move into a hop: the legacy jump cancel becomes a launch
/// of `q55_hop_vx` px/s away from her facing (or toward the held direction) and
/// `q55_hop_vy` px/s up, held to the landing; no attack starts until she lands,
/// then `q55_hop_landing_recovery` ticks of landing recovery. The hop reuses the
/// body drive CF02-H gave Carl (`BodyDrive::launch` plus a held `vx`); a human
/// Donut only (the AI never bails out). Default (idle) state is never mixed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct DonutHop {
    /// The hop's horizontal speed bits, held until the landing (`None` after a
    /// hurt: the drive drops, the no-attack rule stays).
    vx_bits: Option<u32>,
    /// Ticks since the launch (the launch tick itself is still grounded).
    age: u8,
    /// Set by the bail-out, cleared on landing and on restart (the same rule as
    /// Carl's `no_attack_until_landing`).
    no_attack_until_landing: bool,
    /// Landing recovery ticks still to run: planted, no move starts.
    landing_lock: u8,
}

impl DonutHop {
    fn is_idle(&self) -> bool {
        *self == Self::default()
    }
}

/// Everything of Donut's abilities that the combat state owns.
#[derive(Debug, Clone)]
pub struct DonutKit {
    /// CF02-C1: llamas are hero-hit targets (configuration, never hashed and
    /// kept across restarts).
    llama_targets: Option<LlamaTargets>,
    pub tuning: ManaTuning,
    pub moves: DonutMoves,
    pub mana: DonutMana,
    trigger: Option<UnlockTrigger>,
    /// The state the fixture declares (a fixture restart restores it).
    start: StartState,
    /// Donut's own press edges (the scene keeps Carl's in `CombatState::input`).
    frame: InputFrame,
    /// The horizontal speed the pounce holds in flight.
    pounce_vx: Option<f32>,
    cast: Option<Cast>,
    /// A Primary press made during a cast fires when the cast ends, until this
    /// tick.
    cast_buffer_until: Option<u64>,
    next_cast: u32,
    bolts: Vec<Bolt>,
    /// The Donut control state of the previous tick (a swap to the AI clears
    /// the press buffer).
    was_bot: bool,
    /// CF02-C2: the bail-out hop (idle outside `--cf02`).
    hop: DonutHop,
    /// DONUT-PROG-01 DP-C: the blink's windup, recovery and cooldown (idle, and
    /// never mixed, without the capability).
    pub(super) blink: crate::short_blink::Blink,
    /// Presentation caches: never hashed, never read by the simulation.
    hitbox: Option<Rect>,
    dry_tick: Option<u64>,
}

impl DonutKit {
    /// DP-Q25: the blink's t0 forgets every press made before it (a buffered
    /// swat or pounce, a buffered cast), so nothing pressed earlier can start
    /// inside the windup without a press edge.
    pub(super) fn clear_press_buffers(&mut self) {
        self.moves.clear_buffer();
        self.cast_buffer_until = None;
    }

    pub fn new(setup: DonutSetup) -> Self {
        let tuning = ManaTuning::pinned(true).expect("the committed mana tuning is valid");
        let mana = DonutMana::from_start(&tuning, setup.start);
        let trigger = setup
            .guild_zone
            .map(|(min_x, max_x)| UnlockTrigger::new(min_x, max_x, f32::MIN, f32::MAX));
        let mut trigger = trigger;
        if let Some(trigger) = trigger.as_mut() {
            trigger.restart_fixture(setup.start);
        }
        Self {
            llama_targets: None,
            tuning,
            moves: DonutMoves::new(DonutMoveTuning::SPEC),
            mana,
            trigger,
            start: setup.start,
            frame: InputFrame::default(),
            pounce_vx: None,
            cast: None,
            cast_buffer_until: None,
            next_cast: 0,
            bolts: Vec::new(),
            was_bot: true,
            hop: DonutHop::default(),
            blink: crate::short_blink::Blink::default(),
            hitbox: None,
            dry_tick: None,
        }
    }

    /// A restart: a defeat retry and a checkpoint respawn keep the unlock and
    /// refill the pool; a fixture restart restores the declared state.
    pub fn restart(&mut self, kind: RestartKind) {
        self.mana.restart(&self.tuning, kind);
        if let (RestartKind::Fixture(start), Some(trigger)) = (kind, self.trigger.as_mut()) {
            trigger.restart_fixture(start);
        }
        self.moves = DonutMoves::new(*self.moves.tuning());
        self.next_cast = 0;
        self.frame = InputFrame::default();
        self.pounce_vx = None;
        self.cast = None;
        self.cast_buffer_until = None;
        self.bolts.clear();
        self.was_bot = true;
        self.hop = DonutHop::default();
        // DP-Q11: a restart cancels a windup and makes the special ready.
        self.blink = crate::short_blink::Blink::default();
        self.hitbox = None;
        self.dry_tick = None;
    }

    /// Fold into the state hash: **nothing** while Donut never used an ability
    /// (no move, no cast, no bolt, no held button, still locked).
    pub fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        self.moves.hash_into(mix);
        self.mana.hash_into(mix);
        let held = &self.frame.held;
        if held.attack || held.physical {
            mix(0x444f_4e42_5554_0001); // "DONBUT"
            mix(u64::from(held.attack));
            mix(u64::from(held.physical));
        }
        if !self.hop.is_idle() {
            mix(0x444f_4e48_4f50_0001); // "DONHOP"
            mix(self.hop.vx_bits.map_or(0, |bits| u64::from(bits) + 1));
            mix(u64::from(self.hop.age));
            mix(u64::from(self.hop.no_attack_until_landing));
            mix(u64::from(self.hop.landing_lock));
        }
        // DP-C: nothing while the blink is idle.
        self.blink.mix_into(mix);
        if self.cast.is_some() || self.cast_buffer_until.is_some() || !self.bolts.is_empty() {
            mix(0x444f_4e43_4153_0001); // "DONCAS"
            match self.cast {
                Some(cast) => {
                    mix(1 + u64::from(cast.instance));
                    mix(u64::from(cast.age));
                }
                None => mix(0),
            }
            mix(self.cast_buffer_until.map_or(0, |t| t + 1));
            for bolt in &self.bolts {
                mix(u64::from(bolt.instance));
                mix(u64::from(bolt.x.to_bits()));
                mix(u64::from(bolt.y.to_bits()));
                mix(bolt.dir as u64);
                mix(u64::from(bolt.travelled.to_bits()));
            }
        }
    }
}

/// Donut's kit as the COMPANION view reads it (see
/// [`CombatState::donut_companion_state`]).
pub(super) struct DonutCompanionState {
    pub abilities_live: bool,
    pub running: Option<crate::companion::view::ActiveMove>,
    pub mana: crate::companion::view::ManaView,
}

/// What Donut's step decided for the scene's physics this tick.
pub struct DonutTick {
    /// Donut's input after the move locks (walking and jump only).
    pub raw: RawInput,
    pub can_move: bool,
    pub frozen: bool,
    pub drive: BodyDrive,
}

impl CombatState {
    /// Declare Donut's biscuit state and unlock zone (a fixture's `donut`
    /// setup, or the interactive scene's placeholder Guild zone), then restart
    /// the attempt from it.
    #[must_use]
    pub fn with_donut(mut self, setup: DonutSetup) -> Self {
        // The story-order check of `with_story` reads the biscuit: replacing the
        // kit afterwards would bypass it.
        debug_assert!(
            self.story.is_none(),
            "with_donut must come before with_story (the story order reads the biscuit)"
        );
        self.donut_kit = DonutKit::new(setup);
        // Q37: the llama switch is derived from the one CF02 switch
        // (`CombatState::cf02()`): a `cf02_*` fixture or `--cf02` makes the
        // llamas targets; every other fixture, the story route and `--demo` not.
        if self.cf02.is_some() {
            self.enable_llama_targets();
        }
        self
    }

    /// CF02-C1 (Q18, Q37): the llamas become Donut's targets (the one place that
    /// sets the switch; callers derive it from [`CombatState::cf02`]).
    pub(super) fn enable_llama_targets(&mut self) {
        self.donut_kit.llama_targets = LlamaTargets::for_rules(true);
    }

    /// Whether the llamas are targets of Donut's moves (Q18).
    pub fn llama_targets_live(&self) -> Option<LlamaTargets> {
        self.donut_kit.llama_targets
    }

    /// Donut's mana for the HUD: `(mana, mana_max)` once the biscuit is
    /// unlocked, `None` before it. Read-only.
    pub fn donut_mana_view(&self) -> Option<(u8, u8)> {
        let kit = &self.donut_kit;
        kit.mana
            .unlocked()
            .then_some((kit.mana.mana(), kit.tuning.mana_max))
    }

    /// ACT1-A: whether Donut's mana is unlocked (the biscuit): the one state the
    /// guild door (`EnvSolidKind::ManaLock`) and the fixtures read. Read-only.
    pub fn donut_unlocked(&self) -> bool {
        self.donut_kit.mana.unlocked()
    }

    /// The running swat or pounce, for the presentation and the tests.
    pub fn donut_move_view(&self) -> Option<MoveView> {
        self.donut_kit.moves.view()
    }

    /// The cast in progress, if any.
    pub fn donut_cast(&self) -> Option<Cast> {
        self.donut_kit.cast
    }

    /// Tests only (FA-Q14): the `missile_spawn_sweep` knob of this run, so a test
    /// can reproduce the hashes recorded before it existed.
    #[doc(hidden)]
    pub fn set_missile_spawn_sweep_for_test(&mut self, on: bool) {
        self.donut_kit.tuning.missile_spawn_sweep = on;
    }

    /// The Magic Missile bolts in flight.
    pub fn donut_bolts(&self) -> &[Bolt] {
        &self.donut_kit.bolts
    }

    /// The active hit box of Donut's move this tick (`--debug-combat`).
    pub fn donut_hitbox(&self) -> Option<Rect> {
        self.donut_kit.hitbox
    }

    /// The tick of the last dry press (presentation only: the dry cue).
    pub fn donut_dry_tick(&self) -> Option<u64> {
        self.donut_kit.dry_tick
    }

    /// Donut's mana tuning (the pinned file).
    pub fn donut_mana_tuning(&self) -> &ManaTuning {
        &self.donut_kit.tuning
    }

    /// Restart kinds of the attempt reset (see [`DonutKit::restart`]).
    pub(super) fn restart_donut(&mut self, tick: u64, kind: RestartKind) {
        // DP-Q29, DP-Q11: a restart cancels a running windup at no cost. Like
        // the `Restart` event it is logged but not folded into the attempt hash.
        if self.donut_kit.blink.windup().is_some() {
            self.push_event(CombatEvent::BlinkCancelled {
                tick,
                hero: crate::short_blink::BLINK_HERO,
                cause: crate::short_blink::CancelCause::Restart,
            });
        }
        self.donut_kit.restart(kind);
    }

    /// CF02-C2 (tests): the bail-out hop is idle.
    #[doc(hidden)]
    pub fn donut_hop_idle(&self) -> bool {
        self.donut_kit.hop.is_idle()
    }

    /// The start state the fixture declared.
    pub(super) fn donut_start(&self) -> StartState {
        self.donut_kit.start
    }

    /// Donut's abilities are live: the party is, and the knob is on.
    fn donut_abilities_live(scene: &SceneSim) -> bool {
        scene.party_live() && scene.drive().tuning.donut_moves
    }

    /// One tick of Donut's abilities. Runs inside the live-party block of
    /// `step_party`, after Carl's strike and before the physics. `ungated` is
    /// Donut's raw input of the slot routing (idle for the AI); `can_act` is
    /// the legacy gate (not hurt, not defeated, not frozen by a blow).
    pub(super) fn step_donut(
        &mut self,
        scene: &SceneSim,
        ungated: RawInput,
        can_act: bool,
        tick: u64,
    ) -> DonutTick {
        let gated_legacy = if can_act {
            RawInput {
                move_x: ungated.move_x,
                jump: ungated.jump,
                ..RawInput::NONE
            }
        } else {
            RawInput::default()
        };
        let mut result = DonutTick {
            raw: gated_legacy,
            can_move: can_act,
            frozen: false,
            drive: BodyDrive::default(),
        };
        if !Self::donut_abilities_live(scene) {
            return result;
        }
        let drive = *scene.drive();
        let bot = drive.is_bot(HeroId::Donut);
        // COMPANION-AI-01 (CA-24): the companion director drives her through
        // the same injected press; every move it starts is AI-started (CA-20).
        let companion_driven = drive.companion_set(HeroId::Donut).is_some();

        // Mana: the regen runs on every tick, whoever controls Donut, and the
        // Guild trigger is evaluated in the fixed tick.
        let defeated = self.hero_defeated;
        let (pivot_x, foot_y) = {
            let body = scene.world.body(HeroId::Donut);
            (body.x, body.y - HERO_HALF_HEIGHT)
        };
        let mut mana_events = Vec::new();
        {
            let kit = &mut self.donut_kit;
            mana_events.extend(kit.mana.step(&kit.tuning, tick));
            if let Some(trigger) = kit.trigger.as_mut() {
                mana_events.extend(trigger.step(
                    &mut kit.mana,
                    &kit.tuning,
                    tick,
                    (pivot_x, foot_y),
                    defeated,
                ));
            }
        }
        for event in mana_events {
            self.log(CombatEvent::Mana(event));
        }

        // Presses: Donut's own edges. A swap to the AI forgets a buffered press.
        self.donut_kit.frame.advance(ungated);
        let frame = self.donut_kit.frame;
        if bot && !self.donut_kit.was_bot {
            self.donut_kit.moves.clear_buffer();
            self.donut_kit.cast_buffer_until = None;
        }
        self.donut_kit.was_bot = bot;

        let (facing, grounded) = {
            let body = scene.world.body(HeroId::Donut);
            (body.facing, body.grounded)
        };
        let hurt = self.donut.hurt_ticks > 0 || self.hero_defeated;
        // EXT-3 `sup_spark`: a free spark lets the first missile of the room route to a
        // cast even on an empty pool (the biscuit is still required).
        let can_cast = self.donut_kit.mana.can_start_cast(&self.donut_kit.tuning)
            || (self.donut_kit.mana.unlocked() && self.supply_spark_ready());
        let route = route_primary(
            true,
            self.donut_kit.mana.unlocked(),
            can_cast,
            self.donut_kit.tuning.empty_press == EmptyPress::Swat,
        );
        let targets = self.donut_targets();
        let wall_blocked = self.donut_wall_ahead(scene, facing);
        // CF02-C2 (Q55): the bail-out hop's landing detection and recovery. While
        // the hop is in flight or recovering, no move starts and no jump is read.
        let hop_rules = self.cf02.filter(|t| t.on(t.q55_bailout_enabled));
        let mut hop_blocks = false;
        let mut hop_planted = false;
        if let Some(t) = hop_rules {
            let hop = &mut self.donut_kit.hop;
            if hurt {
                // A hit drops the hop's drive, not "no attack until landing".
                hop.vx_bits = None;
            }
            if hop.no_attack_until_landing {
                hop.age = hop.age.saturating_add(1);
                if grounded && hop.age >= 2 {
                    hop.vx_bits = None;
                    hop.age = 0;
                    hop.no_attack_until_landing = false;
                    hop.landing_lock = t.q55_hop_landing_recovery;
                }
            }
            if hop.no_attack_until_landing {
                hop_blocks = true;
            } else if hop.landing_lock > 0 {
                hop.landing_lock -= 1;
                hop_blocks = true;
                hop_planted = true;
            }
        }
        // DONUT-PROG-01 DP-C: Donut's blink (nothing without the capability).
        let busy =
            self.donut_kit.moves.view().is_some() || self.donut_kit.cast.is_some() || hop_blocks;
        let blink = self.step_blink(
            scene,
            &frame,
            can_act,
            hurt,
            busy,
            !bot || companion_driven,
            tick,
        );
        let input = StepInput {
            tick,
            primary_pressed: frame.attack_pressed && !blink.mask_presses,
            primary_route: route,
            physical_pressed: frame.physical_pressed && !blink.mask_presses,
            jump_pressed: frame.jump_pressed,
            move_pressed: frame.held.move_x != 0.0,
            grounded,
            pivot_x,
            pivot_y: foot_y,
            facing,
            wall_blocked,
            hurt,
            may_start: (!bot || companion_driven) && can_act && !hop_blocks,
            targets: &targets,
        };

        // The cast clock first: a cast ends on tick 16, so a press on that tick
        // re-fires.
        self.step_cast_clock(hurt);
        let out = self.donut_kit.moves.step(&input);
        self.donut_kit.hitbox = out.hitbox;
        // HRD-C: her swat and pounce on a pile's support post.
        if out.hitbox.is_some() {
            let instance = self.donut_kit.moves.view().map(|v| v.instance);
            self.env_donut_melee(scene, out.hitbox, instance, tick);
        }

        // CF02-C2 (C6): the legacy jump cancel of the swat or pounce recovery
        // becomes the cat hop (a human Donut only).
        let mut hop_launch = None;
        if let Some(t) = hop_rules
            && !bot
            && !hop_blocks
            && out.events.iter().any(|event| {
                matches!(
                    event,
                    MoveEvent::Cancelled {
                        cause: CancelCause::Jump,
                        ..
                    }
                )
            })
        {
            let held = ungated.move_x;
            let threshold = f32::from(t.q54_bailout_direction_threshold_milli) / 1000.0;
            let dir = if held.abs() >= threshold {
                held.signum()
            } else {
                -f32::from(facing)
            };
            let vx = dir * f32::from(t.q55_hop_vx);
            let hop = &mut self.donut_kit.hop;
            hop.vx_bits = Some(vx.to_bits());
            hop.age = 0;
            hop.no_attack_until_landing = true;
            hop.landing_lock = 0;
            hop_launch = Some((vx, f32::from(t.q55_hop_vy)));
            hop_blocks = true;
        }
        let mut started_move = false;
        let instance_now = self.donut_kit.moves.view().map(|v| v.instance);
        for event in &out.events {
            match *event {
                MoveEvent::Started { mv, instance } => {
                    started_move = true;
                    if companion_driven {
                        self.companion.note_move_start(
                            HeroId::Donut,
                            MarkKind::DonutMove,
                            instance,
                        );
                    }
                    self.log(CombatEvent::MoveStarted {
                        tick,
                        move_id: match mv {
                            MoveKind::Swat => MoveId::Swat,
                            MoveKind::Pounce => MoveId::Pounce,
                        },
                        instance,
                    });
                }
                // The launch speed is held in flight (below); the other moves
                // of the state machine need nothing from the scene.
                MoveEvent::Launched { .. }
                | MoveEvent::Touchdown { .. }
                | MoveEvent::Lapsed { .. }
                | MoveEvent::Cancelled { .. }
                | MoveEvent::Ended { .. } => {}
                MoveEvent::TellInterrupted { target, effect }
                | MoveEvent::Staggered { target, effect } => {
                    self.donut_swat_hit(target, effect, facing, instance_now.unwrap_or(0), tick);
                }
                MoveEvent::Glance {
                    target,
                    reason,
                    poise,
                } => {
                    self.log(CombatEvent::DonutGlance {
                        tick,
                        instance: instance_now.unwrap_or(0),
                        target,
                        reason,
                    });
                    if poise > 0 && target == BOSS_ENEMY_ID {
                        self.donut_boss_hit(
                            &DONUT_SWAT,
                            0,
                            u16::from(poise),
                            0,
                            tick,
                            Glance::default(),
                        );
                    }
                    self.slot_swat_glance(target, poise, instance_now.unwrap_or(0), tick);
                }
                MoveEvent::PounceHit { target, effect } => {
                    self.donut_pounce_hit(target, effect, facing, instance_now.unwrap_or(0), tick);
                }
                MoveEvent::DryPress => {
                    self.donut_dry(tick);
                }
            }
        }
        if started_move {
            // A new swat or pounce cancels a cast that has not released: it
            // costs nothing.
            self.cancel_unfired_cast();
        }
        if !hop_blocks && (out.cast_requested || self.cast_buffer_fires(tick)) {
            let before = self.donut_kit.next_cast;
            self.request_cast(tick);
            if companion_driven && self.donut_kit.next_cast != before {
                self.companion.note_move_start(
                    HeroId::Donut,
                    MarkKind::DonutCast,
                    self.donut_kit.next_cast,
                );
            }
        }
        if let Some((vx, _)) = out.launch {
            self.donut_kit.pounce_vx = Some(vx);
        }
        if let Some(vx) = out.set_vx {
            self.donut_kit.pounce_vx = Some(vx);
        }
        // The pounce holds its speed from the launch to the touchdown only.
        if !self
            .donut_kit
            .moves
            .view()
            .is_some_and(|v| v.mv == MoveKind::Pounce && v.launched && v.touchdown.is_none())
        {
            self.donut_kit.pounce_vx = None;
        }
        self.step_cast_release(scene, facing, pivot_x, foot_y, tick);
        self.step_bolts(scene, tick);

        // The locks of the running move on top of the legacy gate.
        let mut raw = gated_legacy;
        if out.input_locked {
            raw.move_x = 0.0;
        }
        if out.jump_blocked {
            raw.jump = false;
        }
        // CF02-C2: the hop owns the body from the launch to the landing, and
        // plants her for the landing recovery.
        let hop_vx = self.donut_kit.hop.vx_bits.map(f32::from_bits);
        if hop_blocks {
            raw.jump = false;
        }
        if hop_planted || hop_vx.is_some() {
            raw.move_x = 0.0;
        }
        // DP-Q25: the blink's windup and arrival ignore horizontal input.
        if blink.windup {
            raw.move_x = 0.0;
            raw.jump = false;
        }
        result.raw = raw;
        result.can_move = can_act && !out.input_locked && !hop_planted;
        result.frozen = out.frozen;
        result.drive = BodyDrive {
            launch: out.launch.or(hop_launch),
            vx: if blink.windup {
                Some(0.0)
            } else {
                self.donut_kit.pounce_vx.or(hop_vx)
            },
            vx_cap: out.vx_cap,
            facing_locked: out.facing_locked || hop_vx.is_some(),
            warp_x: blink.warp,
            clear_jump_buffer: blink.clear_buffer,
            ..BodyDrive::default()
        };
        result
    }

    /// What the COMPANION view builder reads of Donut's kit (01A-wire):
    /// whether her abilities run at all, her running swat, pounce or cast, and
    /// her pool as the AI may use it. Read-only.
    pub(super) fn donut_companion_state(&self, scene: &SceneSim) -> DonutCompanionState {
        use crate::companion::view::{ActiveMove, ManaView, MovePhase as ViewPhase};
        use crate::donut_moves::{MovePhase, POUNCE_TOTAL_NOMINAL, SWAT_TOTAL};
        let kit = &self.donut_kit;
        let running = if let Some(view) = kit.moves.view() {
            let (id, total) = match view.mv {
                MoveKind::Swat => (MoveId::Swat, SWAT_TOTAL),
                MoveKind::Pounce => (MoveId::Pounce, POUNCE_TOTAL_NOMINAL),
            };
            Some(ActiveMove {
                id,
                phase: match view.phase {
                    MovePhase::Startup | MovePhase::Crouch => ViewPhase::Startup,
                    MovePhase::Active | MovePhase::Flight => ViewPhase::Active,
                    MovePhase::Recovery | MovePhase::Pin => ViewPhase::Recovery,
                },
                ticks_left: total.saturating_sub(view.tick),
                ai_started: self.companion.marked(MarkKind::DonutMove, view.instance),
            })
        } else {
            kit.cast.map(|cast| ActiveMove {
                id: MoveId::MagicMissile,
                phase: match cast.age.cmp(&CAST_RELEASE_TICK) {
                    core::cmp::Ordering::Less => ViewPhase::Startup,
                    core::cmp::Ordering::Equal => ViewPhase::Active,
                    core::cmp::Ordering::Greater => ViewPhase::Recovery,
                },
                ticks_left: CAST_TOTAL_TICKS.saturating_sub(cast.age),
                ai_started: self.companion.marked(MarkKind::DonutCast, cast.instance),
            })
        };
        DonutCompanionState {
            abilities_live: Self::donut_abilities_live(scene),
            running,
            mana: ManaView {
                mana: kit.mana.mana(),
                max: kit.tuning.mana_max,
                unlocked: kit.mana.unlocked(),
                ai_can_cast: kit.mana.ai_can_cast(&kit.tuning),
                projectile_speed_px_per_tick: kit.tuning.projectile_speed_px_per_tick,
                bolt_lead_px: (BOLT_SPAWN_FORWARD + BOLT_BOX_AHEAD + BOLT_BOX_W / 2.0) as u8,
            },
        }
    }

    /// Fill the party context's Donut slot from the tick of [`Self::step_donut`].
    pub(super) fn apply_donut_tick(ctx: &mut PartyStepCtx<'_>, tick: &DonutTick) {
        ctx.can_move[1] = tick.can_move;
        ctx.frozen[1] |= tick.frozen;
        ctx.drives[1] = tick.drive;
    }

    /// The targets of Donut's moves: every goblin, then (Q18, `cf02_rules`
    /// only) every llama with id `goblins + index`, then the boss while it has
    /// a hurtbox. Indices ascend (the lowest-first rule). Without Q18 llamas
    /// are no target.
    fn donut_targets(&self) -> Vec<TargetView> {
        let mut targets: Vec<TargetView> = self
            .enemies
            .iter()
            .enumerate()
            .map(|(index, goblin)| TargetView {
                index: index as u32,
                kind: TargetKind::Goblin,
                body: goblin.body(),
                state: goblin.target_state(),
                guarded: goblin.guard.is_some(),
            })
            .collect();
        if self.donut_kit.llama_targets.is_some() {
            let first = self.enemies.len() as u32;
            targets.extend(
                self.llamas
                    .iter()
                    .enumerate()
                    .map(|(index, llama)| TargetView {
                        index: first + index as u32,
                        kind: TargetKind::Llama,
                        body: llama.body(),
                        state: llama.target_state(),
                        guarded: llama.guard.is_some(),
                    }),
            );
        }
        if let Some(boss) = self.boss.as_ref()
            && let Some(body) = boss.hurtbox()
        {
            let neutral = matches!(
                boss.mode,
                crate::boss::BossMode::Neutral | crate::boss::BossMode::Turn
            );
            targets.push(TargetView {
                index: BOSS_ENEMY_ID,
                kind: TargetKind::Boss,
                body,
                state: if neutral {
                    TargetState::Neutral
                } else {
                    TargetState::Recovery
                },
                guarded: false,
            });
        }
        // ENEMY-SLOT: the slot enemies are boss-class targets.
        self.slot_donut_targets(&mut targets);
        targets
    }

    /// A wall, or the layout edge, in the way of the pounce's next step.
    fn donut_wall_ahead(&self, scene: &SceneSim, facing: i8) -> bool {
        let body = scene.world.body(HeroId::Donut);
        let step =
            f32::from(facing) * self.donut_kit.moves.tuning().pounce_launch_vx * TICK_SECONDS;
        let next = body.x + step;
        if next < HERO_HALF_WIDTH || next > self.x_max - HERO_HALF_WIDTH {
            return true;
        }
        solid_at(
            &scene.world.solids,
            Rect {
                left: next - HERO_HALF_WIDTH,
                bottom: body.y - HERO_HALF_HEIGHT,
                width: HERO_HALF_WIDTH * 2.0,
                height: HERO_HALF_HEIGHT * 2.0,
            },
        )
    }

    // ------------------------------------------------------------ hits --

    /// A swat that staggered (or interrupted) a goblin: the same `take_hit` as
    /// Carl's jab with damage 0, the hit-stop split (Donut freezes, the goblin
    /// does not), and the light guard.
    fn donut_swat_hit(
        &mut self,
        target: u32,
        effect: crate::donut_moves::TargetEffect,
        facing: i8,
        instance: u32,
        tick: u64,
    ) {
        if let Some(index) = self.llama_target(target) {
            self.donut_swat_hits_llama(index, effect, facing, instance, tick);
            return;
        }
        let Some(goblin) = self.enemies.get_mut(target as usize) else {
            return;
        };
        let was_attacking = goblin.token_held();
        let (_, split) = goblin.take_hit_split(&DONUT_SWAT, facing, |_| effect.hit_stop);
        let health_left = goblin.health;
        goblin.hit_by = Some(DONUT_HERO);
        if effect.sets_guard {
            goblin.guard = Some(LightGuard::new());
        }
        let interrupted = was_attacking && goblin.mode != GoblinMode::Attack;
        self.log(CombatEvent::Hit {
            tick,
            move_id: MoveId::Swat,
            instance,
            target,
            damage: DONUT_SWAT.damage,
            health_left,
            hit_stop: split.attacker,
        });
        if interrupted {
            self.log(CombatEvent::GoblinInterrupted {
                tick,
                goblin: target,
            });
        }
        self.flash_hit(target as usize, tick);
    }

    /// The pounce on a goblin (`take_hit` like Carl's jab, the legacy hit-stop,
    /// a kill credited to Donut) or on the boss (its hero-hit rule, Q10-A03).
    fn donut_pounce_hit(
        &mut self,
        target: u32,
        effect: crate::donut_moves::TargetEffect,
        facing: i8,
        instance: u32,
        tick: u64,
    ) {
        if self.slot_pounce_hit(target, effect, facing, instance, tick) {
            return;
        }
        if target == BOSS_ENEMY_ID {
            // Super armour: damage and Donut's hit-stop, never an interrupt and
            // never the 14-tick stagger (the boss ignores `stagger_ticks`).
            let glance = self.companion.glance_for(MarkKind::DonutMove, instance);
            self.donut_boss_hit(
                &DONUT_POUNCE,
                u16::from(effect.damage),
                u16::from(effect.damage),
                effect.hit_stop.attacker,
                tick,
                glance,
            );
            return;
        }
        if let Some(index) = self.llama_target(target) {
            self.donut_pounce_hits_llama(index, facing, instance, tick);
            return;
        }
        // CA-20 / CF02-Q38: an AI-started pounce re-checks lethality on its hit
        // tick, on the HP the goblin has now (a human may have lowered it
        // mid-move); a lethal one lands as a glance (damage 0, same reaction).
        if self.enemies.get(target as usize).is_none() {
            return;
        }
        let glance = self
            .companion
            .glance_for(MarkKind::DonutMove, instance)
            .with_claim(self.companion.leader_claims(
                HeroId::Donut,
                StableEntityId::goblin(target),
                self.carl_hit_age(target as usize, tick),
            ));
        let Some(goblin) = self.enemies.get_mut(target as usize) else {
            return;
        };
        let landed = glance.apply(&DONUT_POUNCE, goblin.health);
        self.companion.note_glance(
            tick,
            HeroId::Donut,
            target,
            &glance,
            u16::from(DONUT_POUNCE.damage),
            u16::from(landed.damage),
            u16::from(goblin.health),
            false,
        );
        let was_attacking = goblin.token_held();
        let hold_used_before = goblin.hold_used;
        let (outcome, split) = goblin.take_hit_split(&landed, facing, HitStopSplit::legacy);
        let health_left = goblin.health;
        goblin.hit_by = Some(DONUT_HERO);
        // REW-02 RM-DONUT-01: a buffed pounce that started the Q38 hold adds
        // its capped extra hold ticks.
        Self::reward_pounce_landed(&mut self.rewards, goblin, hold_used_before, tick);
        let interrupted = was_attacking && goblin.mode != GoblinMode::Attack;
        let defeated = matches!(outcome, crate::combat::HitOutcome::Defeated);
        // A lethal pounce adds the lethal hit-stop the goblin also took.
        self.donut_kit.moves.extend_hit_stop(split.attacker);
        self.log(CombatEvent::Hit {
            tick,
            move_id: MoveId::Pounce,
            instance,
            target,
            damage: landed.damage,
            health_left,
            hit_stop: split.attacker,
        });
        if defeated {
            self.log_donut_defeat(target, &DONUT_POUNCE, tick);
        }
        if interrupted {
            self.log(CombatEvent::GoblinInterrupted {
                tick,
                goblin: target,
            });
        }
        self.flash_hit(target as usize, tick);
    }

    // ------------------------------------------------------ llamas (Q18) --

    /// The llama index of a move target id (`goblins + index`), while the
    /// llamas are targets at all.
    fn llama_target(&self, target: u32) -> Option<usize> {
        if self.donut_kit.llama_targets.is_none() || target == BOSS_ENEMY_ID {
            return None;
        }
        let index = (target as usize).checked_sub(self.enemies.len())?;
        (index < self.llamas.len()).then_some(index)
    }

    fn llama_knobs(&self) -> LlamaTargets {
        self.donut_kit
            .llama_targets
            .expect("llama_target only returns an index while the llamas are targets")
    }

    /// A swat that interrupted a llama's tell (Q18): 0 damage, the llama's own
    /// 18-tick stagger and 30-tick cooldown, the Q10 light guard, Donut alone
    /// frozen. The only swat outcome a llama gets besides a glance.
    fn donut_swat_hits_llama(
        &mut self,
        index: usize,
        effect: crate::donut_moves::TargetEffect,
        facing: i8,
        instance: u32,
        tick: u64,
    ) {
        let spec = MoveSpec {
            damage: self.llama_knobs().swat_damage,
            ..DONUT_SWAT
        };
        let glance = self.companion.glance_for(MarkKind::DonutMove, instance);
        let id = (self.enemies.len() + index) as u32;
        let llama = &mut self.llamas[index];
        let landed = glance.apply(&spec, llama.health);
        self.companion.note_glance(
            tick,
            HeroId::Donut,
            id,
            &glance,
            u16::from(spec.damage),
            u16::from(landed.damage),
            u16::from(llama.health),
            false,
        );
        let was_telling = llama.telling();
        let (outcome, split) = llama.take_hit_split(&landed, facing, |_| effect.hit_stop);
        let health_left = llama.health;
        llama.hit_by = Some(DONUT_HERO);
        let defeated = matches!(outcome, crate::combat::HitOutcome::Defeated);
        if effect.sets_guard && !defeated {
            llama.guard = Some(LightGuard::new());
        }
        let interrupted = was_telling && llama.mode != LlamaMode::Attack;
        self.log(CombatEvent::Hit {
            tick,
            move_id: MoveId::Swat,
            instance,
            target: id,
            damage: landed.damage,
            health_left,
            hit_stop: split.attacker,
        });
        if defeated {
            self.log_donut_defeat(id, &spec, tick);
        }
        if interrupted {
            self.log(CombatEvent::LlamaInterrupted {
                tick,
                llama: index as u32,
            });
        }
        self.flash_hit(id as usize, tick);
    }

    /// The pounce on a llama (Q18): the pounce's own damage (1), one target,
    /// the legacy hit-stop; a kill is credited to Donut and is a plain `down`
    /// (a routine force, never the slam: only Carl's lethal kick slams).
    fn donut_pounce_hits_llama(&mut self, index: usize, facing: i8, instance: u32, tick: u64) {
        let spec = MoveSpec {
            damage: self.llama_knobs().pounce_damage,
            ..DONUT_POUNCE
        };
        let glance = self
            .companion
            .glance_for(MarkKind::DonutMove, instance)
            .with_claim(self.companion.leader_claims(
                HeroId::Donut,
                llama_id(index),
                self.carl_hit_age(self.enemies.len() + index, tick),
            ));
        let id = (self.enemies.len() + index) as u32;
        let llama = &mut self.llamas[index];
        let landed = glance.apply(&spec, llama.health);
        self.companion.note_glance(
            tick,
            HeroId::Donut,
            id,
            &glance,
            u16::from(spec.damage),
            u16::from(landed.damage),
            u16::from(llama.health),
            false,
        );
        let was_telling = llama.telling();
        let (outcome, split) = llama.take_hit_split(&landed, facing, HitStopSplit::legacy);
        let health_left = llama.health;
        llama.hit_by = Some(DONUT_HERO);
        let interrupted = was_telling && llama.mode != LlamaMode::Attack;
        let defeated = matches!(outcome, crate::combat::HitOutcome::Defeated);
        self.donut_kit.moves.extend_hit_stop(split.attacker);
        self.log(CombatEvent::Hit {
            tick,
            move_id: MoveId::Pounce,
            instance,
            target: id,
            damage: landed.damage,
            health_left,
            hit_stop: split.attacker,
        });
        if defeated {
            self.log_donut_defeat(id, &spec, tick);
        }
        if interrupted {
            self.log(CombatEvent::LlamaInterrupted {
                tick,
                llama: index as u32,
            });
        }
        self.flash_hit(id as usize, tick);
    }

    /// A Magic Missile bolt that ends on a llama (Q18): 1 damage, only the
    /// llama freezes, the bolt is consumed by the caller.
    fn missile_hits_llama(&mut self, index: usize, bolt: Bolt, tick: u64) {
        let spec = MoveSpec {
            damage: self.llama_knobs().missile_damage,
            ..MAGIC_MISSILE
        };
        let glance = self
            .companion
            .glance_for(MarkKind::DonutCast, bolt.instance)
            .with_claim(self.companion.leader_claims(
                HeroId::Donut,
                llama_id(index),
                self.carl_hit_age(self.enemies.len() + index, tick),
            ));
        let id = (self.enemies.len() + index) as u32;
        let llama = &mut self.llamas[index];
        let landed = glance.apply(&spec, llama.health);
        self.companion.note_glance(
            tick,
            HeroId::Donut,
            id,
            &glance,
            u16::from(spec.damage),
            u16::from(landed.damage),
            u16::from(llama.health),
            false,
        );
        let was_telling = llama.telling();
        let (outcome, split) = llama.take_hit_split(&landed, bolt.dir, |stop| HitStopSplit {
            attacker: 0,
            target: stop + 1,
        });
        let health_left = llama.health;
        llama.hit_by = Some(DONUT_HERO);
        let interrupted = was_telling && llama.mode != LlamaMode::Attack;
        let defeated = matches!(outcome, crate::combat::HitOutcome::Defeated);
        self.log(CombatEvent::Hit {
            tick,
            move_id: MoveId::MagicMissile,
            instance: bolt.instance,
            target: id,
            damage: landed.damage,
            health_left,
            hit_stop: split.target.saturating_sub(1),
        });
        if defeated {
            self.log_donut_defeat(id, &spec, tick);
        }
        if interrupted {
            self.log(CombatEvent::LlamaInterrupted {
                tick,
                llama: index as u32,
            });
        }
        self.flash_hit(id as usize, tick);
    }

    /// A Donut hit on the boss: the boss' `apply_hit` (the rule every hero hit
    /// follows), then the defeat event if it fell.
    fn donut_boss_hit(
        &mut self,
        spec: &MoveSpec,
        damage: u16,
        poise: u16,
        hit_stop: u8,
        tick: u64,
        glance: Glance,
    ) {
        let Some(mut boss) = self.boss.take() else {
            return;
        };
        // CA-20: the kill policy reads the boss' HP on the hit tick (clamped,
        // so a boss with more than 255 HP never glances).
        let spec_damage = damage;
        let damage = glance.boss_lands(damage, boss.hp);
        self.companion.note_glance(
            tick,
            HeroId::Donut,
            BOSS_ENEMY_ID,
            &glance,
            spec_damage,
            damage,
            boss.hp,
            true,
        );
        let mut events = Vec::new();
        if let Some(result) = boss.apply_hit(
            BossHit {
                damage,
                poise,
                player: DONUT_HERO,
                hit_stop,
            },
            &mut events,
            tick,
        ) && result.defeated
        {
            events.push(CombatEvent::enemy_defeated(
                tick,
                BOSS_ENEMY_ID,
                DefeatCause::Melee,
                Some(DONUT_HERO),
                Some(spec),
            ));
        }
        for event in events {
            self.log(event);
        }
        self.boss = Some(boss);
    }

    fn log_donut_defeat(&mut self, target: u32, spec: &MoveSpec, tick: u64) {
        self.log(CombatEvent::enemy_defeated(
            tick,
            target,
            DefeatCause::Melee,
            Some(DONUT_HERO),
            Some(spec),
        ));
    }

    fn flash_hit(&mut self, target: usize, tick: u64) {
        if let Some(slot) = self.flash_tick.get_mut(target) {
            *slot = Some(tick);
        }
    }

    // ------------------------------------------------------------ mana --

    fn donut_dry(&mut self, tick: u64) {
        if let Some(event) = self.donut_kit.mana.reject_dry(tick) {
            self.donut_kit.dry_tick = Some(tick);
            self.log(CombatEvent::Mana(event));
        }
    }

    // ------------------------------------------------------- the cast --

    /// Advance the cast clock one tick: it ends on cast tick 16, and a hurt
    /// cancels it (an unreleased cast costs nothing).
    fn step_cast_clock(&mut self, hurt: bool) {
        let kit = &mut self.donut_kit;
        if let Some(cast) = kit.cast.as_mut() {
            cast.age += 1;
            if hurt || cast.age >= CAST_TOTAL_TICKS {
                kit.cast = None;
            }
        }
        if hurt {
            kit.cast_buffer_until = None;
        }
    }

    fn cancel_unfired_cast(&mut self) {
        if let Some(cast) = self.donut_kit.cast
            && cast.age < CAST_RELEASE_TICK
        {
            self.donut_kit.cast = None;
        }
    }

    /// A buffered Primary press fires when the cast that held it ended.
    fn cast_buffer_fires(&mut self, tick: u64) -> bool {
        let kit = &mut self.donut_kit;
        match kit.cast_buffer_until {
            Some(until) if kit.cast.is_none() => {
                kit.cast_buffer_until = None;
                tick <= until
            }
            Some(until) if tick > until => {
                kit.cast_buffer_until = None;
                false
            }
            _ => false,
        }
    }

    /// A Primary press routed to the cast (fresh or released from a buffer): it
    /// starts a cast, or is remembered while one runs. The mana check runs on
    /// the tick a cast **starts**, also for a buffered press.
    fn request_cast(&mut self, tick: u64) {
        if self.donut_kit.cast.is_some() {
            self.donut_kit.cast_buffer_until = Some(tick + CAST_BUFFER_TICKS);
            return;
        }
        // EXT-3 `sup_spark`: a sponsor's free spark lets the first missile of the room
        // start even on an empty pool (the biscuit is still required).
        let free = self.donut_kit.mana.unlocked() && self.supply_spark_ready();
        if !free && !self.donut_kit.mana.can_start_cast(&self.donut_kit.tuning) {
            self.donut_dry(tick);
            return;
        }
        self.donut_kit.next_cast += 1;
        let instance = self.donut_kit.next_cast;
        self.donut_kit.cast = Some(Cast { instance, age: 0 });
        self.log(CombatEvent::MoveStarted {
            tick,
            move_id: MoveId::MagicMissile,
            instance,
        });
    }

    /// The release (cast tick 4): the charge is spent and the bolt appears.
    fn step_cast_release(
        &mut self,
        scene: &SceneSim,
        facing: i8,
        pivot_x: f32,
        foot_y: f32,
        tick: u64,
    ) {
        let Some(cast) = self.donut_kit.cast else {
            return;
        };
        if cast.age != CAST_RELEASE_TICK {
            return;
        }
        let tuning = self.donut_kit.tuning.clone();
        // EXT-3 `sup_spark`: the first missile of the room costs 0 mana: no spend,
        // no event, the regen timer untouched. Only with the biscuit.
        if self.donut_kit.mana.unlocked() && self.supply_spark_cast() {
            // free: nothing is spent
        } else {
            let Some(event) = self.donut_kit.mana.release(&tuning, tick) else {
                return;
            };
            self.log(CombatEvent::Mana(event));
        }
        let bolt = Bolt {
            instance: cast.instance,
            x: pivot_x + f32::from(facing) * BOLT_SPAWN_FORWARD,
            y: foot_y + BOLT_SPAWN_UP,
            dir: facing,
            travelled: 0.0,
        };
        self.donut_kit.bolts.push(bolt);
        let index = self.donut_kit.bolts.len() - 1;
        // FA-Q14: the segment between Donut's front edge and the spawn box is
        // swept first, so a body closer than the spawn offset is hit.
        if self.donut_kit.tuning.missile_spawn_sweep {
            let front = pivot_x + f32::from(facing) * HERO_HALF_WIDTH;
            if let Some(sweep) = spawn_sweep_rect(front, &bolt)
                && self.test_bolt_rect(index, sweep, scene, tick, true)
            {
                return;
            }
        }
        // The new bolt is tested on its spawn tick (before it moves).
        self.test_bolt(index, scene, tick);
    }

    /// Move every older bolt and test it; a bolt that hit, ran into a wall or
    /// reached its range is gone.
    fn step_bolts(&mut self, scene: &SceneSim, tick: u64) {
        let speed = f32::from(self.donut_kit.tuning.projectile_speed_px_per_tick);
        let range = f32::from(self.donut_kit.tuning.projectile_range_px);
        let spawned_now = self
            .donut_kit
            .cast
            .filter(|c| c.age == CAST_RELEASE_TICK)
            .map(|c| c.instance);
        let mut index = 0;
        while index < self.donut_kit.bolts.len() {
            let bolt = &mut self.donut_kit.bolts[index];
            if Some(bolt.instance) == spawned_now {
                // Spawned this tick and already tested.
                index += 1;
                continue;
            }
            bolt.x += f32::from(bolt.dir) * speed;
            bolt.travelled += speed;
            let gone = bolt.travelled >= range;
            if gone {
                self.donut_kit.bolts.remove(index);
                continue;
            }
            if self.test_bolt(index, scene, tick) {
                continue;
            }
            index += 1;
        }
    }

    /// Test bolt `index` against the walls, the goblins and the boss. Returns
    /// true when the bolt was consumed (and removed).
    fn test_bolt(&mut self, index: usize, scene: &SceneSim, tick: u64) -> bool {
        let rect = self.donut_kit.bolts[index].rect();
        self.test_bolt_rect(index, rect, scene, tick, false)
    }

    /// [`Self::test_bolt`] against `rect` (the bolt's own box, or the FA-Q14
    /// spawn sweep, `sweep: true`, which tests bodies, the boss and slot
    /// enemies and the walls but not props or stickers: those keep their spawn
    /// box test).
    fn test_bolt_rect(
        &mut self,
        index: usize,
        rect: Rect,
        scene: &SceneSim,
        tick: u64,
        sweep: bool,
    ) -> bool {
        let bolt = self.donut_kit.bolts[index];
        if solid_at(&scene.world.solids, rect) {
            self.donut_kit.bolts.remove(index);
            return true;
        }
        // The first living goblin it overlaps, lowest index first.
        let goblin_hit = self
            .enemies
            .iter()
            .position(|g| g.alive() && g.body().overlaps(rect));
        // Q18: the llamas come after the goblins (ids ascend), and the bolt
        // ends on the first living one it overlaps instead of passing through.
        let llama_hit = self
            .donut_kit
            .llama_targets
            .and_then(|_| {
                self.llamas
                    .iter()
                    .position(|l| l.alive() && l.body().overlaps(rect))
            })
            .filter(|_| goblin_hit.is_none());
        let boss_hit = self
            .boss
            .as_ref()
            .and_then(|b| b.hurtbox())
            .is_some_and(|b| b.overlaps(rect));
        if let Some(target) = goblin_hit {
            self.missile_hits_goblin(target, bolt, tick);
            self.donut_kit.bolts.remove(index);
            return true;
        }
        if let Some(llama) = llama_hit {
            self.missile_hits_llama(llama, bolt, tick);
            self.donut_kit.bolts.remove(index);
            return true;
        }
        if boss_hit {
            let glance = self
                .companion
                .glance_for(MarkKind::DonutCast, bolt.instance);
            self.donut_boss_hit(
                &MAGIC_MISSILE,
                u16::from(MAGIC_MISSILE.damage),
                u16::from(MAGIC_MISSILE.damage),
                MAGIC_MISSILE.reaction.hit_stop,
                tick,
                glance,
            );
            self.donut_kit.bolts.remove(index);
            return true;
        }
        // BOSC-1: the drop gate's latch arms answer to a bolt (Donut's, player 1); the bolt ends on
        // the arm that starts a cycle (a spent or disarmed arm lets it fly on).
        let mut latch_events = Vec::new();
        let latch_hit = self.boss.as_mut().is_some_and(|boss| {
            boss.strike_latch_bolt(
                rect,
                crate::donut_moves::DONUT_HERO,
                &mut latch_events,
                tick,
            )
        });
        for event in latch_events {
            self.log(event);
        }
        if latch_hit {
            self.donut_kit.bolts.remove(index);
            return true;
        }
        // ENEMY-SLOT: a slot enemy's hurtbox ends the bolt after the boss.
        if self.slot_missile_hit(&bolt, rect, tick) {
            self.donut_kit.bolts.remove(index);
            return true;
        }
        // BOIL-C wire (DV-5): a live prop target ends the bolt after the slot.
        if !sweep && self.env_missile_hit(&bolt, scene, tick) {
            self.donut_kit.bolts.remove(index);
            return true;
        }
        false
    }

    fn missile_hits_goblin(&mut self, target: usize, bolt: Bolt, tick: u64) {
        // CA-20 / CF02-Q38: the AI-started bolt re-checks lethality on its hit
        // tick, like the pounce.
        let glance = self
            .companion
            .glance_for(MarkKind::DonutCast, bolt.instance)
            .with_claim(self.companion.leader_claims(
                HeroId::Donut,
                StableEntityId::goblin(target as u32),
                self.carl_hit_age(target, tick),
            ));
        let goblin: &mut Goblin = &mut self.enemies[target];
        let landed = glance.apply(&MAGIC_MISSILE, goblin.health);
        self.companion.note_glance(
            tick,
            HeroId::Donut,
            target as u32,
            &glance,
            u16::from(MAGIC_MISSILE.damage),
            u16::from(landed.damage),
            u16::from(goblin.health),
            false,
        );
        let was_attacking = goblin.token_held();
        // The bolt is at range: only the target freezes (it is stepped after
        // this strike on the same tick, hence `stop + 1`).
        let (outcome, split) = goblin.take_hit_split(&landed, bolt.dir, |stop| HitStopSplit {
            attacker: 0,
            target: stop + 1,
        });
        let health_left = goblin.health;
        goblin.hit_by = Some(DONUT_HERO);
        let interrupted = was_attacking && goblin.mode != GoblinMode::Attack;
        let defeated = matches!(outcome, crate::combat::HitOutcome::Defeated);
        self.log(CombatEvent::Hit {
            tick,
            move_id: MoveId::MagicMissile,
            instance: bolt.instance,
            target: target as u32,
            damage: landed.damage,
            health_left,
            hit_stop: split.target.saturating_sub(1),
        });
        if defeated {
            self.log_donut_defeat(target as u32, &MAGIC_MISSILE, tick);
        }
        if interrupted {
            self.log(CombatEvent::GoblinInterrupted {
                tick,
                goblin: target as u32,
            });
        }
        self.flash_hit(target, tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boss_scene::Pilot;
    use crate::combat::{CombatEvent, DONUT_MOVES, MAGIC_MISSILE, MoveId, MoveSpec, carl_move};
    use crate::combat::{EnemyAi, HitShape};
    use crate::combat_scene::EnemySpawn;
    use crate::combat_scene::Fixture;
    use crate::donut_fixtures::{physical, primary};
    use crate::donut_mana::DonutSetup;
    use crate::donut_moves::{
        LIGHT_GUARD_MIN_TICKS, POUNCE_BOX, POUNCE_DAMAGE, POUNCE_HIT_STOP, POUNCE_RECOVERY,
        POUNCE_STAGGER, POUNCE_STARTUP, SWAT_ACTIVE, SWAT_BOX, SWAT_DAMAGE, SWAT_HIT_STOP,
        SWAT_PUSH_PX_S, SWAT_RECOVERY, SWAT_STAGGER, SWAT_STARTUP,
    };
    use crate::env_kit::EnvKit;
    use crate::feel::{POUNCE_FEEL, SWAT_FEEL};
    use crate::party::{PROVISIONAL_TUNING, PartyTuning};
    use crate::party_scene::{PartyFixture, PartyFixtureSim, SlotHold, base};
    use std::path::PathBuf;

    fn kit() -> EnvKit {
        EnvKit::load(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")),
            "assets/levels/floor01/corridor_abc_sample.json",
        )
        .unwrap()
    }

    fn fixture(
        name: &'static str,
        enemies: &'static [EnemySpawn],
        script: &'static [SlotHold],
        donut: DonutSetup,
        two_player: bool,
        ticks: u64,
    ) -> &'static PartyFixture {
        let base: &'static Fixture = Box::leak(Box::new(base(name, "test", 1, enemies, ticks)));
        Box::leak(Box::new(PartyFixture {
            base,
            two_player,
            tuning: PROVISIONAL_TUNING,
            script,
            pilot: Pilot::None,
            donut,
        }))
    }

    fn sim(fixture: &'static PartyFixture) -> PartyFixtureSim {
        PartyFixtureSim::new(&kit(), 360, fixture).unwrap()
    }

    // ------------------------------------------------------ data pins --

    fn box_of(spec: &MoveSpec) -> (f32, f32, f32, f32) {
        match spec.shape {
            HitShape::Box {
                x_min,
                x_max,
                y_min,
                y_max,
            } => (x_min, x_max, y_min, y_max),
            HitShape::GreyboxReach { .. } => panic!("not a box"),
        }
    }

    #[test]
    fn the_move_specs_carry_the_q10_numbers_the_domain_owns() {
        use crate::combat::{DONUT_POUNCE, DONUT_SWAT};
        // Swat (Q10-02..05, 07).
        assert_eq!(
            (DONUT_SWAT.startup, DONUT_SWAT.active, DONUT_SWAT.recovery),
            (SWAT_STARTUP, SWAT_ACTIVE, SWAT_RECOVERY)
        );
        let swat = SWAT_BOX;
        assert_eq!(
            box_of(&DONUT_SWAT),
            (swat.x0, swat.x1, swat.y0, swat.y1),
            "the same box"
        );
        assert_eq!(DONUT_SWAT.damage, SWAT_DAMAGE);
        assert_eq!(DONUT_SWAT.reaction.stagger_ticks, SWAT_STAGGER);
        assert_eq!(DONUT_SWAT.reaction.knock_vx, SWAT_PUSH_PX_S);
        assert_eq!(SWAT_FEEL.hit_stop, SWAT_HIT_STOP.attacker);
        assert_eq!(SWAT_HIT_STOP.target, 0, "the target is never frozen");
        let chain = DONUT_SWAT.chain.expect("the swat chains");
        assert_eq!(
            (chain.press_from, chain.press_to, chain.earliest),
            (4, 13, 10)
        );
        // Pounce (Q10-10, 11, 13, 14): the flat-floor nominal of the spec.
        assert_eq!(DONUT_POUNCE.startup, POUNCE_STARTUP);
        assert_eq!(DONUT_POUNCE.recovery, POUNCE_RECOVERY);
        assert_eq!(
            DONUT_POUNCE.total(),
            crate::donut_moves::POUNCE_TOTAL_NOMINAL
        );
        let pounce = POUNCE_BOX;
        assert_eq!(
            box_of(&DONUT_POUNCE),
            (pounce.x0, pounce.x1, pounce.y0, pounce.y1)
        );
        assert_eq!(DONUT_POUNCE.damage, POUNCE_DAMAGE);
        assert_eq!(DONUT_POUNCE.reaction.stagger_ticks, POUNCE_STAGGER);
        assert_eq!(POUNCE_FEEL.hit_stop, POUNCE_HIT_STOP.attacker);
        assert_eq!(POUNCE_HIT_STOP.target, POUNCE_FEEL.hit_stop + 1, "legacy");
        // Magic Missile: release on cast tick 4, 16 ticks per cast, 1 damage.
        assert_eq!(MAGIC_MISSILE.startup, CAST_RELEASE_TICK);
        assert_eq!(MAGIC_MISSILE.total(), CAST_TOTAL_TICKS);
        assert_eq!(
            MAGIC_MISSILE.damage,
            ManaTuning::pinned(true).unwrap().missile_damage
        );
        // Donut's table never holds a Carl move and Carl's never a Donut move.
        assert!(DONUT_MOVES.iter().all(|spec| carl_move(spec.id).is_none()));
        assert_eq!(LIGHT_GUARD_MIN_TICKS, 60);
    }

    // ---------------------------------------------------- hit-stop split --

    #[test]
    fn a_swat_freezes_donut_for_two_ticks_and_the_goblin_for_none() {
        static SCRIPT: [SlotHold; 2] =
            [crate::party_scene::run(70, 80, 1, 1.0), primary(95, 96, 1)];
        let f = fixture(
            "t_swat_split",
            &[EnemySpawn {
                x: 520,
                ai: EnemyAi::Chase,
            }],
            &SCRIPT,
            DonutSetup::NONE,
            true,
            99,
        );
        let mut s = sim(f);
        s.run_scripted(99);
        let hit = s
            .combat
            .events
            .iter()
            .position(|e| {
                matches!(
                    e,
                    CombatEvent::Hit {
                        move_id: MoveId::Swat,
                        ..
                    }
                )
            })
            .expect("the swat hit on tick 99");
        let _ = hit;
        assert_eq!(s.combat.enemies[0].hit_stop, 0, "the goblin keeps moving");
        assert_eq!(s.combat.donut_kit.moves.hit_stop_left(), 2, "Donut holds 2");
        assert!(
            s.combat.enemies[0].guard.is_some(),
            "the swat set the guard"
        );
        assert_eq!(s.combat.enemies[0].health, 2);
    }

    // ------------------------------------------------------ hash gating --

    #[test]
    fn nothing_of_donuts_kit_is_mixed_into_the_hash_until_she_uses_an_ability() {
        let kit_hash = |kit: &DonutKit| {
            let mut v = Vec::new();
            kit.hash_into(&mut |x| v.push(x));
            v
        };
        let mut kit = DonutKit::new(DonutSetup::NONE);
        assert!(kit_hash(&kit).is_empty(), "locked and idle: nothing");
        kit.frame.advance(RawInput {
            attack: true,
            ..RawInput::NONE
        });
        assert!(!kit_hash(&kit).is_empty(), "a held button is hashed");
        kit.frame.advance(RawInput::default());
        assert!(kit_hash(&kit).is_empty());
        kit.cast = Some(Cast {
            instance: 1,
            age: 2,
        });
        assert!(!kit_hash(&kit).is_empty(), "a cast is hashed");
        kit.cast = None;
        kit.bolts.push(Bolt {
            instance: 1,
            x: 10.0,
            y: 20.0,
            dir: 1,
            travelled: 0.0,
        });
        assert!(!kit_hash(&kit).is_empty(), "a bolt is hashed");
        kit.bolts.clear();
        let unlocked = DonutKit::new(DonutSetup::unlocked(8));
        assert!(
            !kit_hash(&unlocked).is_empty(),
            "an unlocked pool is hashed"
        );
    }

    // --------------------------------------------------------- the bolt --

    #[test]
    fn the_bolt_spawns_ahead_of_donut_flies_6_px_a_tick_and_fizzles_at_240_px() {
        static SCRIPT: [SlotHold; 1] = [primary(10, 11, 1)];
        let f = fixture("t_bolt", &[], &SCRIPT, DonutSetup::unlocked(8), true, 80);
        let mut s = sim(f);
        s.run_scripted(13);
        assert!(s.combat.donut_bolts().is_empty(), "nothing before tick 14");
        s.run_scripted(1);
        let bolt = s.combat.donut_bolts()[0];
        // Release on cast tick 4: 27 px ahead of her pivot, 19 px above the floor.
        let donut = s.scene.world.donut_body.x;
        assert_eq!(bolt.x, donut + 27.0);
        assert_eq!(bolt.y, s.scene.world.foot_y_of(HeroId::Donut) + 19.0);
        s.run_scripted(1);
        assert_eq!(s.combat.donut_bolts()[0].x, bolt.x + 6.0);
        // 240 px range: 40 ticks of flight, gone on the 40th step.
        s.run_scripted(38);
        assert_eq!(s.combat.donut_bolts().len(), 1);
        s.run_scripted(1);
        assert!(s.combat.donut_bolts().is_empty(), "it fizzled at range");
        assert_eq!(s.combat.donut_mana_view(), Some((7, 8)), "one charge spent");
    }

    /// FA-Q14: the missiles of the hits landed on cast tick 4 (the release tick)
    /// of the cast started at tick 10 by a goblin standing `dx` px from Donut.
    fn point_blank_hits(dx: f32, sweep: bool) -> usize {
        static SCRIPT: [SlotHold; 1] = [primary(10, 11, 1)];
        static ENEMY: [EnemySpawn; 1] = [EnemySpawn {
            x: 600,
            ai: EnemyAi::Passive,
        }];
        let f = fixture(
            "t_bolt_point_blank",
            &ENEMY,
            &SCRIPT,
            DonutSetup::unlocked(8),
            true,
            60,
        );
        let mut s = sim(f);
        s.combat.donut_kit.tuning.missile_spawn_sweep = sweep;
        s.run_scripted(13);
        let donut = s.scene.world.donut_body.x;
        s.combat.enemies[0].x = donut + dx;
        s.run_scripted(1);
        assert!(s.combat.donut_cast().is_some(), "the release tick");
        s.combat
            .events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    CombatEvent::Hit {
                        move_id: MoveId::MagicMissile,
                        ..
                    }
                )
            })
            .count()
    }

    /// FA-Q14: an enemy 12 px in front of her is hit on the release tick (the
    /// cast's tick 4, the bolt's first tick); behind her, or off, nothing is.
    #[test]
    fn a_point_blank_enemy_is_hit_on_the_release_tick() {
        // A goblin is 24 px wide and the spawn box starts 27 px ahead, so the old
        // test missed a body centred 15 px ahead or nearer (the edges: 15 is
        // missed, 16 is caught).
        assert_eq!(point_blank_hits(12.0, true), 1, "12 px ahead");
        assert_eq!(point_blank_hits(15.0, true), 1, "15 px ahead");
        assert_eq!(point_blank_hits(-12.0, true), 0, "12 px behind: not hit");
        // Knob off (a one-line revert): the bolt spawns past the body, as before.
        assert_eq!(point_blank_hits(12.0, false), 0);
        assert_eq!(point_blank_hits(15.0, false), 0);
        assert_eq!(point_blank_hits(16.0, false), 1, "the old reach");
        assert_eq!(point_blank_hits(16.0, true), 1);
        assert_eq!(point_blank_hits(30.0, true), 1);
        assert_eq!(point_blank_hits(30.0, false), 1);
    }

    #[test]
    fn the_spawn_sweep_spans_the_front_edge_to_the_spawn_box_on_both_facings() {
        let ahead = Bolt {
            instance: 1,
            x: 127.0,
            y: 20.0,
            dir: 1,
            travelled: 0.0,
        };
        let r = spawn_sweep_rect(112.0, &ahead).unwrap();
        assert_eq!((r.left, r.right()), (112.0, 127.0));
        let behind = Bolt {
            x: 73.0,
            dir: -1,
            ..ahead
        };
        let r = spawn_sweep_rect(88.0, &behind).unwrap();
        assert_eq!((r.left, r.right()), (73.0, 88.0));
        // The spawn box already starts at the front edge: nothing to sweep.
        assert!(spawn_sweep_rect(130.0, &ahead).is_none());
    }

    #[test]
    fn a_missile_that_kills_credits_donut_and_is_a_routine_melee_defeat() {
        static SCRIPT: [SlotHold; 2] = [primary(10, 11, 1), primary(26, 27, 1)];
        let f = fixture(
            "t_bolt_kill",
            &[EnemySpawn {
                x: 600,
                ai: EnemyAi::Passive,
            }],
            &SCRIPT,
            DonutSetup::unlocked(8),
            true,
            90,
        );
        let mut s = sim(f);
        s.run_scripted(90);
        let defeats: Vec<_> = s
            .combat
            .events
            .iter()
            .filter_map(|e| match e {
                CombatEvent::EnemyDefeated {
                    instigator, force, ..
                } => Some((*instigator, *force)),
                _ => None,
            })
            .collect();
        assert_eq!(
            defeats,
            vec![(Some(1), crate::combat::ForceTier::Routine)],
            "two bolts: two damage"
        );
        assert_eq!(s.combat.donut_mana_view(), Some((6, 8)));
    }

    /// AUDIENCE-01: the scene's own Magic Missile kill emits the hero index of
    /// Donut, whoever holds the pad. Both runs go through the real emit site
    /// and `AudienceInput::from_combat`: P2 driving Donut in 2P, and P1
    /// driving Donut after a solo swap (the controller slot is 0 there).
    #[test]
    fn a_donut_kill_credits_donut_whoever_drives_her() {
        use crate::audience::{AudienceInput, AudienceState, TUNING};
        use crate::party::HeroId;
        use crate::party_scene::swap;
        static TWO_PLAYER: [SlotHold; 2] = [primary(10, 11, 1), primary(26, 27, 1)];
        static SOLO_SWAP: [SlotHold; 3] = [swap(5, 6), primary(10, 11, 0), primary(26, 27, 0)];
        static ENEMY: [EnemySpawn; 1] = [EnemySpawn {
            x: 600,
            ai: EnemyAi::Passive,
        }];
        for (name, script, two_player) in [
            ("t_audience_2p", &TWO_PLAYER[..], true),
            ("t_audience_swap", &SOLO_SWAP[..], false),
        ] {
            let script: &'static [SlotHold] = script;
            let f = fixture(
                name,
                &ENEMY,
                script,
                DonutSetup::unlocked(8),
                two_player,
                120,
            );
            let mut s = sim(f);
            s.run_scripted(120);
            let defeats: Vec<_> = s
                .combat
                .events
                .iter()
                .filter(|e| matches!(e, CombatEvent::EnemyDefeated { .. }))
                .collect();
            assert_eq!(defeats.len(), 1, "{name}: the bolts kill the goblin");
            let mut audience = AudienceState::locked();
            audience.unlock();
            let inputs: Vec<_> = s
                .combat
                .events
                .iter()
                .filter_map(AudienceInput::from_combat)
                .collect();
            audience.step(&inputs);
            let (carl, donut) = (
                audience.count(HeroId::Carl).unwrap(),
                audience.count(HeroId::Donut).unwrap(),
            );
            assert_eq!(carl, TUNING.baseline, "{name}: Carl is never credited");
            assert!(donut > TUNING.baseline, "{name}: Donut is credited");
        }
    }

    #[test]
    fn a_hurt_during_the_gather_cancels_the_cast_at_no_cost() {
        static SCRIPT: [SlotHold; 1] = [primary(10, 11, 1)];
        let f = fixture(
            "t_cast_hurt",
            &[],
            &SCRIPT,
            DonutSetup::unlocked(8),
            true,
            30,
        );
        let mut s = sim(f);
        s.run_scripted(11);
        assert!(s.combat.donut_cast().is_some());
        // A goblin's blow lands on Donut during the gather (cast tick 1).
        s.combat.donut.hurt_ticks = 18;
        s.run_scripted(20);
        assert!(s.combat.donut_cast().is_none());
        assert_eq!(s.combat.donut_mana_view(), Some((8, 8)), "nothing spent");
    }

    #[test]
    fn a_press_during_the_follow_through_fires_when_the_cast_ends() {
        // Pressed on cast tick 10 of a cast started on tick 10: it fires on 26.
        static SCRIPT: [SlotHold; 2] = [primary(10, 11, 1), primary(20, 21, 1)];
        let f = fixture(
            "t_cast_buffer",
            &[],
            &SCRIPT,
            DonutSetup::unlocked(8),
            true,
            40,
        );
        let mut s = sim(f);
        s.run_scripted(40);
        let starts: Vec<u64> = s
            .combat
            .events
            .iter()
            .filter_map(|e| match *e {
                CombatEvent::MoveStarted {
                    tick,
                    move_id: MoveId::MagicMissile,
                    ..
                } => Some(tick),
                _ => None,
            })
            .collect();
        assert_eq!(starts, vec![10, 26], "re-fire on cast tick 16");
    }

    // -------------------------------------------------------------- moves --

    #[test]
    fn a_pounce_cancels_an_unreleased_cast() {
        static SCRIPT: [SlotHold; 2] = [primary(10, 11, 1), physical(12, 13, 1)];
        let f = fixture(
            "t_cast_pounce",
            &[],
            &SCRIPT,
            DonutSetup::unlocked(8),
            true,
            40,
        );
        let mut s = sim(f);
        s.run_scripted(40);
        assert_eq!(
            s.combat.donut_mana_view(),
            Some((8, 8)),
            "the gather was cancelled before the release"
        );
    }

    #[test]
    fn with_donut_moves_off_no_ability_runs_and_the_kit_never_hashes() {
        static SCRIPT: [SlotHold; 2] = [primary(10, 11, 1), physical(30, 31, 1)];
        let f: &'static PartyFixture = Box::leak(Box::new(PartyFixture {
            tuning: PartyTuning {
                donut_moves: false,
                donut_reflex: crate::agility::ReflexProfile::ShippedNoOpener,
                ..PROVISIONAL_TUNING
            },
            ..PartyFixture {
                base: fixture("t_off", &[], &SCRIPT, DonutSetup::unlocked(8), true, 60).base,
                two_player: true,
                tuning: PROVISIONAL_TUNING,
                script: &SCRIPT,
                pilot: Pilot::None,
                donut: DonutSetup::unlocked(8),
            }
        }));
        let mut s = sim(f);
        s.run_scripted(60);
        assert!(s.combat.events.is_empty());
        assert!(s.combat.donut_move_view().is_none() && s.combat.donut_cast().is_none());
    }

    #[test]
    fn a_missile_on_the_boss_is_a_one_damage_hero_hit_from_hero_one() {
        use crate::boss_scene::{FULL, boss_base, load_arena};
        static BASE: Fixture = boss_base("t_bolt_boss", "test", 1, 380, FULL, 40);
        static SCRIPT: [SlotHold; 1] = [primary(10, 11, 1)];
        static F: PartyFixture = PartyFixture {
            base: &BASE,
            two_player: true,
            tuning: PROVISIONAL_TUNING,
            script: &SCRIPT,
            pilot: Pilot::None,
            donut: DonutSetup::unlocked(8),
        };
        let kit = load_arena(&PathBuf::from(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut s = PartyFixtureSim::new(&kit, 360, &F).unwrap();
        s.run_scripted(40);
        let hurt: Vec<_> = s
            .combat
            .events
            .iter()
            .filter_map(|e| match *e {
                CombatEvent::BossHurt {
                    source,
                    damage,
                    hp_left,
                    ..
                } => Some((source, damage, hp_left)),
                _ => None,
            })
            .collect();
        assert_eq!(hurt, vec![(1, 1, 35)]);
        assert!(s.combat.donut_bolts().is_empty(), "the bolt was consumed");
    }

    // ---------------------------------------- EXT-3: the sponsor's free spark --

    /// `sup_spark`: a press at 0 mana with the supply live starts and releases a
    /// missile for free (no spend, no event, the pool stays empty); without the
    /// supply the same press is dry; the supply is spent by that one missile.
    #[test]
    fn a_free_spark_casts_one_missile_at_zero_mana_and_never_without_the_supply() {
        use crate::rewards::snapshot::RewardSnapshot;
        use crate::rewards::sponsor::PendingSupply;
        use crate::rewards::stage::FLOOR_F01;
        static SCRIPT: [SlotHold; 2] = [primary(10, 11, 1), primary(40, 41, 1)];
        let f = fixture(
            "t_free_spark",
            &[],
            &SCRIPT,
            DonutSetup::unlocked(0),
            true,
            60,
        );
        let started = |s: &PartyFixtureSim| {
            s.combat
                .events
                .iter()
                .filter(|e| {
                    matches!(
                        e,
                        CombatEvent::MoveStarted {
                            move_id: MoveId::MagicMissile,
                            ..
                        }
                    )
                })
                .count()
        };
        let mut plain = sim(f);
        plain.combat.enable_rewards();
        plain.run_scripted(60);
        assert_eq!(started(&plain), 0, "no supply: both presses are dry");
        let mut spark = sim(f);
        spark.combat.enable_rewards();
        let mut snap = RewardSnapshot::fresh(FLOOR_F01);
        snap.sponsor.supply = Some(PendingSupply {
            hero: 1,
            row: "sup_spark".into(),
        });
        spark.combat.restore_rewards(&snap, 0).unwrap();
        spark.run_scripted(60);
        assert_eq!(
            started(&spark),
            1,
            "the first press casts, the second is dry"
        );
        assert_eq!(spark.combat.donut_kit.mana.mana(), 0, "nothing was spent");
        assert!(
            !spark.combat.events.iter().any(|e| matches!(
                e,
                CombatEvent::Mana(crate::donut_mana::ManaEvent::ManaSpent { .. })
            )),
            "a free cast logs no spend"
        );
        assert!(spark.combat.rewards().unwrap().live_supply().unwrap().spent);
        // Before the biscuit the supply is never used (the story gate stays).
        let locked_f = fixture(
            "t_free_spark_locked",
            &[],
            &SCRIPT,
            DonutSetup::NONE,
            true,
            60,
        );
        let mut locked = sim(locked_f);
        locked.combat.enable_rewards();
        locked.combat.restore_rewards(&snap, 0).unwrap();
        locked.run_scripted(60);
        assert_eq!(started(&locked), 0);
        assert!(
            !locked
                .combat
                .rewards()
                .unwrap()
                .live_supply()
                .unwrap()
                .spent
        );
    }
}
