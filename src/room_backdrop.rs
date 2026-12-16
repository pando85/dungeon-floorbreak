//! TARGET-FRAME-01: the per-room backdrop of a Floor 01 room, read from presentation data. The
//! smallest version of ENVR-02 (`docs/07-agents/env-rooms-02-workorder.md`): one room (`hazards`, the
//! Dry Baths, backdrop type BD-TILE) composes through [`compose_room_kit`]; every other room keeps its
//! own launch path untouched.
//!
//! A room entry of `assets/data/floor01/room_layout_v1.json` may name a `backdrop_kit`: the kit
//! contract that draws the room's backdrop type. That contract carries, per room id,
//!
//! * a `room_backdrop` block ([`BackdropBlock`]): the whole backwall tile grid, a skin for the
//!   collision tile layer, the parallax strips and the lighting profile of the room;
//! * the usual `room_dressing` block ([`crate::ring_kit::Dressing`]): the composer pieces to drop
//!   (the ENV-01 arcade, its torches and pools) and the room's own placements.
//!
//! The room is still composed by the catacomb composer first ([`crate::f01_boiler::compose_kit_hooked`]):
//! the collision tile layer, the markers and the views are built exactly as before, and this module
//! then re-skins what is drawn. **Presentation only, by construction:** a collision cell is re-skinned
//! only by a tile with the same collision data ([`same_collision`]: collidable flag, collider, walking
//! line, deck-back flag), an empty cell stays empty and no cell is added, so the kit's solids and
//! walking lines cannot move; pieces never produce solids. A room without a `backdrop_kit` composes as
//! [`crate::f01_boiler::compose_kit`] does, byte for byte. Design: `docs/02-art/target-frame-dry-baths.md`.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::camera_lab::room::Room;
use crate::env_kit::{Contract, EnvKit, TileDef, load_contract};
use crate::ring_kit::{Dressing, dress_with};

/// The per-room presentation data (ENVR-01): zone, backdrop type, landmark, and the optional
/// `backdrop_kit`.
pub const ROOM_LAYOUT: &str = "assets/data/floor01/room_layout_v1.json";

/// A cell of a tile grid row that keeps what the composer laid (collision skin) or stays empty
/// (backwall).
pub const KEEP: char = '.';
/// A backwall cell that keeps the composer's own brick (the entry and the exit stay catacomb).
pub const KEEP_BRICK: char = '=';

/// One parallax strip of the block.
#[derive(Debug, Clone, Deserialize)]
pub struct StripPlacement {
    pub piece: String,
    pub x_origin: i32,
    pub y: i32,
}

/// One room's `room_backdrop` block of a backdrop kit contract.
#[derive(Debug, Clone, Deserialize)]
pub struct BackdropBlock {
    /// The backdrop type the block draws; it must be the room's `backdrop` in [`ROOM_LAYOUT`].
    pub backdrop: String,
    /// Columns and rows of the composed layout the grids were written for.
    pub grid_size: [usize; 2],
    /// One character per tile id; [`KEEP`] is not a legend key.
    pub legend: BTreeMap<char, String>,
    /// The whole backwall tile layer, one string per row: [`KEEP`] is an empty cell, [`KEEP_BRICK`] the
    /// composer's brick.
    pub backwall: Vec<String>,
    /// The skin of the collision tile layer, one string per row: [`KEEP`] keeps the composer's tile.
    pub collision_skin: Vec<String>,
    /// The parallax strips by layer name (empty: no strip, an interior).
    #[serde(default)]
    pub parallax_layers: BTreeMap<String, StripPlacement>,
    /// The room's lighting profile (the layout `lighting` schema); `None` keeps the composer's.
    #[serde(default)]
    pub lighting: Option<Value>,
}

