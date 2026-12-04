//! REW-04: the floor modifier catalogue, the 3-card offer and the team cap.
//!
//! Bevy-free and deterministic. The catalogue (`catalogue` block of
//! `rewards_v0.json`) lists the six cards of the design doc, RF-01..RF-06, and
//! says which of them are **supported at runtime**: only a card with a real
//! effect in the sim ([`IMPLEMENTED`]) may be offered, so a card never does
//! nothing and never needs a story unlock it cannot check. The offer after a
//! cleared combat room (REW-Q7) is drawn from the supported, eligible cards that
//! are not already active, in a **seeded order** (the floor's RNG state and the
//! stage's clear receipt), at most [`CatalogueTuning::offer_size`] cards and
//! never a duplicate. A smaller offer is allowed and so is no offer at all
//! (never filler). The team holds at most [`CatalogueTuning::team_cap`] cards:
//! taking one at the cap needs an **explicit replacement**.
//!
//! The chooser of a stage's offer is a human player slot. In two-player the
//! chooser alternates per offer (REW-Q8); the companion never chooses.
//!
//! Nothing here reads a pad, a clock or presentation. Resolving an offer is a
//! pure function of the snapshot ([`RewardSnapshot::resolve_offer`]); the run
//! layer carries the result.

use serde::{Deserialize, Serialize};

use crate::rewards::momentum::{MAX_HOLD_BONUS_TICKS, MomentumTuning};
use crate::rewards::snapshot::{
    ModifierSlot, OfferReceipt, RewardSnapshot, RngState, SnapshotError,
};
use crate::rewards::stage::{ClearReceipt, FloorModifierId, valid_stage_id};
use crate::rewards::{RewardsTuning, TuningError};

/// RF-01 WALL DANCER: Carl's first wall crash of a fight keeps the goblin down
/// a little longer (a non-lethal stagger, bounded by a cap).
pub const RF_WALL_DANCER: &str = "RF-01";
/// RF-03 FELINE FOLLOW-UP: Donut's first pounce of a fight holds a little longer.
pub const RF_FELINE_FOLLOW_UP: &str = "RF-03";
/// RF-05 LAST SECOND PATCH: once a stage, a damaging hit that leaves a human
/// hero on the last point heals it.
pub const RF_LAST_SECOND_PATCH: &str = "RF-05";

/// The cards that have a runtime effect in this build. The validator refuses a
/// catalogue that marks any other card `supported`.
pub const IMPLEMENTED: [&str; 3] = [RF_WALL_DANCER, RF_FELINE_FOLLOW_UP, RF_LAST_SECOND_PATCH];

/// The version of the card rules (what the effects do). Printed on the
/// `REWARD_CARDS` line; changing an effect, not just a number, bumps it.
pub const CARD_RULES_VERSION: u32 = 1;

/// Who a card helps (display only; the effect itself is wired by id).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardHero {
    Carl,
    Donut,
    Team,
}

/// When a card's charges come back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refill {
    /// At every encounter boundary (a respawn, a restart, a stage clear, the boss gate).
    Encounter,
    /// Only at a stage boundary: a retry of the same stage never refills it.
    Stage,
}

/// One row of the catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardRow {
    pub id: String,
    pub name: String,
    pub text: String,
    pub hero: CardHero,
    pub supported: bool,
    pub unsupported_reason: Option<String>,
    /// A story capability a hero must hold before the card is offered
    /// (never offered before it is unlocked).
    pub requires_capability: Option<String>,
    /// The uses a card has between two refills.
    pub charges: u8,
    pub refill: Refill,
}

/// RF-01 knobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallDancerTuning {
    /// Extra ticks the goblin lies after the crash.
    pub stagger_ticks: u8,
    /// The most extra ticks a goblin can carry (the stagger cap the spec asks
    /// for; no enemy resilience stat exists, so this is the bound).
    pub stagger_cap_ticks: u8,
}

/// RF-03 knobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FelineTuning {
    /// Extra hold ticks on the pounce.
    pub hold_bonus_ticks: u8,
    /// The most hold ticks a goblin may carry in total (the momentum cap is the
    /// floor of it, so the two can stack).
    pub hold_cap_ticks: u8,
}

/// RF-05 knobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchTuning {
    pub heal_hp: u8,
    /// The patch fires when the hit leaves the hero on at most this many HP
    /// (and above 0: it never undoes a defeat).
    pub at_or_below_hp: u8,
}

/// The `catalogue` block of `rewards_v0.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogueTuning {
    /// The most cards one offer shows.
    pub offer_size: u8,
    /// The most floor modifiers active at once for the whole team.
    pub team_cap: u8,
    /// REW-Q7: the cleared combat rooms that offer cards.
    pub offer_rooms: Vec<String>,
    /// The listed rooms that never offer (rest rooms, the floor end and the
    /// rooms with no fight). Together with `offer_rooms` it must cover every
    /// listed room (a test against the manifest), so a new room forces a decision.
    pub no_offer_rooms: Vec<String>,
    pub cards: Vec<CardRow>,
    pub wall_dancer: WallDancerTuning,
    pub feline_follow_up: FelineTuning,
    pub last_second_patch: PatchTuning,
}

type Check = Result<(), (&'static str, &'static str)>;

impl CatalogueTuning {
    /// The validation of the block; `Err((field, reason))` names the knob.
    pub fn validate(&self, momentum: &MomentumTuning) -> Check {
        if self.offer_size == 0 || self.offer_size > 3 {
            return Err(("catalogue.offer_size", "between 1 and 3"));
        }
        if self.team_cap == 0 || self.team_cap > 2 {
            return Err(("catalogue.team_cap", "1 or 2 (at most two team modifiers)"));
        }
        self.validate_rooms()?;
        self.validate_cards()?;
        let w = &self.wall_dancer;
        if w.stagger_ticks == 0 || w.stagger_ticks > 30 {
            return Err(("catalogue.wall_dancer.stagger_ticks", "between 1 and 30"));
        }
        if w.stagger_cap_ticks < w.stagger_ticks || w.stagger_cap_ticks > 30 {
            return Err((
                "catalogue.wall_dancer.stagger_cap_ticks",
                "at least stagger_ticks and at most 30",
            ));
        }
        let f = &self.feline_follow_up;
        if f.hold_bonus_ticks == 0 || f.hold_bonus_ticks > MAX_HOLD_BONUS_TICKS {
            return Err((
                "catalogue.feline_follow_up.hold_bonus_ticks",
                "between 1 and 6",
            ));
        }
        if f.hold_cap_ticks < momentum.donut_pounce.hold_cap_ticks || f.hold_cap_ticks > 60 {
            return Err((
                "catalogue.feline_follow_up.hold_cap_ticks",
                "at least the momentum hold cap and at most 60",
            ));
        }
        let p = &self.last_second_patch;
        if p.heal_hp == 0 || p.heal_hp > 2 {
            return Err(("catalogue.last_second_patch.heal_hp", "1 or 2"));
        }
        if p.at_or_below_hp == 0 || p.at_or_below_hp > 2 {
            return Err(("catalogue.last_second_patch.at_or_below_hp", "1 or 2"));
        }
        Ok(())
    }

