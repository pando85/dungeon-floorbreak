//! REW-02: the two momentum effects and their pure state.
//!
//! A momentum **eligibility** (REW-01) grants the eligible hero a short buff.
//! This module owns the buff state and the numbers; the scene adapter
//! (`combat_scene`) applies them where a kick or a pounce lands, and nothing
//! here reads a controller slot, a pad or a presentation fact.
//!
//! - `RM-CARL-01`: Carl's next [`CarlKickTuning::charges`] **landed eligible
//!   kicks** inside [`MomentumTuning::window_ticks`] launch a living goblin with
//!   `impulse_bonus_pct` percent more horizontal impulse, never beyond
//!   [`CarlKickTuning::launch_vx_cap_px_s`]. It adds **no damage**: any extra
//!   wall slam or body contact is an indirect outcome that REW-09A counts.
//! - `RM-DONUT-01`: Donut's next pounce that starts the Q38 hold adds
//!   `hold_bonus_ticks` hold ticks, never beyond `hold_cap_ticks` in total.
//!
//! Rules of the state ([`MomentumState`]):
//! - The buff belongs to a [`HeroId`], never to a pad slot or to whoever
//!   currently drives the hero, so a swap, a 2P pad permutation or a companion
//!   takeover cannot move it, clone it or pay it twice.
//! - **EXT-AD-DRIVER:** a hero the companion drives when its chain completes is not granted (the
//!   runtime drops that eligibility before it reaches this state and counts it in its diagnostics).
//!   The chain's credit stays factual (the evaluator keeps its points and its once-per-scope
//!   eligibility), but the buff is for a human-driven hero: it enforces the "an AI-only chain never
//!   satisfies the momentum threshold" rule for a mid-chain swap too.
//! - A grant never stacks: a second grant while a buff is live only refreshes
//!   the charges and the window, and a scope grants at most
//!   `grants_per_scope_per_hero` times per hero (the evaluator already allows
//!   one eligibility per hero per scope; this cap is the second lock).
//! - A buff ends by use, by the tick window, or at **any scope boundary**: a
//!   `Restart`, a `Respawn`, a room relaunch or `BossEngaged` (REW-AD-BOSS: the
//!   design doc says it ends on an encounter boundary, and it outranks the work
//!   order; a retry never carries a buff, so a retry cannot pay twice). The
//!   buff spends only on a living goblin the adapter reports, never on a boss,
//!   and its impulse stays under the cap.
//! - A kick that does not launch a living goblin (a defeating kick, a hit on a
//!   goblin in a committed swing, a boss, a llama) is not a landed eligible
//!   kick and costs no charge: the adapter calls [`MomentumState::spend_kick`]
//!   only after the launch really changed.
//!
//! No float outside the one impulse helper, no wall clock, no RNG.

use serde::Deserialize;

use crate::combat::MoveId;
use crate::party::HeroId;
use crate::rewards::events::{RewardRecord, ScopeCause};
use crate::rewards::snapshot::BuffSnapshot;

/// The version of the momentum rules (printed in `REWARD_STATE`). Changing how
/// a buff is granted, spent or expires, not just a number, bumps it.
pub const MOMENTUM_RULES_VERSION: u32 = 1;

/// The longest buff window the validator accepts: 8 s at 60 Hz.
pub const MAX_WINDOW_TICKS: u16 = 480;
/// The largest impulse bonus the validator accepts, in percent.
pub const MAX_IMPULSE_BONUS_PCT: u8 = 25;
/// The most hold ticks one pounce may add (the spec's "at most six").
pub const MAX_HOLD_BONUS_TICKS: u8 = 6;

/// A kick that the momentum may buff: the move ids of the data list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KickMove {
    PushKick,
    FollowKick,
    AirKick,
}

impl KickMove {
    /// The combat move this row names.
    pub const fn move_id(self) -> MoveId {
        match self {
            Self::PushKick => MoveId::PushKick,
            Self::FollowKick => MoveId::FollowKick,
            Self::AirKick => MoveId::AirKick,
        }
    }
}

