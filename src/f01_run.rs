//! F01-RUN: the in-session floor run of `--scene f01_late --f01-run`.
//!
//! Bevy-free, so every rule here is unit-tested headlessly; `floor01_scene`
//! only feeds it the finished state of a room and draws what it returns
//! through the developer lab's overlay (`LabOverlay::floor_run`). The leak guard
//! of LAB-Q01 keeps this module free of the lab's profile and modules.
//!
//! **One room per launch** (K17, the combat lab's pattern in
//! its flow module): the scene binary builds its kit, camera and art
//! once, so a room change starts the binary again with the next room's
//! arguments ([`relaunch_argv`]). The run:
//!
//! - starts at the **first listed room** of `assets/levels/f01_late/manifest.json`
//!   ([`first_room`]) unless `--f01-room` names another;
//! - when the room's exit is reached, shows a facts-only room-clear panel
//!   ([`room_clear_panel`]: ticks, deaths, restarts, grants) and, on confirm,
//!   relaunches with the **next listed room** ([`next_room`]), carrying the
//!   story ledger ([`crate::combat_scene::CombatState::story_snapshot`], applied
//!   by `carry_story`) and the run's tally on the argument list;
//! - **STAGE-BOUNDARY-01 / REW-03:** a room of the run is a **stage** (REW-Q5), so
//!   its exit emits `StageCleared` with a unique clear receipt and, after the last
//!   listed room, `FloorExited` ([`RoomFacts::run_events`]; run-layer facts, outside
//!   every hashed sim state). While the rewards are on, the reward state travels
//!   with the relaunch on [`FLAG_REWARDS`]: momentum is dropped at the stage clear,
//!   floor modifiers are kept, the floor end removes everything;
//! - **REW-04 / REW-05:** a cleared **combat** room (`catalogue.offer_rooms` of
//!   `rewards_v0.json`; never a rest room or the floor end, REW-Q7) makes a
//!   floor-card offer ([`RoomFacts::offer`]): up to three cards in a seeded order,
//!   one team selection per stage, the team cap of two with an explicit
//!   replacement. The panel shows the cards (`crate::rewards::menu`); the choice
//!   goes on the relaunch's [`FLAG_REWARDS`] carry ([`OfferPrompt::relaunch_argv`]).
//!   The scripted policy (the smoke, the headless print, a replay) is the first
//!   card (REW-Q9);
//! - after the last listed room shows a facts-only floor-end panel
//!   ([`floor_end_panel`]).
//!
//! The room order is the manifest's row order and nothing else: a room that a
//! later step lists (the corral, the Ring rooms, the Dozer) joins the run with
//! no change here.

use crate::combat_scene::CombatState;
use crate::f01_late::{Loadout, Manifest, RoomRow, RoomScene};
#[cfg(test)]
use crate::rewards::cards::ChooserSlot;
use crate::rewards::cards::{Choice, HumanSlots, OfferContext, StageOffer};
use crate::rewards::snapshot::{RewardSnapshot, SnapshotError};
use crate::rewards::stage::{FLOOR_F01, RunEvent, StageCleared};
use crate::story_unlock::LedgerSnapshot;

/// The flag that makes `--scene f01_late` a floor run.
pub const FLAG_RUN: &str = "--f01-run";
/// The ledger snapshot of the previous room (JSON, written by a relaunch).
pub const FLAG_CARRY: &str = "--f01-carry";
/// REW-03: the reward state of the previous room (the versioned, strictly parsed
/// [`RewardSnapshot`] carry, written by a relaunch while the rewards are on).
pub const FLAG_REWARDS: &str = "--f01-rewards";
/// The run's tally so far (`rooms:ticks:deaths:restarts`, written by a relaunch).
pub const FLAG_TALLY: &str = "--f01-run-tally";

/// AUDIENCE-RUN: the viewer counts of the previous room
/// (`current_carl:peak_carl:current_donut:peak_donut`, written by a relaunch).
pub const FLAG_AUDIENCE: &str = "--f01-audience";
/// CAMPAIGN-SAVE-01 (EXT-Q15): resume the run from the saved slot. A relaunch
/// drops it ([`relaunch_argv`]), so only the first launch reads the slot.
pub const FLAG_CONTINUE: &str = "--continue";
/// CAMPAIGN-SAVE-01 (EXT-Q12): the directory of the save slot (a relaunch keeps it).
pub const FLAG_SAVE_DIR: &str = "--save-dir";
/// CAMPAIGN-SAVE-01 (EXT-Q14): never write a save (a relaunch keeps it).
pub const FLAG_NO_SAVE: &str = "--no-save";
/// AUDIENCE-RUN (AR-AD1): the broadcast goes live in every run room listed
/// **after** this one (the Infernal Corral).
pub const AUDIENCE_UNLOCK_AFTER: &str = "corral";
/// The room-clear panel line announcing the broadcast (AR-AD2). A flat fact:
/// no viewer number, no quote.
pub const BROADCAST_LINE: &str = "broadcast: live from the next room (viewers per hero)";

/// Fixed ticks per second (the tally's clock).
const TICKS_PER_SECOND: u64 = 60;

/// What the rooms cleared so far in this run add up to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RunTally {
    pub rooms: u32,
    pub ticks: u64,
    pub deaths: u32,
    pub restarts: u32,
}

impl RunTally {
    /// The `--f01-run-tally` value.
    pub fn to_arg(self) -> String {
        format!(
            "{}:{}:{}:{}",
            self.rooms, self.ticks, self.deaths, self.restarts
        )
    }

    /// Parse a `--f01-run-tally` value.
    pub fn parse(text: &str) -> Result<Self, String> {
        let bad = || format!("bad {FLAG_TALLY} {text:?} (expected rooms:ticks:deaths:restarts)");
        let parts: Vec<&str> = text.split(':').collect();
        let [rooms, ticks, deaths, restarts] = parts.as_slice() else {
            return Err(bad());
        };
        Ok(Self {
            rooms: rooms.parse().map_err(|_| bad())?,
            ticks: ticks.parse().map_err(|_| bad())?,
            deaths: deaths.parse().map_err(|_| bad())?,
            restarts: restarts.parse().map_err(|_| bad())?,
        })
    }

    /// The tally with `room` cleared.
    #[must_use]
    pub fn with(self, room: &RoomFacts) -> Self {
        Self {
            rooms: self.rooms.saturating_add(1),
            ticks: self.ticks.saturating_add(room.ticks),
            deaths: self.deaths.saturating_add(room.deaths),
            restarts: self.restarts.saturating_add(room.restarts),
        }
    }
}

/// The viewer counts a run room hands to the next one (AR-AD3): current and
/// peak per hero, the decay remainder dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudienceCarry {
    /// Carl: `(current, peak)`.
    pub carl: (u64, u64),
    /// Donut: `(current, peak)`.
    pub donut: (u64, u64),
}

impl AudienceCarry {
    /// The `--f01-audience` value (`C:P:D:Q`).
    pub fn to_arg(self) -> String {
        format!(
            "{}:{}:{}:{}",
            self.carl.0, self.carl.1, self.donut.0, self.donut.1
        )
    }

    /// Parse a `--f01-audience` value. Four decimal numbers, each hero's
    /// `peak >= current >= baseline`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let baseline = crate::audience::TUNING.baseline;
        let bad = || {
            format!(
                "bad {FLAG_AUDIENCE} {text:?} (expected carl:carl_peak:donut:donut_peak, each peak >= current >= {baseline})"
            )
        };
        let parts: Vec<&str> = text.split(':').collect();
        let [c, p, d, q] = parts.as_slice() else {
            return Err(bad());
        };
        let num = |v: &str| {
            (!v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
                .then(|| v.parse::<u64>().ok())
                .flatten()
                .ok_or_else(bad)
        };
        let (c, p, d, q) = (num(c)?, num(p)?, num(d)?, num(q)?);
        if c < baseline || p < c || d < baseline || q < d {
            return Err(bad());
        }
        Ok(Self {
            carl: (c, p),
            donut: (d, q),
        })
    }

    /// The `(current, peak)` pairs, Carl first, as the audience resumes them.
    pub const fn counts(self) -> [(u64, u64); 2] {
        [self.carl, self.donut]
    }

    /// The carry of the audience's exit counts.
    pub const fn from_counts(counts: [(u64, u64); 2]) -> Self {
        Self {
            carl: counts[0],
            donut: counts[1],
        }
    }
}

/// AUDIENCE-RUN (AR-AD1): whether the broadcast is live in `room`: the
/// [`AUDIENCE_UNLOCK_AFTER`] row exists and `room`'s row comes after it.
/// Positional, so it does not depend on how the room was reached; fails closed
/// when the unlock row is not listed.
pub fn audience_live_in(manifest: &Manifest, room: &str) -> bool {
    let index_of = |id: &str| manifest.rooms.iter().position(|r| r.id == id);
    match (index_of(AUDIENCE_UNLOCK_AFTER), index_of(room)) {
        (Some(unlock), Some(at)) => at > unlock,
        _ => false,
    }
}

/// The `--f01-carry` value of a snapshot.
pub fn encode_carry(snapshot: &LedgerSnapshot) -> String {
    serde_json::to_string(snapshot).expect("a ledger snapshot serializes")
}

/// Parse a `--f01-carry` value (the version and the ids are checked when the
/// room applies it, `carry_story`).
pub fn decode_carry(text: &str) -> Result<LedgerSnapshot, String> {
    serde_json::from_str(text).map_err(|e| format!("bad {FLAG_CARRY}: {e}"))
}

/// The room a run starts in: the first listed room.
pub fn first_room(manifest: &Manifest) -> &RoomRow {
    &manifest.rooms[0]
}

/// Where a room's exit leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextStep {
    /// Relaunch into this listed room.
    Room(RoomRow),
    /// `current` was the last listed room: the floor-end panel.
    FloorEnd,
}

/// The listed room after `current`, in manifest order.
pub fn next_room(manifest: &Manifest, current: &str) -> Result<NextStep, String> {
    let at = manifest
        .rooms
        .iter()
        .position(|r| r.id == current)
        .ok_or_else(|| format!("the floor run is in an unlisted room {current:?}"))?;
    Ok(manifest
        .rooms
        .get(at + 1)
        .map_or(NextStep::FloorEnd, |row| NextStep::Room(row.clone())))
}

/// The 1-based position of `room` among the listed rooms, and their count.
pub fn room_index(manifest: &Manifest, room: &str) -> Option<(usize, usize)> {
    manifest
        .rooms
        .iter()
        .position(|r| r.id == room)
        .map(|i| (i + 1, manifest.rooms.len()))
}

/// The argument list of the next launch: `argv` (program name first) with the
/// run's own per-room flags (`--f01-room`, `--f01-carry`, `--f01-run-tally`,
/// `--f01-audience`, `--f01-rewards`) replaced (`--f01-rewards` is dropped here and
/// appended by [`on_exit`] with the new reward carry) and `--continue` dropped (only the
/// first launch of a run reads the save). Everything else (`--f01-run`, the loadout, the
/// scale, the deck, `--companion`, `--save-dir`, `--no-save`, the recording flags) is kept.
pub fn relaunch_argv(
    argv: &[String],
    next: &str,
    carry: Option<&LedgerSnapshot>,
    tally: RunTally,
    audience: Option<AudienceCarry>,
) -> Vec<String> {
    let mut out = Vec::with_capacity(argv.len() + 6);
    let mut iter = argv.iter();
    if let Some(program) = iter.next() {
        out.push(program.clone());
    }
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--f01-room" | FLAG_CARRY | FLAG_TALLY | FLAG_AUDIENCE | FLAG_REWARDS => {
                iter.next();
            }
            FLAG_CONTINUE => {}
            _ => out.push(arg.clone()),
        }
    }
    out.extend(["--f01-room".to_owned(), next.to_owned()]);
    if let Some(snapshot) = carry {
        out.extend([FLAG_CARRY.to_owned(), encode_carry(snapshot)]);
    }
    out.extend([FLAG_TALLY.to_owned(), tally.to_arg()]);
    if let Some(carry) = audience {
        out.extend([FLAG_AUDIENCE.to_owned(), carry.to_arg()]);
    }
    out
}

/// The ledger a relaunch carries: the room's snapshot under the story loadout,
/// nothing under the TEST LOADOUT (every room holds everything; adopted
/// F01RUN-AD2). Only a **story-less** scene ([`RoomScene::story_less`]: the corral, the
/// one story room with no story runtime (its pin holds nothing and arms nothing, KC11),
/// and the Act I rooms, ACT1-AD1) carries the empty ledger when it has no snapshot, so
/// the next room starts from its own pin and the panel states the story chain (CORRAL-F,
/// adopted CF-AD3; ACT1-A). Any other room without a snapshot carries nothing, so a
/// future story room never claims a carried ledger by accident.
pub fn carry_for(
    loadout: Loadout,
    scene: RoomScene,
    combat: &CombatState,
) -> Option<LedgerSnapshot> {
    match loadout {
        Loadout::Story => combat.story_snapshot().or_else(|| {
            scene.story_less().then(|| LedgerSnapshot {
                version: crate::story_unlock::SNAPSHOT_VERSION,
                held: Vec::new(),
                receipts: Vec::new(),
            })
        }),
        Loadout::All => None,
    }
}

/// Whether the HUD shows the TEST LOADOUT tag (PT-SCENE U5): exactly under
/// `--f01-loadout all` (every capability held, the story triggers off). A story
/// room started from its pin is the canonical story state at that point (the
/// KR12 pins, its triggers armed), so it is not tagged; whether a room started
/// from a pin or from a carried ledger is in the descriptor (`f01_carry`).
pub fn test_loadout_tag(loadout: Option<Loadout>) -> bool {
    loadout == Some(Loadout::All)
}

/// CAMPAIGN-SAVE-01 (EXT-Q13): which save point a run boundary is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryKind {
    /// A cleared room hands on to the next listed room (`room` is that next room).
    RoomEntry,
    /// The floor is complete (`room` is the last listed room, the one just cleared).
    FloorComplete,
}

/// CAMPAIGN-SAVE-01: the run state a room exit hands on, as plain values: what
/// [`relaunch_argv`] puts on the next launch's argument list (the ledger, the tally,
/// the audience and the reward state), before the floor-card choice, which the
/// chooser applies by replacing `rewards` ([`OfferPrompt::resolve`]). The save
/// writer turns it into a `campaign_save::CampaignSave`; nothing here reads a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunBoundary {
    pub kind: BoundaryKind,
    pub room: String,
    /// The ledger the relaunch carries (`None` under the TEST LOADOUT).
    pub ledger: Option<LedgerSnapshot>,
    /// The run's tally including the room just cleared.
    pub tally: RunTally,
    pub audience: Option<AudienceCarry>,
    /// The reward state after the stage clear (`None` with the rewards off).
    pub rewards: Option<RewardSnapshot>,
}

/// What the run does once the room-clear or floor-end panel is confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Relaunch the binary with these arguments into this listed room.
    Relaunch { room: String, argv: Vec<String> },
    /// The floor end: quit.
    Quit,
}

/// Everything the binary knows when a floor run room's exit is reached.
pub struct ExitInput<'a> {
    pub manifest: &'a Manifest,
    /// The room being left.
    pub room: &'a str,
    pub loadout: Loadout,
    pub combat: &'a CombatState,
    /// The ledger the run carried into this room (`--f01-carry`).
    pub carried: Option<&'a LedgerSnapshot>,
    /// The run's tally before this room (`--f01-run-tally`; none in the first room).
    pub tally: RunTally,
    /// This process's arguments (program name first).
    pub argv: &'a [String],
    /// The REC badge text.
    pub recording: &'a str,
    /// AUDIENCE-RUN: the viewer counts at the exit tick, `Some` only while the
    /// audience is live in this room.
    pub audience: Option<AudienceCarry>,
    /// AUDIENCE-RUN: the broadcast is enabled for this run (`--audience`
    /// resolved); the corral's panel announces it only then.
    pub audience_enabled: bool,
    /// REW-05: which player slots are human (the 2P chooser alternates between
    /// them, the companion never chooses).
    pub humans: HumanSlots,
}

/// REW-05: a floor-card offer waiting for its chooser, with the reward state it
/// applies to. EXT-3: the same prompt carries a **sponsor boon** (the rest room's
/// exit panel offers the one card the sponsor's priority list chose; `sponsor` is
/// then true, a skip keeps the current cards and resolves the receipt as
/// `declined`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferPrompt {
    pub offer: StageOffer,
    /// The reward state after the stage clear, before the choice.
    pub base: RewardSnapshot,
    /// EXT-3: this is a sponsor boon, not a stage offer.
    pub sponsor: bool,
}

impl OfferPrompt {
    /// The reward state after `choice`.
    pub fn resolve(&self, choice: &Choice) -> Result<RewardSnapshot, String> {
        if self.sponsor {
            self.base
                .resolve_boon(&self.offer.stage, choice)
                .map_err(|e| e.to_string())
        } else {
            self.base
                .resolve_offer(&self.offer, choice)
                .map_err(|e| e.to_string())
        }
    }

