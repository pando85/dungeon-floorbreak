//! ENEMY-2: the yard half of `enemy_eval` (`docs/01-design/floor-01-remaining-enemies.md` section 10.2): the rows
//! YE-1 to YE-12 over the same five policies as the warren, one deterministic run each on the real party
//! simulation ([`crate::yard_fixtures::YardSim`]), [`HORIZON`] ticks. The warren's rows and report are untouched
//! (their text stays byte-identical); the yard has its own report.

use std::path::Path;

use super::{GateRow, HORIZON, Policy, Span, band};
use crate::bomb_lobber::{BOMB_LOBBER_SOURCE, CHOPPER_SOURCE_ID, YardAct, YardKind};
use crate::combat::{CombatEvent, DefeatCause};
use crate::env_hazard::HazardClass;
use crate::input::RawInput;
use crate::party::HeroId;
use crate::rest_fixtures::{BOT, Party};
use crate::scene_enemy::SLOT_SOURCE_MIN;
use crate::yard_fixtures::{YardSim, carl_direct, donut_mobile, moving, with_hop_for};

/// A goblin hit must land this many ticks after the goblin's tell start (YE-6).
pub const GOBLIN_TELL_TO_HIT_TICKS: u64 = 18;
/// The first Chopper tell of `carl_direct` starts within this many ticks of Carl passing x 1264 (YE-12).
pub const FIRST_CHOPPER_TELL_TICKS: u64 = 120;
/// The Chopper trigger column (the sidecar's `trigger_x`).
const CHOPPER_TRIGGER_X: f32 = 1264.0;
/// A Bard bomb hurts only on its detonation tick: 40 tell + 6 throw + 90 fuse (YE-6).
const BOMB_MIN_TELL_TO_HIT_TICKS: u64 = 136;
/// A ram hit comes this many ticks after the Chopper's tell start (YE-6).
const RAM_MIN_TELL_TO_HIT_TICKS: u64 = 48;
/// Carl's feet are at 28 px or higher over the lane: the ram passes under (YE-8).
const RAM_TOP_PX: f32 = 28.0;

/// The measurements of one yard run.
#[derive(Debug, Clone)]
pub struct YardRunReport {
    pub policy: Policy,
    pub cleared: Option<u64>,
    pub defeated: Option<u64>,
    pub ticks: u64,
    pub hp_lost: [u32; 2],
    pub hero_hits: usize,
    pub max_living: usize,
    pub max_bombs: usize,
    pub bombs_thrown: usize,
    pub bombs_returned: usize,
    pub chopper_crashed: bool,
    /// Hero damage that landed under its attacker's minimum tell-to-hit time, and tells that began with the
    /// attacker's body not fully in view (YE-6, YE-12).
    pub short_tell_hits: usize,
    pub unseen_tells: usize,
    pub tells: usize,
    /// Ram hits on a hero whose feet were at 28 px or higher (YE-8).
    pub airborne_ram_hits: usize,
    /// A defeat by an unreturned bomb (YE-9).
    pub bomb_enemy_damage: usize,
    pub out_of_lane: usize,
    pub stalled: bool,
    /// The tick the run's first Chopper tell started, and the tick Carl first passed x 1264.
    pub first_chopper_tell: Option<u64>,
    pub carl_passed_trigger: Option<u64>,
}

/// The whole yard evaluation.
#[derive(Debug, Clone)]
pub struct YardEvaluation {
    pub runs: Vec<YardRunReport>,
    pub rows: Vec<GateRow>,
}

