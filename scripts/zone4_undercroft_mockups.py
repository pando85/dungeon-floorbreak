#!/usr/bin/env python3
"""ZONE4-DESIGN design composites: zone 4 (The Undercroft), rooms warren and hoarder.

Composes the two rooms from the ZONE4-DESIGN grid sources
(``assets/source/props/floor01/zone4_undercroft``, rendered in memory by
``scripts/author_zone4_undercroft.py``), the exported AREA-HOARDER-01 props and the exported actor
atlases (``generated/art``: run ``bash scripts/export_assets.sh`` first), lights them with the kit's
art-preview light model (``env_kit_light.render_lit``) and writes the target frames, their squint
images next to the "before" squints, and the pieces contact sheet.

These are **design composites, not engine captures**: the layouts below are presentation data in
room coordinates (the hand-off table of ``docs/02-art/zone4-undercroft-design.md``), not room
files, and nothing here is runtime data. The HUD is copied from an engine capture of the same room
when ``--before`` points at a ``scripts/room_shots.py`` output directory.

Usage::

    python3 scripts/zone4_undercroft_mockups.py --before <room_shots out dir> [--out docs/evidence/zone4-undercroft-design]
"""
from __future__ import annotations

import argparse
import copy
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import env_kit as ek  # noqa: E402
import env_kit_light as el  # noqa: E402
import author_zone4_undercroft as z4  # noqa: E402

KIT = "assets/source/terrain/floor01/floor01_act1_kit.json"
SAMPLE = "assets/levels/floor01/corridor_abc_sample.json"
GEN = ROOT / "generated" / "art"
TILE = ek.TILE
HEIGHT = 400
ROOM_Y = 272          # layout y = room y - 272 (room floor 580 -> walking line 308)
VIEW_Y = 20           # a 640x360 view shows layout y 20..380
WALK = z4.WALK
FLOOR_BACK = z4.FLOOR_BACK
HEADER = 44

# Zone 4 light profile: dimmer and greener than zone 1, no blue gallery, no torch warmth.
SCENE_AMBIENT = [0.44, 0.53, 0.68]
ACTOR_AMBIENT = [0.88, 0.92, 0.96]
FOREGROUND_AMBIENT = [0.46, 0.50, 0.56]
ACTOR_LIGHT_SCALE = 0.5   # a bulb lifts whoever stands under it (the profile default is 0.3)


# ---------------------------------------------------------------------------
# Kit injection
# ---------------------------------------------------------------------------

def grid_image(grid: dict) -> Image.Image:
    pal = {e["key"]: tuple(int(e["rgba"][i:i + 2], 16) for i in (1, 3, 5, 7)) for e in grid["palette"]}
    w, h = grid["canvas"]
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    px = img.load()
    for y, row in enumerate(grid["frames"][0]["cels"]["body"]):
        for x, c in enumerate(row):
            if c != ".":
                px[x, y] = pal[c]
    return img


def add_atlas(kit: ek.Kit, name: str, image: Image.Image) -> None:
    kit.atlases[name] = {"image": image, "manifest": {"type": "sprite"}, "metadata": {}, "ref": {}, "grid": None}


def add_piece(kit: ek.Kit, pid: str, atlas: str, rect, role: str, lights=None) -> None:
    piece = {"id": pid, "atlas": atlas, "rect": list(rect), "role": role}
    if lights:
        piece["lights"] = copy.deepcopy(lights)
    kit.pieces[pid] = piece


def gen_frames(name: str) -> list[Image.Image]:
    meta = json.loads((GEN / f"{name}.json").read_text(encoding="utf-8"))
    frames = meta["frames"] if isinstance(meta["frames"], list) else list(meta["frames"].values())
    with Image.open(GEN / f"{name}.png") as opened:
        atlas = opened.convert("RGBA")
    out = []
    for fr in frames:
        f = fr["frame"]
        out.append(atlas.crop((f["x"], f["y"], f["x"] + f["w"], f["y"] + f["h"])))
    return out


def gen_frame(name: str, index: int) -> Image.Image:
    return gen_frames(name)[index]


