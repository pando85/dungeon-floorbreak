//! EXT-3 tests: REW-06 (notoriety) and REW-07 (grant resolution), the `spn_*`
//! list of docs/07-agents/f01-extras-workorder.md section 5.

use crate::combat::{CombatEvent, DefeatCause, ForceTier, MoveId};
use crate::party::HeroId;
use crate::rewards::cards::{Choice, HumanSlots};
use crate::rewards::events::{HeroSources, SourceAuthority};
use crate::rewards::notoriety::HeroNotoriety;
use crate::rewards::runtime::RewardsRuntime;
use crate::rewards::snapshot::{RewardSnapshot, SnapshotError};
use crate::rewards::sponsor::{self, DeliveryResult, GrantResult};
use crate::rewards::stage::{FLOOR_F01, FloorModifierId};

const BOTH: HeroSources = HeroSources::BOTH_HUMAN;
const RUN: [&str; 20] = [
    "act1_chase",
    "act1_shore",
    "act1_guild",
    "corral",
    "rest_refuge",
    "warren",
    "hoarder",
    "boiler",
    "dozer",
    "yard",
    "hazards",
    "ring_court",
    "ring_split",
    "rest_camp",
    "trog_run",
    "trog_strength",
    "juicer",
    "rest_aftermath",
    "mastery",
    "bos",
];

fn rf(id: &str) -> FloorModifierId {
    FloorModifierId::new(id).unwrap()
}

/// A floor that cleared the first `n` rooms of the run.
fn floor_through(n: usize) -> RewardSnapshot {
    let mut snap = RewardSnapshot::fresh(FLOOR_F01);
    for room in &RUN[..n] {
        snap = snap.at_stage_clear(room).unwrap().1;
    }
    snap
}

fn at(room: &str) -> usize {
    RUN.iter().position(|r| *r == room).unwrap()
}

fn live_runtime() -> RewardsRuntime {
    let mut rt = RewardsRuntime::new();
    rt.enter_room("warren", true);
    rt
}

fn hit(tick: u64, mv: MoveId, target: u32) -> CombatEvent {
    CombatEvent::Hit {
        tick,
        move_id: mv,
        instance: 1,
        target,
        damage: 1,
        health_left: 2,
        hit_stop: 0,
    }
}

fn slam(tick: u64, launch: u32, goblin: u32, hero: u32) -> CombatEvent {
    CombatEvent::WallSlam {
        tick,
        launch,
        goblin,
        instigator: Some(hero),
    }
}

fn contact(tick: u64, launch: u32, source: u32, target: u32, hero: u32) -> CombatEvent {
    CombatEvent::BodyContact {
        tick,
        launch,
        source,
        target,
        instigator: Some(hero),
    }
}

fn defeat(tick: u64, target: u32, hero: Option<u32>) -> CombatEvent {
    CombatEvent::EnemyDefeated {
        tick,
        target,
        cause: DefeatCause::Melee,
        force: ForceTier::Routine,
        instigator: hero,
    }
}

/// One showy round of `hero` on the targets `a` and `b`: two moves on `a`
/// (chained impact), a wall crash of `a` and a body contact on `b`. Rounds are
/// 400 ticks apart, so each is its own chain.
fn round(rt: &mut RewardsRuntime, t0: u64, a: u32, b: u32, hero: HeroId, src: HeroSources) {
    let (first, second, who) = match hero {
        HeroId::Carl => (MoveId::Jab, MoveId::PushKick, 0),
        HeroId::Donut => (MoveId::Pounce, MoveId::MagicMissile, 1),
    };
    rt.observe(&hit(t0, first, a), src);
    rt.observe(&hit(t0 + 10, second, a), src);
    rt.observe(&slam(t0 + 20, a + 100, a, who), src);
    rt.observe(&contact(t0 + 30, a + 100, a, b, who), src);
}

/// Rounds until the hero's notoriety holds at least `points`.
fn show(rt: &mut RewardsRuntime, hero: HeroId, src: HeroSources, points: u16) {
    let mut n = 0u32;
    while rt.sponsor_state().notoriety.hero(hero).points < points {
        round(
            rt,
            1000 + 400 * u64::from(n),
            10 + 3 * n,
            11 + 3 * n,
            hero,
            src,
        );
        n += 1;
        assert!(n < 40, "the stream never reaches {points} points");
    }
}

fn state(rt: &RewardsRuntime, hero: HeroId) -> HeroNotoriety {
    *rt.sponsor_state().notoriety.hero(hero)
}

// ---- REW-06 ------------------------------------------------------------------

#[test]
fn spn_anticipation_zero() {
    let mut rt = live_runtime();
    for t in 1..400 {
        rt.observe(&CombatEvent::GoblinTell { tick: t, goblin: 0 }, BOTH);
        rt.observe(
            &CombatEvent::LedgerFact {
                tick: t,
                fact: "anticipation",
            },
            BOTH,
        );
    }
    assert!(rt.sponsor_state().is_fresh());
}

#[test]
fn spn_humiliation_zero() {
    let mut rt = live_runtime();
    for t in 1..50 {
        rt.observe(
            &CombatEvent::HeroHurt {
                tick: t,
                source: 0,
                health_left: 2,
                hero: HeroId::Carl,
            },
            BOTH,
        );
        rt.observe(
            &CombatEvent::HeroDefeated {
                tick: t,
                hero: HeroId::Donut,
            },
            BOTH,
        );
    }
    assert!(rt.sponsor_state().is_fresh());
}

