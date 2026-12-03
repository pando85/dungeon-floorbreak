//! Party episode metrics (AP-Q30, AP-Q31) and the 01E additions (EXT-Q08).
//!
//! The env owns a [`PartyAccumulator`] and feeds it once per **real tick**
//! (never per policy step), so an event is stamped with the env's own
//! per-real-tick counter and an `action_repeat` bundle cannot round a
//! contribution (AP-Q31). Everything is read from the ordered combat events,
//! the companion's own event log and the diagnostic glance log; none of it is
//! ever hashed or fed back into the simulation.
//!
//! The output type [`PartyMetrics`] is the optional `party` object of
//! [`super::super::metrics::EpisodeMetrics`], serialized only in `party_solo`,
//! so `solo` metrics and CSVs stay byte-identical and `METRICS_SCHEMA` stays
//! `autoplay-metrics/1` (the presence of `party` is the mode discriminator).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::boss::BOSS_ENEMY_ID;
use crate::cine::PresentationSettings;
use crate::cine_adapter::CineAdapter;
use crate::combat::{CombatEvent, DefeatCause};
use crate::combat_scene::{GlanceReason, GlanceRecord};
use crate::companion::events::CompanionEvent;
use crate::companion::navfollow::NavNote;
use crate::donut_mana::ManaEvent;
use crate::party::HeroId;
use crate::pile_boss::PILE_BOSS_ID;

use super::super::diagnostics::move_attribution;
use super::super::metrics::EpisodeMetrics;
use super::super::reward::Attribution;
use super::seat_name;

/// N of AP-Q31: 1.5 s at 60 Hz, the AUTOPLAY definition COMPANION reuses.
pub const ASSIST_WINDOW_TICKS: u64 = 90;

/// Width of one `assist_lag_histogram` bucket, in ticks.
pub const LAG_BUCKET_TICKS: u64 = 15;

/// The `assist_lag_histogram` keys in order: twelve 15-tick buckets covering
/// lags `0..=2N` (the last one is inclusive of `2N`), then `gt_2n`, then `none`.
pub fn lag_labels() -> Vec<String> {
    let buckets = (2 * ASSIST_WINDOW_TICKS) / LAG_BUCKET_TICKS;
    let mut out: Vec<String> = (0..buckets)
        .map(|b| {
            let lo = b * LAG_BUCKET_TICKS;
            let hi = if b + 1 == buckets {
                2 * ASSIST_WINDOW_TICKS
            } else {
                lo + LAG_BUCKET_TICKS - 1
            };
            format!("{lo:03}-{hi:03}")
        })
        .collect();
    out.push("gt_2n".into());
    out.push("none".into());
    out
}

fn lag_label(lag: Option<u64>) -> String {
    let labels = lag_labels();
    let buckets = labels.len() - 2;
    match lag {
        None => "none".into(),
        Some(lag) if lag > 2 * ASSIST_WINDOW_TICKS => "gt_2n".into(),
        Some(lag) => labels[((lag / LAG_BUCKET_TICKS) as usize).min(buckets - 1)].clone(),
    }
}

/// Per-hero attributed counters (AP-Q30). `unknown` is the third key: no
/// family or no instigator is never guessed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PartyHeroMetrics {
    /// Sum of attributed `Hit.damage`.
    pub damage_dealt: u32,
    /// Attributed `Hit` events, damage-0 ones included.
    pub hits: u32,
    pub zero_damage_hits: u32,
    /// Defeats credited by the AP-Q14 instigator: `kills_direct + kills_indirect`.
    pub kills: u32,
    /// `DefeatCause::Melee`.
    pub kills_direct: u32,
    /// Every other cause (shore block, drop hazard, explosion, environment...).
    pub kills_indirect: u32,
    /// AP-Q31: kills of the other hero this hero contributed to in the window.
    pub assists: u32,
    /// `DonutGlance` events (a swat that only flashed), Donut's key only.
    pub glances: u32,
    /// `Mana(CastRejected)` events of this hero (the dry press).
    pub dry_presses: u32,
}

/// Counts of the companion's own `CompanionEvent` kinds (EXT-1A item 4). Drained
/// after each env tick, never hashed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct CompanionEventCounts {
    /// Injected presses that started a move (chain follow-ups excluded).
    pub presses: u32,
    /// Chain follow-up presses (the haymaker).
    pub chain_presses: u32,
    /// Off-screen regroups (any outcome).
    pub regroups: u32,
    /// Times the nav follow began waiting because no route to the leader exists.
    pub nav_waits: u32,
    /// The autonomy layer's goal changes.
    pub goal_changes: u32,
}

