//! DEATH-B: data-driven species death profiles and the finish selection.
//!
//! Pure, Bevy-free domain code. The authoritative defeat is the one
//! [`CombatEvent::EnemyDefeated`] (`cause`, `force`, `instigator`); this module
//! only **derives** from it which finish a species plays: nothing here is
//! stored in simulation state or mixed into a replay hash, and the gore preset
//! (presentation intensity) is not an input. The Bevy layer (DEATH-C) reads
//! the selected finish id and draws it; it never feeds anything back.
//!
//! Profiles are data (`assets/data/death/species_death_profiles.json`, embedded
//! at build time, schema in `docs/03-tech/species-death-profiles.md`). A
//! recipe lists the cause classes it accepts and the least force it needs;
//! recipes are tried in file order and the first match wins, so a species puts
//! its rarer, harder finishes first. A cause maps to an ordered **ladder** of
//! classes (DEATH-D): a shear that has no recipe falls to a crush, a blast to a
//! blunt throw, and the result is flagged `degraded`. A species without a
//! matching recipe plays its own fallback finish, and an unknown species the
//! generic one: the selection never fails and never invents a finish.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::combat::{CombatEvent, DefeatCause, ForceTier, MoveId};

/// The only schema version this module reads. A profile file with another
/// version is rejected, never half-read (migrate the file explicitly).
pub const SCHEMA_VERSION: u32 = 2;

const BUILTIN_JSON: &str = include_str!("../assets/data/death/species_death_profiles.json");

/// CF02-D (Q21, Q36): the cf02 overlay rows, embedded like the global file.
const CF02_OVERLAY_JSON: &str =
    include_str!("../assets/data/death/species_death_profiles_cf02.json");

/// TROG-FX-01: the troglodyte species rows (`add_species` only), embedded like the other overlays.
const TROG_OVERLAY_JSON: &str =
    include_str!("../assets/data/death/species_death_profiles_trog.json");

/// ENV-FINISH-ELEMENTAL: the goblin and llama scalded and dissolved recipes (`recipes_first` only), embedded like
/// the other overlays.
const ELEMENTAL_OVERLAY_JSON: &str =
    include_str!("../assets/data/death/species_death_profiles_elemental.json");

/// What kind of lethal contact it was, coarser than [`DefeatCause`]: profiles
/// speak in classes so a new cause maps onto an existing recipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CauseClass {
    /// A melee hit: recoil, launch, crumple.
    Blunt,
    /// A falling mass.
    Crush,
    /// DEATH-D: an edge that severs (the block's edge across the neck).
    Shear,
    /// DEATH-D: an explosion.
    Blast,
    /// ENV-FINISH-ELEMENTAL: a steam jet's scald (a boiled body, not a thrown one).
    Scald,
    /// ENV-FINISH-ELEMENTAL: an acid pool's dissolve (a body eaten into a residue pool).
    Dissolve,
}

impl CauseClass {
    /// The ordered classes a cause may play as: the first with a matching
    /// recipe wins. An exhaustive match, so a new cause must decide.
    pub const fn ladder(cause: DefeatCause) -> &'static [Self] {
        match cause {
            DefeatCause::Melee => &[Self::Blunt],
            DefeatCause::ShoreBlock { .. } | DefeatCause::DropHazard { .. } => &[Self::Crush],
            DefeatCause::ShoreBlockEdge { .. } => &[Self::Shear, Self::Crush],
            DefeatCause::Explosion { .. } => &[Self::Blast, Self::Blunt],
            // BOIL-B wire (BOILBC-AD4), refined by ENV-FINISH-A (ENVF-AD1, AD2): a falling
            // mass, a pile slide and a vehicle wheel crush (a slide buries, a wheel rolls
            // over), a drum blasts. ENV-FINISH-ELEMENTAL: steam scalds and acid dissolves where
            // a species has the recipe; every other species falls to the ordinary blunt finish
            // (see `excluded_kinds`).
            DefeatCause::Environment { class, .. } => match class {
                crate::env_hazard::HazardClass::FallingMass
                | crate::env_hazard::HazardClass::Slide
                | crate::env_hazard::HazardClass::Wheel => &[Self::Crush, Self::Blunt],
                crate::env_hazard::HazardClass::Blast => &[Self::Blast, Self::Blunt],
                crate::env_hazard::HazardClass::Steam => &[Self::Scald, Self::Blunt],
                crate::env_hazard::HazardClass::Acid => &[Self::Dissolve, Self::Blunt],
            },
        }
    }

    /// ENVF-AD3: recipe kinds the selection skips for a cause. Steam and acid do not throw
    /// a body, so they never play a `Slammed` finish whatever the force (the defeat event and
    /// its force are untouched): the ordinary knockback and down plays instead.
    pub const fn excluded_kinds(cause: DefeatCause) -> &'static [RecipeKind] {
        match cause {
            DefeatCause::Environment {
                class: crate::env_hazard::HazardClass::Steam | crate::env_hazard::HazardClass::Acid,
                ..
            } => &[RecipeKind::Slammed],
            _ => &[],
        }
    }
}

/// The body material of a species (what it is made of, not how it looks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyMaterial {
    Organic,
    Skeletal,
    Gelatinous,
    Constructed,
}

/// The family of a finish: the ordinary knockback and down, the crushed body,
/// the decapitation, the explosive breakup, or the fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecipeKind {
    KnockbackDown,
    Crushed,
    /// LLAMA-02 (owner decision 2026-11-19): a lethal heavy blunt hit throws the
    /// body onto its back (`slam_contact`, `broken_heap`).
    Slammed,
    /// DEATH-D: only `shear` causes (and at least heavy force).
    Decapitated,
    /// DEATH-D: only `blast` causes (and at least heavy force).
    Exploded,
    /// ENV-FINISH-ELEMENTAL: only `scald` causes (any lethal steam hit: no force minimum).
    Burned,
    /// ENV-FINISH-ELEMENTAL: only `dissolve` causes (any lethal acid hit: no force minimum).
    Dissolved,
    /// Not a recipe a file can declare: reported when no recipe matched.
    #[serde(skip)]
    Fallback,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub kind: RecipeKind,
    /// The finish id the presentation layer draws.
    pub finish: String,
    /// Cause classes this recipe accepts (never empty).
    pub causes: Vec<CauseClass>,
    /// The least force this recipe needs.
    pub min_force: ForceTier,
}

impl Recipe {
    fn accepts(&self, class: CauseClass, force: ForceTier) -> bool {
        self.causes.contains(&class) && force >= self.min_force
    }

