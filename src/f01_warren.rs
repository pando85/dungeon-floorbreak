//! ENEMY-1: the `warren`, the first of the two Floor 1 enemy rooms
//! (`docs/01-design/floor-01-remaining-enemies.md` sections 9 and 10.1, ENEMY-Q7). It launches through
//! `--scene f01_late --f01-room warren` and is listed in the floor run between the refuge and the
//! Hoarder (slot S1): the Scatterer introduction the Hoarder comes "after". Three rats behind a grate (W1),
//! then a Brood Guardian, an egg clutch and two Scatterers in a pit between two 48 px banks (W2).
//!
//! Bevy-free. [`launch`] loads the room and its encounter sidecar through the one room parser
//! ([`crate::encounter::load`]), composes the kit the way the Boiler does
//! ([`crate::f01_boiler::compose_kit`]) with the DP-Q45 lane ceiling and the sidecar's plain `solid`
//! statics (the two banks) pushed in as lane steps ([`crate::trog_kit::lane_solids`]), and builds the
//! fixture and the checkpoint rules from the sidecar. [`combat_for`] then builds the combat state the
//! scene, the fixtures, `enemy_eval` and the PLAYTRACE verifier share:
//!
//! * the enemies spawn from the sidecar roster through ENEMY-SLOT
//!   ([`crate::scene_enemy::spawn_from_roster`]); the room has no goblin and **no thrown charge** (the
//!   Hoarder grants it, ENEMY-Q22: blast reactions are unit-tested and combat-lab only here);
//! * the exit opens when the roster is clear (`defeat_roster`: a living clutch spawn is roster too);
//! * the grate is the sidecar's `beat_cleared` lock (ENEMY-Q15);
//! * the story: the room is a story room with no pin row and no grant (ENEMY-Q10): it arms nothing and
//!   carries the refuge's ledger through unchanged ([`story_setup`], ENEMY-Q26); Donut holds the biscuit
//!   with a full pool.
//!
//! The room and its sidecar are pinned ([`ROOM_HASH`], [`ENCOUNTER_HASH`]): [`launch`] refuses an edited
//! file, a test pins each constant to its file, and an edit is a deliberate re-pin here.

use std::path::Path;

use crate::carl_prog::CarlProgFlags;
use crate::combat_scene::{CombatState, DemoRules, EnemySpawn, EnvRuntime, Fixture, Hold};
use crate::corridor::SceneSim;
use crate::donut_mana::DonutSetup;
use crate::donut_prog::DonutProgFlags;
use crate::encounter::{self, Loaded};
use crate::env_kit::EnvKit;
use crate::input::RawInput;
use crate::scene_enemy::{SlotRoom, spawn_from_roster};
use crate::story_unlock::SceneKind;
use crate::swarmer::SwarmKind;

/// The room's sidecar and room file.
pub const ENCOUNTER_PATH: &str = "assets/levels/floor01/f01_warren.encounter.json";
pub const ROOM_PATH: &str = "assets/levels/floor01/f01_warren.room.json";

/// FNV-1a 64 of the room file and of the sidecar (the Boiler's precedent: the files live under
/// `assets/levels`, so the hashes are constants).
pub const ROOM_HASH: u64 = 0xc09d_97a5_535d_15b7;
pub const ENCOUNTER_HASH: u64 = 0xb065_3af4_0e1a_7374;
/// The `data_pins()` keys, scoped to this room by [`crate::f01_late::pin_applies`].
pub const ROOM_PIN_KEY: &str = "f01_warren_room";
pub const ENCOUNTER_PIN_KEY: &str = "f01_warren_encounter";

/// The manifest id of the room (`--f01-room`).
pub const ROOM_ID: &str = "warren";
/// The scene (fixture) name: a recording's `reset.name`.
pub const SCENE_NAME: &str = "f01_warren";
/// The marker of the headless smoke and the entry line.
pub const MARKER: &str = "F01_WARREN";

/// A fixture seed is only recorded (no rule of the room reads it; the companion draws from
/// `--cf02-seed`).
const FIXTURE_SEED: u64 = 0x0F01_7207;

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

/// The sidecar's neutral story label: no pin row of the story table carries it (ENEMY-Q10).
pub const STORY_PIN: &str = "f01_pin_warren_entry";

/// A launched warren: everything a scene or a fixture needs.
#[derive(Debug, Clone)]
pub struct WarrenRun {
    pub kit: EnvKit,
    pub fixture: &'static Fixture,
    /// Respawn columns: the start column (the checkpoint lies behind it).
    pub rules: &'static DemoRules,
    pub loaded: Loaded,
}

/// The env runtime of a launched room: the grate lock and the derived exit gate of a `defeat_roster`
/// room, placed on the walking line (the room has no prop, hazard or sticker).
pub fn env_runtime(run: &WarrenRun) -> Result<EnvRuntime, String> {
    let enc = &run.loaded.encounter;
    Ok(EnvRuntime::new(enc)?.in_room(run.loaded.room.floor_y, &[], Some(enc.exit)))
}

/// A warren holds no other kind: any other roster kind is refused, never dropped (the Hoarder room's
/// and the troglodyte rooms' rule).
fn swarm_only(roster: &[encounter::RosterEntry]) -> Result<(), String> {
    match roster.iter().find(|e| e.kind.swarm().is_none()) {
        Some(e) => Err(format!(
            "roster {}: {:?} is not a warren kind (rat, swarmer, swarm_guard, swarm_clutch only)",
            e.id, e.kind
        )),
        None => Ok(()),
    }
}

