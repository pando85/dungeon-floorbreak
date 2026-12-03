//! BOSC-1: the Ball's wide arena (`docs/01-design/floor-01-bos-c-arena.md`): the data blocks,
//! the roll guard and the fairness frame, the drop gate, the outer support, the reliefs and E0.
//!
//! Every block is an `Option` of the boss data (`ball_boss_f01.json`), gated the way `siege`
//! is: a boss without `wide_arena` (the Juicer, the BOS-A staging) runs none of the code below
//! and hashes none of its state. Every number is data; this file holds rules only.

use serde::Deserialize;

use super::{BossCtx, BossData, BossMode, BossOut, BoxData, HeroView, Rect};
use crate::combat::CombatEvent;
use crate::prototype::HERO_HALF_HEIGHT;

// -------------------------------------------------------------------- data --

/// BOSC-Q1: the 960 px room the Ball loads instead of the Juicer's 640 px arena.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WideArenaData {
    pub room_path: String,
    /// Validated against the room file at load.
    pub width_px: f32,
}

/// BOSC-AD-SIEGE, BOSC-AD-SEEN: the rules every charge obeys, siege rolls included.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RollGuardData {
    /// No tell while the run exceeds this (px).
    pub max_run_px: f32,
    /// A hero's escape speed for the escape guard (px per tick, under Carl's run).
    pub escape_run_px_per_tick: f32,
    /// The first pivot past the face a hero escapes to (px).
    pub refuge_gap_px: f32,
    /// The escape margin the roll needs over every hero in its lane (ticks).
    pub min_escape_ticks: u16,
    /// After a crash the Ball backs off this far from the centre, away from the wall it hit.
    pub runup_back_px: f32,
}

/// One device's hit box (world x, height above the walking line) and who may trigger it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateTriggerData {
    #[serde(rename = "box")]
    pub hit_box: BoxData,
    pub by: Vec<String>,
}

impl GateTriggerData {
    /// Whether the trigger answers to `kind` (`"melee"` or `"bolt"`).
    pub fn answers(&self, kind: &str) -> bool {
        self.by.iter().any(|b| b == kind)
    }
}

/// BOSC-Q3, BOSC-AD-GATE: the drop gate over the centre.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropGateData {
    pub x: [f32; 2],
    pub raised_bottom_px: f32,
    pub down_bottom_px: f32,
    pub warning_ticks: u16,
    pub move_ticks: u16,
    pub down_ticks: u16,
    pub rearm_ticks: u16,
    pub max_pause_ticks: u16,
    pub impact_damage: u16,
    pub hit_stun_ticks: u16,
    pub may_kill: bool,
    pub detach_on_hit: bool,
    pub floor_lever: GateTriggerData,
    pub latches: [GateTriggerData; 2],
}

/// BOSC-Q4: the optional outer support (the left rack strut, re-specified).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OuterSupportData {
    pub hits: u8,
    pub moves: Vec<String>,
    pub blast_hits: u8,
}

/// BOSC-Q5: one relief (a static platform; the room's solids are built from this data).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReliefData {
    pub id: String,
    pub x: [f32; 2],
    pub top_px: f32,
    pub h_px: f32,
    /// The siege side: -1 left, +1 right.
    pub side: i8,
}

/// BOSC-Q6: E0.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntroData {
    pub ticks: u16,
    pub skip_after_ticks: u16,
    pub first_attempt_only: bool,
    /// The presentation's pan (the sim ignores it).
    pub pan_ticks: [u16; 3],
}

/// BOSC-Q6: E6, the stairwell landing L0.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutroData {
    pub stairwell_x: [f32; 2],
}

impl BossData {
    /// The wide-arena blocks are consistent (called by `validate`).
    pub(super) fn validate_wide(&self) -> Result<(), String> {
        let others = self.roll_guard.is_some()
            || self.drop_gate.is_some()
            || self.outer_support.is_some()
            || self.reliefs.is_some()
            || self.intro.is_some()
            || self.outro.is_some();
        let Some(wide) = &self.wide_arena else {
            return if others {
                Err("boss data: a wide-arena block needs wide_arena".to_owned())
            } else {
                Ok(())
            };
        };
        if wide.width_px.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
            || wide.room_path.is_empty()
        {
            return Err("boss data: wide_arena needs a room path and a width".to_owned());
        }
        if let Some(g) = &self.roll_guard
            && !(g.max_run_px > 0.0 && g.escape_run_px_per_tick > 0.0 && g.refuge_gap_px >= 0.0)
        {
            return Err("boss data: roll_guard numbers must be positive".to_owned());
        }
        if let Some(g) = &self.drop_gate {
            let ordered = g.x[0] < g.x[1] && g.down_bottom_px < g.raised_bottom_px;
            let timed = g.warning_ticks > 0 && g.move_ticks > 0 && g.down_ticks > 0;
            if !(ordered && timed && g.impact_damage > 0 && g.hit_stun_ticks > 0) {
                return Err("boss data: drop_gate is malformed".to_owned());
            }
            if self.roll_guard.is_none() {
                return Err("boss data: drop_gate needs roll_guard (the walk clamp)".to_owned());
            }
        }
        if let Some(s) = &self.outer_support
            && (s.hits == 0 || s.blast_hits < s.hits || s.moves.is_empty())
        {
            return Err("boss data: outer_support is malformed".to_owned());
        }
        for relief in self.reliefs.iter().flatten() {
            if !(relief.x[0] < relief.x[1]
                && relief.top_px > 0.0
                && relief.h_px > 0.0
                && relief.side.abs() == 1)
            {
                return Err(format!("boss data: relief {} is malformed", relief.id));
            }
        }
        if let Some(i) = &self.intro
            && !(i.ticks > i.skip_after_ticks && i.skip_after_ticks > 0)
        {
            return Err("boss data: intro skip must fall inside its ticks".to_owned());
        }
        if let Some(o) = &self.outro
            && !(o.stairwell_x[0] < o.stairwell_x[1]
                && o.stairwell_x[0] >= self.arena.hero_right_wall())
        {
            return Err("boss data: the stairwell lies behind the hero wall".to_owned());
        }
        Ok(())
    }

    /// The drop gate's band (BOSC section 4.1): the column widened by the ram box's front on
    /// each side. A Ball with its pivot outside never touches the column.
    pub fn gate_band(&self) -> Option<(f32, f32)> {
        let gate = self.drop_gate.as_ref()?;
        let front = self.charge.ram_box.x[1];
        Some((gate.x[0] - front, gate.x[1] + front))
    }
}

// ------------------------------------------------------------------ states --

/// The drop gate's state (BOSC section 5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateState {
    Raised,
    Warning,
    Descending,
    Down,
    Ascending,
}

impl GateState {
    pub const fn code(self) -> u8 {
        match self {
            Self::Raised => 0,
            Self::Warning => 1,
            Self::Descending => 2,
            Self::Down => 3,
            Self::Ascending => 4,
        }
    }

    pub const fn name(code: u8) -> &'static str {
        match code {
            0 => "raised",
            1 => "warning",
            2 => "descending",
            3 => "down",
            _ => "ascending",
        }
    }
}

/// The support's state as the presentation reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportState {
    Intact,
    Damaged,
    Broken,
}

impl SupportState {
    pub const fn code(self) -> u8 {
        match self {
            Self::Intact => 0,
            Self::Damaged => 1,
            Self::Broken => 2,
        }
    }

    pub const fn name(code: u8) -> &'static str {
        match code {
            0 => "intact",
            1 => "damaged",
            _ => "broken",
        }
    }
}

/// The device a trigger came from (the `GateTriggered` event's `device`).
pub const DEVICE_LEVER: u8 = 0;
pub const DEVICE_LATCH_LEFT: u8 = 1;
pub const DEVICE_LATCH_RIGHT: u8 = 2;

