#!/usr/bin/env python3
"""Authoring record for ZONE-DESIGN-A: the zone 1 (Ossuary Breach) and zone 6 (Dry Baths) design art.

This deterministic *authoring aid* writes one editable ``pixel-grid-v1`` source per new piece to
``assets/source/props/floor01/zone_design_a/`` (grid sources only, like the AREA-HAZARDS-01B key
grids: no ``.ase``, no manifest, no export entry, so the existing exports stay byte-identical).
The design spec is ``docs/02-art/zone-ossuary-baths-01-spec.md``; the piece metadata (layer, pivot,
anchor, lights) is the ``PIECES`` table below and the spec's piece table.

Colours are named entries of the ``floor01-catacomb-v2`` ramps (``scripts/author_floor01_kit.py``)
plus the two ramps the spec requests for the bath tile (``tile``, cream glaze, and ``tile_green``,
bottle-green glaze). Pixels come from small deterministic painters (flat light per brick, block or
tile, quantised onto those ramps), the same "pixel shader" practice as the ENV-01 kit; nothing is
traced, cropped or resampled from any image. Each grid is cleaned before writing: no isolated
pixels and no enclosed transparent pockets (V17).

Usage::

    python3 scripts/author_zone_design_a.py            # write the grids
    python3 scripts/author_zone_design_a.py --check    # rebuild in memory, compare with the committed grids
"""
from __future__ import annotations

import argparse
import json
import math
import sys
from collections import Counter, deque
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import author_floor01_kit as kit  # noqa: E402  (ramps, grid keys)

OUT_DIR = ROOT / "assets/source/props/floor01/zone_design_a"

# ---------------------------------------------------------------------------
# Palette: the catacomb ramps plus the two requested bath-tile ramps (index 0 = darkest).
# ---------------------------------------------------------------------------
NEW_RAMPS = {
    "tile": ["#4a4d48", "#7b7e74", "#a9aa9c", "#c9c8b6", "#e2dfcb", "#f6f0dc"],
    "tile_green": ["#12241d", "#1d3d30", "#2a5a44", "#3f7d5c", "#74b08c"],
}
RAMPS = dict(kit.RAMPS)
RAMPS.update(NEW_RAMPS)


def C(ramp: str, i: int) -> str:
    """Colour name ``<ramp>_<ii>``, index clamped into the ramp."""
    n = len(RAMPS[ramp])
    return kit.colour_name(ramp, max(0, min(n - 1, int(i))))


def rgba(name: str) -> str:
    ramp, idx = name.rsplit("_", 1)
    return RAMPS[ramp][int(idx)] + "ff"


def hn(x: int, y: int, s: int = 0) -> float:
    """Deterministic hash noise in [0, 1)."""
    v = (x * 374761393 + y * 668265263 + s * 2246822519 + 0x9E3779B9) & 0xFFFFFFFF
    v = ((v ^ (v >> 13)) * 1274126177) & 0xFFFFFFFF
    v = (v ^ (v >> 16)) & 0xFFFFFFFF
    return (v & 0xFFFFFF) / float(0x1000000)


class Canvas:
    def __init__(self, w: int, h: int) -> None:
        self.w, self.h = w, h
        self.p: list[list[str | None]] = [[None] * w for _ in range(h)]

    def put(self, x, y, c) -> None:
        x, y = int(x), int(y)
        if c and 0 <= x < self.w and 0 <= y < self.h:
            self.p[y][x] = c

    def get(self, x, y):
        x, y = int(x), int(y)
        return self.p[y][x] if 0 <= x < self.w and 0 <= y < self.h else None

    def clear(self, x, y) -> None:
        if 0 <= x < self.w and 0 <= y < self.h:
            self.p[y][x] = None

    def rect(self, x, y, w, h, c) -> None:
        for yy in range(int(y), int(y + h)):
            for xx in range(int(x), int(x + w)):
                self.put(xx, yy, c)

    def hline(self, x0, x1, y, c) -> None:
        for x in range(int(x0), int(x1) + 1):
            self.put(x, y, c)

    def vline(self, x, y0, y1, c) -> None:
        for y in range(int(y0), int(y1) + 1):
            self.put(x, y, c)

    def blit(self, other: "Canvas", ox: int, oy: int) -> None:
        for y in range(other.h):
            for x in range(other.w):
                if other.p[y][x]:
                    self.put(ox + x, oy + y, other.p[y][x])

    def mirrored(self) -> "Canvas":
        out = Canvas(self.w, self.h)
        out.p = [list(reversed(row)) for row in self.p]
        return out


# ---------------------------------------------------------------------------
# Cleaning: no isolated pixels, no enclosed transparent pockets (4-connected).
# ---------------------------------------------------------------------------
N8 = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)]
N4 = [(1, 0), (-1, 0), (0, 1), (0, -1)]


def clean(cv: Canvas) -> None:
    for y in range(cv.h):
        for x in range(cv.w):
            if cv.p[y][x] and not any(cv.get(x + dx, y + dy) for dx, dy in N8):
                cv.p[y][x] = None
    seen = [[False] * cv.w for _ in range(cv.h)]
    q = deque()
    for y in range(cv.h):
        for x in range(cv.w):
            if (x in (0, cv.w - 1) or y in (0, cv.h - 1)) and not cv.p[y][x]:
                seen[y][x] = True
                q.append((x, y))
    while q:
        x, y = q.popleft()
        for dx, dy in N4:
            a, b = x + dx, y + dy
            if 0 <= a < cv.w and 0 <= b < cv.h and not seen[b][a] and not cv.p[b][a]:
                seen[b][a] = True
                q.append((a, b))
    for _ in range(4):  # fill pockets from their opaque neighbours (a few passes for wide pockets)
        changed = False
        for y in range(cv.h):
            for x in range(cv.w):
                if not cv.p[y][x] and not seen[y][x]:
                    near = [cv.get(x + dx, y + dy) for dx, dy in N8]
                    near = [c for c in near if c]
                    if near:
                        cv.p[y][x] = Counter(near).most_common(1)[0][0]
                        changed = True
        if not changed:
            break


def to_grid(cv: Canvas, pivot, tag: str) -> dict:
    clean(cv)
    used = sorted({c for row in cv.p for c in row if c},
                  key=lambda n: (list(RAMPS).index(n.rsplit("_", 1)[0]), n))
    assert len(used) <= kit.MAX_ATLAS_COLOURS, (tag, len(used))
    keys = {name: kit.GRID_KEYS[i] for i, name in enumerate(used)}
    rows = ["".join(keys[c] if c else "." for c in row) for row in cv.p]
    return {
        "format": "pixel-grid-v1",
        "canvas": [cv.w, cv.h],
        "pivot": list(pivot),
        "palette": [{"key": keys[n], "name": n, "rgba": "#" + rgba(n).lstrip("#")} for n in used],
        "layers": ["body"],
        "frames": [{"duration_ms": 100, "cels": {"body": rows}}],
        "tags": [{"name": tag, "from": 0, "to": 0, "direction": "forward"}],
    }


# ---------------------------------------------------------------------------
# Shared material painters
# ---------------------------------------------------------------------------

def tile_white(cv: Canvas, x0: int, y0: int, w: int, h: int, light: int = 0, seed: int = 0,
               ox: int = 0, oy: int = 0, size: int = 8) -> None:
    """Cream glazed 8x8 tiles with tile_01 grout (right and bottom of each tile).

    ``light`` shifts the ramp (negative = in shadow); ``ox/oy`` = world offset for continuity."""
    for y in range(y0, y0 + h):
        for x in range(x0, x0 + w):
            wx, wy = x + ox, y + oy
            u, v = wx % size, wy % size
            tx, ty = wx // size, wy // size
            r = hn(tx, ty, 11 + seed)
            base = 4 if r > 0.18 else 3
            if u == size - 1 or v == size - 1:
                c = C("tile", 1 + light)
            elif v == 0 or u == 0:
                c = C("tile", base + 1 + light)
            elif u == size - 2 or v == size - 2:
                c = C("tile", base - 1 + light)
            else:
                c = C("tile", base + light)
            cv.put(x, y, c)


