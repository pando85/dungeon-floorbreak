//! ENEMY-1: `enemy_eval`, the headless gate table of the Floor 1 enemy rooms
//! (`docs/01-design/floor-01-remaining-enemies.md` section 10, ENEMY-Q20). ENEMY-1 creates it with the
//! warren rows WE-1 to WE-11; ENEMY-2 extends it with the yard rows YE-1 to YE-12 ([`yard`]).
//!
//! One run per policy and room, from the shipped sidecar, deterministic, [`HORIZON`] ticks. Every run
//! drives the real party simulation ([`crate::swarm_fixtures::SwarmSim`]: the live party step order, the
//! real mana, collisions and the swarm machines) with legal per-slot raw inputs, one tick at a time.
//!
//! **Policies** (spec section 10): `carl_direct` (Carl alone, Donut parked), `donut_mobile` (Donut alone,
//! Carl parked), `duo` (both at once, each on its own policy) and the two negative controls
//! `no_interaction` (walks right and does nothing else) and `hold_attack_trivial` (holds the jab while
//! walking right). The refuge's ledger is carried in, as in the floor run.
//!
//! **Setup-only writes:** the parked hero, and the swap press of `donut_mobile`. After that the only
//! mutation is the step. A run ends when the roster is cleared, when every hero in play is defeated or at
//! the horizon.
//!
//! **Bands** are the adopted targets of the spec. A row that misses reports the measured value; it is
//! never tuned around (a design change goes back to Opus).

use std::path::Path;

use crate::combat::CombatEvent;
use crate::input::RawInput;
use crate::party::HeroId;
use crate::rest_fixtures::{BOT, Party};
use crate::swarm_fixtures::{SwarmSim, carl_direct, donut_mobile, kind_of, moving, with_hop_for};
use crate::swarmer::{
    GUARD_SOURCE_ID, RAT_SOURCE_ID, SPAWN_ID_BASE, SWARMER_ID_BASE, SWARMER_SOURCE_ID, SwarmAct,
    SwarmKind,
};

/// Bump when a policy, a row or a metric definition changes.
pub const POLICY_VERSION: u32 = 1;
/// The ticks of one run (spec section 10).
pub const HORIZON: u64 = 3600;
/// A hero damage must land this many ticks after the attacker's tell start (WE-7).
pub const MIN_TELL_TO_HIT_TICKS: u64 = 18;

/// An x span `(from, to)` in layout pixels.
pub type Span = (f32, f32);

/// The lanes of WE-4, read from the warren's sidecar data (not copied): the rats' corridor (the union of the rats'
/// `corridor` spans, ENEMY-AD-CORRIDOR) and the pit the guard, the clutch and the swarmers live in (between the
/// `left_bank` and `right_bank` statics).
pub fn lanes(enc: &crate::encounter::Encounter) -> Result<(Span, Span), String> {
    let spans: Vec<(i32, i32)> = enc
        .roster
        .iter()
        .filter(|r| r.kind.swarm() == Some(SwarmKind::Rat))
        .filter_map(|r| r.corridor)
        .collect();
    let corridor = spans
        .iter()
        .copied()
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
        .ok_or("the warren's rats carry no corridor")?;
    let bank = |id: &str| {
        enc.statics
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.rect)
            .ok_or_else(|| format!("the warren's sidecar has no static `{id}`"))
    };
    let pit = (bank("left_bank")?.right(), bank("right_bank")?.x);
    Ok((
        (corridor.0 as f32, corridor.1 as f32),
        (pit.0 as f32, pit.1 as f32),
    ))
}

/// The policies of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    CarlDirect,
    DonutMobile,
    Duo,
    NoInteraction,
    HoldAttackTrivial,
}

