//! EXT-3 (REW-06 and REW-07): the sponsors, Bevy-free.
//!
//! REW-06 is the **eligibility** half ([`crate::rewards::notoriety`]): a hero's
//! domain-owned notoriety crosses a milestone at a stage clear and mints one
//! receipt. REW-07 is the **resolution** half (this module): at an authored
//! opportunity (the rest rooms) a pending receipt gets exactly one result from a
//! curated category:
//!
//! | sponsor     | category            | result                                                       |
//! | ----------- | ------------------- | ------------------------------------------------------------ |
//! | `sponsor_a` | `immediate_supply`  | the earning hero's first eligible one-room supply            |
//! | `sponsor_b` | `floor_boon`        | a floor modifier on the rest room's exit panel (the shared two-modifier cap), the supply when none is eligible |
//! | `sponsor_c` | `story_capability`  | an idempotent ledger grant (no live row on Floor 1)          |
//!
//! There is no inventory slot, no crate and no guaranteed drop from any count.
//! The sponsors are rare (a cooldown of stage clears, a floor cap for the whole
//! team) and attributed to a hero, so the 1P and 2P budgets are the same and a
//! companion never earns one. The names and lines of the sponsors are **not**
//! here: they are the replaceable fan-concept layer ([`crate::rewards::lore`]).
//!
//! Everything here is a pure function of the snapshot; the run layer decides
//! when to call it. The state travels in the reward snapshot (carry version 3).

use serde::{Deserialize, Serialize};

use crate::party::HeroId;
use crate::rewards::cards::{self, CardError, CatalogueTuning, Choice};
use crate::rewards::notoriety::{COUNTED_CATEGORY_MASK, MAX_POINTS, Notoriety};
use crate::rewards::snapshot::{ModifierSlot, RewardSnapshot, SnapshotError};
use crate::rewards::stage::{ClearReceipt, FloorModifierId, StageClear, valid_stage_id};

/// The version of the sponsor rules (what a milestone and a grant do). Printed on
/// the `REWARD_SPONSOR` lines; changing a rule, not just a number, bumps it.
pub const SPONSOR_RULES_VERSION: u32 = 1;

/// The most milestones and feats the `u8` masks can hold.
pub const MAX_MASK_ROWS: usize = 8;

type Check = Result<(), (&'static str, &'static str)>;

/// A feat row: an authored story event that counts for notoriety once a floor.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatRow {
    /// The data event id of `story_unlocks_v0.json`.
    pub id: String,
    /// The stage whose clear must be on the floor for the feat to be on it (the
    /// carry replay checks it).
    pub stage: String,
}

/// The counting knobs.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotorietyTuning {
    /// At most this many facts on one target in one scope count (EXT-Q24).
    pub counted_per_target_per_scope: u8,
    /// The points a feat counts (EXT-Q25).
    pub feat_weight: u8,
    pub feats: Vec<FeatRow>,
}

/// A milestone row (EXT-Q25).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MilestoneRow {
    pub id: String,
    pub points: u16,
    /// The distinct counted categories the hero needs.
    pub categories: u8,
    /// The sponsor the receipt is for.
    pub sponsor: String,
}

/// What a sponsor's receipt resolves to (EXT-Q29).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SponsorCategory {
    ImmediateSupply,
    FloorBoon,
    StoryCapability,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SponsorRow {
    pub id: String,
    pub category: SponsorCategory,
}

/// The delivery knobs (EXT-Q27).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryTuning {
    /// The authored opportunities: the rest rooms a grant may be delivered in.
    pub opportunities: Vec<String>,
    /// Every rest room (a cleared rest room is not a combat room for the
    /// cooldown, and does not end a pending supply).
    pub rest_rooms: Vec<String>,
    /// Ticks after the rest room's entry a grant is delivered.
    pub delay_ticks: u16,
    /// Combat stage clears needed between two grants.
    pub cooldown_stage_clears: u8,
    /// The most grants of a floor for the whole team.
    pub floor_cap: u8,
}

/// A one-room supply row (EXT-Q30).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyRow {
    pub id: String,
    /// The hero it is for (`None`: either).
    pub hero: Option<u8>,
    /// The story capability that hero must hold.
    pub requires: Option<String>,
}

/// The `sponsors` block of `rewards_v0.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SponsorsTuning {
    pub notoriety: NotorietyTuning,
    pub milestones: Vec<MilestoneRow>,
    pub sponsors: Vec<SponsorRow>,
    pub delivery: DeliveryTuning,
    /// The floor boon priority list (REW-04 card ids). A card the catalogue does
    /// not support is skipped.
    pub boon_priority: Vec<String>,
    pub supplies: Vec<SupplyRow>,
    /// `sup_quick_fuse`: the recharge of Carl's first thrown charge of the room.
    pub quick_fuse_recharge_ticks: u16,
    /// The live `story_capability` rows. **Empty on Floor 1** (EXT-Q32).
    pub story_capability_rows: Vec<String>,
}

/// The sponsors block of the pinned tuning.
pub fn tuning() -> &'static SponsorsTuning {
    &crate::rewards::RewardsTuning::active().sponsors
}

fn ids_valid(list: &[String], field: &'static str) -> Check {
    for (i, id) in list.iter().enumerate() {
        if !valid_stage_id(id) {
            return Err((field, "every id is [a-z0-9_], 1 to 32 characters"));
        }
        if list[..i].contains(id) {
            return Err((field, "no id twice"));
        }
    }
    Ok(())
}

