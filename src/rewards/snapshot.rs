//! REW-03: the typed, versioned reward snapshot and its lifetimes.
//!
//! [`RewardSnapshot`] is everything the rewards keep **across** rooms: the stage
//! receipts of the floor, the active floor modifiers (the typed slot REW-C puts
//! its card choice into) and the per-hero momentum. The floor run relaunches the
//! binary once per room, so the snapshot travels on the `--f01-rewards` argv
//! carry ([`RewardSnapshot::encode_carry`] / [`RewardSnapshot::decode_carry`]),
//! next to the story ledger's `--f01-carry`. A carry is **strictly parsed**: the
//! version is read first (a different one is refused by name), every unknown or
//! duplicate field, a bad id, a receipt that does not chain from the floor seed,
//! a duplicate stage or modifier, more modifiers than the cap, a live momentum
//! buff and trailing text all fail with a message that says what was wrong.
//!
//! Lifetimes (REW-Q5: a room is a stage, the run's floor end is the floor exit;
//! the table is in [`crate::rewards::stage`]):
//! - a **stage clear** ([`RewardSnapshot::at_stage_clear`]) records the stage's
//!   receipt once, keeps the floor modifiers and drops the momentum;
//! - a **floor exit** ([`RewardSnapshot::at_floor_exit`]) removes everything;
//! - a **respawn or restart** never duplicates anything: the receipts and the
//!   modifiers are floor-scoped and are not touched, the momentum ends, and
//!   [`crate::rewards::runtime::RewardsRuntime::restore`] replaces the state, it
//!   never appends to it.
//!
//! REW-Q6: there is **no cross-session persistence** here. The carry lives on
//! the argument list of one floor run; CAMPAIGN-SAVE-01 is not touched.
//!
//! The snapshot is a run-layer value, outside every hashed sim state. Only the
//! modifier list can ever reach the reward digest (REW-C), and only when it is
//! not empty.

use serde::{Deserialize, Serialize};

use crate::rewards::momentum::MAX_WINDOW_TICKS;
use crate::rewards::stage::{
    ClearReceipt, FloorExited, FloorModifierId, LIFETIME_RULES_VERSION, StageClear, StageCleared,
    valid_stage_id,
};

/// The version of the snapshot / carry format. Never reuse a number.
pub const SNAPSHOT_VERSION: u32 = 1;

/// The most floor modifiers active at once (REW-04: at most two).
pub const MAX_FLOOR_MODIFIERS: usize = 2;

/// The most stages one floor can record (a bound on the carry's size).
pub const MAX_STAGES: usize = 64;

/// The longest carry text [`RewardSnapshot::decode_carry`] reads.
pub const MAX_CARRY_BYTES: usize = 16 * 1024;

/// The most charges a momentum buff can hold (`carl_kick.charges` is at most 2).
const MAX_BUFF_CHARGES: u8 = 2;

/// The most momentum grants one hero can have in a scope (the tuning's cap).
const MAX_BUFF_GRANTS: u8 = 2;

/// Why a snapshot or a carry was refused. Every message names the cause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotError {
    /// The text is not JSON, or has an unknown, duplicate or missing field, or a
    /// value of the wrong type.
    Malformed(String),
    /// The carry is longer than [`MAX_CARRY_BYTES`].
    TooLong(usize),
    /// A carry of another format version.
    Version {
        found: u64,
        expected: u32,
    },
    /// A carry written under other lifetime rules.
    Rules {
        found: u32,
        expected: u32,
    },
    /// A floor or stage id that is not `[a-z0-9_]{1,32}`.
    BadId(String),
    /// The floor of the carry is not the floor the room is on.
    FloorMismatch {
        found: String,
        expected: String,
    },
    DuplicateStage(String),
    TooManyStages(usize),
    /// A stage that is not a listed room of the run.
    NotAListedRoom(String),
    /// A carried stage that is the room it is carried into, or a later one.
    StageNotBeforeRoom {
        stage: String,
        room: String,
    },
    /// The carried stages are not the listed rooms before this one, in order:
    /// `expected` was due at this position, `found` is what the carry had.
    StageGap {
        expected: String,
        found: Option<String>,
    },
    /// A stage receipt that does not chain from the floor seed.
    ReceiptMismatch {
        stage: String,
    },
    TooManyModifiers(usize),
    DuplicateModifier(String),
    /// A carry hands a live momentum buff or grant count over a stage boundary.
    MomentumInCarry,
    /// A momentum buff that cannot exist (charges and ticks disagree or exceed the caps).
    BadMomentum(String),
}

