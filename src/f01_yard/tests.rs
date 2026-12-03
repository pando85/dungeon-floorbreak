//! ENEMY-2 room tests: the pinned files, the launch, the roster (goblins in the fixture, the Bard and the Chopper
//! in the slot), the grate with goblin members, the crash table of the stack and the replay.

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
        hash("assets/data/gameplay/enemy_yard_v0.json"),
        crate::bomb_lobber::TUNING_HASH
    );
    for (key, value) in data_pins() {
        assert_ne!(value, 0, "{key}");
    }
}

#[test]
fn the_room_spawns_its_goblins_into_the_fixture_and_its_two_kinds_into_the_slot() {
    let run = launch(&root()).unwrap();
    assert_eq!(
        run.fixture.enemies.iter().map(|e| e.x).collect::<Vec<_>>(),
        vec![608, 672]
    );
    let mut scene = SceneSim::new_at(&run.kit, 360, run.fixture.carl_x).unwrap();
    let combat = combat_of(&run, &mut scene).unwrap();
    let kinds: Vec<&str> = combat.slot_enemies().iter().map(|e| e.kind()).collect();
    assert_eq!(kinds, ["bomb_lobber", "sidecar_ram"]);
    let ids: Vec<u32> = combat
        .slot_enemies()
        .iter()
        .map(|e| e.target_id())
        .collect();
    assert_eq!(
        ids,
        [YardKind::Bard.target_id(2), YardKind::Chopper.target_id(3)]
    );
    assert!(!combat.roster_cleared());
    assert!(combat.env().is_some(), "the env step is live");
    // The charge list: no authored charge, then the thrown-charge slot (an inert placeholder), then the Bard's.
    assert_eq!(combat.dynamite_slot(), 0);
    assert_eq!(combat.charges.len(), 2);
    assert!(combat.charges.iter().all(|c| c.detonated));
    assert!(combat.is_bomb_slot(1) && !combat.is_bomb_slot(0));
    let line = entry_line(&run);
    assert!(line.starts_with("F01_YARD_ENTRY"), "{line}");
    assert!(line.contains("goblins=2 bards=1 choppers=1"), "{line}");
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
fn a_roster_kind_other_than_the_yards_is_refused_not_dropped() {
    let run = launch(&root()).unwrap();
    assert!(goblins_and_yard_only(&run.loaded.encounter.roster).is_ok());
    let mut roster = run.loaded.encounter.roster.clone();
    roster[3].kind = encounter::RosterKind::Slime;
    let error = goblins_and_yard_only(&roster).expect_err("a slime is refused");
    assert!(error.contains("not a yard kind"), "{error}");
}

#[test]
fn the_room_holds_the_post_hoarder_pin_and_the_thrown_charge_under_the_story_flags() {
    use crate::story_unlock::SPECIAL_THROWN_CHARGE;
    let run = launch(&root()).unwrap();
    assert_eq!(run.loaded.encounter.story_pin, PIN_POST_PILE_BOSS);
    let (carl, donut) = crate::f01_late::Loadout::Story.flags();
    let mut scene = SceneSim::new_at(&run.kit, 360, run.fixture.carl_x).unwrap();
    let story = combat_for(&run, &mut scene, carl, donut, None).unwrap();
    assert!(story.story_holds(SPECIAL_THROWN_CHARGE));
    let mut scene = SceneSim::new_at(&run.kit, 360, run.fixture.carl_x).unwrap();
    let plain = combat_of(&run, &mut scene).unwrap();
    assert!(!plain.story_holds(SPECIAL_THROWN_CHARGE));
}

/// ENEMY-Q15 with goblin members: the grate stands while any of the two goblins or the Bard of Y1 is alive and
/// opens on the tick the last one falls; the Chopper (Y2) never holds it.
#[test]
fn the_grate_waits_on_the_whole_of_the_first_beat_goblins_included() {
    let run = launch(&root()).unwrap();
    let mut scene = SceneSim::new_at(&run.kit, 360, run.fixture.carl_x).unwrap();
    let mut combat = combat_of(&run, &mut scene).unwrap();
    let grate = |scene: &SceneSim| {
        scene
            .world
            .solids
            .iter()
            .any(|b| b.intact && b.rect.left == 1152.0 && b.rect.width == 16.0)
    };
    combat.step(&mut scene, RawInput::NONE);
    assert!(grate(&scene), "standing at the start");
    for g in &mut combat.enemies {
        g.health = 0;
    }
    combat.step(&mut scene, RawInput::NONE);
    assert!(grate(&scene), "the Bard still lives");
    let t = crate::bomb_lobber::YardTuning::active();
    for e in combat.slot_enemies_mut().iter_mut() {
        if let Some(b) = e
            .as_any_mut()
            .and_then(|a| a.downcast_mut::<crate::combat_scene::bomb_lobber::BombLobberEnemy>())
        {
            let mut bard = b.bard().clone();
            let mut out = crate::bomb_lobber::YardStep::default();
            let _ = bard.hit(
                t,
                1,
                crate::bomb_lobber::BardHit {
                    kind: crate::swarmer::HitKind::Blast,
                    damage: 99,
                    way: 1,
                    player: 0,
                    spec: None,
                },
                &mut out,
            );
            *b = b.clone().with_bard(bard);
        }
    }
    combat.step(&mut scene, RawInput::NONE);
    assert!(
        !grate(&scene),
        "open once Y1 is down, with the Chopper alive"
    );
    assert!(
        !combat.roster_cleared(),
        "the exit still waits for the Chopper"
    );
}
