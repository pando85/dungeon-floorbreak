//! ENEMY-2: the yard's atlas presentation, the pure half (`docs/01-design/floor-01-remaining-enemies.md`
//! sections 7, 8 and 11.2). Which BARD-01, CHOP-01, VFX-01 or Chopper VFX frame an enemy draws, where, mirrored
//! or not. A function of the domain state through **shared references only**, so nothing here reaches the
//! simulation, the replay or the state hash. The Bevy half is `src/bin/floor01_scene/yard_art.rs`.
//!
//! The atlases are the committed `prototype_fixture_unapproved` candidates (art review pending), exported by
//! `scripts/export_assets.sh`: `bard_01` (16 frames of 64 x 56, pivot (28, 55)), `chop_01` (16 frames of
//! 112 x 64, pivot (56, 63)), `vfx-01` (12 frames of 48 x 48, pivot (24, 24): `bomb_flight` 0 to 2, `burst` 3
//! to 11), `chop_crash_vfx` (5 frames of 80 x 64, pivot (64, 63)) and `chop_vfx_small` (10 cells of 32 x 32,
//! pivot (16, 31)). Every sprite is **native**: never scaled and never rotated. Without the export the enemies
//! stay invisible bodies and the simulation is unchanged.
//!
//! **Frame maps** (the manifests' `frames`):
//!
//! * Bard: idle 0 to 2 (14, 10, 14 ticks), walk 3 to 6 (5 each), tell 7 (10) then 8 (held), swing 9 (3), 10 (4),
//!   recover 11, hurt 12 (12), down 13 (4), 14 (8), 15;
//! * Chopper: idle 0 to 2 (12, 8, 12), a charge or a creep and a brake play the walk frames 3 to 6 (3, 6 and 5
//!   ticks each), tell 7 (8) then 8 (held), the ram overlay 9 (3) then 10 (9), a hit in a rest 11 (4) then 12 (8),
//!   a crash 10 (9), 11 (4), 12 (8), 13 (6), 14 (10), 15 held, a wreck by hits 13 (6), 14 (10), 15.

use crate::bomb_lobber::{Bard, BardState, YardTuning};
use crate::sidecar_ram::{Chopper, RamState};

/// One atlas: its path, frame size, pivot (x from the left, y from the top) and frame count (one row).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Atlas {
    pub path: &'static str,
    pub frame: (u32, u32),
    pub pivot: (u32, u32),
    pub frames: u32,
}

pub const BARD: Atlas = Atlas {
    path: "generated/art/bard_01.png",
    frame: (64, 56),
    pivot: (28, 55),
    frames: 16,
};
pub const CHOPPER: Atlas = Atlas {
    path: "generated/art/chop_01.png",
    frame: (112, 64),
    pivot: (56, 63),
    frames: 16,
};
/// VFX-01: `bomb_flight` is frames 0 to 2 (the fuse spark loop), the burst frames are the blast presenter's.
pub const BOMB: Atlas = Atlas {
    path: "generated/art/vfx-01.png",
    frame: (48, 48),
    pivot: (24, 24),
    frames: 12,
};
pub const CRASH_VFX: Atlas = Atlas {
    path: "generated/art/chop_crash_vfx.png",
    frame: (80, 64),
    pivot: (64, 63),
    frames: 5,
};
pub const SMALL_VFX: Atlas = Atlas {
    path: "generated/art/chop_vfx_small.png",
    frame: (32, 32),
    pivot: (16, 31),
    frames: 10,
};

pub const BARD_IDLE: [u32; 3] = [14, 10, 14];
pub const CHOPPER_IDLE: [u32; 3] = [12, 8, 12];
/// Ticks per walk frame: the Bard 5; the Chopper's charge 3, creep 6 and brake 5.
pub const BARD_WALK: u32 = 5;
pub const CHOP_CHARGE_WALK: u32 = 3;
pub const CHOP_CREEP_WALK: u32 = 6;
pub const CHOP_BRAKE_WALK: u32 = 5;
/// The Bard's down frames 13 (4 ticks) and 14 (8).
pub const BARD_DOWN: [u32; 2] = [4, 8];
/// The Chopper's wreck frames 13 (6) and 14 (10); the crash strip 10 (9), 11 (4), 12 (8), then the wreck.
pub const CHOP_DOWN: [u32; 2] = [6, 10];
pub const CHOP_CRASH_STRIP: [(u8, u32); 3] = [(10, 9), (11, 4), (12, 8)];
/// The ram overlay (9 for 3 ticks, then 10 for 9) and the rest hit (11 for 4, then 12 for 8).
pub const RAM_OVERLAY: [(u8, u32); 2] = [(9, 3), (10, 9)];
pub const REST_HIT: [(u8, u32); 2] = [(11, 4), (12, 8)];
/// The crash VFX frame ticks (the key 2 is the peak): 2, 4, 6, 8, 8.
pub const CRASH_VFX_TICKS: [u32; 5] = [2, 4, 6, 8, 8];
/// The small VFX tags: `(first frame, frame count, ticks per frame)`.
pub const EXHAUST_PUFF: (u8, u8, u32) = (0, 3, 4);
pub const WHEEL_DUST: (u8, u8, u32) = (3, 3, 4);
pub const WRECK_SMOKE: (u8, u8, u32) = (6, 4, 8);
/// An exhaust puff leaves every 6 ticks of a charge, a wheel dust every 4 (spec 8.2).
pub const EXHAUST_EVERY: u64 = 6;
pub const WHEEL_EVERY: u64 = 4;
/// The `bomb_flight` loop: three frames of 4 ticks.
pub const BOMB_FLIGHT_TICKS: u64 = 4;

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

