//! REW-01: the Bevy-free rewards domain (spectacle scoring).
//!
//! This module scores the **existing** [`crate::combat::CombatEvent`] stream
//! and nothing else: it reads no presentation (gore, CINE, HUD, audience) and
//! writes nothing back. It is **not wired at runtime** in this PR (no scene, no
//! flag, no hash reads it), so every sim hash, golden and manifest stays
//! byte-identical. Under ADR-0012 reward changes are on by default once they
//! are wired (`--no-rewards` opts out); fixtures and goldens pin `rewards=off`.
//! REW-02 wires them: a `CombatState` carries a [`runtime::RewardsRuntime`] only
//! after `with_rewards`, so every library fixture and golden is unchanged.
//!
//! - [`events`]: the plain-data input mapped from a combat event, the derived
//!   event id (attempt, attempt-local tick, per-tick ordinal), hero attribution
//!   into [`crate::party::HeroId`] and the output records.
//! - [`spectacle`]: the [`spectacle::SpectacleEvaluator`] (chain window, repeat
//!   damping, category uniqueness, dedupe, cooldown, threshold) and the
//!   versioned `REWARD_STYLE_STATE` line.
//! - [`momentum`] (REW-02): the two momentum buffs an eligibility grants
//!   (`RM-CARL-01`, `RM-DONUT-01`) and their pure state.
//! - [`runtime`] (REW-02): the evaluator and the momentum state wired together
//!   for one run, the value `CombatState` owns while rewards are on, and the
//!   versioned `REWARD_STATE` line.
//! - [`stage`] (STAGE-BOUNDARY-01): the authoritative `StageCleared` and
//!   `FloorExited` run-layer facts with their unique clear receipts, and the
//!   versioned lifetime table (encounter, attempt, stage and floor scopes).
//! - [`cards`] (REW-04): the floor modifier catalogue (RF-01..RF-06, of which
//!   three are supported), the 3-card offer in a seeded order, the team cap of
//!   two with explicit replacement and the 2P chooser.
//! - [`menu`] (REW-05): the pure state machine and text of the floor-card menu
//!   on the room-clear panel (focus, confirm, back, replacement).
//! - [`notoriety`] and [`sponsor`] (EXT-3, REW-06 and REW-07): the domain-owned
//!   notoriety (no numeric audience), the eligibility receipts of the two
//!   milestones, and the resolution of a receipt at a rest-room opportunity into
//!   one curated result (a supply, a floor boon or a story capability).
//! - [`lore`] (EXT-3): the replaceable fan-concept layer of the sponsors (names
//!   and CRT lines, all "draft, owner lore review pending"); presentation only.
//! - [`profiles`] (REW-09B): the named reward intensity profiles of the tuning
//!   pass (`standard`, the shipped numbers, and `bold`, the strongest the
//!   validators allow), as data overrides of the tuning; a headless harness
//!   installs one per thread, the game never does.
//! - [`snapshot`] (REW-03): the typed, versioned `RewardSnapshot`, its strict
//!   `--f01-rewards` carry between room processes and the stage-clear and
//!   floor-exit transitions.
//!
//! Every number lives in `assets/data/gameplay/rewards_v0.json`, loaded and
//! validated by [`RewardsTuning`] and pinned by [`TUNING_HASH`] (REW-Q2: a
//! separate block, not part of `party_tuning`). The module path and the ids are
//! IP-neutral (REW-Q1).

pub mod cards;
pub mod events;
pub mod lore;
pub mod menu;
pub mod momentum;
pub mod notoriety;
pub mod profiles;
pub mod runtime;
pub mod snapshot;
pub mod spectacle;
pub mod sponsor;
pub mod stage;

use serde::Deserialize;

use crate::donut_mana::content_hash;

/// The embedded tuning file.
pub const TUNING_JSON: &str = include_str!("../../assets/data/gameplay/rewards_v0.json");