impl Policy {
    pub const ALL: [Policy; 5] = [
        Policy::CarlDirect,
        Policy::DonutMobile,
        Policy::Duo,
        Policy::NoInteraction,
        Policy::HoldAttackTrivial,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::CarlDirect => "carl_direct",
            Self::DonutMobile => "donut_mobile",
            Self::Duo => "duo",
            Self::NoInteraction => "no_interaction",
            Self::HoldAttackTrivial => "hold_attack_trivial",
        }
    }
}

/// The measurements of one run.
#[derive(Debug, Clone)]
pub struct RunReport {
    pub policy: Policy,
    /// The tick the roster was first clear (`None`: not cleared).
    pub cleared: Option<u64>,
    /// The tick every hero in play was defeated (`None`: not).
    pub defeated: Option<u64>,
    pub ticks: u64,
    /// Hero HP lost, `[Carl, Donut]`.
    pub hp_lost: [u32; 2],
    pub hero_hits: usize,
    /// The largest number of woken, living warren enemies at the end of a tick (WE-5).
    pub max_living: usize,
    /// Clutch spawns, and the spawns logged after the clutch broke (WE-6).
    pub clutch_spawns: usize,
    pub spawns_after_break: usize,
    pub clutch_break_tick: Option<u64>,
    pub spawns_at_break: Option<usize>,
    /// Hero damage that landed under [`MIN_TELL_TO_HIT_TICKS`] after the attacker's tell, and tells that
    /// began with the attacker's idle hurtbox not fully in view (WE-7).
    pub short_tell_hits: usize,
    pub unseen_tells: usize,
    pub tells: usize,
    /// Swarmer scatters logged (WE-11).
    pub scatters: usize,
    /// Enemy-ticks with a living enemy outside its lane, pit or corridor (WE-4).
    pub out_of_lane: usize,
    /// No tell, hurt or defeat in the last 600 ticks of an unfinished run (WE-4's stall).
    pub stalled: bool,
}

/// One row of the gate table.
#[derive(Debug, Clone, PartialEq)]
pub struct GateRow {
    pub id: &'static str,
    pub name: &'static str,
    /// `None`: the row needs a run that did not happen.
    pub passes: Option<bool>,
    pub detail: String,
}

/// The whole evaluation.
#[derive(Debug, Clone)]
pub struct Evaluation {
    pub runs: Vec<RunReport>,
    pub rows: Vec<GateRow>,
}

impl Evaluation {
    pub fn run(&self, policy: Policy) -> &RunReport {
        self.runs
            .iter()
            .find(|r| r.policy == policy)
            .expect("every policy ran")
    }

    pub fn passed(&self) -> usize {
        self.rows.iter().filter(|r| r.passes == Some(true)).count()
    }

    pub fn gate_passes(&self) -> bool {
        self.rows.iter().all(|r| r.passes == Some(true))
    }

    /// The report text: one line per row and the summary `ENEMY_EVAL n/n`.
    pub fn text(&self) -> String {
        let mut out =
            format!("enemy_eval policy_version={POLICY_VERSION} horizon={HORIZON} room=warren\n");
        out.push_str("policy               cleared  defeated  ticks  hp_lost(C,D) hits spawns max_living scatters\n");
        for r in &self.runs {
            out.push_str(&format!(
                "{:<20} {:<8} {:<9} {:>5}  {:>5},{:<5}  {:>4} {:>6} {:>10} {:>8}\n",
                r.policy.name(),
                r.cleared.map_or("no".to_owned(), |t| t.to_string()),
                r.defeated.map_or("no".to_owned(), |t| t.to_string()),
                r.ticks,
                r.hp_lost[0],
                r.hp_lost[1],
                r.hero_hits,
                r.clutch_spawns,
                r.max_living,
                r.scatters,
            ));
        }
        for row in &self.rows {
            out.push_str(&format!(
                "{:<6} {:<5} {}: {}\n",
                row.id,
                match row.passes {
                    Some(true) => "pass",
                    Some(false) => "FAIL",
                    None => "n/a",
                },
                row.name,
                row.detail
            ));
        }
        out.push_str(&format!(
            "ENEMY_EVAL {}/{}\n",
            self.passed(),
            self.rows.len()
        ));
        out
    }

