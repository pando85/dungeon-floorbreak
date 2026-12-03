//! ENEMY-1: the swarm family of the `warren` room, the pure core
//! (`docs/01-design/floor-01-remaining-enemies.md` sections 1 and 4 to 6, 9 and 14). Bevy-free,
//! deterministic, headless.
//!
//! Four IP-neutral kinds share this module and one tuning file
//! (`assets/data/gameplay/enemy_swarm_v0.json`, FNV-1a pinned, [`TUNING_HASH`]):
//!
//! * `rat` lives in [`crate::rat`] (it shares the tuning, the step context and the acts);
//! * `swarmer` ([`Swarmer`], display "Scatterer"): a 1 HP swarm that breaks and runs on a blast, a wall
//!   impact or a nearby ally's defeat, then regroups (ENEMY-Q3). **No explode-on-death in any form.**
//! * `swarm_guard` ([`Guard`], display "Brood Guardian"): the 6 HP heavy that guards the clutch with an
//!   armored 30 tick shove (ENEMY-Q4). A push kick outside the armor slides it; a solid at the end of
//!   the slide is a wall impact.
//! * `swarm_clutch` ([`Clutch`]): the guarded spawner (ENEMY-Q14), a 3 HP static prop that asks the
//!   scene for one swarmer every 240 ticks while the room has room and the spawn total is under 6.
//!
//! The slot adapters are `combat_scene/swarmer.rs` and `combat_scene/rat.rs`. Everything the scene must
//! decide (the living count that caps the clutch, the scatter fan-out, the separation) is the scene's,
//! never an enemy's (spec section 13).
//!
//! # Coordinates
//!
//! World px, y up, as every slot enemy. Boxes are pivot-relative, x forward (mirrored by the facing), y up
//! from the feet. A tick `a` of the attack clock counts from 0 on the tick a tell starts.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::boss::{HeroBlow, HeroView};
use crate::cf02::BoxPx;
use crate::combat::MoveId;
use crate::donut_mana::content_hash;
use crate::party::HeroId;
use crate::prototype::{Block, Rect};
use crate::scene_enemy::{HitSource, SLOT_ID_MIN};
use crate::slime::{signed_away, world_box};

/// The tuning file, embedded so the binary and the tests read the same bytes.
pub const TUNING_JSON: &str = include_str!("../assets/data/gameplay/enemy_swarm_v0.json");

/// The committed FNV-1a 64 content hash of [`TUNING_JSON`]. Editing the file without updating this
/// value fails [`SwarmTuning::pinned`] and the pin test.
pub const TUNING_HASH: u64 = 0x8460_6829_bce2_ae30;

/// The key of the pin in a session manifest's `content_hashes`.
pub const PIN_KEY: &str = "swarm_tuning";

// ---------------------------------------------------------------- ids and sources

/// The `HeroBlow::source` bases of the three biters (the ASCII "RA", "SW", "GR"); the roster index goes in
/// the high half ([`blow_source`]).
pub const RAT_SOURCE_ID: u32 = 0x5241;
pub const SWARMER_SOURCE_ID: u32 = 0x5357;
pub const GUARD_SOURCE_ID: u32 = 0x4752;

/// The source of a blow of a swarm enemy: its base with `index` in the high half.
pub const fn blow_source(base: u32, index: u16) -> u32 {
    base | ((index as u32) << 16)
}

/// The target id blocks (offsets from [`SLOT_ID_MIN`], spec section 1): rat, roster swarmer, clutch spawns
/// (`+ 8 * clutch_index + ordinal`), guard, clutch, and the Bard and the Chopper of ENEMY-2.
pub const RAT_ID_BASE: u32 = SLOT_ID_MIN + 0x600;
pub const SWARMER_ID_BASE: u32 = SLOT_ID_MIN + 0x640;
pub const SPAWN_ID_BASE: u32 = SLOT_ID_MIN + 0x680;
pub const GUARD_ID_BASE: u32 = SLOT_ID_MIN + 0x6C0;
pub const CLUTCH_ID_BASE: u32 = SLOT_ID_MIN + 0x6E0;
/// The first id past the warren's blocks (the Bard's block begins at `+ 0x700`).
pub const ID_BLOCK_END: u32 = SLOT_ID_MIN + 0x700;
/// A spawn block row: one clutch has up to this many spawn ordinals.
pub const SPAWN_ROW: u32 = 8;

/// The four kinds of the warren.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SwarmKind {
    Rat,
    Swarmer,
    Guard,
    Clutch,
}

impl SwarmKind {
    pub const ALL: [Self; 4] = [Self::Rat, Self::Swarmer, Self::Guard, Self::Clutch];

    /// The sidecar roster kind and the registry key.
    pub const fn kind_name(self) -> &'static str {
        match self {
            Self::Rat => "rat",
            Self::Swarmer => "swarmer",
            Self::Guard => "swarm_guard",
            Self::Clutch => "swarm_clutch",
        }
    }

    pub fn from_kind(kind: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.kind_name() == kind)
    }

    /// The target id of the roster entry at `index`.
    pub const fn target_id(self, index: usize) -> u32 {
        let base = match self {
            Self::Rat => RAT_ID_BASE,
            Self::Swarmer => SWARMER_ID_BASE,
            Self::Guard => GUARD_ID_BASE,
            Self::Clutch => CLUTCH_ID_BASE,
        };
        base + index as u32
    }

    const fn code(self) -> u64 {
        match self {
            Self::Rat => 1,
            Self::Swarmer => 2,
            Self::Guard => 3,
            Self::Clutch => 4,
        }
    }
}

/// The slot target id of a roster entry of a swarm kind, `None` for any other kind.
pub fn roster_target(entry: &crate::encounter::RosterEntry, index: usize) -> Option<u32> {
    entry.kind.swarm().map(|k| k.target_id(index))
}

/// The target id of the swarmer a clutch spawns: `+0x680 + 8 * clutch_index + ordinal`.
pub const fn spawn_id(clutch_index: u8, ordinal: u8) -> u32 {
    SPAWN_ID_BASE + SPAWN_ROW * clutch_index as u32 + ordinal as u32
}

/// Whether `id` is in a warren block.
pub const fn is_swarm_id(id: u32) -> bool {
    id >= RAT_ID_BASE && id < ID_BLOCK_END
}

// ---------------------------------------------------------------- the data

/// A tuning file error. A field error names the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwarmTuningError {
    Parse(String),
    Field { field: String, reason: String },
    HashMismatch { expected: u64, actual: u64 },
}

impl core::fmt::Display for SwarmTuningError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Parse(msg) => write!(f, "swarm tuning: {msg}"),
            Self::Field { field, reason } => write!(f, "swarm tuning: field `{field}`: {reason}"),
            Self::HashMismatch { expected, actual } => write!(
                f,
                "swarm tuning hash {actual:#018x} is not the pinned {expected:#018x}"
            ),
        }
    }
}

impl std::error::Error for SwarmTuningError {}

fn bad(field: &str, reason: &str) -> Result<(), SwarmTuningError> {
    Err(SwarmTuningError::Field {
        field: field.to_owned(),
        reason: reason.to_owned(),
    })
}

fn in_range(field: &str, value: u32, lo: u32, hi: u32) -> Result<(), SwarmTuningError> {
    if value < lo || value > hi {
        return bad(field, &format!("must be {lo}..={hi}, not {value}"));
    }
    Ok(())
}

fn valid_box(field: &str, b: &BoxPx) -> Result<(), SwarmTuningError> {
    if b.x0 >= b.x1 || b.y0 >= b.y1 {
        return bad(field, "needs x0 < x1 and y0 < y1");
    }
    Ok(())
}

fn speed(field: &str, v: f32) -> Result<(), SwarmTuningError> {
    if !(v > 0.0 && v <= 4.0) {
        return bad(field, "must be in (0, 4]");
    }
    Ok(())
}

/// The rat's values (`rat`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RatTuning {
    pub display_name: String,
    pub hp: u16,
    pub walk_px_tick: f32,
    pub leash_px: u16,
    pub stop_px: u16,
    pub tell_range_px: u16,
    pub tell_ticks: u16,
    pub strike_start: u16,
    pub strike_end: u16,
    pub attack_total_ticks: u16,
    /// The pivot's step at the start of the lunge's three frames (frames 11, 12 and 13).
    pub lunge_dx_px: [i16; 3],
    pub skitter_px: u16,
    pub cooldown_ticks: u16,
    pub bite_damage: u8,
    pub knock_vx: f32,
    pub knock_vy: f32,
    pub swat_stun_ticks: u16,
    pub swat_knock_vx: f32,
    /// The swat's knock lasts this many of the stun's first ticks (the two hurt frames).
    pub swat_knock_ticks: u16,
    /// A walking enemy stays this far inside the room's walls.
    pub wall_margin_px: u16,
    pub hitbox: BoxPx,
    pub hurt_idle: BoxPx,
    pub hurt_walk: BoxPx,
    pub hurt_tell: BoxPx,
    pub hurt_lunge: BoxPx,
    pub hurt_stun: BoxPx,
}

