//! ENEMY-2: the `yard`, the second of the two Floor 1 enemy rooms
//! (`docs/01-design/floor-01-remaining-enemies.md` sections 7, 8, 10.2 and 12, ENEMY-Q7). It launches through
//! `--scene f01_late --f01-room yard` and is listed in the floor run between the Dozer and the hazard room: two
//! goblins screen a Goblin Bomb Bard who lobs over them (Y1), then a Goblin Copper Chopper charges a lane
//! bounded by a 48 px scrap stack and a 32 px tank (Y2).
//!
//! Bevy-free. [`launch`] loads the room and its encounter sidecar through the one room parser
//! ([`crate::encounter::load`]), composes the kit the way the Boiler does
//! ([`crate::f01_boiler::compose_kit`]) with the DP-Q45 lane ceiling and the sidecar's plain `solid` statics
//! (the cart and the tank) pushed in as lane steps ([`crate::trog_kit::lane_solids`]), and builds the fixture
//! and the checkpoint rules from the sidecar. [`combat_for`] then builds the combat state the scene, the
//! fixtures, `enemy_eval` and the PLAYTRACE verifier share:
//!
//! * the roster's goblins are the fixture's goblins, in roster order (the hazard room's rule, HAZA2-AD8); the
//!   Bard and the Chopper spawn from the sidecar roster through ENEMY-SLOT
//!   ([`crate::scene_enemy::spawn_from_roster`]);
//! * Carl holds the thrown charge here (the sidecar's pin `f01_pin_post_pile_boss`, the Dozer's and the hazard
//!   room's): a kicked-back bomb and a thrown stick are both his;
//! * the exit opens when the roster is clear (`defeat_roster`); the grate is the sidecar's `beat_cleared` lock
//!   (ENEMY-Q15), whose members are the beat's two goblins and the Bard; the scrap stack is a partition prop
//!   the Chopper's crash breaks to its remnant.
//!
//! The room and its sidecar are pinned ([`ROOM_HASH`], [`ENCOUNTER_HASH`]): [`launch`] refuses an edited
//! file, a test pins each constant to its file, and an edit is a deliberate re-pin here.

use std::path::Path;

use crate::bomb_lobber::YardKind;
use crate::camera_lab::room::EnemyKind;
use crate::carl_prog::CarlProgFlags;
use crate::combat::EnemyAi;
use crate::combat_scene::{CombatState, DemoRules, EnemySpawn, EnvRuntime, Fixture, Hold};
use crate::corridor::SceneSim;
use crate::donut_mana::DonutSetup;
use crate::donut_prog::DonutProgFlags;
use crate::encounter::{self, Loaded, RosterKind};
use crate::env_kit::EnvKit;
use crate::input::RawInput;
use crate::scene_enemy::{SlotRoom, spawn_from_roster};

/// The room's sidecar and room file.
pub const ENCOUNTER_PATH: &str = "assets/levels/floor01/f01_yard.encounter.json";
pub const ROOM_PATH: &str = "assets/levels/floor01/f01_yard.room.json";

/// FNV-1a 64 of the room file and of the sidecar (the Boiler's precedent: the files live under
/// `assets/levels`, so the hashes are constants).
pub const ROOM_HASH: u64 = 0xfb05_1d0c_9ea2_8b6b;
pub const ENCOUNTER_HASH: u64 = 0x60ca_043c_d5f7_5d68;
/// The `data_pins()` keys, scoped to this room by [`crate::f01_late::pin_applies`].
pub const ROOM_PIN_KEY: &str = "f01_yard_room";
pub const ENCOUNTER_PIN_KEY: &str = "f01_yard_encounter";

/// The manifest id of the room (`--f01-room`).
pub const ROOM_ID: &str = "yard";
/// The scene (fixture) name: a recording's `reset.name`.
pub const SCENE_NAME: &str = "f01_yard";
/// The marker of the headless smoke and the entry line.
pub const MARKER: &str = "F01_YARD";

/// A fixture seed is only recorded (the roster's goblins draw temperaments from `--cf02-seed`).
const FIXTURE_SEED: u64 = 0x0F01_7A2D;

/// The smoke script: hold right for this many ticks (a live run ignores it).
pub const SMOKE_TICKS: u64 = 600;
const WALK_RIGHT: &[Hold] = &[Hold {
    from: 0,
    to: SMOKE_TICKS,
    input: RawInput {
        move_x: 1.0,
        ..RawInput::NONE
    },
}];

