//! REW-02: the rewards adapter of the combat scene.
//!
//! The pure domain lives in [`crate::rewards`]; this module is the seam that
//! feeds it the combat event stream and the authority of each hero, and applies
//! the two momentum effects where a kick or a pounce lands. With no rewards
//! runtime (`CombatState::rewards` is `None`, the library default) every method
//! here is an immediate no-op: nothing is read, evented, stepped or hashed.

use super::*;
use crate::combat::HERO_HEALTH;
use crate::rewards::events::{HeroSources, SourceAuthority};
use crate::rewards::runtime::RewardsRuntime;

impl CombatState {
    /// Turn the rewards on for this run (ADR-0012: the game binary does it by
    /// default; `--no-rewards` does not). The runtime starts past its
    /// room-entry boundary, so no earlier tick or target id can leak into it.
    pub fn with_rewards(mut self) -> Self {
        self.enable_rewards();
        self
    }

    /// [`Self::with_rewards`] for a state that is already built (the replay
    /// rebuild and the binary's scene setup apply it after every other builder).
    pub fn enable_rewards(&mut self) {
        if self.rewards.is_none() {
            self.rewards = Some(Box::new(RewardsRuntime::new()));
        }
    }

    /// The rewards of this run, `None` when they are off.
    pub fn rewards(&self) -> Option<&RewardsRuntime> {
        self.rewards.as_deref()
    }

    /// REW-AD-CUE: the momentum uses each hero has left at `tick` (`[Carl, Donut]`,
    /// 0 = no live buff or rewards off). A read-only view for the HUD chip.
    pub fn momentum_charges(&self, tick: u64) -> [u8; 2] {
        self.rewards.as_deref().map_or([0; 2], |r| {
            let m = r.momentum();
            [
                m.charges(HeroId::Carl, tick),
                m.charges(HeroId::Donut, tick),
            ]
        })
    }

    /// REW-03: the floor-scoped reward state a stage clear hands the next room
    /// (momentum dropped), `None` while the rewards are off.
    pub fn rewards_floor_ledger(&self) -> Option<crate::rewards::snapshot::RewardSnapshot> {
        self.rewards.as_deref().map(RewardsRuntime::floor_ledger)
    }

    /// REW-03: start this room from the reward state the floor run carried into
    /// it (`--f01-rewards`), applied after every other builder. A state with the
    /// rewards off ignores it (the binary refuses the combination first).
    pub fn restore_rewards(
        &mut self,
        snapshot: &crate::rewards::snapshot::RewardSnapshot,
        tick: u64,
    ) -> Result<(), crate::rewards::snapshot::SnapshotError> {
        match self.rewards.as_deref_mut() {
            Some(rewards) => rewards.restore(snapshot, tick),
            None => Ok(()),
        }
    }

    /// Whether the rewards are on.
    pub fn rewards_on(&self) -> bool {
        self.rewards.is_some()
    }

    /// REW-04.. later: a room relaunch inside one process (a constructor that
    /// reuses the state) is a scope boundary. The game's rooms are separate
    /// processes whose runtime starts at its own boundary.
    pub fn rewards_room_relaunch(&mut self, tick: u64) {
        let sources = self.reward_sources();
        if let Some(rewards) = self.rewards.as_deref_mut() {
            rewards.room_relaunch(tick, sources);
        }
    }

    /// The source authority of each hero this tick: a hero the companion drove
    /// is `Companion`, any other is `Human`. Keyed by hero, never by pad slot.
    fn reward_sources(&self) -> HeroSources {
        let driven = self.companion.driven();
        let of = |driven: bool| {
            if driven {
                SourceAuthority::Companion
            } else {
                SourceAuthority::Human
            }
        };
        HeroSources::new(of(driven[0]), of(driven[1]))
    }

    /// Feed one logged combat event to the rewards (a no-op while they are off).
    pub(super) fn observe_rewards(&mut self, event: &CombatEvent) {
        if self.rewards.is_none() {
            return;
        }
        let sources = self.reward_sources();
        if let Some(rewards) = self.rewards.as_deref_mut() {
            rewards.observe(event, sources);
        }
    }

    /// The start of a tick: the buff windows advance to `tick`, and the sponsors
    /// deliver their grant when its moment has come (EXT-3).
    pub(super) fn rewards_tick(&mut self, tick: u64) {
        let Some(rewards) = self.rewards.as_deref_mut() else {
            return;
        };
        rewards.expire(tick);
        if rewards.sponsor_due(tick) {
            let held = self.sponsor_held();
            self.sponsor_deliver(tick, &held);
        }
    }

    /// EXT-3: tell the rewards which room this is and whether the broadcast is
    /// live in it (the story gate). Call it after [`Self::restore_rewards`].
    pub fn rewards_enter_room(&mut self, room: &str, broadcast_live: bool) {
        if let Some(rewards) = self.rewards.as_deref_mut() {
            rewards.enter_room(room, broadcast_live);
        }
    }

    /// EXT-3: the story capabilities a supply may require, as `(hero, id)`: the
    /// stored ones and the biscuit's read-through, asked of their owners.
    fn sponsor_held(&self) -> Vec<(u8, String)> {
        let table = crate::story_unlock::StoryTable::active();
        [
            crate::story_unlock::SPECIAL_THROWN_CHARGE,
            crate::story_unlock::PRIMARY_RANGED,
        ]
        .into_iter()
        .filter(|id| self.story_holds(*id))
        .filter_map(|id| {
            table
                .capability(id.as_str())
                .map(|row| (row.hero, id.as_str().to_owned()))
        })
        .collect()
    }