/// The `party` object of one `party_solo` episode.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartyMetrics {
    pub seat: &'static str,
    pub companion_profile: String,
    /// `never`, `factual` or `n/a` (the follow-and-jump bot has no profile).
    pub kill_policy: String,
    pub cf02_rules: bool,
    pub assist_window_ticks: u64,
    /// `seat`, `companion` or `null` (no defeat).
    pub defeated_hero: Option<&'static str>,
    /// Per hero (`carl`, `donut`) and `unknown`.
    pub heroes: BTreeMap<String, PartyHeroMetrics>,
    /// Seat-credited kills the companion contributed to inside the window.
    pub seat_kills_assisted_by_companion: u32,
    /// Companion-credited **direct** kills the seat contributed to inside the
    /// window: the kill-steal proxy for `ca19_kill_policy = factual`.
    pub companion_direct_kills_after_seat_contribution: u32,
    /// The same for indirect kills (under `never` the companion can only kill
    /// indirectly, so an unsplit proxy would mix the policies' mechanisms).
    pub companion_indirect_kills_after_seat_contribution: u32,
    /// Companion hits / (Carl + Donut hits); `null` at 0 (CF02-Q39 ceiling 25 %).
    pub companion_hit_share: Option<f64>,
    pub unknown_kills_with_contributions: u32,
    /// Lag from the other hero's latest qualifying contribution to each
    /// attributed kill, in 15-tick buckets up to `2N`, then `gt_2n` and `none`.
    pub assist_lag_histogram: BTreeMap<String, u32>,
    pub ally_offscreen_ticks: u64,
    pub companion_events: CompanionEventCounts,
    /// EXT-Q08: companion-credited direct kills of an enemy the seat had landed a
    /// qualifying contribution on inside the window (equal to
    /// `companion_direct_kills_after_seat_contribution`, kept under the name the
    /// 01E report table uses).
    pub steals: u32,
    /// EXT-Q08: kill-policy glances from the diagnostic glance log.
    pub glances: u32,
    /// The glance log split by reason (`policy`, `claim`, `boss`).
    pub glances_by_reason: BTreeMap<String, u32>,
    /// Boss defeats credited to the companion hero; must be 0 (FA-Q06).
    pub boss_ai_kills: u32,
    /// CINE moments the evaluator emitted for a companion-credited defeat,
    /// counted through the real CA-29 adapter path; must be 0.
    pub cine_companion_moments: u32,
}

/// Folds an episode's ticks into [`PartyMetrics`].
#[derive(Debug, Clone)]
pub struct PartyAccumulator {
    seat: HeroId,
    heroes: BTreeMap<String, PartyHeroMetrics>,
    /// Latest qualifying contribution tick per (enemy, hero index).
    last_contribution: BTreeMap<(u32, usize), u64>,
    defeated: BTreeSet<u32>,
    seat_kills_assisted_by_companion: u32,
    companion_direct_after_seat: u32,
    companion_indirect_after_seat: u32,
    unknown_with_contributions: u32,
    lag_histogram: BTreeMap<String, u32>,
    ally_offscreen_ticks: u64,
    companion_events: CompanionEventCounts,
    glances: u32,
    glances_by_reason: BTreeMap<String, u32>,
    boss_ai_kills: u32,
    cine: CineAdapter,
    cine_companion_moments: u32,
}

fn hero_key(attribution: Attribution) -> &'static str {
    match attribution {
        Attribution::Carl => "carl",
        Attribution::Donut => "donut",
        Attribution::Unknown => "unknown",
    }
}

fn hero_of(attribution: Attribution) -> Option<HeroId> {
    match attribution {
        Attribution::Carl => Some(HeroId::Carl),
        Attribution::Donut => Some(HeroId::Donut),
        Attribution::Unknown => None,
    }
}

impl PartyAccumulator {
    pub fn new(seat: HeroId) -> Self {
        let heroes = ["carl", "donut", "unknown"]
            .into_iter()
            .map(|k| (k.to_string(), PartyHeroMetrics::default()))
            .collect();
        let lag_histogram = lag_labels().into_iter().map(|l| (l, 0)).collect();
        let glances_by_reason = ["policy", "claim", "boss"]
            .into_iter()
            .map(|k| (k.to_string(), 0))
            .collect();
        Self {
            seat,
            heroes,
            last_contribution: BTreeMap::new(),
            defeated: BTreeSet::new(),
            seat_kills_assisted_by_companion: 0,
            companion_direct_after_seat: 0,
            companion_indirect_after_seat: 0,
            unknown_with_contributions: 0,
            lag_histogram,
            ally_offscreen_ticks: 0,
            companion_events: CompanionEventCounts::default(),
            glances: 0,
            glances_by_reason,
            boss_ai_kills: 0,
            cine: CineAdapter::new(PresentationSettings::OFF),
            cine_companion_moments: 0,
        }
    }

    fn companion(&self) -> HeroId {
        self.seat.other()
    }

    fn hero_mut(&mut self, key: &str) -> &mut PartyHeroMetrics {
        self.heroes
            .get_mut(key)
            .expect("the three hero keys exist from construction")
    }

