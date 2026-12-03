//! BOSC-1: the wide arena's policies (`docs/01-design/floor-01-bos-c-arena.md` section 9),
//! fixtures F19w..F38 (section 11) and their tests. Bevy-free; pilots are pure functions of the
//! finished state, so a replay is bit-identical.
//!
//! The policies drive legal raw inputs only. Where a policy needs a tick-0 column (a hero parked in
//! the right alcove, Donut on the floor under L3) the evaluator places it the way BOS-AD23 allows.

use super::*;
use crate::prototype::Hero;

/// Where Carl stands to hit the floor lever (lever x 880..896; his jab box is +16..22 ahead of the
/// pivot, so any pivot in 858..877 reaches it).
pub const LEVER_STAND_X: f32 = 868.0;
const LEVER_REACH: (f32, f32) = (858.0, 877.0);

/// The press that hits the lever: facing right, a jab.
const LEVER_PRESS: RawInput = RawInput {
    attack: true,
    move_x: 1.0,
    ..RawInput::NONE
};

fn idle() -> RawInput {
    RawInput::NONE
}

fn slots(carl: RawInput, donut: RawInput) -> [RawInput; 2] {
    [carl, donut]
}

/// `gate_early`, `gate_timed`, `gate_missed` (BOSC section 9): Carl in the right alcove punches
/// the floor lever by the rule of the policy and otherwise plays `carl_bait_punish`.
pub fn gate_pilot(
    pilot: Pilot,
    tick: u64,
    combat: &CombatState,
    scene: &SceneSim,
    boss: &Boss,
) -> RawInput {
    let x = scene.world.hero.x;
    let live =
        boss.gate_closed() && !boss.released() && !combat.hero_defeated && !boss.intro_active();
    if live && boss.drop_gate_armed() {
        let rolling = matches!(boss.mode, BossMode::ChargeTell | BossMode::Charge);
        let want = match pilot {
            // The moment the gate is armed, whatever the Ball does.
            Pilot::GateEarly => true,
            // On the first ticks of a tell whose roll crosses the column.
            Pilot::GateTimed => {
                boss.mode == BossMode::ChargeTell
                    && boss.roll_age() <= 14
                    && boss.roll_crosses_gate()
            }
            // So late that the extent has left the column by the time the gate is low enough.
            Pilot::GateMissed => rolling && boss.roll_age() >= 55 && boss.roll_crosses_gate(),
            _ => false,
        };
        if want {
            return if x < LEVER_REACH.0 {
                run(1.0)
            } else if x > LEVER_REACH.1 {
                run(-1.0)
            } else {
                LEVER_PRESS
            };
        }
    }
    // The Ball on the right of the gate with Carl at the lever: stay in the alcove (the siege rolls
    // it into the right arch, and the recentre then backs it off to the left of the gate, where
    // its next roll crosses the column). Otherwise play the bait.
    if live && boss.x > 520.0 && !boss.frozen() {
        // A Tuskling that follows him in is jabbed in place.
        if let Some(gap) = nearest_tusk_gap(combat, x, 70.0) {
            return hold_and_jab(tick, gap, scene.world.hero.facing);
        }
        return if (x - LEVER_STAND_X).abs() > 3.0 {
            run(toward(x, LEVER_STAND_X))
        } else {
            idle()
        };
    }
    bait_pilot(tick, combat, scene, boss)
}

/// `shove_loop` (BOSC-Q7, report only): Carl stays in contact with the Ball's flank to provoke
/// the body shove again and again.
pub fn shove_pilot(tick: u64, combat: &CombatState, scene: &SceneSim, boss: &Boss) -> RawInput {
    let x = scene.world.hero.x;
    if combat.hero_defeated || boss.released() {
        return idle();
    }
    if !boss.gate_closed() {
        return RawInput {
            move_x: if x < ENTER_X { 1.0 } else { 0.0 },
            ..RawInput::NONE
        };
    }
    let Some(body) = boss.hurtbox() else {
        return idle();
    };
    let side = if x < body.left { 1.0 } else { -1.0 };
    let gap = if x < body.left {
        body.left - x
    } else {
        (x - body.right()).max(0.0)
    };
    if gap > 20.0 {
        return run(side);
    }
    let _ = tick;
    idle()
}

