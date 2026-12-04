//! CAMPAIGN-SAVE-01 (ADR-0013): the one-slot, versioned campaign save.
//!
//! Bevy-free and outside the simulation. A save is a **transport for the carries the
//! relaunch chain already has** (`--f01-carry`, `--f01-rewards`, `--f01-run-tally`,
//! `--f01-audience`, plus the allowlisted gameplay flags), never a new input: loading
//! one builds the argument list a relaunch would have built ([`launch_args`]) and the
//! room starts as any relaunched room does. The file, its path, its timestamps and its
//! content-hash block never enter any hash.
//!
//! - **Schema v1** ([`CampaignSave`]): `content` (diagnostic hashes), `position`
//!   (`room_entry` of the next room, or `floor_complete`), `campaign` (the story ledger
//!   and the archived floors, the parts that survive a floor), `floor` (everything
//!   floor-scoped: the reward snapshot, the tally, the audience carry) and
//!   `gameplay_flags` (the allowlist of sim-affecting launch flags). Every struct denies
//!   unknown fields; the file holds no absolute path, user name or host name.
//! - **Floor-scoped fields are table rows** ([`FLOOR_FIELDS`]): a field that must not
//!   outlive its floor adds one row (its name, how it resets, how a test recognises the
//!   reset), and [`cross_floor`] and its property test pick it up.
//! - **Versioning:** integer `version`; migrations are chained pure steps
//!   ([`MIGRATIONS`], none yet: v1 is the first format); a newer version is refused
//!   ([`SaveError::Newer`]) and never overwritten without a `slot0.v<N>.bak` backup.
//! - **Location:** one slot, `slot0.json`, in `$XDG_DATA_HOME/dungeon-floorbreak/saves/`
//!   (fallback `$HOME/.local/share/dungeon-floorbreak/saves/`); `--save-dir` overrides.
//!   Writes are atomic (`slot0.json.tmp`, flush, sync, rename); a new run first moves an
//!   existing slot to `slot0.prev.json` ([`write_slot`]).
//!
//! Who may write is decided by the binary (`Args::save_enabled`); this module only does
//! the file I/O it is asked to do, and every test of it uses a temporary directory.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::f01_late::Manifest;
use crate::f01_run::{
    AudienceCarry, BoundaryKind, FLAG_REWARDS, RunBoundary, RunTally, check_rewards_carry,
    relaunch_argv,
};
use crate::rewards::snapshot::{RewardSnapshot, SnapshotError};
use crate::story_unlock::{LedgerSnapshot, StoryTable, UnlockLedger};

/// The `schema` field of a save.
pub const SCHEMA: &str = "floorbreak-campaign-save";
/// The version this build writes. Never reuse a number.
pub const VERSION: u32 = 1;
/// The slot file name (EXT-Q12).
pub const SLOT_FILE: &str = "slot0.json";
/// The file a slot is written to before the atomic rename.
pub const SLOT_TMP: &str = "slot0.json.tmp";
/// The one backup a new run makes of the slot it replaces.
pub const SLOT_PREV: &str = "slot0.prev.json";
/// The environment switch that disables writing (EXT-Q14): `off` disables.
pub const ENV_SAVE: &str = "FLOORBREAK_SAVE";
/// The directory under the data home.
const DIR_PARTS: [&str; 2] = ["dungeon-floorbreak", "saves"];
/// The largest save this build reads (a bound; a real save is a few kilobytes).
pub const MAX_SAVE_BYTES: usize = 256 * 1024;

/// The companion ids `--companion` accepts, as a save stores them. The binary tests
/// that each one still parses.
pub const COMPANION_IDS: [&str; 6] = [
    "off",
    "cf02_assist",
    "cf02_free",
    "cf02_free_never",
    "v0",
    "companion_v0_factual",
];
/// The loadouts `--f01-loadout` accepts.
pub const LOADOUT_IDS: [&str; 2] = ["story", "all"];

/// Why a save could not be read, written or resumed. Every message is one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// The file system refused (the OS message, no path).
    Io(String),
    /// Truncated or invalid JSON, a missing or unknown field, a bad value.
    Corrupt(String),
    /// A save of a newer format than this build knows.
    Newer(u64),
    /// The ledger names a capability this build does not know (or holds it wrongly).
    Ledger(String),
    /// `position.room` is not a listed room of the manifest.
    UnknownRoom(String),
    /// The floor snapshot is not a valid carry for the saved room.
    Rewards(String),
    /// A floor transition from a position that is not `floor_complete`.
    NotFloorComplete,
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "campaign save: {e}"),
            Self::Corrupt(e) => write!(f, "campaign save is damaged: {e}"),
            Self::Newer(v) => write!(
                f,
                "campaign save is version {v}, newer than this build reads (version {VERSION}); \
                 it is left untouched"
            ),
            Self::Ledger(e) => write!(f, "campaign save ledger: {e}"),
            Self::UnknownRoom(r) => {
                write!(f, "campaign save is in room {r:?}, which is not listed")
            }
            Self::Rewards(e) => write!(f, "campaign save floor rewards: {e}"),
            Self::NotFloorComplete => {
                write!(f, "a floor transition needs a floor_complete save")
            }
        }
    }
}

impl std::error::Error for SaveError {}

/// One line of an error text (a JSON parser may put a newline in its message).
fn one_line(text: impl std::fmt::Display) -> String {
    text.to_string()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn hex(hash: u64) -> String {
    format!("{hash:#018x}")
}

/// The diagnostic content hashes. A mismatch warns and loads anyway: content changes
/// between builds are expected during development; ids are what must resolve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Content {
    pub story_table_hash: String,
    pub rewards_tuning_hash: String,
    pub manifest_hash: String,
}

impl Content {
    /// The hashes of this build.
    pub fn current() -> Self {
        Self {
            story_table_hash: hex(crate::story_unlock::TABLE_HASH),
            rewards_tuning_hash: hex(crate::rewards::TUNING_HASH),
            manifest_hash: hex(crate::f01_late::MANIFEST_HASH),
        }
    }

    /// One warning per hash that differs from this build's.
    fn warnings(&self) -> Vec<String> {
        let now = Self::current();
        [
            ("story table", &self.story_table_hash, &now.story_table_hash),
            ("rewards tuning", &self.rewards_tuning_hash, &now.rewards_tuning_hash),
            ("room manifest", &self.manifest_hash, &now.manifest_hash),
        ]
        .into_iter()
        .filter(|(_, saved, current)| saved != current)
        .map(|(what, saved, current)| {
            format!(
                "the save was written with another {what} (saved {saved}, this build {current}); loading anyway"
            )
        })
        .collect()
    }
}

/// Where a save stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PositionKind {
    /// The start of `room`, after the room before it was cleared.
    RoomEntry,
    /// The floor is complete; `room` is the last room cleared.
    FloorComplete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub floor: String,
    pub kind: PositionKind,
    /// A manifest room id, never an index.
    pub room: String,
}

/// A finished floor, archived by [`cross_floor`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompletedFloor {
    pub floor: String,
    /// The run tally of that floor (`rooms:ticks:deaths:restarts`).
    pub tally: String,
}

/// What survives a floor: the story ledger (capabilities and receipts) and the
/// archive of finished floors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Campaign {
    /// The ledger a relaunch carries (`--f01-carry`), exactly as `f01_run::carry_for` hands it
    /// on: `null` when the relaunch carries none (the TEST LOADOUT, or a room with no story
    /// runtime). A resume passes `--f01-carry` only when this is present. Defaults to `null`
    /// when absent.
    #[serde(default)]
    pub ledger: Option<LedgerSnapshot>,
    pub floors_completed: Vec<CompletedFloor>,
}

/// Everything floor-scoped. Add a field here **and** a row to [`FLOOR_FIELDS`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FloorSection {
    /// The REW-03 floor snapshot (its own versioned JSON: the stages, the floor
    /// modifiers with their charges, the offer receipts, the seeded RNG state and the
    /// momentum), or `null` with the rewards off. Kept opaque until it is validated, so
    /// an unknown snapshot version resets only this field ([`parse`]).
    pub rewards: Option<Value>,
    /// The run tally (`--f01-run-tally`, `rooms:ticks:deaths:restarts`).
    pub tally: String,
    /// The audience carry (`--f01-audience`), or `null` while the broadcast is not live.
    pub audience: Option<String>,
}

