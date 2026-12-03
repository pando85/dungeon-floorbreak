//! ENEMY-2: the Goblin Bomb Bard's domain tests (`docs/01-design/floor-01-remaining-enemies.md` section 7): the
//! pinned tuning, the reach matrix, the tell and the throw timing, a hit that cancels a throw, one live bomb, the
//! in-view rule, the retreat and the knock into a wall.

use super::*;
use crate::boss::HeroView;
use crate::prototype::{Block, Material};

fn rect(left: f32, bottom: f32, w: f32, h: f32) -> Rect {
    Rect {
        left,
        bottom,
        width: w,
        height: h,
    }
}

fn hero(x: f32) -> HeroView {
    HeroView {
        id: HeroId::Carl,
        present: true,
        x,
        foot_y: 0.0,
        grounded: true,
        hurt: rect(x - 12.0, 0.0, 24.0, 52.0),
        vulnerable: true,
        bot: false,
    }
}

fn parked_donut() -> HeroView {
    HeroView {
        id: HeroId::Donut,
        present: false,
        x: 0.0,
        foot_y: 0.0,
        grounded: true,
        hurt: rect(0.0, 0.0, 20.0, 24.0),
        vulnerable: false,
        bot: true,
    }
}

fn floor() -> Block {
    Block {
        rect: rect(0.0, -40.0, 2048.0, 40.0),
        material: Material::Stone,
        intact: true,
    }
}

struct Rig {
    bard: Bard,
    solids: Vec<Block>,
    hero_x: f32,
    view: (f32, f32),
    tick: u64,
}

impl Rig {
    fn new(x: f32, hero_x: f32) -> Self {
        let t = YardTuning::active();
        Self {
            bard: Bard::new(
                t,
                &BardSpawn {
                    index: 0,
                    x,
                    floor_y: 0.0,
                    home: x,
                    trigger_x: Some(0.0),
                    delay_ticks: 0,
                    facing: -1,
                },
            ),
            solids: vec![floor()],
            hero_x,
            view: (hero_x - 96.0, hero_x - 96.0 + 640.0),
            tick: 0,
        }
    }

    fn step(&mut self) -> YardStep {
        self.tick += 1;
        let heroes = [hero(self.hero_x), parked_donut()];
        let ctx = SwarmCtx {
            tick: self.tick,
            heroes: &heroes,
            solids: &self.solids,
            walls: (0.0, 2048.0),
            view_x: self.view,
            token_free: true,
        };
        let mut out = YardStep::default();
        self.bard.step(YardTuning::active(), &ctx, &mut out);
        out
    }

    /// Step until the first tell starts, then return its tick.
    fn until_tell(&mut self) -> u64 {
        for _ in 0..600 {
            if self
                .step()
                .acts
                .iter()
                .any(|a| matches!(a, YardAct::Tell { .. }))
            {
                return self.tick;
            }
        }
        panic!("the Bard never told");
    }
}

#[test]
fn the_tuning_is_pinned_valid_and_the_bomb_hurts_heroes_only() {
    let t = YardTuning::pinned().expect("the shipped yard data is pinned and valid");
    assert_eq!(content_hash(TUNING_JSON), TUNING_HASH);
    assert!(matches!(
        YardTuning::from_json_pinned(TUNING_JSON, TUNING_HASH ^ 1),
        Err(YardTuningError::HashMismatch { .. })
    ));
    let p = t.bomb_lobber.bomb_profile.profile();
    assert_eq!(p.hero_damage, HeroDamagePolicy::AllHeroes);
    assert_eq!(
        (p.core_radius, p.outer_radius, p.boss_damage, p.hero_hp),
        (0.0, 40.0, 0, 1)
    );
    assert_eq!(p.hero_source, BOMB_LOBBER_SOURCE);
    assert!(!p.breaks_structures);
    // A bomb that hurt an enemy is a data error, not a tuning choice.
    let bad = TUNING_JSON.replace("\"outer_damage\": 0", "\"outer_damage\": 1");
    assert!(YardTuning::from_json(&bad).is_err());
    assert_eq!(t.bomb_lobber.hp, 3);
    assert_eq!(t.sidecar_ram.hp, 8);
}