    /// Fold one real tick. `tick` is the env's per-real-tick counter (the entry
    /// tick is 1); `events` are the tick's combat events in order; `driven` is
    /// `CombatState::companion_driven` after the tick (the CA-29 feed).
    pub fn on_tick(
        &mut self,
        tick: u64,
        events: &[CombatEvent],
        glances: &[GlanceRecord],
        companion: &[CompanionEvent],
        driven: [bool; 2],
        ally_offscreen: bool,
    ) {
        self.ally_offscreen_ticks += u64::from(ally_offscreen);
        // Contributions first, then defeats: a contribution on the kill tick
        // counts (`t <= k`) whatever its position in the tick's log.
        for event in events {
            match event {
                CombatEvent::Hit {
                    move_id,
                    target,
                    damage,
                    ..
                } => {
                    let attribution = move_attribution(*move_id);
                    let hero = self.hero_mut(hero_key(attribution));
                    hero.hits += 1;
                    hero.damage_dealt += u32::from(*damage);
                    hero.zero_damage_hits += u32::from(*damage == 0);
                    if let Some(h) = hero_of(attribution) {
                        self.last_contribution.insert((*target, h.index()), tick);
                    }
                }
                CombatEvent::DonutGlance { .. } => self.hero_mut("donut").glances += 1,
                CombatEvent::Mana(ManaEvent::CastRejected { hero, .. }) => {
                    let key = if usize::from(*hero) == HeroId::Carl.index() {
                        "carl"
                    } else {
                        "donut"
                    };
                    self.hero_mut(key).dry_presses += 1;
                }
                _ => {}
            }
        }
        for event in events {
            if let CombatEvent::EnemyDefeated {
                target,
                cause,
                instigator,
                ..
            } = event
                && self.defeated.insert(*target)
            {
                self.on_defeat(tick, *target, *cause, *instigator);
            }
        }
        for record in glances {
            self.glances += 1;
            let key = match record.reason {
                GlanceReason::Policy => "policy",
                GlanceReason::Claim => "claim",
                GlanceReason::Boss => "boss",
            };
            *self
                .glances_by_reason
                .get_mut(key)
                .expect("the three reason keys exist from construction") += 1;
        }
        for event in companion {
            match event {
                CompanionEvent::Press { chain: true, .. } => {
                    self.companion_events.chain_presses += 1;
                }
                CompanionEvent::Press { chain: false, .. } => self.companion_events.presses += 1,
                CompanionEvent::Regroup { .. } => self.companion_events.regroups += 1,
                CompanionEvent::Nav {
                    note: NavNote::Waiting { .. },
                    ..
                } => self.companion_events.nav_waits += 1,
                CompanionEvent::GoalChanged { .. } => self.companion_events.goal_changes += 1,
                _ => {}
            }
        }
        // CA-29, through the game's own adapter: a defeat credited to a
        // companion-driven hero must never complete a cinematic moment.
        for event in events {
            self.cine.push_driven(event, driven);
        }
        let companion_index = self.companion().index() as u32;
        for emission in self.cine.flush() {
            if emission.moment.credited == companion_index {
                self.cine_companion_moments += 1;
            }
        }
    }

    fn on_defeat(&mut self, tick: u64, target: u32, cause: DefeatCause, instigator: Option<u32>) {
        let attribution = Attribution::from_instigator(instigator);
        let key = hero_key(attribution);
        let direct = matches!(cause, DefeatCause::Melee);
        {
            let hero = self.hero_mut(key);
            hero.kills += 1;
            if direct {
                hero.kills_direct += 1;
            } else {
                hero.kills_indirect += 1;
            }
        }
        let Some(killer) = hero_of(attribution) else {
            // No family, no instigator: no assist, never guessed.
            let any = HeroId::ALL
                .iter()
                .any(|h| self.last_contribution.contains_key(&(target, h.index())));
            self.unknown_with_contributions += u32::from(any);
            return;
        };
        if target == BOSS_ENEMY_ID || target == PILE_BOSS_ID {
            self.boss_ai_kills += u32::from(killer == self.companion());
        }
        let other = killer.other();
        let lag = self
            .last_contribution
            .get(&(target, other.index()))
            .map(|t| tick.saturating_sub(*t));
        *self
            .lag_histogram
            .get_mut(&lag_label(lag))
            .expect("every label exists from construction") += 1;
        if lag.is_some_and(|lag| lag <= ASSIST_WINDOW_TICKS) {
            self.hero_mut(hero_key_of(other)).assists += 1;
            if killer == self.seat {
                self.seat_kills_assisted_by_companion += 1;
            } else if direct {
                self.companion_direct_after_seat += 1;
            } else {
                self.companion_indirect_after_seat += 1;
            }
        }
    }

    /// Close the episode into its `party` object.
    pub fn finish(
        &self,
        companion_profile: &str,
        kill_policy: &str,
        cf02_rules: bool,
        defeated: Option<HeroId>,
    ) -> PartyMetrics {
        let companion_hits = self.heroes[hero_key_of(self.companion())].hits;
        let team_hits = self.heroes["carl"].hits + self.heroes["donut"].hits;
        PartyMetrics {
            seat: seat_name(self.seat),
            companion_profile: companion_profile.to_string(),
            kill_policy: kill_policy.to_string(),
            cf02_rules,
            assist_window_ticks: ASSIST_WINDOW_TICKS,
            defeated_hero: defeated.map(|h| if h == self.seat { "seat" } else { "companion" }),
            heroes: self.heroes.clone(),
            seat_kills_assisted_by_companion: self.seat_kills_assisted_by_companion,
            companion_direct_kills_after_seat_contribution: self.companion_direct_after_seat,
            companion_indirect_kills_after_seat_contribution: self.companion_indirect_after_seat,
            companion_hit_share: (team_hits > 0)
                .then(|| f64::from(companion_hits) / f64::from(team_hits)),
            unknown_kills_with_contributions: self.unknown_with_contributions,
            assist_lag_histogram: self.lag_histogram.clone(),
            ally_offscreen_ticks: self.ally_offscreen_ticks,
            companion_events: self.companion_events,
            steals: self.companion_direct_after_seat,
            glances: self.glances,
            glances_by_reason: self.glances_by_reason.clone(),
            boss_ai_kills: self.boss_ai_kills,
            cine_companion_moments: self.cine_companion_moments,
        }
    }
}

