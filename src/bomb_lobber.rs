//! ENEMY-2: the Goblin Bomb Bard (`bomb_lobber`) of the `yard` room, and the yard's shared tuning
//! (`docs/01-design/floor-01-remaining-enemies.md` sections 7 and 12, ENEMY-Q5, ENEMY-Q17). Bevy-free,
//! deterministic, headless.
//!
//! A 3 HP lobber that keeps its distance and throws one bomb at a time. It has **no melee hitbox, no contact
//! damage, no music mechanics, no self-detonation and no chaining**: the bomb is a [`crate::blast::BlastCharge`]
//! the scene owns (`combat_scene/bomb_lobber.rs`); this machine only asks for it ([`YardStep::throw`]) and is
//! told when it burst ([`Bard::on_burst`]). Its bomb hurts heroes only; a push kick or an air kick returns it
//! to the kicker's credit.
//!
//! The Copper Chopper (`sidecar_ram`, [`crate::sidecar_ram`]) shares the tuning file
//! (`assets/data/gameplay/enemy_yard_v0.json`, FNV-1a pinned, [`TUNING_HASH`]), the step context
//! ([`crate::swarmer::SwarmCtx`]) and the event type ([`YardAct`]) of this module.
//!
//! # Coordinates
//!
//! World px, y up, as every slot enemy. Boxes are pivot-relative, x forward (mirrored by the facing), y up from
//! the feet. A tick `a` of the attack clock counts from 0 on the tick a tell starts.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::blast::BlastProfile;
use crate::boss::HeroBlow;
use crate::cf02::BoxPx;
use crate::combat::MoveSpec;
use crate::donut_mana::content_hash;
use crate::hero_damage::HeroDamagePolicy;
use crate::party::HeroId;
use crate::prototype::Rect;
use crate::scene_enemy::SLOT_ID_MIN;
use crate::slime::world_box;
use crate::swarmer::{
    HitKind, HitOutcome, SwarmCtx, WakeCause, body_in_view, front_gap, nearest_hero, walk_blocked,
};

/// The tuning file, embedded so the binary and the tests read the same bytes.
pub const TUNING_JSON: &str = include_str!("../assets/data/gameplay/enemy_yard_v0.json");

/// The committed FNV-1a 64 content hash of [`TUNING_JSON`]. Editing the file without updating this value fails
/// [`YardTuning::pinned`] and the pin test.
pub const TUNING_HASH: u64 = 0xb904_ec32_8ebd_3dc3;

/// The key of the pin in a session manifest's `content_hashes`.
pub const PIN_KEY: &str = "yard_tuning";

// ---------------------------------------------------------------- ids and sources

/// The `HeroBlow::source` of the Bard's bomb (the ASCII "BL"): one id per setpiece, so no other source is this.
pub const BOMB_LOBBER_SOURCE: u32 = 0x424C;
/// The `HeroBlow::source` base of the Chopper's ram (the ASCII "CH"); the roster index goes in the high half.
pub const CHOPPER_SOURCE_ID: u32 = 0x4348;

/// The target id blocks (offsets from [`SLOT_ID_MIN`], spec section 1): the Bard and the Chopper.
pub const BARD_ID_BASE: u32 = SLOT_ID_MIN + 0x700;
pub const CHOPPER_ID_BASE: u32 = SLOT_ID_MIN + 0x740;
/// The first id past the yard's blocks.
pub const ID_BLOCK_END: u32 = SLOT_ID_MIN + 0x780;

/// Whether `id` is in a yard block.
pub const fn is_yard_id(id: u32) -> bool {
    id >= BARD_ID_BASE && id < ID_BLOCK_END
}

/// The two kinds of the yard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum YardKind {
    Bard,
    Chopper,
}

impl YardKind {
    pub const ALL: [Self; 2] = [Self::Bard, Self::Chopper];

    /// The sidecar roster kind and the registry key.
    pub const fn kind_name(self) -> &'static str {
        match self {
            Self::Bard => "bomb_lobber",
            Self::Chopper => "sidecar_ram",
        }
    }

    pub fn from_kind(kind: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.kind_name() == kind)
    }

    /// The target id of the roster entry at `index`.
    pub const fn target_id(self, index: usize) -> u32 {
        let base = match self {
            Self::Bard => BARD_ID_BASE,
            Self::Chopper => CHOPPER_ID_BASE,
        };
        base + index as u32
    }

    /// The kind of a yard target id.
    pub const fn of_id(id: u32) -> Option<Self> {
        if id >= BARD_ID_BASE && id < CHOPPER_ID_BASE {
            Some(Self::Bard)
        } else if id >= CHOPPER_ID_BASE && id < ID_BLOCK_END {
            Some(Self::Chopper)
        } else {
            None
        }
    }
}

/// The slot target id of a roster entry of a yard kind, `None` for any other kind.
pub fn roster_target(entry: &crate::encounter::RosterEntry, index: usize) -> Option<u32> {
    entry.kind.yard().map(|k| k.target_id(index))
}

// ---------------------------------------------------------------- tuning

/// Why the tuning file was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum YardTuningError {
    Parse(String),
    HashMismatch { expected: u64, actual: u64 },
    Field { field: String, reason: String },
}

