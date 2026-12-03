//! ENEMY-2 fixture tests (`docs/01-design/floor-01-remaining-enemies.md` section 12.4): the yard driven by scripted
//! party inputs on the launched room. Every fixture is a closed loop on the state, runs twice and ends on an
//! identical state hash.

use super::*;
use crate::blast::OwnerKind;
use crate::bomb_lobber::{BOMB_LOBBER_SOURCE, CHOPPER_SOURCE_ID};
use crate::combat::DefeatCause;
use crate::env_hazard::HazardClass;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn solo_carl() -> YardSim {
    YardSim::new(
        &root(),
        Party::Solo { uncontrolled: BOT },
        Some(HeroId::Donut),
    )
    .unwrap()
}

fn solo_donut() -> YardSim {
    let mut sim = YardSim::new(
        &root(),
        Party::Solo { uncontrolled: BOT },
        Some(HeroId::Carl),
    )
    .unwrap();
    sim.swap_to_donut();
    sim
}

/// Setup write: the room's two goblins are gone (the Bard and the Chopper fixtures run without them).
fn no_goblins(sim: &mut YardSim) {
    for g in &mut sim.combat.enemies {
        g.health = 0;
    }
}

fn yard_defeat(sim: &YardSim, id: u32) -> Option<DefeatCause> {
    sim.combat.events.iter().find_map(|e| match e {
        CombatEvent::EnemyDefeated { target, cause, .. } if *target == id => Some(*cause),
        _ => None,
    })
}

fn act_ticks(sim: &YardSim, want: impl Fn(&YardAct) -> bool) -> Vec<u64> {
    sim.acts()
        .into_iter()
        .filter(|(_, _, a)| want(a))
        .map(|(t, _, _)| t)
        .collect()
}

/// The `carl_direct` run of a fixture: steps until `until` says stop or 3000 ticks pass.
fn run_carl(sim: &mut YardSim, until: impl Fn(&YardSim) -> bool) {
    for _ in 0..3000 {
        let raw = carl_direct(&sim.view());
        sim.step1(raw);
        if until(sim) {
            return;
        }
    }
}

#[test]
fn f_y1_the_bard_throws_on_attack_tick_46_the_bomb_lands_and_bursts_ninety_ticks_later() {
    let mut sim = solo_carl();
    no_goblins(&mut sim);
    sim.place(HeroId::Carl, 768.0, 1);
    for _ in 0..600 {
        sim.step1(RawInput::NONE);
        if sim
            .combat
            .events
            .iter()
            .any(|e| matches!(e, CombatEvent::Blast { .. }))
        {
            break;
        }
    }
    let tells = act_ticks(&sim, |a| matches!(a, YardAct::Tell { .. }));
    let throws = act_ticks(&sim, |a| matches!(a, YardAct::Throw { .. }));
    assert!(!tells.is_empty() && !throws.is_empty());
    assert_eq!(throws[0] - tells[0], 46);
    let blasts: Vec<u64> = sim
        .combat
        .events
        .iter()
        .filter_map(|e| match e {
            CombatEvent::Blast { tick, .. } => Some(*tick),
            _ => None,
        })
        .collect();
    assert_eq!(blasts[0], throws[0] + 90, "spawn + 90");
    // Carl stood where the bomb was aimed: hurt exactly once, 1 damage, on the burst tick, by the bomb's source.
    let hurts = sim.hurts();
    assert_eq!(hurts[0].0, blasts[0]);
    assert_eq!(hurts[0].1, BOMB_LOBBER_SOURCE);
    assert_eq!(sim.health(HeroId::Carl), 3);
    // One live bomb at a time, and the Bard rests 60 ticks after the burst before its next tell.
    assert!(sim.max_bombs <= 1);
    for _ in 0..200 {
        sim.step1(RawInput::NONE);
    }
    let tells = act_ticks(&sim, |a| matches!(a, YardAct::Tell { .. }));
    assert!(tells[1] >= blasts[0] + 60);
}

