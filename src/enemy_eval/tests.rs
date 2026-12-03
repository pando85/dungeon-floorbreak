//! ENEMY-1: the warren's gate table. The rows hold, the report is deterministic, and the two rows that measure
//! the negative controls' stall (WE-4, WE-9) are the documented open finding ENEMY-Q27, not a regression.

use super::*;
use std::path::Path;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn the_warren_rows_hold_except_the_two_negative_control_rows_of_enemy_q27() {
    let e = evaluate(root()).unwrap();
    println!("{}", e.text());
    assert_eq!(e.rows.len(), 11);
    for row in &e.rows {
        let open = matches!(row.id, "WE-4" | "WE-9");
        assert_eq!(
            row.passes,
            Some(!open),
            "{}: {} ({})",
            row.id,
            row.name,
            row.detail
        );
    }
    // The three positive policies clear inside their bands with nobody defeated, and take at most the damage
    // the table allows.
    let carl = e.run(Policy::CarlDirect);
    let donut = e.run(Policy::DonutMobile);
    let duo = e.run(Policy::Duo);
    assert!(carl.cleared.is_some() && carl.defeated.is_none());
    assert!(donut.cleared.is_some() && donut.defeated.is_none());
    assert!(duo.cleared.is_some() && duo.defeated.is_none());
    // ENEMY-Q27, the open finding: a passive hero stops at the grate beyond every rat's leash, nothing reaches
    // it and nothing happens for 600 ticks.
    for p in [Policy::NoInteraction, Policy::HoldAttackTrivial] {
        let r = e.run(p);
        assert!(
            r.cleared.is_none() && r.stalled && r.hero_hits == 0,
            "{p:?}"
        );
    }
    // Nothing is out of its lane, ever, and the pack never exceeds the living cap.
    assert!(
        e.runs
            .iter()
            .all(|r| r.out_of_lane == 0 && r.max_living <= 4)
    );
}

#[test]
fn the_evaluation_is_deterministic_and_the_text_ends_with_the_summary_line() {
    let a = evaluate(root()).unwrap();
    let b = evaluate(root()).unwrap();
    assert_eq!(a.text(), b.text());
    assert_eq!(a.json(), b.json());
    let last = a.text().lines().last().unwrap().to_owned();
    assert!(last.starts_with("ENEMY_EVAL "), "{last}");
    assert!(last.ends_with("/11"), "{last}");
}

#[test]
fn a_source_maps_to_the_enemy_that_dealt_it() {
    assert_eq!(
        enemy_of_source(crate::swarmer::blow_source(RAT_SOURCE_ID, 2)),
        Some(SwarmKind::Rat.target_id(2))
    );
    assert_eq!(
        enemy_of_source(crate::swarmer::blow_source(GUARD_SOURCE_ID, 4)),
        Some(SwarmKind::Guard.target_id(4))
    );
    assert_eq!(
        enemy_of_source(crate::swarmer::blow_source(SWARMER_SOURCE_ID, 0x100 + 3)),
        Some(crate::swarmer::spawn_id(0, 3))
    );
    assert_eq!(
        enemy_of_source(crate::swarmer::blow_source(SWARMER_SOURCE_ID, 6)),
        Some(SwarmKind::Swarmer.target_id(6))
    );
    assert_eq!(enemy_of_source(0xFFFF), None);
}
