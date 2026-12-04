//! REW-03: the typed, versioned reward snapshot and its lifetimes.
//!
//! [`RewardSnapshot`] is everything the rewards keep **across** rooms: the stage
//! receipts of the floor, the active floor modifiers with their charges, the
//! offer receipts (REW-C: each stage's offer is recorded once, with the card
//! taken and the card replaced), the floor's RNG state and the per-hero
//! momentum. The floor run relaunches the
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
//!   receipt once, keeps the floor modifiers (every charge refilled: the stage
//!   scope closed) and drops the momentum;
//! - a **floor exit** ([`RewardSnapshot::at_floor_exit`]) removes everything,
//!   the offer receipts and the RNG state included;
//! - a **respawn or restart** never duplicates anything: the receipts and the
//!   modifiers are floor-scoped and are not touched, the momentum ends, and
//!   [`crate::rewards::runtime::RewardsRuntime::restore`] replaces the state, it
//!   never appends to it.
//!
//! **Carry version 2 (REW-C)** adds the modifier charges, the offer receipts and
//! the RNG state. A version 1 carry is **rejected by name** (it has no offer
//! receipt, so it cannot prove that a stage's offer was not minted twice).
//!
//! **Carry version 3 (EXT-3)** adds the `sponsor` state: the notoriety, the
//! eligibility receipts, the resolved grants, the pending supply and the pending
//! boon ([`crate::rewards::sponsor`]). A version 2 carry **migrates**: it has no
//! sponsor state, so the migration fills it empty (an empty sponsor state is
//! exactly what a floor with no notoriety has, so nothing can be forged by the
//! migration). The carry replay is extended to the new fields: a forged receipt,
//! grant, supply or boon is refused like a forged card.
//!
//! REW-Q6: there is **no cross-session persistence** here. The carry lives on
//! the argument list of one floor run; CAMPAIGN-SAVE-01 is not touched.
//!
//! The snapshot is a run-layer value, outside every hashed sim state. Only the
//! modifier list can ever reach the reward digest (REW-C), and only when it is
//! not empty.

use serde::{Deserialize, Serialize};

use crate::rewards::cards::{self, ChooserSlot, Refill};
use crate::rewards::momentum::MAX_WINDOW_TICKS;
use crate::rewards::sponsor::SponsorState;
use crate::rewards::stage::{
    ClearReceipt, FloorExited, FloorModifierId, LIFETIME_RULES_VERSION, StageClear, StageCleared,
    valid_stage_id,
};

/// The version of the snapshot / carry format. Never reuse a number. Version 2
/// (REW-C): modifier charges, offer receipts and the RNG state. Version 3
/// (EXT-3): the sponsor state; a version 2 carry migrates by filling it empty.
pub const SNAPSHOT_VERSION: u32 = 3;

/// The previous carry version, migrated by [`RewardSnapshot::decode_carry`].
pub const MIGRATED_FROM_VERSION: u32 = 2;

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
    /// A floor modifier that is not a supported card of the catalogue.
    UnknownCard(String),
    /// A floor modifier with more charges than its card has.
    BadCharges {
        card: String,
        charges: u8,
        max: u8,
    },
    /// An offer receipt that is not well formed (the reason says what).
    BadOffer(String),
    /// EXT-3: a sponsor state that is not well formed or not what the run could
    /// have produced (the reason says what).
    BadSponsor(String),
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
            Self::UnknownCard(id) => write!(
                f,
                "reward carry holds the floor modifier {id:?}, which is not a supported card"
            ),
            Self::BadCharges { card, charges, max } => write!(
                f,
                "reward carry: the card {card:?} holds {charges} charges, its limit is {max}"
            ),
            Self::BadOffer(why) => write!(f, "reward carry has an invalid offer receipt: {why}"),
            Self::BadSponsor(why) => write!(f, "reward carry has an invalid sponsor state: {why}"),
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

/// An active floor modifier and the uses it has left. The charges are
/// stage-scoped or encounter-scoped by the card ([`cards::Refill`]); a stage
/// clear refills all of them, so a carry holds full slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModifierSlot {
    pub id: FloorModifierId,
    pub charges: u8,
}