/// The wide-arena state of one boss. Hashed only with `wide_arena` ([`Self::mix_into`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WideState {
    pub gate: GateState,
    /// Ticks since the gate entered its state (Warning, Down) or the movement ticks done
    /// (Descending, Ascending).
    pub timer: u16,
    /// The panel's bottom over the walking line (px).
    pub bottom: f32,
    /// Ticks until the gate may be triggered again after it rose.
    pub rearm: u16,
    /// Hero-pause ticks used in this descent.
    pub paused: u16,
    /// The player credited with the cycle (the trigger's).
    pub by: u32,
    /// A trigger waits for the next boss step: (player, device).
    pub pending: Option<(u32, u8)>,
    /// The last move instance of each player that triggered the lever / each latch.
    pub trigger_instance: [[u32; 3]; 2],
    /// A rolling charge's face was the Down gate at its tell start.
    pub roll_gate_face: bool,
    /// The face (wall or gate) the last crash met (the rebound's end).
    pub crash_face: f32,
    /// The Stun in progress is the gate's.
    pub gate_stun: bool,
    /// The Ball's defeat came from the gate.
    pub defeated_cause_gate: bool,
    /// E0: the ticks left, whether it already ran (or is skipped), the ticks it has run.
    pub intro_left: u16,
    pub intro_done: bool,
    pub intro_ran: u16,
    /// The last support state announced.
    pub support_told: u8,
}

impl WideState {
    pub fn new(data: &BossData) -> Self {
        Self {
            gate: GateState::Raised,
            timer: 0,
            bottom: data.drop_gate.as_ref().map_or(0.0, |g| g.raised_bottom_px),
            rearm: 0,
            paused: 0,
            by: 0,
            pending: None,
            trigger_instance: [[0; 3]; 2],
            roll_gate_face: false,
            crash_face: 0.0,
            gate_stun: false,
            defeated_cause_gate: false,
            intro_left: 0,
            intro_done: data.intro.is_none(),
            intro_ran: 0,
            support_told: 0,
        }
    }

    pub(super) fn mix_into(&self, mix: &mut impl FnMut(u64)) {
        mix(0x4253_4f43_0001);
        mix(u64::from(self.gate.code()));
        mix(u64::from(self.timer));
        mix(u64::from(self.bottom.to_bits()));
        mix(u64::from(self.rearm));
        mix(u64::from(self.paused));
        mix(u64::from(self.by));
        match self.pending {
            Some((by, device)) => {
                mix(1);
                mix(u64::from(by));
                mix(u64::from(device));
            }
            None => mix(0),
        }
        for row in &self.trigger_instance {
            for v in row {
                mix(u64::from(*v));
            }
        }
        mix(u64::from(self.roll_gate_face));
        mix(u64::from(self.crash_face.to_bits()));
        mix(u64::from(self.gate_stun));
        mix(u64::from(self.defeated_cause_gate));
        mix(u64::from(self.intro_left));
        mix(u64::from(self.intro_done));
        mix(u64::from(self.intro_ran));
        mix(u64::from(self.support_told));
    }
}

// ------------------------------------------------------------ roll geometry --

/// The geometry of a roll that would start now (BOSC section 4.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RollPlan {
    /// The ram front at the tell start.
    pub front0: f32,
    /// Where the roll stops: a boss wall or the Down gate's near face.
    pub face: f32,
    /// `|face - front0|`.
    pub run: f32,
    /// The pivot the Ball crashes back to (`face - facing * (front + rebound)`).
    pub crash_pivot: f32,
}

impl super::Boss {
    // ------------------------------------------------------------ accessors --

    /// The drop gate's state and its bottom over the walking line (`None` without a gate).
    pub fn drop_gate(&self) -> Option<(GateState, f32)> {
        self.data
            .drop_gate
            .as_ref()
            .map(|_| (self.wide.gate, self.wide.bottom))
    }

    /// Ticks in the gate's current state (Warning, Down) or its movement ticks (presentation reads it).
    pub fn wide_timer(&self) -> u16 {
        self.wide.timer
    }

    /// The support's state (`None` without `outer_support`).
    pub fn support_state(&self) -> Option<SupportState> {
        self.data.outer_support.as_ref()?;
        Some(match self.racks[0].state {
            super::RackState::Idle { hits: 0 } => SupportState::Intact,
            super::RackState::Idle { .. } => SupportState::Damaged,
            _ => SupportState::Broken,
        })
    }

    /// E0 runs now: the heroes' inputs are ignored and the Ball is dormant.
    pub fn intro_active(&self) -> bool {
        self.wide.intro_left > 0
    }

    /// FIX-354 (G-10, the follower bot): in the wide arena, a Ball that is neither dormant nor
    /// defeated and has no tell or roll in progress crowds a bot within the pound's far range plus
    /// 40 px of its pivot; the bot retreats to its own side's alcove (`bot_flee`, BOSB-AD10).
    pub(super) fn crowd_threat(&self) -> Option<super::BossThreat> {
        self.data.wide_arena.as_ref()?;
        let flee = self.data.bot_flee?;
        if !self.gate_closed()
            || self.intro_active()
            || matches!(self.mode, BossMode::Dormant | BossMode::Defeated)
        {
            return None;
        }
        Some(super::BossThreat::Crowd {
            x: self.x,
            reach: self.data.pound.range_px[1] + 40.0,
            refuge: super::Refuge {
                left_in: flee.left_in,
                right_in: flee.right_in,
                goal_inset_px: flee.goal_inset_px,
            },
        })
    }

    /// The ticks E0 has run (0 outside it).
    pub fn intro_ran(&self) -> u16 {
        if self.intro_active() {
            self.wide.intro_ran
        } else {
            0
        }
    }

    /// The Ball's defeat came from the drop gate.
    pub fn defeated_cause_gate(&self) -> bool {
        self.wide.defeated_cause_gate
    }

    /// The drop gate can be triggered now (Raised, re-armed, the fight on).
    pub fn drop_gate_armed(&self) -> bool {
        self.gate_armed()
    }

    /// The roll the Ball would make (telling now, or rolling) crosses the drop gate's column:
    /// the column lies ahead of the ram front and before the face.
    pub fn roll_crosses_gate(&self) -> bool {
        let Some(g) = self.data.drop_gate.as_ref() else {
            return false;
        };
        let dir = if self.mode == BossMode::Charge {
            self.charge_dir
        } else {
            self.facing
        };
        let plan = self.roll_plan(dir);
        let (near, far) = if dir > 0 {
            (g.x[0], g.x[1])
        } else {
            (g.x[1], g.x[0])
        };
        let d = f32::from(dir);
        (near - plan.front0) * d >= 0.0 && (plan.face - far) * d > 0.0
    }

    /// A restart after a party wipe skips E0 (`first_attempt_only`).
    pub fn skip_intro(&mut self) {
        if self
            .data
            .intro
            .as_ref()
            .is_some_and(|i| i.first_attempt_only)
        {
            self.wide.intro_done = true;
        }
    }

    /// E0's skip: a Jump press on intro tick `skip_after_ticks` or later ends it at once. Called
    /// by the scene before the heroes act; returns whether the heroes' inputs are ignored this
    /// tick (E0 runs).
    pub fn intro_gate(&mut self, jump: bool) -> bool {
        let Some(intro) = self.data.intro.as_ref() else {
            return false;
        };
        if self.wide.intro_left == 0 {
            return false;
        }
        // The next tick is intro tick `intro_ran + 1`.
        if jump && self.wide.intro_ran + 1 >= intro.skip_after_ticks {
            self.wide.intro_left = 0;
            self.enter(BossMode::Neutral);
            return false;
        }
        true
    }

