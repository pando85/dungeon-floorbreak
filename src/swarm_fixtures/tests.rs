//! ENEMY-1 fixtures F-W1 to F-W9 (spec section 9.5) and the pilots' determinism, on the launched warren.

use super::*;
use crate::combat::{CARL_PUSH_KICK, ForceTier};
use crate::scene_enemy::{HitSource, SlotHit, SlotOut};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn solo() -> SwarmSim {
    SwarmSim::new(
        &root(),
        Party::Solo { uncontrolled: BOT },
        Some(HeroId::Donut),
    )
    .unwrap()
}

/// The warren with only the egg clutch left ("clutch alone").
fn clutch_alone() -> SwarmSim {
    let mut sim = solo();
    sim.combat
        .slot_enemies_mut()
        .retain(|e| e.kind() == "swarm_clutch");
    sim
}

fn idle(sim: &mut SwarmSim, ticks: u64) {
    for _ in 0..ticks {
        sim.step1(RawInput::NONE);
    }
}

/// Kill the slot enemy with target id `id` (a setup write through its own machine).
fn kill(sim: &mut SwarmSim, id: u32) {
    let t = SwarmTuning::active();
    for e in sim.combat.slot_enemies_mut().iter_mut() {
        if e.target_id() != id {
            continue;
        }
        if let Some(s) = e
            .as_any()
            .and_then(|a| a.downcast_ref::<SwarmerEnemy>())
            .cloned()
        {
            let mut dead = s.swarmer().clone();
            dead.hit(t, crate::swarmer::HitKind::Melee, 1);
            *e = Box::new(s.with_swarmer(dead));
        }
    }
}

/// F-W1: three rats and Carl holding jab: no rat takes damage from the jab in 600 ticks.
#[test]
fn f_w1_a_held_jab_never_touches_a_rat() {
    let mut sim = solo();
    sim.place(HeroId::Carl, 440.0, 1);
    for _ in 0..600 {
        sim.step1(RawInput {
            attack: true,
            ..RawInput::NONE
        });
    }
    let rat_defeats = sim
        .defeats()
        .iter()
        .filter(|(_, id)| kind_of(*id) == Some(SwarmKind::Rat))
        .count();
    assert_eq!(rat_defeats, 0, "the jab passes over a 12 px rat");
    assert!(sim.rats().iter().all(|(_, r)| r.hp == 1));
    assert!(
        sim.acts()
            .iter()
            .any(|(_, _, a)| matches!(a, SwarmAct::Tell { .. })),
        "the rats did attack"
    );
}

/// F-W2: a rat in its lunge and a timed push kick: the rat is defeated.
#[test]
fn f_w2_a_push_kick_on_the_lunge_defeats_the_rat() {
    let mut sim = solo();
    sim.place(HeroId::Carl, 540.0, 1);
    let rat_id = SwarmKind::Rat.target_id(0);
    let mut kicked = None;
    for _ in 0..80 {
        let (state, attack) = {
            let (_, r) = sim.rats().into_iter().next().unwrap();
            (r.state, r.attack_tick())
        };
        // The kick's active box opens 13 ticks after the press: press on attack tick 12 so it lands on 25.
        let input = if state == crate::rat::RatState::Tell && attack == 12 && kicked.is_none() {
            kicked = Some(sim.tick());
            kick()
        } else {
            RawInput::NONE
        };
        sim.step1(input);
    }
    let defeat = sim
        .combat
        .events
        .iter()
        .find_map(|e| match *e {
            CombatEvent::EnemyDefeated {
                tick,
                target,
                force,
                ..
            } if target == rat_id => Some((tick, force)),
            _ => None,
        })
        .expect("the rat fell");
    assert_eq!(defeat.1, ForceTier::Heavy, "a push kick is a heavy finish");
    let tell = sim
        .acts()
        .into_iter()
        .find(|(_, id, a)| *id == rat_id && matches!(a, SwarmAct::Tell { .. }))
        .unwrap()
        .0;
    assert!(
        (tell + 24..=tell + 36).contains(&defeat.0),
        "the rat was in its lunge when it fell: tell {tell}, defeat {}",
        defeat.0
    );
}

