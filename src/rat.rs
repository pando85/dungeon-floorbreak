//! ENEMY-1: the Dungeon Rat (`rat`), the corridor nuisance of the `warren` room
//! (`docs/01-design/floor-01-remaining-enemies.md` section 3, ENEMY-Q2, ENEMY-Q13). Pure, Bevy-free.
//!
//! A 1 HP biter under the punch line (hurtbox 12 px tall): jabs and haymakers pass over it, a push kick or a
//! bolt only meets it in its lunge (the art rises to 20 px there), a stomp, an air kick, a dive stomp or a
//! pounce works at any time. One bite per lunge and hero, 1 damage, a 60 tick cooldown, a 24 tick tell. It
//! takes the scene's attack token to tell and releases it at the end of the lunge.
//!
//! Tuning: [`crate::swarmer::SwarmTuning`] (`assets/data/gameplay/enemy_swarm_v0.json`, key `rat`).

use crate::boss::HeroBlow;
use crate::party::HeroId;
use crate::prototype::Rect;
use crate::slime::{signed_away, world_box};
use crate::swarmer::{
    HitKind, HitOutcome, RAT_SOURCE_ID, SwarmAct, SwarmCtx, SwarmStep, SwarmTuning, WakeCause,
    blow_source, body_in_view, front_gap, nearest_hero, walk_blocked,
};

/// The rat's states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatState {
    /// Before the trigger (or home again after a Return).
    Idle,
    /// The trigger fired; the roster delay counts down.
    Waking,
    Hunt,
    Tell,
    Lunge,
    Skitter,
    Return,
    Stun,
    Down,
}

impl RatState {
    const fn code(self) -> u64 {
        match self {
            Self::Idle => 1,
            Self::Waking => 2,
            Self::Hunt => 3,
            Self::Tell => 4,
            Self::Lunge => 5,
            Self::Skitter => 6,
            Self::Return => 7,
            Self::Stun => 8,
            Self::Down => 9,
        }
    }
}

/// Where and how a rat spawns (one roster entry).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RatSpawn {
    /// The roster index (the blow source carries it).
    pub index: u16,
    pub x: f32,
    pub floor_y: f32,
    /// The leash column (the roster x by default).
    pub home: f32,
    pub trigger_x: Option<f32>,
    pub delay_ticks: u32,
    pub facing: i8,
    /// ENEMY-AD-CORRIDOR: the corridor `[x0, x1]` in which a woken rat keeps hunting whatever the leash says
    /// (room data: the W1 `trigger_x` to the grate x). `None`: the leash always applies.
    pub corridor: Option<(f32, f32)>,
}

/// One rat.
#[derive(Debug, Clone)]
pub struct Rat {
    index: u16,
    pub x: f32,
    pub foot_y: f32,
    pub facing: i8,
    pub state: RatState,
    pub hp: u16,
    home: f32,
    corridor: Option<(f32, f32)>,
    trigger_x: Option<f32>,
    wait_left: u32,
    woke: bool,
    target: Option<HeroId>,
    attack_tick: u16,
    tell_start_tick: u64,
    cooldown_left: u16,
    /// Skitter: px of backing off left.
    skitter_left: f32,
    stun_left: u16,
    stun_pending: bool,
    stun_dir: i8,
    hit_mask: u8,
    struck: bool,
}

impl Rat {
    pub fn new(t: &SwarmTuning, s: &RatSpawn) -> Self {
        Self {
            index: s.index,
            x: s.x,
            foot_y: s.floor_y,
            facing: s.facing,
            state: RatState::Idle,
            hp: t.rat.hp,
            home: s.home,
            corridor: s.corridor,
            trigger_x: s.trigger_x,
            wait_left: s.delay_ticks,
            woke: false,
            target: None,
            attack_tick: 0,
            tell_start_tick: 0,
            cooldown_left: 0,
            skitter_left: 0.0,
            stun_left: 0,
            stun_pending: false,
            stun_dir: 1,
            hit_mask: 0,
            struck: false,
        }
    }

    pub fn alive(&self) -> bool {
        self.state != RatState::Down
    }

    /// Woken and alive: counts against the room's living cap.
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

    pub const fn cooldown_left(&self) -> u16 {
        self.cooldown_left
    }

    /// Stun ticks left (a swat's flip).
    pub const fn stun_left(&self) -> u16 {
        self.stun_left
    }

    /// The attack holds a token from the tell's first tick to the end of the lunge.
    pub fn holds_token(&self) -> bool {
        matches!(self.state, RatState::Tell | RatState::Lunge)
    }

    /// The hurtbox of the current state; `None` when down.
    pub fn hurtbox(&self, t: &SwarmTuning) -> Option<Rect> {
        let r = &t.rat;
        let b = match self.state {
            RatState::Down => return None,
            RatState::Tell => &r.hurt_tell,
            RatState::Lunge => &r.hurt_lunge,
            RatState::Stun => &r.hurt_stun,
            RatState::Hunt | RatState::Skitter | RatState::Return => &r.hurt_walk,
            _ => &r.hurt_idle,
        };
        Some(world_box(b, self.x, self.facing, self.foot_y))
    }