/// The strip of `(frame, ticks)` at `age`, holding the last frame's value past the end.
fn strip(frames: &[(u8, u32)], age: u64, held: u8) -> u8 {
    let mut at = age;
    for (frame, ticks) in frames {
        if at < u64::from(*ticks) {
            return *frame;
        }
        at -= u64::from(*ticks);
    }
    held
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

/// The atlas frame of a Bard. `clock` is the presenter tick.
pub fn bard_frame(t: &YardTuning, b: &Bard, clock: u64, look: Look) -> u8 {
    let sp = &t.bomb_lobber;
    let a = u32::from(b.attack_tick());
    match b.state {
        BardState::Idle | BardState::Waking => looped(&BARD_IDLE, clock),
        BardState::Position if look.moving => walk(3, 4, BARD_WALK, clock),
        BardState::Position => looped(&BARD_IDLE, clock),
        // Backing away: the walk frames played backwards.
        BardState::Retreat => 6 - ((clock / u64::from(BARD_WALK)) % 4) as u8,
        BardState::Tell => {
            if a < 10 {
                7
            } else {
                8
            }
        }
        BardState::Throw => {
            if a < u32::from(sp.tell_ticks) + 3 {
                9
            } else {
                10
            }
        }
        BardState::Recover => 11,
        BardState::Hurt => 12,
        BardState::Down => {
            let age = look.down_age.unwrap_or(u64::MAX);
            if age < u64::from(BARD_DOWN[0]) {
                13
            } else if age < u64::from(BARD_DOWN[0] + BARD_DOWN[1]) {
                14
            } else {
                15
            }
        }
    }
}

/// The atlas frame of a Chopper at presenter tick `clock`; `ram_age` the ticks since its last ram hit (`None`:
/// none this charge), `hit_age` the ticks since its last hit.
pub fn chopper_frame(
    t: &YardTuning,
    c: &Chopper,
    clock: u64,
    look: Look,
    ram_age: Option<u64>,
    hit_age: Option<u64>,
) -> u8 {
    let _ = t;
    let a = u32::from(c.attack_tick());
    match c.state {
        RamState::Parked | RamState::Rest => {
            if let Some(age) = hit_age
                && age < u64::from(REST_HIT[0].1 + REST_HIT[1].1)
            {
                return strip(&REST_HIT, age, 0);
            }
            looped(&CHOPPER_IDLE, clock)
        }
        RamState::Turn => {
            if let Some(age) = hit_age
                && age < u64::from(REST_HIT[0].1 + REST_HIT[1].1)
            {
                return strip(&REST_HIT, age, 0);
            }
            0
        }
        RamState::Tell => {
            if a < 8 {
                7
            } else {
                8
            }
        }
        RamState::Charge => match ram_age {
            Some(age) if age < u64::from(RAM_OVERLAY[0].1 + RAM_OVERLAY[1].1) => {
                strip(&RAM_OVERLAY, age, 10)
            }
            _ => walk(3, 4, CHOP_CHARGE_WALK, clock),
        },
        RamState::Brake => walk(3, 4, CHOP_BRAKE_WALK, clock),
        RamState::Creep => walk(3, 4, CHOP_CREEP_WALK, clock),
        RamState::Down => {
            let age = look.down_age.unwrap_or(u64::MAX);
            if c.crashed().is_some() {
                // The crash strip: 10, 11, 12, then the wreck 13, 14, 15.
                let strip_len: u32 = CHOP_CRASH_STRIP.iter().map(|(_, t)| *t).sum();
                if age < u64::from(strip_len) {
                    return strip(&CHOP_CRASH_STRIP, age, 12);
                }
                let after = age - u64::from(strip_len);
                if after < u64::from(CHOP_DOWN[0]) {
                    13
                } else if after < u64::from(CHOP_DOWN[0] + CHOP_DOWN[1]) {
                    14
                } else {
                    15
                }
            } else if age < u64::from(CHOP_DOWN[0]) {
                13
            } else if age < u64::from(CHOP_DOWN[0] + CHOP_DOWN[1]) {
                14
            } else {
                15
            }
        }
    }
}

/// The `bomb_flight` frame of a live bomb at presenter tick `clock` (three frames of 4 ticks, looping).
pub fn bomb_frame(clock: u64) -> u8 {
    ((clock / BOMB_FLIGHT_TICKS) % 3) as u8
}

/// The crash VFX frame `age` ticks after the crash (`None` once it ended).
pub fn crash_vfx_frame(age: u64) -> Option<u8> {
    let mut at = age;
    for (i, t) in CRASH_VFX_TICKS.iter().enumerate() {
        if at < u64::from(*t) {
            return Some(i as u8);
        }
        at -= u64::from(*t);
    }
    None
}

/// The small VFX frame of tag `tag` (`(first, count, ticks per frame)`) at `age`, `None` once a one-shot tag
/// ended (`looped` false).
pub fn small_vfx_frame(tag: (u8, u8, u32), age: u64, looped: bool) -> Option<u8> {
    let (first, count, per) = tag;
    let step = age / u64::from(per);
    if !looped && step >= u64::from(count) {
        return None;
    }
    Some(first + (step % u64::from(count)) as u8)
}

/// Where a frame draws: the pivot's world position (x, floor y) and whether the sprite is mirrored (every sprite
/// faces right).
pub fn placement(x: f32, foot_y: f32, facing: i8) -> ((f32, f32), bool) {
    ((x, foot_y), facing < 0)
}

#[cfg(test)]
mod tests;
