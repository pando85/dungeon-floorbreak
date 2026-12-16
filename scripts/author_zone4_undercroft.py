#!/usr/bin/env python3
"""Authoring record for ZONE4-DESIGN: the zone 4 (The Undercroft) design art, rooms warren and hoarder.

This deterministic *authoring aid* writes one editable ``pixel-grid-v1`` source per piece to
``assets/source/props/floor01/zone4_undercroft/`` (grid sources only, like the ZONE-DESIGN-A key
grids: no ``.ase``, no manifest, no export entry, so the existing exports stay byte-identical).
The design page is ``docs/02-art/zone4-undercroft-design.md``; the piece metadata (layer, pivot,
anchor, lights) is the ``PIECES`` table below and the page's hand-off notes.

How the pixels are made. Masonry, concrete and the floor come from small painters (a flat value per
brick or block, a value plan by height); the small pieces the eye lands on (the bulb, the eggs,
the bear, the hook, the bay plates) are typed pixel maps in this file. Every piece was rendered
and looked at in the lit composite of its room after each change
(``scripts/zone4_undercroft_mockups.py``); the committed grids are the sources to edit from here
on. Nothing is traced, cropped or resampled from any image.

Colours are named entries of the ``floor01-catacomb-v2`` ramps (``scripts/author_floor01_kit.py``)
plus the three ramps the design page adds for this zone (``slate``, ``card``, ``bulb``).

Usage::

    python3 scripts/author_zone4_undercroft.py            # write the grids
    python3 scripts/author_zone4_undercroft.py --check    # rebuild in memory, compare with the committed grids
"""
from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import author_floor01_kit as kit  # noqa: E402  (ramps, grid keys)

OUT_DIR = ROOT / "assets/source/props/floor01/zone4_undercroft"

# ---------------------------------------------------------------------------
# Palette: the catacomb ramps plus the three zone 4 ramps (index 0 = darkest).
# ---------------------------------------------------------------------------
NEW_RAMPS = {
    # cold grey-green: sand-lime blockwork of the bricked bays, the concrete floor, enamel
    "slate": ["#0b0e12", "#12171c", "#1a2127", "#242d33", "#303a3e", "#3e4a4b", "#4f5c58", "#646f66",
              "#7d8778", "#9aa08c"],
    # cardboard, packing straw, linen, old paper
    "card": ["#2b241f", "#453a30", "#635444", "#84725a", "#a59375", "#c4b596"],
    # the sick yellow of a cheap work bulb, and the worn hazard paint that matches it
    "bulb": ["#3b3a14", "#6a6620", "#9d972f", "#cfc84c", "#eee98a", "#fbfad2"],
}
RAMPS = dict(kit.RAMPS)
RAMPS.update(NEW_RAMPS)
RAMP_ORDER = list(RAMPS)

# Layout geometry shared with the mock-up script (layout px, y down; screen y = layout y - 20).
FLOOR_BACK = 288     # the wall meets the floor surface here
WALK = 308           # walking line
CEIL = 80            # ceiling underside (the rooms declare ceiling_px 228)
SPRING = 196         # springing line of every bay arch (92 px above the floor back line)
ARCH_R = 136.67      # one radius for every span: a family of flat segmental arches
RING = 14            # arch ring thickness (two rowlock courses)
FOOT = 18            # how far a ring foot bears on a pier beyond the opening
PIER_W = 48


def C(ramp: str, i: float) -> str:
    n = len(RAMPS[ramp])
    return kit.colour_name(ramp, max(0, min(n - 1, int(round(i)))))


def rgba(name: str) -> str:
    ramp, idx = name.rsplit("_", 1)
    return RAMPS[ramp][int(idx)] + "ff"


def hn(x: int, y: int, s: int = 0) -> float:
    """Deterministic hash noise in [0, 1)."""
    v = (int(x) * 374761393 + int(y) * 668265263 + s * 2246822519 + 0x9E3779B9) & 0xFFFFFFFF
    v = ((v ^ (v >> 13)) * 1274126177) & 0xFFFFFFFF
    v = (v ^ (v >> 16)) & 0xFFFFFFFF
    return (v & 0xFFFFFF) / float(0x1000000)


def vnoise(x: float, y: float, s: int, cell: float) -> float:
    """Smooth value noise in [0, 1) (bilinear over a hash lattice)."""
    gx, gy = x / cell, y / cell
    x0, y0 = math.floor(gx), math.floor(gy)
    fx, fy = gx - x0, gy - y0
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    a, b = hn(x0, y0, s), hn(x0 + 1, y0, s)
    c, d = hn(x0, y0 + 1, s), hn(x0 + 1, y0 + 1, s)
    return (a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy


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
            self.p[int(y)][int(x)] = None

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

    def line(self, x0, y0, x1, y1, c) -> None:
        n = int(max(abs(x1 - x0), abs(y1 - y0)))
        for i in range(n + 1):
            t = i / n if n else 0
            self.put(round(x0 + (x1 - x0) * t), round(y0 + (y1 - y0) * t), c)

    def blit(self, other: "Canvas", ox: int, oy: int) -> None:
        for y in range(other.h):
            for x in range(other.w):
                if other.p[y][x]:
                    self.put(ox + x, oy + y, other.p[y][x])

    def mirrored(self) -> "Canvas":
        out = Canvas(self.w, self.h)
        out.p = [list(reversed(row)) for row in self.p]
        return out


N8 = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)]


def clean(cv: Canvas) -> None:
    """No opaque pixel without an opaque neighbour."""
    for y in range(cv.h):
        for x in range(cv.w):
            if cv.p[y][x] and not any(cv.get(x + dx, y + dy) for dx, dy in N8):
                cv.p[y][x] = None


def to_grid(cv: Canvas, pivot, tag: str) -> dict:
    clean(cv)
    used = sorted({c for row in cv.p for c in row if c},
                  key=lambda n: (RAMP_ORDER.index(n.rsplit("_", 1)[0]), n))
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


def stamp(cv: Canvas, ox: int, oy: int, rows: list[str], legend: dict[str, str]) -> None:
    """Typed pixel map: one character per pixel, '.' is transparent."""
    for y, row in enumerate(rows):
        for x, ch in enumerate(row):
            if ch != "." and ch != " ":
                cv.put(ox + x, oy + y, legend[ch])


# ---------------------------------------------------------------------------
# Materials
# ---------------------------------------------------------------------------

def old_brick(cv: Canvas, x0: int, y0: int, w: int, h: int, idx, ox: int = 0, oy: int = 0,
              seed: int = 0, mask=None, joint: float = 1.1) -> None:
    """The vault's own masonry: dark purple catacomb brick, 16x8 running bond, one flat value per
    brick. ``idx(wy)`` is the value plan by layout y (``wy = oy + y``)."""
    for y in range(h):
        for x in range(w):
            if mask and not mask(x0 + x, y0 + y):
                continue
            gx, gy = x + ox, y + oy
            row = gy // 8
            off = 8 if row % 2 else 0
            bx = (gx + off) // 16
            lx, ly = (gx + off) % 16, gy % 8
            base = idx(row * 8 + 4 + int((hn(bx, row, seed + 2) - 0.5) * 26))
            j = hn(bx, row, seed + 11)
            v = base + (0.8 if j > 0.88 else -0.7 if j < 0.16 else 0.0)
            if ly == 7 or lx == 15:
                v = base - joint
            cv.put(x0 + x, y0 + y, C("brick", v))


def blockwork(cv: Canvas, x0: int, y0: int, w: int, h: int, idx, ox: int = 0, oy: int = 0,
              seed: int = 0, mask=None) -> None:
    """The bay infill: pale sand-lime blocks, 24x12 running bond, very low contrast, a damp bloom
    low on the wall. ``idx(wx, wy)`` is the value plan in layout px."""
    for y in range(h):
        for x in range(w):
            if mask and not mask(x0 + x, y0 + y):
                continue
            gx, gy = x + ox, y + oy
            row = gy // 12
            off = 12 if row % 2 else 0
            bx = (gx + off) // 24
            lx, ly = (gx + off) % 24, gy % 12
            base = idx(gx, row * 12 + 6 + int((hn(bx, row, seed + 4) - 0.5) * 20))
            j = hn(bx, row, seed + 23)
            v = base + (0.55 if j > 0.9 else -0.55 if j < 0.12 else 0.0)
            if ly == 11 or lx == 23:
                v = base - 0.75
            cv.put(x0 + x, y0 + y, C("slate", v))


