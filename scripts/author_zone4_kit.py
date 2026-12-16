#!/usr/bin/env python3
"""Authoring record for ZONE4-WIRE: the Undercroft kit of Floor 01 rooms `warren` and `hoarder`.

Turns the settled ZONE4-DESIGN pieces into production assets. Reads, never redraws:

* the per-piece ``pixel-grid-v1`` sources ``assets/source/props/floor01/zone4_undercroft/*.grid.json``
  (written by ``scripts/author_zone4_undercroft.py``),
* the design's placements and light data ``docs/evidence/zone4-undercroft-design/placements.json``.

Writes, deterministically:

* three editable ``pixel-grid-v1`` atlas sources: ``undercroft_structure`` and ``undercroft_props`` (decor
  atlases; the pieces use 63 colours together, so two atlases carry them) and ``undercroft_floor`` (the
  slab's tileset), with their manifests ``assets/manifests/floor01_undercroft_*.json``,
* the kit contract ``assets/source/terrain/floor01/floor01_undercroft_kit.json``: three palette ramps
  (``palette_extra``), the floor tiles, the pieces with their light data, and for each of the two rooms
  a ``room_dressing`` block (the composer's catacomb arcade, torches and dressing to drop, and the
  design's placements) and a ``room_backdrop`` block (the collision skin and the lighting profile;
  ``src/room_backdrop.rs`` applies both). The backwall tile layer is empty from the ceiling down on
  purpose (``vault_wall`` is a decal piece) and BD-VAULT has no parallax strip.

``bash scripts/export_assets.sh`` then builds each ``.ase`` from its grid and exports the atlases.

    python3 scripts/author_zone4_kit.py            # write everything
    python3 scripts/author_zone4_kit.py --check    # rebuild in memory, compare with the committed files
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import author_floor01_kit as kit  # noqa: E402  (grid keys, the palette id, the atlas colour limit)
import author_zone4_undercroft as z4  # noqa: E402  (the three ramps and the piece list)
import piece_layout_fields as plf  # noqa: E402  (anchor_kind / structural / edge_ok, the single source)

CONTRACT = "assets/source/terrain/floor01/floor01_undercroft_kit.json"
BASE_CONTRACT = "assets/source/terrain/floor01/floor01_opening_kit.json"
PIECE_DIR = "assets/source/props/floor01/zone4_undercroft"
PLACEMENTS = "docs/evidence/zone4-undercroft-design/placements.json"
DESIGN = "docs/02-art/zone4-undercroft-design.md"
T = 16
ROWS, FR = 42, 36            # the composer's grid of both rooms: 42 rows, deck front row 36
CEIL_ROW = 272 // T          # the first row of the ceiling piece (room y 272)
ROOM_COLS = {"warren": 128, "hoarder": 66}
TILESET = "vault_floor"
FLOOR_FAMILIES = ["deck_back", "deck_front", "face_a", "face_b", "fill"]
FLOOR_COLUMNS = 8

# atlas name -> (stem, type, width, the pieces packed into it in this order, what it holds)
ATLASES = {
    "floor01_undercroft_structure": (
        "assets/source/props/floor01/undercroft_structure", "decor_atlas", 520,
        ["vault_wall", "vault_lift_front", "vault_lair_mouth", "vault_bay_a", "vault_bay_b", "vault_bay_burst",
         "vault_pier", "vault_pier_worn", "vault_ceiling", "vault_conduit"],
        "the Undercroft shell: the old brick wall, the ceiling, the piers, the bay arches, the lair mouth "
        "and the lift front"),
    "floor01_undercroft_props": (
        "assets/source/props/floor01/undercroft_props", "decor_atlas", 256,
        ["vault_rack_a", "vault_rack_b", "vault_rack_c", "vault_stock_bank", "vault_nest_spill",
         "vault_floor_hazard", "burrow_mouth_a", "burrow_mouth_b", "vault_bulb", "vault_bulb_dead",
         "vault_bulb_short", "vault_fg_boxes", "vault_fg_trolley"],
        "the Undercroft racks, stock, bulbs, burrow mouths and foreground cartons"),
    "floor01_undercroft_floor": (
        "assets/source/terrain/floor01/undercroft_floor", "tileset", 0, [TILESET],
        "the Undercroft collision tiles: the poured concrete slab, one tone, with its footing"),
}

# Where each piece rests (the design page, section 10); the kind, `structural` and `edge_ok` come from
# scripts/piece_layout_fields.py.
ANCHOR_NAMES = {
    "vault_wall": "top_left at room y 344, tiled across the room every 256 px (seamless in x)",
    "vault_ceiling": "top_left at room y 272, every 64 px: drawn over the ceiling tiles, underside at 352",
    "vault_conduit": "top_left at room y 354, every 64 px, under the ceiling",
    "vault_pier": "pivot on (the pier's left face, the floor back line 559)",
    "vault_pier_worn": "pivot on (the pier's left face, the floor back line 559)",
    "vault_bay_a": "pivot on (the left end of the 208 px opening, 559); drawn after the piers",
    "vault_bay_b": "pivot on (the left end of the 208 px opening, 559); drawn after the piers",
    "vault_bay_burst": "pivot on (the left end of the 208 px opening, 559); the warren's landmark",
    "vault_lair_mouth": "pivot on (the left end of the 224 px opening, 559); the hoarder's landmark",
    "vault_lift_front": "bottom left on the floor back line, floor to ceiling between two piers",
    "vault_rack_a": "bottom left on the floor back line (559), against bay infill only",
    "vault_rack_b": "bottom left on the floor back line (559), against bay infill only",
    "vault_rack_c": "bottom left on the floor back line (559), against bay infill only",
    "vault_stock_bank": "bottom left on the last row above the walking line (579); a solid 64x48",
    "burrow_mouth_a": "pivot on the floor back line at the foot of the bay infill",
    "burrow_mouth_b": "pivot on the floor back line at the foot of the bay infill",
    "vault_nest_spill": "pivot on the floor back line under the burst bay's centre",
    "vault_floor_hazard": "top left on the floor back line (560), under every actor",
    "vault_bulb": "top centre on the conduit (room y 356)",
    "vault_bulb_dead": "top centre on the conduit (room y 356)",
    "vault_bulb_short": "top centre on the conduit (room y 356)",
    "vault_fg_boxes": "bottom left on the bottom edge of the view (room y 651)",
    "vault_fg_trolley": "bottom right on the bottom edge of the view (room y 651)",
}
OPAQUE = {"vault_wall", "vault_lift_front", "vault_stock_bank"}

# What the composer lays in these two rooms and the design page's "Remove from today's composition"
# drops: the ENV-01 arcade, its torches and light pools, the wall washes, the dry-catacomb door, the
# hoarder setting's rubble and niches. The exit marker `guild_portal_closed` stays (the exit is unchanged).
REMOVE = ["pier_l", "pier_r", "arch_ring_a", "arch_ring_b", "arch_threshold", "arch_chain", "pilaster_plain",
          "pier_spill_l", "pier_spill_r", "torch_wall", "torch_pool_a", "torch_pool_b", "torch_pool_a_m",
          "torch_pool_b_m", "grime_a", "door_timber", "wall_cavity", "alcove_niche", "rubble_a", "rubble_b"]


# ---------------------------------------------------------------------------
# Sources
# ---------------------------------------------------------------------------
class Piece:
    """One piece grid read back: pixels as palette names (``None`` is transparent)."""

    def __init__(self, name: str) -> None:
        grid = json.loads((ROOT / PIECE_DIR / f"{name}.grid.json").read_text(encoding="utf-8"))
        assert grid["format"] == "pixel-grid-v1" and len(grid["frames"]) == 1, name
        self.name = name
        self.w, self.h = grid["canvas"]
        self.pivot = list(grid["pivot"])
        by_key = {e["key"]: e["name"] for e in grid["palette"]}
        for e in grid["palette"]:
            assert e["rgba"] == z4.rgba(e["name"]) or e["rgba"] == "#" + z4.rgba(e["name"]).lstrip("#"), \
                (name, e)
        rows = grid["frames"][0]["cels"]["body"]
        assert len(rows) == self.h and all(len(r) == self.w for r in rows), name
        self.p = [[None if ch == "." else by_key[ch] for ch in row] for row in rows]


def placements() -> dict:
    return json.loads((ROOT / PLACEMENTS).read_text(encoding="utf-8"))


class Atlas:
    """Shelf packing, 1 px apart, in the given piece order."""

    def __init__(self, width: int) -> None:
        self.width = width
        self.items: list[tuple[str, Piece, int, int]] = []
        self.x = self.y = self.shelf = 0

    def add(self, piece: Piece) -> None:
        if self.x + piece.w > self.width:
            self.x, self.y, self.shelf = 0, self.y + self.shelf + 1, 0
        assert piece.w <= self.width, piece.name
        self.items.append((piece.name, piece, self.x, self.y))
        self.x += piece.w + 1
        self.shelf = max(self.shelf, piece.h)

    @property
    def height(self) -> int:
        return self.y + self.shelf

    def pixels(self) -> list[list[str | None]]:
        out: list[list[str | None]] = [[None] * self.width for _ in range(self.height)]
        for _name, piece, x0, y0 in self.items:
            for y in range(piece.h):
                out[y0 + y][x0:x0 + piece.w] = piece.p[y]
        return out

    def rects(self) -> dict[str, list[int]]:
        return {name: [x, y, p.w, p.h] for name, p, x, y in self.items}


RAMP_ORDER = z4.RAMP_ORDER


def to_grid(px: list[list[str | None]]) -> dict:
    h, w = len(px), len(px[0])
    used = sorted({c for row in px for c in row if c},
                  key=lambda n: (RAMP_ORDER.index(n.rsplit("_", 1)[0]), n))
    assert len(used) <= kit.MAX_ATLAS_COLOURS, (len(used), "colours exceed the per-atlas budget")
    keys = {name: kit.GRID_KEYS[i] for i, name in enumerate(used)}
    rows = ["".join(keys[c] if c else "." for c in row) for row in px]
    return {
        "format": "pixel-grid-v1",
        "canvas": [w, h],
        "pivot": [0, 0],
        "palette": [{"key": keys[n], "name": n, "rgba": z4.rgba(n)} for n in used],
        "layers": ["main"],
        "frames": [{"duration_ms": 100, "cels": {"main": rows}}],
        "tags": [],
    }


def build() -> dict:
    atlases: dict[str, Atlas] = {}
    for name, (_stem, kind, width, pieces, _what) in ATLASES.items():
        if kind == "tileset":
            continue
        atlas = Atlas(width)
        for pid in pieces:
            atlas.add(Piece(pid))
        atlases[name] = atlas
    return {"atlases": atlases, "floor": Piece(TILESET)}


def floor_ids() -> list[str]:
    return [f"vault_{fam}_{c + 1}" for fam in FLOOR_FAMILIES for c in range(FLOOR_COLUMNS)]


# ---------------------------------------------------------------------------
# Contract
# ---------------------------------------------------------------------------
def tile_defs() -> list[dict]:
    out = []
    for i, tid in enumerate(floor_ids()):
        d = {"id": tid, "atlas": "floor01_undercroft_floor", "grid_index": i,
             "rect": [(i % FLOOR_COLUMNS) * T, (i // FLOOR_COLUMNS) * T, T, T], "role": "collision",
             "grammar": ["A"]}
        if tid.startswith("vault_deck_back"):
            d.update({"collidable": False, "deck_back": True})
        elif tid.startswith("vault_deck_front"):
            d.update({"collidable": True, "collider": [0, 4, 16, 12], "walkable_top": True, "walk_line_y": 4})
        else:
            d.update({"collidable": True, "collider": [0, 0, 16, 16]})
        out.append(d)
    return out


def piece_defs(built: dict, plc: dict) -> list[dict]:
    rects: dict[str, tuple[str, list[int]]] = {}
    for aname, atlas in built["atlases"].items():
        for pid, rect in atlas.rects().items():
            rects[pid] = (aname, rect)
    out = []
    for pid in (p for (_s, _k, _w, pieces, _t) in ATLASES.values() for p in pieces if p != TILESET):
        aname, rect = rects[pid]
        layer = "backwall_decal" if z4.PIECES[pid]["layer"] == "backwall" else z4.PIECES[pid]["layer"]
        d = {"id": pid, "atlas": aname, "rect": rect, "role": "backwall" if layer == "backwall_decal" else layer,
             "layer": layer, "collidable": False, "anchor": list(z4.PIECES[pid]["pivot"]),
             "anchor_name": ANCHOR_NAMES[pid], "grid_snap": 1, "grammar": ["A"]}
        if layer == "backwall_decal":
            d["decal"] = True
        if pid in OPAQUE:
            d["opaque"] = True
        if pid in plc["piece_lights"]:
            d["lights"] = plc["piece_lights"][pid]
        d.update(plf.fields_for({"id": pid, "layer": layer}))
        out.append(d)
    return out


def legend() -> dict[str, str]:
    chars = [chr(c) for c in range(0x30, 0x7f) if chr(c) not in '.="\\']
    ids = floor_ids()
    assert len(ids) <= len(chars)
    return {ch: tid for tid, ch in zip(ids, chars)}


def collision_skin(cols: int) -> list[str]:
    """The slab over the composer's deck rows: one family per row, the tile column from the x of the cell."""
    leg = {tid: ch for ch, tid in legend().items()}
    skin = [["."] * cols for _ in range(ROWS)]
    for c in range(1, cols - 1):
        k = c % FLOOR_COLUMNS + 1
        for fam, r in zip(FLOOR_FAMILIES[:4], range(FR - 1, FR + 3)):
            skin[r][c] = leg[f"vault_{fam}_{k}"]
        for r in range(FR + 3, ROWS):
            skin[r][c] = leg[f"vault_fill_{k}"]
    return ["".join(row) for row in skin]