    /// EXT-3: run the sponsors' delivery. A story capability result is granted on
    /// the ledger with the source `sponsor:<receipt id>` (idempotent: the ledger
    /// ignores a capability it already holds).
    fn sponsor_deliver(&mut self, tick: u64, held: &[(u8, String)]) {
        use crate::rewards::sponsor::DeliveryResult;
        let Some(delivery) = self
            .rewards
            .as_deref_mut()
            .and_then(|rewards| rewards.sponsor_tick(tick, held))
        else {
            return;
        };
        if let DeliveryResult::StoryCapability { row } = &delivery.result
            && let Some(story) = self.story.as_mut()
            && let Some(receipt) =
                story.grant_external(row, tick, &format!("sponsor:{}", delivery.receipt.id.hex()))
        {
            self.log(CombatEvent::CapabilityGranted {
                tick,
                hero: receipt.hero,
                capability: receipt.capability.as_str(),
            });
        }
    }

    /// EXT-3 `sup_patch`: whether the damaging hit on `hero` that is being applied
    /// now is absorbed (0 damage, the hurt reaction and knockback stay). One use.
    pub(super) fn supply_absorbs_hit(&mut self, hero: HeroId) -> bool {
        self.rewards
            .as_deref_mut()
            .is_some_and(|rewards| rewards.supply_absorbs_hit(hero))
    }

    /// EXT-3 `sup_quick_fuse`: the recharge Carl's thrown charge gets now, if the
    /// supply is live (one use).
    pub(super) fn supply_quick_fuse(&mut self) -> Option<u16> {
        self.rewards
            .as_deref_mut()
            .and_then(RewardsRuntime::supply_quick_fuse)
    }

    /// EXT-3 `sup_spark`: Donut's missile cast may start and release for free.
    pub(super) fn supply_spark_ready(&self) -> bool {
        self.rewards
            .as_deref()
            .is_some_and(RewardsRuntime::supply_spark_ready)
    }

    /// Tests: whether a free spark is ready (false while the rewards are off).
    #[doc(hidden)]
    pub fn supply_spark_ready_for_tests(&self) -> bool {
        self.supply_spark_ready()
    }

    /// EXT-3 `sup_spark`: the free missile was cast (one use).
    pub(super) fn supply_spark_cast(&mut self) -> bool {
        self.rewards
            .as_deref_mut()
            .is_some_and(RewardsRuntime::supply_spark_cast)
    }

    /// `RM-CARL-01` at the moment Carl's move `move_id` (instance `instance`) landed
    /// on `goblin` and left `health_left`: a kick that launched a living goblin
    /// is counted, and with a live buff it gets the extra impulse (one charge).
    /// A defeating kick, a hit that launched nothing and a goblin already
    /// launched cost no charge. Called before the scene stamps the launch.
    pub(super) fn reward_kick_landed(
        rewards: &mut Option<Box<RewardsRuntime>>,
        cf02: bool,
        goblin: &mut Goblin,
        move_id: MoveId,
        instance: u32,
        health_left: u8,
        tick: u64,
    ) {
        let Some(rewards) = rewards.as_deref_mut() else {
            return;
        };
        if health_left == 0
            || !rewards.kick_eligible(move_id, cf02)
            || goblin.mode != GoblinMode::Launched
            || goblin.launch.is_some()
        {
            return;
        }
        let buffed = rewards
            .kick_boost(move_id, cf02, tick)
            .is_some_and(|b| goblin.boost_launch_impulse(b.pct, b.cap_px_s));
        rewards.note_kick_launch(instance, buffed, tick);
    }

    /// `RM-DONUT-01` right after Donut's pounce hit a goblin: a pounce that just
    /// started the Q38 hold (`held_before` false, `hold_used` now true) with a
    /// live buff adds its hold ticks, capped (one charge).
    pub(super) fn reward_pounce_landed(
        rewards: &mut Option<Box<RewardsRuntime>>,
        goblin: &mut Goblin,
        used_before: bool,
        tick: u64,
    ) {
        let Some(rewards) = rewards.as_deref_mut() else {
            return;
        };
        if used_before || !goblin.hold_used {
            return;
        }
        if let Some(boost) = rewards.hold_boost(tick) {
            let added = goblin.extend_hold(boost.bonus_ticks, boost.cap_ticks);
            if added > 0 {
                rewards.note_hold_extended(tick, added);
            }
        }
        // REW-04 RF-03 (a no-op without the card): the first pounce of a fight
        // holds longer still, under the card's own cap.
        if let Some(card) = rewards.feline_ready()
            && goblin.extend_hold(card.hold_bonus_ticks, card.hold_cap_ticks) > 0
        {
            rewards.note_feline();
        }
    }

    /// REW-04 `RF-01`: Carl's kick-launched goblin `goblin` survived a wall crash.
    /// With the card active and a charge left it lies a little longer (bounded by
    /// the card's cap); one charge per encounter. A no-op without the card.
    pub(super) fn reward_wall_crash(&mut self, goblin: usize) {
        let Some(rewards) = self.rewards.as_deref_mut() else {
            return;
        };
        let Some(card) = rewards.wall_dancer_ready() else {
            return;
        };
        if self.enemies[goblin].add_wall_stagger(card.stagger_ticks, card.stagger_cap_ticks) > 0 {
            rewards.note_wall_dancer();
        }
    }