impl core::fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Malformed(why) => write!(f, "malformed reward carry: {why}"),
            Self::TooLong(n) => write!(
                f,
                "reward carry is {n} bytes, over the {MAX_CARRY_BYTES} byte limit"
            ),
            Self::Version { found, expected } => write!(
                f,
                "reward carry version {found} is not supported (this build reads version {expected})"
            ),
            Self::Rules { found, expected } => write!(
                f,
                "reward carry was written under lifetime rules {found}, this build uses {expected}"
            ),
            Self::BadId(id) => write!(f, "reward carry id {id:?} is not 1 to 32 of a-z 0-9 _"),
            Self::FloorMismatch { found, expected } => write!(
                f,
                "reward carry is for floor {found:?}, this room is on floor {expected:?}"
            ),
            Self::DuplicateStage(stage) => {
                write!(f, "reward carry lists the stage {stage:?} twice")
            }
            Self::NotAListedRoom(id) => {
                write!(f, "reward carry: {id:?} is not a listed room of the run")
            }
            Self::StageNotBeforeRoom { stage, room } => write!(
                f,
                "reward carry lists the stage {stage:?}, which is not before the room {room:?} it is carried into"
            ),
            Self::StageGap { expected, found } => write!(
                f,
                "reward carry stages are not the listed rooms before this one in run order: expected {expected:?}, found {}",
                found
                    .as_deref()
                    .map_or_else(|| "nothing".to_owned(), |s| format!("{s:?}"))
            ),
            Self::TooManyStages(n) => write!(
                f,
                "reward carry lists {n} stages, over the limit of {MAX_STAGES}"
            ),
            Self::ReceiptMismatch { stage } => write!(
                f,
                "reward carry: the clear receipt of stage {stage:?} does not chain from the floor seed"
            ),
            Self::TooManyModifiers(n) => write!(
                f,
                "reward carry holds {n} floor modifiers, over the limit of {MAX_FLOOR_MODIFIERS}"
            ),
            Self::DuplicateModifier(id) => {
                write!(f, "reward carry holds the floor modifier {id:?} twice")
            }
            Self::MomentumInCarry => write!(
                f,
                "reward carry holds a live momentum buff: momentum is dropped at a stage clear"
            ),
            Self::BadMomentum(why) => write!(f, "reward snapshot has an invalid buff: {why}"),
        }
    }
}

impl std::error::Error for SnapshotError {}

/// One hero's momentum as a snapshot: the buff left and the grants spent in the
/// scope. Times are **relative** (`ticks_left`), so a restore at any tick of any
/// attempt keeps the same remaining window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuffSnapshot {
    /// Landed uses left; 0 = no buff.
    pub charges: u8,
    /// Ticks of the window left; 0 exactly when `charges` is 0.
    pub ticks_left: u16,
    /// Momentum grants of the hero in the current scope.
    pub grants: u8,
}

impl BuffSnapshot {
    /// Whether nothing is live and nothing was granted.
    pub const fn is_idle(&self) -> bool {
        self.charges == 0 && self.ticks_left == 0 && self.grants == 0
    }

    fn validate(&self) -> Result<(), SnapshotError> {
        let bad = |why: &str| Err(SnapshotError::BadMomentum(why.to_owned()));
        if (self.charges == 0) != (self.ticks_left == 0) {
            return bad("charges and ticks_left must both be 0 or both be above 0");
        }
        if self.charges > MAX_BUFF_CHARGES {
            return bad("charges above the cap");
        }
        if self.ticks_left > MAX_WINDOW_TICKS {
            return bad("ticks_left above the longest window");
        }
        if self.grants > MAX_BUFF_GRANTS {
            return bad("grants above the cap");
        }
        Ok(())
    }
}

