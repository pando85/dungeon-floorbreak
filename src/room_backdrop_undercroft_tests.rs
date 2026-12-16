//! ZONE4-WIRE: the Undercroft backdrop of rooms `warren` and `hoarder` is presentation only. Each room
//! composes through [`compose_room_kit`] from the one kit contract of zone 4
//! (`floor01_undercroft_kit.json`), and nothing the simulation reads differs from the plain catacomb
//! composition of the same room: solids, collision cells, walking line, spawn, exit, views and blink
//! barriers. The design: `docs/02-art/zone4-undercroft-design.md`.

use std::path::Path;

use crate::camera_lab::room::Room;
use crate::encounter;
use crate::env_kit::EnvKit;
use crate::room_backdrop::{backdrop_of, compose_room_kit};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn room_of(id: &str) -> Room {
    let path = match id {
        "warren" => crate::f01_warren::ENCOUNTER_PATH,
        "hoarder" => crate::pile_boss::ENCOUNTER_PATH,
        other => panic!("no room {other}"),
    };
    encounter::load(root(), path).expect("the room loads").room
}

fn collision_cells(kit: &EnvKit) -> Vec<(i32, i32)> {
    let mut v: Vec<(i32, i32)> = kit
        .tiles
        .iter()
        .filter(|t| t.layer == "collision")
        .map(|t| (t.col, t.row))
        .collect();
    v.sort_unstable();
    v
}

/// Both rooms name the zone 4 kit, as the same BD-VAULT backdrop.
#[test]
fn both_rooms_name_the_undercroft_kit() {
    for id in ["warren", "hoarder"] {
        let (backdrop, kit) = backdrop_of(root(), id).unwrap();
        assert_eq!(backdrop, "BD-VAULT", "{id}");
        assert_eq!(
            kit.as_deref(),
            Some("assets/source/terrain/floor01/floor01_undercroft_kit.json"),
            "{id}"
        );
    }
}

/// The headline: the backdrop moves nothing the simulation reads, in either room.
#[test]
fn the_undercroft_backdrop_is_presentation_only() {
    for id in ["warren", "hoarder"] {
        let room = room_of(id);
        let plain = crate::f01_boiler::compose_kit(root(), &room).unwrap();
        let vault = compose_room_kit(root(), id, &room).unwrap();
        assert_eq!(plain.solid_rects, vault.solid_rects, "{id}");
        assert_eq!(plain.collidable_cells, vault.collidable_cells, "{id}");
        assert_eq!(
            (plain.width, plain.height, plain.tile),
            (vault.width, vault.height, vault.tile),
            "{id}"
        );
        assert_eq!(plain.base_walk_line_y, vault.base_walk_line_y, "{id}");
        assert_eq!(plain.deck_top_px, vault.deck_top_px, "{id}");
        assert_eq!(plain.spawn, vault.spawn, "{id}");
        assert_eq!(plain.exit, vault.exit, "{id}");
        assert_eq!(plain.views, vault.views, "{id}");
        assert_eq!(plain.blink_barriers, vault.blink_barriers, "{id}");
        for x in 0..plain.width {
            assert_eq!(
                plain.walking_line_at(x),
                vault.walking_line_at(x),
                "{id} x {x}"
            );
        }
        // The same collision cells are drawn: re-skinned, none added, none dropped.
        assert_eq!(collision_cells(&plain), collision_cells(&vault), "{id}");
        let skinned = vault
            .tiles
            .iter()
            .filter(|t| t.layer == "collision" && t.atlas == "floor01_undercroft_floor")
            .count();
        assert!(skinned > 200, "{id}: the slab is drawn by the zone 4 tiles");
    }
}

/// The two rooms are the vault, not the catacomb arcade: no arch, no torch, no gallery strip, and the
/// design's landmark and lights are in.
#[test]
fn the_rooms_draw_the_vault_and_no_arcade() {
    for (id, landmark) in [
        ("warren", "vault_bay_burst"),
        ("hoarder", "vault_lair_mouth"),
    ] {
        let room = room_of(id);
        let vault = compose_room_kit(root(), id, &room).unwrap();
        for p in &vault.pieces {
            assert!(
                !p.piece.starts_with("arch_")
                    && !p.piece.starts_with("pier_")
                    && !p.piece.starts_with("torch_")
                    && p.piece != "wall_cavity"
                    && p.piece != "rubble_a"
                    && p.piece != "rubble_b",
                "{id}: {} survives the dressing",
                p.piece
            );
        }
        assert!(
            vault.strips.is_empty(),
            "{id}: BD-VAULT has no parallax strip"
        );
        assert_eq!(
            vault.pieces.iter().filter(|p| p.piece == landmark).count(),
            1,
            "{id}: the landmark is placed once"
        );
        assert!(
            vault.lighting.is_some(),
            "{id}: the zone's lighting profile"
        );
        let bulbs = vault
            .pieces
            .iter()
            .filter(|p| p.piece.starts_with("vault_bulb"))
            .count();
        assert_eq!(bulbs, if id == "warren" { 5 } else { 1 }, "{id}");
        // The ceiling and the wall cover the room's whole width.
        let width = vault.width;
        for piece in ["vault_ceiling", "vault_conduit"] {
            let n = vault.pieces.iter().filter(|p| p.piece == piece).count() as i32;
            assert!(
                n * 64 >= width && (n - 1) * 64 < width,
                "{id}: {piece} runs the room's length"
            );
        }
        let walls = vault
            .pieces
            .iter()
            .filter(|p| p.piece == "vault_wall")
            .count() as i32;
        assert!(
            walls * 256 >= width && (walls - 1) * 256 < width,
            "{id}: vault_wall covers the room"
        );
    }
}
