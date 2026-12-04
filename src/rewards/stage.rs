//! STAGE-BOUNDARY-01: the authoritative stage and floor boundary of the rewards.
//!
//! REW-Q5 (adopted): **a room of the floor run is a stage**, and the run's floor
//! end is the **floor exit**. The run layer ([`crate::f01_run::on_exit`]) emits
//! [`StageCleared`] when a room of the run is cleared and [`FloorExited`] at
//! `NextStep::FloorEnd`, each with a unique [`ClearReceipt`]. They are run-layer
//! facts, like `RoomFacts`: nothing here is read by the simulation, so they stay
//! outside every hashed sim state and every golden.
//!
//! This module also holds the versioned **lifetime rules** (the migration of the
//! provisional M1 encounter scope of REW-01, which only knew the attempt, the
//! checkpoint segment and `BossEngaged`): four nested scopes, five boundaries
//! and the item each scope holds. [`LIFETIME_RULES_VERSION`] is bumped when a
//! row of the table changes.
//!
//! | scope     | closes at                                            | holds                                  |
//! | --------- | ---------------------------------------------------- | -------------------------------------- |
//! | encounter | boss gate, respawn, restart, stage clear, floor exit | the chain, the momentum buff           |
//! | attempt   | restart, stage clear, floor exit                     | the payout dedupe                      |
//! | stage     | stage clear, floor exit                              | the per-stage offer (REW-C, live)      |
//! | floor     | floor exit                                           | the stage receipts, the offer receipts, the floor modifiers, the RNG state, the notoriety (EXT-3; a restart rolls it back to the room's entry state) and the sponsor receipts and grants |
//!
//! EXT-3 adds one more lifetime that is not a scope of its own: a **pending
//! supply** (a sponsor's one-room gift) is handed on by the rest room's stage
//! clear and closes at the stage clear of the combat room it applies to.
use serde::{Deserialize, Serialize};

/// The version of the lifetime rules (the table above and the transitions of
/// `RewardSnapshot`). Changing a row, not just a number, bumps it. Version 2
/// (REW-C): the per-stage offer is live (its receipt is floor-scoped, so a
/// cleared stage never mints a second offer), a floor modifier carries its
/// charges, which refill at the boundary of their own scope, and the floor holds
/// the RNG state. Version 3 (EXT-3): the notoriety, the sponsor receipts and the
/// sponsor grants are floor-scoped, and a pending supply lives for the one combat
/// room after its rest room.
pub const LIFETIME_RULES_VERSION: u32 = 3;

/// The floor id of Floor 1 (the id space is the run layer's; the rewards only
/// need it to be a stable `[a-z0-9_]` word).
pub const FLOOR_F01: &str = "f01";

/// The longest floor, stage or modifier id.
pub const MAX_ID_LEN: usize = 32;

/// A nested lifetime. A wider scope outlives every narrower one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RewardScope {
    /// One fight: ends at the boss gate, any death or restart.
    Encounter,
    /// One try of a stage: ends at a restart (a respawn is a checkpoint inside it).
    Attempt,
    /// One room of the run (REW-Q5).
    Stage,
    /// The floor: ends at the floor exit.
    Floor,
}

/// A moment the scopes can end at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Boundary {
    /// The boss gate (`BossEngaged`).
    BossEngaged,
    /// A checkpoint respawn after a death.
    Respawn,
    /// A restart of the attempt (or the room being launched again).
    Restart,
    /// The room is cleared ([`StageCleared`]).
    StageClear,
    /// The floor ends ([`FloorExited`]).
    FloorExit,
}

impl Boundary {
    pub const ALL: [Boundary; 5] = [
        Self::BossEngaged,
        Self::Respawn,
        Self::Restart,
        Self::StageClear,
        Self::FloorExit,
    ];
}

impl RewardScope {
    pub const ALL: [RewardScope; 4] = [Self::Encounter, Self::Attempt, Self::Stage, Self::Floor];

    /// Whether `boundary` ends this scope.
    pub const fn closes_at(self, boundary: Boundary) -> bool {
        match self {
            Self::Encounter => true,
            Self::Attempt => matches!(
                boundary,
                Boundary::Restart | Boundary::StageClear | Boundary::FloorExit
            ),
            Self::Stage => matches!(boundary, Boundary::StageClear | Boundary::FloorExit),
            Self::Floor => matches!(boundary, Boundary::FloorExit),
        }
    }
}