/// The pin the sidecar names: after the Hoarder (the thrown charge is held).
pub const PIN_POST_PILE_BOSS: &str = "f01_pin_post_pile_boss";

/// A launched yard: everything a scene or a fixture needs.
#[derive(Debug, Clone)]
pub struct YardRun {
    pub kit: EnvKit,
    pub fixture: &'static Fixture,
    /// Respawn columns: the start column (the checkpoint lies behind it).
    pub rules: &'static DemoRules,
    pub loaded: Loaded,
}

/// The env runtime of a launched room: the grate lock, the scrap stack and the derived exit gate of a
/// `defeat_roster` room, placed on the walking line.
pub fn env_runtime(run: &YardRun) -> Result<EnvRuntime, String> {
    let enc = &run.loaded.encounter;
    Ok(EnvRuntime::new(enc)?.in_room(run.loaded.room.floor_y, &[], Some(enc.exit)))
}

/// A yard holds goblins and its two kinds only: any other roster kind is refused, never dropped (the hazard
/// room's rule).
fn goblins_and_yard_only(roster: &[encounter::RosterEntry]) -> Result<(), String> {
    match roster
        .iter()
        .find(|e| e.kind.yard().is_none() && e.kind != RosterKind::Room(EnemyKind::Goblin))
    {
        Some(e) => Err(format!(
            "roster {}: {:?} is not a yard kind (goblins, bomb_lobber and sidecar_ram only)",
            e.id, e.kind
        )),
        None => Ok(()),
    }
}

/// Load the room, compose its kit and build the fixture and rules.
pub fn launch(root: &Path) -> Result<YardRun, String> {
    let path = ENCOUNTER_PATH;
    let loaded = encounter::load(root, path).map_err(|errors| {
        format!(
            "{path}: {}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        )
    })?;
    if loaded.room_hash != ROOM_HASH || loaded.sidecar_hash != ENCOUNTER_HASH {
        return Err(format!(
            "the room or its sidecar differs from the pinned content (room {:#018x} vs {ROOM_HASH:#018x}, \
             sidecar {:#018x} vs {ENCOUNTER_HASH:#018x}): re-pin src/f01_yard.rs on purpose",
            loaded.room_hash, loaded.sidecar_hash,
        ));
    }
    if loaded.encounter.story_pin != PIN_POST_PILE_BOSS
        || !crate::story_unlock::StoryTable::active().has_room_pin(&loaded.encounter.story_pin)
    {
        return Err(format!(
            "{path}: the story pin must be the room pin {PIN_POST_PILE_BOSS:?}, is {:?}",
            loaded.encounter.story_pin
        ));
    }
    goblins_and_yard_only(&loaded.encounter.roster)?;
    let mut kit = crate::f01_boiler::compose_kit(root, &loaded.room)?;
    if kit.base_walk_line_y != loaded.room.floor_y {
        return Err(format!(
            "the kit's walking line {} is not the room's floor {}",
            kit.base_walk_line_y, loaded.room.floor_y
        ));
    }
    crate::trog_kit::lane_solids(&mut kit, &loaded, path)?;
    kit.blink_barriers = loaded.room.kit_blink_barriers();
    let start = loaded.room.spawn_carl;
    let checkpoint = loaded.encounter.checkpoint;
    let checkpoint_x = checkpoint.x + checkpoint.w / 2;
    let columns: Vec<i32> = if checkpoint_x > start {
        vec![start, checkpoint_x]
    } else {
        vec![start]
    };
    for x in &columns {
        if kit.walking_line_at(*x) != Some(kit.base_walk_line_y) {
            return Err(format!("column {x} is not on the walking line"));
        }
    }
    // The roster's goblins (an existing kind) are the fixture's goblins, chasing, in roster order;
    // `trigger_x` and `delay_ticks` are not read (a goblin far from the heroes is dormant by its sight range).
    let goblins: Vec<EnemySpawn> = loaded
        .encounter
        .roster
        .iter()
        .filter(|e| e.kind == RosterKind::Room(EnemyKind::Goblin))
        .map(|e| EnemySpawn {
            x: e.x,
            ai: EnemyAi::Chase,
        })
        .collect();
    // One small leak per launch (a process launches a room once): the combat state borrows its
    // rules for `'static`.
    let rules: &'static DemoRules = Box::leak(Box::new(DemoRules {
        checkpoints: Box::leak(columns.into_boxed_slice()),
    }));
    let fixture: &'static Fixture = Box::leak(Box::new(Fixture {
        name: SCENE_NAME,
        summary: "ENEMY-2: the yard (two goblins screening a Bomb Bard, then a Copper Chopper in a lane \
                  bounded by a scrap stack and a tank); greybox, no art review yet",
        seed: FIXTURE_SEED,
        carl_x: start,
        enemies: Box::leak(goblins.into_boxed_slice()),
        shore_dx: None,
        boss: None,
        llamas: &[],
        engineers: &[],
        charges: &[],
        script: WALK_RIGHT,
        ticks: SMOKE_TICKS,
        room: crate::combat_scene::FixtureRoom::Corridor,
    }));
    Ok(YardRun {
        kit,
        fixture,
        rules,
        loaded,
    })
}