def backwall(cols: int) -> list[str]:
    """The backwall tile layer: the composer's own brick over the ceiling (rows 2..16, y 32..272), which
    the camera shows only while the hero is high in a jump; everything under it is drawn by pieces
    (`vault_ceiling`, then the `vault_wall` decals), so those cells stay empty."""
    rows = []
    for r in range(ROWS):
        rows.append("." + "=" * (cols - 2) + "." if 2 <= r < CEIL_ROW else "." * cols)
    return rows


def dressing(room: str, plc: dict) -> dict:
    place = []
    for p in plc["rooms"][room]:
        if p.get("existing"):
            continue                     # exported art the game already places
        place.append({"layer": p["layer"], "piece": p["piece"], "x": p["x"], "y": p["y"]})
    return {"remove": list(REMOVE), "place": place, "parallax": {}}


def lighting(plc: dict) -> dict:
    prof = plc["light_profile"]
    return {
        "profile_id": "floor01_undercroft_v1",
        "presentation_only": True,
        "groups": {
            "parallax_far": {"ambient": [0.62, 0.70, 0.78], "haze": {"colour": "#1d2a2c", "amount": 0.2}},
            "parallax_mid": {"ambient": [0.5, 0.6, 0.7], "haze": {"colour": "#1d2a2c", "amount": 0.1}},
            "scene": {"ambient": prof["scene_ambient"]},
            "actors": {"ambient": prof["actors_ambient"], "light_scale": prof["actors_light_scale"]},
            "foreground": {"ambient": prof["foreground_ambient"], "light_scale": 0.5},
        },
        "actor_contact_shadow": {"width_scale": 1.3, "half_height": 8.0, "strength": 0.7},
        "bloom": {
            "emissive_layers": ["prop", "parallax_mid", "parallax_far"],
            "emissive_colours": ["#8a2a12", "#d4501a", "#f58a26", "#ffc048", "#ffe98a", "#fffbe6",
                                 "#9a5735", "#c97a3a", "#f2b060", "#ffe2a0"] + prof["emissive_colours_added"],
            "threshold": 214, "intensity": 0.9, "radius_virtual": 2.5, "downsample_per_virtual_px": 0.5,
        },
    }


