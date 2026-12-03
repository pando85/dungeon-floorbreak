//! EXT-1B part 1: the 01E report, the D-KILL rule and the companion timing hook.

use super::metrics::PartyArmSummary;
use super::report_01e::{
    CLEAR_TICKS_FACTOR, Criterion, DKILL_PAIRS, GridOptions, build_report, judge, report_text,
    run_grid, timing_of, timing_text,
};
use super::scenario::COMPANION_IDS;
use crate::combat_scene::{set_companion_timing, take_companion_timings};

fn options(seeds: u32) -> GridOptions {
    GridOptions {
        first_seed: 0,
        seeds,
        max_ticks: 1800,
        assets_root: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")),
    }
}

/// A summary that passes every criterion against an identical one.
fn healthy() -> PartyArmSummary {
    let mut s = PartyArmSummary::of("x", &[]);
    s.episodes = 100;
    s.successes = 90;
    s.success_rate = 0.9;
    s.mean_clear_ticks = 200.0;
    s.seat_kill_share = Some(0.8);
    s.steals_per_100_defeats = Some(2.0);
    s
}

fn verdict(criteria: &[Criterion], id: &str) -> bool {
    criteria
        .iter()
        .find(|c| c.id == id)
        .expect("criterion")
        .pass
}

#[test]
fn the_rule_passes_an_identical_pair_and_holds_each_bound_exactly() {
    let never = healthy();
    let all = |c: &[Criterion]| c.iter().all(|c| c.pass);
    assert!(all(&judge(&healthy(), &never)));

    // (a) exactly 2 points below passes, anything lower fails.
    let mut f = healthy();
    f.success_rate = 0.88;
    assert!(verdict(&judge(&f, &never), "a"));
    f.success_rate = 0.879;
    assert!(!verdict(&judge(&f, &never), "a"));

    // (b) exactly 5 per 100 passes; None (no defeat) cannot be measured and fails.
    let mut f = healthy();
    f.steals_per_100_defeats = Some(5.0);
    assert!(verdict(&judge(&f, &never), "b"));
    f.steals_per_100_defeats = Some(5.01);
    assert!(!verdict(&judge(&f, &never), "b"));
    f.steals_per_100_defeats = None;
    assert!(!verdict(&judge(&f, &never), "b"));

    // (c) exactly 50% passes.
    let mut f = healthy();
    f.seat_kill_share = Some(0.5);
    assert!(verdict(&judge(&f, &never), "c"));
    f.seat_kill_share = Some(0.499);
    assert!(!verdict(&judge(&f, &never), "c"));
    f.seat_kill_share = None;
    assert!(!verdict(&judge(&f, &never), "c"));

    // (d) exactly never x 1.05 passes; with no success on either side it fails.
    let mut f = healthy();
    f.mean_clear_ticks = never.mean_clear_ticks * CLEAR_TICKS_FACTOR;
    assert!(verdict(&judge(&f, &never), "d"));
    f.mean_clear_ticks = never.mean_clear_ticks * CLEAR_TICKS_FACTOR + 0.01;
    assert!(!verdict(&judge(&f, &never), "d"));
    let mut f = healthy();
    f.successes = 0;
    f.mean_clear_ticks = 0.0;
    assert!(
        !verdict(&judge(&f, &never), "d"),
        "a factual arm that never clears is not faster"
    );
    let mut n = healthy();
    n.successes = 0;
    n.mean_clear_ticks = 0.0;
    assert!(!verdict(&judge(&healthy(), &n), "d"));
}

#[test]
fn the_timing_percentile_is_nearest_rank() {
    let nanos: Vec<u32> = (1..=100).map(|v| v * 1000).collect();
    let t = timing_of("x", nanos);
    assert_eq!(t.ticks, 100);
    assert_eq!(t.p99_us, 99.0);
    assert_eq!(t.max_us, 100.0);
    assert!((t.mean_us - 50.5).abs() < 1e-9);
    let empty = timing_of("x", Vec::new());
    assert_eq!((empty.ticks, empty.p99_us), (0, 0.0));
}

