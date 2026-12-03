//! The party reward (AP-Q32): `sparse-party-v1` and `combat-party-v1`.
//!
//! The numbers are data (`assets/data/autoplay/reward_profiles_party_v1.json`,
//! embedded at compile time). Credit is **team credit**: an `EnemyDefeated`
//! pays once per required enemy id whatever its instigator, so the seat is not
//! taught to race the companion for kills (seat-only kill credit lives in the
//! metrics, never here). `HeroHurt` of the seat pays `seat_hurt`, of the
//! companion `companion_hurt` (0 as data: the companion's hurts are mostly its
//! AI's own choices). RewardV1 profiles stay `solo`-only.

use std::collections::BTreeSet;

use serde::Deserialize;

use crate::combat::CombatEvent;
use crate::party::HeroId;

use super::super::env::Outcome;
use super::super::error::AutoplayError;
use super::super::reward::{Attribution, DefeatCredit};

/// `reward_id` of a `party_solo` config when none is chosen (AP-Q32).
pub const DEFAULT_PARTY_REWARD_ID: &str = "combat-party-v1";
/// The terminal-only party profile (AP-Q32).
pub const SPARSE_PARTY_REWARD_ID: &str = "sparse-party-v1";

const PROFILES_JSON: &str =
    include_str!("../../../assets/data/autoplay/reward_profiles_party_v1.json");

/// One named party reward profile: every number as data.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartyRewardProfile {
    pub id: String,
    pub success: f64,
    pub defeat: f64,
    pub abandoned: f64,
    pub timeout: f64,
    /// Per distinct required enemy defeated (once per id, any instigator).
    pub enemy_defeated: f64,
    /// Per `HeroHurt` of the seat hero (the lethal hit counts too).
    pub seat_hurt: f64,
    /// Per `HeroHurt` of the companion hero.
    pub companion_hurt: f64,
    /// Per executed tick.
    pub tick: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileFile {
    version: u32,
    profiles: Vec<PartyRewardProfile>,
}

impl PartyRewardProfile {
    /// All party profiles shipped with this build.
    pub fn all() -> Vec<PartyRewardProfile> {
        let file: ProfileFile = serde_json::from_str(PROFILES_JSON)
            .expect("reward_profiles_party_v1.json is embedded and valid");
        assert_eq!(file.version, 1, "party reward profile file version");
        file.profiles
    }

    pub fn by_id(id: &str) -> Result<PartyRewardProfile, AutoplayError> {
        let profiles = Self::all();
        let known: Vec<String> = profiles.iter().map(|p| p.id.clone()).collect();
        profiles.into_iter().find(|p| p.id == id).ok_or_else(|| {
            AutoplayError::InvalidConfig(format!(
                "unknown party reward_id {id} (known: {})",
                known.join(", ")
            ))
        })
    }

    fn terminal(&self, outcome: Outcome) -> f64 {
        match outcome {
            Outcome::Success => self.success,
            Outcome::Defeat => self.defeat,
            Outcome::Abandoned => self.abandoned,
            Outcome::Timeout => self.timeout,
        }
    }
}

/// The reward of one `step`, itemised (AP-Q32).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PartyRewardBreakdown {
    pub terminal: f64,
    pub enemy_defeated: f64,
    pub seat_hurt: f64,
    pub companion_hurt: f64,
    pub tick: f64,
    pub defeats: Vec<DefeatCredit>,
    pub seat_hurt_events: u32,
    pub companion_hurt_events: u32,
}

impl PartyRewardBreakdown {
    /// Sum of the parts, in a fixed order (deterministic float result).
    pub fn total(&self) -> f64 {
        self.terminal + self.enemy_defeated + self.seat_hurt + self.companion_hurt + self.tick
    }
}

/// Per-episode reward state: which enemies were already credited.
#[derive(Debug, Clone)]
pub struct PartyRewardTracker {
    profile: PartyRewardProfile,
    seat: HeroId,
    required: BTreeSet<u32>,
    credited: BTreeSet<u32>,
    total: f64,
}

impl PartyRewardTracker {
    pub fn new(profile: PartyRewardProfile, seat: HeroId, required: &[u32]) -> Self {
        Self {
            profile,
            seat,
            required: required.iter().copied().collect(),
            credited: BTreeSet::new(),
            total: 0.0,
        }
    }

    pub fn profile(&self) -> &PartyRewardProfile {
        &self.profile
    }

    /// Return reward for the events of one step (the ordered events of every
    /// executed tick), the executed `ticks` and the outcome if it ended here.
    pub fn step(
        &mut self,
        events: &[CombatEvent],
        ticks: u32,
        outcome: Option<Outcome>,
    ) -> PartyRewardBreakdown {
        let mut breakdown = PartyRewardBreakdown::default();
        for event in events {
            match event {
                CombatEvent::EnemyDefeated {
                    target, instigator, ..
                } if self.required.contains(target) && self.credited.insert(*target) => {
                    breakdown.defeats.push(DefeatCredit {
                        target: *target,
                        attribution: Attribution::from_instigator(*instigator),
                    });
                }
                CombatEvent::HeroHurt { hero, .. } if *hero == self.seat => {
                    breakdown.seat_hurt_events += 1;
                }
                CombatEvent::HeroHurt { .. } => breakdown.companion_hurt_events += 1,
                _ => {}
            }
        }
        breakdown.enemy_defeated = self.profile.enemy_defeated * breakdown.defeats.len() as f64;
        breakdown.seat_hurt = self.profile.seat_hurt * f64::from(breakdown.seat_hurt_events);
        breakdown.companion_hurt =
            self.profile.companion_hurt * f64::from(breakdown.companion_hurt_events);
        breakdown.tick = self.profile.tick * f64::from(ticks);
        if let Some(outcome) = outcome {
            breakdown.terminal = self.profile.terminal(outcome);
        }
        self.total += breakdown.total();
        breakdown
    }

    /// Return of the episode so far.
    pub fn total(&self) -> f64 {
        self.total
    }

    /// Enemy ids already credited.
    pub fn credited(&self) -> &BTreeSet<u32> {
        &self.credited
    }
}