def contract(built: dict) -> dict:
    plc = placements()
    leg = legend()
    return {
        "format": "env-kit-v2",
        "kit_id": "floor01_undercroft",
        "extends": BASE_CONTRACT,
        "status": f"built - ZONE4-WIRE, the Undercroft ({DESIGN}); art review pending; not owner-approved",
        "extension_note": "Inherits layers, draw order, coordinates, walking-line rule and lighting schema "
                          "from the ENV-01 contract through the opening kit. Adds the Undercroft tiles and "
                          "pieces of Floor 01 rooms `warren` and `hoarder` and each room's backdrop "
                          "(BD-VAULT). The collision tiles are skins: each has the collision data of the "
                          "ENV-01 tile it replaces (src/room_backdrop.rs refuses any other). "
                          "`palette_extra` adds three ramps to the floor palette for this zone.",
        "palette_extra": [{"name": kit.colour_name(r, i), "rgba": z4.NEW_RAMPS[r][i] + "ff", "ramp": r, "index": i}
                          for r in z4.NEW_RAMPS for i in range(len(z4.NEW_RAMPS[r]))],
        "atlases": {
            name: {"grid": f"{stem}.grid.json", "manifest": f"assets/manifests/{name}.json",
                   "image": f"generated/art/{name}.png", "metadata": f"generated/art/{name}.json"}
            for name, (stem, _k, _w, _p, _t) in ATLASES.items()
        },
        "tiles": tile_defs(),
        "pieces": piece_defs(built, plc),
        "room_dressing": {room: dressing(room, plc) for room in ROOM_COLS},
        "room_backdrop": {room: {
            "backdrop": "BD-VAULT",
            "grid_size": [cols, ROWS],
            "legend": leg,
            "backwall": backwall(cols),
            "collision_skin": collision_skin(cols),
            "parallax_layers": {},
            "lighting": lighting(plc),
        } for room, cols in ROOM_COLS.items()},
        "usage_rules": {
            "warren": "room `warren` only: the block is written for the composer's 128 x 42 grid; the skin "
                      "never adds, drops or changes a collision cell.",
            "hoarder": "room `hoarder` only: the block is written for the composer's 66 x 42 grid; the skin "
                       "never adds, drops or changes a collision cell.",
        },
    }