    /// `summary.json`: the runs and the rows, hand-written so the key order is stable.
    pub fn json(&self) -> String {
        let mut out = String::from("{\n");
        out.push_str(&format!(
            "  \"policy_version\": {POLICY_VERSION},\n  \"horizon\": {HORIZON},\n  \"runs\": [\n"
        ));
        let runs: Vec<String> = self
            .runs
            .iter()
            .map(|r| {
                format!(
                    "    {{ \"policy\": \"{}\", \"cleared\": {}, \"defeated\": {}, \"ticks\": {}, \"hp_lost\": [{}, {}], \"hero_hits\": {}, \"max_living\": {}, \"clutch_spawns\": {}, \"spawns_after_break\": {}, \"short_tell_hits\": {}, \"unseen_tells\": {}, \"scatters\": {}, \"out_of_lane\": {}, \"stalled\": {} }}",
                    r.policy.name(),
                    r.cleared.map_or("null".to_owned(), |t| t.to_string()),
                    r.defeated.map_or("null".to_owned(), |t| t.to_string()),
                    r.ticks,
                    r.hp_lost[0],
                    r.hp_lost[1],
                    r.hero_hits,
                    r.max_living,
                    r.clutch_spawns,
                    r.spawns_after_break,
                    r.short_tell_hits,
                    r.unseen_tells,
                    r.scatters,
                    r.out_of_lane,
                    r.stalled
                )
            })
            .collect();
        out.push_str(&runs.join(",\n"));
        out.push_str("\n  ],\n  \"rows\": [\n");
        let rows: Vec<String> = self
            .rows
            .iter()
            .map(|r| {
                format!(
                    "    {{ \"id\": \"{}\", \"name\": \"{}\", \"passes\": {}, \"detail\": \"{}\" }}",
                    r.id,
                    r.name,
                    r.passes.map_or("null".to_owned(), |p| p.to_string()),
                    r.detail.replace('"', "'")
                )
            })
            .collect();
        out.push_str(&rows.join(",\n"));
        out.push_str(&format!(
            "\n  ],\n  \"enemy_eval\": \"{}/{}\"\n}}",
            self.passed(),
            self.rows.len()
        ));
        out
    }
}

// ------------------------------------------------------------------ a run

/// Which enemy a `HeroHurt` source belongs to (its target id), `None` for a source that is no warren
/// enemy's.
fn enemy_of_source(source: u32) -> Option<u32> {
    let (base, index) = (source & 0xFFFF, (source >> 16) as u16);
    match base {
        RAT_SOURCE_ID => Some(SwarmKind::Rat.target_id(usize::from(index))),
        GUARD_SOURCE_ID => Some(SwarmKind::Guard.target_id(usize::from(index))),
        SWARMER_SOURCE_ID if index >= 0x100 => Some(SPAWN_ID_BASE + u32::from(index - 0x100)),
        SWARMER_SOURCE_ID => Some(SWARMER_ID_BASE + u32::from(index)),
        _ => None,
    }
}

/// The inputs of a policy at this tick: P1 and P2 slots.
fn inputs(policy: Policy, sim: &SwarmSim) -> [RawInput; 2] {
    match policy {
        Policy::CarlDirect => [carl_direct(&sim.view()), RawInput::default()],
        Policy::DonutMobile => [donut_mobile(&sim.view()), RawInput::default()],
        Policy::Duo => [carl_direct(&sim.view()), donut_mobile(&sim.view())],
        Policy::NoInteraction => [
            with_hop_for(&sim.view(), HeroId::Carl, moving(1.0)),
            RawInput::default(),
        ],
        Policy::HoldAttackTrivial => {
            let mut raw = with_hop_for(&sim.view(), HeroId::Carl, moving(1.0));
            raw.attack = true;
            [raw, RawInput::default()]
        }
    }
}

