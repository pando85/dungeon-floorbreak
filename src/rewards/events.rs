//! REW-01: the plain-data input of the spectacle evaluator, the derived event
//! id, the hero attribution and the output records.
//!
//! Nothing here reads a controller slot, a gore preset, a CINE moment or a
//! viewer number. The only identities are [`HeroId`] (Carl, Donut) and the
//! target ids a [`CombatEvent`] already carries.

use crate::combat::{CombatEvent, DefeatCause, MoveId};
use crate::party::HeroId;
use crate::rewards::StyleCategory;

/// The id of one scored event: (attempt, attempt-local tick, per-tick
/// ordinal). `CombatEvent` has no id of its own; its ticks restart at 1 after
/// each `Restart`, and several events can share a tick, so the three together
/// are unique and replay-stable. The ordinal counts the events the evaluator
/// maps (see [`RewardInput::from_combat`]) in stream order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventId {
    pub attempt: u32,
    pub tick: u64,
    pub ordinal: u16,
}

/// The provisional M1 encounter scope (spec section 9): the attempt (reset by
/// `Restart`) and, inside it, the segment between `Respawn` and `BossEngaged`
/// boundaries. STAGE-BOUNDARY-01 later replaces it with a real encounter id
/// through a versioned migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScopeId {
    pub attempt: u32,
    pub segment: u32,
}

/// Who drove a hero when a fact happened. Credit stays factual either way, but
/// an AI-only chain never satisfies the momentum threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceAuthority {
    Human,
    Companion,
}

/// The authority of each hero this tick, indexed by [`HeroId`]. The caller
/// reads it from the party (`HeroControl`); the evaluator never sees a pad slot,
/// so a swap or a 2P pad permutation cannot move credit to another hero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeroSources([SourceAuthority; 2]);

impl HeroSources {
    pub const BOTH_HUMAN: Self = Self([SourceAuthority::Human; 2]);

    pub const fn new(carl: SourceAuthority, donut: SourceAuthority) -> Self {
        Self([carl, donut])
    }

    pub const fn get(self, hero: HeroId) -> SourceAuthority {
        self.0[hero.index()]
    }
}

/// The one credit mapping from a hero **index** (Carl 0, Donut 1) to a
/// [`HeroId`]. Anything else is unknown and earns nothing (fail closed).
pub const fn hero_from_index(index: u32) -> Option<HeroId> {
    crate::audience::hero_from_index(index)
}

/// The hero an `EnemyDefeated` credits. A melee defeat credits its
/// `instigator`; a hazard, block or blast defeat credits the hero its cause
/// names. `None` (an enemy's prop, a QA charge, no instigator) is unknown.
pub const fn credited_hero(cause: DefeatCause, instigator: Option<u32>) -> Option<HeroId> {
    crate::audience::credited_hero(cause, instigator)
}

/// The hero that owns a move. `CombatEvent::Hit` names no attacker, so the
/// move names it ([`MoveId::hero`]).
pub const fn hero_of_move(move_id: MoveId) -> Option<HeroId> {
    hero_from_index(move_id.hero())
}

/// The high bit of a `BodyContact` launch stamp that marks an enemy's ram bowl
/// (`0x8000_0000 | ram_seq`, disjoint from every move instance). The instigator
/// of such a contact is the hero the enemy pointed at, not a hero's action.
pub const RAM_STAMP_BIT: u32 = 0x8000_0000;

/// One plain-data input of the evaluator, mapped from a [`CombatEvent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewardInput {
    /// A move landed on `target` for `damage`.
    Hit {
        tick: u64,
        move_id: MoveId,
        target: u32,
        damage: u8,
    },
    /// The one authoritative defeat of `target`. The force tier is not an input
    /// (a heavier finish never scores more); the cause and the credit are.
    Defeat {
        tick: u64,
        target: u32,
        cause: DefeatCause,
        instigator: Option<u32>,
    },
    /// A kicked flier hit a solid (CF02-B). Harmless when `goblin` was already
    /// dead (a body only crumples).
    WallSlam {
        tick: u64,
        launch: u32,
        goblin: u32,
        instigator: Option<u32>,
    },
    /// A launched body knocked the living `target` down (CF02-B).
    BodyContact {
        tick: u64,
        launch: u32,
        source: u32,
        target: u32,
        instigator: Option<u32>,
    },
    /// `Restart`: a new attempt, everything starts again.
    Restart { tick: u64 },
    /// `Respawn { checkpoint }`: a new checkpoint segment.
    Respawn { tick: u64 },
    /// `BossEngaged`: the boss gate closed, a new segment.
    BossEngaged { tick: u64 },
    /// A room relaunch (REW-02): attempt-local ticks and target ids start again
    /// because the room is a new process (or a new constructor). Not a combat
    /// event: only the wiring emits it, so the evaluator never carries a stale
    /// `chain_last`, cooldown or defeated set into the new room.
    RoomRelaunch { tick: u64 },
}