/// F-W3: the clutch alone and nobody in reach: spawns at 240, 480 and 720 ticks after it wakes while fewer
/// than four live, never more than 6 in all.
#[test]
fn f_w3_the_clutch_alone_spawns_at_240_480_720_and_then_waits_at_the_cap() {
    let mut sim = clutch_alone();
    sim.place(HeroId::Carl, 1240.0, 1);
    idle(&mut sim, 1500);
    let acts = sim.acts();
    let wake = acts
        .iter()
        .find(|(_, _, a)| matches!(a, SwarmAct::Wake { .. }))
        .unwrap()
        .0;
    let spawns: Vec<u64> = acts
        .iter()
        .filter(|(_, _, a)| matches!(a, SwarmAct::ClutchSpawn { .. }))
        .map(|(t, _, _)| *t)
        .collect();
    assert_eq!(
        spawns,
        [wake + 240, wake + 480, wake + 720],
        "three spawns, then four are alive"
    );
    assert!(sim.clutch().unwrap().spawn_total() <= 6);
    assert!(sim.max_living <= 4);
}

/// F-W4: with the room full no spawn happens until one dies, then the due spawn goes through.
#[test]
fn f_w4_a_full_room_blocks_the_spawn_until_one_dies() {
    let mut sim = clutch_alone();
    sim.place(HeroId::Carl, 1240.0, 1);
    idle(&mut sim, 1000);
    let before = sim.clutch().unwrap().spawn_total();
    assert_eq!(before, 3, "the clutch and three spawns are four living");
    assert!(
        sim.clutch().unwrap().due(),
        "the fourth spawn is due and waiting"
    );
    let died = sim.tick();
    kill(&mut sim, crate::swarmer::spawn_id(0, 1));
    idle(&mut sim, 3);
    let after = sim.clutch().unwrap().spawn_total();
    assert_eq!(after, 4, "on the next due tick: tick {died}");
    // No second spawn was ever queued: the room is full again.
    idle(&mut sim, 500);
    assert_eq!(sim.clutch().unwrap().spawn_total(), 4);
}

/// F-W5: the clutch broken spawns nothing after it. Three kicks break it before its first spawn (a spawn's bite would
/// interrupt the third), and a blast at tick 300, with a spawn already alive, stops the stream the same way.
#[test]
fn f_w5_a_broken_clutch_never_spawns_again() {
    let mut sim = clutch_alone();
    sim.place(HeroId::Carl, 1562.0, 1);
    let mut broke = None;
    for _ in 0..1500 {
        let input = if sim.tick() >= 100 && sim.clutch().is_some_and(|c| c.alive()) {
            if sim.scene.world.hero.melee.busy() {
                RawInput::NONE
            } else {
                kick()
            }
        } else {
            RawInput::NONE
        };
        sim.step1(input);
        if broke.is_none() && sim.clutch().is_some_and(|c| !c.alive()) {
            broke = Some(sim.tick());
        }
    }
    let broke = broke.expect("three kicks break it");
    assert!((100..=240).contains(&broke), "broken at {broke}");
    let late: Vec<u64> = sim
        .acts()
        .iter()
        .filter(|(t, _, a)| *t > broke && matches!(a, SwarmAct::ClutchSpawn { .. }))
        .map(|(t, _, _)| *t)
        .collect();
    assert!(late.is_empty(), "no spawn after the break: {late:?}");

    // At tick 300, with the first spawn alive, a blast breaks it; the stream stops there.
    let mut sim = clutch_alone();
    sim.place(HeroId::Carl, 1240.0, 1);
    idle(&mut sim, 300);
    assert_eq!(
        sim.clutch().unwrap().spawn_total(),
        1,
        "one spawn before the break"
    );
    let blast = crate::scene_enemy::SlotBlast {
        charge_index: 0,
        charge: crate::blast::BlastCharge::new(1600.0, sim.floor(), 1, Some(0)).with_profile(
            crate::blast::BlastProfile {
                core_radius: 20.0,
                outer_radius: 64.0,
                boss_damage: 4,
                ..crate::blast::BlastProfile::QA
            },
        ),
        reach: crate::blast::BlastReach::PointBlank,
        away: 1,
        launch: 1,
    };
    let mut out = SlotOut::default();
    let t = sim.tick() + 1;
    sim.combat.slot_enemies_mut()[0]
        .apply_blast(&blast, t, &mut out)
        .unwrap();
    sim.combat.events.extend(out.events);
    idle(&mut sim, 1200);
    assert!(!sim.clutch().unwrap().alive());
    assert_eq!(
        sim.clutch().unwrap().spawn_total(),
        1,
        "no spawn after tick 300"
    );
    // The spawn that is still alive keeps the roster open; its defeat clears it.
    assert!(!sim.combat.roster_cleared());
    let alive: Vec<u32> = sim
        .swarmers()
        .iter()
        .filter(|(_, s)| s.alive())
        .map(|(id, _)| *id)
        .collect();
    for id in alive {
        kill(&mut sim, id);
    }
    assert!(sim.combat.roster_cleared());
}