/// The record of one stage's offer, written when the offer is resolved (taken,
/// replaced or skipped) and never changed after: a stage never mints a second
/// offer, and a retry of the stage draws the same one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferReceipt {
    /// The cleared stage the offer belongs to.
    pub stage: String,
    /// The offer's receipt ([`ClearReceipt::of_offer`]).
    pub receipt: ClearReceipt,
    /// The offered cards in offer order (1 to the offer size, no duplicate).
    pub cards: Vec<FloorModifierId>,
    pub chooser: ChooserSlot,
    /// The card taken, `None` for a skip.
    pub taken: Option<FloorModifierId>,
    /// The active card given up at the cap.
    pub replaced: Option<FloorModifierId>,
}

/// The floor's RNG state (REW-04's seeded offer order): 16 lowercase hex digits
/// in the carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RngState(pub u64);

impl RngState {
    /// The state of a floor that has just been entered.
    pub fn seed(floor: &str) -> Self {
        Self(ClearReceipt::seed(floor).0 ^ 0x5245_5752_4e47_0001)
    }
}

impl Serialize for RngState {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format!("{:016x}", self.0))
    }
}

impl<'de> Deserialize<'de> for RngState {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        ClearReceipt::parse(&text)
            .map(|r| Self(r.0))
            .map_err(serde::de::Error::custom)
    }
}

/// The lifetime rules of the version 2 carry, the only rules a migrated carry may claim.
const MIGRATED_FROM_RULES: u32 = 2;