impl SponsorsTuning {
    /// The validation of the block; `Err((field, reason))` names the knob.
    pub fn validate(&self, catalogue: &CatalogueTuning, meaningful: usize) -> Check {
        let n = &self.notoriety;
        if n.counted_per_target_per_scope == 0 || n.counted_per_target_per_scope > 8 {
            return Err((
                "sponsors.notoriety.counted_per_target_per_scope",
                "between 1 and 8",
            ));
        }
        if n.feat_weight == 0 || n.feat_weight > 20 {
            return Err(("sponsors.notoriety.feat_weight", "between 1 and 20"));
        }
        if n.feats.len() > MAX_MASK_ROWS {
            return Err(("sponsors.notoriety.feats", "at most 8 feats"));
        }
        let story = crate::story_unlock::StoryTable::active();
        for (i, feat) in n.feats.iter().enumerate() {
            if n.feats[..i].iter().any(|f| f.id == feat.id) {
                return Err(("sponsors.notoriety.feats", "no feat twice"));
            }
            if !story.events.iter().any(|e| e.id == feat.id) {
                return Err((
                    "sponsors.notoriety.feats",
                    "a feat is a data event of story_unlocks_v0.json",
                ));
            }
            if !valid_stage_id(&feat.stage) {
                return Err(("sponsors.notoriety.feats", "a feat names a stage id"));
            }
        }
        if self.sponsors.is_empty() || self.sponsors.len() > 8 {
            return Err(("sponsors.sponsors", "between 1 and 8 sponsors"));
        }
        let sponsor_ids: Vec<String> = self.sponsors.iter().map(|s| s.id.clone()).collect();
        ids_valid(&sponsor_ids, "sponsors.sponsors")?;
        if self.milestones.is_empty() || self.milestones.len() > MAX_MASK_ROWS {
            return Err(("sponsors.milestones", "between 1 and 8 milestones"));
        }
        let milestone_ids: Vec<String> = self.milestones.iter().map(|m| m.id.clone()).collect();
        ids_valid(&milestone_ids, "sponsors.milestones")?;
        let mut last_points = 0;
        for m in &self.milestones {
            if m.points == 0 || m.points <= last_points {
                return Err((
                    "sponsors.milestones",
                    "points above 0 and strictly ascending",
                ));
            }
            last_points = m.points;
            if m.points > MAX_POINTS {
                return Err(("sponsors.milestones", "points within the notoriety bound"));
            }
            if m.categories == 0 || usize::from(m.categories) > meaningful {
                return Err((
                    "sponsors.milestones",
                    "categories between 1 and the meaningful categories",
                ));
            }
            let Some(sponsor) = self.sponsors.iter().find(|s| s.id == m.sponsor) else {
                return Err(("sponsors.milestones", "a milestone names a listed sponsor"));
            };
            if sponsor.category == SponsorCategory::StoryCapability
                && self.story_capability_rows.is_empty()
            {
                return Err((
                    "sponsors.milestones",
                    "a story capability sponsor needs a live row",
                ));
            }
        }
        let d = &self.delivery;
        ids_valid(&d.opportunities, "sponsors.delivery.opportunities")?;
        ids_valid(&d.rest_rooms, "sponsors.delivery.rest_rooms")?;
        if d.opportunities.is_empty() || d.opportunities.iter().any(|r| !d.rest_rooms.contains(r)) {
            return Err((
                "sponsors.delivery.opportunities",
                "at least one, every one a rest room",
            ));
        }
        if d.opportunities
            .iter()
            .any(|r| catalogue.offer_rooms.contains(r))
        {
            return Err((
                "sponsors.delivery.opportunities",
                "an opportunity room never also offers cards",
            ));
        }
        if d.delay_ticks == 0 || d.delay_ticks > 600 {
            return Err(("sponsors.delivery.delay_ticks", "between 1 and 600"));
        }
        if d.cooldown_stage_clears == 0 || d.cooldown_stage_clears > 12 {
            return Err((
                "sponsors.delivery.cooldown_stage_clears",
                "between 1 and 12",
            ));
        }
        if d.floor_cap == 0 || d.floor_cap > 4 {
            return Err(("sponsors.delivery.floor_cap", "between 1 and 4"));
        }
        if self.boon_priority.is_empty() {
            return Err(("sponsors.boon_priority", "at least one card"));
        }
        for (i, id) in self.boon_priority.iter().enumerate() {
            if catalogue.card(id).is_none() {
                return Err(("sponsors.boon_priority", "every id is a catalogue card"));
            }
            if self.boon_priority[..i].contains(id) {
                return Err(("sponsors.boon_priority", "no card twice"));
            }
        }
        if self.supplies.is_empty() {
            return Err(("sponsors.supplies", "at least the fallback row"));
        }
        let supply_ids: Vec<String> = self.supplies.iter().map(|s| s.id.clone()).collect();
        ids_valid(&supply_ids, "sponsors.supplies")?;
        for s in &self.supplies {
            if s.hero.is_some_and(|h| h > 1) {
                return Err(("sponsors.supplies", "a supply is for hero 0, 1 or either"));
            }
            if s.requires.as_deref().is_some_and(str::is_empty) {
                return Err(("sponsors.supplies", "a requirement names a capability"));
            }
        }
        let last = &self.supplies[self.supplies.len() - 1];
        if last.hero.is_some() || last.requires.is_some() {
            return Err((
                "sponsors.supplies",
                "the last row is the fallback: either hero, no requirement",
            ));
        }
        let recharge = crate::carl_prog::CarlProgTuning::active().cpq19_recharge_ticks;
        if self.quick_fuse_recharge_ticks == 0 || self.quick_fuse_recharge_ticks >= recharge {
            return Err((
                "sponsors.quick_fuse_recharge_ticks",
                "above 0 and below the normal recharge",
            ));
        }
        ids_valid(
            &self.story_capability_rows,
            "sponsors.story_capability_rows",
        )?;
        Ok(())
    }

    pub fn milestone(&self, id: &str) -> Option<(usize, &MilestoneRow)> {
        self.milestones.iter().enumerate().find(|(_, m)| m.id == id)
    }