impl YardEvaluation {
    pub fn run(&self, policy: Policy) -> &YardRunReport {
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
        let mut out = format!(
            "enemy_eval policy_version={} horizon={HORIZON} room=yard\n",
            super::POLICY_VERSION
        );
        out.push_str("policy               cleared  defeated  ticks  hp_lost(C,D) hits bombs returned max_living\n");
        for r in &self.runs {
            out.push_str(&format!(
                "{:<20} {:<8} {:<9} {:>5}  {:>5},{:<5}  {:>4} {:>5} {:>8} {:>10}\n",
                r.policy.name(),
                r.cleared.map_or("no".to_owned(), |t| t.to_string()),
                r.defeated.map_or("no".to_owned(), |t| t.to_string()),
                r.ticks,
                r.hp_lost[0],
                r.hp_lost[1],
                r.hero_hits,
                r.bombs_thrown,
                r.bombs_returned,
                r.max_living,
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
            "  \"policy_version\": {},\n  \"horizon\": {HORIZON},\n  \"room\": \"yard\",\n  \"runs\": [\n",
            super::POLICY_VERSION
        ));
        let runs: Vec<String> = self
            .runs
            .iter()
            .map(|r| {
                format!(
                    "    {{ \"policy\": \"{}\", \"cleared\": {}, \"defeated\": {}, \"ticks\": {}, \"hp_lost\": [{}, {}], \"hero_hits\": {}, \"max_living\": {}, \"max_bombs\": {}, \"bombs_thrown\": {}, \"bombs_returned\": {}, \"chopper_crashed\": {}, \"short_tell_hits\": {}, \"unseen_tells\": {}, \"airborne_ram_hits\": {}, \"bomb_enemy_damage\": {}, \"out_of_lane\": {}, \"stalled\": {} }}",
                    r.policy.name(),
                    r.cleared.map_or("null".to_owned(), |t| t.to_string()),
                    r.defeated.map_or("null".to_owned(), |t| t.to_string()),
                    r.ticks,
                    r.hp_lost[0],
                    r.hp_lost[1],
                    r.hero_hits,
                    r.max_living,
                    r.max_bombs,
                    r.bombs_thrown,
                    r.bombs_returned,
                    r.chopper_crashed,
                    r.short_tell_hits,
                    r.unseen_tells,
                    r.airborne_ram_hits,
                    r.bomb_enemy_damage,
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

/// The lanes of YE-4, read from the yard's sidecar data (not copied): Y1 (the Bard and the goblins) lies between
/// the trigger-free approach and the grate, Y2 (the Chopper) between the grate and the tank.
pub fn lanes(enc: &crate::encounter::Encounter) -> Result<(Span, Span), String> {
    let grate = enc
        .locks
        .iter()
        .find(|l| l.id == "yard_grate")
        .map(|l| l.solid)
        .ok_or("the yard's sidecar has no lock `yard_grate`")?;
    let tank = enc
        .statics
        .iter()
        .find(|s| s.id == "tank")
        .map(|s| s.rect)
        .ok_or("the yard's sidecar has no static `tank`")?;
    Ok((
        (16.0, grate.x as f32),
        ((grate.x + grate.w) as f32, tank.x as f32),
    ))
}

fn inputs(policy: Policy, sim: &YardSim) -> [RawInput; 2] {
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

fn build(root: &Path, policy: Policy) -> Result<YardSim, String> {
    let (party, parked) = match policy {
        Policy::CarlDirect | Policy::NoInteraction | Policy::HoldAttackTrivial => {
            (Party::Solo { uncontrolled: BOT }, Some(HeroId::Donut))
        }
        Policy::DonutMobile => (Party::Solo { uncontrolled: BOT }, Some(HeroId::Carl)),
        Policy::Duo => (Party::TwoPlayer, None),
    };
    YardSim::new(root, party, parked)
}

/// One run of `policy` in the yard.
pub fn run(root: &Path, policy: Policy) -> Result<YardRunReport, String> {
    let mut sim = build(root, policy)?;
    if policy == Policy::DonutMobile {
        sim.swap_to_donut();
    }
    let width = sim.run.kit.width as f32;
    let (y1, y2) = lanes(&sim.run.loaded.encounter)?;
    let floor = sim.floor();
    let mut out_of_lane = 0usize;
    let mut hp_lost = [0u32; 2];
    let mut hp_prev = [
        u32::from(sim.health(HeroId::Carl)),
        u32::from(sim.health(HeroId::Donut)),
    ];
    let mut cleared = None;
    let mut defeated = None;
    let mut airborne_ram_hits = 0usize;
    let mut carl_passed = None;
    let heroes_in_play = if policy == Policy::Duo { 2usize } else { 1 };
    let mut ram_seen = 0usize;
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
        if carl_passed.is_none() && sim.x_of(HeroId::Carl) >= CHOPPER_TRIGGER_X {
            carl_passed = Some(sim.tick());
        }
        // Lane check (YE-4): every living slot enemy on the floor lane inside its span.
        for e in sim.combat.slot_enemies().iter().filter(|e| e.alive()) {
            let Some(body) = e.death_body() else { continue };
            let Some(kind) = YardKind::of_id(e.target_id()) else {
                continue;
            };
            let (lo, hi) = match kind {
                YardKind::Bard => y1,
                YardKind::Chopper => y2,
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
        // YE-8: a ram hit on a hero whose feet are at 28 px or higher.
        let acts = sim.acts();
        let rams: Vec<(u64, HeroId)> = acts
            .iter()
            .filter_map(|(t, _, a)| match a {
                YardAct::RamHit { target } => Some((*t, *target)),
                _ => None,
            })
            .collect();
        for (_, hero) in rams.iter().skip(ram_seen) {
            if sim.foot_of(*hero) - floor >= RAM_TOP_PX {
                airborne_ram_hits += 1;
            }
        }
        ram_seen = rams.len();
        if cleared.is_none() && sim.combat.roster_cleared() {
            cleared = Some(sim.tick());
            break;
        }
        if sim.hero_defeats() >= heroes_in_play {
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
        airborne_ram_hits,
        carl_passed,
    ))
}

#[allow(clippy::too_many_arguments)]
fn report(
    policy: Policy,
    sim: &YardSim,
    cleared: Option<u64>,
    defeated: Option<u64>,
    hp_lost: [u32; 2],
    out_of_lane: usize,
    airborne_ram_hits: usize,
    carl_passed_trigger: Option<u64>,
) -> YardRunReport {
    let acts = sim.acts();
    let hurts = sim.hurts();
    let events = &sim.combat.events;
    // YE-6: every yard hero damage lands after the attacker's tell by its minimum.
    let goblin_tells: Vec<(u64, u32)> = events
        .iter()
        .filter_map(|e| match *e {
            CombatEvent::GoblinTell { tick, goblin } => Some((tick, goblin)),
            _ => None,
        })
        .collect();
    let last_yard_tell = |tick: u64, kind: YardKind| {
        acts.iter()
            .filter(|(t, id, a)| {
                *t <= tick
                    && YardKind::of_id(*id) == Some(kind)
                    && matches!(a, YardAct::Tell { .. })
            })
            .map(|(t, _, _)| *t)
            .max()
    };
    let mut short_tell_hits = 0;
    for (tick, source, _) in &hurts {
        let short = if *source == BOMB_LOBBER_SOURCE {
            last_yard_tell(*tick, YardKind::Bard)
                .is_none_or(|t| tick - t < BOMB_MIN_TELL_TO_HIT_TICKS)
        } else if *source & 0xFFFF == CHOPPER_SOURCE_ID {
            last_yard_tell(*tick, YardKind::Chopper)
                .is_none_or(|t| tick - t < RAM_MIN_TELL_TO_HIT_TICKS)
        } else if *source < SLOT_SOURCE_MIN {
            goblin_tells
                .iter()
                .filter(|(t, g)| *g == *source && *t <= *tick)
                .map(|(t, _)| *t)
                .max()
                .is_none_or(|t| tick - t < GOBLIN_TELL_TO_HIT_TICKS)
        } else {
            false
        };
        if short {
            short_tell_hits += 1;
        }
    }
    let unseen_tells = sim
        .tell_log
        .iter()
        .filter(|f| !(f.body.0 >= f.view.0 && f.body.1 <= f.view.1))
        .count();
    let returns: Vec<u64> = acts
        .iter()
        .filter(|(_, _, a)| matches!(a, YardAct::BombReturned { .. }))
        .map(|(t, _, _)| *t)
        .collect();
    // YE-9: an unreturned bomb's burst that defeated anything.
    let mut bomb_enemy_damage = 0;
    for e in events {
        if let CombatEvent::EnemyDefeated {
            tick,
            cause: DefeatCause::Explosion { charge, .. },
            ..
        } = e
            && sim.combat.is_bomb_slot(*charge as usize)
            && !returns.iter().any(|r| r <= tick)
        {
            bomb_enemy_damage += 1;
        }
    }
    let chopper_crashed = events.iter().any(|e| {
        matches!(
            e,
            CombatEvent::EnemyDefeated {
                cause: DefeatCause::Environment {
                    class: HazardClass::Impact,
                    ..
                },
                ..
            }
        )
    });
    let end = sim.tick();
    let quiet_from = end.saturating_sub(600);
    let active_late = acts
        .iter()
        .any(|(t, _, a)| *t > quiet_from && matches!(a, YardAct::Tell { .. }))
        || hurts.iter().any(|(t, _, _)| *t > quiet_from)
        || sim.defeats().iter().any(|(t, _)| *t > quiet_from)
        || goblin_tells.iter().any(|(t, _)| *t > quiet_from);
    let first_chopper_tell = acts
        .iter()
        .find(|(_, id, a)| {
            YardKind::of_id(*id) == Some(YardKind::Chopper) && matches!(a, YardAct::Tell { .. })
        })
        .map(|(t, _, _)| *t);
    YardRunReport {
        policy,
        cleared,
        defeated,
        ticks: end,
        hp_lost,
        hero_hits: events
            .iter()
            .filter(|e| matches!(e, CombatEvent::HeroHurt { .. }))
            .count(),
        max_living: sim.max_living,
        max_bombs: sim.max_bombs,
        bombs_thrown: acts
            .iter()
            .filter(|(_, _, a)| matches!(a, YardAct::Throw { .. }))
            .count(),
        bombs_returned: returns.len(),
        chopper_crashed,
        short_tell_hits,
        unseen_tells,
        tells: sim.tell_log.len(),
        airborne_ram_hits,
        bomb_enemy_damage,
        out_of_lane,
        stalled: cleared.is_none() && defeated.is_none() && !active_late,
        first_chopper_tell,
        carl_passed_trigger,
    }
}

fn describe(r: &YardRunReport) -> String {
    format!(
        "cleared={} defeated={} hp_lost={:?}",
        r.cleared.map_or("no".to_owned(), |t| t.to_string()),
        r.defeated.map_or("no".to_owned(), |t| t.to_string()),
        r.hp_lost
    )
}

/// The yard rows YE-1 to YE-12 from the five runs.
pub fn yard_rows(runs: &[YardRunReport], bards: usize) -> Vec<GateRow> {
    let by = |p: Policy| {
        runs.iter()
            .find(|r| r.policy == p)
            .expect("every policy ran")
    };
    let (carl, donut, duo, none) = (
        by(Policy::CarlDirect),
        by(Policy::DonutMobile),
        by(Policy::Duo),
        by(Policy::NoInteraction),
    );
    let row = |id: &'static str, name: &'static str, ok: bool, detail: String| GateRow {
        id,
        name,
        passes: Some(ok),
        detail,
    };
    let all = |f: &dyn Fn(&YardRunReport) -> bool| runs.iter().all(f);
    let mut rows = Vec::new();
    rows.push(row(
        "YE-1",
        "carl_direct clears in [900, 2700], Carl alive",
        band(carl.cleared, 900, 2700) && carl.defeated.is_none(),
        describe(carl),
    ));
    rows.push(row(
        "YE-2",
        "donut_mobile clears in [1000, 3200], Donut alive",
        band(donut.cleared, 1000, 3200) && donut.defeated.is_none(),
        describe(donut),
    ));
    rows.push(row(
        "YE-3",
        "duo clears in [700, 2400]",
        band(duo.cleared, 700, 2400),
        describe(duo),
    ));
    rows.push(row(
        "YE-4",
        "no softlock: every living enemy on the lane inside its pit, no stall",
        all(&|r| r.out_of_lane == 0 && !r.stalled),
        format!(
            "out_of_lane={:?} stalled={:?} ends={:?}",
            runs.iter().map(|r| r.out_of_lane).collect::<Vec<_>>(),
            runs.iter().map(|r| r.stalled).collect::<Vec<_>>(),
            runs.iter()
                .map(|r| (r.policy.name(), r.cleared.is_some(), r.defeated.is_some()))
                .collect::<Vec<_>>()
        ),
    ));
    rows.push(row(
        "YE-5",
        "living yard enemies <= 4 at every tick of every run",
        all(&|r| r.max_living <= 4),
        format!(
            "max_living={:?}",
            runs.iter().map(|r| r.max_living).collect::<Vec<_>>()
        ),
    ));
    rows.push(row(
        "YE-6",
        "no unseen hit: bomb >= 136, ram >= 48, goblin >= 18 ticks after the tell, tell body in view",
        all(&|r| r.short_tell_hits == 0 && r.unseen_tells == 0),
        format!(
            "short_tell_hits={:?} unseen_tells={:?} tells={:?}",
            runs.iter().map(|r| r.short_tell_hits).collect::<Vec<_>>(),
            runs.iter().map(|r| r.unseen_tells).collect::<Vec<_>>(),
            runs.iter().map(|r| r.tells).collect::<Vec<_>>()
        ),
    ));
    rows.push(row(
        "YE-7",
        "carl_direct returns >= 1 bomb by kick and wrecks the Chopper by a crash",
        carl.bombs_returned >= 1 && carl.chopper_crashed,
        format!(
            "returned={} crashed={}",
            carl.bombs_returned, carl.chopper_crashed
        ),
    ));
    rows.push(row(
        "YE-8",
        "no ram hit on a hero whose feet are at >= 28 px",
        all(&|r| r.airborne_ram_hits == 0),
        format!(
            "airborne_ram_hits={:?}",
            runs.iter().map(|r| r.airborne_ram_hits).collect::<Vec<_>>()
        ),
    ));
    rows.push(row(
        "YE-9",
        "no Bard bomb damages an enemy before a return; at most one live bomb per Bard",
        all(&|r| r.bomb_enemy_damage == 0 && r.max_bombs <= bards),
        format!(
            "bomb_enemy_damage={:?} max_bombs={:?}",
            runs.iter().map(|r| r.bomb_enemy_damage).collect::<Vec<_>>(),
            runs.iter().map(|r| r.max_bombs).collect::<Vec<_>>()
        ),
    ));
    rows.push(row(
        "YE-10",
        "damage taken: carl_direct <= 3, duo <= 3 per hero",
        carl.hp_lost[0] <= 3 && duo.hp_lost[0] <= 3 && duo.hp_lost[1] <= 3,
        format!("carl={:?} duo={:?}", carl.hp_lost, duo.hp_lost),
    ));
    rows.push(row(
        "YE-11",
        "no_interaction takes >= 1 hit and does not clear",
        none.hero_hits >= 1 && none.cleared.is_none(),
        format!("{} hits={}", describe(none), none.hero_hits),
    ));
    let prompt = carl
        .first_chopper_tell
        .zip(carl.carl_passed_trigger)
        .is_some_and(|(tell, passed)| tell >= passed && tell - passed <= FIRST_CHOPPER_TELL_TICKS);
    rows.push(row(
        "YE-12",
        "no Bard or Chopper tells with its body outside the view; carl_direct's first Chopper tell within 120 ticks of passing x 1264",
        all(&|r| r.unseen_tells == 0) && prompt,
        format!(
            "unseen_tells={:?} first_chopper_tell={:?} carl_passed_trigger={:?}",
            runs.iter().map(|r| r.unseen_tells).collect::<Vec<_>>(),
            carl.first_chopper_tell,
            carl.carl_passed_trigger
        ),
    ));
    rows
}

/// Run the five policies and build the table.
pub fn evaluate(root: &Path) -> Result<YardEvaluation, String> {
    let mut runs = Vec::new();
    for policy in Policy::ALL {
        runs.push(run(root, policy)?);
    }
    let rows = yard_rows(&runs, 1);
    Ok(YardEvaluation { runs, rows })
}

/// Write `report.txt` and `summary.json` under `dir`.
pub fn write_to(evaluation: &YardEvaluation, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (name, text) in [
        ("report.txt", evaluation.text()),
        ("summary.json", evaluation.json() + "\n"),
    ] {
        std::fs::write(dir.join(name), text).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}
