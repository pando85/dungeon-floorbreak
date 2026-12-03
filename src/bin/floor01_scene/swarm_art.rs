//! ENEMY-1: the Bevy half of the warren's presentation (the pure half is
//! `dungeon_floorbreak::swarm_art`). With the RAT-01, SCAT-01, BROOD-01 and egg clutch atlases exported
//! (`bash scripts/export_assets.sh`: `rat_h18`, `scat-01`, `brood-01`, `floor01_egg_clutch`), one pooled
//! sprite per rat, swarmer (roster entries and clutch spawns), guard and clutch draws that enemy's frame at
//! its simulated pivot. The sprites are **native** (never scaled or rotated). A missing atlas prints one
//! `F01_WARREN_ART not drawn` line and that kind stays an invisible body (the simulation is unchanged).
//! The atlases are the committed `prototype_fixture_unapproved` candidates: **art review pending**.
//!
//! **Presentation only**: it reads the combat state through a shared reference and writes only the frame,
//! position, mirror and tint of its own sprites, so nothing here reaches the simulation, the replay or the
//! state hash.

use super::*;
use dungeon_floorbreak::combat::CombatEvent;
use dungeon_floorbreak::combat_scene::rat::RatEnemy;
use dungeon_floorbreak::combat_scene::swarmer::{ClutchEnemy, GuardEnemy};
use dungeon_floorbreak::env_kit::ATLAS_ASSET_PREFIX;
use dungeon_floorbreak::scene_enemy::SlotEnemy;
use dungeon_floorbreak::swarm_art::{self as art, Atlas, Look, MOVE_HOLD_TICKS, RatFall};
use dungeon_floorbreak::swarmer::{SwarmKind, SwarmTuning};

/// One pooled sprite for the `slot`-th enemy of `kind` (slot order).
#[derive(Component, Clone, Copy)]
pub(super) struct SwarmSprite {
    kind: SwarmKind,
    slot: usize,
}

/// The presenter is live: the draw heights and which kinds have an atlas.
#[derive(Resource)]
pub(super) struct SwarmArt {
    z_live: f32,
    z_lying: f32,
    loaded: [bool; 4],
}

/// What the presenter remembers of one enemy between frames (render-local), by target id.
#[derive(Default, Clone, Copy)]
pub(super) struct SwarmMemo {
    x: Option<f32>,
    last_move: Option<u64>,
    down_since: Option<u64>,
    fall_crush: bool,
}

fn atlas_present(path: &str) -> bool {
    std::env::current_dir().is_ok_and(|root| root.join(path).is_file())
}

const fn kind_index(kind: SwarmKind) -> usize {
    match kind {
        SwarmKind::Rat => 0,
        SwarmKind::Swarmer => 1,
        SwarmKind::Guard => 2,
        SwarmKind::Clutch => 3,
    }
}

const fn atlas_of(kind: SwarmKind) -> Atlas {
    match kind {
        SwarmKind::Rat => art::RAT,
        SwarmKind::Swarmer => art::SWARMER,
        SwarmKind::Guard => art::GUARD,
        SwarmKind::Clutch => art::CLUTCH,
    }
}

