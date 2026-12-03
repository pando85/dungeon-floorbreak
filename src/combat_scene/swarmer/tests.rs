//! ENEMY-1: the swarmer, the guard and the clutch as slot enemies, and the warren yard (scatter fan-out,
//! separation, spawn, respawn).

use super::*;
use crate::blast::{BlastCharge, BlastProfile, BlastReach};
use crate::combat::{CARL_HAYMAKER, CARL_PUSH_KICK};
use crate::combat_scene::rat::RatEnemy;
use crate::party::HeroId;
use crate::rest_fixtures::{BOT, Party};
use crate::scene_enemy::HitSource;
use crate::swarm_fixtures::SwarmSim;
use crate::swarmer::{GuardState, SwarmerState};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn hit(
    source: HitSource,
    damage: u16,
    spec: &'static crate::combat::MoveSpec,
    facing: i8,
) -> SlotHit {
    SlotHit {
        source,
        instance: 1,
        damage,
        poise: damage,
        player: 0,
        hit_stop: 0,
        facing,
        spec,
    }
}

fn blast(boss_damage: u8) -> SlotBlast {
    SlotBlast {
        charge_index: 2,
        charge: BlastCharge::new(1500.0, 100.0, 1, Some(0)).with_profile(BlastProfile {
            core_radius: 20.0,
            outer_radius: 64.0,
            boss_damage,
            ..BlastProfile::QA
        }),
        reach: BlastReach::PointBlank,
        away: 1,
        launch: 1,
    }
}

/// The warren with Carl solo and Donut parked.
fn sim() -> SwarmSim {
    SwarmSim::new(
        &root(),
        Party::Solo { uncontrolled: BOT },
        Some(HeroId::Donut),
    )
    .unwrap()
}

/// The warren with only the egg clutch left (the fixtures' "clutch alone"): the others leave the slot.
fn clutch_alone() -> SwarmSim {
    let mut sim = sim();
    sim.combat
        .slot_enemies_mut()
        .retain(|e| e.kind() == CLUTCH_KIND);
    sim
}

/// The enemy of `kind` at slot index `i`, mutably.
fn slot(sim: &mut SwarmSim, i: usize) -> &mut Box<dyn SlotEnemy> {
    &mut sim.combat.slot_enemies_mut()[i]
}

#[test]
fn the_registry_rows_names_ids_and_species_of_the_four_kinds() {
    let sim = sim();
    let enemies = sim.combat.slot_enemies();
    let by_kind = |k: &str| enemies.iter().find(|e| e.kind() == k).unwrap();
    assert_eq!(
        by_kind(SWARMER_KIND).death_body().unwrap().species,
        SWARMER_SPECIES
    );
    assert_eq!(
        by_kind(GUARD_KIND).death_body().unwrap().species,
        GUARD_SPECIES
    );
    assert_eq!(
        by_kind(CLUTCH_KIND).death_body().unwrap().species,
        CLUTCH_SPECIES
    );
    assert_eq!(
        by_kind(GUARD_KIND).target_id(),
        SwarmKind::Guard.target_id(4)
    );
    assert_eq!(
        by_kind(CLUTCH_KIND).target_id(),
        SwarmKind::Clutch.target_id(3)
    );
    for e in enemies {
        assert!(!e.supplies_boss() && e.as_any().is_some());
    }
}

#[test]
fn the_guard_blast_hurts_by_boss_damage_and_a_clutch_blast_breaks_it() {
    let mut sim = sim();
    let guard_index = sim
        .combat
        .slot_enemies()
        .iter()
        .position(|e| e.kind() == GUARD_KIND)
        .unwrap();
    let clutch_index = sim
        .combat
        .slot_enemies()
        .iter()
        .position(|e| e.kind() == CLUTCH_KIND)
        .unwrap();
    let mut out = SlotOut::default();
    assert!(
        slot(&mut sim, guard_index)
            .apply_blast(&blast(0), 5, &mut out)
            .is_none()
    );
    let r = slot(&mut sim, guard_index)
        .apply_blast(&blast(4), 5, &mut out)
        .unwrap();
    assert_eq!((r.hp_left, r.defeated), (2, false), "6 - 4");
    let r = slot(&mut sim, clutch_index)
        .apply_blast(&blast(4), 5, &mut out)
        .unwrap();
    assert!(r.defeated, "a blast breaks the clutch");
    assert!(out.events.iter().any(|e| matches!(
        e,
        CombatEvent::EnemyDefeated {
            cause: DefeatCause::Explosion { .. },
            ..
        }
    )));
    // A launched body does not touch the guard or the clutch.
    let contact = SlotContact {
        launch: 1,
        body: false,
        source: 0,
        instigator: None,
        speed: 300.0,
        push: 1,
        damage: 0,
    };
    assert!(
        slot(&mut sim, guard_index)
            .apply_contact(&contact, 6, &mut out)
            .is_none()
    );
}