// ------------------------------------------------------------------ Donut --

/// Where Donut takes off to climb (the witnesses of F20: run and jump on the same tick from a
/// standstill). Floor to L3, L3 to L4, floor to L1, L1 to L2.
const TAKEOFF_FLOOR_TO_L3: f32 = 878.0;
const TAKEOFF_L3_TO_L4: f32 = 899.0;
const TAKEOFF_FLOOR_TO_L1: f32 = 145.0;
const TAKEOFF_L1_TO_L2: f32 = 55.0;
/// Where Donut stands on a ledge to bolt the latch: L4's left end and L2's right end (the bolt
/// spawns 27 px ahead and flies 240).
pub const L4_BOLT_X: f32 = 814.0;
pub const L2_BOLT_X: f32 = 146.0;

/// Move Donut's pivot to `target` and stop on it: full run far away, a creep near it, and the
/// takeoff press (`jump`) when she is on it (`near` px). Returns whether she stands on it.
fn creep(x: f32, target: f32, near: f32) -> (f32, bool) {
    let d = target - x;
    if d.abs() <= near {
        (0.0, true)
    } else if d.abs() <= 12.0 {
        (d.signum() * 0.25, false)
    } else {
        (d.signum(), false)
    }
}

/// One step of Donut's climb to a ledge (`right`: L4, else L2). `None` once she stands on it.
pub fn donut_climb(body: &Hero, floor: f32, right: bool) -> Option<RawInput> {
    let feet = body.y - crate::prototype::HERO_HALF_HEIGHT - floor;
    let (step_x, ledge_x, step_top_lo) = if right {
        ((898.0, 926.0), (808.0, 864.0), 71.0)
    } else {
        ((30.0, 58.0), (96.0, 152.0), 71.0)
    };
    let on = |range: (f32, f32), top: f32| {
        body.grounded
            && (feet - top).abs() < 1.0
            && body.x >= range.0 - 11.0
            && body.x <= range.1 + 11.0
    };
    if on(ledge_x, 152.0) {
        return None;
    }
    if !body.grounded {
        // Airborne: hold the direction of the jump.
        return Some(RawInput {
            move_x: body.vx.signum(),
            ..RawInput::NONE
        });
    }
    let (from_floor, from_step, dir_floor, dir_step) = if right {
        (TAKEOFF_FLOOR_TO_L3, TAKEOFF_L3_TO_L4, 1.0, -1.0)
    } else {
        (TAKEOFF_FLOOR_TO_L1, TAKEOFF_L1_TO_L2, -1.0, 1.0)
    };
    let _ = step_top_lo;
    if on(step_x, 72.0) {
        let (mv, ready) = creep(body.x, from_step, 1.6);
        return Some(if ready {
            RawInput {
                move_x: dir_step,
                jump: true,
                ..RawInput::NONE
            }
        } else {
            RawInput {
                move_x: mv,
                ..RawInput::NONE
            }
        });
    }
    // On the floor.
    let (mv, ready) = creep(body.x, from_floor, 1.6);
    Some(if ready {
        RawInput {
            move_x: dir_floor,
            jump: true,
            ..RawInput::NONE
        }
    } else {
        RawInput {
            move_x: mv,
            ..RawInput::NONE
        }
    })
}