#[test]
fn the_yard_id_blocks_are_disjoint_from_every_other_block() {
    assert_eq!(BARD_ID_BASE, SLOT_ID_MIN + 0x700);
    assert_eq!(CHOPPER_ID_BASE, SLOT_ID_MIN + 0x740);
    // The warren's blocks end where the yard's begin; the troglodyte (+0x300) and Tuskling (+0x500) blocks lie below.
    assert_eq!(crate::swarmer::ID_BLOCK_END, BARD_ID_BASE);
    assert!(is_yard_id(BARD_ID_BASE) && is_yard_id(CHOPPER_ID_BASE + 3));
    assert!(!is_yard_id(SLOT_ID_MIN + 0x6FF) && !is_yard_id(ID_BLOCK_END));
    assert_eq!(YardKind::of_id(BARD_ID_BASE + 2), Some(YardKind::Bard));
    assert_eq!(YardKind::of_id(CHOPPER_ID_BASE), Some(YardKind::Chopper));
    // The two sources are distinct from the warren's and from every goblin index.
    const { assert!(BOMB_LOBBER_SOURCE >= crate::scene_enemy::SLOT_SOURCE_MIN) };
    assert_ne!(BOMB_LOBBER_SOURCE & 0xFFFF, CHOPPER_SOURCE_ID);
    assert_ne!(BOMB_LOBBER_SOURCE, crate::swarmer::RAT_SOURCE_ID);
}

/// Section 1.1: the Bard and the Chopper meet every grounded verb band (jab, haymaker, push kick, bolt, swat, pounce,
/// stomp) in their idle hurtboxes.
#[test]
fn every_verb_band_meets_the_bard_and_the_chopper() {
    let t = YardTuning::active();
    for (name, b) in [
        ("bard", t.bomb_lobber.hurt_idle),
        ("chopper", t.sidecar_ram.hurt),
    ] {
        for (verb, lo, hi) in [
            ("jab", 29, 35),
            ("haymaker", 27, 38),
            ("push kick", 18, 28),
            ("bolt", 16, 22),
            ("swat", 5, 11),
            ("pounce", 0, 17),
            ("stomp", 0, 10),
        ] {
            assert!(b.y0 < hi && lo < b.y1, "{verb} meets the {name}");
        }
    }
}

#[test]
fn the_bomb_leaves_the_hand_on_attack_tick_46_and_the_tell_is_forty_ticks() {
    let t = YardTuning::active();
    let mut rig = Rig::new(900.0, 740.0);
    let started = rig.until_tell();
    assert_eq!(rig.bard.state, BardState::Tell);
    let mut thrown_at = None;
    for _ in 0..80 {
        let out = rig.step();
        if let Some(launch) = out.throw {
            thrown_at = Some((rig.tick, launch));
            assert!(
                out.acts
                    .iter()
                    .any(|a| matches!(a, YardAct::Throw { ordinal: 0 }))
            );
            break;
        }
    }
    let (tick, launch) = thrown_at.expect("a bomb");
    assert_eq!(tick - started, 46, "attack tick 46");
    assert_eq!(
        (t.bomb_lobber.tell_ticks, t.bomb_lobber.swing_ticks),
        (40, 7)
    );
    // Spawn point 25 px ahead and 35 px up; it flies toward the hero at the clamped speed.
    assert_eq!(launch.x, 900.0 - 25.0);
    assert_eq!(launch.y, 35.0);
    assert!(launch.vx < 0.0 && launch.vx.abs() >= 60.0 && launch.vx.abs() <= 240.0);
    assert_eq!(launch.vy, 300.0);
    assert!(rig.bard.bomb_live());
}

#[test]
fn a_hit_during_the_tell_cancels_the_throw_and_a_swat_only_before_the_bomb_leaves() {
    let t = YardTuning::active();
    let mut rig = Rig::new(900.0, 740.0);
    rig.until_tell();
    for _ in 0..30 {
        rig.step();
    }
    let mut out = YardStep::default();
    let hit = BardHit {
        kind: HitKind::Melee,
        damage: 1,
        way: 1,
        player: 0,
        spec: None,
    };
    let outcome = rig.bard.hit(t, rig.tick, hit, &mut out).unwrap();
    assert_eq!(outcome.hp_left, 2);
    assert_eq!(rig.bard.state, BardState::Hurt);
    // The flinch and the beat after it: no bomb leaves, and no bomb is live (no drop either).
    let mut thrown = 0;
    for _ in 0..13 {
        thrown += usize::from(rig.step().throw.is_some());
    }
    assert_eq!(thrown, 0, "no bomb, no drop");
    assert!(!rig.bard.bomb_live());
    // A swat does nothing in Position, and cancels a tell.
    let swat = BardHit {
        kind: HitKind::Swat,
        damage: 0,
        ..hit
    };
    let mut out = YardStep::default();
    assert!(
        rig.bard.hit(t, rig.tick, swat, &mut out).is_none() || rig.bard.state == BardState::Hurt
    );
    let mut rig = Rig::new(900.0, 740.0);
    rig.until_tell();
    let mut out = YardStep::default();
    assert!(rig.bard.hit(t, rig.tick, swat, &mut out).is_some());
    assert_eq!(rig.bard.state, BardState::Hurt);
    assert_eq!(rig.bard.hp, 3, "a swat deals no damage");
}