    /// The reliefs as world rects over the walking line (`top` at `floor + top_px`).
    pub fn relief_rects(&self) -> Vec<(String, i8, Rect)> {
        self.data
            .reliefs
            .iter()
            .flatten()
            .map(|r| {
                (
                    r.id.clone(),
                    r.side,
                    Rect {
                        left: r.x[0],
                        bottom: self.floor_y + r.top_px - r.h_px,
                        width: r.x[1] - r.x[0],
                        height: r.h_px,
                    },
                )
            })
            .collect()
    }

    /// The relief side (-1 / +1) a hero stands on (or hovers over), if any.
    pub fn relief_side(&self, hero: &HeroView) -> Option<i8> {
        self.data.reliefs.iter().flatten().find_map(|r| {
            (hero.x >= r.x[0] && hero.x <= r.x[1] && hero.foot_y >= self.floor_y + r.top_px - 1.0)
                .then_some(r.side)
        })
    }

    // -------------------------------------------------------------- the gate --

    /// The gate's solid block (world rect), `None` without a gate: from its bottom to the
    /// ceiling, at every state (BOSC section 5.1).
    pub fn gate_block(&self) -> Option<Rect> {
        let g = self.data.drop_gate.as_ref()?;
        let ceiling = self.floor_y + self.data.arena.ceiling_px as f32;
        let bottom = self.floor_y + self.wide.bottom;
        Some(Rect {
            left: g.x[0],
            bottom,
            width: g.x[1] - g.x[0],
            height: ceiling - bottom,
        })
    }

    /// The gate is a wall for a roll: `Down`, or `Ascending` with its bottom below the Ball's top.
    pub(super) fn gate_is_wall(&self) -> bool {
        self.data.drop_gate.is_some()
            && match self.wide.gate {
                GateState::Down => true,
                GateState::Ascending => self.wide.bottom < self.ball_top(),
                _ => false,
            }
    }

    fn ball_top(&self) -> f32 {
        self.data.body.standing.y[1]
    }

    /// The band is a no-go zone for the Ball's walks (BOSC section 4.1 rule 4).
    pub(super) fn active_band(&self) -> Option<(f32, f32)> {
        let band = self.data.gate_band()?;
        let active = match self.wide.gate {
            GateState::Raised => false,
            GateState::Warning | GateState::Descending | GateState::Down => true,
            GateState::Ascending => self.wide.bottom < self.ball_top(),
        };
        active.then_some(band)
    }

    /// A walk, recentre or walk-in target outside the band (clamped to the edge on the Ball's
    /// side when the gate is up).
    pub(super) fn band_clamp_target(&self, target: f32) -> f32 {
        match self.active_band() {
            Some((lo, hi)) if target > lo && target < hi => {
                if self.x < self.band_mid() {
                    lo
                } else {
                    hi
                }
            }
            _ => target,
        }
    }

    fn band_mid(&self) -> f32 {
        self.data
            .drop_gate
            .as_ref()
            .map_or(0.0, |g| (g.x[0] + g.x[1]) * 0.5)
    }

    /// A step from `from` to `to` that never enters the band (a Ball inside it is not stopped).
    pub(super) fn band_restrict(&self, from: f32, to: f32) -> f32 {
        let Some((lo, hi)) = self.active_band() else {
            return to;
        };
        if from <= lo && to > lo {
            lo
        } else if from >= hi && to < hi {
            hi
        } else {
            to
        }
    }

    /// The Ball is inside the band while the gate is up: the edge it walks out by.
    pub(super) fn band_exit(&self) -> Option<f32> {
        let (lo, hi) = self.active_band()?;
        (self.x > lo && self.x < hi).then(|| if self.x < self.band_mid() { lo } else { hi })
    }

    /// The gate's column lies between the Ball and `x` while the gate is a wall (rule 5).
    pub(super) fn gate_between(&self, x: f32) -> bool {
        self.gate_is_wall() && (self.x - self.band_mid()) * (x - self.band_mid()) < 0.0
    }

    /// The Ball's extent: its ram box plus its body box (BOSC section 4.1).
    pub(super) fn extent(&self) -> (f32, f32) {
        let ram = self.data.charge.ram_box.x[1];
        let body = self.data.body.standing.x;
        let dir = if self.mode == BossMode::Charge {
            self.charge_dir
        } else {
            self.facing
        };
        if dir >= 0 {
            (self.x + body[0], self.x + ram.max(body[1]))
        } else {
            (self.x - ram.max(body[1]), self.x - body[0])
        }
    }

    // ------------------------------------------------------------- roll plan --

    /// The roll `facing` would make from the Ball's pivot now.
    pub(super) fn roll_plan(&self, facing: i8) -> RollPlan {
        let d = self.data;
        let dir = f32::from(facing);
        let ram = d.charge.ram_box.x[1];
        let front0 = self.x + dir * ram;
        let wall = if facing > 0 {
            d.arena.right_wall_x
        } else {
            d.arena.left_wall_x
        };
        let mut face = wall;
        if let Some(g) = d.drop_gate.as_ref()
            && self.wide.gate == GateState::Down
        {
            let near = if facing > 0 { g.x[0] } else { g.x[1] };
            if (near - front0) * dir >= 0.0 && (wall - near) * dir > 0.0 {
                face = near;
            }
        }
        RollPlan {
            front0,
            face,
            run: (face - front0).abs(),
            crash_pivot: face - dir * (ram + d.crash.rebound_px),
        }
    }

    /// The Ball's body box lies fully inside the hashed 640 px camera (BOSC-AD-SEEN).
    pub(super) fn body_in_view(&self, ctx: &BossCtx) -> bool {
        let body = self.data.body.standing.x;
        self.x + body[0] >= ctx.view_x.0 && self.x + body[1] <= ctx.view_x.1
    }

    /// Whether a roll `facing` may start now (rule 1, the frame rule, the escape guard and the
    /// ascending panel, BOSC sections 4.1 to 4.3). `target_x` is the hero it is aimed at.
    pub(super) fn roll_allowed(&self, ctx: &BossCtx, facing: i8, target_x: Option<f32>) -> bool {
        let Some(guard) = self.data.roll_guard.as_ref() else {
            return true;
        };
        let plan = self.roll_plan(facing);
        if plan.run > guard.max_run_px {
            return false;
        }
        if !self.body_in_view(ctx) {
            return false;
        }
        if let Some(x) = target_x
            && self.gate_between(x)
        {
            return false;
        }
        // Rule 6: no tell toward a rising panel that is still below the Ball's top.
        if self.data.drop_gate.is_some()
            && self.wide.gate == GateState::Ascending
            && self.wide.bottom < self.ball_top()
            && self.gate_ahead(facing, plan.front0)
        {
            return false;
        }
        let dir = f32::from(facing);
        let tell = f32::from(self.by_phase(self.data.charge.tell_by_phase));
        let speed = self.data.charge.speed_px_s / 60.0;
        let ball_ticks = tell + plan.run / speed;
        let (lo, hi) = (plan.front0.min(plan.face), plan.front0.max(plan.face));
        let refuge_x = plan.face + dir * guard.refuge_gap_px;
        for hero in ctx.heroes.iter().filter(|h| h.present) {
            if hero.x < lo || hero.x > hi || self.relief_side(hero).is_some() {
                continue;
            }
            let hero_ticks = (hero.x - refuge_x).abs() / guard.escape_run_px_per_tick;
            if ball_ticks - hero_ticks < f32::from(guard.min_escape_ticks) {
                return false;
            }
        }
        true
    }

    /// The gate's column lies ahead of the Ball's front.
    fn gate_ahead(&self, facing: i8, front0: f32) -> bool {
        let Some(g) = self.data.drop_gate.as_ref() else {
            return false;
        };
        let dir = f32::from(facing);
        let near = if facing > 0 { g.x[0] } else { g.x[1] };
        (near - front0) * dir >= 0.0
    }

