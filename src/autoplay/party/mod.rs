//! AUTOPLAY-02a solo-party env (stages 02a-A and 02a-B).
//!
//! `party_solo` runs the game's real party path ([`crate::party_scene::PartyFixtureSim`])
//! with the policy on **one** seat (Carl or Donut) and the game's own
//! uncontrolled-hero AI on the other (AP-Q22). Nothing here owns a gameplay
//! rule: the env turns an [`super::ActionV1`] into slot 0 of the party input,
//! steps the same tick order as the interactive scene and decides the episode
//! status (AP-Q29).
//!
//! - [`scenario`]: the `ap2a_*` roster, the companion registry, the pinned
//!   initial hashes and the `PartyTuning` encoding hash (AP-Q24, AP-Q25).
//! - [`observation`]: ObservationV2 and its builder, which takes
//!   `(&SceneSim, &CombatState, &PartyState)` plus the hero so the live
//!   recorder (PLAYTRACE PT-C, PT-Q14) shares the one function (AP-Q27, AP-Q28).
//! - [`env`]: [`PartyAutoplayEnv`] with seat entry, swap stripping and the
//!   party terminal rules (AP-Q23, AP-Q29).
//!
//! - [`report_01e`]: the COMPANION-AI-01 01E report, the `never` against
//!   `factual` comparison and the D-KILL recommendation (EXT-1B part 1).
//! - [`synergy`]: the REW-09B AI-synergy rows (EXT-1B part 2): the rewards on the party env, the
//!   farm bots and the `ai_synergy` section of the rewards report.
//! - [`reward`]: the party reward profiles (AP-Q32, 02a-C).
//! - [`metrics`]: the party episode metrics, assists, kill attribution and the
//!   `CompanionEvent` counts (AP-Q30, AP-Q31, 02a-C and 02a-D).
//!
//! 02a-C and 02a-D (EXT-1A) add the metrics, the `combat-party-v1` reward, the
//! `autoplay-episode/2` replay, the eval CLI and the six companion ids
//! (`follow_and_jump_bot`, `cf02_assist`, `companion_v0_never`,
//! `companion_v0_factual`, `cf02_free`, `cf02_free_never`), all under either
//! `cf02_rules` value.

pub mod env;
pub mod metrics;
pub mod observation;
pub mod report_01e;
pub mod reward;
pub mod scenario;
pub mod synergy;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_ext;
#[cfg(test)]
mod tests_obs;
#[cfg(test)]
mod tests_report;
#[cfg(test)]
mod tests_synergy;

pub use env::{PartyAutoplayEnv, PartyStepOutcome};
pub use observation::{
    ALLY_LEN, OBS_V2, OBSERVATION_VERSION_V2, ObservationV2, SELF_V2_LEN, observe_v2,
};
pub use scenario::{PartyRosterEntry, party_tuning_hash};

use crate::party::HeroId;

/// Which env a config selects (AP-Q22).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AutoplayMode {
    /// The v1 Carl-only `FixtureSim` env (the default).
    #[default]
    Solo,
    /// The policy drives `seat`; the game's own AI drives the other hero.
    PartySolo {
        seat: HeroId,
        companion_profile: String,
    },
}

impl AutoplayMode {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Solo => "solo",
            Self::PartySolo { .. } => "party_solo",
        }
    }

    pub fn is_party(&self) -> bool {
        matches!(self, Self::PartySolo { .. })
    }

    /// The observation schema the mode uses: 1 for `solo`, 2 for `party_solo`.
    pub fn obs_version(&self) -> u32 {
        match self {
            Self::Solo => 1,
            Self::PartySolo { .. } => 2,
        }
    }

    pub fn seat(&self) -> Option<HeroId> {
        match self {
            Self::Solo => None,
            Self::PartySolo { seat, .. } => Some(*seat),
        }
    }
}

/// The seat's serialized name (`carl` or `donut`); its numeric value is
/// [`HeroId::index`], equal to the AP-Q14 instigator id.
pub fn seat_name(seat: HeroId) -> &'static str {
    match seat {
        HeroId::Carl => "carl",
        HeroId::Donut => "donut",
    }
}

pub fn parse_seat(name: &str) -> Option<HeroId> {
    HeroId::ALL.into_iter().find(|h| seat_name(*h) == name)
}
