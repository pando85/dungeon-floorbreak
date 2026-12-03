//! ENEMY-1: the warren's pure presenter: the frame maps equal the manifests, the frame functions are pure and
//! cover every state, and a presenter read leaves the simulation's hash alone.

use super::*;
use crate::rat::{RatSpawn, RatState};
use crate::swarmer::{ClutchSpawn, GuardSpawn, SwarmerSpawn};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn manifest(name: &str) -> serde_json::Value {
    serde_json::from_str(
        &std::fs::read_to_string(root().join("assets/manifests").join(name)).unwrap(),
    )
    .unwrap()
}

fn frames_of(m: &serde_json::Value, key: &str) -> Vec<(u64, u64)> {
    m[key]["frames"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["index"].as_u64().unwrap(),
                f["ticks"].as_u64().unwrap_or(0),
            )
        })
        .collect()
}

#[test]
fn the_atlas_constants_are_the_manifests() {
    for (name, atlas, key) in [
        ("rat-01.json", RAT, "rat"),
        ("scat-01.json", SWARMER, "scatterer"),
        ("brood-01.json", GUARD, "brood"),
        ("floor01_egg_clutch.json", CLUTCH, "egg_clutch"),
    ] {
        let m = manifest(name);
        assert_eq!(
            m["frame_size"],
            serde_json::json!([atlas.frame.0, atlas.frame.1]),
            "{name}"
        );
        assert_eq!(
            m["pivot"],
            serde_json::json!([atlas.pivot.0, atlas.pivot.1]),
            "{name}"
        );
        assert_eq!(m["output_atlas"], atlas.path, "{name}");
        assert_eq!(frames_of(&m, key).len() as u32, atlas.frames, "{name}");
    }
}

#[test]
fn the_tick_tables_are_the_manifests_frame_ticks() {
    let rat = frames_of(&manifest("rat-01.json"), "rat");
    assert_eq!(
        RAT_IDLE.to_vec(),
        rat[0..3].iter().map(|f| f.1 as u32).collect::<Vec<_>>()
    );
    assert!(rat[3..9].iter().all(|f| f.1 == u64::from(RAT_WALK)));
    assert_eq!(
        RAT_DOWN.to_vec(),
        rat[14..18].iter().map(|f| f.1 as u32).collect::<Vec<_>>()
    );
    let scat = frames_of(&manifest("scat-01.json"), "scatterer");
    assert_eq!(
        SWARMER_IDLE.to_vec(),
        scat[0..3].iter().map(|f| f.1 as u32).collect::<Vec<_>>()
    );
    assert!(scat[3..7].iter().all(|f| f.1 == u64::from(SWARMER_WALK)));
    assert_eq!(
        SWARMER_DOWN.to_vec(),
        scat[13..15].iter().map(|f| f.1 as u32).collect::<Vec<_>>()
    );
    let brood = frames_of(&manifest("brood-01.json"), "brood");
    assert_eq!(
        GUARD_IDLE.to_vec(),
        brood[0..3].iter().map(|f| f.1 as u32).collect::<Vec<_>>()
    );
    assert!(brood[3..7].iter().all(|f| f.1 == u64::from(GUARD_WALK)));
    assert_eq!(
        GUARD_DOWN.to_vec(),
        brood[13..15].iter().map(|f| f.1 as u32).collect::<Vec<_>>()
    );
    // The clutch: hit flash 4, twitch 6 and 6, break 6.
    let clutch = frames_of(&manifest("floor01_egg_clutch.json"), "egg_clutch");
    assert_eq!(clutch[1].1, CLUTCH_HIT_TICKS);
    assert_eq!(
        (clutch[2].1, clutch[3].1),
        (CLUTCH_TWITCH_TICKS, CLUTCH_TWITCH_TICKS)
    );
    assert_eq!(clutch[6].1, CLUTCH_BREAK_TICKS);
}

fn rat() -> Rat {
    Rat::new(
        SwarmTuning::active(),
        &RatSpawn {
            index: 0,
            x: 600.0,
            floor_y: 100.0,
            home: 600.0,
            trigger_x: Some(0.0),
            delay_ticks: 0,
            facing: -1,
            corridor: None,
        },
    )
}