#[test]
fn a_guard_wall_impact_kill_is_the_kickers_heavy_melee_defeat() {
    let mut sim = sim();
    let index = sim
        .combat
        .slot_enemies()
        .iter()
        .position(|e| e.kind() == GUARD_KIND)
        .unwrap();
    // 2 HP left, resting 17 px from the left bank: the kick (1) and the impact (1) kill it.
    let t = SwarmTuning::active();
    let base = slot(&mut sim, index)
        .as_any()
        .unwrap()
        .downcast_ref::<GuardEnemy>()
        .unwrap()
        .clone();
    let mut g = base.guard().clone().resting_at(t, 1384.0, 1);
    let mut step = SwarmStep::default();
    g.hit(
        t,
        1,
        GuardHit {
            kind: HitKind::Melee,
            damage: 4,
            way: 1,
            player: 0,
            spec: None,
        },
        &mut step,
    );
    *slot(&mut sim, index) = Box::new(base.with_guard(g));
    let mut out = SlotOut::default();
    let kick = hit(
        HitSource::CarlMelee(CARL_PUSH_KICK.id),
        1,
        &CARL_PUSH_KICK,
        -1,
    );
    slot(&mut sim, index)
        .apply_hit(&kick, 10, &mut out)
        .unwrap();
    // Step the slot until the slide meets the bank (the room's static at 1280..1344).
    let solids = sim.scene.world.solids.clone();
    let heroes = [
        crate::boss::HeroView {
            id: HeroId::Carl,
            present: true,
            x: 1700.0,
            foot_y: sim.floor(),
            grounded: true,
            hurt: crate::prototype::Rect {
                left: 1688.0,
                bottom: sim.floor(),
                width: 24.0,
                height: 52.0,
            },
            vulnerable: true,
            bot: false,
        },
        crate::boss::HeroView {
            id: HeroId::Donut,
            present: false,
            x: 80.0,
            foot_y: sim.floor(),
            grounded: true,
            hurt: crate::prototype::Rect {
                left: 70.0,
                bottom: sim.floor(),
                width: 20.0,
                height: 24.0,
            },
            vulnerable: false,
            bot: true,
        },
    ];
    let env = crate::scene_enemy::EnvView::default();
    let mut events = Vec::new();
    for tick in 11..=30u64 {
        let ctx = SlotStepCtx {
            tick,
            heroes,
            solids: &solids,
            env: &env,
            solo: true,
            room: crate::scene_enemy::SlotRoom {
                floor_y: sim.floor(),
                walls: (0.0, 2048.0),
            },
            view_x: (0.0, 2000.0),
            token_free: true,
            evade: None,
            last_tell_start: None,
        };
        let mut out = SlotOut::default();
        slot(&mut sim, index).step(&ctx, &mut out);
        events.extend(out.events);
    }
    assert!(events.iter().any(|e| matches!(
        e,
        CombatEvent::Swarm {
            act: SwarmAct::GuardWallImpact { .. },
            ..
        }
    )));
    assert!(
        events.iter().any(|e| matches!(
            e,
            CombatEvent::EnemyDefeated {
                cause: DefeatCause::Melee,
                force: crate::combat::ForceTier::Heavy,
                instigator: Some(0),
                ..
            }
        )),
        "{events:?}"
    );
}

#[test]
fn a_blast_scatters_every_awake_swarmer_within_the_outer_radius_plus_48() {
    let mut sim = sim();
    // Wake the nest (a hero crosses the trigger) and let the swarmers hunt.
    sim.place(HeroId::Carl, 1300.0, 1);
    for _ in 0..40 {
        sim.step1(crate::input::RawInput::default());
    }
    let positions: Vec<(u32, f32, bool)> = sim
        .swarmers()
        .iter()
        .map(|(id, s)| (*id, s.x, s.awake()))
        .collect();
    assert_eq!(positions.len(), 2);
    assert!(positions.iter().all(|p| p.2), "both woke: {positions:?}");
    let centre = positions[0].1;
    // outer 64 + 48: the first swarmer is at the centre; the other is outside when it is farther than 112.
    sim.combat.swarm_blast_scatter(&sim.scene, centre, 64.0, 41);
    let states: Vec<(f32, SwarmerState)> =
        sim.swarmers().iter().map(|(_, s)| (s.x, s.state)).collect();
    assert_eq!(states[0].1, SwarmerState::Scatter);
    for (x, state) in &states {
        let inside = (x - centre).abs() <= 112.0;
        assert_eq!(
            *state == SwarmerState::Scatter,
            inside,
            "x={x} state={state:?}"
        );
    }
    let acts = sim.acts();
    assert!(
        acts.iter()
            .any(|(_, _, a)| matches!(a, SwarmAct::Scatter { .. }))
    );
}

