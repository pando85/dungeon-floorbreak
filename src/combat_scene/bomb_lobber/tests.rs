//! ENEMY-2: the Bomb Bard's slot adapter and its bomb yard (`docs/01-design/floor-01-remaining-enemies.md`
//! sections 7.3 and 7.4): reactions, the reserved charge slots, the kick return (and what does not return a bomb),
//! the one return per bomb and the restart.

use super::*;
use crate::combat::{CARL_JAB, CARL_PUSH_KICK, MoveId};
use crate::party::HeroId;
use crate::rest_fixtures::{BOT, Party};
use crate::scene_enemy::{HitSource, SlotHit};
use crate::yard_fixtures::{YardSim, moving};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn sim() -> YardSim {
    YardSim::new(
        &root(),
        Party::Solo { uncontrolled: BOT },
        Some(HeroId::Donut),
    )
    .unwrap()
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

/// A sim with the goblins gone, Carl idle far west, stepped until a bomb lies on the floor.
fn with_landed_bomb() -> YardSim {
    let mut s = sim();
    for g in &mut s.combat.enemies {
        g.health = 0;
    }
    s.place(HeroId::Carl, 768.0, 1);
    for _ in 0..300 {
        s.step1(moving(0.0));
        if s.view().bombs().iter().any(|b| b.landed) {
            return s;
        }
    }
    panic!("no bomb landed");
}

fn bomb_box(s: &YardSim) -> Rect {
    let b = s.view().bombs()[0];
    Rect {
        left: b.x - 4.0,
        bottom: b.y,
        width: 8.0,
        height: 28.0,
    }
}

#[test]
fn the_adapter_reacts_by_the_spec_table() {
    let mut s = sim();
    let tick = s.tick() + 1;
    let e = &mut s.combat.slot_enemies_mut()[0];
    let mut out = SlotOut::default();
    // A swat does nothing to a Bard that is not mid throw; a blast with no boss damage (its own bomb) neither.
    assert!(
        e.apply_hit(&hit(HitSource::DonutSwat, 0), tick, &mut out)
            .is_none()
    );
    assert!(e.hp() == 3);
    // A jab hurts: 3 to 2.
    let r = e
        .apply_hit(&hit(HitSource::CarlMelee(MoveId::Jab), 1), tick, &mut out)
        .unwrap();
    assert_eq!((r.hp_left, r.defeated), (2, false));
    // A launched body below 120 px/s does nothing; at 120 it is 1 damage.
    let slow = SlotContact {
        launch: 1,
        body: false,
        source: 0,
        instigator: Some(0),
        speed: 100.0,
        push: 1,
        damage: 0,
    };
    assert!(e.apply_contact(&slow, tick, &mut out).is_none());
    let fast = SlotContact {
        speed: 120.0,
        ..slow
    };
    assert_eq!(e.apply_contact(&fast, tick, &mut out).unwrap().hp_left, 1);
    assert_eq!(e.kind(), "bomb_lobber");
    assert!(!e.holds_token(), "it ignores the attack token");
}

#[test]
fn the_charge_slots_are_reserved_behind_the_thrown_charge_and_a_throw_fills_the_bards() {
    let s = with_landed_bomb();
    assert_eq!(
        s.combat.charges.len(),
        2,
        "the thrown slot placeholder and the Bard's"
    );
    assert!(s.combat.is_bomb_slot(1));
    let c = &s.combat.charges[1];
    assert!(!c.detonated);
    assert!(matches!(
        c.owner_kind,
        OwnerKind::Enemy {
            source: BOMB_LOBBER_SOURCE,
            ..
        }
    ));
    assert_eq!(c.owner, None);
    assert_eq!(
        c.profile,
        YardTuning::active().bomb_lobber.bomb_profile.profile()
    );
    assert!(!c.profile.breaks_structures && c.chain_depth == 0);
}

#[test]
fn only_a_push_kick_or_an_air_kick_returns_a_bomb_and_only_once() {
    let mut s = with_landed_bomb();
    let area = bomb_box(&s);
    let tick = s.tick();
    for id in [
        MoveId::Jab,
        MoveId::Haymaker,
        MoveId::Stomp,
        MoveId::DiveStomp,
        MoveId::FollowKick,
    ] {
        s.combat.bomb_kick(area, id, 0, 1, tick);
        assert!(
            !s.view().bombs()[0].returned,
            "{id:?} does nothing to a bomb"
        );
    }
    // A kick that misses the kick box does nothing either.
    let far = Rect {
        left: area.left + 100.0,
        ..area
    };
    s.combat.bomb_kick(far, MoveId::PushKick, 0, 1, tick);
    assert!(!s.view().bombs()[0].returned);
    s.combat.bomb_kick(area, MoveId::AirKick, 0, 1, tick);
    let b = s.view().bombs()[0];
    assert!(b.returned && !b.landed);
    let stick = s.combat.bombs().next().unwrap().1;
    assert_eq!((stick.vx, stick.vy), (240.0, 220.0), "the kicker's facing");
    // One return per bomb: a second kick is ignored.
    let events = s.combat.events.len();
    s.combat.bomb_kick(area, MoveId::PushKick, 1, -1, tick);
    assert_eq!(s.combat.events.len(), events);
    assert_eq!(s.combat.charges[1].owner, Some(0));
}

#[test]
fn a_push_kick_move_id_is_the_one_the_slot_strike_passes() {
    // The adapter's strike hook receives the move id of the active move (the push kick spec).
    assert_eq!(CARL_PUSH_KICK.id, MoveId::PushKick);
}

#[test]
fn a_restart_clears_the_bomb_and_reserves_the_slots_again() {
    let mut s = with_landed_bomb();
    assert_eq!(s.view().bombs().len(), 1);
    s.combat.restart(&mut s.scene);
    assert_eq!(s.view().bombs().len(), 0);
    assert_eq!(s.combat.charges.len(), 2);
    assert!(s.combat.charges.iter().all(|c| c.detonated));
    assert!(s.combat.is_bomb_slot(1));
}