fn hero_key_of(hero: HeroId) -> &'static str {
    match hero {
        HeroId::Carl => "carl",
        HeroId::Donut => "donut",
    }
}

// ------------------------------------------------------------- reporting --

/// The party CSV header, one row per episode (`party_episodes.csv`).
pub const PARTY_EPISODE_CSV_HEADER: &str = "episode,scenario,split,policy,requested_seed,seat,\
companion_profile,kill_policy,cf02_rules,outcome,defeated_hero,ticks,return_total,\
required_enemies,enemies_defeated,seat_kills,companion_kills,unknown_kills,\
seat_kills_direct,companion_kills_direct,seat_kills_indirect,companion_kills_indirect,\
seat_assists,companion_assists,seat_kills_assisted_by_companion,steals,\
companion_indirect_kills_after_seat_contribution,glances,boss_ai_kills,\
cine_companion_moments,seat_hurt_events,companion_hurt_events,companion_hit_share,\
ally_offscreen_ticks,presses,chain_presses,regroups,nav_waits,goal_changes,\
final_state_hash,event_hash,trajectory_hash,replay";

fn role_stats(p: &PartyMetrics, role_is_seat: bool) -> &PartyHeroMetrics {
    let seat_key = p.seat;
    let companion_key = if seat_key == "carl" { "donut" } else { "carl" };
    &p.heroes[if role_is_seat {
        seat_key
    } else {
        companion_key
    }]
}

fn hurt_events(e: &EpisodeMetrics, hero: &str) -> u32 {
    e.heroes.get(hero).map_or(0, |h| h.hurt_events)
}

/// One `party_episodes.csv` row.
pub fn party_episode_csv_row(e: &EpisodeMetrics) -> String {
    let p = e
        .party
        .as_ref()
        .expect("a party row needs the party object");
    let (seat, comp) = (role_stats(p, true), role_stats(p, false));
    let companion_key = if p.seat == "carl" { "donut" } else { "carl" };
    let fields: Vec<String> = vec![
        e.episode.to_string(),
        e.scenario.clone(),
        e.split.clone(),
        e.policy.clone(),
        e.requested_seed.to_string(),
        p.seat.into(),
        p.companion_profile.clone(),
        p.kill_policy.clone(),
        p.cf02_rules.to_string(),
        e.outcome.into(),
        p.defeated_hero.unwrap_or("none").into(),
        e.ticks.to_string(),
        format!("{:.6}", e.return_total),
        e.required_enemies.to_string(),
        e.enemies_defeated.to_string(),
        seat.kills.to_string(),
        comp.kills.to_string(),
        p.heroes["unknown"].kills.to_string(),
        seat.kills_direct.to_string(),
        comp.kills_direct.to_string(),
        seat.kills_indirect.to_string(),
        comp.kills_indirect.to_string(),
        seat.assists.to_string(),
        comp.assists.to_string(),
        p.seat_kills_assisted_by_companion.to_string(),
        p.steals.to_string(),
        p.companion_indirect_kills_after_seat_contribution
            .to_string(),
        p.glances.to_string(),
        p.boss_ai_kills.to_string(),
        p.cine_companion_moments.to_string(),
        hurt_events(e, p.seat).to_string(),
        hurt_events(e, companion_key).to_string(),
        p.companion_hit_share
            .map_or_else(String::new, |v| format!("{v:.6}")),
        p.ally_offscreen_ticks.to_string(),
        p.companion_events.presses.to_string(),
        p.companion_events.chain_presses.to_string(),
        p.companion_events.regroups.to_string(),
        p.companion_events.nav_waits.to_string(),
        p.companion_events.goal_changes.to_string(),
        e.final_state_hash.clone(),
        e.event_hash.clone(),
        e.trajectory_hash.clone(),
        e.replay.clone().unwrap_or_default(),
    ];
    fields.join(",")
}

/// The pooled numbers of one group of party episodes: the arm table row of
/// the 01E report (EXT-Q08).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartyArmSummary {
    pub label: String,
    pub episodes: u64,
    pub successes: u64,
    pub defeats: u64,
    pub success_rate: f64,
    pub defeat_rate: f64,
    /// Mean ticks of the successful episodes (0 when none).
    pub mean_clear_ticks: f64,
    /// Seat kills / (seat + companion kills); `null` when nobody was credited.
    pub seat_kill_share: Option<f64>,
    pub companion_kills_direct: u64,
    pub companion_kills_indirect: u64,
    pub seat_assists: u64,
    pub companion_assists: u64,
    pub steals: u64,
    /// Steals per 100 enemy defeats (`null` with no defeat).
    pub steals_per_100_defeats: Option<f64>,
    pub glances: u64,
    pub seat_hurt_events: u64,
    pub seat_hurt_per_episode: f64,
    pub presses: u64,
    /// Companion presses per minute of simulated play.
    pub presses_per_minute: f64,
    pub regroups: u64,
    pub regroups_per_episode: f64,
    pub boss_ai_kills: u64,
    pub cine_companion_moments: u64,
    pub companion_defeats: u64,
    pub total_ticks: u64,
}