# existing exported props placed as pieces: id -> (atlas, frame)
EXISTING = {
    "hoarder_bank_a": ("floor01_hoarder_bank_a", 0),
    "hoarder_post_b": ("floor01_hoarder_post_b", 0),
    "hoarder_stack_b": ("floor01_hoarder_stack_b", 0),
    "hoarder_mound_opened": ("floor01_hoarder_mound", 2),
    "hoarder_door_closed": ("floor01_hoarder_door", 0),
    "hoarder_gate_closed": ("floor01_hoarder_gate", 1),
    "hoarder_heap_a": ("floor01_hoarder_heap", 0),
    "hoarder_heap_b": ("floor01_hoarder_heap", 1),
    "hoarder_heap_c": ("floor01_hoarder_heap", 2),
    "egg_clutch": ("floor01_egg_clutch", 0),
}


def load_kit() -> ek.Kit:
    kit = ek.load_kit(KIT)
    grids = z4.build_all()
    for name, meta in z4.PIECES.items():
        atlas = f"z4_{name}"
        img = grid_image(grids[name])
        add_atlas(kit, atlas, img)
        add_piece(kit, name, atlas, [0, 0, img.width, img.height], meta["layer"], z4.LIGHTS.get(name))
    tiles_img = grid_image(grids[z4.TILESET])
    add_atlas(kit, "z4_vault_floor", tiles_img)
    for tid, rect in z4.tile_rects().items():
        fam = tid.rsplit("_", 1)[0]
        tile = {"id": tid, "atlas": "z4_vault_floor", "rect": rect, "collidable": fam != "vault_deck_back"}
        if fam == "vault_deck_front":
            tile["walk_line_y"] = 4
        kit.tiles[tid] = tile
    for pid, (atlas, frame) in EXISTING.items():
        img = gen_frame(atlas, frame)
        add_atlas(kit, f"ex_{pid}", img)
        add_piece(kit, pid, f"ex_{pid}", [0, 0, img.width, img.height], "prop")
    add_atlas(kit, "z4_blank", Image.new("RGBA", (640, 8), (0, 0, 0, 0)))
    add_piece(kit, "z4_blank_strip", "z4_blank", [0, 0, 640, 8], "parallax_far")
    return kit


# ---------------------------------------------------------------------------
# Layout construction (presentation data, room coordinates on x, layout px on y)
# ---------------------------------------------------------------------------

def base_layout(sample: dict, width: int) -> dict:
    cols = width // TILE
    coll = [[None] * cols for _ in range(25)]
    for r, fam in zip(range(18, 25), ("deck_back", "deck_front", "face_a", "face_b", "fill", "fill", "fill")):
        coll[r] = [f"vault_{fam}_{c % 8 + 1}" for c in range(cols)]
    lighting = copy.deepcopy(sample["lighting"])
    lighting["groups"]["scene"]["ambient"] = SCENE_AMBIENT
    lighting["groups"]["actors"]["ambient"] = ACTOR_AMBIENT
    lighting["groups"]["actors"]["light_scale"] = ACTOR_LIGHT_SCALE
    lighting["groups"]["foreground"]["ambient"] = FOREGROUND_AMBIENT
    lighting["bloom"]["emissive_colours"] = list(lighting["bloom"]["emissive_colours"]) + \
        [z4.RAMPS["bulb"][4], z4.RAMPS["bulb"][5]]
    lay = {"format": ek.LAYOUT_FORMAT, "pixel_size": [width, HEIGHT], "grid_size": [cols, 25],
           "lighting": lighting,
           "tile_layers": {"backwall": [[None] * cols for _ in range(25)], "collision": coll},
           "piece_layers": {"backwall_decal": [], "structure": [], "prop": [], "foreground": []},
           "parallax_layers": {"parallax_far": {"piece": "z4_blank_strip", "x_origin": 0, "y": 0},
                               "parallax_mid": {"piece": "z4_blank_strip", "x_origin": 0, "y": 0}}}
    return lay


def put(lay: dict, layer: str, piece: str, x: int, y: int) -> None:
    lay["piece_layers"][layer].append({"piece": piece, "x": int(x), "y": int(y)})


def shell(kit: ek.Kit, lay: dict, width: int) -> None:
    """What every BD-VAULT room starts from: the wall strip, the jack-arch ceiling, the conduit."""
    for x in range(0, width, 256):
        put(lay, "backwall_decal", "vault_wall", x, 72)
    for x in range(0, width, 64):
        put(lay, "structure", "vault_ceiling", x, 0)
        put(lay, "structure", "vault_conduit", x, 82)


def pier(lay: dict, x: int, worn: bool = False) -> None:
    put(lay, "structure", "vault_pier_worn" if worn else "vault_pier", x - 2, z4.SPRING)