/// F-W6: a swarmer 40 px from a defeated swarmer scatters for 90 ticks, then regroups.
#[test]
fn f_w6_a_swarmer_next_to_a_defeated_one_scatters_for_90_ticks_then_regroups() {
    let mut sim = solo();
    sim.place(HeroId::Carl, 1300.0, 1);
    idle(&mut sim, 5);
    // The two roster swarmers stand 40 px apart, hunting.
    let (a, b) = (
        SwarmKind::Swarmer.target_id(5),
        SwarmKind::Swarmer.target_id(6),
    );
    for (id, x) in [(a, 1460.0), (b, 1500.0)] {
        for e in sim.combat.slot_enemies_mut().iter_mut() {
            if e.target_id() == id {
                let s = e
                    .as_any()
                    .unwrap()
                    .downcast_ref::<SwarmerEnemy>()
                    .unwrap()
                    .clone();
                let moved = s.swarmer().clone().hunting_at(x, -1);
                *e = Box::new(s.with_swarmer(moved));
            }
        }
    }
    // b falls to a hit the scene logs.
    let mut out = SlotOut::default();
    let kick_hit = SlotHit {
        source: HitSource::CarlMelee(CARL_PUSH_KICK.id),
        instance: 1,
        damage: 1,
        poise: 1,
        player: 0,
        hit_stop: 0,
        facing: 1,
        spec: &CARL_PUSH_KICK,
    };
    let index = sim
        .combat
        .slot_enemies()
        .iter()
        .position(|e| e.target_id() == b)
        .unwrap();
    let t0 = sim.tick() + 1;
    sim.combat.slot_enemies_mut()[index]
        .apply_hit(&kick_hit, t0, &mut out)
        .unwrap();
    sim.combat.events.extend(out.events);
    idle(&mut sim, 1);
    let scatter = sim
        .acts()
        .into_iter()
        .find(|(_, id, act)| *id == a && matches!(act, SwarmAct::Scatter { .. }))
        .expect("the survivor scattered");
    assert!(matches!(scatter.2, SwarmAct::Scatter { from_x } if (from_x - 1500).abs() <= 2));
    idle(&mut sim, 95);
    let regroup = sim
        .acts()
        .into_iter()
        .find(|(_, id, act)| *id == a && matches!(act, SwarmAct::Regroup))
        .expect("it regrouped");
    assert_eq!(regroup.0 - scatter.0, 90, "the scatter lasts 90 ticks");
}

/// F-W7: the guard 17 px from the left bank, a push kick toward it: two damage in all, the impact act, the swarmers
/// within 96 px scatter.
#[test]
fn f_w7_a_kick_into_the_bank_costs_the_guard_two_hp_and_scatters_the_nest() {
    let mut sim = solo();
    // Wake the nest, then put the guard at rest 17 px from the bank and a swarmer near the wall.
    sim.place(HeroId::Carl, 1445.0, -1);
    idle(&mut sim, 2);
    let t = SwarmTuning::active();
    let guard = sim.guard().unwrap().clone().resting_at(t, 1384.0, 1);
    sim.set_guard(guard);
    let s_id = SwarmKind::Swarmer.target_id(5);
    for e in sim.combat.slot_enemies_mut().iter_mut() {
        if e.target_id() == s_id {
            let s = e
                .as_any()
                .unwrap()
                .downcast_ref::<SwarmerEnemy>()
                .unwrap()
                .clone();
            let moved = s.swarmer().clone().hunting_at(1400.0, 1);
            *e = Box::new(s.with_swarmer(moved));
        }
    }
    for _ in 0..40 {
        let busy = sim.scene.world.hero.melee.busy();
        sim.step1(if busy || sim.guard().is_some_and(|g| g.hp < 6) {
            RawInput::NONE
        } else {
            kick()
        });
    }
    let g = sim.guard().unwrap();
    assert_eq!(g.hp, 4, "the kick (1) and the impact (1)");
    let impact = sim
        .acts()
        .into_iter()
        .find(|(_, _, a)| matches!(a, SwarmAct::GuardWallImpact { .. }))
        .expect("the impact act");
    assert!(matches!(impact.2, SwarmAct::GuardWallImpact { x: 1344 }));
    assert!(
        sim.acts().iter().any(|(t, id, a)| *id == s_id
            && *t >= impact.0
            && matches!(a, SwarmAct::Scatter { .. })),
        "the swarmer within 96 px scattered"
    );
}