/// Load the room, compose its kit and build the fixture and rules.
pub fn launch(root: &Path) -> Result<WarrenRun, String> {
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
             sidecar {:#018x} vs {ENCOUNTER_HASH:#018x}): re-pin src/f01_warren.rs on purpose",
            loaded.room_hash, loaded.sidecar_hash,
        ));
    }
    if loaded.encounter.story_pin != STORY_PIN
        || crate::story_unlock::StoryTable::active().has_pin(&loaded.encounter.story_pin)
    {
        return Err(format!(
            "{path}: the story pin {:?} must be the neutral label {STORY_PIN:?}, which no table row carries",
            loaded.encounter.story_pin
        ));
    }
    swarm_only(&loaded.encounter.roster)?;
    // ZONE4-WIRE: the room's backdrop type comes from `room_layout_v1.json` (the Undercroft, BD-VAULT);
    // presentation only, the collision tiles are re-skinned, never moved.
    let mut kit = crate::room_backdrop::compose_room_kit(root, ROOM_ID, &loaded.room)?;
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
    // One small leak per launch (a process launches a room once): the combat state borrows its
    // rules for `'static`.
    let rules: &'static DemoRules = Box::leak(Box::new(DemoRules {
        checkpoints: Box::leak(columns.into_boxed_slice()),
    }));
    let no_goblins: Vec<EnemySpawn> = Vec::new();
    let fixture: &'static Fixture = Box::leak(Box::new(Fixture {
        name: SCENE_NAME,
        summary: "ENEMY-1: the warren (three rats behind a grate, then a Brood Guardian, an egg \
                  clutch and Scatterers in a pit); greybox, no art review yet",
        seed: FIXTURE_SEED,
        carl_x: start,
        enemies: Box::leak(no_goblins.into_boxed_slice()),
        shore_dx: None,
        boss: None,
        llamas: &[],
        engineers: &[],
        charges: &[],
        script: WALK_RIGHT,
        ticks: SMOKE_TICKS,
        room: crate::combat_scene::FixtureRoom::Corridor,
    }));
    Ok(WarrenRun {
        kit,
        fixture,
        rules,
        loaded,
    })
}

/// The story setup of the warren (ENEMY-Q10, ENEMY-Q26): no pin row, no trigger and no grant, so it holds
/// and arms nothing of its own. Under the Donut program flag it holds what the refuge granted
/// (`jump_reach_boost`, Light on Your Feet), because a room whose story setup is inert has no story runtime
/// and a runtime-less room accepts only an empty carried ledger: with the one hold the room has a ledger to
/// carry the refuge's receipt through, and its exit hands it on unchanged. With no story flag the setup is
/// inert (the fixtures' legacy state).
pub fn story_setup(carl: CarlProgFlags, donut: DonutProgFlags) -> crate::story_unlock::StorySetup {
    let setup = crate::donut_prog::story_setup(carl, donut, SceneKind::Corral);
    if donut.prog {
        setup.with_hold(REFUGE_GRANT)
    } else {
        setup
    }
}

/// What the refuge granted before the warren (the room's only hold, see [`story_setup`]).
pub const REFUGE_GRANT: &str = "jump_reach_boost";

/// The combat state of a launched room under a run's story flags and `--cf02-seed`: the CF02 rules,
/// Donut with the biscuit and a full pool, the room's (empty) story setup, the checkpoint rules, the env
/// step with the grate and the exit gate, and the slot enemies. The binary's scene, `enemy_eval` and the
/// PLAYTRACE verifier all call it through [`crate::f01_late::warren_start`].
pub fn combat_for(
    run: &WarrenRun,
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
    let mut combat = CombatState::new(run.fixture, &run.kit, scene)?
        .with_donut(DonutSetup::unlocked(8))
        .try_with_story(story_setup(carl, donut))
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
pub fn combat_of(run: &WarrenRun, scene: &mut SceneSim) -> Result<CombatState, String> {
    combat_for(
        run,
        scene,
        CarlProgFlags::default(),
        DonutProgFlags::default(),
        None,
    )
}

/// The console line of a launch.
pub fn entry_line(run: &WarrenRun) -> String {
    let e = &run.loaded.encounter;
    let room = &run.loaded.room;
    let kinds = |kind: SwarmKind| {
        e.roster
            .iter()
            .filter(|r| r.kind.swarm() == Some(kind))
            .count()
    };
    format!(
        "{MARKER}_ENTRY room={} encounter={} pin={} spawn_carl={} spawn_donut={} checkpoints={:?} \
         goal={:?} roster={} rats={} swarmers={} guards={} clutches={} statics={} locks={} listed=true \
         env=live room_hash={:#018x} sidecar_hash={:#018x}",
        e.room_id,
        e.id,
        e.story_pin,
        room.spawn_carl,
        room.spawn_donut,
        run.rules.checkpoints,
        e.goal,
        e.roster.len(),
        kinds(SwarmKind::Rat),
        kinds(SwarmKind::Swarmer),
        kinds(SwarmKind::Guard),
        kinds(SwarmKind::Clutch),
        e.statics.len(),
        e.locks.len(),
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
        (crate::swarmer::PIN_KEY, crate::swarmer::TUNING_HASH),
    ]
}

#[cfg(test)]
mod tests;