    pub fn sponsor(&self, id: &str) -> Option<&SponsorRow> {
        self.sponsors.iter().find(|s| s.id == id)
    }

    pub fn supply(&self, id: &str) -> Option<&SupplyRow> {
        self.supplies.iter().find(|s| s.id == id)
    }

    /// Whether `room` is an authored opportunity.
    pub fn is_opportunity(&self, room: &str) -> bool {
        self.delivery.opportunities.iter().any(|r| r == room)
    }

    /// Whether `room` is a rest room.
    pub fn is_rest_room(&self, room: &str) -> bool {
        self.delivery.rest_rooms.iter().any(|r| r == room)
    }

    /// The category the milestone's sponsor resolves to.
    pub fn category_of(&self, milestone: &str) -> Option<SponsorCategory> {
        let (_, row) = self.milestone(milestone)?;
        self.sponsor(&row.sponsor).map(|s| s.category)
    }
}

// ----------------------------------------------------------------- the state

/// A sponsor eligibility receipt (EXT-Q25): one per hero and milestone per floor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SponsorReceipt {
    /// [`ClearReceipt::of_sponsor`] of the floor, the hero and the milestone.
    pub id: ClearReceipt,
    /// The earning hero (0 Carl, 1 Donut).
    pub hero: u8,
    pub milestone: String,
    /// The room whose clear minted it.
    pub room: String,
    /// The tick the clear was reached (the room's elapsed ticks).
    pub tick: u64,
}

/// A supply waiting for the next combat room (carried in the snapshot).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingSupply {
    pub hero: u8,
    pub row: String,
}

/// A floor boon the rest room's exit panel is about to offer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoonPending {
    pub receipt: ClearReceipt,
    pub hero: u8,
    pub card: FloorModifierId,
}

/// The one result of a receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum GrantResult {
    /// A one-room supply for the earning hero.
    Supply { row: String },
    /// A floor modifier taken (`replaced` when the team was at the cap).
    Boon {
        take: FloorModifierId,
        replaced: Option<FloorModifierId>,
    },
    /// The chooser kept the current cards (`offered` is the boon that was not taken).
    Declined { offered: FloorModifierId },
    /// An idempotent story capability grant.
    Capability { id: String },
}

/// A resolved receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SponsorGrant {
    pub receipt: ClearReceipt,
    /// The opportunity room it was delivered in.
    pub room: String,
    pub result: GrantResult,
}

/// Everything the sponsors keep on a floor (the `sponsor` field of the reward
/// snapshot).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SponsorState {
    pub notoriety: Notoriety,
    /// Eligibility receipts, in mint order.
    pub receipts: Vec<SponsorReceipt>,
    /// Resolved receipts, in delivery order, one per receipt.
    pub grants: Vec<SponsorGrant>,
    /// The supply the next combat room applies.
    pub supply: Option<PendingSupply>,
    /// The boon the rest room's exit panel offers.
    pub boon: Option<BoonPending>,
}

impl SponsorState {
    pub const fn fresh() -> Self {
        Self {
            notoriety: Notoriety::fresh(),
            receipts: Vec::new(),
            grants: Vec::new(),
            supply: None,
            boon: None,
        }
    }

    pub fn is_fresh(&self) -> bool {
        self.notoriety.is_fresh()
            && self.receipts.is_empty()
            && self.grants.is_empty()
            && self.supply.is_none()
            && self.boon.is_none()
    }

    /// Whether `receipt` already has its one result (or is being resolved on the
    /// exit panel).
    fn resolved(&self, receipt: ClearReceipt) -> bool {
        self.grants.iter().any(|g| g.receipt == receipt)
            || self.boon.as_ref().is_some_and(|b| b.receipt == receipt)
    }

    /// The receipts that wait for an opportunity, in mint order.
    pub fn pending(&self) -> impl Iterator<Item = &SponsorReceipt> {
        self.receipts.iter().filter(|r| !self.resolved(r.id))
    }

    /// The receipts that never got a result (dropped at the floor exit).
    pub fn unresolved_count(&self) -> u32 {
        self.receipts
            .iter()
            .filter(|r| !self.grants.iter().any(|g| g.receipt == r.id))
            .count() as u32
    }

    /// REW-06: check the milestones at a stage clear. Every hero that meets a
    /// milestone not crossed yet crosses it and gets one receipt (Carl first),
    /// minted from nothing but the floor, the hero and the milestone, so a replay
    /// or a duplicate clear cannot mint a second one.
    pub fn mint_receipts(&mut self, floor: &str, room: &str, tick: u64) -> Vec<SponsorReceipt> {
        let t = tuning();
        let mut minted = Vec::new();
        for hero in HeroId::ALL {
            for (i, row) in t.milestones.iter().enumerate() {
                let state = self.notoriety.hero(hero);
                if state.has_crossed(i) || !self.notoriety.meets(hero, row.points, row.categories) {
                    continue;
                }
                self.notoriety.heroes[hero.index()].crossed |= 1 << i;
                let receipt = SponsorReceipt {
                    id: ClearReceipt::of_sponsor(floor, hero.index() as u8, &row.id),
                    hero: hero.index() as u8,
                    milestone: row.id.clone(),
                    room: room.to_owned(),
                    tick,
                };
                self.receipts.push(receipt.clone());
                minted.push(receipt);
            }
        }
        minted
    }
}

// ------------------------------------------------------------- the resolution

/// What an opportunity delivers for a receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliveryResult {
    /// A supply for the next combat room (already applied to the state).
    Supply { row: String },
    /// A floor boon the exit panel offers.
    BoonOffer { card: FloorModifierId },
    /// A story capability row to grant on the ledger (idempotent).
    StoryCapability { row: String },
}

/// One delivery: the receipt it resolves and what it gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub receipt: SponsorReceipt,
    pub sponsor: String,
    pub result: DeliveryResult,
}