impl core::fmt::Display for YardTuningError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Parse(e) => write!(f, "enemy_yard_v0.json does not parse: {e}"),
            Self::HashMismatch { expected, actual } => write!(
                f,
                "enemy_yard_v0.json content hash {actual:#018x} is not the pinned {expected:#018x}"
            ),
            Self::Field { field, reason } => write!(f, "enemy_yard_v0.json: {field}: {reason}"),
        }
    }
}

impl std::error::Error for YardTuningError {}

fn bad(field: &str, reason: &str) -> Result<(), YardTuningError> {
    Err(YardTuningError::Field {
        field: field.to_owned(),
        reason: reason.to_owned(),
    })
}

fn in_range(field: &str, value: u32, lo: u32, hi: u32) -> Result<(), YardTuningError> {
    if (lo..=hi).contains(&value) {
        Ok(())
    } else {
        bad(field, &format!("must be {lo}..={hi}, is {value}"))
    }
}

fn valid_box(field: &str, b: &BoxPx) -> Result<(), YardTuningError> {
    if b.x0 < b.x1 && b.y0 < b.y1 {
        Ok(())
    } else {
        bad(field, "a box needs x0 < x1 and y0 < y1")
    }
}

fn speed(field: &str, v: f32) -> Result<(), YardTuningError> {
    if v.is_finite() && v > 0.0 && v <= 16.0 {
        Ok(())
    } else {
        bad(
            field,
            "a speed is finite, above 0 and at most 16 px per tick",
        )
    }
}

/// The bomb's blast profile as data (the enemy bomb of spec section 7.1).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BombProfileTuning {
    pub core_radius: f32,
    pub outer_radius: f32,
    pub outer_damage: u8,
    pub llama_outer_damage: u8,
    pub boss_damage: u8,
    pub launch_vx: f32,
    pub launch_vy: f32,
    pub los: bool,
    pub hero_hp: u8,
    pub hero_knock_vx: f32,
    pub hero_knock_vy: f32,
    pub hero_source: u32,
    pub breaks_structures: bool,
}

/// `bomb_lobber` in `enemy_yard_v0.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BardTuning {
    pub display_name: String,
    pub hp: u16,
    pub walk_px_tick: f32,
    pub retreat_px_tick: f32,
    pub leash_px: u16,
    pub keep_min_px: u16,
    pub keep_max_px: u16,
    pub throw_min_px: u16,
    pub throw_max_px: u16,
    pub retreat_max_ticks: u16,
    pub first_throw_delay_ticks: u16,
    pub rest_after_burst_ticks: u16,
    pub tell_ticks: u16,
    pub swing_ticks: u16,
    pub recover_ticks: u16,
    pub hurt_ticks: u16,
    pub spawn_dx: i16,
    pub spawn_dy: i16,
    pub bomb_vy_px_s: f32,
    pub bomb_vx_min_px_s: f32,
    pub bomb_vx_max_px_s: f32,
    pub bomb_flight_s: f32,
    pub bomb_fuse_ticks: u16,
    pub bomb_kick_box: BoxPx,
    pub return_vx_px_s: f32,
    pub return_vy_px_s: f32,
    pub knock_vx: f32,
    pub knock_vy: f32,
    pub contact_min_px_s: f32,
    pub wall_impact_damage: u8,
    pub wall_impact_min_px_s: u16,
    pub flash_ticks: u16,
    pub hurt_idle: BoxPx,
    pub hurt_walk: BoxPx,
    pub hurt_tell: BoxPx,
    pub hurt_swing: BoxPx,
    pub hurt_recover: BoxPx,
    pub hurt_hurt: BoxPx,
    pub bomb_profile: BombProfileTuning,
}

/// `sidecar_ram` in `enemy_yard_v0.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChopperTuning {
    pub display_name: String,
    pub hp: u16,
    pub charge_px_tick: f32,
    pub overshoot_px: u16,
    pub brake_ticks: u16,
    pub turn_ticks: u16,
    pub rest_ticks: u16,
    pub first_tell_delay_ticks: u16,
    pub creep_px_tick: f32,
    pub tell_ticks: u16,
    pub ram_damage: u8,
    pub ram_knock_vx: f32,
    pub ram_knock_vy: f32,
    pub crash_damage_class: String,
    pub flash_ticks: u16,
    pub ram_box: BoxPx,
    pub hurt: BoxPx,
}

/// `enemy_yard_v0.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YardTuning {
    pub schema_version: u32,
    pub bomb_lobber: BardTuning,
    pub sidecar_ram: ChopperTuning,
}

impl YardTuning {
    /// Parse and validate.
    pub fn from_json(text: &str) -> Result<Self, YardTuningError> {
        let tuning: Self =
            serde_json::from_str(text).map_err(|err| YardTuningError::Parse(err.to_string()))?;
        tuning.validate()?;
        Ok(tuning)
    }

    /// Parse the embedded file and require the pinned content hash.
    pub fn pinned() -> Result<Self, YardTuningError> {
        Self::from_json_pinned(TUNING_JSON, TUNING_HASH)
    }

