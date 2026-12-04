//! EXT-2b (REW-08, the Counterweight strap): the `ext_enh_*` fixtures and tests.
//!
//! The strap is the ledger record `fist_reinforced_launch` (EXT-Q19). While it is held, a
//! reinforced haymaker that pierces a committed attack launches a goblin (the Common goblin and
//! the Engineer) or a Tuskling with the push kick's impulse instead of staggering it (EXT-Q20).
//! Every fixture here declares its own story through the **fixture-only** pin `ext_enh_held`
//! (the reinforced fist and the strap, scene `f01_late`, never a room pin): no scripted fixture
//! outside this registry holds the strap and none enables the `campaign_rewards` gate.
//!
//! The registry [`EXT_ENH_FIXTURES`] is **not** in [`crate::party_scene::PartyFixture::all`]; it is
//! chained into [`crate::cf02_fixtures::find_party_fixture`] and listed by
//! `floor01_scene --list-fixtures ext_enh_`, so every earlier fixture, golden and replay is
//! untouched. The controls are the CP-D fixtures they copy (`carl_prog_pierce_goblin`,
//! `carl_prog_pierce_engineer`, `carl_prog_fist_stagger`), which hold the fist and no strap.
//!
//! Tick numbering is the one of [`crate::combat_scene`].

use crate::boss_scene::Pilot;
use crate::carl_prog_fixtures::{
    CARL_PROG_FIST_STAGGER, CARL_PROG_PIERCE_ENGINEER, CARL_PROG_PIERCE_GOBLIN,
};
use crate::combat::EnemyAi;
use crate::combat_scene::{EnemySpawn, Fixture};
use crate::donut_mana::DonutSetup;
use crate::input::RawInput;
use crate::party::PROVISIONAL_TUNING;
use crate::party_scene::{PartyFixture, SlotHold};
use crate::story_unlock::{SceneKind, StorySetup, StoryTable};

/// The fixture-only pin of the enhancement fixtures: the reinforced fist and the strap.
pub const HELD_PIN: &str = "ext_enh_held";

/// Whether a fixture of this registry runs under `cf02_rules` (the Engineer and the wall slam
/// are CF02 room rules, like every `cf02_*` fixture). Read by [`crate::cf02::fixture_runs_cf02`].
pub fn runs_cf02(name: &str) -> bool {
    matches!(
        name,
        "ext_enh_pierce_engineer" | "ext_enh_pierce_engineer_wall"
    )
}

/// The story of an `ext_enh_*` fixture: the pin `ext_enh_held` under the Carl program, on the
/// CF02 scene kind (which arms no trigger). `None` for every other name.
pub fn story_setup(fixture: &str) -> Option<StorySetup> {
    fixture.starts_with("ext_enh_").then(held_setup)
}

/// The strap and the fist held from tick 0 (the declared start of the enhancement fixtures).
pub fn held_setup() -> StorySetup {
    StorySetup::for_pin(
        StoryTable::active(),
        &[crate::carl_prog::STORY_FLAG],
        &[],
        SceneKind::CfArena,
        HELD_PIN,
    )
}

const PIERCE_GOBLIN_BASE: Fixture = Fixture {
    name: "ext_enh_pierce_goblin",
    summary: "Solo, reinforced fist and Counterweight strap held: the carl_prog_pierce_goblin string. The haymaker lands on tick 65 inside the goblin's committed smear (attack tick 24) and, with the strap, launches it with the push kick's impulse instead of staggering it for 28 ticks",
    ..*CARL_PROG_PIERCE_GOBLIN.base
};

/// EXT-Q20: the haymaker that pierces the goblin's committed smear launches it. The control is
/// `carl_prog_pierce_goblin` (the fist, no strap: the 28-tick stagger).
pub const EXT_ENH_PIERCE_GOBLIN: PartyFixture = PartyFixture {
    base: &PIERCE_GOBLIN_BASE,
    two_player: CARL_PROG_PIERCE_GOBLIN.two_player,
    tuning: CARL_PROG_PIERCE_GOBLIN.tuning,
    script: CARL_PROG_PIERCE_GOBLIN.script,
    pilot: CARL_PROG_PIERCE_GOBLIN.pilot,
    donut: CARL_PROG_PIERCE_GOBLIN.donut,
};

const PIERCE_ENGINEER_BASE: Fixture = Fixture {
    name: "ext_enh_pierce_engineer",
    summary: "CF02 rules, reinforced fist and Counterweight strap held: the carl_prog_pierce_engineer string. The haymaker lands on tick 35 inside the Engineer's committed launch and, with the strap, launches him instead of staggering him",
    ..*CARL_PROG_PIERCE_ENGINEER.base
};