fn read_json(root: &Path, rel: &str) -> Result<Value, String> {
    let path = root.join(rel);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The room's entry of [`ROOM_LAYOUT`]: its backdrop type and the contract that draws it, if any.
pub fn backdrop_of(root: &Path, room_id: &str) -> Result<(String, Option<String>), String> {
    let data = read_json(root, ROOM_LAYOUT)?;
    let entry = data["rooms"]
        .as_array()
        .and_then(|rooms| rooms.iter().find(|r| r["id"].as_str() == Some(room_id)))
        .ok_or_else(|| format!("{ROOM_LAYOUT}: no room {room_id:?}"))?;
    let backdrop = entry["backdrop"]
        .as_str()
        .ok_or_else(|| format!("{ROOM_LAYOUT}: room {room_id:?} has no backdrop"))?
        .to_owned();
    Ok((backdrop, entry["backdrop_kit"].as_str().map(str::to_owned)))
}

/// Whether two tiles are the same thing to the simulation: the kit builds its solids and walking
/// lines from these fields only.
pub fn same_collision(a: &TileDef, b: &TileDef) -> bool {
    a.role == b.role
        && a.collidable == b.collidable
        && a.collider == b.collider
        && a.walkable_top == b.walkable_top
        && a.walk_line_y == b.walk_line_y
        && a.deck_back == b.deck_back
}

fn rows_of(grid: &[String], cols: usize, rows: usize, what: &str) -> Result<(), String> {
    if grid.len() != rows || grid.iter().any(|r| r.chars().count() != cols) {
        return Err(format!("{what}: the grid is not {cols} x {rows} cells"));
    }
    Ok(())
}

/// Apply `block` to a composed `env-kit-layout-v2` value: replace the backwall layer, re-skin the
/// collision layer cell by cell (same collision data only), set the parallax strips and the lighting
/// profile.
pub fn apply(layout: &mut Value, block: &BackdropBlock, contract: &Contract) -> Result<(), String> {
    let [cols, rows] = block.grid_size;
    if layout["grid_size"] != json!([cols, rows]) {
        return Err(format!(
            "the block is written for a {cols} x {rows} grid, the room composes {}",
            layout["grid_size"]
        ));
    }
    rows_of(&block.backwall, cols, rows, "backwall")?;
    rows_of(&block.collision_skin, cols, rows, "collision_skin")?;
    let tiles: BTreeMap<&str, &TileDef> =
        contract.tiles.iter().map(|t| (t.id.as_str(), t)).collect();
    let id_of = |ch: char| -> Result<&String, String> {
        block
            .legend
            .get(&ch)
            .ok_or_else(|| format!("no legend entry for {ch:?}"))
    };
    let fr = (layout["base_walk_line_y"].as_i64().unwrap_or(0) as i32 - 4) / 16;
    let mut backwall: Vec<Vec<Value>> = Vec::with_capacity(rows);
    for (r, line) in block.backwall.iter().enumerate() {
        let mut row = Vec::with_capacity(cols);
        for (c, ch) in line.chars().enumerate() {
            if ch == KEEP {
                row.push(Value::Null);
                continue;
            }
            if ch == KEEP_BRICK {
                // The composer cleared the cells of its arch openings: ask it for the brick again.
                match crate::camera_lab::layout::backwall_brick_id(c as i32, r as i32, fr) {
                    Some(id) => row.push(json!(id)),
                    None => {
                        return Err(format!(
                            "backwall ({c}, {r}): the composer lays no brick there"
                        ));
                    }
                }
                continue;
            }
            let id = id_of(ch)?;
            match tiles.get(id.as_str()) {
                Some(t) if t.role == "backwall" && !t.collidable => row.push(json!(id)),
                _ => return Err(format!("backwall: {id} is not a backwall tile")),
            }
        }
        backwall.push(row);
    }
    layout["tile_layers"]["backwall"] = json!(backwall);
    for (r, line) in block.collision_skin.iter().enumerate() {
        for (c, ch) in line.chars().enumerate() {
            if ch == KEEP {
                continue;
            }
            let id = id_of(ch)?;
            let cell = &mut layout["tile_layers"]["collision"][r][c];
            let Some(old) = cell.as_str() else {
                return Err(format!(
                    "collision_skin ({c}, {r}): the composer laid no tile there, a skin adds none"
                ));
            };
            match (tiles.get(old), tiles.get(id.as_str())) {
                (Some(a), Some(b)) if same_collision(a, b) => *cell = json!(id),
                _ => {
                    return Err(format!(
                        "collision_skin ({c}, {r}): {id} is not the same collision as {old}"
                    ));
                }
            }
        }
    }
    let strips: BTreeMap<&String, Value> = block
        .parallax_layers
        .iter()
        .map(|(layer, s)| {
            (
                layer,
                json!({"piece": s.piece, "x_origin": s.x_origin, "y": s.y}),
            )
        })
        .collect();
    layout["parallax_layers"] = json!(strips);
    if let Some(lighting) = &block.lighting {
        layout["lighting"] = lighting.clone();
    }
    Ok(())
}

/// The env kit of a room of the run: composed by the catacomb composer, then drawn as the room's
/// backdrop type when its entry of [`ROOM_LAYOUT`] names a `backdrop_kit`; without one this is
/// [`crate::f01_boiler::compose_kit`].
pub fn compose_room_kit(root: &Path, room_id: &str, room: &Room) -> Result<EnvKit, String> {
    let (backdrop, kit) = backdrop_of(root, room_id)?;
    let Some(contract_path) = kit else {
        return crate::f01_boiler::compose_kit(root, room);
    };
    let raw = read_json(root, &contract_path)?;
    let block: BackdropBlock = serde_json::from_value(raw["room_backdrop"][room_id].clone())
        .map_err(|e| format!("{contract_path} room_backdrop.{room_id}: {e}"))?;
    if block.backdrop != backdrop {
        return Err(format!(
            "{contract_path} room_backdrop.{room_id} draws {}, {ROOM_LAYOUT} says {backdrop}",
            block.backdrop
        ));
    }
    let dressing: Dressing = serde_json::from_value(raw["room_dressing"][room_id].clone())
        .map_err(|e| format!("{contract_path} room_dressing.{room_id}: {e}"))?;
    let contract = load_contract(root, &contract_path).map_err(|e| e.to_string())?;
    let skin = contract.clone();
    crate::f01_boiler::compose_kit_hooked(
        root,
        room,
        &[],
        Some(contract),
        |layout| match dress_with(layout, &dressing, &contract_path) {
            0 => apply(layout, &block, &skin),
            n => Err(format!("{room_id}: {n} remove_at entries match no piece")),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encounter::{self, HAZARDS_ENCOUNTER_PATH};

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
    }

    /// The headline: the Dry Baths backdrop moves nothing the simulation reads.
    #[test]
    fn the_hazards_backdrop_is_presentation_only() {
        let room = encounter::load(root(), HAZARDS_ENCOUNTER_PATH)
            .expect("the room loads")
            .room;
        let plain = crate::f01_boiler::compose_kit(root(), &room).unwrap();
        let baths = compose_room_kit(root(), "hazards", &room).unwrap();
        assert_eq!(plain.solid_rects, baths.solid_rects);
        assert_eq!(plain.collidable_cells, baths.collidable_cells);
        assert_eq!(
            (plain.width, plain.height, plain.tile),
            (baths.width, baths.height, baths.tile)
        );
        assert_eq!(plain.base_walk_line_y, baths.base_walk_line_y);
        assert_eq!(plain.deck_top_px, baths.deck_top_px);
        assert_eq!(plain.spawn, baths.spawn);
        assert_eq!(plain.exit, baths.exit);
        assert_eq!(plain.views, baths.views);
        assert_eq!(plain.blink_barriers, baths.blink_barriers);
        for x in 0..plain.width {
            assert_eq!(plain.walking_line_at(x), baths.walking_line_at(x), "x {x}");
        }
        // The same collision cells are drawn (re-skinned, none added, none dropped).
        let cells = |k: &EnvKit| -> Vec<(i32, i32)> {
            let mut v: Vec<(i32, i32)> = k
                .tiles
                .iter()
                .filter(|t| t.layer == "collision")
                .map(|t| (t.col, t.row))
                .collect();
            v.sort_unstable();
            v
        };
        assert_eq!(cells(&plain), cells(&baths));
        // And it is the tiled hall: no arcade, no gallery behind it.
        assert!(!baths.pieces.iter().any(|p| p.piece.starts_with("arch_")));
        assert!(!baths.strips.iter().any(|s| s.piece.starts_with("gallery_")));
    }

    /// A room without a `backdrop_kit` composes exactly as before.
    #[test]
    fn a_room_without_a_backdrop_kit_composes_plain() {
        let (backdrop, kit) = backdrop_of(root(), "boiler").unwrap();
        assert_eq!(backdrop, "BD-HALL");
        assert!(kit.is_none());
        assert_eq!(
            backdrop_of(root(), "hazards").unwrap().0,
            "BD-TILE".to_owned()
        );
    }

    const BATHS_KIT: &str = "assets/source/terrain/floor01/floor01_baths_kit.json";

    fn hazards_room() -> Room {
        encounter::load(root(), HAZARDS_ENCOUNTER_PATH)
            .expect("the room loads")
            .room
    }

    /// The `hazards` room composed as [`compose_room_kit`] does, with the committed block changed by
    /// `edit` first.
    fn compose_edited(edit: impl FnOnce(&mut BackdropBlock)) -> Result<EnvKit, String> {
        let raw = read_json(root(), BATHS_KIT).unwrap();
        let mut block: BackdropBlock =
            serde_json::from_value(raw["room_backdrop"]["hazards"].clone()).unwrap();
        edit(&mut block);
        let dressing: Dressing = serde_json::from_value(raw["room_dressing"]["hazards"].clone())
            .expect("the room dressing parses");
        let contract = load_contract(root(), BATHS_KIT).unwrap();
        let skin = contract.clone();
        crate::f01_boiler::compose_kit_hooked(
            root(),
            &hazards_room(),
            &[],
            Some(contract),
            |layout| match dress_with(layout, &dressing, BATHS_KIT) {
                0 => apply(layout, &block, &skin),
                n => Err(format!("{n} remove_at entries match no piece")),
            },
        )
    }

    /// Replace one character of a grid row.
    fn put_char(grid: &mut [String], row: usize, col: usize, ch: char) {
        let mut cells: Vec<char> = grid[row].chars().collect();
        cells[col] = ch;
        grid[row] = cells.into_iter().collect();
    }

    /// The legend character of a tile id.
    fn char_of(block: &BackdropBlock, id: &str) -> char {
        *block
            .legend
            .iter()
            .find(|(_, v)| v.as_str() == id)
            .unwrap_or_else(|| panic!("{id} is not in the legend"))
            .0
    }

    /// A skin tile with other collision data is refused, and so is a skin on an empty cell.
    #[test]
    fn a_skin_cannot_change_collision() {
        let contract =
            load_contract(root(), &backdrop_of(root(), "hazards").unwrap().1.unwrap()).unwrap();
        let find = |id: &str| contract.tiles.iter().find(|t| t.id == id).unwrap();
        assert!(same_collision(
            find("deck_front_mid_a_1"),
            find("deck_front_lit_a_2")
        ));
        assert!(!same_collision(
            find("deck_front_mid_a_1"),
            find("deck_back_mid_a_1")
        ));
        assert!(!same_collision(find("face_b_a_1"), find("brick_mid_a_1")));
    }

    /// A room without a `backdrop_kit` is not touched: the same kit, field for field, as the plain composer.
    #[test]
    fn a_room_without_a_backdrop_kit_is_untouched() {
        let room = encounter::load(root(), crate::encounter::BOILER_ENCOUNTER_PATH)
            .expect("the boiler loads")
            .room;
        let plain = crate::f01_boiler::compose_kit(root(), &room).unwrap();
        let routed = compose_room_kit(root(), "boiler", &room).unwrap();
        assert_eq!(format!("{plain:?}"), format!("{routed:?}"));
    }

    /// The committed `hazards` block loads and draws the baths: its tiles, its far strip and its lights.
    #[test]
    fn the_hazards_backdrop_loads_from_the_committed_data() {
        let (backdrop, kit) = backdrop_of(root(), "hazards").unwrap();
        assert_eq!(
            (backdrop.as_str(), kit.as_deref()),
            ("BD-TILE", Some(BATHS_KIT))
        );
        let baths = compose_room_kit(root(), "hazards", &hazards_room()).unwrap();
        let on = |layer: &'static str| baths.tiles.iter().filter(move |t| t.layer == layer);
        // The composer's brick stays at the entry and the exit, so only some backwall cells are baths tiles.
        assert!(on("backwall").any(|t| t.atlas == "floor01_baths_wall"));
        assert!(on("collision").any(|t| t.atlas == "floor01_baths_floor"));
        assert!(
            baths
                .strips
                .iter()
                .any(|s| s.layer == "parallax_far" && s.piece == "bath_hall_far")
        );
        assert!(baths.lighting.is_some());
        assert!(
            baths
                .pieces
                .iter()
                .any(|p| p.piece == "bath_pool_niche" && p.atlas == "floor01_baths_structure")
        );
    }

    /// The unedited block composes through the same helper, so the refusals below test the data and not
    /// the helper.
    #[test]
    fn the_edited_helper_matches_the_committed_composition() {
        let direct = compose_room_kit(root(), "hazards", &hazards_room()).unwrap();
        let edited = compose_edited(|_| {}).unwrap();
        assert_eq!(format!("{direct:?}"), format!("{edited:?}"));
    }

    /// A skin tile with other collision data fails the load, and so does a skin on an empty cell.
    #[test]
    fn a_collision_cell_is_reskinned_only_by_the_same_collision() {
        // Row 36 is the deck's front row: a back-deck tile, a face tile and a wall tile are other collision.
        for wrong in [
            "bath_deck_back_1",
            "bath_face_a_1",
            "bath_wall_r00_1",
            "bath_void_1",
        ] {
            let err = compose_edited(|b| {
                let ch = char_of(b, wrong);
                put_char(&mut b.collision_skin, 36, 5, ch);
            })
            .unwrap_err();
            assert!(
                err.contains("collision_skin (5, 36)") && err.contains(wrong),
                "{wrong}: {err}"
            );
        }
        // The same collision is accepted.
        compose_edited(|b| {
            let ch = char_of(b, "bath_deck_front_2");
            put_char(&mut b.collision_skin, 36, 5, ch);
        })
        .expect("a front-deck tile re-skins a front-deck tile");
        // An empty cell of the composer's layer takes no tile: a skin adds none.
        let plain = crate::f01_boiler::compose_kit(root(), &hazards_room()).unwrap();
        let laid: Vec<(i32, i32)> = plain
            .tiles
            .iter()
            .filter(|t| t.layer == "collision")
            .map(|t| (t.col, t.row))
            .collect();
        let (col, row) = (0..plain.height / plain.tile)
            .flat_map(|r| (0..plain.width / plain.tile).map(move |c| (c, r)))
            .find(|cell| !laid.contains(cell))
            .expect("the room has an empty collision cell");
        let err = compose_edited(|b| {
            let ch = char_of(b, "bath_deck_front_1");
            put_char(&mut b.collision_skin, row as usize, col as usize, ch);
        })
        .unwrap_err();
        assert!(err.contains("the composer laid no tile"), "{err}");
    }

    /// The backwall takes backwall tiles only, and the grids must be the size of the composed layout.
    #[test]
    fn the_block_is_refused_when_it_does_not_fit() {
        let err = compose_edited(|b| {
            let ch = char_of(b, "bath_deck_front_1");
            put_char(&mut b.backwall, 25, 10, ch);
        })
        .unwrap_err();
        assert!(err.contains("is not a backwall tile"), "{err}");
        let err = compose_edited(|b| b.grid_size = [71, 42]).unwrap_err();
        assert!(
            err.contains("the block is written for a 71 x 42 grid"),
            "{err}"
        );
        let err = compose_edited(|b| {
            b.collision_skin.pop();
        })
        .unwrap_err();
        assert!(
            err.contains("collision_skin: the grid is not 72 x 42"),
            "{err}"
        );
        let err = compose_edited(|b| put_char(&mut b.backwall, 25, 10, '\u{20ac}')).unwrap_err();
        assert!(err.contains("no legend entry"), "{err}");
    }
}