    /// Parse `text` and require its content hash to equal `expected`.
    pub fn from_json_pinned(text: &str, expected: u64) -> Result<Self, YardTuningError> {
        let actual = content_hash(text);
        if actual != expected {
            return Err(YardTuningError::HashMismatch { expected, actual });
        }
        Self::from_json(text)
    }

    /// The pinned tuning: one shared static.
    pub fn active() -> &'static Self {
        static ACTIVE: OnceLock<YardTuning> = OnceLock::new();
        ACTIVE.get_or_init(|| Self::pinned().expect("the embedded yard data is pinned and valid"))
    }

    fn validate(&self) -> Result<(), YardTuningError> {
        if self.schema_version != 1 {
            return bad("schema_version", "must be 1");
        }
        let b = &self.bomb_lobber;
        in_range("bomb_lobber.hp", u32::from(b.hp), 1, 12)?;
        speed("bomb_lobber.walk_px_tick", b.walk_px_tick)?;
        speed("bomb_lobber.retreat_px_tick", b.retreat_px_tick)?;
        in_range("bomb_lobber.leash_px", u32::from(b.leash_px), 16, 512)?;
        if !(b.throw_min_px < b.throw_max_px && b.keep_min_px < b.keep_max_px) {
            return bad("bomb_lobber.keep_min_px", "bands need min < max");
        }
        in_range("bomb_lobber.tell_ticks", u32::from(b.tell_ticks), 1, 240)?;
        in_range("bomb_lobber.swing_ticks", u32::from(b.swing_ticks), 1, 60)?;
        in_range(
            "bomb_lobber.recover_ticks",
            u32::from(b.recover_ticks),
            1,
            240,
        )?;
        in_range("bomb_lobber.hurt_ticks", u32::from(b.hurt_ticks), 1, 120)?;
        in_range(
            "bomb_lobber.bomb_fuse_ticks",
            u32::from(b.bomb_fuse_ticks),
            1,
            600,
        )?;
        if !(b.bomb_flight_s.is_finite() && b.bomb_flight_s > 0.0) {
            return bad("bomb_lobber.bomb_flight_s", "must be positive");
        }
        if !(b.bomb_vx_min_px_s > 0.0 && b.bomb_vx_min_px_s <= b.bomb_vx_max_px_s) {
            return bad("bomb_lobber.bomb_vx_min_px_s", "0 < min <= max");
        }
        in_range(
            "bomb_lobber.wall_impact_damage",
            u32::from(b.wall_impact_damage),
            1,
            4,
        )?;
        for (key, bx) in [
            ("bomb_kick_box", &b.bomb_kick_box),
            ("hurt_idle", &b.hurt_idle),
            ("hurt_walk", &b.hurt_walk),
            ("hurt_tell", &b.hurt_tell),
            ("hurt_swing", &b.hurt_swing),
            ("hurt_recover", &b.hurt_recover),
            ("hurt_hurt", &b.hurt_hurt),
        ] {
            valid_box(&format!("bomb_lobber.{key}"), bx)?;
        }
        let p = &b.bomb_profile;
        if p.outer_radius <= 0.0 || p.core_radius < 0.0 || p.core_radius > p.outer_radius {
            return bad(
                "bomb_lobber.bomb_profile.outer_radius",
                "0 <= core <= outer, outer > 0",
            );
        }
        if p.outer_damage != 0 || p.llama_outer_damage != 0 || p.boss_damage != 0 {
            return bad(
                "bomb_lobber.bomb_profile",
                "the enemy bomb hurts heroes only: every other damage is 0",
            );
        }
        if p.hero_hp == 0 || p.hero_source != BOMB_LOBBER_SOURCE || p.breaks_structures {
            return bad(
                "bomb_lobber.bomb_profile.hero_source",
                "hero_hp >= 1, source BOMB_LOBBER_SOURCE, no structures",
            );
        }
        let c = &self.sidecar_ram;
        in_range("sidecar_ram.hp", u32::from(c.hp), 1, 24)?;
        speed("sidecar_ram.charge_px_tick", c.charge_px_tick)?;
        speed("sidecar_ram.creep_px_tick", c.creep_px_tick)?;
        in_range("sidecar_ram.tell_ticks", u32::from(c.tell_ticks), 2, 240)?;
        in_range("sidecar_ram.brake_ticks", u32::from(c.brake_ticks), 1, 120)?;
        in_range("sidecar_ram.turn_ticks", u32::from(c.turn_ticks), 1, 120)?;
        in_range("sidecar_ram.rest_ticks", u32::from(c.rest_ticks), 1, 600)?;
        in_range("sidecar_ram.ram_damage", u32::from(c.ram_damage), 1, 4)?;
        if c.crash_damage_class != "impact" {
            return bad(
                "sidecar_ram.crash_damage_class",
                "must be \"impact\" (ENEMY-Q18)",
            );
        }
        valid_box("sidecar_ram.ram_box", &c.ram_box)?;
        valid_box("sidecar_ram.hurt", &c.hurt)?;
        Ok(())
    }
}

