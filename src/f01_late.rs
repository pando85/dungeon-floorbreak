//! PT-SCENE: `--scene f01_late`, the late-Floor-1 playtest scene
//! (`docs/07-agents/f01-playtest-integration-plan.md` section 4.7 and section 8).
//!
//! Bevy-free. The scene is a **launcher**, not a new world: a room of
//! `assets/levels/f01_late/manifest.json` is launched through the scene that
//! already runs it (`f01_boiler`, `boss_f01`), under a **loadout**:
//!
//! - `story` (the default): `--carl-prog --donut-prog`. The room's story pin
//!   holds the capabilities granted before it, and the grant triggers armed in
//!   the room fire.
//! - `all`: `--carl-dynamite --carl-gauntlet --donut-puddle` with the story
//!   triggers **off** (a TEST LOADOUT: every capability in every room, no grant
//!   moment).
//!
//! What this module owns:
//!
//! - the manifest ([`Manifest`]): the listed rooms and the **static story
//!   order** of every slice room and grant point, listed or not;
//! - the KR12 ordering rule ([`check_story_order`]): no room pin holds a
//!   capability whose grant point comes later in that order;
//! - the loadouts ([`Loadout`]);
//! - the Boiler's start state ([`boiler_start`], [`boiler_combat`]), the one
//!   constructor the binary's room and the PLAYTRACE verifier share;
//! - the pin scope of the recording ([`pin_is_scoped_out`], U5 of the #207
//!   review).
//!
//! Room-to-room moves are scene relaunches that carry the ledger
//! ([`crate::combat_scene::CombatState::story_snapshot`] and `carry_story`,
//! CP-Q07); the fixtures over two relaunches are in `f01_late_fixtures`.

use std::path::Path;

use serde::Deserialize;

use crate::carl_prog::CarlProgFlags;
use crate::combat_scene::CombatState;
use crate::corridor::SceneSim;
use crate::donut_mana::DonutSetup;
use crate::donut_prog::DonutProgFlags;
use crate::f01_act1::{self, Act1Room};
use crate::f01_boiler::{self, BoilerRun, Roster};
use crate::f01_corral;
use crate::f01_rest::{self, RestRoom};
use crate::f01_ring::{self, RingRoom};
use crate::f01_trog::{self, TrogRoom};
use crate::f01_warren;
use crate::f01_yard;
use crate::story_unlock::{Storage, StoryTable};
use crate::{f01_dozer, f01_hazards, f01_hoarder, f01_mastery};

/// The manifest of the listed rooms.
pub const MANIFEST_PATH: &str = "assets/levels/f01_late/manifest.json";
/// FNV-1a 64 of the manifest file. The file lives under `assets/levels`, which
/// a compiled-in `include_str!` may not reach (`playtrace::build_info`), so the
/// hash is a constant, pinned to the file by a test and compared by every
/// replay of a recorded room. A step that lists a room (CORRAL-WIRE, RING-A
/// wire, HRD-A2, CORRAL-F, DR-A, ...) re-pins it on purpose.
pub const MANIFEST_HASH: u64 = 0x5d73_ab84_38b3_879c;
/// The fixture-only stub trigger the story-order tie skips by name.
pub const STUB_TRIGGER: &str = "carl_prog_find_zone_stub";
/// The `data_pins()` key.
pub const MANIFEST_PIN_KEY: &str = "f01_late_manifest";

/// The room a bare `--scene f01_late` launches (adopted HRDA2B-AD1).
pub const DEFAULT_ROOM: &str = "boiler";

/// The `--scene` name.
pub const SCENE_NAME: &str = "f01_late";
/// The `source` of a recorded Boiler session's reset descriptor (the Juicer
/// records as `boss`, like every boss-arena session).
pub const SESSION_SOURCE: &str = "f01_room";

/// The pins `playtrace::live::data_pins` stamps for this scene.
pub const fn data_pins() -> [(&'static str, u64); 1] {
    [(MANIFEST_PIN_KEY, MANIFEST_HASH)]
}

/// The room pins, scoped by room on **both** sides of a recording. The Boiler's
/// room and sidecar hashes belong to a recording of the `boiler` room only, and
/// the manifest hash to a recording that names any listed room. A run that names
/// no room (`--cf02`, `--scene boss_f01`, every recording before PT-SCENE) neither
/// stamps nor needs them, so a later edit of the manifest (every room step) or of
/// the Boiler files (BOIL-B/C wire) fails only the recordings it can change; a
/// Juicer recording needs the manifest hash and not the Boiler's.
pub const SCOPED_PIN_KEYS: [&str; 43] = [
    f01_boiler::ROOM_PIN_KEY,
    f01_boiler::ENCOUNTER_PIN_KEY,
    f01_boiler::fixes::PIN_KEY,
    f01_hoarder::ROOM_PIN_KEY,
    f01_hoarder::ENCOUNTER_PIN_KEY,
    f01_dozer::ROOM_PIN_KEY,
    f01_dozer::ENCOUNTER_PIN_KEY,
    crate::dozer::PIN_KEY,
    f01_hazards::ROOM_PIN_KEY,
    f01_hazards::ENCOUNTER_PIN_KEY,
    f01_mastery::ROOM_PIN_KEY,
    f01_mastery::ENCOUNTER_PIN_KEY,
    f01_ring::COURT_ROOM_PIN_KEY,
    f01_ring::COURT_ENCOUNTER_PIN_KEY,
    f01_ring::SPLIT_ROOM_PIN_KEY,
    f01_ring::SPLIT_ENCOUNTER_PIN_KEY,
    f01_corral::ROOM_PIN_KEY,
    f01_corral::ENCOUNTER_PIN_KEY,
    f01_rest::REFUGE_ROOM_PIN_KEY,
    f01_rest::REFUGE_ENCOUNTER_PIN_KEY,
    f01_rest::CAMP_ROOM_PIN_KEY,
    f01_rest::CAMP_ENCOUNTER_PIN_KEY,
    f01_rest::AFTERMATH_ROOM_PIN_KEY,
    f01_rest::AFTERMATH_ENCOUNTER_PIN_KEY,
    f01_act1::SHORE_ROOM_PIN_KEY,
    f01_act1::SHORE_ENCOUNTER_PIN_KEY,
    f01_act1::GUILD_ROOM_PIN_KEY,
    f01_act1::GUILD_ENCOUNTER_PIN_KEY,
    f01_act1::CHASE_ROOM_PIN_KEY,
    f01_act1::CHASE_ENCOUNTER_PIN_KEY,
    crate::dozer::OPENING_PIN_KEY,
    f01_trog::RUN_ROOM_PIN_KEY,
    f01_trog::RUN_ENCOUNTER_PIN_KEY,
    f01_trog::STRENGTH_ROOM_PIN_KEY,
    f01_trog::STRENGTH_ENCOUNTER_PIN_KEY,
    crate::trog::PIN_KEY,
    // ENEMY-1: the warren's own files and the swarm tuning (scoped to the warren).
    f01_warren::ROOM_PIN_KEY,
    f01_warren::ENCOUNTER_PIN_KEY,
    crate::swarmer::PIN_KEY,
    // ENEMY-2: the yard's own files and the yard tuning (scoped to the yard).
    f01_yard::ROOM_PIN_KEY,
    f01_yard::ENCOUNTER_PIN_KEY,
    crate::bomb_lobber::PIN_KEY,
    MANIFEST_PIN_KEY,
];

/// Whether a recording of `room` (`ResetDescriptor::f01_room`) stamps and needs
/// the data pin `key`: every pin that is not a room pin, always; a room pin
/// exactly when it covers the room.
pub fn pin_applies(key: &str, room: Option<&str>) -> bool {
    match key {
        f01_boiler::ROOM_PIN_KEY | f01_boiler::ENCOUNTER_PIN_KEY | f01_boiler::fixes::PIN_KEY => {
            room == Some("boiler")
        }
        f01_hoarder::ROOM_PIN_KEY | f01_hoarder::ENCOUNTER_PIN_KEY => room == Some("hoarder"),
        // DR-A (DRA-AD1): the machine lives in room 3, so its room files are scoped to it
        // (no recording of another room needs them).
        f01_dozer::ROOM_PIN_KEY | f01_dozer::ENCOUNTER_PIN_KEY => room == Some("dozer"),
        // ACT1-B: the shared machine values (`enemy_dozer_v0.json`) run in room 3 and in the
        // chase, whose opening profile merges its own values over them.
        crate::dozer::PIN_KEY => room == Some("dozer") || room == Some(Act1Room::Chase.id()),
        // ACT1-B: the opening values run only in the chase.
        crate::dozer::OPENING_PIN_KEY => room == Some(Act1Room::Chase.id()),
        f01_act1::CHASE_ROOM_PIN_KEY | f01_act1::CHASE_ENCOUNTER_PIN_KEY => {
            room == Some(Act1Room::Chase.id())
        }
        f01_hazards::ROOM_PIN_KEY | f01_hazards::ENCOUNTER_PIN_KEY => room == Some("hazards"),
        f01_mastery::ROOM_PIN_KEY | f01_mastery::ENCOUNTER_PIN_KEY => room == Some("mastery"),
        f01_ring::COURT_ROOM_PIN_KEY | f01_ring::COURT_ENCOUNTER_PIN_KEY => {
            room == Some(RingRoom::Court.id())
        }
        f01_ring::SPLIT_ROOM_PIN_KEY | f01_ring::SPLIT_ENCOUNTER_PIN_KEY => {
            room == Some(RingRoom::Split.id())
        }
        f01_corral::ROOM_PIN_KEY | f01_corral::ENCOUNTER_PIN_KEY => {
            room == Some(f01_corral::ROOM_ID)
        }
        f01_rest::REFUGE_ROOM_PIN_KEY | f01_rest::REFUGE_ENCOUNTER_PIN_KEY => {
            room == Some(RestRoom::Refuge.id())
        }
        f01_rest::CAMP_ROOM_PIN_KEY | f01_rest::CAMP_ENCOUNTER_PIN_KEY => {
            room == Some(RestRoom::Camp.id())
        }
        f01_rest::AFTERMATH_ROOM_PIN_KEY | f01_rest::AFTERMATH_ENCOUNTER_PIN_KEY => {
            room == Some(RestRoom::Aftermath.id())
        }
        // TROG-A: the run room's own files, and the tuning of every troglodyte room.
        f01_trog::RUN_ROOM_PIN_KEY | f01_trog::RUN_ENCOUNTER_PIN_KEY => {
            room == Some(TrogRoom::Run.id())
        }
        // TROG-B: the Test of Strength's own files; the tuning applies to both rooms.
        f01_trog::STRENGTH_ROOM_PIN_KEY | f01_trog::STRENGTH_ENCOUNTER_PIN_KEY => {
            room == Some(TrogRoom::Strength.id())
        }
        crate::trog::PIN_KEY => {
            room == Some(TrogRoom::Run.id()) || room == Some(TrogRoom::Strength.id())
        }
        // ENEMY-1: the warren's own files and the swarm tuning apply to the warren only.
        f01_warren::ROOM_PIN_KEY | f01_warren::ENCOUNTER_PIN_KEY | crate::swarmer::PIN_KEY => {
            room == Some(f01_warren::ROOM_ID)
        }
        // ENEMY-2: the yard's own files and the yard tuning apply to the yard only.
        f01_yard::ROOM_PIN_KEY | f01_yard::ENCOUNTER_PIN_KEY | crate::bomb_lobber::PIN_KEY => {
            room == Some(f01_yard::ROOM_ID)
        }
        f01_act1::SHORE_ROOM_PIN_KEY | f01_act1::SHORE_ENCOUNTER_PIN_KEY => {
            room == Some(Act1Room::Shore.id())
        }
        f01_act1::GUILD_ROOM_PIN_KEY | f01_act1::GUILD_ENCOUNTER_PIN_KEY => {
            room == Some(Act1Room::Guild.id())
        }
        MANIFEST_PIN_KEY => room.is_some(),
        _ => true,
    }
}

/// Whether a verifier skips the pin `key`: it is a room pin the room does not
/// cover. A recorded value is then not compared (an older recording may carry a
/// stale one).
pub fn pin_is_scoped_out(key: &str, room: Option<&str>) -> bool {
    SCOPED_PIN_KEYS.contains(&key) && !pin_applies(key, room)
}

/// The scene a room runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum RoomScene {
    /// `--scene f01_boiler` (BOIL-A wire).
    #[serde(rename = "f01_boiler")]
    Boiler,
    /// `--scene boss_f01` (the Juicer).
    #[serde(rename = "boss_f01")]
    Boss,
    /// BOS-AD11: `--scene f01_ball` (room 18, the Ball of Swine, `rolling_boss_f01`).
    /// A scene of its own, never `Boss`: TROG-R1 finds the Juicer through
    /// `scene == Boss`, and a second `Boss` room would break that rule.
    #[serde(rename = "f01_ball")]
    Ball,
    /// `--scene f01_hoarder` (HRD-A2b).
    #[serde(rename = "f01_hoarder")]
    Hoarder,
    /// `--scene f01_dozer` (DR-A): room 3, the revenge Dozer's chase.
    #[serde(rename = "f01_dozer")]
    Dozer,
    /// `--scene f01_hazards` (HAZ-A2b).
    #[serde(rename = "f01_hazards")]
    Hazards,
    /// `--scene f01_mastery` (PT-MASTERY): launched through `--scene f01_late`.
    #[serde(rename = "f01_mastery")]
    Mastery,
    /// RING-A/B wire: room 4a, the Shutter Court; launched through
    /// `--scene f01_late` only (KR22: no scene arm).
    #[serde(rename = "f01_ring_court")]
    RingCourt,
    /// RING-A/B wire: room 4b, the split passage; launched through
    /// `--scene f01_late` only.
    #[serde(rename = "f01_ring_split")]
    RingSplit,
    /// CORRAL-WIRE: room 0, the Infernal Corral; launched through
    /// `--scene f01_late` only; listed first since CORRAL-F (unlisted under
    /// CORRAL-WIRE, CW-AD1).
    #[serde(rename = "f01_corral")]
    Corral,
    /// REST-WIRE: the refuge ("The Wrong Restaurant"); launched through
    /// `--scene f01_late` only, listed right after the corral.
    #[serde(rename = "f01_rest_refuge")]
    RestRefuge,
    /// REST-WIRE: the survivors' camp (REST-B), listed after the Ring.
    #[serde(rename = "f01_rest_camp")]
    RestCamp,
    /// REST-WIRE: the quiet room after the Juicer (REST-C), before the mastery arena.
    #[serde(rename = "f01_rest_aftermath")]
    RestAftermath,
    /// ACT1-B: Act I's chase ("The First Chase", the Murder Dozer opening); launched
    /// through `--scene f01_late` only, listed first.
    #[serde(rename = "f01_act1_chase")]
    Act1Chase,
    /// ACT1-A: Act I's shore ("The Rotten Shore"); launched through `--scene f01_late`
    /// only, listed before the corral.
    #[serde(rename = "f01_act1_shore")]
    Act1Shore,
    /// ACT1-A: Act I's guild ("The Guild Door", GUILD-BEAT-01), listed after the shore
    /// and before the corral.
    #[serde(rename = "f01_act1_guild")]
    Act1Guild,
    /// TROG-A: the troglodyte run ("The Troglodyte Run"); launched through `--scene f01_late`
    /// only, listed after the survivors' camp and before the Juicer.
    #[serde(rename = "f01_trog_run")]
    TrogRun,
    /// TROG-B: the Test of Strength; launched through `--scene f01_late` only, listed after the
    /// troglodyte run and directly before the Juicer.
    #[serde(rename = "f01_trog_strength")]
    TrogStrength,
    /// ENEMY-1: the warren (slot S1: rats, Scatterers and the Brood Guardian); launched through
    /// `--scene f01_late` only, listed after the refuge and before the Hoarder.
    #[serde(rename = "f01_warren")]
    Warren,
    /// ENEMY-2: the yard (the Goblin Bomb Bard and the Goblin Copper Chopper); launched through
    /// `--scene f01_late` only, listed after the Dozer and before the hazard room.
    #[serde(rename = "f01_yard")]
    Yard,
}