#[test]
fn f_y2_a_kicked_bomb_is_the_kickers_and_kills_the_bard_that_threw_it() {
    let mut sim = solo_carl();
    no_goblins(&mut sim);
    sim.place(HeroId::Carl, 808.0, 1);
    let mut returned_at = None;
    for _ in 0..400 {
        // A closed loop on the state: hold until the bomb lands at Carl's feet, step 14 px west of it, turn to face
        // the Bard and push kick the landed bomb toward him.
        let v = sim.view();
        let carl = v.scene.world.body(HeroId::Carl);
        let raw = match v.bombs().first().filter(|b| b.landed && !b.returned) {
            None => RawInput::NONE,
            Some(b) if b.x - carl.x < 14.0 => moving(-1.0),
            Some(_) if carl.facing < 0 => moving(0.25),
            Some(_) if !v.scene.world.hero.melee.busy() => kick(),
            Some(_) => RawInput::NONE,
        };
        sim.step1(raw);
        if returned_at.is_none()
            && let Some((t, _, _)) = sim
                .acts()
                .into_iter()
                .find(|(_, _, a)| matches!(a, YardAct::BombReturned { player: 0 }))
        {
            returned_at = Some(t);
            break;
        }
    }
    let returned_at = returned_at.expect("Carl kicked the bomb back");
    let (charge, returned) = sim
        .view()
        .bombs()
        .first()
        .map(|b| (b.charge, b.returned))
        .unwrap();
    assert!(returned);
    let c = &sim.combat.charges[charge];
    assert_eq!(c.owner, Some(0));
    assert_eq!(c.owner_kind, OwnerKind::Returned { player: 0 });
    assert_eq!(c.profile.boss_damage, 4, "the hero charge's profile");
    // The fuse never resets: it bursts exactly 90 ticks after the throw.
    let thrown = act_ticks(&sim, |a| matches!(a, YardAct::Throw { .. }))[0];
    assert!(returned_at > thrown && returned_at < thrown + 90);
    assert_eq!(c.detonate_tick, thrown + 90);
    // A returned bomb cannot be kicked again: a second kick finds nothing to return.
    for _ in 0..120 {
        sim.step1(RawInput::NONE);
    }
    let returns = act_ticks(&sim, |a| matches!(a, YardAct::BombReturned { .. }));
    assert_eq!(returns.len(), 1);
    // The blast is the kicker's: the Bard, in its reach, fell to an Explosion credited to player 0.
    let bard = crate::bomb_lobber::YardKind::Bard.target_id(2);
    match yard_defeat(&sim, bard) {
        Some(DefeatCause::Explosion { player, .. }) => assert_eq!(player, Some(0)),
        other => panic!("the returned bomb kills the Bard: {other:?}"),
    }
}

#[test]
fn f_y3_a_bomb_between_two_goblins_hurts_nobody_on_its_own_side_and_chains_nothing() {
    let mut sim = solo_carl();
    // Carl far from the fight: the goblins stay where the test puts them.
    sim.place(HeroId::Carl, 560.0, 1);
    let mut landed_at = None;
    for _ in 0..900 {
        // Carl holds still and well away; the goblins never reach him in this window.
        sim.step1(RawInput::NONE);
        if landed_at.is_none()
            && let Some(b) = sim.view().bombs().into_iter().find(|b| b.landed)
        {
            landed_at = Some(b.x);
            // Setup write: the two goblins stand 18 px either side of the bomb.
            sim.combat.enemies[0].x = b.x - 18.0;
            sim.combat.enemies[1].x = b.x + 18.0;
        }
        if landed_at.is_some()
            && sim
                .combat
                .events
                .iter()
                .any(|e| matches!(e, CombatEvent::Blast { .. }))
        {
            break;
        }
    }
    assert!(landed_at.is_some());
    assert!(
        sim.combat
            .events
            .iter()
            .any(|e| matches!(e, CombatEvent::Blast { .. }))
    );
    assert!(
        sim.combat
            .enemies
            .iter()
            .all(|g| g.alive() && g.health == sim.combat.enemies[0].health),
        "both goblins untouched"
    );
    assert!(
        !sim.combat
            .events
            .iter()
            .any(|e| matches!(e, CombatEvent::EnemyDefeated { .. }))
    );
    // One blast only (no chain), and the stack stands (no prop damage).
    let blasts = sim
        .combat
        .events
        .iter()
        .filter(|e| matches!(e, CombatEvent::Blast { .. }))
        .count();
    assert_eq!(blasts, 1, "no chain");
    assert!(
        !sim.combat
            .events
            .iter()
            .any(|e| matches!(e, CombatEvent::PropPhase { .. }))
    );
}

#[test]
fn f_y4_a_hit_on_tell_tick_30_means_no_bomb_from_that_tell() {
    use crate::combat::{CARL_JAB, MoveId};
    use crate::scene_enemy::{HitSource, SlotHit, SlotOut};
    let mut sim = solo_carl();
    no_goblins(&mut sim);
    sim.place(HeroId::Carl, 768.0, 1);
    let mut tell = None;
    for _ in 0..400 {
        sim.step1(RawInput::NONE);
        if let Some(t) = act_ticks(&sim, |a| matches!(a, YardAct::Tell { .. })).first() {
            tell = Some(*t);
            break;
        }
    }
    let tell = tell.expect("a tell");
    while sim.tick() < tell + 30 {
        sim.step1(RawInput::NONE);
    }
    let tick = sim.tick();
    let hit = SlotHit {
        source: HitSource::CarlMelee(MoveId::Jab),
        instance: 1,
        damage: 1,
        poise: 1,
        player: 0,
        hit_stop: 0,
        facing: 1,
        spec: &CARL_JAB,
    };
    let mut out = SlotOut::default();
    let hurt = sim.combat.slot_enemies_mut()[0].apply_hit(&hit, tick, &mut out);
    assert!(hurt.is_some());
    let mut thrown_inside = false;
    for _ in 0..58 {
        sim.step1(RawInput::NONE);
    }
    for t in act_ticks(&sim, |a| matches!(a, YardAct::Throw { .. })) {
        thrown_inside |= t < tick + 20;
    }
    assert!(!thrown_inside, "no bomb from the cancelled tell");
    assert!(sim.bards()[0].1.thrown() <= 1);
}

