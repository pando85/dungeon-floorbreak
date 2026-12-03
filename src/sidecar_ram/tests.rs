//! ENEMY-2: the Copper Chopper's domain tests (`docs/01-design/floor-01-remaining-enemies.md` section 8): the tell
//! and the charge, the target point, the ram as the only hitbox, the jump, the crash, the brake and the rest, the
//! in-view rule (parked and creeping) and a hit that moves nothing.

use super::*;
use crate::boss::HeroView;
use crate::prototype::Block;

fn rect(left: f32, bottom: f32, w: f32, h: f32) -> Rect {
    Rect {
        left,
        bottom,
        width: w,
        height: h,
    }
}

fn hero_at(x: f32, foot: f32) -> HeroView {
    HeroView {
        id: HeroId::Carl,
        present: true,
        x,
        foot_y: foot,
        grounded: foot == 0.0,
        hurt: rect(x - 12.0, foot, 24.0, 52.0),
        vulnerable: true,
        bot: false,
    }
}

fn donut_parked() -> HeroView {
    HeroView {
        id: HeroId::Donut,
        present: false,
        x: 0.0,
        foot_y: 0.0,
        grounded: true,
        hurt: rect(0.0, 0.0, 20.0, 24.0),
        vulnerable: false,
        bot: true,
    }
}

struct Rig {
    c: Chopper,
    faces: Vec<CrashFace>,
    hero: HeroView,
    view: (f32, f32),
    tick: u64,
    acts: Vec<YardAct>,
    blows: usize,
}

impl Rig {
    fn new(x: f32, hero_x: f32) -> Self {
        let t = YardTuning::active();
        Self {
            c: Chopper::new(
                t,
                &RamSpawn {
                    index: 0,
                    x,
                    floor_y: 0.0,
                    trigger_x: Some(0.0),
                    delay_ticks: 0,
                    facing: -1,
                },
            ),
            faces: Vec::new(),
            hero: hero_at(hero_x, 0.0),
            view: (hero_x - 96.0, hero_x - 96.0 + 640.0),
            tick: 0,
            acts: Vec::new(),
            blows: 0,
        }
    }

    fn step(&mut self) -> (YardStep, Option<RamCrash>) {
        self.tick += 1;
        let heroes = [self.hero, donut_parked()];
        let solids: Vec<Block> = Vec::new();
        let ctx = SwarmCtx {
            tick: self.tick,
            heroes: &heroes,
            solids: &solids,
            walls: (0.0, 2048.0),
            view_x: self.view,
            token_free: true,
        };
        let mut out = YardStep::default();
        let crash = self
            .c
            .step(YardTuning::active(), &ctx, &self.faces, &mut out);
        self.acts.extend(out.acts.iter().copied());
        self.blows += out.blows.len();
        (out, crash)
    }

    fn until(&mut self, state: RamState, limit: u32) {
        for _ in 0..limit {
            if self.c.state == state {
                return;
            }
            self.step();
        }
        panic!("never reached {state:?}, stuck in {:?}", self.c.state);
    }
}

#[test]
fn it_tells_for_48_ticks_locks_the_target_plus_128_and_charges_at_220_px_s() {
    let t = YardTuning::active();
    let mut rig = Rig::new(1568.0, 1300.0);
    rig.until(RamState::Tell, 100);
    let started = rig.tick;
    assert_eq!(rig.c.tell_start_tick(), started);
    rig.until(RamState::Charge, 80);
    assert_eq!(rig.tick - started, 48, "the tell is 48 ticks");
    // The target point: the hero's x on the last tell tick, plus the overshoot in the charge direction.
    assert_eq!(rig.c.target_x(), 1300.0 - 128.0);
    assert_eq!(rig.c.dir(), -1);
    let x0 = rig.c.x;
    rig.step();
    assert!((x0 - rig.c.x - t.sidecar_ram.charge_px_tick).abs() < 0.001);
    assert!((t.sidecar_ram.charge_px_tick * 60.0 - 220.0).abs() < 0.1);
}

#[test]
fn the_ram_is_the_only_hitbox_hits_a_hero_once_and_passes_over_a_jumper() {
    let t = YardTuning::active();
    let mut rig = Rig::new(1568.0, 1500.0);
    rig.until(RamState::Charge, 200);
    let ram = rig.c.live_ram_box(t).expect("a live ram box in Charge");
    assert_eq!(ram.height, 28.0, "tops out at 28 px");
    let mut hits = 0;
    for _ in 0..40 {
        let (out, _) = rig.step();
        hits += out.blows.len();
        for b in &out.blows {
            assert_eq!(b.damage, 2);
            assert!(b.knock_vx < 0.0, "in the charge direction");
        }
    }
    assert_eq!(hits, 1, "one hit per hero and charge");
    // No other state has a ram box: nothing else of it hurts.
    let mut rest = Rig::new(1568.0, 1500.0);
    assert!(rest.c.live_ram_box(t).is_none());
    rest.until(RamState::Tell, 100);
    assert!(rest.c.live_ram_box(t).is_none());
    // A hero whose feet are at 28 px or higher is never hit.
    let mut jumper = Rig::new(1568.0, 1500.0);
    jumper.until(RamState::Charge, 200);
    jumper.hero = hero_at(1500.0, 28.0);
    for _ in 0..60 {
        jumper.hero = hero_at(1500.0, 28.0);
        let (out, _) = jumper.step();
        assert!(out.blows.is_empty());
    }
    assert_eq!(jumper.blows, 0);
}