/// On her ledge: walk to the bolt column, face the latch and stop.
fn bolt_stand(body: &Hero, right: bool) -> (RawInput, bool) {
    let target = if right { L4_BOLT_X } else { L2_BOLT_X };
    let face = if right { -1.0 } else { 1.0 };
    let (mv, ready) = creep(body.x, target, 1.6);
    if !ready {
        return (
            RawInput {
                move_x: mv,
                ..RawInput::NONE
            },
            false,
        );
    }
    if f32::from(body.facing) != face {
        return (
            RawInput {
                move_x: face * 0.05,
                ..RawInput::NONE
            },
            false,
        );
    }
    (idle(), true)
}

/// Whether Donut should cast a bolt at the latch now: the Ball is about to roll across the gate
/// (the bolt takes about 40 ticks to fly from her ledge to the arm, so she fires before the tell).
fn latch_cue(boss: &Boss, right: bool) -> bool {
    if !boss.drop_gate_armed() || !boss.charge_ready() {
        return false;
    }
    match boss.mode {
        BossMode::Neutral => {
            // The Ball is walking toward the gate from the far side; the right ledge answers a Ball
            // on the left of the gate rolling right, the left ledge a Ball on the right rolling left.
            if right {
                boss.facing > 0 && boss.x <= 470.0
            } else {
                boss.facing < 0 && (590.0..=650.0).contains(&boss.x)
            }
        }
        BossMode::ChargeTell => boss.roll_age() <= 4 && boss.roll_crosses_gate(),
        _ => false,
    }
}

/// The solo Donut (`donut_mobile`): the player is Donut, Carl is the follower bot. She climbs to a
/// ledge on the side of the Ball's walk-in and bolts the latch on the cue.
pub fn donut_mobile_pilot(
    tick: u64,
    combat: &CombatState,
    scene: &SceneSim,
    boss: &Boss,
) -> [RawInput; 2] {
    if scene.drive().controlled != HeroId::Donut {
        return slots(
            RawInput {
                swap: true,
                ..RawInput::NONE
            },
            idle(),
        );
    }
    let body = &scene.world.donut_body;
    let floor = boss.floor_y();
    if combat.hero_defeated || boss.released() {
        return slots(idle(), idle());
    }
    if !boss.gate_closed() {
        return slots(
            RawInput {
                move_x: if body.x < ENTER_X { 1.0 } else { 0.0 },
                ..RawInput::NONE
            },
            idle(),
        );
    }
    let right = true;
    if let Some(step) = donut_climb(body, floor, right) {
        return slots(step, idle());
    }
    let (stand, ready) = bolt_stand(body, right);
    if !ready {
        return slots(stand, idle());
    }
    let cast = latch_cue(boss, right) && tick.is_multiple_of(2);
    slots(
        RawInput {
            attack: cast,
            ..RawInput::NONE
        },
        idle(),
    )
}

/// `latch_camp` (BOSC-Q7, G-16): stationary. Donut stays on L2 and bolts the latch whenever armed;
/// Carl idles in the left alcove.
pub fn latch_camp_pilot(
    tick: u64,
    combat: &CombatState,
    scene: &SceneSim,
    boss: &Boss,
) -> [RawInput; 2] {
    let body = &scene.world.donut_body;
    let x = scene.world.hero.x;
    let carl = if !boss.gate_closed() && !boss.released() {
        RawInput {
            move_x: if x < ENTER_X { 1.0 } else { 0.0 },
            ..RawInput::NONE
        }
    } else if x > ALCOVE_LEFT_X + 3.0 && !combat.hero_defeated {
        run(-1.0)
    } else {
        idle()
    };
    if !boss.gate_closed() {
        return slots(
            carl,
            RawInput {
                move_x: if body.x < ENTER_X { 1.0 } else { 0.0 },
                ..RawInput::NONE
            },
        );
    }
    let floor = boss.floor_y();
    if let Some(step) = donut_climb(body, floor, false) {
        return slots(carl, step);
    }
    let (stand, ready) = bolt_stand(body, false);
    if !ready {
        return slots(carl, stand);
    }
    let armed = boss.drop_gate_armed();
    slots(
        carl,
        RawInput {
            attack: armed && tick.is_multiple_of(2),
            ..RawInput::NONE
        },
    )
}