/// The swarmer's values (`swarmer`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwarmerTuning {
    pub display_name: String,
    pub hp: u16,
    pub walk_px_tick: f32,
    pub flee_px_tick: f32,
    pub leash_px: u16,
    pub separation_px: u16,
    pub tell_range_px: u16,
    pub tell_ticks: u16,
    pub strike_start: u16,
    pub strike_end: u16,
    pub attack_total_ticks: u16,
    pub dash_px: i16,
    pub cooldown_ticks: u16,
    pub bite_damage: u8,
    pub knock_vx: f32,
    pub knock_vy: f32,
    pub scatter_ticks: u16,
    pub regroup_ticks_max: u16,
    pub regroup_arrive_px: u16,
    pub scatter_blast_extra_px: u16,
    pub scatter_slam_px: u16,
    pub scatter_ally_px: u16,
    pub spawn_grace_ticks: u16,
    pub emerge_ticks: u16,
    pub swat_stun_ticks: u16,
    pub swat_knock_vx: f32,
    /// The swat's knock lasts this many of the stun's first ticks (the two hurt frames).
    pub swat_knock_ticks: u16,
    /// A walking enemy stays this far inside the room's walls.
    pub wall_margin_px: u16,
    pub hitbox: BoxPx,
    pub hurt_idle: BoxPx,
    pub hurt_walk: BoxPx,
    pub hurt_recover: BoxPx,
    pub hurt_tell: BoxPx,
}

/// The guard's values (`swarm_guard`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardTuning {
    pub display_name: String,
    pub hp: u16,
    pub walk_px_tick: f32,
    pub zone_left_px: i32,
    pub zone_right_px: i32,
    pub alert_px: u16,
    pub priority_px: u16,
    pub home_hold_px: u16,
    pub tell_range_px: u16,
    pub tell_ticks: u16,
    pub dash_ticks: u16,
    pub impact_ticks: u16,
    pub recover_ticks: u16,
    /// The hurtbox's shift in the facing direction on the dash, impact and recovery frames.
    pub dash_dx_px: [i16; 3],
    pub strike_start: u16,
    pub strike_end: u16,
    pub attack_total_ticks: u16,
    pub rest_ticks: u16,
    pub hurt_ticks: u16,
    pub flash_ticks: u16,
    pub shove_damage: u8,
    pub knock_vx: f32,
    pub knock_vy: f32,
    pub kick_knock_px: u16,
    pub kick_knock_ticks: u16,
    pub wall_impact_damage: u8,
    pub wall_impact_min_px_s: u16,
    pub hitbox: BoxPx,
    pub hurt_idle: BoxPx,
    pub hurt_walk: BoxPx,
    pub hurt_recover: BoxPx,
    pub hurt_rest: BoxPx,
    pub hurt_hurt: BoxPx,
    pub hurt_tell: BoxPx,
}

/// The clutch's values (`swarm_clutch`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClutchTuning {
    pub display_name: String,
    pub hp: u16,
    pub hurt_intact: BoxPx,
    pub hurt_damaged: BoxPx,
    pub spawn_period_ticks: u16,
    pub spawn_total_cap: u8,
    pub spawn_dx_px: i16,
    /// The break's own scatter radius: every swarmer within it scatters when the clutch is defeated.
    pub break_scatter_radius_px: u16,
    pub hit_flash_ticks: u16,
}

/// `enemy_swarm_v0.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwarmTuning {
    pub schema_version: u32,
    pub rat: RatTuning,
    pub swarmer: SwarmerTuning,
    pub swarm_guard: GuardTuning,
    pub swarm_clutch: ClutchTuning,
}

impl SwarmTuning {
    /// Parse and validate.
    pub fn from_json(text: &str) -> Result<Self, SwarmTuningError> {
        let tuning: Self =
            serde_json::from_str(text).map_err(|err| SwarmTuningError::Parse(err.to_string()))?;
        tuning.validate()?;
        Ok(tuning)
    }

    /// Parse the embedded file and require the pinned content hash.
    pub fn pinned() -> Result<Self, SwarmTuningError> {
        Self::from_json_pinned(TUNING_JSON, TUNING_HASH)
    }

    /// Parse `text` and require its content hash to equal `expected`.
    pub fn from_json_pinned(text: &str, expected: u64) -> Result<Self, SwarmTuningError> {
        let actual = content_hash(text);
        if actual != expected {
            return Err(SwarmTuningError::HashMismatch { expected, actual });
        }
        Self::from_json(text)
    }

    /// The pinned tuning: one shared static.
    pub fn active() -> &'static Self {
        static ACTIVE: OnceLock<SwarmTuning> = OnceLock::new();
        ACTIVE.get_or_init(|| Self::pinned().expect("the embedded swarm data is pinned and valid"))
    }

    fn validate(&self) -> Result<(), SwarmTuningError> {
        if self.schema_version != 1 {
            return bad("schema_version", "must be 1");
        }
        let r = &self.rat;
        in_range("rat.hp", u32::from(r.hp), 1, 8)?;
        speed("rat.walk_px_tick", r.walk_px_tick)?;
        in_range("rat.leash_px", u32::from(r.leash_px), 16, 512)?;
        in_range("rat.tell_ticks", u32::from(r.tell_ticks), 1, 120)?;
        if !(r.tell_ticks <= r.strike_start
            && r.strike_start <= r.strike_end
            && r.strike_end < r.attack_total_ticks)
        {
            return bad(
                "rat.strike_start",
                "tell <= strike_start <= strike_end < total",
            );
        }
        in_range("rat.bite_damage", u32::from(r.bite_damage), 1, 4)?;
        in_range(
            "rat.swat_knock_ticks",
            u32::from(r.swat_knock_ticks),
            1,
            u32::from(r.swat_stun_ticks),
        )?;
        in_range("rat.wall_margin_px", u32::from(r.wall_margin_px), 0, 64)?;
        for (key, b) in [
            ("hitbox", &r.hitbox),
            ("hurt_idle", &r.hurt_idle),
            ("hurt_walk", &r.hurt_walk),
            ("hurt_tell", &r.hurt_tell),
            ("hurt_lunge", &r.hurt_lunge),
            ("hurt_stun", &r.hurt_stun),
        ] {
            valid_box(&format!("rat.{key}"), b)?;
        }
        let s = &self.swarmer;
        in_range("swarmer.hp", u32::from(s.hp), 1, 8)?;
        speed("swarmer.walk_px_tick", s.walk_px_tick)?;
        speed("swarmer.flee_px_tick", s.flee_px_tick)?;
        in_range("swarmer.tell_ticks", u32::from(s.tell_ticks), 1, 120)?;
        if !(s.tell_ticks <= s.strike_start
            && s.strike_start <= s.strike_end
            && s.strike_end < s.attack_total_ticks)
        {
            return bad(
                "swarmer.strike_start",
                "tell <= strike_start <= strike_end < total",
            );
        }
        in_range("swarmer.scatter_ticks", u32::from(s.scatter_ticks), 1, 600)?;
        in_range(
            "swarmer.swat_knock_ticks",
            u32::from(s.swat_knock_ticks),
            1,
            u32::from(s.swat_stun_ticks),
        )?;
        in_range("swarmer.wall_margin_px", u32::from(s.wall_margin_px), 0, 64)?;
        in_range(
            "swarmer.regroup_ticks_max",
            u32::from(s.regroup_ticks_max),
            1,
            600,
        )?;
        in_range("swarmer.bite_damage", u32::from(s.bite_damage), 1, 4)?;
        for (key, b) in [
            ("hitbox", &s.hitbox),
            ("hurt_idle", &s.hurt_idle),
            ("hurt_walk", &s.hurt_walk),
            ("hurt_recover", &s.hurt_recover),
            ("hurt_tell", &s.hurt_tell),
        ] {
            valid_box(&format!("swarmer.{key}"), b)?;
        }
        let g = &self.swarm_guard;
        in_range("swarm_guard.hp", u32::from(g.hp), 1, 12)?;
        speed("swarm_guard.walk_px_tick", g.walk_px_tick)?;
        if g.zone_left_px >= g.zone_right_px {
            return bad("swarm_guard.zone_left_px", "must be left of zone_right_px");
        }
        if g.dash_ticks + g.impact_ticks + g.recover_ticks + g.tell_ticks != g.attack_total_ticks {
            return bad(
                "swarm_guard.attack_total_ticks",
                "must be tell + dash + impact + recover",
            );
        }
        if g.strike_start != g.tell_ticks + g.dash_ticks
            || g.strike_end + 1 != g.strike_start + g.impact_ticks
        {
            return bad(
                "swarm_guard.strike_start",
                "must open after the dash for the impact ticks",
            );
        }
        in_range("swarm_guard.shove_damage", u32::from(g.shove_damage), 1, 4)?;
        in_range(
            "swarm_guard.kick_knock_ticks",
            u32::from(g.kick_knock_ticks),
            1,
            120,
        )?;
        for (key, b) in [
            ("hitbox", &g.hitbox),
            ("hurt_idle", &g.hurt_idle),
            ("hurt_walk", &g.hurt_walk),
            ("hurt_recover", &g.hurt_recover),
            ("hurt_rest", &g.hurt_rest),
            ("hurt_hurt", &g.hurt_hurt),
            ("hurt_tell", &g.hurt_tell),
        ] {
            valid_box(&format!("swarm_guard.{key}"), b)?;
        }
        let c = &self.swarm_clutch;
        in_range("swarm_clutch.hp", u32::from(c.hp), 1, 8)?;
        in_range(
            "swarm_clutch.spawn_period_ticks",
            u32::from(c.spawn_period_ticks),
            1,
            1200,
        )?;
        in_range(
            "swarm_clutch.spawn_total_cap",
            u32::from(c.spawn_total_cap),
            1,
            SPAWN_ROW,
        )?;
        in_range(
            "swarm_clutch.break_scatter_radius_px",
            u32::from(c.break_scatter_radius_px),
            16,
            512,
        )?;
        valid_box("swarm_clutch.hurt_intact", &c.hurt_intact)?;
        valid_box("swarm_clutch.hurt_damaged", &c.hurt_damaged)?;
        Ok(())
    }
}