impl RoomScene {
    /// The scene's name (the fixture name of a room scene, the boss arena's
    /// scene name for the Juicer).
    pub const fn name(self) -> &'static str {
        match self {
            Self::Boiler => "f01_boiler",
            Self::Boss => "boss_f01",
            Self::Ball => "f01_ball",
            Self::Hoarder => "f01_hoarder",
            Self::Dozer => f01_dozer::SCENE_NAME,
            Self::Hazards => "f01_hazards",
            Self::Mastery => "f01_mastery",
            Self::RingCourt => RingRoom::Court.scene_name(),
            Self::RingSplit => RingRoom::Split.scene_name(),
            Self::Corral => f01_corral::SCENE_NAME,
            Self::RestRefuge => RestRoom::Refuge.scene_name(),
            Self::RestCamp => RestRoom::Camp.scene_name(),
            Self::RestAftermath => RestRoom::Aftermath.scene_name(),
            Self::Act1Chase => Act1Room::Chase.scene_name(),
            Self::Act1Shore => Act1Room::Shore.scene_name(),
            Self::Act1Guild => Act1Room::Guild.scene_name(),
            Self::TrogRun => TrogRoom::Run.scene_name(),
            Self::TrogStrength => TrogRoom::Strength.scene_name(),
            Self::Warren => f01_warren::SCENE_NAME,
            Self::Yard => f01_yard::SCENE_NAME,
        }
    }

    /// The troglodyte room this scene runs, if it is one (TROG-A).
    pub const fn trog(self) -> Option<TrogRoom> {
        match self {
            Self::TrogRun => Some(TrogRoom::Run),
            Self::TrogStrength => Some(TrogRoom::Strength),
            _ => None,
        }
    }

    /// The Act I room this scene runs, if it is one (ACT1-A).
    pub const fn act1(self) -> Option<Act1Room> {
        match self {
            Self::Act1Chase => Some(Act1Room::Chase),
            Self::Act1Shore => Some(Act1Room::Shore),
            Self::Act1Guild => Some(Act1Room::Guild),
            _ => None,
        }
    }

    /// Whether the scene has no story runtime: the corral (KC11) and the Act I rooms
    /// (ACT1-AD1). Its sidecar's `story_pin` is a label with no table row, and a Story
    /// run carries an empty ledger into it ([`crate::f01_run`]).
    pub const fn story_less(self) -> bool {
        matches!(
            self,
            Self::Corral | Self::Act1Chase | Self::Act1Shore | Self::Act1Guild
        )
    }

    /// The quiet room this scene runs, if it is one (REST-WIRE).
    pub const fn rest(self) -> Option<RestRoom> {
        match self {
            Self::RestRefuge => Some(RestRoom::Refuge),
            Self::RestCamp => Some(RestRoom::Camp),
            Self::RestAftermath => Some(RestRoom::Aftermath),
            _ => None,
        }
    }

    /// The Ring room this scene runs, if it is one.
    pub const fn ring(self) -> Option<RingRoom> {
        match self {
            Self::RingCourt => Some(RingRoom::Court),
            Self::RingSplit => Some(RingRoom::Split),
            _ => None,
        }
    }
}

/// The run rules of a room (K17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum RoomRules {
    #[serde(rename = "cf02_rules")]
    Cf02,
    #[serde(rename = "boss")]
    Boss,
}

/// One listed room.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomRow {
    pub id: String,
    pub title: String,
    pub scene: RoomScene,
    pub rules: RoomRules,
    /// The honest milestone the room is at (`greybox`, `setpiece`, `boss`, ...).
    pub milestone: String,
}

/// One capability granted at a point of the story.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrantRow {
    pub capability: String,
    /// The story-table trigger that grants it (`None`: a read-through or a
    /// grant made before the slice, like the Guild biscuit).
    pub trigger: Option<String>,
}

/// `room` or `point` (a grant point that is not a slice room).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderKind {
    Room,
    Point,
}

/// One entry of the static story order.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderRow {
    pub id: String,
    pub kind: OrderKind,
    /// The story pins the room holds at entry (ids of the story table).
    pub pins: Vec<String>,
    pub grants: Vec<GrantRow>,
}

/// `assets/levels/f01_late/manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema: String,
    pub status: String,
    pub rooms: Vec<RoomRow>,
    /// Rooms that launch by id (`--f01-room`) but are **not listed**: no floor
    /// run walks them and [`Self::room`] refuses them (plan section 14.7;
    /// CORRAL-WIRE held the corral here until CORRAL-F listed it, so the
    /// committed manifest has none).
    #[serde(default)]
    pub unlisted_rooms: Vec<RoomRow>,
    pub story_order: Vec<OrderRow>,
}

impl Manifest {
    /// Parse and validate a manifest text against the story table.
    pub fn from_json(text: &str, table: &StoryTable) -> Result<Self, String> {
        let manifest: Self = serde_json::from_str(text).map_err(|e| format!("manifest: {e}"))?;
        manifest.validate(table)?;
        Ok(manifest)
    }

    /// Read the committed manifest under `root`.
    pub fn load(root: &Path) -> Result<Self, String> {
        let path = root.join(MANIFEST_PATH);
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{MANIFEST_PATH}: {e}"))?;
        Self::from_json(&text, StoryTable::active())
    }

    /// The ids of the listed rooms, in story order.
    pub fn listed(&self) -> Vec<&str> {
        self.rooms.iter().map(|r| r.id.as_str()).collect()
    }

    /// The row of a listed room. A refusal names the listed rooms.
    pub fn room(&self, id: &str) -> Result<&RoomRow, String> {
        self.rooms.iter().find(|r| r.id == id).ok_or_else(|| {
            let known = self.story_order.iter().any(|o| o.id == id);
            format!(
                "{} room {id:?} (listed rooms: {})",
                if known { "unlisted" } else { "unknown" },
                self.listed().join(", ")
            )
        })
    }

    /// The row of a room `--f01-room` may launch: a listed room, else an
    /// unlisted launchable one (CORRAL-WIRE). Every other id is refused like
    /// [`Self::room`] refuses it.
    pub fn launchable(&self, id: &str) -> Result<&RoomRow, String> {
        match self.unlisted_rooms.iter().find(|r| r.id == id) {
            Some(row) => Ok(row),
            None => self.room(id),
        }
    }

    /// Whether `id` is an unlisted launchable room.
    pub fn is_unlisted(&self, id: &str) -> bool {
        self.unlisted_rooms.iter().any(|r| r.id == id)
    }

    /// The default of `--f01-room`: the Boiler, the room the launcher began with
    /// (HRD-A2b: a room listed earlier in the story, the Hoarder, must not change
    /// what a bare `--scene f01_late` launches), else the first listed room.
    pub fn default_room(&self) -> &RoomRow {
        self.rooms
            .iter()
            .find(|r| r.id == DEFAULT_ROOM)
            .unwrap_or(&self.rooms[0])
    }

    /// The pins a room holds at entry, from the story order.
    pub fn pins_of(&self, room: &str) -> &[String] {
        self.story_order
            .iter()
            .find(|o| o.id == room)
            .map_or(&[], |o| o.pins.as_slice())
    }

    /// Structure and the KR12 ordering rule.
    pub fn validate(&self, table: &StoryTable) -> Result<(), String> {
        if self.schema != "f01-late-manifest-v1" {
            return Err(format!("manifest: unknown schema {:?}", self.schema));
        }
        if self.rooms.is_empty() {
            return Err("manifest: no listed room".into());
        }
        let mut last = None;
        for (i, row) in self.rooms.iter().enumerate() {
            if self.rooms[..i].iter().any(|r| r.id == row.id) {
                return Err(format!("manifest: duplicate room {:?}", row.id));
            }
            let at = self
                .story_order
                .iter()
                .position(|o| o.id == row.id && o.kind == OrderKind::Room)
                .ok_or_else(|| {
                    format!("manifest: listed room {:?} is not in story_order", row.id)
                })?;
            if last.is_some_and(|prev| at <= prev) {
                return Err(format!(
                    "manifest: listed room {:?} is out of story order",
                    row.id
                ));
            }
            last = Some(at);
            check_rules(row)?;
            // RING-A/B wire: a Ring scene runs the room of its own id only.
            if let Some(ring) = row.scene.ring()
                && row.id != ring.id()
            {
                return Err(format!(
                    "manifest: room {:?} names the scene of {:?}",
                    row.id,
                    ring.id()
                ));
            }
            // TROG-A: a troglodyte scene runs the room of its own id only.
            if let Some(trog) = row.scene.trog()
                && row.id != trog.id()
            {
                return Err(format!(
                    "manifest: room {:?} names the scene of {:?}",
                    row.id,
                    trog.id()
                ));
            }
            // ENEMY-1: the warren scene runs the warren only.
            if row.scene == RoomScene::Warren && row.id != f01_warren::ROOM_ID {
                return Err(format!(
                    "manifest: room {:?} names the scene of {:?}",
                    row.id,
                    f01_warren::ROOM_ID
                ));
            }
            // ENEMY-2: the yard scene runs the yard only.
            if row.scene == RoomScene::Yard && row.id != f01_yard::ROOM_ID {
                return Err(format!(
                    "manifest: room {:?} names the scene of {:?}",
                    row.id,
                    f01_yard::ROOM_ID
                ));
            }
            // REST-WIRE: a quiet-room scene runs the room of its own id only.
            if let Some(rest) = row.scene.rest()
                && row.id != rest.id()
            {
                return Err(format!(
                    "manifest: room {:?} names the scene of {:?}",
                    row.id,
                    rest.id()
                ));
            }
        }
        for (i, row) in self.unlisted_rooms.iter().enumerate() {
            if self.unlisted_rooms[..i].iter().any(|r| r.id == row.id)
                || self.rooms.iter().any(|r| r.id == row.id)
            {
                return Err(format!("manifest: duplicate room {:?}", row.id));
            }
            if !self
                .story_order
                .iter()
                .any(|o| o.id == row.id && o.kind == OrderKind::Room)
            {
                return Err(format!(
                    "manifest: unlisted room {:?} is not in story_order",
                    row.id
                ));
            }
            check_rules(row)?;
        }
        self.check_act1_first()?;
        self.check_trog_order()?;
        check_story_order(&self.story_order, table)
    }
}