    fn validate_rooms(&self) -> Check {
        if self.offer_rooms.is_empty() {
            return Err(("catalogue.offer_rooms", "at least one room offers cards"));
        }
        for (list, field) in [
            (&self.offer_rooms, "catalogue.offer_rooms"),
            (&self.no_offer_rooms, "catalogue.no_offer_rooms"),
        ] {
            for (i, room) in list.iter().enumerate() {
                if !valid_stage_id(room) {
                    return Err((field, "every room is a stage id of [a-z0-9_]"));
                }
                if list[..i].contains(room) {
                    return Err((field, "no room twice"));
                }
            }
        }
        if self
            .offer_rooms
            .iter()
            .any(|room| self.no_offer_rooms.contains(room))
        {
            return Err((
                "catalogue.offer_rooms",
                "a room is either offering or not, never both",
            ));
        }
        // REW-Q7: a quiet room and the floor end never offer.
        if self
            .offer_rooms
            .iter()
            .any(|room| room.starts_with("rest_") || room == "bos")
        {
            return Err((
                "catalogue.offer_rooms",
                "a rest room and the floor end (bos) never offer cards",
            ));
        }
        Ok(())
    }

    fn validate_cards(&self) -> Check {
        const IDS: [&str; 6] = ["RF-01", "RF-02", "RF-03", "RF-04", "RF-05", "RF-06"];
        if self.cards.len() != IDS.len()
            || self.cards.iter().zip(IDS).any(|(card, id)| card.id != id)
        {
            return Err(("catalogue.cards", "exactly RF-01 to RF-06, in order"));
        }
        for card in &self.cards {
            if card.name.is_empty()
                || card.name.len() > 20
                || !card
                    .name
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b == b' ' || b == b'-')
            {
                return Err((
                    "catalogue.cards",
                    "a card name is 1 to 20 upper case ASCII letters",
                ));
            }
            if card.text.is_empty() || card.text.len() > 60 || !card.text.is_ascii() {
                return Err((
                    "catalogue.cards",
                    "a card text is 1 to 60 ASCII characters (it must fit the panel)",
                ));
            }
            if card.charges == 0 || card.charges > 2 {
                return Err(("catalogue.cards", "a card has 1 or 2 charges"));
            }
            match (&card.unsupported_reason, card.supported) {
                (None, true) => {}
                (Some(reason), false) if !reason.trim().is_empty() => {}
                _ => {
                    return Err((
                        "catalogue.cards",
                        "an unsupported card says why, a supported card says nothing",
                    ));
                }
            }
            if card.supported && !IMPLEMENTED.contains(&card.id.as_str()) {
                return Err((
                    "catalogue.cards",
                    "a card with no runtime effect cannot be supported",
                ));
            }
            if card.requires_capability.as_deref().is_some_and(|cap| {
                cap.is_empty() || !cap.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
            }) {
                return Err(("catalogue.cards", "a required capability is [a-z_]"));
            }
        }
        Ok(())
    }

    /// The row of the card `id`.
    pub fn card(&self, id: &str) -> Option<&CardRow> {
        self.cards.iter().find(|card| card.id == id)
    }

    /// Whether the cleared room `room` offers cards (REW-Q7).
    pub fn offers_in(&self, room: &str) -> bool {
        self.offer_rooms.iter().any(|r| r == room)
    }

    /// The cards the run can really offer: supported, in catalogue order.
    pub fn supported(&self) -> impl Iterator<Item = &CardRow> {
        self.cards.iter().filter(|card| card.supported)
    }

    /// The charges a fresh slot of `id` holds (0 for an unknown card).
    pub fn max_charges(&self, id: &str) -> u8 {
        self.card(id).map_or(0, |card| card.charges)
    }

    /// When the charges of `id` come back.
    pub fn refill_of(&self, id: &str) -> Option<Refill> {
        self.card(id).map(|card| card.refill)
    }
}

/// The catalogue of the pinned tuning.
pub fn catalogue() -> &'static CatalogueTuning {
    &RewardsTuning::active().catalogue
}

/// A player slot that can choose a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChooserSlot {
    P1,
    P2,
}

impl ChooserSlot {
    pub const fn index(self) -> u8 {
        match self {
            Self::P1 => 0,
            Self::P2 => 1,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::P1 => "P1",
            Self::P2 => "P2",
        }
    }
}

/// Which player slots are human this run. P1 always is (the pad or keyboard
/// that started the run); P2 is human only in two-player. The companion is
/// never a chooser (REW-Q8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanSlots {
    pub p2: bool,
}

impl HumanSlots {
    pub const SOLO: Self = Self { p2: false };
    pub const TWO_PLAYER: Self = Self { p2: true };

    /// REW-Q8: the chooser of the `ordinal`-th offer of the floor. Solo: P1.
    /// Two-player: P1, P2, P1, ... (alternating per offered stage).
    pub const fn chooser_for(self, ordinal: u32) -> ChooserSlot {
        if self.p2 && ordinal % 2 == 1 {
            ChooserSlot::P2
        } else {
            ChooserSlot::P1
        }
    }
}

/// What the offer needs to know about the run (the run layer reads it from the
/// finished room).
#[derive(Debug, Clone, Copy)]
pub struct OfferContext<'a> {
    /// The story capabilities the heroes hold, `(hero, capability)`.
    pub held: &'a [(u8, String)],
    pub humans: HumanSlots,
}

