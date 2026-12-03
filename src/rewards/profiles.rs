//! REW-09B: the named reward intensity profiles of the tuning pass.
//!
//! A profile is a list of data overrides of `rewards_v0.json` (a dotted path
//! and an absolute value), kept in `assets/data/gameplay/rewards_profiles_v0.json`:
//!
//! - `standard` has no override: it **is** the shipped tuning;
//! - `bold` is the strongest reward the tuning validators allow, so a tuning
//!   pass that is safe at `bold` has headroom at `standard`.
//!
//! The game never reads a profile: the shipped file stays the only tuning of a
//! play session and of every fixture, golden and recording. The headless tuning
//! harness (`autoplay rewards-tuning`) and the `--rewards-profile` QA flag of
//! `floor01_scene --headless-floor01-smoke` install one **per thread** around a
//! run ([`with_profile`], [`install_on_thread`]); [`RewardsTuning::active`]
//! then returns it. A profile never changes an outcome of a run that has not
//! installed it.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Deserialize;
use serde_json::Value;

use super::{RewardsTuning, TUNING_JSON};

/// The embedded profile file.
pub const PROFILES_JSON: &str = include_str!("../../assets/data/gameplay/rewards_profiles_v0.json");

/// The schema version [`Profiles`] accepts.
pub const PROFILES_SCHEMA_VERSION: u32 = 1;

/// The profile that is the shipped tuning.
pub const STANDARD: &str = "standard";

/// The strongest-allowed profile.
pub const BOLD: &str = "bold";

/// One override of the tuning: a dotted path to a number and its new value.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Override {
    /// A dotted path into `rewards_v0.json` (`momentum.carl_kick.charges`).
    pub path: String,
    /// The new value; the same JSON kind as the shipped one.
    pub value: Value,
    /// Why this knob is part of the profile (a note for the report).
    pub why: String,
}

/// A named intensity.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub summary: String,
    pub overrides: Vec<Override>,
}

/// `assets/data/gameplay/rewards_profiles_v0.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profiles {
    pub schema_version: u32,
    pub provenance: String,
    pub profiles: Vec<Profile>,
}

/// Why a profile file or a profile was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileError(pub String);

impl core::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "rewards profiles: {}", self.0)
    }
}

impl std::error::Error for ProfileError {}

fn err<T>(message: impl Into<String>) -> Result<T, ProfileError> {
    Err(ProfileError(message.into()))
}

impl Profiles {
    /// Parse and validate a profile file against the shipped tuning.
    pub fn from_json(text: &str) -> Result<Self, ProfileError> {
        let profiles: Self = serde_json::from_str(text).map_err(|e| ProfileError(e.to_string()))?;
        profiles.validate()?;
        Ok(profiles)
    }

    /// The embedded file, validated.
    pub fn shipped() -> Result<Self, ProfileError> {
        Self::from_json(PROFILES_JSON)
    }