/// A piece of reward state with a lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RewardItem {
    /// The spectacle chain, its points and its categories.
    Chain,
    /// A momentum buff (`RM-CARL-01`, `RM-DONUT-01`).
    MomentumBuff,
    /// The per-scope payout dedupe.
    PayoutDedupe,
    /// REW-C's one team selection per stage (the offer being chosen; its
    /// receipt is floor-scoped, see [`crate::rewards::cards::OfferReceipt`]).
    StageOffer,
    /// A stage clear receipt of the floor.
    StageReceipt,
    /// An active floor modifier with its charges (REW-C).
    FloorModifier,
    /// EXT-3: a hero's notoriety points, counted categories and crossed
    /// milestones.
    Notoriety,
    /// EXT-3: a sponsor eligibility receipt and the one grant that resolves it.
    SponsorReceipt,
}

impl RewardItem {
    pub const ALL: [RewardItem; 8] = [
        Self::Chain,
        Self::MomentumBuff,
        Self::PayoutDedupe,
        Self::StageOffer,
        Self::StageReceipt,
        Self::FloorModifier,
        Self::Notoriety,
        Self::SponsorReceipt,
    ];

    /// The scope the item lives in.
    pub const fn scope(self) -> RewardScope {
        match self {
            Self::Chain | Self::MomentumBuff => RewardScope::Encounter,
            Self::PayoutDedupe => RewardScope::Attempt,
            Self::StageOffer => RewardScope::Stage,
            Self::StageReceipt | Self::FloorModifier | Self::Notoriety | Self::SponsorReceipt => {
                RewardScope::Floor
            }
        }
    }

    /// Whether the item is still there after `boundary`.
    pub const fn survives(self, boundary: Boundary) -> bool {
        !self.scope().closes_at(boundary)
    }
}

/// A unique, deterministic receipt of a stage clear or a floor exit: an FNV-1a
/// 64 chain over the floor id, the stage id, the ordinal and the previous
/// receipt, so clearing the same stage twice yields the same receipt (the clear
/// is recorded once) and no two stages of a floor share one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClearReceipt(pub u64);

impl ClearReceipt {
    /// The chain seed of a floor (the "previous" receipt of its first stage).
    pub fn seed(floor: &str) -> Self {
        Self(fnv(&[b"stage-chain-seed-v1", floor.as_bytes()]))
    }

    /// The receipt of the stage `stage` as the `ordinal`-th distinct stage of
    /// `floor`, after the receipt `prev`.
    pub fn of_stage(prev: Self, floor: &str, stage: &str, ordinal: u32) -> Self {
        Self(fnv(&[
            b"stage-clear-v1",
            &prev.0.to_le_bytes(),
            floor.as_bytes(),
            &[0],
            stage.as_bytes(),
            &[0],
            &ordinal.to_le_bytes(),
        ]))
    }

    /// The receipt of the offer of the stage whose clear receipt is `stage`:
    /// the offered card ids in offer order and the chooser slot (0 or 1).
    pub fn of_offer(stage: Self, cards: &[&str], chooser: u8) -> Self {
        let mut parts: Vec<&[u8]> = vec![b"stage-offer-v1"];
        let receipt = stage.0.to_le_bytes();
        parts.push(&receipt);
        for card in cards {
            parts.push(card.as_bytes());
        }
        let chooser = [chooser];
        parts.push(&chooser);
        Self(fnv(&parts))
    }

    /// EXT-3: the eligibility receipt of `milestone` for the hero `hero` (0 Carl,
    /// 1 Donut) on `floor`. It depends on nothing else, so a replay, a restart or
    /// a duplicate clear can never mint a second receipt for the same pair.
    pub fn of_sponsor(floor: &str, hero: u8, milestone: &str) -> Self {
        Self(fnv(&[
            b"sponsor-receipt-v1",
            floor.as_bytes(),
            &[hero],
            milestone.as_bytes(),
        ]))
    }

    /// The receipt of the floor exit after `stages` distinct stage clears.
    pub fn of_floor_exit(prev: Self, floor: &str, stages: u32) -> Self {
        Self(fnv(&[
            b"floor-exit-v1",
            &prev.0.to_le_bytes(),
            floor.as_bytes(),
            &[0],
            &stages.to_le_bytes(),
        ]))
    }

    pub fn hex(self) -> String {
        format!("{:016x}", self.0)
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        if text.len() != 16
            || !text
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(format!(
                "a clear receipt is 16 lowercase hex digits, got {text:?}"
            ));
        }
        u64::from_str_radix(text, 16)
            .map(Self)
            .map_err(|e| e.to_string())
    }
}

impl From<ClearReceipt> for String {
    fn from(receipt: ClearReceipt) -> Self {
        receipt.hex()
    }
}

impl TryFrom<String> for ClearReceipt {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        Self::parse(&text)
    }
}

impl Serialize for ClearReceipt {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.hex())
    }
}