/// The story setup of the yard: the room pin `f01_pin_post_pile_boss` under the program flags (Carl holds the
/// thrown charge), nothing without them.
pub fn story_setup(
    pin: &str,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
) -> Result<crate::story_unlock::StorySetup, String> {
    crate::f01_boiler::story_setup(pin, carl, donut)
}

/// The combat state of a launched room under a run's story flags and `--cf02-seed`: the CF02 rules, Donut with
/// the biscuit and a full pool, the room's story pin, the checkpoint rules, the env step with the grate, the
/// stack and the exit gate, and the slot enemies. The binary's scene, `enemy_eval` and the PLAYTRACE verifier
/// all call it through [`crate::f01_late::yard_start`]. The seed is applied **before** the slot, as in the
/// hazard room (a builder that resets the attempt after the slot would mark an enemy as retried).
pub fn combat_for(
    run: &YardRun,
    scene: &mut SceneSim,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<CombatState, String> {
    let slot_room = SlotRoom {
        floor_y: scene.world.hero_foot_y(),
        walls: (0.0, run.kit.width as f32),
    };
    let spawn =
        spawn_from_roster(&run.loaded.encounter, slot_room, false).map_err(|e| e.to_string())?;
    let setup = story_setup(&run.loaded.encounter.story_pin, carl, donut)?;
    let mut combat = CombatState::new(run.fixture, &run.kit, scene)?
        .with_donut(DonutSetup::unlocked(8))
        .try_with_story(setup)
        .map_err(|e| e.to_string())?
        .with_demo(run.rules)
        .with_cf02()
        .with_cf02_seed(cf02_seed)
        .with_env(env_runtime(run)?)
        .with_slot_enemies(spawn.slot)
        .map_err(|e| e.to_string())?;
    combat.sync_env(scene);
    Ok(combat)
}

/// [`combat_for`] under no story flag and no seed (the fixtures' state).
pub fn combat_of(run: &YardRun, scene: &mut SceneSim) -> Result<CombatState, String> {
    combat_for(
        run,
        scene,
        CarlProgFlags::default(),
        DonutProgFlags::default(),
        None,
    )
}

/// The console line of a launch.
pub fn entry_line(run: &YardRun) -> String {
    let e = &run.loaded.encounter;
    let room = &run.loaded.room;
    let kinds = |kind: YardKind| {
        e.roster
            .iter()
            .filter(|r| r.kind.yard() == Some(kind))
            .count()
    };
    let goblins = e
        .roster
        .iter()
        .filter(|r| r.kind == RosterKind::Room(EnemyKind::Goblin))
        .count();
    format!(
        "{MARKER}_ENTRY room={} encounter={} pin={} spawn_carl={} spawn_donut={} checkpoints={:?} \
         goal={:?} roster={} goblins={} bards={} choppers={} statics={} locks={} props={} listed=true \
         env=live room_hash={:#018x} sidecar_hash={:#018x}",
        e.room_id,
        e.id,
        e.story_pin,
        room.spawn_carl,
        room.spawn_donut,
        run.rules.checkpoints,
        e.goal,
        e.roster.len(),
        goblins,
        kinds(YardKind::Bard),
        kinds(YardKind::Chopper),
        e.statics.len(),
        e.locks.len(),
        e.props.len(),
        run.loaded.room_hash,
        run.loaded.sidecar_hash,
    )
}

/// The pins `playtrace::live::data_pins` stamps for this room (scoped to the room by
/// [`crate::f01_late::pin_applies`]), and the tuning pin.
pub fn data_pins() -> [(&'static str, u64); 3] {
    [
        (ROOM_PIN_KEY, ROOM_HASH),
        (ENCOUNTER_PIN_KEY, ENCOUNTER_HASH),
        (crate::bomb_lobber::PIN_KEY, crate::bomb_lobber::TUNING_HASH),
    ]
}

#[cfg(test)]
mod tests;