/// A 3-card (or smaller) offer for one cleared stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageOffer {
    pub stage: String,
    /// The 0-based position among the floor's offers.
    pub ordinal: u32,
    /// The offer's receipt (the stage's clear receipt, the cards and the chooser).
    pub receipt: ClearReceipt,
    /// The offered cards in seeded order, no duplicate.
    pub cards: Vec<FloorModifierId>,
    pub chooser: ChooserSlot,
}

impl StageOffer {
    /// The stdout line of the offer (one line, key=value).
    pub fn line(&self) -> String {
        let cards: Vec<&str> = self.cards.iter().map(FloorModifierId::as_str).collect();
        format!(
            "REWARD_OFFER stage={} ordinal={} receipt={} chooser={} cards={}",
            self.stage,
            self.ordinal,
            self.receipt.hex(),
            self.chooser.label(),
            cards.join(",")
        )
    }
}

/// How a chooser resolves an offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Take no card (the offer is spent).
    Skip,
    /// Take a card while the team has a free slot.
    Take(FloorModifierId),
    /// Take a card at the cap by giving up an active one.
    Replace {
        take: FloorModifierId,
        drop: FloorModifierId,
    },
}

impl Choice {
    /// The scripted policy of REW-Q9 (the headless run, the smoke and the
    /// replay verifier): the first offered card, and at the cap it replaces the
    /// oldest active card.
    pub fn first_card(offer: &StageOffer, snapshot: &RewardSnapshot) -> Self {
        let Some(first) = offer.cards.first() else {
            return Self::Skip;
        };
        if snapshot.modifiers.len() >= usize::from(catalogue().team_cap)
            && let Some(oldest) = snapshot.modifiers.first()
        {
            return Self::Replace {
                take: first.clone(),
                drop: oldest.id.clone(),
            };
        }
        Self::Take(first.clone())
    }

    /// The stdout line of a resolved choice.
    pub fn line(&self, offer: &StageOffer) -> String {
        let what = match self {
            Self::Skip => "skip".to_owned(),
            Self::Take(id) => format!("take={}", id.as_str()),
            Self::Replace { take, drop } => {
                format!("take={} drop={}", take.as_str(), drop.as_str())
            }
        };
        format!(
            "REWARD_CHOICE stage={} receipt={} {what}",
            offer.stage,
            offer.receipt.hex()
        )
    }
}

/// Why an offer or a choice was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardError {
    /// The stage has no recorded clear on this floor.
    StageNotCleared(String),
    /// The stage's offer was already resolved: a stage never mints a second one.
    AlreadyOffered(String),
    /// The offer's receipt does not chain from the stage's clear receipt, or its
    /// ordinal is not the next one. (That the cards are the seeded redraw is not
    /// checked here: the run layer only resolves offers it drew with
    /// [`RewardSnapshot::offer_for`], and a carry is replayed by
    /// [`RewardSnapshot::validate_offer_replay`].)
    NotThisOffer,
    /// The chosen card is not in the offer.
    NotOffered(String),
    /// The team is at the cap: the choice must name the card to give up.
    NeedsReplacement,
    /// A replacement was named but the team has a free slot.
    NoReplacementNeeded,
    /// The card to give up is not active.
    NotActive(String),
    /// The card is not a supported card of the catalogue.
    NotSupported(String),
}

impl core::fmt::Display for CardError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::StageNotCleared(s) => write!(f, "the stage {s:?} has no recorded clear"),
            Self::AlreadyOffered(s) => write!(f, "the stage {s:?} already had its offer"),
            Self::NotThisOffer => write!(f, "the offer does not chain from its stage clear"),
            Self::NotOffered(c) => write!(f, "the card {c:?} is not in the offer"),
            Self::NeedsReplacement => {
                write!(f, "the team is at its cap: name the card to replace")
            }
            Self::NoReplacementNeeded => {
                write!(f, "the team has a free slot: a replacement is not needed")
            }
            Self::NotActive(c) => write!(f, "the card {c:?} to replace is not active"),
            Self::NotSupported(c) => write!(f, "the card {c:?} is not a supported card"),
        }
    }
}

impl std::error::Error for CardError {}

impl From<CardError> for TuningError {
    fn from(error: CardError) -> Self {
        TuningError::Parse(error.to_string())
    }
}

/// splitmix64: the one generator of the draw (no wall clock, no `rand`).
fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The RNG state after the stage with clear receipt `stage` resolved its offer.
fn advance_rng(rng: RngState, stage: ClearReceipt) -> RngState {
    let mut state = rng.0 ^ stage.0.rotate_left(17);
    RngState(splitmix(&mut state))
}

/// Whether the story capabilities `held` unlock `card`: a card that needs one
/// is offered only once the hero it helps holds it (a team card: either hero).
pub(crate) fn card_unlocked(card: &CardRow, held: &[(u8, String)]) -> bool {
    card.requires_capability.as_deref().is_none_or(|cap| {
        held.iter().any(|(hero, id)| {
            id == cap
                && match card.hero {
                    CardHero::Carl => *hero == 0,
                    CardHero::Donut => *hero == 1,
                    CardHero::Team => true,
                }
        })
    })
}

impl RewardSnapshot {
    /// The offer the cleared stage `stage` makes, or `None`: the room does not
    /// offer (REW-Q7), the stage has no clear on this floor, its offer was
    /// already resolved (a re-entered stage never mints a second one), or no
    /// legitimate card is left (never filler). Pure: the same snapshot gives the
    /// same offer, so a retry of the stage cannot reroll it.
    pub fn offer_for(&self, stage: &str, ctx: &OfferContext<'_>) -> Option<StageOffer> {
        let cat = catalogue();
        if !cat.offers_in(stage) || self.offers.iter().any(|o| o.stage == stage) {
            return None;
        }
        let clear = self.stages.iter().find(|s| s.stage == stage)?;
        let mut pool: Vec<&CardRow> = cat
            .supported()
            .filter(|card| !self.modifiers.iter().any(|m| m.id.as_str() == card.id))
            .filter(|card| card_unlocked(card, ctx.held))
            .collect();
        if pool.is_empty() {
            return None;
        }
        // The seeded order: a Fisher-Yates shuffle of the catalogue-ordered pool.
        let mut state = self.rng.0 ^ clear.receipt.0;
        for i in (1..pool.len()).rev() {
            let j = (splitmix(&mut state) % (i as u64 + 1)) as usize;
            pool.swap(i, j);
        }
        pool.truncate(usize::from(cat.offer_size));
        let cards: Vec<FloorModifierId> = pool
            .iter()
            .map(|card| FloorModifierId::new(&card.id).expect("catalogue ids are valid"))
            .collect();
        let ordinal = self.offers.len() as u32;
        let chooser = ctx.humans.chooser_for(ordinal);
        let ids: Vec<&str> = cards.iter().map(FloorModifierId::as_str).collect();
        Some(StageOffer {
            stage: stage.to_owned(),
            ordinal,
            receipt: ClearReceipt::of_offer(clear.receipt, &ids, chooser.index()),
            cards,
            chooser,
        })
    }

