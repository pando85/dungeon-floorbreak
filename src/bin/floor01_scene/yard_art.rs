//! ENEMY-2: the Bevy half of the yard's presentation (the pure half is `dungeon_floorbreak::yard_art`). With
//! the BARD-01, CHOP-01, VFX-01 and Chopper VFX atlases exported (`bash scripts/export_assets.sh`: `bard_01`,
//! `chop_01`, `vfx-01`, `chop_crash_vfx`, `chop_vfx_small`), one pooled sprite per Bard and Chopper draws that
//! enemy's frame at its simulated pivot, one per live lob draws the VFX-01 `bomb_flight` loop, and the Chopper's
//! exhaust puffs, wheel dust, crash burst and wreck smoke are pooled sprites placed from its state. The sprites
//! are **native** (never scaled or rotated). A missing atlas prints one `F01_YARD_ART not drawn` line and that
//! kind stays an invisible body (the simulation is unchanged). The atlases are the committed
//! `prototype_fixture_unapproved` candidates: **art review pending**.
//!
//! **Presentation only**: it reads the combat state through a shared reference and writes only the frame,
//! position, mirror and tint of its own sprites, so nothing here reaches the simulation, the replay or the
//! state hash.

use super::*;
use dungeon_floorbreak::bomb_lobber::{YardAct, YardKind, YardTuning};
use dungeon_floorbreak::combat::CombatEvent;
use dungeon_floorbreak::combat_scene::bomb_lobber::BombLobberEnemy;
use dungeon_floorbreak::combat_scene::sidecar_ram::SidecarRamEnemy;
use dungeon_floorbreak::env_kit::ATLAS_ASSET_PREFIX;
use dungeon_floorbreak::scene_enemy::SlotEnemy;
use dungeon_floorbreak::sidecar_ram::RamState;
use dungeon_floorbreak::yard_art::{self as art, Atlas, Look, MOVE_HOLD_TICKS};

/// What a pooled sprite draws.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Bard,
    Chopper,
    Bomb,
    Crash,
    Exhaust,
    Wheel,
    Wreck,
}

/// One pooled sprite: its part and its slot (the `slot`-th enemy, bomb or puff of that part).
#[derive(Component, Clone, Copy)]
pub(super) struct YardSprite {
    part: Part,
    slot: usize,
}

/// The presenter is live: the draw heights and which parts have an atlas.
#[derive(Resource)]
pub(super) struct YardArt {
    z_live: f32,
    z_lying: f32,
    z_fx: f32,
    loaded: [bool; 7],
}

/// What the presenter remembers of one enemy between frames (render-local), by target id.
#[derive(Default, Clone, Copy)]
pub(super) struct YardMemo {
    x: Option<f32>,
    last_move: Option<u64>,
    down_since: Option<u64>,
    /// The tick the current charge was first seen (the exhaust puffs and the wheel dust count from it).
    charge_since: Option<u64>,
}

fn atlas_present(path: &str) -> bool {
    std::env::current_dir().is_ok_and(|root| root.join(path).is_file())
}

const fn part_index(part: Part) -> usize {
    match part {
        Part::Bard => 0,
        Part::Chopper => 1,
        Part::Bomb => 2,
        Part::Crash => 3,
        Part::Exhaust => 4,
        Part::Wheel => 5,
        Part::Wreck => 6,
    }
}

const fn atlas_of(part: Part) -> Atlas {
    match part {
        Part::Bard => art::BARD,
        Part::Chopper => art::CHOPPER,
        Part::Bomb => art::BOMB,
        Part::Crash => art::CRASH_VFX,
        Part::Exhaust | Part::Wheel | Part::Wreck => art::SMALL_VFX,
    }
}

/// The pool size of each part for a room with `bards` Bards and `choppers` Choppers.
fn pool(part: Part, bards: usize, choppers: usize) -> usize {
    match part {
        Part::Bard => bards,
        Part::Chopper => choppers,
        Part::Bomb => bards,
        Part::Crash | Part::Wreck => choppers,
        Part::Exhaust | Part::Wheel => 3 * choppers,
    }
}