#[test]
fn the_report_is_reproducible_complete_and_keeps_the_invariants() {
    let grid = run_grid(&options(1)).unwrap();
    let report = build_report(&grid);
    // 6 arms x 2 seats x 6 layouts x 3 policies x 1 seed
    assert_eq!(report.episodes_total, 216);
    assert_eq!(report.arms.len(), COMPANION_IDS.len() * 2);
    for arm in &report.arms {
        assert!(
            arm.invariants.iter().all(|(_, ok)| *ok),
            "{} {}",
            arm.arm,
            arm.seat
        );
    }
    assert!(
        report.empty_press.pass,
        "EXT-Q10: no AI dry press after the biscuit"
    );
    assert_eq!(report.empty_press.dry_presses_biscuit, 0);

    // Reproducible: a second grid renders to the same bytes.
    let again = build_report(&run_grid(&options(1)).unwrap());
    assert_eq!(report_text(&report), report_text(&again));
    assert_eq!(
        serde_json::to_string(&report).unwrap(),
        serde_json::to_string(&again).unwrap()
    );

    // The first lines say what is out of scope (EXT-Q03, EXT-Q09, 3.3).
    let text = report_text(&report);
    let head: Vec<&str> = text.lines().take(3).collect();
    assert!(head[1].contains("EXT-Q03") && head[1].contains("EXT-Q09"));
    assert!(head[1].contains("REW-09B") || head[1].contains("EXT-1B part 2"));
    assert!(!text.contains("target/") && !text.contains("/home/"));
}

#[test]
fn the_decision_reading_is_the_carl_seat_and_only_it_decides() {
    let report = build_report(&run_grid(&options(1)).unwrap());
    assert_eq!(report.readings.len(), 3);
    let decision = &report.readings[0];
    assert!(decision.decides);
    assert_eq!(decision.seats, vec!["carl"]);
    assert_eq!(
        decision.policies,
        vec!["approach_and_attack", "reactive_survivor"]
    );
    assert_eq!(report.readings.iter().filter(|r| r.decides).count(), 1);
    assert_eq!(report.recommendation, decision.recommendation);
    for (pair, (factual, never)) in decision.pairs.iter().zip(DKILL_PAIRS) {
        assert_eq!((pair.factual_arm, pair.never_arm), (factual, never));
        // 6 layouts x 2 policies x 1 seed on one seat
        assert_eq!(pair.factual.episodes, 12);
        assert_eq!(pair.never.episodes, 12);
        assert_eq!(pair.change.episodes, 12);
        assert_eq!(pair.change.identical + pair.change.differing, 12);
        assert_eq!(pair.criteria.len(), 4);
    }
    // The both-seat reading pools twice the episodes (informational only).
    assert_eq!(report.readings[1].pairs[0].factual.episodes, 24);
    assert!(!report.readings[1].decides);
    // A recommendation of `factual` needs every pair to pass every criterion.
    for r in &report.readings {
        let all = r.pairs.iter().all(|p| p.all_pass);
        assert_eq!(r.recommendation == "factual", all);
    }
}

#[test]
fn the_companion_timing_hook_samples_only_ai_arms_and_never_changes_a_hash() {
    let grid = run_grid(&options(1)).unwrap();
    assert_eq!(grid.timing.len(), COMPANION_IDS.len());
    for t in &grid.timing {
        if t.arm == "follow_and_jump_bot" {
            assert_eq!(t.ticks, 0);
        } else {
            assert!(t.ticks > 0, "{} was never timed", t.arm);
            assert!(t.max_us >= t.p99_us && t.p99_us > 0.0, "{}", t.arm);
        }
    }
    let text = timing_text(&grid);
    assert!(text.contains("not reproducible") && text.contains("p99 us"));

    // One episode with the timer on and off ends in the same state.
    let hash_with = |timing: bool| {
        use crate::autoplay::bots::make_bot;
        use crate::autoplay::config::AutoplayConfig;
        use crate::autoplay::eval::{RunIdentity, run_party_episode};
        use crate::autoplay::metrics::EpisodeContext;
        let mut config = AutoplayConfig::party_solo(
            "ap2a_two_goblins_biscuit",
            crate::party::HeroId::Carl,
            "cf02_free",
        );
        config.cf02_rules = true;
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut env = super::PartyAutoplayEnv::new(config, &root).unwrap();
        let mut bot = make_bot("approach_and_attack").unwrap();
        let ctx = EpisodeContext {
            episode: 1,
            scenario: "ap2a_two_goblins_biscuit".into(),
            split: "holdout".into(),
            policy: "approach_and_attack".into(),
            requested_seed: 0,
            replay: None,
            action_hash: 0,
            required_enemies: 0,
        };
        let identity = RunIdentity {
            commit: String::new(),
            kit_hash: 0,
        };
        set_companion_timing(timing);
        let (m, _) =
            run_party_episode(&mut env, bot.as_mut(), 0, ctx, &identity, "cf02_free").unwrap();
        let samples = take_companion_timings();
        set_companion_timing(false);
        (m.final_state_hash, samples.len())
    };
    let (on_hash, on_samples) = hash_with(true);
    let (off_hash, off_samples) = hash_with(false);
    assert_eq!(on_hash, off_hash);
    assert!(on_samples > 0);
    assert_eq!(off_samples, 0, "the hook is silent while off");
}