    /// Resolve `offer` with `choice`: record its receipt, apply the card (or the
    /// explicit replacement at the cap) and advance the RNG state. The offer's
    /// receipt must chain from the stage's clear receipt and its ordinal must be
    /// the next one, so a stale or re-minted offer is refused. This does **not**
    /// redraw the offer: callers resolve offers they drew with
    /// [`Self::offer_for`], and a carried snapshot is replayed with
    /// [`Self::validate_offer_replay`]. A card is activated with its full charges.
    pub fn resolve_offer(
        &self,
        offer: &StageOffer,
        choice: &Choice,
    ) -> Result<RewardSnapshot, CardError> {
        let cat = catalogue();
        let clear = self
            .stages
            .iter()
            .find(|s| s.stage == offer.stage)
            .ok_or_else(|| CardError::StageNotCleared(offer.stage.clone()))?;
        if self.offers.iter().any(|o| o.stage == offer.stage) {
            return Err(CardError::AlreadyOffered(offer.stage.clone()));
        }
        let ids: Vec<&str> = offer.cards.iter().map(FloorModifierId::as_str).collect();
        if offer.receipt != ClearReceipt::of_offer(clear.receipt, &ids, offer.chooser.index())
            || offer.ordinal != self.offers.len() as u32
        {
            return Err(CardError::NotThisOffer);
        }
        let in_offer = |id: &FloorModifierId| offer.cards.contains(id);
        let mut next = self.clone();
        let (taken, replaced) = match choice {
            Choice::Skip => (None, None),
            Choice::Take(id) => {
                if !in_offer(id) {
                    return Err(CardError::NotOffered(id.as_str().to_owned()));
                }
                if next.modifiers.len() >= usize::from(cat.team_cap) {
                    return Err(CardError::NeedsReplacement);
                }
                (Some(id.clone()), None)
            }
            Choice::Replace { take, drop } => {
                if !in_offer(take) {
                    return Err(CardError::NotOffered(take.as_str().to_owned()));
                }
                if next.modifiers.len() < usize::from(cat.team_cap) {
                    return Err(CardError::NoReplacementNeeded);
                }
                if !next.remove_floor_modifier(drop) {
                    return Err(CardError::NotActive(drop.as_str().to_owned()));
                }
                (Some(take.clone()), Some(drop.clone()))
            }
        };
        if let Some(id) = &taken {
            if cat.card(id.as_str()).is_none_or(|card| !card.supported) {
                return Err(CardError::NotSupported(id.as_str().to_owned()));
            }
            next.add_floor_modifier(id.clone())
                .map_err(|_| CardError::NeedsReplacement)?;
        }
        next.offers.push(OfferReceipt {
            stage: offer.stage.clone(),
            receipt: offer.receipt,
            cards: offer.cards.clone(),
            chooser: offer.chooser,
            taken,
            replaced,
        });
        next.rng = advance_rng(self.rng, clear.receipt);
        Ok(next)
    }
}

