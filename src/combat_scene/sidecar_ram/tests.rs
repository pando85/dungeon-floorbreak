//! ENEMY-2: the Copper Chopper's slot adapter (`docs/01-design/floor-01-remaining-enemies.md` section 8): the
//! reaction table, the crash table of the room and the crash as an environment defeat.

use super::*;
use crate::combat::{CARL_JAB, MoveId};
use crate::rest_fixtures::{BOT, Party};
use crate::scene_enemy::HitSource;
use crate::yard_fixtures::YardSim;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn hit(source: HitSource, damage: u16) -> SlotHit {
    SlotHit {
        source,
        instance: 1,
        damage,
        poise: damage,
        player: 0,
        hit_stop: 0,
        facing: 1,
        spec: &CARL_JAB,
    }
}

#[test]
fn the_crash_table_knows_the_stack_its_remnant_the_grate_and_the_statics() {
    let run = crate::f01_yard::launch(&root()).unwrap();
    let table = face_table(&run.loaded.encounter).unwrap();
    // The stack (and its remnant, the same extent), the grate, the cart and the tank.
    assert_eq!(table.len(), 4);
    let stack = table.iter().find(|f| f.left == 1216.0).unwrap();
    assert_eq!((stack.id, stack.prop), (0, Some(0)));
    let grate = table.iter().find(|f| f.left == 1152.0).unwrap();
    assert_eq!((grate.id, grate.prop), (CRASH_LOCK_BASE, None));
    let cart = table.iter().find(|f| f.left == 1024.0).unwrap();
    assert_eq!(cart.id, CRASH_STATIC_BASE);
    let tank = table.iter().find(|f| f.left == 1936.0).unwrap();
    assert_eq!(tank.id, CRASH_STATIC_BASE + 1);
}

#[test]
fn two_solids_with_the_same_extent_are_refused() {
    let mut run = crate::f01_yard::launch(&root()).unwrap();
    let mut twin = run.loaded.encounter.statics[0].clone();
    twin.id = "twin".into();
    run.loaded.encounter.statics.push(twin);
    // The cart twice: same extent, different id.
    let err = face_table(&run.loaded.encounter).unwrap_err().to_string();
    assert!(err.contains("share the extent"), "{err}");
}

#[test]
fn a_crash_table_of_256_props_locks_or_statics_is_refused() {
    let base = crate::f01_yard::launch(&root()).unwrap();
    let mut run = base;
    let prop = run.loaded.encounter.props[0].clone();
    let lock = run.loaded.encounter.locks[0].clone();
    let stat = run.loaded.encounter.statics[0].clone();
    let enc = &mut run.loaded.encounter;
    let (props, locks, statics) = (enc.props.clone(), enc.locks.clone(), enc.statics.clone());
    enc.props = vec![prop; 256];
    let err = face_table(enc).unwrap_err().to_string();
    assert!(err.contains("256 props"), "{err}");
    enc.props = props;
    enc.locks = vec![lock; 256];
    let err = face_table(enc).unwrap_err().to_string();
    assert!(err.contains("256 locks"), "{err}");
    enc.locks = locks;
    enc.statics = vec![stat; 256];
    let err = face_table(enc).unwrap_err().to_string();
    assert!(err.contains("256 statics"), "{err}");
    enc.statics = statics;
    assert!(
        face_table(enc).is_ok(),
        "the shipped counts stay inside the id space"
    );
}

#[test]
fn the_adapter_takes_hits_blasts_and_no_contact_and_a_swat_does_nothing() {
    let mut s = YardSim::new(&root(), Party::Solo { uncontrolled: BOT }, None).unwrap();
    let tick = s.tick() + 1;
    let e = &mut s.combat.slot_enemies_mut()[1];
    assert_eq!(e.kind(), "sidecar_ram");
    let mut out = SlotOut::default();
    assert!(
        e.apply_hit(&hit(HitSource::DonutSwat, 0), tick, &mut out)
            .is_none()
    );
    let r = e
        .apply_hit(&hit(HitSource::CarlMelee(MoveId::Jab), 1), tick, &mut out)
        .unwrap();
    assert_eq!((r.hp_left, r.defeated), (7, false));
    let r = e
        .apply_hit(&hit(HitSource::MagicMissile, 1), tick, &mut out)
        .unwrap();
    assert_eq!(r.hp_left, 6);
    // A launched body: no reaction (the default `apply_contact`).
    let c = crate::scene_enemy::SlotContact {
        launch: 1,
        body: false,
        source: 0,
        instigator: Some(0),
        speed: 400.0,
        push: 1,
        damage: 0,
    };
    assert!(e.apply_contact(&c, tick, &mut out).is_none());
    assert!(!e.holds_token());
}

#[test]
fn a_crash_is_an_impact_defeat_credited_to_the_target_and_breaks_the_stack() {
    let mut s = YardSim::new(
        &root(),
        Party::Solo { uncontrolled: BOT },
        Some(crate::party::HeroId::Donut),
    )
    .unwrap();
    for g in &mut s.combat.enemies {
        g.health = 0;
    }
    s.place(crate::party::HeroId::Carl, 1330.0, 1);
    for _ in 0..800 {
        // Carl stands still in the lane, facing the Chopper, never jumping: it crashes into the stack behind him
        // (the target point lies beyond it) after running him over.
        s.step1(crate::input::RawInput::NONE);
        if !s.chopper().unwrap().alive() {
            break;
        }
    }
    let c = s.chopper().unwrap();
    assert!(c.crashed().is_some());
    let defeat = s.combat.events.iter().find_map(|e| match e {
        CombatEvent::EnemyDefeated { cause, force, .. } => Some((*cause, *force)),
        _ => None,
    });
    let (cause, force) = defeat.unwrap();
    assert!(matches!(
        cause,
        DefeatCause::Environment {
            class: HazardClass::Impact,
            prop: 0,
            ..
        }
    ));
    assert_eq!(force, crate::combat::ForceTier::Heavy);
    // The remnant (16 px) is still a crash face: the same extent as the standing wall.
    assert!(
        s.combat
            .events
            .iter()
            .any(|e| matches!(e, CombatEvent::PropPhase { .. }))
    );
}