/// Spawn the pooled sprites of the warren. Returns whether any atlas is live.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn(
    commands: &mut Commands,
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
    handles: &mut Vec<(String, Handle<Image>)>,
    encounter: &dungeon_floorbreak::encounter::Encounter,
    kit: &EnvKit,
    layers: RenderLayers,
) -> bool {
    let t = SwarmTuning::active();
    let count = |kind: SwarmKind| {
        encounter
            .roster
            .iter()
            .filter(|r| r.kind.swarm() == Some(kind))
            .count()
    };
    // The swarmer pool: the roster's and every spawn a clutch may push.
    let pool = |kind: SwarmKind| match kind {
        SwarmKind::Swarmer => {
            count(SwarmKind::Swarmer)
                + count(SwarmKind::Clutch) * usize::from(t.swarm_clutch.spawn_total_cap)
        }
        other => count(other),
    };
    let mut loaded = [false; 4];
    let mut live = 0;
    for kind in SwarmKind::ALL {
        let atlas = atlas_of(kind);
        if !atlas_present(atlas.path) {
            println!(
                "F01_WARREN_ART not drawn: {} is missing (run scripts/export_assets.sh)",
                atlas.path
            );
            continue;
        }
        let asset = atlas
            .path
            .strip_prefix(ATLAS_ASSET_PREFIX)
            .unwrap_or(atlas.path)
            .to_owned();
        let texture: Handle<Image> = asset_server.load(asset.clone());
        handles.push((asset, texture.clone()));
        let layout = layouts.add(TextureAtlasLayout::from_grid(
            UVec2::new(atlas.frame.0, atlas.frame.1),
            atlas.frames,
            1,
            None,
            None,
        ));
        loaded[kind_index(kind)] = true;
        live += 1;
        let z = kit.actor_z + GOBLIN_Z_OFFSET - 32.0 * GOBLIN_Z_STEP;
        for slot in 0..pool(kind) {
            commands.spawn((
                SwarmSprite { kind, slot },
                Sprite::from_atlas_image(
                    texture.clone(),
                    TextureAtlas {
                        layout: layout.clone(),
                        index: 0,
                    },
                ),
                Transform::from_xyz(0.0, 0.0, z + slot as f32 * 0.0001),
                Visibility::Hidden,
                layers.clone(),
            ));
        }
    }
    commands.insert_resource(SwarmArt {
        z_live: kit.actor_z + GOBLIN_Z_OFFSET - 32.0 * GOBLIN_Z_STEP,
        z_lying: kit.actor_z + GOBLIN_LYING_Z_OFFSET,
        loaded,
    });
    println!(
        "F01_WARREN_ART drawn: kinds={live}/4 (RAT-01, SCAT-01, BROOD-01 and the egg clutch frames), native scale (prototype art, owner review pending)"
    );
    live > 0
}

/// The defeat event's force of enemy `id` (a stomp or a dive is heavy: the rat's crush strip).
fn defeat_is_heavy(events: &[CombatEvent], id: u32) -> bool {
    events.iter().rev().any(|e| {
        matches!(
            e,
            CombatEvent::EnemyDefeated { target, force, .. }
                if *target == id && *force != dungeon_floorbreak::combat::ForceTier::Routine
        )
    })
}