/// The combat stage clears (non-rest rooms) recorded after the clear of `from`.
pub fn combat_clears_after(stages: &[StageClear], from: &str) -> usize {
    let t = tuning();
    let Some(at) = stages.iter().position(|s| s.stage == from) else {
        return 0;
    };
    stages[at + 1..]
        .iter()
        .filter(|s| !t.is_rest_room(&s.stage))
        .count()
}

/// The first supply of the table eligible for `hero`: it is for that hero (or
/// either) and the hero holds the capability it needs.
pub fn supply_for<'a>(hero: u8, held: &[(u8, String)], t: &'a SponsorsTuning) -> &'a SupplyRow {
    t.supplies
        .iter()
        .find(|row| {
            row.hero.is_none_or(|h| h == hero)
                && row
                    .requires
                    .as_deref()
                    .is_none_or(|cap| held.iter().any(|(h, id)| *h == hero && id == cap))
        })
        .expect("validated: the last supply row is the fallback")
}

/// The floor boon of the priority list: the first card that the catalogue
/// supports, the team does not hold and the heroes' story allows.
pub fn boon_candidate(
    modifiers: &[ModifierSlot],
    held: &[(u8, String)],
    t: &SponsorsTuning,
) -> Option<FloorModifierId> {
    let cat = cards::catalogue();
    t.boon_priority.iter().find_map(|id| {
        let card = cat.card(id)?;
        (card.supported
            && !modifiers.iter().any(|m| m.id.as_str() == id)
            && cards::card_unlocked(card, held))
        .then(|| FloorModifierId::new(id).expect("catalogue ids are valid"))
    })
}

impl RewardSnapshot {
    /// REW-07: what the opportunity `room` delivers now, or `None` (not an
    /// opportunity, a grant already given or pending in it, the floor cap
    /// reached, the cooldown not over, or no receipt waits). Pure: it changes
    /// nothing ([`Self::apply_delivery`] does). `held` is the story capabilities
    /// the heroes hold.
    pub fn plan_delivery(&self, room: &str, held: &[(u8, String)]) -> Option<Delivery> {
        let t = tuning();
        let sp = &self.sponsor;
        if !t.is_opportunity(room)
            || sp.grants.iter().any(|g| g.room == room)
            || sp.boon.is_some()
            || sp.grants.len() + usize::from(sp.boon.is_some()) >= usize::from(t.delivery.floor_cap)
        {
            return None;
        }
        if let Some(last) = sp.grants.last()
            && combat_clears_after(&self.stages, &last.room)
                < usize::from(t.delivery.cooldown_stage_clears)
        {
            return None;
        }
        // The earliest receipt wins (its room's place in the run, then its tick,
        // then Carl first); the others stay pending (EXT-Q28).
        let place = |r: &SponsorReceipt| {
            self.stages
                .iter()
                .position(|s| s.stage == r.room)
                .unwrap_or(usize::MAX)
        };
        let receipt = sp
            .pending()
            .min_by_key(|r| (place(r), r.tick, r.hero))?
            .clone();
        let (_, row) = t.milestone(&receipt.milestone)?;
        let sponsor = t.sponsor(&row.sponsor)?;
        let supply = || DeliveryResult::Supply {
            row: supply_for(receipt.hero, held, t).id.clone(),
        };
        let result = match sponsor.category {
            SponsorCategory::ImmediateSupply => supply(),
            SponsorCategory::FloorBoon => boon_candidate(&self.modifiers, held, t)
                .map_or_else(supply, |card| DeliveryResult::BoonOffer { card }),
            SponsorCategory::StoryCapability => {
                let row = t.story_capability_rows.first()?;
                DeliveryResult::StoryCapability { row: row.clone() }
            }
        };
        Some(Delivery {
            sponsor: sponsor.id.clone(),
            receipt,
            result,
        })
    }

    /// Apply a delivery planned for `room`: a supply or a capability is resolved
    /// at once (its one result is recorded), a boon waits for the exit panel.
    pub fn apply_delivery(&mut self, room: &str, delivery: &Delivery) {
        let sp = &mut self.sponsor;
        let receipt = delivery.receipt.id;
        match &delivery.result {
            DeliveryResult::Supply { row } => {
                sp.grants.push(SponsorGrant {
                    receipt,
                    room: room.to_owned(),
                    result: GrantResult::Supply { row: row.clone() },
                });
                sp.supply = Some(PendingSupply {
                    hero: delivery.receipt.hero,
                    row: row.clone(),
                });
            }
            DeliveryResult::BoonOffer { card } => {
                sp.boon = Some(BoonPending {
                    receipt,
                    hero: delivery.receipt.hero,
                    card: card.clone(),
                });
            }
            DeliveryResult::StoryCapability { row } => {
                sp.grants.push(SponsorGrant {
                    receipt,
                    room: room.to_owned(),
                    result: GrantResult::Capability { id: row.clone() },
                });
            }
        }
    }