    pub fn get(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn ids(&self) -> Vec<&str> {
        self.profiles.iter().map(|p| p.id.as_str()).collect()
    }

    /// The checks of the file: the schema version, a provenance, exactly the
    /// profiles `standard` (no override) and `bold` in that order, unique ids,
    /// and, for every profile, an applying override list that yields a valid
    /// tuning.
    pub fn validate(&self) -> Result<(), ProfileError> {
        if self.schema_version != PROFILES_SCHEMA_VERSION {
            return err(format!("schema_version must be {PROFILES_SCHEMA_VERSION}"));
        }
        if self.provenance.trim().is_empty() {
            return err("provenance must say where the profiles come from");
        }
        let ids = self.ids();
        if ids != [STANDARD, BOLD] {
            return err(format!(
                "the profiles must be exactly [standard, bold] in that order, got {ids:?}"
            ));
        }
        for profile in &self.profiles {
            if profile.summary.trim().is_empty() {
                return err(format!("profile {}: a summary", profile.id));
            }
            let tuning = profile.tuning()?;
            if profile.id == STANDARD {
                if !profile.overrides.is_empty() {
                    return err("standard is the shipped tuning: no override");
                }
                if tuning != RewardsTuning::pinned().map_err(|e| ProfileError(e.to_string()))? {
                    return err("standard must equal the shipped tuning");
                }
            } else if profile.overrides.is_empty() {
                return err(format!("profile {} overrides nothing", profile.id));
            }
        }
        Ok(())
    }
}

impl Profile {
    /// The tuning this profile yields: the shipped file with every override
    /// applied, then validated like the shipped file. An override must name an
    /// existing number, keep its JSON kind (an integer stays an integer), change
    /// the value, and appear once.
    pub fn tuning(&self) -> Result<RewardsTuning, ProfileError> {
        let mut doc: Value =
            serde_json::from_str(TUNING_JSON).map_err(|e| ProfileError(e.to_string()))?;
        let mut seen: Vec<&str> = Vec::new();
        for item in &self.overrides {
            if item.why.trim().is_empty() {
                return err(format!("{}: {}: say why", self.id, item.path));
            }
            if seen.contains(&item.path.as_str()) {
                return err(format!("{}: {} appears twice", self.id, item.path));
            }
            seen.push(item.path.as_str());
            let slot = doc
                .pointer_mut(&format!("/{}", item.path.replace('.', "/")))
                .ok_or_else(|| {
                    ProfileError(format!("{}: {} is not in the tuning", self.id, item.path))
                })?;
            if !slot.is_number() || !item.value.is_number() {
                return err(format!("{}: {} must be a number", self.id, item.path));
            }
            if slot.is_u64() != item.value.is_u64() {
                return err(format!(
                    "{}: {} must keep its integer or fractional kind",
                    self.id, item.path
                ));
            }
            if *slot == item.value {
                return err(format!(
                    "{}: {} is already {}: not an override",
                    self.id, item.path, item.value
                ));
            }
            *slot = item.value.clone();
        }
        RewardsTuning::from_json(&doc.to_string())
            .map_err(|e| ProfileError(format!("{}: {e}", self.id)))
    }
}

thread_local! {
    static THREAD_PROFILE: Cell<Option<&'static RewardsTuning>> = const { Cell::new(None) };
}

/// The profile this thread installed, if any ([`RewardsTuning::active`] reads it).
pub fn thread_profile() -> Option<&'static RewardsTuning> {
    THREAD_PROFILE.with(Cell::get)
}

/// The tuning of profile `id`, built once per process and kept for the process
/// (a handful of values: the harness has two profiles).
pub fn tuning_of(id: &str) -> Result<&'static RewardsTuning, ProfileError> {
    static CACHE: Mutex<BTreeMap<String, &'static RewardsTuning>> = Mutex::new(BTreeMap::new());
    let mut cache = CACHE.lock().expect("the profile cache is never poisoned");
    if let Some(found) = cache.get(id) {
        return Ok(found);
    }
    let profiles = Profiles::shipped()?;
    let profile = profiles.get(id).ok_or_else(|| {
        ProfileError(format!(
            "unknown profile {id:?} (expected one of {:?})",
            profiles.ids()
        ))
    })?;
    let leaked: &'static RewardsTuning = Box::leak(Box::new(profile.tuning()?));
    cache.insert(id.to_owned(), leaked);
    Ok(leaked)
}

/// Install profile `id` for the rest of this thread (the `--rewards-profile`
/// QA flag of a headless run). A game session never calls it.
pub fn install_on_thread(id: &str) -> Result<(), ProfileError> {
    let tuning = tuning_of(id)?;
    THREAD_PROFILE.with(|slot| slot.set(Some(tuning)));
    Ok(())
}

/// An ad-hoc tuning for the harness's sweeps: the shipped file with `overrides` (a dotted path and
/// a number, checked like a profile's), built once per distinct list for the process.
pub fn tuning_with(overrides: &[(&str, Value)]) -> Result<&'static RewardsTuning, ProfileError> {
    static CACHE: Mutex<BTreeMap<String, &'static RewardsTuning>> = Mutex::new(BTreeMap::new());
    let key = overrides
        .iter()
        .map(|(path, value)| format!("{path}={value}"))
        .collect::<Vec<_>>()
        .join(";");
    let mut cache = CACHE.lock().expect("the sweep cache is never poisoned");
    if let Some(found) = cache.get(&key) {
        return Ok(found);
    }
    let profile = Profile {
        id: "sweep".to_owned(),
        summary: key.clone(),
        overrides: overrides
            .iter()
            .map(|(path, value)| Override {
                path: (*path).to_owned(),
                value: value.clone(),
                why: "a sweep point of the tuning pass".to_owned(),
            })
            .collect(),
    };
    let leaked: &'static RewardsTuning = Box::leak(Box::new(profile.tuning()?));
    cache.insert(key, leaked);
    Ok(leaked)
}

