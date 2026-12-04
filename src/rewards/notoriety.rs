//! EXT-3 (REW-06): the domain-owned notoriety of the sponsors, Bevy-free.
//!
//! **No numeric audience (EXT-Q23).** Nothing here reads `AudienceState`,
//! `AudienceView`, `HudRuntime`, a rendered viewer count or `CineAdapter`.
//! Notoriety is counted from the facts the spectacle evaluator already produced
//! ([`SpectacleFact`], after its dedupe and damping) plus two authored story
//! feats, so a scripted audience spike of any size changes nothing.
//!
//! **The counting rule (EXT-Q24).** A fact counts one point for its **actor** when
//! all of these hold: its category is not a plain defeat; its points after damping
//! are above 0; its source is a **human**; the broadcast is live in the room (the
//! caller checks it: the room comes after the corral); and fewer than
//! `counted_per_target_per_scope` facts on the same target in the same scope have
//! already counted. A companion-driven actor never earns a point, and its human
//! helper earns none from it either (the REW-Q10 answer is the owner's). Credit
//! is keyed by [`HeroId`], never by a pad slot, so a swap or a 2P pad permutation
//! cannot move it.
//!
//! **Feats (EXT-Q25).** Two authored story events count `feat_weight` points for
//! the credited hero, once per floor each. An anticipation cue, a viewer spike, a
//! hero defeat, a hurt or a comic accident counts nothing.
//!
//! The state is floor-scoped, carried in the reward snapshot and rolled back to
//! the room's entry state by a restart (EXT-Q26).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::party::HeroId;
use crate::rewards::events::{ScopeId, SourceAuthority, SpectacleFact};
use crate::rewards::sponsor::NotorietyTuning;
use crate::rewards::{CATEGORY_COUNT, StyleCategory};

/// The most points a hero's notoriety holds (a bound on the carry; far above
/// every milestone).
pub const MAX_POINTS: u16 = 4_000;

/// One hero's notoriety on the floor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeroNotoriety {
    /// Counted facts plus feat weights.
    pub points: u16,
    /// The distinct counted categories, a bit per [`StyleCategory::index`]. The
    /// plain defeat bit (bit 0) is never set.
    pub categories: u8,
    /// The milestones this hero crossed, a bit per milestone row.
    pub crossed: u8,
}

impl HeroNotoriety {
    /// The number of distinct counted categories.
    pub const fn category_count(&self) -> u8 {
        self.categories.count_ones() as u8
    }

    /// Whether `milestone` (a row index) was already crossed.
    pub const fn has_crossed(&self, milestone: usize) -> bool {
        self.crossed & (1 << milestone) != 0
    }
}

/// The floor's notoriety: one record per hero (`[Carl, Donut]`) and the feats
/// already counted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notoriety {
    pub heroes: [HeroNotoriety; 2],
    /// The feats counted, a bit per feat row.
    pub feats: u8,
}

/// What the per-target counts of a scope are keyed by.
pub type TargetCounts = BTreeMap<(ScopeId, u32), u8>;

impl Notoriety {
    /// Nothing counted.
    pub const fn fresh() -> Self {
        Self {
            heroes: [HeroNotoriety {
                points: 0,
                categories: 0,
                crossed: 0,
            }; 2],
            feats: 0,
        }
    }

    pub const fn is_fresh(&self) -> bool {
        self.feats == 0
            && self.heroes[0].points == 0
            && self.heroes[0].categories == 0
            && self.heroes[0].crossed == 0
            && self.heroes[1].points == 0
            && self.heroes[1].categories == 0
            && self.heroes[1].crossed == 0
    }

    pub fn hero(&self, hero: HeroId) -> &HeroNotoriety {
        &self.heroes[hero.index()]
    }

    /// The points of both heroes (a feat is credited to one of them).
    pub fn total_points(&self) -> u32 {
        self.heroes.iter().map(|h| u32::from(h.points)).sum()
    }

    /// Count one scored fact (see the module docs). `broadcast_live` is the
    /// caller's reading of the story gate. Returns whether it counted.
    pub fn count_fact(
        &mut self,
        fact: &SpectacleFact,
        broadcast_live: bool,
        tuning: &NotorietyTuning,
        per_target: &mut TargetCounts,
    ) -> bool {
        if !broadcast_live
            || fact.category == StyleCategory::PlainDefeat
            || fact.awarded_points == 0
            || fact.source != SourceAuthority::Human
        {
            return false;
        }
        let seen = per_target.entry((fact.scope, fact.target)).or_insert(0);
        if *seen >= tuning.counted_per_target_per_scope {
            return false;
        }
        *seen += 1;
        let hero = &mut self.heroes[fact.actor.index()];
        hero.points = hero.points.saturating_add(1).min(MAX_POINTS);
        hero.categories |= 1 << fact.category.index();
        true
    }

    /// Count the feat `feat` (a row index) for `hero`, once per floor. Returns
    /// whether it counted.
    pub fn count_feat(
        &mut self,
        feat: usize,
        hero: HeroId,
        source: SourceAuthority,
        broadcast_live: bool,
        tuning: &NotorietyTuning,
    ) -> bool {
        if !broadcast_live || source != SourceAuthority::Human || self.feats & (1 << feat) != 0 {
            return false;
        }
        self.feats |= 1 << feat;
        let hero = &mut self.heroes[hero.index()];
        hero.points = hero
            .points
            .saturating_add(u16::from(tuning.feat_weight))
            .min(MAX_POINTS);
        true
    }

    /// Whether `hero` meets the thresholds of a milestone.
    pub fn meets(&self, hero: HeroId, points: u16, categories: u8) -> bool {
        let h = self.hero(hero);
        h.points >= points && h.category_count() >= categories
    }