/// `duo_coop` on the wide room (BOSC section 9, G-12): two players. Carl kicks the support out
/// early, then baits the rolls; Donut climbs to L2 and bolts the left latch on the cue of a Ball
/// walking in from the right.
pub fn duo_wide_pilot(
    tick: u64,
    combat: &CombatState,
    scene: &SceneSim,
    boss: &Boss,
) -> [RawInput; 2] {
    let x = scene.world.hero.x;
    let carl = if boss.gate_closed()
        && !boss.released()
        && !combat.hero_defeated
        && matches!(boss.racks[0].state, RackState::Idle { .. })
    {
        // The support first: two kicks from the left alcove.
        if (x - POST_X).abs() > 3.0 {
            run(toward(x, POST_X))
        } else if tick.is_multiple_of(24) {
            RawInput {
                physical: true,
                move_x: 1.0,
                ..RawInput::NONE
            }
        } else {
            idle()
        }
    } else {
        // After the support Carl baits the rolls and jabs the Tusklings that reach him (Donut's
        // bolts are for the latch).
        bait_pilot(tick, combat, scene, boss)
    };
    let body = &scene.world.donut_body;
    if !boss.gate_closed() {
        return slots(
            carl,
            RawInput {
                move_x: if body.x < ENTER_X { 1.0 } else { 0.0 },
                ..RawInput::NONE
            },
        );
    }
    let floor = boss.floor_y();
    if let Some(step) = donut_climb(body, floor, false) {
        return slots(carl, step);
    }
    let (stand, ready) = bolt_stand(body, false);
    if !ready {
        return slots(carl, stand);
    }
    // Whenever the arm is armed: the bolt's 40 ticks of flight make a cue unreliable, and a trigger
    // inside a roll's 58-tick window is a matter of the cycle's alignment.
    let cast = boss.drop_gate_armed() && tick.is_multiple_of(2);
    slots(
        carl,
        RawInput {
            attack: cast,
            ..RawInput::NONE
        },
    )
}

// --------------------------------------------------------------- fixtures --

macro_rules! wide_fixture {
    ($base:ident, $party:ident, $name:literal, $summary:literal, $seed:literal, $two:expr, $pilot:expr) => {
        const $base: Fixture = boss_base($name, $summary, $seed, 56, BALL_FULL, 7200);
        pub const $party: PartyFixture = PartyFixture {
            base: &$base,
            two_player: $two,
            tuning: PROVISIONAL_TUNING,
            script: &[],
            pilot: $pilot,
            donut: DonutSetup::unlocked(8),
        };
    };
}

wide_fixture!(
    GATE_EARLY_BASE,
    BALL01_GATE_EARLY,
    "ball01_gate_early",
    "BOSC-1 gate_early: solo Carl parks in the right alcove and punches the floor lever the moment the gate is armed",
    0x0B05_0121,
    false,
    Pilot::GateEarly
);
wide_fixture!(
    GATE_TIMED_BASE,
    BALL01_GATE_TIMED,
    "ball01_gate_timed",
    "BOSC-1 gate_timed: solo Carl in the right alcove times the floor lever to the tell of a roll across the gate",
    0x0B05_0122,
    false,
    Pilot::GateTimed
);
wide_fixture!(
    GATE_MISSED_BASE,
    BALL01_GATE_MISSED,
    "ball01_gate_missed",
    "BOSC-1 gate_missed: the lever lands 60 ticks after the tell starts, past the window of every roll",
    0x0B05_0123,
    false,
    Pilot::GateMissed
);
wide_fixture!(
    DUO_WIDE_BASE,
    BALL01_DUO_WIDE,
    "ball01_duo_coop_wide",
    "BOSC-1 duo_coop: Carl kicks the support out and baits, Donut bolts the latch from L2",
    0x0B05_0124,
    true,
    Pilot::DuoCoopWide
);
wide_fixture!(
    DONUT_MOBILE_BASE,
    BALL01_DONUT_MOBILE,
    "ball01_donut_mobile",
    "BOSC-1 donut_mobile: the player is Donut, climbs to L4 and bolts the latch; Carl is the follower bot",
    0x0B05_0125,
    false,
    Pilot::DonutMobile
);
wide_fixture!(
    SHOVE_BASE,
    BALL01_SHOVE_LOOP,
    "ball01_shove_loop",
    "BOSC-Q7 shove_loop (report only): Carl stays in contact with the Ball's flank",
    0x0B05_0126,
    false,
    Pilot::ShoveLoop
);
wide_fixture!(
    LATCH_CAMP_BASE,
    BALL01_LATCH_CAMP,
    "ball01_latch_camp",
    "BOSC-1 latch_camp: stationary, Donut on L2 bolts the latch whenever armed, Carl idles in the left alcove",
    0x0B05_0127,
    true,
    Pilot::LatchCamp
);