/// The committed FNV-1a 64 content hash of [`TUNING_JSON`]. Editing the file
/// without updating this value fails [`RewardsTuning::pinned`] and the pin
/// test, so a knob edit never changes a recorded reward outcome silently.
pub const TUNING_HASH: u64 = 0xe9ef_2de6_81cb_26a9;

/// The schema version [`RewardsTuning`] accepts.
pub const SCHEMA_VERSION: u32 = 3;

/// The version of the scoring **rules** (the code's reading of the tuning). It
/// is printed in `REWARD_STYLE_STATE`. Changing how a fact is scored, not just
/// a number, bumps it and regenerates the reward digests (never the legacy
/// goldens, which pin `rewards=off`).
pub const REWARD_RULES_VERSION: u32 = 2;

/// The most categories the evaluator keeps a bit for (a `u8` mask).
pub const CATEGORY_COUNT: usize = 7;

/// A skill category of the spectacle scoring. Distinct meaningful categories
/// are what the momentum threshold counts; a plain defeat never is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleCategory {
    /// A routine authoritative defeat: progress feedback only.
    PlainDefeat,
    /// Two distinct offensive moves of one hero chained on one target.
    ChainedImpact,
    /// An enemy-to-enemy impact that knocked a living enemy down.
    BodyContact,
    /// A launched living enemy hit a wall and took its damage.
    WallImpact,
    /// A defeat by a falling block, a drop hazard or an environmental prop that
    /// a hero set off.
    TerrainDefeat,
    /// A defeat by a blast charge a hero owned.
    BlastDefeat,
    /// One hero's hit landed on a target the other hero hit a moment before.
    HeroSetup,
}

impl StyleCategory {
    pub const ALL: [StyleCategory; CATEGORY_COUNT] = [
        Self::PlainDefeat,
        Self::ChainedImpact,
        Self::BodyContact,
        Self::WallImpact,
        Self::TerrainDefeat,
        Self::BlastDefeat,
        Self::HeroSetup,
    ];

    /// The index of the category in [`Self::ALL`] (its bit in a mask).
    pub const fn index(self) -> usize {
        match self {
            Self::PlainDefeat => 0,
            Self::ChainedImpact => 1,
            Self::BodyContact => 2,
            Self::WallImpact => 3,
            Self::TerrainDefeat => 4,
            Self::BlastDefeat => 5,
            Self::HeroSetup => 6,
        }
    }

    /// The data id (the `id` of a row of the JSON).
    pub const fn name(self) -> &'static str {
        match self {
            Self::PlainDefeat => "plain_defeat",
            Self::ChainedImpact => "chained_impact",
            Self::BodyContact => "body_contact",
            Self::WallImpact => "wall_impact",
            Self::TerrainDefeat => "terrain_defeat",
            Self::BlastDefeat => "blast_defeat",
            Self::HeroSetup => "hero_setup",
        }
    }
}

/// One row of the category table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CategoryRule {
    pub id: StyleCategory,
    /// The candidate points of one fact (before damping).
    pub points: u16,
    /// Whether the category counts toward the distinct-category requirement.
    pub meaningful: bool,
    /// Whether repeats within a chain are damped (a plain defeat is not).
    pub damped: bool,
}