#[test]
fn one_live_bomb_per_bard_and_the_next_tell_waits_for_the_burst_plus_the_rest() {
    let t = YardTuning::active();
    let mut rig = Rig::new(900.0, 740.0);
    rig.until_tell();
    let mut thrown = false;
    for _ in 0..200 {
        let out = rig.step();
        thrown |= out.throw.is_some();
        assert!(
            !thrown || !out.acts.iter().any(|a| matches!(a, YardAct::Tell { .. })),
            "no tell while a bomb is live"
        );
    }
    assert!(thrown && rig.bard.bomb_live());
    // The scene tells it the burst at tick B: no tell before B + 60, then it tells again.
    let burst = rig.tick;
    rig.bard.on_burst(t, burst);
    let mut told_at = None;
    for _ in 0..200 {
        if rig
            .step()
            .acts
            .iter()
            .any(|a| matches!(a, YardAct::Tell { .. }))
        {
            told_at = Some(rig.tick);
            break;
        }
    }
    assert!(told_at.unwrap() >= burst + u64::from(t.bomb_lobber.rest_after_burst_ticks));
}

#[test]
fn it_never_tells_with_its_body_out_of_view_and_walks_toward_the_hero_inside_the_leash() {
    let mut rig = Rig::new(900.0, 700.0);
    // The view's right edge is left of the Bard's body even at the end of its leash (740): out of view.
    rig.view = (0.0, 600.0);
    let x0 = rig.bard.x;
    for _ in 0..300 {
        let out = rig.step();
        assert!(out.acts.iter().all(|a| !matches!(a, YardAct::Tell { .. })));
    }
    assert!(rig.bard.x < x0, "it walks toward the hero");
    assert!(rig.bard.x >= 900.0 - 160.0 - 0.01, "inside the leash");
    // Into view: it tells.
    rig.view = (rig.bard.x - 400.0, rig.bard.x + 240.0);
    rig.until_tell();
    assert_eq!(rig.bard.state, BardState::Tell);
}

#[test]
fn too_close_it_retreats_and_throws_anyway_when_blocked() {
    let mut rig = Rig::new(900.0, 850.0);
    // A wall behind it (to its right): the retreat is blocked at once.
    rig.solids.push(Block {
        rect: rect(930.0, 0.0, 64.0, 32.0),
        material: Material::Stone,
        intact: true,
    });
    let mut saw_retreat = false;
    let mut told = false;
    for _ in 0..200 {
        let out = rig.step();
        saw_retreat |= rig.bard.state == BardState::Retreat;
        if out.acts.iter().any(|a| matches!(a, YardAct::Tell { .. })) {
            told = true;
            break;
        }
    }
    assert!(saw_retreat && told, "blocked, it throws anyway");
}

#[test]
fn a_push_kick_knocks_it_and_a_solid_at_the_end_is_a_wall_impact() {
    let t = YardTuning::active();
    let mut rig = Rig::new(1000.0, 700.0);
    rig.solids.push(Block {
        rect: rect(1024.0, 0.0, 64.0, 32.0),
        material: Material::Stone,
        intact: true,
    });
    let mut out = YardStep::default();
    let kick = BardHit {
        kind: HitKind::PushKick,
        damage: 1,
        way: 1,
        player: 0,
        spec: Some(&crate::combat::CARL_PUSH_KICK),
    };
    let outcome = rig.bard.hit(t, rig.tick, kick, &mut out).unwrap();
    assert_eq!(outcome.hp_left, 2);
    let mut impact = None;
    let mut flush = 0.0;
    for _ in 0..20 {
        let out = rig.step();
        if out.wall_impact.is_some() {
            impact = out.wall_impact;
            flush = rig.bard.idle_body(t, rig.bard.x).right();
        }
    }
    let impact = impact.expect("it met the cart");
    assert_eq!(
        (impact.damage, impact.player, impact.defeated),
        (1, 0, false)
    );
    assert_eq!(rig.bard.hp, 1, "the kick and the impact");
    // The body stops flush with the face.
    assert!((flush - 1024.0).abs() < 0.01, "{flush}");
}

#[test]
fn a_returned_blast_kills_and_the_state_hash_changes_with_the_throw() {
    let t = YardTuning::active();
    let mut rig = Rig::new(900.0, 740.0);
    let mut h = Vec::new();
    rig.bard.mix_into(&mut |v| h.push(v));
    rig.until_tell();
    let mut h2 = Vec::new();
    rig.bard.mix_into(&mut |v| h2.push(v));
    assert_ne!(h, h2);
    let mut out = YardStep::default();
    let blast = BardHit {
        kind: HitKind::Blast,
        damage: 4,
        way: 1,
        player: 0,
        spec: None,
    };
    let outcome = rig.bard.hit(t, rig.tick, blast, &mut out).unwrap();
    assert!(outcome.defeated);
    assert!(!rig.bard.alive());
    assert!(rig.bard.hurtbox(t).is_none());
}