    fn idle_body(&self, t: &SwarmTuning, x: f32) -> Rect {
        world_box(&t.rat.hurt_idle, x, self.facing, self.foot_y)
    }

    /// The bite box on a live tick, `None` otherwise.
    pub fn live_hitbox(&self, t: &SwarmTuning) -> Option<Rect> {
        let r = &t.rat;
        (self.state == RatState::Lunge
            && self.attack_tick >= r.strike_start
            && self.attack_tick <= r.strike_end)
            .then(|| world_box(&r.hitbox, self.x, self.facing, self.foot_y))
    }

    /// A landed hit or blast. `None`: it takes no hit now (down, or a hit of no damage that is no swat).
    pub fn hit(&mut self, t: &SwarmTuning, kind: HitKind, damage: u16) -> Option<HitOutcome> {
        if !self.alive() {
            return None;
        }
        if kind == HitKind::Swat {
            if self.state == RatState::Stun {
                return None;
            }
            self.state = RatState::Stun;
            self.stun_left = t.rat.swat_stun_ticks;
            self.stun_pending = true;
            self.attack_tick = 0;
            self.woke = true;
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
            self.state = RatState::Down;
            self.attack_tick = 0;
            self.stun_left = 0;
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

    /// One scene tick.
    pub fn step(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        self.cooldown_left = self.cooldown_left.saturating_sub(1);
        match self.state {
            RatState::Down => {}
            RatState::Idle => self.step_idle(t, ctx, out),
            RatState::Waking => {
                self.wait_left = self.wait_left.saturating_sub(1);
                if self.wait_left == 0 {
                    self.state = RatState::Hunt;
                }
            }
            RatState::Hunt => self.step_hunt(t, ctx, out),
            RatState::Tell | RatState::Lunge => self.step_attack(t, ctx, out),
            RatState::Skitter => self.step_skitter(t, ctx),
            RatState::Return => self.step_return(t, ctx),
            RatState::Stun => self.step_stun(t, ctx),
        }
    }

    /// Whether the hunt holds (ENEMY-AD-CORRIDOR): any present hero inside the corridor keeps it, and
    /// otherwise the leash column decides from the nearest hero `hero_x`.
    fn hunt_holds(&self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, hero_x: f32) -> bool {
        self.corridor.is_some_and(|(x0, x1)| {
            ctx.heroes
                .iter()
                .any(|h| h.present && h.x >= x0 && h.x <= x1)
        }) || (hero_x - self.home).abs() <= f32::from(t.rat.leash_px)
    }

    fn step_idle(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        if self.woke {
            // Home again: a hero back inside the leash wakes the hunt.
            if nearest_hero(ctx.heroes, self.x).is_some_and(|h| self.hunt_holds(t, ctx, h.x)) {
                self.state = RatState::Hunt;
            }
            return;
        }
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
            self.state = RatState::Waking;
        } else {
            self.state = RatState::Hunt;
        }
    }

    fn move_to(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, next: f32) -> bool {
        let margin = f32::from(t.rat.wall_margin_px);
        let next = next.clamp(ctx.walls.0 + margin, ctx.walls.1 - margin);
        if next == self.x {
            return false;
        }
        let body = self.idle_body(t, next);
        if walk_blocked(body, self.foot_y, ctx.solids) {
            return false;
        }
        self.x = next;
        true
    }

    fn step_hunt(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let r = &t.rat;
        let Some(hero) = nearest_hero(ctx.heroes, self.x) else {
            self.target = None;
            return;
        };
        if !self.hunt_holds(t, ctx, hero.x) {
            self.state = RatState::Return;
            return;
        }
        self.target = Some(hero.id);
        if hero.x > self.x {
            self.facing = 1;
        } else if hero.x < self.x {
            self.facing = -1;
        }
        let gap = front_gap(self.x, self.facing, hero.hurt);
        if gap <= f32::from(r.tell_range_px)
            && hero.grounded
            && self.cooldown_left == 0
            && ctx.token_free
            && body_in_view(self.idle_body(t, self.x), ctx.view_x)
        {
            self.state = RatState::Tell;
            self.attack_tick = 0;
            self.tell_start_tick = ctx.tick;
            self.hit_mask = 0;
            self.struck = false;
            out.acts.push(SwarmAct::Tell { target: hero.id });
            out.tell_started = true;
            return;
        }
        if gap > f32::from(r.stop_px) {
            let dir = f32::from(self.facing);
            let next = self.x + dir * r.walk_px_tick;
            self.move_to(t, ctx, next);
        }
    }

    fn step_attack(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let r = &t.rat;
        self.attack_tick += 1;
        let a = self.attack_tick;
        let dir = f32::from(self.facing);
        // The lunge moves the body only on its three frames (net +6 px): at the start of each.
        if a == r.tell_ticks {
            self.state = RatState::Lunge;
            self.shift(t, ctx, dir * f32::from(r.lunge_dx_px[0]));
        } else if a == r.strike_start {
            self.shift(t, ctx, dir * f32::from(r.lunge_dx_px[1]));
        } else if a == r.strike_end + 1 {
            self.shift(t, ctx, dir * f32::from(r.lunge_dx_px[2]));
        }
        if a >= r.attack_total_ticks {
            self.state = RatState::Skitter;
            self.attack_tick = 0;
            self.skitter_left = f32::from(r.skitter_px);
            self.cooldown_left = r.cooldown_ticks;
            return;
        }
        if a >= r.strike_start && a <= r.strike_end {
            self.strike(t, ctx, out);
        }
    }

    fn shift(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, dx: f32) {
        let _ = self.move_to(t, ctx, self.x + dx);
    }

    fn strike(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>, out: &mut SwarmStep) {
        let r = &t.rat;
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
                source: blow_source(RAT_SOURCE_ID, self.index),
                damage: r.bite_damage,
                from_x: self.x,
                knock_vx: signed_away(h.x, self.x, r.knock_vx),
                knock_vy: r.knock_vy,
            });
        }
    }

    /// Backs off 24 px at the walk speed (facing kept), or until a solid is met.
    fn step_skitter(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>) {
        let r = &t.rat;
        let step = r.walk_px_tick.min(self.skitter_left);
        let next = self.x - f32::from(self.facing) * step;
        let moved = self.move_to(t, ctx, next);
        self.skitter_left -= step;
        if !moved || self.skitter_left <= 0.0 {
            self.state = RatState::Hunt;
            self.skitter_left = 0.0;
        }
    }

    fn step_return(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>) {
        let r = &t.rat;
        if nearest_hero(ctx.heroes, self.x).is_some_and(|h| self.hunt_holds(t, ctx, h.x)) {
            self.state = RatState::Hunt;
            return;
        }
        let dx = self.home - self.x;
        if dx.abs() <= r.walk_px_tick {
            self.x = self.home;
            self.state = RatState::Idle;
            return;
        }
        self.facing = if dx > 0.0 { 1 } else { -1 };
        let next = self.x + dx.signum() * r.walk_px_tick;
        if !self.move_to(t, ctx, next) {
            self.state = RatState::Idle;
        }
    }

    fn step_stun(&mut self, t: &SwarmTuning, ctx: &SwarmCtx<'_>) {
        let r = &t.rat;
        if self.stun_pending {
            self.stun_pending = false;
            let away = nearest_hero(ctx.heroes, self.x)
                .map_or(-f32::from(self.facing), |h| signed_away(self.x, h.x, 1.0));
            self.stun_dir = if away >= 0.0 { 1 } else { -1 };
        }
        // The flip: the swat's knock over the first `swat_knock_ticks` (the two hurt frames).
        let used = r.swat_stun_ticks - self.stun_left;
        if used < r.swat_knock_ticks {
            let next = self.x + f32::from(self.stun_dir) * r.swat_knock_vx / 60.0;
            self.move_to(t, ctx, next);
        }
        self.stun_left = self.stun_left.saturating_sub(1);
        if self.stun_left == 0 {
            self.state = RatState::Hunt;
            self.cooldown_left = r.cooldown_ticks;
        }
    }

    /// Fold the whole state into a state hash (everything the simulation reads).
    pub fn mix_into(&self, mix: &mut dyn FnMut(u64)) {
        mix(0x5241_5453_0001); // "RATS"
        mix(u64::from(self.index));
        mix(self.state.code());
        mix(u64::from(self.hp));
        mix(self.facing as i64 as u64);
        mix(u64::from(self.x.to_bits()));
        mix(u64::from(self.foot_y.to_bits()));
        mix(u64::from(self.home.to_bits()));
        mix(self.corridor.map_or(0, |(a, b)| {
            u64::from(a.to_bits()) ^ u64::from(b.to_bits()).rotate_left(32) ^ 1
        }));
        mix(self.trigger_x.map_or(0, |v| u64::from(v.to_bits()) + 1));
        mix(u64::from(self.wait_left));
        mix(u64::from(self.woke));
        mix(self.target.map_or(0, |h| h.index() as u64 + 1));
        mix(u64::from(self.attack_tick));
        mix(self.tell_start_tick);
        mix(u64::from(self.cooldown_left));
        mix(u64::from(self.skitter_left.to_bits()));
        mix(u64::from(self.stun_left));
        mix(u64::from(self.stun_pending));
        mix(self.stun_dir as i64 as u64);
        mix(u64::from(self.hit_mask));
        mix(u64::from(self.struck));
    }
}

#[cfg(test)]
mod tests;