    /// A deterministic fold of the state, for the reward digest.
    pub fn mix_into(&self, mix: &mut impl FnMut(u64)) {
        for hero in &self.heroes {
            mix(u64::from(hero.points));
            mix(u64::from(hero.categories));
            mix(u64::from(hero.crossed));
        }
        mix(u64::from(self.feats));
    }
}

/// Every category bit a hero can have (everything but the plain defeat).
pub const COUNTED_CATEGORY_MASK: u8 = ((1u16 << CATEGORY_COUNT) - 2) as u8;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rewards::RewardsTuning;
    use crate::rewards::events::EventId;

    fn tuning() -> &'static NotorietyTuning {
        &RewardsTuning::active().sponsors.notoriety
    }

    fn fact(
        category: StyleCategory,
        target: u32,
        actor: HeroId,
        source: SourceAuthority,
        points: u16,
        scope: u32,
    ) -> SpectacleFact {
        SpectacleFact {
            id: EventId {
                attempt: 0,
                tick: 1,
                ordinal: 0,
            },
            scope: ScopeId {
                attempt: 0,
                segment: scope,
            },
            category,
            target,
            actor,
            helper: None,
            helper_source: None,
            source,
            base_points: 100,
            awarded_points: points,
            helper_points: 0,
        }
    }

    fn human(category: StyleCategory, target: u32, actor: HeroId) -> SpectacleFact {
        fact(category, target, actor, SourceAuthority::Human, 100, 0)
    }

    #[test]
    fn a_counted_fact_gives_the_actor_one_point_and_its_category() {
        let mut n = Notoriety::fresh();
        let mut seen = TargetCounts::new();
        assert!(n.count_fact(
            &human(StyleCategory::WallImpact, 5, HeroId::Carl),
            true,
            tuning(),
            &mut seen
        ));
        assert_eq!(n.hero(HeroId::Carl).points, 1);
        assert_eq!(n.hero(HeroId::Carl).categories, 1 << 3);
        assert_eq!(n.hero(HeroId::Donut).points, 0);
        assert_eq!(n.total_points(), 1);
    }

    #[test]
    fn a_plain_defeat_a_zero_award_and_a_dark_broadcast_count_nothing() {
        let mut n = Notoriety::fresh();
        let mut seen = TargetCounts::new();
        assert!(!n.count_fact(
            &human(StyleCategory::PlainDefeat, 1, HeroId::Carl),
            true,
            tuning(),
            &mut seen
        ));
        assert!(!n.count_fact(
            &fact(
                StyleCategory::WallImpact,
                1,
                HeroId::Carl,
                SourceAuthority::Human,
                0,
                0
            ),
            true,
            tuning(),
            &mut seen
        ));
        assert!(!n.count_fact(
            &human(StyleCategory::WallImpact, 1, HeroId::Carl),
            false,
            tuning(),
            &mut seen
        ));
        assert!(n.is_fresh() && seen.is_empty());
    }

    #[test]
    fn a_companion_fact_counts_for_nobody_not_even_the_human_helper() {
        let mut n = Notoriety::fresh();
        let mut seen = TargetCounts::new();
        let mut f = fact(
            StyleCategory::HeroSetup,
            3,
            HeroId::Donut,
            SourceAuthority::Companion,
            140,
            0,
        );
        f.helper = Some(HeroId::Carl);
        f.helper_points = 70;
        assert!(!n.count_fact(&f, true, tuning(), &mut seen));
        assert!(n.is_fresh());
    }

    #[test]
    fn at_most_two_facts_per_target_per_scope_count() {
        let mut n = Notoriety::fresh();
        let mut seen = TargetCounts::new();
        let cats = [
            StyleCategory::ChainedImpact,
            StyleCategory::BodyContact,
            StyleCategory::WallImpact,
        ];
        let counted: Vec<bool> = cats
            .iter()
            .map(|c| n.count_fact(&human(*c, 9, HeroId::Carl), true, tuning(), &mut seen))
            .collect();
        assert_eq!(counted, vec![true, true, false]);
        assert_eq!(n.hero(HeroId::Carl).points, 2);
        // The same target in the next scope starts again.
        let next = fact(
            StyleCategory::WallImpact,
            9,
            HeroId::Carl,
            SourceAuthority::Human,
            100,
            1,
        );
        assert!(n.count_fact(&next, true, tuning(), &mut seen));
    }

    #[test]
    fn a_feat_counts_its_weight_once_per_floor() {
        let mut n = Notoriety::fresh();
        let t = tuning();
        assert!(n.count_feat(0, HeroId::Carl, SourceAuthority::Human, true, t));
        assert_eq!(n.hero(HeroId::Carl).points, u16::from(t.feat_weight));
        assert!(!n.count_feat(0, HeroId::Donut, SourceAuthority::Human, true, t));
        assert!(n.count_feat(1, HeroId::Donut, SourceAuthority::Human, true, t));
        assert!(!n.count_feat(1, HeroId::Donut, SourceAuthority::Companion, true, t));
        let mut fresh = Notoriety::fresh();
        assert!(!fresh.count_feat(0, HeroId::Carl, SourceAuthority::Companion, true, t));
        assert!(!fresh.count_feat(0, HeroId::Carl, SourceAuthority::Human, false, t));
        assert!(fresh.is_fresh());
    }

    #[test]
    fn the_masks_never_carry_the_plain_defeat_bit() {
        assert_eq!(COUNTED_CATEGORY_MASK & 1, 0);
        assert_eq!(
            COUNTED_CATEGORY_MASK.count_ones() as usize,
            CATEGORY_COUNT - 1
        );
    }
}
