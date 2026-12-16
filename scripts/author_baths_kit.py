#!/usr/bin/env python3
"""Authoring record for TARGET-FRAME-01: the Dry Baths kit of Floor 01 room `hazards`.

Writes, deterministically:

* the editable ``pixel-grid-v1`` atlas sources (``assets/source/terrain/floor01/baths_*.grid.json``
  and ``assets/source/props/floor01/baths_*.grid.json``),
* their manifests (``assets/manifests/floor01_baths_*.json``),
* the kit contract ``assets/source/terrain/floor01/floor01_baths_kit.json``: tiles, pieces, the
  ``room_dressing`` block of the room and its ``room_backdrop`` block (the backwall grid, the skin
  of the collision tile layer, the parallax strip and the lighting profile; ``src/room_backdrop.rs``).

The room is one authored picture, not a tile pattern: the wall (x 64..1072), the pool surround and the
drained pool's wall under it are each painted once across the whole room and cut into panels, so no
mark repeats along the room. The tiles under the panels are plain fallbacks of the same materials.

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
    # TARGET-FRAME-01: half steps of the cream glaze, so the tile field can fall from the lamps' light into
    # shadow in soft steps (index i lies between tile i and tile i + 1).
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


def C(ramp: str, i: float) -> str:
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


def art(cv, x0: int, y0: int, rows: list[str], key: dict[str, str]) -> None:
    """Blit a hand-drawn character picture: `key` maps a character to a colour name, ' ' and '.' skip."""
    for dy, row in enumerate(rows):
        for dx, ch in enumerate(row):
            if ch not in " .":
                cv.put(x0 + dx, y0 + dy, key[ch])


BAYER = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]


def bayer(x: int, y: int) -> float:
    """An ordered-dither threshold in (0, 1): the deliberate dither of every soft edge here."""
    return (BAYER[y % 4][x % 4] + 0.5) / 16.0


class Pic:
    """A picture in layout pixels: a canvas with its top-left at (x0, y0) of the room."""

    def __init__(self, x0: int, y0: int, w: int, h: int) -> None:
        self.x0, self.y0, self.w, self.h = x0, y0, w, h
        self.cv = Canvas(w, h)

    def put(self, x: int, y: int, c: str | None) -> None:
        self.cv.put(x - self.x0, y - self.y0, c)

    def get(self, x: int, y: int):
        return self.cv.get(x - self.x0, y - self.y0)

    def panel(self, x: int, w: int) -> Canvas:
        """The full-height slice from layout x, `w` wide."""
        out = Canvas(w, self.h)
        for yy in range(self.h):
            out.p[yy] = self.cv.p[yy][x - self.x0:x - self.x0 + w]
        return out


# ---------------------------------------------------------------------------
# The room (layout px). The composer's grid of `hazards`: 72 x 42 cells, deck front row 36.
# ---------------------------------------------------------------------------
COLS, ROWS, FR = 72, 42, 36
WALK = 580                     # the walking line
BACK = 560                     # the deck's back edge (the wall's foot)
CEIL = 352                     # the underside of the lane ceiling slab
ROW_WALL0 = CEIL // T          # row 22: the first wall row
ROW_WALL1 = BACK // T - 1      # row 34: the last wall row
WALL_ROWS = ROW_WALL1 - ROW_WALL0 + 1   # 13 rows, 208 px
ENTRY_COLS = (1, 3)            # the brick entry (the composer's brick, under the entry panel)
EXIT_COLS = (67, 70)           # the brick end around the exit gate

WALL_X0, WALL_X1 = 64, 1072    # the tiled wall, jamb to jamb
FIELD_X0, FIELD_X1 = 72, 1064  # between the two bullnose jambs
FIELD_Y0 = 360                 # under the 8 px cap
RAIL_Y = 472                   # the dado rail's top: the niche's arch springs from it
SLAB_Y = 480                   # the wainscot slabs
TIDE_Y = 488                   # the old water line: 92 px over the walking line, above every head
SKIRT_Y = 552

SHELVES = [(160, 516, 48), (496, 500, 128)]       # the room's two shelf platforms (x, top, w)
TANK = (744, 352, 80, 144)                        # the sidecar's ceiling solid (the second Rot track)
NICHE = (272, 400, 160, 160)                      # the landmark's rect: whole cells, columns 17..26
NICHE_SILL = 512                                  # the sill's top: above every standing head
LAMPS = [352, 888]                                # pendant lamps (centre x): pocket A and pocket C
LAMP_BULB_Y = CEIL + 27
BULKHEAD = (560, 444)                             # the caged wall lamp over pocket B's shelf (centre)
TORCH = (40, 450)                                 # the entry torch's flame
HEADER_Y = 448                                    # the shower header pipe
ROSES = [936, 984, 1032]                          # shower roses (centre x)
ROSE_Y = 494                                      # a rose's top: its mouth is 80 px over the walking line
GRATES = [196, 440, 700, 990]                     # floor gullies on the surround (centre x)
LADDER_X = 1048                                   # the one pool ladder, at the exit end
RING_POST_X = 664                                 # the life ring post, between pockets B and C


# ---------------------------------------------------------------------------
# Materials
# ---------------------------------------------------------------------------
# The cream glaze from shadow to light, in half steps: (face, grout).
GLAZE = [("tile_mid_00", "tile_00"), ("tile_01", "tile_mid_00"), ("tile_mid_01", "tile_01"),
         ("tile_02", "tile_mid_01"), ("tile_mid_02", "tile_02"), ("tile_03", "tile_mid_02"),
         ("tile_04", "tile_03"), ("tile_05", "tile_04")]
SHADE_ORDER = ["tile_00", "tile_mid_00", "tile_01", "tile_mid_01", "tile_02", "tile_mid_02", "tile_03",
               "tile_04", "tile_05"]


def shade(name: str | None, steps: int = 1) -> str | None:
    """The colour `steps` down its ramp (the cream glaze runs through its half steps)."""
    if name is None:
        return None
    if name in SHADE_ORDER:
        return SHADE_ORDER[max(0, SHADE_ORDER.index(name) - steps)]
    ramp, idx = name.rsplit("_", 1)
    return C(ramp, int(idx) - steps)


def bullnose_h(p, x0: int, x1: int, y: int, joints: int = 16) -> None:
    """An 8 px bottle-green bullnose course from x0 to x1 (exclusive), top at y."""
    for dy, t in enumerate([1, 2, 3, 4, 3, 3, 2, 1]):
        for x in range(x0, x1):
            p.put(x, y + dy, C("tile_green", t))
    for x in range(x0, x1):
        if x % joints == joints - 1:
            for dy in range(1, 7):
                p.put(x, y + dy, C("tile_green", 1))


def bullnose_v(p, x: int, y0: int, y1: int) -> None:
    """An 8 px bottle-green bullnose jamb from y0 to y1 (exclusive), left edge at x."""
    for dx, t in enumerate([1, 2, 4, 3, 3, 3, 2, 1]):
        for y in range(y0, y1):
            p.put(x + dx, y, C("tile_green", t))
    for y in range(y0, y1):
        if y % 16 == 15:
            for dx in range(1, 7):
                p.put(x + dx, y, C("tile_green", 1))


# ---------------------------------------------------------------------------
# The wall: one picture, x 64..1072, y 352..560.
#   y 352..360  bottle-green bullnose cap under the ceiling
#   y 360..472  cream glazed tile, 8 px: lit in a scallop under each lamp, in shadow elsewhere
#   y 472..480  bottle-green dado rail
#   y 480..552  pale marble wainscot slabs, 32 px wide: the calm band behind the lane
#   y 552..560  the skirting
# A bullnose jamb closes it against the brick at each end.
# ---------------------------------------------------------------------------
FIELD_TX = (FIELD_X1 - FIELD_X0) // 8      # 124 tiles across
FIELD_TY = (RAIL_Y - FIELD_Y0) // 8        # 14 tile rows

# Authored wear of the tile field, by view, in tile coordinates (tx, ty) from (FIELD_X0, FIELD_Y0).
MISSING = [(8, 6), (9, 6), (9, 7), (10, 7), (9, 8),                  # by the entry
           (73, 3), (74, 3), (73, 4), (74, 4), (75, 4), (74, 5),      # left of the cistern
           (111, 2), (112, 2), (112, 3)]                              # over the showers
PATCHED = [(48, 8), (49, 8), (50, 8), (48, 9), (49, 9), (49, 10),    # right of the niche
           (104, 10), (105, 10), (104, 11), (20, 2), (21, 2)]
CRAZED = [(20, 5), (21, 9), (12, 11), (47, 4), (55, 10), (60, 9), (70, 11), (78, 7), (97, 6), (108, 5),
          (118, 9), (4, 3), (66, 2), (101, 12)]
CHIPPED = [(14, 12), (46, 12), (57, 6), (65, 12), (80, 12), (99, 12), (110, 12), (116, 11), (3, 9)]
STAINS = [(16, 8), (66, 5), (120, 7)]                                 # (tx, tiles long), run down from the cap
CRACK = [(100, 0), (100, 2), (101, 2), (101, 5), (100, 5), (100, 8), (101, 8), (101, 11), (102, 11),
         (102, 14)]                                                   # a settlement crack, along the grout


def lamp_gain(cx: float, cy: float) -> float:
    """How many glaze steps the lamps lift a point of the tile field: a scallop under each shaded pendant
    (nothing above the shade's rim but a small halo), a pool round the bulkhead lamp, the torch by the
    entry jamb."""
    g = 0.0
    for lx in LAMPS:
        dx, dy = cx - lx, cy - (LAMP_BULB_Y + 2)
        d = math.hypot(dx, dy)
        if dy <= 0:
            g += 1.4 * max(0.0, 1.0 - d / 30.0)
            continue
        ang = math.degrees(math.atan2(abs(dx), dy))
        cone = min(1.0, max(0.0, (68.0 - ang) / 28.0))
        cone = cone * cone * (3.0 - 2.0 * cone)
        g += 5.0 * cone / (1.0 + (d / 80.0) ** 2)
    d = math.hypot(cx - BULKHEAD[0], cy - (BULKHEAD[1] + 4))
    g += 2.8 * math.exp(-((d / 42.0) ** 2))
    d = math.hypot(cx - TORCH[0], cy - TORCH[1])
    g += 1.8 * math.exp(-((d / 80.0) ** 2))
    return g


def field_tones() -> list[list[int]]:
    base = [0.0, 0.2, 0.5, 0.8, 1.0, 1.2, 1.4, 1.6, 1.7, 1.8, 1.9, 2.0, 2.1, 2.2]
    tones = []
    for ty in range(FIELD_TY):
        row = []
        for tx in range(FIELD_TX):
            cx, cy = FIELD_X0 + tx * 8 + 4, FIELD_Y0 + ty * 8 + 4
            t = base[ty] + lamp_gain(cx, cy) + (bayer(tx, ty) - 0.5) * 0.45
            r = hn(tx, ty, 5)
            if r < 0.02:
                t += 1
            elif r > 0.985:
                t -= 1
            row.append(max(0, min(6, int(round(t)))))
        tones.append(row)
    for tx, length in STAINS:                           # a leak from the cap dulls the glaze under it
        for k in range(length):
            for dx, p in ((0, 1.0), (-1, 0.55 - k * 0.05), (1, 0.45 - k * 0.04)):
                if 0 <= tx + dx < FIELD_TX and hn(tx + dx, k, 31) < p:
                    tones[k][tx + dx] = max(0, tones[k][tx + dx] - 1)
    for tx, ty in PATCHED:                              # newer tiles: a step and a half lighter
        tones[ty][tx] = min(7, tones[ty][tx] + 2)
    return tones


def paint_tile(p: Pic, tx: int, ty: int, tone: int, kind: str) -> None:
    x0, y0 = FIELD_X0 + tx * 8, FIELD_Y0 + ty * 8
    face, grout = GLAZE[tone]
    if kind == "missing":
        # The tile is gone: the render bed, a shadow under the tile above and left, a pale broken lip.
        for dy in range(8):
            for dx in range(8):
                c = "tile_mid_00"
                if dy == 0 or dx == 0:
                    c = "tile_00"
                elif hn(x0 + dx, y0 + dy, 61) < 0.12:
                    c = "tile_01"
                p.put(x0 + dx, y0 + dy, c)
        return
    if kind == "patched":
        grout = shade(face, 3)
    for dy in range(8):
        for dx in range(8):
            p.put(x0 + dx, y0 + dy, grout if dx == 7 or dy == 7 else face)
    if tone >= 6 and kind != "patched":                 # the glaze catches the lamp
        p.put(x0 + 1, y0 + 1, "tile_05")
        p.put(x0 + 2, y0 + 1, "tile_05")
    if kind == "crazed":
        hair = shade(face, 2)
        flip = hn(tx, ty, 62) < 0.5
        for k in range(6):
            dx = k if flip else 5 - k
            p.put(x0 + dx, y0 + 1 + (k * 5) // 6, hair)
        p.put(x0 + (4 if flip else 1), y0 + 5, hair)
    if kind == "chipped":
        # A knock took a corner: the fired body, a shadow over it, a bright broken rim.
        p.put(x0, y0, "tile_00")
        p.put(x0 + 1, y0, "tile_00")
        p.put(x0, y0 + 1, "stone_06")
        p.put(x0 + 1, y0 + 1, "stone_07")
        p.put(x0 + 2, y0 + 1, "tile_05" if tone >= 3 else "tile_03")
        p.put(x0, y0 + 2, "tile_05" if tone >= 3 else "tile_03")


def paint_wall() -> Pic:
    p = Pic(WALL_X0, CEIL, WALL_X1 - WALL_X0, BACK - CEIL)
    # ---- cap and tile field
    bullnose_h(p, WALL_X0, WALL_X1, CEIL)
    tones = field_tones()
    kinds = {}
    for name, cells in (("crazed", CRAZED), ("chipped", CHIPPED), ("patched", PATCHED), ("missing", MISSING)):
        for cell in cells:
            kinds[cell] = name
    for ty in range(FIELD_TY):
        for tx in range(FIELD_TX):
            paint_tile(p, tx, ty, tones[ty][tx], kinds.get((tx, ty), "plain"))
    for x in range(FIELD_X0, FIELD_X1):
        p.put(x, FIELD_Y0, shade(p.get(x, FIELD_Y0), 2))            # the cap's cast shadow
    for tx, length in STAINS:                                         # the leak's own trace: a rust thread
        x = FIELD_X0 + tx * 8 + 3
        for y in range(FIELD_Y0, FIELD_Y0 + length * 8 - 4):
            r = hn(x, y, 32)
            if r < 0.62 - 0.4 * (y - FIELD_Y0) / (length * 8):
                p.put(x + (1 if hn(x, y // 9, 33) < 0.4 else 0), y, "iron_05" if r < 0.25 else "tile_01")
    for (ax, ay), (bx, by) in zip(CRACK, CRACK[1:]):                  # the crack follows the grout
        if ax == bx:
            for y in range(FIELD_Y0 + ay * 8 - 1, FIELD_Y0 + by * 8):
                p.put(FIELD_X0 + ax * 8 - 1, y, "tile_00")
        else:
            for x in range(FIELD_X0 + min(ax, bx) * 8 - 1, FIELD_X0 + max(ax, bx) * 8):
                p.put(x, FIELD_Y0 + ay * 8 - 1, "tile_00")
    # ---- dado rail
    bullnose_h(p, WALL_X0, WALL_X1, RAIL_Y)
    # ---- wainscot: above the water line the stone's own tone, under it bleached a step by the chalk
    for y in range(SLAB_Y, SKIRT_Y):
        for x in range(FIELD_X0, FIELD_X1):
            p.put(x, y, "marble_04" if y > TIDE_Y + 1 else "marble_03")
    for slab in range((FIELD_X1 - FIELD_X0) // 32):
        sx = FIELD_X0 + slab * 32
        for y in range(SLAB_Y, SKIRT_Y):
            p.put(sx + 31, y, "marble_02" if y <= TIDE_Y + 1 else "marble_03")
            p.put(sx, y, "marble_04" if y <= TIDE_Y + 1 else "marble_05")
        if hn(slab, 0, 15) < 0.38:                                    # some slabs carry one faint vein
            vx = sx + 6 + int(hn(slab, 1, 15) * 18)
            y = TIDE_Y + 6 + int(hn(slab, 2, 15) * 12)
            for _ in range(14 + int(hn(slab, 3, 15) * 26)):
                if y >= SKIRT_Y - 2:
                    break
                p.put(vx, y, "marble_03")
                y += 1
                if hn(slab, y, 16) < 0.3:
                    vx += 1 if hn(slab, y, 17) < 0.5 else -1
                vx = max(sx + 3, min(sx + 28, vx))
    for x in range(FIELD_X0, FIELD_X1):
        p.put(x, SLAB_Y, "marble_01")                                 # the rail's cast shadow
        p.put(x, SLAB_Y + 1, "marble_02")
    # The old water line: a flat limescale band, thicker in places, a brown ring under it, a few short
    # authored runs. Not a fringe.
    for x in range(FIELD_X0, FIELD_X1):
        thick = hn(x // 23, 0, 21) < 0.45 or hn((x + 9) // 37, 1, 21) < 0.3
        p.put(x, TIDE_Y, "marble_05")
        p.put(x, TIDE_Y + 1, "tile_05" if hn(x // 3, 2, 21) < 0.7 else "marble_05")
        if thick:
            p.put(x, TIDE_Y + 2, "marble_05")
        if hn(x // 5, 3, 21) < 0.6:
            p.put(x, TIDE_Y + (3 if thick else 2), "iron_05" if hn(x // 2, 4, 21) < 0.5 else "marble_02")
    for x, length in ((118, 5), (246, 3), (455, 6), (668, 7), (873, 4), (1001, 5)):
        for d in range(length):
            p.put(x, TIDE_Y + 2 + d, "marble_05")
            if d < 2:
                p.put(x + 1, TIDE_Y + 2 + d, "marble_05")
    # ---- skirting: a darker plain course with a lit arris
    for y in range(SKIRT_Y, BACK):
        for x in range(FIELD_X0, FIELD_X1):
            p.put(x, y, "marble_03")
    for x in range(FIELD_X0, FIELD_X1):
        p.put(x, SKIRT_Y, "marble_05")
        p.put(x, SKIRT_Y + 1, "marble_04")
        p.put(x, BACK - 1, "marble_01")
        if (x - FIELD_X0) % 64 == 63:
            for y in range(SKIRT_Y + 1, BACK - 1):
                p.put(x, y, "marble_02")
    # ---- what stands off the wall throws a shadow on it (the wall's own colours, a step or two down)
    for sx, sy, sw in SHELVES:
        for x in range(sx + 1, sx + sw + 3):
            for d in range(7):
                if d < 3 or (d < 5 and bayer(x, d) < 0.6) or bayer(x, d) < 0.25:
                    p.put(x, sy + 12 + d, shade(p.get(x, sy + 12 + d), 2 if d < 2 else 1))
    tx0, ty0, tw, th = TANK
    for y in range(CEIL + 8, ty0 + th + 8):
        for x in list(range(tx0 - 9, tx0)) + list(range(tx0 + tw, tx0 + tw + 4)):
            left = x < tx0
            reach = (tx0 - x) if left else (x - tx0 - tw + 1) * 2
            if y >= ty0 + th and not (tx0 - 9 <= x < tx0 + tw + 4):
                continue
            if reach <= 4 or bayer(x, y) < (0.75 if reach <= 6 else 0.3):
                p.put(x, y, shade(p.get(x, y), 2 if reach <= 3 else 1))
    for y in range(ty0 + th, ty0 + th + 7):
        for x in range(tx0, tx0 + tw):
            d = y - ty0 - th
            if d < 3 or bayer(x, y) < (0.6 if d < 5 else 0.25):
                p.put(x, y, shade(p.get(x, y), 2 if d < 2 else 1))
    # ---- the showers are dry: nothing under a rose but the rust of its wall plate (a pale wedge under
    # it, tried twice, read as spray)
    for k, rx in enumerate(ROSES):
        for x in range(rx - 3, rx + 3):
            if hn(x, k, 43) < 0.7:
                p.put(x, ROSE_Y + 8, "iron_05")
    # ---- the jambs
    bullnose_v(p, WALL_X0, CEIL, BACK)
    bullnose_v(p, WALL_X1 - 8, CEIL, BACK)
    return p


_WALL: Pic | None = None


def wall() -> Pic:
    global _WALL
    if _WALL is None:
        _WALL = paint_wall()
    return _WALL


def p_wall_panels() -> list[tuple[int, Canvas]]:
    """The wall as four panels (layout x, canvas); the niche's cells are left open for the far strip."""
    out = []
    x = WALL_X0
    for w in (256, 256, 256, 240):
        cv = wall().panel(x, w)
        nx, ny, nw, nh = NICHE
        for yy in range(ny - CEIL, ny - CEIL + nh):
            for xx in range(max(0, nx - x), min(w, nx + nw - x)):
                cv.p[yy][xx] = None
        out.append((x, cv))
        x += w
    return out


def p_entry_brick() -> Canvas:
    """The brick the room was torn out of, at the entry (x 16..64, y 352..560): the catacomb's bond and
    ramp, with the torch's light painted on the wall it hangs on. The pool falls off in ordered dither,
    so no course ends in a hard lit edge."""
    p = Pic(16, CEIL, 48, BACK - CEIL)
    for y in range(CEIL, BACK):
        for x in range(16, 64):
            row = (y - CEIL) // 8
            bx = (x + (8 if row % 2 else 0)) // 16
            d = math.hypot(x - TORCH[0], (y - (TORCH[1] + 6)) * 0.9)
            pool = max(0.0, 1.0 - (d / 118.0) ** 2) ** 2
            depth = (y - CEIL) / float(BACK - CEIL)
            t = 2.3 + 0.9 * depth + 4.3 * pool + (hn(bx, row, 51) - 0.5) * 1.3 + (bayer(x, y) - 0.5) * 0.45
            mortar = (y - CEIL) % 8 == 7 or (x + (8 if row % 2 else 0)) % 16 == 15
            if mortar:
                p.put(x, y, C("mortar", 1 + 3.4 * pool + depth))
            else:
                p.put(x, y, C("brick", max(1, min(9, round(t)))))
    for y in range(CEIL, CEIL + 3):                              # the ceiling's shadow on the top course
        for x in range(16, 64):
            p.put(x, y, shade(p.get(x, y), 2 - (y - CEIL) // 2))
    return p.cv


# ---------------------------------------------------------------------------
# The floor: two pictures across the room.
#   the surround, y 560..580: pale stone flags in three courses (the third runs on to the coping)
#   the pool, y 580..672: 4 px of the flags, the bullnosed coping, the gutter course, then the drained
#   basin's wall: cream tile going down into the dark, one old water line
# ---------------------------------------------------------------------------
FLOOR_X0, FLOOR_X1 = 16, 1136
COURSES = [(560, 566, 0), (566, 573, 8), (573, 584, 0)]          # (top, bottom, joint stagger)
FLAG_CRACKS = [(214, 1), (498, 2), (771, 1), (905, 2), (1070, 1)]  # (x, course) of the cracked flags
POOL_TIDE = 609


def flag_colour(x: int, y: int) -> str:
    for ci, (y0, y1, stagger) in enumerate(COURSES):
        if y0 <= y < y1:
            slab = (x + stagger) // 16
            r = hn(slab, ci, 71)
            tone = "tile_02"
            if r < 0.2:
                tone = "tile_mid_02"
            elif r > 0.84:
                tone = "tile_mid_01"
            if y == y1 - 1 or (x + stagger) % 16 == 15:
                tone = "tile_01"
            return tone
    return "tile_02"


def paint_flags(p: Pic, y0: int, y1: int) -> None:
    for y in range(y0, y1):
        for x in range(FLOOR_X0, FLOOR_X1):
            p.put(x, y, flag_colour(x, y))
    for x, course in FLAG_CRACKS:
        cy0, cy1, _ = COURSES[course]
        cx = x
        for y in range(cy0, cy1 - 1):
            if y0 <= y < y1:
                p.put(cx, y, "tile_01")
            if hn(x, y, 72) < 0.5:
                cx += 1 if hn(x, y, 73) < 0.5 else -1


def paint_deck() -> Pic:
    p = Pic(FLOOR_X0, BACK, FLOOR_X1 - FLOOR_X0, WALK - BACK)
    paint_flags(p, BACK, WALK)
    for x in range(FLOOR_X0, FLOOR_X1):
        p.put(x, BACK, "tile_00")                                 # the skirting's contact shadow
        p.put(x, BACK + 1, shade(p.get(x, BACK + 1), 1))
    return p


def paint_pool() -> Pic:
    p = Pic(FLOOR_X0, WALK, FLOOR_X1 - FLOOR_X0, 92)
    paint_flags(p, WALK, WALK + 4)
    y = WALK + 4                                                  # the coping: a lit nose, a dark underside
    for dy, t in enumerate(["tile_05", "tile_04", "tile_04", "tile_03", "tile_03", "tile_02", "tile_01",
                            "tile_00"]):
        for x in range(FLOOR_X0, FLOOR_X1):
            p.put(x, y + dy, t)
    for x in range(FLOOR_X0, FLOOR_X1):
        if (x - 5) % 48 == 47:
            for dy in range(1, 7):
                p.put(x, y + dy, "tile_01")
    y += 8                                                        # the gutter course
    for dy, t in enumerate([0, 1, 2, 3, 2, 2, 1, 0]):
        for x in range(FLOOR_X0, FLOOR_X1):
            p.put(x, y + dy, C("tile_green", t))
    for x in range(FLOOR_X0, FLOOR_X1):
        if x % 16 == 7:
            for dy in range(1, 7):
                p.put(x, y + dy, C("tile_green", 0))
    y += 8                                                        # the basin wall, 8 px tile, row by row darker
    rows = [("tile_mid_01", "tile_01"), ("tile_mid_01", "tile_01"), ("tile_01", "tile_mid_00"),
            ("tile_01", "tile_mid_00"), ("tile_mid_00", "tile_00"), ("tile_00", "gal_02"),
            ("gal_02", "gal_01"), ("gal_01", "gal_00"), ("gal_01", "gal_00")]
    for i, (face, grout) in enumerate(rows):
        for yy in range(y + i * 8, min(y + i * 8 + 8, WALK + 92)):
            for x in range(FLOOR_X0, FLOOR_X1):
                p.put(x, yy, grout if x % 8 == 7 or (yy - y) % 8 == 7 else face)
    # The old water line, as on the wall: a flat band, a ring, a few authored runs.
    for x in range(FLOOR_X0, FLOOR_X1):
        thick = hn(x // 29, 0, 81) < 0.4
        p.put(x, POOL_TIDE, "tile_03")
        p.put(x, POOL_TIDE + 1, "tile_04" if hn(x // 3, 1, 81) < 0.65 else "tile_03")
        if thick:
            p.put(x, POOL_TIDE + 2, "tile_03")
        if hn(x // 5, 2, 81) < 0.6:
            p.put(x, POOL_TIDE + (3 if thick else 2), "iron_04")
    for x, length in ((91, 7), (305, 4), (388, 9), (617, 5), (842, 8), (959, 4)):
        for d in range(length):
            p.put(x, POOL_TIDE + 2 + d, "tile_03" if d < 4 else "tile_02")
    # Tiles that came off the basin wall, in two places.
    for tx, ty in ((30, 1), (31, 1), (31, 2), (84, 0), (85, 0), (84, 1), (121, 2)):
        for dy in range(8):
            for dx in range(8):
                xx, yy = FLOOR_X0 + tx * 8 + dx, y + ty * 8 + dy
                p.put(xx, yy, shade(rows[ty][0], 3 if dy == 0 or dx == 0 else 2))
    return p


# The plain tiles under the pictures: fallbacks of the same materials, one cell per row of the wall and
# one per floor family (no pattern to repeat).
FLOOR_FAMILIES = ["deck_back", "deck_front", "face_a", "face_b", "fill_1", "fill_2"]


def wall_tiles() -> Canvas:
    """16 x 224: the wall's 13 rows at a plain column, and the void over the ceiling."""
    cv = Canvas(T, WALL_ROWS * T + T)
    p = Pic(0, 0, T, WALL_ROWS * T)
    bullnose_h(p, 0, T, 0)
    for y in range(8, RAIL_Y - CEIL):
        for x in range(T):
            face, grout = GLAZE[2]
            p.put(x, y, grout if x % 8 == 7 or y % 8 == 7 else face)
    bullnose_h(p, 0, T, RAIL_Y - CEIL)
    for y in range(SLAB_Y - CEIL, SKIRT_Y - CEIL):
        for x in range(T):
            p.put(x, y, "marble_04")
    for y in range(SKIRT_Y - CEIL, BACK - CEIL):
        for x in range(T):
            p.put(x, y, "marble_03")
    cv.blit(p.cv, 0, 0)
    for y in range(T):
        for x in range(T):
            cv.put(x, WALL_ROWS * T + y, "gal_00")
    return cv


SHELF_ROWS = ["marble_03", "marble_03", "tile_04", "tile_04",        # the slab's top, seen from above
              "tile_05", "tile_05",                                    # its lit nose: the stand-on line
              "marble_02", "marble_02", "marble_02", "marble_02", "marble_02", "marble_02", "marble_02",
              "marble_02", "marble_01", "marble_00"]                   # the front, two steps under the wainscot


def floor_tiles() -> Canvas:
    """48 x 112: one plain cell per floor family (rows 0..5), then the shelf's left end, middle and right end."""
    cv = Canvas(3 * T, 7 * T)
    deck = paint_deck()
    pool = paint_pool()
    for c in range(3):
        for y in range(T):
            for x in range(T):
                cv.put(c * T + x, y, deck.get(FLOOR_X0 + 16 + x, BACK + y))
                cv.put(c * T + x, T + y, deck.get(FLOOR_X0 + 16 + x, BACK + T + y) if y < 4
                       else pool.get(FLOOR_X0 + 16 + x, BACK + T + y))
                for k in range(4):
                    yy = BACK + (2 + k) * T + y
                    cv.put(c * T + x, (2 + k) * T + y, pool.get(FLOOR_X0 + 16 + x, yy) or "gal_00")
    for i in range(3):
        x0 = i * T
        for x in range(x0, x0 + T):
            for y, c in enumerate(SHELF_ROWS):
                cv.put(x, 6 * T + y, c)
        if i == 0:
            for y in range(2, T):
                cv.put(x0, 6 * T + y, "marble_03" if y < 14 else "marble_01")
        if i == 2:
            for y in range(2, T):
                cv.put(x0 + T - 1, 6 * T + y, "marble_01" if y < 14 else "marble_00")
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


BULKHEAD_ART = [
    "..iiiiiiiiii..",
    ".iwwwwwwwwwwi.",
    "iwWiWWiWWiWWwi",
    "iwWiWWiWWiWWwi",
    "iwWiWWiWWiWWwi",
    ".iwwwwwwwwwwi.",
    "..iiiiiiiiii..",
    "....iIIIIi....",
]


def p_bulkhead() -> Canvas:
    """The caged bulkhead lamp on the tile over pocket B's shelf, 14 x 8: yellowed glass behind iron bars."""
    cv = Canvas(14, len(BULKHEAD_ART))
    art(cv, 0, 0, BULKHEAD_ART, {"i": "iron_02", "I": "iron_04", "w": "glass_00", "W": "glass_01"})
    return cv


def p_cistern() -> Canvas:
    """The ceiling solid of the second Rot track, 80 x 144, as what a bath has there: the showers' header
    cistern, a galvanised drum hung from the ceiling on two straps. Hoops, a manhole plate, a sight glass,
    the outlet the header pipe leaves from. Its flat underside is the Rot Sticker's track."""
    cv = Canvas(80, 144)
    bands = [(0, 1, 1), (1, 3, 3), (3, 9, 4), (9, 56, 5), (56, 67, 4), (67, 75, 3), (75, 79, 2), (79, 80, 1)]

    def body(x: int, y: int) -> int:
        for a, b, t in bands:
            if a <= x < b:
                # an ordered-dither seam between neighbouring tones, two pixels wide
                if x - a < 2 and a > 0 and bayer(x, y) < 0.5:
                    return [t2 for a2, b2, t2 in bands if b2 == a][0]
                return t
        return 0

    for y in range(6, 144):
        for x in range(80):
            if y < 9 and (x < 9 - y or x > 70 + y):                # the drum's shouldered top
                continue
            cv.put(x, y, C("marble", body(x, y)))
    for x in range(3, 77):
        cv.put(x, 6, "marble_02")
    for y in range(10, 140):                                      # the drum's long highlight
        cv.put(31, y, "tile_05")
        if y % 3:
            cv.put(32, y, "tile_05")
    for hy in (16, 72, 128):                                      # riveted hoops
        for x in range(80):
            cv.put(x, hy - 1, C("marble", body(x, hy) + 1))
            for d in range(4):
                cv.put(x, hy + d, C("marble", max(0, body(x, hy) - 1)))
            cv.put(x, hy + 4, C("marble", max(0, body(x, hy) - 2)))
            if x % 8 == 4:
                cv.put(x, hy + 1, C("marble", min(5, body(x, hy) + 1)))
        for x in (11, 29, 52, 67):                                # what the rivets wept
            for d in range(2 + int(hn(x, hy, 91) * 7)):
                if hn(x, hy + d, 92) < 0.75:
                    cv.put(x, hy + 5 + d, "iron_05")
    for sx in (12, 64):                                           # the straps to the ceiling
        for y in range(0, 16):
            cv.put(sx, y, "iron_03")
            cv.put(sx + 1, y, "iron_05")
            cv.put(sx + 2, y, "iron_03")
            cv.put(sx + 3, y, "iron_01")
        for x in range(sx - 1, sx + 5):
            cv.put(x, 0, "iron_04")
            cv.put(x, 1, "iron_02")
    mx, my = 30, 44                                               # the manhole plate
    for y in range(my - 9, my + 10):
        for x in range(mx - 13, mx + 14):
            d = ((x - mx) / 13.0) ** 2 + ((y - my) / 9.0) ** 2
            if d < 1.0:
                cv.put(x, y, C("marble", 1) if d > 0.78 else C("marble", max(1, body(x, y) - 1)))
    for bx, by in ((mx - 9, my), (mx + 9, my), (mx, my - 6), (mx, my + 6)):
        cv.put(bx, by, "marble_05")
        cv.put(bx, by + 1, "marble_01")
    gx = 61                                                       # the sight glass
    for y in range(86, 118):
        cv.put(gx, y, "glass_00")
        cv.put(gx + 1, y, "glass_01" if y < 96 else "glass_00")
        cv.put(gx + 2, y, "marble_01")
    for y in (84, 85, 118, 119):
        for x in range(gx - 1, gx + 4):
            cv.put(x, y, "brass_03" if y in (84, 118) else "brass_01")
    oy = HEADER_Y - TANK[1]                                       # the outlet, on the header's line
    for y in range(oy - 3, oy + 6):
        for x in range(72, 80):
            cv.put(x, y, "brass_02" if y in (oy - 3, oy + 5) or x == 72 else "brass_04")
    for x in range(73, 80):
        cv.put(x, oy, "brass_05")
    for x in range(80):                                           # the rim and the dark underside
        cv.put(x, 140, C("marble", max(0, body(x, 140) - 1)))
        cv.put(x, 141, "marble_01")
        cv.put(x, 142, "marble_00")
        cv.put(x, 143, "gal_00")
    return cv


SHOWERS = (TANK[0] + TANK[2], HEADER_Y - 4, 220, 62)             # the header and its three drops (layout rect)
ROSE_ART = ["..bBBb..", ".bBHHBb.", "bBHHHHBb", "bBBBBBBb", "bbbbbbbb", "i.i.i.i."]


def p_showers() -> Canvas:
    """The dry showers of pocket C: a brass header from the cistern along the tile, three drops down
    over the wainscot, a stop tap on each, a rose at head height. No water; what it left on the marble is
    in the wall picture."""
    x0, y0, w, h = SHOWERS
    cv = Canvas(w, h)
    hy = HEADER_Y - y0
    last = ROSES[-1] - x0
    for x in range(0, last + 2):                                  # the header
        cv.put(x, hy, "brass_05")
        cv.put(x, hy + 1, "brass_03")
        cv.put(x, hy + 2, "brass_01")
    for cx in (34, 86, 136, 184):                                 # wall clamps
        for y in range(hy - 2, hy + 5):
            cv.put(cx, y, "iron_02")
            cv.put(cx + 1, y, "iron_04" if y in (hy - 2, hy + 4) else "iron_02")
    for rx in ROSES:
        lx = rx - x0
        top = hy + 3 if rx != ROSES[-1] else hy + 1
        for y in range(top, ROSE_Y - y0):                         # the drop
            cv.put(lx - 1, y, "brass_05")
            cv.put(lx, y, "brass_02")
        ty = RAIL_Y + 12 - y0                                     # the stop tap, under the rail
        for x in range(lx - 3, lx + 3):
            cv.put(x, ty, "brass_04")
            cv.put(x, ty + 1, "brass_01")
        cv.put(lx - 4, ty, "brass_06")
        art(cv, lx - 4, ROSE_Y - y0, ROSE_ART, {"b": "brass_02", "B": "brass_04", "H": "brass_06",
                                                "i": "iron_01"})
    return cv


CORBEL = [
    "LMMMMMMM",
    "LMMMMMMD",
    "LMMMMMD.",
    "LMMMMD..",
    "LMMMD...",
    "LMMD....",
    "LMD.....",
    "LD......",
]


def p_corbel(flip: bool) -> Canvas:
    """A stone corbel under a shelf end, 8 x 8: the shelf's own stone, so the dark Rot Sticker that waits
    by it stays a separate shape."""
    cv = Canvas(8, len(CORBEL))
    art(cv, 0, 0, CORBEL, {"L": "marble_03", "M": "marble_02", "D": "marble_01"})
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


FAR_Y = 400                      # the far strip's top (layout y)
FAR_W, FAR_H = 384, 112


def p_niche() -> Canvas:
    """The landmark, `bath_pool_niche`: a round-headed opening in the bath hall's wall, a bottle-green
    bullnose surround springing from the dado rail, a stone sill on the wainscot. Through it: the drained
    main pool (the far strip). The piece continues the wall inside its rect and is opaque everywhere but
    the opening; under the sill it is nothing but wainscot, because that is where the fight stands."""
    x0, y0, w, h = NICHE
    cv = Canvas(w, h)
    for y in range(h):
        for x in range(w):
            cv.put(x, y, wall().get(x0 + x, y0 + y))
    cx = w // 2
    spring = RAIL_Y - y0                 # the arch springs from the rail's top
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
    """`bath_hall_far`, the room's far layer (parallax 0.35), seen only through the niche: the drained main
    pool in profile. One plain far wall, one coping line, and under it the empty basin: the entry steps
    with their handrail at the shallow end, the floor falling to the deep end, the end wall, a ladder that
    comes up over the coping, one water ring, a springboard. Few horizontals, so it is a pool and not a
    shutter. Periodic in x (384 px: a pier, then the basin); every feature lies inside the strip."""
    cv = Canvas(FAR_W, FAR_H)
    coping = 50
    shallow, deep = 76, 100                 # the basin floor's line at the shallow and the deep end
    x_steps, x_slope0, x_slope1, x_end = 44, 84, 300, 344

    def floor_y(x: int) -> int:
        if x < x_slope0:
            return shallow
        if x >= x_slope1:
            return deep
        return shallow + (deep - shallow) * (x - x_slope0) // (x_slope1 - x_slope0)

    for y in range(FAR_H):
        for x in range(FAR_W):
            in_basin = x_steps <= x < x_end
            if y < coping - 2:
                c = "tile_mid_00"                                 # the far wall of the hall, in dusk
            elif y < coping:
                c = "tile_02"                                     # the far surround, a sliver
            elif not in_basin:
                c = "tile_01" if y < coping + 2 else "tile_mid_00"  # the pier between basins
            elif y < coping + 3:
                c = ["tile_04", "tile_02", "tile_00"][y - coping]   # the coping's nose
            elif y < floor_y(x):
                c = "tile_mid_01" if y < coping + 16 else "tile_01"  # the basin's far wall
            elif y < floor_y(x) + 2:
                c = "tile_00"                                     # its foot, in shadow
            else:
                c = "tile_mid_02" if y > floor_y(x) + 10 else "tile_02"  # the dry basin floor
            cv.put(x, y, c)
    for x in range(FAR_W):                                        # the far wall's dado, one quiet line
        cv.put(x, 30, "tile_green_01")
    # The shallow end: four tiled steps down from the coping, and their handrail.
    for k in range(4):
        sx = x_steps + k * 10
        sy = coping + 3 + k * 6
        for x in range(sx, x_slope0):
            for y in range(sy, shallow):
                cv.put(x, y, "tile_mid_01")
            cv.put(x, sy, "tile_04")
            cv.put(x, sy + 1, "tile_03")
        for y in range(sy + 2, shallow):
            cv.put(sx, y, "tile_00")
    for x in range(x_steps, x_slope0):
        for y in range(shallow, shallow + 2):
            cv.put(x, y, "tile_00")
    for k in range(40):                                           # the handrail follows the steps
        cv.put(x_steps - 2 + k, coping - 12 + (k * 6) // 10, "tile_05")
        cv.put(x_steps - 2 + k, coping - 11 + (k * 6) // 10, "tile_01")
    for px, top in ((x_steps - 2, coping - 12), (x_steps + 18, coping), (x_steps + 37, coping + 11)):
        for y in range(top, top + 14):
            cv.put(px, y, "tile_04")
            cv.put(px + 1, y, "tile_00")
    # The deep end's wall, turning toward the viewer.
    for y in range(coping + 3, deep + 14):
        for x in range(x_end - 10, x_end):
            cv.put(x, y, "tile_01" if (y - coping) % 8 != 7 else "tile_mid_00")
        cv.put(x_end - 10, y, "tile_00")
    for x in range(x_end - 10, x_end):
        for dy, c in enumerate(["tile_04", "tile_02", "tile_00"]):
            cv.put(x, coping + dy, c)
    # One old water ring on the basin's far wall, with a few dry runs.
    for x in range(x_slope0, x_end - 10):
        y = coping + 9 + (1 if hn(x // 11, 0, 121) < 0.4 else 0)
        if y < floor_y(x) - 2:
            cv.put(x, y, "tile_04")
            if hn(x // 3, 1, 122) < 0.6:
                cv.put(x, y + 1, "tile_mid_00")
    for x, n in ((118, 5), (171, 8), (236, 4), (289, 9)):
        for d in range(n):
            cv.put(x, coping + 11 + d, "tile_03")
    # The ladder: two rails that come up over the coping in hoops, treads down to the floor.
    lx = 104
    for ox in (0, 10):
        for y in range(coping - 13, floor_y(lx)):
            cv.put(lx + ox, y, "tile_05" if y < coping + 6 else "tile_03")
            cv.put(lx + ox + 1, y, "tile_00")
        cv.put(lx + ox + 1, coping - 14, "tile_05")
        cv.put(lx + ox + 2, coping - 14, "tile_05")
        for y in range(coping - 13, coping - 2):
            cv.put(lx + ox + 3, y, "tile_03")
    for y in range(coping + 8, floor_y(lx) - 2, 7):
        for x in range(lx + 2, lx + 10):
            cv.put(x, y, "tile_04")
            cv.put(x, y + 1, "tile_00")
    # The lane line on the basin floor, following the slope; a floor drain at the deep end.
    for x in range(x_slope0, x_end - 10):
        cv.put(x, floor_y(x) + 7, "tile_green_02")
        cv.put(x, floor_y(x) + 8, "tile_green_02")
    for x in range(306, 322):
        cv.put(x, deep + 4, "tile_00")
        cv.put(x, deep + 5, "tile_01" if x % 2 else "tile_00")
    # The springboard over the deep end.
    sx = 268
    for y in range(coping - 10, coping):
        for dx in (0, 1, 10, 11):
            cv.put(sx + dx, y, "iron_02" if dx in (0, 10) else "iron_04")
    for x in range(sx - 4, sx + 40):
        cv.put(x, coping - 12, "tile_04")
        cv.put(x, coping - 11, "tile_02")
        cv.put(x, coping - 10, "iron_01")
    # Two dark doorways in the far wall, and the far lamp on its rod.
    for dx0 in (8, 200):
        for y in range(8, coping - 2):
            for dx in range(18):
                top = 8 + int(9 - math.sqrt(max(0.0, 81 - (dx - 8.5) ** 2)))
                if y >= top:
                    cv.put(dx0 + dx, y, "tile_00" if dx in (0, 17) or y == top else "gal_03")
    lx = 150
    for y in range(0, 12):
        cv.put(lx, y, "iron_02")
    for dy, half in enumerate((1, 2, 3, 4)):
        for dx in range(-half, half + 1):
            cv.put(lx + dx, 12 + dy, "tile_green_01" if abs(dx) == half else "tile_green_02")
    for dx in range(-2, 3):
        cv.put(lx + dx, 16, "glass_01")
    return cv


CANE = [
    "..LLL..",
    ".LMMML.",
    "LMDDDML",
]
STEEL = {"L": "tile_05", "M": "marble_03", "D": "marble_01"}


def p_ladder_top() -> Canvas:
    """The pool ladder's handrails, 21 x 34, foreground: two steel canes that come up out of the pool, arc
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


def p_ring_post() -> Canvas:
    """A life ring on its post at the pool's edge, 16 x 44, foreground: faded red and cream, an iron post
    with a hook. Nobody climbs it."""
    cv = Canvas(16, 44)
    for y in range(2, 44):
        cv.put(7, y, "iron_03")
        cv.put(8, y, "iron_05")
        cv.put(9, y, "iron_01")
    for x in range(4, 13):
        cv.put(x, 42, "iron_04")
        cv.put(x, 43, "iron_01")
    for x in range(6, 11):
        cv.put(x, 2, "iron_04")
    for y in range(16):
        for x in range(16):
            d = math.hypot(x - 7.5, y - 7.5)
            if 3.6 <= d < 8.0:
                ang = math.degrees(math.atan2(y - 7.5, x - 7.5)) % 360
                red = int((ang + 45) // 90) % 2 == 0
                if d > 7.0 or d < 4.4:
                    c = "brick_05" if red else "tile_02"
                else:
                    c = "brick_08" if red else "tile_05"
                cv.put(x, 6 + y, c)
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

    def add(self, name: str, cv: Canvas, tidy: bool = False) -> None:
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


WALL_PANELS: list[tuple[str, int]] = []        # (piece id, layout x), filled by build()
DECK_PANELS: list[tuple[str, int]] = []
POOL_PANELS: list[tuple[str, int]] = []
FLOOR_PANEL_W = 224


def build() -> dict:
    """Everything the kit is made of: the two tilesets (canvas, tile ids) and the piece atlases."""
    wall_ids = [f"bath_wall_r{r:02d}" for r in range(WALL_ROWS)] + ["bath_void"]
    floor_ids: list[str] = []
    for fam in FLOOR_FAMILIES:
        floor_ids += [f"bath_{fam}_{c + 1}" for c in range(3)]
    floor_ids += ["bath_shelf_l", "bath_shelf_m", "bath_shelf_r"]

    wallart = Atlas(1011)
    WALL_PANELS.clear()
    for i, (x, cv) in enumerate(p_wall_panels()):
        WALL_PANELS.append((f"bath_wall_panel_{i + 1}", x))
        wallart.add(f"bath_wall_panel_{i + 1}", cv)

    floorart = Atlas(5 * FLOOR_PANEL_W + 4)
    deck, pool = paint_deck(), paint_pool()
    DECK_PANELS.clear()
    POOL_PANELS.clear()
    for i in range(5):
        x = FLOOR_X0 + i * FLOOR_PANEL_W
        DECK_PANELS.append((f"bath_deck_panel_{i + 1}", x))
        floorart.add(f"bath_deck_panel_{i + 1}", deck.panel(x, FLOOR_PANEL_W))
    for i in range(5):
        x = FLOOR_X0 + i * FLOOR_PANEL_W
        POOL_PANELS.append((f"bath_pool_panel_{i + 1}", x))
        floorart.add(f"bath_pool_panel_{i + 1}", pool.panel(x, FLOOR_PANEL_W))

    structure = Atlas(512)
    structure.add("bath_ceiling", p_ceiling())
    structure.add("bath_entry_brick", p_entry_brick())
    structure.add("bath_cistern", p_cistern())
    structure.add("bath_pool_niche", p_niche())
    structure.add("bath_ladder_low", p_ladder_low())
    structure.add("bath_corbel_l", p_corbel(False))
    structure.add("bath_corbel_r", p_corbel(True))
    structure.add("bath_showers", p_showers())
    props = Atlas(128)
    props.add("bath_lamp", p_lamp(), tidy=True)
    props.add("bath_grate", p_grate(), tidy=True)
    props.add("bath_ladder", p_ladder_top())
    props.add("bath_bulkhead", p_bulkhead())
    props.add("bath_ring_post", p_ring_post())
    far = Atlas(FAR_W)
    far.add("bath_hall_far", p_far())

    return {
        "wall": (wall_tiles(), wall_ids),
        "floor": (floor_tiles(), floor_ids),
        "wallart": wallart,
        "floorart": floorart,
        "structure": structure,
        "props": props,
        "far": far,
    }


# ---------------------------------------------------------------------------
# Contract
# ---------------------------------------------------------------------------
ATLASES = {
    "floor01_baths_wall": ("assets/source/terrain/floor01/baths_wall", "tileset",
                           "the Dry Baths backwall tiles (the plain wall under the wall panels)"),
    "floor01_baths_floor": ("assets/source/terrain/floor01/baths_floor", "tileset",
                            "the Dry Baths collision tiles: the plain floor under the floor panels, and the "
                            "stone shelves"),
    "floor01_baths_wallart": ("assets/source/terrain/floor01/baths_wallart", "decor_atlas",
                              "the Dry Baths wall, one picture across the room in four panels: cap, cream "
                              "glazed tile with the lamps' light and its wear, dado rail, marble wainscot"),
    "floor01_baths_floorart": ("assets/source/terrain/floor01/baths_floorart", "decor_atlas",
                               "the Dry Baths floor, one picture across the room in panels: the pool "
                               "surround, its coping, the gutter course and the drained pool's wall"),
    "floor01_baths_structure": ("assets/source/props/floor01/baths_structure", "decor_atlas",
                                "the Dry Baths structure pieces"),
    "floor01_baths_props": ("assets/source/props/floor01/baths_props", "decor_atlas",
                            "the Dry Baths props and foreground pieces"),
    "floor01_baths_far": ("assets/source/terrain/floor01/baths_far", "decor_atlas",
                          "the Dry Baths far layer: the drained main pool seen through the niche"),
}

LAMP_LIGHT = "#d6efe6"
BULKHEAD_LIGHT = "#e2ecc6"
PIECES = {
    # id: (atlas, layer, anchor_kind, structural, edge_ok, anchor px, anchor name, extra)
    "bath_ceiling": ("floor01_baths_structure", "structure", "ceiling", True, True, [0, 0],
                     "top_left inside the lane ceiling slab (y 336)", {"opaque": True}),
    "bath_entry_brick": ("floor01_baths_structure", "backwall_decal", "free", False, False, [0, 0],
                         "top_left on the ceiling underside at x 16: the entry's brick, lit by its torch",
                         {"opaque": True}),
    "bath_cistern": ("floor01_baths_structure", "structure", "ceiling", True, False, [0, 0],
                     "top_left on the ceiling underside, over the ceiling solid of the second Rot track", {}),
    "bath_corbel_l": ("floor01_baths_structure", "structure", "wall", False, False, [0, 0],
                      "top_left under a shelf's left end", {}),
    "bath_corbel_r": ("floor01_baths_structure", "structure", "wall", False, False, [0, 0],
                      "top_left under a shelf's right end", {}),
    "bath_showers": ("floor01_baths_structure", "structure", "wall", False, False, [0, 0],
                     "top_left at the cistern's outlet (the header's line less 4 px)", {}),
    "bath_lamp": ("floor01_baths_props", "prop", "hang", False, False, [12, 0],
                  "top centre on the ceiling underside (the rod is part of the piece)", {
                      "lights": [
                          {"id": "wall", "offset": [12, 84], "colour": LAMP_LIGHT, "radius": 120,
                           "intensity": 0.5, "squash_y": 0.9, "group": "scene"},
                          {"id": "cone", "offset": [12, 166], "colour": LAMP_LIGHT, "radius": 180,
                           "intensity": 0.6, "squash_y": 0.62, "group": "scene"},
                          {"id": "floor_pool", "offset": [12, 27], "project": "walk_line", "project_dy": -6,
                           "squash_y": 0.3, "colour": LAMP_LIGHT, "radius": 150, "intensity": 0.4,
                           "group": "scene"},
                          {"id": "bulb", "offset": [12, 27], "colour": LAMP_LIGHT, "radius": 48,
                           "intensity": 0.3, "glow": {"radius": 20, "additive": 0.22}, "group": "scene"},
                      ]}),
    "bath_bulkhead": ("floor01_baths_props", "prop", "wall", False, False, [7, 3],
                      "centre on the tile field over pocket B's shelf", {
                          "lights": [
                              {"id": "pool", "offset": [7, 44], "colour": BULKHEAD_LIGHT, "radius": 120,
                               "intensity": 0.55, "squash_y": 0.8, "group": "scene"},
                              {"id": "glass", "offset": [7, 3], "colour": BULKHEAD_LIGHT, "radius": 40,
                               "intensity": 0.3, "glow": {"radius": 12, "additive": 0.12}, "group": "scene"},
                          ]}),
    "bath_grate": ("floor01_baths_props", "prop", "floor", False, False, [14, 3],
                   "centre on the surround", {}),
    "bath_ladder": ("floor01_baths_props", "foreground", "floor", False, False, [10, 33],
                    "bottom centre on the coping's front edge (walking line + 4)", {}),
    "bath_ring_post": ("floor01_baths_props", "foreground", "floor", False, False, [8, 43],
                       "bottom centre on the coping's front edge (walking line + 4)", {}),
    "bath_ladder_low": ("floor01_baths_structure", "structure", "floor", True, False, [10, 0],
                        "top centre on the walking line: a skin of the pool wall under bath_ladder", {}),
    "bath_pool_niche": ("floor01_baths_structure", "structure", "wall", True, False, [80, 160],
                        "bottom centre on the deck's back edge; whole cells (its backwall cells are empty)",
                        {}),
    "bath_hall_far": ("floor01_baths_far", "parallax_far", "free", False, True, [0, 0],
                      "strip top at layout y 400", {
                          "tile_x": True,
                          "lights": [
                              {"id": "far_lamp", "offset": [150, 44], "colour": LAMP_LIGHT, "radius": 90,
                               "intensity": 0.5, "glow": {"radius": 9, "additive": 0.2},
                               "group": "parallax_far"},
                          ]}),
}


def panel_pieces() -> dict:
    out = {}
    for i, (pid, _x) in enumerate(WALL_PANELS):
        extra = {"opaque": True} if i >= 2 else {}        # panels 1 and 2 hold the niche's opening
        out[pid] = ("floor01_baths_wallart", "backwall_decal", "free", False, False, [0, 0],
                    "top_left on the ceiling underside; the four panels butt from x 64", extra)
    for pid, _x in DECK_PANELS:
        out[pid] = ("floor01_baths_floorart", "structure", "floor", False, True, [0, 0],
                    "top_left on the deck's back edge; its bottom is the walking line", {"opaque": True})
    for pid, _x in POOL_PANELS:
        out[pid] = ("floor01_baths_floorart", "structure", "floor", True, True, [0, 0],
                    "top_left on the walking line: a skin of the floor solid's face", {"opaque": True})
    return out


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
    for key in ("wallart", "floorart", "structure", "props", "far"):
        rects.update(built[key].rects())
    pieces = dict(PIECES)
    pieces.update(panel_pieces())
    out = []
    for pid, (atlas, layer, kind, structural, edge_ok, anchor, anchor_name, extra) in pieces.items():
        d = {"id": pid, "atlas": atlas, "rect": rects[pid], "role": "prop" if layer == "prop" else layer,
             "layer": layer, "collidable": False, "anchor": anchor, "anchor_name": anchor_name,
             "grid_snap": 1, "grammar": ["A"]}
        if layer == "backwall_decal":
            d["role"] = "backwall"
            d["decal"] = True
        d.update(extra)
        d.update({"anchor_kind": kind, "structural": structural, "edge_ok": edge_ok})
        out.append(d)
    return out


# --- the room ---------------------------------------------------------------

def legend_of(ids: list[str]) -> dict[str, str]:
    """One printable ASCII character per tile id (the grids of the room_backdrop block)."""
    chars = [chr(c) for c in range(0x30, 0x7f) if chr(c) not in '.="\\']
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
                back[r][c] = leg["bath_void"]
            elif ENTRY_COLS[0] <= c <= ENTRY_COLS[1] or EXIT_COLS[0] <= c <= EXIT_COLS[1]:
                back[r][c] = "="
            elif (NICHE[0] <= c * T < NICHE[0] + NICHE[2]) and (NICHE[1] <= r * T < NICHE[1] + NICHE[3]):
                continue                           # the niche piece draws these cells; the far strip shows
            else:
                back[r][c] = leg[f"bath_wall_r{r - ROW_WALL0:02d}"]
    skin = [["."] * COLS for _ in range(ROWS)]
    for c in range(1, COLS - 1):
        k = c % 3 + 1
        for fam, r in zip(FLOOR_FAMILIES, range(FR - 1, FR + 5)):
            skin[r][c] = leg[f"bath_{fam}_{k}"]
        for r in range(FR + 5, ROWS):               # under the 640x360 view (a 16:10 view shows a row more)
            skin[r][c] = leg[f"bath_fill_2_{k}"]
    for x, y, w in SHELVES:
        r = (y - 4) // T
        c0, c1 = x // T, (x + w) // T
        for c in range(c0, c1):
            skin[r][c] = leg["bath_shelf_l" if c == c0 else ("bath_shelf_r" if c == c1 - 1 else "bath_shelf_m")]
    return ({ch: tid for tid, ch in leg.items()},
            ["".join(row) for row in back], ["".join(row) for row in skin])


def dressing() -> dict:
    place = []

    def put(layer, piece, x, y, **kw):
        place.append({"layer": layer, "piece": piece, "x": x, "y": y, **kw})

    put("backwall_decal", "bath_entry_brick", 16, CEIL)
    for pid, x in WALL_PANELS:
        put("backwall_decal", pid, x, CEIL)
    for x in list(range(16, 1072, 64)) + [1072]:   # 64 px runs between the end walls; the last overlaps
        put("structure", "bath_ceiling", x, CEIL - 16)
    for pid, x in DECK_PANELS:
        put("structure", pid, x, BACK)
    for pid, x in POOL_PANELS:
        put("structure", pid, x, WALK)
    put("structure", "bath_pool_niche", NICHE[0], NICHE[1])
    put("structure", "bath_cistern", TANK[0], TANK[1])
    put("structure", "bath_showers", SHOWERS[0], SHOWERS[1])
    for sx, sy, sw in SHELVES:
        put("structure", "bath_corbel_l", sx, sy + 12)
        put("structure", "bath_corbel_r", sx + sw - 8, sy + 12)
    put("structure", "bath_ladder_low", LADDER_X - 10, WALK)
    for lx in LAMPS:
        put("prop", "bath_lamp", lx - 12, CEIL)
    put("prop", "bath_bulkhead", BULKHEAD[0] - 7, BULKHEAD[1] - 3)
    put("prop", "torch_wall", TORCH[0] - 8, TORCH[1] - 18, frame_offset=0)
    for gx in GRATES:
        put("prop", "bath_grate", gx - 14, WALK - 15)
    put("foreground", "bath_ladder", LADDER_X - 10, WALK + 4 - 34)
    put("foreground", "bath_ring_post", RING_POST_X - 8, WALK + 4 - 44)
    return {
        "remove": ["pier_l", "pier_r", "arch_ring_a", "arch_ring_b", "arch_threshold", "arch_chain",
                   "pilaster_plain", "torch_wall", "torch_pool_a", "torch_pool_b", "torch_pool_a_m",
                   "torch_pool_b_m", "grime_a", "pier_spill_l", "door_timber"],
        "place": place,
        "parallax": {},
    }


def lighting() -> dict:
    return {
        "profile_id": "floor01_dry_baths_v2",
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
                          "pieces of Floor 01 room `hazards` and the room's backdrop (BD-TILE). The wall and "
                          "the floor are authored pictures in panels over plain tiles. The collision tiles "
                          "are skins: each has the collision data of the ENV-01 tile it replaces "
                          "(src/room_backdrop.rs refuses any other). `palette_extra` adds five ramps to the "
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
            "hazards": "room `hazards` only. The backdrop block and the panels are written for the "
                       "composer's 72 x 42 grid of that room; the skin never adds, drops or changes a "
                       "collision cell.",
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