/// The allowlist of sim-affecting launch flags a run was started with. Display, audio,
/// window and debug flags are never saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameplayFlags {
    /// `--companion <id>` when the run named one; `null` takes the run's default.
    pub companion: Option<String>,
    /// `--f01-loadout`: `story` (the story triggers, the default) or `all` (the TEST
    /// LOADOUT, which carries no ledger).
    pub loadout: String,
    /// The resolved rewards switch (`--no-rewards` opts out, ADR-0012).
    pub rewards: bool,
    /// The campaign-grant gate (rewards on and save enabled, EXT-2b). EXT-2a only
    /// stores it: nothing sets it yet, so it is always `false`.
    #[serde(default)]
    pub campaign_rewards: bool,
}

impl GameplayFlags {
    /// The flags of an ordinary run: default companion, the story loadout, rewards on.
    pub fn standard() -> Self {
        Self {
            companion: None,
            loadout: "story".to_owned(),
            rewards: true,
            campaign_rewards: false,
        }
    }

    fn validate(&self) -> Result<(), SaveError> {
        if let Some(id) = &self.companion
            && !COMPANION_IDS.contains(&id.as_str())
        {
            return Err(SaveError::Corrupt(format!(
                "gameplay_flags.companion {id:?} is not one of {}",
                COMPANION_IDS.join(", ")
            )));
        }
        if !LOADOUT_IDS.contains(&self.loadout.as_str()) {
            return Err(SaveError::Corrupt(format!(
                "gameplay_flags.loadout {:?} is not one of {}",
                self.loadout,
                LOADOUT_IDS.join(", ")
            )));
        }
        Ok(())
    }
}

/// A campaign save (schema v1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignSave {
    pub schema: String,
    pub version: u32,
    pub content: Content,
    pub position: Position,
    pub campaign: Campaign,
    pub floor: FloorSection,
    pub gameplay_flags: GameplayFlags,
}

/// One floor-scoped field: how it resets at a floor transition and how a test
/// recognises that it did. **A new floor-scoped field (the sponsor state of EXT-3,
/// pending receipts, supplies, notoriety) is one row here**, plus its member of
/// [`FloorSection`]; [`cross_floor`] and the property test need no other change.
pub struct FloorField {
    /// The field's name in the file.
    pub name: &'static str,
    /// Reset the field for a floor that starts now (`next_floor` is its id).
    pub reset: fn(&mut FloorSection, &GameplayFlags, &str),
    /// Whether the field holds a fresh floor's value (what `reset` leaves).
    pub is_reset: fn(&FloorSection, &GameplayFlags, &str) -> bool,
}

/// The floor-scoped rows of schema v1. The reward snapshot carries the floor
/// modifiers, the offers and the momentum, so one row drops all three.
pub const FLOOR_FIELDS: &[FloorField] = &[
    FloorField {
        name: "rewards",
        reset: |floor, flags, next| {
            floor.rewards = flags.rewards.then(|| fresh_rewards(next));
        },
        is_reset: |floor, flags, next| floor.rewards == flags.rewards.then(|| fresh_rewards(next)),
    },
    FloorField {
        name: "tally",
        reset: |floor, _, _| floor.tally = RunTally::default().to_arg(),
        is_reset: |floor, _, _| floor.tally == RunTally::default().to_arg(),
    },
    FloorField {
        name: "audience",
        reset: |floor, _, _| floor.audience = None,
        is_reset: |floor, _, _| floor.audience.is_none(),
    },
];

fn fresh_rewards(floor: &str) -> Value {
    serde_json::to_value(RewardSnapshot::fresh(floor)).expect("a reward snapshot serializes")
}

impl CampaignSave {
    /// The save of a run boundary (what the relaunch chain hands on), with the run's
    /// gameplay flags. The floor id is Floor 1's (the only floor).
    pub fn at_boundary(boundary: &RunBoundary, flags: GameplayFlags) -> Self {
        Self {
            schema: SCHEMA.to_owned(),
            version: VERSION,
            content: Content::current(),
            position: Position {
                floor: crate::rewards::stage::FLOOR_F01.to_owned(),
                kind: match boundary.kind {
                    BoundaryKind::RoomEntry => PositionKind::RoomEntry,
                    BoundaryKind::FloorComplete => PositionKind::FloorComplete,
                },
                room: boundary.room.clone(),
            },
            campaign: Campaign {
                ledger: boundary.ledger.clone(),
                floors_completed: Vec::new(),
            },
            floor: FloorSection {
                rewards: boundary
                    .rewards
                    .as_ref()
                    .map(|r| serde_json::to_value(r).expect("a reward snapshot serializes")),
                tally: boundary.tally.to_arg(),
                audience: boundary.audience.map(AudienceCarry::to_arg),
            },
            gameplay_flags: flags,
        }
    }

    /// The same save with the floor card choice applied (the floor-card offer is
    /// resolved after the boundary is known).
    #[must_use]
    pub fn with_rewards(mut self, rewards: &RewardSnapshot) -> Self {
        self.floor.rewards =
            Some(serde_json::to_value(rewards).expect("a reward snapshot serializes"));
        self
    }

    /// The text of the file: pretty JSON with a trailing newline.
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("a save serializes");
        text.push('\n');
        text
    }

    /// The floor's reward snapshot, strictly decoded (the offer receipts replay from
    /// the floor seed), or `None` with the rewards off.
    pub fn reward_snapshot(&self) -> Result<Option<RewardSnapshot>, SaveError> {
        match &self.floor.rewards {
            None => Ok(None),
            Some(value) => RewardSnapshot::decode_carry(&value.to_string())
                .map(Some)
                .map_err(|e| SaveError::Rewards(one_line(e))),
        }
    }

    /// The saved run tally.
    pub fn tally(&self) -> Result<RunTally, SaveError> {
        RunTally::parse(&self.floor.tally).map_err(|e| SaveError::Corrupt(one_line(e)))
    }

    /// The saved audience carry.
    pub fn audience(&self) -> Result<Option<AudienceCarry>, SaveError> {
        self.floor
            .audience
            .as_deref()
            .map(AudienceCarry::parse)
            .transpose()
            .map_err(|e| SaveError::Corrupt(one_line(e)))
    }

    /// Everything a resume checks against the room manifest: the room is listed, and
    /// the floor snapshot is a valid carry into it (the exact rooms before it, in
    /// order). A `floor_complete` save only needs its room listed.
    pub fn check_against(&self, manifest: &Manifest) -> Result<(), SaveError> {
        manifest
            .room(&self.position.room)
            .map_err(|_| SaveError::UnknownRoom(self.position.room.clone()))?;
        if let Some(snapshot) = self.reward_snapshot()?
            && self.position.kind == PositionKind::RoomEntry
        {
            check_rewards_carry(manifest, &snapshot, &self.position.room)
                .map_err(|e| SaveError::Rewards(one_line(e)))?;
        }
        Ok(())
    }
}

/// The result of reading a save: the save and the warnings to print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    pub save: CampaignSave,
    pub warnings: Vec<String>,
}

/// One migration step: the value of version `n` to the value of version `n + 1`.
pub type Migration = fn(Value) -> Result<Value, SaveError>;

/// The chained migrations: `MIGRATIONS[n - 1]` upgrades version `n` to `n + 1`.
/// Empty: version 1 is the first format. A new format adds its step here with a
/// committed example file of the old version under
/// `assets/data/gameplay/campaign_save_fixtures/` and a test.
pub const MIGRATIONS: &[Migration] = &[];

/// Upgrade `value` (an object whose `version` is `from`) to [`VERSION`].
fn migrate(mut value: Value, from: u64) -> Result<Value, SaveError> {
    let mut at = from;
    while at < u64::from(VERSION) {
        let step = usize::try_from(at - 1)
            .ok()
            .and_then(|i| MIGRATIONS.get(i))
            .ok_or_else(|| SaveError::Corrupt(format!("no migration from version {at}")))?;
        value = step(value)?;
        at += 1;
        value["version"] = Value::from(at);
    }
    Ok(value)
}