// ----------------------------------------------------------------- events

/// Why a swarm enemy woke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeCause {
    /// A hero crossed the roster `trigger_x`.
    Proximity,
    /// A hit reached it while it slept.
    Hit,
}

/// The sub-events of `CombatEvent::Swarm`. Codes are appended and hashed like every combat event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwarmAct {
    /// Code 1.
    Wake { cause: WakeCause },
    /// Code 2: a tell started and committed.
    Tell { target: HeroId },
    /// Code 3: the first blow of the attack landed.
    Strike,
    /// Code 4: a swarmer began to scatter (`from_x` is the stimulus x, whole px).
    Scatter { from_x: i32 },
    /// Code 5: a swarmer finished scattering and walks back.
    Regroup,
    /// Code 6: a swat stunned it.
    Stun,
    /// Code 7: a non lethal hit on the guard or the clutch (`hp_left`).
    Hit { hp_left: u8 },
    /// Code 8: the guard's slide met a solid face at `x` (whole px).
    GuardWallImpact { x: i32 },
    /// Code 9: the clutch pushed swarmer `ordinal` into the room.
    ClutchSpawn { ordinal: u8 },
}

impl SwarmAct {
    pub const fn code(self) -> u64 {
        match self {
            Self::Wake { .. } => 1,
            Self::Tell { .. } => 2,
            Self::Strike => 3,
            Self::Scatter { .. } => 4,
            Self::Regroup => 5,
            Self::Stun => 6,
            Self::Hit { .. } => 7,
            Self::GuardWallImpact { .. } => 8,
            Self::ClutchSpawn { .. } => 9,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Wake { .. } => "wake",
            Self::Tell { .. } => "tell",
            Self::Strike => "strike",
            Self::Scatter { .. } => "scatter",
            Self::Regroup => "regroup",
            Self::Stun => "stun",
            Self::Hit { .. } => "hit",
            Self::GuardWallImpact { .. } => "swarm_guard_wall_impact",
            Self::ClutchSpawn { .. } => "clutch_spawn",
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
            Self::Tell { target } => format!("target={}", target.index()),
            Self::Scatter { from_x } => format!("from_x={from_x}"),
            Self::Hit { hp_left } => format!("hp_left={hp_left}"),
            Self::GuardWallImpact { x } => format!("x={x}"),
            Self::ClutchSpawn { ordinal } => format!("ordinal={ordinal}"),
            _ => String::new(),
        }
    }

    pub fn mix_into(self, mix: &mut dyn FnMut(u64)) {
        mix(self.code());
        match self {
            Self::Wake { cause } => mix(cause as u64),
            Self::Tell { target } => mix(target.index() as u64),
            Self::Scatter { from_x } => mix(from_x as i64 as u64),
            Self::Hit { hp_left } => mix(u64::from(hp_left)),
            Self::GuardWallImpact { x } => mix(x as i64 as u64),
            Self::ClutchSpawn { ordinal } => mix(u64::from(ordinal)),
            _ => {}
        }
    }
}

// ----------------------------------------------------------------- the step

/// What the scene tells a swarm enemy each tick.
#[derive(Debug, Clone, Copy)]
pub struct SwarmCtx<'a> {
    pub tick: u64,
    pub heroes: &'a [HeroView; 2],
    pub solids: &'a [Block],
    /// The room's walkable x range.
    pub walls: (f32, f32),
    /// The simulation camera's horizontal view `[left, right]` (ENEMY-AD-SEEN).
    pub view_x: (f32, f32),
    /// The attack token pool has a free token and the tell spacing allows a tell now.
    pub token_free: bool,
}

/// What one step asks the scene to do.
#[derive(Debug, Clone, Default)]
pub struct SwarmStep {
    pub acts: Vec<SwarmAct>,
    pub blows: Vec<HeroBlow>,
    /// The enemy began a tell on this tick and took an attack token.
    pub tell_started: bool,
    /// The guard's slide met a solid: the damage it took, the kicker credit and the spec of the kick.
    pub wall_impact: Option<WallImpact>,
}

/// A wall impact of the guard (the scene scatters the swarm around `x`).
#[derive(Debug, Clone, Copy)]
pub struct WallImpact {
    pub x: f32,
    pub damage: u8,
    pub player: u32,
    pub spec: Option<&'static crate::combat::MoveSpec>,
    pub defeated: bool,
}

/// What kind of landed hit it was, from the slot's [`HitSource`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    /// A melee move of Carl (any but the push kick).
    Melee,
    /// Carl's push kick (the guard slides on it).
    PushKick,
    /// Donut's swat (a glance, damage 0).
    Swat,
    /// Donut's pounce.
    Pounce,
    /// Donut's Magic Missile.
    Missile,
    /// A blast (the damage is the profile's boss damage).
    Blast,
}

impl HitKind {
    pub fn of(source: HitSource) -> Self {
        match source {
            HitSource::CarlMelee(MoveId::PushKick) => Self::PushKick,
            HitSource::CarlMelee(_) => Self::Melee,
            HitSource::DonutSwat => Self::Swat,
            HitSource::DonutPounce => Self::Pounce,
            HitSource::MagicMissile => Self::Missile,
        }
    }
}

/// What the scene's scatter hook did to a swarmer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scattered {
    /// It runs now (the scene logs the act).
    Started,
    /// Its strike is committed: it scatters when the strike ends (it logs the act then).
    Deferred,
    /// It does not react (asleep, stunned, down, emerging).
    Ignored,
}

/// What a hit did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitOutcome {
    pub hp_left: u16,
    pub defeated: bool,
}

// --------------------------------------------------------- shared helpers

/// The nearest present hero to `x` by pivot distance, ties to Carl (spec section 3.2).
pub fn nearest_hero(heroes: &[HeroView; 2], x: f32) -> Option<HeroView> {
    heroes
        .iter()
        .filter(|h| h.present)
        .min_by(|a, b| {
            (a.x - x)
                .abs()
                .total_cmp(&(b.x - x).abs())
                .then(a.id.index().cmp(&b.id.index()))
        })
        .copied()
}

/// The front gap (spec section 1): the horizontal distance from the pivot to the hero's near hurtbox edge,
/// along the facing; negative when the edge is behind the pivot.
pub fn front_gap(x: f32, facing: i8, hurt: Rect) -> f32 {
    if facing >= 0 {
        hurt.left - x
    } else {
        x - hurt.right()
    }
}