/// One row of the eligible-kick list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EligibleKick {
    pub move_id: KickMove,
    /// The move exists only under `cf02_rules` (REW-Q4): without them the row
    /// is inert even if a stream names it.
    pub cf02_only: bool,
}

/// `momentum.carl_kick`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarlKickTuning {
    /// The extra horizontal impulse of a buffed launch, percent.
    pub impulse_bonus_pct: u8,
    /// How many landed eligible kicks one grant buffs.
    pub charges: u8,
    /// The launch-impulse cap, px/s: a buffed launch never exceeds it (and is
    /// never lowered below its own base). Below the world's knockback maximum.
    pub launch_vx_cap_px_s: u16,
    pub eligible_moves: Vec<EligibleKick>,
}

/// `momentum.donut_pounce`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DonutPounceTuning {
    /// The hold ticks one buffed pounce adds on top of the Q38 hold.
    pub hold_bonus_ticks: u8,
    /// How many pounces one grant buffs (the spec: one).
    pub charges: u8,
    /// The most hold ticks a goblin may carry after the bonus.
    pub hold_cap_ticks: u8,
}

/// The `momentum` block of `rewards_v0.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MomentumTuning {
    /// The buff lasts this many sim ticks from the grant (at most 480 = 8 s).
    pub window_ticks: u16,
    /// The most grants one hero can get in one scope.
    pub grants_per_scope_per_hero: u8,
    pub carl_kick: CarlKickTuning,
    pub donut_pounce: DonutPounceTuning,
}

impl MomentumTuning {
    /// The validation of the block; `Err((field, reason))` names the knob.
    pub fn validate(&self) -> Result<(), (&'static str, &'static str)> {
        if self.window_ticks == 0 || self.window_ticks > MAX_WINDOW_TICKS {
            return Err(("momentum.window_ticks", "between 1 and 480 (8 s)"));
        }
        if self.grants_per_scope_per_hero == 0 || self.grants_per_scope_per_hero > 2 {
            return Err(("momentum.grants_per_scope_per_hero", "1 or 2"));
        }
        let carl = &self.carl_kick;
        if carl.impulse_bonus_pct == 0 || carl.impulse_bonus_pct > MAX_IMPULSE_BONUS_PCT {
            return Err(("momentum.carl_kick.impulse_bonus_pct", "between 1 and 25"));
        }
        if carl.charges == 0 || carl.charges > 2 {
            return Err(("momentum.carl_kick.charges", "1 or 2 (the next two kicks)"));
        }
        if carl.launch_vx_cap_px_s == 0
            || f32::from(carl.launch_vx_cap_px_s) > crate::feel::KNOCK_VX_MAX
        {
            return Err((
                "momentum.carl_kick.launch_vx_cap_px_s",
                "above 0 and at most the world knockback maximum",
            ));
        }
        if carl.eligible_moves.is_empty() {
            return Err((
                "momentum.carl_kick.eligible_moves",
                "at least one eligible kick",
            ));
        }
        for (i, row) in carl.eligible_moves.iter().enumerate() {
            if carl.eligible_moves[..i]
                .iter()
                .any(|other| other.move_id == row.move_id)
            {
                return Err(("momentum.carl_kick.eligible_moves", "no duplicate move"));
            }
        }
        let donut = &self.donut_pounce;
        if donut.hold_bonus_ticks == 0 || donut.hold_bonus_ticks > MAX_HOLD_BONUS_TICKS {
            return Err((
                "momentum.donut_pounce.hold_bonus_ticks",
                "between 1 and 6 (one pounce adds at most six)",
            ));
        }
        if donut.charges != 1 {
            return Err(("momentum.donut_pounce.charges", "exactly 1 (one pounce)"));
        }
        if donut.hold_cap_ticks < donut.hold_bonus_ticks || donut.hold_cap_ticks > 60 {
            return Err((
                "momentum.donut_pounce.hold_cap_ticks",
                "at least the bonus and at most 60",
            ));
        }
        Ok(())
    }

    /// Whether `move_id` is a buffed kick given whether the run has
    /// `cf02_rules`.
    pub fn kick_eligible(&self, move_id: MoveId, cf02_rules: bool) -> bool {
        self.carl_kick
            .eligible_moves
            .iter()
            .any(|row| row.move_id.move_id() == move_id && (cf02_rules || !row.cf02_only))
    }
}