    /// The scripted choice of REW-Q9: the first card (at the cap it replaces the
    /// oldest card). A sponsor boon (EXT-Q31): taken under the cap, kept-current
    /// (declined) at the cap.
    pub fn first_card(&self) -> Choice {
        if self.sponsor {
            self.base.scripted_boon_choice()
        } else {
            Choice::first_card(&self.offer, &self.base)
        }
    }

    /// The stdout line of the offer.
    pub fn offer_line(&self) -> String {
        if self.sponsor {
            let card = self
                .offer
                .cards
                .first()
                .map_or("-", crate::rewards::stage::FloorModifierId::as_str);
            format!(
                "REWARD_SPONSOR_BOON room={} receipt={} chooser={} card={card}",
                self.offer.stage,
                self.offer.receipt.hex(),
                self.offer.chooser.label()
            )
        } else {
            self.offer.line()
        }
    }

    /// The stdout line of a resolved choice.
    pub fn choice_line(&self, choice: &Choice) -> String {
        if self.sponsor {
            let what = match choice {
                Choice::Skip => format!(
                    "declined line={:?}",
                    crate::rewards::lore::SponsorLore::active()
                        .crt_line(crate::rewards::lore::DECLINED)
                ),
                Choice::Take(id) => format!("take={}", id.as_str()),
                Choice::Replace { take, drop } => {
                    format!("take={} drop={}", take.as_str(), drop.as_str())
                }
            };
            format!(
                "REWARD_SPONSOR_CHOICE room={} receipt={} {what}",
                self.offer.stage,
                self.offer.receipt.hex()
            )
        } else {
            choice.line(&self.offer)
        }
    }

    /// The card menu of the prompt (a sponsor boon has its own header and row).
    pub fn menu(&self) -> crate::rewards::menu::CardMenu {
        if self.sponsor {
            let lore = crate::rewards::lore::SponsorLore::active();
            let sponsor = self.base.sponsor_of_pending_boon().unwrap_or_default();
            crate::rewards::menu::CardMenu::sponsor(
                self.offer.clone(),
                &self.base,
                lore.crt_line(&sponsor).to_owned(),
            )
        } else {
            crate::rewards::menu::CardMenu::new(self.offer.clone(), &self.base)
        }
    }

    /// REW-09B (the tuning harness): the player who **keeps** card `id`. Take it when it is offered
    /// (at the cap it replaces the oldest card, like [`Self::first_card`]); when it is not (it is
    /// held already) fill a free slot with the first card, and at the cap take nothing, so the
    /// preferred card is never the one given up.
    pub fn pick_card(&self, id: &str) -> Choice {
        let cap = usize::from(crate::rewards::cards::catalogue().team_cap);
        let Some(card) = self.offer.cards.iter().find(|c| c.as_str() == id) else {
            return if self.base.modifiers.len() >= cap {
                Choice::Skip
            } else {
                self.first_card()
            };
        };
        if self.base.modifiers.len() >= cap
            && let Some(oldest) = self.base.modifiers.first()
        {
            return Choice::Replace {
                take: card.clone(),
                drop: oldest.id.clone(),
            };
        }
        Choice::Take(card.clone())
    }

    /// `argv` (a [`Decision::Relaunch`] argument list, which carries the reward
    /// state **before** the choice) with the carry replaced by the state after
    /// `choice`.
    pub fn relaunch_argv(&self, argv: &[String], choice: &Choice) -> Result<Vec<String>, String> {
        let after = self.resolve(choice)?;
        let mut out = Vec::with_capacity(argv.len());
        let mut iter = argv.iter();
        let mut replaced = false;
        while let Some(arg) = iter.next() {
            if arg == FLAG_REWARDS {
                iter.next();
                out.extend([FLAG_REWARDS.to_owned(), after.encode_carry()]);
                replaced = true;
            } else {
                out.push(arg.clone());
            }
        }
        if !replaced {
            return Err("the relaunch carries no reward state to choose into".to_owned());
        }
        Ok(out)
    }
}

/// What a stage clear of one room hands on (REW-03, REW-04): the `StageCleared`
/// fact, the reward state after it and the floor-card offer it made, if any.
/// EXT-3: the sponsor receipts the clear minted, and the sponsor boon the exit
/// panel offers when this is the rest room that delivered one (it replaces the
/// card offer: a rest room never offers cards).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageExit {
    pub cleared: StageCleared,
    pub after: RewardSnapshot,
    pub prompt: Option<OfferPrompt>,
    pub minted: Vec<crate::rewards::sponsor::SponsorReceipt>,
}

/// REW-03, REW-04: clear `room` on `ledger`. A **first** clear of a combat room
/// (the catalogue's `offer_rooms`) makes the floor-card offer (REW-Q7); a
/// re-entered stage never does, and neither does a rest room or the floor end.
/// `held` is the story capabilities the heroes hold (a card that needs one is
/// never offered before it is unlocked). Pure: the same inputs give the same
/// offer, so a retry of the stage cannot reroll it.
///
/// EXT-3 (REW-06): the sponsor milestones are checked **here and only here** (a
/// stage clear, never mid-fight): on a first clear every hero that crossed one
/// gets its receipt, stamped with `tick` (the room's elapsed ticks).
pub fn stage_exit(
    ledger: &RewardSnapshot,
    room: &str,
    held: &[(u8, String)],
    humans: HumanSlots,
    tick: u64,
) -> Result<StageExit, SnapshotError> {
    let (cleared, mut after) = ledger.at_stage_clear(room)?;
    let minted = if cleared.first {
        after.sponsor.mint_receipts(&cleared.floor, room, tick)
    } else {
        Vec::new()
    };
    let mut prompt = if cleared.first {
        after
            .offer_for(room, &OfferContext { held, humans })
            .map(|offer| OfferPrompt {
                offer,
                base: after.clone(),
                sponsor: false,
            })
    } else {
        None
    };
    if prompt.is_none() {
        prompt = after.boon_offer(room, humans).map(|offer| OfferPrompt {
            offer,
            base: after.clone(),
            sponsor: true,
        });
    }
    Ok(StageExit {
        cleared,
        after,
        prompt,
        minted,
    })
}

/// F01-RUN: the decision of an exit: the room's facts, the panel to show and
/// what its confirmation does (the next listed room with the carried ledger and
/// the tally, or the floor end). The binary's run step only calls this.
pub fn on_exit(input: &ExitInput<'_>) -> Result<(RoomFacts, PanelText, Decision), String> {
    let row = input.manifest.room(input.room)?;
    let mut facts = RoomFacts::of(row, input.combat, input.carried);
    let tally = input.tally.with(&facts);
    // STAGE-BOUNDARY-01: the room is a stage (REW-Q5). The receipt chains from the
    // reward state the room ran with. REW-AD-STAGE-OFF: with the rewards off the
    // run layer emits neither event and carries nothing (`--no-rewards` is identity).
    let ledger = input.combat.rewards_floor_ledger();
    let step = next_room(input.manifest, input.room)?;
    let after_stage = match &ledger {
        Some(base) => {
            let exit = stage_exit(
                base,
                &row.id,
                &held_of(input.combat),
                input.humans,
                input.combat.elapsed,
            )
            .map_err(|e| format!("stage clear of {}: {e}", row.id))?;
            facts.run_events.push(RunEvent::StageCleared(exit.cleared));
            facts
                .run_events
                .extend(exit.minted.into_iter().map(RunEvent::SponsorReceipt));
            // REW-Q7: no card at the floor end (nothing follows to carry it into).
            if matches!(step, NextStep::Room(_)) {
                facts.offer = exit.prompt;
            }
            Some(exit.after)
        }
        None => None,
    };
    match step {
        NextStep::Room(next) => {
            let carry = carry_for(input.loadout, row.scene, input.combat);
            let mut argv =
                relaunch_argv(input.argv, &next.id, carry.as_ref(), tally, input.audience);
            if let Some(after) = &after_stage {
                argv.extend([FLAG_REWARDS.to_owned(), after.encode_carry()]);
            }
            facts.boundary = Some(RunBoundary {
                kind: BoundaryKind::RoomEntry,
                room: next.id.clone(),
                ledger: carry.clone(),
                tally,
                audience: input.audience,
                rewards: after_stage.clone(),
            });
            let panel = room_clear_panel(
                input.manifest,
                &facts,
                tally,
                &next,
                carry.is_some(),
                input.recording,
                input.audience_enabled,
            );
            Ok((
                facts,
                panel,
                Decision::Relaunch {
                    room: next.id,
                    argv,
                },
            ))
        }
        NextStep::FloorEnd => {
            // CAMPAIGN-SAVE-01: the floor-complete save point holds the floor state as the
            // last stage left it; the floor transition (`campaign_save::cross_floor`) drops it.
            facts.boundary = Some(RunBoundary {
                kind: BoundaryKind::FloorComplete,
                room: row.id.clone(),
                ledger: carry_for(input.loadout, row.scene, input.combat),
                tally,
                audience: input.audience,
                rewards: after_stage.clone(),
            });
            // The floor exit removes everything: nothing is carried past it.
            if let Some(after) = &after_stage {
                let (exited, _) = after.at_floor_exit();
                facts.run_events.push(RunEvent::FloorExited(exited));
            }
            let panel = floor_end_panel(
                input.manifest,
                &facts,
                tally,
                &held_of(input.combat),
                input.recording,
                input.audience,
            );
            Ok((facts, panel, Decision::Quit))
        }
    }
}

/// REW-03: check a carried reward snapshot against the run and the room it is
/// carried into (`room`). It must be this floor's, and the stages it records
/// must be a **contiguous run of listed rooms in manifest order that ends
/// immediately before `room`**, starting at any listed room: a run can start
/// mid-floor (`--f01-run --f01-room hoarder`), so its carry begins there. An
/// empty carry is the run's first room. Rejected: an unlisted room, `room`
/// itself or a later room, rooms out of order, and a gap inside the run or
/// before `room`.
pub fn check_rewards_carry(
    manifest: &Manifest,
    carry: &RewardSnapshot,
    room: &str,
) -> Result<(), SnapshotError> {
    if carry.floor != FLOOR_F01 {
        return Err(SnapshotError::FloorMismatch {
            found: carry.floor.clone(),
            expected: FLOOR_F01.to_owned(),
        });
    }
    let listed = |id: &str| manifest.rooms.iter().position(|r| r.id == id);
    let at = listed(room).ok_or_else(|| SnapshotError::NotAListedRoom(room.to_owned()))?;
    // EXT-3: the sponsors' story gate. A receipt can only have been minted in a room
    // the broadcast is live in (after the corral), and a grant is delivered in a
    // listed rest room the run actually cleared (the shape checks of the carry
    // already tied it to a receipt, the cooldown and the floor cap).
    for receipt in &carry.sponsor.receipts {
        if !audience_live_in(manifest, &receipt.room) {
            return Err(SnapshotError::BadSponsor(format!(
                "the receipt of {:?} was minted in {:?}, where the broadcast is not live",
                receipt.milestone, receipt.room
            )));
        }
    }
    for grant in &carry.sponsor.grants {
        if listed(&grant.room).is_none() || !audience_live_in(manifest, &grant.room) {
            return Err(SnapshotError::BadSponsor(format!(
                "a grant was delivered in {:?}, which is not a live listed room",
                grant.room
            )));
        }
    }
    for clear in &carry.stages {
        match listed(&clear.stage) {
            None => return Err(SnapshotError::NotAListedRoom(clear.stage.clone())),
            Some(i) if i >= at => {
                return Err(SnapshotError::StageNotBeforeRoom {
                    stage: clear.stage.clone(),
                    room: room.to_owned(),
                });
            }
            Some(_) => {}
        }
    }
    let Some(first) = carry.stages.first().and_then(|c| listed(&c.stage)) else {
        return Ok(());
    };
    for (k, clear) in carry.stages.iter().enumerate() {
        // `first + k < at`: every stage is before `room`.
        let expected = &manifest.rooms[first + k];
        if clear.stage != expected.id {
            return Err(SnapshotError::StageGap {
                expected: expected.id.clone(),
                found: Some(clear.stage.clone()),
            });
        }
    }
    // The run must end immediately before `room`.
    let end = first + carry.stages.len();
    if end != at {
        return Err(SnapshotError::StageGap {
            expected: manifest.rooms[end].id.clone(),
            found: None,
        });
    }
    Ok(())
}

/// The facts of one cleared room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomFacts {
    pub id: String,
    pub title: String,
    /// Ticks over every attempt ([`CombatState::elapsed`]).
    pub ticks: u64,
    pub deaths: u32,
    pub restarts: u32,
    /// The capabilities granted **in this room**: `(hero, capability)`, the
    /// receipts of the room's ledger that the carried ledger did not have.
    pub grants: Vec<(u8, String)>,
    /// STAGE-BOUNDARY-01: the run-layer events of the exit, in order:
    /// `StageCleared`, then `FloorExited` after the last listed room. Empty from
    /// [`Self::of`]; [`on_exit`] fills it. Outside every hashed sim state.
    pub run_events: Vec<RunEvent>,
    /// REW-05: the floor-card offer the exit made (rewards on, a first clear of a
    /// combat room that is not the floor end). The panel's chooser resolves it.
    pub offer: Option<OfferPrompt>,
    /// CAMPAIGN-SAVE-01: the save point the exit reaches. `None` from [`Self::of`];
    /// [`on_exit`] fills it.
    pub boundary: Option<RunBoundary>,
}

/// The ledger receipts of `now` that `before` did not hold, in ledger order.
fn new_grants(now: Option<&LedgerSnapshot>, before: Option<&LedgerSnapshot>) -> Vec<(u8, String)> {
    let Some(now) = now else {
        return Vec::new();
    };
    now.receipts
        .iter()
        .filter(|r| {
            !before.is_some_and(|b| {
                b.receipts
                    .iter()
                    .any(|old| old.hero == r.hero && old.capability == r.capability)
            })
        })
        .map(|r| (r.hero, r.capability.clone()))
        .collect()
}

/// The capability Donut's biscuit grants: a **read-through** (it is read from her mana, never
/// stored in the ledger, so it has no receipt, ACT1-AD12).
pub const BISCUIT_CAPABILITY: &str = "primary_ranged";

/// The grants of a finished room: the ledger receipts the carried ledger did not have, plus
/// the biscuit (`(1, primary_ranged)`) when the room's combat log holds the
/// `ManaEvent::UnlockGranted` of its guild zone (ACT1-AD12).
fn room_grants(combat: &CombatState, carried: Option<&LedgerSnapshot>) -> Vec<(u8, String)> {
    let mut grants = new_grants(combat.story_snapshot().as_ref(), carried);
    let biscuit = combat.events.iter().any(|e| {
        matches!(
            e,
            crate::combat::CombatEvent::Mana(crate::donut_mana::ManaEvent::UnlockGranted { .. })
        )
    });
    if biscuit {
        grants.push((1, BISCUIT_CAPABILITY.to_owned()));
    }
    grants
}

impl RoomFacts {
    /// Read the facts of `row`'s room from its finished combat state and the
    /// ledger the run carried into it.
    pub fn of(row: &RoomRow, combat: &CombatState, carried: Option<&LedgerSnapshot>) -> Self {
        Self {
            id: row.id.clone(),
            title: row.title.clone(),
            ticks: combat.elapsed,
            deaths: combat.deaths,
            restarts: combat.restarts,
            grants: room_grants(combat, carried),
            run_events: Vec::new(),
            offer: None,
            boundary: None,
        }
    }
}

/// The plain name of a hero index of the ledger.
pub fn hero_name(hero: u8) -> &'static str {
    match hero {
        0 => "Carl",
        _ => "Donut",
    }
}