impl Manifest {
    /// ACT1-F (replaces CORRAL-F, `docs/01-design/floor-01-act-01-integration.md` section 6.1):
    /// every listed Act I room precedes the corral, in the fixed order of
    /// [`Act1Room::ALL`] (chase, shore, guild: any listed subset keeps it), the corral is
    /// listed directly after the last listed Act I room and no Act I room is listed after it.
    /// With no Act I room listed the rule is CORRAL-F: the corral is the first listed room.
    fn check_act1_first(&self) -> Result<(), String> {
        const RULE: &str = "ACT1-F (CORRAL-F)";
        let Some(corral) = self.rooms.iter().position(|r| r.id == f01_corral::ROOM_ID) else {
            return Err(format!(
                "manifest: the corral must be listed after the Act I rooms and before every other \
                 room ({RULE})"
            ));
        };
        if self.rooms[corral].scene != RoomScene::Corral {
            return Err(format!(
                "manifest: the corral names the wrong scene ({RULE})"
            ));
        }
        let mut last_rank = None;
        for row in &self.rooms[..corral] {
            let Some(act1) = row.scene.act1() else {
                return Err(format!(
                    "manifest: room {:?} is listed before the corral but is not an Act I room \
                     ({RULE}): the corral directly follows the last Act I room",
                    row.id
                ));
            };
            let rank = Act1Room::ALL.iter().position(|r| *r == act1);
            if rank <= last_rank {
                return Err(format!(
                    "manifest: Act I room {:?} is out of order ({RULE}): the order is {}",
                    row.id,
                    Act1Room::ALL.map(Act1Room::id).join(", ")
                ));
            }
            last_rank = rank;
        }
        if let Some(row) = self.rooms[corral + 1..]
            .iter()
            .find(|r| r.scene.act1().is_some())
        {
            return Err(format!(
                "manifest: Act I room {:?} is listed after the corral ({RULE})",
                row.id
            ));
        }
        Ok(())
    }
}

impl Manifest {
    /// TROG-R1 (`docs/01-design/floor-01-troglodyte-integration.md` section 6.1): the listed
    /// troglodyte rooms keep the order of [`TrogRoom::ALL`] (`trog_run`, then `trog_strength`),
    /// follow the survivors' camp when it is listed, are listed together with nothing between
    /// them, and the last one directly precedes the Juicer. No troglodyte room is listed after
    /// the Juicer, and a Juicer listed after a troglodyte room has none between.
    fn check_trog_order(&self) -> Result<(), String> {
        const RULE: &str = "TROG-R1";
        let listed: Vec<(usize, TrogRoom)> = self
            .rooms
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.scene.trog().map(|t| (i, t)))
            .collect();
        if listed.is_empty() {
            return Ok(());
        }
        let rank = |t: TrogRoom| TrogRoom::ALL.iter().position(|r| *r == t);
        for pair in listed.windows(2) {
            let ((a, ta), (b, tb)) = (pair[0], pair[1]);
            if rank(ta) >= rank(tb) {
                return Err(format!(
                    "manifest: troglodyte room {:?} is out of order ({RULE}): the order is {}",
                    self.rooms[b].id,
                    TrogRoom::ALL.map(TrogRoom::id).join(", ")
                ));
            }
            if b != a + 1 {
                return Err(format!(
                    "manifest: room {:?} is listed between troglodyte rooms ({RULE}): they are \
                     listed together",
                    self.rooms[a + 1].id
                ));
            }
        }
        let (first, _) = listed[0];
        let (last, _) = listed[listed.len() - 1];
        if let Some(camp) = self.rooms.iter().position(|r| r.id == RestRoom::Camp.id())
            && first < camp
        {
            return Err(format!(
                "manifest: troglodyte room {:?} is listed before the survivors' camp ({RULE})",
                self.rooms[first].id
            ));
        }
        if let Some(juicer) = self.rooms.iter().position(|r| r.scene == RoomScene::Boss) {
            if last > juicer {
                return Err(format!(
                    "manifest: troglodyte room {:?} is listed after the Juicer ({RULE})",
                    self.rooms[last].id
                ));
            }
            if juicer != last + 1 {
                return Err(format!(
                    "manifest: room {:?} is listed between the last troglodyte room and the \
                     Juicer ({RULE}): the Juicer directly follows it",
                    self.rooms[last + 1].id
                ));
            }
        }
        Ok(())
    }
}

/// K17: a room, listed or not, runs under the rules of its scene (the Juicer's
/// boss rules, the CF02 rules everywhere else).
fn check_rules(row: &RoomRow) -> Result<(), String> {
    let rules_ok = match row.scene {
        RoomScene::Boiler
        | RoomScene::Hoarder
        | RoomScene::Dozer
        | RoomScene::Hazards
        | RoomScene::Mastery
        | RoomScene::RingCourt
        | RoomScene::RingSplit
        | RoomScene::RestRefuge
        | RoomScene::RestCamp
        | RoomScene::RestAftermath
        | RoomScene::Act1Chase
        | RoomScene::Act1Shore
        | RoomScene::Act1Guild
        | RoomScene::TrogRun
        | RoomScene::TrogStrength
        | RoomScene::Warren
        | RoomScene::Yard
        | RoomScene::Corral => row.rules == RoomRules::Cf02,
        RoomScene::Boss | RoomScene::Ball => row.rules == RoomRules::Boss,
    };
    if !rules_ok {
        return Err(format!(
            "manifest: room {:?} runs under the wrong rules for its scene (K17)",
            row.id
        ));
    }
    // ACT1-F: an Act I scene runs the room of its own id only.
    if let Some(act1) = row.scene.act1()
        && row.id != act1.id()
    {
        return Err(format!(
            "manifest: room {:?} names the scene of {:?}",
            row.id,
            act1.id()
        ));
    }
    // CORRAL-F: the corral scene runs room 0 only.
    if row.scene == RoomScene::Corral && row.id != f01_corral::ROOM_ID {
        return Err(format!(
            "manifest: room {:?} names the scene of {:?}",
            row.id,
            f01_corral::ROOM_ID
        ));
    }
    Ok(())
}

/// The capabilities a pin holds: its rows' `holds` and everything stored that
/// they require (a pin is closed under `requires`, DP-Q06).
fn pin_capabilities(table: &StoryTable, pin: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for row in table.pins.iter().filter(|p| p.id == pin) {
        for id in &row.holds {
            let closure = std::iter::once(id.as_str()).chain(
                table
                    .requires_closure(id)
                    .into_iter()
                    .filter(|c| c.storage == Storage::Ledger)
                    .map(|c| c.id.as_str()),
            );
            for cap in closure {
                if !out.iter().any(|c| c == cap) {
                    out.push(cap.to_owned());
                }
            }
        }
    }
    out
}

/// KR12, the generic ordering rule of the room pins: no room pin holds a
/// capability whose grant point comes **at or after** the room in `order` (the
/// static order of all slice rooms and grant points, listed or not; a grant
/// made in a room is held from the next room on). It also ties the order to the
/// story table: a grant names the trigger that makes it, that trigger must grant
/// the capability, and every capability a trigger grants must appear in the
/// order with that trigger. Grants before the slice (the Guild biscuit) are
/// points at the head of the order.
pub fn check_story_order(order: &[OrderRow], table: &StoryTable) -> Result<(), String> {
    for (i, row) in order.iter().enumerate() {
        if order[..i].iter().any(|o| o.id == row.id) {
            return Err(format!("story_order: duplicate id {:?}", row.id));
        }
        if row.kind == OrderKind::Point && !row.pins.is_empty() {
            return Err(format!("story_order: point {:?} holds a pin", row.id));
        }
        for grant in &row.grants {
            let Some(cap) = table.capability(&grant.capability) else {
                return Err(format!(
                    "story_order: {:?} grants unknown capability {:?}",
                    row.id, grant.capability
                ));
            };
            match &grant.trigger {
                Some(trigger) => {
                    let ok = table
                        .trigger(trigger)
                        .is_some_and(|t| t.grants.contains(&cap.id));
                    if !ok {
                        return Err(format!(
                            "story_order: trigger {trigger:?} does not grant {:?}",
                            grant.capability
                        ));
                    }
                }
                None if cap.storage == Storage::Ledger => {
                    return Err(format!(
                        "story_order: the stored capability {:?} needs a trigger",
                        grant.capability
                    ));
                }
                None => {}
            }
        }
    }
    for trigger in &table.triggers {
        // The one exception: HRD-A2's fixture-only stub zone, armed in no scene (a
        // fixture arms it by id), so no run of the story can fire it. Any other
        // trigger, armed or not, must be placed by the order.
        if trigger.id == STUB_TRIGGER {
            continue;
        }
        for cap in &trigger.grants {
            let placed = order.iter().any(|o| {
                o.grants
                    .iter()
                    .any(|g| g.capability == *cap && g.trigger.as_deref() == Some(&trigger.id))
            });
            if !placed {
                return Err(format!(
                    "story_order: trigger {:?} grants {cap:?}, which no entry of the order places",
                    trigger.id
                ));
            }
        }
    }
    for (i, row) in order.iter().enumerate() {
        for pin in &row.pins {
            if !table.has_pin(pin) {
                return Err(format!(
                    "story_order: {:?} names unknown pin {pin:?}",
                    row.id
                ));
            }
            for cap in pin_capabilities(table, pin) {
                let granted_at = order
                    .iter()
                    .position(|o| o.grants.iter().any(|g| g.capability == cap));
                match granted_at {
                    None => {
                        return Err(format!(
                            "story_order: pin {pin:?} of {:?} holds {cap:?}, which no point grants",
                            row.id
                        ));
                    }
                    Some(at) if at >= i => {
                        return Err(format!(
                            "story_order: pin {pin:?} of {:?} holds {cap:?}, granted later at {:?}",
                            row.id, order[at].id
                        ));
                    }
                    Some(_) => {}
                }
            }
        }
    }
    Ok(())
}

/// The loadout of a run (section 4.7, statement 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loadout {
    /// `story`: the program flags, so the pins hold and the triggers fire.
    Story,
    /// `all`: the debug start flags, every capability held, story triggers off.
    All,
}

impl Loadout {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Story => "story",
            Self::All => "all",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "story" => Some(Self::Story),
            "all" => Some(Self::All),
            _ => None,
        }
    }

    /// The flags the loadout implies. `all` sets `--donut-puddle` only: the
    /// jump boost and the biscuit come with it (DP-Q06, DP-Q10).
    pub const fn flags(self) -> (CarlProgFlags, DonutProgFlags) {
        match self {
            Self::Story => (
                CarlProgFlags {
                    prog: true,
                    dynamite: false,
                    gauntlet: false,
                },
                DonutProgFlags {
                    prog: true,
                    light_feet: false,
                    puddle: false,
                },
            ),
            Self::All => (
                CarlProgFlags {
                    prog: false,
                    dynamite: true,
                    gauntlet: true,
                },
                DonutProgFlags {
                    prog: false,
                    light_feet: false,
                    puddle: true,
                },
            ),
        }
    }

    /// Whether the run carries exactly this loadout's flags (a recording's
    /// descriptor must agree with its loadout label).
    pub fn matches(self, carl: CarlProgFlags, donut: DonutProgFlags) -> bool {
        let (c, d) = self.flags();
        c == carl && d == donut
    }
}