    /// The only cause class a recipe of this kind may list, so no data file
    /// can make a punch decapitate or explode (cross-class fallback is the
    /// ladder's job, not the data's).
    const fn required_class(kind: RecipeKind) -> Option<CauseClass> {
        match kind {
            RecipeKind::KnockbackDown => Some(CauseClass::Blunt),
            RecipeKind::Crushed => Some(CauseClass::Crush),
            RecipeKind::Slammed => Some(CauseClass::Blunt),
            RecipeKind::Decapitated => Some(CauseClass::Shear),
            RecipeKind::Exploded => Some(CauseClass::Blast),
            RecipeKind::Burned => Some(CauseClass::Scald),
            RecipeKind::Dissolved => Some(CauseClass::Dissolve),
            RecipeKind::Fallback => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeciesProfile {
    /// IP-neutral species key (the fan-concept name is replaceable data).
    pub id: String,
    pub body_material: BodyMaterial,
    /// Played when no recipe matches.
    pub fallback_finish: String,
    pub recipes: Vec<Recipe>,
}

/// The finish a species plays for one defeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FinishSelection<'a> {
    pub finish: &'a str,
    pub kind: RecipeKind,
    /// True when the species had no matching recipe (its own or the generic
    /// fallback finish was chosen).
    pub fallback: bool,
    /// True when the match came from a class after the first of the cause's
    /// ladder (a shear played as a crush, a blast played as a throw).
    pub degraded: bool,
}

/// CF02-D (Q21): the cf02 overlay file. Same recipe schema; each species entry
/// lists recipes that go **in front of** the species' own (first match wins).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathOverlay {
    pub schema_version: u32,
    #[serde(default)]
    pub comment: String,
    pub species: Vec<OverlaySpecies>,
    /// ENEMY-GAMEPLAY-ENGINEER: whole species an overlay **adds** to the global
    /// file (the Engineer is not in `species_death_profiles.json`, which stays
    /// byte-identical). Same schema as a global species; an id that already exists
    /// is rejected by the merged file's validation. Absent in every earlier
    /// overlay, so they read exactly as before.
    #[serde(default)]
    pub add_species: Vec<SpeciesProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverlaySpecies {
    /// A species of the global file (an overlay never invents a species).
    pub id: String,
    pub recipes_first: Vec<Recipe>,
}

/// CF02-D (Q21): the finish id of the goblin slammed recipe in the overlay.
pub const GOBLIN_SLAMMED_FINISH: &str = "goblin_slammed";

/// CF02-D (Q21): which of the three slammed goblin poses a heavy blunt defeat
/// plays. Chosen from the defeat's same-tick events by [`slam_pose_for`]; the
/// profile only says "slammed". Presentation data: never stored in simulation
/// state, mixed into a hash or carried by an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlamPose {
    /// A stomp or a dive stomp: flat in place, folded around the stamp.
    Stomped,
    /// A kicked body met a wall: crumpled against it.
    WallCrumple,
    /// A lethal kick (any other heavy blunt defeat): thrown.
    Flung,
}

impl SlamPose {
    pub const ALL: [Self; 3] = [Self::Stomped, Self::WallCrumple, Self::Flung];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Stomped => "stomped",
            Self::WallCrumple => "wall_crumple",
            Self::Flung => "flung",
        }
    }
}