def infill_plan(seed: int):
    """Value plan of a bay's infill: the 56 px behind the actors are the palest and calmest part of
    the wall; it falls off towards the arch."""
    def idx(gx: int, gy: int) -> float:
        if gy >= FLOOR_BACK - 6:      # skirting course
            return 4.6
        if gy >= 228:
            v = 6.2
        elif gy >= 204:
            v = 5.6
        elif gy >= SPRING - 10:
            v = 4.9
        elif gy >= 166:
            v = 4.2
        else:
            v = 3.5
        # damp: a few long drips from the arch, above head height only
        if gy < 236 and hn(gx // 3, 0, seed + 31) > 0.93:
            reach = 150 + int(hn(gx // 3, 1, seed + 31) * 86)
            if gy < reach:
                v -= 0.6
        return v
    return idx


def wall_plan(gy: int) -> float:
    if gy < 104:
        return 1.0
    if gy < 136:
        return 1.5
    if gy < 176:
        return 2.0
    if gy < 232:
        return 2.5
    return 3.0


# ---------------------------------------------------------------------------
# Backwall: the plain vault wall, the ceiling of jack arches, piers, bays
# ---------------------------------------------------------------------------

def vault_wall() -> Canvas:
    """256 x 216 seamless strip of old vault brick, layout y 72..288 (the top 8 px sit behind the
    ceiling scallops)."""
    cv = Canvas(256, FLOOR_BACK - 72)
    old_brick(cv, 0, 0, cv.w, cv.h, wall_plan, 0, 72, seed=1, joint=0.7)
    # a damp tide low on the wall and a skirting line
    for x in range(cv.w):
        cv.put(x, cv.h - 1, C("brick", 1))
    return cv


def vault_ceiling() -> Canvas:
    """64 x 80 seamless strip, layout y 0..80: brick jack arches between iron joists (the fireproof
    floor of the shop above). The underside is flat at 80 on the joists and rises 8 px between."""
    cv = Canvas(64, CEIL)
    for x in range(64):
        t = (x - 6) / 58.0
        under = CEIL if x < 6 else CEIL - round(8 * math.sin(math.pi * max(0.0, min(1.0, t))) ** 0.8)
        for y in range(under):
            v = 0.2 + (0.9 if hn((x + (8 if (y // 8) % 2 else 0)) // 16, y // 8, 5) > 0.8 else 0.0)
            if y % 8 == 7:
                v = 0.0
            cv.put(x, y, C("brick", v))
        if x >= 6:
            cv.put(x, under - 1, C("brick", 2))      # the lit arris of the arch
            cv.put(x, under - 2, C("brick", 1))
    # the joist: web hidden, bottom flange 6 px wide
    cv.rect(0, 0, 6, CEIL, C("iron", 1))
    cv.vline(0, 0, CEIL - 1, C("iron", 0))
    cv.vline(5, 0, CEIL - 1, C("iron", 0))
    cv.hline(0, 5, CEIL - 1, C("iron", 3))
    cv.hline(0, 5, CEIL - 2, C("iron", 2))
    for y in (20, 44, 68):
        cv.put(2, y, C("iron", 3))
        cv.put(3, y, C("iron", 2))
    return cv


def vault_pier(guard: float = 1.0) -> Canvas:
    """52 x 92: a squat brick pier, layout y 196..288, with a concrete collar, iron corner guards
    and what is left of a hazard band. ``guard`` is how much of the paint survives (0..1)."""
    cv = Canvas(PIER_W + 4, FLOOR_BACK - SPRING)

    def plan(gy: int) -> float:
        return 3.1 if gy >= 224 else 2.6

    old_brick(cv, 2, 8, PIER_W, cv.h - 8, plan, 0, SPRING + 8, seed=3)
    for y in range(8, cv.h):                     # volume: lit left arris, shadowed right
        for x, d in ((2, 0.8), (3, 0.4), (PIER_W, -0.6), (PIER_W + 1, -1.0)):
            c = cv.get(x, y)
            if c:
                cv.put(x, y, C("brick", int(c[-2:]) + d))
    # impost block
    cv.rect(0, 0, cv.w, 8, C("slate", 4))
    cv.hline(0, cv.w - 1, 0, C("slate", 6))
    cv.hline(0, cv.w - 1, 1, C("slate", 5))
    cv.hline(0, cv.w - 1, 7, C("slate", 2))
    cv.vline(0, 0, 7, C("slate", 5))
    cv.vline(cv.w - 1, 0, 7, C("slate", 2))
    cv.vline(26, 2, 6, C("slate", 3))
    cv.hline(2, PIER_W + 1, 8, C("brick", 1))    # shadow under the impost
    # concrete collar: the lowest 38 px
    top = cv.h - 38
    for y in range(top, cv.h):
        for x in range(2, PIER_W + 2):
            v = 5.0
            if x < 5:
                v = 6.0
            elif x > PIER_W - 2:
                v = 4.0
            if hn(x // 3, y // 2, 41) > 0.93:
                v -= 0.6
            cv.put(x, y, C("slate", v))
    cv.hline(2, PIER_W + 1, top, C("slate", 7))
    cv.hline(2, PIER_W + 1, cv.h - 1, C("slate", 3))
    # hazard band, 6 px, mostly worn off
    for y in range(top + 3, top + 9):
        for x in range(2, PIER_W + 2):
            stripe = ((x + y) // 5) % 2 == 0
            keep = vnoise(x, y * 2, 77, 7.0) < guard * 0.62
            if keep:
                cv.put(x, y, C("bulb", 2 if x < 26 else 1) if stripe else C("slate", 2))
    # iron corner guards with two rivets each
    for x0 in (2, PIER_W - 1):
        cv.rect(x0, top + 12, 3, 26, C("iron", 3))
        cv.vline(x0, top + 12, cv.h - 1, C("iron", 5 if x0 == 2 else 2))
        cv.put(x0 + 1, top + 16, C("iron", 1))
        cv.put(x0 + 1, top + 32, C("iron", 1))
    return cv


def arch_geom(span: int) -> tuple[float, float, float]:
    """(half, centre y in layout px, intrados crown y) of a bay arch of this span."""
    half = span / 2.0
    cy = SPRING + math.sqrt(ARCH_R * ARCH_R - half * half)
    return half, cy, cy - ARCH_R


def bay_size(span: int) -> tuple[int, int, int]:
    """(width, height, top layout y) of a bay piece."""
    _half, _cy, crown = arch_geom(span)
    top = int(math.floor(crown - RING))
    return span + 2 * FOOT, FLOOR_BACK - top, top


def paint_ring(cv: Canvas, span: int, top: int, seed: int) -> None:
    """The arch ring: two rowlock courses of old brick, voussoirs cut by radius."""
    half, cy, _crown = arch_geom(span)
    cx = FOOT + half
    for y in range(cv.h):
        gy = top + y
        if gy >= SPRING:
            break
        for x in range(cv.w):
            dx, dy = x + 0.5 - cx, gy + 0.5 - cy
            rho = math.hypot(dx, dy)
            if not (ARCH_R <= rho < ARCH_R + RING):
                continue
            course = 0 if rho < ARCH_R + RING / 2 else 1
            arc = math.atan2(dx, -dy) * (ARCH_R + 3.5 + 7 * course)
            k = math.floor(arc / 7.0 + (0.5 if course else 0.0))
            frac = (arc / 7.0 + (0.5 if course else 0.0)) - k
            v = 3.2 + (0.8 if hn(k, course, seed) > 0.8 else -0.7 if hn(k, course, seed) < 0.2 else 0)
            if frac > 0.86 or abs(rho - (ARCH_R + RING / 2)) < 0.5:
                v = 1.8
            if rho < ARCH_R + 1.0:
                v = 4.2                      # the intrados arris catches the light from below
            if rho >= ARCH_R + RING - 1.0:
                v = 1.6
            cv.put(x, y, C("brick", v))


def bay_mask(span: int, top: int):
    """Predicate: is piece pixel (x, y) inside the bay opening (under the arch, between the piers)."""
    half, cy, _crown = arch_geom(span)
    cx = FOOT + half

    def inside(x: int, y: int) -> bool:
        gy = top + y
        if not (FOOT <= x < FOOT + span):
            return False
        if gy >= SPRING:
            return True
        return math.hypot(x + 0.5 - cx, gy + 0.5 - cy) < ARCH_R
    return inside


def paint_reveal(cv: Canvas, span: int, top: int, inside) -> None:
    """The recess: the infill sits a brick back, so the ring and the left pier shade its edge."""
    half, cy, _crown = arch_geom(span)
    cx = FOOT + half
    for y in range(cv.h):
        gy = top + y
        for x in range(FOOT, FOOT + span):
            if not inside(x, y):
                continue
            c = cv.get(x, y)
            if not c or not c.startswith("slate"):
                continue
            d = 0.0
            if gy < SPRING + 2:
                depth = ARCH_R - math.hypot(x + 0.5 - cx, gy + 0.5 - cy)
                if depth < 2:
                    d = 1.6
                elif depth < 5:
                    d = 0.9
            if x - FOOT < 2:
                d = max(d, 1.4)
            elif x - FOOT < 4:
                d = max(d, 0.7)
            if d:
                cv.put(x, y, C("slate", int(c[-2:]) - d))


PLATE = ["kkkkkkkkkkk",
         "kwwwwwwwwwk",
         "kwwwwwwwwwk",
         "kwwwwwwwwwk",
         "kwwwwwwwwwk",
         "kkkkkkkkkkk"]


def bay_plate(cv: Canvas, x: int, y: int, pips: int) -> None:
    """A dark enamel bay plate with pale pips, not a numeral (no lettering anywhere) and dark enough
    not to be taken for a lamp."""
    stamp(cv, x, y, PLATE, {"k": C("iron", 1), "w": C("slate", 2)})
    x0 = x + 6 - pips
    for i in range(pips):
        cv.put(x0 + 2 * i, y + 2, C("card", 4))
        cv.put(x0 + 2 * i, y + 3, C("card", 3))


def vault_bay(span: int = 208, variant: str = "a", pips: int = 3, seed: int = 0) -> Canvas:
    """A bricked-up storage bay: the arch ring and the infill under it. ``a`` plain with its plate,
    ``b`` with a cast vent, ``c`` plain without a plate."""
    w, h, top = bay_size(span)
    cv = Canvas(w, h)
    inside = bay_mask(span, top)
    blockwork(cv, 0, 0, w, h, infill_plan(seed), 0, top, seed=seed, mask=inside)
    cx = FOOT + span // 2
    if variant == "b":
        # a cast vent set in the infill, high on one side
        vx, vy = cx + 34, SPRING - top - 22
        cv.rect(vx, vy, 20, 12, C("iron", 1))
        for i in range(4):
            cv.hline(vx + 2, vx + 17, vy + 2 + 2 * i + (1 if i > 1 else 0), C("iron", 3))
        cv.rect(vx, vy, 20, 1, C("iron", 3))
        for k in range(26):                                # the rust it has wept down the blocks
            if hn(k, 0, 19) > 0.25:
                cv.put(vx + 5 + (k // 9), vy + 12 + k, C("slate", 3))
    if variant in ("a", "b"):
        bay_plate(cv, cx - 5, int(arch_geom(span)[2]) - top + 10, pips)
    paint_reveal(cv, span, top, inside)
    paint_ring(cv, span, top, seed + 5)
    return cv


# ---------------------------------------------------------------------------
# The floor: a poured concrete slab with a worn aisle line at its front edge
# ---------------------------------------------------------------------------

def vault_floor() -> tuple[Canvas, dict]:
    """128 x 80 tile sheet: 8 columns x 5 rows of 16 px tiles (deck_back, deck_front, face_a,
    face_b, fill). The surface is rows 0..24 of the sheet; the walking line is y 20."""
    cv = Canvas(128, 80)
    for x in range(128):
        for y in range(80):
            if y == 0:
                c = C("slate", 1)                        # where the wall stands on the slab
            elif y < 24:
                v = 3.0 + (0.4 if y > 14 else 0.0)        # a touch paler towards the viewer
                n = hn(x, y, 51)
                if n > 0.965:
                    v += 1.0
                elif n < 0.03:
                    v -= 1.0
                if x % 64 == 0 or (y == 9 and hn(x // 5, 0, 52) > 0.35):
                    v = 2.0                              # day joints of the pour
                c = C("slate", v)
            elif y == 24:
                c = C("slate", 6)                        # the arris of the slab
            elif y == 25:
                c = C("slate", 1)
            elif y < 38:
                v = 2.6 - (y - 26) * 0.05
                if (y - 26) % 6 == 5 and hn(x // 9, y, 53) > 0.3:
                    v -= 0.8                             # board marks of the formwork
                c = C("slate", v)
            else:
                row = (y - 38) // 8
                off = 8 if row % 2 else 0
                lx, ly = (x + off) % 16, (y - 38) % 8
                v = 1.6 - row * 0.35 + (0.6 if hn((x + off) // 16, row, 54) > 0.85 else 0.0)
                if ly == 7 or lx == 15:
                    v -= 1.0
                c = C("brick", v)
            cv.put(x, y, c)
    # the aisle line: 2 px of yellow floor paint just in front of the walking line, mostly worn away
    for x in range(128):
        wear = vnoise(x, 0, 55, 9.0)
        if wear < 0.60:
            cv.put(x, 21, C("bulb", 1))
            cv.put(x, 22, C("bulb", 1 if wear > 0.25 else 2))
        elif wear < 0.7:
            cv.put(x, 22, C("bulb", 0))
    rects = {}
    for r, name in enumerate(("deck_back", "deck_front", "face_a", "face_b", "fill")):
        for c in range(8):
            rects[f"vault_{name}_{c + 1}"] = [c * 16, r * 16, 16, 16]
    return cv, rects


def vault_floor_hazard() -> Canvas:
    """128 x 24: the painted keep-clear box under the hanging stack (its footprint, room x 752..880),
    lying on the floor surface (layout y 288..312). A line front and back, a short hatched end
    each side; worn, and quiet where the feet go."""
    cv = Canvas(128, 24)
    for x in range(128):
        wear = vnoise(x, 3, 61, 6.0)
        for y in (2, 3):
            if wear < 0.7:
                cv.put(x, y, C("bulb", 1))
        for y in (20, 21, 22):
            if wear < 0.82:
                cv.put(x, y, C("bulb", 2 if y == 20 else 1))
    for x in list(range(0, 10)) + list(range(118, 128)):
        for y in range(2, 23):
            if vnoise(x * 2, y * 2, 62, 5.0) < 0.7 and ((x + y) // 4) % 2 == 0:
                cv.put(x, y, C("bulb", 1))
    return cv


# ---------------------------------------------------------------------------
# Light: the caged work bulb on its cord, the conduit it hangs from
# ---------------------------------------------------------------------------
BULB_BOX = [
    ".....jjjjjjjj.....",
    ".....jJJJJJJj.....",
    ".....jJjjjjJj.....",
    ".....jjjjjjjj.....",
]
BULB_FLEX = [".........c........", ".........c........", ".........C........", ".........c........"]
BULB_LAMP = [
    "........cmc.......",
    ".......cmmmc......",
    "......hssssssd....",
    ".....hssssssssd...",
    "....hsssssssssdd..",
    "...hhssssssssssdd.",
    "..hhsssssssssssddd",
    "..diiiiiiiiiiiiid.",
    "......k.gyyg.k....",
    ".....k.gyYYyg.k...",
    ".....k.yYYYYy.k...",
    ".....kkyYYYYykk...",
    ".....k.yYYYYy.k...",
    ".....k.gyYYyg.k...",
    "......k.gyyg.k....",
    "......kk.gg.kk....",
    ".......kkkkkk.....",
    ".........kk.......",
]
FLEX_LONG, FLEX_SHORT = 64, 26


def bulb_glass_y(flex: int) -> int:
    """Piece y of the centre of the glass."""
    return len(BULB_BOX) + flex + 12


def bulb_legend(lit: bool) -> dict:
    return {
        "j": C("iron", 1), "J": C("iron", 4), "c": C("card", 1), "C": C("card", 2), "m": C("iron", 4),
        "h": C("slate", 8 if lit else 6), "s": C("slate", 6 if lit else 4), "d": C("slate", 3),
        "i": C("card", 5) if lit else C("slate", 2),
        "k": C("iron", 1),
        "g": C("bulb", 3) if lit else C("slate", 3),
        "y": C("bulb", 4) if lit else C("slate", 4),
        "Y": C("bulb", 5) if lit else C("slate", 5),
    }


def vault_bulb(lit: bool = True, flex: int = FLEX_LONG) -> Canvas:
    """18 px wide: junction box, flex, an enamel shade and the caged bulb. Hangs from the conduit."""
    rows = BULB_BOX + [BULB_FLEX[i % 4] for i in range(flex)] + BULB_LAMP
    cv = Canvas(18, len(rows))
    stamp(cv, 0, 0, rows, bulb_legend(lit))
    return cv


def vault_conduit() -> Canvas:
    """64 x 6 seamless: a surface conduit on saddle clips, run under the joists (layout y 82..88)."""
    cv = Canvas(64, 6)
    cv.hline(0, 63, 2, C("iron", 3))
    cv.hline(0, 63, 3, C("iron", 1))
    for x in (8, 40):
        cv.rect(x, 0, 3, 6, C("iron", 2))
        cv.put(x + 1, 0, C("iron", 4))
    return cv


# ---------------------------------------------------------------------------
# Stock: the iron rack, the bust, the pallet bank
# ---------------------------------------------------------------------------
def box(cv: Canvas, x: int, y: int, w: int, h: int, tone: float = 2.0, tape: bool = True, tag: bool = False) -> None:
    """A cardboard box seen square on: a lit top edge, a shaded right side, a strip of tape."""
    cv.rect(x, y, w, h, C("card", tone))
    cv.hline(x, x + w - 1, y, C("card", tone + 1.4))
    cv.vline(x, y, y + h - 1, C("card", tone + 0.6))
    cv.vline(x + w - 1, y, y + h - 1, C("card", tone - 1))
    cv.hline(x, x + w - 1, y + h - 1, C("card", tone - 1))
    if tape and w >= 10:
        cv.vline(x + w // 2, y + 1, y + h - 2, C("card", tone + 0.9))
    if tag:
        cv.rect(x + 3, y + 3, 3, 4, C("brick", 7))
        cv.put(x + 3, y + 3, C("brick", 8))


def crate(cv: Canvas, x: int, y: int, w: int, h: int) -> None:
    cv.rect(x, y, w, h, C("wood", 2))
    cv.hline(x, x + w - 1, y, C("wood", 4))
    for yy in range(y + 4, y + h - 1, 5):
        cv.hline(x + 1, x + w - 2, yy, C("wood", 1))
    cv.vline(x, y, y + h - 1, C("wood", 3))
    cv.vline(x + w - 1, y, y + h - 1, C("wood", 1))
    cv.hline(x, x + w - 1, y + h - 1, C("wood", 0))


def vault_rack(variant: str = "a") -> Canvas:
    """48 x 96: an iron storage rack against the wall, standing on the floor back line. The lowest
    third (behind the actors) is kept dark and plain; the stock that says "shop" is above head
    height. ``a`` cartons and a bolt of cloth, ``b`` the dress form, ``c`` picked half empty."""
    cv = Canvas(48, 96)
    shelves = [18, 44, 70, 91]
    for y in range(71, 94):                                 # the dark under the lowest shelf
        for x in range(2, 46):
            if (x + y) % 2 == 0:
                cv.put(x, y, C("slate", 2))
    if variant == "a":
        box(cv, 4, 7, 17, 11, 2.2)
        cv.rect(24, 12, 19, 6, C("brick", 5))               # a bolt of red cloth, lying
        cv.hline(24, 42, 12, C("brick", 7))
        cv.hline(24, 42, 17, C("brick", 4))
        cv.vline(24, 13, 16, C("brick", 6))
        cv.put(43, 14, C("brick", 6))
        cv.put(43, 15, C("brick", 4))
        box(cv, 3, 29, 14, 15, 1.8, tag=True)
        box(cv, 18, 33, 12, 11, 2.3)
        box(cv, 31, 27, 14, 17, 1.6)
        box(cv, 3, 52, 22, 18, 1.5)
        for i in range(5):                                  # folded linen
            cv.hline(28, 43, 68 - 3 * i, C("slate", 6 if i % 2 else 7))
            cv.hline(28, 43, 69 - 3 * i, C("slate", 4))
        crate(cv, 4, 77, 20, 14)
        crate(cv, 27, 81, 16, 10)
    elif variant == "b":
        box(cv, 3, 9, 15, 9, 2.0)
        box(cv, 24, 6, 19, 12, 1.7, tag=True)
        # a rail of unsold coats on hangers: the one thing here that could only come from a shop
        cv.hline(2, 45, 20, C("iron", 5))
        coats = (("brick", 5.0, 22), ("card", 3.0, 19), ("slate", 6.0, 23), ("brick", 4.0, 20), ("card", 4.0, 22))
        for i, (ramp, v, ln) in enumerate(coats):
            gx = 3 + 9 * i
            cv.put(gx + 3, 20, C("iron", 6))               # the hanger hook over the rail
            cv.put(gx + 3, 21, C("iron", 5))
            cv.hline(gx + 2, gx + 5, 22, C(ramp, v + 1))   # sloped shoulders
            cv.hline(gx + 1, gx + 6, 23, C(ramp, v + 1))
            for yy in range(24, 22 + ln):
                cv.hline(gx, gx + 7, yy, C(ramp, v))
                cv.put(gx, yy, C(ramp, v + 1))
                cv.put(gx + 7, yy, C(ramp, v - 1.4))
            for yy in range(23, 29):                       # the lapels
                cv.put(gx + 3 + (yy - 23) // 3, yy, C(ramp, v - 1.6))
            cv.hline(gx, gx + 7, 22 + ln, C(ramp, v - 1.4))
        for i in range(6):
            cv.hline(4, 20, 68 - 3 * i, C("slate", 6 if i % 2 else 5))
            cv.hline(4, 20, 69 - 3 * i, C("slate", 3))
        box(cv, 24, 55, 20, 15, 1.4)
        crate(cv, 4, 77, 20, 14)
    else:
        box(cv, 26, 8, 16, 10, 1.9)
        box(cv, 4, 35, 13, 9, 2.2)
        # a carton on its side, spilling tissue
        box(cv, 22, 58, 20, 12, 1.6, tape=False)
        cv.rect(15, 64, 8, 6, C("card", 4))
        cv.hline(14, 20, 68, C("card", 5))
        cv.put(13, 69, C("card", 4))
        cv.put(14, 69, C("card", 4))
        crate(cv, 24, 79, 19, 12)
        for x in range(6, 20):                              # a shelf board hanging by one end
            cv.put(x, 46 + (x - 6) // 2, C("iron", 3))
    for x, hi in ((0, 5), (46, 3)):
        cv.vline(x, 14, 95, C("iron", hi))
        cv.vline(x + 1, 14, 95, C("iron", 1))
    for i, y in enumerate(shelves):
        if variant == "c" and i == 1:
            cv.hline(20, 47, y, C("iron", 4))
            cv.hline(20, 47, y + 1, C("iron", 1))
            continue
        cv.hline(0, 47, y, C("iron", 4))
        cv.hline(0, 47, y + 1, C("iron", 1))
    cv.hline(0, 1, 95, C("iron", 1))
    cv.hline(46, 47, 95, C("iron", 1))
    return cv


def vault_stock_bank() -> Canvas:
    """64 x 48: a pallet of boxed stock, the art of the warren's two 48 px banks. Flat lit top,
    vertical opaque sides (it is a solid the heroes stand on)."""
    cv = Canvas(64, 48)
    for i, (x, w) in enumerate(((0, 22), (22, 20), (42, 22))):
        box(cv, x, 0, w, 21, 2.4 - 0.3 * (i % 2))
        box(cv, x, 21, w, 21, 2.0 + 0.3 * (i % 2), tag=i == 2)
    cv.hline(0, 63, 0, C("card", 5))
    cv.hline(0, 63, 1, C("card", 4))
    cv.hline(0, 63, 2, C("card", 1))
    # pallet
    cv.rect(0, 42, 64, 6, C("wood", 1))
    cv.hline(0, 63, 42, C("wood", 5))
    cv.hline(0, 63, 43, C("wood", 3))
    for x in (0, 28, 56):
        cv.rect(x, 44, 8, 4, C("wood", 3))
        cv.vline(x, 44, 47, C("wood", 4))
    cv.vline(0, 0, 47, C("card", 3))
    cv.vline(63, 0, 41, C("card", 0))
    return cv


# ---------------------------------------------------------------------------
# The warren: burrow mouths and the burst bay with the nest
# ---------------------------------------------------------------------------
EGG = ["..ooo..",
       ".oEEEo.",
       "oEHEEso",
       "oEEEEso",
       "oEEEsso",
       "oEEEsso",
       "oEEssso",
       ".osssо.".replace("о", "o"),
       "..ooo.."]


def egg(cv: Canvas, x: int, y: int, tone: float, speck: int) -> None:
    """One 7 x 9 egg: outlined, lit from the upper left, speckled now and then."""
    stamp(cv, x, y, EGG, {"o": C("stone", tone - 3.2), "E": C("stone", tone), "H": C("stone", tone + 1.6),
                          "s": C("stone", tone - 1.5)})
    if speck % 3 == 0:
        cv.put(x + 3, y + 5, C("stone", tone - 1.5))
    if speck % 4 == 1:
        cv.put(x + 4, y + 3, C("stone", tone - 1.5))


def straw(cv: Canvas, x: int, y: int, dx: int, n: int, seed: int) -> None:
    """A strand of shredded packing: a short 1 px line that sags."""
    yy = float(y)
    for i in range(n):
        cv.put(x + i * dx, round(yy), C("card", 3 if hn(x, i, seed) > 0.4 else 4))
        yy += 0.25 + hn(i, seed, 3) * 0.5


def burrow_mouth(variant: str = "a") -> Canvas:
    """A rat burrow gnawed through the foot of the infill. The hole stands on the floor back line
    (piece y 18); a small fan of spoil lies on the floor surface below it."""
    w, rx, ry = (46, 12.0, 15.0) if variant == "a" else (36, 9.0, 11.0)
    cv = Canvas(w, 25)
    base = 18
    cx = w / 2 + (0 if variant == "a" else 1)
    seed = 91 if variant == "a" else 97
    for y in range(base + 1):
        for x in range(w):
            dx, dy = (x + 0.5 - cx) / rx, (base + 0.5 - y) / ry
            wob = 0.80 + 0.40 * vnoise(x, y, seed, 4.0)
            d = math.hypot(dx, dy) / wob
            if d < 0.78:
                cv.put(x, y, C("slate", 0))
            elif d < 1.0:
                cv.put(x, y, C("brick", 0 if dy > 0.45 else 1))
            elif d < 1.2:
                # the gnawed rim: a pale fresh break on the upper left, shadow on the lower right
                cv.put(x, y, C("slate", 9 if (dx < 0.1 and dy > 0.3) else 7 if dx < 0.45 else 3))
    # tooth marks beside the hole
    marks = ((int(cx - rx) - 5, 6), (int(cx + rx) + 1, 9)) if variant == "a" else ((int(cx + rx) + 1, 8),)
    for x0, y0 in marks:
        cv.line(x0, y0, x0 + 2, y0 + 4, C("slate", 8))
        cv.line(x0 + 3, y0 + 1, x0 + 4, y0 + 4, C("slate", 8))
    # the spoil: a small tight fan of block crumbs at the lip, nothing further out
    for y in range(base + 1, base + 6):
        spread = (y - base) * 1.6
        for x in range(0, w - 1, 2):
            if abs(x + 1 - cx) > rx * 0.8 + spread:
                continue
            n = hn(x, y, seed + 5)
            if n > 0.42 + 0.1 * (y - base):
                c = C("slate", 7 if n > 0.85 else 5)
                cv.put(x, y, c)
                cv.put(x + 1, y, c)
    straw(cv, int(cx) - 5, base - 3, -1, 8, seed)
    straw(cv, int(cx) + 3, base - 2, 1, 8, seed + 1)
    if variant == "b":
        straw(cv, int(cx) - 2, base - 6, 1, 6, seed + 2)
    return cv


BURST_SILL = 252     # layout y of the foot of the breach: above Carl's hair (256) and the Guardian (264)


def breach_test(cx: float, seed: int):
    """Which infill has gone. Whole blocks go (the hole has block-stepped teeth), and a block next to
    a standing one leaves a jagged stub. The breach is a window above head height, plus a narrow
    notch to the floor behind the clutch."""
    def block_gone(bx: int, row: int) -> bool:
        off = 12 if row % 2 else 0
        bcx, bcy = bx * 24 - off + 12, row * 12 + 6
        if bcy > BURST_SILL:
            return abs(bcx - cx) < 15 + 6 * hn(bx, row, seed + 1)
        d = math.hypot((bcx - cx) / 62.0, (bcy - 220) / 38.0)
        return d < 0.84 + 0.32 * hn(bx, row, seed)

    def gone(gx: int, gy: int) -> bool:
        row = gy // 12
        off = 12 if row % 2 else 0
        bx = (gx + off) // 24
        if not block_gone(bx, row):
            return False
        lx = (gx + off) % 24
        k = (gy % 12) // 3
        if not block_gone(bx - 1, row) and lx < 2 + 8 * hn(bx * 5 + k, row, seed + 9):
            return False
        if not block_gone(bx + 1, row) and 23 - lx < 2 + 8 * hn(bx * 5 + k, row, seed + 10):
            return False
        up_off = 12 if (row - 1) % 2 else 0
        if not block_gone((gx + up_off) // 24, row - 1) and gy % 12 < 1 + 7 * hn(gx // 4, row, seed + 11):
            return False                                    # a stub still hanging from the block above
        if not block_gone((gx + up_off) // 24, row + 1) and 11 - gy % 12 < 1 + 5 * hn(gx // 5, row, seed + 12):
            return False                                    # rubble left on the sill
        return True
    return gone


def vault_bay_burst() -> Canvas:
    """The warren's landmark: a bricked bay burst open from the inside, its cell packed with eggs.
    The breach is a window above the heads, so the wall behind the fighters stays pale and plain;
    the clutch the player must break stands on the floor in front of the notch (room x 1600)."""
    span = 208
    w, h, top = bay_size(span)
    cv = Canvas(w, h)
    inside = bay_mask(span, top)
    cx = FOOT + span // 2
    gone = breach_test(cx, 5)

    def hole(x: int, y: int) -> bool:
        return inside(x, y) and gone(x, top + y)

    # the cell behind: a brick back wall you can read, falling into black towards the head and sides
    for y in range(h):
        for x in range(w):
            if not hole(x, y):
                continue
            gy = top + y
            side = abs(x - cx) / 66.0
            v = 3.0 - 1.4 * side * side - 1.6 * max(0.0, (226 - gy) / 40.0)
            if gy % 8 == 7 or (x + (8 if (gy // 8) % 2 else 0)) % 16 == 15:
                v -= 1.0
            elif hn((x + (8 if (gy // 8) % 2 else 0)) // 16, gy // 8, 6) > 0.75:
                v += 0.6
            cv.put(x, y, C("slate", max(0.0, v)))
    # a rack inside, pulled over: one shelf and one upright are enough
    xa, xb = cx - 46, cx + 40
    for x in range(xa, xb):
        yy = 198 - top + (x - xa) * 9 // (xb - xa)
        if hole(x, yy) and hole(x, yy + 1):
            cv.put(x, yy, C("iron", 3))
            cv.put(x, yy + 1, C("iron", 0))
    for y in range(h):
        if hole(cx + 31, y) and hole(cx + 32, y) and top + y < 232:
            cv.put(cx + 31, y, C("iron", 3))
            cv.put(cx + 32, y, C("iron", 0))
    # the infill that is left
    blockwork(cv, 0, 0, w, h, infill_plan(0), 0, top, seed=0,
              mask=lambda x, y: inside(x, y) and not gone(x, top + y))
    # cracks running out from the breach along the joints
    for (x0, y0, steps) in ((cx - 72, 215, 3), (cx + 70, 203, 3)):
        x, y = x0, y0 - top
        for k in range(steps):
            dxs = -1 if x0 < cx else 1
            for i in range(12):
                x += dxs
                if inside(x, y) and not gone(x, top + y):
                    cv.put(x, y, C("slate", 2))
            for i in range(6 if k % 2 == 0 else 0):
                y -= 1
                if inside(x, y) and not gone(x, top + y):
                    cv.put(x, y, C("slate", 2))
    # broken edges of the blocks around the hole: pale where they face the bulb, dark below
    for y in range(1, h - 1):
        for x in range(FOOT, FOOT + span):
            if not inside(x, y) or gone(x, top + y) or not cv.get(x, y):
                continue
            if gone(x, top + y - 1) and inside(x, y - 1):
                cv.put(x, y, C("slate", 9))
            elif gone(x - 1, top + y) and x > cx:
                cv.put(x, y, C("slate", 8))
            elif gone(x + 1, top + y) and x < cx:
                cv.put(x, y, C("slate", 3))
            elif gone(x, top + y + 1) and inside(x, y + 1):
                cv.put(x, y, C("slate", 2))
    # the eggs: a mound that fills the foot of the window, nearest row last
    spots = []
    for i in range(120):
        ex = cx - 56 + int(hn(i, 0, 71) * 106)
        t = abs(ex + 3 - cx) / 56.0
        crest = BURST_SILL - 12 - int(30 * (1 - t * t))
        ey = crest + int(hn(i, 1, 71) ** 0.8 * (BURST_SILL - 6 - crest)) - top
        spots.append((ey, ex, i))
    for ey, ex, i in sorted(spots):
        if not (hole(ex + 1, ey + 4) and hole(ex + 5, ey + 4) and hole(ex + 3, ey)):
            continue
        depth = (BURST_SILL - top - ey) / 44.0             # higher on the mound = further back
        egg(cv, ex, ey, 6.8 - 2.4 * depth + (0.7 if i % 4 == 0 else 0.0), i)
    # eggs glued to the back wall above the mound, small and dim: the cell is full of them
    for i in range(16):
        ex = cx - 50 + int(hn(i, 0, 75) * 96)
        ey = 190 + int(hn(i, 1, 75) * 26) - top
        if all(hole(ex + dx, ey + dy) for dx, dy in ((0, 0), (6, 0), (0, 8), (6, 8))) and \
                not (cv.get(ex + 3, ey + 4) or "").startswith("stone"):
            egg(cv, ex, ey, 3.6 + hn(i, 2, 75), i)
    # a few eggs tip down the notch towards the clutch
    for i, (ex, ey) in enumerate(((cx - 9, 254), (cx + 1, 261), (cx - 5, 270))):
        if hole(ex + 3, ey - top + 4):
            egg(cv, ex, ey - top, 5.8 - 0.4 * i, i + 7)
    # shredded stock: tufts over the sill, two strands hanging from the head of the breach
    for i in range(14):
        sx = cx - 54 + int(hn(i, 5, 73) * 108)
        straw(cv, sx, BURST_SILL - top - 1 + int(hn(i, 6, 73) * 3), 1 if i % 2 else -1, 5 + i % 4, 73 + i)
    for i, sx in enumerate((cx - 30, cx + 22)):
        y0 = next((y for y in range(h) if hole(sx, y)), None)
        if y0 is not None:
            for k in range(11 + 6 * i):
                if k % 5 != 4:
                    cv.put(sx + (k // 6) * (1 if i % 2 else -1), y0 + k, C("card", 4 if k < 7 else 3))
    bay_plate(cv, cx - 5, int(arch_geom(span)[2]) - top + 10, 2)
    paint_reveal(cv, span, top, lambda x, y: inside(x, y) and not gone(x, top + y))
    paint_ring(cv, span, top, 9)
    return cv


def vault_nest_spill() -> Canvas:
    """176 x 16: the blocks the brood pushed out, lying on the floor surface at the foot of the burst
    bay (piece y 4 on the floor back line). Low and sparse, more of it on the left: the lane
    stays clear."""
    cv = Canvas(176, 16)
    blocks = [(4, 5, 14, 6, 1), (20, 9, 11, 5, 0), (33, 3, 13, 7, -1), (50, 9, 9, 5, 1), (127, 7, 12, 6, -1),
              (158, 9, 10, 5, 1)]
    for i, (x, y, w, h, lean) in enumerate(blocks):
        for yy in range(h):
            sh = (yy * lean) // 3
            c = C("slate", 8) if yy == 0 else C("slate", 2) if yy == h - 1 else C("slate", 5.4 + (i % 3) * 0.5)
            cv.hline(x + sh, x + sh + w - 1, y + yy, c)
            if 0 < yy < h - 1:
                cv.put(x + sh + w - 1, y + yy, C("slate", 3))
    for i, x in enumerate((28, 46, 62, 74, 106, 120, 144)):
        straw(cv, x, 9 + i % 3, 1 if i % 2 else -1, 6, 81 + i)
    return cv


# ---------------------------------------------------------------------------
# The Hoarder's lair: the one open bay of the zone, with depth
# ---------------------------------------------------------------------------
BEAR = [".rr.....rr.",
        "rbbr...rbbr",
        "rbbbrrrbbbr",
        ".rbbbbbbbr.",
        ".rbebbbebr.",
        ".rbbbbbbbr.",
        "..rbbbbbr..",
        ".rrbbbbbrr.",
        "rbbbbbbbbbr",
        "rbbrbbbrbbr",
        "rbr.bbb.rbr",
        ".r.rbbbr.r.",
        "..rbbbbbr..",
        ".rbbr.rbbr.",
        ".rrr...rrr."]
HOOK = ["..kk..",
        "..kk..",
        ".kKKk.",
        "k...Kk",
        "k...Kk",
        "kK.Kk.",
        ".kkk.."]


def heap_top(x: float, peak_x: float, peak_h: float, width: float, seed: int) -> float:
    """Skyline of a junk heap: a hump built of boxes and furniture, so its outline is made of flat
    tops and corners, never of peaks (a heap of things, not a hill)."""
    item = 7 + int(hn(int(x) // 9, 3, seed) * 3) * 3           # item widths 7, 10 or 13 px
    k = int(x) // item
    xc = k * item + item / 2
    t = (xc - peak_x) / width
    base = peak_h * max(0.0, 1.0 - t * t) ** 0.75
    return max(0.0, base + (hn(k, 0, seed) - 0.5) * 12 * (1 if base > 6 else 0))


def vault_lair_mouth() -> Canvas:
    """The Hoarder's landmark: the bay she broke open and filled. A 224 px mouth onto her vault:
    heaps going back into the dark under a pavement light. Three planes: the far wall with the lit
    patch, the far heap (the bear on its peak), the near heap in silhouette."""
    span = 224
    w, h, top = bay_size(span)
    cv = Canvas(w, h)
    inside = bay_mask(span, top)
    floor = FLOOR_BACK - top                       # piece y of the floor back line
    x0 = FOOT

    def put_in(x, y, c):
        if inside(int(x), int(y)):
            cv.put(x, y, c)

    # 1. the far wall of her vault: the zone's own dark brick, darker towards the head and the left
    for y in range(h):
        for x in range(w):
            if not inside(x, y):
                continue
            v = 1.6 + 1.2 * (y / floor) - 1.0 * max(0.0, (x0 + 70 - x) / 70.0)
            if y % 8 == 7 or (x + (8 if (y // 8) % 2 else 0)) % 16 == 15:
                v -= 0.8
            cv.put(x, y, C("brick_cold", 1 if v >= 2.3 else 0) if v >= 1.4 else C("brick", max(0.0, v)))
    # 2. the pavement light and its shaft: lenses in an iron frame, a lit patch on the far wall
    lx, ly = x0 + 132, 22
    peak_x, peak_h = x0 + 122, 72

    def shaft(x: int, y: int) -> float:
        """0 outside the shaft, 1 on its axis."""
        t = (y - ly) / (floor - 40 - ly)
        return max(0.0, 1.0 - abs(x + 0.5 - (lx + 10 - t * 20)) / (9 + t * 24))

    for y in range(ly + 8, floor):
        for x in range(x0, x0 + span):
            sv = shaft(x, y)
            if sv > 0.5:
                put_in(x, y, C("stone_cold", 2 if sv > 0.72 else 1))
            elif sv > 0.3:
                put_in(x, y, C("stone_cold", 1 if (x + y) % 2 == 0 else 0))
            elif sv > 0.14:
                put_in(x, y, C("stone_cold", 0))
    cv.rect(lx - 1, ly - 1, 22, 9, C("iron", 1))
    for i in range(3):
        for j in range(2):
            cv.rect(lx + 1 + 7 * i, ly + j * 4, 5, 3, C("stone_cold", 4))
            cv.hline(lx + 1 + 7 * i, lx + 4 + 7 * i, ly + j * 4, C("card", 5))
    # 3. the far heap: a skyline of boxes and furniture against the lit patch
    far = {}
    for x in range(x0 + 28, x0 + span):
        far[x] = floor - int(heap_top(x, peak_x, peak_h, 100, 21))
        for y in range(far[x], floor):
            d = y - far[x]
            lit = shaft(x, far[x]) > 0.2
            if d < 1 and lit:
                c = C("stone_cold", 4)
            elif d < 3 and lit:
                c = C("stone_cold", 2)
            else:
                c = C("brick_cold", 1 if d < 14 else 0)
            put_in(x, y, c)
    # things on the far heap, in silhouette against the patch: the bear, a standard lamp, a chair
    bx, by = peak_x - 5, far[peak_x] - 14
    stamp(cv, bx, by, BEAR, {"r": C("brick", 0), "b": C("brick", 1), "e": C("stone_cold", 4)})
    sx = peak_x + 26
    cv.vline(sx, far[sx] - 24, far[sx], C("brick", 0))
    for k in range(7):
        cv.hline(sx - 2 - k // 2, sx + 3 + k // 2 + 1, far[sx] - 31 + k, C("brick", 0))
    cx_ = peak_x - 34
    for dx in (0, 10):
        cv.line(cx_ + dx, far[cx_] + 2, cx_ + dx - 3, far[cx_] - 12, C("brick", 0))
    cv.hline(cx_ - 2, cx_ + 10, far[cx_] - 3, C("brick", 0))
    # 4. the near heap: the darkest thing in the room, made of things, a cold rim where the shaft
    #    grazes it
    near = {}
    for x in range(x0, x0 + span):
        ht = max(heap_top(x, x0 + 38, 54, 62, 33), heap_top(x, x0 + 198, 34, 46, 35), 7 + 3 * (hn(x // 8, 0, 36) > 0.5))
        near[x] = floor - int(ht)
    for x in range(x0, x0 + span):
        for y in range(near[x], floor):
            d = y - near[x]
            rim = x0 + 30 < x < x0 + 170
            if d < 1:
                c = C("stone_cold", 2) if rim else C("brick_cold", 2)
            elif near.get(x - 1, near[x]) > near[x] and d < 14 and rim:
                c = C("brick_cold", 0)                      # the lit side of a box
            else:
                c = C("brick", 0 if d > 2 else 1)
            put_in(x, y, c)
    for i in range(26):                                     # lumps inside the mass
        ix = x0 + 4 + int(hn(i, 0, 39) * (span - 20))
        iw, ih = 6 + int(hn(i, 1, 39) * 9), 4 + int(hn(i, 2, 39) * 7)
        iy = near[ix] + 6 + int(hn(i, 3, 39) * 30)
        if iy + ih >= floor - 1:
            continue
        for xx in range(ix, ix + iw):
            if near.get(xx, floor) + 4 < iy:
                put_in(xx, iy, C("brick", 2))
                for yy in range(iy + 1, iy + ih):
                    put_in(xx, yy, C("mortar", 0) if (xx == ix + iw - 1 or yy == iy + ih - 1) else C("brick", 1))
    # things in the near heap: a bed end, a pram wheel
    b0 = x0 + 50
    for x in (b0, b0 + 18):
        cv.vline(x, near[b0 + 9] - 20, near[b0 + 9] + 2, C("brick", 0))
        cv.vline(x + 1, near[b0 + 9] - 20, near[b0 + 9] + 2, C("brick_cold", 1))
        cv.put(x, near[b0 + 9] - 21, C("brick_cold", 2))
        cv.put(x + 1, near[b0 + 9] - 21, C("brick_cold", 2))
    for dy in (-17, -9):
        cv.hline(b0 + 2, b0 + 17, near[b0 + 9] + dy, C("brick_cold", 1))
        cv.hline(b0 + 2, b0 + 17, near[b0 + 9] + dy + 1, C("brick", 0))
    for xx in range(b0 + 5, b0 + 17, 4):
        cv.vline(xx, near[b0 + 9] - 16, near[b0 + 9] - 10, C("brick", 1))
    wx, wy = x0 + 14, near[x0 + 14] - 5
    for a in range(0, 360, 10):
        r = math.radians(a)
        put_in(wx + round(8 * math.cos(r)), wy + round(8 * math.sin(r)), C("brick_cold", 1))
    for a in range(0, 360, 60):
        r = math.radians(a)
        cv.line(wx, wy, wx + round(7 * math.cos(r)), wy + round(7 * math.sin(r)), C("brick", 2))
    # 6. what is left of the infill: broken blocks kicked into the foot of each jamb, low and dark
    for i, (bx_, by_, bw_, bh_, lean) in enumerate(((2, 9, 13, 7, 1), (12, 15, 12, 6, 0), (24, 8, 11, 6, -1),
                                                    (span - 30, 13, 12, 6, 1), (span - 16, 8, 13, 7, -1))):
        for yy in range(bh_):
            sh = (yy * lean) // 3
            c = C("slate", 6) if yy == 0 else C("slate", 2) if yy == bh_ - 1 else C("slate", 4 - (i % 2) * 0.6)
            for xx in range(x0 + bx_ + sh, x0 + bx_ + sh + bw_):
                put_in(xx, floor - by_ + yy - 1, c)
    # 7. the rag she hung in the mouth, and a chain with a hook
    half, cyy, _crown = arch_geom(span)

    def soffit(x: int) -> int:
        return int(cyy - math.sqrt(ARCH_R ** 2 - (x + 0.5 - (x0 + half)) ** 2) - top)

    rx0 = x0 + 30
    for x in range(rx0, rx0 + 24):
        y_top = soffit(x)
        k = x - rx0
        length = 54 + int(7 * math.sin(k * 0.8)) + int(7 * hn(k // 2, 0, 47)) - (16 if 10 <= k <= 12 else 0)
        fold = k % 8
        for y in range(y_top, y_top + length):
            v = 5.2 + (1.2 if fold in (1, 2) else -1.2 if fold in (5, 6) else 0.0) - (0.8 if y - y_top < 3 else 0.0)
            cv.put(x, y, C("brick", v))
    for y in range(soffit(rx0 + 17) + 22, soffit(rx0 + 17) + 31):
        for x in range(rx0 + 15, rx0 + 19):
            cv.put(x, y, C("brick", 1))                    # a hole in it
    chx = x0 + 84
    y_top = soffit(chx)
    for k in range(40):
        cv.put(chx + (1 if (k // 3) % 2 else 0), y_top + k, C("iron", 5 if k % 3 == 0 else 3))
    stamp(cv, chx - 2, y_top + 40, HOOK, {"k": C("iron", 3), "K": C("iron", 6)})
    paint_ring(cv, span, top, 17)
    return cv


# ---------------------------------------------------------------------------
# The goods lift front: the bay behind the Hoarder's post and stack
# ---------------------------------------------------------------------------

def vault_lift_front() -> Canvas:
    """144 x 208, layout y 80..288, between two piers: the goods lift down from the shop. A steel
    frame to the ceiling, the shaft dark behind mesh above the header, a rolling shutter below it.
    The shutter is the palest, plainest wall of the room on purpose: the post and the stack stand
    in front of it."""
    cv = Canvas(144, 208)
    head = 58                                               # piece y of the header's top
    # the shaft above the header: dark, mesh, two cables and the sheave
    for y in range(0, head):
        for x in range(6, 138):
            mesh = (x + y) % 8 == 0 or (x - y) % 8 == 0
            cv.put(x, y, C("slate", 2 if mesh else 0))
    for cxs in (58, 86):
        cv.vline(cxs, 0, head, C("iron", 4))
        cv.vline(cxs + 1, 0, head, C("iron", 1))
    # the shutter: 5 px slats, palest in its lowest 70 px
    for y in range(head + 12, 208):
        gy = CEIL + y
        base = 6.6 if gy >= 222 else 6.0 if gy >= 190 else 5.2
        k = (y - head - 12) % 5
        for x in range(8, 136):
            calm = gy >= 232                                # behind the actors: slats almost flat
            if calm:
                v = base + (0.5 if k == 0 else 0.0 if k < 4 else -1.0)
            else:
                v = base + (1.0 if k == 0 else 0.0 if k < 3 else -0.8 if k == 3 else -2.2)
            if not calm and vnoise(x, y, 66, 18.0) > 0.72 and k not in (0, 4):
                v -= 0.6                                    # dents and grime, above the heads
            cv.put(x, y, C("slate", v))
    # a plain bottom rail and a padlock
    cv.rect(8, 201, 128, 7, C("slate", 5))
    cv.hline(8, 135, 207, C("slate", 3))
    cv.rect(69, 196, 6, 7, C("brass", 3))
    cv.hline(69, 74, 196, C("brass", 5))
    cv.rect(70, 193, 4, 3, C("iron", 4))
    cv.put(71, 194, C("slate", 5))
    cv.put(72, 194, C("slate", 5))
    # the header: a riveted beam with a hazard band
    cv.rect(0, head, 144, 12, C("iron", 3))
    cv.hline(0, 143, head, C("iron", 5))
    cv.hline(0, 143, head + 11, C("iron", 1))
    for x in range(4, 140):
        for y in range(head + 3, head + 9):
            if ((x + y) // 6) % 2 == 0 and vnoise(x, y * 2, 68, 7.0) < 0.66:
                cv.put(x, y, C("bulb", 2))
    for x in range(6, 144, 16):
        cv.put(x, head + 1, C("iron", 6))
        cv.put(x, head + 10, C("iron", 1))
    # the two posts, floor to ceiling, and the call box
    for x0 in (0, 136):
        cv.rect(x0, 0, 8, 208, C("iron", 3))
        cv.vline(x0, 0, 207, C("iron", 5))
        cv.vline(x0 + 1, 0, 207, C("iron", 4))
        cv.vline(x0 + 7, 0, 207, C("iron", 1))
        for y in range(8, 208, 20):
            cv.put(x0 + 4, y, C("iron", 6))
            cv.put(x0 + 4, y + 1, C("iron", 1))
    cv.rect(137, 132, 6, 11, C("slate", 6))
    cv.hline(137, 142, 132, C("slate", 8))
    cv.rect(139, 135, 2, 2, C("brick", 8))
    cv.rect(139, 139, 2, 2, C("slate", 2))
    return cv


# ---------------------------------------------------------------------------
# Foreground: sparse, at the screen edges, below the walking line
# ---------------------------------------------------------------------------

def vault_fg_boxes() -> Canvas:
    """104 x 60, bottom-left: a slumped stack of cartons. Bottom on the view's bottom edge."""
    cv = Canvas(104, 60)
    box(cv, 0, 26, 46, 34, 1.6)
    box(cv, 40, 38, 40, 22, 2.0)
    box(cv, 5, 5, 34, 21, 1.9, tag=True)
    box(cv, 80, 47, 24, 13, 1.5, tape=False)
    box(cv, 48, 22, 26, 16, 2.3)
    for x in range(52, 70):                                 # the top one has burst: tissue
        cv.put(x, 21 - (1 if 56 < x < 66 else 0), C("card", 5))
    cv.hline(57, 65, 19, C("card", 4))
    return cv


def vault_fg_trolley() -> Canvas:
    """88 x 58, bottom-right: a shop trolley left in the aisle. Bottom on the view's bottom edge."""
    cv = Canvas(88, 58)
    top, bottom = 12, 44
    for y in range(top, bottom + 1):
        xl = 14 + (y - top) * 10 // (bottom - top)           # the basket leans in towards its foot
        for x in range(xl, 85):
            if x % 6 == 0 or (y - top) % 6 == 0 or x == xl or x == 84 or y == bottom:
                cv.put(x, y, C("iron", 5 if (y - top) % 6 == 0 else 3))
    cv.hline(13, 85, top, C("iron", 6))
    cv.hline(13, 85, top + 1, C("iron", 2))
    # handle with its worn red grip
    cv.line(14, top, 5, 5, C("iron", 5))
    cv.line(15, top, 6, 5, C("iron", 2))
    cv.rect(0, 2, 10, 4, C("brick", 6))
    cv.hline(0, 9, 2, C("brick", 8))
    cv.hline(0, 9, 5, C("brick", 4))
    # chassis and castors
    cv.line(24, bottom + 1, 20, 51, C("iron", 4))
    cv.line(82, bottom + 1, 82, 51, C("iron", 4))
    cv.hline(18, 84, 51, C("iron", 4))
    cv.hline(18, 84, 52, C("iron", 1))
    for wx in (18, 78):
        cv.rect(wx, 53, 6, 5, C("iron", 2))
        cv.hline(wx + 1, wx + 4, 53, C("iron", 4))
        cv.put(wx + 2, 55, C("iron", 5))
    return cv


def _bay_pivot(span: int) -> list[int]:
    return [FOOT, bay_size(span)[1] - 1]


# Pivot of a bay: the left end of its opening on the floor back line. Pivot of a pier: its left
# face on the floor back line. Hanging pieces: the top centre.
PIECES: dict[str, dict] = {
    "vault_wall": {"fn": vault_wall, "pivot": [0, 0], "layer": "backwall"},
    "vault_ceiling": {"fn": vault_ceiling, "pivot": [0, 0], "layer": "structure"},
    "vault_conduit": {"fn": vault_conduit, "pivot": [0, 0], "layer": "structure"},
    "vault_pier": {"fn": vault_pier, "pivot": [2, 91], "layer": "structure"},
    "vault_pier_worn": {"fn": lambda: vault_pier(0.35), "pivot": [2, 91], "layer": "structure"},
    "vault_bay_a": {"fn": lambda: vault_bay(208, "a", 3, 0), "pivot": _bay_pivot(208), "layer": "structure"},
    "vault_bay_b": {"fn": lambda: vault_bay(208, "b", 4, 7), "pivot": _bay_pivot(208), "layer": "structure"},
    "vault_bay_burst": {"fn": vault_bay_burst, "pivot": _bay_pivot(208), "layer": "structure"},
    "vault_lair_mouth": {"fn": vault_lair_mouth, "pivot": _bay_pivot(224), "layer": "structure"},
    "vault_lift_front": {"fn": vault_lift_front, "pivot": [0, 207], "layer": "structure"},
    "vault_nest_spill": {"fn": vault_nest_spill, "pivot": [88, 4], "layer": "prop"},
    "vault_rack_a": {"fn": lambda: vault_rack("a"), "pivot": [0, 95], "layer": "prop"},
    "vault_rack_b": {"fn": lambda: vault_rack("b"), "pivot": [0, 95], "layer": "prop"},
    "vault_rack_c": {"fn": lambda: vault_rack("c"), "pivot": [0, 95], "layer": "prop"},
    "vault_stock_bank": {"fn": vault_stock_bank, "pivot": [0, 47], "layer": "prop"},
    "burrow_mouth_a": {"fn": lambda: burrow_mouth("a"), "pivot": [23, 18], "layer": "prop"},
    "burrow_mouth_b": {"fn": lambda: burrow_mouth("b"), "pivot": [19, 18], "layer": "prop"},
    "vault_floor_hazard": {"fn": vault_floor_hazard, "pivot": [0, 0], "layer": "prop"},
    "vault_bulb": {"fn": vault_bulb, "pivot": [9, 0], "layer": "prop"},
    "vault_bulb_dead": {"fn": lambda: vault_bulb(False), "pivot": [9, 0], "layer": "prop"},
    "vault_bulb_short": {"fn": lambda: vault_bulb(True, FLEX_SHORT), "pivot": [9, 0], "layer": "prop"},
    "vault_fg_boxes": {"fn": vault_fg_boxes, "pivot": [0, 59], "layer": "foreground"},
    "vault_fg_trolley": {"fn": vault_fg_trolley, "pivot": [87, 57], "layer": "foreground"},
}
TILESET = "vault_floor"

BULB_LIGHT = "#f2e27c"


def bulb_lights(flex: int) -> list[dict]:
    gy = bulb_glass_y(flex)
    return [
        # the shade throws the light down: the wall pool sits below the bulb, not around it
        {"id": "shade_pool", "offset": [9, gy + 44], "colour": BULB_LIGHT, "radius": 180, "intensity": 1.10,
         "group": "scene"},
        {"id": "floor_pool", "offset": [9, gy], "project": "walk_line", "project_dy": -8, "squash_y": 0.30,
         "colour": BULB_LIGHT, "radius": 170, "intensity": 0.32, "group": "scene"},
        {"id": "glass", "offset": [9, gy], "colour": BULB_LIGHT, "radius": 36, "intensity": 0.35,
         "glow": {"radius": 18, "additive": 0.34}, "group": "scene"},
    ]


LAIR_LIGHTS = [
    # the pavement light: cold daylight from the street, the room's second light. It lights the dust
    # in the mouth and lays a weak cold pool on the floor in front of it.
    {"id": "pavement_light", "offset": [150, 66], "colour": "#9db9ea", "radius": 110, "intensity": 1.0,
     "glow": {"radius": 10, "additive": 0.10}, "group": "scene"},
    {"id": "pavement_floor", "offset": [132, 150], "project": "walk_line", "project_dy": -8, "squash_y": 0.30,
     "colour": "#9db9ea", "radius": 120, "intensity": 0.30, "group": "scene"},
]
LIGHTS: dict[str, list] = {"vault_bulb": bulb_lights(FLEX_LONG), "vault_bulb_short": bulb_lights(FLEX_SHORT),
                           "vault_lair_mouth": LAIR_LIGHTS}


def build_all() -> dict[str, dict]:
    grids = {}
    for name, meta in PIECES.items():
        grids[name] = to_grid(meta["fn"](), meta["pivot"], name)
    cv, _rects = vault_floor()
    grids[TILESET] = to_grid(cv, [0, 0], TILESET)
    return grids


def tile_rects() -> dict[str, list[int]]:
    return vault_floor()[1]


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