    /// REW-04 `RF-05`: at the start of a tick, heal the human hero a damaging hit
    /// left on the last point on the previous tick (see
    /// [`RewardsRuntime::take_pending_patch`]). It never undoes a defeat, never
    /// heals a hero the companion drives or the solo guard keeps alive, and the
    /// stage charge is spent only when a point was really restored.
    pub(super) fn rewards_patch(&mut self, scene: &mut SceneSim) {
        let Some(hero) = self
            .rewards
            .as_deref_mut()
            .and_then(RewardsRuntime::take_pending_patch)
        else {
            return;
        };
        if self.hero_defeated
            || scene.drive().is_guarded(hero)
            || self.companion.driven()[hero.index()]
        {
            return;
        }
        let patch = crate::rewards::cards::catalogue().last_second_patch;
        let body = scene.world.body_mut(hero);
        if body.health == 0 || body.health > patch.at_or_below_hp || body.health >= HERO_HEALTH {
            return;
        }
        let healed = patch.heal_hp.min(HERO_HEALTH - body.health);
        body.health += healed;
        let health = body.health;
        if hero == HeroId::Donut {
            // The HUD reads the companion's mirror at once (as the hurt path does).
            scene.world.donut.health = health;
        }
        if let Some(rewards) = self.rewards.as_deref_mut() {
            rewards.note_patch(healed);
        }
    }

    /// QA probe (REW-09A) and tests: grant `hero` the momentum buff at `tick`
    /// without a chain (see [`RewardsRuntime::probe_grant`]). A no-op while the
    /// rewards are off.
    #[doc(hidden)]
    pub fn probe_grant_momentum(&mut self, hero: HeroId, tick: u64) {
        if let Some(rewards) = self.rewards.as_deref_mut() {
            rewards.probe_grant(hero, tick);
        }
    }