/// The sim of a policy: the party seat and the parked hero.
fn build(root: &Path, policy: Policy) -> Result<SwarmSim, String> {
    let (party, parked) = match policy {
        Policy::CarlDirect | Policy::NoInteraction | Policy::HoldAttackTrivial => {
            (Party::Solo { uncontrolled: BOT }, Some(HeroId::Donut))
        }
        Policy::DonutMobile => (Party::Solo { uncontrolled: BOT }, Some(HeroId::Carl)),
        Policy::Duo => (Party::TwoPlayer, None),
    };
    SwarmSim::new(root, party, parked)
}

/// One run of `policy` in the warren.
pub fn run(root: &Path, policy: Policy) -> Result<RunReport, String> {
    let mut sim = build(root, policy)?;
    if policy == Policy::DonutMobile {
        sim.swap_to_donut();
    }
    let width = sim.run.kit.width as f32;
    let mut out_of_lane = 0usize;
    let mut hp_lost = [0u32; 2];
    let mut hp_prev = [
        u32::from(sim.health(HeroId::Carl)),
        u32::from(sim.health(HeroId::Donut)),
    ];
    let mut cleared = None;
    let mut defeated = None;
    let floor = sim.floor();
    let (corridor, pit) = lanes(&sim.run.loaded.encounter)?;
    let heroes_in_play = |policy: Policy| match policy {
        Policy::Duo => 2usize,
        _ => 1,
    };
    for _ in 0..HORIZON {
        let slots = inputs(policy, &sim);
        sim.step(slots);
        for (i, id) in HeroId::ALL.into_iter().enumerate() {
            let hp = u32::from(sim.health(id));
            if hp < hp_prev[i] {
                hp_lost[i] += hp_prev[i] - hp;
            }
            hp_prev[i] = hp;
        }
        // Lane check (WE-4).
        for e in sim.combat.slot_enemies().iter().filter(|e| e.alive()) {
            let Some(body) = e.death_body() else { continue };
            let Some(kind) = kind_of(e.target_id()) else {
                continue;
            };
            let (lo, hi) = match kind {
                SwarmKind::Rat => corridor,
                _ => pit,
            };
            let ok = (body.ground_y - floor).abs() < 0.5
                && body.x >= 16.0
                && body.x <= width - 16.0
                && body.x >= lo
                && body.x <= hi;
            if !ok {
                out_of_lane += 1;
            }
        }
        if cleared.is_none() && sim.combat.roster_cleared() {
            cleared = Some(sim.tick());
            break;
        }
        if sim.hero_defeats() >= heroes_in_play(policy) {
            defeated = Some(sim.tick());
            break;
        }
    }
    Ok(report(
        policy,
        &sim,
        cleared,
        defeated,
        hp_lost,
        out_of_lane,
    ))
}