/// F-W8: a swarmer's defeat emits no charge, blast, hazard or damage event.
#[test]
fn f_w8_a_swarmer_defeat_emits_nothing_explosive() {
    let mut sim = solo();
    sim.place(HeroId::Carl, 1300.0, 1);
    idle(&mut sim, 5);
    let s_id = SwarmKind::Swarmer.target_id(5);
    let mut out = SlotOut::default();
    let hit = SlotHit {
        source: HitSource::CarlMelee(CARL_PUSH_KICK.id),
        instance: 1,
        damage: 1,
        poise: 1,
        player: 0,
        hit_stop: 0,
        facing: 1,
        spec: &CARL_PUSH_KICK,
    };
    let index = sim
        .combat
        .slot_enemies()
        .iter()
        .position(|e| e.target_id() == s_id)
        .unwrap();
    let before = sim.combat.events.len();
    let t = sim.tick() + 1;
    sim.combat.slot_enemies_mut()[index]
        .apply_hit(&hit, t, &mut out)
        .unwrap();
    sim.combat.events.extend(out.events);
    idle(&mut sim, 10);
    for e in &sim.combat.events[before..] {
        assert!(
            !matches!(
                e,
                CombatEvent::Blast { .. }
                    | CombatEvent::EnvironmentHurt { .. }
                    | CombatEvent::HeroHurt { .. }
                    | CombatEvent::BossHurt { .. }
            ),
            "{e:?}"
        );
    }
    assert!(
        sim.combat
            .events
            .iter()
            .any(|e| matches!(e, CombatEvent::EnemyDefeated { target, .. } if *target == s_id))
    );
}

/// F-W9: the whole room, `carl_direct`, clears, twice to the same hash.
#[test]
fn f_w9_carl_direct_clears_the_room_and_the_run_replays_identically() {
    let run = || {
        let mut sim = SwarmSim::new(
            &root(),
            Party::Solo { uncontrolled: BOT },
            Some(HeroId::Donut),
        )
        .unwrap();
        let mut cleared = None;
        for _ in 0..3000 {
            let input = carl_direct(&sim.view());
            sim.step1(input);
            if sim.combat.roster_cleared() {
                cleared = Some(sim.tick());
                break;
            }
        }
        (
            cleared,
            sim.hash(),
            sim.health(HeroId::Carl),
            sim.max_living,
        )
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b, "deterministic");
    assert!(a.0.is_some(), "cleared");
    assert!(a.2 >= 3, "Carl is hurt at most once");
    assert!(a.3 <= 4);
}

/// ENEMY-Q15: the grate stands until all three rats are down; the nest never overlaps the pack.
#[test]
fn the_grate_stands_until_the_rats_are_down() {
    let mut sim = solo();
    // A hero that walks right and does nothing stops at the grate (x 1152 minus the hero's half width).
    let mut max_x: f32 = 0.0;
    for _ in 0..900 {
        let input = with_hop_for(&sim.view(), HeroId::Carl, moving(1.0));
        sim.step1(input);
        max_x = max_x.max(sim.x_of(HeroId::Carl));
    }
    assert!(max_x < 1152.0, "the grate held: {max_x}");
    assert!(sim.rats().iter().any(|(_, r)| r.alive()));
    // Once the three rats are down it opens.
    let mut cleared = solo();
    for _ in 0..600 {
        let input = carl_direct(&cleared.view());
        cleared.step1(input);
        if cleared.rats().iter().all(|(_, r)| !r.alive()) {
            break;
        }
    }
    assert!(cleared.rats().iter().all(|(_, r)| !r.alive()));
    let mut past = 0.0f32;
    for _ in 0..400 {
        let input = carl_direct(&cleared.view());
        cleared.step1(input);
        past = past.max(cleared.x_of(HeroId::Carl));
    }
    assert!(past > 1152.0, "the grate opened: {past}");
}

/// The nest is never awake before the grate opens: no more than the pack is alive in W1 (WE-5's reason).
#[test]
fn no_more_than_four_are_ever_awake_even_with_the_whole_room_triggered() {
    let mut sim = clutch_alone();
    sim.place(HeroId::Carl, 1240.0, 1);
    idle(&mut sim, 2000);
    assert!(sim.max_living <= 4, "{}", sim.max_living);
}

