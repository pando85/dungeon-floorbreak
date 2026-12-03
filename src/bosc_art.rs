//! BOSC-1: the presentation of the Ball's wide arena (`docs/01-design/floor-01-bos-c-arena.md` section
//! 12): which `floor01_bosc_kit` frame is drawn where, from the simulation's state. Pure and headless, no
//! Bevy types; the Bevy half is `src/bin/floor01_scene/ball_art.rs`.
//!
//! The map is the `bosc_presenter` block of the kit contract (`floor01_bos_kit.json`); the numbers below are
//! that block's, pinned against the JSON by a test. Placements were authored for a walking line at layout
//! y 520, the composer's real one is 516 ([`crate::ball_kit::WIDE_AUTHORED_WALK_Y`], BOSC-Q22), so every `y`
//! is shifted by the difference (`walk_y - 520`).
//!
//! **Presentation only**: [`draws`] reads the boss, the event log and the tick through shared references and
//! returns values. Nothing feeds back, so a hash can never change through art, and the window hash equals the
//! headless hash.

use std::collections::BTreeMap;
use std::path::Path;

use crate::boss::{Boss, BossMode, GateState, RackState, SupportState};
use crate::combat::CombatEvent;
use crate::env_kit::load_contract;

/// The kit atlas the pieces live in.
pub const ATLAS: &str = "floor01_bosc_kit";

// The `bosc_presenter` numbers (room px, y down, as authored for the walking line 520).
pub const GATE_COLUMN_X: f32 = 464.0;
pub const GATE_PANEL_H: f32 = 160.0;
pub const GATE_CLIP_Y: f32 = 296.0;
pub const WALK_Y_AUTHORED: f32 = 520.0;
pub const HOUSING_AT: (f32, f32) = (384.0, 296.0);
pub const TRICKLE_AT: (f32, f32) = (456.0, 328.0);
pub const PUFF_AT: (f32, f32) = (456.0, 440.0);
pub const LATCH_Y: f32 = 328.0;
pub const LATCH_X: [f32; 2] = [384.0, 496.0];
pub const STRUCK_HOLD: u64 = 12;
pub const IMPACT_HOLD: u64 = 6;
pub const SHAKE_HOLD: u16 = 6;
pub const LEVER_AT: (f32, f32) = (880.0, 480.0);
pub const SUPPORT_AT: (f32, f32) = (60.0, 304.0);
pub const TOPPLE_AT: (f32, f32) = (36.0, 304.0);
pub const TOPPLE_HOLD: u16 = 4;
pub const RELIEFS: [(&str, f32, f32, bool); 4] = [
    ("bosc_relief_step", 30.0, 448.0, false),
    ("bosc_relief_ledge", 96.0, 368.0, false),
    ("bosc_relief_step", 898.0, 448.0, true),
    ("bosc_relief_ledge", 808.0, 368.0, true),
];
pub const STAIRWELL_AT: (f32, f32) = (928.0, 396.0);
pub const ROLL_DUST_Y: f32 = 504.0;
pub const ROLL_DUST_REAR: f32 = 56.0;
pub const ROLL_DUST_EVERY: u16 = 8;
pub const ARROW_Y: f32 = 446.0;
pub const ARROW_BLINK: u64 = 8;

/// The depth band a piece is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    /// Behind the actors, over the wall.
    Back,
    /// Over the actors (the dust, the arrow).
    Front,
}

/// One sprite: `piece` and its animation `frame`, the room px of its top-left (y down, already shifted to the
/// room's real walking line), whether it is mirrored, and how many rows are cropped off its top (the gate
/// panel under the ceiling's housing).
#[derive(Debug, Clone, PartialEq)]
pub struct Draw {
    pub piece: &'static str,
    pub frame: usize,
    pub x: f32,
    pub y: f32,
    pub mirror: bool,
    pub crop_top: f32,
    pub band: Band,
}

/// The atlas frames of every `bosc_` piece, read from the contract.
#[derive(Debug, Clone)]
pub struct Rects {
    pub pieces: BTreeMap<String, Vec<[i32; 4]>>,
}

impl Rects {
    pub fn frame(&self, piece: &str, frame: usize) -> Option<[i32; 4]> {
        let frames = self.pieces.get(piece)?;
        frames
            .get(frame.min(frames.len().saturating_sub(1)))
            .copied()
    }
}

/// Read the frames of every `bosc_` piece of the Ball's kit contract.
pub fn rects(root: &Path) -> Result<Rects, String> {
    let contract = load_contract(root, crate::ball_kit::BOS_CONTRACT).map_err(|e| e.to_string())?;
    let mut pieces = BTreeMap::new();
    for p in contract.pieces.iter().filter(|p| p.id.starts_with("bosc_")) {
        let frames = match &p.animation {
            Some(a) => a
                .frames
                .iter()
                .map(|f| [f.frame.x, f.frame.y, f.frame.w, f.frame.h])
                .collect(),
            None => vec![p.rect],
        };
        pieces.insert(p.id.clone(), frames);
    }
    Ok(Rects { pieces })
}

/// Whether an event of the log, within `hold` ticks of `tick`, matches `pick`.
fn recent(
    events: &[CombatEvent],
    tick: u64,
    hold: u64,
    pick: impl Fn(&CombatEvent) -> bool,
) -> bool {
    events.iter().rev().take(48).any(|e| {
        let at = match *e {
            CombatEvent::GateHit { tick, .. }
            | CombatEvent::GateTriggered { tick, .. }
            | CombatEvent::GateState { tick, .. } => tick,
            _ => return false,
        };
        pick(e) && at <= tick && tick - at < hold
    })
}