impl BombProfileTuning {
    /// The enemy bomb's [`BlastProfile`]: it hurts every hero in reach in full and nobody else.
    pub fn profile(&self) -> BlastProfile {
        BlastProfile {
            core_radius: self.core_radius,
            outer_radius: self.outer_radius,
            outer_damage: self.outer_damage,
            llama_outer_damage: self.llama_outer_damage,
            boss_damage: self.boss_damage,
            launch: (self.launch_vx, self.launch_vy),
            los: self.los,
            hero_damage: HeroDamagePolicy::AllHeroes,
            hero_hp: self.hero_hp,
            hero_knock: (self.hero_knock_vx, self.hero_knock_vy),
            hero_source: self.hero_source,
            breaks_structures: self.breaks_structures,
        }
    }
}

// ----------------------------------------------------------------- events

/// The sub-events of `CombatEvent::Yard`. Codes are appended and hashed like every combat event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YardAct {
    /// Code 1.
    Wake { cause: WakeCause },
    /// Code 2: a tell started and committed (the `Warning` cue of both kinds).
    Tell { target: HeroId },
    /// Code 3: the Bard's bomb left its hand (`ordinal` counts the bombs of this Bard).
    Throw { ordinal: u8 },
    /// Code 4: a non lethal hit on the Bard or the Chopper (`hp_left`).
    Hit { hp_left: u8 },
    /// Code 5 (`bomb_lobber_wall_impact`): the Bard's knock met a solid face at `x` (whole px).
    BardWallImpact { x: i32 },
    /// Code 6: the Chopper's ram landed on a hero.
    RamHit { target: HeroId },
    /// Code 7: the Chopper's ram met a crash solid at `x` (whole px); `solid` is its id.
    Crash { x: i32, solid: u16 },
    /// Code 8: a kick sent the bomb back (`player` is the kicker).
    BombReturned { player: u8 },
    /// Code 9: the Chopper began a charge toward `target_x` (whole px).
    Charge { target_x: i32 },
    /// Code 10: the Chopper started to creep (out of view after a rest).
    Creep,
}

impl YardAct {
    pub const fn code(self) -> u64 {
        match self {
            Self::Wake { .. } => 1,
            Self::Tell { .. } => 2,
            Self::Throw { .. } => 3,
            Self::Hit { .. } => 4,
            Self::BardWallImpact { .. } => 5,
            Self::RamHit { .. } => 6,
            Self::Crash { .. } => 7,
            Self::BombReturned { .. } => 8,
            Self::Charge { .. } => 9,
            Self::Creep => 10,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Wake { .. } => "wake",
            Self::Tell { .. } => "tell",
            Self::Throw { .. } => "throw",
            Self::Hit { .. } => "hit",
            Self::BardWallImpact { .. } => "bomb_lobber_wall_impact",
            Self::RamHit { .. } => "ram_hit",
            Self::Crash { .. } => "crash",
            Self::BombReturned { .. } => "bomb_returned",
            Self::Charge { .. } => "charge",
            Self::Creep => "creep",
        }
    }

    /// The payload as `key=value` text (empty without one).
    pub fn fields(self) -> String {
        match self {
            Self::Wake { cause } => format!(
                "cause={}",
                match cause {
                    WakeCause::Proximity => "proximity",
                    WakeCause::Hit => "hit",
                }
            ),
            Self::Tell { target } | Self::RamHit { target } => format!("target={}", target.index()),
            Self::Throw { ordinal } => format!("ordinal={ordinal}"),
            Self::Hit { hp_left } => format!("hp_left={hp_left}"),
            Self::BardWallImpact { x } => format!("x={x}"),
            Self::Crash { x, solid } => format!("x={x} solid={solid}"),
            Self::BombReturned { player } => format!("player={player}"),
            Self::Charge { target_x } => format!("target_x={target_x}"),
            Self::Creep => String::new(),
        }
    }

    pub fn mix_into(self, mix: &mut dyn FnMut(u64)) {
        mix(self.code());
        match self {
            Self::Wake { cause } => mix(cause as u64),
            Self::Tell { target } | Self::RamHit { target } => mix(target.index() as u64),
            Self::Throw { ordinal } => mix(u64::from(ordinal)),
            Self::Hit { hp_left } => mix(u64::from(hp_left)),
            Self::BardWallImpact { x } => mix(x as i64 as u64),
            Self::Crash { x, solid } => {
                mix(x as i64 as u64);
                mix(u64::from(solid));
            }
            Self::BombReturned { player } => mix(u64::from(player)),
            Self::Charge { target_x } => mix(target_x as i64 as u64),
            Self::Creep => {}
        }
    }
}

/// A bomb the Bard asks the scene to put into the room: where it starts and how fast it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BombLaunch {
    pub x: f32,
    /// World y of the bomb point (the stick's foot).
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

/// The Bard's knock met a solid face (the scene logs the act and credits the kicker).
#[derive(Debug, Clone, Copy)]
pub struct BardImpact {
    pub x: f32,
    pub damage: u8,
    pub player: u32,
    pub spec: Option<&'static MoveSpec>,
    pub defeated: bool,
}

/// What one yard step asks the scene to do.
#[derive(Debug, Clone, Default)]
pub struct YardStep {
    pub acts: Vec<YardAct>,
    pub blows: Vec<HeroBlow>,
    /// The Bard began a tell on this tick (the Chopper too; neither takes the attack token).
    pub tell_started: bool,
    /// The Bard's bomb leaves its hand on this tick.
    pub throw: Option<BombLaunch>,
    /// The Bard's knock met a solid face.
    pub wall_impact: Option<BardImpact>,
}

