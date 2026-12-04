//! REW-09A: the AUTOPLAY view of the rewards.
//!
//! Two separate things, kept apart on purpose (the AUTOPLAY rule: a policy
//! reads the player's view and never the diagnostics):
//!
//! - [`RewardObservationV1`] is the **non-privileged** reward observation: what a
//!   player knows from the screen and the rules. The screen shows the small HUD
//!   momentum chip (REW-AD-CUE: `KICK BOOST X2`, `POUNCE BOOST`, with a brief
//!   flash when it starts) under the buffed hero's plate, so whether each hero's
//!   buff is live and how many uses it has left are visible. The share of the 8 s
//!   window left is **not** drawn: it is known from the rules (the window is 8 s)
//!   and from memory of when the chip appeared. It carries **no** points, no
//!   category, no cooldown, no scope or receipt: those are hidden bookkeeping.
//!   It is appended next to `ObservationV1`/`V2` and changes neither schema, so
//!   every pinned observation hash is untouched. With the rewards off it is all
//!   zeros (no chip is drawn).
//! - [`RewardDiagnostics`] is the **privileged** side (scores, scopes, counters,
//!   digests) for the report and the replay header. A policy never receives it.
//!
//! Reward grants are not an objective of any policy here: no reward profile reads
//! either struct (REW-09A: "reward-grant events are not an RL exploit objective").

use crate::combat_scene::CombatState;
use crate::party::HeroId;
use crate::rewards::momentum::MomentumStats;
use crate::rewards::runtime::{LaunchStats, StyleStats};

/// Schema version of [`RewardObservationV1`].
pub const REWARD_OBSERVATION_VERSION: u32 = 1;

/// The observation fields per hero, in order.
pub const REWARD_OBS_FIELDS: [&str; 3] = ["live", "charges", "time_left"];

/// The most uses a buff can carry (the observation's `charges` divisor).
const MAX_CHARGES: f32 = 2.0;

/// What a player knows of the momentum buffs (the HUD chip and the 8 s rule).
/// Every value is in `0..=1`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RewardObservationV1 {
    /// `[live, charges / 2, time_left / window]` of the seat hero.
    pub own: [f32; 3],
    /// The same for the other hero (a buff cue is visible on either hero).
    pub ally: [f32; 3],
}

impl RewardObservationV1 {
    pub const VERSION: u32 = REWARD_OBSERVATION_VERSION;

    /// The observation as raw bits, for exact comparison.
    pub fn to_bits(&self) -> Vec<u32> {
        self.own
            .iter()
            .chain(self.ally.iter())
            .map(|v| v.to_bits())
            .collect()
    }

    pub fn own_live(&self) -> bool {
        self.own[0] > 0.0
    }
}

/// The non-privileged reward observation of `seat` at `tick` (the number the
/// scene reports after the next step, as the combat queries use it). It reads
/// the momentum buffs only: no evaluator, no scope, no score.
pub fn observe_rewards(combat: &CombatState, tick: u64, seat: HeroId) -> RewardObservationV1 {
    let Some(rewards) = combat.rewards() else {
        return RewardObservationV1::default();
    };
    let momentum = rewards.momentum();
    let window = f32::from(momentum.tuning().window_ticks);
    let of = |hero: HeroId| {
        let charges = momentum.charges(hero, tick);
        if charges == 0 {
            return [0.0; 3];
        }
        [
            1.0,
            (f32::from(charges) / MAX_CHARGES).min(1.0),
            (momentum.ticks_left(hero, tick) as f32 / window).min(1.0),
        ]
    };
    RewardObservationV1 {
        own: of(seat),
        ally: of(seat.other()),
    }
}

/// The privileged reward diagnostics of a run (never a policy input).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewardDiagnostics {
    pub rules_version: u32,
    pub momentum_rules_version: u32,
    pub tuning_hash: u64,
    pub attempt: u32,
    /// The weighted threshold points of Carl and Donut in the current scope.
    pub points: [u32; 2],
    /// The distinct meaningful categories each hero scored this scope.
    pub categories: [u8; 2],
    pub granted: [bool; 2],
    pub style: StyleStats,
    pub momentum: MomentumStats,
    /// Carl's kick launches of a living goblin without and with the buff.
    pub plain_launches: LaunchStats,
    pub buffed_launches: LaunchStats,
    pub digest: u64,
}

/// The diagnostics of `combat`, `None` while the rewards are off.
pub fn reward_diagnostics(combat: &CombatState) -> Option<RewardDiagnostics> {
    let rewards = combat.rewards()?;
    let eval = rewards.evaluator();
    let hero = |h: HeroId| {
        (
            eval.weighted_points(h),
            eval.category_count(h),
            eval.is_granted(h),
        )
    };
    let (cp, cc, cg) = hero(HeroId::Carl);
    let (dp, dc, dg) = hero(HeroId::Donut);
    Some(RewardDiagnostics {
        rules_version: crate::rewards::REWARD_RULES_VERSION,
        momentum_rules_version: crate::rewards::momentum::MOMENTUM_RULES_VERSION,
        tuning_hash: crate::rewards::TUNING_HASH,
        attempt: eval.attempt(),
        points: [cp, dp],
        categories: [cc, dc],
        granted: [cg, dg],
        style: rewards.style_stats(),
        momentum: rewards.momentum_stats(),
        plain_launches: rewards.plain_launches(),
        buffed_launches: rewards.buffed_launches(),
        digest: rewards.digest(),
    })
}

/// The version of the [`diag_line`] format.
pub const DIAG_LINE_VERSION: u32 = 1;