fn ratio(a: u64, b: u64) -> f64 {
    if b == 0 { 0.0 } else { a as f64 / b as f64 }
}

fn opt_ratio(a: u64, b: u64) -> Option<f64> {
    (b > 0).then(|| a as f64 / b as f64)
}

impl PartyArmSummary {
    pub fn of(label: &str, eps: &[&EpisodeMetrics]) -> Self {
        let n = eps.len() as u64;
        let mut s = Self {
            label: label.to_string(),
            episodes: n,
            successes: 0,
            defeats: 0,
            success_rate: 0.0,
            defeat_rate: 0.0,
            mean_clear_ticks: 0.0,
            seat_kill_share: None,
            companion_kills_direct: 0,
            companion_kills_indirect: 0,
            seat_assists: 0,
            companion_assists: 0,
            steals: 0,
            steals_per_100_defeats: None,
            glances: 0,
            seat_hurt_events: 0,
            seat_hurt_per_episode: 0.0,
            presses: 0,
            presses_per_minute: 0.0,
            regroups: 0,
            regroups_per_episode: 0.0,
            boss_ai_kills: 0,
            cine_companion_moments: 0,
            companion_defeats: 0,
            total_ticks: 0,
        };
        let (mut seat_kills, mut comp_kills, mut clear_ticks, mut enemy_defeats) = (0, 0, 0, 0);
        for e in eps {
            let Some(p) = e.party.as_ref() else { continue };
            let (seat, comp) = (role_stats(p, true), role_stats(p, false));
            s.successes += u64::from(e.outcome == "success");
            s.defeats += u64::from(e.outcome == "defeat");
            if e.outcome == "success" {
                clear_ticks += e.ticks;
            }
            seat_kills += u64::from(seat.kills);
            comp_kills += u64::from(comp.kills);
            s.companion_kills_direct += u64::from(comp.kills_direct);
            s.companion_kills_indirect += u64::from(comp.kills_indirect);
            s.seat_assists += u64::from(seat.assists);
            s.companion_assists += u64::from(comp.assists);
            s.steals += u64::from(p.steals);
            enemy_defeats += u64::from(e.enemies_defeated);
            s.glances += u64::from(p.glances);
            s.seat_hurt_events += u64::from(hurt_events(e, p.seat));
            s.presses += u64::from(p.companion_events.presses);
            s.regroups += u64::from(p.companion_events.regroups);
            s.boss_ai_kills += u64::from(p.boss_ai_kills);
            s.cine_companion_moments += u64::from(p.cine_companion_moments);
            s.companion_defeats += u64::from(p.defeated_hero == Some("companion"));
            s.total_ticks += e.ticks;
        }
        s.success_rate = ratio(s.successes, n);
        s.defeat_rate = ratio(s.defeats, n);
        s.mean_clear_ticks = ratio(clear_ticks, s.successes);
        s.seat_kill_share = opt_ratio(seat_kills, seat_kills + comp_kills);
        s.steals_per_100_defeats = opt_ratio(s.steals * 100, enemy_defeats);
        s.seat_hurt_per_episode = ratio(s.seat_hurt_events, n);
        s.presses_per_minute = if s.total_ticks == 0 {
            0.0
        } else {
            s.presses as f64 / (s.total_ticks as f64 / 3600.0)
        };
        s.regroups_per_episode = ratio(s.regroups, n);
        s
    }
}

/// The `party_aggregate.csv` header: one row per group of party episodes.
pub const PARTY_AGGREGATE_CSV_HEADER: &str = "group,episodes,successes,defeats,success_rate,\
defeat_rate,mean_clear_ticks,seat_kill_share,companion_kills_direct,companion_kills_indirect,\
seat_assists,companion_assists,steals,steals_per_100_defeats,glances,seat_hurt_events,\
seat_hurt_per_episode,presses,presses_per_minute,regroups,regroups_per_episode,\
boss_ai_kills,cine_companion_moments,companion_defeats,total_ticks";

impl PartyArmSummary {
    /// One `party_aggregate.csv` row.
    pub fn csv_row(&self) -> String {
        let o = |v: Option<f64>| v.map_or_else(String::new, |v| format!("{v:.6}"));
        let fields: Vec<String> = vec![
            self.label.clone(),
            self.episodes.to_string(),
            self.successes.to_string(),
            self.defeats.to_string(),
            format!("{:.6}", self.success_rate),
            format!("{:.6}", self.defeat_rate),
            format!("{:.3}", self.mean_clear_ticks),
            o(self.seat_kill_share),
            self.companion_kills_direct.to_string(),
            self.companion_kills_indirect.to_string(),
            self.seat_assists.to_string(),
            self.companion_assists.to_string(),
            self.steals.to_string(),
            o(self.steals_per_100_defeats),
            self.glances.to_string(),
            self.seat_hurt_events.to_string(),
            format!("{:.6}", self.seat_hurt_per_episode),
            self.presses.to_string(),
            format!("{:.6}", self.presses_per_minute),
            self.regroups.to_string(),
            format!("{:.6}", self.regroups_per_episode),
            self.boss_ai_kills.to_string(),
            self.cine_companion_moments.to_string(),
            self.companion_defeats.to_string(),
            self.total_ticks.to_string(),
        ];
        fields.join(",")
    }
}