/// The ENEMY-AD-SEEN rule: the idle hurtbox lies fully inside the view.
pub fn body_in_view(body: Rect, view_x: (f32, f32)) -> bool {
    body.left >= view_x.0 && body.right() <= view_x.1
}

/// Whether a standing solid blocks a walking body at `next` (the small ones that stand on the floor included).
pub fn walk_blocked(body: Rect, floor_y: f32, solids: &[Block]) -> bool {
    solids
        .iter()
        .any(|s| s.intact && s.rect.top() > floor_y + 0.5 && body.overlaps(s.rect))
}

fn dir_of(facing: i8) -> f32 {
    if facing >= 0 { 1.0 } else { -1.0 }
}

/// Face `x` toward `to` (keeps the facing when equal).
fn facing_toward(facing: i8, x: f32, to: f32) -> i8 {
    if to > x {
        1
    } else if to < x {
        -1
    } else {
        facing
    }
}

// =================================================================== swarmer

/// The swarmer's states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwarmerState {
    /// Before the trigger (or back home after a Regroup that ended at home: see `woke`).
    Idle,
    /// The trigger fired; the roster delay counts down.
    Waking,
    /// A clutch spawn rising out of the egg (frame 3 held).
    Emerge,
    Hunt,
    Tell,
    Strike,
    Scatter,
    Regroup,
    Stun,
    Down,
}

impl SwarmerState {
    const fn code(self) -> u64 {
        match self {
            Self::Idle => 1,
            Self::Waking => 2,
            Self::Emerge => 3,
            Self::Hunt => 4,
            Self::Tell => 5,
            Self::Strike => 6,
            Self::Scatter => 7,
            Self::Regroup => 8,
            Self::Stun => 9,
            Self::Down => 10,
        }
    }
}

/// Where and how a swarmer spawns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwarmerSpawn {
    /// The roster index (a roster swarmer) or `spawn_id` ordinal key (a clutch spawn) the blow source carries.
    pub source_index: u16,
    pub x: f32,
    pub floor_y: f32,
    /// The leash and regroup column: the clutch x of a spawn, the roster `home` otherwise.
    pub home: f32,
    pub trigger_x: Option<f32>,
    pub delay_ticks: u32,
    pub facing: i8,
    /// A clutch spawn: it starts in [`SwarmerState::Emerge`] and holds its first tell for the grace.
    pub emerging: bool,
}

/// One swarmer.
#[derive(Debug, Clone)]
pub struct Swarmer {
    source_index: u16,
    pub x: f32,
    pub foot_y: f32,
    pub facing: i8,
    pub state: SwarmerState,
    pub hp: u16,
    home: f32,
    trigger_x: Option<f32>,
    wait_left: u32,
    /// It has woken once (a woken swarmer never goes back to waiting for the trigger).
    woke: bool,
    /// Born of a clutch.
    spawned: bool,
    target: Option<HeroId>,
    attack_tick: u16,
    tell_start_tick: u64,
    cooldown_left: u16,
    grace_left: u16,
    /// Emerge, Scatter, Regroup or Stun ticks left.
    timer: u16,
    /// +1 / -1: the way a scatter runs.
    scatter_dir: i8,
    /// A stimulus that arrived after the strike was committed: it scatters when the strike ends.
    pending_scatter: Option<i32>,
    /// A swat to flip away from the nearest hero on the next step.
    stun_pending: bool,
    hit_mask: u8,
    struck: bool,
    /// The x at the start of the step (the scene's separation undoes a step into a neighbour). Not hashed.
    prev_x: f32,
}

impl Swarmer {
    pub fn new(t: &SwarmTuning, s: &SwarmerSpawn) -> Self {
        let sp = &t.swarmer;
        Self {
            source_index: s.source_index,
            x: s.x,
            foot_y: s.floor_y,
            facing: s.facing,
            state: if s.emerging {
                SwarmerState::Emerge
            } else {
                SwarmerState::Idle
            },
            hp: sp.hp,
            home: s.home,
            trigger_x: s.trigger_x,
            wait_left: s.delay_ticks,
            woke: s.emerging,
            spawned: s.emerging,
            target: None,
            attack_tick: 0,
            tell_start_tick: 0,
            cooldown_left: 0,
            grace_left: if s.emerging { sp.spawn_grace_ticks } else { 0 },
            timer: if s.emerging { sp.emerge_ticks } else { 0 },
            scatter_dir: 1,
            pending_scatter: None,
            stun_pending: false,
            hit_mask: 0,
            struck: false,
            prev_x: s.x,
        }
    }

    pub fn alive(&self) -> bool {
        self.state != SwarmerState::Down
    }

    /// Woken and alive: counts against the room's living cap.
    pub fn awake(&self) -> bool {
        self.alive() && self.woke
    }

    pub const fn spawned(&self) -> bool {
        self.spawned
    }

    pub const fn home(&self) -> f32 {
        self.home
    }

    pub const fn attack_tick(&self) -> u16 {
        self.attack_tick
    }

    pub const fn tell_start_tick(&self) -> u64 {
        self.tell_start_tick
    }

    pub const fn timer(&self) -> u16 {
        self.timer
    }

    pub const fn prev_x(&self) -> f32 {
        self.prev_x
    }

    /// The attack holds a token from the tell's first tick to the end of the strike.
    pub fn holds_token(&self) -> bool {
        matches!(self.state, SwarmerState::Tell | SwarmerState::Strike)
    }

    /// Whether it walks (Hunt, Regroup) and so keeps its separation.
    pub fn is_walker(&self) -> bool {
        matches!(self.state, SwarmerState::Hunt | SwarmerState::Regroup)
    }

    /// A step into a neighbour is undone by the scene.
    pub fn hold_at(&mut self, x: f32) {
        self.x = x;
    }

    /// Fixture hook: the swarmer woken and hunting at `x` facing `facing` (a state a scripted fixture needs
    /// without waiting out a trigger).
    #[must_use]
    pub fn hunting_at(mut self, x: f32, facing: i8) -> Self {
        self.x = x;
        self.prev_x = x;
        self.facing = facing;
        self.woke = true;
        self.state = SwarmerState::Hunt;
        self.wait_left = 0;
        self
    }

    /// The hurtbox of the current state; `None` when down.
    pub fn hurtbox(&self, t: &SwarmTuning) -> Option<Rect> {
        let sp = &t.swarmer;
        let b = match self.state {
            SwarmerState::Down => return None,
            SwarmerState::Tell => &sp.hurt_tell,
            SwarmerState::Strike => &sp.hurt_recover,
            SwarmerState::Hunt | SwarmerState::Scatter | SwarmerState::Regroup => &sp.hurt_walk,
            _ => &sp.hurt_idle,
        };
        Some(world_box(b, self.x, self.facing, self.foot_y))
    }

    fn idle_body(&self, t: &SwarmTuning, x: f32) -> Rect {
        world_box(&t.swarmer.hurt_idle, x, self.facing, self.foot_y)
    }

    /// The bite box on a live tick (post dash), `None` otherwise.
    pub fn live_hitbox(&self, t: &SwarmTuning) -> Option<Rect> {
        let sp = &t.swarmer;
        (self.state == SwarmerState::Strike
            && self.attack_tick >= sp.strike_start
            && self.attack_tick <= sp.strike_end)
            .then(|| world_box(&sp.hitbox, self.x, self.facing, self.foot_y))
    }

    /// A landed hit. `None`: it takes no hit now (down).
    pub fn hit(&mut self, t: &SwarmTuning, kind: HitKind, damage: u16) -> Option<HitOutcome> {
        if !self.alive() {
            return None;
        }
        if kind == HitKind::Swat {
            if matches!(self.state, SwarmerState::Stun) {
                return None;
            }
            self.begin_stun(t);
            return Some(HitOutcome {
                hp_left: self.hp,
                defeated: false,
            });
        }
        if damage == 0 {
            return None;
        }
        self.hp = self.hp.saturating_sub(damage);
        if self.hp == 0 {
            self.state = SwarmerState::Down;
            self.timer = 0;
            self.attack_tick = 0;
            return Some(HitOutcome {
                hp_left: 0,
                defeated: true,
            });
        }
        Some(HitOutcome {
            hp_left: self.hp,
            defeated: false,
        })
    }

    fn begin_stun(&mut self, t: &SwarmTuning) {
        self.state = SwarmerState::Stun;
        self.timer = t.swarmer.swat_stun_ticks;
        self.attack_tick = 0;
        self.stun_pending = true;
        self.woke = true;
        self.pending_scatter = None;
    }