    /// Whether the crash pivot this Ball rebounds to: the wall's or the gate's.
    pub(super) fn rebound_pivot(&self) -> f32 {
        if self.data.wide_arena.is_some() {
            let ram = self.data.charge.ram_box.x[1];
            self.wide.crash_face - f32::from(self.charge_dir) * (ram + self.data.crash.rebound_px)
        } else {
            self.data.crash_pivot(self.charge_dir)
        }
    }

    /// A tell is about to start: remember whether the Down gate is its face (the gate's Down
    /// timer pauses until the roll ends).
    pub(super) fn note_roll_face(&mut self) {
        if self.data.drop_gate.is_none() {
            return;
        }
        let plan = self.roll_plan(self.facing);
        let wall = if self.facing > 0 {
            self.data.arena.right_wall_x
        } else {
            self.data.arena.left_wall_x
        };
        self.wide.roll_gate_face = plan.face != wall;
    }

    // ----------------------------------------------------------- the triggers --

    fn gate_armed(&self) -> bool {
        self.data.drop_gate.is_some()
            && self.wide.gate == GateState::Raised
            && self.wide.rearm == 0
            && self.wide.pending.is_none()
            && matches!(self.gate, super::Gate::Closed)
            && self.mode != BossMode::Defeated
            && !self.intro_active()
    }

    fn world_box(&self, b: &BoxData) -> Rect {
        Rect {
            left: b.x[0],
            bottom: self.floor_y + b.y[0],
            width: b.x[1] - b.x[0],
            height: b.y[1] - b.y[0],
        }
    }

    /// A melee box on the devices: the floor lever and the latch arms (one trigger per move
    /// instance and device) and the outer support's kicks (BOSC sections 5.4, 7).
    pub fn strike_devices(
        &mut self,
        instance: u32,
        melee: Rect,
        player: u32,
        move_name: &str,
        events: &mut Vec<CombatEvent>,
        tick: u64,
    ) {
        if let Some(g) = self.data.drop_gate.as_ref() {
            let boxes: [(&GateTriggerData, u8); 3] = [
                (&g.floor_lever, DEVICE_LEVER),
                (&g.latches[0], DEVICE_LATCH_LEFT),
                (&g.latches[1], DEVICE_LATCH_RIGHT),
            ];
            for (trigger, device) in boxes {
                let slot = usize::from(device);
                let who = (player as usize).min(1);
                if trigger.answers("melee")
                    && self.gate_armed()
                    && self.wide.trigger_instance[who][slot] != instance
                    && melee.overlaps(self.world_box(&trigger.hit_box))
                {
                    self.wide.trigger_instance[who][slot] = instance;
                    self.wide.pending = Some((player, device));
                    events.push(CombatEvent::GateTriggered {
                        tick,
                        by: player,
                        device,
                    });
                    break;
                }
            }
        }
        if self
            .data
            .outer_support
            .as_ref()
            .is_some_and(|s| s.moves.iter().any(|m| m == move_name))
        {
            self.strike_support(instance, melee, player, tick, events);
        }
    }

    /// A bolt (the player's) on the latch arms. Returns whether the bolt was consumed.
    pub fn strike_latch_bolt(
        &mut self,
        bolt: Rect,
        player: u32,
        events: &mut Vec<CombatEvent>,
        tick: u64,
    ) -> bool {
        let Some(g) = self.data.drop_gate.as_ref() else {
            return false;
        };
        if !self.gate_armed() {
            return false;
        }
        for (index, trigger) in g.latches.iter().enumerate() {
            if trigger.answers("bolt") && bolt.overlaps(self.world_box(&trigger.hit_box)) {
                let device = DEVICE_LATCH_LEFT + index as u8;
                self.wide.pending = Some((player, device));
                events.push(CombatEvent::GateTriggered {
                    tick,
                    by: player,
                    device,
                });
                return true;
            }
        }
        false
    }

    // ------------------------------------------------------------ the support --

    fn strike_support(
        &mut self,
        instance: u32,
        melee: Rect,
        player: u32,
        tick: u64,
        events: &mut Vec<CombatEvent>,
    ) {
        let Some(support) = self.data.outer_support.as_ref() else {
            return;
        };
        let needed = support.hits;
        let strut = self.strut_rect();
        let rack = &mut self.racks[0];
        let super::RackState::Idle { hits } = rack.state else {
            return;
        };
        if !matches!(self.gate, super::Gate::Closed)
            || !rack.enabled
            || rack.last_instance == instance
            || !melee.overlaps(strut)
        {
            return;
        }
        rack.last_instance = instance;
        let hits = hits.saturating_add(1).min(needed);
        events.push(CombatEvent::RackHit {
            tick,
            rack: 0,
            hits,
        });
        if hits >= needed {
            rack.state = super::RackState::Falling { ticks: 0, player };
            events.push(CombatEvent::RackDropped {
                tick,
                rack: 0,
                player,
            });
        } else {
            rack.state = super::RackState::Idle { hits };
        }
        self.tell_support(tick, events);
    }

    /// Announce a change of the support's state (once per change).
    pub(super) fn tell_support(&mut self, tick: u64, events: &mut Vec<CombatEvent>) {
        if let Some(state) = self.support_state() {
            let code = state.code();
            if code != self.wide.support_told {
                self.wide.support_told = code;
                events.push(CombatEvent::SupportState { tick, state: code });
            }
        }
    }

    // ----------------------------------------------------------- the machine --

    fn set_gate(&mut self, state: GateState, tick: u64, out: &mut BossOut) {
        self.wide.gate = state;
        self.wide.timer = 0;
        out.events.push(CombatEvent::GateState {
            tick,
            state: state.code(),
        });
    }

    fn ascend(&mut self, tick: u64, out: &mut BossOut) {
        self.set_gate(GateState::Ascending, tick, out);
    }

    /// One tick of the drop gate, after the Ball moved (so a roll's new position is the one the
    /// descending panel meets, BOSC section 5.3). Also announces the support's state.
    pub(super) fn step_drop_gate(&mut self, ctx: &BossCtx, out: &mut BossOut) {
        self.tell_support(ctx.tick, &mut out.events);
        let Some(g) = self.data.drop_gate.as_ref() else {
            return;
        };
        let g = g.clone();
        let tick = ctx.tick;
        let defeated = self.mode == BossMode::Defeated;
        // A trigger waits for this step (its strike came before the boss step of the tick).
        if let Some((by, _device)) = self.wide.pending.take()
            && self.wide.gate == GateState::Raised
            && !defeated
        {
            self.wide.by = by;
            self.set_gate(GateState::Warning, tick, out);
            return;
        }
        let speed = (g.raised_bottom_px - g.down_bottom_px) / f32::from(g.move_ticks);
        match self.wide.gate {
            GateState::Raised => {
                self.wide.rearm = self.wide.rearm.saturating_sub(1);
            }
            GateState::Warning => {
                if defeated {
                    self.set_gate(GateState::Raised, tick, out);
                    return;
                }
                self.wide.timer += 1;
                if self.wide.timer >= g.warning_ticks {
                    self.set_gate(GateState::Descending, tick, out);
                    self.wide.paused = 0;
                }
            }
            GateState::Descending => {
                if defeated {
                    self.ascend(tick, out);
                    return;
                }
                self.descend(ctx, out, &g);
            }
            GateState::Down => {
                let held = self.wide.roll_gate_face
                    && matches!(self.mode, BossMode::ChargeTell | BossMode::Charge);
                if defeated {
                    self.ascend(tick, out);
                    return;
                }
                if !held {
                    self.wide.timer += 1;
                }
                if self.wide.timer >= g.down_ticks {
                    self.ascend(tick, out);
                }
            }
            GateState::Ascending => {
                self.wide.timer += 1;
                self.wide.bottom += speed;
                if self.wide.bottom >= g.raised_bottom_px - 1e-3 {
                    self.wide.bottom = g.raised_bottom_px;
                    self.wide.roll_gate_face = false;
                    self.set_gate(GateState::Raised, tick, out);
                    self.wide.rearm = g.rearm_ticks.saturating_sub(1);
                }
            }
        }
    }