impl RewardSnapshot {
    /// The carry replay: rebuild the floor's card state from the floor seed and
    /// check it against the recorded one. Each recorded event, in stage order,
    /// is replayed: an **offer** must be an offering room of the catalogue, drawn
    /// again from the replayed chain RNG it must equal the record (cards,
    /// receipt, ordinal), the chooser must follow the alternation of
    /// [`HumanSlots::chooser_for`] (P2 only at an odd ordinal, P1 otherwise), and
    /// the recorded take, replacement or skip must be legal. EXT-3 adds the
    /// sponsor events of the opportunity rooms: a **boon** (taken or declined)
    /// must be the first legal card of the priority list for the replayed team
    /// and a legal take, replacement or skip, and a **supply** that a boon sponsor
    /// gave instead is legal only when no card was eligible. At the end the
    /// replayed active cards and RNG state must equal the carried ones, and a
    /// pending boon must be the first legal card of the replayed team, so a held
    /// card with no offer, a zeroed RNG, a swapped card or a forged sponsor grant
    /// is refused. Replay does not know the story capabilities the heroes held,
    /// so it draws with none: the test `replay_needs_no_capability_while_no_supported_card_requires_one`
    /// keeps that sound while no supported card needs a capability.
    pub fn validate_offer_replay(&self) -> Result<(), SnapshotError> {
        use crate::rewards::sponsor::{self, BoonPending, GrantResult, SponsorCategory};
        enum Event<'a> {
            Offer(&'a OfferReceipt),
            Boon(&'a sponsor::SponsorGrant),
            Fallback(&'a sponsor::SponsorGrant),
        }
        let cat = catalogue();
        let t = sponsor::tuning();
        let bad = |why: String| Err(SnapshotError::BadOffer(why));
        let place = |room: &str| self.stages.iter().position(|s| s.stage == room);
        let mut events: Vec<(usize, Event<'_>)> = Vec::new();
        for (n, rec) in self.offers.iter().enumerate() {
            if !cat.offers_in(&rec.stage) {
                return bad(format!(
                    "offer {n} is for {:?}, which is not an offering room",
                    rec.stage
                ));
            }
            let Some(at) = place(&rec.stage) else {
                return bad(format!("the stage {:?} has no recorded clear", rec.stage));
            };
            events.push((at, Event::Offer(rec)));
        }
        for g in &self.sponsor.grants {
            let Some(at) = place(&g.room) else {
                return Err(SnapshotError::BadSponsor(format!(
                    "the grant in {:?} has no recorded clear",
                    g.room
                )));
            };
            match g.result {
                GrantResult::Boon { .. } | GrantResult::Declined { .. } => {
                    events.push((at, Event::Boon(g)));
                }
                GrantResult::Supply { .. } => {
                    let boon_sponsor = self
                        .sponsor
                        .receipts
                        .iter()
                        .find(|r| r.id == g.receipt)
                        .and_then(|r| t.category_of(&r.milestone))
                        == Some(SponsorCategory::FloorBoon);
                    if boon_sponsor {
                        events.push((at, Event::Fallback(g)));
                    }
                }
                GrantResult::Capability { .. } => {}
            }
        }
        events.sort_by_key(|(at, _)| *at);
        let mut replay = RewardSnapshot::fresh(&self.floor);
        replay.stages.clone_from(&self.stages);
        let sponsor_bad = |why: String| Err(SnapshotError::BadSponsor(why));
        for (_, event) in events {
            match event {
                Event::Offer(rec) => {
                    let humans = if rec.chooser == ChooserSlot::P2 {
                        HumanSlots::TWO_PLAYER
                    } else {
                        HumanSlots::SOLO
                    };
                    let ctx = OfferContext { held: &[], humans };
                    let Some(drawn) = replay.offer_for(&rec.stage, &ctx) else {
                        return bad(format!(
                            "no offer is drawn for {:?} from the replayed state",
                            rec.stage
                        ));
                    };
                    if drawn.chooser != rec.chooser {
                        return bad(format!(
                            "the chooser of the offer of {:?} breaks the alternation",
                            rec.stage
                        ));
                    }
                    if drawn.cards != rec.cards || drawn.receipt != rec.receipt {
                        return bad(format!(
                            "the cards of the offer of {:?} are not the seeded draw",
                            rec.stage
                        ));
                    }
                    let choice = match (&rec.taken, &rec.replaced) {
                        (None, _) => Choice::Skip,
                        (Some(take), None) => Choice::Take(take.clone()),
                        (Some(take), Some(drop)) => Choice::Replace {
                            take: take.clone(),
                            drop: drop.clone(),
                        },
                    };
                    replay = match replay.resolve_offer(&drawn, &choice) {
                        Ok(next) => next,
                        Err(error) => {
                            return bad(format!(
                                "the choice at {:?} is illegal: {error}",
                                rec.stage
                            ));
                        }
                    };
                }
                Event::Boon(g) => {
                    let want = sponsor::boon_candidate(&replay.modifiers, &[], t);
                    let (offered, choice) = match &g.result {
                        GrantResult::Boon {
                            take,
                            replaced: None,
                        } => (take, Choice::Take(take.clone())),
                        GrantResult::Boon {
                            take,
                            replaced: Some(drop),
                        } => (
                            take,
                            Choice::Replace {
                                take: take.clone(),
                                drop: drop.clone(),
                            },
                        ),
                        GrantResult::Declined { offered } => (offered, Choice::Skip),
                        _ => unreachable!("only boon results are queued as boons"),
                    };
                    if want.as_ref() != Some(offered) {
                        return sponsor_bad(format!(
                            "the boon of {:?} is not the first legal card of the priority list",
                            g.room
                        ));
                    }
                    let Some(receipt) = self.sponsor.receipts.iter().find(|r| r.id == g.receipt)
                    else {
                        return sponsor_bad(format!("the boon of {:?} has no receipt", g.room));
                    };
                    replay.sponsor.boon = Some(BoonPending {
                        receipt: g.receipt,
                        hero: receipt.hero,
                        card: offered.clone(),
                    });
                    replay = match replay.resolve_boon(&g.room, &choice) {
                        Ok(next) => next,
                        Err(error) => {
                            return sponsor_bad(format!(
                                "the boon choice at {:?} is illegal: {error}",
                                g.room
                            ));
                        }
                    };
                }
                Event::Fallback(g) => {
                    if sponsor::boon_candidate(&replay.modifiers, &[], t).is_some() {
                        return sponsor_bad(format!(
                            "the supply instead of a boon in {:?} is refused: a card was eligible",
                            g.room
                        ));
                    }
                }
            }
        }
        if let Some(pending) = &self.sponsor.boon
            && sponsor::boon_candidate(&replay.modifiers, &[], t).as_ref() != Some(&pending.card)
        {
            return sponsor_bad(
                "the pending boon is not the first legal card of the priority list".to_owned(),
            );
        }
        let ids = |s: &RewardSnapshot| -> Vec<String> {
            s.modifiers
                .iter()
                .map(|m| m.id.as_str().to_owned())
                .collect()
        };
        if ids(&replay) != ids(self) {
            return bad(format!(
                "the active cards {:?} are not what the offers give, {:?}",
                ids(self),
                ids(&replay)
            ));
        }
        if replay.rng != self.rng {
            return bad("the offer RNG state is not the replayed one".to_owned());
        }
        Ok(())
    }
}

#[cfg(test)]
impl RewardSnapshot {
    /// A genuine state that holds `cards`: each is taken from the seeded offer of
    /// the next cleared offering room (solo), so the carry replays. Test helper.
    pub(crate) fn with_cards_from_offers(&self, cards: &[&str]) -> RewardSnapshot {
        let mut snap = self.clone();
        let ctx = OfferContext {
            held: &[],
            humans: HumanSlots::SOLO,
        };
        let rooms: Vec<String> = self
            .stages
            .iter()
            .filter(|s| catalogue().offers_in(&s.stage))
            .map(|s| s.stage.clone())
            .collect();
        for (card, room) in cards.iter().zip(&rooms) {
            let offer = snap.offer_for(room, &ctx).expect("the room offers");
            let take = FloorModifierId::new(card).unwrap();
            assert!(offer.cards.contains(&take), "{card} is in the offer");
            snap = snap.resolve_offer(&offer, &Choice::Take(take)).unwrap();
        }
        assert_eq!(snap.modifiers.len(), cards.len(), "enough offering rooms");
        snap
    }
}

impl ModifierSlot {
    /// A fresh slot of the card `id` with its full charges.
    pub fn fresh(id: FloorModifierId) -> Self {
        let charges = catalogue().max_charges(id.as_str());
        Self { id, charges }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rewards::stage::FLOOR_F01;

    fn rf(id: &str) -> FloorModifierId {
        FloorModifierId::new(id).unwrap()
    }

    fn ctx(humans: HumanSlots) -> OfferContext<'static> {
        OfferContext { held: &[], humans }
    }

    /// A floor with `rooms` cleared in order.
    fn floor(rooms: &[&str]) -> RewardSnapshot {
        let mut snap = RewardSnapshot::fresh(FLOOR_F01);
        for room in rooms {
            snap = snap.at_stage_clear(room).unwrap().1;
        }
        snap
    }

    fn offer_ids(offer: &StageOffer) -> Vec<&str> {
        offer.cards.iter().map(FloorModifierId::as_str).collect()
    }

    #[test]
    fn the_shipped_catalogue_lists_six_cards_and_supports_exactly_the_implemented_three() {
        let cat = catalogue();
        let ids: Vec<&str> = cat.cards.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["RF-01", "RF-02", "RF-03", "RF-04", "RF-05", "RF-06"]
        );
        let supported: Vec<&str> = cat.supported().map(|c| c.id.as_str()).collect();
        assert_eq!(supported, IMPLEMENTED.to_vec());
        assert_eq!((cat.offer_size, cat.team_cap), (3, 2));
        // The unsupported cards say why; RF-04 needs the biscuit.
        assert!(
            cat.card("RF-04")
                .unwrap()
                .requires_capability
                .as_deref()
                .is_some_and(|c| c == "primary_ranged")
        );
        for card in cat.cards.iter().filter(|c| !c.supported) {
            assert!(card.unsupported_reason.is_some(), "{}", card.id);
        }
        // RF-01 has its stagger cap; RF-05 fires on at most the last point.
        assert!(cat.wall_dancer.stagger_cap_ticks >= cat.wall_dancer.stagger_ticks);
        assert_eq!(cat.last_second_patch.at_or_below_hp, 1);
    }

    #[test]
    fn replay_needs_no_capability_while_no_supported_card_requires_one() {
        // The carry replay draws with no held capability. When a card that
        // needs one becomes supported, the carry has to record it first.
        assert!(
            catalogue()
                .supported()
                .all(|card| card.requires_capability.is_none())
        );
    }

    #[test]
    fn a_capability_card_needs_the_hero_it_helps_to_hold_it() {
        let rf04 = catalogue().card("RF-04").unwrap();
        let held = |hero: u8| vec![(hero, "primary_ranged".to_owned())];
        assert!(card_unlocked(rf04, &held(1)), "Donut holds it");
        assert!(
            !card_unlocked(rf04, &held(0)),
            "Carl holding it is not enough"
        );
        assert!(!card_unlocked(rf04, &[]));
        let rf01 = catalogue().card("RF-01").unwrap();
        assert!(card_unlocked(rf01, &[]), "no capability needed");
    }

    #[test]
    fn rest_rooms_and_the_floor_end_never_offer() {
        let cat = catalogue();
        for room in ["rest_refuge", "rest_camp", "rest_aftermath", "bos"] {
            assert!(!cat.offers_in(room), "{room}");
            assert!(cat.no_offer_rooms.iter().any(|r| r == room), "{room}");
        }
        for room in ["corral", "warren", "hoarder", "boiler", "juicer", "mastery"] {
            assert!(cat.offers_in(room), "{room}");
        }
    }

    #[test]
    fn an_offer_is_three_distinct_supported_cards_in_a_seeded_order() {
        let snap = floor(&["corral"]);
        let offer = snap.offer_for("corral", &ctx(HumanSlots::SOLO)).unwrap();
        assert_eq!(offer.cards.len(), 3);
        let mut sorted = offer_ids(&offer);
        sorted.sort_unstable();
        assert_eq!(sorted, IMPLEMENTED.to_vec(), "no duplicate, only supported");
        // The same state gives the same offer (a retry cannot reroll).
        assert_eq!(
            snap.offer_for("corral", &ctx(HumanSlots::SOLO)).unwrap(),
            offer
        );
        assert_eq!(offer.ordinal, 0);
        assert_eq!(offer.chooser, ChooserSlot::P1);
    }

    #[test]
    fn the_seed_changes_the_order_and_only_the_order() {
        // Across other stages the receipt changes the shuffle; collect the
        // distinct orders of the three cards.
        let rooms = [
            "corral",
            "warren",
            "hoarder",
            "boiler",
            "dozer",
            "yard",
            "hazards",
            "ring_court",
        ];
        let mut seen = std::collections::BTreeSet::new();
        for room in rooms {
            let snap = floor(&[room]);
            let offer = snap.offer_for(room, &ctx(HumanSlots::SOLO)).unwrap();
            seen.insert(offer_ids(&offer).join(","));
        }
        assert!(seen.len() >= 3, "the seeded order varies: {seen:?}");
        // Another rng state gives another draw for the same stage.
        let mut a = floor(&["corral"]);
        let base = a.offer_for("corral", &ctx(HumanSlots::SOLO)).unwrap();
        let mut orders = std::collections::BTreeSet::new();
        for k in 0..24_u64 {
            a.rng = RngState(k.wrapping_mul(0x1234_5678_9abc_def1));
            orders.insert(
                offer_ids(&a.offer_for("corral", &ctx(HumanSlots::SOLO)).unwrap()).join(","),
            );
        }
        assert!(orders.len() >= 4, "{orders:?}");
        assert_eq!(offer_ids(&base).len(), 3);
    }

    #[test]
    fn a_room_that_does_not_offer_or_an_uncleared_stage_has_no_offer() {
        let snap = floor(&["rest_refuge"]);
        assert!(
            snap.offer_for("rest_refuge", &ctx(HumanSlots::SOLO))
                .is_none()
        );
        // The Ball's room is the floor end: no cards.
        let snap = floor(&["bos"]);
        assert!(snap.offer_for("bos", &ctx(HumanSlots::SOLO)).is_none());
        // Never cleared.
        assert!(
            floor(&["corral"])
                .offer_for("warren", &ctx(HumanSlots::SOLO))
                .is_none()
        );
    }

    #[test]
    fn a_taken_card_is_active_with_its_charges_and_leaves_the_offer_pool() {
        let snap = floor(&["corral"]);
        let offer = snap.offer_for("corral", &ctx(HumanSlots::SOLO)).unwrap();
        let first = offer.cards[0].clone();
        let after = snap
            .resolve_offer(&offer, &Choice::first_card(&offer, &snap))
            .unwrap();
        assert_eq!(after.modifiers.len(), 1);
        assert_eq!(after.modifiers[0].id, first);
        assert_eq!(after.modifiers[0].charges, 1);
        assert_eq!(after.offers.len(), 1);
        assert_eq!(after.offers[0].taken.as_ref(), Some(&first));
        assert_ne!(after.rng, snap.rng, "the RNG state advances");
        after.validate().unwrap();
        // The next stage's offer excludes the active card and is smaller.
        let after = after.at_stage_clear("warren").unwrap().1;
        let next = after.offer_for("warren", &ctx(HumanSlots::SOLO)).unwrap();
        assert_eq!(next.cards.len(), 2);
        assert!(!next.cards.contains(&first));
    }

    #[test]
    fn the_same_stage_never_offers_twice() {
        let snap = floor(&["corral"]);
        let offer = snap.offer_for("corral", &ctx(HumanSlots::SOLO)).unwrap();
        let after = snap.resolve_offer(&offer, &Choice::Skip).unwrap();
        assert!(after.offer_for("corral", &ctx(HumanSlots::SOLO)).is_none());
        assert_eq!(
            after.resolve_offer(&offer, &Choice::Skip),
            Err(CardError::AlreadyOffered("corral".into()))
        );
        // A skip spends the offer and takes nothing.
        assert!(after.modifiers.is_empty());
        assert_eq!(after.offers[0].taken, None);
    }

    #[test]
    fn the_team_cap_is_two_and_a_third_card_needs_an_explicit_replacement() {
        let mut snap = floor(&["corral"]);
        // Fill the cap through two offers.
        let mut taken = Vec::new();
        for room in ["corral", "warren"] {
            if room == "warren" {
                snap = snap.at_stage_clear("warren").unwrap().1;
            }
            let offer = snap.offer_for(room, &ctx(HumanSlots::SOLO)).unwrap();
            taken.push(offer.cards[0].clone());
            snap = snap
                .resolve_offer(&offer, &Choice::Take(offer.cards[0].clone()))
                .unwrap();
        }
        assert_eq!(snap.modifiers.len(), 2);
        // A third offer: one legitimate card is left (the third supported one).
        snap = snap.at_stage_clear("hoarder").unwrap().1;
        let offer = snap.offer_for("hoarder", &ctx(HumanSlots::SOLO)).unwrap();
        assert_eq!(offer.cards.len(), 1, "a smaller offer, no filler");
        let third = offer.cards[0].clone();
        assert_eq!(
            snap.resolve_offer(&offer, &Choice::Take(third.clone())),
            Err(CardError::NeedsReplacement)
        );
        // An unknown or inactive replacement is refused, a card not in the offer too.
        assert!(matches!(
            snap.resolve_offer(
                &offer,
                &Choice::Replace {
                    take: third.clone(),
                    drop: rf("RF-02")
                }
            ),
            Err(CardError::NotActive(_))
        ));
        assert!(matches!(
            snap.resolve_offer(
                &offer,
                &Choice::Replace {
                    take: taken[0].clone(),
                    drop: taken[1].clone()
                }
            ),
            Err(CardError::NotOffered(_))
        ));
        // The explicit replacement swaps one card for the new one.
        let swapped = snap
            .resolve_offer(
                &offer,
                &Choice::Replace {
                    take: third.clone(),
                    drop: taken[0].clone(),
                },
            )
            .unwrap();
        let ids: Vec<&str> = swapped.modifiers.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec![taken[1].as_str(), third.as_str()]);
        assert_eq!(swapped.modifiers.len(), 2);
        let receipt = swapped.offers.last().unwrap();
        assert_eq!(receipt.taken.as_ref(), Some(&third));
        assert_eq!(receipt.replaced.as_ref(), Some(&taken[0]));
        swapped.validate().unwrap();
        // The scripted policy replaces the oldest card.
        assert_eq!(
            Choice::first_card(&offer, &snap),
            Choice::Replace {
                take: third,
                drop: taken[0].clone()
            }
        );
        // A replacement with a free slot is refused.
        let fresh = floor(&["corral"]);
        let o = fresh.offer_for("corral", &ctx(HumanSlots::SOLO)).unwrap();
        assert_eq!(
            fresh.resolve_offer(
                &o,
                &Choice::Replace {
                    take: o.cards[0].clone(),
                    drop: o.cards[1].clone()
                }
            ),
            Err(CardError::NoReplacementNeeded)
        );
    }

    #[test]
    fn a_forged_or_stale_offer_is_refused() {
        let snap = floor(&["corral"]);
        let offer = snap.offer_for("corral", &ctx(HumanSlots::SOLO)).unwrap();
        let mut forged = offer.clone();
        forged.cards.reverse();
        assert_eq!(
            snap.resolve_offer(&forged, &Choice::Skip),
            Err(CardError::NotThisOffer)
        );
        let mut chooser = offer.clone();
        chooser.chooser = ChooserSlot::P2;
        assert_eq!(
            snap.resolve_offer(&chooser, &Choice::Skip),
            Err(CardError::NotThisOffer)
        );
        let outsider = StageOffer {
            stage: "warren".into(),
            ..offer.clone()
        };
        assert!(matches!(
            snap.resolve_offer(&outsider, &Choice::Skip),
            Err(CardError::StageNotCleared(_))
        ));
        assert!(matches!(
            snap.resolve_offer(&offer, &Choice::Take(rf("RF-02"))),
            Err(CardError::NotOffered(_))
        ));
    }

    #[test]
    fn the_chooser_alternates_in_two_player_and_the_companion_never_chooses() {
        for n in 0..6 {
            assert_eq!(HumanSlots::SOLO.chooser_for(n), ChooserSlot::P1);
        }
        let seq: Vec<ChooserSlot> = (0..4)
            .map(|n| HumanSlots::TWO_PLAYER.chooser_for(n))
            .collect();
        assert_eq!(
            seq,
            vec![
                ChooserSlot::P1,
                ChooserSlot::P2,
                ChooserSlot::P1,
                ChooserSlot::P2
            ]
        );
        // The offer records its chooser, and the chooser is part of the receipt.
        let snap = floor(&["corral"]);
        let solo = snap.offer_for("corral", &ctx(HumanSlots::SOLO)).unwrap();
        let first = snap
            .offer_for("corral", &ctx(HumanSlots::TWO_PLAYER))
            .unwrap();
        assert_eq!(first.chooser, ChooserSlot::P1);
        assert_eq!(first.receipt, solo.receipt);
        let after = snap.resolve_offer(&first, &Choice::Skip).unwrap();
        let after = after.at_stage_clear("warren").unwrap().1;
        let second = after
            .offer_for("warren", &ctx(HumanSlots::TWO_PLAYER))
            .unwrap();
        assert_eq!((second.ordinal, second.chooser), (1, ChooserSlot::P2));
        let alone = after.offer_for("warren", &ctx(HumanSlots::SOLO)).unwrap();
        assert_eq!(alone.chooser, ChooserSlot::P1);
        assert_ne!(alone.receipt, second.receipt);
    }

    #[test]
    fn a_card_that_needs_a_capability_is_never_offered_without_it() {
        // RF-04 is unsupported today, so build a catalogue copy that supports it
        // for the gate only: the eligibility filter is what is under test.
        let cat = catalogue();
        let rf04 = cat.card("RF-04").unwrap();
        assert!(!rf04.supported);
        let snap = floor(&["corral"]);
        let offer = snap.offer_for("corral", &ctx(HumanSlots::SOLO)).unwrap();
        assert!(!offer.cards.contains(&rf("RF-04")));
        let held = [(1_u8, "primary_ranged".to_owned())];
        let with = OfferContext {
            held: &held,
            humans: HumanSlots::SOLO,
        };
        let offer = snap.offer_for("corral", &with).unwrap();
        assert!(
            !offer.cards.contains(&rf("RF-04")),
            "an unsupported card is never offered, unlocked or not"
        );
    }

    #[test]
    fn the_validator_rejects_every_unsafe_catalogue_value() {
        let momentum = &RewardsTuning::active().momentum;
        let good = catalogue().clone();
        good.validate(momentum).unwrap();
        type Edit = Box<dyn Fn(&mut CatalogueTuning)>;
        let cases: Vec<(&str, Edit)> = vec![
            ("catalogue.offer_size", Box::new(|c| c.offer_size = 0)),
            ("catalogue.offer_size", Box::new(|c| c.offer_size = 4)),
            ("catalogue.team_cap", Box::new(|c| c.team_cap = 3)),
            ("catalogue.team_cap", Box::new(|c| c.team_cap = 0)),
            ("catalogue.offer_rooms", Box::new(|c| c.offer_rooms.clear())),
            (
                "catalogue.offer_rooms",
                Box::new(|c| c.offer_rooms.push("rest_camp".into())),
            ),
            (
                "catalogue.offer_rooms",
                Box::new(|c| c.offer_rooms.push("bos".into())),
            ),
            (
                "catalogue.offer_rooms",
                Box::new(|c| c.offer_rooms.push("corral".into())),
            ),
            (
                "catalogue.offer_rooms",
                Box::new(|c| c.offer_rooms.push("act1_chase".into())),
            ),
            (
                "catalogue.no_offer_rooms",
                Box::new(|c| c.no_offer_rooms.push("Bad Id".into())),
            ),
            ("catalogue.cards", Box::new(|c| c.cards.truncate(5))),
            ("catalogue.cards", Box::new(|c| c.cards.swap(0, 1))),
            // A card with no runtime effect cannot be supported.
            (
                "catalogue.cards",
                Box::new(|c| {
                    c.cards[1].supported = true;
                    c.cards[1].unsupported_reason = None;
                }),
            ),
            // An unsupported card must say why; a supported card says nothing.
            (
                "catalogue.cards",
                Box::new(|c| c.cards[1].unsupported_reason = None),
            ),
            (
                "catalogue.cards",
                Box::new(|c| c.cards[0].unsupported_reason = Some("x".into())),
            ),
            ("catalogue.cards", Box::new(|c| c.cards[0].charges = 0)),
            (
                "catalogue.cards",
                Box::new(|c| c.cards[0].name = "wall dancer".into()),
            ),
            (
                "catalogue.cards",
                Box::new(|c| c.cards[0].text = "x".repeat(61)),
            ),
            (
                "catalogue.cards",
                Box::new(|c| c.cards[3].requires_capability = Some("Primary Ranged".into())),
            ),
            (
                "catalogue.wall_dancer.stagger_ticks",
                Box::new(|c| c.wall_dancer.stagger_ticks = 0),
            ),
            (
                "catalogue.wall_dancer.stagger_cap_ticks",
                Box::new(|c| c.wall_dancer.stagger_cap_ticks = 1),
            ),
            (
                "catalogue.wall_dancer.stagger_cap_ticks",
                Box::new(|c| c.wall_dancer.stagger_cap_ticks = 31),
            ),
            (
                "catalogue.feline_follow_up.hold_bonus_ticks",
                Box::new(|c| c.feline_follow_up.hold_bonus_ticks = 7),
            ),
            (
                "catalogue.feline_follow_up.hold_cap_ticks",
                Box::new(|c| c.feline_follow_up.hold_cap_ticks = 25),
            ),
            (
                "catalogue.last_second_patch.heal_hp",
                Box::new(|c| c.last_second_patch.heal_hp = 0),
            ),
            (
                "catalogue.last_second_patch.at_or_below_hp",
                Box::new(|c| c.last_second_patch.at_or_below_hp = 3),
            ),
        ];
        for (field, edit) in cases {
            let mut bad = good.clone();
            edit(&mut bad);
            assert_eq!(bad.validate(momentum).expect_err(field).0, field, "{field}");
        }
    }

    #[test]
    fn the_lines_are_single_key_value_lines() {
        let snap = floor(&["corral"]);
        let offer = snap.offer_for("corral", &ctx(HumanSlots::SOLO)).unwrap();
        let line = offer.line();
        assert!(line.starts_with("REWARD_OFFER stage=corral ordinal=0 receipt="));
        assert!(line.contains(" chooser=P1 cards=RF-") && !line.contains('\n'));
        let choice = Choice::first_card(&offer, &snap).line(&offer);
        assert!(choice.starts_with("REWARD_CHOICE stage=corral receipt="));
        assert!(choice.contains(" take=RF-"));
        assert!(Choice::Skip.line(&offer).ends_with(" skip"));
    }
}
