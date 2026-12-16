#!/usr/bin/env python3
"""Authoring record for TARGET-FRAME-01: the Dry Baths kit of Floor 01 room `hazards`.

Writes, deterministically:

* the editable ``pixel-grid-v1`` atlas sources (``assets/source/terrain/floor01/baths_*.grid.json``
  and ``assets/source/props/floor01/baths_*.grid.json``),
* their manifests (``assets/manifests/floor01_baths_*.json``),
* the kit contract ``assets/source/terrain/floor01/floor01_baths_kit.json``: tiles, pieces, the
  ``room_dressing`` block of the room and its ``room_backdrop`` block (the whole backwall grid, the skin
  of the collision tile layer, the parallax strip and the lighting profile; ``src/room_backdrop.rs``).

The design page is ``docs/02-art/target-frame-dry-baths.md``. Every pixel is drawn here from named
palette colours (the ``floor01-catacomb-v2`` ramps plus the ramps this room adds, ``NEW_RAMPS``);
nothing is traced, cropped or resampled from any image. The pictures were tuned by eye on captures
of the running game (``scripts/room_shots.py hazards``), not on previews of the atlases.

    python3 scripts/author_baths_kit.py            # write everything
    python3 scripts/author_baths_kit.py --check    # rebuild in memory, compare with the committed files
"""
from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import author_floor01_kit as kit  # noqa: E402  (ramps, grid keys, the palette id)
from author_zone_design_a import Canvas, clean, hn  # noqa: E402  (the grid canvas of ZONE-DESIGN-A)

CONTRACT = "assets/source/terrain/floor01/floor01_baths_kit.json"
BASE_CONTRACT = "assets/source/terrain/floor01/floor01_opening_kit.json"
ROOM = "hazards"
T = 16

# ---------------------------------------------------------------------------
# Palette. Index 0 is the darkest step of a ramp.
# ---------------------------------------------------------------------------
NEW_RAMPS = {
    # ZONE-DESIGN-A's two requested ramps, adopted here.
    "tile": ["#4a4d48", "#7b7e74", "#a9aa9c", "#c9c8b6", "#e2dfcb", "#f6f0dc"],
    "tile_green": ["#12241d", "#1d3d30", "#2a5a44", "#3f7d5c", "#74b08c"],
    # TARGET-FRAME-01: half steps of the cream glaze, so the tile field can fall into shadow toward the
    # ceiling in soft bands (index i lies between tile i and tile i + 1).
    "tile_mid": ["#62655e", "#92958a", "#b9b9a9"],
    # TARGET-FRAME-01: the wainscot behind the lane, a pale lilac-grey marble: no green and no navy in it,
    # and a mid-light value, so the green enemies, the dark jacket and the white cat all separate from it.
    "marble": ["#3e3a44", "#5f5a66", "#827c88", "#a39da6", "#c1bbc0", "#dcd6d6"],
    # TARGET-FRAME-01: lamp glass (a cold white the bloom pass picks up).
    "glass": ["#8fb8b0", "#cfe8e0", "#f4fffb"],
}
RAMPS = dict(kit.RAMPS)
RAMPS.update(NEW_RAMPS)
RAMP_ORDER = list(RAMPS)


def C(ramp: str, i: int) -> str:
    n = len(RAMPS[ramp])
    return kit.colour_name(ramp, max(0, min(n - 1, int(i))))


def hexa(name: str) -> str:
    ramp, idx = name.rsplit("_", 1)
    return RAMPS[ramp][int(idx)] + "ff"


def to_grid(cv: Canvas, tag: str) -> dict:
    used = sorted({c for row in cv.p for c in row if c},
                  key=lambda n: (RAMP_ORDER.index(n.rsplit("_", 1)[0]), n))
    assert len(used) <= kit.MAX_ATLAS_COLOURS, (tag, len(used))
    keys = {name: kit.GRID_KEYS[i] for i, name in enumerate(used)}
    rows = ["".join(keys[c] if c else "." for c in row) for row in cv.p]
    return {
        "format": "pixel-grid-v1",
        "canvas": [cv.w, cv.h],
        "pivot": [0, 0],
        "palette": [{"key": keys[n], "name": n, "rgba": hexa(n)} for n in used],
        "layers": ["main"],
        "frames": [{"duration_ms": 100, "cels": {"main": rows}}],
        "tags": [],
    }


def art(cv: Canvas, x0: int, y0: int, rows: list[str], key: dict[str, str]) -> None:
    """Blit a hand-drawn character picture: `key` maps a character to a colour name, ' ' and '.' skip."""
    for dy, row in enumerate(rows):
        for dx, ch in enumerate(row):
            if ch not in " .":
                cv.put(x0 + dx, y0 + dy, key[ch])


# ---------------------------------------------------------------------------
# The room (layout px). The composer's grid of `hazards`: 72 x 42 cells, deck front row 36.
# ---------------------------------------------------------------------------
COLS, ROWS, FR = 72, 42, 36
WALK = 580                     # the walking line
BACK = 560                     # the deck's back edge (the wall's foot)
CEIL = 352                     # the underside of the lane ceiling slab
ROW_CEIL = CEIL // T - 1       # row 21 holds the slab (y 336..352)
ROW_WALL0 = CEIL // T          # row 22: the first wall row
ROW_WALL1 = BACK // T - 1      # row 34: the last wall row
WALL_ROWS = ROW_WALL1 - ROW_WALL0 + 1   # 13 rows, 208 px
ENTRY_COLS = (1, 4)            # the brick entry (columns 1..4 keep the catacomb brick)
EXIT_COLS = (67, 70)           # the brick end around the exit gate

# ---------------------------------------------------------------------------
# Wall: one 128 x 208 swatch (8 columns x 13 rows), cut into backwall tiles.
#   y   0..  8  bottle-green bullnose cap under the ceiling
#   y   8..120  cream glazed tile, 8 px, in the lamp's shadow at the top
#   y 120..128  bottle-green dado rail (the arch of the niche springs from it)
#   y 128..200  grey-violet marble wainscot slabs, 32 px wide: the calm band behind the lane
#   y 200..208  the skirting
# ---------------------------------------------------------------------------
SW_W, SW_H = 128, WALL_ROWS * T
RAIL_Y = 120
SLAB_Y = 128
SKIRT_Y = 200


def bullnose(cv: Canvas, x0: int, x1: int, y: int, joints: int = 16, phase: int = 0) -> None:
    """An 8 px bottle-green bullnose course from x0 to x1 (exclusive), top at y."""
    tones = [1, 2, 3, 4, 3, 3, 2, 1]
    for dy, t in enumerate(tones):
        for x in range(x0, x1):
            cv.put(x, y + dy, C("tile_green", t))
    for x in range(x0, x1):
        if (x + phase) % joints == joints - 1:
            for dy in range(1, 7):
                cv.put(x, y + dy, C("tile_green", 1))


# The cream glaze from shadow to light, in half steps: (face, grout).
GLAZE = [("tile_mid_00", "tile_00"), ("tile_01", "tile_mid_00"), ("tile_mid_01", "tile_01"),
         ("tile_02", "tile_mid_01"), ("tile_mid_02", "tile_02"), ("tile_03", "tile_mid_02"),
         ("tile_04", "tile_03"), ("tile_05", "tile_04")]