/// The typed reward snapshot (see the module docs). Field order is the carry's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardSnapshot {
    /// [`SNAPSHOT_VERSION`].
    pub version: u32,
    /// [`LIFETIME_RULES_VERSION`].
    pub rules: u32,
    /// The floor id (`[a-z0-9_]`).
    pub floor: String,
    /// The stages cleared on this floor, in clear order, each once.
    pub stages: Vec<StageClear>,
    /// The active floor modifiers (at most [`MAX_FLOOR_MODIFIERS`], no duplicate).
    pub modifiers: Vec<FloorModifierId>,
    /// `[Carl, Donut]`. Always idle in a carry.
    pub momentum: [BuffSnapshot; 2],
}

impl RewardSnapshot {
    /// The state of a floor that has just been entered: nothing recorded.
    pub fn fresh(floor: &str) -> Self {
        Self {
            version: SNAPSHOT_VERSION,
            rules: LIFETIME_RULES_VERSION,
            floor: floor.to_owned(),
            stages: Vec::new(),
            modifiers: Vec::new(),
            momentum: [BuffSnapshot::default(); 2],
        }
    }

    /// The receipt a new stage chains from: the last one, or the floor seed.
    fn chain_head(&self) -> ClearReceipt {
        self.stages
            .last()
            .map_or_else(|| ClearReceipt::seed(&self.floor), |s| s.receipt)
    }

    /// Whether `stage` has a recorded clear on this floor.
    pub fn has_cleared(&self, stage: &str) -> bool {
        self.stages.iter().any(|s| s.stage == stage)
    }

    /// Check every invariant of a snapshot (the carry decoder runs this and also
    /// requires an idle momentum, [`Self::validate_carry`]).
    pub fn validate(&self) -> Result<(), SnapshotError> {
        if u64::from(self.version) != u64::from(SNAPSHOT_VERSION) {
            return Err(SnapshotError::Version {
                found: u64::from(self.version),
                expected: SNAPSHOT_VERSION,
            });
        }
        if self.rules != LIFETIME_RULES_VERSION {
            return Err(SnapshotError::Rules {
                found: self.rules,
                expected: LIFETIME_RULES_VERSION,
            });
        }
        if !valid_stage_id(&self.floor) {
            return Err(SnapshotError::BadId(self.floor.clone()));
        }
        if self.stages.len() > MAX_STAGES {
            return Err(SnapshotError::TooManyStages(self.stages.len()));
        }
        let mut prev = ClearReceipt::seed(&self.floor);
        for (i, clear) in self.stages.iter().enumerate() {
            if !valid_stage_id(&clear.stage) {
                return Err(SnapshotError::BadId(clear.stage.clone()));
            }
            if self.stages[..i].iter().any(|s| s.stage == clear.stage) {
                return Err(SnapshotError::DuplicateStage(clear.stage.clone()));
            }
            let want = ClearReceipt::of_stage(prev, &self.floor, &clear.stage, i as u32);
            if clear.receipt != want {
                return Err(SnapshotError::ReceiptMismatch {
                    stage: clear.stage.clone(),
                });
            }
            prev = clear.receipt;
        }
        if self.modifiers.len() > MAX_FLOOR_MODIFIERS {
            return Err(SnapshotError::TooManyModifiers(self.modifiers.len()));
        }
        for (i, id) in self.modifiers.iter().enumerate() {
            if self.modifiers[..i].contains(id) {
                return Err(SnapshotError::DuplicateModifier(id.as_str().to_owned()));
            }
        }
        for buff in &self.momentum {
            buff.validate()?;
        }
        Ok(())
    }

    /// [`Self::validate`] plus the carry rule: momentum is dropped at a stage
    /// clear, so a carry holds none.
    pub fn validate_carry(&self) -> Result<(), SnapshotError> {
        self.validate()?;
        if self.momentum.iter().any(|b| !b.is_idle()) {
            return Err(SnapshotError::MomentumInCarry);
        }
        Ok(())
    }

    /// The `--f01-rewards` value: compact JSON.
    pub fn encode_carry(&self) -> String {
        serde_json::to_string(self).expect("a reward snapshot serializes")
    }