/// The `scoring` block of `rewards_v0.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoringTuning {
    /// A chain ends after this many ticks without a meaningful action. A gap of
    /// exactly this many ticks has already ended it, and with it the hero's
    /// points, categories and human tally (REW-AD-CHAIN: eligibility is per
    /// chain).
    pub chain_window_ticks: u16,
    /// The share of the candidate points for the first, second, third and later
    /// repeat of one category inside a chain (integer truncation).
    pub damping_pct: Vec<u8>,
    pub categories: Vec<CategoryRule>,
    /// Extra points the first time a hero scores a meaningful category it has
    /// not scored in this scope, from its second category on. Shipped 0 (see the
    /// provenance row of the docs): REW-09A tunes it if 350 proves too strict.
    pub fresh_category_bonus: u16,
    /// The share of a duo fact's points the helper hero gets (the actor gets
    /// all of them: no 2x team payout).
    pub duo_helper_share_pct: u8,
    /// The most points one target can yield in a scope. Stays below the
    /// threshold, so a single target can never satisfy it alone.
    pub per_target_cap_points: u16,
    /// The most scored facts of one scope (a bounded event budget).
    pub scope_fact_budget: u16,
    /// The most event receipts kept for an attempt (the dedupe store).
    pub receipt_cap: u16,
    pub threshold_points: u16,
    pub threshold_min_categories: u8,
    /// The anti-spam cooldown between two momentum eligibilities of one hero.
    pub cooldown_ticks: u16,
    /// The points a hero must have earned from a human-sourced fact before it
    /// can become eligible (an AI-only chain never satisfies the threshold).
    pub min_human_points: u16,
    /// The weight, in percent, of a companion-sourced fact's points toward the
    /// threshold total.
    pub companion_weight_pct: u8,
}

/// `assets/data/gameplay/rewards_v0.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardsTuning {
    pub schema_version: u32,
    /// The version of the rules this tuning is written for.
    pub rules_version: u32,
    pub provenance: String,
    pub scoring: ScoringTuning,
    /// REW-02 (schema version 2): the two momentum effects.
    pub momentum: momentum::MomentumTuning,
    /// REW-04 (schema version 3): the floor modifier catalogue and the offer.
    pub catalogue: cards::CatalogueTuning,
    /// EXT-3 (REW-06, REW-07; inside schema version 3): the sponsors.
    pub sponsors: sponsor::SponsorsTuning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TuningError {
    /// The JSON did not parse or has an unknown or missing field.
    Parse(String),
    /// A field failed validation; `field` names it.
    Field { field: &'static str, reason: String },
    /// The file's content hash is not the pinned one.
    HashMismatch { expected: u64, actual: u64 },
}

impl core::fmt::Display for TuningError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Parse(msg) => write!(f, "rewards tuning: {msg}"),
            Self::Field { field, reason } => write!(f, "rewards tuning: field `{field}`: {reason}"),
            Self::HashMismatch { expected, actual } => write!(
                f,
                "rewards tuning: content hash {actual:#018x} is not the pinned {expected:#018x}"
            ),
        }
    }
}

impl std::error::Error for TuningError {}

fn bad(field: &'static str, reason: &str) -> Result<(), TuningError> {
    Err(TuningError::Field {
        field,
        reason: reason.to_string(),
    })
}

impl RewardsTuning {
    /// Parse and validate.
    pub fn from_json(text: &str) -> Result<Self, TuningError> {
        let tuning: Self =
            serde_json::from_str(text).map_err(|err| TuningError::Parse(err.to_string()))?;
        tuning.validate()?;
        Ok(tuning)
    }

    /// Parse the embedded file and require the pinned content hash.
    pub fn pinned() -> Result<Self, TuningError> {
        Self::from_json_pinned(TUNING_JSON, TUNING_HASH)
    }

    /// Parse `text` and require its content hash to equal `expected`. A replay
    /// header or a fixture records the hash it ran with and calls this.
    pub fn from_json_pinned(text: &str, expected: u64) -> Result<Self, TuningError> {
        let actual = content_hash(text);
        if actual != expected {
            return Err(TuningError::HashMismatch { expected, actual });
        }
        Self::from_json(text)
    }

