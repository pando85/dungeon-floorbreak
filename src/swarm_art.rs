//! ENEMY-1: the warren's atlas presentation, the pure half (`docs/01-design/floor-01-remaining-enemies.md`
//! sections 3 to 6 and 11.1). Which RAT-01, SCAT-01, BROOD-01 or egg-clutch frame an enemy draws, where,
//! mirrored or not. A function of the domain state through **shared references only**, so nothing here
//! reaches the simulation, the replay or the state hash. The Bevy half is
//! `src/bin/floor01_scene/swarm_art.rs`.
//!
//! The atlases are the committed `prototype_fixture_unapproved` candidates (art review pending), exported by
//! `scripts/export_assets.sh`: `rat_h18` (19 frames of 64 x 28, pivot (30, 27)), `scat-01` (16 frames of
//! 48 x 32, pivot (24, 31)), `brood-01` (16 frames of 80 x 44, pivot (37, 43)) and `floor01_egg_clutch` (8
//! frames of 48 x 32, pivot (24, 31)). Every sprite is **native**: never scaled and never rotated. Without
//! the export the enemies stay invisible bodies and the simulation is unchanged.
//!
//! **Frame maps** (the manifests' `frames`, ticks per frame in [`RAT_IDLE`] and below):
//!
//! * rat: idle 0 to 2, walk 3 to 8, tell 9 (6 ticks) then 10, lunge 11 (2), 12 (4, the bite), 13 (6), a
//!   swat's flip 14 (4) then 15, down 14, 15, 16, 17, 18 for a blunt defeat and 16, 17, 18 for a crush;
//! * swarmer: idle 0 to 2, walk and scatter 3 to 6, an emerging spawn holds 3, tell 7 (6 ticks) then 8,
//!   strike 9 (2), 10 (5), 11 (14), stun 12, down 13 (4), 14 (8), 15;
//! * guard: idle 0 to 2, walk 3 to 6, tell 7 (6) then 8, strike 9 (3), 10 (6), 11 (18), hurt and slide 12,
//!   down 13 (6), 14 (10), 15;
//! * clutch: intact 0, intact hit 1 (4 ticks), spawn twitch 2 then 3 (6 ticks each), damaged 4, damaged hit
//!   5 (4 ticks), break 6 (6 ticks) then broken 7.

use crate::rat::{Rat, RatState};
use crate::swarmer::{Clutch, ClutchState, Guard, GuardState, SwarmTuning, Swarmer, SwarmerState};

/// One atlas: its path, frame size, pivot (x from the left, y from the top) and frame count (one row).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Atlas {
    pub path: &'static str,
    pub frame: (u32, u32),
    pub pivot: (u32, u32),
    pub frames: u32,
}

pub const RAT: Atlas = Atlas {
    path: "generated/art/rat_h18.png",
    frame: (64, 28),
    pivot: (30, 27),
    frames: 19,
};
pub const SWARMER: Atlas = Atlas {
    path: "generated/art/scat-01.png",
    frame: (48, 32),
    pivot: (24, 31),
    frames: 16,
};
pub const GUARD: Atlas = Atlas {
    path: "generated/art/brood-01.png",
    frame: (80, 44),
    pivot: (37, 43),
    frames: 16,
};
pub const CLUTCH: Atlas = Atlas {
    path: "generated/art/floor01_egg_clutch.png",
    frame: (48, 32),
    pivot: (24, 31),
    frames: 8,
};