    /// The scene's scatter hook: a blast, a wall impact or an ally's defeat reached it (spec section 4.2).
    pub fn scatter(
        &mut self,
        t: &SwarmTuning,
        from_x: f32,
        nearest_hero_x: Option<f32>,
    ) -> Scattered {
        let sp = &t.swarmer;
        match self.state {
            SwarmerState::Down | SwarmerState::Stun | SwarmerState::Emerge => Scattered::Ignored,
            SwarmerState::Idle if !self.woke => Scattered::Ignored,
            SwarmerState::Strike if self.attack_tick >= sp.strike_start => {
                self.pending_scatter = Some(from_x as i32);
                Scattered::Deferred
            }
            _ => {
                self.start_scatter(t, from_x, nearest_hero_x);
                Scattered::Started
            }
        }
    }

    fn start_scatter(&mut self, t: &SwarmTuning, from_x: f32, nearest_hero_x: Option<f32>) {
        self.scatter_dir = if self.x > from_x {
            1
        } else if self.x < from_x {
            -1
        } else {
            nearest_hero_x.map_or(1, |hx| {
                if signed_away(self.x, hx, 1.0) > 0.0 {
                    1
                } else {
                    -1
                }
            })
        };
        self.facing = self.scatter_dir;
        self.state = SwarmerState::Scatter;
        self.timer = t.swarmer.scatter_ticks;
        self.attack_tick = 0;
        self.pending_scatter = None;
    }

    /// One scene tick.
    pub fn step(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        self.prev_x = self.x;
        let sp = &t.swarmer;
        self.cooldown_left = self.cooldown_left.saturating_sub(1);
        self.grace_left = self.grace_left.saturating_sub(1);
        match self.state {
            SwarmerState::Down => {}
            SwarmerState::Idle if self.woke => self.step_idle_woken(t, ctx),
            SwarmerState::Idle => self.step_idle(ctx, out),
            SwarmerState::Waking => {
                self.wait_left = self.wait_left.saturating_sub(1);
                if self.wait_left == 0 {
                    self.state = SwarmerState::Hunt;
                }
            }
            SwarmerState::Emerge => {
                self.timer = self.timer.saturating_sub(1);
                if self.timer == 0 {
                    self.state = SwarmerState::Hunt;
                }
            }
            SwarmerState::Hunt => self.step_hunt(t, ctx, out),
            SwarmerState::Tell | SwarmerState::Strike => self.step_attack(t, ctx, out),
            SwarmerState::Scatter => {
                let next = self.x + f32::from(self.scatter_dir) * sp.flee_px_tick;
                self.move_to(t, ctx, next);
                self.timer = self.timer.saturating_sub(1);
                if self.timer == 0 {
                    self.state = SwarmerState::Regroup;
                    self.timer = sp.regroup_ticks_max;
                    out.acts.push(SwarmAct::Regroup);
                }
            }
            SwarmerState::Regroup => {
                let dx = self.home - self.x;
                if dx.abs() > f32::from(sp.regroup_arrive_px) {
                    self.facing = facing_toward(self.facing, self.x, self.home);
                    let next = self.x + dx.signum() * sp.walk_px_tick;
                    self.move_to(t, ctx, next);
                }
                self.timer = self.timer.saturating_sub(1);
                if self.timer == 0 || (self.home - self.x).abs() <= f32::from(sp.regroup_arrive_px)
                {
                    self.state = SwarmerState::Hunt;
                    self.timer = 0;
                }
            }
            SwarmerState::Stun => {
                if self.stun_pending {
                    self.stun_pending = false;
                    // Flip away from the nearest hero: a knock over the first `swat_knock_ticks`.
                    let away = nearest_hero(ctx.heroes, self.x)
                        .map_or(-dir_of(self.facing), |h| signed_away(self.x, h.x, 1.0));
                    self.scatter_dir = if away >= 0.0 { 1 } else { -1 };
                }
                let used = sp.swat_stun_ticks - self.timer;
                if used < sp.swat_knock_ticks {
                    let next = self.x + f32::from(self.scatter_dir) * sp.swat_knock_vx / 60.0;
                    self.move_to(t, ctx, next);
                }
                self.timer = self.timer.saturating_sub(1);
                if self.timer == 0 {
                    self.state = SwarmerState::Hunt;
                }
            }
        }
    }

    fn move_to(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, next: f32) {
        let margin = f32::from(t.swarmer.wall_margin_px);
        let next = next.clamp(ctx.walls.0 + margin, ctx.walls.1 - margin);
        if next == self.x {
            return;
        }
        let body = self.idle_body(t, next);
        if walk_blocked(body, self.foot_y, ctx.solids) {
            return;
        }
        self.x = next;
    }

    fn step_idle(&mut self, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let crossed = self
            .trigger_x
            .is_some_and(|tx| ctx.heroes.iter().any(|h| h.present && h.x >= tx));
        if !crossed {
            return;
        }
        self.woke = true;
        out.acts.push(SwarmAct::Wake {
            cause: WakeCause::Proximity,
        });
        if self.wait_left > 0 {
            self.state = SwarmerState::Waking;
        } else {
            self.state = SwarmerState::Hunt;
        }
    }

    fn step_idle_woken(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>) {
        let _ = t;
        if nearest_hero(ctx.heroes, self.x).is_some() {
            self.state = SwarmerState::Hunt;
        }
    }

    fn step_hunt(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let sp = &t.swarmer;
        if (self.x - self.home).abs() > f32::from(sp.leash_px) {
            self.state = SwarmerState::Regroup;
            self.timer = sp.regroup_ticks_max;
            return;
        }
        let Some(hero) = nearest_hero(ctx.heroes, self.x) else {
            self.target = None;
            return;
        };
        self.target = Some(hero.id);
        self.facing = facing_toward(self.facing, self.x, hero.x);
        let gap = front_gap(self.x, self.facing, hero.hurt);
        if gap <= f32::from(sp.tell_range_px) {
            let in_view = body_in_view(self.idle_body(t, self.x), ctx.view_x);
            if hero.grounded
                && self.cooldown_left == 0
                && self.grace_left == 0
                && ctx.token_free
                && in_view
            {
                self.begin_tell(ctx, hero.id, out);
            }
            return;
        }
        let next = self.x + dir_of(self.facing) * sp.walk_px_tick;
        self.move_to(t, ctx, next);
    }

    fn begin_tell(&mut self, ctx: &SwarmCtx<'_>, target: HeroId, out: &mut SwarmStep) {
        self.state = SwarmerState::Tell;
        self.attack_tick = 0;
        self.tell_start_tick = ctx.tick;
        self.hit_mask = 0;
        self.struck = false;
        self.target = Some(target);
        out.acts.push(SwarmAct::Tell { target });
        out.tell_started = true;
    }

    fn step_attack(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let sp = &t.swarmer;
        self.attack_tick += 1;
        let a = self.attack_tick;
        if a == sp.tell_ticks {
            self.state = SwarmerState::Strike;
            let next = self.x + dir_of(self.facing) * f32::from(sp.dash_px);
            self.move_to(t, ctx, next);
        }
        if a >= sp.attack_total_ticks {
            self.state = SwarmerState::Hunt;
            self.attack_tick = 0;
            self.cooldown_left = sp.cooldown_ticks;
            if let Some(from_x) = self.pending_scatter.take() {
                let hx = nearest_hero(ctx.heroes, self.x).map(|h| h.x);
                self.start_scatter(t, from_x as f32, hx);
                out.acts.push(SwarmAct::Scatter { from_x });
            }
            return;
        }
        if a >= sp.strike_start && a <= sp.strike_end {
            self.strike(t, ctx, out);
        }
    }

    fn strike(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let sp = &t.swarmer;
        let Some(hitbox) = self.live_hitbox(t) else {
            return;
        };
        for h in ctx.heroes.iter() {
            let bit = 1u8 << h.id.index();
            if !h.present || !h.vulnerable || self.hit_mask & bit != 0 || !hitbox.overlaps(h.hurt) {
                continue;
            }
            self.hit_mask |= bit;
            if !self.struck {
                self.struck = true;
                out.acts.push(SwarmAct::Strike);
            }
            out.blows.push(HeroBlow {
                hero: h.id,
                source: blow_source(SWARMER_SOURCE_ID, self.source_index),
                damage: sp.bite_damage,
                from_x: self.x,
                knock_vx: signed_away(h.x, self.x, sp.knock_vx),
                knock_vy: sp.knock_vy,
            });
        }
    }