#[test]
fn a_rat_idles_walks_and_falls_on_the_manifests_frames() {
    let t = SwarmTuning::active();
    let r = rat();
    assert_eq!(rat_frame(t, &r, 0, Look::default(), RatFall::Blunt), 0);
    assert_eq!(rat_frame(t, &r, 10, Look::default(), RatFall::Blunt), 1);
    assert_eq!(rat_frame(t, &r, 18, Look::default(), RatFall::Blunt), 2);
    let mut walking = r.clone();
    walking.state = RatState::Hunt;
    let look = Look {
        moving: true,
        down_age: None,
    };
    assert_eq!(rat_frame(t, &walking, 0, look, RatFall::Blunt), 3);
    assert_eq!(rat_frame(t, &walking, 4, look, RatFall::Blunt), 4);
    // The down strip: blunt 14, 15, 16, 17, 18; crush 16, 17, 18.
    let mut dead = r.clone();
    dead.hit(t, crate::swarmer::HitKind::Melee, 1);
    let at = |age: u64, fall| {
        rat_frame(
            t,
            &dead,
            0,
            Look {
                moving: false,
                down_age: Some(age),
            },
            fall,
        )
    };
    assert_eq!(
        [
            at(0, RatFall::Blunt),
            at(4, RatFall::Blunt),
            at(12, RatFall::Blunt),
            at(16, RatFall::Blunt),
            at(24, RatFall::Blunt)
        ],
        [14, 15, 16, 17, 18]
    );
    assert_eq!(
        [
            at(0, RatFall::Crush),
            at(4, RatFall::Crush),
            at(12, RatFall::Crush)
        ],
        [16, 17, 18]
    );
}

#[test]
fn the_guard_and_the_swarmer_show_their_tell_strike_and_down_frames() {
    let t = SwarmTuning::active();
    let g = Guard::new(
        t,
        &GuardSpawn {
            index: 0,
            x: 1500.0,
            floor_y: 100.0,
            home: 1600.0,
            trigger_x: Some(0.0),
            delay_ticks: 0,
            facing: -1,
        },
    );
    assert_eq!(
        guard_frame(t, &g, 0, Look::default()),
        0,
        "dormant holds frame 0"
    );
    let s = Swarmer::new(
        t,
        &SwarmerSpawn {
            source_index: 0,
            x: 600.0,
            floor_y: 100.0,
            home: 600.0,
            trigger_x: Some(0.0),
            delay_ticks: 0,
            facing: -1,
            emerging: true,
        },
    );
    assert_eq!(
        swarmer_frame(t, &s, 0, Look::default()),
        3,
        "an emerging spawn holds frame 3"
    );
    let mut dead = s.clone();
    dead.hit(t, crate::swarmer::HitKind::Melee, 1);
    let at = |age| {
        swarmer_frame(
            t,
            &dead,
            0,
            Look {
                moving: false,
                down_age: Some(age),
            },
        )
    };
    assert_eq!([at(0), at(4), at(12)], [13, 14, 15]);
}

#[test]
fn the_clutch_frames_follow_hp_hits_the_spawn_twitch_and_the_break() {
    let t = SwarmTuning::active();
    let mut c = Clutch::new(
        t,
        &ClutchSpawn {
            index: 0,
            clutch_index: 0,
            x: 1600.0,
            floor_y: 100.0,
            trigger_x: Some(0.0),
            delay_ticks: 0,
            max_living: 4,
        },
    );
    assert_eq!(clutch_frame(t, &c, 10, None), 0);
    let mut step = crate::swarmer::SwarmStep::default();
    c.hit(20, crate::swarmer::HitKind::Melee, 1, &mut step);
    assert_eq!(clutch_frame(t, &c, 21, None), 1, "intact hit flash");
    assert_eq!(clutch_frame(t, &c, 30, None), 4, "damaged");
    c.hit(40, crate::swarmer::HitKind::Melee, 1, &mut step);
    assert_eq!(clutch_frame(t, &c, 41, None), 5, "damaged hit flash");
    c.hit(60, crate::swarmer::HitKind::Melee, 1, &mut step);
    assert_eq!(clutch_frame(t, &c, 61, Some(1)), 6, "the break burst");
    assert_eq!(clutch_frame(t, &c, 80, Some(20)), 7, "broken");
}

/// A presenter read changes nothing the simulation hashes.
#[test]
fn reading_the_frames_leaves_the_state_hash_alone() {
    let mut sim = crate::swarm_fixtures::SwarmSim::new(
        &root(),
        crate::rest_fixtures::Party::Solo {
            uncontrolled: crate::rest_fixtures::BOT,
        },
        Some(crate::party::HeroId::Donut),
    )
    .unwrap();
    for _ in 0..200 {
        sim.step1(crate::swarm_fixtures::carl_direct(&sim.view()));
    }
    let before = sim.hash();
    let t = SwarmTuning::active();
    for (_, r) in sim.rats() {
        let _ = rat_frame(t, r, 999, Look::default(), RatFall::Blunt);
    }
    for (_, s) in sim.swarmers() {
        let _ = swarmer_frame(t, s, 999, Look::default());
    }
    if let Some(g) = sim.guard() {
        let _ = guard_frame(t, g, 999, Look::default());
    }
    if let Some(c) = sim.clutch() {
        let _ = clutch_frame(t, c, 999, None);
    }
    assert_eq!(sim.hash(), before);
}