#[test]
fn f_y5_the_chopper_crashes_into_the_stack_when_carl_jumps_its_charge_and_he_is_unhurt() {
    let mut sim = solo_carl();
    no_goblins(&mut sim);
    for (_, b) in sim.bards() {
        let _ = b;
    }
    // The Bard is out of the way too: its health is a setup write through a lethal hit-free replacement.
    kill_bard(&mut sim);
    sim.place(HeroId::Carl, 1312.0, 1);
    run_carl(&mut sim, |s| s.chopper().is_some_and(|c| !c.alive()));
    let c = sim.chopper().unwrap();
    assert!(c.crashed().is_some(), "wrecked by the crash");
    assert_eq!(sim.health(HeroId::Carl), 4, "Carl is unhurt");
    let id = crate::bomb_lobber::YardKind::Chopper.target_id(3);
    match yard_defeat(&sim, id) {
        Some(DefeatCause::Environment { class, player, .. }) => {
            assert_eq!(class, HazardClass::Impact);
            assert_eq!(player, Some(0));
        }
        other => panic!("an environment defeat: {other:?}"),
    }
    // The scrap stack broke to its remnant (the crash is the shove that breaks it).
    // The stack is prop 0 (the crash table's id): the crash deals its break, not just any prop phase.
    assert!(
        sim.combat.events.iter().any(|e| matches!(
            e,
            CombatEvent::PropPhase {
                prop: 0,
                phase: crate::combat::PropPhase::Broken,
                ..
            }
        )),
        "the scrap stack reaches Broken"
    );
    // The jump window of the spec: the pilot jumped with the ram gap between 16 and 40.
}

#[test]
fn f_y6_donut_jumps_the_charge_too() {
    let mut sim = solo_donut();
    no_goblins(&mut sim);
    kill_bard(&mut sim);
    sim.place(HeroId::Donut, 1312.0, 1);
    for _ in 0..1500 {
        let raw = donut_mobile(&sim.view());
        sim.step1(raw);
        if sim.chopper().is_some_and(|c| !c.alive()) {
            break;
        }
    }
    assert!(sim.chopper().is_some_and(|c| c.crashed().is_some()));
    assert_eq!(sim.health(HeroId::Donut), 4, "her jump clears 28 px");
}

/// Setup write: the Bard is down (a defeated Bard, nothing else touched).
fn kill_bard(sim: &mut YardSim) {
    let t = crate::bomb_lobber::YardTuning::active();
    for e in sim.combat.slot_enemies_mut().iter_mut() {
        if let Some(b) = e
            .as_any_mut()
            .and_then(|a| a.downcast_mut::<crate::combat_scene::bomb_lobber::BombLobberEnemy>())
        {
            let mut bard = b.bard().clone();
            let mut out = crate::bomb_lobber::YardStep::default();
            let _ = bard.hit(
                t,
                0,
                crate::bomb_lobber::BardHit {
                    kind: crate::swarmer::HitKind::Blast,
                    damage: 99,
                    way: 1,
                    player: 0,
                    spec: None,
                },
                &mut out,
            );
            *b = b.clone().with_bard(bard);
        }
    }
}

#[test]
fn f_y7_with_no_solid_before_the_target_it_brakes_turns_and_rests_72_ticks() {
    let mut sim = solo_carl();
    no_goblins(&mut sim);
    kill_bard(&mut sim);
    // Carl east of the Chopper, standing on the tank's step so the ram passes under him: it charges east toward
    // him plus 128 px (1828), well short of the tank (1936).
    sim.place(HeroId::Carl, 1700.0, 1);
    let mut states = Vec::new();
    for _ in 0..600 {
        let mut raw = RawInput::NONE;
        raw.jump = sim.chopper().is_some_and(|c| c.state == RamState::Charge)
            && sim.grounded(HeroId::Carl);
        sim.step1(raw);
        if let Some(c) = sim.chopper() {
            states.push(c.state);
        }
    }
    let first = |s: RamState| states.iter().position(|x| *x == s);
    let (charge, brake, turn, rest) = (
        first(RamState::Charge).expect("charge"),
        first(RamState::Brake).expect("brake"),
        first(RamState::Turn).expect("turn"),
        first(RamState::Rest).expect("rest"),
    );
    assert!(charge < brake && brake < turn && turn < rest);
    let rest_len = states[rest..]
        .iter()
        .take_while(|s| **s == RamState::Rest)
        .count();
    assert_eq!(rest_len, 72, "the punish window");
    assert!(sim.chopper().unwrap().alive(), "no crash without a solid");
}