    /// Fold the whole state into a state hash (everything the simulation reads).
    pub fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        mix(0x5357_524d_0001); // "SWRM"
        mix(u64::from(self.source_index));
        mix(self.state.code());
        mix(u64::from(self.hp));
        mix(self.facing as i64 as u64);
        mix(u64::from(self.x.to_bits()));
        mix(u64::from(self.foot_y.to_bits()));
        mix(u64::from(self.home.to_bits()));
        mix(self.trigger_x.map_or(0, |v| u64::from(v.to_bits()) + 1));
        mix(u64::from(self.wait_left));
        mix(u64::from(self.woke));
        mix(u64::from(self.spawned));
        mix(self.target.map_or(0, |h| h.index() as u64 + 1));
        mix(u64::from(self.attack_tick));
        mix(self.tell_start_tick);
        mix(u64::from(self.cooldown_left));
        mix(u64::from(self.grace_left));
        mix(u64::from(self.timer));
        mix(self.scatter_dir as i64 as u64);
        mix(self.pending_scatter.map_or(0, |v| v as i64 as u64 + 1));
        mix(u64::from(self.stun_pending));
        mix(u64::from(self.hit_mask));
        mix(u64::from(self.struck));
    }
}

// ===================================================================== guard

/// The guard's states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardState {
    /// Before the trigger.
    Dormant,
    /// The trigger fired; the roster delay counts down.
    Waking,
    Guard,
    Approach,
    /// Armored for every tick.
    Tell,
    /// Armored through the last impact tick.
    Strike,
    Rest,
    /// A flinch; a push kick slides it inside the same state.
    Hurt,
    Down,
}

impl GuardState {
    const fn code(self) -> u64 {
        match self {
            Self::Dormant => 1,
            Self::Waking => 2,
            Self::Guard => 3,
            Self::Approach => 4,
            Self::Tell => 5,
            Self::Strike => 6,
            Self::Rest => 7,
            Self::Hurt => 8,
            Self::Down => 9,
        }
    }
}

/// Where and how a guard spawns (one roster entry).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuardSpawn {
    pub index: u16,
    pub x: f32,
    pub floor_y: f32,
    /// The clutch column it guards.
    pub home: f32,
    pub trigger_x: Option<f32>,
    pub delay_ticks: u32,
    pub facing: i8,
}

/// A landed hit on the guard: what it was, the damage, the way it travels and the kicker's credit.
#[derive(Debug, Clone, Copy)]
pub struct GuardHit {
    pub kind: HitKind,
    pub damage: u16,
    /// +1 / -1: the way the hit travels (the slide's direction).
    pub way: i8,
    pub player: u32,
    pub spec: Option<&'static crate::combat::MoveSpec>,
}

/// The kicker's credit of a slide, so the wall impact is credited and heavy like the kick.
#[derive(Debug, Clone, Copy)]
struct SlideCredit {
    player: u32,
    spec: Option<&'static crate::combat::MoveSpec>,
}

/// The Brood Guardian.
#[derive(Debug, Clone)]
pub struct Guard {
    index: u16,
    pub x: f32,
    pub foot_y: f32,
    pub facing: i8,
    pub state: GuardState,
    pub hp: u16,
    home: f32,
    trigger_x: Option<f32>,
    wait_left: u32,
    woke: bool,
    target: Option<HeroId>,
    attack_tick: u16,
    tell_start_tick: u64,
    rest_left: u16,
    hurt_left: u16,
    /// The slide: 1 / -1 while it slides, 0 otherwise; the ticks it still has.
    slide_dir: i8,
    slide_left: u16,
    credit: Option<SlideCredit>,
    flash_left: u16,
    hit_mask: u8,
    struck: bool,
    /// The last tick the guard logged a flinch or flash start (the presenter's hit flash).
    last_hit_tick: u64,
}

impl Guard {
    pub fn new(t: &SwarmTuning, s: &GuardSpawn) -> Self {
        Self {
            index: s.index,
            x: s.x,
            foot_y: s.floor_y,
            facing: s.facing,
            state: GuardState::Dormant,
            hp: t.swarm_guard.hp,
            home: s.home,
            trigger_x: s.trigger_x,
            wait_left: s.delay_ticks,
            woke: false,
            target: None,
            attack_tick: 0,
            tell_start_tick: 0,
            rest_left: 0,
            hurt_left: 0,
            slide_dir: 0,
            slide_left: 0,
            credit: None,
            flash_left: 0,
            hit_mask: 0,
            struck: false,
            last_hit_tick: 0,
        }
    }

    pub fn alive(&self) -> bool {
        self.state != GuardState::Down
    }

    pub fn awake(&self) -> bool {
        self.alive() && self.woke
    }

    pub const fn home(&self) -> f32 {
        self.home
    }

    pub const fn attack_tick(&self) -> u16 {
        self.attack_tick
    }

    pub const fn tell_start_tick(&self) -> u64 {
        self.tell_start_tick
    }

    pub const fn sliding(&self) -> bool {
        self.slide_left > 0
    }

    pub const fn flash_left(&self) -> u16 {
        self.flash_left
    }

    pub const fn last_hit_tick(&self) -> u64 {
        self.last_hit_tick
    }

    /// Armored: a hit deals its damage with a flash and nothing else (spec section 5.2).
    pub fn armored(&self, t: &SwarmTuning) -> bool {
        match self.state {
            GuardState::Tell => true,
            GuardState::Strike => self.attack_tick <= t.swarm_guard.strike_end,
            _ => false,
        }
    }

    fn swing_dx(&self, t: &SwarmTuning) -> f32 {
        let sp = &t.swarm_guard;
        let a = self.attack_tick;
        let i = if a < sp.tell_ticks + sp.dash_ticks {
            0
        } else if a <= sp.strike_end {
            1
        } else {
            2
        };
        f32::from(sp.dash_dx_px[i])
    }

    /// The hurtbox of the current state; `None` when down.
    pub fn hurtbox(&self, t: &SwarmTuning) -> Option<Rect> {
        let sp = &t.swarm_guard;
        let (b, shift) = match self.state {
            GuardState::Down => return None,
            GuardState::Tell => (&sp.hurt_tell, 0.0),
            GuardState::Strike => (&sp.hurt_idle, self.swing_dx(t) * dir_of(self.facing)),
            GuardState::Rest => (&sp.hurt_rest, 0.0),
            GuardState::Hurt => (&sp.hurt_hurt, 0.0),
            GuardState::Approach => (&sp.hurt_walk, 0.0),
            _ => (&sp.hurt_idle, 0.0),
        };
        Some(world_box(b, self.x + shift, self.facing, self.foot_y))
    }

    /// The idle body the slide sweeps and the walk is blocked by.
    fn idle_body(&self, t: &SwarmTuning, x: f32) -> Rect {
        world_box(&t.swarm_guard.hurt_idle, x, self.facing, self.foot_y)
    }

    /// The shove box on a live tick, `None` otherwise.
    pub fn live_hitbox(&self, t: &SwarmTuning) -> Option<Rect> {
        let sp = &t.swarm_guard;
        (self.state == GuardState::Strike
            && self.attack_tick >= sp.strike_start
            && self.attack_tick <= sp.strike_end)
            .then(|| world_box(&sp.hitbox, self.x, self.facing, self.foot_y))
    }

    /// A landed hit or blast (the kicker's credit rides in `landed`). `None`: it takes no hit now (down, or a swat).
    pub fn hit(
        &mut self,
        t: &SwarmTuning,
        tick: u64,
        landed: GuardHit,
        out: &mut SwarmStep,
    ) -> Option<HitOutcome> {
        let sp = &t.swarm_guard;
        let GuardHit {
            kind,
            damage,
            way,
            player,
            spec,
        } = landed;
        if !self.alive() || kind == HitKind::Swat || damage == 0 {
            return None;
        }
        let armored = self.armored(t);
        self.hp = self.hp.saturating_sub(damage);
        self.flash_left = sp.flash_ticks;
        self.last_hit_tick = tick;
        if self.hp == 0 {
            self.state = GuardState::Down;
            self.attack_tick = 0;
            self.slide_left = 0;
            self.slide_dir = 0;
            return Some(HitOutcome {
                hp_left: 0,
                defeated: true,
            });
        }
        out.acts.push(SwarmAct::Hit {
            hp_left: u8::try_from(self.hp).unwrap_or(u8::MAX),
        });
        if !armored {
            if matches!(self.state, GuardState::Dormant | GuardState::Waking) && !self.woke {
                self.woke = true;
                out.acts.push(SwarmAct::Wake {
                    cause: WakeCause::Hit,
                });
            }
            self.state = GuardState::Hurt;
            self.hurt_left = sp.hurt_ticks;
            self.attack_tick = 0;
            if kind == HitKind::PushKick {
                self.slide_dir = if way >= 0 { 1 } else { -1 };
                self.slide_left = sp.kick_knock_ticks;
                self.credit = Some(SlideCredit { player, spec });
            } else {
                self.slide_dir = 0;
                self.slide_left = 0;
            }
        }
        Some(HitOutcome {
            hp_left: self.hp,
            defeated: false,
        })
    }