def cream_tiles(cv: Canvas, x0: int, y0: int, w: int, h: int, tone, seed: int,
                ox: int = 0, oy: int = 0) -> None:
    """8 px cream glazed tiles. `tone` is an index into GLAZE, or a function of the tile row that returns
    one. The grout is half a step under the face, never dark (a dark grout at this pitch reads as a
    grille), and only a few tiles differ from their row, by half a step (an even wall, not a checker)."""
    for y in range(y0, y0 + h):
        for x in range(x0, x0 + w):
            gx, gy = (x + ox) % 8, (y + oy) % 8
            tx, ty = (x + ox) // 8, (y + oy) // 8
            t = tone(ty) if callable(tone) else tone
            r = hn(tx, ty, seed)
            if r < 0.035:
                t += 1
            elif r > 0.975:
                t -= 1
            t = max(0, min(len(GLAZE) - 1, t))
            face, grout = GLAZE[t]
            cv.put(x, y, grout if gx == 7 or gy == 7 else face)


def marble(cv: Canvas, x0: int, y0: int, w: int, h: int, seed: int, tide_y: int | None,
           slab_w: int = 32, phase: int = 0) -> None:
    """The wainscot: pale marble slabs, `slab_w` wide. Above the old water line (`tide_y`) the stone
    keeps its own tone; under it a chalk film has bleached it a step lighter. One faint vein per slab
    and a thin joint: calm on purpose, this is what the actors stand in front of."""
    for y in range(y0, y0 + h):
        for x in range(x0, x0 + w):
            under = tide_y is not None and y > tide_y
            cv.put(x, y, C("marble", 4 if under else 3))
    slab0 = (x0 + phase) // slab_w
    slab1 = (x0 + w - 1 + phase) // slab_w
    for slab in range(slab0, slab1 + 1):
        sx = slab * slab_w - phase
        vx = sx + 6 + int(hn(seed, slab, 15) * (slab_w - 14))
        for y in range(y0 + 2, y0 + h - 1):
            if hn(seed + slab, y, 16) < 0.3:
                vx += 1 if hn(seed + slab, y, 17) < 0.5 else -1
            vx = max(sx + 3, min(sx + slab_w - 4, vx))
            if hn(seed + slab, y // 8, 18) < 0.45 and x0 <= vx < x0 + w:
                under = tide_y is not None and y > tide_y
                cv.put(vx, y, C("marble", 3 if under else 2))
        for y in range(y0, y0 + h):
            if x0 <= sx + slab_w - 1 < x0 + w:
                cv.put(sx + slab_w - 1, y, C("marble", 2))
            if x0 <= sx < x0 + w:
                under = tide_y is not None and y > tide_y
                cv.put(sx, y, C("marble", 5 if under else 4))
    if tide_y is None:
        return
    # The old water line: a limescale crust, a faint brown ring under it, a few dry runs.
    for x in range(x0, x0 + w):
        wob = 1 if hn((x + phase) // 7, 0, 21) < 0.35 else 0
        if hn(x + phase, 1, 22) < 0.9:
            cv.put(x, tide_y - 1 + wob, C("marble", 5))
        cv.put(x, tide_y + wob, C("tile", 5) if hn(x + phase, 2, 23) < 0.6 else C("marble", 5))
        if hn(x + phase, 3, 24) < 0.75:
            cv.put(x, tide_y + 1 + wob, C("marble", 2) if hn(x + phase, 5, 26) < 0.6 else C("iron", 5))
        if hn((x + phase) // 2, 4, 25) < 0.07:
            for d in range(3 + int(hn(x + phase, 6, 27) * 12)):
                cv.put(x, tide_y + 2 + wob + d, C("marble", 5))


def field_tone(ty: int) -> int:
    """The tile field's baked light, by tile row from the cap down: the lamps are shaded, so the wall
    falls into shadow toward the ceiling and the lane keeps the light."""
    return [0, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5][max(0, min(13, ty))]


TIDE_Y = SLAB_Y + 9            # the old water line on the wainscot: layout y 489, above every head


def wall_swatch() -> Canvas:
    cv = Canvas(SW_W, SW_H)
    bullnose(cv, 0, SW_W, 0)
    cream_tiles(cv, 0, 8, SW_W, RAIL_Y - 8, lambda ty: field_tone(ty - 1), 5)
    for x in range(SW_W):
        cv.put(x, 8, C("tile", 0))          # the cap's cast shadow
    bullnose(cv, 0, SW_W, RAIL_Y)
    marble(cv, 0, SLAB_Y, SW_W, SKIRT_Y - SLAB_Y, 40, TIDE_Y)
    for x in range(SW_W):
        cv.put(x, SLAB_Y, C("marble", 1))   # the rail's cast shadow
        cv.put(x, SLAB_Y + 1, C("marble", 2))
    # Skirting: a darker, plain course with a lit top arris.
    for y in range(SKIRT_Y, SW_H):
        for x in range(SW_W):
            cv.put(x, y, C("marble", 3))
    for x in range(SW_W):
        cv.put(x, SKIRT_Y, C("marble", 5))
        cv.put(x, SKIRT_Y + 1, C("marble", 4))
        cv.put(x, SW_H - 1, C("marble", 1))
        if x % 64 == 63:
            for y in range(SKIRT_Y + 1, SW_H - 1):
                cv.put(x, y, C("marble", 2))
    return cv


SHADE_ORDER = ["tile_00", "tile_mid_00", "tile_01", "tile_mid_01", "tile_02", "tile_mid_02", "tile_03",
               "tile_04", "tile_05"]


def shade(name: str, steps: int = 1) -> str:
    """The colour `steps` down its ramp (the cream glaze runs through its half steps)."""
    if name in SHADE_ORDER:
        return SHADE_ORDER[max(0, SHADE_ORDER.index(name) - steps)]
    ramp, idx = name.rsplit("_", 1)
    return C(ramp, int(idx) - steps)


_WALL: Canvas | None = None
WALL_X0 = 64                    # layout x of the swatch's column 0 (room column 4)


def wall_at(x: int, y: int) -> str:
    """The wall's colour at layout (x, y), for pieces that continue the wall inside their own rect."""
    global _WALL
    if _WALL is None:
        _WALL = wall_swatch()
    return _WALL.p[y - CEIL][(x - WALL_X0) % SW_W]


# ---------------------------------------------------------------------------
# Floor: one 64 x 96 swatch (4 columns x 6 rows), cut into collision tiles.
#   y  0..24  the pool surround: pale stone flags in three courses (the deck's top surface)
#   y 24..32  the coping: a bullnosed stone edge
#   y 32..40  the scum gutter: a bottle-green course
#   y 40..96  the drained pool's wall: cream tile going down into the dark, an old tide line
# ---------------------------------------------------------------------------
FL_W, FL_H = 64, 96
FLOOR_FAMILIES = ["deck_back", "deck_front", "face_a", "face_b", "fill_1", "fill_2"]


def floor_swatch() -> Canvas:
    cv = Canvas(FL_W, FL_H)
    # The surround: three courses of flags, deeper toward the viewer, joints staggered.
    courses = [(0, 6, 2, 0), (6, 14, 2, 8), (14, 24, 3, 0)]
    for y0, y1, tone, stagger in courses:
        for y in range(y0, y1):
            for x in range(FL_W):
                slab = (x + stagger) // 16
                t = tone
                if hn(slab, y0, 71) < 0.3:
                    t = tone + 1 if tone < 3 else tone - 1
                c = C("tile", t)
                if y == y1 - 1 or (x + stagger) % 16 == 15:
                    c = C("tile", 1)
                cv.put(x, y, c)
    for x in range(FL_W):
        cv.put(x, 0, C("tile", 0))          # the skirting's contact shadow
        cv.put(x, 1, C("tile", 1))
    # The coping (y 24..32): the brightest line of the floor, a rounded nose, a dark underside.
    tones = [5, 4, 4, 3, 3, 2, 1, 0]
    for dy, t in enumerate(tones):
        for x in range(FL_W):
            cv.put(x, 24 + dy, C("tile", t))
    for x in range(FL_W):
        if x % 32 == 31:
            for dy in range(1, 7):
                cv.put(x, 24 + dy, C("tile", 1))
    # The gutter course (y 32..40).
    tones = [0, 1, 2, 3, 2, 2, 1, 0]
    for dy, t in enumerate(tones):
        for x in range(FL_W):
            cv.put(x, 32 + dy, C("tile_green", t))
    for x in range(FL_W):
        if x % 16 == 7:
            for dy in range(1, 7):
                cv.put(x, 32 + dy, C("tile_green", 0))
    # The pool wall (y 40..96): seven rows of 8 px tile, each row a step darker.
    faces = [("tile", 2), ("tile", 2), ("tile", 1), ("tile", 1), ("tile", 0), ("gal", 2), ("gal", 1)]
    grouts = [("tile", 1), ("tile", 1), ("tile", 0), ("tile", 0), ("gal", 2), ("gal", 1), ("gal", 0)]
    for i, (face, grout) in enumerate(zip(faces, grouts)):
        for y in range(40 + i * 8, 48 + i * 8):
            for x in range(FL_W):
                g = x % 8 == 7 or y % 8 == 7
                cv.put(x, y, C(*grout) if g else C(*face))
    # The tide line: old limescale just under the gutter, a brown ring below it, dry runs.
    for x in range(FL_W):
        wob = 1 if hn(x // 5, 0, 81) < 0.4 else 0
        cv.put(x, 49 + wob, C("tile", 4))
        if hn(x, 1, 82) < 0.7:
            cv.put(x, 50 + wob, C("tile", 3))
        cv.put(x, 51 + wob, C("iron", 4) if hn(x, 2, 83) < 0.8 else C("tile", 1))
        if hn(x // 3, 3, 84) < 0.16:
            for d in range(2 + int(hn(x, 4, 85) * 9)):
                if x % 8 != 7:
                    cv.put(x, 52 + wob + d, C("tile", 3) if d < 2 else C("tile", 2))
    return cv


def shelf_tiles() -> Canvas:
    """The two shelf platforms: a pale stone slab on the wall (left end, four middles, right end).
    The top 4 px are its top face, the 12 px below its front (the collider)."""
    cv = Canvas(6 * T, T)
    for i in range(6):
        x0 = i * T
        for x in range(x0, x0 + T):
            for y, t in enumerate([4, 4, 5, 5, 5, 4, 4, 4, 3, 3, 3, 3, 3, 2, 2, 1]):
                cv.put(x, y, C("tile", t))
            if hn(x // 3, i, 91) < 0.25:
                cv.put(x, 8 + int(hn(x, i, 92) * 3), C("tile", 2))
        if i == 0:
            for y in range(T):
                cv.put(x0, y, C("tile", 1) if y > 1 else C("tile", 3))
                cv.put(x0 + 1, y, C("tile", 5) if 2 <= y < 12 else cv.get(x0 + 1, y))
        if i == 5:
            for y in range(T):
                cv.put(x0 + T - 1, y, C("tile", 0) if y > 1 else C("tile", 2))
                cv.put(x0 + T - 2, y, C("tile", 2) if 4 <= y < 13 else cv.get(x0 + T - 2, y))
    return cv


# ---------------------------------------------------------------------------
# Pieces
# ---------------------------------------------------------------------------

def p_ceiling() -> Canvas:
    """The lane ceiling slab's drawn underside, 64 x 16: dark plaster, a moulded lower edge."""
    cv = Canvas(64, 16)
    for y in range(16):
        for x in range(64):
            cv.put(x, y, C("gal", 1) if y < 11 else C("gal", 2))
    for x in range(64):
        cv.put(x, 11, C("gal", 0))
        cv.put(x, 14, C("gal", 3))
        cv.put(x, 15, C("gal", 0))
    return cv


LAMP = [
    "..........iIi...........",
    "..........iIi...........",
    "...........I............",
    "...........I............",
    "...........I............",
    "...........I............",
    "...........I............",
    "...........I............",
    "...........I............",
    "...........I............",
    "...........I............",
    "...........I............",
    "...........I............",
    "...........I............",
    "...........I............",
    "...........I............",
    "..........iIi...........",
    "..........dGd...........",
    ".........dgGgd..........",
    "........dggGGgd.........",
    ".......dgggGGggd........",
    "......dggggGHgggd.......",
    ".....dgggggGHHgggd......",
    "....dggggggGGHHgggd.....",
    "...dgggggggGGGHHgggd....",
    "..dddddddddddddddddddd..",
    "....wwWWWWWWWWWWWWww....",
    ".....wWWWWWWWWWWWWw.....",
    ".......wwWWWWWWww.......",
]
LAMP_KEY = {"i": "iron_02", "I": "iron_04", "d": "tile_green_00", "g": "tile_green_02",
            "G": "tile_green_03", "H": "tile_green_04", "w": "glass_01", "W": "glass_02"}


def p_lamp() -> Canvas:
    cv = Canvas(24, len(LAMP))
    art(cv, 0, 0, LAMP, LAMP_KEY)
    return cv


def p_soffit() -> Canvas:
    """The tiled downstand over pocket C (the ceiling solid of the second Rot track), 80 x 144: the wall
    stepping forward. Its face is the wall's own tile half a step lighter (it is nearer the lamp), its
    right return catches the lamp, its foot is a bullnose with a dark underside."""
    cv = Canvas(80, 144)
    cream_tiles(cv, 0, 0, 80, 136, lambda ty: min(7, field_tone(ty) + 1), 9)
    bullnose(cv, 0, 80, 0)
    bullnose(cv, 0, 80, 128)
    for y in range(8, 128):
        cv.put(0, y, "tile_mid_00")
        cv.put(1, y, shade(cv.get(1, y)))
        for dx, c in ((76, "tile_01"), (77, "tile_04"), (78, "tile_05"), (79, "tile_04")):
            cv.put(dx, y, c if y % 8 != 7 else "tile_02")
    for x in range(80):
        for dy, name in enumerate(["tile_green_00", "gal_01", "gal_00", "gal_00", "gal_00", "gal_00",
                                   "gal_00", "gal_00"]):
            cv.put(x, 136 + dy, name)
    # What the downstand is: the casing of a vent duct. An iron louvre near its top says so.
    gx, gy, gw, gh = 28, 40, 24, 17
    for y in range(gy, gy + gh):
        for x in range(gx, gx + gw):
            edge = x in (gx, gx + gw - 1) or y in (gy, gy + gh - 1)
            slat = (y - gy) % 4
            cv.put(x, y, "iron_03" if edge else ("iron_05" if slat == 1 else ("iron_03" if slat == 2 else "iron_02")))
    for x in range(gx, gx + gw):
        cv.put(x, gy + gh, shade(cv.get(x, gy + gh)))        # the louvre's shadow on the tile
    return cv


SOFFIT = (744, 352, 80, 144)                      # the sidecar's ceiling solid (layout px)


def p_soffit_shadow() -> Canvas:
    """The downstand's shadow on the wall to its left (the lamp hangs to its right): 14 x 152, the
    wall's own colours one and two steps down, a dithered edge."""
    x0 = SOFFIT[0] - 14
    cv = Canvas(14, 152)
    for y in range(152):
        for x in range(14):
            reach = 14 if y < 144 else 14 - (y - 144) * 2
            if 14 - x > reach:
                continue
            if x < 4 and (x + y) % 2:
                continue
            cv.put(x, y, shade(wall_at(x0 + x, CEIL + y), 2 if x >= 9 else 1))
    return cv


def p_bracket(flip: bool) -> Canvas:
    """An iron shelf bracket, 12 x 14, under a shelf end."""
    rows = [
        "IIIIIIIIIIII",
        "iIiiiiiiiiI.",
        "iI.......I..",
        "iI......I...",
        "iI.....I....",
        "iI....I.....",
        "iI...I......",
        "iI..I.......",
        "iI.I........",
        "iII.........",
        "iI..........",
        "iI..........",
        "iI..........",
        "ii..........",
    ]
    cv = Canvas(12, len(rows))
    art(cv, 0, 0, rows, {"i": "iron_01", "I": "iron_03"})
    return cv.mirrored() if flip else cv


def p_grate() -> Canvas:
    """A floor gully on the surround, 28 x 6: an iron grate in a stone frame."""
    rows = [
        ".ssssssssssssssssssssssssss.",
        "sSiIiIiIiIiIiIiIiIiIiIiIiISs",
        "sSiIiIiIiIiIiIiIiIiIiIiIiISs",
        "sSiIiIiIiIiIiIiIiIiIiIiIiISs",
        "sSSSSSSSSSSSSSSSSSSSSSSSSSSs",
        ".ssssssssssssssssssssssssss.",
    ]
    cv = Canvas(28, len(rows))
    art(cv, 0, 0, rows, {"s": "tile_01", "S": "tile_03", "i": "iron_00", "I": "iron_03"})
    return cv


NICHE = (272, 400, 160, 160)     # the landmark's rect (layout px): whole cells, columns 17..26
NICHE_SILL = 512                 # the sill's top: above every standing head, so the lane band stays calm
FAR_Y = 400                      # the far strip's top (layout y)
FAR_W, FAR_H = 384, 112


def p_niche() -> Canvas:
    """The landmark, `bath_pool_niche`: a round-headed opening in the bath hall's wall, a bottle-green
    bullnose surround springing from the dado rail, a stone sill on the wainscot. Through it: the drained
    pool hall (the far strip). The piece continues the wall inside its rect and is opaque everywhere but
    the opening; under the sill it is nothing but wainscot, because that is where the fight stands."""
    x0, y0, w, h = NICHE
    cv = Canvas(w, h)
    for y in range(h):
        for x in range(w):
            cv.put(x, y, wall_at(x0 + x, y0 + y))
    cx = w // 2
    spring = CEIL + RAIL_Y - y0          # the arch springs from the rail's top
    sill = NICHE_SILL - y0
    r_in, r_out = 56, 64

    def dist(x: int, y: int) -> float:
        """The radius of the arch (or the half width of the jambs) through (x, y)."""
        if y >= spring:
            return abs(x + 0.5 - cx)
        return math.hypot(x + 0.5 - cx, y + 0.5 - spring)

    for y in range(sill):
        for x in range(w):
            d = dist(x, y)
            if d < r_in:
                # The arch's underside, seen from below: a band of shadowed tile inside the opening.
                if y < spring + 6 and math.hypot(x + 0.5 - cx, y + 0.5 - (spring + 6)) >= r_in:
                    edge = math.hypot(x + 0.5 - cx, y + 0.5 - (spring + 6)) - r_in
                    cv.p[y][x] = "tile_00" if edge < 1 else "tile_mid_00"
                else:
                    cv.p[y][x] = None
            elif d < r_out:
                k = d - r_in
                lit = y < spring and x < cx + 20
                if k < 1:
                    c = "tile_green_01"
                elif k < 2.5:
                    c = "tile_green_03"
                elif k < 4.2:
                    c = "tile_green_04" if lit else "tile_green_03"
                elif k < 5.2:
                    c = "tile_green_04"
                elif k < 7:
                    c = "tile_green_03"
                else:
                    c = "tile_green_02"
                # Joints: across the jambs every 8 px, radial on the arch.
                if y >= spring:
                    if (y - spring) % 8 == 7 and 1 <= k < 7:
                        c = "tile_green_02"
                else:
                    ang = math.degrees(math.atan2(spring - y - 0.5, x + 0.5 - cx))
                    if abs((ang + 7.5) % 15 - 7.5) < 0.9 and 1 <= k < 7:
                        c = "tile_green_02"
                cv.p[y][x] = c
    # The sill: a pale stone slab, its top seen from above, a nose, a shadow on the wainscot.
    for x in range(cx - r_in, cx + r_in):
        for dy, c in enumerate(["tile_01", "tile_02", "tile_mid_02", "tile_03"]):
            cv.p[sill - 8 + dy][x] = c
    for x in range(cx - r_out - 2, cx + r_out + 2):
        cv.p[sill - 4][x] = "tile_04"
        cv.p[sill - 3][x] = "tile_03"
        cv.p[sill - 2][x] = "tile_mid_02"
        cv.p[sill - 1][x] = "tile_01"
        cv.p[sill][x] = "marble_01"
        cv.p[sill + 1][x] = "marble_02"
        if (x + 3) % 4 < 2:
            cv.p[sill + 2][x] = "marble_03"
    return cv


def p_far() -> Canvas:
    """`bath_hall_far`, the room's far layer (parallax 0.35), seen only through the niche: the drained
    main pool, looked into from above its edge. Top to bottom: the far wall of the hall with a row of dark
    lunettes, the far coping, the gutter band, the empty basin's wall with two old water rings and a
    ladder, and the dry basin floor with its lane lines. One springboard, one dim lamp. Periodic in x;
    every feature lies inside the strip."""
    cv = Canvas(FAR_W, FAR_H)
    rail, deck, floor = 30, 50, 86
    for y in range(FAR_H):
        for x in range(FAR_W):
            if y < rail:
                c = "tile_mid_00"                                # the far wall, in the hall's dusk
            elif y < rail + 3:
                c = "tile_green_01"
            elif y < deck:
                c = "tile_01"
            elif y < deck + 3:
                c = ["tile_03", "tile_02", "tile_00"][y - deck]   # the far coping
            elif y < deck + 8:
                c = "tile_green_02" if y < deck + 7 else "tile_green_00"
            elif y < floor:
                row = (y - deck - 8) // 7
                c = ["tile_mid_01", "tile_01", "tile_mid_00", "tile_mid_00"][min(3, row)]
                if (y - deck - 8) % 7 == 6 or x % 8 == 3:
                    c = shade(c)
            elif y < floor + 2:
                c = "tile_00"                                    # the foot of the basin wall, in shadow
            else:
                c = "tile_01" if y < floor + 12 else "tile_mid_01"
            cv.put(x, y, c)
    # The basin floor's lane lines: closer together toward the far wall.
    for y0, h in ((floor + 5, 1), (floor + 12, 2)):
        for y in range(y0, y0 + h):
            for x in range(FAR_W):
                cv.put(x, y, "tile_green_01")
    # Old water rings on the basin wall, and their dry runs.
    for ring, tone in ((deck + 11, "tile_03"), (deck + 22, "tile_02")):
        for x in range(FAR_W):
            wob = 1 if hn(x // 9, ring, 121) < 0.4 else 0
            cv.put(x, ring + wob, tone)
            if hn(x, ring, 122) < 0.5:
                cv.put(x, ring + 1 + wob, shade(tone, 2))
            if hn(x // 2, ring, 123) < 0.06:
                for d in range(2 + int(hn(x, ring, 124) * 6)):
                    cv.put(x, ring + 2 + wob + d, tone)
    # The far wall: pilasters and dark lunettes.
    for bay in range(FAR_W // 48):
        bx = bay * 48
        for y in range(0, rail):
            for dx in (0, 1, 2, 3):
                cv.put(bx + 3 + dx, y, "tile_01" if dx in (1, 2) else "tile_00")
        for y in range(6, 24):
            for dx in range(26):
                top = 6 + int(13 - math.sqrt(max(0.0, 169 - (dx - 12.5) ** 2)))
                if y >= top:
                    edge = y == top or dx in (0, 25) or y == 23
                    cv.put(bx + 15 + dx, y, "tile_00" if edge else "gal_02")
    # The pool ladder on the far side: two hoops over the coping, rails and treads down the wall.
    for lx in (88, 280):
        for ox in (0, 9):
            for y in range(deck - 12, floor):
                cv.put(lx + ox, y, "tile_04" if y < deck + 8 else "tile_02")
                cv.put(lx + ox + 1, y, "tile_00")
            cv.put(lx + ox + 1, deck - 13, "tile_04")
            cv.put(lx + ox + 2, deck - 13, "tile_04")
            for y in range(deck - 12, deck - 2):
                cv.put(lx + ox + 3, y, "tile_02")
        for y in range(deck + 12, floor, 7):
            for x in range(lx + 2, lx + 9):
                cv.put(x, y, "tile_02")
                cv.put(x, y + 1, "tile_00")
    # The springboard: a plank on an iron stand, out over the empty pool.
    sx = 178
    for y in range(deck - 12, deck):
        for dx in (0, 1, 10, 11):
            cv.put(sx + dx, y, "iron_02" if dx in (0, 10) else "iron_04")
    for x in range(sx - 4, sx + 46):
        cv.put(x, deck - 14, "tile_04")
        cv.put(x, deck - 13, "tile_02")
        cv.put(x, deck - 12, "iron_01")
    for d in range(10):                                      # the strut under the plank
        cv.put(sx + 12 + d, deck - 3 - d, "iron_02")
    # The far lamp, on its rod from the far ceiling.
    lx = 132
    for y in range(0, 12):
        cv.put(lx, y, "iron_02")
    for dy, half in enumerate((1, 2, 3, 4)):
        for dx in range(-half, half + 1):
            cv.put(lx + dx, 12 + dy, "tile_green_01" if abs(dx) == half else "tile_green_02")
    for dx in range(-2, 3):
        cv.put(lx + dx, 16, "glass_01")
    return cv


def p_wall_edge(side: str) -> Canvas:
    """Where the tile ends on the catacomb brick (the entry on the left, the exit on the right): 16 x 208,
    whole tiles knocked off the brick, a broken slab, the dark edge of the tile bed."""
    x_room = WALL_X0 if side == "l" else EXIT_COLS[0] * T
    cv = Canvas(T, SW_H)
    keep = []
    for band in range(SW_H // 8):
        r = hn(band, 0, 301 if side == "l" else 302)
        if band in (0, RAIL_Y // 8):
            k = 7 + int(r * 8)
        elif band < RAIL_Y // 8:
            k = 16 if r < 0.3 else (8 if r < 0.85 else 0)
        elif band == SW_H // 8 - 1:
            k = 16
        else:
            k = max(3, min(16, 5 + (band - SLAB_Y // 8) + int(r * 4)))
        keep.append(k)
    for y in range(SW_H):
        k = keep[y // 8]
        for i in range(k):
            x = T - 1 - i if side == "l" else i
            cv.put(x, y, wall_at(x_room + x, CEIL + y))
        if 0 < k < T:
            x = T - 1 - k if side == "l" else k
            cv.put(x, y, "iron_01")
    for band in range(1, SW_H // 8):                         # the shadow under an overhanging tile
        a, b = keep[band - 1], keep[band]
        if a > b:
            for i in range(b, a):
                x = T - 1 - i if side == "l" else i
                cv.put(x, band * 8, "iron_01")
    return cv


SHOWERS = (936, 352, 124, 124)                    # the dry showers of pocket C (layout rect)


def p_showers() -> Canvas:
    """Three dry shower roses on a brass header fed from the ceiling, 124 x 124, on the tile field of
    pocket C: the fittings sit above every head, and what they left on the wall is limescale."""
    _x0, _y0, w, h = SHOWERS
    cv = Canvas(w, h)
    head = 40
    for x in range(10, w - 5):                               # the header
        cv.put(x, head, "brass_05")
        cv.put(x, head + 1, "brass_03")
        cv.put(x, head + 2, "brass_01")
    for y in range(0, head + 3):                             # the riser from the ceiling
        cv.put(w - 8, y, "brass_05")
        cv.put(w - 7, y, "brass_03")
        cv.put(w - 6, y, "brass_01")
    for y in (0, 1):
        for x in range(w - 10, w - 4):
            cv.put(x, y, "iron_03")                          # the ceiling collar
    for bx in (36, 78, w - 14):                              # wall clamps
        for y in range(head - 2, head + 5):
            cv.put(bx, y, "iron_02")
            cv.put(bx + 1, y, "iron_04" if y in (head - 2, head + 4) else "iron_02")
    rose = ["...bB...", "...bB...", "...bB...", "..bBBb..", ".bBHHBb.", "bBHHHHBb", "bbbbbbbb", "i.i.i.i."]
    for k, rx in enumerate((14, 56, 98)):
        art(cv, rx, head + 3, rose, {"b": "brass_02", "B": "brass_04", "H": "brass_06", "i": "iron_01"})
        # What the water left: a pale run down the glaze under each rose, thinning out.
        for y in range(head + 14, h):
            t = (y - head - 14) / (h - head - 14)
            for dx in range(1, 7):
                r = hn(rx + dx, y, 140 + k)
                if r < (0.75 - 0.6 * t) * (1.0 if dx in (3, 4) else 0.55):
                    cv.put(rx + dx, y, "tile_04" if dx in (3, 4) and r < 0.3 else "tile_03")
        cv.put(rx + 3, head + 12, "iron_05")
        cv.put(rx + 4, head + 13, "iron_05")
    return cv


def p_shelf_shadow(w: int) -> Canvas:
    """The shadow a shelf casts on the wainscot under it (the wainscot's own tones, one and two steps down)."""
    cv = Canvas(w, 7)
    for x in range(w):
        cv.put(x, 0, "marble_02")
        cv.put(x, 1, "marble_03")
        cv.put(x, 2, "marble_03")
        if x % 2 == 0:
            cv.put(x, 3, "marble_03")
        if x % 2 == 1:
            cv.put(x, 4, "marble_03")
        if x % 2 == 0:
            cv.put(x, 5, "marble_03")
        if x % 4 == 1:
            cv.put(x, 6, "marble_03")
    return cv


CANE = [
    "..LLL..",
    ".LMMML.",
    "LMDDDML",
]
STEEL = {"L": "tile_05", "M": "marble_03", "D": "marble_01"}


def p_ladder_top() -> Canvas:
    """A pool ladder's handrails, 21 x 34, foreground: two steel canes that come up out of the pool, arc
    over the coping and come down on the surround behind it."""
    cv = Canvas(21, 34)
    for ox in (0, 14):
        art(cv, ox, 0, CANE, STEEL)
        for y in range(3, 34):
            cv.put(ox, y, "tile_05")
            cv.put(ox + 1, y, "marble_03")
            cv.put(ox + 2, y, "marble_01")
        for y in range(3, 20):
            cv.put(ox + 4, y, "marble_01")
            cv.put(ox + 5, y, "marble_03")
            cv.put(ox + 6, y, "tile_05" if y < 12 else "marble_04")
        cv.put(ox + 4, 20, "marble_01")
        cv.put(ox + 5, 20, "marble_01")
        cv.put(ox + 6, 20, "marble_01")
    return cv


def p_ladder_low() -> Canvas:
    """The same ladder below the coping, 21 x 72, on the pool's wall: rails and treads going down into
    the dark. A skin of the floor solid's face (its top is the walking line)."""
    cv = Canvas(21, 72)
    steps = [("tile_04", "marble_03"), ("marble_04", "marble_02"), ("marble_03", "marble_02"),
             ("marble_02", "marble_01"), ("marble_01", "marble_00"), ("marble_00", "gal_02")]
    for y in range(4, 72):
        hi, lo = steps[min(5, (y - 4) // 12)]
        for ox in (0, 14):
            cv.put(ox, y, hi)
            cv.put(ox + 1, y, lo)
        if (y - 4) % 12 in (8, 9, 10):
            for x in range(2, 14):
                cv.put(x, y, hi if (y - 4) % 12 == 8 else lo)
    return cv


# ---------------------------------------------------------------------------
# Atlases
# ---------------------------------------------------------------------------

class Atlas:
    """A decor atlas: pieces packed on shelves, 1 px apart."""

    def __init__(self, width: int) -> None:
        self.width = width
        self.items: list[tuple[str, Canvas, int, int]] = []
        self.x = self.y = self.shelf = 0

    def add(self, name: str, cv: Canvas, tidy: bool = True) -> None:
        if tidy:
            clean(cv)
        if self.x + cv.w > self.width:
            self.x, self.y, self.shelf = 0, self.y + self.shelf + 1, 0
        self.items.append((name, cv, self.x, self.y))
        self.x += cv.w + 1
        self.shelf = max(self.shelf, cv.h)

    def canvas(self) -> Canvas:
        out = Canvas(self.width, self.y + self.shelf)
        for _name, cv, x, y in self.items:
            out.blit(cv, x, y)
        return out

    def rects(self) -> dict[str, list[int]]:
        return {name: [x, y, cv.w, cv.h] for name, cv, x, y in self.items}


def cut(cv: Canvas, x0: int, y0: int, w: int, h: int) -> Canvas:
    out = Canvas(w, h)
    for y in range(h):
        for x in range(w):
            out.p[y][x] = cv.p[y0 + y][x0 + x]
    return out


def build() -> dict:
    """Everything the kit is made of: atlases (canvas, tile ids or piece rects) and the contract."""
    # --- backwall tileset: the wall swatch (8 x 13 cells) plus the void above the ceiling.
    wall = wall_swatch()
    wall_cols = SW_W // T
    wall_cv = Canvas(SW_W, SW_H + T)
    wall_cv.blit(wall, 0, 0)
    wall_ids: list[str] = []
    for r in range(WALL_ROWS):
        for c in range(wall_cols):
            wall_ids.append(f"bath_wall_r{r:02d}_{c + 1}")
    for c in range(wall_cols):
        for y in range(T):
            for x in range(T):
                wall_cv.put(c * T + x, SW_H + y, C("gal", 0))
        wall_ids.append(f"bath_void_{c + 1}")

    # --- collision tileset: the floor swatch (4 x 6 cells) and the shelf (6 cells).
    floor = floor_swatch()
    floor_cv = Canvas(6 * T, FL_H + T)
    floor_cv.blit(floor, 0, 0)
    for y in range(FL_H):                   # the two spare columns of the floor rows repeat the first
        for x in range(2 * T):
            floor_cv.put(4 * T + x, y, floor.p[y][x])
    floor_cv.blit(shelf_tiles(), 0, FL_H)
    floor_ids: list[str] = []
    for fam in FLOOR_FAMILIES:
        for c in range(6):
            floor_ids.append(f"bath_{fam}_{c + 1}")
    floor_ids += ["bath_shelf_l", "bath_shelf_m_1", "bath_shelf_m_2", "bath_shelf_m_3", "bath_shelf_m_4",
                  "bath_shelf_r"]

    # --- pieces
    structure = Atlas(256)
    structure.add("bath_ceiling", p_ceiling(), tidy=False)
    structure.add("bath_soffit", p_soffit(), tidy=False)
    structure.add("bath_bracket_l", p_bracket(False))
    structure.add("bath_bracket_r", p_bracket(True))
    structure.add("bath_ladder_low", p_ladder_low(), tidy=False)
    structure.add("bath_pool_niche", p_niche(), tidy=False)
    structure.add("bath_wall_edge_l", p_wall_edge("l"), tidy=False)
    structure.add("bath_wall_edge_r", p_wall_edge("r"), tidy=False)
    structure.add("bath_shelf_shadow_a", p_shelf_shadow(48), tidy=False)
    structure.add("bath_shelf_shadow_b", p_shelf_shadow(128), tidy=False)
    structure.add("bath_soffit_shadow", p_soffit_shadow(), tidy=False)
    structure.add("bath_showers", p_showers(), tidy=False)
    props = Atlas(128)
    props.add("bath_lamp", p_lamp())
    props.add("bath_grate", p_grate())
    props.add("bath_ladder", p_ladder_top(), tidy=False)
    far = Atlas(FAR_W)
    far.add("bath_hall_far", p_far(), tidy=False)

    return {
        "wall": (wall_cv, wall_ids),
        "floor": (floor_cv, floor_ids),
        "structure": structure,
        "props": props,
        "far": far,
    }


# ---------------------------------------------------------------------------
# Contract
# ---------------------------------------------------------------------------
ATLASES = {
    "floor01_baths_wall": ("assets/source/terrain/floor01/baths_wall", "tileset",
                           "the Dry Baths backwall tiles: bullnose cap, cream glazed tile field, dado rail, "
                           "marble wainscot slabs and skirting"),
    "floor01_baths_floor": ("assets/source/terrain/floor01/baths_floor", "tileset",
                            "the Dry Baths collision tiles: the pool surround, its coping, the gutter course, "
                            "the drained pool's wall and the stone shelves"),
    "floor01_baths_structure": ("assets/source/props/floor01/baths_structure", "decor_atlas",
                                "the Dry Baths structure pieces"),
    "floor01_baths_props": ("assets/source/props/floor01/baths_props", "decor_atlas",
                            "the Dry Baths props and foreground pieces"),
    "floor01_baths_far": ("assets/source/terrain/floor01/baths_far", "decor_atlas",
                          "the Dry Baths far layer: the drained pool hall seen through the niche"),
}

LAMP_LIGHT = "#d6efe6"
PIECES = {
    # id: (atlas, layer, anchor_kind, structural, edge_ok, anchor px, anchor name, extra)
    "bath_ceiling": ("floor01_baths_structure", "structure", "ceiling", True, True, [0, 0],
                     "top_left inside the lane ceiling slab (y 336)", {"opaque": True}),
    "bath_soffit": ("floor01_baths_structure", "structure", "ceiling", True, False, [0, 0],
                    "top_left on the ceiling underside, over the ceiling solid of the second Rot track",
                    {"opaque": True}),
    "bath_bracket_l": ("floor01_baths_structure", "structure", "wall", False, False, [0, 0],
                       "top_left under a shelf's left end", {}),
    "bath_bracket_r": ("floor01_baths_structure", "structure", "wall", False, False, [0, 0],
                       "top_left under a shelf's right end", {}),
    "bath_lamp": ("floor01_baths_props", "prop", "hang", False, False, [12, 0],
                  "top centre on the ceiling underside (the rod is part of the piece)", {
                      "lights": [
                          {"id": "cone", "offset": [12, 166], "colour": LAMP_LIGHT, "radius": 180,
                           "intensity": 0.7, "squash_y": 0.62, "group": "scene"},
                          {"id": "floor_pool", "offset": [12, 27], "project": "walk_line", "project_dy": -6,
                           "squash_y": 0.3, "colour": LAMP_LIGHT, "radius": 150, "intensity": 0.4,
                           "group": "scene"},
                          {"id": "bulb", "offset": [12, 27], "colour": LAMP_LIGHT, "radius": 48,
                           "intensity": 0.3, "glow": {"radius": 20, "additive": 0.22}, "group": "scene"},
                      ]}),
    "bath_grate": ("floor01_baths_props", "prop", "floor", False, False, [14, 3],
                   "centre on the surround", {}),
    "bath_ladder": ("floor01_baths_props", "foreground", "floor", False, False, [10, 33],
                    "bottom centre on the coping's front edge (walking line + 4)", {}),
    "bath_ladder_low": ("floor01_baths_structure", "structure", "floor", True, False, [10, 0],
                        "top centre on the walking line: a skin of the pool wall under bath_ladder", {}),
    "bath_pool_niche": ("floor01_baths_structure", "structure", "wall", True, False, [80, 160],
                        "bottom centre on the deck's back edge; whole cells (its backwall cells are empty)",
                        {}),
    "bath_wall_edge_l": ("floor01_baths_structure", "backwall_decal", "free", False, False, [0, 0],
                         "top_left on the ceiling underside, on the first brick column left of the tile", {}),
    "bath_wall_edge_r": ("floor01_baths_structure", "backwall_decal", "free", False, False, [0, 0],
                         "top_left on the ceiling underside, on the first brick column right of the tile", {}),
    "bath_shelf_shadow_a": ("floor01_baths_structure", "backwall_decal", "free", False, False, [0, 0],
                            "top_left under the 48 px shelf's slab", {}),
    "bath_shelf_shadow_b": ("floor01_baths_structure", "backwall_decal", "free", False, False, [0, 0],
                            "top_left under the 128 px shelf's slab", {}),
    "bath_showers": ("floor01_baths_structure", "structure", "wall", False, False, [0, 0],
                     "top_left on the ceiling underside, on the tile field", {}),
    "bath_soffit_shadow": ("floor01_baths_structure", "backwall_decal", "free", False, False, [0, 0],
                           "top_left on the ceiling underside, 14 px left of the downstand", {}),
    "bath_hall_far": ("floor01_baths_far", "parallax_far", "free", False, True, [0, 0],
                      "strip top at layout y 400", {
                          "tile_x": True,
                          "lights": [
                              {"id": "far_lamp", "offset": [132, 44], "colour": LAMP_LIGHT, "radius": 90,
                               "intensity": 0.5, "glow": {"radius": 9, "additive": 0.2},
                               "group": "parallax_far"},
                          ]}),
}


def tile_defs(built: dict) -> list[dict]:
    out = []
    wall_cv, wall_ids = built["wall"]
    for i, tid in enumerate(wall_ids):
        cols = wall_cv.w // T
        out.append({"id": tid, "atlas": "floor01_baths_wall", "grid_index": i,
                    "rect": [(i % cols) * T, (i // cols) * T, T, T], "role": "backwall",
                    "collidable": False, "grammar": ["A"]})
    floor_cv, floor_ids = built["floor"]
    for i, tid in enumerate(floor_ids):
        cols = floor_cv.w // T
        d = {"id": tid, "atlas": "floor01_baths_floor", "grid_index": i,
             "rect": [(i % cols) * T, (i // cols) * T, T, T], "role": "collision", "grammar": ["A"]}
        if tid.startswith("bath_deck_back"):
            d.update({"collidable": False, "deck_back": True})
        elif tid.startswith("bath_deck_front") or tid.startswith("bath_shelf"):
            d.update({"collidable": True, "collider": [0, 4, 16, 12], "walkable_top": True, "walk_line_y": 4})
        else:
            d.update({"collidable": True, "collider": [0, 0, 16, 16]})
        out.append(d)
    return out


def piece_defs(built: dict) -> list[dict]:
    rects = {}
    for key in ("structure", "props", "far"):
        rects.update(built[key].rects())
    out = []
    for pid, (atlas, layer, kind, structural, edge_ok, anchor, anchor_name, extra) in PIECES.items():
        d = {"id": pid, "atlas": atlas, "rect": rects[pid], "role": "prop" if layer == "prop" else layer,
             "layer": layer, "collidable": False, "anchor": anchor, "anchor_name": anchor_name,
             "grid_snap": 1, "grammar": ["A"]}
        if layer == "backwall_decal":
            d["role"] = "backwall"
            d["decal"] = True
        if layer == "parallax_far":
            d["role"] = "parallax_far"
        d.update(extra)
        d.update({"anchor_kind": kind, "structural": structural, "edge_ok": edge_ok})
        out.append(d)
    return out


# --- the room ---------------------------------------------------------------

# One legend character per tile id (the grids of the room_backdrop block).
def legend_of(ids: list[str]) -> dict[str, str]:
    chars = [chr(c) for c in range(0x30, 0x7f) if chr(c) not in '.="\\'] + \
            [chr(c) for c in range(0xa1, 0x180)]
    assert len(ids) <= len(chars), len(ids)
    return {tid: chars[i] for i, tid in enumerate(ids)}


def room_grids(built: dict) -> tuple[dict[str, str], list[str], list[str]]:
    wall_ids = built["wall"][1]
    floor_ids = built["floor"][1]
    leg = legend_of(wall_ids + floor_ids)
    back = [["."] * COLS for _ in range(ROWS)]
    for r in range(2, ROW_WALL1 + 1):
        for c in range(1, COLS - 1):
            if r < ROW_WALL0:
                back[r][c] = leg[f"bath_void_{c % 8 + 1}"]
            elif ENTRY_COLS[0] <= c <= ENTRY_COLS[1] or EXIT_COLS[0] <= c <= EXIT_COLS[1]:
                back[r][c] = "="
            elif (NICHE[0] <= c * T < NICHE[0] + NICHE[2]) and (NICHE[1] <= r * T < NICHE[1] + NICHE[3]):
                continue                           # the niche piece draws these cells; the far strip shows
            else:
                back[r][c] = leg[f"bath_wall_r{r - ROW_WALL0:02d}_{(c - 4) % 8 + 1}"]
    skin = [["."] * COLS for _ in range(ROWS)]
    for c in range(1, COLS - 1):
        k = (c - 1) % 4 + 1
        for fam, r in zip(FLOOR_FAMILIES, range(FR - 1, FR + 5)):
            skin[r][c] = leg[f"bath_{fam}_{k}"]
        for r in range(FR + 5, ROWS):               # under the 640x360 view (a 16:10 view shows a row more)
            skin[r][c] = leg[f"bath_fill_2_{k}"]
    for x, y, w in SHELVES:
        r = (y - 4) // T
        c0, c1 = x // T, (x + w) // T
        for c in range(c0, c1):
            if c == c0:
                skin[r][c] = leg["bath_shelf_l"]
            elif c == c1 - 1:
                skin[r][c] = leg["bath_shelf_r"]
            else:
                skin[r][c] = leg[f"bath_shelf_m_{(c - c0 - 1) % 4 + 1}"]
    return ({ch: tid for tid, ch in leg.items()},
            ["".join(row) for row in back], ["".join(row) for row in skin])


SHELVES = [(160, 516, 48), (496, 500, 128)]       # the room's two shelf platforms (x, top, w)
LAMPS = [352, 888]                                # lamp centres (x)
TORCH_X = 40                                      # the entry torch's flame column
GRATES = [144, 420, 700, 990]                    # floor gullies on the surround (centre x)
LADDERS = [456, 1024]                        # pool ladders on the coping (centre x)


def dressing() -> dict:
    place = []

    def put(layer, piece, x, y, **kw):
        place.append({"layer": layer, "piece": piece, "x": x, "y": y, **kw})

    for x in list(range(16, 1072, 64)) + [1072]:   # 64 px runs between the end walls; the last overlaps
        put("structure", "bath_ceiling", x, CEIL - 16)
    put("structure", "bath_pool_niche", NICHE[0], NICHE[1])
    put("structure", "bath_soffit", SOFFIT[0], SOFFIT[1])
    put("backwall_decal", "bath_soffit_shadow", SOFFIT[0] - 14, CEIL)
    put("structure", "bath_showers", SHOWERS[0], SHOWERS[1])
    put("backwall_decal", "bath_wall_edge_l", WALL_X0, CEIL)
    put("backwall_decal", "bath_wall_edge_r", EXIT_COLS[0] * T, CEIL)
    for (sx, sy, sw), name in zip(SHELVES, ("a", "b")):
        put("backwall_decal", f"bath_shelf_shadow_{name}", sx, sy + 12)
        put("structure", "bath_bracket_l", sx + 2, sy + 12)
        put("structure", "bath_bracket_r", sx + sw - 14, sy + 12)
    for lx in LAMPS:
        put("prop", "bath_lamp", lx - 12, CEIL)
    put("prop", "torch_wall", TORCH_X - 8, WALK - 148, frame_offset=0)
    for gx in GRATES:
        put("prop", "bath_grate", gx - 14, WALK - 15)
    for lx in LADDERS:
        put("structure", "bath_ladder_low", lx - 10, WALK)
        put("foreground", "bath_ladder", lx - 10, WALK + 4 - 34)
    return {
        "remove": ["pier_l", "pier_r", "arch_ring_a", "arch_ring_b", "arch_threshold", "arch_chain",
                   "pilaster_plain", "torch_wall", "torch_pool_a", "torch_pool_b", "torch_pool_a_m",
                   "torch_pool_b_m", "grime_a", "pier_spill_l", "door_timber"],
        "place": place,
        "parallax": {},
    }


def lighting() -> dict:
    return {
        "profile_id": "floor01_dry_baths_v1",
        "presentation_only": True,
        "groups": {
            "parallax_far": {"ambient": [0.62, 0.70, 0.78], "haze": {"colour": "#5d7a7c", "amount": 0.34}},
            "parallax_mid": {"ambient": [0.5, 0.6, 0.7], "haze": {"colour": "#1d2a47", "amount": 0.15}},
            "scene": {"ambient": [0.40, 0.46, 0.56]},
            "actors": {"ambient": [0.9, 0.92, 1.0], "light_scale": 0.3},
            "foreground": {"ambient": [0.42, 0.46, 0.56], "light_scale": 0.5},
        },
        "actor_contact_shadow": {"width_scale": 1.3, "half_height": 8.0, "strength": 0.7},
        "bloom": {
            "emissive_layers": ["prop", "parallax_mid", "parallax_far"],
            "emissive_colours": ["#8a2a12", "#d4501a", "#f58a26", "#ffc048", "#ffe98a", "#fffbe6",
                                 "#cfe8e0", "#f4fffb"],
            "threshold": 214, "intensity": 0.9, "radius_virtual": 2.5, "downsample_per_virtual_px": 0.5,
        },
    }


def contract(built: dict) -> dict:
    legend, back, skin = room_grids(built)
    return {
        "format": "env-kit-v2",
        "kit_id": "floor01_baths",
        "extends": BASE_CONTRACT,
        "status": "built - TARGET-FRAME-01, the Dry Baths (docs/02-art/target-frame-dry-baths.md); "
                  "art review pending; not owner-approved",
        "extension_note": "Inherits layers, draw order, coordinates, walking-line rule and lighting schema "
                          "from the ENV-01 contract through the opening kit. Adds the Dry Baths tiles and "
                          "pieces of Floor 01 room `hazards` and the room's backdrop (BD-TILE). The collision "
                          "tiles are skins: each has the collision data of the ENV-01 tile it replaces "
                          "(src/room_backdrop.rs refuses any other). `palette_extra` adds four ramps to the "
                          "floor palette for this zone.",
        "palette_extra": [{"name": kit.colour_name(r, i), "rgba": RAMPS[r][i] + "ff", "ramp": r, "index": i}
                          for r in NEW_RAMPS for i in range(len(NEW_RAMPS[r]))],
        "atlases": {
            name: {"grid": f"{stem}.grid.json", "manifest": f"assets/manifests/{name}.json",
                   "image": f"generated/art/{name}.png", "metadata": f"generated/art/{name}.json"}
            for name, (stem, _type, _what) in ATLASES.items()
        },
        "tiles": tile_defs(built),
        "pieces": piece_defs(built),
        "room_dressing": {ROOM: dressing()},
        "room_backdrop": {ROOM: {
            "backdrop": "BD-TILE",
            "grid_size": [COLS, ROWS],
            "legend": legend,
            "backwall": back,
            "collision_skin": skin,
            "parallax_layers": {"parallax_far": {"piece": "bath_hall_far", "x_origin": 256, "y": FAR_Y}},
            "lighting": lighting(),
        }},
        "usage_rules": {
            "hazards": "room `hazards` only. The backdrop block is written for the composer's 72 x 42 grid "
                       "of that room; the skin never adds, drops or changes a collision cell.",
        },
    }


def manifest(name: str, cv: Canvas, tiles: list[str] | None) -> dict:
    stem, kind, what = ATLASES[name]
    m = {
        "schema_version": 1,
        "id": f"{name}_v1",
        "type": kind,
        "source_path": f"{stem}.ase",
        "grid_source": f"{stem}.grid.json",
        "output_atlas": f"generated/art/{name}.png",
        "output_metadata": f"generated/art/{name}.json",
        "palette_id": kit.PALETTE_ID,
        "frame_size": [cv.w, cv.h],
    }
    if tiles is not None:
        m["tile_size"] = [T, T]
        m["tiles"] = tiles
    m.update({
        "pivot": [0, 0],
        "animation_tags": [],
        "required_alpha": tiles is None and name != "floor01_baths_far",   # the far strip is opaque
        "kit_contract": CONTRACT,
        "owner": "AI-authored environment pixel art (TARGET-FRAME-01: design, pixels and in-engine tuning "
                 "by the top-tier art director; independent review pending)",
        "tool_version": "LibreSprite=1.3 / Aseprite-compatible",
        "license": "Original repo-specific environment art; no standalone asset reuse license; "
                   "no game/asset-pack distribution rights",
        "review_status": "prototype_fixture_unapproved",
        "provenance": {
            "origin": f"Original pixel-grid-v1 art, {what}, for Floor 1 room `hazards` (TARGET-FRAME-01, on "
                      "the ZONE-DESIGN-A design keys); drawn from named palette colours and tuned by eye on "
                      "captures of the running game; nothing cropped, traced or resampled from any image; "
                      "no text, logos, brands or likenesses",
            "generator": "Deterministic authoring script scripts/author_baths_kit.py written by an AI agent; "
                         "no image-model raster output",
            "generated_art": True,
            "input_reference_ids": [
                "floor01-catacomb-kit/env-kit-v2 (owner-approved ENV-01 kit, 2026-11-16)",
                "zone-design-a/zone6_dry_baths (design mock-up, not owner-approved; design reference only)",
            ],
        },
    })
    return m


def outputs() -> dict[str, str]:
    """Every file this script owns: repo-relative path -> text."""
    built = build()
    files: dict[str, str] = {}

    def dump(obj) -> str:
        return json.dumps(obj, indent=1, ensure_ascii=False) + "\n"

    for name, (stem, kind, _what) in ATLASES.items():
        key = name.removeprefix("floor01_baths_")
        if kind == "tileset":
            cv, ids = built[key]
        else:
            cv, ids = built[key].canvas(), None
        files[f"{stem}.grid.json"] = dump(to_grid(cv, key))
        files[f"assets/manifests/{name}.json"] = dump(manifest(name, cv, ids))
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