/// A landed hit on the Bard: what it was, the damage, the way it travels and the kicker's credit.
#[derive(Debug, Clone, Copy)]
pub struct BardHit {
    pub kind: HitKind,
    pub damage: u16,
    /// +1 / -1: the way the hit travels (the knock's direction).
    pub way: i8,
    pub player: u32,
    pub spec: Option<&'static MoveSpec>,
}

fn dir_of(facing: i8) -> f32 {
    if facing >= 0 { 1.0 } else { -1.0 }
}

fn facing_toward(facing: i8, x: f32, to: f32) -> i8 {
    if to > x {
        1
    } else if to < x {
        -1
    } else {
        facing
    }
}

// ===================================================================== the Bard

/// The Bard's states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BardState {
    /// Before the trigger.
    Idle,
    /// The trigger fired; the roster delay counts down.
    Waking,
    Position,
    /// Too close: backs away.
    Retreat,
    Tell,
    /// The swing: the bomb leaves on the last tick of it.
    Throw,
    Recover,
    /// A flinch; a push kick knocks it inside the same state.
    Hurt,
    Down,
}

impl BardState {
    const fn code(self) -> u64 {
        match self {
            Self::Idle => 1,
            Self::Waking => 2,
            Self::Position => 3,
            Self::Retreat => 4,
            Self::Tell => 5,
            Self::Throw => 6,
            Self::Recover => 7,
            Self::Hurt => 8,
            Self::Down => 9,
        }
    }
}

/// Where and how a Bard spawns (one roster entry).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BardSpawn {
    pub index: u16,
    pub x: f32,
    pub floor_y: f32,
    /// The leash column (the roster x by default).
    pub home: f32,
    pub trigger_x: Option<f32>,
    pub delay_ticks: u32,
    pub facing: i8,
}

/// The kicker's credit of a knock, so the wall impact is credited and heavy like the kick.
#[derive(Debug, Clone, Copy)]
struct KnockCredit {
    player: u32,
    spec: Option<&'static MoveSpec>,
}

/// The Goblin Bomb Bard.
#[derive(Debug, Clone)]
pub struct Bard {
    index: u16,
    pub x: f32,
    pub foot_y: f32,
    pub facing: i8,
    pub state: BardState,
    pub hp: u16,
    home: f32,
    trigger_x: Option<f32>,
    wait_left: u32,
    woke: bool,
    /// The earliest tick of the first tell (the trigger tick plus `first_throw_delay_ticks`).
    first_throw_at: u64,
    target: Option<HeroId>,
    attack_tick: u16,
    tell_start_tick: u64,
    retreat_left: u16,
    hurt_left: u16,
    knock_dir: i8,
    knock_left: u16,
    credit: Option<KnockCredit>,
    /// One live bomb per Bard: set on the throw, cleared when it bursts.
    bomb_live: bool,
    /// The tick before which no new tell may start (burst + `rest_after_burst_ticks`).
    rest_until: u64,
    thrown: u8,
    flash_left: u16,
    last_hit_tick: u64,
}

impl Bard {
    pub fn new(t: &YardTuning, s: &BardSpawn) -> Self {
        Self {
            index: s.index,
            x: s.x,
            foot_y: s.floor_y,
            facing: s.facing,
            state: BardState::Idle,
            hp: t.bomb_lobber.hp,
            home: s.home,
            trigger_x: s.trigger_x,
            wait_left: s.delay_ticks,
            woke: false,
            first_throw_at: 0,
            target: None,
            attack_tick: 0,
            tell_start_tick: 0,
            retreat_left: 0,
            hurt_left: 0,
            knock_dir: 0,
            knock_left: 0,
            credit: None,
            bomb_live: false,
            rest_until: 0,
            thrown: 0,
            flash_left: 0,
            last_hit_tick: 0,
        }
    }

    pub fn alive(&self) -> bool {
        self.state != BardState::Down
    }

    /// Woken and alive: counts against the room's living cap.
    pub fn awake(&self) -> bool {
        self.alive() && self.woke
    }