impl RewardInput {
    /// Map a combat event. Every other event (tells, `HeroHurt`, the legacy
    /// `GoblinContact` that is "no damage", `EnvironmentKill` that only explains
    /// a defeat already counted, `RamBonk`, the authored `LedgerFact` and
    /// `CapabilityGranted`, boss and prop events) scores nothing: a tell is
    /// authored anticipation, a hurt hero would be a farming incentive and a
    /// cosmetic or story event is not a skill.
    pub fn from_combat(event: &CombatEvent) -> Option<Self> {
        match *event {
            CombatEvent::Hit {
                tick,
                move_id,
                target,
                damage,
                ..
            } => Some(Self::Hit {
                tick,
                move_id,
                target,
                damage,
            }),
            CombatEvent::EnemyDefeated {
                tick,
                target,
                cause,
                instigator,
                ..
            } => Some(Self::Defeat {
                tick,
                target,
                cause,
                instigator,
            }),
            CombatEvent::WallSlam {
                tick,
                launch,
                goblin,
                instigator,
            } => Some(Self::WallSlam {
                tick,
                launch,
                goblin,
                instigator,
            }),
            CombatEvent::BodyContact {
                tick,
                launch,
                source,
                target,
                instigator,
            } => Some(Self::BodyContact {
                tick,
                launch,
                source,
                target,
                instigator,
            }),
            CombatEvent::Restart { tick, .. } => Some(Self::Restart { tick }),
            CombatEvent::Respawn { tick, .. } => Some(Self::Respawn { tick }),
            CombatEvent::BossEngaged { tick } => Some(Self::BossEngaged { tick }),
            _ => None,
        }
    }

    pub const fn tick(&self) -> u64 {
        match *self {
            Self::Hit { tick, .. }
            | Self::Defeat { tick, .. }
            | Self::WallSlam { tick, .. }
            | Self::BodyContact { tick, .. }
            | Self::Restart { tick }
            | Self::Respawn { tick }
            | Self::BossEngaged { tick }
            | Self::RoomRelaunch { tick } => tick,
        }
    }
}

/// Why a scope started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeCause {
    Restart,
    Respawn,
    BossEngaged,
    /// The room was relaunched (REW-02): the same reset as `Restart`.
    RoomRelaunch,
}

/// Why an input scored nothing. Diagnostics, never a penalty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    /// No credited hero (`None` or an index that is not a hero): fails closed.
    UnknownInstigator,
    /// The target's defeat was already credited this attempt.
    DuplicateTarget,
    /// The same fact (its dedupe key) already scored in this scope.
    DuplicateFact,
    /// The event id already produced a fact (a replayed event).
    DuplicateEvent,
    /// The event belongs to an attempt that is over.
    StaleAttempt,
    /// A contact that hurt nothing: a dead body crumpling, a hit that did no
    /// damage, a contact of a body with itself.
    HarmlessContact,
    /// An enemy's own ram bowl, not a hero's action.
    EnemyDriven,
    /// The target already yielded its per-target cap this scope.
    TargetCap,
    /// The scope's fact budget or the attempt's receipt store is full.
    Budget,
}

/// Why a hero that met the threshold got no eligibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuppressReason {
    /// The last eligibility of this hero is less than the cooldown ago.
    Cooldown,
}

/// One scored fact. All points are integers (no float in the domain).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpectacleFact {
    pub id: EventId,
    pub scope: ScopeId,
    pub category: StyleCategory,
    /// The target the fact is about (the dedupe and cap key).
    pub target: u32,
    /// The hero whose action it was.
    pub actor: HeroId,
    /// The hero whose earlier hit set it up, for a duo fact.
    pub helper: Option<HeroId>,
    /// Who drove the helper when its setup hit landed (not who drives it now, a swap may fall
    /// between the setup hit and the finish); `None` without a helper.
    pub helper_source: Option<SourceAuthority>,
    /// Who drove the actor.
    pub source: SourceAuthority,
    /// The candidate points before damping.
    pub base_points: u16,
    /// The points the actor got, after damping, the fresh bonus and the cap.
    pub awarded_points: u16,
    /// The helper's share of it (0 without a helper).
    pub helper_points: u16,
}

/// A hero reached the momentum threshold (once per hero per scope). It is only
/// an eligibility: REW-02 decides what a grant does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MomentumEligibility {
    pub id: EventId,
    pub scope: ScopeId,
    pub hero: HeroId,
    /// The weighted total that met the threshold.
    pub points: u32,
    /// The distinct meaningful categories the hero scored this scope.
    pub categories: u8,
}