#[test]
fn spn_feat_counts_once() {
    let mut rt = live_runtime();
    let weight = u16::from(sponsor::tuning().notoriety.feat_weight);
    let pile = crate::pile_boss::PILE_BOSS_ID;
    rt.observe(&defeat(10, pile, Some(0)), BOTH);
    assert_eq!(state(&rt, HeroId::Carl).points, weight);
    // The same feat again, by anyone, counts nothing.
    rt.observe(&defeat(20, pile, Some(1)), BOTH);
    assert_eq!(state(&rt, HeroId::Donut).points, 0);
    assert_eq!(state(&rt, HeroId::Carl).points, weight);
    // The other feat is its own, once.
    rt.observe(&defeat(30, crate::boss::BOSS_ENEMY_ID, Some(1)), BOTH);
    rt.observe(&defeat(40, crate::boss::BOSS_ENEMY_ID, Some(1)), BOTH);
    assert_eq!(state(&rt, HeroId::Donut).points, weight);
    assert_eq!(rt.sponsor_state().notoriety.feats, 0b11);
    // A routine defeat is no feat; a dark broadcast counts none.
    let mut dark = RewardsRuntime::new();
    dark.enter_room("act1_chase", false);
    dark.observe(&defeat(10, pile, Some(0)), BOTH);
    assert!(dark.sponsor_state().is_fresh());
}

#[test]
fn spn_uncapped_spike_zero() {
    // Notoriety is a function of the combat facts alone: the module reads no
    // audience type, so a viewer spike of any size has nowhere to enter.
    for (name, text) in [
        ("notoriety", include_str!("notoriety.rs")),
        ("sponsor", include_str!("sponsor.rs")),
    ] {
        let code: String = text
            .lines()
            .take_while(|l| !l.starts_with("#[cfg(test)]"))
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for banned in [
            "AudienceState",
            "AudienceView",
            "HudRuntime",
            "CineAdapter",
            "audience::",
        ] {
            assert!(!code.contains(banned), "{name} reads {banned}");
        }
    }
    // The same fact stream gives the same notoriety however often it is replayed.
    let run = || {
        let mut rt = live_runtime();
        show(&mut rt, HeroId::Carl, BOTH, 8);
        state(&rt, HeroId::Carl)
    };
    assert_eq!(run(), run());
}

#[test]
fn spn_restart_dedupe() {
    let mut rt = live_runtime();
    show(&mut rt, HeroId::Carl, BOTH, 4);
    let before = state(&rt, HeroId::Carl);
    assert!(before.points >= 4);
    // A restart rolls the room back to its entry state ...
    rt.observe(
        &CombatEvent::Restart {
            tick: 9000,
            deaths: 1,
        },
        BOTH,
    );
    assert!(rt.sponsor_state().is_fresh());
    // ... and playing the same room again earns the same, not double.
    show(&mut rt, HeroId::Carl, BOTH, 4);
    assert_eq!(state(&rt, HeroId::Carl), before);
    // A checkpoint respawn is not a restart: what was earned stays.
    rt.observe(
        &CombatEvent::Respawn {
            tick: 9500,
            checkpoint: 1,
        },
        BOTH,
    );
    assert_eq!(state(&rt, HeroId::Carl), before);
    // A restart returns to the state the room was entered with, not to nothing.
    let mut entered = RewardSnapshot::fresh(FLOOR_F01);
    entered.sponsor.notoriety.heroes[0] = HeroNotoriety {
        points: 3,
        categories: 0b110,
        crossed: 0,
    };
    let mut rt = RewardsRuntime::new();
    rt.restore(&entered, 0).unwrap();
    rt.enter_room("warren", true);
    show(&mut rt, HeroId::Carl, BOTH, 9);
    rt.observe(
        &CombatEvent::Restart {
            tick: 9000,
            deaths: 1,
        },
        BOTH,
    );
    assert_eq!(rt.sponsor_state(), &entered.sponsor);
}

#[test]
fn spn_attention_hero() {
    // Credit follows the hero, not the pad slot or who drives it: Donut's showy
    // round credits Donut (human), whichever authority Carl has.
    for src in [
        BOTH,
        HeroSources::new(SourceAuthority::Companion, SourceAuthority::Human),
    ] {
        let mut rt = live_runtime();
        show(&mut rt, HeroId::Donut, src, 8);
        assert!(state(&rt, HeroId::Donut).points >= 8);
        assert_eq!(state(&rt, HeroId::Carl).points, 0);
    }
    // Carl's round while Carl is the human credits Carl alone.
    let mut rt = live_runtime();
    show(&mut rt, HeroId::Carl, BOTH, 8);
    assert_eq!(state(&rt, HeroId::Donut).points, 0);
    // Only the hero that crossed gets the receipt at the stage clear.
    let (_, mut after) = rt.floor_ledger().at_stage_clear("warren").unwrap();
    let minted = after.sponsor.mint_receipts(FLOOR_F01, "warren", 700);
    assert!(minted.iter().all(|r| r.hero == 0), "{minted:?}");
}

#[test]
fn spn_ai_only_zero() {
    let ai = HeroSources::new(SourceAuthority::Companion, SourceAuthority::Companion);
    let mut rt = live_runtime();
    for n in 0..30 {
        round(
            &mut rt,
            1000 + 400 * n,
            10 + 3 * n as u32,
            11 + 3 * n as u32,
            HeroId::Carl,
            ai,
        );
        round(
            &mut rt,
            1200 + 400 * n,
            12 + 3 * n as u32,
            13 + 3 * n as u32,
            HeroId::Donut,
            ai,
        );
    }
    assert!(rt.sponsor_state().is_fresh());
    assert!(
        rt.floor_ledger()
            .sponsor
            .clone()
            .mint_receipts(FLOOR_F01, "warren", 1)
            .is_empty()
    );
    // The companion's helper (the human) earns nothing from its fact either.
    let mixed = HeroSources::new(SourceAuthority::Human, SourceAuthority::Companion);
    let mut rt = live_runtime();
    show_one_donut_setup(&mut rt, mixed);
    assert_eq!(state(&rt, HeroId::Carl).points, 0);
    assert_eq!(state(&rt, HeroId::Donut).points, 0);
}

/// Carl hits, then Donut (companion) lands on the same target: a duo fact whose
/// helper is the human Carl.
fn show_one_donut_setup(rt: &mut RewardsRuntime, src: HeroSources) {
    rt.observe(&hit(10, MoveId::Jab, 5), src);
    rt.observe(&hit(20, MoveId::Pounce, 5), src);
    rt.observe(&slam(30, 105, 5, 1), src);
}