/// Parse a save: the version first (a newer one is refused by name), the migrations,
/// the strict structure, then the ids (the ledger's capabilities resolve in the story
/// table). An unknown floor-snapshot version resets only the reward state, with a
/// warning; every other fault is an error. Never panics on any input.
pub fn parse(text: &str) -> Result<Loaded, SaveError> {
    if text.len() > MAX_SAVE_BYTES {
        return Err(SaveError::Corrupt(format!(
            "{} bytes is more than the {MAX_SAVE_BYTES} a save can hold",
            text.len()
        )));
    }
    let value: Value = serde_json::from_str(text).map_err(|e| SaveError::Corrupt(one_line(e)))?;
    let version = value
        .as_object()
        .ok_or_else(|| SaveError::Corrupt("not a JSON object".to_owned()))?
        .get("version")
        .and_then(Value::as_u64)
        .ok_or_else(|| SaveError::Corrupt("missing or invalid `version`".to_owned()))?;
    if version > u64::from(VERSION) {
        return Err(SaveError::Newer(version));
    }
    if version == 0 {
        return Err(SaveError::Corrupt("`version` 0 is not a format".to_owned()));
    }
    let value = migrate(value, version)?;
    let mut save: CampaignSave =
        serde_json::from_value(value).map_err(|e| SaveError::Corrupt(one_line(e)))?;
    if save.schema != SCHEMA {
        return Err(SaveError::Corrupt(format!(
            "schema {:?} is not {SCHEMA:?}",
            save.schema
        )));
    }
    save.gameplay_flags.validate()?;
    let mut warnings = save.content.warnings();
    // The ledger: every id must resolve and belong to its hero.
    let table = StoryTable::active();
    if let Some(ledger) = &save.campaign.ledger {
        UnlockLedger::new(table, &[])
            .restore(ledger)
            .map_err(|e| SaveError::Ledger(one_line(e)))?;
        if save.gameplay_flags.loadout != "story" {
            return Err(SaveError::Corrupt(
                "campaign.ledger is set but the TEST LOADOUT carries no ledger".to_owned(),
            ));
        }
    }
    for floor in &save.campaign.floors_completed {
        RunTally::parse(&floor.tally).map_err(|e| SaveError::Corrupt(one_line(e)))?;
    }
    save.tally()?;
    save.audience()?;
    if save.position.floor != crate::rewards::stage::FLOOR_F01 {
        return Err(SaveError::Corrupt(format!(
            "position.floor {:?} is not a floor of this build",
            save.position.floor
        )));
    }
    // The floor snapshot is decoded by `RewardSnapshot::decode_carry`, which owns the format
    // version, its migration and the offer replay. Only its unknown-version error resets this
    // field (the player resumes at the saved room with an empty floor reward state; the
    // campaign ledger, the tally and the audience carry are kept). Any other decode error is a
    // damaged save and refuses.
    if let Some(rewards) = &save.floor.rewards {
        match RewardSnapshot::decode_carry(&rewards.to_string()) {
            Ok(_) => {}
            Err(SnapshotError::Version { found, expected }) => {
                warnings.push(format!(
                    "the floor reward state is version {found} (this build reads version \
                     {expected}); resuming with an empty floor reward state"
                ));
                save.floor.rewards = Some(fresh_rewards(&save.position.floor));
            }
            Err(error) => return Err(SaveError::Rewards(one_line(error))),
        }
    }
    if save.gameplay_flags.rewards != save.floor.rewards.is_some() {
        return Err(SaveError::Corrupt(
            "gameplay_flags.rewards and floor.rewards disagree".to_owned(),
        ));
    }
    Ok(Loaded { save, warnings })
}

/// The floor transition (ADR-0013 item 7): from a `floor_complete` save to the first
/// room entry of `next_floor`.
///
/// - **Kept:** the whole campaign ledger, and `floors_completed` with the finished floor
///   appended (its tally archived).
/// - **Dropped:** every row of [`FLOOR_FIELDS`] (the floor modifiers, the momentum, the
///   offers, the audience carry and the tally; EXT-3 keeps the sponsor state inside the reward snapshot, so it is dropped with it).
///
/// Pure: the save that came in is not modified.
pub fn cross_floor(
    save: &CampaignSave,
    next_floor: &str,
    first_room: &str,
) -> Result<CampaignSave, SaveError> {
    if save.position.kind != PositionKind::FloorComplete {
        return Err(SaveError::NotFloorComplete);
    }
    let mut next = save.clone();
    next.campaign.floors_completed.push(CompletedFloor {
        floor: save.position.floor.clone(),
        tally: save.floor.tally.clone(),
    });
    for field in FLOOR_FIELDS {
        (field.reset)(&mut next.floor, &next.gameplay_flags, next_floor);
    }
    next.position = Position {
        floor: next_floor.to_owned(),
        kind: PositionKind::RoomEntry,
        room: first_room.to_owned(),
    };
    Ok(next)
}

/// A flag of the command line that a save's gameplay flags own.
fn owned_flag(argv: &[String], at: usize) -> Option<(&'static str, usize)> {
    // `(name, tokens consumed)`
    match argv[at].as_str() {
        "--companion" => Some(("companion", 2)),
        "--f01-loadout" => Some(("loadout", 2)),
        "--no-rewards" => Some(("rewards", 1)),
        "--rewards" => {
            let has_value = argv
                .get(at + 1)
                .is_some_and(|v| matches!(v.as_str(), "on" | "off" | "true" | "false" | "1" | "0"));
            Some(("rewards", if has_value { 2 } else { 1 }))
        }
        other if other.starts_with("--rewards=") => Some(("rewards", 1)),
        _ => None,
    }
}

/// The argument list `--continue` launches: `argv` (the first launch's own, program
/// name first) with its run flags replaced by the save's, exactly as [`relaunch_argv`]
/// builds a relaunch for `position.room`, followed by the saved gameplay flags. A gameplay
/// flag on the command line is dropped (the saved value wins) and reported in the
/// returned warnings. `floor_complete` has no room to launch: the caller shows the
/// floor-end facts instead ([`floor_complete_lines`]).
pub fn launch_args(
    save: &CampaignSave,
    argv: &[String],
) -> Result<(Vec<String>, Vec<String>), SaveError> {
    let mut warnings = Vec::new();
    let mut kept = Vec::with_capacity(argv.len());
    let mut at = 0;
    while at < argv.len() {
        if at > 0
            && let Some((name, used)) = owned_flag(argv, at)
        {
            warnings.push(format!(
                "{} is ignored: the saved run's {name} wins",
                argv[at..(at + used).min(argv.len())].join(" ")
            ));
            at += used;
            continue;
        }
        kept.push(argv[at].clone());
        at += 1;
    }
    let tally = save.tally()?;
    let audience = save.audience()?;
    let flags = &save.gameplay_flags;
    let story = flags.loadout == "story";
    let mut out = relaunch_argv(
        &kept,
        &save.position.room,
        save.campaign.ledger.as_ref(),
        tally,
        audience,
    );
    if let Some(snapshot) = save.reward_snapshot()? {
        out.extend([FLAG_REWARDS.to_owned(), snapshot.encode_carry()]);
    }
    if let Some(companion) = &flags.companion {
        out.extend(["--companion".to_owned(), companion.clone()]);
    }
    if !story {
        out.extend(["--f01-loadout".to_owned(), flags.loadout.clone()]);
    }
    out.push(if flags.rewards {
        "--rewards=on".to_owned()
    } else {
        "--no-rewards".to_owned()
    });
    Ok((out, warnings))
}

/// The facts a `floor_complete` save shows on `--continue`: no room is launched (the
/// floor-end panel is drawn over the room that was just played), so the saved run
/// summary is printed. Facts only, as the panel states them.
pub fn floor_complete_lines(
    save: &CampaignSave,
    manifest: &Manifest,
) -> Result<Vec<String>, SaveError> {
    let tally = save.tally()?;
    let mut lines = vec![
        "FLOOR 1 CLEARED (saved)".to_owned(),
        format!(
            "run total: {} of {} listed rooms, {} ticks, deaths {}, restarts {}",
            tally.rooms,
            manifest.rooms.len(),
            tally.ticks,
            tally.deaths,
            tally.restarts
        ),
    ];
    for hero in [0u8, 1] {
        let caps: Vec<&str> = save
            .campaign
            .ledger
            .iter()
            .flat_map(|ledger| ledger.held.iter())
            .filter(|h| h.hero == hero)
            .map(|h| h.capability.as_str())
            .collect();
        lines.push(format!(
            "{} holds: {}",
            crate::f01_run::hero_name(hero),
            if caps.is_empty() {
                "nothing stored".to_owned()
            } else {
                caps.join(", ")
            }
        ));
    }
    lines.push("Facts only: no score, no rating. There is no next floor yet.".to_owned());
    Ok(lines)
}