/// Run `body` with `tuning` installed on this thread, restoring the previous state afterwards
/// (also when `body` panics).
pub fn with_tuning<R>(tuning: &'static RewardsTuning, body: impl FnOnce() -> R) -> R {
    struct Restore(Option<&'static RewardsTuning>);
    impl Drop for Restore {
        fn drop(&mut self) {
            THREAD_PROFILE.with(|slot| slot.set(self.0));
        }
    }
    let _restore = Restore(THREAD_PROFILE.with(|slot| slot.replace(Some(tuning))));
    body()
}

/// Run `body` with profile `id` installed on this thread, restoring the previous
/// state afterwards (also when `body` panics).
pub fn with_profile<R>(id: &str, body: impl FnOnce() -> R) -> Result<R, ProfileError> {
    Ok(with_tuning(tuning_of(id)?, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> Profiles {
        Profiles::shipped().expect("the profile file is valid")
    }

    #[test]
    fn the_shipped_file_is_valid_with_standard_equal_to_the_shipped_tuning() {
        let profiles = shipped();
        assert_eq!(profiles.ids(), [STANDARD, BOLD]);
        let standard = profiles.get(STANDARD).unwrap().tuning().unwrap();
        assert_eq!(&standard, RewardsTuning::pinned().as_ref().unwrap());
        assert!(profiles.get("nope").is_none());
    }

    #[test]
    fn bold_is_stronger_than_standard_on_every_reward_knob_it_names() {
        let standard = RewardsTuning::pinned().unwrap();
        let bold = shipped().get(BOLD).unwrap().tuning().unwrap();
        assert!(bold.scoring.threshold_points < standard.scoring.threshold_points);
        assert!(bold.scoring.cooldown_ticks < standard.scoring.cooldown_ticks);
        assert!(
            bold.momentum.grants_per_scope_per_hero > standard.momentum.grants_per_scope_per_hero
        );
        assert!(
            bold.momentum.carl_kick.impulse_bonus_pct
                > standard.momentum.carl_kick.impulse_bonus_pct
        );
        assert!(
            bold.momentum.carl_kick.launch_vx_cap_px_s
                > standard.momentum.carl_kick.launch_vx_cap_px_s
        );
        assert!(
            bold.momentum.donut_pounce.hold_cap_ticks
                > standard.momentum.donut_pounce.hold_cap_ticks
        );
        assert!(
            bold.catalogue.wall_dancer.stagger_ticks > standard.catalogue.wall_dancer.stagger_ticks
        );
        assert!(
            bold.catalogue.last_second_patch.heal_hp > standard.catalogue.last_second_patch.heal_hp
        );
        // Bold stays inside the design's own ceilings (the validator already ran).
        assert!(
            bold.momentum.carl_kick.impulse_bonus_pct
                <= super::super::momentum::MAX_IMPULSE_BONUS_PCT
        );
        assert!(bold.scoring.per_target_cap_points < bold.scoring.threshold_points);
    }

    fn with_edit(edit: impl FnOnce(&mut Value)) -> Result<Profiles, ProfileError> {
        let mut doc: Value = serde_json::from_str(PROFILES_JSON).unwrap();
        edit(&mut doc);
        Profiles::from_json(&doc.to_string())
    }

    #[test]
    fn the_validator_refuses_a_bad_profile_file() {
        // Unknown field, wrong version, wrong ids, an empty provenance.
        assert!(with_edit(|d| d["bogus"] = 1.into()).is_err());
        assert!(with_edit(|d| d["schema_version"] = 2.into()).is_err());
        assert!(with_edit(|d| d["provenance"] = " ".into()).is_err());
        assert!(with_edit(|d| d["profiles"].as_array_mut().unwrap().truncate(1)).is_err());
        assert!(with_edit(|d| d["profiles"][1]["id"] = "loud".into()).is_err());
        assert!(with_edit(|d| d["profiles"][0]["summary"] = "".into()).is_err());
        // Standard must be the shipped tuning: no override.
        assert!(
            with_edit(|d| d["profiles"][0]["overrides"] = serde_json::json!([
                { "path": "scoring.threshold_points", "value": 300, "why": "x" }
            ]))
            .is_err()
        );
        // Bold must override something.
        assert!(with_edit(|d| d["profiles"][1]["overrides"] = serde_json::json!([])).is_err());
    }

    #[test]
    fn the_validator_refuses_a_bad_override() {
        let bad = |item: Value| {
            with_edit(|d| d["profiles"][1]["overrides"] = serde_json::json!([item])).is_err()
        };
        // A path that is not in the tuning, a non-number, a kind change, a no-op, no reason.
        assert!(bad(
            serde_json::json!({"path": "scoring.nope", "value": 1, "why": "x"})
        ));
        assert!(bad(
            serde_json::json!({"path": "provenance", "value": 1, "why": "x"})
        ));
        assert!(bad(
            serde_json::json!({"path": "scoring.threshold_points", "value": 250.5, "why": "x"})
        ));
        assert!(bad(
            serde_json::json!({"path": "scoring.threshold_points", "value": 350, "why": "x"})
        ));
        assert!(bad(
            serde_json::json!({"path": "scoring.threshold_points", "value": 300, "why": " "})
        ));
        // A value the tuning validator refuses (25 percent is the ceiling; a threshold of 0).
        assert!(bad(
            serde_json::json!({"path": "momentum.carl_kick.impulse_bonus_pct", "value": 26, "why": "x"})
        ));
        assert!(bad(
            serde_json::json!({"path": "scoring.threshold_points", "value": 0, "why": "x"})
        ));
        // A duplicate path.
        assert!(
            with_edit(|d| d["profiles"][1]["overrides"] = serde_json::json!([
                { "path": "scoring.threshold_points", "value": 300, "why": "x" },
                { "path": "scoring.threshold_points", "value": 280, "why": "x" }
            ]))
            .is_err()
        );
    }

    #[test]
    fn a_profile_is_installed_per_thread_and_restored() {
        let shipped = RewardsTuning::active();
        assert_eq!(shipped.scoring.threshold_points, 350);
        let inside = with_profile(BOLD, || RewardsTuning::active().scoring.threshold_points)
            .expect("bold installs");
        assert_eq!(inside, 250);
        assert!(std::ptr::eq(RewardsTuning::active(), shipped), "restored");
        // Standard installs the shipped numbers, and nesting restores the outer one.
        let nested = with_profile(BOLD, || {
            let standard = with_profile(STANDARD, || {
                RewardsTuning::active().scoring.threshold_points
            })
            .unwrap();
            (standard, RewardsTuning::active().scoring.threshold_points)
        })
        .unwrap();
        assert_eq!(nested, (350, 250));
        assert!(with_profile("loud", || ()).is_err());
        // Another thread never sees this thread's profile.
        with_profile(BOLD, || {
            std::thread::spawn(|| RewardsTuning::active().scoring.threshold_points)
                .join()
                .unwrap()
        })
        .map(|other| assert_eq!(other, 350))
        .unwrap();
    }

    #[test]
    fn an_ad_hoc_sweep_tuning_is_checked_cached_and_scoped() {
        let a = tuning_with(&[("scoring.threshold_points", Value::from(500))]).unwrap();
        let b = tuning_with(&[("scoring.threshold_points", Value::from(500))]).unwrap();
        assert!(std::ptr::eq(a, b), "one tuning per distinct list");
        assert_eq!(a.scoring.threshold_points, 500);
        assert_eq!(
            with_tuning(a, || RewardsTuning::active().scoring.threshold_points),
            500
        );
        assert_eq!(
            RewardsTuning::active().scoring.threshold_points,
            350,
            "restored"
        );
        // The same checks as a profile: a threshold at or below the per-target cap is refused.
        assert!(tuning_with(&[("scoring.threshold_points", Value::from(250))]).is_err());
        assert!(
            tuning_with(&[
                ("scoring.threshold_points", Value::from(250)),
                ("scoring.per_target_cap_points", Value::from(240)),
            ])
            .is_ok()
        );
        assert!(tuning_with(&[("scoring.nope", Value::from(1))]).is_err());
    }

    #[test]
    fn a_runtime_built_under_a_profile_scores_with_it() {
        // Two chained facts worth 140 points: a hero-setup is out of reach alone,
        // but the bold threshold (250) vs the shipped one (350) is what differs.
        let bold = with_profile(BOLD, || {
            crate::rewards::runtime::RewardsRuntime::new()
                .evaluator()
                .tuning()
                .scoring
                .threshold_points
        })
        .unwrap();
        let standard = crate::rewards::runtime::RewardsRuntime::new()
            .evaluator()
            .tuning()
            .scoring
            .threshold_points;
        assert_eq!((standard, bold), (350, 250));
    }
}