/// The scaled launch impulse: `base` (a magnitude, px/s) plus `pct` percent,
/// never above `cap` and never below `base`. The one float of the module, a
/// pure function of three numbers.
pub fn boosted_launch_vx(base: f32, pct: u8, cap: f32) -> f32 {
    let boosted = base * (100.0 + f32::from(pct)) / 100.0;
    boosted.min(cap).max(base)
}

/// The live buff of one hero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct HeroBuff {
    /// Landed buffed uses left (0 = no buff).
    charges: u8,
    /// The sim tick the buff ends at (exclusive): live while `tick < until`.
    until: u64,
}

/// What the scene adapter applies to one landed kick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KickBoost {
    pub pct: u8,
    pub cap_px_s: f32,
}

/// What the scene adapter applies to one pounce hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoldBoost {
    pub bonus_ticks: u8,
    pub cap_ticks: u8,
}

/// The counters of a run (diagnostics and the REW-09A report; never an input).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MomentumStats {
    /// Grants that created or refreshed a buff.
    pub grants: u32,
    /// Grants of a hero past `grants_per_scope_per_hero` (refused).
    pub refused_cap: u32,
    /// Grants made while the hero already had a live buff (a refresh, not a
    /// stack).
    pub refreshed: u32,
    /// Buffs that ended unspent (the window or a boundary).
    pub expired_unused: u32,
    pub kicks_spent: u32,
    pub holds_spent: u32,
    /// The hold ticks actually added.
    pub hold_ticks_added: u32,
}

/// The momentum state of the two heroes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MomentumState {
    tuning: MomentumTuning,
    heroes: [HeroBuff; 2],
    /// Grants per hero in the current scope.
    scope_grants: [u8; 2],
    stats: MomentumStats,
}

impl MomentumState {
    pub fn new(tuning: MomentumTuning) -> Self {
        Self {
            tuning,
            heroes: [HeroBuff::default(); 2],
            scope_grants: [0; 2],
            stats: MomentumStats::default(),
        }
    }

    pub fn tuning(&self) -> &MomentumTuning {
        &self.tuning
    }

    pub const fn stats(&self) -> MomentumStats {
        self.stats
    }

    /// React to the records the evaluator produced for one input: a scope
    /// boundary resets the grant caps (and clears the buffs of a restart, a
    /// respawn or a relaunch), an eligibility grants. `tick` is the tick of the
    /// input, in the same attempt-local numbering as the scene's.
    pub fn on_records(&mut self, tick: u64, records: &[RewardRecord]) {
        for record in records {
            match *record {
                RewardRecord::ScopeStarted { cause, .. } => self.on_scope(cause),
                RewardRecord::Eligible(eligible) => self.grant(eligible.hero, tick),
                _ => {}
            }
        }
    }

    /// Every scope boundary ends the buffs and resets the grant caps (REW-AD-BOSS:
    /// `BossEngaged` included, per the design doc's "ends on ... encounter boundary").
    fn on_scope(&mut self, _cause: ScopeCause) {
        self.scope_grants = [0; 2];
        for hero in HeroId::ALL {
            self.clear(hero);
        }
    }

    fn clear(&mut self, hero: HeroId) {
        let buff = &mut self.heroes[hero.index()];
        if buff.charges > 0 {
            self.stats.expired_unused += 1;
        }
        *buff = HeroBuff::default();
    }

    /// Grant `hero` the buff of its momentum at `tick`.
    pub fn grant(&mut self, hero: HeroId, tick: u64) {
        let i = hero.index();
        if self.scope_grants[i] >= self.tuning.grants_per_scope_per_hero {
            self.stats.refused_cap += 1;
            return;
        }
        self.scope_grants[i] += 1;
        let charges = match hero {
            HeroId::Carl => self.tuning.carl_kick.charges,
            HeroId::Donut => self.tuning.donut_pounce.charges,
        };
        if self.live(hero, tick) {
            self.stats.refreshed += 1;
        }
        self.heroes[i] = HeroBuff {
            charges,
            until: tick + u64::from(self.tuning.window_ticks),
        };
        self.stats.grants += 1;
    }