/// The save directory from the environment values (`XDG_DATA_HOME`, then
/// `HOME/.local/share`). An empty or relative value is ignored, per the XDG rule.
pub fn dir_from(xdg_data_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let absolute = |v: Option<OsString>| {
        v.map(PathBuf::from)
            .filter(|p| p.is_absolute() && !p.as_os_str().is_empty())
    };
    let base =
        absolute(xdg_data_home).or_else(|| absolute(home).map(|h| h.join(".local/share")))?;
    Some(DIR_PARTS.iter().fold(base, |p, part| p.join(part)))
}

/// The default save directory of this process.
pub fn default_dir() -> Option<PathBuf> {
    dir_from(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"))
}

/// Whether the `FLOORBREAK_SAVE` value disables writing.
pub fn env_disables(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.eq_ignore_ascii_case("off"))
}

fn io_error(e: std::io::Error) -> SaveError {
    SaveError::Io(one_line(e))
}

/// Read the slot of `dir`: `Ok(None)` when there is none, an error when it cannot be
/// used (the file is left as it is).
pub fn read_slot(dir: &Path) -> Result<Option<Loaded>, SaveError> {
    let path = dir.join(SLOT_FILE);
    let meta = match std::fs::metadata(&path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_error(e)),
    };
    if meta.len() > MAX_SAVE_BYTES as u64 {
        return Err(SaveError::Corrupt(format!(
            "{} bytes is more than the {MAX_SAVE_BYTES} a save can hold",
            meta.len()
        )));
    }
    let bytes = std::fs::read(&path).map_err(io_error)?;
    let text = String::from_utf8(bytes)
        .map_err(|_| SaveError::Corrupt("not valid UTF-8 text".to_owned()))?;
    parse(&text).map(Some)
}

/// The version of a file on disk when it is a newer one than this build reads.
fn newer_version_of(path: &Path) -> Option<u64> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value
        .get("version")
        .and_then(Value::as_u64)
        .filter(|v| *v > u64::from(VERSION))
}

