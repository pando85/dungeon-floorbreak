//! Versioned environment configuration (AP-Q05, AP-Q11, AP-Q12, AP-Q16).

use super::error::AutoplayError;
use super::party::AutoplayMode;
use super::party::reward::{DEFAULT_PARTY_REWARD_ID, PartyRewardProfile};
use super::reward::DEFAULT_REWARD_ID;
use crate::party::HeroId;

/// ActionV1: `MultiDiscrete([3, 2, 2, 2, 2, 2])` (AP-Q03).
pub const ACTION_VERSION_V1: u32 = 1;
/// 30 s at 60 Hz for every v1 scenario (AP-Q16).
pub const DEFAULT_MAX_TICKS: u64 = 1800;
/// Largest allowed `action_repeat` (AP-Q16).
pub const MAX_ACTION_REPEAT: u32 = 8;

/// Where the simulation seed comes from (AP-Q11). On this build no gameplay RNG
/// exists, so only [`SimSeed::Fixture`] is accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SimSeed {
    /// The fixture's own constant (the default).
    #[default]
    Fixture,
    /// A fixed value (rejected until CF02 lands).
    Fixed(u64),
    /// Taken from `reset(seed)` (rejected until CF02 lands).
    FromReset,
}

/// The rewards switch of a `party_solo` env (EXT-1B part 2, EXT-Q11): `off` (the default, REW-AD-SCRIPTED:
/// no reward state exists and every output is what it was), `on` (the shipped tuning) or a named
/// intensity profile of REW-D (`standard`, `bold`). The env reads the reward diagnostics for the
/// report only: nothing of the rewards reaches ObservationV2 or the policy reward.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RewardsMode {
    #[default]
    Off,
    On,
    /// A profile id of `rewards_profiles_v0.json`.
    Profile(String),
}

impl RewardsMode {
    /// `off`, `on` or a profile id (checked against the shipped profiles).
    pub fn parse(text: &str) -> Result<Self, AutoplayError> {
        match text {
            "off" => Ok(Self::Off),
            "on" => Ok(Self::On),
            id => {
                crate::rewards::profiles::tuning_of(id)
                    .map_err(|e| AutoplayError::InvalidConfig(format!("rewards {id:?}: {e}")))?;
                Ok(Self::Profile(id.to_owned()))
            }
        }
    }

    /// The name as written on a command line and in a report.
    pub fn name(&self) -> &str {
        match self {
            Self::Off => "off",
            Self::On => "on",
            Self::Profile(id) => id,
        }
    }

    pub fn is_on(&self) -> bool {
        !matches!(self, Self::Off)
    }

    /// The tuning a profile installs while the env runs; `None` for `off` and `on`.
    pub(crate) fn tuning(&self) -> Option<&'static crate::rewards::RewardsTuning> {
        match self {
            Self::Profile(id) => crate::rewards::profiles::tuning_of(id).ok(),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoplayConfig {
    pub scenario_id: String,
    /// COMBAT-FUN-02 ruleset switch (AP-Q12). `solo` requires `false` (the v1
    /// env has no CF02 path); `party_solo` accepts either (EXT-Q05).
    pub cf02_rules: bool,
    pub sim_seed: SimSeed,
    /// Truncation budget in executed ticks (keyed on `combat.elapsed`).
    pub max_ticks: u64,
    /// Ticks per `step` (1..=[`MAX_ACTION_REPEAT`]); buttons stay held across them.
    pub action_repeat: u32,
    pub action_version: u32,
    /// Reward profile id (`sparse-v1` or `combat-v1`).
    pub reward_id: String,
    /// `solo` (the v1 Carl-only env, the default) or `party_solo` (AP-Q22).
    pub mode: AutoplayMode,
    /// Observation schema version, derived from `mode`: 1 for `solo`, 2 for
    /// `party_solo` (AP-Q22). A value that disagrees with the mode is rejected.
    pub obs_version: u32,
    /// `party_solo` only (EXT-1B part 2): the rewards switch, `off` by default.
    pub rewards: RewardsMode,
}

impl AutoplayConfig {
    pub fn new(scenario_id: impl Into<String>) -> Self {
        Self {
            scenario_id: scenario_id.into(),
            cf02_rules: false,
            sim_seed: SimSeed::Fixture,
            max_ticks: DEFAULT_MAX_TICKS,
            action_repeat: 1,
            action_version: ACTION_VERSION_V1,
            reward_id: DEFAULT_REWARD_ID.to_string(),
            mode: AutoplayMode::Solo,
            obs_version: 1,
            rewards: RewardsMode::Off,
        }
    }

    /// A `party_solo` config (AP-Q22): the policy drives `seat`, the game's
    /// own AI drives the other hero. The reward is the party profile
    /// `combat-party-v1` (AP-Q32).
    pub fn party_solo(
        scenario_id: impl Into<String>,
        seat: HeroId,
        companion_profile: impl Into<String>,
    ) -> Self {
        Self {
            reward_id: DEFAULT_PARTY_REWARD_ID.to_string(),
            mode: AutoplayMode::PartySolo {
                seat,
                companion_profile: companion_profile.into(),
            },
            obs_version: 2,
            ..Self::new(scenario_id)
        }
    }

    /// Reject everything this build cannot honour, with a clear error.
    pub fn validate(&self) -> Result<(), AutoplayError> {
        if self.cf02_rules && !self.mode.is_party() {
            return Err(AutoplayError::Cf02Unsupported);
        }
        if self.rewards.is_on() && !self.mode.is_party() {
            return Err(AutoplayError::InvalidConfig(
                "rewards on|<profile> needs mode party_solo (the solo env has no reward path)"
                    .into(),
            ));
        }
        if let RewardsMode::Profile(id) = &self.rewards {
            RewardsMode::parse(id)?;
        }
        if self.sim_seed != SimSeed::Fixture {
            return Err(AutoplayError::SimSeedUnsupported);
        }
        if self.action_version != ACTION_VERSION_V1 {
            return Err(AutoplayError::InvalidConfig(format!(
                "action_version {} is not supported (only {ACTION_VERSION_V1})",
                self.action_version
            )));
        }
        let expected_obs = self.mode.obs_version();
        if self.obs_version != expected_obs {
            return Err(AutoplayError::InvalidConfig(format!(
                "obs_version {} does not match mode {} (expected {expected_obs})",
                self.obs_version,
                self.mode.name()
            )));
        }
        let party_reward = PartyRewardProfile::by_id(&self.reward_id).is_ok();
        if self.mode.is_party() != party_reward {
            return Err(AutoplayError::InvalidConfig(format!(
                "reward_id {} does not fit mode {}: party_solo needs a party reward \
                 profile (sparse-party-v1 or combat-party-v1) and solo needs a v1 profile (AP-Q22)",
                self.reward_id,
                self.mode.name()
            )));
        }
        if self.max_ticks == 0 {
            return Err(AutoplayError::InvalidConfig(
                "max_ticks must be at least 1".into(),
            ));
        }
        if !(1..=MAX_ACTION_REPEAT).contains(&self.action_repeat) {
            return Err(AutoplayError::InvalidConfig(format!(
                "action_repeat {} is outside 1..={MAX_ACTION_REPEAT}",
                self.action_repeat
            )));
        }
        Ok(())
    }
}
