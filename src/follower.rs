//! Q9: the uncontrolled hero's follow-and-jump bot (adopted, game-feel
//! pending). Bevy-free, deterministic and RNG-free: a pure function of the two
//! heroes, the terrain and the goblins' tells.
//!
//! The bot steers to a spot [`PartyTuning::follow_distance_px`] behind the
//! leader on the side it already stands on, using its own run and jump (it
//! never replays the leader's path, so a hero that cannot make a jump simply
//! waits at it). It jumps when the leader stands on a ledge it can reach, and
//! it dodges a goblin tell that starts within
//! [`PartyTuning::dodge_radius_px`] with a jump (D1 mitigation M3). It never
//! attacks: only movement and jump are ever set.
//!
//! The off-screen regroup rule lives with the camera in
//! [`crate::corridor::SceneSim`].

use crate::boss::{BossThreat, Refuge};
use crate::input::{InputFrame, RawInput};
use crate::party::{HeroId, MotionProfile, PartyTuning};
use crate::prototype::{Block, GRAVITY, HERO_HALF_HEIGHT, HERO_HALF_WIDTH, Hero, JUMP_SPEED, Rect};

/// Distance band of the "behind the leader" spot: closer than this the bot
/// stands still (no jitter), farther than `follow_distance_px + FOLLOW_SLACK_PX`
/// it closes in.
const FOLLOW_MIN_PX: f32 = 32.0;
const FOLLOW_SLACK_PX: f32 = 8.0;
/// The tallest obstacle (above the bot's feet) its jump clears: the apex of
/// `JUMP_SPEED` under `GRAVITY` (about 92 px) less a safety margin.
const JUMP_REACH_PX: f32 = JUMP_SPEED * JUMP_SPEED / (2.0 * GRAVITY) - 4.0;

/// DM-Q08: the tallest obstacle the bot's jump clears, per hero. Carl keeps
/// [`JUMP_REACH_PX`] exactly (88.19 px). Donut's is her discrete apex less the
/// margin of `hero_agility_v0.json` (110.92 px) under the agile motion, and
/// [`JUMP_REACH_PX`] under the legacy one.
pub fn jump_reach_px(hero: HeroId, tuning: &PartyTuning) -> f32 {
    match (hero, tuning.donut_motion) {
        (HeroId::Donut, MotionProfile::Agile) => crate::agility::tuning().ai_jump_reach_px(),
        _ => JUMP_REACH_PX,
    }
}
/// DP-Q16: [`jump_reach_px`] for the launch Donut has **now**: with
/// `jump_reach_boost` held her reach is the discrete apex of the boosted launch
/// less the DM-Q08 margin (133.95 px at the adopted 547). `None`, and every
/// other hero, is [`jump_reach_px`] exactly.
pub fn jump_reach_px_now(hero: HeroId, tuning: &PartyTuning, donut_launch: Option<f32>) -> f32 {
    match (hero, donut_launch) {
        (HeroId::Donut, Some(launch)) => {
            crate::agility::discrete_apex_px(launch)
                - crate::agility::tuning().dm_q08_ai_jump_margin_px
        }
        _ => jump_reach_px(hero, tuning),
    }
}

/// A tell is dodged only while the swing is still far enough away for the
/// jump to be above the 30 px swing box on its active ticks (26..30): a jump
/// started on attack tick 0..=20 is above it on every one of them.
const DODGE_LATEST_TELL_TICK: u16 = 20;
/// The follow goal's leader height difference that makes the bot hop onto a
/// ledge the leader stands on.
const LEDGE_STEP_PX: f32 = 8.0;
/// Horizontal reach of the "leader is on a ledge above me" hop.
const LEDGE_NEAR_PX: f32 = 64.0;
/// The bot steps out of a pound tell aimed at it within this many px.
const POUND_STEP_OUT_PX: f32 = 84.0;

/// A goblin attack in progress, as the bot sees it (a tell or swing).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Threat {
    pub x: f32,
    /// Ticks since the tell started.
    pub attack_tick: u16,
}