impl<'de> Deserialize<'de> for ClearReceipt {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

fn fnv(parts: &[&[u8]]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for part in parts {
        for &byte in *part {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        // A separator, so ("ab", "c") and ("a", "bc") differ.
        h ^= 0xff;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Whether `id` is a floor or stage id: 1 to [`MAX_ID_LEN`] of `[a-z0-9_]`.
pub fn valid_stage_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// A floor modifier id (REW-C's catalogue ids, for example `RF-01`): 1 to
/// [`MAX_ID_LEN`] of `[A-Za-z0-9_-]`. The catalogue
/// ([`crate::rewards::cards`]) says which ids are real cards.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct FloorModifierId(String);

impl FloorModifierId {
    pub fn new(id: &str) -> Result<Self, String> {
        if id.is_empty()
            || id.len() > MAX_ID_LEN
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(format!(
                "a floor modifier id is 1 to {MAX_ID_LEN} of A-Z a-z 0-9 _ -, got {id:?}"
            ));
        }
        Ok(Self(id.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<FloorModifierId> for String {
    fn from(id: FloorModifierId) -> Self {
        id.0
    }
}

impl TryFrom<String> for FloorModifierId {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        Self::new(&text)
    }
}

/// A stage clear as the run layer recorded it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageClear {
    pub stage: String,
    pub receipt: ClearReceipt,
}

/// STAGE-BOUNDARY-01: a room of the run was cleared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageCleared {
    pub floor: String,
    pub stage: String,
    /// The 0-based position among the floor's distinct stage clears.
    pub ordinal: u32,
    pub receipt: ClearReceipt,
    /// Whether this clear was recorded now. `false` for a stage re-entered after
    /// it was already cleared on this floor: the receipt is the original one and
    /// nothing is recorded twice.
    pub first: bool,
}

/// STAGE-BOUNDARY-01: the floor ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloorExited {
    pub floor: String,
    pub receipt: ClearReceipt,
    pub stages_cleared: u32,
    /// The floor modifiers removed by the exit.
    pub removed_modifiers: Vec<FloorModifierId>,
    /// EXT-3: the sponsor receipts that never got their one result (the floor
    /// ended first). They are dropped with everything else and counted here.
    pub dropped_sponsor_receipts: u32,
}

/// A run-layer fact of the floor run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunEvent {
    StageCleared(StageCleared),
    FloorExited(FloorExited),
    /// EXT-3: the clear minted a sponsor eligibility receipt (REW-06).
    SponsorReceipt(crate::rewards::sponsor::SponsorReceipt),
}

impl RunEvent {
    /// The stdout line of the event (one line, key=value).
    pub fn line(&self) -> String {
        match self {
            Self::StageCleared(e) => format!(
                "REWARD_STAGE_CLEARED floor={} stage={} ordinal={} receipt={} first={}",
                e.floor,
                e.stage,
                e.ordinal,
                e.receipt.hex(),
                e.first
            ),
            Self::SponsorReceipt(r) => format!(
                "REWARD_SPONSOR_RECEIPT room={} hero={} milestone={} receipt={} tick={}",
                r.room,
                r.hero,
                r.milestone,
                r.id.hex(),
                r.tick
            ),
            Self::FloorExited(e) => format!(
                "REWARD_FLOOR_EXITED floor={} receipt={} stages={} removed_modifiers={} dropped_sponsor_receipts={}",
                e.floor,
                e.receipt.hex(),
                e.stages_cleared,
                e.removed_modifiers.len(),
                e.dropped_sponsor_receipts
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scopes_nest_and_the_boundaries_close_them_in_order() {
        use Boundary::*;
        use RewardScope::*;
        // Every boundary closes the encounter; the floor only closes at the exit.
        for b in Boundary::ALL {
            assert!(Encounter.closes_at(b), "{b:?}");
        }
        assert!(!Attempt.closes_at(BossEngaged) && !Attempt.closes_at(Respawn));
        assert!(Attempt.closes_at(Restart));
        assert!(!Stage.closes_at(Restart) && !Stage.closes_at(Respawn));
        assert!(Stage.closes_at(StageClear));
        for b in [BossEngaged, Respawn, Restart, StageClear] {
            assert!(!Floor.closes_at(b), "{b:?}");
        }
        assert!(Floor.closes_at(FloorExit));
        // A wider scope never closes where a narrower one stays open.
        for b in Boundary::ALL {
            let closed: Vec<bool> = RewardScope::ALL.iter().map(|s| s.closes_at(b)).collect();
            assert!(closed.windows(2).all(|w| w[0] || !w[1]), "{b:?} {closed:?}");
        }
    }

    #[test]
    fn each_item_lives_in_exactly_the_scope_the_rewards_spec_names() {
        use RewardItem::*;
        use RewardScope::*;
        assert_eq!(Chain.scope(), Encounter);
        assert_eq!(MomentumBuff.scope(), Encounter);
        assert_eq!(PayoutDedupe.scope(), Attempt);
        assert_eq!(StageOffer.scope(), Stage);
        assert_eq!(StageReceipt.scope(), Floor);
        assert_eq!(FloorModifier.scope(), Floor);
        assert_eq!(Notoriety.scope(), Floor);
        assert_eq!(SponsorReceipt.scope(), Floor);
        // Momentum is dropped at a stage clear; the floor modifiers are kept; the
        // floor exit removes everything; a respawn removes only the encounter.
        assert!(!MomentumBuff.survives(Boundary::StageClear));
        assert!(FloorModifier.survives(Boundary::StageClear));
        assert!(StageReceipt.survives(Boundary::StageClear));
        assert!(
            Notoriety.survives(Boundary::StageClear)
                && SponsorReceipt.survives(Boundary::StageClear)
        );
        assert!(!StageOffer.survives(Boundary::StageClear));
        for item in RewardItem::ALL {
            assert!(!item.survives(Boundary::FloorExit), "{item:?}");
        }
        for item in [
            FloorModifier,
            StageReceipt,
            StageOffer,
            PayoutDedupe,
            Notoriety,
            SponsorReceipt,
        ] {
            assert!(item.survives(Boundary::Respawn), "{item:?}");
        }
        assert!(!MomentumBuff.survives(Boundary::Respawn));
        assert!(PayoutDedupe.survives(Boundary::BossEngaged));
        assert!(!PayoutDedupe.survives(Boundary::Restart));
    }

    #[test]
    fn receipts_are_deterministic_chained_and_distinct() {
        let seed = ClearReceipt::seed(FLOOR_F01);
        let a = ClearReceipt::of_stage(seed, FLOOR_F01, "corral", 0);
        assert_eq!(a, ClearReceipt::of_stage(seed, FLOOR_F01, "corral", 0));
        let b = ClearReceipt::of_stage(a, FLOOR_F01, "warren", 1);
        let swapped = ClearReceipt::of_stage(seed, FLOOR_F01, "warren", 0);
        assert!(a != b && a != swapped && b != swapped);
        // The separator keeps ("ab","c") and ("a","bc") apart.
        assert_ne!(
            ClearReceipt::of_stage(seed, "ab", "c", 0),
            ClearReceipt::of_stage(seed, "a", "bc", 0)
        );
        // The floor exit never collides with a stage receipt.
        assert_ne!(ClearReceipt::of_floor_exit(b, FLOOR_F01, 2), b);
        assert_eq!(ClearReceipt::parse(&a.hex()).unwrap(), a);
        assert!(ClearReceipt::parse("0xabc").is_err());
        assert!(ClearReceipt::parse("ABCDEF0123456789").is_err());
        assert!(ClearReceipt::parse("abc").is_err());
    }

    #[test]
    fn ids_are_validated() {
        assert!(valid_stage_id("rest_refuge") && valid_stage_id("f01"));
        for bad in ["", "Corral", "a b", "a-b", &"x".repeat(MAX_ID_LEN + 1)] {
            assert!(!valid_stage_id(bad), "{bad:?}");
        }
        assert!(FloorModifierId::new("RF-01").is_ok());
        for bad in ["", "RF 01", "RF;01", &"R".repeat(MAX_ID_LEN + 1)] {
            assert!(FloorModifierId::new(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_event_lines_are_single_key_value_lines() {
        let seed = ClearReceipt::seed(FLOOR_F01);
        let receipt = ClearReceipt::of_stage(seed, FLOOR_F01, "bos", 0);
        let line = RunEvent::StageCleared(StageCleared {
            floor: FLOOR_F01.into(),
            stage: "bos".into(),
            ordinal: 0,
            receipt,
            first: true,
        })
        .line();
        assert!(line.starts_with("REWARD_STAGE_CLEARED floor=f01 stage=bos ordinal=0 receipt="));
        assert!(line.ends_with(" first=true") && !line.contains('\n'));
        let exit = RunEvent::FloorExited(FloorExited {
            floor: FLOOR_F01.into(),
            receipt,
            stages_cleared: 1,
            removed_modifiers: Vec::new(),
            dropped_sponsor_receipts: 0,
        })
        .line();
        assert!(exit.starts_with("REWARD_FLOOR_EXITED floor=f01 receipt="));
        assert!(exit.ends_with(" stages=1 removed_modifiers=0 dropped_sponsor_receipts=0"));
    }
}