#[test]
fn spn_separate_from_momentum() {
    // A stream that earns momentum but no notoriety (the broadcast is dark).
    let mut dark = RewardsRuntime::new();
    dark.enter_room("act1_chase", false);
    for (i, t) in [0u64, 10, 20, 30, 40, 50].into_iter().enumerate() {
        let _ = i;
        let ev = [
            hit(100 + t, MoveId::Jab, 1),
            hit(110 + t, MoveId::PushKick, 1),
            slam(120 + t, 7, 1, 0),
            contact(130 + t, 7, 1, 2, 0),
        ];
        for e in &ev {
            dark.observe(e, BOTH);
        }
    }
    let _ = &dark;
    let mut chain = RewardsRuntime::new();
    chain.enter_room("act1_chase", false);
    for e in [
        hit(100, MoveId::Jab, 1),
        hit(110, MoveId::PushKick, 1),
        slam(120, 7, 1, 0),
        contact(130, 7, 1, 2, 0),
        slam(140, 8, 3, 0),
        contact(150, 8, 3, 4, 0),
    ] {
        chain.observe(&e, BOTH);
    }
    assert!(chain.momentum().live(HeroId::Carl, 160), "momentum earned");
    assert!(chain.sponsor_state().is_fresh(), "and no notoriety");
    // The converse: notoriety from many small chains, each far below the
    // momentum threshold, earns no momentum.
    let mut quiet = live_runtime();
    show(&mut quiet, HeroId::Carl, BOTH, 8);
    assert_eq!(quiet.momentum_stats().grants, 0, "no momentum");
    assert!(state(&quiet, HeroId::Carl).points >= 8);
}

// ---- REW-07 ------------------------------------------------------------------

/// A floor through the room before `rest_camp` in which `hero` crossed `milestone`
/// at the clear of `room`.
fn with_receipt(through: &str, room: &str, hero: u8, points: u16) -> RewardSnapshot {
    let mut snap = floor_through(at(through));
    snap.sponsor.notoriety.heroes[usize::from(hero)] = HeroNotoriety {
        points,
        categories: 0b0111110,
        crossed: 0,
    };
    snap.sponsor.mint_receipts(FLOOR_F01, room, 900);
    snap
}

fn held(caps: &[(u8, &str)]) -> Vec<(u8, String)> {
    caps.iter().map(|(h, c)| (*h, (*c).to_owned())).collect()
}

fn deliver(
    snap: &mut RewardSnapshot,
    room: &str,
    held: &[(u8, String)],
) -> Option<sponsor::Delivery> {
    let d = snap.plan_delivery(room, held)?;
    snap.apply_delivery(room, &d);
    Some(d)
}

#[test]
fn spn_one_result_per_receipt() {
    let mut snap = with_receipt("rest_camp", "ring_split", 0, 8);
    assert_eq!(snap.sponsor.receipts.len(), 1);
    let d = deliver(&mut snap, "rest_camp", &[]).expect("n1 delivers at the rest camp");
    assert_eq!(d.sponsor, "sponsor_a");
    assert_eq!(snap.sponsor.grants.len(), 1);
    assert!(snap.sponsor.pending().next().is_none());
    // The same room never delivers a second time, and neither does a later one
    // for the same receipt.
    assert!(snap.plan_delivery("rest_camp", &[]).is_none());
    let mut later = snap.clone();
    for room in &RUN[at("rest_camp")..at("rest_aftermath")] {
        later = later.at_stage_clear(room).unwrap().1;
    }
    assert!(later.plan_delivery("rest_aftermath", &[]).is_none());
    snap.validate().unwrap();
}

#[test]
fn spn_cooldown() {
    // Two receipts (n1 and n2 for Carl) minted before the camp; only one grant
    // there, and the second waits for the aftermath, three combat clears later.
    let mut snap = with_receipt("rest_camp", "ring_split", 0, 20);
    assert_eq!(snap.sponsor.receipts.len(), 2);
    let first = deliver(&mut snap, "rest_camp", &[]).unwrap();
    assert_eq!(
        first.receipt.milestone, "n1_noticed",
        "the earlier receipt first"
    );
    // trog_run, trog_strength: two combat clears, the cooldown is 3.
    let mut next = snap.clone();
    for room in &RUN[at("rest_camp")..at("juicer")] {
        next = next.at_stage_clear(room).unwrap().1;
    }
    assert!(
        next.plan_delivery("rest_aftermath", &[]).is_none(),
        "2 of 3"
    );
    // The juicer is the third.
    next = next.at_stage_clear("juicer").unwrap().1;
    assert!(
        next.plan_delivery("rest_aftermath", &[]).is_some(),
        "3 of 3"
    );
    // A rest room is not a combat clear: right after the camp nothing delivers
    // even in another opportunity.
    assert_eq!(sponsor::combat_clears_after(&next.stages, "rest_camp"), 3);
}

#[test]
fn spn_floor_cap_two() {
    for hero in [0u8, 1] {
        let mut snap = with_receipt("rest_camp", "ring_split", hero, 20);
        let mut grants = 0;
        grants += usize::from(deliver(&mut snap, "rest_camp", &[]).is_some());
        for room in &RUN[at("rest_camp")..at("rest_aftermath")] {
            snap = snap.at_stage_clear(room).unwrap().1;
        }
        // The n2 boon is offered at the aftermath and resolved on its exit panel.
        if deliver(&mut snap, "rest_aftermath", &[]).is_some() {
            grants += 1;
            if snap.sponsor.boon.is_some() {
                snap = snap.resolve_boon("rest_aftermath", &Choice::Skip).unwrap();
            }
        }
        assert_eq!(grants, 2, "hero {hero}");
        assert_eq!(snap.sponsor.grants.len(), 2);
        // The cap is per team: a third receipt gets nothing, in either seat.
        let mut third = snap.clone();
        third.sponsor.receipts.clear();
        assert!(third.plan_delivery("rest_aftermath", &[]).is_none());
        let mut over = snap.clone();
        over.sponsor.notoriety.heroes[usize::from(1 - hero)] = HeroNotoriety {
            points: 30,
            categories: 0b0111110,
            crossed: 0,
        };
        over.sponsor.mint_receipts(FLOOR_F01, "mastery", 5);
        assert!(over.plan_delivery("rest_aftermath", &[]).is_none());
    }
}