    /// Fixture hook: the guard resting at `x` facing `facing`, woken, with the whole rest to go (a state a
    /// scripted fixture needs without waiting out a strike).
    #[must_use]
    pub fn resting_at(mut self, t: &SwarmTuning, x: f32, facing: i8) -> Self {
        self.x = x;
        self.facing = facing;
        self.woke = true;
        self.state = GuardState::Rest;
        self.rest_left = t.swarm_guard.rest_ticks;
        self
    }

    /// One scene tick.
    pub fn step(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        self.flash_left = self.flash_left.saturating_sub(1);
        match self.state {
            GuardState::Down => {}
            GuardState::Dormant => self.step_dormant(ctx, out),
            GuardState::Waking => {
                self.wait_left = self.wait_left.saturating_sub(1);
                if self.wait_left == 0 {
                    self.state = GuardState::Guard;
                }
            }
            GuardState::Guard => self.step_guard(t, ctx),
            GuardState::Approach => self.step_approach(t, ctx, out),
            GuardState::Tell | GuardState::Strike => self.step_attack(t, ctx, out),
            GuardState::Rest => {
                self.walk_home(t, ctx);
                self.rest_left = self.rest_left.saturating_sub(1);
                if self.rest_left == 0 {
                    self.state = GuardState::Guard;
                }
            }
            GuardState::Hurt => self.step_hurt(t, ctx, out),
        }
    }

    fn step_dormant(&mut self, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let crossed = self
            .trigger_x
            .is_some_and(|tx| ctx.heroes.iter().any(|h| h.present && h.x >= tx));
        if !crossed {
            return;
        }
        self.woke = true;
        out.acts.push(SwarmAct::Wake {
            cause: WakeCause::Proximity,
        });
        if self.wait_left > 0 {
            self.state = GuardState::Waking;
        } else {
            self.state = GuardState::Guard;
        }
    }

    /// The hero it fights: one near the clutch (alert), always the closest to the clutch within the priority
    /// radius first, else the one nearest the guard.
    fn pick_target(&self, t: &SwarmTuning, ctx: &SwarmCtx<'_>) -> Option<HeroView> {
        let sp = &t.swarm_guard;
        let near_home = |h: &HeroView, r: u16| h.present && (h.x - self.home).abs() <= f32::from(r);
        let pool: Vec<HeroView> = {
            let prio: Vec<HeroView> = ctx
                .heroes
                .iter()
                .filter(|h| near_home(h, sp.priority_px))
                .copied()
                .collect();
            if prio.is_empty() {
                ctx.heroes
                    .iter()
                    .filter(|h| near_home(h, sp.alert_px))
                    .copied()
                    .collect()
            } else {
                prio
            }
        };
        pool.into_iter().min_by(|a, b| {
            (a.x - self.x)
                .abs()
                .total_cmp(&(b.x - self.x).abs())
                .then(a.id.index().cmp(&b.id.index()))
        })
    }

    fn face_nearest(&mut self, ctx: &SwarmCtx<'_>) {
        if let Some(h) = nearest_hero(ctx.heroes, self.x) {
            self.facing = facing_toward(self.facing, self.x, h.x);
        }
    }

    fn step_guard(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>) {
        let sp = &t.swarm_guard;
        self.face_nearest(ctx);
        if self.pick_target(t, ctx).is_some() {
            self.state = GuardState::Approach;
            return;
        }
        if (self.x - self.home).abs() > f32::from(sp.home_hold_px) {
            self.walk_toward(t, ctx, self.home, false);
        }
    }

    fn walk_home(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>) {
        if (self.x - self.home).abs() > f32::from(t.swarm_guard.home_hold_px) {
            self.walk_toward(t, ctx, self.home, false);
        }
    }

    /// One walking step toward `to`, never through a solid; inside the zone when `zoned`.
    fn walk_toward(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, to: f32, zoned: bool) {
        let sp = &t.swarm_guard;
        let dir = if to > self.x { 1.0 } else { -1.0 };
        let mut next = self.x + dir * sp.walk_px_tick;
        if zoned {
            let (lo, hi) = (sp.zone_left_px as f32, sp.zone_right_px as f32);
            // Inside the zone it holds the edge; outside it only walks back in.
            if self.x >= lo && self.x <= hi {
                next = next.clamp(lo, hi);
            } else if (self.x < lo && dir < 0.0) || (self.x > hi && dir > 0.0) {
                return;
            }
        }
        let body = self.idle_body(t, next);
        if walk_blocked(body, self.foot_y, ctx.solids) {
            return;
        }
        self.x = next;
    }

    fn step_approach(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let sp = &t.swarm_guard;
        let Some(hero) = self.pick_target(t, ctx) else {
            self.target = None;
            self.state = GuardState::Guard;
            return;
        };
        self.target = Some(hero.id);
        self.facing = facing_toward(self.facing, self.x, hero.x);
        let gap = front_gap(self.x, self.facing, hero.hurt);
        if gap <= f32::from(sp.tell_range_px) {
            if body_in_view(self.idle_body(t, self.x), ctx.view_x) {
                self.state = GuardState::Tell;
                self.attack_tick = 0;
                self.tell_start_tick = ctx.tick;
                self.hit_mask = 0;
                self.struck = false;
                out.acts.push(SwarmAct::Tell { target: hero.id });
            }
            return;
        }
        self.walk_toward(t, ctx, hero.x, true);
    }

    fn step_attack(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let sp = &t.swarm_guard;
        self.attack_tick += 1;
        let a = self.attack_tick;
        if a == sp.tell_ticks {
            self.state = GuardState::Strike;
        }
        if a >= sp.attack_total_ticks {
            self.state = GuardState::Rest;
            self.rest_left = sp.rest_ticks;
            self.attack_tick = 0;
            return;
        }
        if a >= sp.strike_start && a <= sp.strike_end {
            self.strike(t, ctx, out);
        }
    }

    fn strike(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let sp = &t.swarm_guard;
        let Some(hitbox) = self.live_hitbox(t) else {
            return;
        };
        for h in ctx.heroes.iter() {
            let bit = 1u8 << h.id.index();
            if !h.present || !h.vulnerable || self.hit_mask & bit != 0 || !hitbox.overlaps(h.hurt) {
                continue;
            }
            self.hit_mask |= bit;
            if !self.struck {
                self.struck = true;
                out.acts.push(SwarmAct::Strike);
            }
            out.blows.push(HeroBlow {
                hero: h.id,
                source: blow_source(GUARD_SOURCE_ID, self.index),
                damage: sp.shove_damage,
                from_x: self.home,
                // Away from the clutch, a hero exactly on it pops toward +x.
                knock_vx: signed_away(h.x, self.home, sp.knock_vx),
                knock_vy: sp.knock_vy,
            });
        }
    }

    fn step_hurt(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let sp = &t.swarm_guard;
        if self.slide_left > 0 {
            self.slide_step(t, ctx, out);
        }
        self.hurt_left = self.hurt_left.saturating_sub(1);
        if self.hurt_left == 0 && self.alive() {
            self.state = GuardState::Guard;
            self.slide_left = 0;
            self.slide_dir = 0;
            let _ = sp;
        }
    }