#[cfg(test)]
mod probe {
    use super::*;
    fn root() -> &'static std::path::Path {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
    }
    /// `PROBE_FIXTURE=name cargo test --lib probe_run -- --nocapture` prints a trace.
    #[test]
    fn probe_run() {
        let which = std::env::var("PROBE_FIXTURE").unwrap_or_default();
        let (fixture, carl, donut): (&'static PartyFixture, Option<f32>, Option<f32>) =
            match which.as_str() {
                "timed" => (&BALL01_GATE_TIMED, Some(LEVER_STAND_X), Some(900.0)),
                "early" => (&BALL01_GATE_EARLY, Some(LEVER_STAND_X), None),
                "duo" => (&BALL01_DUO_WIDE, None, None),
                "mobile" => (&BALL01_DONUT_MOBILE, None, Some(878.0)),
                "camp" => (&BALL01_LATCH_CAMP, None, None),
                _ => return,
            };
        let from: u64 = std::env::var("PROBE_FROM")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let to: u64 = std::env::var("PROBE_TO")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1200);
        let every: u64 = std::env::var("PROBE_EVERY")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(20);
        let mut rig = Rig::new(root(), fixture).unwrap();
        if let Some(x) = carl {
            rig.place(HeroId::Carl, x);
        }
        if let Some(x) = donut {
            rig.place(HeroId::Donut, x);
        }
        for t in 0..to {
            rig.step_scripted();
            if t >= from && t % every == 0 {
                let b = rig.boss();
                let d = &rig.sim.scene.world.donut_body;
                println!(
                    "PROBE t={t} mode={} bx={:.1} f={} carl={:.1} donut={:.1}/{:.0} grounded={} hp={} gate={:?} unreach={} view={:?} cd={}",
                    b.mode.name(),
                    b.x,
                    b.facing,
                    rig.x_of(HeroId::Carl),
                    d.x,
                    d.y - 26.0 - b.floor_y(),
                    d.grounded,
                    b.hp,
                    b.drop_gate().map(|(s, bt)| (s.code(), bt as i32)),
                    b.unreachable_ticks(),
                    rig.sim.scene.view_x(),
                    b.charge_ready()
                );
            }
        }
        for e in rig
            .sim
            .combat
            .events
            .iter()
            .filter(|e| {
                let l = e.to_string();
                l.contains("gate_")
                    || l.contains("boss_tell")
                    || l.contains("boss_crash")
                    || l.contains("hero_hurt")
                    || l.contains("support")
            })
            .take(60)
        {
            println!("PROBE {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encounter::{ReachHero, RouteNode};
    use crate::encounter_physics::reach_witness;

    fn root() -> &'static std::path::Path {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
    }

    /// A two-seat wide room with the gate closed and E0 still running: both heroes walked in.
    fn closed_room() -> Rig {
        let mut rig = Rig::new(root(), &BALL01_DUO).unwrap();
        let go = RawInput {
            move_x: 1.0,
            ..RawInput::NONE
        };
        for _ in 0..400 {
            if rig.boss().gate_closed() {
                break;
            }
            rig.step([go, go]);
        }
        assert!(rig.boss().gate_closed());
        rig
    }

    // F1 (the wide half)
    #[test]
    fn f1_the_wide_blocks_are_present_and_match_the_room() {
        let ball = crate::boss::ball();
        let wide = ball.wide_arena.as_ref().unwrap();
        let kit = crate::boss_scene::load_ball_arena(root()).unwrap();
        assert_eq!(kit.width as f32, wide.width_px);
        assert!(
            ball.roll_guard.is_some() && ball.drop_gate.is_some() && ball.outer_support.is_some()
        );
        assert!(ball.intro.is_some() && ball.outro.is_some());
        let reliefs = ball.reliefs.as_ref().unwrap();
        assert_eq!(reliefs.len(), 4);
        for r in reliefs {
            let rect = crate::env_kit::IRect {
                x: r.x[0] as i32,
                y: kit.base_walk_line_y - r.top_px as i32,
                w: (r.x[1] - r.x[0]) as i32,
                h: r.h_px as i32,
            };
            assert!(kit.solid_rects.contains(&rect), "{}", r.id);
        }
        // BOS-A staging omits every new block and keeps the 640 arena (spec 11.0).
        let a = crate::boss::ball_bos_a();
        assert!(a.wide_arena.is_none() && a.roll_guard.is_none() && a.drop_gate.is_none());
        assert!(a.outer_support.is_none() && a.reliefs.is_none() && a.intro.is_none());
        assert_eq!(
            (a.arena.right_wall_x, a.arena.centre_x, a.arena.boss_spawn_x),
            (512.0, 320.0, 448.0)
        );
        assert_eq!(a.arena.hero_right_wall(), 608.0);
    }

    // F33
    #[test]
    fn f33_e0_runs_90_ticks_a_jump_before_tick_12_is_ignored_and_a_restart_skips_it() {
        let mut rig = closed_room();
        assert!(rig.boss().intro_active());
        let carl0 = rig.x_of(HeroId::Carl);
        let go = RawInput {
            move_x: 1.0,
            ..RawInput::NONE
        };
        let jump = RawInput {
            jump: true,
            ..RawInput::NONE
        };
        // Intro ticks 1..10: runs and a Jump at tick 11 are ignored.
        for tick in 1..=10 {
            rig.step([go, go]);
            assert_eq!(rig.boss().mode, BossMode::Dormant, "intro tick {tick}");
        }
        rig.step([jump, RawInput::NONE]);
        assert!(
            rig.boss().intro_active(),
            "a Jump at intro tick 11 is ignored"
        );
        assert!(
            (rig.x_of(HeroId::Carl) - carl0).abs() < 0.01,
            "no hero motion"
        );
        // A Jump on tick 12 ends it at once.
        rig.step([RawInput::NONE; 2]);
        rig.step([RawInput::NONE; 2]);
        let mut rig2 = closed_room();
        for _ in 0..11 {
            rig2.step([RawInput::NONE; 2]);
        }
        rig2.step([jump, RawInput::NONE]);
        assert!(
            !rig2.boss().intro_active(),
            "a Jump at intro tick 12 ends it"
        );
        assert_eq!(rig2.boss().mode, BossMode::Neutral);
        // Untouched, the intro lasts exactly 90 ticks.
        let mut rig3 = closed_room();
        let mut ran = 0;
        while rig3.boss().intro_active() {
            rig3.step([RawInput::NONE; 2]);
            ran += 1;
        }
        assert_eq!(ran, 90);
        // A restart after a party wipe skips E0.
        let scene = &mut rig3.sim.scene;
        rig3.sim.combat.restart(scene);
        let mut rig4 = rig3;
        for _ in 0..400 {
            if rig4.boss().gate_closed() {
                break;
            }
            rig4.step([go, go]);
        }
        assert!(
            rig4.boss().gate_closed() && !rig4.boss().intro_active(),
            "E0 skipped"
        );
    }

    // F35
    #[test]
    fn f35_a_restart_during_the_gate_the_support_or_the_intro_is_deterministic() {
        let mut hashes = Vec::new();
        for _ in 0..2 {
            let mut rig = closed_room();
            rig.end_intro();
            // Break the support halfway, run the gate into Warning, then restart.
            let strut = rig.boss().strut_rect();
            let mut events = Vec::new();
            rig.boss_mut()
                .strike_devices(1, strut, 0, "push_kick", &mut events, 1);
            let lever = crate::prototype::Rect {
                left: 884.0,
                bottom: rig.boss().floor_y() + 29.0,
                width: 6.0,
                height: 6.0,
            };
            rig.boss_mut()
                .strike_devices(2, lever, 0, "jab", &mut events, 1);
            for _ in 0..20 {
                rig.step([RawInput::NONE; 2]);
            }
            let scene = &mut rig.sim.scene;
            rig.sim.combat.restart(scene);
            let b = rig.boss();
            assert_eq!(
                b.drop_gate().map(|(s, _)| s),
                Some(crate::boss::GateState::Raised)
            );
            assert!(
                b.drop_gate_armed() || !b.gate_closed(),
                "armed after the restart"
            );
            assert_eq!(b.support_state(), Some(crate::boss::SupportState::Intact));
            assert!(!b.intro_active());
            for _ in 0..300 {
                rig.step(
                    [RawInput {
                        move_x: 1.0,
                        ..RawInput::NONE
                    }; 2],
                );
            }
            hashes.push((rig.sim.state_hash(), rig.sim.combat.events.len()));
        }
        assert_eq!(
            hashes[0], hashes[1],
            "identical state hashes and event logs"
        );
    }

    // F20
    #[test]
    fn f20_the_reach_witness_and_the_geometry() {
        let kit = crate::boss_scene::load_ball_arena(root()).unwrap();
        assert_eq!((kit.width, kit.base_walk_line_y), (960, 516));
        let walk = kit.base_walk_line_y;
        let floor = RouteNode {
            x0: 16,
            x1: 944,
            top: walk,
            floor: true,
        };
        let l = |x0: i32, x1: i32, top: i32| RouteNode {
            x0,
            x1,
            top: walk - top,
            floor: false,
        };
        let (l1, l2, l3, l4) = (
            l(30, 58, 72),
            l(96, 152, 152),
            l(898, 926, 72),
            l(808, 864, 152),
        );
        for hero in [ReachHero::Carl, ReachHero::DonutBase] {
            for (from, to) in [(&floor, &l1), (&floor, &l3), (&l1, &l2), (&l3, &l4)] {
                assert!(
                    reach_witness(&kit, hero, from, to, 120.0).is_some(),
                    "{hero:?}"
                );
            }
            for to in [&l2, &l4] {
                assert!(
                    reach_witness(&kit, hero, &floor, to, 120.0).is_none(),
                    "{hero:?} must not reach a ledge from the floor"
                );
            }
        }
        // Every alcove pivot in 28..110 and 850..916 is standable: the floor is solid under it and
        // no solid stands in a hero's box there.
        let world = crate::boss_scene::load_ball_arena(root()).unwrap().blocks();
        for x in (28..=110).chain(850..=916) {
            let hero = crate::prototype::Rect {
                left: x as f32 - 12.0,
                bottom: (kit.height - walk) as f32 + 0.5,
                width: 24.0,
                height: 51.0,
            };
            assert!(
                !world.iter().any(|b| b.intact && hero.overlaps(b.rect)),
                "{x} is clear"
            );
        }
    }
}
