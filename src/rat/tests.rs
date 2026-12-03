//! ENEMY-1: the rat machine, headless (spec section 3).

use super::*;
use crate::boss::HeroView;
use crate::prototype::Block;
use crate::swarmer::SwarmTuning;

const FLOOR: f32 = 100.0;

fn t() -> &'static SwarmTuning {
    SwarmTuning::active()
}

fn carl(x: f32, grounded: bool) -> HeroView {
    HeroView {
        id: HeroId::Carl,
        present: true,
        x,
        foot_y: FLOOR,
        grounded,
        hurt: Rect {
            left: x - 12.0,
            bottom: FLOOR,
            width: 24.0,
            height: 52.0,
        },
        vulnerable: true,
        bot: false,
    }
}

fn nobody() -> HeroView {
    HeroView {
        id: HeroId::Donut,
        present: false,
        x: 0.0,
        foot_y: FLOOR,
        grounded: true,
        hurt: Rect {
            left: 0.0,
            bottom: FLOOR,
            width: 20.0,
            height: 24.0,
        },
        vulnerable: false,
        bot: true,
    }
}

fn rat_at(x: f32, facing: i8) -> Rat {
    Rat::new(
        t(),
        &RatSpawn {
            index: 0,
            x,
            floor_y: FLOOR,
            home: x,
            trigger_x: Some(0.0),
            delay_ticks: 0,
            facing,
            corridor: None,
        },
    )
}

struct Ctx<'a> {
    heroes: [HeroView; 2],
    solids: &'a [Block],
    view: (f32, f32),
    token: bool,
}

fn step(r: &mut Rat, tick: u64, c: &Ctx<'_>) -> SwarmStep {
    let mut out = SwarmStep::default();
    r.step(
        t(),
        &SwarmCtx {
            tick,
            heroes: &c.heroes,
            solids: c.solids,
            walls: (0.0, 2048.0),
            view_x: c.view,
            token_free: c.token,
        },
        &mut out,
    );
    out
}

fn world(carl_x: f32) -> Ctx<'static> {
    Ctx {
        heroes: [carl(carl_x, true), nobody()],
        solids: &[],
        view: (0.0, 2000.0),
        token: true,
    }
}

#[test]
fn a_rat_is_asleep_until_a_hero_crosses_its_trigger() {
    let mut r = Rat::new(
        t(),
        &RatSpawn {
            index: 0,
            x: 600.0,
            floor_y: FLOOR,
            home: 600.0,
            trigger_x: Some(384.0),
            delay_ticks: 20,
            facing: -1,
            corridor: None,
        },
    );
    for tick in 1..=30u64 {
        step(&mut r, tick, &world(300.0));
        assert_eq!(r.state, RatState::Idle);
        assert!(!r.awake());
    }
    let out = step(&mut r, 31, &world(390.0));
    assert!(out.acts.iter().any(|a| matches!(a, SwarmAct::Wake { .. })));
    assert_eq!(r.state, RatState::Waking, "the roster delay counts down");
    assert!(r.awake(), "woken counts toward the living cap");
    for tick in 32..=52u64 {
        step(&mut r, tick, &world(390.0));
    }
    assert_eq!(r.state, RatState::Hunt);
}

#[test]
fn the_tell_is_24_ticks_the_bite_opens_on_26_and_the_attack_ends_on_36() {
    let mut r = rat_at(600.0, -1);
    // Carl at a front gap of 25 (<= the tell range 30).
    let c = world(600.0 - 12.0 - 25.0);
    let out = step(&mut r, 1, &c);
    assert_eq!(r.state, RatState::Hunt, "the wake tick");
    let _ = out;
    let out = step(&mut r, 2, &c);
    assert_eq!(r.state, RatState::Tell);
    assert!(out.tell_started && r.holds_token());
    let tell_tick = 2u64;
    let mut bite_tick = None;
    let mut blows = 0;
    let mut end_tick = None;
    for tick in 3..=120u64 {
        let out = step(&mut r, tick, &c);
        blows += out.blows.len();
        if bite_tick.is_none() && !out.blows.is_empty() {
            bite_tick = Some(tick);
        }
        if end_tick.is_none() && r.state == RatState::Skitter {
            end_tick = Some(tick);
            break;
        }
    }
    assert_eq!(
        bite_tick.unwrap() - tell_tick,
        26,
        "the bite opens on attack tick 26"
    );
    assert_eq!(
        end_tick.unwrap() - tell_tick,
        36,
        "the attack lasts 36 ticks"
    );
    assert_eq!(blows, 1, "one bite per lunge and hero");
    assert!(
        !r.holds_token(),
        "the token is released at the end of the lunge"
    );
    // The lunge moves the body only on its frames: net +6 px toward Carl (to -x).
    assert!((600.0 - r.x - 6.0).abs() < 0.01, "net 6 px, at {}", r.x);
}