def bay(kit: ek.Kit, lay: dict, piece: str, x0: int) -> None:
    """Place a bay piece with its opening starting at room x ``x0``."""
    h = kit.pieces[piece]["rect"][3]
    put(lay, "structure", piece, x0 - z4.FOOT, FLOOR_BACK - h)


def bulb(lay: dict, x: int, piece: str = "vault_bulb") -> None:
    put(lay, "prop", piece, x - 9, 84)


def on_floor(kit: ek.Kit, lay: dict, layer: str, piece: str, x: int, bottom: int = WALK) -> None:
    """Left edge at x, bottom opaque row on ``bottom`` (the walking line unless said otherwise)."""
    h = kit.pieces[piece]["rect"][3]
    put(lay, layer, piece, x, bottom - h)


# ---------------------------------------------------------------------------
# Rooms
# ---------------------------------------------------------------------------

def warren(kit: ek.Kit, sample: dict) -> dict:
    width = 2048
    lay = base_layout(sample, width)
    shell(kit, lay, width)
    piers = [192, 448, 704, 960, 1216, 1472, 1728, 1984]          # pier centres, 256 px pitch
    for i, c in enumerate(piers):
        pier(lay, c - 24, worn=i % 3 == 1)
    bays = [("vault_bay_a", 216), ("vault_bay_b", 472), ("vault_bay_a", 728), ("vault_bay_b", 984),
            ("vault_bay_a", 1240), ("vault_bay_burst", 1496), ("vault_bay_b", 1752)]
    for piece, x0 in bays:
        bay(kit, lay, piece, x0)
    for x, piece in ((144, "vault_bulb"), (640, "vault_bulb"), (1100, "vault_bulb_dead"), (1544, "vault_bulb"),
                     (1992, "vault_bulb")):
        bulb(lay, x, piece)
    # racks: against the infill, never behind the nest or the rats' way out
    for piece, x in (("vault_rack_a", 232), ("vault_rack_c", 284), ("vault_rack_b", 480), ("vault_rack_b", 792),
                     ("vault_rack_a", 844), ("vault_rack_c", 1000), ("vault_rack_a", 1052),
                     ("vault_rack_b", 1368), ("vault_rack_c", 1790)):
        on_floor(kit, lay, "prop", piece, x, FLOOR_BACK)
    # burrows where the rats come from (roster x 576, 640, 704)
    for piece, x in (("burrow_mouth_a", 574), ("burrow_mouth_b", 642), ("burrow_mouth_a", 760)):
        w = kit.pieces[piece]["rect"][2]
        put(lay, "prop", piece, x - w // 2, FLOOR_BACK - 18)
    # the nest: spill in front of the burst bay, the clutch fixture at room x 1600
    put(lay, "prop", "vault_nest_spill", 1600 - 88, FLOOR_BACK - 4)
    on_floor(kit, lay, "prop", "egg_clutch", 1600 - 24)
    # the two banks (sidecar statics, 64 x 48 solids)
    on_floor(kit, lay, "prop", "vault_stock_bank", 1280)
    on_floor(kit, lay, "prop", "vault_stock_bank", 1856)
    # foreground at the view edges of the two fight views
    put(lay, "foreground", "vault_fg_boxes", 384, 380 - 60)
    put(lay, "foreground", "vault_fg_trolley", 1024 - 88, 380 - 58)
    put(lay, "foreground", "vault_fg_trolley", 1280 + 20, 380 - 58)
    put(lay, "foreground", "vault_fg_boxes", 1920 - 104, 380 - 60)
    return lay


def hoarder(kit: ek.Kit, sample: dict) -> dict:
    width = 1056
    lay = base_layout(sample, width)
    shell(kit, lay, width)
    for x in (192, 448, 720, 912):
        pier(lay, x, worn=x in (448,))
    bay(kit, lay, "vault_bay_a", 240)
    bay(kit, lay, "vault_lair_mouth", 496)
    put(lay, "structure", "vault_lift_front", 768, z4.CEIL)
    on_floor(kit, lay, "prop", "vault_rack_a", 252, FLOOR_BACK)
    on_floor(kit, lay, "prop", "vault_rack_b", 392, FLOOR_BACK)
    put(lay, "prop", "vault_floor_hazard", 752, FLOOR_BACK)
    bulb(lay, 840, "vault_bulb_short")
    # AREA-HOARDER-01 props, where the game puts them
    on_floor(kit, lay, "prop", "hoarder_heap_a", 440, FLOOR_BACK + 4)
    on_floor(kit, lay, "prop", "hoarder_bank_a", 352)
    on_floor(kit, lay, "prop", "hoarder_mound_opened", 608 - 88)
    on_floor(kit, lay, "prop", "hoarder_post_b", 808)
    put(lay, "prop", "hoarder_stack_b", 752, WALK - 160)
    on_floor(kit, lay, "prop", "hoarder_door_closed", 928)
    put(lay, "foreground", "vault_fg_trolley", 24, 380 - 58)      # left edge of the start view
    put(lay, "foreground", "vault_fg_boxes", 320, 380 - 60)       # left edge of the main fight view
    return lay


# ---------------------------------------------------------------------------
# Actors (exported atlases, presentation only): bottom opaque row on the walking line
# ---------------------------------------------------------------------------

def actor_layer(layout: dict, entries: list[dict]) -> tuple[Image.Image, list]:
    width, height = layout["pixel_size"]
    image = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    boxes = []
    for e in entries:
        sprite = gen_frame(e["atlas"], e.get("frame", 0))
        if e.get("flip_h"):
            sprite = sprite.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
        bbox = sprite.getbbox()
        cx = (bbox[0] + bbox[2]) // 2
        pos = (e["x"] - cx, e.get("y", WALK) - bbox[3])
        image.alpha_composite(sprite, (int(pos[0]), int(pos[1])))
        if not e.get("no_shadow"):
            boxes.append((pos[0] + bbox[0], pos[1] + bbox[1], pos[0] + bbox[2], pos[1] + bbox[3]))
    return image, boxes


WARREN_NEST_VIEW = 1280
WARREN_NEST_ACTORS = [
    {"atlas": "donut_scale_h40", "x": 1432},
    {"atlas": "carl_book1_h52", "x": 1500},
    {"atlas": "scat-01", "x": 1556, "frame": 4, "flip_h": True},
    {"atlas": "brood-01", "x": 1668, "frame": 7, "flip_h": True},
    {"atlas": "scat-01", "x": 1760, "frame": 3, "flip_h": True},
]
WARREN_RUN_VIEW = 384
WARREN_RUN_ACTORS = [
    {"atlas": "donut_scale_h40", "x": 468},
    {"atlas": "carl_book1_h52", "x": 536},
    {"atlas": "rat_h18", "x": 596, "frame": 18, "flip_h": True},     # down
    {"atlas": "rat_h18", "x": 664, "frame": 0, "flip_h": True},      # idle
    {"atlas": "rat_h18", "x": 772, "frame": 4, "flip_h": True},      # walk
]
HOARDER_VIEW = 320
HOARDER_ACTORS = [
    {"atlas": "hoard-02", "x": 716, "frame": 7},
    {"atlas": "carl_book1_h52", "x": 852, "flip_h": True},
    {"atlas": "donut_scale_h40", "x": 900, "flip_h": True},
]


# ---------------------------------------------------------------------------
# Output helpers
# ---------------------------------------------------------------------------
HUD_RECTS = [(8, 8, 172, 56), (246, 8, 394, 24), (468, 8, 632, 56)]
HUD_ICON = (610, 330, 634, 354)


def hud_overlay(frame: Image.Image, before: Path | None, room: str) -> Image.Image:
    """Copy the HUD panels (opaque boxes) and the corner icon from an engine capture of the room."""
    if before is None or not (before / room / "fight.png").is_file():
        return frame
    with Image.open(before / room / "fight.png") as opened:
        cap = opened.convert("RGB")
    out = frame.copy()
    for rect in HUD_RECTS:
        out.paste(cap.crop(rect), rect[:2])
    icon = cap.crop(HUD_ICON)
    mask = icon.convert("L").point(lambda v: 255 if v > 60 else 0)
    out.paste(icon, HUD_ICON[:2], mask)
    return out


def squint(img: Image.Image) -> Image.Image:
    """The squint test of the art process: 80x45 grayscale (box filter) shown at 8x."""
    small = img.convert("RGB").convert("L").resize((80, 45), Image.Resampling.BOX)
    return small.resize((640, 360), Image.Resampling.NEAREST)


def header(img: Image.Image, text: str) -> Image.Image:
    out = Image.new("RGB", (img.width, img.height + HEADER), (16, 14, 20))
    out.paste(img, (0, HEADER))
    d = ImageDraw.Draw(out)
    d.text((10, 8), "DESIGN COMPOSITE, NOT AN ENGINE CAPTURE (ZONE4-DESIGN keys, art-preview light model)",
           fill=(236, 200, 120))
    d.text((10, 24), text, fill=(226, 214, 200))
    return out


def render_view(kit: ek.Kit, layout: dict, view_x: int, actors: list[dict], before: Path | None,
                room: str) -> tuple[Image.Image, list[dict]]:
    layer, boxes = actor_layer(layout, actors)
    img = el.render_lit(kit, layout, [view_x, VIEW_Y, 640, 360], 1, layer, boxes=boxes)
    return hud_overlay(img, before, room), value_checks(img, layout, view_x, actors)


def value_checks(img: Image.Image, layout: dict, view_x: int, actors: list[dict]) -> list[dict]:
    """Per actor, by its real mask: mean luma of its pixels against the mean luma of everything that
    is not an actor within 32 px of its box (the art process's advisory S1 number, 25 as a first
    mark). Rec. 709 weights on encoded sRGB, like scripts/room_shots.py."""
    lum = img.convert("RGB").convert("L", (0.2126, 0.7152, 0.0722, 0))
    all_layer, _ = actor_layer(layout, actors)
    any_mask = all_layer.crop((view_x, VIEW_Y, view_x + 640, VIEW_Y + 360)).getchannel("A")
    out = []
    for e in actors:
        one, boxes = actor_layer(layout, [dict(e, no_shadow=False)])
        mask = one.crop((view_x, VIEW_Y, view_x + 640, VIEW_Y + 360)).getchannel("A")
        x0, y0, x1, y1 = boxes[0]
        x0, x1, y0, y1 = x0 - view_x, x1 - view_x, y0 - VIEW_Y, y1 - VIEW_Y
        inside, ring = [], []
        for y in range(max(0, y0 - 32), min(360, y1 + 32)):
            for x in range(max(0, x0 - 32), min(640, x1 + 32)):
                if mask.getpixel((x, y)):
                    inside.append(lum.getpixel((x, y)))
                elif not any_mask.getpixel((x, y)):
                    ring.append(lum.getpixel((x, y)))
        a, r = sum(inside) / max(1, len(inside)), sum(ring) / max(1, len(ring))
        out.append({"actor": e["atlas"], "room_x": e["x"], "frame": e.get("frame", 0),
                    "actor_luma": round(a, 1), "surround_luma": round(r, 1), "delta": round(a - r, 1)})
    return out


def squint_pair(target: Image.Image, before: Path | None, room: str, label: str) -> Image.Image:
    cells = []
    if before is not None and (before / room / "fight.png").is_file():
        with Image.open(before / room / "fight.png") as opened:
            cells.append(("before: engine capture, " + room, squint(opened)))
    cells.append((label, squint(target)))
    out = Image.new("RGB", (len(cells) * 648 + 8, 360 + 28), (16, 14, 20))
    d = ImageDraw.Draw(out)
    for i, (text, img) in enumerate(cells):
        out.paste(img.convert("RGB"), (8 + i * 648, 24))
        d.text((10 + i * 648, 6), text + " (80x45 grayscale at 8x)", fill=(226, 214, 200))
    return out


def contact_sheet() -> Image.Image:
    """Every grid at 2x on a mid-dark ground with its name, canvas and pivot (red dot)."""
    names = sorted(p.name[:-len(".grid.json")] for p in z4.OUT_DIR.glob("*.grid.json"))
    grids = {n: ek.load_json(z4.OUT_DIR / f"{n}.grid.json") for n in names}
    k, pad, label, width = 2, 12, 26, 1720
    cells = []
    x = y = pad
    row_h = 0
    for n in sorted(names, key=lambda n: (-grids[n]["canvas"][1], n)):
        w, h = grids[n]["canvas"]
        cw, ch = max(w * k, 150), h * k + label
        if x + cw + pad > width:
            x, y, row_h = pad, y + row_h + pad, 0
        cells.append((n, x, y))
        x += cw + pad
        row_h = max(row_h, ch)
    sheet = Image.new("RGB", (width, y + row_h + pad), (52, 50, 58))
    d = ImageDraw.Draw(sheet)
    for n, cx, cy in cells:
        g = grids[n]
        img = grid_image(g).resize((g["canvas"][0] * k, g["canvas"][1] * k), Image.Resampling.NEAREST)
        sheet.paste(img, (cx, cy + label), img)
        px, py = g["pivot"]
        d.rectangle([cx + px * k, cy + label + py * k, cx + px * k + 1, cy + label + py * k + 1],
                    fill=(230, 40, 40))
        d.text((cx, cy + 2), n, fill=(236, 228, 214))
        d.text((cx, cy + 13), f"{g['canvas'][0]}x{g['canvas'][1]} pivot {px},{py}", fill=(170, 166, 176))
    return header(sheet, "ZONE4-DESIGN grid sources at 2x, unlit (red dot: pivot)")


def placements(kit: ek.Kit, rooms: dict) -> dict:
    """The hand-off table: every placement of each room in room coordinates (x right, y down, the
    room's own y: layout y + 272), top-left corner, with the piece's size, layer and lights."""
    out: dict = {"format": "zone4-design-placements-v1",
                 "note": "Presentation data of the design composites. x, y: top-left corner in room px "
                         "(room y = layout y + 272; walking line 580, floor back line 560, ceiling underside "
                         "352). 'existing' marks exported art that is already in the game.",
                 "light_profile": {"scene_ambient": SCENE_AMBIENT, "actors_ambient": ACTOR_AMBIENT,
                                   "actors_light_scale": ACTOR_LIGHT_SCALE,
                                   "foreground_ambient": FOREGROUND_AMBIENT,
                                   "emissive_colours_added": [z4.RAMPS["bulb"][4], z4.RAMPS["bulb"][5]]},
                 "piece_lights": z4.LIGHTS, "floor_tiles": z4.tile_rects(), "rooms": {}}
    for room, lay in rooms.items():
        rows = []
        for layer, items in lay["piece_layers"].items():
            for item in items:
                rect = kit.pieces[item["piece"]]["rect"]
                rows.append({"piece": item["piece"], "layer": layer, "x": item["x"], "y": item["y"] + ROOM_Y,
                             "w": rect[2], "h": rect[3], "existing": item["piece"] in EXISTING})
        out["rooms"][room] = rows
    return out


def save(img: Image.Image, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    img.convert("RGB").save(path, format="PNG", optimize=True)
    print(path.relative_to(ROOT) if path.is_relative_to(ROOT) else path)


VIEWS = [
    ("warren", "zone4_warren_nest", WARREN_NEST_VIEW, WARREN_NEST_ACTORS,
     "The Warren, main fight view (the nest pit, room x 1280..1920)"),
    ("warren", "zone4_warren_run", WARREN_RUN_VIEW, WARREN_RUN_ACTORS,
     "The Warren, the rat run (room x 384..1024)"),
    ("hoarder", "zone4_hoarder_lair", HOARDER_VIEW, HOARDER_ACTORS,
     "The Hoarder, main fight view (room x 320..960)"),
]


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", default="docs/evidence/zone4-undercroft-design")
    ap.add_argument("--before", default=None, help="a scripts/room_shots.py output directory (HUD, before squints)")
    ap.add_argument("--only", default=None, help="render only views whose stem contains this text")
    ap.add_argument("--no-actors", action="store_true")
    args = ap.parse_args(argv)
    out = Path(args.out)
    out = out if out.is_absolute() else ROOT / out
    before = Path(args.before) if args.before else None
    kit = load_kit()
    sample = ek.load_json(SAMPLE)
    rooms = {"warren": warren(kit, sample), "hoarder": hoarder(kit, sample)}
    report: dict = {"format": "zone4-design-value-checks-v1",
                    "note": "Design composites lit by the art-preview light model, not engine captures. Actor "
                            "luma against the non-actor pixels within 32 px of its box, by sprite mask."}
    for room, stem, view_x, actors, title in VIEWS:
        if args.only and args.only not in stem:
            continue
        img, checks = render_view(kit, rooms[room], view_x, [] if args.no_actors else actors, before, room)
        report[stem] = checks
        save(img, out / f"{stem}_640x360.png")
        save(header(img.resize((1280, 720), Image.Resampling.NEAREST), f"{title}: native 640x360, nearest 2x"),
             out / f"{stem}_2x.png")
        save(squint_pair(img, before, room, "target: design composite"), out / f"{stem}_squint_pair.png")
    if not args.only:
        if z4.OUT_DIR.is_dir():
            save(contact_sheet(), out / "pieces_contact_2x.png")
        (out / "value_checks.json").write_text(json.dumps(report, indent=1) + "\n", encoding="utf-8")
        (out / "placements.json").write_text(json.dumps(placements(kit, rooms), indent=1) + "\n", encoding="utf-8")
        if before is not None:
            for room in rooms:
                for still in ("start", "fight"):
                    src = before / room / f"{still}.png"
                    if src.is_file():
                        with Image.open(src) as opened:
                            save(opened.convert("RGB"), out / f"before_{room}_{still}_640x360.png")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