fn report(
    policy: Policy,
    sim: &SwarmSim,
    cleared: Option<u64>,
    defeated: Option<u64>,
    hp_lost: [u32; 2],
    out_of_lane: usize,
) -> RunReport {
    let acts = sim.acts();
    let defeats = sim.defeats();
    let clutch_break_tick = defeats
        .iter()
        .find(|(_, id)| kind_of(*id) == Some(SwarmKind::Clutch))
        .map(|(t, _)| *t);
    let spawns: Vec<u64> = acts
        .iter()
        .filter(|(_, _, a)| matches!(a, SwarmAct::ClutchSpawn { .. }))
        .map(|(t, _, _)| *t)
        .collect();
    let spawns_after_break =
        clutch_break_tick.map_or(0, |b| spawns.iter().filter(|t| **t > b).count());
    let spawns_at_break = clutch_break_tick.map(|b| spawns.iter().filter(|t| **t <= b).count());
    // WE-7: every warren hero damage lands at least 18 ticks after that attacker's tell start.
    let hurts = sim.hurts();
    let mut short_tell_hits = 0;
    for (tick, source, _) in &hurts {
        let Some(enemy) = enemy_of_source(*source) else {
            continue;
        };
        let last_tell = acts
            .iter()
            .filter(|(t, id, a)| *id == enemy && *t <= *tick && matches!(a, SwarmAct::Tell { .. }))
            .map(|(t, _, _)| *t)
            .max();
        if last_tell.is_none_or(|t| tick - t < MIN_TELL_TO_HIT_TICKS) {
            short_tell_hits += 1;
        }
    }
    let unseen_tells = sim
        .tell_log
        .iter()
        .filter(|f| !(f.body.0 >= f.view.0 && f.body.1 <= f.view.1))
        .count();
    let end = sim.tick();
    let quiet_from = end.saturating_sub(600);
    let active_late = acts
        .iter()
        .any(|(t, _, a)| *t > quiet_from && matches!(a, SwarmAct::Tell { .. }))
        || hurts.iter().any(|(t, _, _)| *t > quiet_from)
        || defeats.iter().any(|(t, _)| *t > quiet_from);
    let events_hits = sim
        .combat
        .events
        .iter()
        .filter(|e| matches!(e, CombatEvent::HeroHurt { .. }))
        .count();
    RunReport {
        policy,
        cleared,
        defeated,
        ticks: end,
        hp_lost,
        hero_hits: events_hits,
        max_living: sim.max_living,
        clutch_spawns: spawns.len(),
        spawns_after_break,
        clutch_break_tick,
        spawns_at_break,
        short_tell_hits,
        unseen_tells,
        tells: sim.tell_log.len(),
        scatters: acts
            .iter()
            .filter(|(_, _, a)| matches!(a, SwarmAct::Scatter { .. }))
            .count(),
        out_of_lane,
        stalled: cleared.is_none() && defeated.is_none() && !active_late,
    }
}

// --------------------------------------------------------------- the gate

pub(crate) fn band(tick: Option<u64>, lo: u64, hi: u64) -> bool {
    tick.is_some_and(|t| (lo..=hi).contains(&t))
}

fn describe(r: &RunReport) -> String {
    format!(
        "cleared={} defeated={} hp_lost={:?}",
        r.cleared.map_or("no".to_owned(), |t| t.to_string()),
        r.defeated.map_or("no".to_owned(), |t| t.to_string()),
        r.hp_lost
    )
}