    /// Parse a `--f01-rewards` value. See the module docs for what is refused.
    pub fn decode_carry(text: &str) -> Result<Self, SnapshotError> {
        if text.len() > MAX_CARRY_BYTES {
            return Err(SnapshotError::TooLong(text.len()));
        }
        // The version first, so a carry of another format is refused by version
        // and not by whatever field it happens to add or drop.
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|e| SnapshotError::Malformed(e.to_string()))?;
        let object = value
            .as_object()
            .ok_or_else(|| SnapshotError::Malformed("not a JSON object".to_owned()))?;
        match object.get("version") {
            Some(v) if v.as_u64() == Some(u64::from(SNAPSHOT_VERSION)) => {}
            Some(v) => {
                return Err(match v.as_u64() {
                    Some(found) => SnapshotError::Version {
                        found,
                        expected: SNAPSHOT_VERSION,
                    },
                    None => SnapshotError::Malformed("version is not a number".to_owned()),
                });
            }
            None => {
                return Err(SnapshotError::Malformed(
                    "missing field `version`".to_owned(),
                ));
            }
        }
        // The strict pass: unknown, duplicate, missing and trailing text fail here.
        let snapshot: Self =
            serde_json::from_str(text).map_err(|e| SnapshotError::Malformed(e.to_string()))?;
        snapshot.validate_carry()?;
        Ok(snapshot)
    }

    /// A stage cleared: record the stage's receipt once, keep the floor
    /// modifiers, **drop the momentum**. Clearing a stage already recorded on
    /// this floor (a re-entry) changes nothing but the momentum and reports the
    /// original receipt with `first == false`.
    pub fn at_stage_clear(&self, stage: &str) -> Result<(StageCleared, Self), SnapshotError> {
        if !valid_stage_id(stage) {
            return Err(SnapshotError::BadId(stage.to_owned()));
        }
        let mut next = self.clone();
        next.momentum = [BuffSnapshot::default(); 2];
        if let Some(at) = self.stages.iter().position(|s| s.stage == stage) {
            let event = StageCleared {
                floor: self.floor.clone(),
                stage: stage.to_owned(),
                ordinal: at as u32,
                receipt: self.stages[at].receipt,
                first: false,
            };
            return Ok((event, next));
        }
        if self.stages.len() >= MAX_STAGES {
            return Err(SnapshotError::TooManyStages(self.stages.len() + 1));
        }
        let ordinal = self.stages.len() as u32;
        let receipt = ClearReceipt::of_stage(self.chain_head(), &self.floor, stage, ordinal);
        next.stages.push(StageClear {
            stage: stage.to_owned(),
            receipt,
        });
        let event = StageCleared {
            floor: self.floor.clone(),
            stage: stage.to_owned(),
            ordinal,
            receipt,
            first: true,
        };
        Ok((event, next))
    }

    /// The floor ended: **everything is removed**. The returned snapshot is a
    /// fresh floor with nothing recorded; the event lists what the exit removed.
    pub fn at_floor_exit(&self) -> (FloorExited, Self) {
        let stages = self.stages.len() as u32;
        let event = FloorExited {
            floor: self.floor.clone(),
            receipt: ClearReceipt::of_floor_exit(self.chain_head(), &self.floor, stages),
            stages_cleared: stages,
            removed_modifiers: self.modifiers.clone(),
        };
        (event, Self::fresh(&self.floor))
    }

    /// Activate a floor modifier (REW-C's card choice). Refused as a duplicate or
    /// at the cap: REW-C chooses a replacement explicitly with
    /// [`Self::remove_floor_modifier`] first.
    pub fn add_floor_modifier(&mut self, id: FloorModifierId) -> Result<(), SnapshotError> {
        if self.modifiers.contains(&id) {
            return Err(SnapshotError::DuplicateModifier(id.as_str().to_owned()));
        }
        if self.modifiers.len() >= MAX_FLOOR_MODIFIERS {
            return Err(SnapshotError::TooManyModifiers(self.modifiers.len() + 1));
        }
        self.modifiers.push(id);
        Ok(())
    }

    /// Remove a floor modifier; `true` when it was active.
    pub fn remove_floor_modifier(&mut self, id: &FloorModifierId) -> bool {
        let before = self.modifiers.len();
        self.modifiers.retain(|m| m != id);
        self.modifiers.len() != before
    }

    /// The state of a **new** attempt of the same stage: a respawn or a restart
    /// keeps the floor-scoped state, so this is [`Self::clone`] with the momentum
    /// ended (the encounter closes at either).
    pub fn after_respawn(&self) -> Self {
        let mut next = self.clone();
        next.momentum = [BuffSnapshot::default(); 2];
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rewards::stage::FLOOR_F01;

    fn rf(id: &str) -> FloorModifierId {
        FloorModifierId::new(id).unwrap()
    }

    fn run_of(stages: &[&str]) -> RewardSnapshot {
        let mut snap = RewardSnapshot::fresh(FLOOR_F01);
        for stage in stages {
            snap = snap.at_stage_clear(stage).unwrap().1;
        }
        snap
    }

    #[test]
    fn a_stage_clear_records_one_receipt_keeps_modifiers_and_drops_momentum() {
        let mut snap = RewardSnapshot::fresh(FLOOR_F01);
        snap.add_floor_modifier(rf("RF-01")).unwrap();
        snap.momentum[0] = BuffSnapshot {
            charges: 2,
            ticks_left: 300,
            grants: 1,
        };
        snap.validate().unwrap();
        let (event, next) = snap.at_stage_clear("corral").unwrap();
        assert!(event.first && event.ordinal == 0 && event.stage == "corral");
        assert_eq!(next.stages.len(), 1);
        assert_eq!(next.stages[0].receipt, event.receipt);
        assert_eq!(next.modifiers, vec![rf("RF-01")]);
        assert!(next.momentum.iter().all(BuffSnapshot::is_idle));
        next.validate_carry().unwrap();
    }

    #[test]
    fn re_entering_a_cleared_stage_records_nothing_twice() {
        let snap = run_of(&["act1_chase", "act1_shore"]);
        let (again, next) = snap.at_stage_clear("act1_chase").unwrap();
        assert!(!again.first && again.ordinal == 0);
        assert_eq!(again.receipt, snap.stages[0].receipt);
        assert_eq!(next, snap, "no receipt is added");
        next.validate_carry().unwrap();
    }

    #[test]
    fn the_floor_exit_removes_everything_and_reports_what_it_removed() {
        let mut snap = run_of(&["act1_chase", "bos"]);
        snap.add_floor_modifier(rf("RF-02")).unwrap();
        snap.add_floor_modifier(rf("RF-03")).unwrap();
        let (exit, after) = snap.at_floor_exit();
        assert_eq!(exit.stages_cleared, 2);
        assert_eq!(exit.removed_modifiers, vec![rf("RF-02"), rf("RF-03")]);
        assert_eq!(after, RewardSnapshot::fresh(FLOOR_F01));
        // The exit receipt is not any stage receipt, and is deterministic.
        assert!(snap.stages.iter().all(|s| s.receipt != exit.receipt));
        assert_eq!(snap.at_floor_exit().0.receipt, exit.receipt);
        // An empty floor still has a receipt, distinct from a floor with stages.
        let empty = RewardSnapshot::fresh(FLOOR_F01).at_floor_exit().0;
        assert_ne!(empty.receipt, exit.receipt);
        assert_eq!(empty.stages_cleared, 0);
    }

    #[test]
    fn a_respawn_duplicates_nothing_and_ends_only_the_encounter() {
        let mut snap = run_of(&["act1_chase"]);
        snap.add_floor_modifier(rf("RF-01")).unwrap();
        snap.momentum[1] = BuffSnapshot {
            charges: 1,
            ticks_left: 100,
            grants: 1,
        };
        let died = snap.after_respawn();
        assert_eq!(died.stages, snap.stages);
        assert_eq!(died.modifiers, snap.modifiers);
        assert!(died.momentum.iter().all(BuffSnapshot::is_idle));
        // Twice over: still one receipt, one modifier.
        let twice = died.after_respawn();
        assert_eq!(twice, died);
        // A modifier cannot be granted again.
        let mut held = died.clone();
        assert_eq!(
            held.add_floor_modifier(rf("RF-01")),
            Err(SnapshotError::DuplicateModifier("RF-01".into()))
        );
        assert_eq!(held, died);
    }

    #[test]
    fn the_modifier_slot_is_capped_and_replacement_is_explicit() {
        let mut snap = RewardSnapshot::fresh(FLOOR_F01);
        snap.add_floor_modifier(rf("RF-01")).unwrap();
        snap.add_floor_modifier(rf("RF-02")).unwrap();
        assert_eq!(
            snap.add_floor_modifier(rf("RF-03")),
            Err(SnapshotError::TooManyModifiers(3))
        );
        assert!(snap.remove_floor_modifier(&rf("RF-01")));
        assert!(!snap.remove_floor_modifier(&rf("RF-01")));
        snap.add_floor_modifier(rf("RF-03")).unwrap();
        assert_eq!(snap.modifiers, vec![rf("RF-02"), rf("RF-03")]);
    }

    #[test]
    fn the_carry_round_trips_byte_for_byte() {
        let mut snap = run_of(&["act1_chase", "act1_shore", "act1_guild"]);
        snap.add_floor_modifier(rf("RF-04")).unwrap();
        let text = snap.encode_carry();
        let back = RewardSnapshot::decode_carry(&text).unwrap();
        assert_eq!(back, snap);
        assert_eq!(back.encode_carry(), text);
        assert!(!text.contains(char::is_whitespace));
        // The fresh floor round-trips too.
        let fresh = RewardSnapshot::fresh(FLOOR_F01);
        assert_eq!(
            RewardSnapshot::decode_carry(&fresh.encode_carry()).unwrap(),
            fresh
        );
    }

    #[test]
    fn a_wrong_version_is_refused_by_version() {
        let good = run_of(&["act1_chase"]).encode_carry();
        let v2 = good.replacen("\"version\":1", "\"version\":2", 1);
        assert_eq!(
            RewardSnapshot::decode_carry(&v2),
            Err(SnapshotError::Version {
                found: 2,
                expected: SNAPSHOT_VERSION
            })
        );
        // Even when the other version also changed the fields.
        assert_eq!(
            RewardSnapshot::decode_carry(r#"{"version":7,"cards":[]}"#),
            Err(SnapshotError::Version {
                found: 7,
                expected: SNAPSHOT_VERSION
            })
        );
        let rules = good.replacen("\"rules\":1", "\"rules\":9", 1);
        assert_eq!(
            RewardSnapshot::decode_carry(&rules),
            Err(SnapshotError::Rules {
                found: 9,
                expected: LIFETIME_RULES_VERSION
            })
        );
        assert!(
            SnapshotError::Version {
                found: 2,
                expected: 1
            }
            .to_string()
            .contains("version 2 is not supported")
        );
    }

    #[test]
    fn a_malformed_carry_is_rejected_with_a_clear_error() {
        let good = run_of(&["act1_chase", "act1_shore"]);
        let text = good.encode_carry();
        let cases: Vec<(String, &str)> = vec![
            (String::new(), "malformed"),
            ("{".to_owned(), "malformed"),
            ("[]".to_owned(), "not a JSON object"),
            ("{}".to_owned(), "missing field `version`"),
            (r#"{"version":"1"}"#.to_owned(), "not a number"),
            (format!("{text} x"), "malformed"),
            (text.replacen("\"floor\"", "\"flor\"", 1), "malformed"),
            // An unknown extra field.
            (
                text.replacen("{\"version\"", "{\"extra\":1,\"version\"", 1),
                "unknown field",
            ),
            // A duplicate field.
            (
                text.replacen("{\"version\":1", "{\"version\":1,\"version\":1", 1),
                "duplicate field",
            ),
            // A bad id.
            (
                text.replacen("act1_shore", "Act1-Shore", 1),
                "is not 1 to 32",
            ),
            (text.replacen("\"f01\"", "\"\"", 1), "is not 1 to 32"),
            // A receipt that is not hex.
            (
                text.replacen(&good.stages[0].receipt.hex(), "zzzzzzzzzzzzzzzz", 1),
                "malformed",
            ),
            // A forged receipt (valid hex, wrong chain).
            (
                text.replacen(&good.stages[1].receipt.hex(), "0000000000000001", 1),
                "does not chain",
            ),
            // A modifier id outside the id charset.
            (
                text.replacen("\"modifiers\":[]", "\"modifiers\":[\"RF 01\"]", 1),
                "malformed",
            ),
            // A live momentum buff in a carry.
            (
                text.replacen(
                    "{\"charges\":0,\"ticks_left\":0,\"grants\":0}",
                    "{\"charges\":1,\"ticks_left\":10,\"grants\":1}",
                    1,
                ),
                "dropped at a stage clear",
            ),
            // An incoherent buff.
            (
                text.replacen(
                    "{\"charges\":0,\"ticks_left\":0,\"grants\":0}",
                    "{\"charges\":1,\"ticks_left\":0,\"grants\":0}",
                    1,
                ),
                "invalid buff",
            ),
        ];
        for (input, want) in cases {
            let err = RewardSnapshot::decode_carry(&input).expect_err(&input);
            assert!(
                err.to_string().contains(want),
                "{input:?} gave {err}, wanted {want:?}"
            );
        }
        // A stage listed twice and too many modifiers are structural errors.
        let mut dup = good.clone();
        dup.stages.push(dup.stages[0].clone());
        assert!(matches!(
            RewardSnapshot::decode_carry(&dup.encode_carry()),
            Err(SnapshotError::DuplicateStage(_))
        ));
        let mut many = good.clone();
        many.modifiers = vec![rf("A"), rf("B"), rf("C")];
        assert_eq!(
            RewardSnapshot::decode_carry(&many.encode_carry()),
            Err(SnapshotError::TooManyModifiers(3))
        );
        let mut same = good.clone();
        same.modifiers = vec![rf("A"), rf("A")];
        assert!(matches!(
            RewardSnapshot::decode_carry(&same.encode_carry()),
            Err(SnapshotError::DuplicateModifier(_))
        ));
        let long = "x".repeat(MAX_CARRY_BYTES + 1);
        assert_eq!(
            RewardSnapshot::decode_carry(&long),
            Err(SnapshotError::TooLong(MAX_CARRY_BYTES + 1))
        );
    }

    #[test]
    fn the_receipt_chain_pins_the_order_of_the_stages() {
        let a = run_of(&["act1_chase", "act1_shore"]);
        let b = run_of(&["act1_shore", "act1_chase"]);
        assert_ne!(a.stages[1].receipt, b.stages[1].receipt);
        // Swapping the two clears of a carry breaks the chain.
        let mut swapped = a.clone();
        swapped.stages.swap(0, 1);
        assert!(matches!(
            RewardSnapshot::decode_carry(&swapped.encode_carry()),
            Err(SnapshotError::ReceiptMismatch { .. })
        ));
    }

    #[test]
    fn a_same_floor_replay_gives_the_same_receipts() {
        let rooms = ["act1_chase", "act1_shore", "act1_guild", "corral", "bos"];
        let a = run_of(&rooms);
        let b = run_of(&rooms);
        assert_eq!(a, b);
        assert_eq!(a.encode_carry(), b.encode_carry());
        assert_eq!(a.at_floor_exit().0, b.at_floor_exit().0);
        // Another floor id never shares a receipt.
        let mut other = RewardSnapshot::fresh("f02");
        for room in rooms {
            other = other.at_stage_clear(room).unwrap().1;
        }
        assert!(
            a.stages
                .iter()
                .zip(&other.stages)
                .all(|(x, y)| x.receipt != y.receipt)
        );
    }

    #[test]
    fn the_stage_count_is_bounded() {
        let mut snap = RewardSnapshot::fresh(FLOOR_F01);
        for i in 0..MAX_STAGES {
            snap = snap.at_stage_clear(&format!("room{i}")).unwrap().1;
        }
        assert!(matches!(
            snap.at_stage_clear("one_more"),
            Err(SnapshotError::TooManyStages(_))
        ));
        assert!(matches!(
            snap.at_stage_clear("Bad Id"),
            Err(SnapshotError::BadId(_))
        ));
    }
}