def manifest(name: str, w: int, h: int, tiles: list[str] | None) -> dict:
    stem, kind, _width, _pieces, what = ATLASES[name]
    m = {
        "schema_version": 1,
        "id": f"{name}_v1",
        "type": kind,
        "source_path": f"{stem}.ase",
        "grid_source": f"{stem}.grid.json",
        "output_atlas": f"generated/art/{name}.png",
        "output_metadata": f"generated/art/{name}.json",
        "palette_id": kit.PALETTE_ID,
        "frame_size": [w, h],
    }
    if tiles is not None:
        m["tile_size"] = [T, T]
        m["tiles"] = tiles
    m.update({
        "pivot": [0, 0],
        "animation_tags": [],
        "required_alpha": tiles is None,
        "kit_contract": CONTRACT,
        "owner": "AI-authored environment pixel art (ZONE4-DESIGN: design and pixels by the top-tier art "
                 "director; ZONE4-WIRE: atlas export and engine wiring by the execution agent; independent "
                 "review pending)",
        "tool_version": "LibreSprite=1.3 / Aseprite-compatible",
        "license": "Original repo-specific environment art; no standalone asset reuse license; "
                   "no game/asset-pack distribution rights",
        "review_status": "prototype_fixture_unapproved",
        "provenance": {
            "origin": f"Original pixel-grid-v1 art, {what}, for Floor 1 rooms `warren` and `hoarder` "
                      "(ZONE4-DESIGN pieces packed into an atlas by scripts/author_zone4_kit.py); nothing "
                      "cropped, traced or resampled from any image; no text, logos, brands or likenesses",
            "generator": "Deterministic authoring scripts scripts/author_zone4_undercroft.py (the pieces) and "
                         "scripts/author_zone4_kit.py (the atlas and contract) written by AI agents; no "
                         "image-model raster output",
            "generated_art": True,
            "input_reference_ids": [
                "floor01-catacomb-kit/env-kit-v2 (owner-approved ENV-01 kit, 2026-11-16)",
                "assets/concept/floor-01/atlas-v1/05-hoarder-lair.png (identity reference only)",
            ],
        },
    })
    return m