/// The ticks the idle frames show (the manifests: rat 10, 8, 10; swarmer 10, 6, 10; guard 14, 10, 14).
pub const RAT_IDLE: [u32; 3] = [10, 8, 10];
pub const SWARMER_IDLE: [u32; 3] = [10, 6, 10];
pub const GUARD_IDLE: [u32; 3] = [14, 10, 14];
/// Ticks per walk frame (rat 4, swarmer 4, guard 6) and per scatter frame (3).
pub const RAT_WALK: u32 = 4;
pub const SWARMER_WALK: u32 = 4;
pub const GUARD_WALK: u32 = 6;
pub const SCATTER_WALK: u32 = 3;
/// The `down` frames' ticks: rat 4, 8, 4, 8 (blunt: frames 14 to 17, then 18 held), swarmer 4, 8, guard 6, 10.
pub const RAT_DOWN: [u32; 4] = [4, 8, 4, 8];
pub const SWARMER_DOWN: [u32; 2] = [4, 8];
pub const GUARD_DOWN: [u32; 2] = [6, 10];
/// The clutch's one-shot frames: a hit flash, a spawn twitch frame, the break burst.
pub const CLUTCH_HIT_TICKS: u64 = 4;
pub const CLUTCH_TWITCH_TICKS: u64 = 6;
pub const CLUTCH_BREAK_TICKS: u64 = 6;

/// How a rat fell, for the down strip: a stomp or a dive (a crush, any `Heavy` or `Catastrophic` finish)
/// skips the first two frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatFall {
    Blunt,
    Crush,
}

fn looped(ticks: &[u32], clock: u64) -> u8 {
    let total: u32 = ticks.iter().sum();
    let mut at = (clock % u64::from(total.max(1))) as u32;
    for (i, t) in ticks.iter().enumerate() {
        if at < *t {
            return i as u8;
        }
        at -= *t;
    }
    0
}

fn walk(first: u8, count: u8, ticks_per: u32, clock: u64) -> u8 {
    first + ((clock / u64::from(ticks_per)) % u64::from(count)) as u8
}

/// The presenter's render-local knowledge of one enemy (never read by the simulation).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    /// Its x changed in the last few ticks.
    pub moving: bool,
    /// Ticks since it fell, `None` while it lives.
    pub down_age: Option<u64>,
}

/// Walk ticks the presenter keeps `moving` after the last change of x.
pub const MOVE_HOLD_TICKS: u64 = 6;

/// The atlas frame of a rat. `clock` is the presenter tick, `attack` the attack tick (the state's own
/// clock), `fall` how it fell.
pub fn rat_frame(t: &SwarmTuning, rat: &Rat, clock: u64, look: Look, fall: RatFall) -> u8 {
    let r = &t.rat;
    let a = u32::from(rat.attack_tick());
    match rat.state {
        RatState::Idle | RatState::Waking => looped(&RAT_IDLE, clock),
        RatState::Hunt | RatState::Return if look.moving => walk(3, 6, RAT_WALK, clock),
        RatState::Hunt | RatState::Return => looped(&RAT_IDLE, clock),
        RatState::Skitter => 8 - ((clock / u64::from(RAT_WALK)) % 6) as u8,
        RatState::Tell => {
            if a < 6 {
                9
            } else {
                10
            }
        }
        RatState::Lunge => {
            if a < u32::from(r.strike_start) {
                11
            } else if a <= u32::from(r.strike_end) {
                12
            } else {
                13
            }
        }
        RatState::Stun => {
            // The flip: frame 14 for 4 ticks, then 15 held for the rest of the stun.
            let age = r.swat_stun_ticks.saturating_sub(rat.stun_left());
            if age < 4 { 14 } else { 15 }
        }
        RatState::Down => {
            let age = look.down_age.unwrap_or(u64::MAX);
            let mut at = age;
            let start = match fall {
                RatFall::Blunt => 0,
                RatFall::Crush => 2,
            };
            for (i, t) in RAT_DOWN.iter().enumerate().skip(start) {
                if at < u64::from(*t) {
                    return 14 + i as u8;
                }
                at -= u64::from(*t);
            }
            18
        }
    }
}