/// REW-09B: the privileged counters of a run as one `REWARD_DIAG v1 key=value ...` line, printed by
/// `floor01_scene --headless-floor01-smoke --rewards-profile ID` for the tuning harness. Every value is
/// an integer; the key order is fixed, so two runs of one commit print the same bytes.
pub fn diag_line(diag: &RewardDiagnostics) -> String {
    let (s, m) = (&diag.style, &diag.momentum);
    let (p, b) = (&diag.plain_launches, &diag.buffed_launches);
    format!(
        "REWARD_DIAG v{DIAG_LINE_VERSION} facts={} eligible={} scopes={} duplicate_payouts={} rejected={} suppressed_cooldown={} grants={} refreshed={} refused_cap={} expired_unused={} kicks_spent={} holds_spent={} hold_ticks_added={} plain_launches={} plain_slams={} plain_contacts={} buffed_launches={} buffed_slams={} buffed_contacts={}",
        s.facts,
        s.eligible,
        s.scopes,
        s.duplicate_payouts,
        s.rejected,
        s.suppressed_cooldown,
        m.grants,
        m.refreshed,
        m.refused_cap,
        m.expired_unused,
        m.kicks_spent,
        m.holds_spent,
        m.hold_ticks_added,
        p.launches,
        p.wall_slams,
        p.body_contacts,
        b.launches,
        b.wall_slams,
        b.body_contacts,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cf02_fixtures::find_party_fixture;
    use crate::party_scene::PartyFixtureSim;

    fn sim(rewards: bool) -> PartyFixtureSim {
        let fixture = find_party_fixture("cf02_jab_over_lying").unwrap();
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let kit =
            crate::env_kit::EnvKit::load(&root, "assets/levels/floor01/corridor_abc_sample.json")
                .unwrap();
        let mut sim = PartyFixtureSim::new(&kit, 360, fixture).unwrap();
        if rewards {
            sim.combat.enable_rewards();
        }
        sim
    }

    #[test]
    fn rewards_off_has_no_cue_and_no_diagnostics() {
        let sim = sim(false);
        assert_eq!(
            observe_rewards(&sim.combat, 1, HeroId::Carl),
            RewardObservationV1::default()
        );
        assert!(reward_diagnostics(&sim.combat).is_none());
    }

    #[test]
    fn the_observation_shows_a_live_buff_and_nothing_else() {
        let mut sim = sim(true);
        let quiet = observe_rewards(&sim.combat, 1, HeroId::Carl);
        assert_eq!(quiet, RewardObservationV1::default());
        sim.combat.probe_grant_momentum(HeroId::Carl, 0);
        let seen = observe_rewards(&sim.combat, 1, HeroId::Carl);
        assert!(seen.own_live());
        assert_eq!(seen.own[1], 1.0, "both charges");
        assert!(seen.own[2] > 0.99, "the window has just opened");
        assert_eq!(seen.ally, [0.0; 3], "Donut has no buff");
        // From Donut's seat the same buff is the ally's.
        let donut_seat = observe_rewards(&sim.combat, 1, HeroId::Donut);
        assert_eq!(donut_seat.own, [0.0; 3]);
        assert_eq!(donut_seat.ally, seen.own);
        // The window shows up as time left, and 8 s later the cue is gone.
        let late = observe_rewards(&sim.combat, 479, HeroId::Carl);
        assert!(late.own[2] < 0.01 && late.own_live());
        assert_eq!(
            observe_rewards(&sim.combat, 480, HeroId::Carl),
            RewardObservationV1::default()
        );
        // Every value is a fraction of a window or of the charges.
        for v in seen.own.iter().chain(seen.ally.iter()) {
            assert!((0.0..=1.0).contains(v));
        }
    }

    #[test]
    fn the_diag_line_is_versioned_ordered_and_all_integers() {
        let sim = sim(true);
        let line = diag_line(&reward_diagnostics(&sim.combat).expect("rewards on"));
        assert!(line.starts_with("REWARD_DIAG v1 facts=0 eligible=0 scopes="));
        let keys: Vec<&str> = line
            .split(' ')
            .skip(2)
            .map(|kv| kv.split_once('=').expect("key=value").0)
            .collect();
        assert_eq!(keys.len(), 19);
        assert_eq!(keys[3], "duplicate_payouts");
        assert_eq!(keys[18], "buffed_contacts");
        assert!(
            line.split(' ')
                .skip(2)
                .all(|kv| kv.split_once('=').unwrap().1.parse::<u32>().is_ok())
        );
    }

    #[test]
    fn the_diagnostics_carry_the_privileged_side() {
        let sim = sim(true);
        let diag = reward_diagnostics(&sim.combat).expect("rewards on");
        assert_eq!(diag.rules_version, crate::rewards::REWARD_RULES_VERSION);
        assert_eq!(diag.tuning_hash, crate::rewards::TUNING_HASH);
        assert_eq!(diag.points, [0, 0]);
        assert_eq!(diag.momentum, MomentumStats::default());
    }

    /// The structural guarantee of the AUTOPLAY rule: the player-view function
    /// names no privileged reward accessor.
    #[test]
    fn the_player_view_reads_no_privileged_identifier() {
        let source = include_str!("rewards.rs");
        let start = source.find("pub fn observe_rewards").unwrap();
        let end = source[start..].find("\n}\n").unwrap() + start;
        let body = &source[start..end];
        for forbidden in [
            "evaluator",
            "weighted_points",
            "category_count",
            "is_granted",
            "style_stats",
            "digest",
            "attempt",
            "launches",
        ] {
            assert!(
                !body.contains(forbidden),
                "observe_rewards must not read `{forbidden}`"
            );
        }
    }
}