def tile_green(cv: Canvas, x0: int, y0: int, w: int, h: int, light: int = 0, ox: int = 0,
               oy: int = 0, grime: float = 0.0, seed: int = 0) -> None:
    """Bottle-green 16x8 subway tiles in running bond, light grout."""
    for y in range(y0, y0 + h):
        for x in range(x0, x0 + w):
            wx, wy = x + ox, y + oy
            row = wy // 8
            sx = wx + (8 if row % 2 else 0)
            u, v = sx % 16, wy % 8
            if v == 7 or u == 15:
                c = C("tile", 1 + light) if light >= 0 else C("tile", 0)
            elif v == 0:
                c = C("tile_green", 3 + light)
            elif v == 1 and 2 <= u <= 5:
                c = C("tile_green", 4 + light)
            elif v == 6 or u == 14:
                c = C("tile_green", 1 + light)
            else:
                c = C("tile_green", 2 + light)
            if grime and hn(wx // 2, wy // 2, 31 + seed) < grime and v not in (7,):
                c = C("iron", 3) if hn(wx, wy, 7) < 0.5 else C("iron", 4)
            cv.put(x, y, c)


def brick_patch(cv: Canvas, x0: int, y0: int, w: int, h: int, light: int = 0, ox: int = 0,
                oy: int = 0) -> None:
    """Old red brick (8x4 bond) with dark mortar, for chipped tile and torn reveals."""
    for y in range(y0, y0 + h):
        for x in range(x0, x0 + w):
            wx, wy = x + ox, y + oy
            course = wy // 4
            sx = wx + (4 if course % 2 else 0)
            if wy % 4 == 3 or sx % 8 == 7:
                c = C("mortar", 2 + light)
            else:
                b = hn(sx // 8, course, 3)
                c = C("brick", 5 + light + (1 if b > 0.7 else 0) - (1 if b < 0.25 else 0))
                if wy % 4 == 0:
                    c = C("brick", 6 + light)
            cv.put(x, y, c)


# ---------------------------------------------------------------------------
# Zone 6: the bath tile wall tileset (16x16 cells)
# ---------------------------------------------------------------------------

def cell_cap(cv: Canvas, x0: int, y0: int, var: int) -> None:
    """Row 5, under the cornice: a bottle-green bullnose cap and a cream liner."""
    rows = [("tile_green", 0), ("tile_green", 0), ("tile_green", 1), ("tile_green", 3),
            ("tile_green", 4), ("tile_green", 3), ("tile_green", 3), ("tile_green", 2),
            ("tile_green", 2), ("tile_green", 1), ("tile_green", 0)]
    for v, (ramp, i) in enumerate(rows):
        for u in range(16):
            c = C(ramp, i)
            if u == 15 and 2 <= v <= 9:
                c = C("tile_green", 0 if v < 9 else 0)
            if var == 1 and v in (4, 5) and 6 <= u <= 9:  # a chipped glaze run on the bullnose
                c = C("tile_green", 1)
            cv.put(x0 + u, y0 + v, c)
    for v in range(11, 16):
        for u in range(16):
            if v == 15 or u % 8 == 7:
                c = C("tile", 1)
            elif v == 11:
                c = C("tile", 5)
            elif v == 14:
                c = C("tile", 3)
            else:
                c = C("tile", 4)
            cv.put(x0 + u, y0 + v, c)


def glaze_chip(cv: Canvas, x0: int, y0: int) -> None:
    """A chipped-glaze notch at the top-left corner of the 8 px tile whose face starts at (x0, y0)."""
    notch = {0: range(0, 5), 1: range(0, 4), 2: range(0, 3), 3: range(0, 2)}
    for v, us in notch.items():
        for u in us:
            c = C("brick", 7) if v == 0 else C("brick", 9) if u + v >= 3 else C("brick", 8)
            cv.put(x0 + u, y0 + v, c)
    for u, v in [(5, 0), (4, 1), (3, 2), (2, 3), (1, 4), (0, 4)]:
        cv.put(x0 + u, y0 + v, C("tile", 5))


def cell_field(cv: Canvas, x0: int, y0: int, var: str, ox: int, oy: int) -> None:
    """Rows 6..12: the cream field; variants plain_a/plain_b, crazed, chipped, stained, patched."""
    tile_white(cv, x0, y0, 16, 16, 0, seed=0 if var != "plain_b" else 5, ox=ox, oy=oy)
    if var == "crazed":
        path = [(2, 3), (3, 3), (4, 4), (5, 4), (5, 5), (10, 9), (11, 10), (12, 10), (13, 11), (11, 11),
                (10, 12)]
        for u, v in path:
            if u % 8 not in (7,) and v % 8 not in (7,):
                cv.put(x0 + u, y0 + v, C("tile", 2))
    elif var == "chipped":
        # chipped glaze: a knock has taken the top-left corner off the lower-right tile. The
        # fired body shows as a light brick-tone notch (not the dark brick behind the tile, which
        # read as an isolated dark-red dot at 1x). The notch's top row is a shadow edge under the
        # joint above; the broken glaze rim along the diagonal catches the light.
        glaze_chip(cv, x0 + 8, y0 + 8)
    elif var == "stained":
        for v in range(0, 16):
            if v % 8 == 7:
                continue
            w = 1 if v < 6 else 2
            for u in range(10, 10 + w):
                cv.put(x0 + u, y0 + v, C("tile", 2))
        cv.put(x0 + 10, y0 + 15, C("tile", 2))
    elif var == "patched":
        for v in range(0, 7):
            for u in range(0, 7):
                cv.put(x0 + u, y0 + v, C("tile", 3 if (u and v and u < 6 and v < 6) else 2))


def cell_band(cv: Canvas, x0: int, y0: int, ox: int, oy: int) -> None:
    """Row 13: cream tiles over the bottle-green border band and a cream pin line."""
    tile_white(cv, x0, y0, 16, 8, 0, ox=ox, oy=oy)
    spec = {8: ("tile_green", 0), 9: ("tile_green", 4), 10: ("tile_green", 3), 11: ("tile_green", 2),
            12: ("tile_green", 2), 13: ("tile_green", 1), 14: ("tile", 4), 15: ("tile_green", 0)}
    for v, (ramp, i) in spec.items():
        for u in range(16):
            c = C(ramp, i)
            if u == 15 and 9 <= v <= 13:
                c = C("tile_green", 0)
            cv.put(x0 + u, y0 + v, c)


def cell_dado(cv: Canvas, x0: int, y0: int, kind: str, ox: int, oy: int) -> None:
    """Rows 14..16: the green dado; ``tide`` carries the grime tide line, ``low`` is the dirty base."""
    if kind == "clean":
        tile_green(cv, x0, y0, 16, 16, 0, ox=ox, oy=oy)
        return
    if kind == "low":
        tile_green(cv, x0, y0, 16, 16, 0, ox=ox, oy=oy, grime=0.07, seed=2)
        for u in range(16):  # a dust shadow line at the foot
            if hn(ox + u, 4, 9) < 0.6:
                cv.put(x0 + u, y0 + 15, C("iron", 3))
        return
    # tide: clean above, limescale crust, the brown ring, grime fading below
    tile_green(cv, x0, y0, 16, 16, 0, ox=ox, oy=oy)
    for u in range(16):
        wx = ox + u
        top = 3 + (1 if hn(wx // 3, 1, 4) < 0.3 else 0)
        if (u % 16) != 15 and (top % 8) != 7:
            cv.put(x0 + u, y0 + top, C("tile", 3))
        cv.put(x0 + u, y0 + top + 1, C("iron", 5))
        cv.put(x0 + u, y0 + top + 2, C("iron", 4) if hn(wx, 2, 5) < 0.6 else C("iron", 5))
        drip = int(1 + hn(wx, 3, 6) * 4) if hn(wx // 2, 3, 8) < 0.18 else 0
        for d in range(drip):
            cv.put(x0 + u, y0 + top + 3 + d, C("iron", 4))
        for v in range(top + 3 + drip, 16):
            if hn(wx, oy + v, 12) < 0.10 * (1.0 - (v - top) / 14.0):
                cv.put(x0 + u, y0 + v, C("iron", 4))


def edge_strip(cv: Canvas, x0: int, y0: int, h: int, green: bool) -> None:
    """A vertical bullnose where the tile meets the brick entry (left 4 px of the edge cell)."""
    ramp = "tile_green" if green else "tile"
    idx = [0, 4, 3, 1] if green else [1, 5, 4, 2]
    for v in range(h):
        for u, i in enumerate(idx):
            cv.put(x0 + u, y0 + v, C(ramp, i))


FIELD_VARS = ["plain_a", "plain_b", "crazed", "chipped", "stained", "patched"]


def bath_tile_wall() -> tuple[Canvas, dict]:
    """Tileset atlas: 8 columns of 16x16 cells. Returns the canvas and {tile id: [x, y, 16, 16]}."""
    cells: list[tuple[str, callable]] = []
    for i in range(4):
        cells.append((f"bt_cap_{i + 1}", lambda cv, x, y, i=i: cell_cap(cv, x, y, 1 if i == 2 else 0)))
    for var in FIELD_VARS:
        for i in range(2):
            cells.append((f"bt_field_{var}_{i + 1}",
                          lambda cv, x, y, var=var, i=i: cell_field(cv, x, y, var, i * 16, 0)))
    for i in range(2):
        cells.append((f"bt_band_{i + 1}", lambda cv, x, y, i=i: cell_band(cv, x, y, i * 16, 208)))
    for kind, row in (("clean", 224), ("tide", 240), ("low", 256)):
        for i in range(2):
            cells.append((f"bt_dado_{kind}_{i + 1}",
                          lambda cv, x, y, kind=kind, i=i, row=row: cell_dado(cv, x, y, kind, i * 16, row)))
    # edge cells (left bullnose against the brick entry)
    def edge(fn, green):
        def draw(cv, x, y):
            fn(cv, x, y)
            edge_strip(cv, x, y, 16, green)
        return draw
    cells.append(("bt_edge_cap", edge(lambda cv, x, y: cell_cap(cv, x, y, 0), True)))
    cells.append(("bt_edge_field", edge(lambda cv, x, y: cell_field(cv, x, y, "plain_a", 0, 0), True)))
    cells.append(("bt_edge_band", edge(lambda cv, x, y: cell_band(cv, x, y, 0, 208), True)))
    cells.append(("bt_edge_dado_clean", edge(lambda cv, x, y: cell_dado(cv, x, y, "clean", 0, 224), False)))
    cells.append(("bt_edge_dado_tide", edge(lambda cv, x, y: cell_dado(cv, x, y, "tide", 0, 240), False)))
    cells.append(("bt_edge_dado_low", edge(lambda cv, x, y: cell_dado(cv, x, y, "low", 0, 256), False)))
    cols = 8
    rows = (len(cells) + cols - 1) // cols
    cv = Canvas(cols * 16, rows * 16)
    rects = {}
    for n, (tid, fn) in enumerate(cells):
        x, y = (n % cols) * 16, (n // cols) * 16
        fn(cv, x, y)
        rects[tid] = [x, y, 16, 16]
    for n in range(len(cells), cols * rows):  # pad the last row with plain field
        cell_field(cv, (n % cols) * 16, (n // cols) * 16, "plain_a", 0, 0)
    return cv, rects


# ---------------------------------------------------------------------------
# Zone 6 pieces
# ---------------------------------------------------------------------------

def bullnose_h(cv: Canvas, x0: int, x1: int, y: int, ramp: str = "tile_green", hi: int = 4) -> None:
    """A 4 px horizontal bullnose: shadow, highlight, body, under-shadow."""
    for i, d in enumerate([-3, 0, -1, -2]):
        cv.hline(x0, x1, y + i, C(ramp, hi + d))


def bath_pool_niche() -> Canvas:
    """160x144, the landmark: a drained plunge pool in a tiled, arched wall niche (opaque rect)."""
    W, H = 160, 144
    cv = Canvas(W, H)
    # wall continuation (aligned to the 8 px tile grid; the piece is placed at x 320, y 144)
    tile_white(cv, 0, 0, W, 64, 0, ox=320, oy=144)
    cell_band_rows = 208 - 144
    for x in range(0, W, 16):
        cell_band(cv, x, cell_band_rows, 320 + x, 208)
        cell_dado(cv, x, 80, "clean", 320 + x, 224)
        cell_dado(cv, x, 96, "tide", 320 + x, 240)
        cell_dado(cv, x, 112, "low", 320 + x, 256)
    for x in range(W):
        for y in range(128, 144):
            cv.put(x, y, C("stone", 3 if y < 131 else 2))
    cx, cy, r_in, r_out = 80, 74, 64, 72  # opening: x 16..144, arch top y 10
    def inside(x, y, r):
        if y >= cy:
            return abs(x + 0.5 - cx) <= r
        return (x + 0.5 - cx) ** 2 + (y + 0.5 - cy) ** 2 <= r * r
    # the recess interior
    for y in range(H):
        for x in range(W):
            if inside(x, y, r_out) and not inside(x, y, r_in):
                # green bullnose surround with a cream inner lip
                d = math.hypot(x + 0.5 - cx, max(0.0, cy - (y + 0.5))) if y < cy else abs(x + 0.5 - cx)
                t = r_out - d
                i = 1 if t < 1.5 else 4 if t < 3 else 3 if t < 5 else 2 if t < 6.5 else 0
                cv.put(x, y, C("tile_green", i))
                if t >= 7:
                    cv.put(x, y, C("tile", 4))
            elif inside(x, y, r_in):
                # back wall of the recess (the pool's far wall): the same cream tile in shadow, set
                # back by value. The grout is one tile step darker than the tile face, never iron:
                # near-black grout at this 8 px pitch read as a grille. The tile rows under the arch
                # crown (the top two rows) sit one step darker, evenly; below them a few faces vary
                # by one step, as on the hall wall.
                d = math.hypot(x + 0.5 - cx, max(0.0, cy - (y + 0.5))) if y < cy else abs(x + 0.5 - cx)
                edge = r_in - d
                u, v = (x - 16) % 8, (y - 10) % 8
                shade = 1 if (y - 10) // 8 < 2 else 0
                vary = not shade and hn((x - 16) // 8, (y - 10) // 8, 61) < 0.10
                face = 2 - shade - (1 if vary else 0)
                if u == 7 or v == 7:
                    c = C("tile", 1 - shade)
                else:
                    c = C("tile", face)
                if edge < 2.5:
                    c = C("tile_green", 0)
                elif edge < 6:
                    c = C("tile", 0)
                cv.put(x, y, c)
    # a green meander-less border band across the recess back wall at y 46..50
    for x in range(16, 144):
        if inside(x, 47, r_in - 6):
            cv.put(x, 46, C("tile_green", 0))
            cv.put(x, 47, C("tile_green", 3))
            cv.put(x, 48, C("tile_green", 2))
            cv.put(x, 49, C("tile_green", 1))
    # tide rings on the back wall (old water levels): soft continuous bands of dry limescale, one
    # step lighter than the wall and laid over the grout too. No dark line under them (dashed rings
    # over a dark underline read as rails). Each ring has the level top edge of a water line, a
    # body whose thickness drifts slowly, and a sparse, irregular fade below it (scale ran down
    # the wall as the water dropped). The upper ring is the stronger (a brighter crust on its top
    # edge), the lower one fainter.
    lift = C("tile", 3)
    for ring_y, body, fade in ((60, 2, (0.55, 0.25)), (69, 1, (0.35,))):
        for x in range(16, 144):
            if not inside(x, ring_y, r_in - 6):
                continue
            thick = body + (1 if hn(x // 9, ring_y, 3) < 0.3 else 0)
            for dy in range(thick):
                cv.put(x, ring_y + dy, C("tile", 4) if dy == 0 and body > 1 else lift)
            for k, p in enumerate(fade):
                y = ring_y + thick + k
                u, v = (x - 16) % 8, (y - 10) % 8
                if u != 7 and v != 7 and hn(x, y, 17) < p:
                    cv.put(x, y, lift)
    # the floor of the recess (behind the tank) and the tank
    for y in range(124, 144):
        for x in range(16, 144):
            cv.put(x, y, C("stone_cold", 2) if y < 127 else C("stone", 2 if (x // 8 + y // 4) % 2 else 3))
    # plunge tank: coping 92..97, front wall 98..136 (green tiles), a big crack opening on the right
    tank_x0, tank_x1, top = 44, 140, 90
    for x in range(tank_x0, tank_x1):
        cv.put(x, top, C("tile", 5))
        cv.put(x, top + 1, C("tile", 4))
        cv.put(x, top + 2, C("tile", 4))
        cv.put(x, top + 3, C("tile", 3))
        cv.put(x, top + 4, C("tile", 1))
        cv.put(x, top + 5, C("tile_green", 0))
    tile_green(cv, tank_x0, top + 6, tank_x1 - tank_x0, 38, 0, ox=4, oy=2)
    for y in range(top, top + 44):  # the tank's left return (end face)
        cv.put(tank_x0, y, C("tile_green", 4) if y > top + 5 else C("tile", 5))
        cv.put(tank_x0 + 1, y, C("tile_green", 3) if y > top + 5 else C("tile", 4))
    for x in range(tank_x0, tank_x1):  # foot shadow
        cv.put(x, top + 44, C("gal", 1))
        cv.put(x, top + 45, C("gal", 2))
    # the break: a section of the front wall has fallen away under the coping, showing the dry tank
    # inside (dark at the top under the coping, tide rings on the far inner wall, silt on the bottom)
    hole = []
    left, right = 92, 122
    for y in range(top + 6, top + 40):
        k = y - top - 6
        left += int(round((hn(k, 1, 21) - 0.45) * 3)) if k % 2 == 0 else 0
        right += int(round((hn(k, 2, 22) - 0.55) * 3)) if k % 2 == 0 else 0
        lo, hi = left, right
        if k > 26:
            lo += (k - 26) * 2 + int(hn(k, 3, 23) * 2)
            hi -= (k - 26) * 2 - int(hn(k, 4, 24) * 2)
        if k < 3:  # the coping overhangs the break: notch the top corners
            lo += 3 - k
            hi -= 3 - k
        if hi > lo:
            hole.append((y, lo, hi))
    for y, lo, hi in hole:
        k = y - top - 6
        for x in range(lo, hi):
            c = C("gal", 1) if k < 5 else C("gal", 2) if k < 9 else C("stone_cold", 1)
            if k in (13, 21):
                c = C("tile", 1)  # old water levels on the far inner wall
            elif k in (14, 22):
                c = C("iron", 4)
            if k >= 28:
                c = C("floor", 4) if hn(x, y, 25) < 0.6 else C("floor", 5)  # dry silt, no water
            cv.put(x, y, c)
        cv.put(lo - 1, y, C("tile", 3))  # broken glaze edges catch the lamp
        cv.put(hi, y, C("tile_green", 0))
    # a fallen tile chunk and shards below the crack
    for x, y, c in [(100, 133, C("tile_green", 3)), (101, 133, C("tile_green", 2)), (102, 133, C("tile_green", 2)),
                    (100, 134, C("tile_green", 1)), (101, 134, C("tile_green", 1)), (102, 134, C("tile_green", 1)),
                    (106, 134, C("tile", 4)), (107, 134, C("tile", 3)), (95, 134, C("tile", 3)),
                    (96, 134, C("tile_green", 2))]:
        cv.put(x, y, c)
    # tiled steps up the left of the tank (three risers)
    for sx, sy in [(20, 124), (28, 112), (36, 100)]:
        for x in range(sx, tank_x0):
            cv.put(x, sy, C("tile", 5))
            cv.put(x, sy + 1, C("tile", 3))
            for y in range(sy + 2, sy + 12):
                cv.put(x, y, C("tile_green", 2) if (x - sx) % 8 != 7 else C("tile", 1))
            cv.put(x, sy + 11, C("tile_green", 1))
        cv.put(sx, sy, C("tile", 4))
        for y in range(sy + 2, 136):
            cv.put(sx, y, C("tile_green", 3))
    for x in range(20, tank_x0):
        for y in range(136, 138):
            cv.put(x, y, C("gal", 2))
    # brass handrail: a sloped rail over the steps, a level run, a gooseneck down to the coping
    rail = []
    for x in range(22, 66):
        y = 96 - int((x - 22) * 0.55) if x < 50 else 81
        rail.append((x, y))
    for x, y in rail:
        cv.put(x, y, C("brass", 5))
        cv.put(x, y + 1, C("brass", 3))
    for x, y in [(66, 81), (67, 82), (67, 83)]:
        cv.put(x, y, C("brass", 5))
    for y in range(83, top):
        cv.put(67, y, C("brass", 4))
        cv.put(68, y, C("brass", 2))
    for px, base in ((24, 124), (38, 100)):
        top_y = next(y for x, y in rail if x == px)
        for y in range(top_y + 2, base):
            cv.put(px, y, C("brass", 4))
            cv.put(px + 1, y, C("brass", 2))
        cv.put(px - 1, base - 1, C("brass", 2))
        cv.put(px + 2, base - 1, C("brass", 1))
    # a dry drain plug ring in the recess floor and dust along the foot
    for x in range(16, 144):
        if hn(x, 7, 40) < 0.4:
            cv.put(x, 127, C("floor", 5))
    return cv


def bath_lamp_cold() -> Canvas:
    """24x48 ceiling lamp: rose, rod, enamel shade, bulb (bulb centre at (12, 41))."""
    cv = Canvas(24, 48)
    cv.rect(8, 0, 8, 2, C("iron", 3))
    cv.hline(9, 14, 2, C("iron", 2))
    for y in range(3, 28):
        cv.put(11, y, C("iron", 5))
        cv.put(12, y, C("iron", 2))
    cv.rect(10, 26, 4, 3, C("iron", 3))
    cv.hline(10, 13, 26, C("iron", 5))
    # enamel shade: a shallow cone, green outside with a cream rim
    for y in range(29, 39):
        t = (y - 29) / 9.0
        half = int(3 + t * 8.5)
        for x in range(12 - half, 12 + half):
            k = (x - (12 - half)) / max(1, 2 * half - 1)
            i = 4 if k < 0.2 else 3 if k < 0.45 else 2 if k < 0.8 else 1
            cv.put(x, y, C("tile_green", i))
        cv.put(12 - half - 1, y, C("tile_green", 0)) if y > 32 else None
    for x in range(1, 23):
        cv.put(x, 39, C("tile", 4) if x < 18 else C("tile", 3))
    cv.put(0, 39, C("tile", 2))
    cv.put(23, 39, C("tile", 2))
    for x in range(3, 21):
        cv.put(x, 40, C("tile", 2))
    # bulb
    for x, y, c in [(10, 41, "tile_04"), (11, 41, "tile_05"), (12, 41, "tile_05"), (13, 41, "tile_04"),
                    (10, 42, "tile_05"), (11, 42, "tile_05"), (12, 42, "tile_05"), (13, 42, "tile_04"),
                    (11, 43, "tile_04"), (12, 43, "tile_04"), (11, 44, "tile_03")]:
        cv.put(x, y, c)
    return cv


def tiled_slab(cv: Canvas, x0: int, x1: int, y0: int) -> None:
    """A 12 px bench/ledge slab: cream top, green bullnose front, shadow line."""
    for x in range(x0, x1):
        u = (x - x0) % 16
        cv.put(x, y0, C("tile", 5))
        cv.put(x, y0 + 1, C("tile", 4) if u != 15 else C("tile", 2))
        cv.put(x, y0 + 2, C("tile", 4) if u != 15 else C("tile", 2))
        cv.put(x, y0 + 3, C("tile", 2))
        cv.put(x, y0 + 4, C("tile_green", 4))
        cv.put(x, y0 + 5, C("tile_green", 3))
        for y in range(y0 + 6, y0 + 10):
            cv.put(x, y, C("tile_green", 2) if u != 15 else C("tile", 1))
        cv.put(x, y0 + 10, C("tile_green", 1))
        cv.put(x, y0 + 11, C("tile_green", 0))
    for y in range(y0, y0 + 11):  # rounded ends
        cv.put(x0, y, C("tile_green", 3) if y >= y0 + 4 else C("tile", 4))
        cv.put(x1 - 1, y, C("tile_green", 1) if y >= y0 + 4 else C("tile", 3))


def bath_bench() -> Canvas:
    """48x64 tiled changing bench on a pedestal; slab top = the platform top (y 0)."""
    cv = Canvas(48, 64)
    tiled_slab(cv, 0, 48, 0)
    for y in range(12, 64):
        for x in range(8, 40):
            u, v = (x - 8) % 8, (y - 12) % 8
            if u == 7 or v == 7:
                c = C("tile", 1)
            elif v == 0 or u == 0:
                c = C("tile", 4)
            else:
                c = C("tile", 3)
            if y < 15:
                c = C("tile", 0) if y == 12 else C("tile", 1) if y == 13 else c
            if x == 8:
                c = C("tile", 4)
            if x == 39:
                c = C("tile", 1)
            cv.put(x, y, c)
    for y in range(56, 64):  # green skirting and the kick shadow
        for x in range(6, 42):
            c = C("tile_green", 2)
            if y == 56:
                c = C("tile_green", 4)
            elif y == 57:
                c = C("tile_green", 3)
            elif y == 63:
                c = C("tile_green", 0)
            if x in (6, 41):
                c = C("tile_green", 1)
            cv.put(x, y, c)
    # a crazed corner and a chipped tile, never remains or rubbish
    for x, y in [(30, 30), (31, 31), (32, 31), (33, 32), (34, 34)]:
        cv.put(x, y, C("tile", 1))
    glaze_chip(cv, 16, 44)
    return cv


def bath_bench_ledge() -> Canvas:
    """128x28 tiled wall ledge on two iron brackets (the middle underside stays clear)."""
    cv = Canvas(128, 28)
    tiled_slab(cv, 0, 128, 0)
    for side in (0, 1):
        for y in range(12, 28):
            reach = int(12 * (1 - (y - 12) / 16.0)) + 1
            for k in range(reach):
                x = k if side == 0 else 127 - k
                edge = k == reach - 1
                c = C("iron", 2) if edge else C("iron", 4) if k < 2 else C("iron", 3)
                cv.put(x, y, c)
        bx = 3 if side == 0 else 124
        cv.put(bx, 14, C("iron", 6))
        cv.put(bx, 22, C("iron", 6))
    return cv


def bath_soffit() -> Canvas:
    """80x144 tiled bulkhead from the ceiling, green trims, stained underside."""
    cv = Canvas(80, 144)
    tile_white(cv, 4, 0, 72, 134, 0, ox=748, oy=80)
    edge_strip(cv, 0, 0, 136, True)
    m = Canvas(4, 136)
    edge_strip(m, 0, 0, 136, True)
    cv.blit(m.mirrored(), 76, 0)
    bullnose_h(cv, 0, 79, 134, hi=4)
    for x in range(80):
        cv.put(x, 138, C("tile_green", 1))
        cv.put(x, 139, C("tile_green", 0))
        for y in range(140, 144):
            if y < 142 or 2 < x < 77:
                cv.put(x, y, C("tile", 2) if hn(x // 3, y, 17) < 0.65 else C("iron", 5))
    for x in range(10, 72):  # a faint drip stain down from the stained underside
        if hn(x // 2, 5, 33) < 0.18:
            for y in range(120, 133):
                if hn(x, y, 34) < 0.7:
                    cv.put(x, y, C("tile", 2))
    return cv


def bath_drain_grate() -> Canvas:
    """32x8 floor grate set in the deck (seen slightly from above)."""
    cv = Canvas(32, 8)
    for x in range(32):
        for y in range(8):
            c = C("iron", 3)
            if y == 0:
                c = C("stone", 6)
            elif y == 7:
                c = C("stone", 2)
            elif x in (0, 31):
                c = C("stone", 4)
            elif y == 1:
                c = C("iron", 5)
            elif y == 6:
                c = C("iron", 2)
            elif x % 4 == 1:
                c = C("iron", 4)
            else:
                c = C("iron", 0) if y > 2 else C("iron", 1)
            cv.put(x, y, c)
    return cv


def bath_kerb_end() -> Canvas:
    """40x56 foreground: the broken end of a tiled pool kerb at the left room edge."""
    cv = Canvas(40, 56)
    profile = [0] * 40
    for x in range(40):
        profile[x] = 0 if x < 26 else int((x - 26) * 1.6 + hn(x, 1, 3) * 3)
    for x in range(40):
        y0 = profile[x]
        for y in range(y0, 56):
            if y < y0 + 4:
                c = C("tile", 4) if y == y0 else C("tile", 3) if y == y0 + 1 else C("tile_green", 3)
            else:
                c = None
            if c:
                cv.put(x, y, c)
        if x < 30:
            tile_green(cv, x, y0 + 4, 1, 52 - y0, 0, ox=0, oy=0)
        else:  # the broken end face: brick core, crumbled
            brick_patch(cv, x, y0 + 4, 1, 52 - y0, -1, ox=0, oy=0)
    for y in range(4, 56):
        cv.put(39, y, C("mortar", 1)) if cv.get(39, y) else None
    return cv


def bath_drain_kerb_fg() -> Canvas:
    """64x24 foreground: a low tiled gutter kerb with a cast-iron grate inset on top."""
    cv = Canvas(64, 24)
    for x in range(64):
        cv.put(x, 0, C("tile", 4))
        cv.put(x, 1, C("tile", 3))
        for y in range(2, 6):
            c = C("iron", 3) if 8 <= x < 56 else C("tile", 4)
            if 8 <= x < 56 and (x % 4 == 0):
                c = C("iron", 0)
            if 8 <= x < 56 and y == 2:
                c = C("iron", 5)
            cv.put(x, y, c)
        cv.put(x, 6, C("tile_green", 3))
    tile_green(cv, 0, 7, 64, 17, 0, ox=4, oy=1)
    return cv


# ---------------------------------------------------------------------------
# Zone 1 pieces
# ---------------------------------------------------------------------------

def stone_block_fill(cv: Canvas, x0, y0, w, h, light=0, ox=0, oy=0, bw=16, bh=8) -> None:
    for y in range(y0, y0 + h):
        for x in range(x0, x0 + w):
            wx, wy = x + ox, y + oy
            course = wy // bh
            sx = wx + (bw // 2 if course % 2 else 0)
            v = hn(sx // bw, course, 61)
            if wy % bh == bh - 1 or sx % bw == bw - 1:
                c = C("stone", 2 + light)
            elif wy % bh == 0:
                c = C("stone", 7 + light)
            else:
                c = C("stone", 5 + light + (1 if v > 0.65 else 0) - (1 if v < 0.25 else 0))
            cv.put(x, y, c)


def oss_niche_row(cols: int = 3, rows: int = 2, broken=(), seed: int = 0) -> Canvas:
    """Ossuary niche shelves: a dressed-stone frame with ``cols x rows`` empty arched loculi."""
    nw, nh, gx, gy, m = 26, 22, 8, 10, 8
    W = m * 2 + cols * nw + (cols - 1) * gx
    H = m * 2 + rows * nh + (rows - 1) * gy
    cv = Canvas(W, H)
    stone_block_fill(cv, 0, 0, W, H, -1, ox=seed * 5, oy=0)  # one step under the wall: set back
    for x in range(W):  # frame shading: lit top edge, dark bottom edge
        cv.put(x, 0, C("stone", 8))
        cv.put(x, H - 1, C("stone", 1))
        cv.put(x, H - 2, C("stone", 3))
    for y in range(H):
        cv.put(0, y, C("stone", 6))
        cv.put(W - 1, y, C("stone", 2))
    for r in range(rows):
        for c in range(cols):
            x0 = m + c * (nw + gx)
            y0 = m + r * (nh + gy)
            rad = nw // 2
            for y in range(y0, y0 + nh):
                for x in range(x0, x0 + nw):
                    dy = y0 + rad - (y + 0.5)
                    if dy > 0 and (x + 0.5 - (x0 + rad)) ** 2 + dy * dy > rad * rad:
                        continue
                    depth_left = x - x0
                    depth_top = y - y0
                    if depth_left < 3 or (dy > 0 and (x + 0.5 - (x0 + rad)) ** 2 + dy * dy > (rad - 3) ** 2):
                        col = C("mortar", 0)  # the cut reveal in deep shadow (light from the right/top)
                    elif depth_top < 6 and dy <= 0:
                        col = C("mortar", 0)
                    else:
                        col = C("mortar", 1) if (y - y0) % 5 == 4 else C("brick_cold", 0)
                        if y >= y0 + nh - 3:
                            col = C("stone", 3) if (x + y) % 4 else C("stone", 4)  # dust on the shelf floor
                    cv.put(x, y, col)
            # stone sill, lit on top
            for x in range(x0 - 2, x0 + nw + 2):
                cv.put(x, y0 + nh, C("stone", 8))
                cv.put(x, y0 + nh + 1, C("stone", 6))
                cv.put(x, y0 + nh + 2, C("stone", 4))
                cv.put(x, y0 + nh + 3, C("stone", 2))
            # a small brass number plate under each niche (municipal ossuary)
            px = x0 + nw // 2 - 2
            cv.rect(px, y0 + nh + 5, 5, 3, C("brass", 3))
            cv.hline(px, px + 4, y0 + nh + 5, C("brass", 5))
            cv.put(px + 2, y0 + nh + 6, C("brass", 1))
            if (c, r) in broken:
                # the sill is cracked through and a corner has dropped; a few chips on the shelf below
                cx = x0 + nw - 8
                for k in range(5):
                    cv.put(cx + k, y0 + nh + k // 2, C("mortar", 0))
                for x in range(x0 + nw - 7, x0 + nw + 2):
                    for y in range(y0 + nh + 2, y0 + nh + 4):
                        cv.put(x, y + 1, C("stone", 3))
                for x, y in [(x0 + 4, y0 + nh - 1), (x0 + 5, y0 + nh - 1), (x0 + 9, y0 + nh - 1)]:
                    cv.put(x, y, C("stone", 6))
    return cv


def _chunk(cv: Canvas, cx: float, cy: float, w: float, h: float, ang: float, mat: str, seed: int,
           light: int = 0) -> None:
    """One rubble chunk: a rotated block with a lit top face, a mid front face and a dark foot."""
    ca, sa = math.cos(ang), math.sin(ang)
    r = int(max(w, h)) + 2
    for y in range(int(cy) - r, int(cy) + r + 1):
        for x in range(int(cx) - r, int(cx) + r + 1):
            dx, dy = x + 0.5 - cx, y + 0.5 - cy
            u, v = dx * ca + dy * sa, -dx * sa + dy * ca
            if abs(u) > w / 2 or abs(v) > h / 2:
                continue
            nibble = hn(int(u + 50) // 2, int(v + 50) // 2, seed)
            if (abs(u) > w / 2 - 1.2 or abs(v) > h / 2 - 1.2) and nibble < 0.35:
                continue  # chipped corners and edges
            t = (v + h / 2) / h  # 0 = top face, 1 = foot
            if mat == "brick":
                i = 8 if t < 0.22 else 6 if t < 0.6 else 4 if t < 0.85 else 3
                c = C("brick", i + light)
            else:
                i = 8 if t < 0.22 else 6 if t < 0.6 else 4 if t < 0.85 else 3
                c = C("stone", i + light)
            if u > w / 2 - 2 and t >= 0.22:
                c = C(mat, max(0, (8 if t < 0.22 else 6 if t < 0.6 else 4) - 2 + light))
            cv.put(x, y, c)


def oss_rubble_lip() -> Canvas:
    """96x84 foreground rubble at the floor lip: a heap of broken brick and dressed stone with one
    leaning slab of wall (<= 20 px wide) rising into the actor band; the heap stays below it."""
    W, H = 96, 84
    cv = Canvas(W, H)
    # the leaning wall slab, behind the heap: local (u, v), u 0..17, v 0..64, leaning ~13 degrees
    lean = math.tan(math.radians(13))
    sx0, base = 54, 70
    for y in range(0, base + 1):
        for x in range(30, W):
            v = base - y
            u = x - (sx0 - v * lean)
            if not (0 <= u < 17):
                continue
            top = 62 - 7 * hn(int(u) // 3, 0, 86) - (6 if u > 11 else 0) - (3 if u < 3 else 0)
            if v > top:
                continue
            course = int(v // 5)
            su = u + (4 if course % 2 else 0)
            if int(v) % 5 == 4 or int(su) % 9 == 8:
                c = C("mortar", 2)
            else:
                c = C("brick", 6 if u < 5 else 5 if u < 12 else 4)
            if u < 1.2:
                c = C("brick", 7)
            if u >= 16:
                c = C("brick", 2)
            if v > top - 1.2:
                c = C("brick", 8)
            cv.put(x, y, c)
    # the heap: chunks painted back (higher) to front (lower)
    chunks = []
    for k in range(70):
        x = 2 + hn(k, 1, 87) * (W - 4)
        t = x / W
        env = 24 + 14 * math.sin(t * math.pi) + 5 * math.sin(t * 7.0 + 1.0)
        y = H - 2 - hn(k, 2, 88) * env
        w = 6 + hn(k, 3, 89) * 9
        h = 4 + hn(k, 4, 90) * 4
        ang = (hn(k, 5, 91) - 0.5) * 0.9
        mat = "brick" if hn(k, 6, 92) < 0.6 else "stone"
        chunks.append((y, x, w, h, ang, mat, k))
    for y, x, w, h, ang, mat, k in sorted(chunks):
        depth = (H - y) / 50.0  # chunks deeper in the heap (lower) sit in shadow
        _chunk(cv, x, y, w, h, ang, mat, 93 + k, light=-int((1.0 - depth) * 3))
    # fill the heap core under the chunks so no sky shows through low in the pile
    for x in range(W):
        col = [y for y in range(H) if cv.get(x, y)]
        if col:
            top = min(col)
            for y in range(max(top + 6, H - 18), H):
                if not cv.get(x, y):
                    cv.put(x, y, C("mortar", 1))
    return cv


def oss_timber_end() -> Canvas:
    """24x360 foreground shoring post at a room edge (16 px post, an iron dog, a wedge)."""
    W, H = 24, 360
    cv = Canvas(W, H)
    for y in range(H):
        for x in range(2, 18):
            u = x - 2
            g = hn(u, y // 9, 91)
            i = 4 if u < 3 else 3 if u < 9 else 2 if u < 14 else 1
            if u in (5, 11) and g < 0.6:
                i -= 1  # grain
            if u == 0:
                i = 5
            if u == 15:
                i = 0
            cv.put(x, y, C("wood", i))
    for y in (40, 196, 300):  # checks (splits) in the post
        for k in range(10):
            cv.put(8 + k // 4, y + k, C("wood", 0))
    for y0 in (72, 232):  # iron dog: a staple across the post
        for x in range(1, 19):
            cv.put(x, y0, C("iron", 5))
            cv.put(x, y0 + 1, C("iron", 3))
            cv.put(x, y0 + 2, C("iron", 1))
        for y in range(y0 - 2, y0 + 5):
            cv.put(1, y, C("iron", 4))
            cv.put(18, y, C("iron", 2))
    # a driven wedge on the room side near the top, and the sole plate at the foot
    for y in range(12, 36):
        w = 2 + (y - 12) // 6
        for x in range(18, 18 + w):
            cv.put(x, y, C("wood", 4 if x == 18 else 3))
    for y in range(H - 10, H):
        for x in range(0, 24):
            cv.put(x, y, C("wood", 3 if y == H - 10 else 2 if y < H - 2 else 1))
    return cv


def oss_floor_grit(w: int, seed: int) -> Canvas:
    """Brick dust and chips on the deck (``w`` x 8), dense in the middle, thinning out."""
    cv = Canvas(w, 8)
    for x in range(w):
        t = abs(x - w / 2) / (w / 2)
        for y in range(8):
            p = (1.0 - t) * (0.85 if y >= 5 else 0.35 if y >= 3 else 0.0)
            if hn(x, y, 100 + seed) < p:
                v = hn(x // 2, y, 101 + seed)
                c = C("brick", 7) if v < 0.25 else C("floor", 6) if v < 0.6 else C("stone", 6)
                if y >= 6 and v > 0.85:
                    c = C("floor", 3)
                cv.put(x, y, c)
    for k in range(w // 10):  # chips with a lit top and a dark foot
        cx = int(4 + hn(k, 1, 102 + seed) * (w - 8))
        cv.put(cx, 4, C("brick", 8))
        cv.put(cx + 1, 4, C("brick", 7))
        cv.put(cx, 5, C("brick", 5))
        cv.put(cx + 1, 5, C("brick", 4))
        cv.put(cx + 1, 6, C("floor", 2))
    return cv


def oss_breach_threshold() -> Canvas:
    """176x16 rubble spill fanning out of the breach onto the deck (prop, on the deck)."""
    W, H = 176, 16
    cv = Canvas(W, H)
    for x in range(W):
        t = abs(x - W / 2) / (W / 2)
        top = int(4 + t * t * 10 + hn(x // 3, 0, 110) * 2)
        for y in range(top, H):
            bx, by = (x + (y // 3) * 2) // 5, y // 3
            v = hn(bx, by, 111)
            if (x + (y // 3) * 2) % 5 == 0 or y % 3 == 0 and v < 0.5:
                c = C("mortar", 2)
            elif v < 0.5:
                c = C("brick", 7 if y - top < 2 else 5)
            else:
                c = C("stone", 7 if y - top < 2 else 5)
            if y == top:
                c = C("brick", 8) if v < 0.5 else C("stone", 8)
            if y >= H - 2:
                c = C("floor", 3)
            cv.put(x, y, c)
    for k in range(9):  # a few split shoring laths in the spill
        x0 = int(20 + hn(k, 2, 112) * 130)
        y0 = int(8 + hn(k, 3, 113) * 5)
        for i in range(10):
            cv.put(x0 + i, y0 - (i // 5), C("wood", 4))
            cv.put(x0 + i, y0 - (i // 5) + 1, C("wood", 2))
    return cv


# --- the breach interior ---------------------------------------------------
BREACH_W, BREACH_H = 192, 218
VP = (93.0, 128.0)
JAMB_L, JAMB_R, SPRING, ARCH_RY, FLOOR_Y = 30.0, 156.0, 66.0, 46.0, 203.0
FOCAL = 60.0


def _inside_section(x: float, y: float, s: float) -> bool:
    """Is (x, y) inside the tunnel cross-section scaled by ``s`` about the vanishing point?"""
    vx, vy = VP
    half = (JAMB_R - JAMB_L) / 2 * s
    if abs(x - vx) > half:
        return False
    if y > vy + (FLOOR_Y - vy) * s:
        return False
    spring = vy + (SPRING - vy) * s
    if y >= spring:
        return True
    ry = ARCH_RY * s
    k = (x - vx) / half if half else 0.0
    return y >= spring - ry * math.sqrt(max(0.0, 1.0 - k * k))


def breach_mask(x: int, y: int) -> bool:
    return y <= FLOOR_Y and _inside_section(x + 0.5, y + 0.5, 1.0)


def oss_breach_depth() -> Canvas:
    """192x218 overlay for ``act1_gallery_breach`` (same placement, drawn after it): a shored tunnel
    receding from the torn wall into the dark, toward a small far lamp."""
    cv = Canvas(BREACH_W, BREACH_H)
    vx, vy = VP
    lamp_d, lamp_w = 222.0, (4.0, -44.0)
    end_d = 262.0
    s_end = FOCAL / (FOCAL + end_d)
    frames_d = [14.0, 58.0, 108.0, 166.0, 216.0]

    def light(wx: float, wy: float, d: float) -> float:
        outside = 0.95 * math.exp(-d / 30.0) * (0.75 + 0.25 * (wy > 0))
        lx, ly = lamp_w
        dist = math.sqrt((wx - lx) ** 2 + (wy - ly) ** 2 + (d - lamp_d) ** 2)
        lamp = 0.85 * math.exp(-dist / 34.0)
        return outside + lamp

    for y in range(BREACH_H):
        for x in range(BREACH_W):
            if not breach_mask(x, y):
                continue
            px, py = x + 0.5, y + 0.5
            if _inside_section(px, py, s_end):  # the far end wall
                wx, wy = (px - vx) / s_end, (py - vy) / s_end
                L = light(wx, wy, end_d)
                course = int((wy + 400) // 7)
                joint = int((wy + 400) % 7) == 0 or int((wx + 400 + (5 if course % 2 else 0)) % 14) == 0
                i = int(L * 9)
                c = C("brick", max(0, i - 2)) if joint else C("brick", i)
                cv.put(x, y, c)
                continue
            lo, hi = s_end, 1.0
            for _ in range(22):
                mid = (lo + hi) / 2
                if _inside_section(px, py, mid):
                    hi = mid
                else:
                    lo = mid
            s = hi
            d = FOCAL / s - FOCAL
            wx, wy = (px - vx) / s, (py - vy) / s
            half = (JAMB_R - JAMB_L) / 2
            spring_w = SPRING - vy
            floor_w = FLOOR_Y - vy
            if abs(wy - floor_w) < 1.2 and abs(wx) < half - 0.5:
                surf = "floor"
            elif abs(abs(wx) - half) < 1.2 and wy >= spring_w:
                surf = "wall"
            else:
                surf = "arch"
            L = light(wx, wy, d)
            if surf == "floor":
                # packed rubble and dust; lumps in world space
                gx, gz = int((wx + 200) // 9), int(d // 7)
                v = hn(gx, gz, 120)
                i = int(L * 8.5)
                c = C("floor", i + (1 if v > 0.75 else 0))
                if v < 0.18:
                    c = C("stone", min(8, i + 1))
                cv.put(x, y, c)
            elif surf == "wall":
                course = int((wy + 400) // 7)
                zz = d + (7 if course % 2 else 0)
                joint = int((wy + 400) % 7) == 0 or int(zz % 15) == 0
                v = hn(int(zz // 15), course, 121 + (wx > 0))
                i = int(L * 9.5) + (1 if v > 0.8 else 0) - (1 if v < 0.15 else 0)
                c = C("brick", max(0, i - 2)) if joint else C("brick", max(0, i))
                if wx > 0:  # the far (right) wall faces the left: a touch darker
                    c = C("brick", max(0, (i - 3) if joint else (i - 1)))
                cv.put(x, y, c)
            else:
                ang = math.atan2(-(wy - spring_w), wx) if wy < spring_w else 0.0
                course = int(ang * 14)
                zz = d + (7 if course % 2 else 0)
                joint = int(zz % 15) == 0 or int(ang * 140) % 10 == 0
                i = int(L * 8.0)
                cv.put(x, y, C("brick", max(0, i - 2)) if joint else C("brick", max(0, i - 1)))

    def to_screen(wx, wy, d):
        s = FOCAL / (FOCAL + d)
        return vx + wx * s, vy + wy * s, s

    # shoring sets, far to near: two posts, a cap (lintel) and knee braces
    half = (JAMB_R - JAMB_L) / 2
    for n, d in enumerate(reversed(frames_d)):
        Lf = light(0.0, 0.0, d) + 0.05
        face = int(Lf * 6.5)
        x0l, y_top, s = to_screen(-half + 2, SPRING - vy - 2, d)
        x1l, y_bot, _ = to_screen(-half + 11, FLOOR_Y - vy, d)
        x0r, _, _ = to_screen(half - 11, 0, d)
        x1r, _, _ = to_screen(half - 2, 0, d)
        cap_b = to_screen(0, SPRING - vy + 8, d)[1]
        for y in range(int(y_top), int(y_bot) + 1):
            for x in range(int(x0l), int(math.ceil(x1l))):
                if breach_mask(x, y):
                    cv.put(x, y, C("wood", face + (1 if x == int(x0l) else 0)))
            for x in range(int(x0r), int(math.ceil(x1r))):
                if breach_mask(x, y):
                    cv.put(x, y, C("wood", max(0, face - 1) if x < int(x1r) - 1 else max(0, face - 2)))
        for y in range(int(y_top), int(math.ceil(cap_b))):
            for x in range(int(x0l), int(math.ceil(x1r))):
                if breach_mask(x, y):
                    edge = y == int(y_top)
                    cv.put(x, y, C("wood", face + 1 if edge else face))
        # cap underside (seen from below) and inner faces of the posts, one step darker
        nb = to_screen(0, SPRING - vy + 8, d + 10)[1]
        for y in range(int(cap_b), int(math.ceil(nb)) + 1):
            for x in range(int(x1l), int(x0r)):
                if breach_mask(x, y):
                    cv.put(x, y, C("wood", max(0, face - 2)))
        # knee braces on the two nearest sets
        if d <= 60.0:
            for k in range(int(14 * s)):
                bx = x1l + k
                by = cap_b + k
                for t in range(max(2, int(4 * s))):
                    if breach_mask(int(bx), int(by + t)):
                        cv.put(bx, by + t, C("wood", max(0, face - 1)))
                bxr = x0r - 1 - k
                for t in range(max(2, int(4 * s))):
                    if breach_mask(int(bxr), int(by + t)):
                        cv.put(bxr, by + t, C("wood", max(0, face - 2)))
    # the far lamp: a caged bulb under the last cap, with a warm halo on the cap
    lx, ly, ls = to_screen(lamp_w[0], lamp_w[1], lamp_d)
    lx, ly = int(round(lx)), int(round(ly))
    cv.vline(lx, int(to_screen(0, SPRING - vy, lamp_d)[1]), ly - 2, C("iron", 2))
    for x, y, c in [(lx - 1, ly - 1, C("iron", 3)), (lx, ly - 1, C("iron", 4)), (lx + 1, ly - 1, C("iron", 3)),
                    (lx - 1, ly, C("flame", 3)), (lx, ly, C("flame", 5)), (lx + 1, ly, C("flame", 3)),
                    (lx - 1, ly + 1, C("flame", 2)), (lx, ly + 1, C("flame", 4)), (lx + 1, ly + 1, C("flame", 2)),
                    (lx, ly + 2, C("iron", 2))]:
        cv.put(x, y, c)
    # rubble lumps on the near floor and a collapsed bank against the left wall
    for k in range(26):
        d = 4 + hn(k, 1, 130) ** 1.6 * 120
        wx = -half + 8 + hn(k, 2, 131) * (2 * half - 16)
        sx, sy, s = to_screen(wx, FLOOR_Y - vy, d)
        r = max(1, int(5 * s))
        Lk = light(wx, 60, d)
        for yy in range(-r, 1):
            for xx in range(-r - 1, r + 2):
                if xx * xx / ((r + 1) ** 2) + yy * yy / (r * r) <= 1.0 and breach_mask(int(sx + xx), int(sy + yy)):
                    top = yy == -r
                    cv.put(sx + xx, sy + yy, C("stone", int(Lk * 9) + (2 if top else 0)))
    for y in range(150, 204):  # the collapsed bank: masonry slumped against the left jamb
        bank_w = int((y - 150) * 0.55)
        for x in range(30, 30 + bank_w):
            if breach_mask(x, y):
                v = hn((x + y // 4) // 5, y // 4, 140)
                Lb = light(-half + (x - 30), 60, 6 + (204 - y) * 0.3)
                i = int(Lb * 9)
                c = C("brick", i + (1 if v > 0.6 else 0)) if v > 0.3 else C("brick", max(0, i - 2))
                if x == 30 + bank_w - 1:
                    c = C("brick", min(9, i + 2))
                cv.put(x, y, c)
    return cv


# ---------------------------------------------------------------------------
# Piece table (metadata for the spec and the mock-up compositor)
# ---------------------------------------------------------------------------
PIECES: dict[str, dict] = {
    # zone 1
    "oss_breach_depth": {"fn": oss_breach_depth, "pivot": [0, 0], "layer": "structure", "zone": 1,
                         "anchor": "top_left = the act1_gallery_breach placement (drawn after it)",
                         "lights": [{"id": "far_lamp", "offset": [94, 120], "colour": "#f2b060", "radius": 70,
                                     "intensity": 0.22, "glow": {"radius": 10, "additive": 0.16},
                                     "group": "scene"}]},
    "oss_niche_row": {"fn": lambda: oss_niche_row(3, 2, (), 0), "pivot": [0, 0], "layer": "backwall_decal",
                      "zone": 1, "anchor": "top_left, mid band (y 128..208), wall sections only"},
    "oss_niche_row_b": {"fn": lambda: oss_niche_row(2, 2, ((1, 1),), 1), "pivot": [0, 0],
                        "layer": "backwall_decal", "zone": 1,
                        "anchor": "top_left, mid band (y 128..208), wall sections only"},
    "oss_rubble_lip": {"fn": oss_rubble_lip, "pivot": [48, 83], "layer": "foreground", "zone": 1,
                       "anchor": "bottom_centre on the bottom edge of the view"},
    "oss_timber_end_l": {"fn": oss_timber_end, "pivot": [0, 359], "layer": "foreground", "zone": 1,
                         "anchor": "bottom_left on the bottom edge of the view, at the left room edge"},
    "oss_timber_end_r": {"fn": lambda: oss_timber_end().mirrored(), "pivot": [23, 359],
                         "layer": "foreground", "zone": 1,
                         "anchor": "bottom_right on the bottom edge of the view, at the right room edge"},
    "oss_floor_grit_a": {"fn": lambda: oss_floor_grit(48, 0), "pivot": [24, 6], "layer": "prop", "zone": 1,
                         "anchor": "on the deck, pivot on the walking line minus 14"},
    "oss_floor_grit_b": {"fn": lambda: oss_floor_grit(32, 1), "pivot": [16, 6], "layer": "prop", "zone": 1,
                         "anchor": "on the deck, pivot on the walking line minus 14"},
    "oss_breach_threshold": {"fn": oss_breach_threshold, "pivot": [88, 15], "layer": "prop", "zone": 1,
                             "anchor": "bottom_centre under the breach centre, on the deck"},
    # zone 6
    "bath_pool_niche": {"fn": bath_pool_niche, "pivot": [80, 143], "layer": "structure", "zone": 6,
                        "anchor": "bottom_centre on the deck back edge (y 288); aperture: clear the backwall cells"},
    "bath_lamp_cold": {"fn": bath_lamp_cold, "pivot": [12, 0], "layer": "prop", "zone": 6,
                       "anchor": "top_centre on the ceiling underside",
                       "lights": [{"id": "bulb", "offset": [12, 42], "colour": "#cfe8e0", "radius": 190,
                                   "intensity": 0.3, "glow": {"radius": 24, "additive": 0.1}, "group": "scene"},
                                  {"id": "floor_pool", "offset": [12, 42], "project": "walk_line",
                                   "project_dy": -6, "squash_y": 0.34, "colour": "#cfe8e0", "radius": 120,
                                   "intensity": 0.2, "group": "scene"}]},
    "bath_bench": {"fn": bath_bench, "pivot": [24, 63], "layer": "structure", "zone": 6,
                   "anchor": "slab top = the 48 px shelf platform top; foot on the walking line"},
    "bath_bench_ledge": {"fn": bath_bench_ledge, "pivot": [0, 0], "layer": "structure", "zone": 6,
                         "anchor": "slab top = the 128 px shelf platform top; brackets to the wall"},
    "bath_soffit": {"fn": bath_soffit, "pivot": [0, 0], "layer": "structure", "zone": 6,
                    "anchor": "top_left on the ceiling underside over the Rot sticker surface"},
    "bath_drain_grate": {"fn": bath_drain_grate, "pivot": [16, 4], "layer": "prop", "zone": 6,
                         "anchor": "on the deck, centre on the walking line minus 14"},
    "bath_kerb_end": {"fn": bath_kerb_end, "pivot": [0, 55], "layer": "foreground", "zone": 6,
                      "anchor": "bottom_left on the bottom edge of the view, at the left room edge"},
    "bath_drain_kerb_fg": {"fn": bath_drain_kerb_fg, "pivot": [32, 23], "layer": "foreground", "zone": 6,
                           "anchor": "bottom_centre on the bottom edge of the view"},
}
TILESET = "bath_tile_wall"


def build_all() -> dict[str, dict]:
    grids = {}
    for name, meta in PIECES.items():
        grids[name] = to_grid(meta["fn"](), meta["pivot"], name)
    cv, rects = bath_tile_wall()
    grid = to_grid(cv, [0, 0], TILESET)
    grids[TILESET] = grid
    return grids


def tile_rects() -> dict[str, list[int]]:
    return bath_tile_wall()[1]


def dump(grid: dict) -> str:
    return json.dumps(grid, indent=1) + "\n"


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", action="store_true", help="compare with the committed grids, write nothing")
    args = ap.parse_args(argv)
    grids = build_all()
    bad = []
    for name, grid in grids.items():
        path = OUT_DIR / f"{name}.grid.json"
        if args.check:
            if not path.exists() or path.read_text() != dump(grid):
                bad.append(name)
        else:
            OUT_DIR.mkdir(parents=True, exist_ok=True)
            path.write_text(dump(grid))
    if bad:
        print("differs from the committed grid:", ", ".join(bad))
        return 1
    print(f"{'checked' if args.check else 'wrote'} {len(grids)} grids in {OUT_DIR.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
