//! ENEMY-2 presentation tests (the pure half): the frame maps of the BARD-01, CHOP-01, VFX-01 and Chopper VFX
//! manifests, and that the maps read the state through shared references only.

use super::*;
use crate::bomb_lobber::{BardSpawn, BardState};
use crate::sidecar_ram::RamSpawn;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn manifest(name: &str) -> serde_json::Value {
    let text = std::fs::read_to_string(root().join("assets/manifests").join(name)).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn bard() -> Bard {
    Bard::new(
        YardTuning::active(),
        &BardSpawn {
            index: 0,
            x: 900.0,
            floor_y: 0.0,
            home: 900.0,
            trigger_x: None,
            delay_ticks: 0,
            facing: -1,
        },
    )
}

fn chopper() -> Chopper {
    Chopper::new(
        YardTuning::active(),
        &RamSpawn {
            index: 0,
            x: 1568.0,
            floor_y: 0.0,
            trigger_x: None,
            delay_ticks: 0,
            facing: -1,
        },
    )
}

#[test]
fn the_atlas_constants_are_the_manifests() {
    for (file, atlas, frames) in [
        ("bard_01.json", BARD, 16),
        ("chop-01.json", CHOPPER, 16),
        ("vfx-01.json", BOMB, 12),
        ("chop_crash_vfx.json", CRASH_VFX, 5),
        ("chop_vfx_small.json", SMALL_VFX, 10),
    ] {
        let m = manifest(file);
        assert_eq!(
            m["frame_size"],
            serde_json::json!([atlas.frame.0, atlas.frame.1]),
            "{file}"
        );
        assert_eq!(
            m["pivot"],
            serde_json::json!([atlas.pivot.0, atlas.pivot.1]),
            "{file}"
        );
        assert_eq!(atlas.frames, frames, "{file}");
        assert_eq!(m["output_atlas"].as_str().unwrap(), atlas.path, "{file}");
    }
}

#[test]
fn the_idle_and_down_tick_tables_are_the_manifests() {
    let b = manifest("bard_01.json");
    let ticks: Vec<u64> = b["bard"]["frames"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["ticks"].as_u64().unwrap_or(0))
        .collect();
    assert_eq!(&ticks[0..3], [14, 10, 14]);
    assert_eq!(ticks[3], u64::from(BARD_WALK));
    assert_eq!((ticks[13], ticks[14]), (4, 8));
    let c = manifest("chop-01.json");
    let ticks: Vec<u64> = c["chopper"]["frames"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["ticks"].as_u64().unwrap_or(0))
        .collect();
    assert_eq!(&ticks[0..3], [12, 8, 12]);
    assert_eq!((ticks[9], ticks[10], ticks[11], ticks[12]), (3, 9, 4, 8));
    assert_eq!((ticks[13], ticks[14]), (6, 10));
    let crash = manifest("chop_crash_vfx.json");
    let ticks: Vec<u32> = crash["chop_vfx"]["frames"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["ticks"].as_u64().unwrap() as u32)
        .collect();
    assert_eq!(ticks, CRASH_VFX_TICKS);
}

#[test]
fn the_bard_frames_follow_its_state_and_the_tell_holds_frame_8() {
    let t = YardTuning::active();
    let mut b = bard();
    assert!([0u8, 1, 2].contains(&bard_frame(t, &b, 0, Look::default())));
    b.state = BardState::Tell;
    assert_eq!(bard_frame(t, &b, 0, Look::default()), 7, "attack tick 0");
    assert_eq!(bard_frame(t, &b, 99, Look::default()), 7);
    b.state = BardState::Recover;
    assert_eq!(bard_frame(t, &b, 0, Look::default()), 11);
    b.state = BardState::Hurt;
    assert_eq!(bard_frame(t, &b, 0, Look::default()), 12);
    b.state = BardState::Down;
    for (age, frame) in [(0, 13), (3, 13), (4, 14), (11, 14), (12, 15), (500, 15)] {
        let look = Look {
            moving: false,
            down_age: Some(age),
        };
        assert_eq!(bard_frame(t, &b, 0, look), frame, "age {age}");
    }
}

#[test]
fn the_chopper_frames_follow_its_state_the_ram_overlay_and_the_crash_strip() {
    let t = YardTuning::active();
    let mut c = chopper();
    let still = Look::default();
    assert!([0u8, 1, 2].contains(&chopper_frame(t, &c, 0, still, None, None)));
    // A hit in a rest shows 11 for 4 ticks then 12 for 8.
    assert_eq!(chopper_frame(t, &c, 0, still, None, Some(0)), 11);
    assert_eq!(chopper_frame(t, &c, 0, still, None, Some(4)), 12);
    assert!([0u8, 1, 2].contains(&chopper_frame(t, &c, 0, still, None, Some(12))));
    c.state = RamState::Tell;
    assert_eq!(chopper_frame(t, &c, 0, still, None, None), 7);
    c.state = RamState::Charge;
    assert_eq!(
        chopper_frame(t, &c, 0, still, Some(0), None),
        9,
        "ram overlay"
    );
    assert_eq!(chopper_frame(t, &c, 0, still, Some(3), None), 10);
    assert!((3..=6).contains(&chopper_frame(t, &c, 7, still, None, None)));
    // The wreck by hits.
    c.state = RamState::Down;
    let look = |age| Look {
        moving: false,
        down_age: Some(age),
    };
    assert_eq!(chopper_frame(t, &c, 0, look(0), None, None), 13);
    assert_eq!(chopper_frame(t, &c, 0, look(6), None, None), 14);
    assert_eq!(chopper_frame(t, &c, 0, look(16), None, None), 15);
}

#[test]
fn the_crash_vfx_and_the_small_tags_play_their_tick_tables() {
    let ticks: Vec<u32> = CRASH_VFX_TICKS.to_vec();
    let mut age = 0u64;
    for (frame, t) in ticks.iter().enumerate() {
        for k in 0..u64::from(*t) {
            assert_eq!(crash_vfx_frame(age + k), Some(frame as u8));
        }
        age += u64::from(*t);
    }
    assert_eq!(crash_vfx_frame(age), None, "it ends after 28 ticks");
    assert_eq!(small_vfx_frame(EXHAUST_PUFF, 0, false), Some(0));
    assert_eq!(small_vfx_frame(EXHAUST_PUFF, 8, false), Some(2));
    assert_eq!(small_vfx_frame(EXHAUST_PUFF, 12, false), None, "one-shot");
    assert_eq!(small_vfx_frame(WRECK_SMOKE, 0, true), Some(6));
    assert_eq!(small_vfx_frame(WRECK_SMOKE, 8 * 4, true), Some(6), "loops");
    assert_eq!(bomb_frame(0), 0);
    assert_eq!(bomb_frame(8), 2);
    assert_eq!(bomb_frame(12), 0);
}