/// Write `save` as the slot of `dir`, atomically (`slot0.json.tmp`, flush, sync,
/// rename). A slot of a **newer** version is first renamed to `slot0.v<N>.bak`, so it is
/// never overwritten; when `new_run`, an existing slot is first renamed to
/// `slot0.prev.json` (one backup, replaced by the next new run).
pub fn write_slot(dir: &Path, save: &CampaignSave, new_run: bool) -> Result<(), SaveError> {
    std::fs::create_dir_all(dir).map_err(io_error)?;
    let slot = dir.join(SLOT_FILE);
    if let Some(newer) = newer_version_of(&slot) {
        std::fs::rename(&slot, dir.join(format!("slot0.v{newer}.bak"))).map_err(io_error)?;
    } else if new_run && slot.exists() {
        std::fs::rename(&slot, dir.join(SLOT_PREV)).map_err(io_error)?;
    }
    let tmp = dir.join(SLOT_TMP);
    let mut file = std::fs::File::create(&tmp).map_err(io_error)?;
    file.write_all(save.to_json().as_bytes())
        .map_err(io_error)?;
    file.flush().map_err(io_error)?;
    file.sync_all().map_err(io_error)?;
    drop(file);
    std::fs::rename(&tmp, &slot).map_err(io_error)?;
    // Best effort: make the rename durable.
    if let Ok(handle) = std::fs::File::open(dir) {
        let _ = handle.sync_all();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::f01_late::Loadout;
    use crate::f01_run::stage_exit;
    use crate::rewards::cards::HumanSlots;
    use crate::rewards::notoriety::HeroNotoriety;
    use crate::rewards::stage::FLOOR_F01;
    use std::sync::OnceLock;

    const FIXTURE_DIR: &str = "assets/data/gameplay/campaign_save_fixtures";
    const FIXTURES: [&str; 4] = [
        "v1_room_entry.json",
        "v1_floor_complete.json",
        "v1_unknown_rewards_version.json",
        "v1_rewards_v2_migrates.json",
    ];

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
    }

    fn manifest() -> Manifest {
        Manifest::load(root()).unwrap()
    }

    /// A private directory under the system temp directory, removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            use std::sync::atomic::{AtomicU32, Ordering};
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let dir = std::env::temp_dir().join(format!(
                "dfb-campaign-save-{}-{}-{tag}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A real ledger: the Hoarder's defeat run, which holds the dynamite grant.
    fn ledger() -> &'static LedgerSnapshot {
        static LEDGER: OnceLock<LedgerSnapshot> = OnceLock::new();
        LEDGER.get_or_init(|| {
            crate::f01_late_fixtures::hoarder_defeat(root())
                .unwrap()
                .snapshot()
                .unwrap()
        })
    }

    fn held(ledger: &LedgerSnapshot) -> Vec<(u8, String)> {
        ledger
            .held
            .iter()
            .map(|h| (h.hero, h.capability.clone()))
            .collect()
    }

    /// The reward state after the first `rooms` listed rooms were cleared in run order,
    /// each offering room's first card taken (the scripted policy of REW-Q9).
    fn walked(manifest: &Manifest, rooms: usize, ledger: &LedgerSnapshot) -> RewardSnapshot {
        let mut snap = RewardSnapshot::fresh(FLOOR_F01);
        for (i, row) in manifest.rooms.iter().take(rooms).enumerate() {
            // The room's elapsed ticks stamp any sponsor receipt the clear mints.
            let tick = 600 + 60 * i as u64;
            let exit = stage_exit(&snap, &row.id, &held(ledger), HumanSlots::SOLO, tick).unwrap();
            snap = match exit.prompt {
                Some(prompt) if i + 1 < manifest.rooms.len() => {
                    prompt.resolve(&prompt.first_card()).unwrap()
                }
                _ => exit.after,
            };
        }
        snap
    }

    fn boundary(manifest: &Manifest, room: &str, kind: BoundaryKind) -> RunBoundary {
        let at = manifest.rooms.iter().position(|r| r.id == room).unwrap();
        let cleared = match kind {
            BoundaryKind::RoomEntry => at,
            BoundaryKind::FloorComplete => at + 1,
        };
        RunBoundary {
            kind,
            room: room.to_owned(),
            ledger: Some(ledger().clone()),
            tally: RunTally {
                rooms: cleared as u32,
                ticks: 3_600 * cleared as u64 + 17,
                deaths: 1,
                restarts: 2,
            },
            audience: Some(AudienceCarry::from_counts([(4_200, 5_100), (3_900, 4_400)])),
            rewards: Some(walked(manifest, cleared, ledger())),
        }
    }

    /// The committed examples are written by an earlier build: a fixed content block.
    fn fixed(mut save: CampaignSave) -> CampaignSave {
        save.content = Content {
            story_table_hash: "0xe4357df1a2020495".to_owned(),
            rewards_tuning_hash: "0x0a50f98522949411".to_owned(),
            manifest_hash: "0x5d73ab8438b3879c".to_owned(),
        };
        save
    }

    fn fixture_room_entry() -> CampaignSave {
        let m = manifest();
        fixed(CampaignSave::at_boundary(
            &boundary(&m, "rest_camp", BoundaryKind::RoomEntry),
            GameplayFlags::standard(),
        ))
    }

    fn fixture_floor_complete() -> CampaignSave {
        let m = manifest();
        fixed(CampaignSave::at_boundary(
            &boundary(&m, "bos", BoundaryKind::FloorComplete),
            GameplayFlags::standard(),
        ))
    }

    fn fixture_unknown_rewards_version() -> CampaignSave {
        let mut save = fixture_room_entry();
        save.floor.rewards = Some(serde_json::json!({
            "version": 99,
            "rules": 7,
            "floor": "f01",
            "a_field_of_a_later_build": [1, 2, 3]
        }));
        save
    }

    /// A save written before EXT-3: the room-entry example with its floor snapshot in the
    /// rewards version 2 shape (no `sponsor` field, lifetime rules 2). It loads through the
    /// carry migration, with the sponsor state filled empty.
    fn fixture_rewards_v2() -> CampaignSave {
        let mut save = fixture_room_entry();
        let mut rewards = save.floor.rewards.take().expect("the example has rewards");
        let object = rewards.as_object_mut().unwrap();
        assert!(object.remove("sponsor").is_some());
        object.insert("version".to_owned(), 2.into());
        object.insert("rules".to_owned(), 2.into());
        save.floor.rewards = Some(rewards);
        save
    }

    /// The committed example saves are exactly what this generator writes. With
    /// `CAMPAIGN_SAVE_WRITE_FIXTURES=1` the test rewrites them (the only way they change).
    #[test]
    fn the_committed_example_saves_are_current() {
        let generated = [
            (FIXTURES[0], fixture_room_entry()),
            (FIXTURES[1], fixture_floor_complete()),
            (FIXTURES[2], fixture_unknown_rewards_version()),
            (FIXTURES[3], fixture_rewards_v2()),
        ];
        for (name, save) in generated {
            let path = root().join(FIXTURE_DIR).join(name);
            if std::env::var_os("CAMPAIGN_SAVE_WRITE_FIXTURES").is_some() {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, save.to_json()).unwrap();
            }
            let committed = std::fs::read_to_string(&path).unwrap_or_default();
            assert_eq!(committed, save.to_json(), "{name} is out of date");
        }
    }

    fn committed(name: &str) -> Loaded {
        let text = std::fs::read_to_string(root().join(FIXTURE_DIR).join(name)).unwrap();
        parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    #[test]
    fn the_committed_v1_examples_load_and_resume() {
        let m = manifest();
        let entry = committed("v1_room_entry.json");
        assert_eq!(entry.save.position.kind, PositionKind::RoomEntry);
        assert_eq!(entry.save.position.room, "rest_camp");
        entry.save.check_against(&m).unwrap();
        assert!(entry.save.reward_snapshot().unwrap().is_some());
        let done = committed("v1_floor_complete.json");
        assert_eq!(done.save.position.kind, PositionKind::FloorComplete);
        done.save.check_against(&m).unwrap();
        assert!(!floor_complete_lines(&done.save, &m).unwrap().is_empty());
        // An unknown floor snapshot version resets only the floor reward state: the
        // campaign ledger, the tally and the audience are the room-entry example's.
        let reset = committed("v1_unknown_rewards_version.json");
        assert!(
            reset.warnings.iter().any(|w| w.contains("version 99")),
            "{:?}",
            reset.warnings
        );
        assert_eq!(reset.save.campaign, entry.save.campaign);
        assert_eq!(reset.save.floor.tally, entry.save.floor.tally);
        assert_eq!(reset.save.floor.audience, entry.save.floor.audience);
        let fresh = reset.save.reward_snapshot().unwrap().unwrap();
        assert!(fresh.stages.is_empty() && fresh.offers.is_empty() && fresh.modifiers.is_empty());
        reset.save.check_against(&m).unwrap();
        let (argv, _) = launch_args(&reset.save, &["floor01_scene".to_owned()]).unwrap();
        assert!(argv.iter().any(|a| a == "rest_camp"));
    }

    /// A save written under rewards version 2 (before EXT-3) migrates through
    /// `RewardSnapshot::decode_carry`: the floor modifiers, the offers and the stages are
    /// kept, the sponsor state is empty, and nothing is reset or warned about.
    #[test]
    fn a_version_2_reward_snapshot_migrates_and_keeps_its_floor_modifiers() {
        let m = manifest();
        let v2 = committed("v1_rewards_v2_migrates.json");
        // The only warning is the content block's (the example names an older rewards
        // tuning); the floor reward state is not reset.
        assert!(
            v2.warnings.iter().all(|w| w.contains("rewards tuning")),
            "{:?}",
            v2.warnings
        );
        let text = v2.save.floor.rewards.as_ref().unwrap().to_string();
        assert!(text.contains("\"version\":2") && !text.contains("sponsor"));
        v2.save.check_against(&m).unwrap();
        let migrated = v2.save.reward_snapshot().unwrap().unwrap();
        assert_eq!(migrated.version, crate::rewards::snapshot::SNAPSHOT_VERSION);
        assert!(migrated.sponsor.is_fresh());
        assert!(
            !migrated.modifiers.is_empty() && !migrated.offers.is_empty(),
            "the example holds cards, so a reset would show"
        );
        // Exactly the version 3 example's floor state.
        let current = committed("v1_room_entry.json")
            .save
            .reward_snapshot()
            .unwrap()
            .unwrap();
        assert_eq!(migrated, current);
        // The resumed launch carries the same floor snapshot a version 3 save carries.
        assert_eq!(
            launch_args(&v2.save, &["floor01_scene".to_owned()])
                .unwrap()
                .0,
            launch_args(
                &committed("v1_room_entry.json").save,
                &["floor01_scene".to_owned()]
            )
            .unwrap()
            .0
        );
    }

    /// The `story_capability` path (REW-07, no live row on Floor 1): a capability a sponsor
    /// granted carries the receipt source `sponsor:<receipt>`. A save holding it round-trips
    /// byte for byte, resolves against the story table, survives the floor transition and
    /// resumes with the capability held.
    #[test]
    fn a_sponsor_granted_capability_round_trips_through_the_save() {
        use crate::story_unlock::Storage;
        let m = manifest();
        let table = StoryTable::active();
        let row = table
            .capabilities
            .iter()
            .find(|c| c.storage == Storage::Ledger)
            .expect("the story table stores a ledger capability");
        let mut live = UnlockLedger::new(table, &[]);
        let receipt =
            crate::rewards::stage::ClearReceipt::of_sponsor(FLOOR_F01, row.hero, "n3_fixture");
        let granted =
            crate::rewards::sponsor::grant_story_capability(&mut live, &row.id, receipt, 4_321)
                .expect("granted once");
        assert_eq!(granted.source, format!("sponsor:{}", receipt.hex()));
        let mut b = boundary(&m, "bos", BoundaryKind::FloorComplete);
        b.ledger = Some(live.snapshot());
        let save = CampaignSave::at_boundary(&b, GameplayFlags::standard());
        let text = save.to_json();
        let loaded = parse(&text).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.save, save);
        assert_eq!(loaded.save.to_json(), text, "byte for byte");
        loaded.save.check_against(&m).unwrap();
        let ledger = loaded.save.campaign.ledger.as_ref().unwrap();
        assert!(
            ledger
                .receipts
                .iter()
                .any(|r| r.capability == row.id && r.source == granted.source && r.tick == 4_321)
        );
        // It crosses the floor with its receipt, and the next floor's save still loads.
        let crossed = cross_floor(&loaded.save, "f02", "f02_first").unwrap();
        assert_eq!(crossed.campaign.ledger, loaded.save.campaign.ledger);
        // A restored ledger holds it (the resume path).
        let mut resumed = UnlockLedger::new(table, &[]);
        resumed.restore(ledger).unwrap();
        assert!(
            resumed
                .held()
                .iter()
                .any(|(hero, id)| *hero == row.hero && id.as_str() == row.id)
        );
        // Granting it again, after the resume, grants nothing.
        assert!(
            crate::rewards::sponsor::grant_story_capability(&mut resumed, &row.id, receipt, 9)
                .is_none()
        );
    }

    /// EXT-2b (REW-08): a ledger that holds the Counterweight strap (granted by the exit
    /// fallback in `rest_aftermath`) round-trips through the save byte for byte, resolves against the
    /// story table, survives the floor transition and a `--continue` from it keeps it: the
    /// relaunch carries the ledger with its one receipt, and the resumed ledger holds the record.
    #[test]
    fn ext_enh_a_strap_ledger_round_trips_and_continue_keeps_it() {
        use crate::story_unlock::{FIST_REINFORCED, FIST_REINFORCED_LAUNCH};
        let m = manifest();
        let table = StoryTable::active();
        let mut live = UnlockLedger::new(table, &[FIST_REINFORCED]);
        let receipt = live
            .grant(
                FIST_REINFORCED_LAUNCH,
                1_234,
                "trigger:f01_aftermath_crate_found:exit",
            )
            .expect("granted once");
        assert_eq!(receipt.hero, 0);
        assert!(
            live.grant(FIST_REINFORCED_LAUNCH, 1_300, "f01_aftermath_crate_found")
                .is_none(),
            "a second grant is refused"
        );
        let mut b = boundary(&m, "mastery", BoundaryKind::RoomEntry);
        b.ledger = Some(live.snapshot());
        let mut flags = GameplayFlags::standard();
        flags.campaign_rewards = true;
        let save = CampaignSave::at_boundary(&b, flags);
        let text = save.to_json();
        let loaded = parse(&text).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.save, save);
        assert_eq!(loaded.save.to_json(), text, "byte for byte");
        loaded.save.check_against(&m).unwrap();
        assert!(
            loaded.save.gameplay_flags.campaign_rewards,
            "the gate is stored"
        );
        let ledger = loaded.save.campaign.ledger.as_ref().unwrap();
        let strap: Vec<_> = ledger
            .receipts
            .iter()
            .filter(|r| r.capability == "fist_reinforced_launch")
            .collect();
        assert_eq!(strap.len(), 1, "exactly one receipt");
        assert_eq!(strap[0].source, "trigger:f01_aftermath_crate_found:exit");
        // The floor transition keeps the record and its receipt (`ext_enh_survives_floor`): the
        // floor-complete save of the same ledger crosses with it.
        let mut end = boundary(&m, "bos", BoundaryKind::FloorComplete);
        end.ledger = Some(live.snapshot());
        let end_save = CampaignSave::at_boundary(&end, GameplayFlags::standard());
        let crossed = cross_floor(&end_save, "f02", "f02_first").unwrap();
        assert_eq!(crossed.campaign.ledger, end_save.campaign.ledger);
        let crossed_ledger = crossed.campaign.ledger.as_ref().unwrap();
        assert!(
            crossed_ledger
                .held
                .iter()
                .any(|h| h.capability == "fist_reinforced_launch"),
            "the record is held after cross_floor"
        );
        // Written to a slot and read back, the same.
        let dir = TempDir::new("strap");
        write_slot(dir.path(), &save, false).unwrap();
        let read = read_slot(dir.path()).unwrap().expect("a slot");
        assert_eq!(read.save, save);
        // `--continue` from it: the relaunch carries the ledger (the record and its receipt) to the room.
        let argv: Vec<String> = [
            "floor01_scene",
            "--scene",
            "f01_late",
            "--f01-run",
            "--continue",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        let (next, _warnings) = launch_args(&read.save, &argv).unwrap();
        let at = next
            .iter()
            .position(|a| a == "--f01-carry")
            .expect("the relaunch carries the ledger");
        let carried: LedgerSnapshot = serde_json::from_str(&next[at + 1]).unwrap();
        let mut resumed = UnlockLedger::new(table, &[]);
        resumed.restore(&carried).unwrap();
        assert!(
            resumed
                .held()
                .iter()
                .any(|(hero, id)| *hero == 0 && *id == FIST_REINFORCED_LAUNCH)
        );
        assert_eq!(
            carried
                .receipts
                .iter()
                .filter(|r| r.capability == "fist_reinforced_launch")
                .count(),
            1
        );
        // And a re-grant after the resume grants nothing.
        assert!(
            resumed
                .grant(FIST_REINFORCED_LAUNCH, 9, "f01_aftermath_crate_found")
                .is_none()
        );
    }

    #[test]
    fn a_newer_version_is_refused_and_never_overwritten() {
        let mut value: Value = serde_json::from_str(&fixture_room_entry().to_json()).unwrap();
        value["version"] = Value::from(99);
        let text = serde_json::to_string_pretty(&value).unwrap();
        assert_eq!(parse(&text), Err(SaveError::Newer(99)));
        assert!(SaveError::Newer(99).to_string().contains("untouched"));
        let dir = TempDir::new("newer");
        std::fs::write(dir.path().join(SLOT_FILE), &text).unwrap();
        // `--continue` reads only: the file is still there, byte for byte.
        assert_eq!(read_slot(dir.path()), Err(SaveError::Newer(99)));
        assert_eq!(
            std::fs::read_to_string(dir.path().join(SLOT_FILE)).unwrap(),
            text
        );
        // A new run backs it up as slot0.v99.bak before it writes.
        write_slot(dir.path(), &fixture_room_entry(), true).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.path().join("slot0.v99.bak")).unwrap(),
            text
        );
        assert!(!dir.path().join(SLOT_PREV).exists());
        assert!(read_slot(dir.path()).unwrap().is_some());
        // Even a mid-run write never overwrites a newer file.
        std::fs::write(dir.path().join(SLOT_FILE), text.replace("99", "100")).unwrap();
        write_slot(dir.path(), &fixture_room_entry(), false).unwrap();
        assert!(dir.path().join("slot0.v100.bak").exists());
    }

    #[test]
    fn a_damaged_save_is_one_line_and_never_a_panic() {
        let good = fixture_room_entry().to_json();
        let mut cases: Vec<(&str, String)> = vec![
            ("empty", String::new()),
            ("truncated", good[..good.len() / 2].to_owned()),
            ("bad json", "{ not json at all".to_owned()),
            ("array", "[1, 2, 3]".to_owned()),
            ("no version", "{}".to_owned()),
            (
                "version 0",
                good.replace("\"version\": 1,", "\"version\": 0,"),
            ),
            (
                "not a number",
                good.replace("\"version\": 1,", "\"version\": \"one\","),
            ),
            ("wrong schema", good.replace(SCHEMA, "someone-elses-save")),
            (
                "unknown field",
                good.replacen("\"floor\": {", "\"floor\": {\n    \"extra\": 1,", 1),
            ),
            (
                "bad tally",
                good.replace("\"tally\": \"13:", "\"tally\": \"x:"),
            ),
            (
                "bad companion",
                good.replace("\"companion\": null", "\"companion\": \"nope\""),
            ),
            (
                "bad loadout",
                good.replace("\"loadout\": \"story\"", "\"loadout\": \"nope\""),
            ),
            ("binary", "\u{0}\u{1}\u{2}".to_owned()),
        ];
        let mut unknown_capability: Value = serde_json::from_str(&good).unwrap();
        unknown_capability["campaign"]["ledger"]["held"][0]["capability"] =
            Value::from("a_capability_no_build_knows");
        cases.push(("unknown capability", unknown_capability.to_string()));
        for (what, text) in cases {
            let error = parse(&text).expect_err(what);
            let line = error.to_string();
            assert!(!line.contains('\n') && !line.is_empty(), "{what}: {line:?}");
        }
        // An unlisted room is an error at resume, with the room named.
        let mut save = fixture_room_entry();
        save.position.room = "a_room_since_removed".to_owned();
        let error = save.check_against(&manifest()).unwrap_err();
        assert_eq!(
            error,
            SaveError::UnknownRoom("a_room_since_removed".to_owned())
        );
        // A floor snapshot that is not a carry into the saved room is refused.
        let mut skipped = fixture_room_entry();
        skipped.position.room = "bos".to_owned();
        assert!(matches!(
            skipped.check_against(&manifest()),
            Err(SaveError::Rewards(_))
        ));
        // The rewards switch and the snapshot must agree.
        let mut flags = fixture_room_entry();
        flags.gameplay_flags.rewards = false;
        assert!(matches!(
            parse(&flags.to_json()),
            Err(SaveError::Corrupt(_))
        ));
    }

    #[test]
    fn writes_are_atomic_and_a_new_run_keeps_one_backup() {
        let dir = TempDir::new("write");
        assert_eq!(read_slot(dir.path()), Ok(None));
        let first = fixture_room_entry();
        write_slot(dir.path(), &first, true).unwrap();
        assert!(!dir.path().join(SLOT_TMP).exists() && !dir.path().join(SLOT_PREV).exists());
        let mut second = first.clone();
        second.floor.tally = "14:60000:1:2".to_owned();
        // Later writes of the same run replace the slot and keep no backup.
        write_slot(dir.path(), &second, false).unwrap();
        assert!(!dir.path().join(SLOT_PREV).exists());
        assert_eq!(read_slot(dir.path()).unwrap().unwrap().save, second);
        // A new run moves the slot to the backup, and the next new run replaces it.
        write_slot(dir.path(), &first, true).unwrap();
        let prev = std::fs::read_to_string(dir.path().join(SLOT_PREV)).unwrap();
        assert_eq!(prev, second.to_json());
        write_slot(dir.path(), &second, true).unwrap();
        let prev = std::fs::read_to_string(dir.path().join(SLOT_PREV)).unwrap();
        assert_eq!(prev, first.to_json());
        let mut names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, [SLOT_FILE, SLOT_PREV]);
    }

    #[test]
    fn the_save_file_holds_no_path_user_or_host() {
        let dir = TempDir::new("private");
        write_slot(dir.path(), &fixture_floor_complete(), true).unwrap();
        let text = std::fs::read_to_string(dir.path().join(SLOT_FILE)).unwrap();
        let dir_text = dir.path().to_string_lossy().into_owned();
        assert!(!text.contains(&dir_text));
        let tmp = std::env::temp_dir().to_string_lossy().into_owned();
        assert!(!text.contains(&tmp) && !text.contains("/home/") && !text.contains("/tmp/"));
        for secret in [
            std::env::var("USER").ok(),
            std::env::var("LOGNAME").ok(),
            std::env::var("HOSTNAME").ok(),
            std::fs::read_to_string("/etc/hostname").ok(),
        ]
        .into_iter()
        .flatten()
        .map(|s| s.trim().to_owned())
        .filter(|s| s.len() > 3)
        {
            assert!(!text.contains(&secret), "the save names {secret:?}");
        }
    }

    /// splitmix64, for the property tests (no external RNG).
    fn next(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A random but valid ledger: a random subset of the stored capabilities, each held
    /// once with its receipt.
    fn random_ledger(state: &mut u64) -> LedgerSnapshot {
        let table = StoryTable::active();
        let mut held = Vec::new();
        let mut receipts = Vec::new();
        for row in &table.capabilities {
            if row.storage != crate::story_unlock::Storage::Ledger || next(state).is_multiple_of(2)
            {
                continue;
            }
            held.push(crate::story_unlock::SnapshotHeld {
                hero: row.hero,
                capability: row.id.clone(),
            });
            receipts.push(crate::story_unlock::SnapshotReceipt {
                hero: row.hero,
                capability: row.id.clone(),
                tick: next(state) % 100_000,
                source: format!("trigger:t{}", next(state) % 9),
            });
        }
        LedgerSnapshot {
            version: crate::story_unlock::SNAPSHOT_VERSION,
            held,
            receipts,
        }
    }

    /// `rwd_stage_to_floor_reset`: after a floor transition the floor modifiers, the
    /// momentum, the offers, the audience carry and the tally are gone, and every ledger
    /// capability and receipt remains. 256 random ledgers and floor sections.
    #[test]
    fn rwd_stage_to_floor_reset() {
        let m = manifest();
        let mut state = 0x00C0_FFEE_u64;
        for case in 0..256 {
            let ledger = random_ledger(&mut state);
            let rooms = (next(&mut state) % (m.rooms.len() as u64 + 1)) as usize;
            let mut rewards = walked(&m, rooms, &ledger);
            // Random live momentum on top: a save could be written mid-buff by a later
            // writer; the transition drops it all the same.
            rewards.momentum[0].charges = (next(&mut state) % 3) as u8;
            // A non-fresh sponsor state on top (the notoriety, and the receipts it has
            // earned at the last cleared room): the floor transition drops it with the
            // snapshot, like every other floor row (EXT-3 adds no row of its own).
            rewards.sponsor.notoriety.heroes[(next(&mut state) % 2) as usize] = HeroNotoriety {
                points: 20 + (next(&mut state) % 30) as u16,
                categories: 0b0111110,
                crossed: 0,
            };
            if let Some(last) = rewards.stages.last().map(|s| s.stage.clone()) {
                rewards
                    .sponsor
                    .mint_receipts(FLOOR_F01, &last, next(&mut state) % 10_000);
            }
            assert!(!rewards.sponsor.is_fresh(), "case {case}");
            let rewards_on = !next(&mut state).is_multiple_of(4);
            let mut save = CampaignSave::at_boundary(
                &RunBoundary {
                    kind: BoundaryKind::FloorComplete,
                    room: "bos".to_owned(),
                    ledger: Some(ledger.clone()),
                    tally: RunTally {
                        rooms: (next(&mut state) % 21) as u32,
                        ticks: next(&mut state) % 1_000_000,
                        deaths: (next(&mut state) % 9) as u32,
                        restarts: (next(&mut state) % 9) as u32,
                    },
                    audience: next(&mut state).is_multiple_of(2).then(|| {
                        AudienceCarry::from_counts([(250 + case, 400 + case), (300, 300)])
                    }),
                    rewards: rewards_on.then_some(rewards),
                },
                GameplayFlags {
                    rewards: rewards_on,
                    ..GameplayFlags::standard()
                },
            );
            save.campaign.floors_completed.push(CompletedFloor {
                floor: "f00".to_owned(),
                tally: "1:2:3:4".to_owned(),
            });
            let before = save.clone();
            let crossed = cross_floor(&save, "f02", "f02_first").unwrap();
            // The input is untouched.
            assert_eq!(save, before);
            // Everything campaign-scoped is kept, byte for byte.
            assert_eq!(
                crossed.campaign.ledger.as_ref(),
                Some(&ledger),
                "case {case}"
            );
            assert_eq!(
                crossed.campaign.floors_completed[..1],
                before.campaign.floors_completed[..]
            );
            assert_eq!(
                crossed.campaign.floors_completed.last().unwrap(),
                &CompletedFloor {
                    floor: FLOOR_F01.to_owned(),
                    tally: before.floor.tally.clone(),
                }
            );
            // Every floor-scoped row is reset.
            for field in FLOOR_FIELDS {
                assert!(
                    (field.is_reset)(&crossed.floor, &crossed.gameplay_flags, "f02"),
                    "case {case}: {} survived the floor",
                    field.name
                );
            }
            assert_eq!(
                crossed.position,
                Position {
                    floor: "f02".to_owned(),
                    kind: PositionKind::RoomEntry,
                    room: "f02_first".to_owned(),
                }
            );
            match crossed.reward_snapshot().unwrap() {
                Some(snap) => {
                    assert!(rewards_on && snap.floor == "f02");
                    assert!(snap.modifiers.is_empty() && snap.offers.is_empty());
                    assert!(snap.stages.is_empty() && snap.momentum.iter().all(|b| b.is_idle()));
                    assert!(
                        snap.sponsor.is_fresh(),
                        "case {case}: sponsor state survived"
                    );
                }
                None => assert!(!rewards_on),
            }
            assert_eq!(crossed.floor.audience, None);
            assert_eq!(crossed.tally().unwrap(), RunTally::default());
            // The floor rows are the schema's: a field of FloorSection with no row would
            // not be reset, so the row count tracks the section's field count.
            let fields = serde_json::to_value(&crossed.floor).unwrap();
            assert_eq!(fields.as_object().unwrap().len(), FLOOR_FIELDS.len());
        }
        // Only a floor_complete save crosses.
        assert_eq!(
            cross_floor(&fixture_room_entry(), "f02", "f02_first"),
            Err(SaveError::NotFloorComplete)
        );
    }

    /// The argument list of `--continue` is the one the relaunch chain builds for the
    /// room, in every listed room, plus the saved gameplay flags and nothing else.
    #[test]
    fn continue_builds_the_argv_the_relaunch_builds() {
        let m = manifest();
        let base: Vec<String> = [
            "floor01_scene",
            "--scene",
            "f01_late",
            "--f01-run",
            "--scale",
            "3",
            "--save-dir",
            "somewhere",
            "--continue",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        for (i, row) in m.rooms.iter().enumerate().skip(1) {
            let b = boundary(&m, &row.id, BoundaryKind::RoomEntry);
            let save = CampaignSave::at_boundary(&b, GameplayFlags::standard());
            // Through the file and back, as `--continue` reads it.
            let loaded = parse(&save.to_json()).unwrap().save;
            let (got, warnings) = launch_args(&loaded, &base).unwrap();
            assert!(warnings.is_empty(), "{}: {warnings:?}", row.id);
            let mut want = relaunch_argv(&base, &row.id, b.ledger.as_ref(), b.tally, b.audience);
            want.extend([
                FLAG_REWARDS.to_owned(),
                b.rewards.as_ref().unwrap().encode_carry(),
            ]);
            want.push("--rewards=on".to_owned());
            assert_eq!(got, want, "room {i} {}", row.id);
            assert!(!got.iter().any(|a| a == "--continue"));
            // `--save-dir` rides along; `--continue` does not.
            assert!(got.windows(2).any(|w| w == ["--save-dir", "somewhere"]));
        }
    }

    #[test]
    fn a_saved_gameplay_flag_wins_over_the_command_line() {
        let m = manifest();
        let mut flags = GameplayFlags::standard();
        flags.companion = Some("cf02_free_never".to_owned());
        flags.rewards = false;
        let mut b = boundary(&m, "juicer", BoundaryKind::RoomEntry);
        b.rewards = None;
        let save = parse(&CampaignSave::at_boundary(&b, flags).to_json())
            .unwrap()
            .save;
        let typed: Vec<String> = [
            "floor01_scene",
            "--companion",
            "off",
            "--rewards",
            "on",
            "--f01-loadout",
            "all",
            "--no-audio",
            "--rewards=on",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        let (argv, warnings) = launch_args(&save, &typed).unwrap();
        assert_eq!(warnings.len(), 4, "{warnings:?}");
        assert!(warnings[0].starts_with("--companion off"));
        assert!(argv.contains(&"--no-audio".to_owned()));
        assert!(
            argv.windows(2)
                .any(|w| w == ["--companion", "cf02_free_never"])
        );
        assert!(argv.contains(&"--no-rewards".to_owned()));
        assert!(
            !argv
                .iter()
                .any(|a| a == "all" || a == "off" || a.starts_with("--rewards"))
        );
        assert!(!argv.iter().any(|a| a == FLAG_REWARDS));
        // The test loadout carries no ledger and is passed back as it was.
        let mut all = GameplayFlags::standard();
        all.loadout = "all".to_owned();
        // `carry_for` hands on nothing under the TEST LOADOUT.
        let mut none = boundary(&m, "juicer", BoundaryKind::RoomEntry);
        none.ledger = None;
        let save = CampaignSave::at_boundary(&none, all);
        let (argv, _) = launch_args(&save, &["floor01_scene".to_owned()]).unwrap();
        assert!(argv.windows(2).any(|w| w == ["--f01-loadout", "all"]));
        assert!(!argv.iter().any(|a| a == "--f01-carry"));
    }

    #[test]
    fn the_save_directory_follows_the_xdg_rule() {
        let os = |s: &str| Some(OsString::from(s));
        let tail = Path::new("dungeon-floorbreak/saves");
        assert_eq!(
            dir_from(os("/data"), os("/home/x")),
            Some(Path::new("/data").join(tail))
        );
        assert_eq!(
            dir_from(None, os("/home/x")),
            Some(Path::new("/home/x/.local/share").join(tail))
        );
        // Empty and relative values are ignored, per the XDG base directory rule.
        assert_eq!(
            dir_from(os(""), os("/home/x")),
            Some(Path::new("/home/x/.local/share").join(tail))
        );
        assert_eq!(
            dir_from(os("data"), os("/home/x")),
            Some(Path::new("/home/x/.local/share").join(tail))
        );
        assert_eq!(dir_from(None, None), None);
        assert!(env_disables(Some("off")) && env_disables(Some("OFF")));
        assert!(!env_disables(None) && !env_disables(Some("on")) && !env_disables(Some("")));
    }

    #[test]
    fn the_floor_complete_facts_state_the_run() {
        let m = manifest();
        let lines = floor_complete_lines(&fixture_floor_complete(), &m).unwrap();
        assert_eq!(lines[0], "FLOOR 1 CLEARED (saved)");
        assert!(lines[1].contains("20 of 20 listed rooms"), "{}", lines[1]);
        assert!(lines.iter().any(|l| l.starts_with("Carl holds:")));
        assert!(lines.iter().all(|l| !l.contains('\n')));
    }

    /// A save holding a current-version snapshot round-trips untouched (no reset, no warning
    /// about it); an unknown future version resets only `floor.rewards`; a damaged snapshot of
    /// the current version is an error, never a silent reset.
    #[test]
    fn the_floor_snapshot_is_decoded_by_its_owner_and_only_a_new_version_resets() {
        let current = fixture_room_entry();
        let loaded = parse(&current.to_json()).unwrap();
        assert_eq!(loaded.save, current);
        assert!(
            loaded
                .warnings
                .iter()
                .all(|w| !w.contains("floor reward state")),
            "{:?}",
            loaded.warnings
        );
        assert!(
            !loaded
                .save
                .reward_snapshot()
                .unwrap()
                .unwrap()
                .stages
                .is_empty()
        );
        // An unknown version (newer, or the retired version 1) resets only floor.rewards.
        for version in [99u64, 1] {
            let mut other = current.clone();
            other.floor.rewards.as_mut().unwrap()["version"] = Value::from(version);
            let reset = parse(&other.to_json()).unwrap();
            assert!(
                reset
                    .warnings
                    .iter()
                    .any(|w| w.contains(&format!("version {version}")))
            );
            assert_eq!(reset.save.campaign, current.campaign);
            assert_eq!(reset.save.floor.tally, current.floor.tally);
            assert_eq!(reset.save.floor.audience, current.floor.audience);
            assert!(
                reset
                    .save
                    .reward_snapshot()
                    .unwrap()
                    .unwrap()
                    .stages
                    .is_empty()
            );
        }
        // Damage under the current version refuses: an unknown field, a broken offer chain,
        // a missing version.
        let damaged = |edit: &dyn Fn(&mut Value)| {
            let mut save = current.clone();
            edit(save.floor.rewards.as_mut().unwrap());
            let error = parse(&save.to_json()).expect_err("a damaged snapshot refuses");
            assert!(matches!(error, SaveError::Rewards(_)), "{error:?}");
            assert!(!error.to_string().contains('\n'));
        };
        damaged(&|v| v["a_field_of_nobody"] = Value::from(1));
        damaged(&|v| v["offers"] = Value::Array(Vec::new()));
        damaged(&|v| {
            v.as_object_mut().unwrap().remove("version");
        });
        damaged(&|v| v["floor"] = Value::from("f02"));
    }

    /// The ledger mirrors `carry_for`: absent means the relaunch carries none, and `--continue`
    /// then passes no `--f01-carry`.
    #[test]
    fn the_ledger_is_optional_and_a_missing_one_passes_no_carry() {
        let m = manifest();
        let mut b = boundary(&m, "juicer", BoundaryKind::RoomEntry);
        let with = CampaignSave::at_boundary(&b, GameplayFlags::standard());
        let (argv, _) = launch_args(&with, &["floor01_scene".to_owned()]).unwrap();
        assert!(argv.iter().any(|a| a == "--f01-carry"));
        b.ledger = None;
        let without = parse(&CampaignSave::at_boundary(&b, GameplayFlags::standard()).to_json())
            .unwrap()
            .save;
        assert_eq!(without.campaign.ledger, None);
        let (argv, _) = launch_args(&without, &["floor01_scene".to_owned()]).unwrap();
        assert!(!argv.iter().any(|a| a == "--f01-carry"));
        let mut want = relaunch_argv(
            &["floor01_scene".to_owned()],
            "juicer",
            None,
            b.tally,
            b.audience,
        );
        want.extend([
            FLAG_REWARDS.to_owned(),
            b.rewards.as_ref().unwrap().encode_carry(),
        ]);
        want.push("--rewards=on".to_owned());
        assert_eq!(argv, want);
        // A field absent in the file defaults to none (older files of version 1 had it present).
        let mut value: Value = serde_json::from_str(&without.to_json()).unwrap();
        value["campaign"].as_object_mut().unwrap().remove("ledger");
        assert_eq!(
            parse(&value.to_string()).unwrap().save.campaign.ledger,
            None
        );
        // The TEST LOADOUT carries no ledger: a ledger beside it is a damaged save.
        let mut all = GameplayFlags::standard();
        all.loadout = "all".to_owned();
        let mut hand_edited = CampaignSave::at_boundary(&b, all);
        hand_edited.campaign.ledger = Some(ledger().clone());
        assert!(matches!(
            parse(&hand_edited.to_json()),
            Err(SaveError::Corrupt(_))
        ));
        // The facts of a finished floor read a missing ledger as nothing held.
        let mut done = fixture_floor_complete();
        done.campaign.ledger = None;
        assert!(
            floor_complete_lines(&done, &m)
                .unwrap()
                .iter()
                .any(|l| l.contains("nothing stored"))
        );
    }

    #[test]
    fn every_saved_companion_and_loadout_id_is_a_known_name() {
        assert!(COMPANION_IDS.contains(&"cf02_free"));
        assert!(LOADOUT_IDS.contains(&Loadout::Story.name()));
        assert!(LOADOUT_IDS.contains(&Loadout::All.name()));
    }
}