/// What an input produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewardRecord {
    Fact(SpectacleFact),
    Eligible(MomentumEligibility),
    Suppressed {
        id: EventId,
        hero: HeroId,
        reason: SuppressReason,
    },
    Rejected {
        id: EventId,
        reason: RejectReason,
    },
    ScopeStarted {
        id: EventId,
        scope: ScopeId,
        cause: ScopeCause,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boss::BossMove;
    use crate::combat::ForceTier;

    #[test]
    fn a_hero_index_maps_to_a_hero_and_nothing_else_does() {
        assert_eq!(hero_from_index(0), Some(HeroId::Carl));
        assert_eq!(hero_from_index(1), Some(HeroId::Donut));
        assert_eq!(hero_from_index(2), None);
        assert_eq!(hero_of_move(MoveId::Jab), Some(HeroId::Carl));
        assert_eq!(hero_of_move(MoveId::PushKick), Some(HeroId::Carl));
        assert_eq!(hero_of_move(MoveId::Pounce), Some(HeroId::Donut));
        assert_eq!(hero_of_move(MoveId::MagicMissile), Some(HeroId::Donut));
    }

    #[test]
    fn a_defeat_credits_the_hero_its_cause_names() {
        assert_eq!(
            credited_hero(DefeatCause::Melee, Some(1)),
            Some(HeroId::Donut)
        );
        assert_eq!(credited_hero(DefeatCause::Melee, None), None);
        assert_eq!(credited_hero(DefeatCause::Melee, Some(9)), None);
        assert_eq!(
            credited_hero(DefeatCause::ShoreBlock { player: 0 }, None),
            Some(HeroId::Carl)
        );
        let blast = DefeatCause::Explosion {
            charge: 0,
            player: None,
            point_blank: false,
        };
        assert_eq!(credited_hero(blast, Some(0)), None);
    }

    #[test]
    fn only_the_scoring_and_boundary_events_are_mapped() {
        let hit = CombatEvent::Hit {
            tick: 5,
            move_id: MoveId::Jab,
            instance: 1,
            target: 3,
            damage: 1,
            health_left: 2,
            hit_stop: 0,
        };
        assert_eq!(
            RewardInput::from_combat(&hit),
            Some(RewardInput::Hit {
                tick: 5,
                move_id: MoveId::Jab,
                target: 3,
                damage: 1
            })
        );
        let silent = [
            CombatEvent::GoblinTell { tick: 1, goblin: 0 },
            CombatEvent::GoblinSwing { tick: 1, goblin: 0 },
            CombatEvent::GoblinContact {
                tick: 1,
                launch: 1,
                source: 0,
                target: 1,
            },
            CombatEvent::HeroHurt {
                tick: 1,
                source: 0,
                health_left: 2,
                hero: HeroId::Carl,
            },
            CombatEvent::BossTell {
                tick: 1,
                mv: BossMove::Pound,
                target: HeroId::Carl,
            },
            CombatEvent::LedgerFact {
                tick: 1,
                fact: "anticipation",
            },
            CombatEvent::CapabilityGranted {
                tick: 1,
                hero: 0,
                capability: "x",
            },
            CombatEvent::RamBonk {
                tick: 1,
                goblin: 0,
                instigator: Some(0),
            },
            CombatEvent::HeroDefeated {
                tick: 1,
                hero: HeroId::Carl,
            },
        ];
        for event in silent {
            assert_eq!(RewardInput::from_combat(&event), None, "{event:?}");
        }
        assert_eq!(
            RewardInput::from_combat(&CombatEvent::Restart { tick: 9, deaths: 1 }),
            Some(RewardInput::Restart { tick: 9 })
        );
        assert_eq!(
            RewardInput::from_combat(&CombatEvent::Respawn {
                tick: 9,
                checkpoint: 2
            })
            .map(|i| i.tick()),
            Some(9)
        );
    }

    #[test]
    fn the_force_tier_is_not_an_input() {
        let make = |force| CombatEvent::EnemyDefeated {
            tick: 4,
            target: 2,
            cause: DefeatCause::Melee,
            force,
            instigator: Some(0),
        };
        let a = RewardInput::from_combat(&make(ForceTier::Routine));
        assert_eq!(a, RewardInput::from_combat(&make(ForceTier::Heavy)));
        assert_eq!(a, RewardInput::from_combat(&make(ForceTier::Catastrophic)));
    }

    #[test]
    fn hero_sources_are_keyed_by_hero_not_by_slot() {
        let s = HeroSources::new(SourceAuthority::Companion, SourceAuthority::Human);
        assert_eq!(s.get(HeroId::Carl), SourceAuthority::Companion);
        assert_eq!(s.get(HeroId::Donut), SourceAuthority::Human);
        assert_eq!(
            HeroSources::BOTH_HUMAN.get(HeroId::Donut),
            SourceAuthority::Human
        );
    }
}
