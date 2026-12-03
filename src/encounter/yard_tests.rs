//! ENEMY-2: the validator extension of the yard's kinds (spec section 13): the two roster kinds, their optional
//! facing, the Bard's home, the `beat_cleared` lock with goblin members, the 256-solid limit of the crash table and
//! the retired "bard rejected" rule (the engine id is `bomb_lobber`; the fan-concept name `bard` stays no kind).

use super::*;
use serde_json::{Value, json};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

const PATH: &str = crate::f01_yard::ENCOUNTER_PATH;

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

fn rejected(edit: impl FnOnce(&mut Value)) -> String {
    let mut v = base();
    edit(&mut v);
    text(&parse_sidecar(&v.to_string(), &ctx()).expect_err("the edited sidecar is rejected"))
}

#[test]
fn the_shipped_sidecar_validates_and_its_kinds_and_beats_are_what_the_spec_says() {
    let enc = parse_sidecar(&base().to_string(), &ctx()).unwrap_or_else(|e| panic!("{}", text(&e)));
    use crate::bomb_lobber::YardKind::{Bard, Chopper};
    assert_eq!(
        enc.roster.iter().map(|r| r.kind.yard()).collect::<Vec<_>>(),
        [None, None, Some(Bard), Some(Chopper)]
    );
    assert_eq!(
        enc.roster.iter().map(|r| r.facing).collect::<Vec<_>>(),
        [1, 1, -1, -1]
    );
    assert_eq!(enc.roster[2].home, 928);
    // Y1 holds the two goblins and the Bard, Y2 the Chopper; the grate waits on Y1.
    assert_eq!(enc.beat_roster(0), [0, 1, 2]);
    assert_eq!(enc.beat_roster(1), [3]);
    assert_eq!(enc.locks[0].opens_on, LockEvent::BeatCleared { beat: 0 });
    assert_eq!(enc.max_living, 4);
    assert!(enc.waves);
    assert_eq!(enc.props.len(), 1);
    assert_eq!(enc.statics.len(), 2);
}

#[test]
fn the_fan_concept_name_is_no_roster_kind_and_the_engine_ids_are() {
    // The old "bard rejected" rule: the display name is not a kind; the engine id is.
    let err = rejected(|v| v["roster"][2]["kind"] = json!("bard"));
    assert!(err.contains("bard"), "{err}");
    let enc = parse_sidecar(&base().to_string(), &ctx()).unwrap();
    assert!(enc.roster[2].kind.yard().is_some());
    assert_eq!(
        crate::bomb_lobber::YardKind::from_kind("bomb_lobber"),
        Some(crate::bomb_lobber::YardKind::Bard)
    );
    assert!(crate::bomb_lobber::YardKind::from_kind("bard").is_none());
}

#[test]
fn a_facing_is_one_or_minus_one_and_only_the_bard_takes_a_home() {
    let err = rejected(|v| v["roster"][3]["facing"] = json!(2));
    assert!(err.contains("a facing is 1 or -1"), "{err}");
    let err = rejected(|v| v["roster"][3]["home"] = json!(1568));
    assert!(err.contains("has a home"), "{err}");
    let err = rejected(|v| {
        v["roster"][0]["facing"] = json!(1);
    });
    assert!(err.contains("has a facing"), "{err}");
    // A Bard without a facing defaults to 1 and without a home to its x.
    let mut v = base();
    v["roster"][2].as_object_mut().unwrap().remove("facing");
    v["roster"][2].as_object_mut().unwrap().remove("home");
    let enc = parse_sidecar(&v.to_string(), &ctx()).unwrap();
    assert_eq!((enc.roster[2].facing, enc.roster[2].home), (1, 928));
}

#[test]
fn the_grate_names_a_beat_with_a_member_or_is_refused() {
    let err = rejected(|v| v["locks"][0]["opens_on"]["target"] = json!("Y9"));
    assert!(err.contains("Y9") || err.contains("lock"), "{err}");
}