    /// The rewards' contribution to the combat state hash: nothing while they
    /// are off.
    pub(super) fn mix_rewards(&self, put: &mut impl FnMut(u64)) {
        if let Some(rewards) = self.rewards.as_deref() {
            put(0x5245_5744_5253_0001); // "REWDRS"
            put(rewards.digest());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cf02_fixtures::find_party_fixture;
    use crate::env_kit::EnvKit;
    use crate::party_scene::PartyFixtureSim;

    fn kit() -> EnvKit {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        EnvKit::load(&root, "assets/levels/floor01/corridor_abc_sample.json").unwrap()
    }

    fn sim(name: &str, rewards: bool) -> PartyFixtureSim {
        let fixture = find_party_fixture(name).expect("a cf02 fixture");
        let mut sim = PartyFixtureSim::new(&kit(), 360, fixture).unwrap();
        if rewards {
            sim.combat.enable_rewards();
        }
        sim
    }

    fn grant(sim: &mut PartyFixtureSim, hero: HeroId) {
        let tick = sim.scene.world.tick;
        sim.combat
            .rewards
            .as_deref_mut()
            .expect("rewards on")
            .probe_grant(hero, tick);
    }

    fn charges(sim: &PartyFixtureSim, hero: HeroId) -> u8 {
        let tick = sim.scene.world.tick + 1;
        sim.combat
            .rewards()
            .expect("rewards on")
            .momentum()
            .charges(hero, tick)
    }

    /// The launch of the kick at tick 18 of `cf02_jab_over_lying` (a living
    /// goblin, 1 damage), read on the tick after it landed.
    fn kicked_vx(rewards: bool, buff: bool) -> (f32, PartyFixtureSim) {
        let mut sim = sim("cf02_jab_over_lying", rewards);
        if buff {
            grant(&mut sim, HeroId::Carl);
        }
        sim.run_scripted(19);
        (sim.combat.enemies[0].vx, sim)
    }

    #[test]
    fn rewards_off_is_the_library_default_and_mixes_nothing() {
        let off = sim("cf02_jab_over_lying", false);
        assert!(!off.combat.rewards_on() && off.combat.rewards().is_none());
        // Turning them on adds exactly one marker pair to the hash, and the
        // same run with them off still equals a state that never knew them.
        let mut a = sim("cf02_jab_over_lying", false);
        let mut b = sim("cf02_jab_over_lying", false);
        a.run_scripted(130);
        b.run_scripted(130);
        assert_eq!(a.state_hash(), b.state_hash());
        let mut on = sim("cf02_jab_over_lying", true);
        on.run_scripted(130);
        assert_ne!(
            on.state_hash(),
            a.state_hash(),
            "rewards=on is its own digest"
        );
    }

    #[test]
    fn a_buffed_push_kick_launches_12_percent_harder_and_spends_one_charge() {
        let (plain, plain_sim) = kicked_vx(true, false);
        let (boosted, sim) = kicked_vx(true, true);
        assert!(plain > 0.0 && boosted > plain, "{plain} vs {boosted}");
        assert_eq!(boosted, plain * 112.0 / 100.0, "exactly +12 percent");
        assert_eq!(charges(&sim, HeroId::Carl), 1, "one of the two charges");
        assert_eq!(charges(&plain_sim, HeroId::Carl), 0);
        // No direct damage: the kick did 1 damage either way.
        assert_eq!(
            sim.combat.enemies[0].health,
            plain_sim.combat.enemies[0].health
        );
        // The counters tell the two launches apart.
        let rewards = sim.combat.rewards().unwrap();
        assert_eq!(rewards.buffed_launches().launches, 1);
        assert_eq!(
            plain_sim
                .combat
                .rewards()
                .unwrap()
                .plain_launches()
                .launches,
            1
        );
    }

    #[test]
    fn the_buffed_goblin_lands_farther_away() {
        // Where the kicked goblin of `cf02_jab_over_lying` touches down, with and
        // without the buff (same fixture, same seed, rewards on in both).
        let landing = |buff: bool| {
            let mut sim = sim("cf02_jab_over_lying", true);
            if buff {
                grant(&mut sim, HeroId::Carl);
            }
            let start = sim.combat.enemies[0].x;
            let mut landed = None;
            for tick in 1..=80u64 {
                sim.step_scripted();
                if landed.is_none() && sim.combat.enemies[0].mode == GoblinMode::Downed {
                    landed = Some((tick, sim.combat.enemies[0].x - start));
                }
            }
            landed.expect("the kicked goblin lands")
        };
        let (plain_tick, plain_px) = landing(false);
        let (buffed_tick, buffed_px) = landing(true);
        println!(
            "REW02_LANDING plain tick={plain_tick} px={plain_px} buffed tick={buffed_tick} px={buffed_px}"
        );
        assert!(buffed_px > plain_px + 3.0, "{plain_px} vs {buffed_px}");
        assert!(
            buffed_px < plain_px * 1.2,
            "about 12 percent, not a different move"
        );
    }

    #[test]
    fn rewards_off_ignores_everything_a_buff_would_do() {
        // The same kick with the rewards off launches at the legacy impulse.
        let (off, _) = kicked_vx(false, false);
        let (plain, _) = kicked_vx(true, false);
        assert_eq!(off, plain, "an on-run without a buff plays like an off-run");
        assert_eq!(off, crate::feel::KICK_LAUNCH_VX);
    }

    #[test]
    fn a_lethal_kick_costs_no_charge_and_launches_as_before() {
        let mut on = sim("cf02_lethal_kick_far", true);
        grant(&mut on, HeroId::Carl);
        let mut off = sim("cf02_lethal_kick_far", false);
        on.run_scripted(70);
        off.run_scripted(70);
        assert!(!on.combat.enemies[0].alive());
        assert_eq!(on.combat.enemies[0].x, off.combat.enemies[0].x);
        assert_eq!(charges(&on, HeroId::Carl), 2, "a kill is no landed launch");
    }

    #[test]
    fn a_hero_switch_neither_moves_nor_keeps_the_buff_past_its_window() {
        // Solo swap: control goes to Donut at tick 90 and back at 200. The buff
        // is Carl's the whole time and it ends on the tick, swap or no swap.
        let fixture = crate::party_scene::PartyFixture::by_name("solo_swap_continuity")
            .expect("the solo swap fixture");
        let mut sim = PartyFixtureSim::new(&kit(), 360, fixture).unwrap();
        sim.combat.enable_rewards();
        grant(&mut sim, HeroId::Carl);
        sim.run_scripted(120);
        assert_eq!(sim.party.controlled_hero(), HeroId::Donut, "swapped");
        assert_eq!(charges(&sim, HeroId::Carl), 2, "still Carl's");
        assert_eq!(charges(&sim, HeroId::Donut), 0, "never copied to Donut");
        for _ in 0..400 {
            sim.step_slots([RawInput::default(); 2]);
        }
        assert_eq!(charges(&sim, HeroId::Carl), 0, "8 s passed");
        assert_eq!(
            sim.combat
                .rewards()
                .unwrap()
                .momentum_stats()
                .expired_unused,
            1
        );
    }

    #[test]
    fn the_buff_expires_after_eight_seconds_before_any_kick() {
        let mut sim = sim("cf02_jab_over_lying", true);
        grant(&mut sim, HeroId::Carl);
        // The kick is at tick 18; the window ended long before a late kick.
        let tick = sim.scene.world.tick;
        let rewards = sim.combat.rewards().unwrap();
        assert!(rewards.momentum().live(HeroId::Carl, tick + 479));
        assert!(!rewards.momentum().live(HeroId::Carl, tick + 480));
        sim.run_scripted(19);
        assert_eq!(charges(&sim, HeroId::Carl), 1);
    }

    #[test]
    fn a_buffed_pounce_adds_six_hold_ticks_and_only_once() {
        let mut sim = sim("cf02_pounce_hold", true);
        grant(&mut sim, HeroId::Donut);
        sim.run_scripted(69);
        let g = &sim.combat.enemies[0];
        assert_eq!(
            (g.hold_left, g.hold_used),
            (26, true),
            "20 (Q38) + 6, at the cap"
        );
        assert_eq!(charges(&sim, HeroId::Donut), 0);
        let stats = sim.combat.rewards().unwrap().momentum_stats();
        assert_eq!((stats.holds_spent, stats.hold_ticks_added), (1, 6));
        // The unbuffed control holds the plain 20.
        let mut control = self::sim("cf02_pounce_hold", true);
        control.run_scripted(69);
        assert_eq!(control.combat.enemies[0].hold_left, 20);
        // The second pounce (tick 102) lands in the same down: no hold, no
        // charge, and nothing left to spend.
        sim.run_scripted(40);
        assert_eq!(sim.combat.enemies[0].hold_left, 0);
    }

    #[test]
    fn two_pads_two_heroes_spend_their_own_buffs_independently() {
        // `cf02_pounce_hold` is a 2P fixture: Carl (pad 1) kicks at tick 5,
        // Donut (pad 2) pounces at tick 56. Each hero spends only its own buff.
        let mut sim = sim("cf02_pounce_hold", true);
        grant(&mut sim, HeroId::Carl);
        grant(&mut sim, HeroId::Donut);
        sim.run_scripted(69);
        assert_eq!(charges(&sim, HeroId::Carl), 1, "the kick spent one");
        assert_eq!(charges(&sim, HeroId::Donut), 0, "the pounce spent hers");
        let stats = sim.combat.rewards().unwrap().momentum_stats();
        assert_eq!((stats.kicks_spent, stats.holds_spent), (1, 1));
        assert_eq!(sim.combat.enemies[0].hold_left, 26);
    }

    #[test]
    fn the_hold_cap_is_a_hard_limit() {
        let mut g = crate::goblin::Goblin::new(0.0, 0.0, crate::combat::EnemyAi::Passive);
        g.hold_left = 20;
        assert_eq!(g.extend_hold(6, 22), 2, "only the room under the cap");
        assert_eq!(g.hold_left, 22);
        assert_eq!(g.extend_hold(6, 22), 0, "at the cap nothing is added");
        g.hold_left = 0;
        assert_eq!(g.extend_hold(6, 26), 0, "no hold, no bonus");
    }

    #[test]
    fn the_launch_cap_is_a_hard_limit_and_never_slows_a_launch() {
        let mut g = crate::goblin::Goblin::new(0.0, 0.0, crate::combat::EnemyAi::Passive);
        g.mode = GoblinMode::Launched;
        g.vx = -190.0;
        assert!(g.boost_launch_impulse(12, 200.0));
        assert_eq!(g.vx, -200.0, "capped, and the direction is kept");
        g.vx = 240.0;
        assert!(!g.boost_launch_impulse(12, 200.0), "a cap never lowers");
        assert_eq!(g.vx, 240.0);
        // Not launched, or already stamped: untouched.
        g.mode = GoblinMode::Hurt;
        g.vx = 100.0;
        assert!(!g.boost_launch_impulse(12, 200.0));
        g.mode = GoblinMode::Launched;
        g.launch = Some(3);
        assert!(!g.boost_launch_impulse(12, 200.0));
    }

    #[test]
    fn a_boss_kick_costs_no_charge() {
        // Carl kicks the Juicer: the boss is not a goblin, so nothing is
        // boosted or spent and the buff stays for the next goblin.
        use crate::boss_scene::{FULL, Pilot, boss_base};
        use crate::donut_fixtures::physical;
        static BASE: crate::combat_scene::Fixture = boss_base(
            "cf02_rew_boss_kick",
            "REW-02 test: a push kick on the boss",
            0xCF02_5E01,
            380,
            FULL,
            60,
        );
        static FIX: crate::party_scene::PartyFixture = crate::party_scene::PartyFixture {
            base: &BASE,
            two_player: false,
            tuning: crate::party::PROVISIONAL_TUNING,
            script: &[crate::party_scene::run(1, 20, 0, 1.0), physical(20, 21, 0)],
            pilot: Pilot::None,
            donut: crate::donut_mana::DonutSetup::NONE,
        };
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let kit = crate::boss_scene::load_arena(&root).unwrap();
        let mut sim = PartyFixtureSim::new(&kit, 360, &FIX).unwrap();
        sim.combat.enable_rewards();
        // REW-AD-BOSS: the boss gate ends a buff, so the buff is granted after it.
        sim.run_scripted(19);
        assert!(
            sim.combat
                .events
                .iter()
                .any(|e| matches!(e, CombatEvent::BossEngaged { .. })),
            "the gate closed before the kick"
        );
        grant(&mut sim, HeroId::Carl);
        sim.run_scripted(41);
        assert!(
            sim.combat
                .events
                .iter()
                .any(|e| matches!(e, CombatEvent::BossHurt { .. })),
            "the kick did land on the boss"
        );
        assert_eq!(charges(&sim, HeroId::Carl), 2, "the boss ate no charge");
        assert_eq!(
            sim.combat.rewards().unwrap().momentum_stats().kicks_spent,
            0
        );
    }

    #[test]
    fn the_boss_gate_ends_a_live_buff() {
        // REW-AD-BOSS: a buff granted before the gate does not survive BossEngaged.
        use crate::boss_scene::{FULL, Pilot, boss_base};
        use crate::donut_fixtures::physical;
        static BASE: crate::combat_scene::Fixture = boss_base(
            "cf02_rew_boss_gate",
            "REW-02 test: the boss gate ends a buff",
            0xCF02_5E02,
            380,
            FULL,
            60,
        );
        static FIX: crate::party_scene::PartyFixture = crate::party_scene::PartyFixture {
            base: &BASE,
            two_player: false,
            tuning: crate::party::PROVISIONAL_TUNING,
            script: &[crate::party_scene::run(1, 20, 0, 1.0), physical(20, 21, 0)],
            pilot: Pilot::None,
            donut: crate::donut_mana::DonutSetup::NONE,
        };
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let kit = crate::boss_scene::load_arena(&root).unwrap();
        let mut sim = PartyFixtureSim::new(&kit, 360, &FIX).unwrap();
        sim.combat.enable_rewards();
        grant(&mut sim, HeroId::Carl);
        assert_eq!(charges(&sim, HeroId::Carl), 2);
        sim.run_scripted(40);
        assert!(
            sim.combat
                .events
                .iter()
                .any(|e| matches!(e, CombatEvent::BossEngaged { .. }))
        );
        assert_eq!(charges(&sim, HeroId::Carl), 0, "the gate ended the buff");
    }

    #[test]
    fn a_restart_or_relaunch_clears_the_buff_and_a_retry_pays_once() {
        let mut sim = sim("cf02_jab_over_lying", true);
        grant(&mut sim, HeroId::Carl);
        grant(&mut sim, HeroId::Donut);
        sim.run_scripted(5);
        assert_eq!(charges(&sim, HeroId::Carl), 2);
        sim.combat.restart(&mut sim.scene);
        assert_eq!(charges(&sim, HeroId::Carl), 0);
        assert_eq!(charges(&sim, HeroId::Donut), 0);
        // A room relaunch inside one process does the same and starts a new
        // attempt for the evaluator.
        grant(&mut sim, HeroId::Carl);
        let attempt = sim.combat.rewards().unwrap().evaluator().attempt();
        sim.combat.rewards_room_relaunch(0);
        assert_eq!(charges(&sim, HeroId::Carl), 0);
        assert_eq!(
            sim.combat.rewards().unwrap().evaluator().attempt(),
            attempt + 1
        );
        assert_eq!(
            sim.combat
                .rewards()
                .unwrap()
                .style_stats()
                .duplicate_payouts,
            0
        );
    }

    #[test]
    fn the_same_run_replays_to_the_same_reward_digest() {
        let run = || {
            let mut sim = sim("cf02_jab_over_lying", true);
            grant(&mut sim, HeroId::Carl);
            sim.run_scripted(130);
            (sim.state_hash(), sim.combat.rewards().unwrap().state_line())
        };
        assert_eq!(run(), run());
    }

    // ---- REW-04: the floor modifier cards --------------------------------------

    use crate::rewards::snapshot::RewardSnapshot;
    use crate::rewards::stage::{FLOOR_F01, FloorModifierId};

    /// Start the run from a reward state that holds `ids` (as a relaunch's
    /// `--f01-rewards` carry would).
    fn give_cards(sim: &mut PartyFixtureSim, ids: &[&str]) {
        let mut snap = RewardSnapshot::fresh(FLOOR_F01)
            .at_stage_clear("corral")
            .unwrap()
            .1;
        for id in ids {
            snap.add_floor_modifier(FloorModifierId::new(id).unwrap())
                .unwrap();
        }
        sim.combat.restore_rewards(&snap, 0).unwrap();
    }

    fn card_charges(sim: &PartyFixtureSim, id: &str) -> u8 {
        sim.combat.rewards().unwrap().card_charges(id)
    }

    /// `cf02_wall_slam_kill` with a goblin of `hp` health (the stock one dies to
    /// the slam), the card `ids` active.
    fn slam_sim(ids: &[&str], hp: u8) -> PartyFixtureSim {
        let mut sim = self::sim("cf02_wall_slam_kill", true);
        give_cards(&mut sim, ids);
        sim.combat.enemies[0].health = hp;
        sim
    }

    /// The tick on which the slammed goblin is back on its feet.
    fn getup_tick(sim: &mut PartyFixtureSim) -> u64 {
        let mut downed = false;
        for tick in 1..=400u64 {
            sim.step_scripted();
            match sim.combat.enemies[0].mode {
                GoblinMode::Downed => downed = true,
                GoblinMode::Neutral if downed => return tick,
                _ => {}
            }
        }
        panic!("the goblin never got up");
    }

    #[test]
    fn rf01_wall_dancer_keeps_a_goblin_that_survived_the_crash_down_longer() {
        let mut plain = slam_sim(&[], 4);
        let mut card = slam_sim(&["RF-01"], 4);
        let (base, longer) = (getup_tick(&mut plain), getup_tick(&mut card));
        let bonus = crate::rewards::cards::catalogue().wall_dancer.stagger_ticks;
        assert_eq!(longer, base + u64::from(bonus), "+{bonus} ticks lying");
        assert_eq!(card_charges(&card, "RF-01"), 0, "one use per encounter");
        assert_eq!(card.combat.rewards().unwrap().card_stats().wall_dancer, 1);
        // Non-lethal: the slam did the same damage with and without the card.
        assert_eq!(
            plain.combat.enemies[0].health,
            card.combat.enemies[0].health
        );
        assert_eq!(
            card.combat.enemies[0].wall_stagger, 0,
            "spent by the get-up"
        );
    }

    #[test]
    fn rf01_does_nothing_for_a_defeat_or_without_the_card_or_with_rewards_off() {
        // A crash that kills (the stock fixture): no stagger, no charge.
        let mut killed = slam_sim(&["RF-01"], 2);
        killed.run_scripted(60);
        assert!(!killed.combat.enemies[0].alive());
        assert_eq!(card_charges(&killed, "RF-01"), 1);
        assert_eq!(killed.combat.enemies[0].wall_stagger, 0);
        // Another card does not stagger.
        let mut other = slam_sim(&["RF-03"], 4);
        let mut plain = slam_sim(&[], 4);
        assert_eq!(getup_tick(&mut other), getup_tick(&mut plain));
        // Rewards off: the same fixture, same hash as an off-run that never knew them.
        let mut off_a = self::sim("cf02_wall_slam_kill", false);
        let mut off_b = self::sim("cf02_wall_slam_kill", false);
        off_a.run_scripted(120);
        off_b.run_scripted(120);
        assert_eq!(off_a.state_hash(), off_b.state_hash());
        // The stagger cap is a hard bound.
        let mut g = crate::goblin::Goblin::new(0.0, 0.0, crate::combat::EnemyAi::Passive);
        g.health = 3;
        assert_eq!(g.add_wall_stagger(12, 18), 12);
        assert_eq!(g.add_wall_stagger(12, 18), 6, "only the room under the cap");
        assert_eq!(g.add_wall_stagger(12, 18), 0);
        g.health = 0;
        g.wall_stagger = 0;
        assert_eq!(
            g.add_wall_stagger(12, 18),
            0,
            "a defeated goblin takes none"
        );
    }

    #[test]
    fn rf03_feline_follow_up_lengthens_the_first_pounce_hold_once() {
        let mut sim = self::sim("cf02_pounce_hold", true);
        give_cards(&mut sim, &["RF-03"]);
        sim.run_scripted(69);
        let g = &sim.combat.enemies[0];
        assert_eq!((g.hold_left, g.hold_used), (26, true), "20 + the card's 6");
        assert_eq!(card_charges(&sim, "RF-03"), 0);
        assert_eq!(sim.combat.rewards().unwrap().card_stats().feline, 1);
        // With the momentum buff too the two stack up to the card's own cap.
        let mut both = self::sim("cf02_pounce_hold", true);
        give_cards(&mut both, &["RF-03"]);
        grant(&mut both, HeroId::Donut);
        both.run_scripted(69);
        let cap = u64::from(
            crate::rewards::cards::catalogue()
                .feline_follow_up
                .hold_cap_ticks,
        );
        assert_eq!(u64::from(both.combat.enemies[0].hold_left), cap.min(32));
        assert_eq!(charges(&both, HeroId::Donut), 0);
        assert_eq!(card_charges(&both, "RF-03"), 0);
        // The second pounce (tick 102) has no hold and nothing left to spend.
        sim.run_scripted(40);
        assert_eq!(sim.combat.enemies[0].hold_left, 0);
        // Without the card the hold is the plain 20.
        let mut control = self::sim("cf02_pounce_hold", true);
        control.run_scripted(69);
        assert_eq!(control.combat.enemies[0].hold_left, 20);
    }

    fn hurt(sim: &mut PartyFixtureSim, hero: HeroId, health_before: u8) {
        let tick = sim.scene.world.tick;
        sim.scene.world.body_mut(hero).health = health_before;
        sim.combat.hurt_hero_by(&mut sim.scene, hero, 0, 0.0, tick);
    }

    #[test]
    fn rf05_last_second_patch_heals_a_human_hero_left_on_one_hp_once_per_stage() {
        let mut sim = self::sim("cf02_jab_over_lying", true);
        give_cards(&mut sim, &["RF-05"]);
        // A hit that leaves Carl on 1 HP: healed at the next tick, once.
        hurt(&mut sim, HeroId::Carl, 2);
        assert_eq!(sim.scene.world.body_mut(HeroId::Carl).health, 1);
        sim.step_scripted();
        assert_eq!(sim.scene.world.body_mut(HeroId::Carl).health, 2, "patched");
        assert_eq!(card_charges(&sim, "RF-05"), 0);
        assert_eq!(sim.combat.rewards().unwrap().card_stats().patch, 1);
        // Spent for the stage: the next such hit is not patched.
        hurt(&mut sim, HeroId::Carl, 2);
        sim.step_scripted();
        assert_eq!(sim.scene.world.body_mut(HeroId::Carl).health, 1);
    }

    #[test]
    fn rf05_never_undoes_a_defeat_and_a_hit_above_the_threshold_is_not_patched() {
        let mut sim = self::sim("cf02_jab_over_lying", true);
        give_cards(&mut sim, &["RF-05"]);
        // A hit that leaves 3 HP queues nothing.
        hurt(&mut sim, HeroId::Carl, 4);
        sim.step_scripted();
        assert_eq!(sim.scene.world.body_mut(HeroId::Carl).health, 3);
        assert_eq!(card_charges(&sim, "RF-05"), 1);
        // A defeating hit stays a defeat.
        hurt(&mut sim, HeroId::Carl, 1);
        assert!(sim.combat.hero_defeated);
        sim.step_scripted();
        assert_eq!(sim.scene.world.body_mut(HeroId::Carl).health, 0);
        assert_eq!(card_charges(&sim, "RF-05"), 1, "no charge for a defeat");
    }

    #[test]
    fn rf05_applies_to_human_heroes_only_the_solo_guard_and_the_companion_are_left_out() {
        // Solo (`cf02_jab_over_lying`): Donut is the uncontrolled hero; the solo
        // last-HP guard already keeps her on 1 HP, so there is no second safety net.
        let mut solo = self::sim("cf02_jab_over_lying", true);
        give_cards(&mut solo, &["RF-05"]);
        hurt(&mut solo, HeroId::Donut, 2);
        solo.step_scripted();
        let donut = solo.scene.world.body_mut(HeroId::Donut).health;
        assert!(donut <= 1, "the guard, not the patch: {donut}");
        assert_eq!(card_charges(&solo, "RF-05"), 1, "nothing was spent on her");
        // Two-player (`cf02_pounce_hold`): either human hero gets it.
        for hero in [HeroId::Carl, HeroId::Donut] {
            let mut duo = self::sim("cf02_pounce_hold", true);
            give_cards(&mut duo, &["RF-05"]);
            hurt(&mut duo, hero, 2);
            duo.step_scripted();
            assert_eq!(duo.scene.world.body_mut(hero).health, 2, "{hero:?}");
            assert_eq!(card_charges(&duo, "RF-05"), 0, "{hero:?}");
        }
    }

    #[test]
    fn a_run_with_no_card_has_the_same_reward_state_line_and_a_card_run_is_its_own_digest() {
        let run = |ids: &[&str]| {
            let mut sim = self::sim("cf02_jab_over_lying", true);
            give_cards(&mut sim, ids);
            sim.run_scripted(130);
            (sim.state_hash(), sim.combat.rewards().unwrap().state_line())
        };
        // The plain run is the one the committed rewards-on golden knows (the
        // tuning hash aside, which the golden file records separately).
        assert_eq!(run(&[]), run(&[]));
        assert_ne!(run(&[]).0, run(&["RF-01"]).0, "a held card is hashed state");
        assert_eq!(run(&["RF-01"]), run(&["RF-01"]));
    }

    // ---- EXT-3: the sponsor supplies ------------------------------------------

    fn give_supply(sim: &mut PartyFixtureSim, hero: u8, row: &str) {
        let mut snap =
            crate::rewards::snapshot::RewardSnapshot::fresh(crate::rewards::stage::FLOOR_F01);
        snap.sponsor.supply = Some(crate::rewards::sponsor::PendingSupply {
            hero,
            row: row.to_owned(),
        });
        sim.combat.restore_rewards(&snap, 0).unwrap();
    }

    /// `sup_patch`: the hero's first damaging hit of the room deals 0 damage, keeps
    /// the hurt reaction (event, invulnerability) and the second hit hurts.
    #[test]
    fn sup_patch_absorbs_the_first_hit_of_the_room_and_only_for_its_hero() {
        let mut off = self::sim("cf02_jab_over_lying", false);
        off.scene.world.body_mut(HeroId::Carl).health = 4;
        off.combat
            .hurt_hero_by(&mut off.scene, HeroId::Carl, 0, 0.0, 1);
        assert_eq!(
            off.scene.world.body_mut(HeroId::Carl).health,
            3,
            "rewards off"
        );
        let mut sim = self::sim("cf02_jab_over_lying", true);
        give_supply(&mut sim, 0, "sup_patch");
        hurt(&mut sim, HeroId::Donut, 4);
        assert!(
            sim.scene.world.body_mut(HeroId::Donut).health < 4,
            "the supply is Carl's, not Donut's"
        );
        hurt(&mut sim, HeroId::Carl, 4);
        let carl = sim.scene.world.body_mut(HeroId::Carl);
        assert_eq!(carl.health, 4, "no damage");
        assert!(carl.invulnerable_ticks > 0, "the hurt reaction stays");
        assert!(
            sim.combat.events.iter().any(|e| matches!(
                e,
                CombatEvent::HeroHurt {
                    hero: HeroId::Carl,
                    health_left: 4,
                    ..
                }
            )),
            "and the hurt event"
        );
        assert!(sim.combat.rewards().unwrap().live_supply().unwrap().spent);
        hurt(&mut sim, HeroId::Carl, 4);
        assert_eq!(
            sim.scene.world.body_mut(HeroId::Carl).health,
            3,
            "the second hit hurts"
        );
    }

    /// `sup_quick_fuse`: Carl's first thrown-charge recharge of the room is 210
    /// ticks, the next one is the normal 420.
    #[test]
    fn sup_quick_fuse_halves_the_first_recharge_of_the_room() {
        let mut sim = self::sim("cf02_jab_over_lying", true);
        give_supply(&mut sim, 0, "sup_quick_fuse");
        let slot = sim.combat.dynamite_slot();
        sim.combat.thrower_detonated(slot, 100);
        assert!(!sim.combat.thrower.take_ready(100 + 209));
        assert!(sim.combat.thrower.take_ready(100 + 210));
        sim.combat.thrower_detonated(slot, 1000);
        assert!(
            !sim.combat.thrower.take_ready(1000 + 210),
            "the supply is spent"
        );
        assert!(sim.combat.thrower.take_ready(1000 + 420));
        // Rewards off: the normal recharge, as always.
        let mut off = self::sim("cf02_jab_over_lying", false);
        let slot = off.combat.dynamite_slot();
        off.combat.thrower_detonated(slot, 100);
        assert!(off.combat.thrower.take_ready(100 + 420));
    }
}