fn pct(v: f64) -> String {
    format!("{:.1}%", v * 100.0)
}

fn opt(v: Option<f64>, digits: usize) -> String {
    v.map_or_else(|| "-".to_string(), |v| format!("{v:.digits$}"))
}

/// The arm table text of the 01E report (one row per summary).
pub fn arm_table(rows: &[PartyArmSummary]) -> String {
    let mut text = String::new();
    let _ = writeln!(
        text,
        "{:<34} {:>5} {:>7} {:>7} {:>8} {:>7} {:>6} {:>6} {:>6} {:>6} {:>7} {:>7} {:>7} {:>6} {:>7} {:>8}",
        "arm",
        "n",
        "success",
        "defeat",
        "clr_tick",
        "seat_ks",
        "c_dir",
        "c_ind",
        "s_ast",
        "c_ast",
        "stl/100",
        "glance",
        "s_hurt",
        "pr/min",
        "regroup",
        "boss/cine"
    );
    for r in rows {
        let _ = writeln!(
            text,
            "{:<34} {:>5} {:>7} {:>7} {:>8.0} {:>7} {:>6} {:>6} {:>6} {:>6} {:>7} {:>7} {:>7.2} {:>6.1} {:>7.2} {:>4}/{:<3}",
            r.label,
            r.episodes,
            pct(r.success_rate),
            pct(r.defeat_rate),
            r.mean_clear_ticks,
            opt(r.seat_kill_share.map(|v| v * 100.0), 1),
            r.companion_kills_direct,
            r.companion_kills_indirect,
            r.seat_assists,
            r.companion_assists,
            opt(r.steals_per_100_defeats, 1),
            r.glances,
            r.seat_hurt_per_episode,
            r.presses_per_minute,
            r.regroups_per_episode,
            r.boss_ai_kills,
            r.cine_companion_moments
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::{ForceTier, MoveId};

    fn hit(tick: u64, mv: MoveId, target: u32, damage: u8) -> CombatEvent {
        CombatEvent::Hit {
            tick,
            move_id: mv,
            instance: 1,
            target,
            damage,
            health_left: 1,
            hit_stop: 0,
        }
    }

    fn defeat(tick: u64, target: u32, cause: DefeatCause, instigator: Option<u32>) -> CombatEvent {
        CombatEvent::EnemyDefeated {
            tick,
            target,
            cause,
            force: ForceTier::Routine,
            instigator,
        }
    }

    /// Feed `events` at env tick `tick`; the seat is Carl (companion Donut).
    fn run(acc: &mut PartyAccumulator, tick: u64, events: &[CombatEvent]) {
        acc.on_tick(tick, events, &[], &[], [false, true], false);
    }

    fn fresh() -> PartyAccumulator {
        PartyAccumulator::new(HeroId::Carl)
    }

    fn assists(acc: &PartyAccumulator, hero: &str) -> u32 {
        acc.heroes[hero].assists
    }

    #[test]
    fn a_contribution_at_k_minus_n_counts_and_one_tick_earlier_does_not() {
        let k = 200;
        for (t, counts) in [
            (k - ASSIST_WINDOW_TICKS, true),
            (k - ASSIST_WINDOW_TICKS - 1, false),
        ] {
            let mut acc = fresh();
            run(&mut acc, t, &[hit(t, MoveId::Swat, 0, 0)]);
            run(&mut acc, k, &[defeat(k, 0, DefeatCause::Melee, Some(0))]);
            assert_eq!(assists(&acc, "donut"), u32::from(counts), "t = {t}");
        }
    }

    #[test]
    fn same_tick_counts_other_enemy_and_the_killers_own_hit_do_not() {
        let mut acc = fresh();
        // Donut hits enemy 1 and Carl's own hit on enemy 0: neither assists the
        // kill of enemy 0 by Carl.
        run(
            &mut acc,
            10,
            &[hit(10, MoveId::Jab, 0, 1), hit(10, MoveId::Pounce, 1, 1)],
        );
        run(&mut acc, 11, &[defeat(11, 0, DefeatCause::Melee, Some(0))]);
        assert_eq!(assists(&acc, "donut"), 0, "other enemy id");
        assert_eq!(assists(&acc, "carl"), 0, "the killer never assists itself");
        // Same tick: the defeat is logged before the hit but the hit still counts.
        let mut acc = fresh();
        run(
            &mut acc,
            20,
            &[
                defeat(20, 3, DefeatCause::Melee, Some(0)),
                hit(20, MoveId::Pounce, 3, 1),
            ],
        );
        assert_eq!(assists(&acc, "donut"), 1);
    }

    #[test]
    fn several_contributions_count_once_and_both_heroes_can_assist_different_kills() {
        let mut acc = fresh();
        run(&mut acc, 5, &[hit(5, MoveId::Pounce, 0, 1)]);
        run(&mut acc, 6, &[hit(6, MoveId::Swat, 0, 0)]);
        run(&mut acc, 7, &[hit(7, MoveId::MagicMissile, 0, 1)]);
        run(&mut acc, 8, &[defeat(8, 0, DefeatCause::Melee, Some(0))]);
        assert_eq!(assists(&acc, "donut"), 1);
        run(&mut acc, 9, &[hit(9, MoveId::Jab, 1, 1)]);
        run(&mut acc, 10, &[defeat(10, 1, DefeatCause::Melee, Some(1))]);
        assert_eq!(assists(&acc, "carl"), 1);
    }

    #[test]
    fn a_damage_zero_hit_counts_but_a_donut_glance_and_an_unknown_family_hit_do_not() {
        let mut acc = fresh();
        run(
            &mut acc,
            5,
            &[
                CombatEvent::DonutGlance {
                    tick: 5,
                    instance: 1,
                    target: 0,
                    reason: crate::donut_moves::GlanceReason::Swing,
                },
                hit(5, MoveId::Stomp, 0, 1),
            ],
        );
        run(&mut acc, 6, &[defeat(6, 0, DefeatCause::Melee, Some(0))]);
        assert_eq!(assists(&acc, "donut"), 0);
        assert_eq!(acc.heroes["donut"].glances, 1);
        assert_eq!(acc.heroes["unknown"].hits, 1);
        let mut acc = fresh();
        run(&mut acc, 5, &[hit(5, MoveId::Swat, 0, 0)]);
        run(&mut acc, 6, &[defeat(6, 0, DefeatCause::Melee, Some(0))]);
        assert_eq!(assists(&acc, "donut"), 1, "a damage-0 Hit qualifies");
        assert_eq!(acc.heroes["donut"].zero_damage_hits, 1);
    }

    #[test]
    fn an_unknown_killer_gives_no_assist_and_counts_when_anyone_contributed() {
        let mut acc = fresh();
        run(&mut acc, 5, &[hit(5, MoveId::Jab, 0, 1)]);
        run(&mut acc, 6, &[defeat(6, 0, DefeatCause::Melee, None)]);
        run(&mut acc, 7, &[defeat(7, 1, DefeatCause::Melee, None)]);
        assert_eq!(assists(&acc, "carl") + assists(&acc, "donut"), 0);
        assert_eq!(acc.unknown_with_contributions, 1);
        assert_eq!(acc.heroes["unknown"].kills, 2);
    }

    #[test]
    fn lag_buckets_cover_zero_to_two_n_then_beyond_and_none() {
        let labels = lag_labels();
        assert_eq!(labels.len(), 14);
        assert_eq!(labels[0], "000-014");
        assert_eq!(labels[11], "165-180");
        assert_eq!(lag_label(Some(0)), "000-014");
        assert_eq!(lag_label(Some(14)), "000-014");
        assert_eq!(lag_label(Some(15)), "015-029");
        assert_eq!(lag_label(Some(180)), "165-180");
        assert_eq!(lag_label(Some(181)), "gt_2n");
        assert_eq!(lag_label(None), "none");
        // A lag past N still fills the N..2N buckets but gives no assist.
        let mut acc = fresh();
        run(&mut acc, 5, &[hit(5, MoveId::Pounce, 0, 1)]);
        run(
            &mut acc,
            125,
            &[defeat(125, 0, DefeatCause::Melee, Some(0))],
        );
        assert_eq!(assists(&acc, "donut"), 0);
        assert_eq!(acc.lag_histogram["120-134"], 1);
    }

    #[test]
    fn kills_split_direct_and_indirect_and_the_steal_proxies_split_the_same_way() {
        // Seat Carl, companion Donut.
        let mut acc = fresh();
        run(&mut acc, 5, &[hit(5, MoveId::Jab, 0, 1)]);
        run(&mut acc, 6, &[defeat(6, 0, DefeatCause::Melee, Some(1))]);
        run(&mut acc, 7, &[hit(7, MoveId::Jab, 1, 1)]);
        run(
            &mut acc,
            8,
            &[defeat(8, 1, DefeatCause::ShoreBlock { player: 1 }, Some(1))],
        );
        let p = acc.finish("cf02_free", "factual", true, None);
        assert_eq!(p.heroes["donut"].kills, 2);
        assert_eq!(p.heroes["donut"].kills_direct, 1);
        assert_eq!(p.heroes["donut"].kills_indirect, 1);
        assert_eq!(p.companion_direct_kills_after_seat_contribution, 1);
        assert_eq!(p.companion_indirect_kills_after_seat_contribution, 1);
        assert_eq!(p.steals, 1);
        assert_eq!(p.seat_kills_assisted_by_companion, 0);
        assert_eq!(p.heroes["carl"].assists, 2);
    }

    #[test]
    fn the_hit_share_is_null_at_zero_and_the_companion_share_otherwise() {
        let p = fresh().finish("x", "n/a", false, None);
        assert_eq!(p.companion_hit_share, None);
        let mut acc = fresh();
        run(
            &mut acc,
            1,
            &[
                hit(1, MoveId::Jab, 0, 1),
                hit(1, MoveId::Jab, 0, 1),
                hit(1, MoveId::Jab, 0, 1),
                hit(1, MoveId::Pounce, 0, 1),
            ],
        );
        let p = acc.finish("x", "n/a", false, None);
        assert_eq!(p.companion_hit_share, Some(0.25));
        assert_eq!(p.defeated_hero, None);
        let p = acc.finish("x", "n/a", false, Some(HeroId::Carl));
        assert_eq!(p.defeated_hero, Some("seat"));
        let p = acc.finish("x", "n/a", false, Some(HeroId::Donut));
        assert_eq!(p.defeated_hero, Some("companion"));
    }

    #[test]
    fn the_same_kill_gives_the_same_assists_and_lags_however_the_ticks_are_bundled() {
        // The env feeds one call per real tick, so a bundle of four ticks is four
        // calls: nothing is rounded to the bundle edge.
        let mut a = fresh();
        let mut b = fresh();
        for acc in [&mut a, &mut b] {
            for t in 1..=3 {
                run(acc, t, &[]);
            }
        }
        run(&mut a, 4, &[hit(4, MoveId::Pounce, 0, 1)]);
        run(&mut b, 4, &[hit(4, MoveId::Pounce, 0, 1)]);
        for t in 5..=6 {
            run(&mut a, t, &[]);
            run(&mut b, t, &[]);
        }
        run(&mut a, 7, &[defeat(7, 0, DefeatCause::Melee, Some(0))]);
        run(&mut b, 7, &[defeat(7, 0, DefeatCause::Melee, Some(0))]);
        assert_eq!(
            a.finish("x", "n/a", false, None),
            b.finish("x", "n/a", false, None)
        );
        assert_eq!(a.lag_histogram["000-014"], 1);
    }

    #[test]
    fn boss_kills_credited_to_the_companion_are_counted_and_the_cine_path_stays_closed() {
        let mut acc = fresh();
        run(
            &mut acc,
            9,
            &[defeat(9, BOSS_ENEMY_ID, DefeatCause::Melee, Some(1))],
        );
        run(
            &mut acc,
            10,
            &[defeat(10, PILE_BOSS_ID, DefeatCause::Melee, Some(0))],
        );
        let p = acc.finish("x", "n/a", false, None);
        assert_eq!(p.boss_ai_kills, 1, "only the companion's credit counts");
        assert_eq!(p.cine_companion_moments, 0);
    }

    #[test]
    fn companion_events_and_glances_are_counted_by_kind() {
        use crate::companion::autonomy::{Goal, GoalReason};
        use crate::companion::director::Action;
        use crate::companion::view::StableEntityId;
        let mut acc = fresh();
        let press = |chain| CompanionEvent::Press {
            tick: 1,
            hero: HeroId::Donut,
            action: Action::Swat,
            target: StableEntityId::goblin(0),
            chain,
        };
        let glances = [
            GlanceRecord {
                tick: 1,
                hero: HeroId::Donut,
                target: 0,
                reason: GlanceReason::Claim,
            },
            GlanceRecord {
                tick: 1,
                hero: HeroId::Donut,
                target: 0,
                reason: GlanceReason::Policy,
            },
        ];
        acc.on_tick(
            1,
            &[],
            &glances,
            &[
                press(false),
                press(false),
                press(true),
                CompanionEvent::GoalChanged {
                    tick: 1,
                    hero: HeroId::Donut,
                    goal: Goal::Idle,
                    reason: GoalReason::Start,
                },
            ],
            [false, true],
            true,
        );
        let p = acc.finish("cf02_free", "factual", true, None);
        assert_eq!(p.companion_events.presses, 2);
        assert_eq!(p.companion_events.chain_presses, 1);
        assert_eq!(p.companion_events.goal_changes, 1);
        assert_eq!(p.glances, 2);
        assert_eq!(p.glances_by_reason["claim"], 1);
        assert_eq!(p.glances_by_reason["policy"], 1);
        assert_eq!(p.glances_by_reason["boss"], 0);
        assert_eq!(p.ally_offscreen_ticks, 1);
    }
    #[test]
    fn a_companion_credited_cine_feat_is_counted_only_if_the_ca29_gate_is_open() {
        // A shore-edge kill is a cinematic feat for whoever the evaluator credits.
        let feat = |acc: &mut PartyAccumulator, player: u32, driven: [bool; 2]| {
            acc.on_tick(
                1,
                &[CombatEvent::ShoreBroken { tick: 1, player }],
                &[],
                &[],
                driven,
                false,
            );
            acc.on_tick(
                5,
                &[defeat(
                    5,
                    2,
                    DefeatCause::ShoreBlockEdge { player },
                    Some(player),
                )],
                &[],
                &[],
                driven,
                false,
            );
        };
        // Seat Carl, companion Donut (hero index 1).
        let moments = |player, driven| {
            let mut acc = fresh();
            feat(&mut acc, player, driven);
            acc.finish("x", "n/a", false, None).cine_companion_moments
        };
        assert_eq!(
            moments(1, [false, true]),
            0,
            "the gate holds: the companion's feat is dropped"
        );
        assert_eq!(
            moments(1, [false, false]),
            1,
            "an open gate would be caught and counted"
        );
        assert_eq!(
            moments(0, [false, true]),
            0,
            "the seat's own feat is not a companion moment"
        );
    }
}