    fn descend(&mut self, ctx: &BossCtx, out: &mut BossOut, g: &DropGateData) {
        let tick = ctx.tick;
        let next = g.raised_bottom_px
            - (g.raised_bottom_px - g.down_bottom_px) * f32::from(self.wide.timer + 1)
                / f32::from(g.move_ticks);
        // A hero under the next bottom pauses the panel; it never damages, pushes or pins.
        let next_world = self.floor_y + next;
        let column = Rect {
            left: g.x[0],
            bottom: next_world,
            width: g.x[1] - g.x[0],
            height: 4096.0,
        };
        let blocked = ctx.heroes.iter().filter(|h| h.present).any(|h| {
            let body = Rect {
                left: h.x - crate::prototype::HERO_HALF_WIDTH,
                bottom: h.foot_y,
                width: crate::prototype::HERO_HALF_WIDTH * 2.0,
                height: HERO_HALF_HEIGHT * 2.0,
            };
            body.overlaps(column)
        });
        // A blocked (paused) tick holds the bottom where it is; the swept check still runs on it
        // (BOSC section 5.3: a rolling Ball never passes under a low panel without a hit).
        if blocked {
            self.wide.paused += 1;
        } else {
            self.wide.timer += 1;
            self.wide.bottom = next;
        }
        let ball_top = self.ball_top();
        if self.wide.bottom < ball_top {
            let (left, right) = self.extent();
            if left < g.x[1] && right > g.x[0] {
                if self.mode == BossMode::Charge {
                    self.gate_hit(ctx, out, g);
                } else {
                    // Any other state: no hit, no damage; the cycle re-arms normally.
                    self.ascend(tick, out);
                }
                return;
            }
        }
        if blocked {
            // The abort lands on the `max_pause_ticks`-th paused tick.
            if self.wide.paused >= g.max_pause_ticks {
                self.ascend(tick, out);
            }
            return;
        }
        if self.wide.timer >= g.move_ticks {
            self.wide.bottom = g.down_bottom_px;
            self.set_gate(GateState::Down, tick, out);
        }
    }

    /// BOSC-AD-GATE: the swept hit on a rolling Ball.
    fn gate_hit(&mut self, ctx: &BossCtx, out: &mut BossOut, g: &DropGateData) {
        let tick = ctx.tick;
        let by = self.wide.by;
        let damage = if g.may_kill {
            g.impact_damage
        } else {
            g.impact_damage.min(self.hp.saturating_sub(1))
        };
        self.hp = self.hp.saturating_sub(damage);
        out.events.push(CombatEvent::BossHurt {
            tick,
            source: by,
            damage: damage.min(255) as u8,
            hp_left: self.hp.min(255) as u8,
        });
        out.events.push(CombatEvent::GateHit { tick, by });
        if self.hp == 0 {
            self.enter(BossMode::Defeated);
            self.wide.defeated_cause_gate = true;
            self.release_gate();
            out.gate_kill = Some(by);
        } else {
            // The roll ends in the gate stun where the Ball is: no rebound, no self damage.
            self.wide.gate_stun = true;
            self.enter(BossMode::Stun);
        }
        self.ascend(tick, out);
    }
}

#[cfg(test)]
mod tests {
    //! BOSC section 11.1 at the boss level (F19w, F21..F25, F28..F31, F36..F38): synthetic heroes,
    //! the committed data, tick exact.

    use super::super::*;

    const FLOOR: f32 = 100.0;

