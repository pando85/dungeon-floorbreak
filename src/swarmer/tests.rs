//! ENEMY-1: the swarm machines (swarmer, guard, clutch) and the shared tuning, headless.

use super::*;
use crate::boss::HeroView;
use crate::combat::{CARL_HAYMAKER, CARL_JAB, CARL_PUSH_KICK};
use crate::rat::{Rat, RatSpawn};

const FLOOR: f32 = 100.0;

fn t() -> &'static SwarmTuning {
    SwarmTuning::active()
}

fn carl(x: f32, grounded: bool) -> HeroView {
    HeroView {
        id: HeroId::Carl,
        present: true,
        x,
        foot_y: FLOOR,
        grounded,
        hurt: Rect {
            left: x - 12.0,
            bottom: FLOOR,
            width: 24.0,
            height: 52.0,
        },
        vulnerable: true,
        bot: false,
    }
}

fn nobody() -> HeroView {
    HeroView {
        id: HeroId::Donut,
        present: false,
        x: 0.0,
        foot_y: FLOOR,
        grounded: true,
        hurt: Rect {
            left: 0.0,
            bottom: FLOOR,
            width: 20.0,
            height: 24.0,
        },
        vulnerable: false,
        bot: true,
    }
}

fn solid(x: f32, w: f32, h: f32) -> Block {
    Block {
        rect: Rect {
            left: x,
            bottom: FLOOR,
            width: w,
            height: h,
        },
        material: crate::prototype::Material::Stone,
        intact: true,
    }
}

/// A step context: the heroes, the solids, the view `[0, 2000]` and a free token.
fn ctx<'a>(tick: u64, heroes: &'a [HeroView; 2], solids: &'a [Block]) -> SwarmCtx<'a> {
    SwarmCtx {
        tick,
        heroes,
        solids,
        walls: (0.0, 2048.0),
        view_x: (0.0, 2000.0),
        token_free: true,
    }
}

fn swarmer_at(x: f32, facing: i8) -> Swarmer {
    Swarmer::new(
        t(),
        &SwarmerSpawn {
            source_index: 5,
            x,
            floor_y: FLOOR,
            home: x,
            trigger_x: Some(0.0),
            delay_ticks: 0,
            facing,
            emerging: false,
        },
    )
}

fn guard_at(x: f32, facing: i8) -> Guard {
    Guard::new(
        t(),
        &GuardSpawn {
            index: 4,
            x,
            floor_y: FLOOR,
            home: 1600.0,
            trigger_x: Some(0.0),
            delay_ticks: 0,
            facing,
        },
    )
}

fn clutch_at(x: f32, max_living: u8) -> Clutch {
    Clutch::new(
        t(),
        &ClutchSpawn {
            index: 3,
            clutch_index: 0,
            x,
            floor_y: FLOOR,
            trigger_x: Some(0.0),
            delay_ticks: 0,
            max_living,
        },
    )
}

fn step_swarmer(s: &mut Swarmer, tick: u64, heroes: &[HeroView; 2]) -> SwarmStep {
    let mut out = SwarmStep::default();
    s.step(t(), &ctx(tick, heroes, &[]), &mut out);
    out
}

fn step_guard(g: &mut Guard, tick: u64, heroes: &[HeroView; 2], solids: &[Block]) -> SwarmStep {
    let mut out = SwarmStep::default();
    g.step(t(), &ctx(tick, heroes, solids), &mut out);
    out
}

// ------------------------------------------------------------ the tuning