    /// The pinned tuning every evaluator reads: one shared static, unless this
    /// thread installed an intensity profile (REW-09B, [`profiles`]), which only
    /// the headless tuning harness does.
    pub fn active() -> &'static Self {
        static ACTIVE: std::sync::OnceLock<RewardsTuning> = std::sync::OnceLock::new();
        if let Some(profile) = profiles::thread_profile() {
            return profile;
        }
        ACTIVE.get_or_init(|| {
            Self::pinned().expect("the embedded rewards tuning is pinned and valid")
        })
    }

    /// The row of `category`. Validation guarantees exactly one per category.
    pub fn rule(&self, category: StyleCategory) -> &CategoryRule {
        self.scoring
            .categories
            .iter()
            .find(|row| row.id == category)
            .expect("validated: every category has exactly one row")
    }

    /// The damping share for the `repeat`-th (0-based) scoring of a category in
    /// one chain: the last entry holds for every later repeat.
    pub fn damping_pct(&self, repeat: u8) -> u8 {
        let table = &self.scoring.damping_pct;
        let i = usize::from(repeat).min(table.len() - 1);
        table[i]
    }

    pub fn validate(&self) -> Result<(), TuningError> {
        if self.schema_version != SCHEMA_VERSION {
            return bad("schema_version", "must be 3");
        }
        if self.rules_version != REWARD_RULES_VERSION {
            return bad("rules_version", "must equal REWARD_RULES_VERSION");
        }
        if self.provenance.trim().is_empty() {
            return bad("provenance", "must say where the numbers come from");
        }
        let s = &self.scoring;
        if s.chain_window_ticks == 0 {
            return bad("chain_window_ticks", "at least 1 tick");
        }
        let d = &s.damping_pct;
        if d.is_empty() || d[0] != 100 {
            return bad("damping_pct", "starts at 100 and is not empty");
        }
        if d.windows(2).any(|w| w[1] > w[0]) || d.contains(&0) {
            return bad(
                "damping_pct",
                "non-increasing and never 0 (a floor, not a stop)",
            );
        }
        if s.categories.len() != CATEGORY_COUNT {
            return bad("categories", "exactly one row per category");
        }
        for category in StyleCategory::ALL {
            let rows = s.categories.iter().filter(|row| row.id == category).count();
            if rows != 1 {
                return bad("categories", "every category has exactly one row");
            }
        }
        if s.categories.iter().any(|row| row.points == 0) {
            return bad("categories", "every row scores at least 1 point");
        }
        let plain = s
            .categories
            .iter()
            .find(|row| row.id == StyleCategory::PlainDefeat);
        if plain.is_some_and(|row| row.meaningful) {
            return bad(
                "categories",
                "a plain defeat is never a meaningful category",
            );
        }
        if s.duo_helper_share_pct > 100 {
            return bad("duo_helper_share_pct", "at most 100");
        }
        if s.companion_weight_pct > 100 {
            return bad("companion_weight_pct", "at most 100");
        }
        if s.threshold_points == 0 || s.threshold_min_categories == 0 {
            return bad("threshold_points", "a threshold of points and categories");
        }
        let meaningful = s.categories.iter().filter(|row| row.meaningful).count();
        if usize::from(s.threshold_min_categories) > meaningful {
            return bad(
                "threshold_min_categories",
                "at most the number of meaningful category rows",
            );
        }
        if s.per_target_cap_points == 0 || s.per_target_cap_points >= s.threshold_points {
            return bad(
                "per_target_cap_points",
                "above 0 and below threshold_points (no single target satisfies it)",
            );
        }
        if s.scope_fact_budget == 0 || s.receipt_cap < s.scope_fact_budget {
            return bad(
                "receipt_cap",
                "at least scope_fact_budget, which is above 0",
            );
        }
        if s.min_human_points > s.threshold_points {
            return bad("min_human_points", "at most threshold_points");
        }
        if let Err((field, reason)) = self.momentum.validate() {
            return bad(field, reason);
        }
        if let Err((field, reason)) = self.catalogue.validate(&self.momentum) {
            return bad(field, reason);
        }
        let meaningful = self
            .scoring
            .categories
            .iter()
            .filter(|c| c.meaningful)
            .count();
        if let Err((field, reason)) = self.sponsors.validate(&self.catalogue, meaningful) {
            return bad(field, reason);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value() -> serde_json::Value {
        serde_json::from_str(TUNING_JSON).unwrap()
    }

    fn rejects(edit: impl FnOnce(&mut serde_json::Value)) -> TuningError {
        let mut v = value();
        edit(&mut v);
        RewardsTuning::from_json(&v.to_string()).expect_err("the edited file must be rejected")
    }

    #[test]
    fn the_data_file_is_pinned_valid_and_matches_the_documented_numbers() {
        // Fails when rewards_v0.json changes without updating TUNING_HASH.
        assert_eq!(content_hash(TUNING_JSON), TUNING_HASH);
        let t = RewardsTuning::pinned().expect("pinned tuning loads");
        let s = &t.scoring;
        assert_eq!(
            (s.chain_window_ticks, s.cooldown_ticks, s.threshold_points),
            (180, 1800, 350)
        );
        assert_eq!(s.threshold_min_categories, 2);
        assert_eq!(s.damping_pct, vec![100, 50, 20]);
        assert_eq!(t.rule(StyleCategory::PlainDefeat).points, 20);
        assert_eq!(t.rule(StyleCategory::ChainedImpact).points, 70);
        assert_eq!(t.rule(StyleCategory::TerrainDefeat).points, 170);
        assert_eq!(t.rule(StyleCategory::HeroSetup).points, 140);
        assert!(std::ptr::eq(
            RewardsTuning::active(),
            RewardsTuning::active()
        ));
    }

    #[test]
    fn the_schema_rejects_unknown_missing_and_wrong_version_fields() {
        let unknown = rejects(|v| {
            v["scoring"]["bogus_knob"] = 1.into();
        });
        assert!(matches!(unknown, TuningError::Parse(_)));
        let missing = rejects(|v| {
            v["scoring"]
                .as_object_mut()
                .unwrap()
                .remove("cooldown_ticks");
        });
        assert!(matches!(missing, TuningError::Parse(_)));
        let top = rejects(|v| {
            v["extra_block"] = serde_json::json!({});
        });
        assert!(matches!(top, TuningError::Parse(_)));
        // REW-04: the catalogue block is part of the schema.
        let no_catalogue = rejects(|v| {
            v.as_object_mut().unwrap().remove("catalogue");
        });
        assert!(matches!(no_catalogue, TuningError::Parse(_)));
        let unknown_card_knob = rejects(|v| {
            v["catalogue"]["cards"][0]["rarity"] = "rare".into();
        });
        assert!(matches!(unknown_card_knob, TuningError::Parse(_)));
        let unknown_block = rejects(|v| {
            v["catalogue"]["wall_dancer"]["bogus"] = 1.into();
        });
        assert!(matches!(unknown_block, TuningError::Parse(_)));
        let bad_catalogue = rejects(|v| {
            v["catalogue"]["team_cap"] = 3.into();
        });
        assert!(matches!(
            bad_catalogue,
            TuningError::Field {
                field: "catalogue.team_cap",
                ..
            }
        ));
        // A version 2 file (REW-02: no catalogue) is refused by version.
        let old_schema = rejects(|v| {
            v["schema_version"] = 2.into();
        });
        assert!(matches!(
            old_schema,
            TuningError::Field {
                field: "schema_version",
                ..
            }
        ));
        let version = rejects(|v| {
            v["schema_version"] = 1.into();
        });
        assert!(matches!(
            version,
            TuningError::Field {
                field: "schema_version",
                ..
            }
        ));
        let rules = rejects(|v| {
            v["rules_version"] = 9.into();
        });
        assert!(matches!(
            rules,
            TuningError::Field {
                field: "rules_version",
                ..
            }
        ));
    }

    #[test]
    fn the_validator_rejects_every_unsafe_value() {
        type Edit = Box<dyn FnOnce(&mut serde_json::Value)>;
        let cases: Vec<(&str, Edit)> = vec![
            (
                "chain_window_ticks",
                Box::new(|v| v["scoring"]["chain_window_ticks"] = 0.into()),
            ),
            (
                "damping_pct",
                Box::new(|v| v["scoring"]["damping_pct"] = serde_json::json!([])),
            ),
            (
                "damping_pct",
                Box::new(|v| v["scoring"]["damping_pct"] = serde_json::json!([90, 50])),
            ),
            (
                "damping_pct",
                Box::new(|v| v["scoring"]["damping_pct"] = serde_json::json!([100, 20, 50])),
            ),
            (
                "damping_pct",
                Box::new(|v| v["scoring"]["damping_pct"] = serde_json::json!([100, 0])),
            ),
            (
                "categories",
                Box::new(|v| {
                    v["scoring"]["categories"].as_array_mut().unwrap().pop();
                }),
            ),
            (
                "categories",
                Box::new(|v| {
                    v["scoring"]["categories"][1]["id"] = "plain_defeat".into();
                }),
            ),
            (
                "categories",
                Box::new(|v| v["scoring"]["categories"][1]["points"] = 0.into()),
            ),
            (
                "categories",
                Box::new(|v| v["scoring"]["categories"][0]["meaningful"] = true.into()),
            ),
            (
                "duo_helper_share_pct",
                Box::new(|v| v["scoring"]["duo_helper_share_pct"] = 101.into()),
            ),
            (
                "companion_weight_pct",
                Box::new(|v| v["scoring"]["companion_weight_pct"] = 101.into()),
            ),
            (
                "threshold_points",
                Box::new(|v| v["scoring"]["threshold_points"] = 0.into()),
            ),
            (
                "per_target_cap_points",
                Box::new(|v| v["scoring"]["per_target_cap_points"] = 350.into()),
            ),
            (
                "per_target_cap_points",
                Box::new(|v| v["scoring"]["per_target_cap_points"] = 0.into()),
            ),
            (
                "receipt_cap",
                Box::new(|v| v["scoring"]["receipt_cap"] = 8.into()),
            ),
            (
                "min_human_points",
                Box::new(|v| v["scoring"]["min_human_points"] = 351.into()),
            ),
            (
                "threshold_min_categories",
                Box::new(|v| v["scoring"]["threshold_min_categories"] = 7.into()),
            ),
            (
                // Two meaningful rows turned off leave four: 5 cannot be met.
                "threshold_min_categories",
                Box::new(|v| {
                    v["scoring"]["categories"][5]["meaningful"] = false.into();
                    v["scoring"]["categories"][6]["meaningful"] = false.into();
                    v["scoring"]["threshold_min_categories"] = 5.into();
                }),
            ),
        ];
        for (field, edit) in cases {
            match rejects(edit) {
                TuningError::Field { field: got, .. } => assert_eq!(got, field),
                other => panic!("expected a field error for {field}, got {other}"),
            }
        }
    }

    #[test]
    fn the_hash_pin_refuses_an_edited_file() {
        let edited = TUNING_JSON.replace("\"threshold_points\": 350", "\"threshold_points\": 351");
        assert_ne!(edited, TUNING_JSON);
        assert!(matches!(
            RewardsTuning::from_json_pinned(&edited, TUNING_HASH),
            Err(TuningError::HashMismatch { .. })
        ));
    }

    #[test]
    fn damping_is_100_50_20_with_a_floor() {
        let t = RewardsTuning::active();
        let pct: Vec<u8> = (0..6).map(|n| t.damping_pct(n)).collect();
        assert_eq!(pct, vec![100, 50, 20, 20, 20, 20]);
    }

    #[test]
    fn the_category_indices_follow_the_all_table() {
        for (i, category) in StyleCategory::ALL.iter().enumerate() {
            assert_eq!(category.index(), i);
        }
        let value = value();
        let ids: Vec<&str> = value["scoring"]["categories"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["id"].as_str().unwrap())
            .collect();
        let names: Vec<&str> = StyleCategory::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(ids, names);
    }

    #[test]
    fn a_single_target_can_never_satisfy_the_threshold() {
        let s = &RewardsTuning::active().scoring;
        assert!(s.per_target_cap_points < s.threshold_points);
    }
}

#[cfg(test)]
mod sponsor_tests;