#[test]
fn spn_no_grant_in_combat() {
    let snap = with_receipt("trog_run", "rest_camp", 0, 8);
    for room in RUN
        .iter()
        .filter(|r| **r != "rest_camp" && **r != "rest_aftermath")
    {
        assert!(snap.plan_delivery(room, &[]).is_none(), "{room}");
    }
    // The runtime delivers only in an opportunity room, only after the delay,
    // only with the broadcast live.
    let mut rt = RewardsRuntime::new();
    rt.restore(&snap, 0).unwrap();
    rt.enter_room("trog_run", true);
    assert!(!rt.sponsor_due(10_000));
    rt.enter_room("rest_camp", false);
    assert!(!rt.sponsor_due(10_000), "a dark broadcast never delivers");
    rt.enter_room("rest_camp", true);
    let delay = u64::from(sponsor::tuning().delivery.delay_ticks);
    assert!(!rt.sponsor_due(delay - 1) && rt.sponsor_due(delay));
    assert!(rt.sponsor_tick(delay - 1, &[]).is_none());
    assert!(rt.sponsor_tick(delay, &[]).is_some());
    assert!(!rt.sponsor_due(delay + 1), "once per attempt");
}

#[test]
fn spn_boon_counts_against_cap() {
    let mut snap = with_receipt("rest_aftermath", "juicer", 0, 20);
    snap.sponsor
        .receipts
        .retain(|r| r.milestone == "n2_talked_about");
    snap.sponsor.notoriety.heroes[0].crossed = 0b10;
    let d = deliver(&mut snap, "rest_aftermath", &[]).unwrap();
    assert_eq!(d.sponsor, "sponsor_b");
    assert!(matches!(&d.result, DeliveryResult::BoonOffer { card } if card.as_str() == "RF-01"));
    assert!(snap.sponsor.grants.is_empty() && snap.sponsor.boon.is_some());
    // Taken under the cap: the boon is a REW-04 floor modifier like a card.
    let after = snap
        .resolve_boon("rest_aftermath", &Choice::Take(rf("RF-01")))
        .unwrap();
    assert_eq!(after.modifiers.len(), 1);
    assert_eq!(after.modifiers[0].id.as_str(), "RF-01");
    assert_eq!(after.sponsor.grants.len(), 1);
    assert!(matches!(
        after.sponsor.grants[0].result,
        GrantResult::Boon { .. }
    ));
    // It shares the cap: the team already holds two, so a take needs a replacement.
    let mut full = snap.clone();
    full.add_floor_modifier(rf("RF-03")).unwrap();
    full.add_floor_modifier(rf("RF-05")).unwrap();
    assert!(
        full.resolve_boon("rest_aftermath", &Choice::Take(rf("RF-01")))
            .is_err()
    );
    let swapped = full
        .resolve_boon(
            "rest_aftermath",
            &Choice::Replace {
                take: rf("RF-01"),
                drop: rf("RF-03"),
            },
        )
        .unwrap();
    let ids: Vec<&str> = swapped.modifiers.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["RF-05", "RF-01"]);
    // A card that is not the boon is refused.
    assert!(
        snap.resolve_boon("rest_aftermath", &Choice::Take(rf("RF-03")))
            .is_err()
    );
}

#[test]
fn spn_boon_replacement_keep() {
    let mut snap = with_receipt("rest_aftermath", "juicer", 1, 20);
    snap.sponsor
        .receipts
        .retain(|r| r.milestone == "n2_talked_about");
    snap.sponsor.notoriety.heroes[1].crossed = 0b10;
    snap.add_floor_modifier(rf("RF-03")).unwrap();
    snap.add_floor_modifier(rf("RF-05")).unwrap();
    deliver(&mut snap, "rest_aftermath", &[]).unwrap();
    // At the cap the scripted policy keeps the current cards: declined.
    assert_eq!(snap.scripted_boon_choice(), Choice::Skip);
    let kept = snap
        .resolve_boon("rest_aftermath", &snap.scripted_boon_choice())
        .unwrap();
    assert_eq!(kept.modifiers, snap.modifiers);
    assert_eq!(kept.sponsor.grants.len(), 1);
    assert!(matches!(
        kept.sponsor.grants[0].result,
        GrantResult::Declined { .. }
    ));
    assert!(kept.sponsor.boon.is_none());
    // The chooser of Donut's boon is P2 in two-player, P1 in solo.
    let offer = |humans| {
        snap.boon_offer("rest_aftermath", humans)
            .unwrap()
            .chooser
            .label()
    };
    assert_eq!(
        (offer(HumanSlots::TWO_PLAYER), offer(HumanSlots::SOLO)),
        ("P2", "P1")
    );
}

#[test]
fn spn_boon_fallback_supply() {
    let mut snap = with_receipt("rest_aftermath", "juicer", 0, 20);
    snap.sponsor
        .receipts
        .retain(|r| r.milestone == "n2_talked_about");
    snap.sponsor.notoriety.heroes[0].crossed = 0b10;
    // RF-01 and RF-03 held: RF-02 is not supported, so no card is eligible.
    snap.add_floor_modifier(rf("RF-01")).unwrap();
    snap.add_floor_modifier(rf("RF-03")).unwrap();
    let d = deliver(&mut snap, "rest_aftermath", &[]).unwrap();
    assert_eq!(d.sponsor, "sponsor_b");
    assert!(matches!(&d.result, DeliveryResult::Supply { row } if row == "sup_patch"));
    assert!(snap.sponsor.boon.is_none() && snap.sponsor.supply.is_some());
    assert!(matches!(
        snap.sponsor.grants[0].result,
        GrantResult::Supply { .. }
    ));
}