/// The follower's input for one tick. `frame` is the bot hero's own input
/// frame: a held jump never repeats, so the bot releases it first.
pub fn follower_input(
    (me_id, me): (HeroId, &Hero),
    frame: &InputFrame,
    leader: &Hero,
    solids: &[Block],
    threats: &[Threat],
    tuning: &PartyTuning,
    donut_launch: Option<f32>,
) -> RawInput {
    let reach = jump_reach_px_now(me_id, tuning, donut_launch);
    let mut raw = RawInput::default();
    let foot_y = me.y - HERO_HALF_HEIGHT;

    // Steer: stay on this side of the leader, FOLLOW_MIN..=follow+slack away.
    let gap = leader.x - me.x;
    let distance = gap.abs();
    let upper = f32::from(tuning.follow_distance_px) + FOLLOW_SLACK_PX;
    if distance > upper {
        raw.move_x = gap.signum();
    }
    debug_assert!(FOLLOW_MIN_PX <= f32::from(tuning.follow_distance_px));

    // Obstacle in the way: jump it if the jump reaches, otherwise wait.
    if raw.move_x != 0.0
        && let Some(top) = obstacle_top(me, raw.move_x, solids)
    {
        if top - foot_y <= reach {
            raw.jump = me.grounded;
        } else {
            raw.move_x = 0.0;
        }
    }

    // The leader stands on a ledge above: hop up when close enough.
    let leader_foot = leader.y - HERO_HALF_HEIGHT;
    if me.grounded
        && leader.grounded
        && leader_foot > foot_y + LEDGE_STEP_PX
        && leader_foot - foot_y <= reach
        && distance <= LEDGE_NEAR_PX
    {
        raw.jump = true;
    }

    // M3: a tell starting close by: jump so the swing passes underneath.
    let dodge = f32::from(tuning.dodge_radius_px);
    if me.grounded
        && threats
            .iter()
            .any(|t| t.attack_tick <= DODGE_LATEST_TELL_TICK && (t.x - me.x).abs() <= dodge)
    {
        raw.jump = true;
    }

    if frame.held.jump {
        raw.jump = false;
    }
    raw
}

/// The top (y-up) of the highest intact solid directly ahead of the hero's
/// leading edge, probed like the scripted walk bot: a 6 px wide, 8 px tall
/// window one pixel above the feet.
/// [`follower_input`] plus the boss dodges (HUD-DEBT-03, D1 safeguard M3): the
/// bot steps out of a pound tell aimed at it within 72 px, and jumps when a
/// running charge's ram box will reach it within `lead_ticks`. It never
/// attacks and never triggers a rack. `me_id` is the hero the bot drives; the
/// last argument is the tuning and Donut's launch of this tick (DP-Q17).
pub fn follower_input_boss(
    (me_id, me): (HeroId, &Hero),
    frame: &InputFrame,
    leader: &Hero,
    solids: &[Block],
    threats: &[Threat],
    boss: Option<&BossThreat>,
    (tuning, donut_launch): (&PartyTuning, Option<f32>),
) -> RawInput {
    let mut raw = follower_input(
        (me_id, me),
        frame,
        leader,
        solids,
        threats,
        tuning,
        donut_launch,
    );
    let Some(boss) = boss else {
        return raw;
    };
    match *boss {
        BossThreat::Pound { x, facing, target } => {
            let gap = me.x - x;
            let ahead = gap * f32::from(facing);
            if target.is_none_or(|t| t == me_id) && ahead > 0.0 && gap.abs() <= POUND_STEP_OUT_PX {
                raw.move_x = if gap >= 0.0 { 1.0 } else { -1.0 };
                raw.jump = false;
            }
        }
        BossThreat::Charge {
            tell_left,
            x,
            dir,
            running: _,
            front,
            depth,
            speed,
            lead_ticks,
            started: _,
            refuge,
        } => {
            // BOSB-AD10: with alcoves to flee to, a bot in the roll lane runs for the nearest
            // one on its side of the ball and holds it for the whole tell and run (it never
            // jumps the roll); once the roll ends the threat is gone and the follow resumes.
            if let Some(refuge) = refuge {
                raw.move_x = flee_step(me.x, x, refuge);
                raw.jump = false;
                return raw;
            }
            // The tell counts too (M3: the ram reaches the bot within
            // `lead_ticks`, takeoff included): the arrival is the rest of the
            // tell plus the run to the bot, so the jump comes 14..22 ticks
            // before the ram, never after it has started.
            if me.grounded && !frame.held.jump {
                let lead = x + f32::from(dir) * front;
                let gap = (me.x - lead) * f32::from(dir) - HERO_HALF_WIDTH;
                let in_path = gap > -(depth + 2.0 * HERO_HALF_WIDTH);
                let arrival = f32::from(tell_left) + gap.max(0.0) / speed;
                if in_path && arrival <= f32::from(lead_ticks) {
                    raw.jump = true;
                }
            }
        }
        // FIX-354: the wide arena's Ball is about: keep out of its pound range, in the alcove on
        // the bot's own side of it (it never runs through the body).
        BossThreat::Crowd { x, reach, refuge } => {
            if (me.x - x).abs() <= reach {
                raw.move_x = flee_step(me.x, x, refuge);
                raw.jump = false;
            }
        }
    }
    raw
}