fn push(
    out: &mut Vec<Draw>,
    dy: f32,
    piece: &'static str,
    frame: usize,
    at: (f32, f32),
    mirror: bool,
    band: Band,
) {
    out.push(Draw {
        piece,
        frame,
        x: at.0,
        y: at.1 + dy,
        mirror,
        crop_top: 0.0,
        band,
    });
}

/// The sprites the Ball's wide arena draws this tick. `tick` is the scene tick, `walk_y` the layout y of the
/// room's walking line. Empty for a boss without the wide-arena blocks.
pub fn draws(boss: &Boss, events: &[CombatEvent], tick: u64, walk_y: i32) -> Vec<Draw> {
    let data = boss.data();
    if data.wide_arena.is_none() {
        return Vec::new();
    }
    let dy = walk_y as f32 - WALK_Y_AUTHORED;
    let mut out = Vec::new();
    // The reliefs L1..L4 are static.
    for (piece, x, y, mirror) in RELIEFS {
        push(&mut out, dy, piece, 0, (x, y), mirror, Band::Back);
    }
    // The outer support: its state, and the topple on the break.
    if let Some(support) = boss.support_state() {
        let piece = match support {
            SupportState::Intact => "bosc_support_intact",
            SupportState::Damaged => "bosc_support_damaged",
            SupportState::Broken => "bosc_support_broken",
        };
        match boss.racks[0].state {
            RackState::Falling { ticks, .. } if ticks < 2 * TOPPLE_HOLD => {
                push(
                    &mut out,
                    dy,
                    "bosc_support_topple",
                    usize::from(ticks / TOPPLE_HOLD),
                    TOPPLE_AT,
                    false,
                    Band::Back,
                );
            }
            _ => push(&mut out, dy, piece, 0, SUPPORT_AT, false, Band::Back),
        }
    }
    if let Some((state, bottom)) = boss.drop_gate() {
        let panel_y = WALK_Y_AUTHORED - bottom - GATE_PANEL_H;
        let timer = boss.wide_timer();
        let panel = if recent(events, tick, IMPACT_HOLD, |e| {
            matches!(e, CombatEvent::GateHit { .. })
        }) {
            ("bosc_gate_impact", 0)
        } else if state == GateState::Warning {
            ("bosc_gate_shake", usize::from((timer / SHAKE_HOLD) % 2))
        } else {
            ("bosc_gate_panel", 0)
        };
        let crop = (GATE_CLIP_Y - panel_y).max(0.0);
        out.push(Draw {
            piece: panel.0,
            frame: panel.1,
            x: GATE_COLUMN_X,
            y: panel_y + crop + dy,
            mirror: false,
            crop_top: crop,
            band: Band::Back,
        });
        push(
            &mut out,
            dy,
            "bosc_gate_housing",
            0,
            HOUSING_AT,
            false,
            Band::Back,
        );
        if state == GateState::Warning {
            push(
                &mut out,
                dy,
                "bosc_gate_dust",
                usize::from((timer / 2) % 4),
                TRICKLE_AT,
                false,
                Band::Back,
            );
        }
        if state == GateState::Down && timer < 8 {
            push(
                &mut out,
                dy,
                "bosc_gate_dust",
                usize::from(timer / 2),
                PUFF_AT,
                false,
                Band::Front,
            );
        }
        // The latch arms: a struck one holds its tipped frame for 12 ticks (BOSC-AD-STRUCK).
        for (side, x) in LATCH_X.into_iter().enumerate() {
            let device = crate::boss::DEVICE_LATCH_LEFT + side as u8;
            let struck = recent(
                events,
                tick,
                STRUCK_HOLD,
                |e| matches!(e, CombatEvent::GateTriggered { device: d, .. } if *d == device),
            );
            push(
                &mut out,
                dy,
                if struck {
                    "bosc_latch_arm_struck"
                } else {
                    "bosc_latch_arm"
                },
                0,
                (x, LATCH_Y),
                side == 1,
                Band::Back,
            );
        }
        // The floor lever leans toward the gate while a cycle runs.
        push(
            &mut out,
            dy,
            if state == GateState::Raised {
                "bosc_floor_lever"
            } else {
                "bosc_floor_lever_pulled"
            },
            0,
            LEVER_AT,
            false,
            Band::Back,
        );
    }
    // The stairwell, once the exit is released.
    if boss.released() {
        push(
            &mut out,
            dy,
            "bosc_stairwell",
            0,
            STAIRWELL_AT,
            false,
            Band::Back,
        );
    }
    // A low dust trail behind the rolling Ball, spawned every 8 ticks (frame by age, 2 ticks each).
    if boss.mode == BossMode::Charge {
        let dir = f32::from(boss.run_dir());
        let age = boss.mode_tick % ROLL_DUST_EVERY;
        let speed = data.charge.speed_px_s / 60.0;
        let spawn_x = boss.x - dir * speed * f32::from(age);
        push(
            &mut out,
            dy,
            "bosc_roll_dust",
            usize::from(age / 2),
            (spawn_x - dir * ROLL_DUST_REAR - 16.0, ROLL_DUST_Y),
            dir < 0.0,
            Band::Front,
        );
    }
    out
}

/// The frame of the blinking arrow (8 ticks on, 8 off).
pub fn arrow_frame(tick: u64) -> usize {
    usize::from((tick / ARROW_BLINK) % 2 == 1)
}

#[cfg(test)]
mod tests;