#[test]
fn spn_supply_story_gated() {
    let t = sponsor::tuning();
    // Carl without the dynamite and Donut without the biscuit get the patch.
    assert_eq!(sponsor::supply_for(0, &[], t).id, "sup_patch");
    assert_eq!(sponsor::supply_for(1, &[], t).id, "sup_patch");
    let dynamite = held(&[(0, "special_thrown_charge")]);
    let biscuit = held(&[(1, "primary_ranged")]);
    assert_eq!(sponsor::supply_for(0, &dynamite, t).id, "sup_quick_fuse");
    assert_eq!(sponsor::supply_for(1, &biscuit, t).id, "sup_spark");
    // A capability of the other hero does not count, nor does the other's row.
    assert_eq!(sponsor::supply_for(1, &dynamite, t).id, "sup_patch");
    assert_eq!(sponsor::supply_for(0, &biscuit, t).id, "sup_patch");
    // Through a real delivery.
    let mut snap = with_receipt("rest_camp", "ring_split", 1, 8);
    let d = deliver(&mut snap, "rest_camp", &biscuit).unwrap();
    assert!(matches!(d.result, DeliveryResult::Supply { ref row } if row == "sup_spark"));
    assert_eq!(snap.sponsor.supply.as_ref().unwrap().hero, 1);
}

#[test]
fn spn_story_cap_fixture_idempotent() {
    use crate::story_unlock::{CapabilityId, StoryTable, UnlockLedger};
    // No live row on Floor 1.
    assert!(sponsor::tuning().story_capability_rows.is_empty());
    // The fixture path: a stub table with a placeholder capability.
    let table: &'static StoryTable = StoryTable::from_json(
        r#"{
          "schema_version": 1, "provenance": "test stub",
          "story_flags": [{"flag": "stub_a", "heroes": [0], "cp_q": "T"}],
          "capabilities": [
            {"id": "fixture_story_cap", "hero": 0, "slot": "passive", "storage": "ledger", "display": "F", "cp_q": "T"}
          ],
          "events": [], "triggers": []
        }"#,
    )
    .expect("the stub is valid")
    .leak();
    let mut ledger = UnlockLedger::new(table, &[]);
    let receipt = crate::rewards::stage::ClearReceipt::of_sponsor(FLOOR_F01, 0, "n3_fixture");
    let first = sponsor::grant_story_capability(&mut ledger, "fixture_story_cap", receipt, 77)
        .expect("granted once");
    assert_eq!(first.source, format!("sponsor:{}", receipt.hex()));
    // Idempotent: again, and through the ledger carry into the next room.
    assert!(
        sponsor::grant_story_capability(&mut ledger, "fixture_story_cap", receipt, 78).is_none()
    );
    let carried = ledger.snapshot();
    let mut next = UnlockLedger::new(table, &[]);
    next.carry_in(&carried).unwrap();
    assert!(sponsor::grant_story_capability(&mut next, "fixture_story_cap", receipt, 5).is_none());
    assert_eq!(next.held(), [(0, CapabilityId::new("fixture_story_cap"))]);
    // An unknown row grants nothing.
    assert!(sponsor::grant_story_capability(&mut next, "nope", receipt, 1).is_none());
}

#[test]
fn spn_pending_dropped_at_floor_exit() {
    let snap = with_receipt("bos", "ring_split", 0, 20);
    assert_eq!(snap.sponsor.receipts.len(), 2);
    let (exit, after) = snap.at_floor_exit();
    assert_eq!(exit.dropped_sponsor_receipts, 2);
    assert!(exit.stages_cleared > 0);
    assert_eq!(
        after,
        RewardSnapshot::fresh(FLOOR_F01),
        "everything is removed"
    );
    let mut granted = snap;
    deliver(&mut granted, "rest_camp", &[]);
    assert_eq!(granted.at_floor_exit().0.dropped_sponsor_receipts, 1);
    assert!(
        crate::rewards::stage::RunEvent::FloorExited(granted.at_floor_exit().0)
            .line()
            .ends_with("dropped_sponsor_receipts=1")
    );
}

#[test]
fn spn_off_switch() {
    use crate::cf02_fixtures::find_party_fixture;
    use crate::env_kit::EnvKit;
    use crate::party_scene::PartyFixtureSim;
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let kit = EnvKit::load(&root, "assets/levels/floor01/corridor_abc_sample.json").unwrap();
    let fixture = find_party_fixture("cf02_jab_over_lying").expect("a cf02 fixture");
    // Rewards off: no runtime, so no notoriety, no delivery and no supply hook;
    // the state hash is the one a build without sponsors had.
    let mut off = PartyFixtureSim::new(&kit, 360, fixture).unwrap();
    off.combat.rewards_enter_room("rest_camp", true);
    off.run_scripted(130);
    assert!(off.combat.rewards().is_none() && off.combat.rewards_floor_ledger().is_none());
    assert!(!off.combat.supply_spark_ready_for_tests());
    let mut again = PartyFixtureSim::new(&kit, 360, fixture).unwrap();
    again.run_scripted(130);
    assert_eq!(off.state_hash(), again.state_hash());
    // Rewards on in a dark room: nothing is counted from the same run.
    let mut on = PartyFixtureSim::new(&kit, 360, fixture).unwrap();
    on.combat.enable_rewards();
    on.combat.rewards_enter_room("act1_chase", false);
    on.run_scripted(130);
    assert!(on.combat.rewards().unwrap().sponsor_state().is_fresh());
}

// ---- the carry ---------------------------------------------------------------

/// A genuine carry: a floor through `rest_camp`'s clear with an n1 grant given there.
fn genuine() -> RewardSnapshot {
    let mut snap = with_receipt("rest_camp", "ring_split", 0, 8);
    deliver(
        &mut snap,
        "rest_camp",
        &held(&[(0, "special_thrown_charge")]),
    )
    .unwrap();
    snap.at_stage_clear("rest_camp").unwrap().1
}