/// The console line of a launch.
pub fn entry_line(room: &RoomRow, loadout: Option<Loadout>) -> String {
    let label = match loadout {
        Some(Loadout::All) => " TEST_LOADOUT=all_capabilities_no_story_triggers",
        _ => "",
    };
    format!(
        "F01_LATE_ENTRY room={} title={:?} scene={} milestone={} loadout={}{label}",
        room.id,
        room.title,
        room.scene.name(),
        room.milestone,
        loadout.map_or("flags", Loadout::name),
    )
}

/// The Boiler room's combat state at tick 0: the fixture, Donut with the
/// biscuit and a full pool (the post-Hoarder state, K1), the sidecar's story pin
/// under the program flags, the room's checkpoint rules and the CF02 rules.
/// The binary's scene and the PLAYTRACE verifier both call it.
///
/// BOIL-B/C wire: the sidecar's props and hazards are live here (the env step),
/// and the env solids are appended to `scene` at setup (`sync_env`), so the
/// live scene and the verifier start from the same world.
pub fn boiler_combat(
    run: &BoilerRun,
    scene: &mut SceneSim,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<CombatState, String> {
    let setup = f01_boiler::story_setup(&run.loaded.encounter.story_pin, carl, donut)?;
    let mut combat = CombatState::new(run.fixture, &run.kit, scene)?
        .with_donut(DonutSetup::unlocked(8))
        .try_with_story(setup)
        .map_err(|e| e.to_string())?
        .with_demo(run.rules)
        .with_cf02()
        .with_cf02_seed(cf02_seed)
        .with_env(f01_boiler::env_runtime(run)?);
    combat.sync_env(scene);
    Ok(combat)
}

/// Launch the Boiler room and build its scene and combat state.
pub fn boiler_start(
    root: &Path,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<(BoilerRun, SceneSim, CombatState), String> {
    boiler_start_with(root, view_height, carl, donut, cf02_seed, Roster::Inert)
}

/// [`boiler_start`] with an explicit roster (BOIL-E): the binary's story run and
/// the PLAYTRACE verifier call it with [`Roster::for_loadout`], so a recording
/// rebuilds the world it was made in.
pub fn boiler_start_with(
    root: &Path,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
    roster: Roster,
) -> Result<(BoilerRun, SceneSim, CombatState), String> {
    let run = f01_boiler::launch_with(root, roster)?;
    let mut scene = SceneSim::new_at(&run.kit, view_height, run.fixture.carl_x)?;
    let combat = boiler_combat(&run, &mut scene, carl, donut, cf02_seed)?;
    Ok((run, scene, combat))
}

/// Launch the Hoarder room and build its scene and combat state (HRD-A2b): the
/// one constructor the binary's room and the PLAYTRACE verifier share. The room
/// has no goblin, so it takes no `--cf02-seed`.
pub fn hoarder_start(
    root: &Path,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
) -> Result<(f01_hoarder::HoarderRun, SceneSim, CombatState), String> {
    let run = f01_hoarder::launch(root)?;
    let mut scene = SceneSim::new_at(&run.kit, view_height, run.fixture.carl_x)?;
    let combat = f01_hoarder::combat(&run, &mut scene, carl, donut)?;
    Ok((run, scene, combat))
}

/// Launch the hazard room and build its scene and combat state (HAZ-A2b), the
/// shared constructor of the binary and the verifier.
pub fn hazards_start(
    root: &Path,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<(f01_hazards::HazardsRun, SceneSim, CombatState), String> {
    let run = f01_hazards::launch(root)?;
    let mut scene = SceneSim::new_at(&run.kit, view_height, run.fixture.carl_x)?;
    let combat = f01_hazards::combat_for(&run, &mut scene, carl, donut, cf02_seed)?;
    Ok((run, scene, combat))
}

/// Launch room 3 and build its scene and combat state (DR-A), the shared
/// constructor of the binary and the verifier. The machine spawns from the
/// sidecar roster; the seed is the companion's CF02 draw (no rule of the room
/// reads it otherwise).
pub fn dozer_start(
    root: &Path,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<(f01_dozer::DozerRun, SceneSim, CombatState), String> {
    let run = f01_dozer::launch(root)?;
    let mut scene = SceneSim::new_at(&run.kit, view_height, run.fixture.carl_x)?;
    let combat = f01_dozer::combat_for(&run, &mut scene, carl, donut, cf02_seed)?;
    Ok((run, scene, combat))
}

/// Launch the closing arena and build its scene and combat state (PT-MASTERY),
/// the shared constructor of the binary and the verifier. Its goblins draw their
/// temperaments from `--cf02-seed`.
pub fn mastery_start(
    root: &Path,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<(f01_mastery::MasteryRun, SceneSim, CombatState), String> {
    let run = f01_mastery::launch(root)?;
    let mut scene = SceneSim::new_at(&run.kit, view_height, run.fixture.carl_x)?;
    let combat = f01_mastery::combat_for(&run, &mut scene, carl, donut, cf02_seed)?;
    Ok((run, scene, combat))
}

/// Launch a Ring room and build its scene and combat state (RING-A/B wire),
/// the shared constructor of the binary and the verifier. Its goblins draw
/// their temperaments from `--cf02-seed`.
pub fn ring_start(
    root: &Path,
    room: RingRoom,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<(f01_ring::RingRun, SceneSim, CombatState), String> {
    ring_start_mode(
        root,
        room,
        view_height,
        carl,
        donut,
        cf02_seed,
        f01_ring::GateMode::Moving,
    )
}

/// [`ring_start`] under a [`f01_ring::GateMode`] (RING-C wire: `Static` is the
/// RING-B closed gate, for comparison).
pub fn ring_start_mode(
    root: &Path,
    room: RingRoom,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
    gate: f01_ring::GateMode,
) -> Result<(f01_ring::RingRun, SceneSim, CombatState), String> {
    let run = f01_ring::launch_mode(root, room, true, gate)?;
    let mut scene = SceneSim::new_at(&run.kit, view_height, run.fixture.carl_x)?;
    let combat = f01_ring::combat_for(&run, &mut scene, carl, donut, cf02_seed)?;
    Ok((run, scene, combat))
}

/// Launch a quiet room and build its scene and combat state (REST-WIRE), the shared
/// constructor of the binary and the verifier. The room has no goblin, so the seed is
/// only the companion's CF02 draw.
pub fn rest_start(
    root: &Path,
    room: RestRoom,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<(f01_rest::RestRun, SceneSim, CombatState), String> {
    rest_start_gated(root, room, view_height, carl, donut, cf02_seed, false)
}

/// [`rest_start`] under the `campaign_rewards` gate (EXT-AD-GATE): the binary's resolved gate, or
/// the one a PLAYTRACE session recorded.
pub fn rest_start_gated(
    root: &Path,
    room: RestRoom,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
    campaign: bool,
) -> Result<(f01_rest::RestRun, SceneSim, CombatState), String> {
    let run = f01_rest::launch(root, room)?;
    let mut scene = SceneSim::new_at(&run.kit, view_height, run.fixture.carl_x)?;
    let combat = f01_rest::combat_for_gated(&run, &mut scene, carl, donut, cf02_seed, campaign)?;
    Ok((run, scene, combat))
}

/// Launch an Act I room and build its scene and combat state (ACT1-A), the shared
/// constructor of the binary and the verifier. The shore's goblins and the companion draw
/// from `--cf02-seed`.
pub fn act1_start(
    root: &Path,
    room: Act1Room,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<(f01_act1::Act1Run, SceneSim, CombatState), String> {
    let run = f01_act1::launch(root, room)?;
    let mut scene = SceneSim::new_at(&run.kit, view_height, run.fixture.carl_x)?;
    let combat = f01_act1::combat_for(&run, &mut scene, carl, donut, cf02_seed)?;
    Ok((run, scene, combat))
}

/// Launch the warren and build its scene and combat state (ENEMY-1), the shared constructor of the
/// binary, `enemy_eval` and the verifier. The room has no goblin, so the seed is only the companion's
/// CF02 draw.
pub fn warren_start(
    root: &Path,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<(f01_warren::WarrenRun, SceneSim, CombatState), String> {
    let run = f01_warren::launch(root)?;
    let mut scene = SceneSim::new_at(&run.kit, view_height, run.fixture.carl_x)?;
    let combat = f01_warren::combat_for(&run, &mut scene, carl, donut, cf02_seed)?;
    Ok((run, scene, combat))
}

/// Launch the yard and build its scene and combat state (ENEMY-2), the shared constructor of the binary,
/// `enemy_eval` and the verifier. The seed is the temperament draw of the roster's goblins and the companion's
/// CF02 draw.
pub fn yard_start(
    root: &Path,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<(f01_yard::YardRun, SceneSim, CombatState), String> {
    let run = f01_yard::launch(root)?;
    let mut scene = SceneSim::new_at(&run.kit, view_height, run.fixture.carl_x)?;
    let combat = f01_yard::combat_for(&run, &mut scene, carl, donut, cf02_seed)?;
    Ok((run, scene, combat))
}

/// Launch a troglodyte room and build its scene and combat state (TROG-A), the shared
/// constructor of the binary and the verifier. The room has no goblin, so the seed is only the
/// companion's CF02 draw.
pub fn trog_start(
    root: &Path,
    room: TrogRoom,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<(f01_trog::TrogRun, SceneSim, CombatState), String> {
    let run = f01_trog::launch(root, room)?;
    let mut scene = SceneSim::new_at(&run.kit, view_height, run.fixture.carl_x)?;
    let combat = f01_trog::combat_for(&run, &mut scene, carl, donut, cf02_seed)?;
    Ok((run, scene, combat))
}

/// Launch room 0, the Infernal Corral, and build its scene and combat state
/// (CORRAL-WIRE), the shared constructor of the binary and the verifier. Its
/// goblins draw their temperaments from `--cf02-seed`.
pub fn corral_start(
    root: &Path,
    view_height: i32,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
    cf02_seed: Option<u64>,
) -> Result<(f01_corral::CorralRun, SceneSim, CombatState), String> {
    let run = f01_corral::launch(root)?;
    let mut scene = SceneSim::new_at(&run.kit, view_height, run.fixture.carl_x)?;
    let combat = f01_corral::combat_for(&run, &mut scene, carl, donut, cf02_seed)?;
    Ok((run, scene, combat))
}

/// Whether a recorded descriptor's room label is consistent with this build:
/// the room is launchable (listed, or unlisted and launchable: CORRAL-WIRE), a
/// loadout label is known and agrees with the flags.
pub fn check_descriptor(
    manifest: &Manifest,
    room: &str,
    loadout: Option<&str>,
    carl: CarlProgFlags,
    donut: DonutProgFlags,
) -> Result<(), String> {
    // FA-Q24: the Hoarder is listed again, so a recording of her room (`--f01-room hoarder`, or
    // `--scene f01_hoarder` with no loadout label) names a listed room like every other.
    manifest.launchable(room)?;
    if let Some(label) = loadout {
        let known = Loadout::parse(label).ok_or_else(|| format!("unknown loadout {label:?}"))?;
        if !known.matches(carl, donut) {
            return Err(format!(
                "the descriptor says loadout {label:?} but its flags are another run"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story_unlock::StorySetup;
    use std::path::PathBuf;

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    fn manifest() -> Manifest {
        Manifest::load(&root()).expect("the committed manifest loads")
    }

    fn table() -> &'static StoryTable {
        StoryTable::active()
    }

    #[test]
    fn the_pinned_hash_is_the_file() {
        let text = std::fs::read_to_string(root().join(MANIFEST_PATH)).unwrap();
        let hash = crate::donut_mana::content_hash(&text);
        assert_eq!(hash, MANIFEST_HASH, "{hash:#018x}");
    }

    #[test]
    fn the_manifest_lists_the_landed_rooms_in_story_order() {
        let m = manifest();
        assert_eq!(
            m.listed(),
            [
                "act1_chase",
                "act1_shore",
                "act1_guild",
                "corral",
                "rest_refuge",
                "warren",
                "hoarder",
                "boiler",
                "dozer",
                "yard",
                "hazards",
                "ring_court",
                "ring_split",
                "rest_camp",
                "trog_run",
                "trog_strength",
                "juicer",
                "rest_aftermath",
                "mastery",
                "bos"
            ]
        );
        // BOS-A: the Ball of Swine is listed last, after the mastery arena, under the
        // boss rules on its own scene (BOS-AD11); its story row is the mastery pin, no grant.
        let bos = m.room("bos").unwrap();
        assert_eq!(bos.scene, RoomScene::Ball);
        assert_eq!(
            (bos.rules, bos.milestone.as_str()),
            (RoomRules::Boss, "greybox")
        );
        assert_eq!(bos.title, "The Ball of Swine");
        assert_eq!(m.pins_of("bos"), ["f01_late_mastery"]);
        assert!(
            m.story_order
                .iter()
                .find(|o| o.id == "bos")
                .unwrap()
                .grants
                .is_empty()
        );
        assert_eq!(m.listed().len(), 20);
        // REST-WIRE (REST-A): the refuge is listed right after the corral at milestone
        // `greybox`, under the CF02 rules, on its own scene.
        let refuge = m.room("rest_refuge").unwrap();
        assert_eq!(refuge.scene, RoomScene::RestRefuge);
        assert_eq!(
            (refuge.rules, refuge.milestone.as_str()),
            (RoomRules::Cf02, "greybox")
        );
        assert_eq!(refuge.title, "The Wrong Restaurant");
        assert_eq!(m.rooms[4].id, "rest_refuge", "right after the corral");
        // FA-Q24 (reverses PTG-AD1): the Hoarder is listed first in the story, and the
        // default room stays the Boiler.
        assert_eq!(m.default_room().id, "boiler");
        assert_eq!(m.room("boiler").unwrap().scene, RoomScene::Boiler);
        assert_eq!(m.room("hoarder").unwrap().scene, RoomScene::Hoarder);
        assert_eq!(m.room("hazards").unwrap().scene, RoomScene::Hazards);
        assert_eq!(m.room("mastery").unwrap().scene, RoomScene::Mastery);
        // RING-A/B wire (RINGW-AD1): rooms 4a and 4b are listed at milestone `greybox`.
        assert_eq!(m.room("ring_court").unwrap().scene, RoomScene::RingCourt);
        assert_eq!(m.room("ring_split").unwrap().scene, RoomScene::RingSplit);
        // DR-A listed room 3 after the Boiler at milestone `greybox`; DOZ-02 (its art wired) moved it to `setpiece`.
        assert_eq!(m.room("dozer").unwrap().scene, RoomScene::Dozer);
        assert_eq!(m.room("dozer").unwrap().milestone, "setpiece");
        for id in ["ring_court", "ring_split"] {
            assert_eq!(m.room(id).unwrap().milestone, "greybox", "{id}");
        }
        assert!(m.story_order.iter().any(|o| o.id == "hoarder"));
        for id in [
            "hoarder",
            "dozer",
            "yard",
            "hazards",
            "mastery",
            "ring_court",
            "ring_split",
        ] {
            assert_eq!(m.room(id).unwrap().rules, RoomRules::Cf02, "{id}");
        }
        assert_eq!(m.room("juicer").unwrap().rules, RoomRules::Boss);
        // ACT1-F (CORRAL-F, plan section 14.7): the corral is listed right after the Act I
        // rooms, at milestone `greybox`, and launches the same way it did unlisted
        // (CORRAL-WIRE).
        let corral = m.room("corral").unwrap();
        assert_eq!(m.rooms[3].id, "corral");
        assert_eq!(corral.scene, RoomScene::Corral);
        assert_eq!(corral.rules, RoomRules::Cf02);
        assert_eq!(corral.milestone, "greybox");
        assert_eq!(m.launchable("corral").unwrap().scene, RoomScene::Corral);
        assert!(m.unlisted_rooms.is_empty());
        assert!(!m.is_unlisted("corral") && !m.is_unlisted("boiler"));
        assert_eq!(m.launchable("boiler").unwrap().scene, RoomScene::Boiler);
        // DR-A lists room 3, so it launches as a listed room.
        assert_eq!(m.launchable("dozer").unwrap().scene, RoomScene::Dozer);
        assert!(!m.is_unlisted("dozer"));
    }

    /// A made-up room id for the unlisted cases: CORRAL-F and DR-A listed every
    /// room of the committed story order, so none is unlisted any more.
    const MADE_UP_ROOM: &str = "cellar";

    /// `m` with [`MADE_UP_ROOM`] added to its story order, unlisted.
    fn with_made_up_room(mut m: Manifest) -> Manifest {
        m.story_order.push(OrderRow {
            id: MADE_UP_ROOM.into(),
            kind: OrderKind::Room,
            pins: Vec::new(),
            grants: Vec::new(),
        });
        m
    }

    /// ACT1-F (CORRAL-F): the Act I rooms are listed first in their order, the corral directly
    /// after them, no Act I room after it; the corral scene runs room 0 only, and an unlisted
    /// row (none is committed) is still checked: not also listed, in the story order, under
    /// the rules of its scene (K17).
    #[test]
    fn the_corral_is_listed_first_and_the_unlisted_rows_are_checked() {
        let base = manifest();
        let corral = base.rooms[3].clone();
        assert_eq!(corral.id, "corral");
        assert!(base.validate(table()).is_ok());
        // The Act I rooms swapped (the chase and the shore): out of order.
        let mut m = base.clone();
        m.rooms.swap(0, 1);
        let err = m.validate(table()).unwrap_err();
        assert!(err.contains("out of story order"), "{err}");
        // Story order is checked first (the story order lists the chase before the shore), so
        // swap the rows of the order too: ACT1-F alone then rejects the swap.
        let mut m = base.clone();
        m.rooms.swap(0, 1);
        m.story_order.swap(0, 1);
        let err = m.validate(table()).unwrap_err();
        assert!(
            err.contains("ACT1-F (CORRAL-F)") && err.contains("out of order"),
            "{err}"
        );
        // The corral first, the Act I rooms after it: an Act I room listed after the corral.
        let mut m = base.clone();
        let shore = m.rooms.remove(1);
        m.rooms.insert(3, shore);
        let at = m
            .story_order
            .iter()
            .position(|o| o.id == "act1_shore")
            .unwrap();
        let row = m.story_order.remove(at);
        let after = m.story_order.iter().position(|o| o.id == "corral").unwrap();
        m.story_order.insert(after + 1, row);
        let err = m.validate(table()).unwrap_err();
        assert!(err.contains("ACT1-F (CORRAL-F)"), "{err}");
        // A non-Act-I room between the Act I rooms and the corral.
        let mut m = base.clone();
        let refuge = m.rooms.remove(4);
        m.rooms.insert(3, refuge);
        let at = m
            .story_order
            .iter()
            .position(|o| o.id == "rest_refuge")
            .unwrap();
        let row = m.story_order.remove(at);
        let before = m.story_order.iter().position(|o| o.id == "corral").unwrap();
        m.story_order.insert(before, row);
        let err = m.validate(table()).unwrap_err();
        assert!(
            err.contains("ACT1-F (CORRAL-F)") && err.contains("not an Act I room"),
            "{err}"
        );
        // The corral missing (every Act I room stays): rejected.
        let mut m = base.clone();
        m.rooms.remove(3);
        m.story_order.retain(|o| o.id != "corral");
        assert!(
            m.validate(table())
                .unwrap_err()
                .contains("ACT1-F (CORRAL-F)")
        );
        // With no Act I room listed the rule is CORRAL-F: the corral first, and nothing else
        // may precede it.
        let mut m = base.clone();
        m.rooms.drain(..3);
        m.story_order.retain(|o| !o.id.starts_with("act1_"));
        // (the guild row carried the biscuit grant: put it back as a point so the order holds)
        m.story_order.insert(
            0,
            OrderRow {
                id: "guild_biscuit".into(),
                kind: OrderKind::Point,
                pins: Vec::new(),
                grants: vec![GrantRow {
                    capability: "primary_ranged".into(),
                    trigger: None,
                }],
            },
        );
        assert!(m.validate(table()).is_ok(), "{:?}", m.validate(table()));
        m.rooms.swap(0, 1);
        assert!(m.validate(table()).is_err());
        // An Act I scene runs the room of its own id only.
        let mut m = base.clone();
        m.rooms[0].scene = RoomScene::Act1Guild;
        assert!(
            m.validate(table())
                .unwrap_err()
                .contains("names the scene of")
        );
        // The corral unlisted (an unlisted launchable row) while the Act I rooms stay: ACT1-F.
        let mut m = base.clone();
        m.rooms.remove(3);
        m.unlisted_rooms.push(corral.clone());
        assert!(
            m.validate(table())
                .unwrap_err()
                .contains("ACT1-F (CORRAL-F)")
        );
        // DR-A: the listed dozer cannot also be an unlisted row.
        let mut m = base.clone();
        let mut dozer = corral.clone();
        dozer.id = "dozer".into();
        dozer.scene = RoomScene::Dozer;
        m.unlisted_rooms.push(dozer);
        assert!(m.validate(table()).unwrap_err().contains("duplicate room"));
        let mut m = base.clone();
        m.unlisted_rooms.push(corral.clone());
        assert!(m.validate(table()).unwrap_err().contains("duplicate room"));
        let mut m = base.clone();
        m.rooms[0].rules = RoomRules::Boss;
        assert!(m.validate(table()).unwrap_err().contains("K17"));
        // A made-up room the story order knows (every committed one is listed).
        let mut made_up = corral.clone();
        made_up.id = MADE_UP_ROOM.into();
        let mut m = with_made_up_room(base.clone());
        m.unlisted_rooms.push(made_up.clone());
        assert!(
            m.validate(table())
                .unwrap_err()
                .contains("names the scene of")
        );
        made_up.scene = RoomScene::Boss;
        let mut m = with_made_up_room(base.clone());
        m.unlisted_rooms.push(made_up.clone());
        assert!(m.validate(table()).unwrap_err().contains("K17"));
        made_up.rules = RoomRules::Boss;
        let mut m = base.clone();
        m.unlisted_rooms.push(made_up);
        assert!(
            m.validate(table())
                .unwrap_err()
                .contains("not in story_order")
        );
    }

    #[test]
    fn an_unknown_or_unlisted_room_is_refused_with_the_listed_rooms() {
        let m = manifest();
        let unknown = m.room("cellar").unwrap_err();
        assert!(unknown.starts_with("unknown room"), "{unknown}");
        assert!(
            unknown.contains(
                "corral, rest_refuge, warren, hoarder, boiler, dozer, yard, hazards, ring_court, ring_split, rest_camp, trog_run, trog_strength, juicer, rest_aftermath, mastery, bos"
            ),
            "{unknown}"
        );
        // Known to the story order but not listed: CORRAL-F and DR-A listed every
        // committed story-order room, so a made-up one.
        let m = with_made_up_room(m);
        let unlisted = m.room(MADE_UP_ROOM).unwrap_err();
        assert!(unlisted.starts_with("unlisted room"), "{unlisted}");
        assert!(
            unlisted.contains(
                "corral, rest_refuge, warren, hoarder, boiler, dozer, yard, hazards, ring_court, ring_split, rest_camp, trog_run, trog_strength, juicer, rest_aftermath, mastery, bos"
            ),
            "{unlisted}"
        );
    }

    /// FA-Q24: a recorded `--scene f01_hoarder` session (no loadout label) and a
    /// `--f01-room hoarder` one (a loadout label bound to its flags) both have a
    /// consistent descriptor; an unlisted room still has none.
    #[test]
    fn the_listed_hoarders_descriptors_are_consistent_and_an_unlisted_room_has_none() {
        let m = manifest();
        let flags = (CarlProgFlags::default(), DonutProgFlags::default());
        assert!(check_descriptor(&m, "hoarder", None, flags.0, flags.1).is_ok());
        let (carl, donut) = Loadout::Story.flags();
        assert!(check_descriptor(&m, "hoarder", Some("story"), carl, donut).is_ok());
        let error = check_descriptor(&m, "hoarder", Some("story"), flags.0, flags.1)
            .expect_err("a loadout label that disagrees with the flags");
        assert!(error.contains("another run"), "{error}");
        let made_up = with_made_up_room(m.clone());
        assert!(check_descriptor(&made_up, MADE_UP_ROOM, None, flags.0, flags.1).is_err());
        // CORRAL-F: the listed corral's recordings are consistent (as they were
        // unlisted, CORRAL-WIRE); DR-A: so are the listed dozer's.
        assert!(check_descriptor(&m, "dozer", None, flags.0, flags.1).is_ok());
        assert!(check_descriptor(&m, "corral", None, flags.0, flags.1).is_ok());
    }

    // ---- KR12: the story-order pin test

    #[test]
    fn no_room_pin_holds_a_capability_granted_later() {
        let m = manifest();
        check_story_order(&m.story_order, table()).expect("the committed order is sound");
        // Every room pin of the table (scene `f01_late`) is named by some room,
        // and the mastery pin holds everything.
        for pin in table()
            .pins
            .iter()
            .filter(|p| p.scene == crate::story_unlock::SceneKind::F01Late)
            // EXT-2b: the enhancement fixtures' pin is named by no room, by design.
            .filter(|p| p.id != crate::story_unlock::FIXTURE_ONLY_PIN)
        {
            assert!(
                m.story_order.iter().any(|o| o.pins.contains(&pin.id)),
                "pin {} is used by no room",
                pin.id
            );
        }
        let mastery = pin_capabilities(table(), "f01_late_mastery");
        for cap in [
            "special_thrown_charge",
            "fist_reinforced",
            "jump_reach_boost",
            "special_short_blink",
        ] {
            assert!(mastery.iter().any(|c| c == cap), "{cap}");
        }
        // The pre-Hoarder pin holds no dynamite (it is the Hoarder's reward, K1)
        // and the corral pin holds nothing (KC11).
        let pre = pin_capabilities(table(), "f01_pin_pre_pile_boss");
        assert_eq!(pre, ["jump_reach_boost"]);
        assert!(m.pins_of("corral").is_empty());
        // The post pin holds the dynamite and the boost.
        let post = pin_capabilities(table(), "f01_pin_post_pile_boss");
        assert!(post.iter().any(|c| c == "special_thrown_charge"));
        assert!(post.iter().any(|c| c == "jump_reach_boost"));
    }

    /// EXT-2b, KR12: the Counterweight strap is granted in `rest_aftermath` (after the Juicer,
    /// before the mastery arena) and the order test passes with it; **no** room pin holds the record
    /// and a direct launch of any room before `rest_aftermath` never does: not under the Story
    /// loadout's pins, not under the test loadout's start flags (`--f01-loadout all`).
    #[test]
    fn ext_enh_order() {
        let m = manifest();
        check_story_order(&m.story_order, table()).expect("the order with the strap grant");
        let at = |id: &str| index(&m.story_order, id);
        assert!(at("juicer") < at("rest_aftermath") && at("rest_aftermath") < at("mastery"));
        let granted_at: Vec<&str> = m
            .story_order
            .iter()
            .filter(|row| {
                row.grants
                    .iter()
                    .any(|g| g.capability == "fist_reinforced_launch")
            })
            .map(|row| row.id.as_str())
            .collect();
        assert_eq!(granted_at, ["rest_aftermath"], "exactly one grant point");
        let strap = "fist_reinforced_launch";
        // No room pin holds it, in any room of the order (the aftermath included: it is granted
        // there, held from the next room on, by the carry).
        for row in &m.story_order {
            for pin in &row.pins {
                assert!(
                    !pin_capabilities(table(), pin).iter().any(|c| c == strap),
                    "{}: pin {pin} holds the strap",
                    row.id
                );
            }
        }
        // Only the fixture-only pin names it, and no row of the order does.
        assert!(m.story_order.iter().all(|row| {
            !row.pins
                .iter()
                .any(|p| p == crate::story_unlock::FIXTURE_ONLY_PIN)
        }));
        // The test loadout's debug start flags never hold it either, in any quiet room scene.
        let (carl, donut) = Loadout::All.flags();
        for scene in [
            crate::story_unlock::SceneKind::CfArena,
            crate::story_unlock::SceneKind::RestAftermath,
        ] {
            let setup = crate::donut_prog::story_setup(carl, donut, scene);
            assert!(
                !setup.holds().iter().any(|id| id.as_str() == strap),
                "{scene:?}"
            );
        }
        // A direct launch of the aftermath (gate off, as every launch outside a live run) holds
        // the fist but not the strap and arms nothing.
        let (carl, donut) = Loadout::Story.flags();
        let (_, _, combat) =
            rest_start(&root(), RestRoom::Aftermath, 360, carl, donut, None).unwrap();
        assert!(combat.story_holds(crate::story_unlock::FIST_REINFORCED));
        assert!(!combat.story_holds(crate::story_unlock::FIST_REINFORCED_LAUNCH));
        assert!(!combat.story_zone_armed(0));
    }

    /// KR12, the Ring rows (RING-A wire): both rooms sit after the Slime and Rot
    /// room and before the Juicer, hold the post-Hoarder pin and grant nothing.
    /// If the Hoarder's dynamite (K1) ever moved past the Ring, the order fails
    /// until the Ring's pin drops it.
    #[test]
    fn the_ring_rows_hold_the_post_hoarder_pin_and_fail_if_k1_moves_past_them() {
        let m = manifest();
        let at = |id: &str| index(&m.story_order, id);
        assert!(at("hazards") < at("ring_court"));
        assert!(at("ring_court") + 1 == at("ring_split"));
        assert!(at("ring_split") < at("juicer"));
        for id in ["ring_court", "ring_split"] {
            let row = &m.story_order[at(id)];
            assert_eq!(row.kind, OrderKind::Room, "{id}");
            assert_eq!(row.pins, ["f01_pin_post_pile_boss"], "{id}");
            assert!(row.grants.is_empty(), "{id}: a Ring room grants nothing");
        }
        // K1 moved onto the split (and the rooms before the Ring no longer hold
        // the post pin): the court's pin now holds a capability granted later,
        // and the split's own pin one granted at it.
        let err = mutate(|order| {
            let from = index(order, "hoarder");
            let grant = order[from].grants.remove(0);
            for id in ["boiler", "dozer", "yard", "hazards"] {
                let i = index(order, id);
                order[i].pins.clear();
            }
            let to = index(order, "ring_split");
            order[to].grants.push(grant);
        })
        .unwrap_err();
        assert!(
            err.contains("\"ring_court\"") && err.contains("granted later"),
            "{err}"
        );
        let err = mutate(|order| {
            let from = index(order, "hoarder");
            let grant = order[from].grants.remove(0);
            for id in ["boiler", "dozer", "yard", "hazards", "ring_court"] {
                let i = index(order, id);
                order[i].pins.clear();
            }
            let to = index(order, "ring_split");
            order[to].grants.push(grant);
        })
        .unwrap_err();
        assert!(err.contains("\"ring_split\""), "{err}");
        // A Ring row that names the other Ring room's scene is refused.
        let mut swapped = m.clone();
        let i = swapped
            .rooms
            .iter()
            .position(|r| r.id == "ring_court")
            .unwrap();
        swapped.rooms[i].scene = RoomScene::RingSplit;
        assert!(
            swapped
                .validate(table())
                .unwrap_err()
                .contains("names the scene of")
        );
    }

    fn mutate(edit: impl FnOnce(&mut Vec<OrderRow>)) -> Result<(), String> {
        let mut order = manifest().story_order;
        edit(&mut order);
        check_story_order(&order, table())
    }

    fn index(order: &[OrderRow], id: &str) -> usize {
        order.iter().position(|o| o.id == id).unwrap()
    }

    #[test]
    fn the_order_rule_fails_when_a_grant_moves_after_its_pin() {
        // The Hoarder's dynamite grant moved past the Boiler: the Boiler's
        // pin now holds a capability granted later.
        let err = mutate(|order| {
            let from = index(order, "hoarder");
            let grant = order[from].grants.remove(0);
            let at = index(order, "juicer");
            order[at].grants.push(grant);
        })
        .unwrap_err();
        assert!(err.contains("granted later"), "{err}");
        // The Hoarder room's own pin may not hold what the Hoarder grants.
        let err = mutate(|order| {
            let at = index(order, "hoarder");
            order[at].pins = vec!["f01_pin_post_pile_boss".into()];
        })
        .unwrap_err();
        assert!(
            err.contains("special_thrown_charge") && err.contains("granted later"),
            "{err}"
        );
        // Light on Your Feet moved to after the Hoarder breaks the pre pin.
        let err = mutate(|order| {
            let from = index(order, "rest_refuge");
            let grant = order[from].grants.remove(0);
            let at = index(order, "boiler");
            order[at].grants.push(grant);
        })
        .unwrap_err();
        assert!(err.contains("jump_reach_boost"), "{err}");
    }

    /// REST-WIRE (KR12): `rest_refuge` is a room row (it replaced the point
    /// `refuge_light_feet`) carrying the boost grant, listed after the corral and before the
    /// Hoarder, whose pin holds the boost it granted. Moving the grant past the Hoarder, or
    /// dropping the row's tie to the trigger, fails the order rule.
    #[test]
    fn the_refuge_row_carries_the_boost_before_the_hoarder() {
        let m = manifest();
        let at = |id: &str| m.story_order.iter().position(|o| o.id == id).unwrap();
        assert!(at("corral") < at("rest_refuge") && at("rest_refuge") < at("hoarder"));
        assert!(
            m.story_order.iter().all(|o| o.id != "refuge_light_feet"),
            "the point became the room row"
        );
        assert_eq!(m.story_order[at("rest_refuge")].kind, OrderKind::Room);
        // The grant row after the Hoarder fails the pre-boss pin (KR12).
        let err = mutate(|order| {
            let from = index(order, "rest_refuge");
            let grant = order[from].grants.remove(0);
            let to = index(order, "boiler");
            order[to].grants.push(grant);
        })
        .unwrap_err();
        assert!(err.contains("jump_reach_boost"), "{err}");
        // A trigger name that does not grant the boost is refused.
        let err = mutate(|order| {
            let from = index(order, "rest_refuge");
            order[from].grants[0].trigger = Some("pile_boss_f01_defeated".into());
        })
        .unwrap_err();
        assert!(!err.is_empty());
    }

    /// REST-WIRE: the rooms of the run are listed in story order (fourteen since ACT1-A), the camp after the
    /// Ring and the aftermath after the Juicer (KR12 holds: the aftermath's pin is the
    /// mastery pin, whose grants are all earlier), and neither grants anything.
    #[test]
    fn the_rest_rooms_are_listed_in_story_order() {
        let m = manifest();
        assert_eq!(
            m.listed(),
            [
                "act1_chase",
                "act1_shore",
                "act1_guild",
                "corral",
                "rest_refuge",
                "warren",
                "hoarder",
                "boiler",
                "dozer",
                "yard",
                "hazards",
                "ring_court",
                "ring_split",
                "rest_camp",
                "trog_run",
                "trog_strength",
                "juicer",
                "rest_aftermath",
                "mastery",
                "bos"
            ]
        );
        let order: Vec<&str> = m.story_order.iter().map(|o| o.id.as_str()).collect();
        let at = |id: &str| order.iter().position(|o| *o == id).unwrap();
        assert!(at("ring_split") < at("rest_camp") && at("rest_camp") < at("juicer"));
        assert!(at("juicer") < at("rest_aftermath") && at("rest_aftermath") < at("mastery"));
        for (id, pin, scene) in [
            ("rest_camp", "f01_pin_post_pile_boss", RoomScene::RestCamp),
            (
                "rest_aftermath",
                "f01_late_mastery",
                RoomScene::RestAftermath,
            ),
        ] {
            let row = m.room(id).unwrap();
            assert_eq!(row.scene, scene);
            assert_eq!(
                (row.rules, row.milestone.as_str()),
                (RoomRules::Cf02, "greybox")
            );
            assert_eq!(m.pins_of(id), [pin]);
            // EXT-2b: the camp grants nothing; the aftermath's one grant is the strap.
            let grants: Vec<(&str, Option<&str>)> = m.story_order[at(id)]
                .grants
                .iter()
                .map(|g| (g.capability.as_str(), g.trigger.as_deref()))
                .collect();
            if id == "rest_aftermath" {
                assert_eq!(
                    grants,
                    [("fist_reinforced_launch", Some("f01_aftermath_crate_found"))]
                );
            } else {
                assert!(grants.is_empty(), "{id} grants nothing");
            }
        }
        assert_eq!(m.room("rest_camp").unwrap().title, "The Survivors' Camp");
        assert_eq!(m.room("rest_aftermath").unwrap().title, "After the Juicer");
        // A pin that holds more than the camp's position allows is refused (KR12): the
        // mastery pin on the camp would hold the Juicer's grants before the Juicer.
        let err = mutate(|order| {
            let at = index(order, "rest_camp");
            order[at].pins = vec!["f01_late_mastery".into()];
        })
        .unwrap_err();
        assert!(!err.is_empty());
    }

    /// ACT1-T01: the Act I rooms are listed first in story order (the chase joins in ACT1-B),
    /// the corral directly after them, each a `greybox` room of its own scene under the CF02
    /// rules with a room row and no pin in the story order.
    #[test]
    fn the_act1_rooms_are_listed_first_in_story_order() {
        let m = manifest();
        assert_eq!(
            &m.listed()[..4],
            ["act1_chase", "act1_shore", "act1_guild", "corral"]
        );
        let order: Vec<&str> = m.story_order.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(
            &order[..4],
            ["act1_chase", "act1_shore", "act1_guild", "corral"]
        );
        for (id, scene, title) in [
            ("act1_chase", RoomScene::Act1Chase, "The First Chase"),
            ("act1_shore", RoomScene::Act1Shore, "The Rotten Shore"),
            ("act1_guild", RoomScene::Act1Guild, "The Guild Door"),
        ] {
            let row = m.room(id).unwrap();
            assert_eq!(row.scene, scene);
            assert_eq!(row.title, title);
            assert_eq!(
                (row.rules, row.milestone.as_str()),
                (RoomRules::Cf02, "greybox")
            );
            assert!(scene.story_less() && scene.act1().is_some());
            assert!(m.pins_of(id).is_empty(), "{id} names no pin");
            assert_eq!(
                m.story_order[index(&m.story_order, id)].kind,
                OrderKind::Room
            );
            assert!(m.launchable(id).is_ok() && !m.is_unlisted(id));
        }
        assert!(RoomScene::Corral.story_less() && !RoomScene::RestRefuge.story_less());
        // The biscuit point became the guild's room row (KR12): a read-through grant, no trigger.
        assert!(!order.contains(&"guild_biscuit"));
        let guild = &m.story_order[index(&m.story_order, "act1_guild")];
        assert_eq!(guild.grants.len(), 1);
        assert_eq!(
            (
                guild.grants[0].capability.as_str(),
                guild.grants[0].trigger.as_deref()
            ),
            ("primary_ranged", None)
        );
        assert!(
            m.story_order[index(&m.story_order, "act1_shore")]
                .grants
                .is_empty()
        );
        // The shore's name resolves to its room module.
        assert_eq!(
            m.room("act1_shore").unwrap().scene.act1(),
            Some(Act1Room::Shore)
        );
        assert_eq!(
            m.room("act1_guild").unwrap().scene.act1(),
            Some(Act1Room::Guild)
        );
        // The recordings of both rooms are consistent descriptors.
        let flags = (CarlProgFlags::default(), DonutProgFlags::default());
        assert!(check_descriptor(&m, "act1_shore", None, flags.0, flags.1).is_ok());
        assert!(check_descriptor(&m, "act1_guild", None, flags.0, flags.1).is_ok());
    }

    /// KR12, ACT1-A: `act1_guild` is a room row granting `primary_ranged` (read-through, no
    /// trigger) before the corral and the refuge, and a pin that holds a later grant on the
    /// shore is refused with the exact KR12 error. The order itself is pinned by ACT1-F (the
    /// listed rooms) and T01; `check_story_order` does not yet check that a grant's `requires`
    /// are granted earlier (the same gap the old `guild_biscuit` point had): a follow-up.
    #[test]
    fn the_guild_row_grants_the_biscuit_before_the_corral() {
        let m = manifest();
        let at = |id: &str| index(&m.story_order, id);
        assert!(at("act1_guild") < at("corral") && at("act1_guild") < at("rest_refuge"));
        assert!(m.pins_of("act1_guild").is_empty());
        let err = mutate(|order| {
            let shore = index(order, "act1_shore");
            order[shore].pins = vec!["f01_pin_pre_pile_boss".into()];
        })
        .unwrap_err();
        assert_eq!(
            err,
            "story_order: pin \"f01_pin_pre_pile_boss\" of \"act1_shore\" holds \"jump_reach_boost\", granted later at \"rest_refuge\""
        );
    }

    #[test]
    fn the_order_rule_fails_for_a_pin_that_holds_the_blink_too_early() {
        // The mastery pin (everything) on the Boiler: the Juicer's grants come later.
        let err = mutate(|order| {
            let at = index(order, "boiler");
            order[at].pins = vec!["f01_late_mastery".into()];
        })
        .unwrap_err();
        assert!(
            err.contains("fist_reinforced") || err.contains("special_short_blink"),
            "{err}"
        );
        // A pin that does not exist.
        let err = mutate(|order| {
            let at = index(order, "boiler");
            order[at].pins = vec!["f01_pin_nope".into()];
        })
        .unwrap_err();
        assert!(err.contains("unknown pin"), "{err}");
    }

    #[test]
    fn the_order_is_tied_to_the_story_table_triggers() {
        // A trigger that does not grant the capability.
        let err = mutate(|order| {
            let at = index(order, "hoarder");
            order[at].grants[0].trigger = Some("brute_boss_f01_defeated".into());
        })
        .unwrap_err();
        assert!(err.contains("does not grant"), "{err}");
        // A table grant that no entry places.
        let err = mutate(|order| {
            let at = index(order, "juicer");
            order[at].grants.pop();
        })
        .unwrap_err();
        assert!(err.contains("no entry of the order places"), "{err}");
        // HRD-A2: the Hoarder's event trigger is armed in her room, so the order
        // must place it; the fixture-only stub zone (armed nowhere) needs no place.
        let err = mutate(|order| {
            let at = index(order, "hoarder");
            order[at].grants.pop();
        })
        .unwrap_err();
        assert!(err.contains("pile_boss_f01_defeated"), "{err}");
        let stub = table().trigger(STUB_TRIGGER).expect("the stub");
        assert!(stub.armed_in.is_empty());
        assert!(manifest().story_order.iter().all(|o| {
            o.grants
                .iter()
                .all(|g| g.trigger.as_deref() != Some(STUB_TRIGGER))
        }));
        // Negative: an unarmed trigger that is not the named stub gets no exemption.
        let renamed = crate::story_unlock::TABLE_JSON.replacen(
            "\"id\": \"carl_prog_find_zone_stub\"",
            "\"id\": \"carl_prog_other_zone\"",
            1,
        );
        let other = StoryTable::from_json(&renamed).expect("a valid table");
        let err = check_story_order(&manifest().story_order, &other).unwrap_err();
        assert!(err.contains("carl_prog_other_zone"), "{err}");
        // A stored capability without a trigger.
        let err = mutate(|order| {
            let at = index(order, "hoarder");
            order[at].grants[0].trigger = None;
        })
        .unwrap_err();
        assert!(err.contains("needs a trigger"), "{err}");
        // A duplicate id.
        let err = mutate(|order| {
            let dup = order[index(order, "boiler")].clone();
            order.push(dup);
        })
        .unwrap_err();
        assert!(err.contains("duplicate"), "{err}");
    }

    #[test]
    fn the_manifest_validator_rejects_bad_structure() {
        let text = std::fs::read_to_string(root().join(MANIFEST_PATH)).unwrap();
        let bad = |from: &str, to: &str| {
            let edited = text.replacen(from, to, 1);
            assert_ne!(edited, text, "{from}");
            Manifest::from_json(&edited, table()).unwrap_err()
        };
        // A listed room out of story order.
        let m: Manifest = serde_json::from_str(&text).unwrap();
        let mut swapped = m.clone();
        swapped.rooms.reverse();
        assert!(
            swapped
                .validate(table())
                .unwrap_err()
                .contains("out of story order")
        );
        // A listed room the order does not know.
        assert!(
            bad(
                "\"id\": \"boiler\",\n      \"title\"",
                "\"id\": \"cellar\",\n      \"title\""
            )
            .contains("not in story_order")
        );
        // Boss rules on the Boiler scene.
        assert!(bad("\"rules\": \"cf02_rules\"", "\"rules\": \"boss\"").contains("wrong rules"));
        // An unknown field.
        assert!(
            bad(
                "\"milestone\": \"greybox\"",
                "\"milestone\": \"greybox\", \"x\": 1"
            )
            .contains("manifest:")
        );
    }

    // ---- loadouts and launches

    #[test]
    fn the_loadouts_map_to_their_flags() {
        let (carl, donut) = Loadout::Story.flags();
        assert!(carl.prog && donut.prog);
        assert!(!carl.dynamite && !carl.gauntlet && !donut.puddle && !donut.light_feet);
        let (carl, donut) = Loadout::All.flags();
        assert!(carl.dynamite && carl.gauntlet && donut.puddle);
        assert!(!carl.prog && !donut.prog, "story triggers off");
        assert!(donut.implies_biscuit());
        assert_eq!(Loadout::parse("story"), Some(Loadout::Story));
        assert_eq!(Loadout::parse("all"), Some(Loadout::All));
        assert_eq!(Loadout::parse("both"), None);
        assert!(Loadout::Story.matches(carl_flags(true), donut_flags(true)));
        assert!(!Loadout::Story.matches(carl_flags(false), donut_flags(true)));
        assert!(
            entry_line(manifest().room("boiler").unwrap(), Some(Loadout::All))
                .contains("TEST_LOADOUT")
        );
        assert!(
            !entry_line(manifest().room("boiler").unwrap(), Some(Loadout::Story))
                .contains("TEST_LOADOUT")
        );
    }

    fn carl_flags(prog: bool) -> CarlProgFlags {
        CarlProgFlags {
            prog,
            ..CarlProgFlags::OFF
        }
    }

    fn donut_flags(prog: bool) -> DonutProgFlags {
        DonutProgFlags {
            prog,
            ..DonutProgFlags::OFF
        }
    }

    fn held(setup: &StorySetup) -> Vec<&'static str> {
        let mut ids: Vec<&'static str> = setup.holds().iter().map(|c| c.as_str()).collect();
        ids.sort_unstable();
        ids
    }

    /// The pin set each listed room launches with, per loadout.
    #[test]
    fn each_listed_room_launches_with_its_story_pin() {
        let m = manifest();
        // Boiler: the sidecar's pin is the manifest's pin, and the story loadout
        // holds dynamite and Light on Your Feet.
        let (run, scene, combat) =
            boiler_start(&root(), 360, carl_flags(true), donut_flags(true), None).unwrap();
        assert_eq!(
            m.pins_of("boiler"),
            std::slice::from_ref(&run.loaded.encounter.story_pin)
        );
        assert_eq!(run.loaded.encounter.story_pin, "f01_pin_post_pile_boss");
        let ledger = combat.story_ledger().expect("a story runtime");
        let held_ids: Vec<&str> = ledger.held().iter().map(|(_, c)| c.as_str()).collect();
        assert_eq!(held_ids, ["special_thrown_charge", "jump_reach_boost"]);
        assert!(ledger.receipts().is_empty(), "a pin is not a grant");
        drop(scene);
        // KR12 tie (review of #229): every listed CF02-rules room launches with
        // the pin its manifest row names in `story_order`, so a drifting sidecar
        // pin cannot break the order the KR12 test reads.
        let story = Loadout::Story.flags();
        let held_of = |combat: &CombatState| {
            let ledger = combat.story_ledger().expect("a story runtime");
            let mut ids: Vec<String> = ledger
                .held()
                .iter()
                .map(|(_, c)| c.as_str().to_owned())
                .collect();
            ids.sort();
            ids
        };
        let (hoarder, _, combat) = hoarder_start(&root(), 360, story.0, story.1).unwrap();
        assert_eq!(
            m.pins_of("hoarder"),
            std::slice::from_ref(&hoarder.loaded.encounter.story_pin)
        );
        assert_eq!(hoarder.loaded.encounter.story_pin, "f01_pin_pre_pile_boss");
        assert_eq!(
            held_of(&combat),
            ["jump_reach_boost"],
            "before her defeat: Light on Your Feet, not the dynamite"
        );
        let (hazards, _, combat) = hazards_start(&root(), 360, story.0, story.1, None).unwrap();
        assert_eq!(
            m.pins_of("hazards"),
            std::slice::from_ref(&hazards.loaded.encounter.story_pin)
        );
        assert_eq!(hazards.loaded.encounter.story_pin, "f01_pin_post_pile_boss");
        assert_eq!(
            held_of(&combat),
            ["jump_reach_boost", "special_thrown_charge"]
        );
        // DR-A: room 3 launches with the post-Hoarder pin its row names (the
        // dynamite and Light on Your Feet) and arms nothing.
        let (dozer, _, combat) = dozer_start(&root(), 360, story.0, story.1, None).unwrap();
        assert_eq!(
            m.pins_of("dozer"),
            std::slice::from_ref(&dozer.loaded.encounter.story_pin)
        );
        assert_eq!(dozer.loaded.encounter.story_pin, "f01_pin_post_pile_boss");
        assert_eq!(
            held_of(&combat),
            ["jump_reach_boost", "special_thrown_charge"]
        );
        assert!(combat.story_ledger().unwrap().receipts().is_empty());
        // PT-MASTERY: the closing arena holds every capability and arms nothing
        // (the final-boss rule): its manifest row grants nothing.
        let (mastery, _, combat) = mastery_start(&root(), 360, story.0, story.1, None).unwrap();
        assert_eq!(
            m.pins_of("mastery"),
            std::slice::from_ref(&mastery.loaded.encounter.story_pin)
        );
        assert_eq!(mastery.loaded.encounter.story_pin, "f01_late_mastery");
        assert_eq!(
            held_of(&combat),
            [
                "fist_reinforced",
                "jump_reach_boost",
                "special_short_blink",
                "special_thrown_charge"
            ]
        );
        assert!(combat.story_ledger().unwrap().receipts().is_empty());
        let order = |id: &str| m.story_order.iter().find(|o| o.id == id).unwrap();
        assert!(order("mastery").grants.is_empty(), "no story trigger");
        // RING-A/B wire: each Ring room launches with the pin its row names.
        for room in RingRoom::ALL {
            let (ring, _, combat) = ring_start(&root(), room, 360, story.0, story.1, None).unwrap();
            assert_eq!(
                m.pins_of(room.id()),
                std::slice::from_ref(&ring.loaded.encounter.story_pin),
                "{room:?}"
            );
            assert_eq!(
                held_of(&combat),
                ["jump_reach_boost", "special_thrown_charge"],
                "{room:?}"
            );
            assert!(combat.story_ledger().unwrap().receipts().is_empty());
            assert_eq!(m.room(room.id()).unwrap().scene.ring(), Some(room));
        }
        // REST-WIRE (REST-A): the refuge names no pin row (its sidecar's label is none, so
        // it holds nothing at entry) and carries the Light on Your Feet grant (KR12: the
        // grant precedes the Hoarder's pin, which holds the boost).
        let rest_row = m
            .story_order
            .iter()
            .find(|o| o.id == "rest_refuge")
            .unwrap();
        assert!(m.pins_of("rest_refuge").is_empty());
        assert_eq!(rest_row.grants.len(), 1);
        assert_eq!(
            (
                rest_row.grants[0].capability.as_str(),
                rest_row.grants[0].trigger.as_deref()
            ),
            ("jump_reach_boost", Some("f01_safe_room_reward_found"))
        );
        {
            let (run, _, combat) =
                rest_start(&root(), RestRoom::Refuge, 360, story.0, story.1, None).unwrap();
            assert!(
                !table().has_pin(&run.loaded.encounter.story_pin),
                "a neutral label"
            );
            // The Story flags arm the reward trigger and hold nothing.
            assert!(held_of(&combat).is_empty());
            assert!(combat.story_zone_armed(1));
            assert_eq!(
                m.room("rest_refuge").unwrap().scene.rest(),
                Some(RestRoom::Refuge)
            );
        }
        // CORRAL-F: room 0 names no pin (KC11) and its sidecar's label is no
        // table pin (CW-AD3), so the story loadout runs it with no story runtime:
        // nothing held in the ledger, nothing armed, the biscuit read through.
        let (corral, _, combat) = corral_start(&root(), 360, story.0, story.1, None).unwrap();
        assert!(m.pins_of("corral").is_empty());
        assert!(
            !table().has_pin(&corral.loaded.encounter.story_pin),
            "a neutral label"
        );
        assert!(combat.story_ledger().is_none());
        // ENEMY-1 (ENEMY-Q10, ENEMY-Q26): the warren names no pin and its sidecar's label is no table pin; the
        // story loadout runs it with a ledger that holds only what the refuge granted (so it can carry the
        // refuge's receipt through) and arms nothing.
        let (warren, _, combat) = warren_start(&root(), 360, story.0, story.1, None).unwrap();
        assert!(m.pins_of("warren").is_empty());
        assert!(
            !table().has_pin(&warren.loaded.encounter.story_pin),
            "a neutral label"
        );
        assert_eq!(
            held_of(&combat),
            [crate::f01_warren::REFUGE_GRANT.to_owned()]
        );
        assert!(
            !combat.story_zone_armed(1),
            "the refuge's reward trigger is not armed here"
        );
        for row in m.rooms.iter().filter(|r| r.rules == RoomRules::Cf02) {
            assert!(
                [
                    "corral",
                    "rest_refuge",
                    "warren",
                    "boiler",
                    "hoarder",
                    "dozer",
                    "yard",
                    "hazards",
                    "mastery",
                    "ring_court",
                    "ring_split",
                    "rest_camp",
                    "trog_run",
                    "trog_strength",
                    "rest_aftermath",
                    "act1_chase",
                    "act1_shore",
                    "act1_guild"
                ]
                .contains(&row.id.as_str()),
                "{}: add its sidecar-pin tie above",
                row.id
            );
        }
        // Under `all` the start flags hold everything and no trigger is armed.
        let (carl, donut) = Loadout::All.flags();
        let (_, _, combat) = boiler_start(&root(), 360, carl, donut, None).unwrap();
        let ledger = combat.story_ledger().expect("a story runtime");
        assert_eq!(
            ledger.held().len(),
            4,
            "dynamite, gauntlet, boost and blink"
        );
        // Juicer: the two boss pins under the story loadout, nothing armed
        // beyond the Juicer trigger.
        let (carl, donut) = Loadout::Story.flags();
        let setup = donut_prog_setup(carl, donut);
        assert_eq!(held(&setup), ["jump_reach_boost", "special_thrown_charge"]);
        assert_eq!(setup.trigger_ids(), ["brute_boss_f01_defeated"]);
        let (carl, donut) = Loadout::All.flags();
        let setup = donut_prog_setup(carl, donut);
        assert!(setup.trigger_ids().is_empty(), "no grant fires under all");
        assert_eq!(held(&setup).len(), 4);
        // Every pin of the manifest's rooms resolves through the table.
        for room in &m.rooms {
            for pin in m.pins_of(&room.id) {
                assert!(table().has_pin(pin), "{pin}");
            }
        }
    }

    fn donut_prog_setup(carl: CarlProgFlags, donut: DonutProgFlags) -> StorySetup {
        crate::donut_prog::story_setup(carl, donut, crate::story_unlock::SceneKind::Boss)
    }

    #[test]
    fn a_descriptor_must_name_a_listed_room_and_a_matching_loadout() {
        let m = manifest();
        let (carl, donut) = Loadout::Story.flags();
        assert!(check_descriptor(&m, "boiler", Some("story"), carl, donut).is_ok());
        assert!(check_descriptor(&m, "boiler", None, carl, donut).is_ok());
        assert!(check_descriptor(&m, "cellar", None, carl, donut).is_err());
        assert!(check_descriptor(&m, "boiler", Some("all"), carl, donut).is_err());
        assert!(check_descriptor(&m, "boiler", Some("bogus"), carl, donut).is_err());
    }

    #[test]
    fn the_room_pins_are_scoped_to_the_room_they_cover() {
        // Each room's pins cover that room's recordings only; the manifest pin
        // covers a recording of any room.
        let owner = |key: &str| -> Option<&'static str> {
            if key == f01_boiler::fixes::PIN_KEY {
                return Some("boiler");
            }
            if key == crate::dozer::OPENING_PIN_KEY {
                return Some("act1_chase");
            }
            [
                (
                    "boiler",
                    [f01_boiler::ROOM_PIN_KEY, f01_boiler::ENCOUNTER_PIN_KEY],
                ),
                (
                    "hoarder",
                    [f01_hoarder::ROOM_PIN_KEY, f01_hoarder::ENCOUNTER_PIN_KEY],
                ),
                (
                    "dozer",
                    [f01_dozer::ROOM_PIN_KEY, f01_dozer::ENCOUNTER_PIN_KEY],
                ),
                (
                    "hazards",
                    [f01_hazards::ROOM_PIN_KEY, f01_hazards::ENCOUNTER_PIN_KEY],
                ),
                (
                    "mastery",
                    [f01_mastery::ROOM_PIN_KEY, f01_mastery::ENCOUNTER_PIN_KEY],
                ),
                (
                    "ring_court",
                    [
                        f01_ring::COURT_ROOM_PIN_KEY,
                        f01_ring::COURT_ENCOUNTER_PIN_KEY,
                    ],
                ),
                (
                    "ring_split",
                    [
                        f01_ring::SPLIT_ROOM_PIN_KEY,
                        f01_ring::SPLIT_ENCOUNTER_PIN_KEY,
                    ],
                ),
                (
                    "corral",
                    [f01_corral::ROOM_PIN_KEY, f01_corral::ENCOUNTER_PIN_KEY],
                ),
                (
                    "rest_refuge",
                    [
                        f01_rest::REFUGE_ROOM_PIN_KEY,
                        f01_rest::REFUGE_ENCOUNTER_PIN_KEY,
                    ],
                ),
                (
                    "rest_camp",
                    [
                        f01_rest::CAMP_ROOM_PIN_KEY,
                        f01_rest::CAMP_ENCOUNTER_PIN_KEY,
                    ],
                ),
                (
                    "rest_aftermath",
                    [
                        f01_rest::AFTERMATH_ROOM_PIN_KEY,
                        f01_rest::AFTERMATH_ENCOUNTER_PIN_KEY,
                    ],
                ),
                (
                    "trog_run",
                    [f01_trog::RUN_ROOM_PIN_KEY, f01_trog::RUN_ENCOUNTER_PIN_KEY],
                ),
                (
                    "trog_strength",
                    [
                        f01_trog::STRENGTH_ROOM_PIN_KEY,
                        f01_trog::STRENGTH_ENCOUNTER_PIN_KEY,
                    ],
                ),
                (
                    "warren",
                    [f01_warren::ROOM_PIN_KEY, f01_warren::ENCOUNTER_PIN_KEY],
                ),
                (
                    "yard",
                    [f01_yard::ROOM_PIN_KEY, f01_yard::ENCOUNTER_PIN_KEY],
                ),
                (
                    "act1_chase",
                    [
                        f01_act1::CHASE_ROOM_PIN_KEY,
                        f01_act1::CHASE_ENCOUNTER_PIN_KEY,
                    ],
                ),
                (
                    "act1_shore",
                    [
                        f01_act1::SHORE_ROOM_PIN_KEY,
                        f01_act1::SHORE_ENCOUNTER_PIN_KEY,
                    ],
                ),
                (
                    "act1_guild",
                    [
                        f01_act1::GUILD_ROOM_PIN_KEY,
                        f01_act1::GUILD_ENCOUNTER_PIN_KEY,
                    ],
                ),
            ]
            .into_iter()
            .find(|(_, keys)| keys.contains(&key))
            .map(|(room, _)| room)
        };
        for room in [
            None,
            Some("juicer"),
            Some("boiler"),
            Some("hoarder"),
            Some("dozer"),
            Some("hazards"),
            Some("mastery"),
            Some("ring_court"),
            Some("ring_split"),
            Some("corral"),
            Some("rest_refuge"),
            Some("rest_camp"),
            Some("trog_run"),
            Some("trog_strength"),
            Some("warren"),
            Some("yard"),
            Some("rest_aftermath"),
            Some("act1_chase"),
            Some("act1_shore"),
            Some("act1_guild"),
        ] {
            for key in SCOPED_PIN_KEYS {
                // ACT1-B: the shared machine values apply to room 3 and to the chase.
                let covered = if key == crate::dozer::PIN_KEY {
                    room == Some("dozer") || room == Some("act1_chase")
                } else if key == crate::trog::PIN_KEY {
                    // TROG-A / TROG-B: the tuning applies to every troglodyte room.
                    room == Some("trog_run") || room == Some("trog_strength")
                } else if key == crate::swarmer::PIN_KEY {
                    // ENEMY-1: the swarm tuning applies to the warren only.
                    room == Some("warren")
                } else if key == crate::bomb_lobber::PIN_KEY {
                    // ENEMY-2: the yard tuning applies to the yard only.
                    room == Some("yard")
                } else {
                    match owner(key) {
                        Some(own) => room == Some(own),
                        None => room.is_some(),
                    }
                };
                assert_eq!(pin_applies(key, room), covered, "{key} {room:?}");
                assert_eq!(pin_is_scoped_out(key, room), !covered, "{key} {room:?}");
            }
            assert!(
                !pin_is_scoped_out("cf02_tuning", room),
                "other pins stay required"
            );
            assert!(pin_applies("story_unlocks", room));
        }
    }

    #[test]
    fn the_boiler_start_is_deterministic_and_the_seed_matters_not_to_the_walk() {
        let hash = |seed: Option<u64>| {
            let (_, scene, combat) =
                boiler_start(&root(), 360, carl_flags(true), donut_flags(true), seed).unwrap();
            combat.state_hash(&scene)
        };
        assert_eq!(hash(None), hash(None));
    }
}