#[test]
fn a_rat_does_not_tell_without_the_token_the_view_or_a_grounded_target() {
    let near = 600.0 - 12.0 - 25.0;
    let mut r = rat_at(600.0, -1);
    let mut c = world(near);
    c.token = false;
    for tick in 1..=10u64 {
        step(&mut r, tick, &c);
        assert_ne!(r.state, RatState::Tell, "no free token");
    }
    let mut r = rat_at(600.0, -1);
    let mut c = world(near);
    c.view = (700.0, 2000.0);
    for tick in 1..=10u64 {
        step(&mut r, tick, &c);
        assert_ne!(r.state, RatState::Tell, "the idle body is outside the view");
    }
    let mut r = rat_at(600.0, -1);
    let mut c = world(near);
    c.heroes[0].grounded = false;
    for tick in 1..=10u64 {
        step(&mut r, tick, &c);
        assert_ne!(
            r.state,
            RatState::Tell,
            "an airborne target is not tell-worthy"
        );
    }
}

#[test]
fn the_cooldown_is_60_ticks_from_the_end_of_the_attack() {
    let mut r = rat_at(600.0, -1);
    let c = world(600.0 - 12.0 - 25.0);
    let mut tells = Vec::new();
    let mut ended = None;
    for tick in 1..=300u64 {
        let out = step(&mut r, tick, &c);
        if out.tell_started {
            tells.push(tick);
        }
        if ended.is_none() && r.state == RatState::Skitter {
            ended = Some(tick);
        }
    }
    assert!(tells.len() >= 2, "{tells:?}");
    let ended = ended.unwrap();
    // The skitter backs off 24 px, so the second tell waits for the cooldown from the end of the attack.
    assert!(
        tells[1] >= ended + 60,
        "second tell {} vs attack end {}",
        tells[1],
        ended
    );
}

#[test]
fn a_hero_beyond_the_leash_sends_it_home_and_a_hero_back_inside_wakes_the_hunt() {
    let mut r = rat_at(600.0, -1);
    let far = world(600.0 + 256.0 + 40.0);
    step(&mut r, 1, &far);
    step(&mut r, 2, &far);
    assert_eq!(r.state, RatState::Return);
    for tick in 3..=20u64 {
        step(&mut r, tick, &far);
    }
    assert_eq!(r.state, RatState::Idle);
    assert!((r.x - 600.0).abs() < 0.01, "home again");
    step(&mut r, 21, &world(600.0 + 100.0));
    assert_eq!(r.state, RatState::Hunt, "a hero back inside the leash");
}

/// ENEMY-AD-CORRIDOR (ENEMY-Q27): inside the corridor span a woken rat never gives up whatever the leash says;
/// the leash applies only once every hero has left the span.
#[test]
fn a_hero_inside_the_corridor_keeps_every_rat_hunting_whatever_the_leash_says() {
    let mut corridor = rat_at(600.0, -1);
    corridor.corridor = Some((384.0, 1152.0));
    let mut plain = rat_at(600.0, -1);
    // 1100 is 500 px from home (leash 256) and inside the corridor.
    let hero_in = world(1100.0);
    for tick in 1..=40u64 {
        step(&mut corridor, tick, &hero_in);
        step(&mut plain, tick, &hero_in);
    }
    assert_ne!(corridor.state, RatState::Return);
    assert_ne!(corridor.state, RatState::Idle);
    assert!(
        corridor.x > 600.0,
        "it hunts down the corridor: {}",
        corridor.x
    );
    assert!(
        matches!(plain.state, RatState::Return | RatState::Idle),
        "the same rat without a corridor gives up"
    );
    // Every hero out of the span (back behind the trigger): the leash applies again.
    let behind = world(300.0);
    for tick in 41..=45u64 {
        step(&mut corridor, tick, &behind);
    }
    assert_eq!(corridor.state, RatState::Return);
    // A hero past the grate is also out of the span.
    let mut past = rat_at(600.0, -1);
    past.corridor = Some((384.0, 1152.0));
    step(&mut past, 1, &world(1300.0));
    step(&mut past, 2, &world(1300.0));
    assert_eq!(past.state, RatState::Return);
}

#[test]
fn any_damaging_hit_defeats_a_rat_a_swat_flips_it_for_30_ticks() {
    let mut r = rat_at(600.0, -1);
    let c = world(500.0);
    step(&mut r, 1, &c);
    let swat = r.hit(t(), HitKind::Swat, 0).unwrap();
    assert!(!swat.defeated && r.hp == 1);
    assert_eq!(r.state, RatState::Stun);
    for tick in 2..=31u64 {
        step(&mut r, tick, &c);
    }
    assert_eq!(r.state, RatState::Hunt, "30 ticks of stun");
    assert!(r.cooldown_left() > 0, "the cooldown restarts");
    assert!(r.hit(t(), HitKind::Melee, 0).is_none());
    let kill = r.hit(t(), HitKind::Melee, 1).unwrap();
    assert!(kill.defeated);
    assert!(r.hurtbox(t()).is_none(), "a down rat has no hurtbox");
    assert!(r.hit(t(), HitKind::Melee, 1).is_none());
}

#[test]
fn the_hurtbox_rises_in_the_lunge_so_a_timed_kick_or_bolt_counters_it() {
    let t = t();
    let mut r = rat_at(600.0, -1);
    assert_eq!(r.hurtbox(t).unwrap().height, 12.0);
    let c = world(600.0 - 12.0 - 25.0);
    let mut in_lunge = None;
    for tick in 1..=60u64 {
        step(&mut r, tick, &c);
        if r.state == RatState::Lunge {
            in_lunge = r.hurtbox(t);
            break;
        }
    }
    assert_eq!(
        in_lunge.unwrap().height,
        20.0,
        "the lunge hurtbox is 20 px tall"
    );
}