#[test]
fn a_genuine_sponsor_carry_round_trips_and_a_forged_one_is_refused() {
    let snap = genuine();
    let text = snap.encode_carry();
    assert_eq!(RewardSnapshot::decode_carry(&text).unwrap(), snap);
    assert!(
        snap.sponsor.supply.is_some(),
        "a rest room hands the supply on"
    );
    // Forgeries, each refused like a forged card.
    let forge = |edit: &dyn Fn(&mut RewardSnapshot)| {
        let mut f = snap.clone();
        edit(&mut f);
        RewardSnapshot::decode_carry(&f.encode_carry()).expect_err("forged")
    };
    type Forge = Box<dyn Fn(&mut RewardSnapshot)>;
    let cases: Vec<(&str, Forge)> = vec![
        (
            "a grant with no receipt behind it",
            Box::new(|f| f.sponsor.receipts.clear()),
        ),
        (
            "a supply row for the wrong hero",
            Box::new(|f| {
                f.sponsor.grants[0].result = GrantResult::Supply {
                    row: "sup_spark".into(),
                }
            }),
        ),
        (
            "a grant in a room that is no opportunity",
            Box::new(|f| f.sponsor.grants[0].room = "corral".into()),
        ),
        (
            "a grant in an opportunity that was never cleared",
            Box::new(|f| f.sponsor.grants[0].room = "rest_aftermath".into()),
        ),
        (
            "a second grant that skips the cooldown",
            Box::new(|f| {
                f.sponsor.notoriety.heroes[0] = HeroNotoriety {
                    points: 30,
                    categories: 0b0111110,
                    crossed: 0b11,
                };
                let r = sponsor::SponsorReceipt {
                    id: crate::rewards::stage::ClearReceipt::of_sponsor(
                        FLOOR_F01,
                        0,
                        "n2_talked_about",
                    ),
                    hero: 0,
                    milestone: "n2_talked_about".into(),
                    room: "ring_split".into(),
                    tick: 900,
                };
                f.sponsor.grants.push(sponsor::SponsorGrant {
                    receipt: r.id,
                    room: "rest_camp".into(),
                    result: GrantResult::Supply {
                        row: "sup_patch".into(),
                    },
                });
                f.sponsor.receipts.push(r);
            }),
        ),
        (
            "a pending supply that is not the last grant's",
            Box::new(|f| {
                f.sponsor.supply = Some(sponsor::PendingSupply {
                    hero: 0,
                    row: "sup_patch".into(),
                })
            }),
        ),
        (
            "a pending supply for the other hero",
            Box::new(|f| f.sponsor.supply.as_mut().unwrap().hero = 1),
        ),
        (
            "a receipt that no notoriety backs",
            Box::new(|f| f.sponsor.notoriety.heroes[0].points = 2),
        ),
        (
            "a receipt minted in a room never cleared",
            Box::new(|f| f.sponsor.receipts[0].room = "mastery".into()),
        ),
        (
            "a feat of a stage that was never cleared",
            Box::new(|f| {
                f.sponsor.notoriety.feats = 0b10;
                f.sponsor.notoriety.heroes[1].points = 9;
            }),
        ),
        (
            "a boon nobody was offered",
            Box::new(|f| {
                f.sponsor.boon = Some(sponsor::BoonPending {
                    receipt: f.sponsor.receipts[0].id,
                    hero: 0,
                    card: rf("RF-01"),
                })
            }),
        ),
        (
            "a card taken from a sponsor that gave a supply",
            Box::new(|f| {
                f.sponsor.grants[0].result = GrantResult::Boon {
                    take: rf("RF-01"),
                    replaced: None,
                }
            }),
        ),
    ];
    for (what, edit) in &cases {
        let err = forge(edit.as_ref());
        assert!(
            matches!(
                err,
                SnapshotError::BadSponsor(_) | SnapshotError::BadOffer(_)
            ),
            "{what}: {err}"
        );
    }
}

#[test]
fn a_forged_boon_grant_is_refused_by_the_card_replay() {
    // A genuine n2 boon taken at the aftermath ...
    let mut snap = with_receipt("rest_aftermath", "juicer", 0, 20);
    snap.sponsor
        .receipts
        .retain(|r| r.milestone == "n2_talked_about");
    snap.sponsor.notoriety.heroes[0].crossed = 0b10;
    deliver(&mut snap, "rest_aftermath", &[]).unwrap();
    let snap = snap
        .resolve_boon("rest_aftermath", &Choice::Take(rf("RF-01")))
        .unwrap();
    let genuine = snap.at_stage_clear("rest_aftermath").unwrap().1;
    // The genuine receipt for the boon lacks the n1 receipt (fixture), so only its
    // replay is exercised here: RF-01 is held, as the grant says.
    genuine.validate_sponsor().unwrap();
    genuine.validate_offer_replay().unwrap();
    genuine.validate_sponsor_carry().unwrap();
    // The same state with a different card active, or a boon that was not the
    // first of the priority list, or a card held with no grant, is refused.
    let mut forged = genuine.clone();
    forged.modifiers[0].id = rf("RF-03");
    assert!(forged.validate_offer_replay().is_err());
    let mut forged = genuine.clone();
    forged.sponsor.grants[0].result = GrantResult::Boon {
        take: rf("RF-03"),
        replaced: None,
    };
    assert!(forged.validate_offer_replay().is_err());
    let mut forged = genuine.clone();
    forged.sponsor.grants.clear();
    assert!(
        forged.validate_offer_replay().is_err(),
        "a card with no offer or grant behind it"
    );
}

