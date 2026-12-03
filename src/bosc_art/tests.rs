use super::*;
use crate::boss::{Boss, ball};
use crate::combat::CombatEvent;

fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The numbers of this module are the `bosc_presenter` block's.
#[test]
fn the_constants_are_the_presenter_map_of_the_kit_contract() {
    let text = std::fs::read_to_string(root().join(crate::ball_kit::BOS_CONTRACT)).unwrap();
    let c: serde_json::Value = serde_json::from_str(&text).unwrap();
    let p = &c["bosc_presenter"];
    assert_eq!(
        p["room"]["walking_line_y"].as_f64(),
        Some(f64::from(WALK_Y_AUTHORED))
    );
    assert_eq!(
        p["gate"]["column_x"].as_f64(),
        Some(f64::from(GATE_COLUMN_X))
    );
    assert_eq!(
        p["gate"]["panel_height"].as_f64(),
        Some(f64::from(GATE_PANEL_H))
    );
    assert_eq!(p["gate"]["clip_y"].as_f64(), Some(f64::from(GATE_CLIP_Y)));
    assert_eq!(
        p["gate"]["housing"]["x"].as_f64(),
        Some(f64::from(HOUSING_AT.0))
    );
    assert_eq!(
        p["gate"]["housing"]["y"].as_f64(),
        Some(f64::from(HOUSING_AT.1))
    );
    assert_eq!(
        p["gate"]["latch_arms"]["y"].as_f64(),
        Some(f64::from(LATCH_Y))
    );
    assert_eq!(
        p["gate"]["latch_arms"]["left"]["x"].as_f64(),
        Some(f64::from(LATCH_X[0]))
    );
    assert_eq!(
        p["gate"]["latch_arms"]["right"]["x"].as_f64(),
        Some(f64::from(LATCH_X[1]))
    );
    assert_eq!(
        p["gate"]["latch_arms"]["struck_hold_ticks"].as_u64(),
        Some(STRUCK_HOLD)
    );
    assert_eq!(
        p["gate"]["events"]["Hit"]["hold_ticks"].as_u64(),
        Some(IMPACT_HOLD)
    );
    assert_eq!(p["floor_lever"]["x"].as_f64(), Some(f64::from(LEVER_AT.0)));
    assert_eq!(p["floor_lever"]["y"].as_f64(), Some(f64::from(LEVER_AT.1)));
    assert_eq!(p["support"]["x"].as_f64(), Some(f64::from(SUPPORT_AT.0)));
    assert_eq!(p["support"]["y"].as_f64(), Some(f64::from(SUPPORT_AT.1)));
    assert_eq!(
        p["support"]["topple"]["x"].as_f64(),
        Some(f64::from(TOPPLE_AT.0))
    );
    assert_eq!(
        p["stairwell"]["x"].as_f64(),
        Some(f64::from(STAIRWELL_AT.0))
    );
    assert_eq!(
        p["stairwell"]["y"].as_f64(),
        Some(f64::from(STAIRWELL_AT.1))
    );
    assert_eq!(
        p["effects"]["roll_dust"]["y"].as_f64(),
        Some(f64::from(ROLL_DUST_Y))
    );
    assert_eq!(
        p["effects"]["roll_dust"]["rear_offset_px"].as_f64(),
        Some(f64::from(ROLL_DUST_REAR))
    );
    assert_eq!(
        p["effects"]["edge_arrow"]["y"].as_f64(),
        Some(f64::from(ARROW_Y))
    );
    for (key, (piece, x, y, mirror)) in ["L1", "L2", "L3", "L4"].into_iter().zip(RELIEFS) {
        let r = &p["reliefs"][key];
        assert_eq!(r["piece"].as_str(), Some(piece));
        assert_eq!(r["x"].as_f64(), Some(f64::from(x)));
        assert_eq!(r["y"].as_f64(), Some(f64::from(y)));
        assert_eq!(r["mirror_x"].as_bool(), Some(mirror));
    }
}

#[test]
fn every_piece_the_presenter_names_has_frames_in_the_contract() {
    let r = rects(&root()).unwrap();
    for piece in [
        "bosc_gate_panel",
        "bosc_gate_shake",
        "bosc_gate_impact",
        "bosc_gate_dust",
        "bosc_gate_housing",
        "bosc_latch_arm",
        "bosc_latch_arm_struck",
        "bosc_floor_lever",
        "bosc_floor_lever_pulled",
        "bosc_support_intact",
        "bosc_support_damaged",
        "bosc_support_topple",
        "bosc_support_broken",
        "bosc_relief_step",
        "bosc_relief_ledge",
        "bosc_stairwell",
        "bosc_roll_dust",
        "bosc_edge_arrow",
    ] {
        assert!(r.frame(piece, 0).is_some(), "{piece}");
    }
    assert_eq!(r.pieces["bosc_gate_shake"].len(), 2);
    assert_eq!(r.pieces["bosc_gate_dust"].len(), 4);
}

fn pieces(draws: &[Draw]) -> Vec<&'static str> {
    draws.iter().map(|d| d.piece).collect()
}

#[test]
fn the_draws_follow_the_gate_the_support_and_the_events() {
    let mut boss = Boss::new(ball(), 100.0);
    let walk = 516;
    // Raised: the panel (cropped under the ceiling), the housing, the arms, the lever, the reliefs.
    let d = draws(&boss, &[], 10, walk);
    let p = pieces(&d);
    for want in [
        "bosc_gate_panel",
        "bosc_gate_housing",
        "bosc_latch_arm",
        "bosc_floor_lever",
        "bosc_support_intact",
        "bosc_relief_step",
        "bosc_relief_ledge",
    ] {
        assert!(p.contains(&want), "{want}: {p:?}");
    }
    assert!(!p.contains(&"bosc_stairwell"), "closed before the release");
    let panel = d.iter().find(|x| x.piece == "bosc_gate_panel").unwrap();
    // Raised bottom 144: top at 520 - 144 - 160 = 216 (authored), cropped to the clip line 296.
    assert_eq!(panel.crop_top, 80.0);
    assert_eq!(
        panel.y,
        296.0 - 4.0,
        "shifted to the real walking line (516)"
    );
    // A latch struck 5 ticks ago shows its tipped frame; 12 ticks later it is idle again.
    let struck = [CombatEvent::GateTriggered {
        tick: 20,
        by: 1,
        device: crate::boss::DEVICE_LATCH_LEFT,
    }];
    assert!(pieces(&draws(&boss, &struck, 25, walk)).contains(&"bosc_latch_arm_struck"));
    assert!(!pieces(&draws(&boss, &struck, 32, walk)).contains(&"bosc_latch_arm_struck"));
    // A hit shows the impact frame for 6 ticks.
    let hit = [CombatEvent::GateHit { tick: 40, by: 0 }];
    assert!(pieces(&draws(&boss, &hit, 43, walk)).contains(&"bosc_gate_impact"));
    assert!(!pieces(&draws(&boss, &hit, 46, walk)).contains(&"bosc_gate_impact"));
    // The 640 room has none of it.
    let a = Boss::new(crate::boss::ball_bos_a(), 100.0);
    assert!(draws(&a, &[], 1, 420).is_empty());
    let _ = &mut boss;
}