/// The shape of a version 2 carry (the version 3 snapshot without the sponsor
/// state), parsed strictly so a migrated carry is held to the same rules.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SnapshotV2 {
    #[allow(dead_code)]
    version: u32,
    rules: u32,
    floor: String,
    stages: Vec<StageClear>,
    modifiers: Vec<ModifierSlot>,
    offers: Vec<OfferReceipt>,
    rng: RngState,
    momentum: [BuffSnapshot; 2],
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
    /// The active floor modifiers with their charges (at most
    /// [`MAX_FLOOR_MODIFIERS`], no duplicate, every one a supported card).
    pub modifiers: Vec<ModifierSlot>,
    /// REW-C: the offers of the floor's stages, in stage order, one per stage.
    pub offers: Vec<OfferReceipt>,
    /// REW-C: the RNG state of the seeded offer order.
    pub rng: RngState,
    /// `[Carl, Donut]`. Always idle in a carry.
    pub momentum: [BuffSnapshot; 2],
    /// EXT-3: the floor's notoriety, sponsor receipts and grants, and the
    /// supply and boon waiting to be applied.
    pub sponsor: SponsorState,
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
            offers: Vec::new(),
            rng: RngState::seed(floor),
            momentum: [BuffSnapshot::default(); 2],
            sponsor: SponsorState::fresh(),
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
        let cat = cards::catalogue();
        if self.modifiers.len() > MAX_FLOOR_MODIFIERS
            || self.modifiers.len() > usize::from(cat.team_cap)
        {
            return Err(SnapshotError::TooManyModifiers(self.modifiers.len()));
        }
        for (i, slot) in self.modifiers.iter().enumerate() {
            if self.modifiers[..i].iter().any(|m| m.id == slot.id) {
                return Err(SnapshotError::DuplicateModifier(
                    slot.id.as_str().to_owned(),
                ));
            }
            if cat
                .card(slot.id.as_str())
                .is_none_or(|card| !card.supported)
            {
                return Err(SnapshotError::UnknownCard(slot.id.as_str().to_owned()));
            }
            let max = cat.max_charges(slot.id.as_str());
            if slot.charges > max {
                return Err(SnapshotError::BadCharges {
                    card: slot.id.as_str().to_owned(),
                    charges: slot.charges,
                    max,
                });
            }
        }
        self.validate_offers()?;
        self.validate_sponsor()?;
        for buff in &self.momentum {
            buff.validate()?;
        }
        Ok(())
    }

    /// The offer receipts, structure only: one per stage, in stage order, each
    /// tied to the stage's clear receipt by its own receipt, cards distinct and
    /// supported, the taken card one of them and a replacement only with a taken
    /// card. Whether the offers are the seeded draws is the carry replay
    /// ([`Self::validate_offer_replay`]).
    fn validate_offers(&self) -> Result<(), SnapshotError> {
        let cat = cards::catalogue();
        let bad = |why: String| Err(SnapshotError::BadOffer(why));
        let mut last_stage_at: Option<usize> = None;
        for offer in &self.offers {
            let Some(at) = self.stages.iter().position(|s| s.stage == offer.stage) else {
                return bad(format!("the stage {:?} has no recorded clear", offer.stage));
            };
            if last_stage_at.is_some_and(|prev| at <= prev) {
                return bad(format!(
                    "the offer of {:?} is out of stage order or twice",
                    offer.stage
                ));
            }
            last_stage_at = Some(at);
            if offer.cards.is_empty() || offer.cards.len() > usize::from(cat.offer_size) {
                return bad(format!(
                    "the offer of {:?} lists {} cards, the limit is {}",
                    offer.stage,
                    offer.cards.len(),
                    cat.offer_size
                ));
            }
            for (k, card) in offer.cards.iter().enumerate() {
                if offer.cards[..k].contains(card) {
                    return bad(format!(
                        "the offer of {:?} lists {card:?} twice",
                        offer.stage
                    ));
                }
                if cat.card(card.as_str()).is_none_or(|row| !row.supported) {
                    return Err(SnapshotError::UnknownCard(card.as_str().to_owned()));
                }
            }
            let ids: Vec<&str> = offer.cards.iter().map(FloorModifierId::as_str).collect();
            let want = ClearReceipt::of_offer(self.stages[at].receipt, &ids, offer.chooser.index());
            if offer.receipt != want {
                return bad(format!(
                    "the receipt of the offer of {:?} does not chain from its stage clear",
                    offer.stage
                ));
            }
            if offer
                .taken
                .as_ref()
                .is_some_and(|t| !offer.cards.contains(t))
            {
                return bad(format!(
                    "the card taken at {:?} is not one of the offered cards",
                    offer.stage
                ));
            }
            match (&offer.taken, &offer.replaced) {
                (None, Some(_)) => {
                    return bad(format!(
                        "the offer of {:?} replaces a card but takes none",
                        offer.stage
                    ));
                }
                (Some(taken), Some(replaced)) if taken == replaced => {
                    return bad(format!(
                        "the offer of {:?} replaces a card with itself",
                        offer.stage
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// [`Self::validate`] plus the carry rule (momentum is dropped at a stage
    /// clear, so a carry holds none) plus the offer replay
    /// ([`Self::validate_offer_replay`]): the recorded offers, choices, active
    /// cards and RNG state must be what the floor seed and the stage clears
    /// produce.
    pub fn validate_carry(&self) -> Result<(), SnapshotError> {
        self.validate()?;
        if self.momentum.iter().any(|b| !b.is_idle()) {
            return Err(SnapshotError::MomentumInCarry);
        }
        self.validate_sponsor_carry()?;
        self.validate_offer_replay()
    }

    /// The `--f01-rewards` value: compact JSON.
    pub fn encode_carry(&self) -> String {
        serde_json::to_string(self).expect("a reward snapshot serializes")
    }

    /// Parse a `--f01-rewards` value. See the module docs for what is refused.
    pub fn decode_carry(text: &str) -> Result<Self, SnapshotError> {
        Self::decode_carry_with(text, true)
    }

    /// [`Self::decode_carry`] without the offer replay: for tests that inject a
    /// synthetic card state no run could have produced. Real carries always
    /// replay.
    #[cfg(test)]
    pub(crate) fn decode_carry_synthetic(text: &str) -> Result<Self, SnapshotError> {
        Self::decode_carry_with(text, false)
    }

    fn decode_carry_with(text: &str, replay: bool) -> Result<Self, SnapshotError> {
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
        // EXT-3: a version 2 carry migrates by filling the sponsor state empty.
        // The version 2 text is parsed strictly **as the original text** by its own
        // typed shape (no sponsor field; unknown, duplicate, missing and trailing
        // fields all fail there, as they do for version 3), and it must claim the
        // version 2 lifetime rules. Only then is it rebuilt as a version 3 carry,
        // which goes through the same validation as any other.
        let migrated_text;
        let migrated_value;
        let (text, object) = if object.get("version").and_then(serde_json::Value::as_u64)
            == Some(u64::from(MIGRATED_FROM_VERSION))
        {
            let v2: SnapshotV2 =
                serde_json::from_str(text).map_err(|e| SnapshotError::Malformed(e.to_string()))?;
            if v2.rules != MIGRATED_FROM_RULES {
                return Err(SnapshotError::Rules {
                    found: v2.rules,
                    expected: MIGRATED_FROM_RULES,
                });
            }
            let v3 = Self {
                version: SNAPSHOT_VERSION,
                rules: LIFETIME_RULES_VERSION,
                floor: v2.floor,
                stages: v2.stages,
                modifiers: v2.modifiers,
                offers: v2.offers,
                rng: v2.rng,
                momentum: v2.momentum,
                sponsor: SponsorState::fresh(),
            };
            migrated_text = serde_json::to_string(&v3).expect("a reward snapshot serializes");
            migrated_value =
                serde_json::from_str::<serde_json::Value>(&migrated_text).expect("just built");
            (
                migrated_text.as_str(),
                migrated_value.as_object().expect("just built"),
            )
        } else {
            (text, object)
        };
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
        if replay {
            snapshot.validate_carry()?;
        } else {
            snapshot.validate()?;
            if snapshot.momentum.iter().any(|b| !b.is_idle()) {
                return Err(SnapshotError::MomentumInCarry);
            }
        }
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
        // The stage scope closes: every charge is full for the next room.
        next.refill_modifiers(None);
        // EXT-3: a pending supply lasts for one combat room. A rest room hands it
        // on to the room after it; the clear of any other room spends or drops it.
        if !crate::rewards::sponsor::tuning().is_rest_room(stage) {
            next.sponsor.supply = None;
        }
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
            removed_modifiers: self.modifier_ids().cloned().collect(),
            dropped_sponsor_receipts: self.sponsor.unresolved_count(),
        };
        (event, Self::fresh(&self.floor))
    }

    /// Activate a floor modifier (REW-C's card choice) with its full charges.
    /// Refused as a duplicate, as an id that is not a supported card or at the
    /// cap: REW-C chooses a replacement explicitly with
    /// [`Self::remove_floor_modifier`] first.
    pub fn add_floor_modifier(&mut self, id: FloorModifierId) -> Result<(), SnapshotError> {
        if self.modifiers.iter().any(|m| m.id == id) {
            return Err(SnapshotError::DuplicateModifier(id.as_str().to_owned()));
        }
        let cat = cards::catalogue();
        if cat.card(id.as_str()).is_none_or(|card| !card.supported) {
            return Err(SnapshotError::UnknownCard(id.as_str().to_owned()));
        }
        if self.modifiers.len() >= MAX_FLOOR_MODIFIERS
            || self.modifiers.len() >= usize::from(cat.team_cap)
        {
            return Err(SnapshotError::TooManyModifiers(self.modifiers.len() + 1));
        }
        self.modifiers.push(ModifierSlot::fresh(id));
        Ok(())
    }

    /// Remove a floor modifier; `true` when it was active.
    pub fn remove_floor_modifier(&mut self, id: &FloorModifierId) -> bool {
        let before = self.modifiers.len();
        self.modifiers.retain(|m| &m.id != id);
        self.modifiers.len() != before
    }

    /// The ids of the active modifiers, in the order they were taken.
    pub fn modifier_ids(&self) -> impl Iterator<Item = &FloorModifierId> {
        self.modifiers.iter().map(|m| &m.id)
    }

    /// Refill the charges of the modifiers a boundary closes: `Some(Refill::Encounter)`
    /// refills the encounter-scoped cards only (a respawn or a restart keeps a
    /// stage-scoped card spent), `None` refills every card (a stage boundary).
    pub fn refill_modifiers(&mut self, scope: Option<Refill>) {
        let cat = cards::catalogue();
        for slot in &mut self.modifiers {
            let refills = match scope {
                None => true,
                Some(only) => cat.refill_of(slot.id.as_str()) == Some(only),
            };
            if refills {
                slot.charges = cat.max_charges(slot.id.as_str());
            }
        }
    }

    /// The state of a **new** attempt of the same stage: a respawn or a restart
    /// keeps the floor-scoped state, so this is [`Self::clone`] with the momentum
    /// ended and the encounter-scoped cards refilled (the encounter closes at
    /// either; a stage-scoped card that was spent stays spent, so a retry cannot
    /// pay it twice).
    pub fn after_respawn(&self) -> Self {
        let mut next = self.clone();
        next.momentum = [BuffSnapshot::default(); 2];
        next.refill_modifiers(Some(Refill::Encounter));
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

    fn ids(snap: &RewardSnapshot) -> Vec<&str> {
        snap.modifier_ids().map(FloorModifierId::as_str).collect()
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
        assert_eq!(ids(&next), vec!["RF-01"]);
        assert!(next.momentum.iter().all(BuffSnapshot::is_idle));
        // A card with no offer behind it is a valid state, but not a valid carry.
        next.validate().unwrap();
        assert!(next.validate_carry().is_err());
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
        snap.add_floor_modifier(rf("RF-03")).unwrap();
        snap.add_floor_modifier(rf("RF-05")).unwrap();
        let (exit, after) = snap.at_floor_exit();
        assert_eq!(exit.stages_cleared, 2);
        assert_eq!(exit.removed_modifiers, vec![rf("RF-03"), rf("RF-05")]);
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
        snap.add_floor_modifier(rf("RF-03")).unwrap();
        assert_eq!(
            snap.add_floor_modifier(rf("RF-05")),
            Err(SnapshotError::TooManyModifiers(3))
        );
        assert!(snap.remove_floor_modifier(&rf("RF-01")));
        assert!(!snap.remove_floor_modifier(&rf("RF-01")));
        snap.add_floor_modifier(rf("RF-05")).unwrap();
        assert_eq!(ids(&snap), vec!["RF-03", "RF-05"]);
        // Only a supported card of the catalogue can be added.
        let mut one = RewardSnapshot::fresh(FLOOR_F01);
        for id in ["RF-02", "RF-04", "RF-06", "RF-99", "A"] {
            assert_eq!(
                one.add_floor_modifier(rf(id)),
                Err(SnapshotError::UnknownCard(id.into())),
                "{id}"
            );
        }
        assert!(one.modifiers.is_empty());
    }

    #[test]
    fn a_respawn_refills_encounter_cards_but_never_a_spent_stage_card() {
        let mut snap = run_of(&["corral"]);
        snap.add_floor_modifier(rf("RF-01")).unwrap();
        snap.add_floor_modifier(rf("RF-05")).unwrap();
        snap.modifiers[0].charges = 0;
        snap.modifiers[1].charges = 0;
        let retry = snap.after_respawn();
        assert_eq!(retry.modifiers[0].charges, 1, "RF-01 is per encounter");
        assert_eq!(retry.modifiers[1].charges, 0, "RF-05 is per stage");
        // A stage clear refills everything for the next room.
        let next = snap.at_stage_clear("warren").unwrap().1;
        assert!(next.modifiers.iter().all(|m| m.charges == 1));
        next.validate().unwrap();
    }

    #[test]
    fn the_carry_round_trips_byte_for_byte() {
        let snap = genuine_carry(crate::rewards::cards::HumanSlots::SOLO);
        let text = snap.encode_carry();
        let back = RewardSnapshot::decode_carry(&text).unwrap();
        assert_eq!(back, snap);
        assert_eq!(back.encode_carry(), text);
        assert!(!text.contains(char::is_whitespace));
        assert!(
            text.contains("\"modifiers\":[{\"id\":\"RF-")
                && text.contains("\"offers\":[{\"stage\":\"corral\"")
                && text.contains("\"rng\":\""),
            "{text}"
        );
        // The fresh floor round-trips too.
        let fresh = RewardSnapshot::fresh(FLOOR_F01);
        assert_eq!(
            RewardSnapshot::decode_carry(&fresh.encode_carry()).unwrap(),
            fresh
        );
    }

    #[test]
    fn a_carry_with_an_offer_receipt_the_charges_and_the_rng_round_trips() {
        use crate::rewards::cards::{Choice, HumanSlots, OfferContext};
        let ctx = OfferContext {
            held: &[],
            humans: HumanSlots::TWO_PLAYER,
        };
        let mut snap = run_of(&["corral"]);
        let offer = snap.offer_for("corral", &ctx).unwrap();
        snap = snap
            .resolve_offer(&offer, &Choice::first_card(&offer, &snap))
            .unwrap();
        let next = snap.at_stage_clear("warren").unwrap().1;
        let text = next.encode_carry();
        let back = RewardSnapshot::decode_carry(&text).unwrap();
        assert_eq!(back, next);
        assert_eq!(back.encode_carry(), text);
        assert_eq!(back.offers.len(), 1);
        assert_eq!(back.offers[0].receipt, offer.receipt);
        assert_ne!(back.rng, RngState::seed(FLOOR_F01));
        assert_eq!(back.modifiers[0].charges, 1);
        // The floor exit resets the RNG state, the offers and the cards.
        let (_, gone) = back.at_floor_exit();
        assert_eq!(gone, RewardSnapshot::fresh(FLOOR_F01));
    }

    #[test]
    fn a_wrong_version_is_refused_by_version_and_a_version_1_carry_by_name() {
        let good = run_of(&["act1_chase"]).encode_carry();
        let v4 = good.replacen("\"version\":3", "\"version\":4", 1);
        assert_eq!(
            RewardSnapshot::decode_carry(&v4),
            Err(SnapshotError::Version {
                found: 4,
                expected: SNAPSHOT_VERSION
            })
        );
        // A version 1 carry (REW-B: no charges, offers or RNG state) is rejected
        // by name, not migrated: it cannot prove an offer was not minted twice.
        let v1 = r#"{"version":1,"rules":1,"floor":"f01","stages":[],"modifiers":[],"momentum":[{"charges":0,"ticks_left":0,"grants":0},{"charges":0,"ticks_left":0,"grants":0}]}"#;
        let err = RewardSnapshot::decode_carry(v1).unwrap_err();
        assert_eq!(
            err,
            SnapshotError::Version {
                found: 1,
                expected: SNAPSHOT_VERSION
            }
        );
        assert!(
            err.to_string().contains("version 1 is not supported"),
            "{err}"
        );
        // Even when the other version also changed the fields.
        assert_eq!(
            RewardSnapshot::decode_carry(r#"{"version":7,"cards":[]}"#),
            Err(SnapshotError::Version {
                found: 7,
                expected: SNAPSHOT_VERSION
            })
        );
        let rules = good.replacen("\"rules\":3", "\"rules\":9", 1);
        assert_eq!(
            RewardSnapshot::decode_carry(&rules),
            Err(SnapshotError::Rules {
                found: 9,
                expected: LIFETIME_RULES_VERSION
            })
        );
        // The lifetime rules of REW-B (1) are refused too.
        let rules1 = good.replacen("\"rules\":3", "\"rules\":1", 1);
        assert!(matches!(
            RewardSnapshot::decode_carry(&rules1),
            Err(SnapshotError::Rules { found: 1, .. })
        ));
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
                text.replacen("{\"version\":3", "{\"version\":3,\"version\":3", 1),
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
                text.replacen(
                    "\"modifiers\":[]",
                    "\"modifiers\":[{\"id\":\"RF 01\",\"charges\":1}]",
                    1,
                ),
                "malformed",
            ),
            // A card that is not a supported card of the catalogue.
            (
                text.replacen(
                    "\"modifiers\":[]",
                    "\"modifiers\":[{\"id\":\"RF-02\",\"charges\":1}]",
                    1,
                ),
                "not a supported card",
            ),
            (
                text.replacen(
                    "\"modifiers\":[]",
                    "\"modifiers\":[{\"id\":\"RF-99\",\"charges\":1}]",
                    1,
                ),
                "not a supported card",
            ),
            // More charges than the card has.
            (
                text.replacen(
                    "\"modifiers\":[]",
                    "\"modifiers\":[{\"id\":\"RF-01\",\"charges\":2}]",
                    1,
                ),
                "limit is 1",
            ),
            // A bad RNG state.
            (text.replacen("\"rng\":\"", "\"rng\":\"zz", 1), "malformed"),
            // A missing field of version 2.
            (
                text.replacen("\"offers\":[],", "", 1),
                "missing field `offers`",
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
        let slot = |id: &str| ModifierSlot {
            id: rf(id),
            charges: 1,
        };
        let mut many = good.clone();
        many.modifiers = vec![slot("RF-01"), slot("RF-03"), slot("RF-05")];
        assert_eq!(
            RewardSnapshot::decode_carry(&many.encode_carry()),
            Err(SnapshotError::TooManyModifiers(3))
        );
        let mut same = good.clone();
        same.modifiers = vec![slot("RF-01"), slot("RF-01")];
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
    fn a_forged_offer_receipt_is_rejected() {
        use crate::rewards::cards::{Choice, HumanSlots, OfferContext};
        let ctx = OfferContext {
            held: &[],
            humans: HumanSlots::SOLO,
        };
        let mut snap = run_of(&["corral", "warren"]);
        let offer = snap.offer_for("corral", &ctx).unwrap();
        snap = snap.resolve_offer(&offer, &Choice::Skip).unwrap();
        snap.validate_carry().unwrap();
        let bad = |edit: &dyn Fn(&mut RewardSnapshot)| {
            let mut forged = snap.clone();
            edit(&mut forged);
            RewardSnapshot::decode_carry(&forged.encode_carry()).expect_err("forged")
        };
        let err = bad(&|s| s.offers[0].receipt = ClearReceipt(1));
        assert!(err.to_string().contains("does not chain"), "{err}");
        let err = bad(&|s| s.offers[0].cards.reverse());
        assert!(err.to_string().contains("does not chain"), "{err}");
        let err = bad(&|s| s.offers[0].stage = "boiler".into());
        assert!(err.to_string().contains("no recorded clear"), "{err}");
        let err = bad(&|s| s.offers[0].taken = Some(rf("RF-02")));
        assert!(err.to_string().contains("not one of the offered"), "{err}");
        let err = bad(&|s| s.offers[0].replaced = Some(rf("RF-01")));
        assert!(err.to_string().contains("takes none"), "{err}");
        let err = bad(&|s| s.offers[0].cards.clear());
        assert!(err.to_string().contains("lists 0 cards"), "{err}");
        let err = bad(&|s| {
            let again = s.offers[0].clone();
            s.offers.push(again);
        });
        assert!(
            err.to_string().contains("out of stage order or twice"),
            "{err}"
        );
        let err = bad(&|s| s.offers[0].cards.push(rf("RF-01")));
        assert!(
            err.to_string().contains("twice") || err.to_string().contains("lists 4 cards"),
            "{err}"
        );
    }

    /// A genuine floor state: the guild and four offering rooms cleared in
    /// order, each offer resolved by the scripted policy (two cards taken, then
    /// a replacement at the cap, then a skip) with the given humans.
    fn genuine_carry(humans: crate::rewards::cards::HumanSlots) -> RewardSnapshot {
        use crate::rewards::cards::{Choice, OfferContext};
        let ctx = OfferContext { held: &[], humans };
        let mut snap = run_of(&["act1_guild"]);
        for (i, room) in ["corral", "warren", "hoarder", "boiler"].iter().enumerate() {
            snap = snap.at_stage_clear(room).unwrap().1;
            let offer = snap.offer_for(room, &ctx).expect("the room offers");
            let choice = if i == 3 {
                Choice::Skip
            } else {
                Choice::first_card(&offer, &snap)
            };
            snap = snap.resolve_offer(&offer, &choice).unwrap();
        }
        snap
    }

    fn refused(snap: &RewardSnapshot) -> String {
        RewardSnapshot::decode_carry(&snap.encode_carry())
            .expect_err("a forged carry is refused")
            .to_string()
    }

    #[test]
    fn a_genuine_carry_replays_for_solo_and_two_player() {
        use crate::rewards::cards::HumanSlots;
        for humans in [HumanSlots::SOLO, HumanSlots::TWO_PLAYER] {
            let snap = genuine_carry(humans);
            assert_eq!(snap.offers.len(), 4);
            assert!(snap.offers.iter().any(|o| o.replaced.is_some()));
            assert!(snap.offers.iter().any(|o| o.taken.is_none()));
            let back = RewardSnapshot::decode_carry(&snap.encode_carry()).unwrap();
            assert_eq!(back, snap);
        }
        let two = genuine_carry(HumanSlots::TWO_PLAYER);
        let choosers: Vec<ChooserSlot> = two.offers.iter().map(|o| o.chooser).collect();
        assert_eq!(
            choosers,
            [
                ChooserSlot::P1,
                ChooserSlot::P2,
                ChooserSlot::P1,
                ChooserSlot::P2
            ]
        );
    }

    #[test]
    fn a_held_card_with_no_offer_is_refused() {
        let mut snap = run_of(&["act1_guild", "corral"]);
        snap.add_floor_modifier(rf("RF-01")).unwrap();
        let why = refused(&snap);
        assert!(why.contains("active cards"), "{why}");
        // A genuine floor with an extra card slipped in is refused too.
        let mut extra = genuine_carry(crate::rewards::cards::HumanSlots::SOLO);
        extra.modifiers.truncate(1);
        let want = extra.modifiers[0].id.clone();
        extra.modifiers[0].id = ["RF-01", "RF-03", "RF-05"]
            .iter()
            .map(|id| rf(id))
            .find(|id| *id != want)
            .unwrap();
        assert!(refused(&extra).contains("active cards"));
    }

    #[test]
    fn a_zeroed_or_altered_rng_is_refused() {
        let mut snap = genuine_carry(crate::rewards::cards::HumanSlots::SOLO);
        snap.rng = RngState(0);
        assert!(refused(&snap).contains("RNG state"));
        let mut fresh_floor = run_of(&["act1_guild", "corral"]);
        fresh_floor.rng = RngState(0);
        assert!(refused(&fresh_floor).contains("RNG state"));
    }

    #[test]
    fn an_offer_in_a_room_that_does_not_offer_is_refused() {
        use crate::rewards::cards::{Choice, HumanSlots, OfferContext};
        let ctx = OfferContext {
            held: &[],
            humans: HumanSlots::SOLO,
        };
        let mut snap = run_of(&["act1_guild", "corral"]);
        let offer = snap.offer_for("corral", &ctx).unwrap();
        snap = snap.resolve_offer(&offer, &Choice::Skip).unwrap();
        // Move the same record onto a rest room: the receipt can be made to chain.
        let mut forged = snap.clone();
        forged.stages = run_of(&["act1_guild", "rest_refuge"]).stages;
        forged.offers[0].stage = "rest_refuge".into();
        let ids: Vec<&str> = offer.cards.iter().map(FloorModifierId::as_str).collect();
        forged.offers[0].receipt = ClearReceipt::of_offer(forged.stages[1].receipt, &ids, 0);
        let why = refused(&forged);
        assert!(why.contains("not an offering room"), "{why}");
    }

    #[test]
    fn swapped_or_replaced_offer_cards_are_refused() {
        let snap = genuine_carry(crate::rewards::cards::HumanSlots::SOLO);
        // Cards that differ from the redraw, with a receipt that chains from them.
        let mut forged = snap.clone();
        let stage_receipt = forged
            .stages
            .iter()
            .find(|s| s.stage == forged.offers[0].stage)
            .unwrap()
            .receipt;
        let swapped: Vec<FloorModifierId> = forged.offers[0].cards.iter().rev().cloned().collect();
        let ids: Vec<&str> = swapped.iter().map(FloorModifierId::as_str).collect();
        forged.offers[0].receipt = ClearReceipt::of_offer(stage_receipt, &ids, 0);
        forged.offers[0].cards = swapped;
        forged.offers[0].taken = None;
        forged.offers[0].replaced = None;
        let why = refused(&forged);
        assert!(why.contains("not the seeded draw"), "{why}");
        // A different choice with the true cards: the active cards no longer fit.
        let mut other = snap.clone();
        other.offers[0].taken = other.offers[0].cards.last().cloned();
        let why = refused(&other);
        assert!(
            why.contains("active cards") || why.contains("seeded draw"),
            "{why}"
        );
        // Taking a card that is not in the offer is refused by the structure.
        let mut outside = snap.clone();
        outside.offers[0].taken = Some(rf("RF-04"));
        assert!(refused(&outside).contains("not one of the offered"));
    }

    #[test]
    fn a_wrong_chooser_is_refused() {
        use crate::rewards::cards::HumanSlots;
        // P2 at the first offer (ordinal 0) breaks the alternation, even with a
        // receipt that chains from it.
        let snap = genuine_carry(HumanSlots::SOLO);
        let mut forged = snap.clone();
        let stage_receipt = forged.stages[1].receipt;
        assert_eq!(forged.offers[0].stage, forged.stages[1].stage);
        let cards = forged.offers[0].cards.clone();
        let ids: Vec<&str> = cards.iter().map(FloorModifierId::as_str).collect();
        forged.offers[0].chooser = ChooserSlot::P2;
        forged.offers[0].receipt = ClearReceipt::of_offer(stage_receipt, &ids, 1);
        let why = refused(&forged);
        assert!(why.contains("alternation"), "{why}");
        // A chooser flipped without chaining the receipt fails the chain.
        let mut flipped = snap;
        flipped.offers[1].chooser = ChooserSlot::P2;
        let why = refused(&flipped);
        assert!(why.contains("does not chain"), "{why}");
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