#[test]
fn a_version_2_carry_migrates_with_an_empty_sponsor_state() {
    let v3 = floor_through(3).encode_carry();
    let mut value: serde_json::Value = serde_json::from_str(&v3).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("sponsor");
    object.insert("version".into(), 2.into());
    object.insert("rules".into(), 2.into());
    let v2 = value.to_string();
    let migrated = RewardSnapshot::decode_carry(&v2).unwrap();
    assert_eq!(migrated, floor_through(3));
    assert!(migrated.sponsor.is_fresh());
    // A version 2 carry cannot smuggle sponsor state in, nor unknown fields.
    let mut with_sponsor: serde_json::Value = serde_json::from_str(&v2).unwrap();
    with_sponsor["sponsor"] = serde_json::to_value(&genuine().sponsor).unwrap();
    assert!(RewardSnapshot::decode_carry(&with_sponsor.to_string()).is_err());
    let unknown = v2.replacen("\"floor\"", "\"extra\":1,\"floor\"", 1);
    assert!(RewardSnapshot::decode_carry(&unknown).is_err());
    // The migration is as strict as version 3: a duplicate key is refused (the
    // text is parsed as written, not through a map that keeps the last value),
    // and a version 2 carry may not claim the version 3 lifetime rules.
    let dup = v2.replacen("{\"floor\"", "{\"floor\":\"f01\",\"floor\"", 1);
    assert_ne!(dup, v2, "the fixture starts with the floor key");
    let err = RewardSnapshot::decode_carry(&dup).unwrap_err();
    assert!(err.to_string().contains("duplicate field"), "{err}");
    let dup_rules = v2.replacen("\"rules\":2", "\"rules\":2,\"rules\":2", 1);
    assert_ne!(dup_rules, v2);
    assert!(RewardSnapshot::decode_carry(&dup_rules).is_err());
    let rules3 = v2.replacen("\"rules\":2", "\"rules\":3", 1);
    assert_ne!(rules3, v2);
    let err = RewardSnapshot::decode_carry(&rules3).unwrap_err();
    assert!(
        matches!(
            err,
            SnapshotError::Rules {
                found: 3,
                expected: 2
            }
        ),
        "{err}"
    );
    assert!(err.to_string().contains("lifetime rules 3"), "{err}");
    // A trailing token is refused too.
    assert!(RewardSnapshot::decode_carry(&format!("{v2} x")).is_err());
    // A version 3 carry without the sponsor field is malformed.
    let missing = v3.replacen("\"sponsor\"", "\"sponsorx\"", 1);
    assert!(RewardSnapshot::decode_carry(&missing).is_err());
}

#[test]
fn the_runtime_delivers_and_a_restart_rolls_it_back() {
    let snap = with_receipt("rest_camp", "ring_split", 0, 8);
    let mut rt = RewardsRuntime::new();
    rt.restore(&snap, 0).unwrap();
    rt.enter_room("rest_camp", true);
    let delay = u64::from(sponsor::tuning().delivery.delay_ticks);
    let d = rt
        .sponsor_tick(delay, &held(&[(0, "special_thrown_charge")]))
        .expect("delivered");
    assert!(matches!(d.result, DeliveryResult::Supply { ref row } if row == "sup_quick_fuse"));
    let notice = rt.sponsor_notice().unwrap();
    assert_eq!(
        (notice.sponsor.as_str(), notice.result.as_str()),
        ("sponsor_a", "sup_quick_fuse")
    );
    let lines = crate::rewards::lore::SponsorLore::active().notice(&notice.sponsor, &notice.result);
    assert!(lines.iter().all(|l| l.len() <= 40), "{lines:?}");
    assert_eq!(rt.sponsor_state().grants.len(), 1);
    // The ledger the clear hands on carries the supply.
    assert!(
        rt.floor_ledger()
            .at_stage_clear("rest_camp")
            .unwrap()
            .1
            .sponsor
            .supply
            .is_some()
    );
    // A restart of the room rolls the delivery back; it delivers again, the same.
    rt.observe(
        &CombatEvent::Restart {
            tick: 500,
            deaths: 0,
        },
        BOTH,
    );
    assert_eq!(rt.sponsor_state(), &snap.sponsor);
    assert!(rt.sponsor_notice().is_none());
    let again = rt
        .sponsor_tick(delay, &held(&[(0, "special_thrown_charge")]))
        .unwrap();
    assert_eq!(again, d);
}

#[test]
fn a_live_supply_is_spent_once_and_a_restart_hands_it_back() {
    let snap = genuine();
    let mut rt = RewardsRuntime::new();
    rt.restore(&snap, 0).unwrap();
    rt.enter_room("trog_run", true);
    assert_eq!(rt.live_supply().unwrap().row, "sup_quick_fuse");
    assert!(!rt.supply_absorbs_hit(HeroId::Carl), "another row");
    assert_eq!(rt.supply_quick_fuse(), Some(210));
    assert_eq!(rt.supply_quick_fuse(), None, "one use");
    // A restart is a fresh attempt, as a relaunch from the carry is: the same
    // room restored from the same carry has the supply again.
    rt.observe(&CombatEvent::Restart { tick: 9, deaths: 1 }, BOTH);
    assert_eq!(rt.live_supply().unwrap().row, "sup_quick_fuse");
    assert!(!rt.live_supply().unwrap().spent);
    let mut relaunched = RewardsRuntime::new();
    relaunched.restore(&snap, 0).unwrap();
    relaunched.enter_room("trog_run", true);
    assert_eq!(relaunched.live_supply(), rt.live_supply());
    assert_eq!(rt.supply_quick_fuse(), Some(210), "a retry has it again");
    assert_eq!(rt.supply_quick_fuse(), None, "one use per attempt");
    // The clear of the combat room drops it.
    assert!(
        rt.floor_ledger()
            .at_stage_clear("trog_run")
            .unwrap()
            .1
            .sponsor
            .supply
            .is_none()
    );
}

/// Evidence helper (`cargo test --lib print_the_sponsor_carries -- --ignored --nocapture`):
/// the genuine carries the EXT-3 evidence script starts its rooms from. Each one
/// decodes strictly (the carry replay included).
#[test]
#[ignore = "prints the carries the evidence script uses"]
fn print_the_sponsor_carries() {
    // Carl crossed n1 at the clear of ring_split: the carry into rest_camp.
    let camp = with_receipt("rest_camp", "ring_split", 0, 8);
    // Donut crossed n1 only: the same, for the free spark.
    let donut = with_receipt("rest_camp", "ring_split", 1, 8);
    // The whole floor of one showy Carl: n1 and n2 crossed at the clear of ring_split,
    // n1 given at the camp (a supply, spent in the next room), three combat clears
    // later n2 waits for the aftermath: the carry into rest_aftermath.
    let mut aftermath = with_receipt("rest_camp", "ring_split", 0, 20);
    deliver(
        &mut aftermath,
        "rest_camp",
        &held(&[(0, "special_thrown_charge")]),
    )
    .unwrap();
    for room in &RUN[at("rest_camp")..=at("juicer")] {
        aftermath = aftermath.at_stage_clear(room).unwrap().1;
    }
    for (name, snap) in [("camp", camp), ("donut", donut), ("aftermath", aftermath)] {
        let text = snap.encode_carry();
        RewardSnapshot::decode_carry(&text).expect("a genuine carry");
        println!("SPONSOR_CARRY name={name} carry={text}");
    }
}