    /// REW-07: resolve the pending boon on the rest room's exit panel with the
    /// chooser's `choice` (the shared REW-04 choice type). A pick under the cap
    /// is taken, at the cap it needs an explicit replacement, and a skip keeps the
    /// current cards: the receipt then resolves as `declined`. Either way it gets
    /// its one result.
    pub fn resolve_boon(
        &self,
        room: &str,
        choice: &Choice,
    ) -> Result<RewardSnapshot, SponsorError> {
        let pending = self
            .sponsor
            .boon
            .clone()
            .ok_or(SponsorError::NoPendingBoon)?;
        let cat = cards::catalogue();
        let mut next = self.clone();
        let result = match choice {
            Choice::Skip => GrantResult::Declined {
                offered: pending.card.clone(),
            },
            Choice::Take(id) | Choice::Replace { take: id, .. } => {
                if *id != pending.card {
                    return Err(SponsorError::Card(CardError::NotOffered(
                        id.as_str().to_owned(),
                    )));
                }
                let full = next.modifiers.len() >= usize::from(cat.team_cap);
                let replaced = match choice {
                    Choice::Replace { drop, .. } => {
                        if !full {
                            return Err(SponsorError::Card(CardError::NoReplacementNeeded));
                        }
                        if !next.remove_floor_modifier(drop) {
                            return Err(SponsorError::Card(CardError::NotActive(
                                drop.as_str().to_owned(),
                            )));
                        }
                        Some(drop.clone())
                    }
                    _ => {
                        if full {
                            return Err(SponsorError::Card(CardError::NeedsReplacement));
                        }
                        None
                    }
                };
                next.add_floor_modifier(id.clone())
                    .map_err(|e| SponsorError::State(e.to_string()))?;
                GrantResult::Boon {
                    take: id.clone(),
                    replaced,
                }
            }
        };
        next.sponsor.boon = None;
        next.sponsor.grants.push(SponsorGrant {
            receipt: pending.receipt,
            room: room.to_owned(),
            result,
        });
        Ok(next)
    }

    /// REW-07: the offer the rest room's exit panel shows for the pending boon: the
    /// one card the priority list chose, chosen by the earning hero's human (in
    /// 2P Donut's is P2, otherwise P1; the companion never chooses). `None` when
    /// nothing waits or `room` is no opportunity.
    pub fn boon_offer(&self, room: &str, humans: cards::HumanSlots) -> Option<cards::StageOffer> {
        if !tuning().is_opportunity(room) {
            return None;
        }
        let boon = self.sponsor.boon.as_ref()?;
        let chooser = if humans.p2 && boon.hero == 1 {
            cards::ChooserSlot::P2
        } else {
            cards::ChooserSlot::P1
        };
        Some(cards::StageOffer {
            stage: room.to_owned(),
            ordinal: self.offers.len() as u32,
            receipt: boon.receipt,
            cards: vec![boon.card.clone()],
            chooser,
        })
    }

    /// The sponsor id of the pending boon's receipt (for the panel's line).
    pub fn sponsor_of_pending_boon(&self) -> Option<String> {
        let boon = self.sponsor.boon.as_ref()?;
        let receipt = self
            .sponsor
            .receipts
            .iter()
            .find(|r| r.id == boon.receipt)?;
        tuning()
            .milestone(&receipt.milestone)
            .map(|(_, m)| m.sponsor.clone())
    }

    /// The scripted boon choice of the headless run, the smoke and a replay
    /// (EXT-Q31): take the boon under the cap, keep the current cards at the cap.
    pub fn scripted_boon_choice(&self) -> Choice {
        match &self.sponsor.boon {
            Some(b) if self.modifiers.len() < usize::from(cards::catalogue().team_cap) => {
                Choice::Take(b.card.clone())
            }
            _ => Choice::Skip,
        }
    }
}

/// Why a sponsor transition was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SponsorError {
    /// No boon is waiting on the exit panel.
    NoPendingBoon,
    /// The boon choice broke a card rule (the shared REW-04 rules).
    Card(CardError),
    /// The state refused the change.
    State(String),
}