/// BOSB-AD10: the bot's move (-1, 0 or +1) toward the alcove on its side of the ball
/// (`ball_x`), or 0 (hold) once it is inside one.
fn flee_step(me_x: f32, ball_x: f32, refuge: Refuge) -> f32 {
    let left_goal = refuge.left_in - refuge.goal_inset_px;
    let right_goal = refuge.right_in + refuge.goal_inset_px;
    if me_x <= refuge.left_in || me_x >= refuge.right_in {
        return 0.0;
    }
    // The alcove on the bot's own side of the ball: it never runs through the body.
    let goal = if me_x < ball_x { left_goal } else { right_goal };
    if goal < me_x { -1.0 } else { 1.0 }
}

fn obstacle_top(me: &Hero, dir: f32, solids: &[Block]) -> Option<f32> {
    let foot_y = me.y - HERO_HALF_HEIGHT;
    let left = if dir > 0.0 {
        me.x + HERO_HALF_WIDTH
    } else {
        me.x - HERO_HALF_WIDTH - 6.0
    };
    let probe = Rect {
        left,
        bottom: foot_y + 1.0,
        width: 6.0,
        height: 8.0,
    };
    solids
        .iter()
        .filter(|b| b.intact && probe.overlaps(b.rect))
        .map(|b| b.rect.top())
        .max_by(f32::total_cmp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::party::PROVISIONAL_TUNING;
    use crate::prototype::Material;

    fn wall(left: f32, height: f32) -> Block {
        Block {
            rect: Rect {
                left,
                bottom: 0.0,
                width: 16.0,
                height,
            },
            material: Material::Stone,
            intact: true,
        }
    }

    fn floor() -> Block {
        Block {
            rect: Rect {
                left: -1000.0,
                bottom: -40.0,
                width: 4000.0,
                height: 40.0,
            },
            material: Material::Stone,
            intact: true,
        }
    }

    fn hero(x: f32) -> Hero {
        Hero::at(x, HERO_HALF_HEIGHT)
    }

    fn input(me: &Hero, leader: &Hero, solids: &[Block], threats: &[Threat]) -> RawInput {
        follower_input(
            (HeroId::Carl, me),
            &InputFrame::default(),
            leader,
            solids,
            threats,
            &PROVISIONAL_TUNING,
            None,
        )
    }

    #[test]
    fn it_closes_in_beyond_the_band_and_stands_still_inside_it() {
        let solids = [floor()];
        let leader = hero(300.0);
        assert_eq!(input(&hero(100.0), &leader, &solids, &[]).move_x, 1.0);
        assert_eq!(input(&hero(500.0), &leader, &solids, &[]).move_x, -1.0);
        for x in [252.0, 260.0, 300.0, 340.0, 348.0] {
            assert_eq!(input(&hero(x), &leader, &solids, &[]).move_x, 0.0, "{x}");
        }
    }

    #[test]
    fn it_never_attacks_and_never_sets_special_inputs() {
        let solids = [floor()];
        let raw = input(&hero(0.0), &hero(400.0), &solids, &[]);
        assert!(!raw.attack && !raw.physical && !raw.ability && !raw.swap && !raw.pause);
    }

    #[test]
    fn it_jumps_a_step_its_jump_reaches_and_waits_at_a_wall_it_cannot_clear() {
        let me = hero(100.0);
        let leader = hero(400.0);
        let low = [floor(), wall(me.x + 12.0, 16.0)];
        let raw = input(&me, &leader, &low, &[]);
        assert!(raw.jump && raw.move_x == 1.0, "a 16 px step is jumped");
        let high = [floor(), wall(me.x + 12.0, 120.0)];
        let raw = input(&me, &leader, &high, &[]);
        assert!(!raw.jump && raw.move_x == 0.0, "a 120 px wall is waited at");
    }

    /// DM-Q08: under the agile motion the bot Donut attempts 96 and 104 px
    /// walls and waits at 112 (her reach is 110.92); Carl's bot keeps 88.19 and
    /// waits at both 96 and 104, whatever the party's Donut motion.
    #[test]
    fn the_reach_is_per_hero_and_carl_keeps_his_constant() {
        let agile = PartyTuning {
            donut_motion: MotionProfile::Agile,
            ..PROVISIONAL_TUNING
        };
        let step = |id: HeroId, height: f32, tuning: &PartyTuning| {
            let me = hero(100.0);
            let solids = [floor(), wall(me.x + 12.0, height)];
            follower_input(
                (id, &me),
                &InputFrame::default(),
                &hero(400.0),
                &solids,
                &[],
                tuning,
                None,
            )
        };
        for (height, donut_jumps) in [(96.0, true), (104.0, true), (112.0, false)] {
            assert_eq!(
                step(HeroId::Donut, height, &agile).jump,
                donut_jumps,
                "{height}"
            );
            assert!(!step(HeroId::Carl, height, &agile).jump, "{height}");
        }
        assert!(
            step(HeroId::Carl, 84.0, &agile).jump,
            "88.19 holds for Carl"
        );
        assert!(!step(HeroId::Carl, 90.0, &agile).jump);
        // The test-only legacy motion gives Donut Carl's reach.
        let legacy = PartyTuning {
            donut_motion: MotionProfile::Legacy,
            ..PROVISIONAL_TUNING
        };
        assert!(!step(HeroId::Donut, 96.0, &legacy).jump);
        assert!(step(HeroId::Donut, 84.0, &legacy).jump);
    }

    #[test]
    fn it_hops_onto_a_reachable_ledge_the_leader_stands_on() {
        let mut leader = hero(120.0);
        leader.y += 32.0;
        let raw = input(&hero(100.0), &leader, &[floor()], &[]);
        assert!(raw.jump);
        leader.y += 100.0;
        let raw = input(&hero(100.0), &leader, &[floor()], &[]);
        assert!(!raw.jump, "a ledge beyond its jump is not attempted");
    }

    #[test]
    fn it_dodges_an_early_tell_nearby_and_ignores_far_or_late_ones() {
        let solids = [floor()];
        let me = hero(300.0);
        let leader = hero(310.0);
        let near = Threat {
            x: 320.0,
            attack_tick: 2,
        };
        assert!(input(&me, &leader, &solids, &[near]).jump);
        let far = Threat {
            x: 400.0,
            attack_tick: 2,
        };
        assert!(!input(&me, &leader, &solids, &[far]).jump);
        let late = Threat {
            x: 320.0,
            attack_tick: 22,
        };
        assert!(!input(&me, &leader, &solids, &[late]).jump);
    }

    #[test]
    fn a_held_jump_is_released_first_and_an_airborne_bot_does_not_jump() {
        let solids = [floor()];
        let near = Threat {
            x: 300.0,
            attack_tick: 1,
        };
        let mut frame = InputFrame::default();
        frame.advance(RawInput {
            jump: true,
            ..RawInput::NONE
        });
        let me = hero(300.0);
        let leader = hero(300.0);
        let raw = follower_input(
            (HeroId::Carl, &me),
            &frame,
            &leader,
            &solids,
            &[near],
            &PROVISIONAL_TUNING,
            None,
        );
        assert!(!raw.jump);
        let mut air = hero(300.0);
        air.grounded = false;
        assert!(!input(&air, &leader, &solids, &[near]).jump);
    }

    /// M3: the bot jumps for a charge during the tell, so the takeoff comes
    /// 14..22 ticks before the ram (not at the first running tick).
    #[test]
    fn it_jumps_a_charge_when_the_ram_is_within_the_lead_even_during_the_tell() {
        use crate::boss::BossThreat;
        let solids = [floor()];
        let me = hero(200.0);
        let leader = hero(400.0);
        let charge = |tell_left: u16, running: bool| BossThreat::Charge {
            tell_left,
            x: 100.0,
            dir: 1,
            running,
            front: 82.0,
            depth: 46.0,
            speed: 5.0,
            lead_ticks: 18,
            started: 0,
            refuge: None,
        };
        let jump = |threat: BossThreat| {
            follower_input_boss(
                (HeroId::Donut, &me),
                &InputFrame::default(),
                &leader,
                &solids,
                &[],
                Some(&threat),
                (&PROVISIONAL_TUNING, None),
            )
            .jump
        };
        assert!(!jump(charge(40, false)), "40 ticks of tell left: too early");
        assert!(
            jump(charge(12, false)),
            "12 ticks left plus the run: inside the lead"
        );
        assert!(jump(charge(0, true)), "running and close: still jumps");
    }

    /// BOSB-AD10: with alcoves to flee to, a bot in the roll lane runs for the nearest one on
    /// its side of the ball and never jumps the roll; inside one it holds; without alcoves
    /// (the Juicer) it jumps as before.
    #[test]
    fn a_bot_in_the_roll_lane_flees_to_the_alcove_on_its_side_of_the_ball() {
        use crate::boss::{BossThreat, Refuge};
        let solids = [floor()];
        let leader = hero(400.0);
        let refuge = Refuge {
            left_in: 110.0,
            right_in: 530.0,
            goal_inset_px: 10.0,
        };
        let threat = |refuge: Option<Refuge>| BossThreat::Charge {
            tell_left: 12,
            x: 448.0,
            dir: -1,
            running: false,
            front: 64.0,
            depth: 64.0,
            speed: 4.33,
            lead_ticks: 18,
            started: 0,
            refuge,
        };
        let act = |x: f32, refuge: Option<Refuge>| {
            let me = hero(x);
            follower_input_boss(
                (HeroId::Donut, &me),
                &InputFrame::default(),
                &leader,
                &solids,
                &[],
                Some(&threat(refuge)),
                (&PROVISIONAL_TUNING, None),
            )
        };
        let left = act(300.0, Some(refuge));
        assert_eq!(
            (left.move_x, left.jump),
            (-1.0, false),
            "toward the left alcove, no jump"
        );
        let right = act(480.0, Some(refuge));
        assert_eq!(
            (right.move_x, right.jump),
            (1.0, false),
            "the ball's far side: the right alcove"
        );
        let inside = act(90.0, Some(refuge));
        assert_eq!(
            (inside.move_x, inside.jump),
            (0.0, false),
            "inside an alcove it holds"
        );
        assert!(
            act(380.0, None).jump,
            "no alcoves (the Juicer): the jump dodge, as before"
        );
    }

    /// FIX-354: in the wide arena a Ball that is up and about crowds a bot within its reach: the bot
    /// retreats to the alcove on its own side of the Ball, and follows its leader again out of reach.
    #[test]
    fn a_bot_near_the_wide_arenas_ball_retreats_to_its_own_sides_alcove() {
        use crate::boss::{BossThreat, Refuge};
        let solids = [floor()];
        let leader = hero(900.0);
        let crowd = BossThreat::Crowd {
            x: 600.0,
            reach: 140.0,
            refuge: Refuge {
                left_in: 110.0,
                right_in: 850.0,
                goal_inset_px: 10.0,
            },
        };
        let act = |x: f32| {
            let me = hero(x);
            follower_input_boss(
                (HeroId::Carl, &me),
                &InputFrame::default(),
                &leader,
                &solids,
                &[],
                Some(&crowd),
                (&PROVISIONAL_TUNING, None),
            )
        };
        assert_eq!(
            act(500.0).move_x,
            -1.0,
            "left of the Ball: to the left alcove"
        );
        assert_eq!(act(700.0).move_x, 1.0, "right of it: to the right alcove");
        assert_eq!(
            act(400.0).move_x,
            1.0,
            "out of reach: it follows its leader"
        );
        assert!(!act(500.0).jump);
    }
}