/// The warren rows WE-1 to WE-11 from the five runs.
pub fn warren_rows(runs: &[RunReport]) -> Vec<GateRow> {
    let by = |p: Policy| {
        runs.iter()
            .find(|r| r.policy == p)
            .expect("every policy ran")
    };
    let (carl, donut, duo, none, hold) = (
        by(Policy::CarlDirect),
        by(Policy::DonutMobile),
        by(Policy::Duo),
        by(Policy::NoInteraction),
        by(Policy::HoldAttackTrivial),
    );
    let row = |id: &'static str, name: &'static str, ok: bool, detail: String| GateRow {
        id,
        name,
        passes: Some(ok),
        detail,
    };
    let all = |f: &dyn Fn(&RunReport) -> bool| runs.iter().all(f);
    let mut rows = Vec::new();
    rows.push(row(
        "WE-1",
        "carl_direct clears in [900, 2700], Carl alive",
        band(carl.cleared, 900, 2700) && carl.defeated.is_none(),
        describe(carl),
    ));
    rows.push(row(
        "WE-2",
        "donut_mobile clears in [1000, 3000], Donut alive",
        band(donut.cleared, 1000, 3000) && donut.defeated.is_none(),
        describe(donut),
    ));
    rows.push(row(
        "WE-3",
        "duo clears in [700, 2400]",
        band(duo.cleared, 700, 2400),
        describe(duo),
    ));
    rows.push(row(
        "WE-4",
        "no softlock: every living enemy on the lane inside its pit or corridor, spawns <= 6, no stall",
        all(&|r| r.out_of_lane == 0 && r.clutch_spawns <= 6 && !r.stalled),
        format!(
            "out_of_lane={:?} spawns={:?} stalled={:?} ends={:?}",
            runs.iter().map(|r| r.out_of_lane).collect::<Vec<_>>(),
            runs.iter().map(|r| r.clutch_spawns).collect::<Vec<_>>(),
            runs.iter().map(|r| r.stalled).collect::<Vec<_>>(),
            runs.iter()
                .map(|r| (r.policy.name(), r.cleared.is_some(), r.defeated.is_some()))
                .collect::<Vec<_>>()
        ),
    ));
    rows.push(row(
        "WE-5",
        "living warren enemies <= 4 at every tick of every run",
        all(&|r| r.max_living <= 4),
        format!(
            "max_living={:?}",
            runs.iter().map(|r| r.max_living).collect::<Vec<_>>()
        ),
    ));
    rows.push(row(
        "WE-6",
        "clutch spawns <= 6, 0 after its break; carl_direct breaks it with spawns <= 3",
        all(&|r| r.clutch_spawns <= 6 && r.spawns_after_break == 0)
            && carl.spawns_at_break.is_some_and(|n| n <= 3),
        format!(
            "spawns={:?} after_break={:?} carl_spawns_at_break={:?}",
            runs.iter().map(|r| r.clutch_spawns).collect::<Vec<_>>(),
            runs.iter()
                .map(|r| r.spawns_after_break)
                .collect::<Vec<_>>(),
            carl.spawns_at_break
        ),
    ));
    rows.push(row(
        "WE-7",
        "no unseen hit: every hero damage >= 18 ticks after its attacker's tell, tell body in view",
        all(&|r| r.short_tell_hits == 0 && r.unseen_tells == 0),
        format!(
            "short_tell_hits={:?} unseen_tells={:?} tells={:?}",
            runs.iter().map(|r| r.short_tell_hits).collect::<Vec<_>>(),
            runs.iter().map(|r| r.unseen_tells).collect::<Vec<_>>(),
            runs.iter().map(|r| r.tells).collect::<Vec<_>>()
        ),
    ));
    rows.push(row(
        "WE-8",
        "hold_attack_trivial does not clear by the horizon",
        hold.cleared.is_none(),
        describe(hold),
    ));
    rows.push(row(
        "WE-9",
        "no_interaction takes >= 1 hit and does not clear",
        none.hero_hits >= 1 && none.cleared.is_none(),
        format!("{} hits={}", describe(none), none.hero_hits),
    ));
    rows.push(row(
        "WE-10",
        "damage taken: carl_direct <= 2, duo <= 2 per hero",
        carl.hp_lost[0] <= 2 && duo.hp_lost[0] <= 2 && duo.hp_lost[1] <= 2,
        format!("carl={:?} duo={:?}", carl.hp_lost, duo.hp_lost),
    ));
    rows.push(row(
        "WE-11",
        "duo logs >= 1 swarmer Scatter",
        duo.scatters >= 1,
        format!("scatters={}", duo.scatters),
    ));
    rows
}

/// Run the five policies and build the table.
pub fn evaluate(root: &Path) -> Result<Evaluation, String> {
    let mut runs = Vec::new();
    for policy in Policy::ALL {
        runs.push(run(root, policy)?);
    }
    let rows = warren_rows(&runs);
    Ok(Evaluation { runs, rows })
}

/// Write `report.txt` and `summary.json` under `dir`.
pub fn write_to(evaluation: &Evaluation, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (name, text) in [
        ("report.txt", evaluation.text()),
        ("summary.json", evaluation.json() + "\n"),
    ] {
        std::fs::write(dir.join(name), text).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

pub mod yard;

#[cfg(test)]
mod tests;