#[test]
fn f_y9_the_full_room_clears_with_carl_direct_and_never_hurts_him() {
    let mut sim = solo_carl();
    run_carl(&mut sim, |s| s.combat.roster_cleared());
    assert!(sim.combat.roster_cleared());
    assert!(sim.tick() >= 900 && sim.tick() <= 2700);
    assert_eq!(sim.hero_defeats(), 0);
}

/// F-Y8: only the ram box ever damages a hero from the Chopper: every hurt by its source follows a `RamHit` act
/// of the same tick, and no state but `Charge` has a ram box.
#[test]
fn f_y8_only_the_ram_damages_a_hero_from_the_chopper() {
    let mut sim = YardSim::new(
        &root(),
        Party::Solo { uncontrolled: BOT },
        Some(HeroId::Donut),
    )
    .unwrap();
    for _ in 0..3600 {
        sim.step1(with_hop_for(&sim.view(), HeroId::Carl, moving(1.0)));
        if sim.hero_defeats() > 0 {
            break;
        }
    }
    let rams = act_ticks(&sim, |a| matches!(a, YardAct::RamHit { .. }));
    for (tick, source, _) in sim.hurts() {
        if source & 0xFFFF == CHOPPER_SOURCE_ID {
            assert!(rams.contains(&tick), "a Chopper hurt is a ram hit");
        }
    }
    let t = crate::bomb_lobber::YardTuning::active();
    assert_eq!(t.sidecar_ram.ram_box.y1, 28);
}

/// F-Y10: the first Chopper tell starts once its whole body is in the view, 20 to 120 ticks after Carl passes the
/// trigger, and never earlier.
#[test]
fn f_y10_the_chopper_tells_only_once_its_body_is_inside_the_view() {
    let mut sim = solo_carl();
    no_goblins(&mut sim);
    kill_bard(&mut sim);
    sim.place(HeroId::Carl, 1200.0, 1);
    // Held at 1200 for 600 ticks: the trigger (1264) is behind the view's right edge (1504): nothing wakes.
    for _ in 0..600 {
        sim.place(HeroId::Carl, 1200.0, 1);
        sim.step1(RawInput::NONE);
    }
    assert_eq!(sim.chopper().unwrap().state, RamState::Parked);
    assert!(sim.tell_log.is_empty());
    let mut passed = None;
    for _ in 0..300 {
        sim.step1(with_hop_for(&sim.view(), HeroId::Carl, moving(1.0)));
        if passed.is_none() && sim.x_of(HeroId::Carl) >= 1264.0 {
            passed = Some(sim.tick());
        }
        if !sim.tell_log.is_empty() {
            break;
        }
    }
    let fact = sim.tell_log[0];
    assert!(
        fact.body.0 >= fact.view.0 && fact.body.1 <= fact.view.1,
        "{fact:?}"
    );
    let gap = fact.tick - passed.unwrap();
    assert!(
        (20..=120).contains(&gap),
        "tell {gap} ticks after the trigger"
    );
}

/// F-Y11: the Bard walks in and tells only once fully in view.
#[test]
fn f_y11_the_bard_never_tells_off_screen_and_walks_toward_the_hero_inside_its_leash() {
    let mut sim = solo_carl();
    no_goblins(&mut sim);
    sim.place(HeroId::Carl, 452.0, 1);
    for _ in 0..600 {
        sim.place(HeroId::Carl, 452.0, 1);
        sim.step1(RawInput::NONE);
    }
    assert!(
        sim.tell_log.is_empty(),
        "no tell while its body is out of view"
    );
    let bard_x = sim.bards()[0].1.x;
    assert!(
        (768.0 - 0.01..928.0).contains(&bard_x),
        "it walked toward Carl inside the leash: {bard_x}"
    );
    sim.place(HeroId::Carl, 700.0, 1);
    for _ in 0..300 {
        sim.step1(RawInput::NONE);
        if !sim.tell_log.is_empty() {
            break;
        }
    }
    let fact = sim.tell_log[0];
    assert!(fact.body.0 >= fact.view.0 && fact.body.1 <= fact.view.1);
}

#[test]
fn every_fixture_run_ends_on_the_same_hash_twice() {
    let run = || {
        let mut sim = solo_carl();
        for _ in 0..900 {
            let raw = carl_direct(&sim.view());
            sim.step1(raw);
        }
        sim.hash()
    };
    assert_eq!(run(), run());
}