def dump(obj) -> str:
    return json.dumps(obj, indent=1, ensure_ascii=False) + "\n"


def outputs() -> dict[str, str]:
    """Every file this script owns: repo-relative path -> text."""
    built = build()
    files: dict[str, str] = {}
    for name, (stem, kind, _width, _pieces, _what) in ATLASES.items():
        if kind == "tileset":
            floor = built["floor"]
            px, tiles = floor.p, floor_ids()
        else:
            px, tiles = built["atlases"][name].pixels(), None
        grid = to_grid(px)
        files[f"{stem}.grid.json"] = dump(grid)
        files[f"assets/manifests/{name}.json"] = dump(manifest(name, len(px[0]), len(px), tiles))
    files[CONTRACT] = dump(contract(built))
    return files


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", action="store_true", help="compare with the committed files, write nothing")
    args = ap.parse_args(argv)
    files = outputs()
    bad = []
    for rel, text in files.items():
        path = ROOT / rel
        if args.check:
            if not path.exists() or path.read_text(encoding="utf-8") != text:
                bad.append(rel)
        else:
            path.write_text(text, encoding="utf-8")
    if bad:
        print("differs from the committed file:", ", ".join(bad))
        return 1
    print(f"{'checked' if args.check else 'wrote'} {len(files)} files")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