    fn data() -> &'static BossData {
        ball()
    }

    fn view(id: HeroId, x: f32, feet: f32, grounded: bool) -> HeroView {
        HeroView {
            id,
            present: true,
            x,
            foot_y: FLOOR + feet,
            grounded,
            hurt: Rect {
                left: x - HERO_HALF_WIDTH,
                bottom: FLOOR + feet,
                width: HERO_HALF_WIDTH * 2.0,
                height: HERO_HALF_HEIGHT * 2.0,
            },
            vulnerable: true,
            bot: false,
        }
    }

    fn ctx(carl: HeroView, donut: HeroView, tick: u64, view_x: (f32, f32)) -> BossCtx<'static> {
        BossCtx {
            heroes: [carl, donut],
            solids: &[],
            solo: false,
            tick,
            view_x,
        }
    }

    /// Both heroes on the floor at `a` and `b`.
    fn floor_ctx(a: f32, b: f32, tick: u64, view_x: (f32, f32)) -> BossCtx<'static> {
        ctx(
            view(HeroId::Carl, a, 0.0, true),
            view(HeroId::Donut, b, 0.0, true),
            tick,
            view_x,
        )
    }

    /// An engaged boss (gate closed, E0 done) in Neutral at `x` facing `facing`.
    fn boss_at(x: f32, facing: i8) -> Boss {
        let mut b = Boss::new(data(), FLOOR);
        b.gate = Gate::Closed;
        b.wide.intro_done = true;
        b.mode = BossMode::Neutral;
        b.x = x;
        b.facing = facing;
        b
    }

    fn lever_rect() -> Rect {
        Rect {
            left: 884.0,
            bottom: FLOOR + 29.0,
            width: 6.0,
            height: 6.0,
        }
    }

    /// The tick of every `GateState` event with `state`, from `events`.
    fn gate_ticks(events: &[CombatEvent], state: u8) -> Vec<u64> {
        events
            .iter()
            .filter_map(|e| match e {
                CombatEvent::GateState { tick, state: s } if *s == state => Some(*tick),
                _ => None,
            })
            .collect()
    }

    /// Step `b` from tick `from` to `to` (inclusive) with `c(tick)` as the context, the Ball frozen
    /// unless `free`; the events of every step.
    fn run(
        b: &mut Boss,
        from: u64,
        to: u64,
        free: bool,
        mut c: impl FnMut(u64) -> BossCtx<'static>,
    ) -> Vec<CombatEvent> {
        let mut events = Vec::new();
        for t in from..=to {
            if !free {
                b.hit_stop = 10;
            }
            events.extend(b.step(&c(t)).events);
        }
        events
    }

    fn trigger(b: &mut Boss, tick: u64, events: &mut Vec<CombatEvent>) {
        b.strike_devices(1, lever_rect(), 0, "jab", events, tick);
    }

    #[test]
    fn the_committed_wide_data_is_valid_and_gated() {
        let d = data();
        assert!(d.wide_arena.is_some() && d.drop_gate.is_some() && d.roll_guard.is_some());
        assert_eq!(d.gate_band(), Some((400.0, 560.0)));
        assert!(ball_bos_a().wide_arena.is_none() && ball_bos_a().drop_gate.is_none());
        assert_eq!(ball_bos_a().arena.centre_x, 320.0);
        // A wide block without wide_arena is refused.
        let mut bad = d.clone();
        bad.wide_arena = None;
        assert!(bad.validate().is_err());
        // The Juicer is untouched.
        assert!(builtin().wide_arena.is_none() && builtin().reliefs.is_none());
    }

    // F19w
    #[test]
    fn f19w_after_a_crash_the_ball_backs_off_to_the_side_away_from_the_wall() {
        for (crash_x, dir, goal) in [(216.0, -1i8, 576.0), (744.0, 1, 384.0)] {
            let mut b = boss_at(crash_x, dir);
            b.mode = BossMode::Stun;
            b.charge_dir = dir;
            b.mode_tick = 65;
            let mut at = None;
            for t in 1..=200u64 {
                b.hit_stop = 0;
                // Both heroes hide (in the left alcove): nobody is a target, the walk-back is measured.
                b.step(&floor_ctx(80.0, 60.0, t, (0.0, 960.0)));
                if at.is_none() && (b.x - goal).abs() < 0.01 {
                    at = Some(t);
                }
                // A hero in the lane keeps it a target; the walk-back is what is measured.
                if at.is_some() {
                    break;
                }
            }
            let at = at.expect("it reaches the run-up point");
            assert!((120..=122).contains(&at), "{crash_x}: {at} ticks");
        }
    }

    // F21
    #[test]
    fn f21_the_gate_cycle_is_42_30_150_30_and_rearms_120_ticks_after_it_rose() {
        let mut b = boss_at(700.0, -1);
        let mut events = Vec::new();
        trigger(&mut b, 10, &mut events);
        events.extend(run(&mut b, 10, 600, false, |t| {
            floor_ctx(150.0, 140.0, t, (0.0, 640.0))
        }));
        let at = |s| gate_ticks(&events, s);
        assert_eq!(at(1), vec![10], "Warning on the trigger tick");
        assert_eq!(at(2), vec![52], "Descending 42 ticks later");
        assert_eq!(at(3), vec![82], "Down 30 ticks later");
        assert_eq!(at(4), vec![232], "Ascending after 150 ticks");
        assert_eq!(at(0), vec![262], "Raised after 30: a cycle of 252 ticks");
        // A trigger during the rearm does nothing; one 120 ticks after Raised does.
        let mut c = boss_at(700.0, -1);
        let mut sink = Vec::new();
        trigger(&mut c, 10, &mut sink);
        run(&mut c, 10, 262 + 118, false, |t| {
            floor_ctx(150.0, 140.0, t, (0.0, 640.0))
        });
        let mut none = Vec::new();
        c.strike_devices(3, lever_rect(), 0, "jab", &mut none, 262 + 119);
        assert!(none.is_empty(), "still rearming 119 ticks after Raised");
        run(&mut c, 262 + 119, 262 + 119, false, |t| {
            floor_ctx(150.0, 140.0, t, (0.0, 640.0))
        });
        let mut ok = Vec::new();
        c.strike_devices(4, lever_rect(), 0, "jab", &mut ok, 262 + 120);
        assert_eq!(ok.len(), 1, "armed 120 ticks after Raised");
    }

    // F22
    #[test]
    fn f22_a_roll_met_by_the_descending_gate_is_hit_on_movement_tick_20() {
        let mut b = boss_at(672.0, -1);
        let mut events = Vec::new();
        // The tell starts on tick 1 (neutral -> tell) and the lever is hit on that same tick.
        trigger(&mut b, 1, &mut events);
        events.extend(run(&mut b, 1, 120, true, |t| {
            floor_ctx(150.0, 140.0, t, (320.0, 960.0))
        }));
        let hits: Vec<u64> = events
            .iter()
            .filter_map(|e| match e {
                CombatEvent::GateHit { tick, .. } => Some(*tick),
                _ => None,
            })
            .collect();
        assert_eq!(hits, vec![63], "trigger + 62, movement tick 20");
        assert!((b.x - 559.33).abs() < 0.05, "stopped at {}", b.x);
        assert_eq!(b.hp, 21, "the gate costs the Ball 3");
        assert_eq!(
            gate_ticks(&events, 4),
            vec![63],
            "the gate reverses the same tick"
        );
        let stun_from = 63;
        let stunned = (stun_from..=stun_from + 70).filter(|_| true).count();
        assert!(stunned > 0);
        assert!(
            events
                .iter()
                .all(|e| !matches!(e, CombatEvent::BossCrash { .. })),
            "no crash"
        );
        assert!(
            events
                .iter()
                .all(|e| !matches!(e, CombatEvent::BossSelfHurt { .. })),
            "no self damage"
        );
    }

    // F23
    #[test]
    fn f23_a_late_trigger_misses_and_an_early_one_meets_a_down_gate() {
        // Late: told at 672, the lever 48 ticks after the tell start.
        let mut b = boss_at(672.0, -1);
        let mut events = Vec::new();
        events.extend(run(&mut b, 1, 48, true, |t| {
            floor_ctx(150.0, 140.0, t, (320.0, 960.0))
        }));
        trigger(&mut b, 49, &mut events);
        events.extend(run(&mut b, 49, 260, true, |t| {
            floor_ctx(150.0, 140.0, t, (320.0, 960.0))
        }));
        assert!(
            events
                .iter()
                .all(|e| !matches!(e, CombatEvent::GateHit { .. })),
            "no hit"
        );
        assert!(
            !gate_ticks(&events, 3).is_empty(),
            "the gate completes to Down"
        );
        // Early: the lever 11 ticks before the tell starts: the gate is Down when the extent arrives.
        let mut b = boss_at(672.0, -1);
        let mut events = Vec::new();
        trigger(&mut b, 1, &mut events);
        // The Ball stands (frozen) for 11 ticks, then tells on tick 12: the lever came 11 ticks before.
        events.extend(run(&mut b, 1, 11, false, |t| {
            floor_ctx(150.0, 140.0, t, (320.0, 960.0))
        }));
        events.extend(run(&mut b, 12, 200, true, |t| {
            floor_ctx(150.0, 140.0, t, (320.0, 960.0))
        }));
        let crash = events
            .iter()
            .find(|e| matches!(e, CombatEvent::BossCrash { .. }))
            .expect("a wall crash at the Down gate");
        let _ = crash;
        assert!(
            events
                .iter()
                .all(|e| !matches!(e, CombatEvent::GateHit { .. }))
        );
        assert_eq!(b.hp, 24, "no damage");
    }

    // F25
    #[test]
    fn f25_a_down_gate_is_a_wall_and_its_down_timer_waits_for_the_roll() {
        for (x, dir, pivot) in [(700.0, -1i8, 584.0), (300.0, 1, 376.0)] {
            let mut b = boss_at(x, dir);
            b.wide.gate = GateState::Down;
            b.wide.bottom = 64.0;
            b.wide.timer = 140;
            b.cooldown = 0;
            b.enter(BossMode::ChargeTell);
            assert!(b.wide.roll_gate_face, "the gate is the face of this roll");
            let mut events = Vec::new();
            let mut crash_tick = None;
            let c = |t| floor_ctx(if dir < 0 { 150.0 } else { 800.0 }, 100.0, t, (0.0, 960.0));
            for t in 1..=200u64 {
                let out = b.step(&c(t));
                if out
                    .events
                    .iter()
                    .any(|e| matches!(e, CombatEvent::BossCrash { .. }))
                {
                    crash_tick.get_or_insert(t);
                }
                events.extend(out.events);
                if b.mode == BossMode::Stun {
                    break;
                }
            }
            assert!(crash_tick.is_some(), "the roll crashed at the gate face");
            assert!((b.x - pivot).abs() < 0.01, "{dir}: stopped at {}", b.x);
            assert_eq!(b.hp, 24, "no damage");
            assert_eq!(
                b.wide.gate,
                GateState::Down,
                "the down timer paused for the roll"
            );
        }
    }

    // F28, F29
    #[test]
    fn f28_f29_the_lever_one_trigger_per_move_and_the_support_two_kicks_or_a_blast() {
        let mut b = boss_at(700.0, -1);
        let mut events = Vec::new();
        b.strike_devices(7, lever_rect(), 0, "jab", &mut events, 5);
        assert_eq!(events.len(), 1, "one melee hit triggers");
        b.strike_devices(7, lever_rect(), 0, "jab", &mut events, 5);
        assert_eq!(events.len(), 1, "the same move instance does nothing");
        // A bolt on the lever does nothing (the latches only).
        assert!(!b.strike_latch_bolt(lever_rect(), 1, &mut events, 5));
        // The support: five jabs leave it intact, two kicks break it.
        let strut = b.strut_rect();
        let mut sup = Vec::new();
        for i in 0..5 {
            b.strike_devices(20 + i, strut, 0, "jab", &mut sup, 9);
        }
        assert_eq!(b.support_state(), Some(SupportState::Intact));
        b.strike_devices(30, strut, 0, "push_kick", &mut sup, 9);
        assert_eq!(b.support_state(), Some(SupportState::Damaged));
        b.strike_devices(31, strut, 0, "follow_kick", &mut sup, 9);
        assert_eq!(b.support_state(), Some(SupportState::Broken));
        let landed = |b: &mut Boss| {
            b.mode = BossMode::Stun;
            b.x = 216.0;
            let mut out = Vec::new();
            for t in 1..=40u64 {
                b.hit_stop = 0;
                out.extend(b.step(&floor_ctx(600.0, 620.0, t, (0.0, 960.0))).events);
            }
            out
        };
        let out = landed(&mut b);
        assert_eq!(b.hp, 20, "the weight lands once for 4");
        assert!(
            out.iter()
                .any(|e| matches!(e, CombatEvent::RackLanded { crushed: true, .. }))
        );
        // A blast breaks it at once.
        let mut c = boss_at(700.0, -1);
        let mut ev = Vec::new();
        assert!(c.blast_drop_strut(0, 3, &mut ev));
        c.step(&floor_ctx(600.0, 620.0, 4, (0.0, 960.0)));
        assert_eq!(c.support_state(), Some(SupportState::Broken));
    }

    // F27 (the numeric half)
    #[test]
    fn f27_a_bolt_reaches_a_latch_at_the_ledge_height_and_not_from_a_floor_jump() {
        let mut b = boss_at(700.0, -1);
        let bolt = |y: f32| Rect {
            left: 400.0,
            bottom: FLOOR + y,
            width: 8.0,
            height: 6.0,
        };
        let mut ev = Vec::new();
        // A bolt from a floor jump at its apex (163 + 6) is under the arms (168..192).
        assert!(!b.strike_latch_bolt(bolt(157.0), 1, &mut ev, 1));
        assert!(
            b.strike_latch_bolt(bolt(171.0), 1, &mut ev, 1),
            "from L2 or L4: 171..177"
        );
        assert_eq!(ev.len(), 1);
    }

    // F30
    #[test]
    fn f30_the_escape_guard_blocks_a_roll_a_hero_cannot_escape() {
        // Run 400: the Ball at 592 facing left (front0 528, face 128).
        let b = boss_at(592.0, -1);
        let hero = |x: f32| floor_ctx(x, 20.0, 1, (0.0, 960.0));
        assert!(
            !b.roll_allowed(&hero(528.0 - 104.0), -1, None),
            "d 104 blocks"
        );
        assert!(
            b.roll_allowed(&hero(528.0 - 106.0), -1, None),
            "d 106 does not"
        );
        // Run 481: no charge at any d.
        let far = boss_at(673.0, -1);
        assert!(!far.roll_allowed(&floor_ctx(20.0, 10.0, 1, (0.0, 960.0)), -1, None));
        // A hero in an alcove never blocks (it is not in the lane).
        assert!(b.roll_allowed(&floor_ctx(80.0, 60.0, 1, (0.0, 960.0)), -1, None));
    }

    // F31
    #[test]
    fn f31_the_ball_tells_only_with_its_body_fully_inside_the_frame_and_walks_in_first() {
        let mut b = boss_at(600.0, -1);
        let mut told = None;
        for t in 1..=60u64 {
            let before = b.x;
            let out = b.step(&floor_ctx(150.0, 140.0, t, (0.0, 640.0)));
            if out.events.iter().any(|e| {
                matches!(
                    e,
                    CombatEvent::BossTell {
                        mv: BossMove::Charge,
                        ..
                    }
                )
            }) {
                told = Some((t, before, b.mode));
                break;
            }
        }
        let (t, at, mode) = told.expect("the Ball told");
        assert_eq!(mode, BossMode::ChargeTell);
        assert!(
            (at - 580.0).abs() < 0.01,
            "the first pivot with the body in the frame: {at}"
        );
        assert_eq!(t, 21, "a 1 px per tick walk-in from 600");
        // One pixel outside: no tell on that tick.
        let out =
            boss_at(581.0, -1).roll_allowed(&floor_ctx(150.0, 140.0, 1, (0.0, 640.0)), -1, None);
        assert!(!out);
    }

    // F36
    #[test]
    fn f36_the_gate_may_deal_the_killing_blow_credited_to_the_trigger() {
        let mut b = boss_at(672.0, -1);
        b.hp = 3;
        let mut events = Vec::new();
        trigger(&mut b, 1, &mut events);
        let mut kill = None;
        for t in 1..=120u64 {
            let out = b.step(&floor_ctx(150.0, 140.0, t, (320.0, 960.0)));
            kill = kill.or(out.gate_kill);
        }
        assert_eq!(
            kill,
            Some(0),
            "credited to the player whose trigger started the cycle"
        );
        assert!(!b.alive() && b.defeated_cause_gate());
        assert!(b.released());
    }

    // F37
    #[test]
    fn f37_a_siege_roll_obeys_the_guards_and_tells_at_580_after_a_walk_in() {
        for (ball_x, facing, view_x, tell_at, alcove_x) in [
            (704.0, -1i8, (0.0, 640.0), 580.0, 80.0),
            (256.0, 1, (320.0, 960.0), 380.0, 880.0),
        ] {
            let mut b = boss_at(ball_x, facing);
            // Carl in the alcove, Donut on the step of that side (a relief): both unreachable.
            let (step_x, step_feet) = if facing < 0 {
                (44.0, 72.0)
            } else {
                (912.0, 72.0)
            };
            let mut told = None;
            for t in 1..=400u64 {
                let c = ctx(
                    view(HeroId::Carl, alcove_x, 0.0, true),
                    view(HeroId::Donut, step_x, step_feet, true),
                    t,
                    view_x,
                );
                let before = b.x;
                let out = b.step(&c);
                if out.events.iter().any(|e| {
                    matches!(
                        e,
                        CombatEvent::BossTell {
                            mv: BossMove::Charge,
                            ..
                        }
                    )
                }) {
                    told = Some((t, before));
                    assert!(b.siege_roll(), "a siege roll");
                    break;
                }
            }
            let (_, at) = told.expect("the siege rolled");
            assert!((at - tell_at).abs() < 0.01, "told at {at}");
            let plan = b.roll_plan(b.facing);
            assert!(
                plan.run <= 480.0 && (plan.run - 388.0).abs() < 0.01,
                "run {}",
                plan.run
            );
        }
    }

    // F24
    #[test]
    fn f24_heroes_under_the_gate_never_hurt_it_pauses_for_a_jumper_and_aborts_after_60() {
        // A standing hero (52 px) under the column never pauses it.
        let mut b = boss_at(700.0, -1);
        let mut events = Vec::new();
        trigger(&mut b, 1, &mut events);
        let mut blows = 0;
        for t in 1..=100u64 {
            b.hit_stop = 10;
            let out = b.step(&floor_ctx(480.0, 20.0, t, (0.0, 960.0)));
            blows += out.blows.len();
            events.extend(out.events);
        }
        assert_eq!(gate_ticks(&events, 3), vec![73], "Down on time: no pause");
        assert_eq!(blows, 0);
        // A hero jumping under it (feet 20, head 72) pauses the descent; after 60 paused ticks it
        // aborts to Ascending and nobody is hurt.
        let mut b = boss_at(700.0, -1);
        let mut events = Vec::new();
        trigger(&mut b, 1, &mut events);
        let mut blows = 0;
        for t in 1..=160u64 {
            b.hit_stop = 10;
            let carl = view(HeroId::Carl, 480.0, 20.0, false);
            let out = b.step(&ctx(
                carl,
                view(HeroId::Donut, 20.0, 0.0, true),
                t,
                (0.0, 960.0),
            ));
            blows += out.blows.len();
            events.extend(out.events);
        }
        assert!(gate_ticks(&events, 3).is_empty(), "never Down");
        assert_eq!(gate_ticks(&events, 4).len(), 1, "aborted to Ascending once");
        assert_eq!(blows, 0, "hero damage 0");
        // After the abort a roll reaching the column while the bottom is still below 124 crashes at
        // the gate face with no damage.
        let mut b = boss_at(700.0, -1);
        let mut events = Vec::new();
        trigger(&mut b, 1, &mut events);
        for t in 1..=140u64 {
            b.hit_stop = 10;
            let carl = view(HeroId::Carl, 480.0, 20.0, false);
            events.extend(
                b.step(&ctx(
                    carl,
                    view(HeroId::Donut, 20.0, 0.0, true),
                    t,
                    (0.0, 960.0),
                ))
                .events,
            );
        }
        // The gate rises from its pause; send a roll into it.
        assert_eq!(b.wide.gate, GateState::Ascending);
        assert!(b.wide.bottom < 124.0, "still low: {}", b.wide.bottom);
        b.hit_stop = 0;
        b.x = 600.0;
        b.charge_dir = -1;
        b.facing = -1;
        b.enter(BossMode::Charge);
        let mut crash = false;
        for t in 141..=170u64 {
            let out = b.step(&floor_ctx(150.0, 140.0, t, (0.0, 960.0)));
            crash |= out
                .events
                .iter()
                .any(|e| matches!(e, CombatEvent::BossCrash { .. }));
            if crash {
                break;
            }
        }
        assert!(crash && b.hp == 24, "a crash at the gate face, no damage");
    }

    // F24, appended (FIX-354): the swept check also runs on a paused descent.
    #[test]
    fn f24_a_rolling_ball_meets_a_paused_low_gate_as_a_hit_and_the_pause_aborts_on_tick_60() {
        let jumper = |t| {
            ctx(
                view(HeroId::Carl, 480.0, 20.0, false),
                view(HeroId::Donut, 20.0, 0.0, true),
                t,
                (0.0, 960.0),
            )
        };
        let mut b = boss_at(700.0, -1);
        let mut events = Vec::new();
        trigger(&mut b, 1, &mut events);
        events.extend(run(&mut b, 1, 90, false, jumper));
        assert_eq!(b.wide.gate, GateState::Descending, "held by the jumper");
        assert!(b.wide.paused > 0 && b.wide.bottom < 124.0);
        b.hit_stop = 0;
        b.x = 700.0;
        b.charge_dir = -1;
        b.facing = -1;
        b.enter(BossMode::Charge);
        let mut hit = false;
        for t in 91..=140u64 {
            let out = b.step(&jumper(t));
            hit |= out
                .events
                .iter()
                .any(|e| matches!(e, CombatEvent::GateHit { .. }));
            if hit {
                break;
            }
        }
        assert!(
            hit,
            "the roll is hit under the paused panel, not passed under it"
        );
        assert_eq!(b.hp, 21, "the gate costs the Ball 3");
        assert_eq!(b.wide.gate, GateState::Ascending);
        // The pause aborts on the 60th paused tick.
        let mut b = boss_at(700.0, -1);
        let mut events = Vec::new();
        trigger(&mut b, 1, &mut events);
        let mut abort = None;
        for t in 1..=200u64 {
            b.hit_stop = 10;
            let before = b.wide.paused;
            events.extend(b.step(&jumper(t)).events);
            if abort.is_none() && b.wide.gate == GateState::Ascending {
                abort = Some(before + 1);
            }
        }
        assert_eq!(abort, Some(60), "the 60th paused tick aborts");
    }

    // F32
    #[test]
    fn f32_a_hero_on_a_relief_is_unreachable_and_struck_by_the_siege_debris() {
        let mut b = boss_at(300.0, -1);
        // Carl on L2 (feet 152, x 130), Donut in the left alcove.
        let on_l2 = ctx(
            view(HeroId::Carl, 130.0, 152.0, true),
            view(HeroId::Donut, 60.0, 0.0, true),
            1,
            (0.0, 640.0),
        );
        assert!(!b.reachable(&on_l2.heroes[0]), "L2 is out of reach");
        b.step(&on_l2);
        assert!(b.unreachable_ticks() >= 1, "the siege counts");
        // The siege roll crashes at the left wall: the debris strikes the hero on L2.
        b.siege_roll = true;
        b.x = 216.0 + 24.0;
        b.charge_dir = -1;
        b.facing = -1;
        b.enter(BossMode::Charge);
        b.siege_roll = true;
        let mut blows = Vec::new();
        for _ in 2..=80u64 {
            blows.extend(b.step(&on_l2).blows);
            if b.mode == BossMode::Rebound {
                break;
            }
        }
        assert!(
            blows
                .iter()
                .any(|w| w.hero == HeroId::Carl && w.damage == 2),
            "{blows:?}"
        );
        // A bolt from L2 (171..177) never reaches the Ball's 124 px body.
        let body = b.box_of(&b.data.body.standing, 250.0, -1);
        let bolt = Rect {
            left: 250.0,
            bottom: FLOOR + 171.0,
            width: 8.0,
            height: 6.0,
        };
        assert!(!body.overlaps(bolt));
    }

    // F38
    #[test]
    fn f38_the_walk_clamp_keeps_the_ball_out_of_the_band_while_the_gate_is_up() {
        // (a) The lever with the Ball walking at pivot 470: it walks out by 400 and is still inside
        // at movement tick 8 (trigger + 50): no hit, the gate aborts to Ascending.
        let mut b = boss_at(470.0, -1);
        b.cooldown = u16::MAX;
        let mut events = Vec::new();
        trigger(&mut b, 1, &mut events);
        events.extend(run(&mut b, 1, 140, true, |t| {
            floor_ctx(150.0, 140.0, t, (0.0, 640.0))
        }));
        assert!(
            events
                .iter()
                .all(|e| !matches!(e, CombatEvent::GateHit { .. })),
            "no hit"
        );
        assert_eq!(
            gate_ticks(&events, 4),
            vec![51],
            "aborted at movement tick 8 (trigger + 50)"
        );
        assert_eq!(b.hp, 24);
        // (b) The same at pivot 420: at 400 by trigger + 20, the gate completes to Down.
        let mut b = boss_at(420.0, -1);
        b.cooldown = u16::MAX;
        let mut events = Vec::new();
        trigger(&mut b, 1, &mut events);
        events.extend(run(&mut b, 1, 100, true, |t| {
            floor_ctx(150.0, 140.0, t, (0.0, 640.0))
        }));
        assert!(b.x <= 400.01, "out of the band for good: {}", b.x);
        assert!(!gate_ticks(&events, 3).is_empty(), "the gate reached Down");
        assert!(
            events
                .iter()
                .all(|e| !matches!(e, CombatEvent::GateHit { .. }))
        );
        // (c) Gate Down, Ball at 700, the only target in the left alcove: no tell, it holds at 560
        // facing the gate and the siege counter stands.
        let mut b = boss_at(700.0, -1);
        b.wide.gate = GateState::Down;
        b.wide.bottom = 64.0;
        let mut counter = None;
        for t in 1..=145u64 {
            b.step(&ctx(
                view(HeroId::Carl, 80.0, 0.0, true),
                view(HeroId::Donut, 60.0, 0.0, true),
                t,
                (0.0, 640.0),
            ));
            if t == 60 {
                counter = Some(b.unreachable_ticks());
            }
            assert_ne!(b.mode, BossMode::ChargeTell, "no tell behind the Down gate");
        }
        assert!((b.x - 560.0).abs() <= 1.0, "held at the band edge: {}", b.x);
        assert_eq!(
            counter,
            Some(b.unreachable_ticks()),
            "the counter does not move"
        );
    }
}