/// EXT-Q20: the Engineer's committed launch is pierced and launched the same way. The control is
/// `carl_prog_pierce_engineer`.
pub const EXT_ENH_PIERCE_ENGINEER: PartyFixture = PartyFixture {
    base: &PIERCE_ENGINEER_BASE,
    two_player: CARL_PROG_PIERCE_ENGINEER.two_player,
    tuning: CARL_PROG_PIERCE_ENGINEER.tuning,
    script: CARL_PROG_PIERCE_ENGINEER.script,
    pilot: CARL_PROG_PIERCE_ENGINEER.pilot,
    donut: CARL_PROG_PIERCE_ENGINEER.donut,
};

const NON_PIERCE_BASE: Fixture = Fixture {
    name: "ext_enh_non_pierce",
    summary: "Solo, reinforced fist and Counterweight strap held: the carl_prog_fist_stagger string. A haymaker on a goblin that is not in a committed attack staggers it for 28 ticks exactly as without the strap",
    ..*CARL_PROG_FIST_STAGGER.base
};

/// EXT-Q20: a haymaker that pierces nothing is unchanged. The control is
/// `carl_prog_fist_stagger`.
pub const EXT_ENH_NON_PIERCE: PartyFixture = PartyFixture {
    base: &NON_PIERCE_BASE,
    two_player: CARL_PROG_FIST_STAGGER.two_player,
    tuning: CARL_PROG_FIST_STAGGER.tuning,
    script: CARL_PROG_FIST_STAGGER.script,
    pilot: CARL_PROG_FIST_STAGGER.pilot,
    donut: CARL_PROG_FIST_STAGGER.donut,
};

/// A one-tick attack press that turns Carl right (the wall fixture mirrors the Engineer's).
const fn punch_right(tick: u64) -> SlotHold {
    SlotHold {
        from: tick,
        to: tick + 1,
        slot: 0,
        input: RawInput {
            attack: true,
            move_x: 1.0,
            ..RawInput::NONE
        },
    }
}

/// A one-tick attack press.
const fn punch(tick: u64) -> SlotHold {
    SlotHold {
        from: tick,
        to: tick + 1,
        slot: 0,
        input: RawInput {
            attack: true,
            ..RawInput::NONE
        },
    }
}

/// The mirror of `carl_prog_pierce_engineer` at the arena's parapet (x 736..768, solid): Carl
/// stands at 664 and the Engineer 36 px to his right at 700, 36 px from the parapet's left face.
/// The same string (a whiffing jab on tick 23, the haymaker on 28) lands on tick 35 inside his
/// committed launch; with the strap the flier meets the parapet one tick later.
const PIERCE_ENGINEER_WALL_BASE: Fixture = Fixture {
    carl_x: 664,
    enemies: &[],
    engineers: &[EnemySpawn {
        x: 700,
        ai: EnemyAi::Chase,
    }],
    shore_dx: None,
    llamas: &[],
    ..crate::cf02::arena::fixture(
        "ext_enh_pierce_engineer_wall",
        "CF02 rules, reinforced fist and Counterweight strap held, Carl at 664 and the Engineer at 700 beside the parapet: the haymaker lands on tick 35 inside his committed launch and, with the strap, launches him into the parapet (x 736): exactly one WallSlam",
        0xE17E_0001,
        100,
    )
};

/// EXT-Q20, `ext_enh_pierce_launch_wall`: under `cf02_rules` the launched body produces the
/// existing wall slam. The control (no strap) staggers the Engineer and slams nothing.
pub const EXT_ENH_PIERCE_ENGINEER_WALL: PartyFixture = PartyFixture {
    base: &PIERCE_ENGINEER_WALL_BASE,
    two_player: false,
    tuning: PROVISIONAL_TUNING,
    script: &[punch_right(23), punch(28)],
    pilot: Pilot::None,
    donut: DonutSetup::NONE,
};