/// The warren's frames for this tick. Presentation only.
#[allow(clippy::type_complexity)]
pub(super) fn sync_swarm_art(
    sim: Res<Sim>,
    combat: Res<Combat>,
    death: Res<Death>,
    art_res: Option<Res<SwarmArt>>,
    mut memo: Local<std::collections::HashMap<u32, SwarmMemo>>,
    mut sprites: Query<(&SwarmSprite, &mut Transform, &mut Sprite, &mut Visibility)>,
) {
    let (Some(live), Some(state)) = (art_res, combat.0.as_ref()) else {
        return;
    };
    let t = SwarmTuning::active();
    let tick = sim.0.world.tick;
    // The enemies of each kind in slot order: (target id, x, foot y, facing).
    let rats: Vec<&RatEnemy> = state
        .slot_enemies()
        .iter()
        .filter_map(|e| e.as_any()?.downcast_ref::<RatEnemy>())
        .collect();
    let swarmers: Vec<(u32, &dungeon_floorbreak::swarmer::Swarmer)> = state.swarmers().collect();
    let guard = state
        .slot_enemies()
        .iter()
        .find_map(|e| e.as_any()?.downcast_ref::<GuardEnemy>());
    let clutch = state
        .slot_enemies()
        .iter()
        .find_map(|e| e.as_any()?.downcast_ref::<ClutchEnemy>());
    for (id, mut transform, mut sprite, mut visibility) in &mut sprites {
        if !live.loaded[kind_index(id.kind)] {
            *visibility = Visibility::Hidden;
            continue;
        }
        // The enemy this sprite draws, with its facts.
        struct Draw {
            target: u32,
            x: f32,
            foot: f32,
            facing: i8,
            alive: bool,
            frame: u8,
            flash: bool,
        }
        let atlas = atlas_of(id.kind);
        let make = |target: u32,
                    x: f32,
                    foot: f32,
                    facing: i8,
                    alive: bool,
                    memo: &mut std::collections::HashMap<u32, SwarmMemo>|
         -> (SwarmMemo, Look) {
            let m = memo.entry(target).or_default();
            if let Some(px) = m.x
                && (px - x).abs() > 0.01
            {
                m.last_move = Some(tick);
            }
            m.x = Some(x);
            if alive {
                m.down_since = None;
            } else {
                m.down_since.get_or_insert(tick);
            }
            let look = Look {
                moving: m
                    .last_move
                    .is_some_and(|l| tick.saturating_sub(l) < MOVE_HOLD_TICKS),
                down_age: m.down_since.map(|s| tick.saturating_sub(s)),
            };
            let _ = facing;
            let _ = foot;
            (*m, look)
        };
        let draw = match id.kind {
            SwarmKind::Rat => rats.get(id.slot).map(|e| {
                let r = e.rat();
                let tid = e.target_id();
                let (mut m, look) = make(tid, r.x, r.foot_y, r.facing, r.alive(), &mut memo);
                if !r.alive() && !m.fall_crush && look.down_age == Some(0) {
                    m.fall_crush = defeat_is_heavy(&state.events, tid);
                    memo.entry(tid).or_default().fall_crush = m.fall_crush;
                }
                let fall = if m.fall_crush {
                    RatFall::Crush
                } else {
                    RatFall::Blunt
                };
                Draw {
                    target: tid,
                    x: r.x,
                    foot: r.foot_y,
                    facing: r.facing,
                    alive: r.alive(),
                    frame: art::rat_frame(t, r, tick, look, fall),
                    flash: false,
                }
            }),
            SwarmKind::Swarmer => swarmers.get(id.slot).map(|(tid, s)| {
                let (_, look) = make(*tid, s.x, s.foot_y, s.facing, s.alive(), &mut memo);
                Draw {
                    target: *tid,
                    x: s.x,
                    foot: s.foot_y,
                    facing: s.facing,
                    alive: s.alive(),
                    frame: art::swarmer_frame(t, s, tick, look),
                    flash: false,
                }
            }),
            SwarmKind::Guard => guard.map(|e| {
                let g = e.guard();
                let tid = e.target_id();
                let (_, look) = make(tid, g.x, g.foot_y, g.facing, g.alive(), &mut memo);
                Draw {
                    target: tid,
                    x: g.x,
                    foot: g.foot_y,
                    facing: g.facing,
                    alive: g.alive(),
                    frame: art::guard_frame(t, g, tick, look),
                    flash: g.flash_left() > 0,
                }
            }),
            SwarmKind::Clutch => clutch.map(|e| {
                let c = e.clutch();
                let tid = e.target_id();
                let (_, look) = make(tid, c.x, c.foot_y, 1, c.alive(), &mut memo);
                Draw {
                    target: tid,
                    x: c.x,
                    foot: c.foot_y,
                    facing: 1,
                    alive: c.alive(),
                    frame: art::clutch_frame(t, c, tick, look.down_age),
                    flash: false,
                }
            }),
        };
        let Some(d) = draw else {
            *visibility = Visibility::Hidden;
            continue;
        };
        // GENERIC-BLAST-SLICER: a point blank blast replaced the body with its own parts (gore presets 2 to 4).
        if death
            .0
            .as_ref()
            .is_some_and(|presenter| presenter.hides(d.target))
        {
            *visibility = Visibility::Hidden;
            continue;
        }
        let ((x, floor), flip) = art::placement(d.x, d.foot, d.facing);
        let spec = ActorSpec {
            name: "warren",
            width: atlas.frame.0 as i32,
            height: atlas.frame.1 as i32,
            pivot_x: atlas.pivot.0 as i32,
            pivot_y: atlas.pivot.1 as i32,
            shadow_width: 0,
            shadow_pivot_x: 0,
        };
        let (cx, cy) = actor_center(spec, x, floor, flip);
        let z = if d.alive { live.z_live } else { live.z_lying };
        transform.translation = Vec3::new(cx, cy, z + id.slot as f32 * 0.0001);
        sprite.flip_x = flip;
        sprite.color = if d.flash { FLASH_TINT } else { Color::WHITE };
        if let Some(atlas_ref) = sprite.texture_atlas.as_mut() {
            atlas_ref.index = usize::from(d.frame);
        }
        *visibility = Visibility::Inherited;
    }
}