#[test]
fn a_defeated_guard_or_clutch_scatters_the_swarmers_within_its_radius() {
    let mut sim = sim();
    sim.place(HeroId::Carl, 1300.0, 1);
    for _ in 0..40 {
        sim.step1(crate::input::RawInput::default());
    }
    // The clutch's break is a 96 px radius scatter (spec 6.2): break it at its x and let the yard read the log.
    let clutch_index = sim
        .combat
        .slot_enemies()
        .iter()
        .position(|e| e.kind() == CLUTCH_KIND)
        .unwrap();
    // Put one swarmer within 96 px of the clutch and the other beyond it.
    let near = sim.swarmers().iter().map(|(id, _)| *id).collect::<Vec<_>>();
    for (n, id) in near.iter().enumerate() {
        let index = sim
            .combat
            .slot_enemies()
            .iter()
            .position(|e| e.target_id() == *id)
            .unwrap();
        let e = slot(&mut sim, index);
        let sw = e
            .as_any()
            .unwrap()
            .downcast_ref::<SwarmerEnemy>()
            .unwrap()
            .clone();
        let x = if n == 0 { 1560.0 } else { 1400.0 };
        let moved = sw.swarmer().clone().hunting_at(x, -1);
        *e = Box::new(sw.with_swarmer(moved));
    }
    let mut out = SlotOut::default();
    slot(&mut sim, clutch_index)
        .apply_blast(&blast(4), 41, &mut out)
        .unwrap();
    for ev in out.events {
        sim.combat.events.push(ev);
    }
    sim.step1(crate::input::RawInput::default());
    let states: Vec<SwarmerState> = sim.swarmers().iter().map(|(_, s)| s.state).collect();
    assert_eq!(
        states[0],
        SwarmerState::Scatter,
        "within 96 px of the break"
    );
    assert_ne!(states[1], SwarmerState::Scatter, "beyond 96 px");
}

#[test]
fn a_clutch_spawn_enters_the_slot_with_its_id_block_and_the_cap_holds() {
    let mut sim = clutch_alone();
    sim.place(HeroId::Carl, 1240.0, 1);
    // Keep the clutch awake and the heroes out of reach for 900 ticks.
    for _ in 0..900 {
        sim.step1(crate::input::RawInput::default());
        assert!(sim.max_living <= 4);
    }
    let ids: Vec<u32> = sim.swarmers().iter().map(|(id, _)| *id).collect();
    assert!(ids.contains(&crate::swarmer::spawn_id(0, 0)), "{ids:x?}");
    let spawned = sim.swarmers().iter().filter(|(_, s)| s.spawned()).count();
    assert!((1..=6).contains(&spawned));
    for (id, s) in sim.swarmers() {
        assert_eq!(s.spawned(), id >= crate::swarmer::SPAWN_ID_BASE, "{id:#x}");
    }
}

#[test]
fn a_checkpoint_respawn_removes_the_spawned_swarmers_and_resets_the_clutch() {
    let mut sim = sim();
    // The rats and the two roster swarmers fall (a setup write), so the room has room for a spawn.
    for index in 0..sim.combat.slot_enemies().len() {
        let e = slot(&mut sim, index);
        if let Some(sw) = e
            .as_any()
            .and_then(|a| a.downcast_ref::<SwarmerEnemy>())
            .cloned()
        {
            let mut dead = sw.swarmer().clone();
            dead.hit(SwarmTuning::active(), HitKind::Melee, 1);
            *e = Box::new(sw.with_swarmer(dead));
        } else if let Some(rat) = e
            .as_any()
            .and_then(|a| a.downcast_ref::<RatEnemy>())
            .cloned()
        {
            let mut dead = rat.rat().clone();
            dead.hit(SwarmTuning::active(), HitKind::Melee, 1);
            *e = Box::new(rat.with_rat(dead));
        }
    }
    sim.place(HeroId::Carl, 1240.0, 1);
    for _ in 0..300 {
        sim.step1(crate::input::RawInput::default());
    }
    assert!(
        sim.swarmers().iter().any(|(_, s)| s.spawned()),
        "a spawn exists"
    );
    sim.combat.respawn(&mut sim.scene);
    assert!(
        sim.swarmers().iter().all(|(_, s)| !s.spawned()),
        "spawns left with the respawn"
    );
    // The living clutch is back at its spawn state with no spawn counted.
    assert_eq!(sim.clutch().unwrap().spawn_total(), 0);
    let _ = (GuardState::Guard, CARL_HAYMAKER.id);
}

#[test]
fn a_guard_hit_through_the_slot_path_keeps_armor_and_logs_the_hit_act() {
    let mut sim = sim();
    let index = sim
        .combat
        .slot_enemies()
        .iter()
        .position(|e| e.kind() == GUARD_KIND)
        .unwrap();
    let mut out = SlotOut::default();
    let haymaker = hit(HitSource::CarlMelee(CARL_HAYMAKER.id), 1, &CARL_HAYMAKER, 1);
    let result = slot(&mut sim, index)
        .apply_hit(&haymaker, 4, &mut out)
        .unwrap();
    assert_eq!((result.hp_left, result.defeated), (5, false));
    assert!(out.events.iter().any(|e| matches!(
        e,
        CombatEvent::Swarm {
            act: SwarmAct::Hit { hp_left: 5 },
            ..
        }
    )));
}