    /// Whether `hero` has a live buff at `tick`.
    pub fn live(&self, hero: HeroId, tick: u64) -> bool {
        let buff = self.heroes[hero.index()];
        buff.charges > 0 && tick < buff.until
    }

    /// The charges `hero` has left at `tick` (0 when the window ended).
    pub fn charges(&self, hero: HeroId, tick: u64) -> u8 {
        if self.live(hero, tick) {
            self.heroes[hero.index()].charges
        } else {
            0
        }
    }

    /// The ticks left of `hero`'s buff at `tick` (0 when none).
    pub fn ticks_left(&self, hero: HeroId, tick: u64) -> u64 {
        if self.live(hero, tick) {
            self.heroes[hero.index()].until - tick
        } else {
            0
        }
    }

    /// Drop a buff whose window ended (call once per tick; it only keeps the
    /// state and the unused counter honest, the queries already check the tick).
    pub fn expire(&mut self, tick: u64) {
        for hero in HeroId::ALL {
            let buff = self.heroes[hero.index()];
            if buff.charges > 0 && tick >= buff.until {
                self.stats.expired_unused += 1;
                self.heroes[hero.index()] = HeroBuff::default();
            }
        }
    }

    /// The boost Carl's landing kick `move_id` gets at `tick`, if any.
    pub fn kick_boost(&self, move_id: MoveId, cf02_rules: bool, tick: u64) -> Option<KickBoost> {
        if !self.live(HeroId::Carl, tick) || !self.tuning.kick_eligible(move_id, cf02_rules) {
            return None;
        }
        Some(KickBoost {
            pct: self.tuning.carl_kick.impulse_bonus_pct,
            cap_px_s: f32::from(self.tuning.carl_kick.launch_vx_cap_px_s),
        })
    }

    /// One charge of Carl's buff was spent on a launch that really changed.
    pub fn spend_kick(&mut self, tick: u64) {
        if !self.live(HeroId::Carl, tick) {
            return;
        }
        let buff = &mut self.heroes[HeroId::Carl.index()];
        buff.charges -= 1;
        if buff.charges == 0 {
            *buff = HeroBuff::default();
        }
        self.stats.kicks_spent += 1;
    }

    /// The boost Donut's pounce gets at `tick`, if any.
    pub fn hold_boost(&self, tick: u64) -> Option<HoldBoost> {
        if !self.live(HeroId::Donut, tick) {
            return None;
        }
        let t = self.tuning.donut_pounce;
        Some(HoldBoost {
            bonus_ticks: t.hold_bonus_ticks,
            cap_ticks: t.hold_cap_ticks,
        })
    }

    /// Donut's buff was spent on a hold that grew by `added` ticks.
    pub fn spend_hold(&mut self, tick: u64, added: u8) {
        if !self.live(HeroId::Donut, tick) {
            return;
        }
        let buff = &mut self.heroes[HeroId::Donut.index()];
        buff.charges -= 1;
        if buff.charges == 0 {
            *buff = HeroBuff::default();
        }
        self.stats.holds_spent += 1;
        self.stats.hold_ticks_added += u32::from(added);
    }

    /// REW-03: the buffs and the grant caps as a typed snapshot at `tick`
    /// (`[Carl, Donut]`). A buff whose window ended reads as no buff. The times
    /// are relative to `tick`, so [`Self::restore`] at any tick keeps the window.
    pub fn snapshot(&self, tick: u64) -> [BuffSnapshot; 2] {
        HeroId::ALL.map(|hero| BuffSnapshot {
            charges: self.charges(hero, tick),
            ticks_left: u16::try_from(self.ticks_left(hero, tick)).unwrap_or(u16::MAX),
            grants: self.scope_grants[hero.index()],
        })
    }

    /// REW-03: replace the buffs and the grant caps with `snapshot`, taken
    /// relative to `tick`. It replaces, never merges, so restoring twice is the
    /// same as once. The counters are diagnostics and are left alone.
    pub fn restore(&mut self, snapshot: &[BuffSnapshot; 2], tick: u64) {
        for hero in HeroId::ALL {
            let snap = snapshot[hero.index()];
            self.heroes[hero.index()] = if snap.charges > 0 && snap.ticks_left > 0 {
                HeroBuff {
                    charges: snap.charges,
                    until: tick + u64::from(snap.ticks_left),
                }
            } else {
                HeroBuff::default()
            };
            self.scope_grants[hero.index()] = snap.grants;
        }
    }