/// The atlas frame of a swarmer.
pub fn swarmer_frame(t: &SwarmTuning, s: &Swarmer, clock: u64, look: Look) -> u8 {
    let sp = &t.swarmer;
    let a = u32::from(s.attack_tick());
    match s.state {
        SwarmerState::Idle | SwarmerState::Waking => looped(&SWARMER_IDLE, clock),
        SwarmerState::Emerge => 3,
        SwarmerState::Hunt | SwarmerState::Regroup if look.moving => {
            walk(3, 4, SWARMER_WALK, clock)
        }
        SwarmerState::Hunt | SwarmerState::Regroup => looped(&SWARMER_IDLE, clock),
        SwarmerState::Scatter => walk(3, 4, SCATTER_WALK, clock),
        SwarmerState::Tell => {
            if a < 6 {
                7
            } else {
                8
            }
        }
        SwarmerState::Strike => {
            if a < u32::from(sp.strike_start) {
                9
            } else if a <= u32::from(sp.strike_end) {
                10
            } else {
                11
            }
        }
        SwarmerState::Stun => 12,
        SwarmerState::Down => {
            let age = look.down_age.unwrap_or(u64::MAX);
            if age < u64::from(SWARMER_DOWN[0]) {
                13
            } else if age < u64::from(SWARMER_DOWN[0] + SWARMER_DOWN[1]) {
                14
            } else {
                15
            }
        }
    }
}

/// The atlas frame of the guard.
pub fn guard_frame(t: &SwarmTuning, g: &Guard, clock: u64, look: Look) -> u8 {
    let sp = &t.swarm_guard;
    let a = u32::from(g.attack_tick());
    match g.state {
        GuardState::Dormant | GuardState::Waking => 0,
        GuardState::Guard if look.moving => walk(3, 4, GUARD_WALK, clock),
        GuardState::Guard => looped(&GUARD_IDLE, clock),
        GuardState::Approach | GuardState::Rest if look.moving => walk(3, 4, GUARD_WALK, clock),
        GuardState::Approach | GuardState::Rest => looped(&GUARD_IDLE, clock),
        GuardState::Tell => {
            if a < 6 {
                7
            } else {
                8
            }
        }
        GuardState::Strike => {
            if a < u32::from(sp.strike_start) {
                9
            } else if a <= u32::from(sp.strike_end) {
                10
            } else {
                11
            }
        }
        GuardState::Hurt => 12,
        GuardState::Down => {
            let age = look.down_age.unwrap_or(u64::MAX);
            if age < u64::from(GUARD_DOWN[0]) {
                13
            } else if age < u64::from(GUARD_DOWN[0] + GUARD_DOWN[1]) {
                14
            } else {
                15
            }
        }
    }
}

/// The atlas frame of the clutch at scene tick `now` (spec section 11.1).
pub fn clutch_frame(t: &SwarmTuning, c: &Clutch, now: u64, down_age: Option<u64>) -> u8 {
    let sp = &t.swarm_clutch;
    if c.state == ClutchState::Broken {
        return if down_age.unwrap_or(u64::MAX) < CLUTCH_BREAK_TICKS {
            6
        } else {
            7
        };
    }
    let hit_recent = c
        .last_hit_tick()
        .is_some_and(|h| now.saturating_sub(h) < CLUTCH_HIT_TICKS);
    if hit_recent {
        // The flash of the hit that just landed: the first one (HP now 2) strikes the intact key, later ones the
        // damaged key.
        return if c.hp + 1 >= sp.hp { 1 } else { 5 };
    }
    if c.hp >= sp.hp
        && let Some(spawned) = c.last_spawn_tick()
    {
        let age = now.saturating_sub(spawned);
        if age < CLUTCH_TWITCH_TICKS {
            return 2;
        }
        if age < 2 * CLUTCH_TWITCH_TICKS {
            return 3;
        }
    }
    if c.hp >= sp.hp { 0 } else { 4 }
}

/// Where a frame draws: the pivot's world position (x, floor y) and whether the sprite is mirrored (every
/// sprite faces right; a clutch has no facing).
pub fn placement(x: f32, foot_y: f32, facing: i8) -> ((f32, f32), bool) {
    ((x, foot_y), facing < 0)
}

#[cfg(test)]
mod tests;