/// Donut's pilot plays the room too, and replays identically.
#[test]
fn donut_mobile_clears_the_room_deterministically() {
    let run = || {
        let mut sim = SwarmSim::new(
            &root(),
            Party::Solo { uncontrolled: BOT },
            Some(HeroId::Carl),
        )
        .unwrap();
        sim.swap_to_donut();
        let mut cleared = None;
        for _ in 0..3600 {
            let input = donut_mobile(&sim.view());
            sim.step1(input);
            if sim.combat.roster_cleared() {
                cleared = Some(sim.tick());
                break;
            }
        }
        (cleared, sim.hash(), sim.health(HeroId::Donut))
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b);
    assert!(a.0.is_some() && a.2 >= 1);
}

/// The evidence bait pilot lets the first rat bite once (Carl at 3 of 4), then clears the room, identically.
#[test]
fn the_bait_pilot_takes_one_rat_bite_and_clears_the_room_deterministically() {
    let run = || {
        let mut sim = solo();
        let mut cleared = None;
        for _ in 0..3600 {
            let input = pilot(Pilot::Bait, &sim.view());
            sim.step1(input);
            if sim.combat.roster_cleared() {
                cleared = Some(sim.tick());
                break;
            }
        }
        (cleared, sim.hash(), sim.health(HeroId::Carl))
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b);
    assert!(a.0.is_some(), "the bait pilot clears the warren");
    assert_eq!(a.2, BAIT_FULL_HEALTH - 1, "one bite, no more");
}

/// The bite pilot stands idle (no bot) until a Scatterer bites once, and `carl_direct` then answers (ENEMY-Q31: a
/// press held through the hurt stun has no fresh edge when it ends, so the bot releases it while hurt).
#[test]
fn the_bite_pilot_takes_a_scatterer_bite_and_carl_direct_then_clears_the_room() {
    let run = || {
        let mut sim = solo();
        let mut bitten = false;
        let mut cleared = None;
        for _ in 0..3600 {
            let input = pilot(Pilot::Bite, &sim.view());
            sim.step1(input);
            if sim.combat.hurt_ticks_of(HeroId::Carl) > 0
                && sim.swarmers().iter().any(|(_, s)| {
                    matches!(
                        s.state,
                        crate::swarmer::SwarmerState::Strike | crate::swarmer::SwarmerState::Hunt
                    ) && (s.x - sim.x_of(HeroId::Carl)).abs() < 60.0
                })
            {
                bitten = true;
            }
            if sim.combat.roster_cleared() {
                cleared = Some(sim.tick());
                break;
            }
        }
        (cleared, sim.hash(), sim.health(HeroId::Carl), bitten)
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b);
    assert!(a.0.is_some(), "the room clears after the bite");
    assert!(
        a.2 >= 1 && a.2 < BAIT_FULL_HEALTH - 1,
        "the rat and the Scatterer bit him"
    );
}

/// The wall pilot's clip (F-W7 geometry): launched at `WALL_START` with `wall_setup`, one push kick slams the
/// resting guard into the left bank: the kick and the impact cost it 2 hp and the impact act is logged.
#[test]
fn the_wall_pilot_slams_the_resting_guard_into_the_bank() {
    let run = || {
        let mut sim = solo();
        sim.place(HeroId::Carl, WALL_START.0, WALL_START.1);
        wall_setup(&mut sim.combat);
        for _ in 0..60 {
            let input = pilot(Pilot::Wall, &sim.view());
            sim.step1(input);
        }
        let impact = sim
            .acts()
            .into_iter()
            .any(|(_, _, a)| matches!(a, SwarmAct::GuardWallImpact { x: 1344 }));
        (sim.guard().unwrap().hp, impact, sim.hash())
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b);
    assert_eq!((a.0, a.1), (4, true), "the kick (1) and the impact (1)");
}

#[test]
fn the_pilots_parse_and_refuse_other_names() {
    assert_eq!(Pilot::parse("wall"), Ok(Pilot::Wall));
    assert_eq!(Pilot::parse("bite"), Ok(Pilot::Bite));
    assert_eq!(Pilot::parse("bait"), Ok(Pilot::Bait));
    assert_eq!(Pilot::parse("carl"), Ok(Pilot::Carl));
    assert_eq!(Pilot::parse("donut"), Ok(Pilot::Donut));
    assert!(Pilot::parse("duo").is_err());
    let _ = (SwarmSim::tick as fn(&SwarmSim) -> u64, GuardState::Guard);
}