#[test]
fn the_tuning_is_pinned_and_valid_and_the_display_names_live_in_data() {
    let text = TUNING_JSON;
    assert_eq!(content_hash(text), TUNING_HASH, "re-pin on purpose");
    let tuning = SwarmTuning::pinned().expect("pinned and valid");
    assert_eq!(tuning.rat.display_name, "Dungeon Rat");
    assert_eq!(tuning.swarmer.display_name, "Scatterer");
    assert_eq!(tuning.swarm_guard.display_name, "Brood Guardian");
    // A drifted file names the hash, an invalid one names the field.
    let drifted = text.replace("\"hp\": 6", "\"hp\": 7");
    assert!(matches!(
        SwarmTuning::from_json_pinned(&drifted, TUNING_HASH),
        Err(SwarmTuningError::HashMismatch { .. })
    ));
    // The values that were code constants live in data and are validated (the break radius, the swat knock
    // ticks and the wall margin).
    assert_eq!(
        (
            tuning.swarm_clutch.break_scatter_radius_px,
            tuning.rat.swat_knock_ticks,
            tuning.swarmer.swat_knock_ticks,
            tuning.rat.wall_margin_px,
            tuning.swarmer.wall_margin_px
        ),
        (96, 12, 12, 16, 16)
    );
    for (from, to, name) in [
        (
            "\"break_scatter_radius_px\": 96",
            "\"break_scatter_radius_px\": 4",
            "swarm_clutch.break_scatter_radius_px",
        ),
        (
            "\"swat_knock_ticks\": 12",
            "\"swat_knock_ticks\": 0",
            "rat.swat_knock_ticks",
        ),
        (
            "\"wall_margin_px\": 16",
            "\"wall_margin_px\": 99",
            "rat.wall_margin_px",
        ),
    ] {
        match SwarmTuning::from_json(&text.replacen(from, to, 1)) {
            Err(SwarmTuningError::Field { field, .. }) => assert_eq!(field, name),
            other => panic!("{name}: {other:?}"),
        }
    }
    let bad = text.replace("\"scatter_ticks\": 90", "\"scatter_ticks\": 0");
    match SwarmTuning::from_json(&bad) {
        Err(SwarmTuningError::Field { field, .. }) => assert_eq!(field, "swarmer.scatter_ticks"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_values_are_the_spec_values() {
    let t = t();
    assert_eq!(
        (t.rat.hp, t.swarmer.hp, t.swarm_guard.hp, t.swarm_clutch.hp),
        (1, 1, 6, 3)
    );
    assert_eq!(
        (
            t.rat.tell_ticks,
            t.swarmer.tell_ticks,
            t.swarm_guard.tell_ticks
        ),
        (24, 26, 30)
    );
    assert_eq!(
        (
            t.rat.attack_total_ticks,
            t.swarmer.attack_total_ticks,
            t.swarm_guard.attack_total_ticks
        ),
        (36, 47, 57)
    );
    assert_eq!((t.rat.cooldown_ticks, t.swarmer.cooldown_ticks), (60, 40));
    assert_eq!(
        (t.swarmer.scatter_ticks, t.swarmer.regroup_ticks_max),
        (90, 120)
    );
    assert_eq!(
        (
            t.swarm_clutch.spawn_period_ticks,
            t.swarm_clutch.spawn_total_cap
        ),
        (240, 6)
    );
    assert_eq!(
        (t.swarm_guard.zone_left_px, t.swarm_guard.zone_right_px),
        (1384, 1760)
    );
    assert_eq!(
        (t.swarm_guard.kick_knock_px, t.swarm_guard.kick_knock_ticks),
        (48, 12)
    );
}

#[test]
fn the_target_id_blocks_do_not_overlap_each_other_or_the_existing_blocks() {
    // Existing blocks (offsets from SLOT_ID_MIN): TROG +0x300, TUSK +0x500; the Bard and the Chopper +0x700, +0x740.
    let trog = SLOT_ID_MIN + 0x300..SLOT_ID_MIN + 0x340;
    let tusk = SLOT_ID_MIN + 0x500..SLOT_ID_MIN + 0x540;
    let blocks = [
        ("rat", RAT_ID_BASE..SWARMER_ID_BASE),
        ("swarmer", SWARMER_ID_BASE..SPAWN_ID_BASE),
        ("spawn", SPAWN_ID_BASE..GUARD_ID_BASE),
        ("guard", GUARD_ID_BASE..CLUTCH_ID_BASE),
        ("clutch", CLUTCH_ID_BASE..ID_BLOCK_END),
    ];
    for (i, (name, a)) in blocks.iter().enumerate() {
        assert!(a.start >= SLOT_ID_MIN, "{name}");
        for other in [&trog, &tusk] {
            assert!(
                a.end <= other.start || other.end <= a.start,
                "{name} meets an existing block"
            );
        }
        for (name_b, b) in &blocks[i + 1..] {
            assert!(
                a.end <= b.start || b.end <= a.start,
                "{name} and {name_b} overlap"
            );
        }
    }
    // A spawn row holds the cap.
    assert!(u32::from(t().swarm_clutch.spawn_total_cap) <= SPAWN_ROW);
    assert_eq!(spawn_id(0, 5), SPAWN_ID_BASE + 5);
    assert_eq!(spawn_id(1, 0), SPAWN_ID_BASE + SPAWN_ROW);
}

/// Spec section 1.1: every cell of the reach matrix, computed from the shipped boxes and the hero verbs' bands.
#[test]
fn the_reach_matrix_holds_for_every_verb_against_every_column() {
    let overlap = |a: (f32, f32), b: (i16, i16)| a.0 < f32::from(b.1) && a.1 > f32::from(b.0);
    let (jab, hay, kick) = match (CARL_JAB.shape, CARL_HAYMAKER.shape, CARL_PUSH_KICK.shape) {
        (
            crate::combat::HitShape::Box {
                y_min: j0,
                y_max: j1,
                ..
            },
            crate::combat::HitShape::Box {
                y_min: h0,
                y_max: h1,
                ..
            },
            crate::combat::HitShape::Box {
                y_min: k0,
                y_max: k1,
                ..
            },
        ) => ((j0, j1), (h0, h1), (k0, k1)),
        _ => panic!("boxes"),
    };
    let verbs: [(&str, (f32, f32)); 7] = [
        ("jab", jab),
        ("haymaker", hay),
        ("push kick", kick),
        ("bolt", (16.0, 22.0)),
        ("swat", (5.0, 11.0)),
        ("pounce", (0.0, 17.0)),
        ("stomp", (0.0, 10.0)),
    ];
    let t = t();
    let columns: [(&str, (i16, i16)); 6] = [
        ("rat", (t.rat.hurt_idle.y0, t.rat.hurt_idle.y1)),
        ("rat lunge", (t.rat.hurt_lunge.y0, t.rat.hurt_lunge.y1)),
        (
            "scatterer",
            (t.swarmer.hurt_idle.y0, t.swarmer.hurt_idle.y1),
        ),
        (
            "guardian",
            (t.swarm_guard.hurt_idle.y0, t.swarm_guard.hurt_idle.y1),
        ),
        (
            "guardian tell",
            (t.swarm_guard.hurt_tell.y0, t.swarm_guard.hurt_tell.y1),
        ),
        (
            "clutch",
            (t.swarm_clutch.hurt_intact.y0, t.swarm_clutch.hurt_intact.y1),
        ),
    ];
    // The spec's matrix, row per verb, column per kind (rat, rat lunge, scatterer, guardian, guardian tell, clutch).
    let expected: [[bool; 6]; 7] = [
        [false, false, false, false, true, false],
        [false, false, false, true, true, false],
        [false, true, false, true, true, true],
        [false, true, false, true, true, true],
        [true, true, true, true, true, true],
        [true, true, true, true, true, true],
        [true, true, true, true, true, true],
    ];
    for (row, (verb, band)) in verbs.iter().enumerate() {
        for (col, (name, y)) in columns.iter().enumerate() {
            assert_eq!(
                overlap(*band, *y),
                expected[row][col],
                "{verb} against the {name}"
            );
        }
    }
}

// ----------------------------------------------------------------- swarmer

#[test]
fn a_swarmer_tells_for_26_ticks_bites_on_28_to_32_and_rests_till_47() {
    let mut s = swarmer_at(600.0, -1);
    // Carl 30 px in front (gap 18 <= 26).
    let heroes = [carl(600.0 - 12.0 - 18.0, true), nobody()];
    let mut ticks = Vec::new();
    let mut blows = 0;
    for tick in 1..=120u64 {
        let out = step_swarmer(&mut s, tick, &heroes);
        if out.acts.iter().any(|a| matches!(a, SwarmAct::Tell { .. })) {
            ticks.push(("tell", tick));
        }
        if s.state == SwarmerState::Strike && s.attack_tick() == t().swarmer.strike_start {
            ticks.push(("bite", tick));
        }
        blows += out.blows.len();
        if s.state == SwarmerState::Hunt && !ticks.is_empty() && s.attack_tick() == 0 && tick > 60 {
            break;
        }
    }
    let tell_at = ticks.iter().find(|(k, _)| *k == "tell").unwrap().1;
    let bite_at = ticks.iter().find(|(k, _)| *k == "bite").unwrap().1;
    assert_eq!(
        bite_at - tell_at,
        28,
        "the bite hitbox opens on attack tick 28"
    );
    assert_eq!(blows, 1, "one bite per strike and hero");
}

#[test]
fn a_clutch_spawn_emerges_for_12_ticks_and_holds_its_tell_for_the_30_tick_grace() {
    let mut s = Swarmer::new(
        t(),
        &SwarmerSpawn {
            source_index: 0x100,
            x: 600.0,
            floor_y: FLOOR,
            home: 600.0,
            trigger_x: None,
            delay_ticks: 0,
            facing: -1,
            emerging: true,
        },
    );
    assert_eq!(s.state, SwarmerState::Emerge);
    assert!(s.awake(), "a spawn is woken from its first tick");
    let heroes = [carl(600.0 - 12.0 - 10.0, true), nobody()];
    let mut tell_tick = None;
    for tick in 1..=60u64 {
        let out = step_swarmer(&mut s, tick, &heroes);
        if tick == 12 {
            assert_eq!(s.state, SwarmerState::Hunt, "emerge is 12 ticks");
        }
        if tell_tick.is_none() && out.acts.iter().any(|a| matches!(a, SwarmAct::Tell { .. })) {
            tell_tick = Some(tick);
        }
    }
    assert!(
        tell_tick.is_some_and(|k| k >= 30),
        "no tell before the 30 tick grace, got {tell_tick:?}"
    );
}

#[test]
fn a_blast_slam_or_ally_stimulus_scatters_a_hunter_for_90_ticks_then_it_regroups() {
    let mut s = swarmer_at(600.0, -1);
    s.home = 640.0;
    let heroes = [carl(300.0, true), nobody()];
    step_swarmer(&mut s, 1, &heroes);
    assert_eq!(s.state, SwarmerState::Hunt);
    assert_eq!(s.scatter(t(), 560.0, Some(300.0)), Scattered::Started);
    assert_eq!(s.state, SwarmerState::Scatter);
    assert_eq!(s.facing, 1, "it runs away from the stimulus");
    let x0 = s.x;
    for tick in 2..=91u64 {
        step_swarmer(&mut s, tick, &heroes);
    }
    // 90 ticks at 2.0 px: it covered up to 180 px away from the stimulus, then regroups.
    assert_eq!(s.state, SwarmerState::Regroup, "the scatter lasts 90 ticks");
    assert!(s.x - x0 > 100.0);
    // Regroup walks back toward home until within 32 px (or 120 ticks), then hunts again.
    for tick in 92..=240u64 {
        step_swarmer(&mut s, tick, &heroes);
    }
    assert_eq!(s.state, SwarmerState::Hunt);
    // A new stimulus restarts the 90.
    assert_eq!(s.scatter(t(), 100.0, None), Scattered::Started);
    for tick in 241..=300u64 {
        step_swarmer(&mut s, tick, &heroes);
    }
    assert_eq!(s.scatter(t(), 50.0, None), Scattered::Started);
    assert_eq!(s.timer(), t().swarmer.scatter_ticks);
}

#[test]
fn a_stimulus_before_attack_tick_28_cancels_the_strike_and_after_it_the_strike_finishes_first() {
    let heroes = [carl(600.0 - 12.0 - 18.0, true), nobody()];
    // Before: scatter in the tell (tick 1 wakes it, tick 2 starts the tell).
    let mut s = swarmer_at(600.0, -1);
    step_swarmer(&mut s, 1, &heroes);
    step_swarmer(&mut s, 2, &heroes);
    assert_eq!(s.state, SwarmerState::Tell);
    assert!(s.holds_token());
    assert_eq!(s.scatter(t(), 700.0, None), Scattered::Started);
    assert_eq!(s.state, SwarmerState::Scatter);
    assert!(!s.holds_token(), "the token is released");
    // After: the committed strike (attack tick 28) finishes first and then it scatters.
    let mut s = swarmer_at(600.0, -1);
    for tick in 1..=32u64 {
        step_swarmer(&mut s, tick, &heroes);
    }
    assert!(s.attack_tick() >= 28);
    assert_eq!(s.scatter(t(), 700.0, None), Scattered::Deferred);
    assert_eq!(s.state, SwarmerState::Strike);
    let mut scattered = false;
    for tick in 31..=60u64 {
        let out = step_swarmer(&mut s, tick, &heroes);
        scattered |= out
            .acts
            .iter()
            .any(|a| matches!(a, SwarmAct::Scatter { .. }));
    }
    assert!(scattered && s.state == SwarmerState::Scatter);
}

#[test]
fn a_solid_ahead_stops_the_scatter_motion_but_not_its_timer() {
    let mut s = swarmer_at(600.0, -1);
    let heroes = [carl(300.0, true), nobody()];
    step_swarmer(&mut s, 1, &heroes);
    // A 48 px bank 40 px to the right: the swarmer runs right and is stopped.
    let wall = [solid(655.0, 64.0, 48.0)];
    assert_eq!(s.scatter(t(), 500.0, None), Scattered::Started);
    let mut out = SwarmStep::default();
    for tick in 2..=40u64 {
        s.step(t(), &ctx(tick, &heroes, &wall), &mut out);
    }
    assert!(
        s.x < 655.0 - 15.0 + 0.5,
        "the body never enters the solid: {}",
        s.x
    );
    assert!(s.timer() < t().swarmer.scatter_ticks, "the timer ran on");
}

#[test]
fn a_swat_flips_a_swarmer_for_30_ticks_with_no_damage() {
    let mut s = swarmer_at(600.0, -1);
    let heroes = [carl(520.0, true), nobody()];
    step_swarmer(&mut s, 1, &heroes);
    let hit = s.hit(t(), HitKind::Swat, 0).expect("a swat lands");
    assert!(!hit.defeated && s.hp == 1);
    assert_eq!(s.state, SwarmerState::Stun);
    for tick in 2..=31u64 {
        step_swarmer(&mut s, tick, &heroes);
    }
    assert_eq!(s.state, SwarmerState::Hunt, "30 ticks of stun");
    // Any damaging hit defeats it; a zero damage non swat hit does nothing.
    assert!(s.hit(t(), HitKind::Melee, 0).is_none());
    assert!(s.hit(t(), HitKind::Melee, 1).unwrap().defeated);
    assert!(
        s.hit(t(), HitKind::Melee, 1).is_none(),
        "a defeated swarmer takes no hit"
    );
}

// ------------------------------------------------------------------- guard

#[test]
fn the_guard_tells_30_ticks_shoves_on_33_to_38_and_rests_after_57() {
    let mut g = guard_at(1500.0, -1);
    // Carl 30 px of gap in front, near the clutch (priority).
    let heroes = [carl(1500.0 - 12.0 - 30.0, true), nobody()];
    let mut tell_tick = None;
    let mut blows = Vec::new();
    let mut rest_tick = None;
    for tick in 1..=100u64 {
        let out = step_guard(&mut g, tick, &heroes, &[]);
        if tell_tick.is_none() && out.acts.iter().any(|a| matches!(a, SwarmAct::Tell { .. })) {
            tell_tick = Some(tick);
        }
        for b in &out.blows {
            blows.push((tick, b.damage, b.knock_vx > 0.0));
        }
        if g.state == GuardState::Rest && rest_tick.is_none() {
            rest_tick = Some(tick);
        }
    }
    let t0 = tell_tick.expect("it tells");
    assert_eq!(blows.len(), 1, "one shove per strike and hero");
    // The hero is left of the clutch column (home 1600), so the knock goes away from it: to -x.
    assert_eq!(blows[0].1, 1);
    assert!(!blows[0].2, "the knock is away from the clutch");
    assert_eq!(blows[0].0 - t0, 33, "the hitbox opens on attack tick 33");
    assert_eq!(
        rest_tick.unwrap() - t0,
        57,
        "the attack lasts 57 ticks, then it rests"
    );
    assert_eq!(tell_tick, Some(3), "wake, approach, tell");
}

#[test]
fn the_guard_is_armored_through_the_tell_and_tick_38_and_takes_every_hit_with_a_flash_only() {
    let mut g = guard_at(1500.0, -1);
    let heroes = [carl(1500.0 - 12.0 - 30.0, true), nobody()];
    // Tick 1 wakes it, tick 2 starts its approach, tick 3 the tell.
    for tick in 1..=3u64 {
        step_guard(&mut g, tick, &heroes, &[]);
    }
    assert_eq!(g.state, GuardState::Tell);
    let mut out = SwarmStep::default();
    let landed = |kind, way| GuardHit {
        kind,
        damage: 1,
        way,
        player: 0,
        spec: None,
    };
    let r = g
        .hit(t(), 2, landed(HitKind::PushKick, 1), &mut out)
        .unwrap();
    assert_eq!((r.hp_left, r.defeated), (5, false));
    assert_eq!(g.state, GuardState::Tell, "no interruption, no slide");
    assert!(!g.sliding());
    assert_eq!(g.flash_left(), t().swarm_guard.flash_ticks);
    // Unarmored (after tick 38) a hit flinches it for 12 ticks; a swat does nothing.
    for tick in 4..=45u64 {
        step_guard(&mut g, tick, &heroes, &[]);
    }
    assert!(g.attack_tick() > t().swarm_guard.strike_end);
    assert!(!g.armored(t()));
    assert!(g.hit(t(), 46, landed(HitKind::Swat, 1), &mut out).is_none());
    g.hit(t(), 46, landed(HitKind::Melee, 1), &mut out).unwrap();
    assert_eq!(g.state, GuardState::Hurt);
    for tick in 47..=58u64 {
        step_guard(&mut g, tick, &heroes, &[]);
    }
    assert_eq!(g.state, GuardState::Guard, "12 ticks of hurt");
}

#[test]
fn a_push_kick_outside_the_armor_slides_the_guard_48_px_in_12_ticks_and_a_solid_is_a_wall_impact() {
    let heroes = [carl(1700.0, true), nobody()];
    let mut out = SwarmStep::default();
    let landed = |way| GuardHit {
        kind: HitKind::PushKick,
        damage: 1,
        way,
        player: 0,
        spec: Some(&CARL_PUSH_KICK),
    };
    // Open floor: 48 px in 12 ticks, 4 px per tick.
    let mut g = guard_at(1500.0, 1).resting_at(t(), 1500.0, 1);
    g.hit(t(), 1, landed(-1), &mut out).unwrap();
    assert!(g.sliding());
    for tick in 2..=13u64 {
        step_guard(&mut g, tick, &heroes, &[]);
    }
    assert!((g.x - 1452.0).abs() < 0.01, "slid 48 px, at {}", g.x);
    // A bank 17 px from the body's leading edge: the impact stops it flush, one extra damage, heavy.
    let mut g = guard_at(1384.0, 1).resting_at(t(), 1384.0, 1);
    let bank = [solid(1280.0, 64.0, 48.0)];
    g.hit(t(), 1, landed(-1), &mut out).unwrap();
    let mut impact = None;
    for tick in 2..=13u64 {
        let step = step_guard(&mut g, tick, &heroes, &bank);
        impact = impact.or(step.wall_impact);
    }
    let impact = impact.expect("the bank was met");
    assert!(
        (impact.x - 1344.0).abs() < 0.01,
        "the face of the bank: {}",
        impact.x
    );
    assert_eq!(g.hp, 4, "the kick and the impact are 2 damage in total");
    assert!(
        (g.x - (1344.0 + 23.0)).abs() < 0.01,
        "flush with the face: {}",
        g.x
    );
    assert!(!g.sliding());
    assert_eq!((impact.player, impact.damage), (0, 1));
}

#[test]
fn the_guard_never_leaves_its_zone_and_holds_the_edge_facing_its_target() {
    let t = t();
    let mut g = guard_at(1760.0, 1);
    // A hero beyond the right edge but within the alert radius of the clutch (1600 + 192 = 1792).
    let heroes = [carl(1780.0, true), nobody()];
    for tick in 1..=120u64 {
        step_guard(&mut g, tick, &heroes, &[]);
        assert!(g.x <= t.swarm_guard.zone_right_px as f32 + 0.01, "{}", g.x);
    }
    // It holds the edge and tells when the hero is in range: it does not walk past it.
    assert!(g.x <= 1760.01);
}

#[test]
fn the_guard_picks_the_hero_at_the_clutch_over_a_nearer_one() {
    let mut g = guard_at(1500.0, 1);
    // Carl near the guard (but outside the clutch priority), Donut within 64 of the clutch.
    let near = carl(1450.0, true);
    let mut at_clutch = carl(1580.0, true);
    at_clutch.id = HeroId::Donut;
    let heroes = [near, at_clutch];
    let mut out = SwarmStep::default();
    // Tick 1 wakes it, tick 2 finds a target inside the alert radius.
    g.step(t(), &ctx(1, &heroes, &[]), &mut out);
    g.step(t(), &ctx(2, &heroes, &[]), &mut out);
    assert_eq!(g.state, GuardState::Approach);
    // Tick 3: it faces the priority target (Donut, to its right).
    g.step(t(), &ctx(3, &heroes, &[]), &mut out);
    assert_eq!(g.facing, 1, "it turned to the hero at the clutch");
}

// ------------------------------------------------------------------ clutch

#[test]
fn the_clutch_has_three_hp_and_a_blast_breaks_it() {
    let mut c = clutch_at(1600.0, 4);
    let mut out = SwarmStep::default();
    assert!(
        c.hit(1, HitKind::Melee, 1, &mut out)
            .is_some_and(|r| !r.defeated)
    );
    assert!(
        c.hit(2, HitKind::Swat, 0, &mut out).is_none(),
        "a swat does nothing"
    );
    assert!(
        c.hit(3, HitKind::Melee, 1, &mut out)
            .is_some_and(|r| !r.defeated)
    );
    assert!(
        c.hit(4, HitKind::Melee, 1, &mut out)
            .is_some_and(|r| r.defeated)
    );
    assert_eq!(c.state, ClutchState::Broken);
    assert!(c.hurtbox(t()).is_none());
    assert!(c.hit(5, HitKind::Melee, 1, &mut out).is_none());
    let mut c = clutch_at(1600.0, 4);
    assert!(
        c.hit(1, HitKind::Blast, 4, &mut out)
            .is_some_and(|r| r.defeated)
    );
}

#[test]
fn the_clutch_is_due_every_240_ticks_a_blocked_spawn_waits_and_it_never_queues_two() {
    let mut c = clutch_at(1600.0, 4);
    let heroes = [carl(1500.0, true), nobody()];
    let mut out = SwarmStep::default();
    c.step(t(), &ctx(1, &heroes, &[]), &mut out);
    assert_eq!(c.state, ClutchState::Live, "the trigger wakes it");
    let mut due_at = None;
    for tick in 2..=800u64 {
        c.step(t(), &ctx(tick, &heroes, &[]), &mut out);
        if c.due() && due_at.is_none() {
            due_at = Some(tick);
        }
    }
    assert_eq!(due_at, Some(241), "due 240 ticks after the wake");
    // Four living: blocked. The spawn waits, a second one is never queued.
    assert!(!c.may_spawn(t(), 4));
    assert!(c.may_spawn(t(), 3));
    assert_eq!(c.mark_spawned(900), 0);
    assert!(!c.due(), "the spawn consumed the due flag");
    let mut next_due = None;
    for tick in 901..=1300u64 {
        c.step(t(), &ctx(tick, &heroes, &[]), &mut out);
        if c.due() && next_due.is_none() {
            next_due = Some(tick);
        }
    }
    assert_eq!(
        next_due,
        Some(900 + 240),
        "the clock restarts from the spawn"
    );
}

#[test]
fn the_clutch_spawns_six_in_all_and_is_then_spent() {
    let mut c = clutch_at(1600.0, 8);
    let heroes = [carl(1500.0, true), nobody()];
    let mut out = SwarmStep::default();
    let mut spawns = 0;
    for tick in 1..=4000u64 {
        c.step(t(), &ctx(tick, &heroes, &[]), &mut out);
        if c.may_spawn(t(), 1) {
            c.mark_spawned(tick);
            spawns += 1;
        }
    }
    assert_eq!(spawns, 6);
    assert_eq!(c.spawn_total(), 6);
    assert!(!c.may_spawn(t(), 0), "spent: no more spawns");
    assert!(c.alive(), "still a target");
}

#[test]
fn a_broken_clutch_is_never_due_again() {
    let mut c = clutch_at(1600.0, 4);
    let heroes = [carl(1500.0, true), nobody()];
    let mut out = SwarmStep::default();
    for tick in 1..=100u64 {
        c.step(t(), &ctx(tick, &heroes, &[]), &mut out);
    }
    for _ in 0..3 {
        c.hit(101, HitKind::Melee, 1, &mut out);
    }
    for tick in 102..=900u64 {
        c.step(t(), &ctx(tick, &heroes, &[]), &mut out);
        assert!(!c.due() && !c.may_spawn(t(), 0));
    }
}

// ----------------------------------------------------------- hash and acts

#[test]
fn every_machine_folds_its_state_into_the_hash() {
    #[allow(clippy::type_complexity)]
    let fold = |f: &dyn Fn(&mut dyn FnMut(u64))| {
        let mut words = Vec::new();
        f(&mut |w| words.push(w));
        words
    };
    let s0 = swarmer_at(600.0, -1);
    let mut s1 = s0.clone();
    s1.x += 1.0;
    assert_ne!(fold(&|m| s0.mix_into(m)), fold(&|m| s1.mix_into(m)));
    let g0 = guard_at(1500.0, -1);
    let mut g1 = g0.clone();
    g1.hp -= 1;
    assert_ne!(fold(&|m| g0.mix_into(m)), fold(&|m| g1.mix_into(m)));
    let c0 = clutch_at(1600.0, 4);
    let mut c1 = c0.clone();
    c1.mark_spawned(5);
    assert_ne!(fold(&|m| c0.mix_into(m)), fold(&|m| c1.mix_into(m)));
    let r0 = Rat::new(
        t(),
        &RatSpawn {
            index: 0,
            x: 600.0,
            floor_y: FLOOR,
            home: 600.0,
            trigger_x: Some(0.0),
            delay_ticks: 0,
            facing: -1,
            corridor: None,
        },
    );
    let mut r1 = r0.clone();
    r1.x += 1.0;
    assert_ne!(fold(&|m| r0.mix_into(m)), fold(&|m| r1.mix_into(m)));
}

#[test]
fn the_acts_have_distinct_codes_and_names() {
    let acts = [
        SwarmAct::Wake {
            cause: WakeCause::Proximity,
        },
        SwarmAct::Tell {
            target: HeroId::Carl,
        },
        SwarmAct::Strike,
        SwarmAct::Scatter { from_x: 5 },
        SwarmAct::Regroup,
        SwarmAct::Stun,
        SwarmAct::Hit { hp_left: 2 },
        SwarmAct::GuardWallImpact { x: 1344 },
        SwarmAct::ClutchSpawn { ordinal: 1 },
    ];
    let mut codes: Vec<u64> = acts.iter().map(|a| a.code()).collect();
    let mut names: Vec<&str> = acts.iter().map(|a| a.name()).collect();
    codes.sort_unstable();
    codes.dedup();
    names.sort_unstable();
    names.dedup();
    assert_eq!((codes.len(), names.len()), (9, 9));
    assert_eq!(SwarmAct::GuardWallImpact { x: 1344 }.fields(), "x=1344");
    // Spec section 5.3: the act is `swarm_guard_wall_impact`.
    assert_eq!(
        SwarmAct::GuardWallImpact { x: 1344 }.name(),
        "swarm_guard_wall_impact"
    );
}

#[test]
fn a_swarmer_defeat_logs_no_blast_blow_or_charge() {
    // The machine has no way to explode: a defeat is a state change and nothing else.
    let mut s = swarmer_at(600.0, -1);
    let heroes = [carl(520.0, true), nobody()];
    step_swarmer(&mut s, 1, &heroes);
    s.hit(t(), HitKind::Melee, 1).unwrap();
    let out = step_swarmer(&mut s, 2, &heroes);
    assert!(out.blows.is_empty() && out.acts.is_empty() && !out.tell_started);
    assert_eq!(s.state, SwarmerState::Down);
}