    pub const fn home(&self) -> f32 {
        self.home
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

    pub const fn knocked(&self) -> bool {
        self.knock_left > 0
    }

    /// A bomb of this Bard is in the room (thrown, not yet burst).
    pub const fn bomb_live(&self) -> bool {
        self.bomb_live
    }

    /// The bombs thrown so far (the next one's ordinal).
    pub const fn thrown(&self) -> u8 {
        self.thrown
    }

    /// The scene tells the Bard its bomb burst on `tick`: the next tell waits for the rest.
    pub fn on_burst(&mut self, t: &YardTuning, tick: u64) {
        self.bomb_live = false;
        self.rest_until = tick + u64::from(t.bomb_lobber.rest_after_burst_ticks);
    }

    /// The hurtbox of the current state; `None` when down.
    pub fn hurtbox(&self, t: &YardTuning) -> Option<Rect> {
        let b = &t.bomb_lobber;
        let bx = match self.state {
            BardState::Down => return None,
            BardState::Tell => &b.hurt_tell,
            BardState::Throw => &b.hurt_swing,
            BardState::Recover => &b.hurt_recover,
            BardState::Hurt => &b.hurt_hurt,
            BardState::Position | BardState::Retreat => &b.hurt_walk,
            _ => &b.hurt_idle,
        };
        Some(world_box(bx, self.x, self.facing, self.foot_y))
    }

    /// The idle body the knock sweeps, the walk is blocked by and the in-view rule reads.
    pub fn idle_body(&self, t: &YardTuning, x: f32) -> Rect {
        world_box(&t.bomb_lobber.hurt_idle, x, self.facing, self.foot_y)
    }

    /// Where a bomb thrown now starts and how fast it goes at `hero_x` (the target's column).
    pub fn launch_at(&self, t: &YardTuning, hero_x: f32) -> BombLaunch {
        let b = &t.bomb_lobber;
        let dir = dir_of(self.facing);
        let x = self.x + dir * f32::from(b.spawn_dx);
        let dx = (hero_x - x) * dir;
        let vx = (dx / b.bomb_flight_s).clamp(b.bomb_vx_min_px_s, b.bomb_vx_max_px_s);
        BombLaunch {
            x,
            y: self.foot_y + f32::from(b.spawn_dy),
            vx: dir * vx,
            vy: b.bomb_vy_px_s,
        }
    }

    /// Whether a throw would still be cancelled by a hit now (before the bomb leaves).
    pub fn throw_pending(&self, t: &YardTuning) -> bool {
        matches!(self.state, BardState::Tell | BardState::Throw)
            && self.attack_tick < t.bomb_lobber.tell_ticks + t.bomb_lobber.swing_ticks - 1
    }

    /// A landed hit or blast (the kicker's credit rides in `landed`). `None`: it takes no hit now.
    pub fn hit(
        &mut self,
        t: &YardTuning,
        tick: u64,
        landed: BardHit,
        out: &mut YardStep,
    ) -> Option<HitOutcome> {
        let b = &t.bomb_lobber;
        let BardHit {
            kind,
            damage,
            way,
            player,
            spec,
        } = landed;
        if !self.alive() {
            return None;
        }
        if kind == HitKind::Swat {
            // A glance: no damage, but it breaks a throw that has not left the hand yet.
            if self.throw_pending(t) {
                self.flinch(b.hurt_ticks);
                return Some(HitOutcome {
                    hp_left: self.hp,
                    defeated: false,
                });
            }
            return None;
        }
        if damage == 0 {
            return None;
        }
        self.hp = self.hp.saturating_sub(damage);
        self.flash_left = b.flash_ticks;
        self.last_hit_tick = tick;
        if self.hp == 0 {
            self.state = BardState::Down;
            self.attack_tick = 0;
            self.knock_left = 0;
            self.knock_dir = 0;
            return Some(HitOutcome {
                hp_left: 0,
                defeated: true,
            });
        }
        out.acts.push(YardAct::Hit {
            hp_left: u8::try_from(self.hp).unwrap_or(u8::MAX),
        });
        if matches!(self.state, BardState::Idle | BardState::Waking) && !self.woke {
            self.woke = true;
            out.acts.push(YardAct::Wake {
                cause: WakeCause::Hit,
            });
        }
        self.flinch(b.hurt_ticks);
        if kind == HitKind::PushKick {
            self.knock_dir = if way >= 0 { 1 } else { -1 };
            self.knock_left = b.hurt_ticks;
            self.credit = Some(KnockCredit { player, spec });
        }
        Some(HitOutcome {
            hp_left: self.hp,
            defeated: false,
        })
    }

    /// Into `Hurt`: any throw that has not left is cancelled (no bomb, no drop), the newest hit wins.
    fn flinch(&mut self, hurt_ticks: u16) {
        self.state = BardState::Hurt;
        self.hurt_left = hurt_ticks;
        self.attack_tick = 0;
        self.knock_dir = 0;
        self.knock_left = 0;
    }

    /// One scene tick.
    pub fn step(&mut self, t: &YardTuning, ctx: &SwarmCtx<'_>, out: &mut YardStep) {
        self.flash_left = self.flash_left.saturating_sub(1);
        match self.state {
            BardState::Down => {}
            BardState::Idle => self.step_idle(t, ctx, out),
            BardState::Waking => {
                self.wait_left = self.wait_left.saturating_sub(1);
                if self.wait_left == 0 {
                    self.state = BardState::Position;
                }
            }
            BardState::Position => self.step_position(t, ctx, out),
            BardState::Retreat => self.step_retreat(t, ctx, out),
            BardState::Tell | BardState::Throw | BardState::Recover => {
                self.step_attack(t, ctx, out);
            }
            BardState::Hurt => self.step_hurt(t, ctx, out),
        }
    }

    fn step_idle(&mut self, t: &YardTuning, ctx: &SwarmCtx<'_>, out: &mut YardStep) {
        let crossed = self
            .trigger_x
            .is_some_and(|tx| ctx.heroes.iter().any(|h| h.present && h.x >= tx));
        if !crossed {
            return;
        }
        self.woke = true;
        self.first_throw_at = ctx.tick + u64::from(t.bomb_lobber.first_throw_delay_ticks);
        out.acts.push(YardAct::Wake {
            cause: WakeCause::Proximity,
        });
        if self.wait_left > 0 {
            self.state = BardState::Waking;
        } else {
            self.state = BardState::Position;
        }
    }

    /// Whether a new tell may start (one live bomb per Bard, the rest after the burst, the first delay).
    fn ready(&self, ctx: &SwarmCtx<'_>) -> bool {
        !self.bomb_live && ctx.tick >= self.rest_until && ctx.tick >= self.first_throw_at
    }

    /// One step of `speed` px away from (`away`) or toward the facing, inside the leash and never through a
    /// solid. Returns whether it moved.
    fn walk(&mut self, t: &YardTuning, ctx: &SwarmCtx<'_>, dir: f32, speed: f32) -> bool {
        let b = &t.bomb_lobber;
        let (lo, hi) = (
            (self.home - f32::from(b.leash_px)).max(ctx.walls.0 + 16.0),
            (self.home + f32::from(b.leash_px)).min(ctx.walls.1 - 16.0),
        );
        let next = (self.x + dir * speed).clamp(lo, hi);
        if next == self.x {
            return false;
        }
        if walk_blocked(self.idle_body(t, next), self.foot_y, ctx.solids) {
            return false;
        }
        self.x = next;
        true
    }

    fn step_position(&mut self, t: &YardTuning, ctx: &SwarmCtx<'_>, out: &mut YardStep) {
        let b = &t.bomb_lobber;
        let Some(hero) = nearest_hero(ctx.heroes, self.x) else {
            self.target = None;
            return;
        };
        self.target = Some(hero.id);
        self.facing = facing_toward(self.facing, self.x, hero.x);
        let gap = front_gap(self.x, self.facing, hero.hurt);
        let toward = dir_of(self.facing);
        // Out of view (ENEMY-AD-SEEN): it walks toward the hero inside the leash and never tells.
        if !body_in_view(self.idle_body(t, self.x), ctx.view_x) {
            self.walk(t, ctx, toward, b.walk_px_tick);
            return;
        }
        if gap < f32::from(b.throw_min_px) {
            self.state = BardState::Retreat;
            self.retreat_left = b.retreat_max_ticks;
            return;
        }
        if gap <= f32::from(b.throw_max_px) && self.ready(ctx) {
            self.begin_tell(ctx, hero.id, out);
            return;
        }
        if gap > f32::from(b.keep_max_px) {
            self.walk(t, ctx, toward, b.walk_px_tick);
        } else if gap < f32::from(b.keep_min_px) {
            self.walk(t, ctx, -toward, b.walk_px_tick);
        }
    }

    fn begin_tell(&mut self, ctx: &SwarmCtx<'_>, target: HeroId, out: &mut YardStep) {
        self.state = BardState::Tell;
        self.attack_tick = 0;
        self.tell_start_tick = ctx.tick;
        self.target = Some(target);
        out.acts.push(YardAct::Tell { target });
        out.tell_started = true;
    }

    fn step_retreat(&mut self, t: &YardTuning, ctx: &SwarmCtx<'_>, out: &mut YardStep) {
        let b = &t.bomb_lobber;
        let Some(hero) = nearest_hero(ctx.heroes, self.x) else {
            self.state = BardState::Position;
            return;
        };
        self.target = Some(hero.id);
        self.facing = facing_toward(self.facing, self.x, hero.x);
        let gap = front_gap(self.x, self.facing, hero.hurt);
        let in_view = body_in_view(self.idle_body(t, self.x), ctx.view_x);
        if gap >= f32::from(b.throw_min_px) || !in_view {
            self.state = BardState::Position;
            return;
        }
        let moved = self.walk(t, ctx, -dir_of(self.facing), b.retreat_px_tick);
        self.retreat_left = self.retreat_left.saturating_sub(1);
        if !moved || self.retreat_left == 0 {
            // Blocked or out of time: it throws anyway (when a throw is allowed), else back to positioning.
            if self.ready(ctx) {
                self.begin_tell(ctx, hero.id, out);
            } else {
                self.state = BardState::Position;
            }
        }
    }

    fn step_attack(&mut self, t: &YardTuning, ctx: &SwarmCtx<'_>, out: &mut YardStep) {
        let b = &t.bomb_lobber;
        self.attack_tick += 1;
        let a = self.attack_tick;
        let swing_end = b.tell_ticks + b.swing_ticks;
        if a == b.tell_ticks {
            self.state = BardState::Throw;
        }
        if a == swing_end - 1 {
            // The last tick of the swing: the bomb leaves the hand.
            let hero_x = self
                .target
                .and_then(|id| ctx.heroes.iter().find(|h| h.id == id && h.present))
                .or_else(|| ctx.heroes.iter().find(|h| h.present))
                .map_or(
                    self.x + dir_of(self.facing) * f32::from(b.keep_min_px),
                    |h| h.x,
                );
            out.throw = Some(self.launch_at(t, hero_x));
            out.acts.push(YardAct::Throw {
                ordinal: self.thrown,
            });
            self.thrown = self.thrown.saturating_add(1);
            self.bomb_live = true;
        }
        if a == swing_end {
            self.state = BardState::Recover;
        }
        if a >= swing_end + b.recover_ticks {
            self.state = BardState::Position;
            self.attack_tick = 0;
        }
    }

    fn step_hurt(&mut self, t: &YardTuning, ctx: &SwarmCtx<'_>, out: &mut YardStep) {
        if self.knock_left > 0 {
            self.knock_step(t, ctx, out);
        }
        self.hurt_left = self.hurt_left.saturating_sub(1);
        if self.hurt_left == 0 && self.alive() {
            self.state = BardState::Position;
            self.knock_left = 0;
            self.knock_dir = 0;
        }
    }

    /// One knock tick: `knock_vx / 60` px, stopped flush by the first solid face the body would cross, which is
    /// a wall impact (spec sections 5.3 and 7.4).
    fn knock_step(&mut self, t: &YardTuning, ctx: &SwarmCtx<'_>, out: &mut YardStep) {
        let b = &t.bomb_lobber;
        let dir = f32::from(self.knock_dir);
        let per_tick = b.knock_vx / 60.0;
        let next = self.x + dir * per_tick;
        let body = self.idle_body(t, self.x);
        let body_next = self.idle_body(t, next);
        let mut stop: Option<f32> = None;
        for s in ctx.solids.iter().filter(|s| s.intact) {
            let r = s.rect;
            if !(r.bottom < body.top() && r.top() > body.bottom) {
                continue;
            }
            if dir > 0.0 {
                if body.right() <= r.left && body_next.right() > r.left {
                    stop = Some(stop.map_or(r.left, |v: f32| v.min(r.left)));
                }
            } else if body.left >= r.right() && body_next.left < r.right() {
                stop = Some(stop.map_or(r.right(), |v: f32| v.max(r.right())));
            }
        }
        let (lo, hi) = (ctx.walls.0, ctx.walls.1);
        if dir > 0.0 && body_next.right() > hi && body.right() <= hi {
            stop = Some(stop.map_or(hi, |v: f32| v.min(hi)));
        } else if dir < 0.0 && body_next.left < lo && body.left >= lo {
            stop = Some(stop.map_or(lo, |v: f32| v.max(lo)));
        }
        match stop {
            None => {
                self.x = next;
                self.knock_left = self.knock_left.saturating_sub(1);
            }
            Some(face) => {
                self.x = if dir > 0.0 {
                    face - (body.right() - self.x)
                } else {
                    face - (body.left - self.x)
                };
                self.knock_left = 0;
                self.knock_dir = 0;
                if per_tick * 60.0 < f32::from(b.wall_impact_min_px_s) {
                    return;
                }
                let credit = self.credit.take();
                let damage = b.wall_impact_damage;
                self.hp = self.hp.saturating_sub(u16::from(damage));
                self.flash_left = b.flash_ticks;
                let defeated = self.hp == 0;
                if defeated {
                    self.state = BardState::Down;
                    self.attack_tick = 0;
                    self.hurt_left = 0;
                } else {
                    out.acts.push(YardAct::Hit {
                        hp_left: u8::try_from(self.hp).unwrap_or(u8::MAX),
                    });
                }
                out.acts.push(YardAct::BardWallImpact {
                    x: face.round() as i32,
                });
                out.wall_impact = Some(BardImpact {
                    x: face,
                    damage,
                    player: credit.map_or(0, |c| c.player),
                    spec: credit.and_then(|c| c.spec),
                    defeated,
                });
            }
        }
    }

    /// Fold the whole state into a state hash.
    pub fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        mix(0x424F_4D42_0001); // "BOMB"
        mix(u64::from(self.index));
        mix(self.state.code());
        mix(u64::from(self.hp));
        mix(self.facing as i64 as u64);
        mix(u64::from(self.x.to_bits()));
        mix(u64::from(self.foot_y.to_bits()));
        mix(u64::from(self.home.to_bits()));
        mix(self.trigger_x.map_or(0, |v| u64::from(v.to_bits()) + 1));
        mix(u64::from(self.wait_left));
        mix(u64::from(self.woke));
        mix(self.first_throw_at);
        mix(self.target.map_or(0, |h| h.index() as u64 + 1));
        mix(u64::from(self.attack_tick));
        mix(self.tell_start_tick);
        mix(u64::from(self.retreat_left));
        mix(u64::from(self.hurt_left));
        mix(self.knock_dir as i64 as u64);
        mix(u64::from(self.knock_left));
        match self.credit {
            Some(c) => {
                mix(1);
                mix(u64::from(c.player));
                mix(c.spec.map_or(0, |s| s.id as u64 + 1));
            }
            None => mix(0),
        }
        mix(u64::from(self.bomb_live));
        mix(self.rest_until);
        mix(u64::from(self.thrown));
        mix(u64::from(self.flash_left));
        mix(self.last_hit_tick);
    }
}

/// The source of a blow of a yard enemy: its base with `index` in the high half.
pub const fn blow_source(base: u32, index: u16) -> u32 {
    base | ((index as u32) << 16)
}

#[cfg(test)]
mod tests;