/// Spawn the pooled sprites of the yard. Returns whether any atlas is live.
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
    let count = |kind: YardKind| {
        encounter
            .roster
            .iter()
            .filter(|r| r.kind.yard() == Some(kind))
            .count()
    };
    let (bards, choppers) = (count(YardKind::Bard), count(YardKind::Chopper));
    let parts = [
        Part::Bard,
        Part::Chopper,
        Part::Bomb,
        Part::Crash,
        Part::Exhaust,
        Part::Wheel,
        Part::Wreck,
    ];
    let mut loaded = [false; 7];
    let mut live = 0;
    // The small atlas is one image for three parts: load it once.
    let mut small: Option<(Handle<Image>, Handle<TextureAtlasLayout>)> = None;
    for part in parts {
        let atlas = atlas_of(part);
        if !atlas_present(atlas.path) {
            println!(
                "F01_YARD_ART not drawn: {} is missing (run scripts/export_assets.sh)",
                atlas.path
            );
            continue;
        }
        let (texture, layout) = if matches!(part, Part::Exhaust | Part::Wheel | Part::Wreck) {
            small
                .get_or_insert_with(|| load_atlas(asset_server, layouts, handles, atlas))
                .clone()
        } else {
            load_atlas(asset_server, layouts, handles, atlas)
        };
        loaded[part_index(part)] = true;
        live += 1;
        let z = kit.actor_z + GOBLIN_Z_OFFSET - 32.0 * GOBLIN_Z_STEP;
        for slot in 0..pool(part, bards, choppers) {
            commands.spawn((
                YardSprite { part, slot },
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
    commands.insert_resource(YardArt {
        z_live: kit.actor_z + GOBLIN_Z_OFFSET - 32.0 * GOBLIN_Z_STEP,
        z_lying: kit.actor_z + GOBLIN_LYING_Z_OFFSET,
        z_fx: kit.actor_z + GOBLIN_Z_OFFSET - 31.0 * GOBLIN_Z_STEP,
        loaded,
    });
    println!(
        "F01_YARD_ART drawn: parts={live}/7 (BARD-01, CHOP-01, VFX-01 and the Chopper VFX frames), native scale (prototype art, owner review pending)"
    );
    live > 0
}

fn load_atlas(
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
    handles: &mut Vec<(String, Handle<Image>)>,
    atlas: Atlas,
) -> (Handle<Image>, Handle<TextureAtlasLayout>) {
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
    (texture, layout)
}

/// The tick of the last ram hit of enemy `id` (a `RamHit` act), `None` when none.
fn last_ram_hit(events: &[CombatEvent], id: u32) -> Option<u64> {
    events.iter().rev().find_map(|e| match e {
        CombatEvent::Yard {
            tick,
            enemy,
            act: YardAct::RamHit { .. },
        } if *enemy == id => Some(*tick),
        _ => None,
    })
}

/// The yard's frames for this tick. Presentation only.
#[allow(clippy::type_complexity)]
pub(super) fn sync_yard_art(
    sim: Res<Sim>,
    combat: Res<Combat>,
    death: Res<Death>,
    art_res: Option<Res<YardArt>>,
    mut memo: Local<std::collections::HashMap<u32, YardMemo>>,
    mut sprites: Query<(&YardSprite, &mut Transform, &mut Sprite, &mut Visibility)>,
) {
    let (Some(live), Some(state)) = (art_res, combat.0.as_ref()) else {
        return;
    };
    let t = YardTuning::active();
    let tick = sim.0.world.tick;
    let bards: Vec<&BombLobberEnemy> = state
        .slot_enemies()
        .iter()
        .filter_map(|e| e.as_any()?.downcast_ref::<BombLobberEnemy>())
        .collect();
    let choppers: Vec<&SidecarRamEnemy> = state
        .slot_enemies()
        .iter()
        .filter_map(|e| e.as_any()?.downcast_ref::<SidecarRamEnemy>())
        .collect();
    let bombs: Vec<_> = state.bombs().collect();
    let look_of =
        |target: u32, x: f32, alive: bool, memo: &mut std::collections::HashMap<u32, YardMemo>| {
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
            Look {
                moving: m
                    .last_move
                    .is_some_and(|l| tick.saturating_sub(l) < MOVE_HOLD_TICKS),
                down_age: m.down_since.map(|s| tick.saturating_sub(s)),
            }
        };
    for (id, mut transform, mut sprite, mut visibility) in &mut sprites {
        if !live.loaded[part_index(id.part)] {
            *visibility = Visibility::Hidden;
            continue;
        }
        let atlas = atlas_of(id.part);
        let spec = ActorSpec {
            name: "yard",
            width: atlas.frame.0 as i32,
            height: atlas.frame.1 as i32,
            pivot_x: atlas.pivot.0 as i32,
            pivot_y: atlas.pivot.1 as i32,
            shadow_width: 0,
            shadow_pivot_x: 0,
        };
        // What this sprite draws: (target id for the death presenter, pivot x, floor y, flip, frame, z, flash).
        struct Draw {
            target: Option<u32>,
            x: f32,
            y: f32,
            flip: bool,
            frame: u8,
            z: f32,
            flash: bool,
        }
        let draw: Option<Draw> = match id.part {
            Part::Bard => bards.get(id.slot).map(|e| {
                let b = e.bard();
                let tid = e.target_id();
                let look = look_of(tid, b.x, b.alive(), &mut memo);
                let ((x, y), flip) = art::placement(b.x, b.foot_y, b.facing);
                Draw {
                    target: Some(tid),
                    x,
                    y,
                    flip,
                    frame: art::bard_frame(t, b, tick, look),
                    z: if b.alive() { live.z_live } else { live.z_lying },
                    flash: b.flash_left() > 0,
                }
            }),
            Part::Chopper => choppers.get(id.slot).map(|e| {
                let c = e.chopper();
                let tid = e.target_id();
                let look = look_of(tid, c.x, c.alive(), &mut memo);
                let ram_age = last_ram_hit(&state.events, tid)
                    .filter(|_| c.state == RamState::Charge)
                    .map(|r| tick.saturating_sub(r));
                let hit_age =
                    (c.last_hit_tick() > 0).then(|| tick.saturating_sub(c.last_hit_tick()));
                let ((x, y), flip) = art::placement(c.x, c.foot_y, c.facing);
                Draw {
                    target: Some(tid),
                    x,
                    y,
                    flip,
                    frame: art::chopper_frame(t, c, tick, look, ram_age, hit_age),
                    z: if c.alive() { live.z_live } else { live.z_lying },
                    flash: c.flash_left() > 0
                        && !matches!(c.state, RamState::Rest | RamState::Turn | RamState::Parked),
                }
            }),
            Part::Bomb => bombs.get(id.slot).map(|(_, stick, _)| Draw {
                target: None,
                // The VFX-01 frame is centred on the bomb point, lifted to the burst's centre height.
                x: stick.x,
                y: stick.y + dungeon_floorbreak::blast::BLAST_CENTRE_DY,
                flip: false,
                frame: art::bomb_frame(tick),
                z: live.z_fx,
                flash: false,
            }),
            Part::Crash => choppers.get(id.slot).and_then(|e| {
                let c = e.chopper();
                let face = c.crashed()?;
                let age = memo
                    .get(&e.target_id())
                    .and_then(|m| m.down_since)
                    .map(|s| tick.saturating_sub(s))?;
                let frame = art::crash_vfx_frame(age)?;
                Some(Draw {
                    target: None,
                    x: face,
                    y: c.foot_y,
                    flip: c.dir() < 0,
                    frame,
                    z: live.z_fx,
                    flash: false,
                })
            }),
            Part::Wreck => choppers.get(id.slot).and_then(|e| {
                let c = e.chopper();
                if c.alive() {
                    return None;
                }
                let age = memo
                    .get(&e.target_id())
                    .and_then(|m| m.down_since)
                    .map(|s| tick.saturating_sub(s))?;
                let dir = if c.facing >= 0 { 1.0 } else { -1.0 };
                let frame = art::small_vfx_frame(art::WRECK_SMOKE, age, true)?;
                Some(Draw {
                    target: None,
                    // The engine sits behind the crew: a smoke column rising from the rear half.
                    x: c.x - dir * 24.0,
                    y: c.foot_y + 24.0,
                    flip: c.facing < 0,
                    frame,
                    z: live.z_fx,
                    flash: false,
                })
            }),
            Part::Exhaust | Part::Wheel => choppers.get(id.slot / 3).and_then(|e| {
                let c = e.chopper();
                if c.state != RamState::Charge {
                    return None;
                }
                let since = {
                    let m = memo.entry(e.target_id()).or_default();
                    *m.charge_since.get_or_insert(tick)
                };
                let (every, tag, up, back) = if id.part == Part::Exhaust {
                    (art::EXHAUST_EVERY, art::EXHAUST_PUFF, 30.0, 40.0)
                } else {
                    (art::WHEEL_EVERY, art::WHEEL_DUST, 0.0, 34.0)
                };
                let latest = tick.saturating_sub(since) / every;
                let k = (id.slot % 3) as u64;
                // The latest puff of this slot's residue class.
                let n = latest.checked_sub((latest + 3 - k) % 3)?;
                let born = since + n * every;
                let age = tick.checked_sub(born)?;
                let frame = art::small_vfx_frame(tag, age, false)?;
                let dir = if c.dir() >= 0 { 1.0 } else { -1.0 };
                let speed = t.sidecar_ram.charge_px_tick;
                // It stays where it left the machine: back up the lane by the distance travelled since.
                let x_born = c.x - dir * speed * age as f32;
                Some(Draw {
                    target: None,
                    x: x_born - dir * back,
                    y: c.foot_y + up,
                    flip: c.dir() < 0,
                    frame,
                    z: live.z_fx,
                    flash: false,
                })
            }),
        };
        // The charge clock resets when no charge runs.
        if matches!(id.part, Part::Exhaust)
            && let Some(e) = choppers.get(id.slot / 3)
            && e.chopper().state != RamState::Charge
        {
            memo.entry(e.target_id()).or_default().charge_since = None;
        }
        let Some(d) = draw else {
            *visibility = Visibility::Hidden;
            continue;
        };
        // GENERIC-BLAST-SLICER: a point blank blast replaced the Bard with its own parts.
        if let Some(target) = d.target
            && death
                .0
                .as_ref()
                .is_some_and(|presenter| presenter.hides(target))
        {
            *visibility = Visibility::Hidden;
            continue;
        }
        let (cx, cy) = actor_center(spec, d.x, d.y, d.flip);
        transform.translation = Vec3::new(cx, cy, d.z + id.slot as f32 * 0.0001);
        sprite.flip_x = d.flip;
        sprite.color = if d.flash { FLASH_TINT } else { Color::WHITE };
        if let Some(atlas_ref) = sprite.texture_atlas.as_mut() {
            atlas_ref.index = usize::from(d.frame);
        }
        *visibility = Visibility::Inherited;
    }
}