// ---- the run layer -----------------------------------------------------------

fn manifest() -> crate::f01_late::Manifest {
    crate::f01_late::Manifest::load(std::path::Path::new(env!("CARGO_MANIFEST_DIR")))
        .expect("the committed manifest loads")
}

#[test]
fn a_stage_clear_mints_the_receipts_once_and_a_re_entry_mints_none() {
    let mut ledger = floor_through(at("ring_split"));
    ledger.sponsor.notoriety.heroes[0] = HeroNotoriety {
        points: 20,
        categories: 0b0111110,
        crossed: 0,
    };
    let exit =
        crate::f01_run::stage_exit(&ledger, "ring_split", &[], HumanSlots::SOLO, 900).unwrap();
    assert!(exit.cleared.first);
    let ids: Vec<&str> = exit.minted.iter().map(|r| r.milestone.as_str()).collect();
    assert_eq!(ids, ["n1_noticed", "n2_talked_about"]);
    assert!(
        exit.minted
            .iter()
            .all(|r| r.hero == 0 && r.tick == 900 && r.room == "ring_split")
    );
    assert_eq!(exit.after.sponsor.receipts.len(), 2);
    // Clearing the same stage again (a re-entry, a replay) mints nothing.
    let again =
        crate::f01_run::stage_exit(&exit.after, "ring_split", &[], HumanSlots::SOLO, 5).unwrap();
    assert!(!again.cleared.first && again.minted.is_empty());
    assert_eq!(again.after.sponsor.receipts, exit.after.sponsor.receipts);
    // The run's events carry the receipt lines.
    let line = crate::rewards::stage::RunEvent::SponsorReceipt(exit.minted[0].clone()).line();
    assert!(line.starts_with(
        "REWARD_SPONSOR_RECEIPT room=ring_split hero=0 milestone=n1_noticed receipt="
    ));
    // The carry the exit hands on is a valid carry for the next room.
    let carry = RewardSnapshot::decode_carry(&exit.after.encode_carry()).unwrap();
    crate::f01_run::check_rewards_carry(&manifest(), &carry, "rest_camp").unwrap();
}

#[test]
fn the_boon_is_resolved_on_the_rest_rooms_exit_panel_and_the_carry_replays() {
    let mut snap = with_receipt("rest_aftermath", "juicer", 0, 20);
    snap.sponsor
        .receipts
        .retain(|r| r.milestone == "n2_talked_about");
    snap.sponsor.notoriety.heroes[0].crossed = 0b10;
    deliver(&mut snap, "rest_aftermath", &[]).unwrap();
    let exit =
        crate::f01_run::stage_exit(&snap, "rest_aftermath", &[], HumanSlots::SOLO, 700).unwrap();
    let prompt = exit.prompt.clone().expect("the exit panel offers the boon");
    assert!(prompt.sponsor && prompt.offer.cards.len() == 1);
    assert!(
        prompt
            .offer_line()
            .starts_with("REWARD_SPONSOR_BOON room=rest_aftermath ")
    );
    // Before the choice the carry holds the pending boon and replays.
    let before = RewardSnapshot::decode_carry(&exit.after.encode_carry()).unwrap();
    assert!(before.sponsor.boon.is_some());
    // The menu is the sponsor's: its own header, the keep row.
    let menu = prompt.menu();
    assert!(menu.header().starts_with("SPONSOR GIFT - P1 CHOOSES"));
    assert!(menu.lines(true).iter().any(|l| l.text.contains("KEEP")));
    // Take it: the relaunch's carry replays and holds the card and its one result.
    let argv: Vec<String> = ["floor01_scene", "--f01-run", "--f01-rewards", "old"]
        .map(String::from)
        .to_vec();
    let choice = prompt.first_card();
    assert_eq!(choice, Choice::Take(rf("RF-01")));
    assert!(
        prompt
            .choice_line(&choice)
            .starts_with("REWARD_SPONSOR_CHOICE room=rest_aftermath")
    );
    let next = prompt.relaunch_argv(&argv, &choice).unwrap();
    let carry = RewardSnapshot::decode_carry(&next[3]).expect("a genuine carry");
    assert_eq!(carry.modifiers[0].id.as_str(), "RF-01");
    assert_eq!(
        (carry.sponsor.grants.len(), carry.sponsor.boon.is_none()),
        (1, true)
    );
    crate::f01_run::check_rewards_carry(&manifest(), &carry, "mastery").unwrap();
    // Declining is a result too.
    let declined = prompt.relaunch_argv(&argv, &Choice::Skip).unwrap();
    let carry = RewardSnapshot::decode_carry(&declined[3]).unwrap();
    assert!(carry.modifiers.is_empty());
    assert!(matches!(
        carry.sponsor.grants[0].result,
        GrantResult::Declined { .. }
    ));
    assert!(
        prompt
            .choice_line(&Choice::Skip)
            .contains("KEPT YOUR OLD TRICKS")
    );
}

#[test]
fn a_receipt_from_a_dark_broadcast_room_is_refused_by_the_run_check() {
    // Minted in act1_chase, before the corral: the broadcast was never live.
    let mut snap = floor_through(2);
    snap.sponsor.notoriety.heroes[0] = HeroNotoriety {
        points: 8,
        categories: 0b0001110,
        crossed: 0,
    };
    snap.sponsor.mint_receipts(FLOOR_F01, "act1_chase", 10);
    let carry = RewardSnapshot::decode_carry(&snap.encode_carry()).expect("shape and replay hold");
    let err = crate::f01_run::check_rewards_carry(&manifest(), &carry, "act1_guild").unwrap_err();
    assert!(matches!(err, SnapshotError::BadSponsor(_)), "{err}");
}