impl core::fmt::Display for SponsorError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NoPendingBoon => write!(f, "no sponsor boon is waiting for a choice"),
            Self::Card(e) => write!(f, "{e}"),
            Self::State(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SponsorError {}

/// REW-07 `story_capability`: grant the live row `row` on `ledger` with the source
/// `sponsor:<receipt id>`. Idempotent: a capability the ledger already holds, an
/// unknown row or a read-through one grants nothing (`None`). No Floor 1 sponsor
/// resolves to it (EXT-Q32); the path exists, validated, for the day one does.
pub fn grant_story_capability(
    ledger: &mut crate::story_unlock::UnlockLedger,
    row: &str,
    receipt: ClearReceipt,
    tick: u64,
) -> Option<crate::story_unlock::Receipt> {
    let id = ledger.capability_id(row)?;
    ledger.grant(id, tick, &format!("sponsor:{}", receipt.hex()))
}

// -------------------------------------------------------------- the validation

fn bad(why: String) -> Result<(), SnapshotError> {
    Err(SnapshotError::BadSponsor(why))
}

impl RewardSnapshot {
    /// The shape and per-record rules of the sponsor state (run by
    /// [`RewardSnapshot::validate`]): masks within their rows, every receipt the
    /// one its pair derives and justified by its hero's notoriety, every grant a
    /// legal result of a receipt, the floor cap. Cross-checks against the stage
    /// list (rooms, the cooldown, the supply link) are the carry's
    /// ([`Self::validate_sponsor_carry`]).
    pub fn validate_sponsor(&self) -> Result<(), SnapshotError> {
        let t = tuning();
        let sp = &self.sponsor;
        let n = &sp.notoriety;
        let milestone_mask = (1u16 << t.milestones.len()) - 1;
        let feat_mask = (1u16 << t.notoriety.feats.len()) - 1;
        if u16::from(n.feats) & !feat_mask != 0 {
            return bad("a feat that is not listed is counted".to_owned());
        }
        for (h, hero) in n.heroes.iter().enumerate() {
            if hero.categories & !COUNTED_CATEGORY_MASK != 0 {
                return bad(format!("hero {h} counts a category that cannot count"));
            }
            if u16::from(hero.crossed) & !milestone_mask != 0 {
                return bad(format!("hero {h} crossed a milestone that is not listed"));
            }
            if hero.points > MAX_POINTS {
                return bad(format!("hero {h} holds more notoriety than the bound"));
            }
        }
        if n.total_points() < u32::from(t.notoriety.feat_weight) * n.feats.count_ones() {
            return bad("the counted feats are worth more than the points held".to_owned());
        }
        if sp.receipts.len() > t.milestones.len() * 2 || sp.grants.len() > t.milestones.len() * 2 {
            return bad("more receipts or grants than the milestones allow".to_owned());
        }
        for (i, r) in sp.receipts.iter().enumerate() {
            if r.hero > 1 {
                return bad(format!(
                    "receipt {i} is for hero {}, not Carl or Donut",
                    r.hero
                ));
            }
            let Some((m, row)) = t.milestone(&r.milestone) else {
                return bad(format!("receipt {i} names the milestone {:?}", r.milestone));
            };
            if !valid_stage_id(&r.room) {
                return Err(SnapshotError::BadId(r.room.clone()));
            }
            if r.id != ClearReceipt::of_sponsor(&self.floor, r.hero, &r.milestone) {
                return bad(format!(
                    "receipt {i} is not the one its hero and milestone derive"
                ));
            }
            if sp.receipts[..i]
                .iter()
                .any(|o| o.hero == r.hero && o.milestone == r.milestone)
            {
                return bad(format!("receipt {i} is minted twice"));
            }
            let hero = n.heroes[usize::from(r.hero)];
            if !hero.has_crossed(m)
                || hero.points < row.points
                || hero.category_count() < row.categories
            {
                return bad(format!(
                    "receipt {i} is not backed by its hero's notoriety (crossed, points, categories)"
                ));
            }
        }
        for (h, hero) in n.heroes.iter().enumerate() {
            for (m, row) in t.milestones.iter().enumerate() {
                if hero.has_crossed(m)
                    && !sp
                        .receipts
                        .iter()
                        .any(|r| usize::from(r.hero) == h && r.milestone == row.id)
                {
                    return bad(format!("hero {h} crossed {:?} with no receipt", row.id));
                }
            }
        }
        for (i, g) in sp.grants.iter().enumerate() {
            if sp.grants[..i].iter().any(|o| o.receipt == g.receipt) {
                return bad(format!(
                    "grant {i} resolves a receipt that already has a result"
                ));
            }
            let Some(receipt) = sp.receipts.iter().find(|r| r.id == g.receipt) else {
                return bad(format!("grant {i} resolves no receipt"));
            };
            if !valid_stage_id(&g.room) {
                return Err(SnapshotError::BadId(g.room.clone()));
            }
            if !t.is_opportunity(&g.room) {
                return bad(format!(
                    "grant {i} is in {:?}, which is no opportunity",
                    g.room
                ));
            }
            let Some(category) = t.category_of(&receipt.milestone) else {
                return bad(format!("grant {i} has no sponsor"));
            };
            self.check_result(i, &g.result, category, receipt.hero)?;
        }
        if sp.grants.len() + usize::from(sp.boon.is_some()) > usize::from(t.delivery.floor_cap) {
            return bad("more grants than the floor cap".to_owned());
        }
        if let Some(boon) = &sp.boon {
            let Some(receipt) = sp.receipts.iter().find(|r| r.id == boon.receipt) else {
                return bad("the pending boon has no receipt".to_owned());
            };
            if sp.grants.iter().any(|g| g.receipt == boon.receipt)
                || receipt.hero != boon.hero
                || t.category_of(&receipt.milestone) != Some(SponsorCategory::FloorBoon)
                || !t.boon_priority.iter().any(|c| c == boon.card.as_str())
            {
                return bad("the pending boon is not a boon of an unresolved receipt".to_owned());
            }
        }
        if let Some(supply) = &sp.supply
            && (supply.hero > 1
                || t.supply(&supply.row)
                    .is_none_or(|row| row.hero.is_some_and(|h| h != supply.hero)))
        {
            return bad("the pending supply is not a supply row for its hero".to_owned());
        }
        Ok(())
    }

    fn check_result(
        &self,
        i: usize,
        result: &GrantResult,
        category: SponsorCategory,
        hero: u8,
    ) -> Result<(), SnapshotError> {
        let t = tuning();
        let ok = match result {
            GrantResult::Supply { row } => {
                // A floor boon sponsor falls back to a supply when no card is eligible.
                t.supply(row)
                    .is_some_and(|r| r.hero.is_none_or(|h| h == hero))
                    && matches!(
                        category,
                        SponsorCategory::ImmediateSupply | SponsorCategory::FloorBoon
                    )
            }
            GrantResult::Boon { take, replaced } => {
                category == SponsorCategory::FloorBoon
                    && t.boon_priority.iter().any(|c| c == take.as_str())
                    && replaced.as_ref() != Some(take)
            }
            GrantResult::Declined { offered } => {
                category == SponsorCategory::FloorBoon
                    && t.boon_priority.iter().any(|c| c == offered.as_str())
            }
            GrantResult::Capability { id } => {
                category == SponsorCategory::StoryCapability
                    && t.story_capability_rows.iter().any(|r| r == id)
            }
        };
        if ok {
            Ok(())
        } else {
            bad(format!(
                "grant {i} is not a legal result of its sponsor category"
            ))
        }
    }

    /// The carry's cross-checks of the sponsor state: every receipt and grant
    /// room is a recorded stage of the floor in order, a feat needs its stage, a
    /// grant comes after its receipt's room, the cooldown between two grants
    /// holds, the pending supply is the last grant's, in the room just cleared,
    /// and a boon is the first legal card of the priority list. (Whether the
    /// facts were played is not provable from a carry; every consequence of
    /// them is.)
    pub fn validate_sponsor_carry(&self) -> Result<(), SnapshotError> {
        let t = tuning();
        let sp = &self.sponsor;
        let place = |room: &str| self.stages.iter().position(|s| s.stage == room);
        for (k, feat) in t.notoriety.feats.iter().enumerate() {
            if sp.notoriety.feats & (1 << k) != 0 && place(&feat.stage).is_none() {
                return bad(format!(
                    "the feat {:?} is counted before its stage {:?} was cleared",
                    feat.id, feat.stage
                ));
            }
        }
        let mut last_place = 0;
        for (i, r) in sp.receipts.iter().enumerate() {
            let Some(at) = place(&r.room) else {
                return bad(format!(
                    "receipt {i} was minted in {:?}, which was never cleared",
                    r.room
                ));
            };
            if at < last_place {
                return bad(format!("receipt {i} is out of stage order"));
            }
            last_place = at;
        }
        let mut last: Option<usize> = None;
        for (i, g) in sp.grants.iter().enumerate() {
            let Some(at) = place(&g.room) else {
                return bad(format!(
                    "grant {i} was delivered in {:?}, which was never cleared",
                    g.room
                ));
            };
            let receipt = sp
                .receipts
                .iter()
                .find(|r| r.id == g.receipt)
                .expect("validated: the grant has a receipt");
            if place(&receipt.room).is_none_or(|from| from >= at) {
                return bad(format!("grant {i} is not after its receipt's room"));
            }
            if let Some(prev) = last {
                let between = self.stages.get(prev + 1..at).map_or(0, |run| {
                    run.iter().filter(|s| !t.is_rest_room(&s.stage)).count()
                });
                if at <= prev || between < usize::from(t.delivery.cooldown_stage_clears) {
                    return bad(format!("grant {i} breaks the cooldown between two grants"));
                }
            }
            last = Some(at);
        }
        let cleared = self.stages.last().map(|s| s.stage.as_str());
        if let Some(supply) = &sp.supply {
            let linked = sp.grants.last().is_some_and(|g| {
                matches!(&g.result, GrantResult::Supply { row } if *row == supply.row)
                    && Some(g.room.as_str()) == cleared
                    && sp
                        .receipts
                        .iter()
                        .any(|r| r.id == g.receipt && r.hero == supply.hero)
            });
            if !linked {
                return bad(
                    "the pending supply is not the last grant's, in the room just cleared"
                        .to_owned(),
                );
            }
        }
        if let Some(boon) = &sp.boon {
            let room_ok = cleared.is_some_and(|c| t.is_opportunity(c));
            let receipt = sp.receipts.iter().find(|r| r.id == boon.receipt);
            let earlier = receipt
                .and_then(|r| place(&r.room))
                .zip(cleared.and_then(place))
                .is_some_and(|(from, at)| from < at);
            if !room_ok || !earlier {
                return bad(
                    "the pending boon is not waiting in the rest room just cleared".to_owned(),
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rewards::RewardsTuning;
    use crate::rewards::stage::FLOOR_F01;

    #[test]
    fn the_shipped_block_matches_the_spec_numbers() {
        let t = &RewardsTuning::active().sponsors;
        assert_eq!(t.notoriety.counted_per_target_per_scope, 2);
        assert_eq!(t.notoriety.feat_weight, 4);
        let feats: Vec<&str> = t.notoriety.feats.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(feats, ["pile_boss_f01_defeated", "brute_boss_f01_defeated"]);
        let m: Vec<(&str, u16, u8, &str)> = t
            .milestones
            .iter()
            .map(|m| (m.id.as_str(), m.points, m.categories, m.sponsor.as_str()))
            .collect();
        assert_eq!(
            m,
            [
                ("n1_noticed", 8, 3, "sponsor_a"),
                ("n2_talked_about", 20, 4, "sponsor_b")
            ]
        );
        assert_eq!(t.delivery.opportunities, ["rest_camp", "rest_aftermath"]);
        assert_eq!(
            (
                t.delivery.delay_ticks,
                t.delivery.cooldown_stage_clears,
                t.delivery.floor_cap
            ),
            (60, 3, 2)
        );
        assert_eq!(t.boon_priority, ["RF-01", "RF-03", "RF-02"]);
        let supplies: Vec<&str> = t.supplies.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(supplies, ["sup_quick_fuse", "sup_spark", "sup_patch"]);
        assert_eq!(t.quick_fuse_recharge_ticks, 210);
        assert!(t.story_capability_rows.is_empty(), "EXT-Q32: no live row");
        assert_eq!(
            t.category_of("n1_noticed"),
            Some(SponsorCategory::ImmediateSupply)
        );
        assert_eq!(
            t.category_of("n2_talked_about"),
            Some(SponsorCategory::FloorBoon)
        );
    }

    #[test]
    fn the_validator_rejects_every_unsafe_value() {
        type Edit = Box<dyn FnOnce(&mut serde_json::Value)>;
        let cases: Vec<(&str, Edit)> = vec![
            (
                "sponsors.notoriety.counted_per_target_per_scope",
                Box::new(|v| v["notoriety"]["counted_per_target_per_scope"] = 0.into()),
            ),
            (
                "sponsors.notoriety.feat_weight",
                Box::new(|v| v["notoriety"]["feat_weight"] = 0.into()),
            ),
            (
                "sponsors.notoriety.feats",
                Box::new(|v| v["notoriety"]["feats"][0]["id"] = "no_such_event".into()),
            ),
            (
                "sponsors.milestones",
                Box::new(|v| v["milestones"][1]["points"] = 8.into()),
            ),
            (
                "sponsors.milestones",
                Box::new(|v| v["milestones"][0]["categories"] = 0.into()),
            ),
            (
                "sponsors.milestones",
                Box::new(|v| v["milestones"][0]["categories"] = 7.into()),
            ),
            (
                "sponsors.milestones",
                Box::new(|v| v["milestones"][0]["sponsor"] = "sponsor_z".into()),
            ),
            (
                // A story capability sponsor with no live row.
                "sponsors.milestones",
                Box::new(|v| v["milestones"][0]["sponsor"] = "sponsor_c".into()),
            ),
            (
                "sponsors.delivery.opportunities",
                Box::new(|v| v["delivery"]["opportunities"] = serde_json::json!(["warren"])),
            ),
            (
                "sponsors.delivery.opportunities",
                Box::new(|v| {
                    v["delivery"]["opportunities"] = serde_json::json!(["corral"]);
                    v["delivery"]["rest_rooms"] = serde_json::json!(["corral"]);
                }),
            ),
            (
                "sponsors.delivery.delay_ticks",
                Box::new(|v| v["delivery"]["delay_ticks"] = 0.into()),
            ),
            (
                "sponsors.delivery.cooldown_stage_clears",
                Box::new(|v| v["delivery"]["cooldown_stage_clears"] = 0.into()),
            ),
            (
                "sponsors.delivery.floor_cap",
                Box::new(|v| v["delivery"]["floor_cap"] = 5.into()),
            ),
            (
                "sponsors.boon_priority",
                Box::new(|v| v["boon_priority"] = serde_json::json!(["RF-99"])),
            ),
            (
                "sponsors.supplies",
                Box::new(|v| {
                    v["supplies"].as_array_mut().unwrap().pop();
                }),
            ),
            (
                "sponsors.supplies",
                Box::new(|v| v["supplies"][0]["hero"] = 2.into()),
            ),
            (
                "sponsors.quick_fuse_recharge_ticks",
                Box::new(|v| v["quick_fuse_recharge_ticks"] = 420.into()),
            ),
            (
                "sponsors.story_capability_rows",
                Box::new(|v| v["story_capability_rows"] = serde_json::json!(["Bad Id"])),
            ),
        ];
        for (field, edit) in cases {
            let mut v: serde_json::Value =
                serde_json::to_value(
                    serde_json::from_str::<serde_json::Value>(crate::rewards::TUNING_JSON).unwrap()
                        ["sponsors"]
                        .clone(),
                )
                .unwrap();
            edit(&mut v);
            let t: SponsorsTuning = serde_json::from_value(v).expect("the shape stays valid");
            let err = t
                .validate(cards::catalogue(), 6)
                .expect_err("the edited block must be rejected");
            assert_eq!(err.0, field, "{err:?}");
        }
    }

    fn receipt_state() -> RewardSnapshot {
        // A floor through ring_split in which Carl crossed n1 at the clear of warren.
        let mut snap = RewardSnapshot::fresh(FLOOR_F01);
        for room in ["corral", "warren"] {
            snap = snap.at_stage_clear(room).unwrap().1;
        }
        snap.sponsor.notoriety.heroes[0] = crate::rewards::notoriety::HeroNotoriety {
            points: 8,
            categories: 0b0001110,
            crossed: 0,
        };
        snap.sponsor.mint_receipts(FLOOR_F01, "warren", 700);
        snap
    }

    #[test]
    fn a_milestone_mints_one_receipt_per_hero_and_never_twice() {
        let mut snap = receipt_state();
        assert_eq!(snap.sponsor.receipts.len(), 1);
        let r = &snap.sponsor.receipts[0];
        assert_eq!(
            (r.hero, r.milestone.as_str(), r.room.as_str()),
            (0, "n1_noticed", "warren")
        );
        assert_eq!(r.id, ClearReceipt::of_sponsor(FLOOR_F01, 0, "n1_noticed"));
        // Checked again (a replay, a re-entry): nothing more.
        assert!(
            snap.sponsor
                .mint_receipts(FLOOR_F01, "hoarder", 900)
                .is_empty()
        );
        // Too few categories or points: no receipt.
        let mut thin = RewardSnapshot::fresh(FLOOR_F01);
        thin.sponsor.notoriety.heroes[1] = crate::rewards::notoriety::HeroNotoriety {
            points: 30,
            categories: 0b0000110,
            crossed: 0,
        };
        assert!(
            thin.sponsor
                .mint_receipts(FLOOR_F01, "corral", 1)
                .is_empty()
        );
        thin.sponsor.notoriety.heroes[1].categories = 0b0001110;
        let both = thin.sponsor.mint_receipts(FLOOR_F01, "corral", 1);
        assert_eq!(both.len(), 1, "30 points with 3 categories is n1 only");
        assert_eq!(both[0].hero, 1);
    }

    #[test]
    fn the_receipt_state_validates_and_a_forged_receipt_does_not() {
        let snap = receipt_state();
        snap.validate().unwrap();
        // Wrong id, a milestone the hero never crossed, an unlisted milestone,
        // a receipt with no notoriety behind it, a bad hero.
        let mut forged = snap.clone();
        forged.sponsor.receipts[0].id = ClearReceipt(1);
        assert!(matches!(
            forged.validate(),
            Err(SnapshotError::BadSponsor(_))
        ));
        let mut forged = snap.clone();
        forged.sponsor.notoriety.heroes[0].points = 3;
        assert!(matches!(
            forged.validate(),
            Err(SnapshotError::BadSponsor(_))
        ));
        let mut forged = snap.clone();
        forged.sponsor.notoriety.heroes[0].crossed = 0;
        assert!(matches!(
            forged.validate(),
            Err(SnapshotError::BadSponsor(_))
        ));
        let mut forged = snap.clone();
        forged.sponsor.receipts[0].milestone = "n9".into();
        assert!(matches!(
            forged.validate(),
            Err(SnapshotError::BadSponsor(_))
        ));
        let mut forged = snap.clone();
        forged.sponsor.receipts[0].hero = 2;
        assert!(matches!(
            forged.validate(),
            Err(SnapshotError::BadSponsor(_))
        ));
        let mut forged = snap.clone();
        let again = forged.sponsor.receipts[0].clone();
        forged.sponsor.receipts.push(again);
        assert!(matches!(
            forged.validate(),
            Err(SnapshotError::BadSponsor(_))
        ));
        // A plain-defeat bit can never be counted.
        let mut forged = snap;
        forged.sponsor.notoriety.heroes[1].categories = 1;
        assert!(matches!(
            forged.validate(),
            Err(SnapshotError::BadSponsor(_))
        ));
    }
}