/// The registry of the `ext_enh_*` fixtures.
pub const EXT_ENH_FIXTURES: [&PartyFixture; 4] = [
    &EXT_ENH_PIERCE_GOBLIN,
    &EXT_ENH_PIERCE_ENGINEER,
    &EXT_ENH_PIERCE_ENGINEER_WALL,
    &EXT_ENH_NON_PIERCE,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boss_scene::load_arena;
    use crate::cf02_fixtures::find_party_fixture;
    use crate::combat::CombatEvent;
    use crate::combat_scene::CombatState;
    use crate::corridor::SceneSim;
    use crate::env_kit::EnvKit;
    use crate::feel::{KICK_LAUNCH_VX, KICK_LAUNCH_VY};
    use crate::goblin::GoblinMode;
    use crate::party_scene::PartyFixtureSim;
    use crate::story_unlock::{FIST_REINFORCED, FIST_REINFORCED_LAUNCH};
    use std::path::PathBuf;

    const LAYOUT: &str = "assets/levels/floor01/corridor_abc_sample.json";

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    fn kit_of(fixture: &PartyFixture) -> EnvKit {
        if fixture.base.boss.is_some() {
            load_arena(&root()).unwrap()
        } else if fixture.base.room == crate::combat_scene::FixtureRoom::Arena {
            crate::cf02::arena::load_arena(&root()).unwrap()
        } else {
            EnvKit::load(&root(), LAYOUT).unwrap()
        }
    }

    /// The fist alone (the CP-D fixtures' declared start).
    fn fist_only() -> StorySetup {
        StorySetup::NONE.with_hold("fist_reinforced")
    }

    /// A sim of `fixture` on `kit` under an explicit story (the fixture's own name still picks the
    /// room rules, the llama opt-ins and the script).
    fn sim_with(
        kit: &EnvKit,
        fixture: &'static PartyFixture,
        story: StorySetup,
    ) -> PartyFixtureSim {
        let scene = SceneSim::new_at(kit, 360, fixture.base.carl_x).unwrap();
        let combat = CombatState::new(fixture.base, kit, &scene)
            .unwrap()
            .with_donut(fixture.donut)
            .with_story(story);
        PartyFixtureSim::from_parts(scene, combat, fixture)
    }

    fn at_tick(sim: &mut PartyFixtureSim, tick: u64) {
        while sim.scene.world.tick < tick {
            sim.step_scripted();
        }
    }

    fn lines(sim: &PartyFixtureSim) -> Vec<String> {
        assert_eq!(sim.combat.dropped_events, 0);
        sim.combat.events.iter().map(ToString::to_string).collect()
    }

    fn named(name: &str) -> PartyFixtureSim {
        let fixture = find_party_fixture(name).expect("a registered fixture");
        let mut sim = PartyFixtureSim::new(&kit_of(fixture), 360, fixture).unwrap();
        sim.run_scripted(fixture.base.ticks);
        sim
    }

    #[test]
    fn the_registry_is_listed_and_every_fixture_holds_the_strap_by_the_pin() {
        let names = crate::cf02_fixtures::list_fixtures("ext_enh_");
        assert_eq!(names.len(), EXT_ENH_FIXTURES.len());
        for fixture in EXT_ENH_FIXTURES {
            let setup = crate::carl_prog_fixtures::story_setup(fixture.name());
            assert!(
                setup.holds().contains(&FIST_REINFORCED),
                "{}",
                fixture.name()
            );
            assert!(
                setup.holds().contains(&FIST_REINFORCED_LAUNCH),
                "{}",
                fixture.name()
            );
            assert!(setup.trigger_ids().is_empty(), "no trigger is armed");
        }
        // Only this registry holds the strap by name.
        for other in ["carl_prog_pierce_goblin", "carl_prog_fist_stagger"] {
            let setup = crate::carl_prog_fixtures::story_setup(other);
            assert!(!setup.holds().contains(&FIST_REINFORCED_LAUNCH), "{other}");
        }
    }

    /// EXT-Q20: a haymaker into the goblin's committed smear launches it with the push kick's
    /// impulse; the control (the same input, the fist and no strap) staggers it for 28 ticks.
    #[test]
    fn ext_enh_pierce_launch_goblin() {
        let fixture = &EXT_ENH_PIERCE_GOBLIN;
        let kit = kit_of(fixture);
        let mut sim = PartyFixtureSim::new(&kit, 360, fixture).unwrap();
        at_tick(&mut sim, 65);
        let goblin = &sim.combat.enemies[0];
        assert_eq!(goblin.mode, GoblinMode::Launched, "launched, not staggered");
        assert_eq!((goblin.vx, goblin.vy), (KICK_LAUNCH_VX, KICK_LAUNCH_VY));
        assert_eq!(goblin.stagger_left, 0);
        assert!(
            goblin.launch.is_some(),
            "the move instance is the launch id"
        );
        let events = lines(&sim);
        assert!(
            events.iter().any(|l| l.contains("kind=hit")
                && l.contains("tick=65")
                && l.contains("move=haymaker")),
            "{events:?}"
        );
        assert_eq!(sim.combat.pierce_count(), 1, "still a pierce (CP-Q42 cue)");
        // The same input without the strap: the 28-tick stagger (CP-D, unchanged).
        let control = &crate::carl_prog_fixtures::CARL_PROG_PIERCE_GOBLIN;
        let mut plain = PartyFixtureSim::new(&kit_of(control), 360, control).unwrap();
        at_tick(&mut plain, 65);
        let goblin = &plain.combat.enemies[0];
        assert_eq!(goblin.mode, GoblinMode::Hurt);
        assert_eq!(goblin.stagger_left, 28);
        assert!(
            goblin.vx < KICK_LAUNCH_VX,
            "the stagger's own knock, not the launch"
        );
        assert_eq!(plain.combat.pierce_count(), 1);
        // The hit, the damage and the interruption read the same up to the reaction.
        let strip = |s: &PartyFixtureSim| -> Vec<String> {
            lines(s)
                .into_iter()
                .filter(|l| l.contains("kind=hit") || l.contains("kind=goblin_interrupted"))
                .collect()
        };
        assert_eq!(
            strip(&sim),
            strip(&plain),
            "the same hit, damage and interruption"
        );
        assert_eq!(
            sim.combat.enemies[0].health, plain.combat.enemies[0].health,
            "the haymaker's damage is unchanged"
        );
        // Later the launched goblin flies and lies down (the Launched path), the control only
        // recovers from its stagger.
        at_tick(&mut sim, 80);
        assert_ne!(sim.combat.enemies[0].mode, GoblinMode::Hurt);
    }

    /// EXT-Q20: the Engineer's committed launch is pierced and launched the same way.
    #[test]
    fn ext_enh_pierce_launch_engineer() {
        let fixture = &EXT_ENH_PIERCE_ENGINEER;
        let mut sim = PartyFixtureSim::new(&kit_of(fixture), 360, fixture).unwrap();
        at_tick(&mut sim, 35);
        let goblin = &sim.combat.enemies[0];
        assert_eq!(goblin.mode, GoblinMode::Launched);
        assert_eq!(goblin.vx.abs(), KICK_LAUNCH_VX);
        let control = &crate::carl_prog_fixtures::CARL_PROG_PIERCE_ENGINEER;
        let mut plain = PartyFixtureSim::new(&kit_of(control), 360, control).unwrap();
        at_tick(&mut plain, 35);
        assert_eq!(plain.combat.enemies[0].mode, GoblinMode::Hurt);
    }

    /// EXT-Q20, `ext_enh_pierce_launch_wall`: under `cf02_rules` the Engineer launched by the
    /// pierce meets the parapet: exactly one `WallSlam`. The control (the fist, no strap) staggers
    /// him in place and logs none.
    #[test]
    fn ext_enh_pierce_launch_wall() {
        let slams = |sim: &PartyFixtureSim| {
            sim.combat
                .events
                .iter()
                .filter(|e| matches!(e, CombatEvent::WallSlam { .. }))
                .count()
        };
        let fixture = &EXT_ENH_PIERCE_ENGINEER_WALL;
        let kit = kit_of(fixture);
        let mut strap = PartyFixtureSim::new(&kit, 360, fixture).unwrap();
        strap.run_scripted(fixture.base.ticks);
        let mut control = sim_with(&kit, fixture, fist_only());
        control.run_scripted(fixture.base.ticks);
        assert_eq!(slams(&strap), 1, "{:?}", lines(&strap));
        assert_eq!(slams(&control), 0);
        // The pierce itself is the same one: the fixture's hit tick and the interruption.
        let hit = |sim: &PartyFixtureSim| {
            lines(sim)
                .into_iter()
                .find(|l| l.contains("kind=hit") && l.contains("move=haymaker"))
        };
        assert_eq!(hit(&strap), hit(&control));
        assert!(hit(&strap).is_some_and(|l| l.contains("tick=35")));
        assert_eq!(strap.combat.pierce_count(), 1);
    }

    /// EXT-Q20, KC12: the llama keeps the committed rush's `Interrupt` (the stagger, the rush
    /// cooldown floor, `LlamaInterrupted`) and is never launched: the whole event trace of the KC12
    /// pierce fixture is the same with and without the strap.
    #[test]
    fn ext_enh_llama_unchanged() {
        let fixture = &crate::corral_fixtures::PIERCE_HAYMAKER;
        let kit = EnvKit::load(&root(), crate::corral_eval::LAYOUT).unwrap();
        let run = |story: StorySetup| {
            let mut sim = sim_with(&kit, fixture, story);
            sim.run_scripted(fixture.base.ticks);
            sim
        };
        let strap = run(held_setup());
        let plain = run(fist_only());
        assert_eq!(lines(&strap), lines(&plain), "the same trace");
        let interrupts = |sim: &PartyFixtureSim| {
            sim.combat
                .events
                .iter()
                .filter(|e| matches!(e, CombatEvent::LlamaInterrupted { .. }))
                .count()
        };
        assert_eq!(interrupts(&strap), 1, "the pierce interrupts the rush");
        assert_eq!(interrupts(&plain), 1);
        assert_eq!(strap.combat.pierce_count(), 1);
        assert_eq!(
            (strap.combat.llamas[0].mode, strap.combat.llamas[0].x),
            (plain.combat.llamas[0].mode, plain.combat.llamas[0].x)
        );
        assert!(
            strap
                .combat
                .events
                .iter()
                .all(|e| !matches!(e, CombatEvent::WallSlam { .. }))
        );
    }

    /// EXT-Q20: the Juicer's (super armour) and the Ball of Swine's reactions are identical with
    /// and without the record: every boss event of the run reads the same.
    #[test]
    fn ext_enh_no_boss() {
        // The Juicer: the CP-D poise fixture, a jab and a haymaker into its pound tell.
        let fixture = &crate::carl_prog_fixtures::CARL_PROG_BOSS_POISE;
        let kit = kit_of(fixture);
        let run = |story: StorySetup| {
            let mut sim = sim_with(&kit, fixture, story);
            sim.run_scripted(fixture.base.ticks);
            sim
        };
        let strap = run(held_setup());
        let plain = run(fist_only());
        let boss_lines = |sim: &PartyFixtureSim| -> Vec<String> {
            lines(sim)
                .into_iter()
                .filter(|l| l.contains("kind=boss_") || l.contains("kind=hit"))
                .collect()
        };
        assert!(!boss_lines(&plain).is_empty());
        assert_eq!(boss_lines(&strap), boss_lines(&plain), "the Juicer");
        assert_eq!(strap.combat.pierce_count(), 0, "a boss is not a pierce");
        // The Ball of Swine: the solo clear's first 3000 ticks, every `boss_` event the same.
        let ball = |story: StorySetup| {
            let mut rig = crate::ball_fixtures::Rig::new(
                &root(),
                &crate::ball_fixtures::BALL01_FULL_CLEAR_SOLO,
            )
            .unwrap();
            rig.sim.combat = rig.sim.combat.clone().with_story(story);
            for _ in 0..3000 {
                rig.step_scripted();
            }
            lines(&rig.sim)
                .into_iter()
                .filter(|l| l.contains("kind=boss_"))
                .collect::<Vec<_>>()
        };
        let with = ball(held_setup());
        assert!(!with.is_empty(), "the Ball fought");
        assert_eq!(with, ball(fist_only()), "the Ball of Swine");
    }

    /// EXT-Q20: a haymaker that pierces nothing (an idle goblin) is unchanged with the strap held.
    #[test]
    fn ext_enh_non_pierce_unchanged() {
        let strap = named("ext_enh_non_pierce");
        let control = &crate::carl_prog_fixtures::CARL_PROG_FIST_STAGGER;
        let mut plain = PartyFixtureSim::new(&kit_of(control), 360, control).unwrap();
        plain.run_scripted(control.base.ticks);
        assert_eq!(lines(&strap), lines(&plain), "every event reads the same");
        assert!(
            strap
                .combat
                .events
                .iter()
                .all(|e| !matches!(e, CombatEvent::GoblinInterrupted { .. }))
        );
        // And the haymaker's 28-tick stagger is there on the tick it lands.
        let fixture = &EXT_ENH_NON_PIERCE;
        let mut sim = PartyFixtureSim::new(&kit_of(fixture), 360, fixture).unwrap();
        let hit_tick = sim
            .combat
            .events
            .iter()
            .chain(strap.combat.events.iter())
            .find_map(|e| match e {
                CombatEvent::Hit {
                    tick,
                    move_id: crate::combat::MoveId::Haymaker,
                    ..
                } => Some(*tick),
                _ => None,
            })
            .expect("the haymaker lands");
        at_tick(&mut sim, hit_tick);
        assert!(
            sim.combat
                .enemies
                .iter()
                .any(|g| g.mode == GoblinMode::Hurt && g.stagger_left == 28),
            "a 28-tick stagger"
        );
        assert!(
            sim.combat
                .enemies
                .iter()
                .all(|g| g.mode != GoblinMode::Launched)
        );
    }
}