    /// A full-state FNV-1a digest of the buffs and the scope caps (the counters
    /// are diagnostics and are not part of it).
    pub fn digest(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        let mut mix = |value: u64| {
            for byte in value.to_le_bytes() {
                h ^= u64::from(byte);
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(u64::from(MOMENTUM_RULES_VERSION));
        for buff in self.heroes {
            mix(u64::from(buff.charges));
            mix(if buff.charges > 0 { buff.until } else { 0 });
        }
        for grants in self.scope_grants {
            mix(u64::from(grants));
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rewards::RewardsTuning;
    use crate::rewards::events::{EventId, MomentumEligibility, ScopeId};

    fn tuning() -> MomentumTuning {
        RewardsTuning::active().momentum.clone()
    }

    fn state() -> MomentumState {
        MomentumState::new(tuning())
    }

    fn eligible(hero: HeroId, tick: u64) -> RewardRecord {
        RewardRecord::Eligible(MomentumEligibility {
            id: EventId {
                attempt: 1,
                tick,
                ordinal: 0,
            },
            scope: ScopeId {
                attempt: 1,
                segment: 0,
            },
            hero,
            points: 400,
            categories: 2,
        })
    }

    fn scope(cause: ScopeCause) -> RewardRecord {
        RewardRecord::ScopeStarted {
            id: EventId {
                attempt: 1,
                tick: 1,
                ordinal: 0,
            },
            scope: ScopeId {
                attempt: 1,
                segment: 1,
            },
            cause,
        }
    }

    #[test]
    fn the_shipped_numbers_are_the_documented_ones() {
        let t = tuning();
        assert_eq!(t.window_ticks, 480);
        assert_eq!(t.carl_kick.impulse_bonus_pct, 12);
        assert_eq!(t.carl_kick.charges, 2);
        assert_eq!(t.donut_pounce.hold_bonus_ticks, 6);
        assert_eq!(t.donut_pounce.charges, 1);
        assert!(t.validate().is_ok());
        // The cap leaves room for the push kick's 12 percent (170 -> 190.4).
        assert!(f32::from(t.carl_kick.launch_vx_cap_px_s) > 170.0 * 1.12);
    }

    #[test]
    fn eligible_kicks_follow_req_q4() {
        let t = tuning();
        // The push kick counts everywhere; the follow and air kicks only under
        // cf02_rules; jabs, stomps and Donut's moves never.
        assert!(t.kick_eligible(MoveId::PushKick, false));
        assert!(t.kick_eligible(MoveId::PushKick, true));
        assert!(!t.kick_eligible(MoveId::FollowKick, false));
        assert!(t.kick_eligible(MoveId::FollowKick, true));
        assert!(!t.kick_eligible(MoveId::AirKick, false));
        assert!(t.kick_eligible(MoveId::AirKick, true));
        for other in [
            MoveId::Jab,
            MoveId::Haymaker,
            MoveId::Stomp,
            MoveId::DiveStomp,
            MoveId::Pounce,
            MoveId::Swat,
        ] {
            assert!(!t.kick_eligible(other, true), "{other:?}");
        }
    }

    #[test]
    fn a_grant_buffs_the_next_two_kicks_then_ends() {
        let mut m = state();
        m.on_records(100, &[eligible(HeroId::Carl, 100)]);
        assert_eq!(m.charges(HeroId::Carl, 101), 2);
        let boost = m.kick_boost(MoveId::PushKick, true, 101).unwrap();
        assert_eq!(boost.pct, 12);
        m.spend_kick(101);
        assert_eq!(m.charges(HeroId::Carl, 102), 1);
        m.spend_kick(150);
        assert_eq!(m.charges(HeroId::Carl, 151), 0);
        assert!(m.kick_boost(MoveId::PushKick, true, 151).is_none());
        // Spending past the end is a no-op, never a panic or a negative count.
        m.spend_kick(152);
        assert_eq!(m.stats().kicks_spent, 2);
    }

    #[test]
    fn a_kick_buff_expires_after_the_window() {
        let mut m = state();
        m.grant(HeroId::Carl, 1000);
        assert!(m.live(HeroId::Carl, 1000 + 479));
        assert!(!m.live(HeroId::Carl, 1000 + 480), "exactly 8 s ends it");
        assert!(m.kick_boost(MoveId::PushKick, true, 1480).is_none());
        m.expire(1480);
        assert_eq!(m.stats().expired_unused, 1);
        assert_eq!(m.charges(HeroId::Carl, 1480), 0);
    }

    #[test]
    fn the_buff_is_the_heros_not_the_active_pad() {
        // A hero switch (a solo swap, a companion takeover) changes who drives
        // a hero, not whose buff it is: Carl's buff is neither used by nor
        // moved to Donut, and it still expires by the tick.
        let mut m = state();
        m.grant(HeroId::Carl, 10);
        assert!(m.hold_boost(11).is_none(), "Donut has no buff of Carl's");
        assert_eq!(m.charges(HeroId::Donut, 11), 0);
        // Donut's own grant does not touch Carl's charges.
        m.grant(HeroId::Donut, 20);
        assert_eq!(m.charges(HeroId::Carl, 21), 2);
        assert_eq!(m.charges(HeroId::Donut, 21), 1);
        m.spend_hold(22, 6);
        assert_eq!(m.charges(HeroId::Carl, 23), 2);
        assert_eq!(m.charges(HeroId::Donut, 23), 0);
        // While Donut is driven, Carl's window runs out on schedule.
        assert!(!m.live(HeroId::Carl, 10 + 480));
    }

    #[test]
    fn two_controllers_two_independent_buffs() {
        let mut m = state();
        m.on_records(5, &[eligible(HeroId::Carl, 5), eligible(HeroId::Donut, 5)]);
        assert_eq!(m.charges(HeroId::Carl, 6), 2);
        assert_eq!(m.charges(HeroId::Donut, 6), 1);
        // The same facts in the other order give the same state.
        let mut n = state();
        n.on_records(5, &[eligible(HeroId::Donut, 5), eligible(HeroId::Carl, 5)]);
        assert_eq!(m.digest(), n.digest());
    }

    #[test]
    fn a_second_grant_never_stacks_and_the_scope_caps_grants() {
        let mut m = state();
        m.grant(HeroId::Carl, 10);
        m.spend_kick(11);
        // The scope allows one grant per hero: the second is refused, the
        // remaining charge and the window are untouched.
        m.grant(HeroId::Carl, 12);
        assert_eq!(m.charges(HeroId::Carl, 13), 1);
        assert_eq!(m.stats().refused_cap, 1);
        assert_eq!(m.stats().grants, 1);
        // A new scope allows a new grant; the old buff ended at the boundary, so
        // nothing stacks.
        m.on_records(30, &[scope(ScopeCause::Respawn)]);
        assert_eq!(m.charges(HeroId::Carl, 30), 0);
        m.grant(HeroId::Carl, 30);
        assert_eq!(m.charges(HeroId::Carl, 31), 2);
        assert_eq!(m.stats().refreshed, 0);
        // A grant while a buff is live in the same scope is refused, never stacked.
        assert_eq!(m.stats().grants, 2);
    }

    #[test]
    fn a_retry_never_carries_a_buff() {
        for cause in [
            ScopeCause::Restart,
            ScopeCause::Respawn,
            ScopeCause::RoomRelaunch,
            ScopeCause::BossEngaged,
        ] {
            let mut m = state();
            m.grant(HeroId::Carl, 10);
            m.grant(HeroId::Donut, 10);
            m.on_records(40, &[scope(cause)]);
            assert_eq!(m.charges(HeroId::Carl, 41), 0, "{cause:?}");
            assert_eq!(m.charges(HeroId::Donut, 41), 0, "{cause:?}");
            assert_eq!(m.stats().expired_unused, 2);
            // And the same facts replayed after the retry grant again once, not
            // twice: no duplicate payout.
            m.grant(HeroId::Carl, 50);
            assert_eq!(m.charges(HeroId::Carl, 51), 2);
        }
    }

    #[test]
    fn the_boss_gate_ends_the_buff_and_the_impulse_stays_capped() {
        // REW-AD-BOSS: BossEngaged is an encounter boundary, so a live buff ends.
        let mut m = state();
        m.grant(HeroId::Carl, 100);
        m.grant(HeroId::Donut, 100);
        m.on_records(200, &[scope(ScopeCause::BossEngaged)]);
        assert_eq!(m.charges(HeroId::Carl, 201), 0);
        assert_eq!(m.charges(HeroId::Donut, 201), 0);
        assert!(m.kick_boost(MoveId::PushKick, true, 201).is_none());
        assert_eq!(m.stats().expired_unused, 2);
        // The impulse never exceeds the cap, even for a huge base or bonus.
        let cap = 200.0;
        assert_eq!(boosted_launch_vx(190.0, 12, cap), cap);
        assert_eq!(boosted_launch_vx(170.0, 12, cap), 170.0 * 112.0 / 100.0);
        // A base already above the cap is left alone (a cap never lowers).
        assert_eq!(boosted_launch_vx(240.0, 12, cap), 240.0);
        // The boss itself is no goblin: no charge was ever spent on it.
        assert_eq!(m.stats().kicks_spent, 0);
    }

    #[test]
    fn a_defeating_or_non_launching_kick_costs_nothing() {
        // The adapter spends only after a launch really changed; the state
        // itself ignores a spend with no live buff, so a stray call is inert.
        let mut m = state();
        m.spend_kick(5);
        m.spend_hold(5, 6);
        assert_eq!(m.stats(), MomentumStats::default());
        assert_eq!(m.charges(HeroId::Carl, 6), 0);
    }

    #[test]
    fn the_validator_rejects_every_unsafe_value() {
        type Edit = Box<dyn FnOnce(&mut MomentumTuning)>;
        let cases: Vec<(&str, Edit)> = vec![
            ("momentum.window_ticks", Box::new(|t| t.window_ticks = 0)),
            ("momentum.window_ticks", Box::new(|t| t.window_ticks = 481)),
            (
                "momentum.grants_per_scope_per_hero",
                Box::new(|t| t.grants_per_scope_per_hero = 0),
            ),
            (
                "momentum.carl_kick.impulse_bonus_pct",
                Box::new(|t| t.carl_kick.impulse_bonus_pct = 26),
            ),
            (
                "momentum.carl_kick.charges",
                Box::new(|t| t.carl_kick.charges = 3),
            ),
            (
                "momentum.carl_kick.launch_vx_cap_px_s",
                Box::new(|t| t.carl_kick.launch_vx_cap_px_s = 301),
            ),
            (
                "momentum.carl_kick.eligible_moves",
                Box::new(|t| t.carl_kick.eligible_moves.clear()),
            ),
            (
                "momentum.carl_kick.eligible_moves",
                Box::new(|t| {
                    let first = t.carl_kick.eligible_moves[0];
                    t.carl_kick.eligible_moves.push(first);
                }),
            ),
            (
                "momentum.donut_pounce.hold_bonus_ticks",
                Box::new(|t| t.donut_pounce.hold_bonus_ticks = 7),
            ),
            (
                "momentum.donut_pounce.charges",
                Box::new(|t| t.donut_pounce.charges = 2),
            ),
            (
                "momentum.donut_pounce.hold_cap_ticks",
                Box::new(|t| t.donut_pounce.hold_cap_ticks = 5),
            ),
        ];
        for (field, edit) in cases {
            let mut t = tuning();
            edit(&mut t);
            assert_eq!(t.validate().unwrap_err().0, field);
        }
    }

    #[test]
    fn the_hold_cap_covers_the_q38_hold_plus_the_bonus() {
        let hold = u16::from(crate::cf02::active().q38_hold_ticks);
        let t = tuning();
        assert!(
            u16::from(t.donut_pounce.hold_cap_ticks)
                >= hold + u16::from(t.donut_pounce.hold_bonus_ticks)
        );
    }
}
