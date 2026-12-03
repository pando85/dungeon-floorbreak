//! ENEMY-1 room tests: the pinned files, the launch, the slot roster, the grate and the replay.

use super::*;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn hash(path: &str) -> u64 {
    crate::donut_mana::content_hash(&std::fs::read_to_string(root().join(path)).expect("reads"))
}

#[test]
fn the_pinned_hashes_are_the_files() {
    assert_eq!(hash(ROOM_PATH), ROOM_HASH);
    assert_eq!(hash(ENCOUNTER_PATH), ENCOUNTER_HASH);
    let run = launch(&root()).expect("the room launches");
    assert_eq!(run.loaded.room_hash, ROOM_HASH);
    assert_eq!(run.loaded.sidecar_hash, ENCOUNTER_HASH);
    assert_eq!(
        hash("assets/data/gameplay/enemy_swarm_v0.json"),
        crate::swarmer::TUNING_HASH
    );
    for (key, value) in data_pins() {
        assert_ne!(value, 0, "{key}");
    }
}

#[test]
fn the_room_spawns_its_seven_enemies_from_the_roster() {
    let run = launch(&root()).unwrap();
    let mut scene = SceneSim::new_at(&run.kit, 360, run.fixture.carl_x).unwrap();
    let combat = combat_of(&run, &mut scene).unwrap();
    let kinds: Vec<&str> = combat.slot_enemies().iter().map(|e| e.kind()).collect();
    assert_eq!(
        kinds,
        [
            "rat",
            "rat",
            "rat",
            "swarm_clutch",
            "swarm_guard",
            "swarmer",
            "swarmer"
        ]
    );
    let ids: Vec<u32> = combat
        .slot_enemies()
        .iter()
        .map(|e| e.target_id())
        .collect();
    assert_eq!(
        ids,
        [
            SwarmKind::Rat.target_id(0),
            SwarmKind::Rat.target_id(1),
            SwarmKind::Rat.target_id(2),
            SwarmKind::Clutch.target_id(3),
            SwarmKind::Guard.target_id(4),
            SwarmKind::Swarmer.target_id(5),
            SwarmKind::Swarmer.target_id(6),
        ]
    );
    assert!(!combat.roster_cleared());
    assert!(combat.env().is_some(), "the env step is live");
    let line = entry_line(&run);
    assert!(line.starts_with("F01_WARREN_ENTRY"), "{line}");
    assert!(
        line.contains("rats=3 swarmers=2 guards=1 clutches=1"),
        "{line}"
    );
}

#[test]
fn the_room_replays_to_the_same_hash_twice() {
    let run_once = || {
        let run = launch(&root()).unwrap();
        let mut scene = SceneSim::new_at(&run.kit, 360, run.fixture.carl_x).unwrap();
        let mut combat = combat_of(&run, &mut scene).unwrap();
        for tick in 1..=500u64 {
            combat.step(&mut scene, run.fixture.input(tick.min(SMOKE_TICKS)));
        }
        combat.state_hash(&scene)
    };
    assert_eq!(run_once(), run_once());
}

#[test]
fn a_roster_kind_other_than_the_warrens_is_refused_not_dropped() {
    let run = launch(&root()).unwrap();
    assert!(swarm_only(&run.loaded.encounter.roster).is_ok());
    let mut roster = run.loaded.encounter.roster.clone();
    roster[0].kind = encounter::RosterKind::Slime;
    let error = swarm_only(&roster).expect_err("a slime is refused");
    assert!(error.contains("not a warren kind"), "{error}");
}

#[test]
fn the_story_pin_is_a_neutral_label_no_table_row_carries() {
    let run = launch(&root()).unwrap();
    assert_eq!(run.loaded.encounter.story_pin, STORY_PIN);
    assert!(!crate::story_unlock::StoryTable::active().has_pin(STORY_PIN));
}