/// The slammed pose of goblin `target`'s defeat, from the events of the same
/// tick (the slice the presenter is handed): a `WallSlam` of that goblin gives
/// [`SlamPose::WallCrumple`], else a `Hit` of `Stomp` or `DiveStomp` on it gives
/// [`SlamPose::Stomped`], else [`SlamPose::Flung`]. Pure and total.
pub fn slam_pose_for(events: &[CombatEvent], target: u32) -> SlamPose {
    let slammed = events
        .iter()
        .any(|e| matches!(*e, CombatEvent::WallSlam { goblin, .. } if goblin == target));
    if slammed {
        return SlamPose::WallCrumple;
    }
    let stamped = events.iter().any(|e| {
        matches!(
            *e,
            CombatEvent::Hit { move_id: MoveId::Stomp | MoveId::DiveStomp, target: t, .. }
                if t == target
        )
    });
    if stamped {
        SlamPose::Stomped
    } else {
        SlamPose::Flung
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathProfiles {
    pub schema_version: u32,
    /// Played for a species that has no profile at all.
    pub generic_fallback_finish: String,
    pub species: Vec<SpeciesProfile>,
}

impl DeathProfiles {
    /// Parse and validate a profile file.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let profiles: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        profiles.validate()?;
        Ok(profiles)
    }

    /// The profiles shipped with the game. Panics if the embedded file is
    /// invalid (a unit test pins that it is not).
    pub fn builtin() -> &'static Self {
        static BUILTIN: OnceLock<DeathProfiles> = OnceLock::new();
        BUILTIN.get_or_init(|| Self::from_json(BUILTIN_JSON).expect("embedded death profiles"))
    }

    /// CF02-D (Q21, Q36): the global profiles with the cf02 overlay in front.
    /// Built once from the embedded files; a unit test pins that they merge.
    pub fn cf02() -> &'static Self {
        static CF02: OnceLock<DeathProfiles> = OnceLock::new();
        CF02.get_or_init(|| {
            Self::builtin()
                .with_overlay(CF02_OVERLAY_JSON)
                .expect("embedded cf02 death overlay")
        })
    }

    /// TROG-FX-01: the troglodyte profiles (`trog_pygmy`, `trog_basher`, `trog_virtuoso`) added to the global profiles
    /// (`cf02` false) or to the cf02-overlaid ones (`cf02` true). Neither source file changes: a presenter that has the
    /// troglodyte death art reads these, every other run reads exactly what it read before.
    pub fn with_trogs(cf02: bool) -> &'static Self {
        static PLAIN: OnceLock<DeathProfiles> = OnceLock::new();
        static OVERLAID: OnceLock<DeathProfiles> = OnceLock::new();
        let (cell, base) = if cf02 {
            (&OVERLAID, Self::cf02())
        } else {
            (&PLAIN, Self::builtin())
        };
        cell.get_or_init(|| {
            base.with_overlay(TROG_OVERLAY_JSON)
                .expect("embedded troglodyte death overlay")
        })
    }

    /// ENV-FINISH-ELEMENTAL: the goblin and llama scald and dissolve recipes in front of whichever profiles the
    /// presenter has: the global ones (`cf02` and `trogs` both false), the cf02 overlaid ones, the troglodyte ones,
    /// or both. One cached set per combination; no source file changes.
    pub fn with_elemental(cf02: bool, trogs: bool) -> &'static Self {
        static CELLS: [OnceLock<DeathProfiles>; 4] = [
            OnceLock::new(),
            OnceLock::new(),
            OnceLock::new(),
            OnceLock::new(),
        ];
        let base = match (cf02, trogs) {
            (false, false) => Self::builtin(),
            (true, false) => Self::cf02(),
            (c, true) => Self::with_trogs(c),
        };
        CELLS[usize::from(cf02) + 2 * usize::from(trogs)].get_or_init(|| {
            base.with_overlay(ELEMENTAL_OVERLAY_JSON)
                .expect("embedded elemental death overlay")
        })
    }

    /// These profiles with the overlay in `text` merged: each overlay species'
    /// recipes are placed before the species' own, then the whole is validated
    /// again (the same rules as a global file). An overlay of another schema
    /// version, of an unknown species or with no recipe is rejected, never
    /// half-read.
    pub fn with_overlay(&self, text: &str) -> Result<Self, String> {
        let overlay: DeathOverlay = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if overlay.schema_version != SCHEMA_VERSION {
            return Err(format!(
                "overlay schema_version {} is not {SCHEMA_VERSION}",
                overlay.schema_version
            ));
        }
        let mut merged = self.clone();
        for entry in overlay.species {
            if entry.recipes_first.is_empty() {
                return Err(format!("overlay species {:?} lists no recipe", entry.id));
            }
            let Some(species) = merged.species.iter_mut().find(|s| s.id == entry.id) else {
                return Err(format!(
                    "overlay species {:?} is not in the profiles",
                    entry.id
                ));
            };
            let mut recipes = entry.recipes_first;
            recipes.append(&mut species.recipes);
            species.recipes = recipes;
        }
        merged.species.extend(overlay.add_species);
        merged.validate()?;
        Ok(merged)
    }

    fn validate(&self) -> Result<(), String> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(format!(
                "schema_version {} is not {SCHEMA_VERSION}",
                self.schema_version
            ));
        }
        if self.generic_fallback_finish.is_empty() {
            return Err("generic_fallback_finish is empty".into());
        }
        let mut seen = BTreeSet::new();
        for species in &self.species {
            if species.id.is_empty() || !seen.insert(species.id.as_str()) {
                return Err(format!("empty or duplicate species id {:?}", species.id));
            }
            if species.fallback_finish.is_empty() {
                return Err(format!("{}: fallback_finish is empty", species.id));
            }
            for recipe in &species.recipes {
                if recipe.finish.is_empty() || recipe.causes.is_empty() {
                    return Err(format!("{}: recipe without finish or causes", species.id));
                }
                if recipe.kind == RecipeKind::Fallback {
                    return Err(format!("{}: a recipe cannot be a fallback", species.id));
                }
                if let Some(class) = Recipe::required_class(recipe.kind)
                    && recipe.causes.iter().any(|c| *c != class)
                {
                    return Err(format!(
                        "{}: recipe {:?} lists causes other than {class:?}",
                        species.id, recipe.kind
                    ));
                }
                if matches!(recipe.kind, RecipeKind::Decapitated | RecipeKind::Exploded)
                    && recipe.min_force < ForceTier::Heavy
                {
                    return Err(format!(
                        "{}: recipe {:?} needs min_force of at least heavy",
                        species.id, recipe.kind
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn species(&self, id: &str) -> Option<&SpeciesProfile> {
        self.species.iter().find(|s| s.id == id)
    }

    /// The finish `species` plays when it is defeated by `cause` with `force`.
    /// Pure and total: walk the cause's ladder of classes; for each class the
    /// first matching recipe in file order wins, else the species fallback,
    /// else the generic one.
    pub fn select(
        &self,
        species: &str,
        cause: DefeatCause,
        force: ForceTier,
    ) -> FinishSelection<'_> {
        let Some(profile) = self.species(species) else {
            return FinishSelection {
                finish: &self.generic_fallback_finish,
                kind: RecipeKind::Fallback,
                fallback: true,
                degraded: false,
            };
        };
        let excluded = CauseClass::excluded_kinds(cause);
        for (rung, class) in CauseClass::ladder(cause).iter().enumerate() {
            if let Some(recipe) = profile
                .recipes
                .iter()
                .find(|r| r.accepts(*class, force) && !excluded.contains(&r.kind))
            {
                return FinishSelection {
                    finish: &recipe.finish,
                    kind: recipe.kind,
                    fallback: false,
                    degraded: rung > 0,
                };
            }
        }
        FinishSelection {
            finish: &profile.fallback_finish,
            kind: RecipeKind::Fallback,
            fallback: true,
            degraded: false,
        }
    }

    /// The target and finish of a defeat event (`None` for any other event).
    /// The species is not in the event: the caller knows it from the target id.
    pub fn select_for_event(
        &self,
        species: &str,
        event: &CombatEvent,
    ) -> Option<(u32, FinishSelection<'_>)> {
        match *event {
            CombatEvent::EnemyDefeated {
                target,
                cause,
                force,
                ..
            } => Some((target, self.select(species, cause, force))),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MELEE: DefeatCause = DefeatCause::Melee;
    const BLOCK: DefeatCause = DefeatCause::ShoreBlock { player: 0 };
    const EDGE: DefeatCause = DefeatCause::ShoreBlockEdge { player: 0 };
    const BLAST_PB: DefeatCause = DefeatCause::Explosion {
        charge: 0,
        player: None,
        point_blank: true,
    };
    const BLAST_RING: DefeatCause = DefeatCause::Explosion {
        charge: 0,
        player: None,
        point_blank: false,
    };

    fn finish(species: &str, cause: DefeatCause, force: ForceTier) -> (String, RecipeKind, bool) {
        let s = DeathProfiles::builtin().select(species, cause, force);
        (s.finish.to_string(), s.kind, s.fallback)
    }

    /// AUDFIN-AD5, AUDFIN-AD6: the real slime (HAZ-Q16) and the Ball (BOS-ART-AD4) have a species
    /// row that maps every defeat to their own `down` finish, so neither falls to the generic one.
    #[test]
    fn the_slime_and_the_ball_have_their_own_profile_rows() {
        let generic = DeathProfiles::builtin().generic_fallback_finish.clone();
        for (species, own) in [
            ("slime", "slime_down"),
            ("rolling_brute", "ball_down"),
            ("tuskling", "tuskling_down"),
        ] {
            for cause in [
                MELEE,
                BLOCK,
                EDGE,
                BLAST_PB,
                BLAST_RING,
                DefeatCause::DropHazard { player: 0, rack: 0 },
            ] {
                for force in [
                    ForceTier::Routine,
                    ForceTier::Heavy,
                    ForceTier::Catastrophic,
                ] {
                    let (id, _, _) = finish(species, cause, force);
                    assert_eq!(id, own, "{species} {cause:?} {force:?}");
                    assert_ne!(id, generic);
                }
            }
        }
        // The overlays keep them: the cf02 and troglodyte overlays only add in front.
        for profiles in [DeathProfiles::cf02(), DeathProfiles::with_trogs(true)] {
            assert_eq!(
                profiles.select("slime", MELEE, ForceTier::Heavy).finish,
                "slime_down"
            );
            assert_eq!(
                profiles
                    .select("rolling_brute", MELEE, ForceTier::Heavy)
                    .finish,
                "ball_down"
            );
        }
    }

    #[test]
    fn the_embedded_profiles_are_valid_and_every_species_has_a_fallback() {
        let profiles = DeathProfiles::builtin();
        assert_eq!(profiles.schema_version, SCHEMA_VERSION);
        let ids: Vec<&str> = profiles.species.iter().map(|s| s.id.as_str()).collect();
        // DEATH-D changes this assertion on purpose: schema 2 adds the llama.
        assert_eq!(
            ids,
            [
                "goblin",
                "llama",
                "skeleton_mock",
                "slime_mock",
                "brute_boss",
                // AUDFIN-AD5, AUDFIN-AD6: the real slime and the Ball.
                "slime",
                "rolling_brute",
                // BOSB-AD14: the Ball's Tusklings.
                "tuskling"
            ]
        );
        assert!(
            profiles
                .species
                .iter()
                .all(|s| !s.fallback_finish.is_empty())
        );
    }

    #[test]
    fn selection_table_by_species_cause_and_force() {
        use ForceTier::{Catastrophic, Heavy, Routine};
        use RecipeKind::{Crushed, Fallback, KnockbackDown, Slammed};
        // (species, cause, force) -> (finish, kind, fallback used)
        let table: &[(&str, DefeatCause, ForceTier, &str, RecipeKind, bool)] = &[
            (
                "goblin",
                MELEE,
                Routine,
                "goblin_knockback_down",
                KnockbackDown,
                false,
            ),
            (
                "goblin",
                MELEE,
                Heavy,
                "goblin_knockback_down",
                KnockbackDown,
                false,
            ),
            (
                "goblin",
                BLOCK,
                Catastrophic,
                "goblin_crushed",
                Crushed,
                false,
            ),
            (
                "skeleton_mock",
                MELEE,
                Routine,
                "skeleton_knockback_down",
                KnockbackDown,
                false,
            ),
            (
                "skeleton_mock",
                MELEE,
                Heavy,
                "skeleton_scatter",
                KnockbackDown,
                false,
            ),
            (
                "skeleton_mock",
                BLOCK,
                Catastrophic,
                "skeleton_flat_pile",
                Crushed,
                false,
            ),
            (
                "slime_mock",
                BLOCK,
                Catastrophic,
                "slime_spread",
                Crushed,
                false,
            ),
            // The Bad Llama (DEMO-01 PR B): the slam rule (owner decision
            // 2026-11-19). A lethal Heavy blunt hit (the push kick) slams; a
            // Routine one (jab, haymaker) keeps the plain LLAMA-01 down; the
            // falling block crushes.
            ("llama", MELEE, Heavy, "llama_slammed", Slammed, false),
            ("llama", MELEE, Routine, "llama_down", KnockbackDown, false),
            (
                "llama",
                BLOCK,
                Catastrophic,
                "llama_crushed",
                Crushed,
                false,
            ),
            // No knockback recipe: the species fallback.
            ("slime_mock", MELEE, Routine, "slime_puddle", Fallback, true),
            ("slime_mock", MELEE, Heavy, "slime_puddle", Fallback, true),
            // No profile at all: the generic fallback.
            (
                "unknown_species",
                MELEE,
                Routine,
                "generic_collapse",
                Fallback,
                true,
            ),
            (
                "unknown_species",
                BLOCK,
                Catastrophic,
                "generic_collapse",
                Fallback,
                true,
            ),
        ];
        for &(species, cause, force, want, kind, fallback) in table {
            assert_eq!(
                finish(species, cause, force),
                (want.to_string(), kind, fallback),
                "{species} {cause:?} {force:?}"
            );
        }
    }

    #[test]
    fn a_routine_jab_never_picks_a_heavy_finish() {
        let profiles = DeathProfiles::builtin();
        for species in &profiles.species {
            let pick = profiles.select(&species.id, MELEE, ForceTier::Routine);
            let recipe = species.recipes.iter().find(|r| r.finish == pick.finish);
            if let Some(recipe) = recipe {
                assert_eq!(recipe.min_force, ForceTier::Routine, "{}", species.id);
            }
        }
    }

    #[test]
    fn selection_is_a_pure_function_of_the_event() {
        let event = CombatEvent::EnemyDefeated {
            tick: 9,
            target: 2,
            cause: BLOCK,
            force: ForceTier::Catastrophic,
            instigator: Some(0),
        };
        let profiles = DeathProfiles::builtin();
        let a = profiles.select_for_event("goblin", &event);
        let b = profiles.select_for_event("goblin", &event);
        assert_eq!(a, b);
        assert_eq!(a.unwrap().0, 2);
        assert_eq!(a.unwrap().1.finish, "goblin_crushed");
        // Other events select nothing.
        assert!(
            profiles
                .select_for_event("goblin", &CombatEvent::ShoreLanded { tick: 9 })
                .is_none()
        );
    }

    #[test]
    fn invalid_profile_files_are_rejected() {
        let ok = include_str!("../assets/data/death/species_death_profiles.json");
        assert!(DeathProfiles::from_json(ok).is_ok());
        // DEATH-D changes this on purpose: schema 2 is current, version 1 is
        // rejected (never half-read).
        let bad_version = ok.replace("\"schema_version\": 2", "\"schema_version\": 1");
        assert!(DeathProfiles::from_json(&bad_version).is_err());
        let dup = ok.replace("\"skeleton_mock\"", "\"goblin\"");
        assert!(DeathProfiles::from_json(&dup).is_err());
        let no_fallback = ok.replace(
            "\"fallback_finish\": \"slime_puddle\"",
            "\"fallback_finish\": \"\"",
        );
        assert!(DeathProfiles::from_json(&no_fallback).is_err());
        let unknown_tier = ok.replace("\"heavy\"", "\"mighty\"");
        assert!(DeathProfiles::from_json(&unknown_tier).is_err());
        let extra = ok.replace("\"id\": \"goblin\",", "\"id\": \"goblin\", \"gore\": 4,");
        assert!(DeathProfiles::from_json(&extra).is_err(), "no gore field");
    }

    /// The slam rule, from the defeat events themselves: a lethal push kick (a
    /// launching move: `Heavy`) selects the slam, a lethal jab or haymaker the
    /// plain down. The goblin is unaffected by the rule.
    #[test]
    fn the_slam_rule_follows_the_lethal_moves_force() {
        use crate::combat::{CARL_HAYMAKER, CARL_JAB, CARL_PUSH_KICK};
        let profiles = DeathProfiles::builtin();
        let defeat = |spec: &crate::combat::MoveSpec| {
            CombatEvent::enemy_defeated(5, 1, DefeatCause::Melee, Some(0), Some(spec))
        };
        let pick = |species: &str, spec: &crate::combat::MoveSpec| {
            profiles
                .select_for_event(species, &defeat(spec))
                .map(|(target, selection)| (target, selection.finish.to_string(), selection.kind))
        };
        assert_eq!(
            pick("llama", &CARL_PUSH_KICK),
            Some((1, "llama_slammed".into(), RecipeKind::Slammed))
        );
        for routine in [&CARL_JAB, &CARL_HAYMAKER] {
            assert_eq!(
                pick("llama", routine),
                Some((1, "llama_down".into(), RecipeKind::KnockbackDown))
            );
        }
        // The slam is a llama recipe only: a goblin's kick is still a knockback.
        assert_eq!(
            pick("goblin", &CARL_PUSH_KICK).map(|p| p.1),
            Some("goblin_knockback_down".into())
        );
        // The slam recipe is listed ahead of the plain down (first match wins).
        let llama = profiles.species("llama").unwrap();
        let slam = llama
            .recipes
            .iter()
            .position(|r| r.kind == RecipeKind::Slammed);
        let down = llama
            .recipes
            .iter()
            .position(|r| r.kind == RecipeKind::KnockbackDown);
        assert!(slam < down);
        assert_eq!(llama.fallback_finish, "llama_down");
    }

    #[test]
    fn schema_two_validation_forbids_a_melee_decapitation_or_explosion() {
        let ok = include_str!("../assets/data/death/species_death_profiles.json");
        let goblin_decap = r#"{ "kind": "decapitated", "finish": "goblin_decapitated", "causes": ["shear"], "min_force": "heavy" }"#;
        let goblin_boom = r#"{ "kind": "exploded", "finish": "goblin_exploded", "causes": ["blast"], "min_force": "catastrophic" }"#;
        assert!(ok.contains(goblin_decap) && ok.contains(goblin_boom));
        let rejected = |text: String, why: &str| {
            assert!(DeathProfiles::from_json(&text).is_err(), "{why}");
        };
        // A decapitation that accepts a blunt hit (a punch would decapitate).
        rejected(
            ok.replace(
                goblin_decap,
                &goblin_decap.replace("\"shear\"", "\"blunt\""),
            ),
            "decapitated with blunt",
        );
        rejected(
            ok.replace(
                goblin_decap,
                &goblin_decap.replace("[\"shear\"]", "[\"shear\", \"blunt\"]"),
            ),
            "decapitated with shear and blunt",
        );
        rejected(
            ok.replace(
                goblin_decap,
                &goblin_decap.replace("\"shear\"", "\"crush\""),
            ),
            "decapitated with crush",
        );
        // An explosion that accepts a blunt hit or a crush.
        rejected(
            ok.replace(goblin_boom, &goblin_boom.replace("\"blast\"", "\"blunt\"")),
            "exploded with blunt",
        );
        rejected(
            ok.replace(goblin_boom, &goblin_boom.replace("\"blast\"", "\"crush\"")),
            "exploded with crush",
        );
        // Cross-class recipes of the older kinds are refused too.
        let crushed = r#"{ "kind": "crushed", "finish": "goblin_crushed", "causes": ["crush"], "min_force": "routine" }"#;
        rejected(
            ok.replace(crushed, &crushed.replace("\"crush\"", "\"shear\"")),
            "crushed with shear",
        );
        // Both finishes need at least heavy force.
        rejected(
            ok.replace(
                goblin_decap,
                &goblin_decap.replace("\"heavy\"", "\"routine\""),
            ),
            "decapitated at routine force",
        );
        rejected(
            ok.replace(
                goblin_boom,
                &goblin_boom.replace("\"catastrophic\"", "\"routine\""),
            ),
            "exploded at routine force",
        );
        // Unknown class and kind, and the old version.
        rejected(ok.replace("\"shear\"", "\"slice\""), "unknown class");
        rejected(
            ok.replace("\"decapitated\"", "\"beheaded\""),
            "unknown kind",
        );
        // Heavy or catastrophic is accepted for both.
        assert!(
            DeathProfiles::from_json(&ok.replace(
                goblin_boom,
                &goblin_boom.replace("\"catastrophic\"", "\"heavy\"")
            ))
            .is_ok()
        );
    }

    #[test]
    fn the_ladders_and_the_selection_table_of_death_d() {
        use CauseClass::{Blast, Blunt, Crush, Shear};
        assert_eq!(CauseClass::ladder(MELEE), [Blunt]);
        assert_eq!(CauseClass::ladder(BLOCK), [Crush]);
        assert_eq!(CauseClass::ladder(EDGE), [Shear, Crush]);
        assert_eq!(CauseClass::ladder(BLAST_PB), [Blast, Blunt]);
        assert_eq!(CauseClass::ladder(BLAST_RING), [Blast, Blunt]);
    }

    fn env(class: crate::env_hazard::HazardClass) -> DefeatCause {
        DefeatCause::Environment {
            player: None,
            prop: 0,
            class,
        }
    }

    /// ENVF-AD1..AD3: the six environment hazard classes and their ladders.
    #[test]
    fn env_finish_a_ladders_for_all_six_hazard_classes() {
        use crate::env_hazard::HazardClass as H;
        use CauseClass::{Blast, Blunt, Crush, Dissolve, Scald};
        assert_eq!(CauseClass::ladder(env(H::FallingMass)), [Crush, Blunt]);
        assert_eq!(CauseClass::ladder(env(H::Blast)), [Blast, Blunt]);
        assert_eq!(CauseClass::ladder(env(H::Wheel)), [Crush, Blunt]);
        assert_eq!(CauseClass::ladder(env(H::Slide)), [Crush, Blunt]);
        // ENV-FINISH-ELEMENTAL (ELEM-AT7): steam scalds and acid dissolves, then the blunt rung.
        assert_eq!(CauseClass::ladder(env(H::Steam)), [Scald, Blunt]);
        assert_eq!(CauseClass::ladder(env(H::Acid)), [Dissolve, Blunt]);
        for h in [H::Steam, H::Acid] {
            assert_eq!(
                CauseClass::excluded_kinds(env(h)),
                [RecipeKind::Slammed],
                "{h:?}"
            );
        }
        for h in [H::FallingMass, H::Blast, H::Wheel, H::Slide] {
            assert!(CauseClass::excluded_kinds(env(h)).is_empty(), "{h:?}");
        }
        assert!(CauseClass::excluded_kinds(MELEE).is_empty());
    }

    /// ENVF-AD3, updated by ENV-FINISH-ELEMENTAL (ELEM-AT10): a heavy acid or steam defeat of a
    /// goblin and of a llama never plays a slammed finish (the cf02 overlay gives the goblin one;
    /// the llama has one in the global file), while a heavy melee defeat still does. Without the
    /// elemental overlay they play the ordinary knockback and down (now the second rung of the
    /// ladder, so `degraded`); with it a goblin and a llama play `Burned` or `Dissolved`.
    #[test]
    fn heavy_acid_and_steam_never_select_a_slammed_finish() {
        use crate::env_hazard::HazardClass as H;
        for profiles in [DeathProfiles::builtin(), DeathProfiles::cf02()] {
            for species in ["goblin", "llama"] {
                for h in [H::Acid, H::Steam] {
                    for force in [ForceTier::Heavy, ForceTier::Catastrophic] {
                        let s = profiles.select(species, env(h), force);
                        assert_ne!(s.kind, RecipeKind::Slammed, "{species} {h:?} {force:?}");
                        assert_eq!(s.kind, RecipeKind::KnockbackDown, "{species} {h:?}");
                        assert!(s.degraded && !s.fallback, "{species} {h:?}: the blunt rung");
                    }
                }
            }
        }
        for profiles in [
            DeathProfiles::with_elemental(false, false),
            DeathProfiles::with_elemental(true, false),
            DeathProfiles::with_elemental(true, true),
        ] {
            for species in ["goblin", "llama"] {
                for (h, kind) in [
                    (H::Steam, RecipeKind::Burned),
                    (H::Acid, RecipeKind::Dissolved),
                ] {
                    for force in [ForceTier::Heavy, ForceTier::Catastrophic] {
                        let s = profiles.select(species, env(h), force);
                        assert_eq!(s.kind, kind, "{species} {h:?} {force:?}");
                        assert!(!s.degraded && !s.fallback);
                    }
                }
            }
        }
        let cf02 = DeathProfiles::cf02();
        assert_eq!(
            cf02.select("goblin", MELEE, ForceTier::Heavy).kind,
            RecipeKind::Slammed
        );
        assert_eq!(
            cf02.select("llama", MELEE, ForceTier::Heavy).kind,
            RecipeKind::Slammed
        );
        assert_eq!(
            cf02.select("goblin", env(H::Acid), ForceTier::Heavy).finish,
            "goblin_knockback_down"
        );
        assert_eq!(
            cf02.select("llama", env(H::Steam), ForceTier::Heavy).finish,
            "llama_down"
        );
        let elemental = DeathProfiles::with_elemental(true, true);
        assert_eq!(
            elemental
                .select("goblin", env(H::Acid), ForceTier::Heavy)
                .finish,
            "goblin_dissolved"
        );
        assert_eq!(
            elemental
                .select("llama", env(H::Steam), ForceTier::Heavy)
                .finish,
            "llama_burned"
        );
        // A heavy melee defeat still slams, with the overlay too.
        assert_eq!(
            elemental.select("goblin", MELEE, ForceTier::Heavy).kind,
            RecipeKind::Slammed
        );
    }

    /// ELEM-AT7: a goblin and a llama select `burned` and `dissolved` through the overlay at every
    /// force, with the finish ids of the spec.
    #[test]
    fn a_goblin_and_a_llama_scald_and_dissolve_at_every_force() {
        use crate::env_hazard::HazardClass as H;
        let profiles = DeathProfiles::with_elemental(false, false);
        for force in [
            ForceTier::Routine,
            ForceTier::Heavy,
            ForceTier::Catastrophic,
        ] {
            for (species, burned, dissolved) in [
                ("goblin", "goblin_burned", "goblin_dissolved"),
                ("llama", "llama_burned", "llama_dissolved"),
            ] {
                let steam = profiles.select(species, env(H::Steam), force);
                assert_eq!((steam.finish, steam.kind), (burned, RecipeKind::Burned));
                let acid = profiles.select(species, env(H::Acid), force);
                assert_eq!((acid.finish, acid.kind), (dissolved, RecipeKind::Dissolved));
                assert!(!steam.degraded && !acid.degraded && !steam.fallback && !acid.fallback);
            }
        }
    }

    /// ELEM-AT7: every other species, and every profile set without the overlay, plays exactly the
    /// finish it plays today for steam and acid (the blunt rung: same id as the species' own blunt
    /// recipe or fallback), and `excluded_kinds` still blocks `Slammed`.
    #[test]
    fn other_species_and_profiles_without_the_overlay_keep_the_finish_of_today() {
        use crate::env_hazard::HazardClass as H;
        for (cf02, trogs) in [(false, false), (true, false), (false, true), (true, true)] {
            let base = match (cf02, trogs) {
                (false, false) => DeathProfiles::builtin(),
                (true, false) => DeathProfiles::cf02(),
                (c, true) => DeathProfiles::with_trogs(c),
            };
            let overlaid = DeathProfiles::with_elemental(cf02, trogs);
            for species in &base.species {
                for h in [H::Steam, H::Acid] {
                    for force in [
                        ForceTier::Routine,
                        ForceTier::Heavy,
                        ForceTier::Catastrophic,
                    ] {
                        let before = base.select(&species.id, env(h), force);
                        let after = overlaid.select(&species.id, env(h), force);
                        if species.id == "goblin" || species.id == "llama" {
                            assert!(
                                matches!(after.kind, RecipeKind::Burned | RecipeKind::Dissolved),
                                "{} {h:?}",
                                species.id
                            );
                            continue;
                        }
                        assert_eq!(before, after, "{} {h:?} {force:?}", species.id);
                        assert_ne!(before.kind, RecipeKind::Slammed, "{}", species.id);
                        // Today's finish: the first blunt recipe the species has that is not slammed
                        // (steam and acid never throw a body), else its own fallback.
                        let today = species
                            .recipes
                            .iter()
                            .find(|r| {
                                r.accepts(CauseClass::Blunt, force) && r.kind != RecipeKind::Slammed
                            })
                            .map_or(species.fallback_finish.as_str(), |r| r.finish.as_str());
                        assert_eq!(before.finish, today, "{} {h:?} {force:?}", species.id);
                    }
                }
            }
        }
        assert_eq!(
            CauseClass::excluded_kinds(env(H::Steam)),
            [RecipeKind::Slammed]
        );
        assert_eq!(
            CauseClass::excluded_kinds(env(H::Acid)),
            [RecipeKind::Slammed]
        );
    }

    /// ELEM-AT7: `required_class` rejects a `burned` recipe listing another class and the reverse.
    #[test]
    fn a_burned_or_dissolved_recipe_lists_only_its_own_cause_class() {
        let file = |kind: &str, cause: &str| {
            format!(
                r#"{{"schema_version": 2, "generic_fallback_finish": "g", "species": [
                  {{"id": "x", "body_material": "organic", "fallback_finish": "x_down",
                    "recipes": [{{"kind": "{kind}", "finish": "f", "causes": ["{cause}"], "min_force": "routine"}}]}}]}}"#
            )
        };
        assert!(DeathProfiles::from_json(&file("burned", "scald")).is_ok());
        assert!(DeathProfiles::from_json(&file("dissolved", "dissolve")).is_ok());
        for (kind, cause) in [
            ("burned", "blunt"),
            ("burned", "dissolve"),
            ("dissolved", "scald"),
            ("dissolved", "blast"),
            ("knockback_down", "scald"),
            ("crushed", "dissolve"),
        ] {
            assert!(
                DeathProfiles::from_json(&file(kind, cause)).is_err(),
                "{kind} with {cause}"
            );
        }
    }

    /// ENVF-AD1, AD2: a wheel and a slide play the crushed finish where the species has one
    /// at heavy force, and fall back to the blunt finish where it has none.
    #[test]
    fn wheel_and_slide_play_the_crushed_finish_or_fall_back_to_blunt() {
        use crate::env_hazard::HazardClass as H;
        for profiles in [DeathProfiles::builtin(), DeathProfiles::cf02()] {
            for h in [H::Wheel, H::Slide] {
                for (species, crushed) in [
                    ("goblin", "goblin_crushed"),
                    ("llama", "llama_crushed"),
                    ("skeleton_mock", "skeleton_flat_pile"),
                    ("slime_mock", "slime_spread"),
                ] {
                    let s = profiles.select(species, env(h), ForceTier::Heavy);
                    assert_eq!(s.finish, crushed, "{species} {h:?}");
                    assert_eq!(s.kind, RecipeKind::Crushed);
                    assert!(!s.degraded && !s.fallback);
                }
                // The brute boss crushes only at catastrophic force: the blunt rung plays.
                let s = profiles.select("brute_boss", env(h), ForceTier::Heavy);
                assert_eq!(s.finish, "brute_ko_timber", "{h:?}");
                assert_eq!(s.kind, RecipeKind::KnockbackDown);
                assert!(s.degraded && !s.fallback);
            }
        }
    }

    /// (species, cause, force, finish, kind, degraded, fallback): the section
    /// 2.4 table of the DEATH-D spec, every row.
    #[test]
    fn selection_table_death_d_every_row() {
        use ForceTier::{Catastrophic, Heavy, Routine};
        use RecipeKind::{Crushed, Decapitated, Exploded, Fallback, KnockbackDown, Slammed};
        #[allow(clippy::type_complexity)]
        let table: &[(&str, DefeatCause, ForceTier, &str, RecipeKind, bool, bool)] = &[
            (
                "goblin",
                MELEE,
                Routine,
                "goblin_knockback_down",
                KnockbackDown,
                false,
                false,
            ),
            (
                "goblin",
                MELEE,
                Heavy,
                "goblin_knockback_down",
                KnockbackDown,
                false,
                false,
            ),
            (
                "goblin",
                BLOCK,
                Catastrophic,
                "goblin_crushed",
                Crushed,
                false,
                false,
            ),
            (
                "goblin",
                EDGE,
                Catastrophic,
                "goblin_decapitated",
                Decapitated,
                false,
                false,
            ),
            (
                "goblin",
                BLAST_PB,
                Catastrophic,
                "goblin_exploded",
                Exploded,
                false,
                false,
            ),
            (
                "goblin",
                BLAST_RING,
                Heavy,
                "goblin_knockback_down",
                KnockbackDown,
                true,
                false,
            ),
            (
                "llama",
                EDGE,
                Catastrophic,
                "llama_decapitated",
                Decapitated,
                false,
                false,
            ),
            (
                "llama",
                BLAST_PB,
                Catastrophic,
                "llama_exploded",
                Exploded,
                false,
                false,
            ),
            (
                "llama",
                BLOCK,
                Catastrophic,
                "llama_crushed",
                Crushed,
                false,
                false,
            ),
            (
                "llama",
                MELEE,
                Routine,
                "llama_down",
                KnockbackDown,
                false,
                false,
            ),
            (
                "llama",
                MELEE,
                Heavy,
                // DEMO-01 PR B, the slam rule (owner decision 2026-11-19).
                "llama_slammed",
                Slammed,
                false,
                false,
            ),
            (
                "llama",
                BLAST_RING,
                Heavy,
                // The ladder degrades a heavy ring blast to the heavy blunt
                // recipe: the llama is thrown onto its back (the slam).
                "llama_slammed",
                Slammed,
                true,
                false,
            ),
            (
                "skeleton_mock",
                EDGE,
                Catastrophic,
                "skeleton_flat_pile",
                Crushed,
                true,
                false,
            ),
            (
                "skeleton_mock",
                BLAST_PB,
                Catastrophic,
                "skeleton_scatter",
                KnockbackDown,
                true,
                false,
            ),
            (
                "skeleton_mock",
                BLAST_RING,
                Heavy,
                "skeleton_scatter",
                KnockbackDown,
                true,
                false,
            ),
            (
                "slime_mock",
                EDGE,
                Catastrophic,
                "slime_spread",
                Crushed,
                true,
                false,
            ),
            (
                "slime_mock",
                BLAST_PB,
                Catastrophic,
                "slime_puddle",
                Fallback,
                false,
                true,
            ),
            (
                "slime_mock",
                BLAST_RING,
                Heavy,
                "slime_puddle",
                Fallback,
                false,
                true,
            ),
            (
                "nobody",
                EDGE,
                Catastrophic,
                "generic_collapse",
                Fallback,
                false,
                true,
            ),
            (
                "nobody",
                BLAST_PB,
                Catastrophic,
                "generic_collapse",
                Fallback,
                false,
                true,
            ),
            (
                "nobody",
                BLAST_RING,
                Heavy,
                "generic_collapse",
                Fallback,
                false,
                true,
            ),
            (
                "nobody",
                MELEE,
                Routine,
                "generic_collapse",
                Fallback,
                false,
                true,
            ),
        ];
        for &(species, cause, force, want, kind, degraded, fallback) in table {
            let s = DeathProfiles::builtin().select(species, cause, force);
            assert_eq!(
                (s.finish, s.kind, s.degraded, s.fallback),
                (want, kind, degraded, fallback),
                "{species} {cause:?} {force:?}"
            );
        }
    }

    #[test]
    fn no_melee_defeat_of_any_force_selects_a_decapitation_or_an_explosion() {
        let profiles = DeathProfiles::builtin();
        for species in profiles
            .species
            .iter()
            .map(|s| s.id.as_str())
            .chain(["nobody"])
        {
            for force in [
                ForceTier::Routine,
                ForceTier::Heavy,
                ForceTier::Catastrophic,
            ] {
                let s = profiles.select(species, MELEE, force);
                assert!(
                    !matches!(s.kind, RecipeKind::Decapitated | RecipeKind::Exploded),
                    "{species} {force:?}: {}",
                    s.finish
                );
            }
        }
    }

    #[test]
    fn a_species_without_a_decapitation_or_explosion_recipe_never_gets_one() {
        let profiles = DeathProfiles::builtin();
        let causes = [MELEE, BLOCK, EDGE, BLAST_PB, BLAST_RING];
        for species in &profiles.species {
            for kind in [RecipeKind::Decapitated, RecipeKind::Exploded] {
                if species.recipes.iter().any(|r| r.kind == kind) {
                    continue;
                }
                for cause in causes {
                    for force in [
                        ForceTier::Routine,
                        ForceTier::Heavy,
                        ForceTier::Catastrophic,
                    ] {
                        let s = profiles.select(&species.id, cause, force);
                        assert_ne!(s.kind, kind, "{} {cause:?} {force:?}", species.id);
                    }
                }
            }
        }
    }

    #[test]
    fn a_shear_or_blast_only_selects_its_finish_from_a_species_that_has_one() {
        let profiles = DeathProfiles::builtin();
        for (cause, kind) in [
            (EDGE, RecipeKind::Decapitated),
            (BLAST_PB, RecipeKind::Exploded),
        ] {
            let with: Vec<&str> = profiles
                .species
                .iter()
                .filter(|s| s.recipes.iter().any(|r| r.kind == kind))
                .map(|s| s.id.as_str())
                .collect();
            // BRUTE-BLOWN: the boss has a blast row (`brute_blown`) and still no shear row.
            let expected: &[&str] = if kind == RecipeKind::Exploded {
                &["goblin", "llama", "brute_boss"]
            } else {
                &["goblin", "llama"]
            };
            assert_eq!(with, expected);
            for species in with {
                let s = profiles.select(species, cause, ForceTier::Catastrophic);
                assert_eq!(s.kind, kind, "{species}");
                assert!(!s.degraded && !s.fallback);
            }
        }
    }

    #[test]
    fn force_tiers_are_ordered() {
        assert!(ForceTier::Routine < ForceTier::Heavy);
        assert!(ForceTier::Heavy < ForceTier::Catastrophic);
    }

    #[test]
    fn the_brute_boss_falls_like_a_felled_tree_or_is_crushed_under_the_rack() {
        let profiles = DeathProfiles::builtin();
        let rack = DefeatCause::DropHazard { player: 0, rack: 0 };
        let pick = |cause, force| profiles.select("brute_boss", cause, force);
        for force in [ForceTier::Routine, ForceTier::Heavy] {
            assert_eq!(pick(MELEE, force).finish, "brute_ko_timber");
        }
        let crushed = pick(rack, ForceTier::Catastrophic);
        assert_eq!(
            (crushed.finish, crushed.kind),
            ("brute_crushed", RecipeKind::Crushed)
        );
        // Melee never blows the body apart, whatever the force.
        let melee_hard = pick(MELEE, ForceTier::Catastrophic);
        assert_eq!(melee_hard.finish, "brute_ko_timber");
        assert_eq!(CauseClass::ladder(rack), [CauseClass::Crush]);
    }

    /// BBLOWN-AD1: a dynamite kill of the boss is always heavy (the sim logs `explosion(false)`, CP-Q25),
    /// so the blast recipe is `exploded`/`brute_blown` at `heavy`; a point blank blast (catastrophic) and
    /// an environmental blast (heavy) pick it too. Melee, the block and the rack keep their rows, and a
    /// blast below heavy (never produced by the sim) falls down the ladder to the blunt row.
    #[test]
    fn the_brute_boss_blast_plays_brute_blown_and_everything_else_is_unchanged() {
        use crate::env_hazard::HazardClass as H;
        for profiles in [
            DeathProfiles::builtin(),
            DeathProfiles::cf02(),
            DeathProfiles::with_trogs(true),
        ] {
            let pick = |cause, force| profiles.select("brute_boss", cause, force);
            for force in [ForceTier::Heavy, ForceTier::Catastrophic] {
                for cause in [BLAST_PB, BLAST_RING] {
                    let s = pick(cause, force);
                    assert_eq!(
                        (s.finish, s.kind, s.degraded, s.fallback),
                        ("brute_blown", RecipeKind::Exploded, false, false),
                        "{cause:?} {force:?}"
                    );
                }
            }
            let s = pick(env(H::Blast), ForceTier::Heavy);
            assert_eq!((s.finish, s.kind), ("brute_blown", RecipeKind::Exploded));
            // Below heavy the blast row does not match: the ladder falls to the blunt row.
            let s = pick(BLAST_RING, ForceTier::Routine);
            assert_eq!(s.finish, "brute_ko_timber");
            assert_eq!(s.kind, RecipeKind::KnockbackDown);
            assert!(s.degraded && !s.fallback);
            // The other rows are the same as before.
            assert_eq!(pick(MELEE, ForceTier::Heavy).finish, "brute_ko_timber");
            assert_eq!(pick(BLOCK, ForceTier::Heavy).finish, "brute_ko_timber");
            assert_eq!(
                pick(
                    DefeatCause::DropHazard { player: 0, rack: 0 },
                    ForceTier::Catastrophic
                )
                .finish,
                "brute_crushed"
            );
            assert_eq!(
                profiles.species("brute_boss").unwrap().fallback_finish,
                "brute_ko_timber"
            );
        }
    }

    // ------------------------------------------------ CF02-D overlay (Q21) ----

    /// A species' selection over every cause and force tier, for a whole-table
    /// comparison of two profile sets.
    fn rows(profiles: &DeathProfiles, species: &str) -> Vec<(String, RecipeKind, bool, bool)> {
        let causes = [MELEE, BLOCK, EDGE, BLAST_PB, BLAST_RING];
        let mut out = Vec::new();
        for cause in causes {
            for force in [
                ForceTier::Routine,
                ForceTier::Heavy,
                ForceTier::Catastrophic,
            ] {
                let s = profiles.select(species, cause, force);
                out.push((s.finish.to_string(), s.kind, s.fallback, s.degraded));
            }
        }
        out
    }

    #[test]
    fn q21_the_overlay_merges_and_only_the_goblin_row_set_changes() {
        let base = DeathProfiles::builtin();
        let merged = DeathProfiles::cf02();
        assert_eq!(merged.schema_version, SCHEMA_VERSION);
        // Every other species selects exactly as before, for every cause and force.
        for species in [
            "llama",
            "skeleton_mock",
            "slime_mock",
            "brute_boss",
            "unknown",
        ] {
            assert_eq!(rows(merged, species), rows(base, species), "{species}");
        }
        // The goblin recipe list is the overlay row in front of the global four.
        let goblin = merged.species("goblin").unwrap();
        assert_eq!(goblin.recipes.len(), 5);
        assert_eq!(
            goblin.recipes[0],
            Recipe {
                kind: RecipeKind::Slammed,
                finish: GOBLIN_SLAMMED_FINISH.into(),
                causes: vec![CauseClass::Blunt],
                min_force: ForceTier::Heavy,
            }
        );
        assert_eq!(
            goblin.recipes[1..],
            base.species("goblin").unwrap().recipes[..]
        );
    }

    /// The legacy goblin rows are pinned (see the global tests above); the
    /// overlay changes only the heavy blunt row, and routine kills keep
    /// `knockback_down`.
    #[test]
    fn q21_overlay_selection_table_for_the_goblin() {
        use ForceTier::{Catastrophic, Heavy, Routine};
        use RecipeKind::{Crushed, Decapitated, Exploded, KnockbackDown, Slammed};
        let merged = DeathProfiles::cf02();
        let base = DeathProfiles::builtin();
        // (cause, force) -> (cf02 finish, kind, degraded)
        let table: &[(DefeatCause, ForceTier, &str, RecipeKind, bool)] = &[
            (
                MELEE,
                Routine,
                "goblin_knockback_down",
                KnockbackDown,
                false,
            ),
            (MELEE, Heavy, "goblin_slammed", Slammed, false),
            (MELEE, Catastrophic, "goblin_slammed", Slammed, false),
            (BLOCK, Catastrophic, "goblin_crushed", Crushed, false),
            (EDGE, Catastrophic, "goblin_decapitated", Decapitated, false),
            (BLAST_PB, Catastrophic, "goblin_exploded", Exploded, false),
            // A heavy ring blast has no blast recipe: it degrades to a blunt
            // throw, which under the overlay is the slammed (flung) finish.
            (BLAST_RING, Heavy, "goblin_slammed", Slammed, true),
        ];
        for &(cause, force, finish, kind, degraded) in table {
            let s = merged.select("goblin", cause, force);
            assert_eq!(
                (s.finish, s.kind, s.degraded, s.fallback),
                (finish, kind, degraded, false),
                "{cause:?} {force:?}"
            );
        }
        // Everything except the heavy-or-more blunt rows equals the global table.
        for cause in [MELEE, BLOCK, EDGE, BLAST_PB, BLAST_RING] {
            for force in [Routine, Heavy, Catastrophic] {
                let blunt_heavy = CauseClass::ladder(cause).contains(&CauseClass::Blunt)
                    && force >= Heavy
                    && base.select("goblin", cause, force).kind == KnockbackDown;
                if !blunt_heavy {
                    assert_eq!(
                        merged.select("goblin", cause, force),
                        base.select("goblin", cause, force),
                        "{cause:?} {force:?}"
                    );
                }
            }
        }
        // The global profile is untouched: a heavy kick is still a knockback.
        assert_eq!(
            base.select("goblin", MELEE, Heavy).finish,
            "goblin_knockback_down"
        );
    }

    #[test]
    fn q36_a_bad_overlay_is_rejected_not_half_read() {
        let base = DeathProfiles::builtin();
        let ok = r#"{"schema_version":2,"species":[{"id":"goblin","recipes_first":[
            {"kind":"slammed","finish":"goblin_slammed","causes":["blunt"],"min_force":"heavy"}]}]}"#;
        assert!(base.with_overlay(ok).is_ok());
        let cases = [
            (
                ok.replace("\"schema_version\":2", "\"schema_version\":1"),
                "schema_version",
            ),
            (
                ok.replace("\"id\":\"goblin\"", "\"id\":\"no_such\""),
                "not in the profiles",
            ),
            (
                r#"{"schema_version":2,"species":[{"id":"goblin","recipes_first":[]}]}"#.into(),
                "no recipe",
            ),
            (ok.replace("\"blunt\"", "\"shear\""), "other than"),
            (
                ok.replace("\"min_force\"", "\"mystery\":1,\"min_force\""),
                "mystery",
            ),
            ("not json".into(), "expected"),
        ];
        for (text, needle) in cases {
            let err = base.with_overlay(&text).expect_err(&text);
            assert!(err.contains(needle), "{err:?} should mention {needle:?}");
        }
    }

    #[test]
    fn q21_the_slammed_pose_comes_from_the_same_tick_events() {
        let hit = |move_id, target| CombatEvent::Hit {
            tick: 9,
            move_id,
            instance: 1,
            target,
            damage: 1,
            health_left: 0,
            hit_stop: 0,
        };
        let wall = |goblin| CombatEvent::WallSlam {
            tick: 9,
            launch: 1,
            goblin,
            instigator: Some(0),
        };
        assert_eq!(slam_pose_for(&[], 0), SlamPose::Flung);
        assert_eq!(
            slam_pose_for(&[hit(MoveId::PushKick, 0)], 0),
            SlamPose::Flung
        );
        assert_eq!(
            slam_pose_for(&[hit(MoveId::Stomp, 0)], 0),
            SlamPose::Stomped
        );
        assert_eq!(
            slam_pose_for(&[hit(MoveId::DiveStomp, 0)], 0),
            SlamPose::Stomped
        );
        assert_eq!(slam_pose_for(&[wall(0)], 0), SlamPose::WallCrumple);
        // The wall wins over an earlier stomp of the same tick; another target
        // never counts.
        assert_eq!(
            slam_pose_for(&[hit(MoveId::Stomp, 0), wall(0)], 0),
            SlamPose::WallCrumple
        );
        assert_eq!(
            slam_pose_for(&[hit(MoveId::Stomp, 1), wall(1)], 0),
            SlamPose::Flung
        );
        assert_eq!(
            SlamPose::ALL.map(SlamPose::name),
            ["stomped", "wall_crumple", "flung"]
        );
    }

    #[test]
    fn trog_the_troglodyte_overlay_adds_three_profiles_and_leaves_the_sources_alone() {
        for cf02 in [false, true] {
            let base = if cf02 {
                DeathProfiles::cf02()
            } else {
                DeathProfiles::builtin()
            };
            let merged = DeathProfiles::with_trogs(cf02);
            assert_eq!(merged.species.len(), base.species.len() + 3);
            assert_eq!(merged.generic_fallback_finish, base.generic_fallback_finish);
            for kind in ["pygmy", "basher", "virtuoso"] {
                let id = format!("trog_{kind}");
                let profile = merged.species(&id).expect("a profile per kind");
                assert_eq!(profile.body_material, BodyMaterial::Organic);
                assert_eq!(profile.fallback_finish, format!("{id}_down"));
                let pick = |cause, force| {
                    let s = merged.select(&id, cause, force);
                    (s.finish.to_string(), s.kind, s.fallback, s.degraded)
                };
                // A point blank blast explodes it; a jab, a kick and a ring blast keep the down frames.
                assert_eq!(
                    pick(BLAST_PB, ForceTier::Catastrophic),
                    (format!("{id}_exploded"), RecipeKind::Exploded, false, false)
                );
                for (cause, force, degraded) in [
                    (MELEE, ForceTier::Routine, false),
                    (MELEE, ForceTier::Heavy, false),
                    (BLAST_RING, ForceTier::Heavy, true),
                ] {
                    assert_eq!(
                        pick(cause, force),
                        (
                            format!("{id}_down"),
                            RecipeKind::KnockbackDown,
                            false,
                            degraded
                        ),
                        "{id} {cause:?} {force:?}"
                    );
                }
                // No troglodyte room has a crush or a shear: those take the fallback, never a head or a block.
                for cause in [BLOCK, EDGE] {
                    let (finish, ..) = pick(cause, ForceTier::Catastrophic);
                    assert_eq!(finish, format!("{id}_down"), "{id} {cause:?}");
                }
            }
            // The source profiles are what they were: no troglodyte row in either.
            assert!(base.species("trog_basher").is_none());
        }
    }
}