    /// One slide tick: `kick_knock_px / kick_knock_ticks` px, stopped flush by the first solid face the body
    /// would cross, which is a wall impact (spec section 5.3).
    fn slide_step(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let sp = &t.swarm_guard;
        let dir = f32::from(self.slide_dir);
        let per_tick = f32::from(sp.kick_knock_px) / f32::from(sp.kick_knock_ticks);
        let next = self.x + dir * per_tick;
        let body = self.idle_body(t, self.x);
        let body_next = self.idle_body(t, next);
        // The leading edge meets a solid face (an intact solid that overlaps the body's y span, or the world
        // bound).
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
                self.slide_left = self.slide_left.saturating_sub(1);
            }
            Some(face) => {
                self.x = if dir > 0.0 {
                    face - (body.right() - self.x)
                } else {
                    face - (body.left - self.x)
                };
                self.slide_left = 0;
                self.slide_dir = 0;
                let slide_speed = per_tick * 60.0;
                if slide_speed < f32::from(sp.wall_impact_min_px_s) {
                    return;
                }
                let credit = self.credit.take();
                let damage = sp.wall_impact_damage;
                self.hp = self.hp.saturating_sub(u16::from(damage));
                self.flash_left = sp.flash_ticks;
                let defeated = self.hp == 0;
                if defeated {
                    self.state = GuardState::Down;
                    self.attack_tick = 0;
                    self.hurt_left = 0;
                } else {
                    out.acts.push(SwarmAct::Hit {
                        hp_left: u8::try_from(self.hp).unwrap_or(u8::MAX),
                    });
                }
                out.acts.push(SwarmAct::GuardWallImpact {
                    x: face.round() as i32,
                });
                out.wall_impact = Some(WallImpact {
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
        mix(0x4752_4452_0001); // "GRDR"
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
        mix(self.target.map_or(0, |h| h.index() as u64 + 1));
        mix(u64::from(self.attack_tick));
        mix(self.tell_start_tick);
        mix(u64::from(self.rest_left));
        mix(u64::from(self.hurt_left));
        mix(self.slide_dir as i64 as u64);
        mix(u64::from(self.slide_left));
        match self.credit {
            Some(c) => {
                mix(1);
                mix(u64::from(c.player));
                mix(c.spec.map_or(0, |s| s.id as u64 + 1));
            }
            None => mix(0),
        }
        mix(u64::from(self.flash_left));
        mix(u64::from(self.hit_mask));
        mix(u64::from(self.struck));
        mix(self.last_hit_tick);
    }
}

// =================================================================== clutch

/// The clutch's states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClutchState {
    /// Before the trigger: no clock.
    Dormant,
    /// Counting toward the next spawn.
    Live,
    /// Broken: no hurtbox, no more spawns for good.
    Broken,
}

/// Where a clutch is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClutchSpawn {
    pub index: u16,
    /// Its position among the room's clutches (the spawn id row).
    pub clutch_index: u8,
    pub x: f32,
    pub floor_y: f32,
    pub trigger_x: Option<f32>,
    pub delay_ticks: u32,
    /// The room's `max_living` (the cap on the living slot enemies).
    pub max_living: u8,
}

/// The egg clutch.
#[derive(Debug, Clone)]
pub struct Clutch {
    index: u16,
    clutch_index: u8,
    pub x: f32,
    pub foot_y: f32,
    pub state: ClutchState,
    pub hp: u16,
    trigger_x: Option<f32>,
    wait_left: u32,
    max_living: u8,
    /// Ticks since the trigger or the last spawn.
    clock: u32,
    /// The clock reached the period: a spawn is due as soon as the scene lets it through. One at most.
    due: bool,
    spawn_total: u8,
    /// The tick of the last spawn (the presenter's twitch) and of the last hit (its flash).
    last_spawn_tick: Option<u64>,
    last_hit_tick: Option<u64>,
}

impl Clutch {
    pub fn new(t: &SwarmTuning, s: &ClutchSpawn) -> Self {
        Self {
            index: s.index,
            clutch_index: s.clutch_index,
            x: s.x,
            foot_y: s.floor_y,
            state: ClutchState::Dormant,
            hp: t.swarm_clutch.hp,
            trigger_x: s.trigger_x,
            wait_left: s.delay_ticks,
            max_living: s.max_living,
            clock: 0,
            due: false,
            spawn_total: 0,
            last_spawn_tick: None,
            last_hit_tick: None,
        }
    }

    pub fn alive(&self) -> bool {
        self.state != ClutchState::Broken
    }

    /// Triggered and not broken: counts against the room's living cap (the clutch itself counts).
    pub fn awake(&self) -> bool {
        self.state == ClutchState::Live
    }

    pub const fn spawn_total(&self) -> u8 {
        self.spawn_total
    }

    pub const fn clutch_index(&self) -> u8 {
        self.clutch_index
    }

    pub const fn max_living(&self) -> u8 {
        self.max_living
    }

    pub const fn due(&self) -> bool {
        self.due
    }

    pub const fn last_spawn_tick(&self) -> Option<u64> {
        self.last_spawn_tick
    }

    pub const fn last_hit_tick(&self) -> Option<u64> {
        self.last_hit_tick
    }

    /// The hurtbox: intact above 2 HP, damaged at 2 and 1; none once broken.
    pub fn hurtbox(&self, t: &SwarmTuning) -> Option<Rect> {
        if self.state == ClutchState::Broken {
            return None;
        }
        let sp = &t.swarm_clutch;
        let b = if self.hp >= sp.hp {
            &sp.hurt_intact
        } else {
            &sp.hurt_damaged
        };
        Some(world_box(b, self.x, 1, self.foot_y))
    }

    /// A landed hit or blast: 1 HP per hit, the blast breaks it. `None`: it takes no hit now.
    pub fn hit(
        &mut self,
        tick: u64,
        kind: HitKind,
        damage: u16,
        out: &mut SwarmStep,
    ) -> Option<HitOutcome> {
        if !self.alive() || kind == HitKind::Swat || damage == 0 {
            return None;
        }
        self.hp = self.hp.saturating_sub(damage);
        self.last_hit_tick = Some(tick);
        if self.hp == 0 {
            self.state = ClutchState::Broken;
            self.due = false;
            return Some(HitOutcome {
                hp_left: 0,
                defeated: true,
            });
        }
        out.acts.push(SwarmAct::Hit {
            hp_left: u8::try_from(self.hp).unwrap_or(u8::MAX),
        });
        Some(HitOutcome {
            hp_left: self.hp,
            defeated: false,
        })
    }

    /// One scene tick: the trigger, then the clock.
    pub fn step(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        match self.state {
            ClutchState::Broken => {}
            ClutchState::Dormant => {
                let crossed = self
                    .trigger_x
                    .is_some_and(|tx| ctx.heroes.iter().any(|h| h.present && h.x >= tx));
                if crossed {
                    if self.wait_left > 0 {
                        self.wait_left -= 1;
                        return;
                    }
                    self.state = ClutchState::Live;
                    self.clock = 0;
                    out.acts.push(SwarmAct::Wake {
                        cause: WakeCause::Proximity,
                    });
                }
            }
            ClutchState::Live => {
                if self.spawn_total >= t.swarm_clutch.spawn_total_cap {
                    return;
                }
                self.clock += 1;
                if self.clock >= u32::from(t.swarm_clutch.spawn_period_ticks) {
                    self.due = true;
                }
            }
        }
    }

    /// The scene let the spawn through: restart the clock, count it. Returns the ordinal.
    pub fn mark_spawned(&mut self, tick: u64) -> u8 {
        let ordinal = self.spawn_total;
        self.spawn_total += 1;
        self.due = false;
        self.clock = 0;
        self.last_spawn_tick = Some(tick);
        ordinal
    }

    /// Whether the scene may spawn now: due, intact, under the cap and under the living cap.
    pub fn may_spawn(&self, t: &SwarmTuning, living: usize) -> bool {
        self.state == ClutchState::Live
            && self.due
            && self.spawn_total < t.swarm_clutch.spawn_total_cap
            && living < usize::from(self.max_living)
    }

    /// Fold the whole state into a state hash.
    pub fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        mix(0x434c_5443_0001); // "CLTC"
        mix(u64::from(self.index));
        mix(u64::from(self.clutch_index));
        mix(match self.state {
            ClutchState::Dormant => 1,
            ClutchState::Live => 2,
            ClutchState::Broken => 3,
        });
        mix(u64::from(self.hp));
        mix(u64::from(self.x.to_bits()));
        mix(u64::from(self.foot_y.to_bits()));
        mix(self.trigger_x.map_or(0, |v| u64::from(v.to_bits()) + 1));
        mix(u64::from(self.wait_left));
        mix(u64::from(self.max_living));
        mix(u64::from(self.clock));
        mix(u64::from(self.due));
        mix(u64::from(self.spawn_total));
        mix(self.last_spawn_tick.map_or(0, |v| v + 1));
        mix(self.last_hit_tick.map_or(0, |v| v + 1));
    }
}

/// The kind code of a swarm kind, for a state hash row.
pub fn kind_code(kind: SwarmKind) -> u64 {
    kind.code()
}

#[cfg(test)]
mod tests;
