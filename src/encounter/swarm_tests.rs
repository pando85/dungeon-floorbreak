//! ENEMY-1: the validator extension of the warren's kinds (spec section 13): the four swarm roster kinds, their
//! optional facing and home, the clutch's exemption from the synchronized-spawn rule and the `beat_cleared` lock.

use super::*;
use serde_json::{Value, json};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

const PATH: &str = crate::f01_warren::ENCOUNTER_PATH;

fn text(errs: &[EncounterError]) -> String {
    errs.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

fn base() -> Value {
    serde_json::from_str(&std::fs::read_to_string(root().join(PATH)).unwrap()).unwrap()
}

fn ctx() -> Context {
    let l = load(root(), PATH).unwrap_or_else(|e| panic!("{}", text(&e)));
    Context {
        room: l.room,
        classes: l.classes,
        ceiling_px: l.ceiling_px,
    }
}

/// The error text after `edit` (the edited sidecar must be rejected).
fn rejected(edit: impl FnOnce(&mut Value)) -> String {
    let mut v = base();
    edit(&mut v);
    text(&parse_sidecar(&v.to_string(), &ctx()).expect_err("the edited sidecar is rejected"))
}

#[test]
fn the_shipped_sidecar_validates_and_its_kinds_and_beats_are_what_the_spec_says() {
    let enc = parse_sidecar(&base().to_string(), &ctx()).unwrap_or_else(|e| panic!("{}", text(&e)));
    let kinds: Vec<Option<crate::swarmer::SwarmKind>> =
        enc.roster.iter().map(|r| r.kind.swarm()).collect();
    use crate::swarmer::SwarmKind::{Clutch, Guard, Rat, Swarmer};
    assert_eq!(
        kinds,
        [
            Some(Rat),
            Some(Rat),
            Some(Rat),
            Some(Clutch),
            Some(Guard),
            Some(Swarmer),
            Some(Swarmer)
        ]
    );
    // The rats and the guard face left; the swarmers and the clutch default to 1; the homes are the clutch x.
    assert_eq!(
        enc.roster.iter().map(|r| r.facing).collect::<Vec<_>>(),
        [-1, -1, -1, 1, -1, 1, 1]
    );
    assert_eq!(enc.roster[4].home, 1600);
    assert_eq!(enc.roster[0].home, 576, "the roster x by default");
    // The beats: W1 is the three rats, W2 the nest; the grate waits on W1.
    assert_eq!(enc.beat_roster(0), [0, 1, 2]);
    assert_eq!(enc.beat_roster(1), [3, 4, 5, 6]);
    assert!(enc.beat_roster(2).is_empty());
    assert_eq!(enc.locks.len(), 1);
    assert_eq!(enc.locks[0].opens_on, LockEvent::BeatCleared { beat: 0 });
    assert_eq!(enc.max_living, 4);
    assert!(enc.waves);
}

#[test]
fn a_facing_is_one_or_minus_one_on_a_rat_a_swarmer_and_a_guard_and_never_on_a_clutch_or_a_goblin() {
    let err = rejected(|v| v["roster"][0]["facing"] = json!(2));
    assert!(err.contains("a facing is 1 or -1"), "{err}");
    let err = rejected(|v| v["roster"][3]["facing"] = json!(1));
    assert!(
        err.contains("only a slime, a rat, a swarmer, a swarm_guard, a bomb_lobber or a sidecar_ram has a facing"),
        "{err}"
    );
    let err = rejected(|v| {
        v["roster"][5]["kind"] = json!("goblin");
        v["roster"][5]["facing"] = json!(1);
    });
    assert!(err.contains("has a facing"), "{err}");
}

#[test]
fn a_home_is_a_rat_swarmer_guard_or_slime_thing_and_a_linked_pool_is_a_slimes() {
    let err = rejected(|v| {
        v["roster"][5]["kind"] = json!("goblin");
        v["roster"][5]["home"] = json!(1500);
    });
    assert!(err.contains("has a home"), "{err}");
    let err = rejected(|v| v["roster"][0]["linked_pool"] = json!("pool"));
    assert!(err.contains("only a slime has a linked_pool"), "{err}");
    // A clutch has no home either (it is the column the others guard).
    let err = rejected(|v| v["roster"][3]["home"] = json!(1600));
    assert!(err.contains("has a home"), "{err}");
}

#[test]
fn the_clutch_joins_no_synchronized_spawn_but_two_bodies_with_one_trigger_and_delay_do() {
    // The shipped roster: the clutch and the guard share trigger 1232 and delay 0 and pass.
    let enc = parse_sidecar(&base().to_string(), &ctx()).unwrap();
    assert_eq!(enc.roster[3].trigger_x, enc.roster[4].trigger_x);
    assert_eq!(enc.roster[3].delay_ticks, enc.roster[4].delay_ticks);
    // Two bodies of the same wake are refused.
    let err = rejected(|v| v["roster"][5]["delay_ticks"] = json!(0));
    assert!(
        err.to_lowercase().contains("synchronized") || err.contains("spawn"),
        "{err}"
    );
}

#[test]
fn a_beat_cleared_lock_names_an_existing_beat_and_no_surface() {
    let err = rejected(|v| v["locks"][0]["opens_on"]["target"] = json!("W9"));
    assert!(err.contains("W9"), "{err}");
    let err = rejected(|v| v["locks"][0]["opens_on"]["surface"] = json!(0));
    assert!(
        err.contains("a beat_cleared lock names no surface"),
        "{err}"
    );
}

#[test]
fn the_body_check_uses_the_kinds_idle_hurtbox_mirrored_by_its_facing() {
    // A rat facing left at x 20 has its body [0, 34): left of the 16 px wall, out of bounds.
    let err = rejected(|v| v["roster"][0]["x"] = json!(20));
    assert!(
        err.to_lowercase().contains("bounds") || err.contains("rat_a"),
        "{err}"
    );
}

/// ENEMY-AD-CORRIDOR: the rats' corridor is sidecar data (the W1 trigger to the grate x); only a rat takes one
/// and it must be a real span.
#[test]
fn the_rats_corridor_is_data_and_only_a_rat_with_a_real_span_takes_one() {
    let enc = parse_sidecar(&base().to_string(), &ctx()).unwrap_or_else(|e| panic!("{}", text(&e)));
    let rats: Vec<_> = enc
        .roster
        .iter()
        .filter(|r| r.kind.swarm() == Some(crate::swarmer::SwarmKind::Rat))
        .collect();
    assert_eq!(rats.len(), 3);
    let grate = enc.locks[0].solid.x;
    for r in rats {
        assert_eq!(
            r.corridor,
            Some((r.trigger_x.unwrap(), grate)),
            "the corridor runs from the W1 trigger to the grate"
        );
    }
    assert!(
        enc.roster
            .iter()
            .filter(|r| r.kind.swarm() != Some(crate::swarmer::SwarmKind::Rat))
            .all(|r| r.corridor.is_none())
    );
    let e = rejected(|v| v["roster"][0]["corridor"] = json!([500, 500]));
    assert!(e.contains("corridor"), "{e}");
    let e = rejected(|v| v["roster"][4]["corridor"] = json!([384, 1152]));
    assert!(e.contains("only a rat has a corridor"), "{e}");
}