#[test]
fn a_crash_solid_wrecks_it_at_any_hp_flush_with_the_face_and_credits_the_target() {
    let mut rig = Rig::new(1568.0, 1330.0);
    // The scrap stack: a 32 x 48 face whose right edge is at 1248.
    rig.faces.push(CrashFace {
        rect: rect(1216.0, 0.0, 32.0, 48.0),
        id: 0,
        prop: Some(0),
    });
    rig.until(RamState::Charge, 200);
    let mut crash = None;
    for _ in 0..200 {
        let (_, c) = rig.step();
        if c.is_some() {
            crash = c;
            break;
        }
    }
    let crash = crash.expect("it crashed into the stack");
    assert_eq!(
        (crash.solid, crash.prop, crash.player),
        (0, Some(0), Some(0))
    );
    assert_eq!(crash.x, 1248.0);
    assert_eq!(rig.c.state, RamState::Down);
    assert!(!rig.c.alive());
    assert_eq!(rig.c.crashed(), Some(1248.0));
    // The ram front (54 px ahead of the pivot, facing left) is flush with the face.
    assert!((rig.c.x - 54.0 - 1248.0).abs() < 0.001);
    assert!(
        rig.acts
            .iter()
            .any(|a| matches!(a, YardAct::Crash { solid: 0, .. }))
    );
}

#[test]
fn the_side_bound_is_a_crash_solid_too() {
    let mut rig = Rig::new(120.0, 20.0);
    rig.view = (0.0, 640.0);
    rig.until(RamState::Charge, 200);
    let mut crash = None;
    for _ in 0..200 {
        crash = crash.or(rig.step().1);
    }
    let crash = crash.expect("it hit the left bound");
    assert_eq!(crash.solid, CRASH_WORLD_BOUND);
    assert_eq!(crash.x, 0.0);
}

#[test]
fn with_no_solid_before_the_target_it_brakes_turns_and_rests_72_ticks() {
    let t = YardTuning::active();
    let mut rig = Rig::new(1568.0, 1500.0);
    rig.hero = hero_at(1500.0, 28.0); // never hit
    rig.view = (0.0, 2048.0); // always in view: it tells again straight after the rest
    rig.until(RamState::Charge, 200);
    for _ in 0..400 {
        rig.hero = hero_at(rig.hero.x, 28.0);
        rig.step();
        if rig.c.state == RamState::Brake {
            break;
        }
    }
    assert_eq!(rig.c.state, RamState::Brake);
    let at = rig.c.x;
    assert!(at <= rig.c.target_x() + t.sidecar_ram.charge_px_tick);
    let brake_start = rig.tick;
    rig.until(RamState::Turn, 40);
    assert_eq!(rig.tick - brake_start, 20, "the brake is 20 ticks");
    let turn_start = rig.tick;
    rig.until(RamState::Rest, 40);
    assert_eq!(rig.tick - turn_start, 8, "the turn is 8 ticks");
    let rest_start = rig.tick;
    rig.until(RamState::Tell, 200);
    assert_eq!(rig.tick - rest_start, 72, "the punish window is 72 ticks");
    assert!(rig.c.alive());
}

#[test]
fn parked_it_waits_for_the_trigger_plus_20_and_for_its_whole_body_in_view() {
    let mut rig = Rig::new(1568.0, 1200.0);
    // Out of view (the view's right edge is 1504, the body spans 1524 to 1612): parked for 600 ticks.
    rig.view = (864.0, 1504.0);
    for _ in 0..600 {
        let (out, _) = rig.step();
        assert!(out.acts.iter().all(|a| !matches!(a, YardAct::Tell { .. })));
    }
    assert_eq!(rig.c.state, RamState::Parked);
    // The first tick the body is fully inside the view, it tells.
    rig.view = (1000.0, 1640.0);
    rig.step();
    assert_eq!(rig.c.state, RamState::Tell);
}

#[test]
fn out_of_view_after_a_rest_it_creeps_without_a_ram_box_then_tells_once_in_view() {
    let t = YardTuning::active();
    let mut rig = Rig::new(1568.0, 1500.0);
    rig.hero = hero_at(1500.0, 28.0);
    rig.until(RamState::Rest, 600);
    // The camera leaves the machine behind.
    rig.view = (rig.c.x - 800.0, rig.c.x - 800.0 + 640.0);
    rig.until(RamState::Creep, 200);
    let x0 = rig.c.x;
    for _ in 0..30 {
        let (out, _) = rig.step();
        assert!(out.blows.is_empty() && rig.c.live_ram_box(t).is_none());
    }
    assert!((x0 - rig.c.x).abs() > 20.0, "it creeps at 1 px per tick");
    assert!((x0 - rig.c.x).abs() <= 30.5);
    rig.view = (rig.c.x - 200.0, rig.c.x - 200.0 + 640.0);
    rig.step();
    assert_eq!(rig.c.state, RamState::Tell);
}

#[test]
fn a_hit_never_moves_or_interrupts_it_and_a_swat_does_nothing() {
    let t = YardTuning::active();
    let mut rig = Rig::new(1568.0, 1500.0);
    rig.until(RamState::Charge, 200);
    let (x, state) = (rig.c.x, rig.c.state);
    let mut out = YardStep::default();
    let outcome = rig
        .c
        .hit(t, rig.tick, HitKind::Melee, 1, &mut out)
        .expect("a hit lands");
    assert_eq!(outcome.hp_left, 7);
    assert_eq!(
        (rig.c.x, rig.c.state),
        (x, state),
        "a vehicle: no knock, no interruption"
    );
    assert!(rig.c.hit(t, rig.tick, HitKind::Swat, 0, &mut out).is_none());
    // Eight hits wreck it.
    let mut last = None;
    for _ in 0..7 {
        last = rig.c.hit(t, rig.tick, HitKind::Melee, 1, &mut out);
    }
    assert!(last.unwrap().defeated);
    assert_eq!(rig.c.state, RamState::Down);
    assert!(rig.c.crashed().is_none(), "a wreck by hits is no crash");
}