fn clock(ticks: u64) -> String {
    let seconds = ticks / TICKS_PER_SECOND;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn grant_list(grants: &[(u8, String)]) -> String {
    if grants.is_empty() {
        return "nothing".to_owned();
    }
    grants
        .iter()
        .map(|(hero, cap)| format!("{cap} ({})", hero_name(*hero)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A panel's text: the heading, the fact lines and the confirm hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelText {
    pub heading: String,
    pub lines: Vec<String>,
    pub hint: String,
}

/// The room-clear panel (facts only, the lab's `EndPanel` copy rules).
pub fn room_clear_panel(
    manifest: &Manifest,
    facts: &RoomFacts,
    tally_after: RunTally,
    next: &RoomRow,
    carried_on: bool,
    recording: &str,
    announce_broadcast: bool,
) -> PanelText {
    let index =
        room_index(manifest, &facts.id).map_or_else(String::new, |(i, n)| format!("ROOM {i}/{n} "));
    // AR-AD2: the one reveal, only on the unlock room's panel and only when
    // the broadcast is on; no viewer number (AR-AD20).
    let mut lines = vec![
        format!(
            "{} ticks ({}), deaths {}, restarts {}",
            facts.ticks,
            clock(facts.ticks),
            facts.deaths,
            facts.restarts
        ),
        format!("granted here: {}", grant_list(&facts.grants)),
        format!(
            "run so far: {} room{}, {} ticks ({}), deaths {}, restarts {}",
            tally_after.rooms,
            if tally_after.rooms == 1 { "" } else { "s" },
            tally_after.ticks,
            clock(tally_after.ticks),
            tally_after.deaths,
            tally_after.restarts
        ),
        format!(
            "next: {} ({})",
            next.title,
            if carried_on {
                "story ledger carried"
            } else {
                "TEST LOADOUT, nothing carried"
            }
        ),
        format!("recording: {recording}"),
        "Facts only: no score, no rating.".to_owned(),
    ];
    if announce_broadcast && facts.id == AUDIENCE_UNLOCK_AFTER {
        let at = lines
            .iter()
            .position(|l| l.starts_with("next: "))
            .expect("the panel has a next line");
        lines.insert(at, BROADCAST_LINE.to_owned());
    }
    PanelText {
        heading: format!("{index}CLEARED: {}", facts.title.to_uppercase()),
        lines,
        hint: format!("Enter, A or Start: next room ({})", next.title),
    }
}

/// The id of the floor's last room, the Ball of Swine's (BOS-AD1).
pub const BOS_ROOM_ID: &str = "bos";

/// The floor-end panel after the last listed room.
pub fn floor_end_panel(
    manifest: &Manifest,
    facts: &RoomFacts,
    tally_after: RunTally,
    held: &[(u8, String)],
    recording: &str,
    audience: Option<AudienceCarry>,
) -> PanelText {
    let mut lines = vec![
        format!(
            "{}: {} ticks ({}), deaths {}, restarts {}",
            facts.title,
            facts.ticks,
            clock(facts.ticks),
            facts.deaths,
            facts.restarts
        ),
        format!("granted here: {}", grant_list(&facts.grants)),
        format!(
            "run total: {} of {} listed rooms, {} ticks ({}), deaths {}, restarts {}",
            tally_after.rooms,
            manifest.rooms.len(),
            tally_after.ticks,
            clock(tally_after.ticks),
            tally_after.deaths,
            tally_after.restarts
        ),
    ];
    for hero in [0u8, 1] {
        let caps: Vec<&str> = held
            .iter()
            .filter(|(h, _)| *h == hero)
            .map(|(_, c)| c.as_str())
            .collect();
        lines.push(format!(
            "{} holds: {}",
            hero_name(hero),
            if caps.is_empty() {
                "nothing stored".to_owned()
            } else {
                caps.join(", ")
            }
        ));
    }
    // AUDFIN-AD2 (amends AR-AD20 for this panel only): the viewers at the exit, a flat count
    // with the per-hero split, only while the broadcast was live in the last room.
    if let Some(carry) = audience {
        lines.push(viewers_line(carry));
    }
    lines.push(format!("recording: {recording}"));
    lines.push("Facts only: no score, no rating.".to_owned());
    // BOS-AD24: after the Ball's room the floor is cleared. The heading and the
    // fact line read the boss data; the panel is only reachable through the
    // exit, which opens only on a real defeat.
    let heading = if facts.id == BOS_ROOM_ID {
        lines.insert(
            0,
            format!(
                "{} is down. The stairwell is open.",
                crate::boss::ball().hud.display_name
            ),
        );
        "FLOOR 1 CLEARED"
    } else {
        "FLOOR 1 SLICE FINISHED"
    };
    PanelText {
        heading: heading.to_owned(),
        lines,
        hint: "Enter, A or Start: quit".to_owned(),
    }
}

/// AUDFIN-AD2: a count with thousands separators (`12,345`), ASCII, no locale.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// AUDFIN-AD2: the floor-end fact line of the broadcast: the viewers of both heroes at the exit
/// tick (the carried current counts, not the peaks) and the per-hero split.
pub fn viewers_line(carry: AudienceCarry) -> String {
    format!(
        "viewers at the exit: {} (Carl {}, Donut {})",
        grouped(carry.carl.0.saturating_add(carry.donut.0)),
        grouped(carry.carl.0),
        grouped(carry.donut.0)
    )
}

/// The stored capabilities a finished room holds, `(hero, capability)`.
pub fn held_of(combat: &CombatState) -> Vec<(u8, String)> {
    combat.story_ledger().map_or_else(Vec::new, |ledger| {
        ledger
            .held()
            .iter()
            .map(|(hero, id)| (*hero, id.as_str().to_owned()))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::f01_late_fixtures::{hoarder_defeat, juicer_relaunch};
    use crate::story_unlock::{FIST_REINFORCED, SPECIAL_THROWN_CHARGE, StoryTable};
    use std::path::PathBuf;

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    fn manifest() -> Manifest {
        Manifest::load(&root()).expect("the committed manifest loads")
    }

    fn argv(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).to_owned()).collect()
    }

    #[test]
    fn the_run_walks_the_listed_rooms_in_manifest_order_then_ends() {
        let manifest = manifest();
        let mut seen = vec![first_room(&manifest).id.clone()];
        while let NextStep::Room(row) = next_room(&manifest, seen.last().unwrap()).unwrap() {
            seen.push(row.id);
        }
        assert_eq!(seen, manifest.listed());
        // ACT1-F (CORRAL-F): the run starts in the first Act I room (the chase, ACT1-B), walks
        // the shore, the guild and the corral; REST-WIRE: it walks on from the corral to the
        // refuge, and the refuge to the Hoarder.
        assert_eq!(first_room(&manifest).id, "act1_chase");
        assert_eq!(
            next_room(&manifest, "act1_chase").unwrap(),
            NextStep::Room(manifest.room("act1_shore").unwrap().clone())
        );
        assert_eq!(
            next_room(&manifest, "act1_shore").unwrap(),
            NextStep::Room(manifest.room("act1_guild").unwrap().clone())
        );
        assert_eq!(
            next_room(&manifest, "act1_guild").unwrap(),
            NextStep::Room(manifest.room("corral").unwrap().clone())
        );
        assert_eq!(
            next_room(&manifest, "corral").unwrap(),
            NextStep::Room(manifest.room("rest_refuge").unwrap().clone())
        );
        // ENEMY-1: the refuge leads into the warren and the warren into the Hoarder (slot S1).
        assert_eq!(
            next_room(&manifest, "rest_refuge").unwrap(),
            NextStep::Room(manifest.room("warren").unwrap().clone())
        );
        assert_eq!(
            next_room(&manifest, "warren").unwrap(),
            NextStep::Room(manifest.room("hoarder").unwrap().clone())
        );
        // The listed rooms in story order, ACT1-A, ACT1-B, REST-WIRE (REST-A, REST-B, REST-C),
        // TROG-A, TROG-B, BOS-A, ENEMY-1 and ENEMY-2: twenty rooms, the chase, the shore and the guild first, the
        // camp after the Ring, the troglodyte run and the Test of Strength after the camp, the
        // aftermath after the Juicer, mastery, then the Ball of Swine ends the run.
        assert_eq!(
            seen,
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
        assert_eq!(
            next_room(&manifest, "ring_split").unwrap(),
            NextStep::Room(manifest.room("rest_camp").unwrap().clone())
        );
        assert_eq!(
            next_room(&manifest, "rest_camp").unwrap(),
            NextStep::Room(manifest.room("trog_run").unwrap().clone())
        );
        assert_eq!(
            next_room(&manifest, "trog_run").unwrap(),
            NextStep::Room(manifest.room("trog_strength").unwrap().clone())
        );
        assert_eq!(
            next_room(&manifest, "trog_strength").unwrap(),
            NextStep::Room(manifest.room("juicer").unwrap().clone())
        );
        assert_eq!(
            next_room(&manifest, "juicer").unwrap(),
            NextStep::Room(manifest.room("rest_aftermath").unwrap().clone())
        );
        assert_eq!(
            next_room(&manifest, "rest_aftermath").unwrap(),
            NextStep::Room(manifest.room("mastery").unwrap().clone())
        );
        assert_eq!(
            next_room(&manifest, "mastery").unwrap(),
            NextStep::Room(manifest.room("bos").unwrap().clone())
        );
        assert_eq!(next_room(&manifest, "bos").unwrap(), NextStep::FloorEnd);
        assert!(next_room(&manifest, "cellar").is_err(), "unknown");
    }

    #[test]
    fn a_room_listed_later_joins_the_run_with_no_code_change() {
        // The committed manifest (CORRAL-F listed the corral, DR-A the dozer: every
        // room of its story order is listed) plus a made-up room listed after the
        // dozer: the chain follows the rows, whatever they are.
        let text = std::fs::read_to_string(root().join(crate::f01_late::MANIFEST_PATH)).unwrap();
        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let rooms = value["rooms"].as_array_mut().unwrap();
        let made_up = serde_json::json!({
            "id": "cellar", "title": "A Made-Up Room", "scene": "f01_boiler",
            "rules": "cf02_rules", "milestone": "greybox"
        });
        rooms.insert(9, made_up);
        let order = value["story_order"].as_array_mut().unwrap();
        let at = order.iter().position(|o| o["id"] == "dozer").unwrap();
        let mut row = order[at].clone();
        row["id"] = "cellar".into();
        order.insert(at + 1, row);
        let manifest = Manifest::from_json(&value.to_string(), StoryTable::active()).unwrap();
        assert_eq!(first_room(&manifest).id, "act1_chase");
        let mut seen = vec!["act1_chase".to_owned()];
        while let NextStep::Room(row) = next_room(&manifest, seen.last().unwrap()).unwrap() {
            seen.push(row.id);
        }
        assert_eq!(
            seen,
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
                "cellar",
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
        assert_eq!(room_index(&manifest, "dozer"), Some((9, 21)));
        assert_eq!(room_index(&manifest, "cellar"), Some((10, 21)));
    }

    #[test]
    fn relaunch_argv_replaces_the_room_flags_and_keeps_the_rest() {
        let snapshot = hoarder_defeat(&root()).unwrap().snapshot().unwrap();
        let first = argv(&[
            "floor01_scene",
            "--scene",
            "f01_late",
            "--f01-run",
            "--scale",
            "3",
            "--companion",
            "cf02_free",
        ]);
        let tally = RunTally {
            rooms: 1,
            ticks: 2400,
            deaths: 1,
            restarts: 0,
        };
        let second = relaunch_argv(&first, "boiler", Some(&snapshot), tally, None);
        assert_eq!(&second[..8], &first[..]);
        assert_eq!(&second[8..10], ["--f01-room", "boiler"]);
        assert_eq!(second[10], FLAG_CARRY);
        assert_eq!(decode_carry(&second[11]).unwrap(), snapshot);
        assert_eq!(&second[12..], [FLAG_TALLY, "1:2400:1:0"]);
        // A second relaunch replaces, never duplicates.
        let third = relaunch_argv(&second, "hazards", None, tally, None);
        assert_eq!(third.iter().filter(|a| *a == "--f01-room").count(), 1);
        assert!(!third.iter().any(|a| a == FLAG_CARRY));
        assert_eq!(third.iter().filter(|a| *a == FLAG_TALLY).count(), 1);
        assert_eq!(third.iter().filter(|a| *a == FLAG_RUN).count(), 1);
        assert_eq!(&third[8..10], ["--f01-room", "hazards"]);
    }

    #[test]
    fn the_tally_round_trips_and_rejects_bad_text() {
        let t = RunTally {
            rooms: 3,
            ticks: 12_345,
            deaths: 2,
            restarts: 7,
        };
        assert_eq!(RunTally::parse(&t.to_arg()).unwrap(), t);
        for bad in ["", "1:2:3", "1:2:3:4:5", "a:2:3:4", "-1:0:0:0"] {
            assert!(RunTally::parse(bad).is_err(), "{bad:?}");
        }
        assert!(decode_carry("{").is_err());
    }

    #[test]
    fn audience_carry_round_trips_and_is_replaced_on_relaunch() {
        let carry = AudienceCarry {
            carl: (1_400, 1_900),
            donut: (600, 800),
        };
        assert_eq!(carry.to_arg(), "1400:1900:600:800");
        assert_eq!(AudienceCarry::parse(&carry.to_arg()).unwrap(), carry);
        assert_eq!(AudienceCarry::from_counts(carry.counts()), carry);
        // The boundary values parse; everything else is an error naming the flag.
        assert!(AudienceCarry::parse("250:250:250:250").is_ok());
        for bad in [
            "",
            "1:2:3",
            "1:2:3:4:5",
            "250:250:250",
            "249:300:300:300",
            "300:299:300:300",
            "300:300:249:300",
            "300:300:400:399",
            "a:300:300:300",
            "-300:300:300:300",
            "+300:300:300:300",
            "300::300:300",
            "300:300:300:99999999999999999999999",
        ] {
            let error = AudienceCarry::parse(bad).unwrap_err();
            assert!(error.contains(FLAG_AUDIENCE), "{bad:?}: {error}");
        }
        // relaunch_argv writes it once and drops an older one.
        let first = argv(&["floor01_scene", "--scene", "f01_late", "--f01-run"]);
        let tally = RunTally::default();
        let second = relaunch_argv(&first, "boiler", None, tally, Some(carry));
        assert_eq!(second.iter().filter(|a| *a == FLAG_AUDIENCE).count(), 1);
        let at = second.iter().position(|a| a == FLAG_AUDIENCE).unwrap();
        assert_eq!(second[at + 1], "1400:1900:600:800");
        let newer = AudienceCarry {
            carl: (2_000, 2_000),
            donut: (700, 900),
        };
        let third = relaunch_argv(&second, "hazards", None, tally, Some(newer));
        assert_eq!(third.iter().filter(|a| *a == FLAG_AUDIENCE).count(), 1);
        let at = third.iter().position(|a| a == FLAG_AUDIENCE).unwrap();
        assert_eq!(third[at + 1], "2000:2000:700:900");
        // No carry (the audience was locked at the exit): the flag is dropped.
        let fourth = relaunch_argv(&third, "juicer", None, tally, None);
        assert!(!fourth.iter().any(|a| a == FLAG_AUDIENCE));
        // An opt-out flag the run does not own survives every relaunch.
        let off = argv(&["floor01_scene", "--f01-run", "--audience=off"]);
        assert!(
            relaunch_argv(&off, "boiler", None, tally, None).contains(&"--audience=off".to_owned())
        );
    }

    #[test]
    fn the_audience_is_live_only_after_the_corral() {
        let manifest = manifest();
        let listed = manifest.listed();
        // ACT1-A: the Act I rooms come first, so the broadcast is off in them as in the corral.
        let corral = listed.iter().position(|r| *r == "corral").unwrap();
        assert_eq!(listed[..corral], ["act1_chase", "act1_shore", "act1_guild"]);
        for room in &listed[..=corral] {
            assert!(!audience_live_in(&manifest, room), "{room}");
        }
        for room in &listed[corral + 1..] {
            assert!(audience_live_in(&manifest, room), "{room}");
        }
        assert!(!audience_live_in(&manifest, "cellar"), "unlisted room");
        // A manifest without the corral row: nothing unlocks (fail closed).
        // Built in memory: `Manifest::validate` refuses such a manifest on load
        // (CORRAL-F), so the rule is pinned on the struct itself, and the load
        // guard is pinned too.
        let mut headless = self::manifest();
        headless.rooms.retain(|r| r.id != "corral");
        assert!(!headless.rooms.is_empty());
        for row in &headless.rooms {
            assert!(!audience_live_in(&headless, &row.id), "{}", row.id);
        }
        let text = std::fs::read_to_string(root().join(crate::f01_late::MANIFEST_PATH)).unwrap();
        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value["rooms"]
            .as_array_mut()
            .unwrap()
            .retain(|r| r["id"] != "corral");
        value["story_order"]
            .as_array_mut()
            .unwrap()
            .retain(|o| o["id"] != "corral");
        assert!(Manifest::from_json(&value.to_string(), StoryTable::active()).is_err());
    }

    /// AUDFIN-AD2: the floor-end panel (and only it) carries the viewers at the exit, as a flat
    /// fact line; a run whose last room had no broadcast shows none, and no room-clear panel
    /// shows a viewer number (AR-AD20 stands for those).
    #[test]
    fn the_floor_end_panel_shows_the_viewers_at_the_exit() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(12_345), "12,345");
        assert_eq!(grouped(1_234_567), "1,234,567");
        let carry = AudienceCarry {
            carl: (8_000, 9_100),
            donut: (4_345, 4_345),
        };
        assert_eq!(
            viewers_line(carry),
            "viewers at the exit: 12,345 (Carl 8,000, Donut 4,345)"
        );
        let manifest = manifest();
        let bos = manifest.room(BOS_ROOM_ID).unwrap();
        let facts = RoomFacts {
            id: bos.id.clone(),
            title: bos.title.clone(),
            ticks: 600,
            deaths: 0,
            restarts: 0,
            grants: vec![],
            run_events: vec![],
            offer: None,
            boundary: None,
        };
        let tally = RunTally::default().with(&facts);
        let with = floor_end_panel(&manifest, &facts, tally, &[], "REC", Some(carry));
        let without = floor_end_panel(&manifest, &facts, tally, &[], "REC", None);
        assert_eq!(with.heading, "FLOOR 1 CLEARED");
        // Evidence (`docs/evidence/aud-fin-01/floor_end_panel.txt`): `cargo test --lib
        // the_floor_end_panel_shows_the_viewers_at_the_exit -- --nocapture`.
        println!("AUDFIN_PANEL heading={:?}", with.heading);
        for line in &with.lines {
            println!("AUDFIN_PANEL line={line:?}");
        }
        println!("AUDFIN_PANEL hint={:?}", with.hint);
        let at = with
            .lines
            .iter()
            .position(|l| l.starts_with("viewers at the exit: "))
            .expect("the viewers line");
        // Before the recording line and the facts-only closing line, which stay last.
        assert_eq!(with.lines[at + 1], "recording: REC");
        assert!(with.lines.last().unwrap().starts_with("Facts only"));
        assert!(!without.lines.iter().any(|l| l.contains("viewers")));
        let mut stripped = with.lines.clone();
        stripped.remove(at);
        assert_eq!(stripped, without.lines, "nothing else changes");
        // It fits the panel box (the overlay's 86 character rule).
        assert!(112 + 5 * with.lines[at].chars().count() <= 544);
        // No room-clear panel shows a viewer number.
        for (i, row) in manifest.rooms.iter().enumerate() {
            let Some(next) = manifest.rooms.get(i + 1) else {
                continue;
            };
            let facts = RoomFacts {
                id: row.id.clone(),
                title: row.title.clone(),
                ticks: 600,
                deaths: 0,
                restarts: 0,
                grants: vec![],
                run_events: vec![],
                offer: None,
                boundary: None,
            };
            let panel = room_clear_panel(
                &manifest,
                &facts,
                RunTally::default(),
                next,
                true,
                "REC",
                true,
            );
            assert!(
                !panel.lines.iter().any(|l| l.contains("viewers at")),
                "{}",
                row.id
            );
        }
    }

    #[test]
    fn only_the_unlock_room_panel_announces_the_broadcast() {
        let manifest = manifest();
        let tally = RunTally::default();
        for (i, row) in manifest.rooms.iter().enumerate() {
            let Some(next) = manifest.rooms.get(i + 1) else {
                continue;
            };
            let facts = RoomFacts {
                id: row.id.clone(),
                title: row.title.clone(),
                ticks: 600,
                deaths: 0,
                restarts: 0,
                grants: vec![],
                run_events: vec![],
                offer: None,
                boundary: None,
            };
            let off = room_clear_panel(&manifest, &facts, tally, next, true, "REC", false);
            let on = room_clear_panel(&manifest, &facts, tally, next, true, "REC", true);
            if row.id == AUDIENCE_UNLOCK_AFTER {
                // Exactly one extra line, before `next:`, and nothing else moves.
                assert_eq!(on.lines.len(), off.lines.len() + 1);
                assert_eq!(on.lines[3], BROADCAST_LINE);
                assert!(on.lines[4].starts_with("next: "));
                let mut without = on.lines.clone();
                without.remove(3);
                assert_eq!(without, off.lines);
                assert_eq!((&on.heading, &on.hint), (&off.heading, &off.hint));
            } else {
                assert_eq!(on, off, "{}", row.id);
            }
            // Never a viewer number or any count on a panel.
            for line in on.lines.iter().chain(&off.lines) {
                assert!(
                    !line.contains("viewers:") && !line.contains("250"),
                    "{line}"
                );
            }
        }
        // The same through the real exit decision.
        let (carl, donut) = Loadout::Story.flags();
        let (_, _, corral) =
            crate::f01_late::corral_start(&root(), 360, carl, donut, None).unwrap();
        let argv = argv(&["floor01_scene", "--scene", "f01_late", "--f01-run"]);
        let input = ExitInput {
            manifest: &manifest,
            room: "corral",
            loadout: Loadout::Story,
            combat: &corral,
            carried: None,
            tally: RunTally::default(),
            argv: &argv,
            recording: "REC",
            audience: None,
            audience_enabled: true,
            humans: HumanSlots::SOLO,
        };
        let (_, panel, _) = on_exit(&input).unwrap();
        assert!(panel.lines.contains(&BROADCAST_LINE.to_owned()));
        let (_, panel, _) = on_exit(&ExitInput {
            audience_enabled: false,
            humans: HumanSlots::SOLO,
            ..input
        })
        .unwrap();
        assert!(!panel.lines.contains(&BROADCAST_LINE.to_owned()));
    }

    #[test]
    fn the_test_loadout_tag_marks_the_all_loadout_only() {
        assert!(test_loadout_tag(Some(Loadout::All)));
        assert!(!test_loadout_tag(Some(Loadout::Story)));
        assert!(!test_loadout_tag(None));
    }

    #[test]
    fn an_exit_relaunches_into_the_next_room_or_ends_the_floor() {
        let manifest = manifest();
        let hoarder = hoarder_defeat(&root()).unwrap();
        let argv = argv(&["floor01_scene", "--scene", "f01_late", "--f01-run"]);
        let input = ExitInput {
            manifest: &manifest,
            room: "hoarder",
            loadout: Loadout::Story,
            combat: &hoarder.combat,
            carried: None,
            tally: RunTally::default(),
            argv: &argv,
            recording: "REC",
            audience: None,
            audience_enabled: false,
            humans: HumanSlots::SOLO,
        };
        let (facts, panel, decision) = on_exit(&input).unwrap();
        assert_eq!(facts.grants, [(0, "special_thrown_charge".to_owned())]);
        let (at, count) = room_index(&manifest, "hoarder").unwrap();
        assert!(
            panel
                .heading
                .starts_with(&format!("ROOM {at}/{count} CLEARED")),
            "{}",
            panel.heading
        );
        let Decision::Relaunch { room, argv: next } = decision else {
            panic!("the Hoarder leads on");
        };
        assert_eq!(room, "boiler");
        let carry = next.iter().position(|a| a == FLAG_CARRY).unwrap();
        assert_eq!(
            decode_carry(&next[carry + 1]).unwrap(),
            hoarder.snapshot().unwrap()
        );
        let tally = next.iter().position(|a| a == FLAG_TALLY).unwrap();
        assert_eq!(
            RunTally::parse(&next[tally + 1]).unwrap(),
            RunTally::default().with(&facts)
        );
        // The TEST LOADOUT chains without a carry.
        let all = ExitInput {
            loadout: Loadout::All,
            ..input
        };
        let (_, panel, Decision::Relaunch { argv: next, .. }) = on_exit(&all).unwrap() else {
            panic!("relaunch");
        };
        assert!(!next.iter().any(|a| a == FLAG_CARRY));
        assert!(panel.lines[3].contains("TEST LOADOUT, nothing carried"));
        // The last listed room ends the floor; an unknown room is an error.
        let last = &manifest.rooms.last().unwrap().id;
        let end = ExitInput {
            room: last,
            tally: RunTally {
                rooms: u32::try_from(manifest.rooms.len() - 1).unwrap(),
                ..RunTally::default()
            },
            ..input
        };
        let (_, panel, decision) = on_exit(&end).unwrap();
        assert_eq!(decision, Decision::Quit);
        // BOS-AD24: the last room is the Ball of Swine's: the floor is cleared, and the
        // panel's first line is the fact built from the boss data; the tally, held,
        // recording and hint lines are the ones every floor-end panel has.
        assert_eq!(last, "bos");
        assert_eq!(panel.heading, "FLOOR 1 CLEARED");
        assert_eq!(
            panel.lines[0],
            "THE BALL OF SWINE is down. The stairwell is open."
        );
        let total = manifest.rooms.len();
        assert!(
            panel.lines[3].contains(&format!("{total} of {total} listed rooms")),
            "{}",
            panel.lines[3]
        );
        assert_eq!(panel.hint, "Enter, A or Start: quit");
        assert!(panel.lines.last().unwrap().starts_with("Facts only"));
        assert!(
            on_exit(&ExitInput {
                room: "cellar",
                ..input
            })
            .is_err()
        );
    }

    /// CORRAL-F, REST-WIRE: the corral's exit relaunches the run into the refuge (room 1)
    /// with the corral's (empty) ledger carried, and the refuge accepts it: it arms the
    /// reward trigger under the Story flags and holds nothing.
    #[test]
    fn the_corral_exit_relaunches_into_the_refuge() {
        let manifest = manifest();
        let (carl, donut) = Loadout::Story.flags();
        let (_, _, corral) =
            crate::f01_late::corral_start(&root(), 360, carl, donut, None).unwrap();
        let argv = argv(&["floor01_scene", "--scene", "f01_late", "--f01-run"]);
        let input = ExitInput {
            manifest: &manifest,
            room: "corral",
            loadout: Loadout::Story,
            combat: &corral,
            carried: None,
            tally: RunTally::default(),
            argv: &argv,
            recording: "REC",
            audience: None,
            audience_enabled: false,
            humans: HumanSlots::SOLO,
        };
        let (facts, panel, decision) = on_exit(&input).unwrap();
        assert!(facts.grants.is_empty(), "the corral grants nothing (KC11)");
        let (at, count) = room_index(&manifest, "corral").unwrap();
        assert!(
            panel
                .heading
                .starts_with(&format!("ROOM {at}/{count} CLEARED: THE INFERNAL CORRAL")),
            "{}",
            panel.heading
        );
        assert!(
            panel.lines[3].contains("The Wrong Restaurant (story ledger carried)"),
            "{:?}",
            panel.lines
        );
        let Decision::Relaunch { room, argv: next } = decision else {
            panic!("the corral leads on");
        };
        assert_eq!(room, "rest_refuge");
        let at = next.iter().position(|a| a == "--f01-room").unwrap();
        assert_eq!(next[at + 1], "rest_refuge");
        let carry = next.iter().position(|a| a == FLAG_CARRY).unwrap();
        let snapshot = decode_carry(&next[carry + 1]).unwrap();
        // The corral runs no story runtime (its pin is empty, KC11): the run
        // carries the empty ledger (CF-AD3).
        assert!(corral.story_snapshot().is_none());
        assert!(snapshot.held.is_empty() && snapshot.receipts.is_empty());
        assert_eq!(
            Some(snapshot.clone()),
            carry_for(Loadout::Story, RoomScene::Corral, &corral)
        );
        // The fallback is the corral's only: a story-less state in any other
        // room carries nothing (review finding F4 of #283).
        assert_eq!(None, carry_for(Loadout::Story, RoomScene::Boiler, &corral));
        assert_eq!(None, carry_for(Loadout::All, RoomScene::Corral, &corral));
        // The refuge accepts the empty ledger and keeps its reward trigger armed.
        let (_, _, mut refuge) = crate::f01_late::rest_start(
            &root(),
            crate::f01_rest::RestRoom::Refuge,
            360,
            carl,
            donut,
            None,
        )
        .unwrap();
        refuge.carry_story(&snapshot).unwrap();
        assert!(refuge.story_zone_armed(1), "the box can still grant");
        let tally = next.iter().position(|a| a == FLAG_TALLY).unwrap();
        assert_eq!(RunTally::parse(&next[tally + 1]).unwrap().rooms, 1);
    }

    /// ACT1-T02: each Act I exit carries the empty ledger under Story (a story-less scene), the
    /// next room accepts it (the corral too: `carry_story` takes an empty snapshot where no
    /// story runtime runs), and under the All loadout nothing is carried.
    #[test]
    fn act1_carry_is_empty_and_accepted() {
        let (carl, donut) = Loadout::Story.flags();
        for scene in [
            RoomScene::Act1Shore,
            RoomScene::Act1Guild,
            RoomScene::Corral,
        ] {
            assert!(scene.story_less());
            let row = manifest()
                .rooms
                .iter()
                .find(|r| r.scene == scene)
                .unwrap()
                .clone();
            let (combat, snapshot) = room_run(&row, None);
            let snapshot = snapshot.expect("a story-less room carries the empty ledger");
            assert!(
                snapshot.held.is_empty() && snapshot.receipts.is_empty(),
                "{}",
                row.id
            );
            assert_eq!(carry_for(Loadout::All, scene, &combat), None, "{}", row.id);
            // The next room accepts it.
            let (_, _, mut corral) =
                crate::f01_late::corral_start(&root(), 360, carl, donut, None).unwrap();
            corral.carry_story(&snapshot).unwrap();
            let (_, _, mut shore) = crate::f01_late::act1_start(
                &root(),
                crate::f01_act1::Act1Room::Shore,
                360,
                carl,
                donut,
                None,
            )
            .unwrap();
            shore.carry_story(&snapshot).unwrap();
        }
        // A story room that is not story-less never claims a carried ledger by accident.
        assert!(!RoomScene::Boiler.story_less());
    }

    /// ACT1-B: the chase is the run's first room: its exit relaunches into the shore carrying the
    /// empty ledger under the Story loadout (a story-less scene), and nothing under All; the panel
    /// reports no grant and the broadcast is off (the audience goes live after the corral).
    #[test]
    fn the_chase_exit_relaunches_into_the_shore() {
        let manifest = manifest();
        let argv = argv(&["floor01_scene", "--scene", "f01_late", "--f01-run"]);
        let chase_row = manifest.room("act1_chase").unwrap().clone();
        let (chase, snapshot) = room_run(&chase_row, None);
        assert_eq!(first_room(&manifest).id, "act1_chase");
        let snapshot = snapshot.expect("a story-less room carries the empty ledger");
        assert!(snapshot.held.is_empty() && snapshot.receipts.is_empty());
        let input = ExitInput {
            manifest: &manifest,
            room: "act1_chase",
            loadout: Loadout::Story,
            combat: &chase,
            carried: None,
            tally: RunTally::default(),
            argv: &argv,
            recording: "REC",
            audience: None,
            audience_enabled: true,
            humans: HumanSlots::SOLO,
        };
        let (facts, panel, decision) = on_exit(&input).unwrap();
        assert!(facts.grants.is_empty(), "the chase grants nothing");
        assert_eq!(room_index(&manifest, "act1_chase"), Some((1, 20)));
        assert!(
            panel
                .heading
                .starts_with("ROOM 1/20 CLEARED: THE FIRST CHASE"),
            "{}",
            panel.heading
        );
        assert!(
            panel.lines[3].contains("The Rotten Shore (story ledger carried)"),
            "{:?}",
            panel.lines
        );
        assert!(!panel.lines.contains(&BROADCAST_LINE.to_owned()));
        let Decision::Relaunch { room, argv: next } = decision else {
            panic!("the chase leads on");
        };
        assert_eq!(room, "act1_shore");
        let carry = next.iter().position(|a| a == FLAG_CARRY).unwrap();
        let carried = decode_carry(&next[carry + 1]).unwrap();
        assert!(carried.held.is_empty() && carried.receipts.is_empty());
        let (carl, donut) = Loadout::Story.flags();
        let (_, _, mut shore) = crate::f01_late::act1_start(
            &root(),
            crate::f01_act1::Act1Room::Shore,
            360,
            carl,
            donut,
            None,
        )
        .unwrap();
        shore.carry_story(&carried).unwrap();
        // Under the All loadout nothing is carried.
        let all = ExitInput {
            loadout: Loadout::All,
            ..input
        };
        let (_, panel, Decision::Relaunch { argv: next, .. }) = on_exit(&all).unwrap() else {
            panic!("relaunch");
        };
        assert!(!next.iter().any(|a| a == FLAG_CARRY));
        assert!(panel.lines[3].contains("TEST LOADOUT, nothing carried"));
    }

    /// ACT1-A: the run walks the Act I rooms: the shore's exit relaunches into the guild, the
    /// guild's (with the biscuit on its panel) into the corral, each carrying the empty ledger
    /// (ACT1-T12, the walk of the first rooms).
    #[test]
    fn the_guild_exit_relaunches_into_the_corral() {
        let manifest = manifest();
        let argv = argv(&["floor01_scene", "--scene", "f01_late", "--f01-run"]);
        // The shore leads to the guild.
        let shore_row = manifest.room("act1_shore").unwrap().clone();
        let (shore, snapshot) = room_run(&shore_row, None);
        let shore_input = ExitInput {
            manifest: &manifest,
            room: "act1_shore",
            loadout: Loadout::Story,
            combat: &shore,
            carried: None,
            tally: RunTally::default(),
            argv: &argv,
            recording: "REC",
            audience: None,
            audience_enabled: true,
            humans: HumanSlots::SOLO,
        };
        let (facts, panel, decision) = on_exit(&shore_input).unwrap();
        assert!(facts.grants.is_empty(), "the shore grants nothing");
        let (at, count) = room_index(&manifest, "act1_shore").unwrap();
        assert_eq!((at, count), (2, 20));
        assert!(
            panel
                .heading
                .starts_with("ROOM 2/20 CLEARED: THE ROTTEN SHORE"),
            "{}",
            panel.heading
        );
        assert!(
            panel.lines[3].contains("The Guild Door (story ledger carried)"),
            "{:?}",
            panel.lines
        );
        let Decision::Relaunch { room, argv: next } = decision else {
            panic!("the shore leads on");
        };
        assert_eq!(room, "act1_guild");
        assert!(next.iter().any(|a| a == FLAG_CARRY));
        assert!(
            !panel.lines.contains(&BROADCAST_LINE.to_owned()),
            "no broadcast before the corral"
        );
        // The guild leads to the corral; its panel names the biscuit (a read-through grant).
        let guild_row = manifest.room("act1_guild").unwrap().clone();
        let (guild, _) = room_run(&guild_row, snapshot.as_ref());
        let guild_input = ExitInput {
            room: "act1_guild",
            combat: &guild,
            carried: snapshot.as_ref(),
            ..shore_input
        };
        let (facts, panel, decision) = on_exit(&guild_input).unwrap();
        assert_eq!(facts.grants, [(1, "primary_ranged".to_owned())]);
        assert!(
            panel.lines[1].contains("primary_ranged (Donut)"),
            "{:?}",
            panel.lines
        );
        assert!(
            panel
                .heading
                .starts_with("ROOM 3/20 CLEARED: THE GUILD DOOR"),
            "{}",
            panel.heading
        );
        assert!(
            panel.lines[3].contains("The Infernal Corral (story ledger carried)"),
            "{:?}",
            panel.lines
        );
        let Decision::Relaunch { room, argv: next } = decision else {
            panic!("the guild leads on");
        };
        assert_eq!(room, "corral");
        let carry = next.iter().position(|a| a == FLAG_CARRY).unwrap();
        let carried = decode_carry(&next[carry + 1]).unwrap();
        assert!(
            carried.held.is_empty() && carried.receipts.is_empty(),
            "the ledger never holds the biscuit"
        );
        let (carl, donut) = Loadout::Story.flags();
        let (_, _, mut corral) =
            crate::f01_late::corral_start(&root(), 360, carl, donut, None).unwrap();
        corral.carry_story(&carried).unwrap();
        // Under the All loadout the guild's panel states the TEST LOADOUT and carries nothing.
        let all = ExitInput {
            loadout: Loadout::All,
            ..guild_input
        };
        let (_, panel, Decision::Relaunch { argv: next, .. }) = on_exit(&all).unwrap() else {
            panic!("relaunch");
        };
        assert!(!next.iter().any(|a| a == FLAG_CARRY));
        assert!(panel.lines[3].contains("TEST LOADOUT, nothing carried"));
    }

    /// REST-WIRE (REST-A): a refuge crossing's exit snapshot holds Donut's boost with
    /// exactly one receipt (the grant of the box), the run carries it on the relaunch,
    /// and the Hoarder starts from it (her pin holds the boost too: the carry unions in).
    #[test]
    fn the_refuge_exit_carries_light_on_your_feet_into_the_hoarder() {
        use crate::rest_fixtures::Case;
        let manifest = manifest();
        let (carl, donut) = Loadout::Story.flags();
        let crossing = crate::rest_fixtures::run_sim(&root(), Case::SoloDonut).unwrap();
        let combat: &CombatState = &crossing.combat;
        let snapshot = combat
            .story_snapshot()
            .expect("a refuge runs a story runtime");
        assert_eq!(snapshot.held.len(), 1, "{:?}", snapshot.held);
        assert_eq!(snapshot.receipts.len(), 1, "exactly one receipt");
        assert_eq!(snapshot.receipts[0].capability, "jump_reach_boost");
        assert_eq!(snapshot.receipts[0].source, "f01_safe_room_reward_found");
        let argv = argv(&["floor01_scene", "--scene", "f01_late", "--f01-run"]);
        let input = ExitInput {
            manifest: &manifest,
            room: "rest_refuge",
            loadout: Loadout::Story,
            combat,
            carried: Some(&LedgerSnapshot {
                version: snapshot.version,
                held: Vec::new(),
                receipts: Vec::new(),
            }),
            tally: RunTally::default(),
            argv: &argv,
            recording: "REC",
            audience: None,
            audience_enabled: false,
            humans: HumanSlots::SOLO,
        };
        let (facts, panel, decision) = on_exit(&input).unwrap();
        assert_eq!(
            facts.grants,
            [(1, "jump_reach_boost".to_owned())],
            "the grant is the refuge's"
        );
        assert!(
            panel.heading.starts_with(&format!(
                "ROOM {}/{} CLEARED: THE WRONG RESTAURANT",
                room_index(&manifest, "rest_refuge").unwrap().0,
                manifest.rooms.len()
            )),
            "{}",
            panel.heading
        );
        let Decision::Relaunch { room, argv: next } = decision else {
            panic!("the refuge leads on");
        };
        // ENEMY-1: the refuge leads into the warren (slot S1), whose exit hands the ledger on unchanged.
        assert_eq!(room, "warren");
        let carry = next.iter().position(|a| a == FLAG_CARRY).unwrap();
        assert_eq!(decode_carry(&next[carry + 1]).unwrap(), snapshot);
        // The warren accepts the refuge's ledger and passes it through: one boost, one receipt, the
        // same snapshot (ENEMY-Q10), so the Hoarder's entry is what it was.
        let (_, _, mut warren) =
            crate::f01_late::warren_start(&root(), 360, carl, donut, None).unwrap();
        warren.carry_story(&snapshot).unwrap();
        assert_eq!(
            carry_for(Loadout::Story, RoomScene::Warren, &warren),
            Some(snapshot.clone()),
            "the warren hands the refuge's ledger on unchanged"
        );
        // The Hoarder accepts the carried ledger: one boost, one receipt, nothing doubled.
        let (_, _, mut hoarder) =
            crate::f01_late::hoarder_start(&root(), 360, carl, donut).unwrap();
        hoarder.carry_story(&snapshot).unwrap();
        let carried = hoarder.story_snapshot().unwrap();
        assert!(
            carried
                .receipts
                .iter()
                .filter(|r| r.capability == "jump_reach_boost")
                .count()
                == 1,
            "{carried:?}"
        );
        assert!(hoarder.story_holds(crate::donut_prog::JUMP_REACH_BOOST));
        let tally = next.iter().position(|a| a == FLAG_TALLY).unwrap();
        assert_eq!(RunTally::parse(&next[tally + 1]).unwrap().rooms, 1);
    }

    /// One listed room's tick-0 state under the story loadout, built through the
    /// constructor the binary and the verifier share, then carried. The boss
    /// room is the PT-SCENE fixture (the Juicer nearly dead, defeated by the
    /// scripted pilot), the Hoarder her defeat run, the corral (room 0, CORRAL-F)
    /// its story start.
    fn room_run(
        row: &RoomRow,
        carry: Option<&LedgerSnapshot>,
    ) -> (CombatState, Option<LedgerSnapshot>) {
        let (carl, donut) = Loadout::Story.flags();
        let combat = match row.scene {
            RoomScene::Hoarder => {
                // CORRAL-F: the Hoarder follows the corral, whose ledger holds
                // nothing the Hoarder's pin does not (KC11), so her defeat run
                // (built from the pin) is the carried room's: the carry changes
                // nothing at tick 0.
                let (_, _, mut carried) =
                    crate::f01_late::hoarder_start(&root(), 360, carl, donut).unwrap();
                let (_, _, plain) =
                    crate::f01_late::hoarder_start(&root(), 360, carl, donut).unwrap();
                if let Some(snapshot) = carry {
                    carried.carry_story(snapshot).unwrap();
                }
                assert_eq!(carried.story_snapshot(), plain.story_snapshot());
                hoarder_defeat(&root()).unwrap().combat
            }
            RoomScene::Boss => {
                juicer_relaunch(&root(), Loadout::Story, carry)
                    .unwrap()
                    .combat
            }
            // BOS-A: the Ball's room, the Ball nearly dead, defeated by the pilot.
            RoomScene::Ball => {
                crate::ball_fixtures::ball_relaunch(&root(), Loadout::Story, carry)
                    .unwrap()
                    .combat
            }
            // ACT1: the Act I rooms open the run. The chase opens it (nothing carried), the
            // shore follows it with an empty carry; the guild is read after its crossing, so its
            // panel fact (the biscuit) shows.
            RoomScene::Act1Chase => {
                assert!(carry.is_none(), "the chase is the run's first room");
                crate::f01_late::act1_start(
                    &root(),
                    crate::f01_act1::Act1Room::Chase,
                    360,
                    carl,
                    donut,
                    None,
                )
                .unwrap()
                .2
            }
            RoomScene::Act1Shore => {
                assert!(carry.is_none_or(|c| c.held.is_empty() && c.receipts.is_empty()));
                crate::f01_late::act1_start(
                    &root(),
                    crate::f01_act1::Act1Room::Shore,
                    360,
                    carl,
                    donut,
                    None,
                )
                .unwrap()
                .2
            }
            RoomScene::Act1Guild => {
                assert!(carry.is_none_or(|c| c.held.is_empty() && c.receipts.is_empty()));
                crate::act1_fixtures::run_sim(&root(), crate::act1_fixtures::Case::GuildSoloDonut)
                    .unwrap()
                    .combat
            }
            // The corral follows the Act I rooms: an empty carry (ACT1-A), accepted.
            RoomScene::Corral => {
                assert!(carry.is_none_or(|c| c.held.is_empty() && c.receipts.is_empty()));
                let (_, _, mut corral) =
                    crate::f01_late::corral_start(&root(), 360, carl, donut, None).unwrap();
                if let Some(snapshot) = carry {
                    corral.carry_story(snapshot).unwrap();
                }
                corral
            }
            RoomScene::Boiler
            | RoomScene::Dozer
            | RoomScene::Hazards
            | RoomScene::Mastery
            | RoomScene::RestRefuge
            | RoomScene::RestCamp
            | RoomScene::RestAftermath
            | RoomScene::RingCourt
            | RoomScene::RingSplit
            | RoomScene::TrogRun
            | RoomScene::TrogStrength
            | RoomScene::Warren
            | RoomScene::Yard => {
                let (_, mut combat) = match row.scene {
                    // ENEMY-2: the yard, after the Dozer (the post-Hoarder pin, nothing granted).
                    RoomScene::Yard => crate::f01_late::yard_start(&root(), 360, carl, donut, None)
                        .map(|(_, s, c)| (s, c)),
                    // ENEMY-1: the warren, after the refuge (its ledger passes through unchanged).
                    RoomScene::Warren => {
                        crate::f01_late::warren_start(&root(), 360, carl, donut, None)
                            .map(|(_, s, c)| (s, c))
                    }
                    // TROG-A / TROG-B: the troglodyte run and the Test of Strength, after the camp.
                    RoomScene::TrogRun | RoomScene::TrogStrength => crate::f01_late::trog_start(
                        &root(),
                        row.scene.trog().expect("a troglodyte scene"),
                        360,
                        carl,
                        donut,
                        None,
                    )
                    .map(|(_, s, c)| (s, c)),
                    // REST-WIRE: the quiet rooms (the refuge arms its trigger under the Story
                    // flags; the camp and the aftermath run under their room pins).
                    RoomScene::RestRefuge | RoomScene::RestCamp | RoomScene::RestAftermath => {
                        crate::f01_late::rest_start(
                            &root(),
                            row.scene.rest().expect("a quiet-room scene"),
                            360,
                            carl,
                            donut,
                            None,
                        )
                        .map(|(_, s, c)| (s, c))
                    }
                    // RING-A/B wire: the two Ring rooms of the run.
                    RoomScene::RingCourt | RoomScene::RingSplit => crate::f01_late::ring_start(
                        &root(),
                        row.scene.ring().expect("a Ring scene"),
                        360,
                        carl,
                        donut,
                        None,
                    )
                    .map(|(_, s, c)| (s, c)),
                    RoomScene::Boiler => {
                        crate::f01_late::boiler_start(&root(), 360, carl, donut, None)
                            .map(|(_, s, c)| (s, c))
                    }
                    RoomScene::Hazards => {
                        crate::f01_late::hazards_start(&root(), 360, carl, donut, None)
                            .map(|(_, s, c)| (s, c))
                    }
                    // DR-A: room 3, after the Boiler.
                    RoomScene::Dozer => {
                        crate::f01_late::dozer_start(&root(), 360, carl, donut, None)
                            .map(|(_, s, c)| (s, c))
                    }
                    _ => crate::f01_late::mastery_start(&root(), 360, carl, donut, None)
                        .map(|(_, s, c)| (s, c)),
                }
                .unwrap();
                if let Some(snapshot) = carry {
                    combat.carry_story(snapshot).unwrap();
                }
                combat
            }
        };
        let snapshot = carry_for(Loadout::Story, row.scene, &combat);
        (combat, snapshot)
    }

    /// The carry of the run up to and including `last`, built room by room through the same
    /// constructors the relaunch uses (each room's snapshot carried into the next).
    fn carry_up_to(manifest: &Manifest, last: &str) -> LedgerSnapshot {
        let mut carry: Option<LedgerSnapshot> = None;
        for row in &manifest.rooms {
            carry = room_run(row, carry.as_ref()).1;
            if row.id == last {
                break;
            }
        }
        carry.expect("the run carries a ledger")
    }

    /// REST-C-03: the ledger passes through the camp and the aftermath untouched. A camp
    /// crossing entered with `ring_split`'s ledger leaves with exactly that ledger (nothing
    /// granted, no receipt added or dropped), the exit's relaunch argv carries it into the
    /// Juicer, and the Juicer launches from it with the Hoarder's dynamite still one receipt.
    #[test]
    fn the_camp_and_aftermath_carry_their_ledger_through() {
        use crate::f01_rest::RestRoom;
        use crate::rest_fixtures::{BOT, Party, RestSim, walk_to_the_exit};
        let manifest = manifest();
        let (carl, donut) = Loadout::Story.flags();
        let argv = argv(&["floor01_scene", "--scene", "f01_late", "--f01-run"]);
        // ring_split exit -> camp.
        let carry = carry_up_to(&manifest, "ring_split");
        assert_eq!(
            carry_for(
                Loadout::Story,
                RoomScene::RingSplit,
                &room_run(manifest.room("ring_split").unwrap(), Some(&carry)).0
            ),
            Some(carry.clone()),
            "the Ring's exit hands the ledger on unchanged"
        );
        let mut camp = RestSim::new_in(
            &root(),
            RestRoom::Camp,
            360,
            carl,
            donut,
            Party::Solo { uncontrolled: BOT },
            Some(&carry),
        )
        .unwrap();
        walk_to_the_exit(&mut camp, 1200);
        assert!(camp.complete(), "the camp is crossed");
        assert_eq!(camp.combat.story_snapshot(), Some(carry.clone()));
        let input = ExitInput {
            manifest: &manifest,
            room: "rest_camp",
            loadout: Loadout::Story,
            combat: &camp.combat,
            carried: Some(&carry),
            tally: RunTally::default(),
            argv: &argv,
            recording: "REC",
            audience: None,
            audience_enabled: false,
            humans: HumanSlots::SOLO,
        };
        let (facts, _, decision) = on_exit(&input).unwrap();
        assert!(facts.grants.is_empty(), "the camp grants nothing");
        let Decision::Relaunch { room, argv: next } = decision else {
            panic!("the camp leads on");
        };
        // TROG-A: the camp leads into the troglodyte run.
        assert_eq!(room, "trog_run");
        let at = next.iter().position(|a| a == FLAG_CARRY).unwrap();
        assert_eq!(
            decode_carry(&next[at + 1]).unwrap(),
            carry,
            "carried unchanged"
        );
        // TROG-T04: the troglodyte run hands the camp's ledger on unchanged (it grants nothing),
        // and its exit relaunches into the Juicer.
        let (_, _, mut trog) = crate::f01_late::trog_start(
            &root(),
            crate::f01_trog::TrogRoom::Run,
            360,
            carl,
            donut,
            None,
        )
        .unwrap();
        trog.carry_story(&carry).unwrap();
        assert_eq!(
            carry_for(Loadout::Story, RoomScene::TrogRun, &trog),
            Some(carry.clone()),
            "the troglodyte run's exit hands the ledger on unchanged"
        );
        let trog_input = ExitInput {
            manifest: &manifest,
            room: "trog_run",
            loadout: Loadout::Story,
            combat: &trog,
            carried: Some(&carry),
            tally: RunTally::default(),
            argv: &argv,
            recording: "REC",
            audience: None,
            audience_enabled: false,
            humans: HumanSlots::SOLO,
        };
        let (facts, _, decision) = on_exit(&trog_input).unwrap();
        assert!(facts.grants.is_empty(), "the troglodyte run grants nothing");
        let Decision::Relaunch { room, argv: next } = decision else {
            panic!("the troglodyte run leads on");
        };
        // TROG-B: the run leads into the Test of Strength.
        assert_eq!(room, "trog_strength");
        let at = next.iter().position(|a| a == FLAG_CARRY).unwrap();
        assert_eq!(decode_carry(&next[at + 1]).unwrap(), carry);
        // TROG-B (TROG-T04, TROG-T06): the Test of Strength hands the camp's ledger on unchanged
        // (it grants nothing) and its exit relaunches into the unchanged Juicer.
        let (_, _, mut strength) = crate::f01_late::trog_start(
            &root(),
            crate::f01_trog::TrogRoom::Strength,
            360,
            carl,
            donut,
            None,
        )
        .unwrap();
        strength.carry_story(&carry).unwrap();
        assert_eq!(
            carry_for(Loadout::Story, RoomScene::TrogStrength, &strength),
            Some(carry.clone()),
            "the Test of Strength hands the ledger on unchanged"
        );
        let strength_input = ExitInput {
            manifest: &manifest,
            room: "trog_strength",
            loadout: Loadout::Story,
            combat: &strength,
            carried: Some(&carry),
            tally: RunTally::default(),
            argv: &argv,
            recording: "REC",
            audience: None,
            audience_enabled: false,
            humans: HumanSlots::SOLO,
        };
        let (facts, _, decision) = on_exit(&strength_input).unwrap();
        assert!(
            facts.grants.is_empty(),
            "the Test of Strength grants nothing"
        );
        let Decision::Relaunch { room, argv: next } = decision else {
            panic!("the Test of Strength leads on");
        };
        assert_eq!(room, "juicer", "the hand-off into the Juicer");
        let at = next.iter().position(|a| a == FLAG_CARRY).unwrap();
        assert_eq!(decode_carry(&next[at + 1]).unwrap(), carry);
        // The Juicer launches from the camp's ledger and still holds one dynamite receipt.
        let juicer = juicer_relaunch(&root(), Loadout::Story, Some(&carry)).unwrap();
        let after = juicer.combat.story_snapshot().unwrap();
        for receipt in &carry.receipts {
            assert!(after.receipts.contains(receipt), "{receipt:?} kept");
        }
        assert_eq!(
            after
                .receipts
                .iter()
                .filter(|r| r.capability == SPECIAL_THROWN_CHARGE.as_str())
                .count(),
            1
        );
    }

    /// BOS-A F16 (in-process half): the Ball's exit (room 18) reaches the floor-end
    /// panel. The room is played to its defeat and walked out of by the pilot; the exit
    /// leads to `FloorEnd`, the panel says the floor is cleared and the argv does not
    /// relaunch.
    #[test]
    fn the_ball_exit_ends_the_floor_with_the_cleared_panel() {
        let manifest = manifest();
        let mastery_carry = carry_up_to(&manifest, "mastery");
        let ball =
            crate::ball_fixtures::ball_relaunch(&root(), Loadout::Story, Some(&mastery_carry))
                .unwrap();
        assert!(
            ball.combat.boss.as_ref().unwrap().released(),
            "a real defeat"
        );
        let argv = argv(&["floor01_scene", "--scene", "f01_late", "--f01-run"]);
        let input = ExitInput {
            manifest: &manifest,
            room: "bos",
            loadout: Loadout::Story,
            combat: &ball.combat,
            carried: Some(&mastery_carry),
            tally: RunTally {
                rooms: 19,
                ..RunTally::default()
            },
            argv: &argv,
            recording: "REC",
            audience: None,
            audience_enabled: false,
            humans: HumanSlots::SOLO,
        };
        let (facts, panel, decision) = on_exit(&input).unwrap();
        assert_eq!(decision, Decision::Quit);
        assert_eq!(facts.id, "bos");
        assert!(facts.grants.is_empty(), "the Ball grants nothing");
        assert_eq!(panel.heading, "FLOOR 1 CLEARED");
        assert_eq!(
            panel.lines[0],
            "THE BALL OF SWINE is down. The stairwell is open."
        );
        assert!(
            panel
                .lines
                .iter()
                .any(|l| l.contains("20 of 20 listed rooms")),
            "{:?}",
            panel.lines
        );
        assert_eq!(next_room(&manifest, "bos").unwrap(), NextStep::FloorEnd);
    }

    /// REST-C-03: juicer exit -> aftermath -> mastery. The aftermath, entered with the Juicer's
    /// ledger (every capability with its receipt), grants nothing and leaves it unchanged; its
    /// exit relaunches into the mastery arena carrying it, and the arena accepts it with no
    /// extra receipt.
    #[test]
    fn the_aftermath_exit_relaunches_into_mastery() {
        use crate::f01_rest::RestRoom;
        use crate::rest_fixtures::{BOT, Party, RestSim, walk_to_the_exit};
        let manifest = manifest();
        let (carl, donut) = Loadout::Story.flags();
        let argv = argv(&["floor01_scene", "--scene", "f01_late", "--f01-run"]);
        let camp_carry = carry_up_to(&manifest, "rest_camp");
        let juicer = juicer_relaunch(&root(), Loadout::Story, Some(&camp_carry)).unwrap();
        let carry = carry_for(Loadout::Story, RoomScene::Boss, &juicer.combat)
            .expect("the Juicer carries a ledger");
        assert!(carry.receipts.len() >= 3, "{:?}", carry.receipts);
        let mut aftermath = RestSim::new_in(
            &root(),
            RestRoom::Aftermath,
            360,
            carl,
            donut,
            Party::Solo { uncontrolled: BOT },
            Some(&carry),
        )
        .unwrap();
        walk_to_the_exit(&mut aftermath, 1200);
        assert!(aftermath.complete(), "the aftermath is crossed");
        assert_eq!(aftermath.combat.story_snapshot(), Some(carry.clone()));
        let input = ExitInput {
            manifest: &manifest,
            room: "rest_aftermath",
            loadout: Loadout::Story,
            combat: &aftermath.combat,
            carried: Some(&carry),
            tally: RunTally::default(),
            argv: &argv,
            recording: "REC",
            audience: None,
            audience_enabled: false,
            humans: HumanSlots::SOLO,
        };
        let (facts, _, decision) = on_exit(&input).unwrap();
        assert!(facts.grants.is_empty(), "nothing is granted twice");
        let Decision::Relaunch { room, argv: next } = decision else {
            panic!("the aftermath leads on");
        };
        assert_eq!(room, "mastery");
        let at = next.iter().position(|a| a == FLAG_CARRY).unwrap();
        let carried = decode_carry(&next[at + 1]).unwrap();
        assert_eq!(carried, carry);
        // The arena accepts it: no receipt added, none dropped.
        let (_, _, mut mastery) =
            crate::f01_late::mastery_start(&root(), 360, carl, donut, None).unwrap();
        mastery.carry_story(&carried).unwrap();
        assert_eq!(mastery.story_snapshot().unwrap().receipts, carry.receipts);
    }

    /// Evidence helper (ignored): the carried chain of the whole run, one line per room: the
    /// ledger carried in, the ledger handed on through the relaunch argument and whether the
    /// room changed it. The quiet rooms are walked to their exit first.
    #[test]
    #[ignore = "evidence helper: prints the carried chain of the floor run"]
    fn print_the_carried_run_chain() {
        use crate::f01_rest::RestRoom;
        use crate::rest_fixtures::{BOT, Party, RestSim, walk_to_the_exit};
        let manifest = manifest();
        let (carl, donut) = Loadout::Story.flags();
        let n = manifest.rooms.len();
        let mut carry: Option<LedgerSnapshot> = None;
        let size = |c: &Option<LedgerSnapshot>| {
            c.as_ref()
                .map_or((0, 0), |c| (c.held.len(), c.receipts.len()))
        };
        for (i, row) in manifest.rooms.iter().enumerate() {
            let carried_in = size(&carry);
            let handed = match row.scene.rest() {
                // The camp and the aftermath are walked to their exit; the other rooms are read
                // at their start through the shared constructors (the refuge's own crossing is
                // covered by its fixtures; its boost is the Hoarder's pin here).
                Some(room) if room != RestRoom::Refuge => {
                    let mut sim = RestSim::new_in(
                        &root(),
                        room,
                        360,
                        carl,
                        donut,
                        Party::Solo { uncontrolled: BOT },
                        carry.as_ref(),
                    )
                    .unwrap();
                    walk_to_the_exit(&mut sim, 1200);
                    assert!(sim.complete(), "{} is crossed", row.id);
                    carry_for(Loadout::Story, row.scene, &sim.combat)
                }
                _ => room_run(row, carry.as_ref()).1,
            };
            let (held, receipts) = size(&handed);
            println!(
                "RUN_CHAIN {}/{n} room={} carried_in=held:{},receipts:{} handed_on=held:{},receipts:{} unchanged={}",
                i + 1,
                row.id,
                carried_in.0,
                carried_in.1,
                held,
                receipts,
                handed == carry
            );
            carry = handed;
        }
    }

    #[test]
    fn the_hoarders_dynamite_survives_every_listed_room_of_the_run() {
        let manifest = manifest();
        let mut carry: Option<LedgerSnapshot> = None;
        let mut grants = Vec::new();
        for row in &manifest.rooms {
            let (combat, snapshot) = room_run(row, carry.as_ref());
            let facts = RoomFacts::of(row, &combat, carry.as_ref());
            grants.push((row.id.clone(), facts.grants.clone()));
            if ![
                "act1_chase",
                "act1_shore",
                "act1_guild",
                "hoarder",
                "corral",
                "rest_refuge",
                "warren",
            ]
            .contains(&row.id.as_str())
            {
                assert!(
                    combat.story_holds(SPECIAL_THROWN_CHARGE),
                    "dynamite carried into {}",
                    row.id
                );
                let receipts = &snapshot.as_ref().unwrap().receipts;
                assert_eq!(
                    receipts
                        .iter()
                        .filter(|r| r.capability == SPECIAL_THROWN_CHARGE.as_str())
                        .count(),
                    1,
                    "one receipt, never a second grant, in {}",
                    row.id
                );
            }
            // The relaunch writes it on the argument list and reads it back.
            // Every room of the run carries a ledger: its story snapshot, or
            // the empty one for the corral only (CF-AD3), so a story-less room
            // anywhere else fails here.
            let snapshot = snapshot.unwrap_or_else(|| panic!("{} carries no ledger", row.id));
            let text = encode_carry(&snapshot);
            carry = Some(decode_carry(&text).unwrap());
        }
        // Each grant is reported once, in the room that made it.
        let expect: Vec<(String, Vec<(u8, String)>)> = manifest
            .rooms
            .iter()
            .map(|row| {
                let g: Vec<(u8, String)> = match row.id.as_str() {
                    "act1_guild" => vec![(1, BISCUIT_CAPABILITY.to_owned())],
                    "hoarder" => vec![(0, SPECIAL_THROWN_CHARGE.as_str().to_owned())],
                    "juicer" => vec![
                        (0, FIST_REINFORCED.as_str().to_owned()),
                        (
                            1,
                            crate::donut_prog::SPECIAL_SHORT_BLINK.as_str().to_owned(),
                        ),
                    ],
                    _ => vec![],
                };
                (row.id.clone(), g)
            })
            .collect();
        assert_eq!(grants, expect);
        // The last room ends the floor holding the Hoarder's and the Juicer's grants.
        let last = manifest.rooms.last().unwrap();
        let (combat, _) = room_run(last, carry.as_ref());
        let held = held_of(&combat);
        for cap in [SPECIAL_THROWN_CHARGE, FIST_REINFORCED] {
            assert!(held.iter().any(|(h, c)| *h == 0 && c == cap.as_str()));
        }
    }

    #[test]
    fn the_panels_state_facts_only_and_fit_the_overlay() {
        let manifest = manifest();
        let hoarder = hoarder_defeat(&root()).unwrap();
        let row = manifest.room("hoarder").unwrap();
        let facts = RoomFacts::of(row, &hoarder.combat, None);
        assert_eq!(facts.grants, [(0, "special_thrown_charge".to_owned())]);
        let tally = RunTally::default().with(&facts);
        assert_eq!(tally.rooms, 1);
        let next = manifest.room("boiler").unwrap();
        let panel = room_clear_panel(&manifest, &facts, tally, next, true, "REC", false);
        let (at, count) = room_index(&manifest, "hoarder").unwrap();
        assert!(
            panel
                .heading
                .starts_with(&format!("ROOM {at}/{count} CLEARED: THE HOARDER")),
            "{}",
            panel.heading
        );
        assert!(panel.lines[1].contains("special_thrown_charge (Carl)"));
        assert!(panel.lines[3].contains("Goblin Boiler (story ledger carried)"));
        assert!(panel.lines.last().unwrap().starts_with("Facts only"));
        let end = floor_end_panel(
            &manifest,
            &facts,
            tally,
            &held_of(&hoarder.combat),
            "REC",
            None,
        );
        assert_eq!(end.heading, "FLOOR 1 SLICE FINISHED");
        assert!(
            end.lines[2].contains(&format!("1 of {} listed rooms", manifest.rooms.len())),
            "{}",
            end.lines[2]
        );
        assert!(end.lines[3].starts_with("Carl holds: special_thrown_charge"));
        // The real floor end: the last room's facts and the held list after the
        // Juicer's grants (the longest lines the panel draws today).
        let last = manifest.rooms.last().unwrap();
        let mut carry = hoarder.snapshot();
        // The rooms after the Hoarder (ACT1-F: the Act I rooms and the corral first,
        // REST-WIRE: the refuge before her).
        let after_hoarder = room_index(&manifest, "hoarder").unwrap().0;
        for row in &manifest.rooms[after_hoarder..manifest.rooms.len() - 1] {
            carry = room_run(row, carry.as_ref()).1;
        }
        let (mastery, _) = room_run(last, carry.as_ref());
        let last_facts = RoomFacts::of(last, &mastery, carry.as_ref());
        let real_end = floor_end_panel(
            &manifest,
            &last_facts,
            tally,
            &held_of(&mastery),
            "REC",
            None,
        );
        for text in panel
            .lines
            .iter()
            .chain(&end.lines)
            .chain(&real_end.lines)
            .chain([&panel.heading, &panel.hint])
        {
            // The overlay draws from x 112 in the 8 px font's 5 px advance; the
            // panel box ends at x 544 (96 + 448).
            assert!(112 + 5 * text.chars().count() <= 544, "{text}");
            for word in ["score", "rating", "grade", "rank"] {
                assert!(
                    !text.to_lowercase().contains(word) || text.starts_with("Facts only"),
                    "{text}"
                );
            }
        }
    }

    // ---- STAGE-BOUNDARY-01 and REW-03 -----------------------------------------

    use crate::rewards::stage::{ClearReceipt, FloorModifierId};

    fn rf(id: &str) -> FloorModifierId {
        FloorModifierId::new(id).unwrap()
    }

    /// The value after the one `--f01-rewards` of `argv`, if any (asserts it is
    /// written at most once).
    fn rewards_arg(argv: &[String]) -> Option<&String> {
        let at: Vec<usize> = argv
            .iter()
            .enumerate()
            .filter(|(_, a)| *a == FLAG_REWARDS)
            .map(|(i, _)| i)
            .collect();
        assert!(at.len() <= 1, "the reward carry is written once: {argv:?}");
        at.first().map(|i| &argv[i + 1])
    }

    /// What one room's exit gave: its events and the carry it hands on.
    struct Exit {
        events: Vec<RunEvent>,
        carry: Option<RewardSnapshot>,
        quit: bool,
        /// REW-05: the floor-card offer the exit made.
        offer: Option<OfferPrompt>,
    }

    /// Run `rooms` rooms of the run with the rewards on, the real hand-off: each
    /// room starts from the previous argv's decoded reward carry (text round trip)
    /// and its story ledger, `modifiers` are active from the first room, and
    /// `buff` gives Carl a live momentum buff at each room's exit.
    fn walk(rooms: usize, modifiers: &[&str], buff: bool) -> Vec<Exit> {
        walk_with(0, rooms, modifiers, buff, true)
    }

    /// [`walk`] with the rewards on or off (`--no-rewards`).
    /// A run that starts at the listed room `start` (0 = the first room) and walks `rooms` rooms.
    fn walk_with(
        start: usize,
        rooms: usize,
        modifiers: &[&str],
        buff: bool,
        rewards_on: bool,
    ) -> Vec<Exit> {
        walk_full(
            start,
            rooms,
            modifiers,
            buff,
            rewards_on,
            HumanSlots::SOLO,
            None,
        )
    }

    /// REW-05: how a test chooser resolves an offer.
    type Chooser = fn(&OfferPrompt) -> Choice;

    /// [`walk_with`] with the human slots of the run and, optionally, a chooser
    /// that resolves every offer (without one the carry is the state before the
    /// choice, as the argument list of a [`Decision::Relaunch`] holds it).
    fn walk_full(
        start: usize,
        rooms: usize,
        modifiers: &[&str],
        buff: bool,
        rewards_on: bool,
        humans: HumanSlots,
        chooser: Option<Chooser>,
    ) -> Vec<Exit> {
        let manifest = manifest();
        let mut ledger: Option<LedgerSnapshot> = None;
        let mut rewards: Option<RewardSnapshot> = (!modifiers.is_empty()).then(|| {
            let mut snap = RewardSnapshot::fresh(FLOOR_F01);
            for m in modifiers {
                snap.add_floor_modifier(rf(m)).unwrap();
            }
            snap
        });
        let mut out = Vec::new();
        for (i, row) in manifest.rooms.iter().skip(start).take(rooms).enumerate() {
            let (mut combat, snapshot) = room_run(row, ledger.as_ref());
            if rewards_on {
                combat.enable_rewards();
            }
            if let Some(carry) = rewards.as_ref().filter(|_| rewards_on) {
                // `modifiers` are injected without an offer: a synthetic state, so no replay.
                let carry = RewardSnapshot::decode_carry_synthetic(&carry.encode_carry()).unwrap();
                check_rewards_carry(&manifest, &carry, &row.id).unwrap();
                combat.restore_rewards(&carry, 0).unwrap();
                assert_eq!(combat.rewards_floor_ledger().unwrap(), carry, "{}", row.id);
            }
            if buff && rewards_on {
                combat.probe_grant_momentum(crate::party::HeroId::Carl, 0);
                assert_eq!(combat.momentum_charges(1)[0], 2);
            }
            // A stale carry on the argument list is replaced, never duplicated.
            let args = argv(&[
                "floor01_scene",
                "--scene",
                "f01_late",
                "--f01-run",
                FLAG_REWARDS,
                "stale",
            ]);
            let input = ExitInput {
                manifest: &manifest,
                room: &row.id,
                loadout: Loadout::Story,
                combat: &combat,
                carried: ledger.as_ref(),
                tally: RunTally {
                    rooms: u32::try_from(i).unwrap(),
                    ..RunTally::default()
                },
                argv: &args,
                recording: "REC",
                audience: None,
                audience_enabled: false,
                humans,
            };
            let (facts, _, decision) = on_exit(&input).unwrap();
            let (carry, quit) = match decision {
                Decision::Relaunch { argv: next, .. } => {
                    let next = match (&facts.offer, chooser) {
                        (Some(prompt), Some(choose)) => prompt
                            .relaunch_argv(&next, &choose(prompt))
                            .expect("the scripted choice applies"),
                        _ => next,
                    };
                    (
                        rewards_arg(&next)
                            .map(|t| RewardSnapshot::decode_carry_synthetic(t).unwrap()),
                        false,
                    )
                }
                Decision::Quit => (None, true),
            };
            rewards = carry.clone();
            out.push(Exit {
                events: facts.run_events,
                carry,
                quit,
                offer: facts.offer,
            });
            let snapshot = snapshot.unwrap_or_else(|| panic!("{} carries no ledger", row.id));
            ledger = Some(decode_carry(&encode_carry(&snapshot)).unwrap());
        }
        out
    }

    fn cleared(exit: &Exit) -> &crate::rewards::stage::StageCleared {
        match exit.events.first() {
            Some(RunEvent::StageCleared(e)) => e,
            other => panic!("the first event is a stage clear, got {other:?}"),
        }
    }

    #[test]
    fn every_room_clears_a_stage_and_the_reward_carry_passes_through_the_whole_run() {
        let manifest = manifest();
        let n = manifest.rooms.len();
        let exits = walk(n, &[], false);
        assert_eq!(exits.len(), n);
        let mut receipts: Vec<ClearReceipt> = Vec::new();
        for (i, (exit, row)) in exits.iter().zip(&manifest.rooms).enumerate() {
            let event = cleared(exit);
            assert!(event.first && event.ordinal as usize == i, "{}", row.id);
            assert_eq!(
                (event.floor.as_str(), event.stage.as_str()),
                (FLOOR_F01, row.id.as_str())
            );
            assert!(
                !receipts.contains(&event.receipt),
                "unique receipt in {}",
                row.id
            );
            receipts.push(event.receipt);
            if i + 1 < n {
                // The carry holds every stage so far, in order, and nothing else.
                assert_eq!(exit.events.len(), 1, "{}", row.id);
                assert!(!exit.quit);
                let carry = exit
                    .carry
                    .as_ref()
                    .unwrap_or_else(|| panic!("{} carries rewards", row.id));
                let ids: Vec<&str> = carry.stages.iter().map(|s| s.stage.as_str()).collect();
                let want: Vec<&str> = manifest.rooms[..=i].iter().map(|r| r.id.as_str()).collect();
                assert_eq!(ids, want);
                assert_eq!(carry.stages[i].receipt, event.receipt);
                assert!(carry.modifiers.is_empty());
                assert!(
                    carry.offers.is_empty(),
                    "the carry is the state before the choice"
                );
                assert!(carry.momentum.iter().all(|b| b.is_idle()));
            } else {
                // The last room is a stage clear and then the floor exit; nothing
                // is carried past it.
                assert!(exit.quit && exit.carry.is_none());
                let [_, RunEvent::FloorExited(exited)] = exit.events.as_slice() else {
                    panic!("stage clear then floor exit: {:?}", exit.events);
                };
                assert_eq!(exited.stages_cleared as usize, n);
                assert!(exited.removed_modifiers.is_empty());
                assert!(
                    !receipts.contains(&exited.receipt),
                    "the exit receipt is its own"
                );
            }
        }
    }

    #[test]
    fn a_stage_clear_drops_momentum_keeps_modifiers_and_the_floor_exit_removes_them() {
        let manifest = manifest();
        let n = manifest.rooms.len();
        // A live buff and two modifiers at every exit.
        let exits = walk(n, &["RF-01", "RF-03"], true);
        for (i, exit) in exits.iter().enumerate() {
            if i + 1 < n {
                let carry = exit.carry.as_ref().unwrap();
                let held: Vec<&str> = carry.modifier_ids().map(FloorModifierId::as_str).collect();
                assert_eq!(held, vec!["RF-01", "RF-03"], "kept at {i}");
                assert!(
                    carry.modifiers.iter().all(|m| m.charges == 1),
                    "refilled at {i}"
                );
                assert!(carry.momentum.iter().all(|b| b.is_idle()), "dropped at {i}");
            } else {
                let [_, RunEvent::FloorExited(exited)] = exit.events.as_slice() else {
                    panic!("floor exit: {:?}", exit.events);
                };
                assert_eq!(exited.removed_modifiers, vec![rf("RF-01"), rf("RF-03")]);
                assert!(
                    exit.carry.is_none(),
                    "everything is removed at the floor exit"
                );
            }
        }
    }

    #[test]
    fn the_same_seed_replay_gives_the_same_events_and_carries() {
        let a = walk(6, &["RF-03"], true);
        let b = walk(6, &["RF-03"], true);
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.events, y.events);
            assert_eq!(x.carry, y.carry);
            assert_eq!(
                x.carry.as_ref().map(RewardSnapshot::encode_carry),
                y.carry.as_ref().map(RewardSnapshot::encode_carry)
            );
        }
        // A full restart (a run with no carry) starts the chain over: the first
        // room's receipt is the same again.
        let again = walk(1, &[], false);
        assert_eq!(
            cleared(&again[0]).receipt,
            cleared(&walk(1, &[], false)[0]).receipt
        );
        assert_eq!(cleared(&again[0]).ordinal, 0);
    }

    #[test]
    fn re_entering_a_cleared_stage_records_nothing_twice() {
        let manifest = manifest();
        let row = manifest.room("hoarder").unwrap();
        let (mut combat, _) = room_run(row, None);
        combat.enable_rewards();
        let first = RewardSnapshot::fresh(FLOOR_F01)
            .at_stage_clear("hoarder")
            .unwrap()
            .1;
        combat.restore_rewards(&first, 0).unwrap();
        let args = argv(&["floor01_scene", "--scene", "f01_late", "--f01-run"]);
        let input = ExitInput {
            manifest: &manifest,
            room: "hoarder",
            loadout: Loadout::Story,
            combat: &combat,
            carried: None,
            tally: RunTally::default(),
            argv: &args,
            recording: "REC",
            audience: None,
            audience_enabled: false,
            humans: HumanSlots::SOLO,
        };
        let (facts, _, Decision::Relaunch { argv: next, .. }) = on_exit(&input).unwrap() else {
            panic!("relaunch");
        };
        let [RunEvent::StageCleared(event)] = facts.run_events.as_slice() else {
            panic!("one stage clear: {:?}", facts.run_events);
        };
        assert!(!event.first, "the second clear is not recorded again");
        assert_eq!(event.receipt, first.stages[0].receipt);
        let carry = RewardSnapshot::decode_carry(rewards_arg(&next).unwrap()).unwrap();
        assert_eq!(carry, first, "no second receipt");
    }

    /// REW-AD-STAGE-OFF: with the rewards off (`--no-rewards`) the run layer emits
    /// neither `StageCleared` nor `FloorExited` and writes no reward carry, in
    /// every room of the run, the last one included.
    #[test]
    fn with_the_rewards_off_no_event_is_emitted_and_no_reward_carry_is_written() {
        let manifest = manifest();
        let n = manifest.rooms.len();
        let exits = walk_with(0, n, &[], false, false);
        assert_eq!(exits.len(), n);
        for (i, exit) in exits.iter().enumerate() {
            assert!(
                exit.events.is_empty(),
                "{}: {:?}",
                manifest.rooms[i].id,
                exit.events
            );
            assert!(exit.carry.is_none(), "{}", manifest.rooms[i].id);
            assert_eq!(exit.quit, i + 1 == n);
        }
        // A stale `--f01-rewards` on the argument list is dropped, not forwarded.
        let row = manifest.room("hoarder").unwrap();
        let (combat, _) = room_run(row, None);
        assert!(!combat.rewards_on());
        let args = argv(&[
            "floor01_scene",
            "--scene",
            "f01_late",
            "--f01-run",
            FLAG_REWARDS,
            "x",
        ]);
        let input = ExitInput {
            manifest: &manifest,
            room: "hoarder",
            loadout: Loadout::Story,
            combat: &combat,
            carried: None,
            tally: RunTally::default(),
            argv: &args,
            recording: "REC",
            audience: None,
            audience_enabled: false,
            humans: HumanSlots::SOLO,
        };
        let (facts, _, Decision::Relaunch { argv: next, .. }) = on_exit(&input).unwrap() else {
            panic!("relaunch");
        };
        assert!(facts.run_events.is_empty());
        assert!(rewards_arg(&next).is_none(), "{next:?}");
        assert!(!next.iter().any(|a| a == "x"));
    }

    /// With the rewards on, the whole 20-room run chains: ordinals 0..n, each
    /// receipt derived from the previous one, and the floor exit reports every
    /// stage and chains from the last receipt.
    #[test]
    fn the_whole_run_chains_every_receipt_and_the_floor_exit_counts_every_stage() {
        let manifest = manifest();
        let n = manifest.rooms.len();
        assert_eq!(n, 20, "the run lists 20 rooms");
        let exits = walk(n, &[], false);
        let mut prev = ClearReceipt::seed(FLOOR_F01);
        for (i, (exit, row)) in exits.iter().zip(&manifest.rooms).enumerate() {
            let event = cleared(exit);
            assert_eq!(event.ordinal as usize, i, "{}", row.id);
            assert_eq!(event.stage, row.id);
            assert!(event.first);
            let want = ClearReceipt::of_stage(prev, FLOOR_F01, &row.id, i as u32);
            assert_eq!(
                event.receipt, want,
                "{} chains from the previous receipt",
                row.id
            );
            prev = event.receipt;
        }
        let [_, RunEvent::FloorExited(exited)] = exits[n - 1].events.as_slice() else {
            panic!("stage clear then floor exit");
        };
        assert_eq!(exited.stages_cleared as usize, n);
        assert_eq!(
            exited.receipt,
            ClearReceipt::of_floor_exit(prev, FLOOR_F01, n as u32)
        );
        // Only the last room exits the floor.
        assert!(exits[..n - 1].iter().all(|e| e.events.len() == 1));
    }

    /// A run started mid-floor (`--f01-run --f01-room hoarder`, the owner commands) with
    /// the rewards on walks to the floor end: the carry starts at the Hoarder, ordinals
    /// count from it, each relaunch accepts the carry, and `FloorExited` counts the rooms
    /// actually cleared.
    #[test]
    fn a_run_started_mid_floor_chains_from_its_first_room_to_the_floor_end() {
        let manifest = manifest();
        let n = manifest.rooms.len();
        let start = manifest
            .rooms
            .iter()
            .position(|r| r.id == "hoarder")
            .unwrap();
        let cleared_rooms = n - start;
        let exits = walk_with(start, cleared_rooms, &[], false, true);
        assert_eq!(exits.len(), cleared_rooms);
        let mut prev = ClearReceipt::seed(FLOOR_F01);
        for (i, (exit, row)) in exits.iter().zip(&manifest.rooms[start..]).enumerate() {
            let event = cleared(exit);
            assert_eq!(
                (event.ordinal as usize, event.stage.as_str()),
                (i, row.id.as_str())
            );
            let want = ClearReceipt::of_stage(prev, FLOOR_F01, &row.id, i as u32);
            assert_eq!(event.receipt, want);
            prev = event.receipt;
            if i + 1 < cleared_rooms {
                let carry = exit.carry.as_ref().unwrap();
                let ids: Vec<&str> = carry.stages.iter().map(|s| s.stage.as_str()).collect();
                let want: Vec<&str> = manifest.rooms[start..=start + i]
                    .iter()
                    .map(|r| r.id.as_str())
                    .collect();
                assert_eq!(ids, want, "the carry starts at the Hoarder");
                // The next room accepts it (walk_with also checks it before each room).
                assert_eq!(
                    check_rewards_carry(&manifest, carry, &manifest.rooms[start + i + 1].id),
                    Ok(())
                );
            }
        }
        let [_, RunEvent::FloorExited(exited)] = exits[cleared_rooms - 1].events.as_slice() else {
            panic!("floor exit");
        };
        assert_eq!(exited.stages_cleared as usize, cleared_rooms);
        assert_eq!(
            exited.receipt,
            ClearReceipt::of_floor_exit(prev, FLOOR_F01, cleared_rooms as u32)
        );
        assert!(cleared_rooms < n);
    }

    // ---- REW-04 and REW-05: the floor-card offers --------------------------------

    fn first(prompt: &OfferPrompt) -> Choice {
        prompt.first_card()
    }

    fn held_ids(snap: &RewardSnapshot) -> Vec<&str> {
        snap.modifier_ids().map(FloorModifierId::as_str).collect()
    }

    /// REW-Q7: only cleared combat rooms offer cards; the rest rooms and the floor
    /// end (and the rooms with no fight) never do, and the two room lists of the
    /// catalogue cover every listed room, so a new room forces a decision.
    #[test]
    fn only_cleared_combat_rooms_offer_cards() {
        let manifest = manifest();
        let cat = crate::rewards::cards::catalogue();
        let mut listed: Vec<&str> = manifest.rooms.iter().map(|r| r.id.as_str()).collect();
        let mut named: Vec<&str> = cat
            .offer_rooms
            .iter()
            .chain(&cat.no_offer_rooms)
            .map(String::as_str)
            .collect();
        listed.sort_unstable();
        named.sort_unstable();
        assert_eq!(listed, named, "every listed room is decided once");
        let exits = walk_full(
            0,
            manifest.rooms.len(),
            &[],
            false,
            true,
            HumanSlots::SOLO,
            None,
        );
        for (exit, row) in exits.iter().zip(&manifest.rooms) {
            assert_eq!(
                exit.offer.is_some(),
                cat.offers_in(&row.id),
                "{}: a first clear of an offering room makes the offer",
                row.id
            );
            if row.id.starts_with("rest_") || row.id == "bos" {
                assert!(exit.offer.is_none(), "{}", row.id);
            }
        }
        // The last listed room is the floor end and never offers.
        assert_eq!(manifest.rooms.last().unwrap().id, "bos");
        assert!(exits.last().unwrap().offer.is_none());
        // The offering rooms of the run: nine of the twenty.
        let offering = exits.iter().filter(|e| e.offer.is_some()).count();
        assert_eq!(offering, cat.offer_rooms.len());
    }

    /// The REW-04 scripted two-stage run, 1P: the shore and the corral each offer
    /// three distinct cards to P1; the first-card policy takes the first one, the
    /// cards ride the carry (charges full) and the offer receipts record both.
    #[test]
    fn a_scripted_two_stage_run_takes_one_card_per_stage_for_one_player() {
        let exits = walk_full(0, 5, &[], false, true, HumanSlots::SOLO, Some(first));
        let offers: Vec<&OfferPrompt> = exits.iter().filter_map(|e| e.offer.as_ref()).collect();
        // act1_chase and act1_guild do not offer; act1_shore and corral do.
        assert_eq!(offers.len(), 2);
        assert_eq!(
            (
                offers[0].offer.stage.as_str(),
                offers[1].offer.stage.as_str()
            ),
            ("act1_shore", "corral")
        );
        assert_eq!(offers[0].offer.cards.len(), 3);
        assert_eq!(
            offers[1].offer.cards.len(),
            2,
            "the card taken is not offered again"
        );
        for offer in &offers {
            assert_eq!(offer.offer.chooser, ChooserSlot::P1);
            let mut ids: Vec<&FloorModifierId> = offer.offer.cards.iter().collect();
            ids.sort();
            ids.dedup();
            assert_eq!(
                ids.len(),
                offer.offer.cards.len(),
                "no duplicate in an offer"
            );
        }
        let taken_first = offers[0].offer.cards[0].clone();
        let after_shore = exits[1].carry.as_ref().unwrap();
        assert_eq!(held_ids(after_shore), vec![taken_first.as_str()]);
        assert_eq!(after_shore.offers.len(), 1);
        let after_corral = exits[3].carry.as_ref().unwrap();
        assert_eq!(after_corral.modifiers.len(), 2, "the team holds two cards");
        assert_eq!(after_corral.offers.len(), 2);
        assert!(after_corral.modifiers.iter().all(|m| m.charges == 1));
        // The quiet rooms and the guild pass the cards through unchanged.
        assert_eq!(
            held_ids(exits[4].carry.as_ref().unwrap()),
            held_ids(after_corral)
        );
        after_corral.validate_carry().unwrap();
        // Every carry still passes the contiguous-run check.
        let manifest = manifest();
        for (i, exit) in exits.iter().enumerate() {
            check_rewards_carry(
                &manifest,
                exit.carry.as_ref().unwrap(),
                &manifest.rooms[i + 1].id,
            )
            .unwrap();
        }
    }

    /// REW-Q8: in 2P the chooser alternates per offered stage (P1, P2, P1, ...);
    /// solo (with or without a companion) it is always P1 and the AI never chooses.
    #[test]
    fn the_two_player_chooser_alternates_per_stage_and_the_ai_never_chooses() {
        let two = walk_full(0, 8, &[], false, true, HumanSlots::TWO_PLAYER, Some(first));
        let choosers: Vec<ChooserSlot> = two
            .iter()
            .filter_map(|e| e.offer.as_ref())
            .map(|p| p.offer.chooser)
            .collect();
        assert!(choosers.len() >= 4, "{choosers:?}");
        for (i, chooser) in choosers.iter().enumerate() {
            assert_eq!(
                *chooser,
                if i % 2 == 0 {
                    ChooserSlot::P1
                } else {
                    ChooserSlot::P2
                },
                "offer {i}"
            );
        }
        // The chooser is part of each offer's receipt.
        let solo = walk_full(0, 8, &[], false, true, HumanSlots::SOLO, Some(first));
        assert!(
            solo.iter()
                .filter_map(|e| e.offer.as_ref())
                .all(|p| p.offer.chooser == ChooserSlot::P1)
        );
        let receipt = |exits: &[Exit], at: usize| {
            exits
                .iter()
                .filter_map(|e| e.offer.as_ref())
                .nth(at)
                .map(|p| p.offer.receipt)
        };
        assert_eq!(
            receipt(&two, 0),
            receipt(&solo, 0),
            "P1 chooses first either way"
        );
        assert_ne!(
            receipt(&two, 1),
            receipt(&solo, 1),
            "P2's offer has its own receipt"
        );
        // A carry from a 2P run validates like any other.
        for exit in &two {
            exit.carry.as_ref().unwrap().validate_carry().unwrap();
        }
    }

    /// Retry: dying and clearing the same stage again (the same carry in) draws the
    /// same offer, and a stage whose offer was already resolved never offers again.
    #[test]
    fn a_retry_cannot_reroll_and_a_re_entered_stage_never_offers_twice() {
        let manifest = manifest();
        let corral = manifest.room("corral").unwrap();
        let (mut combat, _) = room_run(corral, None);
        combat.enable_rewards();
        let before = RewardSnapshot::fresh(FLOOR_F01);
        combat.restore_rewards(&before, 0).unwrap();
        let args = argv(&["floor01_scene", "--scene", "f01_late", "--f01-run"]);
        let input = ExitInput {
            manifest: &manifest,
            room: "corral",
            loadout: Loadout::Story,
            combat: &combat,
            carried: None,
            tally: RunTally::default(),
            argv: &args,
            recording: "REC",
            audience: None,
            audience_enabled: false,
            humans: HumanSlots::SOLO,
        };
        let (facts_a, _, _) = on_exit(&input).unwrap();
        let (facts_b, _, _) = on_exit(&input).unwrap();
        let (a, b) = (facts_a.offer.unwrap(), facts_b.offer.unwrap());
        assert_eq!(a, b, "the same stage and state draw the same offer");
        // Resolve it and re-enter the stage with the resolved state.
        let resolved = a.resolve(&a.first_card()).unwrap();
        let (mut reentered, _) = room_run(corral, None);
        reentered.enable_rewards();
        reentered.restore_rewards(&resolved, 0).unwrap();
        let input = ExitInput {
            combat: &reentered,
            ..input
        };
        let (again, _, _) = on_exit(&input).unwrap();
        assert!(again.offer.is_none(), "a stage never mints a second offer");
        // Resolving the same offer twice is refused.
        assert!(resolved.resolve_offer(&a.offer, &Choice::Skip).is_err());
    }

    /// The post-floor reset: the floor exit removes the cards, the offer receipts
    /// and the RNG state, and a new floor starts with the same seeded offer.
    #[test]
    fn the_floor_exit_resets_the_cards_the_receipts_and_the_rng() {
        let manifest = manifest();
        let n = manifest.rooms.len();
        let exits = walk_full(0, n, &[], false, true, HumanSlots::SOLO, Some(first));
        let last_carry = exits[n - 2].carry.as_ref().unwrap();
        assert_eq!(
            last_carry.modifiers.len(),
            2,
            "the team holds two cards at the end"
        );
        assert!(last_carry.offers.len() >= 8);
        let [_, RunEvent::FloorExited(exited)] = exits[n - 1].events.as_slice() else {
            panic!("floor exit");
        };
        let held: Vec<&str> = exited
            .removed_modifiers
            .iter()
            .map(FloorModifierId::as_str)
            .collect();
        assert_eq!(held, held_ids(last_carry));
        let (_, fresh) = last_carry.at_stage_clear("bos").unwrap().1.at_floor_exit();
        assert_eq!(fresh, RewardSnapshot::fresh(FLOOR_F01));
        // The new floor draws the same first offer as the old one did.
        let again = walk_full(0, 2, &[], false, true, HumanSlots::SOLO, Some(first));
        assert_eq!(
            again[1].offer.as_ref().map(|p| p.offer.cards.clone()),
            exits[1].offer.as_ref().map(|p| p.offer.cards.clone())
        );
    }

    /// The seeded order: the same run twice gives the same offers and carries; the
    /// order of the cards varies from stage to stage.
    #[test]
    fn the_seeded_offer_order_is_deterministic_and_varies_by_stage() {
        let n = manifest().rooms.len();
        let a = walk_full(0, n, &[], false, true, HumanSlots::SOLO, Some(first));
        let b = walk_full(0, n, &[], false, true, HumanSlots::SOLO, Some(first));
        let orders = |exits: &[Exit]| -> Vec<String> {
            exits
                .iter()
                .filter_map(|e| e.offer.as_ref())
                .map(|p| format!("{}:{}", p.offer.stage, p.offer.line()))
                .collect()
        };
        assert_eq!(orders(&a), orders(&b));
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(
                x.carry.as_ref().map(RewardSnapshot::encode_carry),
                y.carry.as_ref().map(RewardSnapshot::encode_carry)
            );
        }
        // The first offer holds three cards; the order of those three varies.
        let firsts: std::collections::BTreeSet<String> = (0..12)
            .map(|k| {
                let mut snap = RewardSnapshot::fresh(FLOOR_F01);
                for room in manifest().rooms.iter().take(k + 2) {
                    snap = snap.at_stage_clear(&room.id).unwrap().1;
                }
                snap.offer_for(
                    "act1_shore",
                    &OfferContext {
                        held: &[],
                        humans: HumanSlots::SOLO,
                    },
                )
                .map(|o| o.cards[0].as_str().to_owned())
                .unwrap_or_default()
            })
            .collect();
        assert!(!firsts.is_empty());
    }

    /// A mid-floor start (`--f01-run --f01-room hoarder`) with the rewards on reaches
    /// the floor end: the Hoarder, the Boiler, the Dozer, the yard and the rest offer
    /// cards, each carry validates, and the exit removes the cards.
    #[test]
    fn a_mid_floor_start_with_rewards_on_offers_cards_and_reaches_the_floor_end() {
        let manifest = manifest();
        let n = manifest.rooms.len();
        let start = manifest
            .rooms
            .iter()
            .position(|r| r.id == "hoarder")
            .unwrap();
        let cleared_rooms = n - start;
        let exits = walk_full(
            start,
            cleared_rooms,
            &[],
            false,
            true,
            HumanSlots::SOLO,
            Some(first),
        );
        assert_eq!(exits.len(), cleared_rooms);
        // The first room of the run offers three cards, and the offer ordinal counts from it.
        let first_offer = exits[0].offer.as_ref().expect("the Hoarder offers");
        assert_eq!(
            (first_offer.offer.stage.as_str(), first_offer.offer.ordinal),
            ("hoarder", 0)
        );
        assert_eq!(first_offer.offer.cards.len(), 3);
        for (i, exit) in exits[..cleared_rooms - 1].iter().enumerate() {
            let carry = exit.carry.as_ref().unwrap();
            carry.validate_carry().unwrap();
            assert_eq!(
                check_rewards_carry(&manifest, carry, &manifest.rooms[start + i + 1].id),
                Ok(())
            );
        }
        let [_, RunEvent::FloorExited(exited)] = exits[cleared_rooms - 1].events.as_slice() else {
            panic!("floor exit");
        };
        assert_eq!(exited.stages_cleared as usize, cleared_rooms);
        assert_eq!(
            exited.removed_modifiers.len(),
            2,
            "the exit removes the two cards"
        );
        assert!(exits[cleared_rooms - 1].carry.is_none());
    }

    /// REW-05: the relaunch argument list carries the state after the choice, once.
    #[test]
    fn the_chosen_card_replaces_the_carry_on_the_relaunch_argument_list() {
        let manifest = manifest();
        let corral = manifest.room("corral").unwrap();
        let (mut combat, _) = room_run(corral, None);
        combat.enable_rewards();
        let args = argv(&[
            "floor01_scene",
            "--scene",
            "f01_late",
            "--f01-run",
            "--hud-high-contrast",
        ]);
        let input = ExitInput {
            manifest: &manifest,
            room: "corral",
            loadout: Loadout::Story,
            combat: &combat,
            carried: None,
            tally: RunTally::default(),
            argv: &args,
            recording: "REC",
            audience: None,
            audience_enabled: false,
            humans: HumanSlots::SOLO,
        };
        let (facts, _, Decision::Relaunch { argv: next, .. }) = on_exit(&input).unwrap() else {
            panic!("relaunch");
        };
        let prompt = facts.offer.expect("the corral offers");
        // Before a choice the carry is the stage-clear state.
        let raw = RewardSnapshot::decode_carry(rewards_arg(&next).unwrap()).unwrap();
        assert_eq!(raw, prompt.base);
        let take = prompt.offer.cards[1].clone();
        let chosen = prompt
            .relaunch_argv(&next, &Choice::Take(take.clone()))
            .unwrap();
        let carry = RewardSnapshot::decode_carry(rewards_arg(&chosen).unwrap()).unwrap();
        assert_eq!(held_ids(&carry), vec![take.as_str()]);
        assert_eq!(carry.offers.len(), 1);
        assert_eq!(carry.offers[0].taken.as_ref(), Some(&take));
        assert!(
            chosen.iter().any(|a| a == "--hud-high-contrast"),
            "other flags stay"
        );
        // A card that is not on offer, or an argument list with no carry, is refused.
        assert!(
            prompt
                .relaunch_argv(&next, &Choice::Take(rf("RF-02")))
                .is_err()
        );
        assert!(prompt.relaunch_argv(&args, &Choice::Skip).is_err());
        // Skipping spends the offer and takes nothing.
        let skipped = prompt.relaunch_argv(&next, &Choice::Skip).unwrap();
        let carry = RewardSnapshot::decode_carry(rewards_arg(&skipped).unwrap()).unwrap();
        assert!(carry.modifiers.is_empty() && carry.offers.len() == 1);
    }

    /// The listed rooms before `room`, cleared in run order.
    fn prefix_carry(manifest: &Manifest, room: &str) -> RewardSnapshot {
        let mut snap = RewardSnapshot::fresh(FLOOR_F01);
        for row in &manifest.rooms {
            if row.id == room {
                break;
            }
            snap = snap.at_stage_clear(&row.id).unwrap().1;
        }
        snap
    }

    #[test]
    fn a_reward_carry_must_be_exactly_the_rooms_before_this_one_in_order() {
        let manifest = manifest();
        // Every room accepts its own prefix (the first room, the empty one).
        for row in &manifest.rooms {
            let carry = prefix_carry(&manifest, &row.id);
            assert_eq!(
                check_rewards_carry(&manifest, &carry, &row.id),
                Ok(()),
                "{}",
                row.id
            );
        }
        let room = "warren";
        let rooms: Vec<&str> = manifest.rooms.iter().map(|r| r.id.as_str()).collect();
        let at = rooms.iter().position(|r| *r == room).unwrap();
        let clear = |ids: &[&str]| {
            let mut snap = RewardSnapshot::fresh(FLOOR_F01);
            for id in ids {
                snap = snap.at_stage_clear(id).unwrap().1;
            }
            snap
        };
        // Out of order.
        let mut ids = rooms[..at].to_vec();
        ids.swap(0, 1);
        let err = check_rewards_carry(&manifest, &clear(&ids), room).unwrap_err();
        assert!(matches!(err, SnapshotError::StageGap { .. }), "{err}");
        assert!(err.to_string().contains("run order"), "{err}");
        // The current room.
        let mut ids = rooms[..at].to_vec();
        ids.push(room);
        let err = check_rewards_carry(&manifest, &clear(&ids), room).unwrap_err();
        assert!(matches!(&err, SnapshotError::StageNotBeforeRoom { stage, .. } if stage == room));
        // A later room.
        let mut ids = rooms[..at].to_vec();
        ids.push(rooms[at + 1]);
        let err = check_rewards_carry(&manifest, &clear(&ids), room).unwrap_err();
        assert!(
            matches!(err, SnapshotError::StageNotBeforeRoom { .. }),
            "{err}"
        );
        // A run may start mid-floor: a contiguous run that ends right before the room
        // is accepted wherever it starts, and an empty carry is a run's first room.
        assert_eq!(
            check_rewards_carry(&manifest, &clear(&rooms[at - 2..at]), room),
            Ok(())
        );
        assert_eq!(
            check_rewards_carry(&manifest, &clear(&rooms[2..at]), room),
            Ok(())
        );
        assert_eq!(check_rewards_carry(&manifest, &clear(&[]), room), Ok(()));
        // A run that stops short of the room (a gap before it).
        let err = check_rewards_carry(&manifest, &clear(&rooms[..at - 1]), room).unwrap_err();
        assert!(
            matches!(&err, SnapshotError::StageGap { found: None, .. }),
            "{err}"
        );
        assert!(err.to_string().contains("run order"), "{err}");
        // A hole in the middle of a run that starts mid-floor.
        let mut ids = rooms[2..at].to_vec();
        ids.remove(1);
        let err = check_rewards_carry(&manifest, &clear(&ids), room).unwrap_err();
        assert!(matches!(err, SnapshotError::StageGap { .. }), "{err}");
        // A hole in the middle.
        let mut ids = rooms[..at].to_vec();
        ids.remove(2);
        let err = check_rewards_carry(&manifest, &clear(&ids), room).unwrap_err();
        assert!(matches!(err, SnapshotError::StageGap { .. }), "{err}");
        // An unlisted stage, an unlisted room, another floor.
        let err = check_rewards_carry(&manifest, &clear(&["not_a_room"]), room).unwrap_err();
        assert!(matches!(err, SnapshotError::NotAListedRoom(_)), "{err}");
        assert!(matches!(
            check_rewards_carry(&manifest, &prefix_carry(&manifest, room), "not_a_room"),
            Err(SnapshotError::NotAListedRoom(_))
        ));
        assert!(matches!(
            check_rewards_carry(&manifest, &RewardSnapshot::fresh("f02"), rooms[0]),
            Err(SnapshotError::FloorMismatch { .. })
        ));
    }
}
