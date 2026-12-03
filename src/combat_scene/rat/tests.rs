//! ENEMY-1: the rat as a slot enemy: the registry row, the reactions and the events.

use super::*;
use crate::blast::{BlastCharge, BlastProfile, BlastReach};
use crate::combat::{CARL_JAB, CARL_PUSH_KICK, DONUT_SWAT};
use crate::rat::RatSpawn;
use crate::scene_enemy::{HitSource, SlotHit};

fn rat() -> RatEnemy {
    let rat = Rat::new(
        SwarmTuning::active(),
        &RatSpawn {
            index: 2,
            x: 600.0,
            floor_y: 100.0,
            home: 600.0,
            trigger_x: Some(384.0),
            delay_ticks: 0,
            facing: -1,
            corridor: None,
        },
    );
    RatEnemy {
        rat,
        id: SwarmKind::Rat.target_id(2),
    }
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
        spec: &CARL_PUSH_KICK,
    }
}

fn blast(boss_damage: u8, point_blank: bool) -> SlotBlast {
    SlotBlast {
        charge_index: 1,
        charge: BlastCharge::new(600.0, 100.0, 1, Some(0)).with_profile(BlastProfile {
            core_radius: 20.0,
            outer_radius: 64.0,
            boss_damage,
            ..BlastProfile::QA
        }),
        reach: if point_blank {
            BlastReach::PointBlank
        } else {
            BlastReach::Ring
        },
        away: 1,
        launch: 1,
    }
}

#[test]
fn the_rat_has_its_registry_name_id_block_and_species() {
    let r = rat();
    assert_eq!(r.kind(), "rat");
    assert_eq!(KIND, "rat");
    assert_eq!(r.target_id(), crate::swarmer::RAT_ID_BASE + 2);
    assert!(r.alive() && r.hp() == 1);
    assert_eq!(r.hurt_rects().len(), 1);
    assert_eq!(r.death_body().unwrap().species, SPECIES);
    assert!(!r.supplies_boss());
    assert!(
        crate::scene_enemy::SLOT_KINDS
            .iter()
            .any(|k| k.name == "rat")
    );
}

#[test]
fn a_melee_hit_defeats_it_with_a_melee_cause_credited_to_the_player() {
    let mut r = rat();
    let mut out = SlotOut::default();
    let result = r
        .apply_hit(
            &hit(HitSource::CarlMelee(CARL_PUSH_KICK.id), 1),
            7,
            &mut out,
        )
        .unwrap();
    assert!(result.defeated && !r.alive());
    assert!(out.events.iter().any(|e| matches!(
        e,
        CombatEvent::EnemyDefeated {
            tick: 7,
            cause: DefeatCause::Melee,
            instigator: Some(0),
            ..
        }
    )));
    // A defeated rat takes no hit.
    assert!(
        r.apply_hit(&hit(HitSource::DonutPounce, 1), 8, &mut SlotOut::default())
            .is_none()
    );
}

#[test]
fn a_hit_of_no_damage_does_nothing_and_a_swat_flips_it_without_a_defeat() {
    let mut r = rat();
    let mut out = SlotOut::default();
    assert!(
        r.apply_hit(&hit(HitSource::CarlMelee(CARL_JAB.id), 0), 1, &mut out)
            .is_none()
    );
    let mut swat = hit(HitSource::DonutSwat, 0);
    swat.spec = &DONUT_SWAT;
    let result = r.apply_hit(&swat, 2, &mut out).unwrap();
    assert!(!result.defeated && r.alive());
    assert_eq!(r.rat().state, crate::rat::RatState::Stun);
    assert!(out.events.is_empty(), "no defeat event");
}

#[test]
fn a_blast_with_boss_damage_defeats_it_as_an_explosion_and_zero_damage_is_immune() {
    let mut r = rat();
    let mut out = SlotOut::default();
    assert!(r.apply_blast(&blast(0, true), 3, &mut out).is_none());
    assert!(out.is_empty() && r.alive());
    let result = r.apply_blast(&blast(4, true), 3, &mut out).unwrap();
    assert!(result.defeated);
    assert!(out.events.iter().any(|e| matches!(
        e,
        CombatEvent::EnemyDefeated {
            cause: DefeatCause::Explosion {
                charge: 1,
                player: Some(0),
                point_blank: true
            },
            ..
        }
    )));
}

#[test]
fn a_launched_body_at_120_px_s_defeats_it_and_a_slower_one_does_not() {
    let mut r = rat();
    let contact = |speed| SlotContact {
        launch: 9,
        body: false,
        source: 0,
        instigator: Some(1),
        speed,
        push: 1,
        damage: 0,
    };
    let mut out = SlotOut::default();
    assert!(r.apply_contact(&contact(119.0), 4, &mut out).is_none());
    assert!(r.alive());
    let result = r.apply_contact(&contact(120.0), 4, &mut out).unwrap();
    assert!(result.defeated);
    assert!(out.events.iter().any(|e| matches!(
        e,
        CombatEvent::EnemyDefeated {
            cause: DefeatCause::Melee,
            instigator: Some(1),
            ..
        }
    )));
}
