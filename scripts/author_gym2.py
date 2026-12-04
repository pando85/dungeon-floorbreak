#!/usr/bin/env python3
"""Authoring record for JUI2-DESIGN: the design art of the Juicer arena v2, revision 2.

Draws every new piece of the arena (``docs/02-art/floor-01-gym2-arena-art-spec.md``) on ``floor01-catacomb-v2``
(no new colour) as four pixel-grid-v1 atlases plus their ``.ase`` sources:

- ``assets/source/props/floor01/gym2_struct.grid.json``  catwalk, spotter's gallery, hoist jib with its
  trolley, the bag rail, the hanger rod
- ``assets/source/props/floor01/gym2_props.grid.json``   locker bank (intact, dented, toppled), tyre stack
  (stacked, scattered), hoist pallet (hung, landed), broken bench, torn bag and its chain stub, floor glass,
  bench-slide dust (three frames)
- ``assets/source/props/floor01/gym2_wall.grid.json``    the mirror bay's cracked and shattered states and
  the faded flex mural (an anonymous figure: no face, no likeness, no lettering)
- ``assets/source/props/floor01/gym2_upper.grid.json``   the upper tier and the structure above the roof
  girder line: running track, the shared post, roof truss, duct run, elbow and drop, the vent hood (intact,
  torn), the high wall louvre

The approved gym kit (``author_gym01.py``) is reused, not redrawn: the mirror states start from its mirror
bay pixels, the broken bench from its bench. Every other pixel comes from rules (shapes, ramps, a hash
noise); nothing is traced or resampled from a concept image. No text, logos or likenesses.

    python3 scripts/author_gym2.py            # grids + .ase + manifests + kit contract
    python3 scripts/author_gym2.py sheet DIR  # 4x sheets of every atlas
"""
from __future__ import annotations

import hashlib
import json
import math
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import author_floor01_kit as kit  # noqa: E402  (kit palette ramps and the grid writer)
import author_gym01 as gym  # noqa: E402  (the approved gym kit: Pix, mirror bay, bench)

RAMPS = kit.RAMPS
Pix = gym.Pix
SRC = ROOT / "assets/source/props/floor01"


def rnd(*key) -> float:
    h = hashlib.sha256("|".join(map(str, ("gym2",) + key)).encode()).digest()
    return h[0] / 255.0


def steel_v(x: int, x0: int, x1: int, base: float = 2.6) -> float:
    """Round-tube shading across a vertical member: lit left edge, dark right edge."""
    if x == x0:
        return base + 1.2
    if x == x1:
        return base - 1.6
    return base


# =============================================================================================== struct
def catwalk() -> Pix:
    """96 x 128 steel catwalk span (JI-2). Handrail rows 0..1, mid rail row 11, toe board rows 20..23, deck
    rows 24..29 with its surface on row 24 (104 px over the walking line when the bottom row stands on the
    walking line), the stringer under it, the left leg x 0..5 down to the foot plate rows 125..127 and a knee
    brace. The right end rests on the cable tower (placed separately)."""
    c = Pix(96, 128)
    # posts every 30 px, rows 0..23
    for px in (2, 32, 62, 92):
        for y in range(0, 24):
            c.put(px, y, "stone_cold", 4 if y < 2 else 3)
            c.put(px + 1, y, "stone_cold", 1)
    for x in range(0, 96):                                   # handrail and mid rail
        c.put(x, 0, "stone_cold", 4)
        c.put(x, 1, "stone_cold", 2)
        c.put(x, 11, "stone_cold", 3)
        c.put(x, 12, "iron", 1)
    # toe board: chequer plate edge, rows 20..23
    for y in range(20, 24):
        for x in range(0, 96):
            v = 2.0 if y == 20 else 1.4
            if y in (21, 22) and (x + (y * 3)) % 6 == 0:
                v = 3.0
            c.put(x, y, "stone_cold", v)
    # deck: lit nosing, grating with holes, a dark lower flange
    for x in range(0, 96):
        c.put(x, 24, "stone_cold", 4)
        c.put(x, 25, "stone_cold", 3)
        for y in (26, 27):
            c.put(x, y, "iron", 0 if (x % 4 in (1, 2)) else 3)
        c.put(x, 28, "stone_cold", 2)
        c.put(x, 29, "iron", 1)
    for x in range(0, 96):                                    # rust along the deck lip
        if rnd("cwrust", x) > 0.78:
            c.put(x, 28, "copper", 2)
    # stringer under the deck (a channel) rows 30..33, stopping short of the tower end
    for x in range(0, 88):
        c.put(x, 30, "stone_cold", 2)
        c.put(x, 31, "stone_cold", 1)
        c.put(x, 32, "iron", 1)
    for bx in range(8, 88, 16):                               # bolts
        c.put(bx, 31, "stone_cold", 4)
    # the left leg x 0..5, rows 30..124, and the foot plate
    for y in range(30, 125):
        for x in range(0, 6):
            c.put(x, y, "stone_cold", steel_v(x, 0, 5))
        if y % 23 == 7:
            c.put(2, y, "stone_cold", 4)
            c.put(3, y, "iron", 0)
    for x in range(0, 12):
        c.put(x, 125, "stone_cold", 3)
        c.put(x, 126, "stone_cold", 1)
        c.put(x, 127, "iron", 0)
    # knee brace from the leg (row 70) up to the stringer (x 44)
    for i in range(0, 41):
        x = 6 + i
        y = 70 - i
        c.put(x, y, "stone_cold", 3)
        c.put(x, y + 1, "stone_cold", 1)
    # a hazard stripe on the leg foot (brass and iron), worn
    for y in range(110, 124):
        for x in range(0, 6):
            if ((x + y) // 3) % 2 == 0 and rnd("hz", x, y) > 0.2:
                c.put(x, y, "brass", 4 if x < 4 else 3)
    return c


def gallery() -> Pix:
    """96 x 48 spotter's gallery bolted to the back wall (JI-8). Rail rows 0..19 (posts, top rail, a sagging
    net of old rope between rail and toe), a timber deck rows 20..25 with its surface on row 20 (144 px over
    the walking line in the arena), two triangular wall brackets rows 26..47."""
    c = Pix(96, 48)
    for px in (1, 47, 93):
        for y in range(0, 20):
            c.put(px, y, "stone_cold", 4 if y == 0 else 3)
            c.put(px + 1, y, "stone_cold", 1)
    for x in range(0, 96):
        c.put(x, 0, "stone_cold", 4)
        c.put(x, 1, "stone_cold", 2)
    # sagging rope net between the posts (stone ramp, a catenary)
    for a, b in ((3, 46), (49, 92)):
        for x in range(a, b + 1):
            t = (x - a) / (b - a)
            sag = 4 * t * (1 - t) * 4
            y = int(round(6 + sag))
            c.put(x, y, "stone", 5)
            if (x - a) % 6 == 0:
                for yy in range(y + 1, 18):
                    if (yy + x) % 3:
                        c.put(x, yy, "stone", 4)
    # timber deck: lit edge, boards, dark underside
    for x in range(0, 96):
        c.put(x, 20, "wood", 5)
        for y in (21, 22, 23):
            v = 3.6 - (y - 21) * 0.7 + (rnd("gd", x // 12, y) - 0.5) * 0.5
            if x % 24 == 23:
                v = 1
            c.put(x, y, "wood", v)
        c.put(x, 24, "stone_cold", 2)
        c.put(x, 25, "iron", 0)
    for x in range(0, 96, 24):                               # board ends catch the light
        c.put(x, 21, "wood", 5)
    # two brackets: a vertical leg against the wall plus the diagonal strut to the deck front
    for bx in (10, 70):
        for y in range(26, 48):
            c.put(bx, y, "stone_cold", 3)
            c.put(bx + 1, y, "stone_cold", 1)
        for i in range(0, 21):
            c.put(bx + 2 + i, 46 - i, "stone_cold", 3)
            c.put(bx + 2 + i, 47 - i, "stone_cold", 1)
        for y in range(26, 29):
            for x in range(bx, bx + 24):
                c.put(x, y, "stone_cold", 2 if y == 26 else 1)
        c.put(bx, 44, "stone_cold", 4)                       # wall anchor bolts
        c.put(bx, 30, "stone_cold", 4)
    return c


def jib() -> Pix:
    """128 x 96 wall-bolted hoist jib (JI-2): the I-beam rows 0..9 (surface row 0: 208 px over the walking
    line in the arena), the wall plate at x 120..127, a diagonal brace, and the trolley with its hook block
    under the beam centred on x 37 (the hoist footprint centre in the arena)."""
    c = Pix(128, 96)
    for x in range(0, 124):                                   # the rolled beam (the gym girder's language)
        c.put(x, 0, "iron", 5)
        c.put(x, 1, "iron", 3)
        for y in range(2, 8):
            v = 1.4 + (rnd("jw", x // 3, y // 2) - 0.5) * 0.6
            c.put(x, y, "iron", 0.6 if y == 2 else v)
        c.put(x, 8, "iron", 2)
        c.put(x, 9, "iron", 4)
    for rx in range(10, 120, 18):
        c.put(rx, 4, "iron", 5)
        c.put(rx + 1, 4, "iron", 0)
    c.put(0, 1, "iron", 2)                                    # beam end cap and an end stop
    for y in range(0, 10):
        c.put(0, y, "iron", 2 if y not in (0, 9) else 4)
        c.put(1, y, "iron", 1)
    for y in range(10, 14):
        c.put(2, y, "iron", 3)
        c.put(3, y, "iron", 1)
    # wall plate with anchor bolts
    for y in range(0, 96):
        for x in range(120, 128):
            v = 2.4 + (1.0 if x == 120 else 0) - (1.0 if x == 127 else 0)
            c.put(x, y, "stone_cold", v)
        if y % 14 == 5:
            c.put(123, y, "stone_cold", 4)
            c.put(124, y + 1, "iron", 0)
    # brace from the plate (row 90) to the beam underside (x 52)
    for i in range(0, 81):
        x = 119 - i * 67 // 80
        y = 89 - i
        c.put(x, y, "stone_cold", 3)
        c.put(x - 1, y, "stone_cold", 2)
        c.put(x + 1, y, "iron", 1)
    # trolley: two wheels on the lower flange, a side plate, the chain block and its hook
    for wx in (31, 43):
        c.disc(wx + 0.5, 11.5, 2.6, "iron", lambda x, y, d: 4 if y < 11 else 2)
    for y in range(13, 19):
        for x in range(28, 48):
            c.put(x, y, "brass", 3.4 - (y - 13) * 0.4 + (0.6 if x == 28 else 0) - (0.8 if x == 47 else 0))
    for x in range(30, 46, 5):
        c.put(x, 15, "brass", 1)
    for y in range(19, 24):                                   # chain block (dark iron) and the hand-chain loop
        for x in range(33, 42):
            c.put(x, y, "iron", 2 if y < 23 else 1)
    for y in range(19, 40):                                   # the hand-chain loop hanging off the block
        c.put(43, y, "stone_cold", 3 if y % 2 else 2)
        c.put(46, y, "stone_cold", 2 if y % 2 else 3)
    c.put(44, 40, "stone_cold", 2)
    c.put(45, 40, "stone_cold", 3)
    for y in range(24, 28):                                   # the hook shank
        c.put(37, y, "stone_cold", 4)
        c.put(38, y, "stone_cold", 2)
    c.put(36, 28, "stone_cold", 3)
    c.put(39, 28, "stone_cold", 3)
    c.put(37, 29, "stone_cold", 3)
    c.put(38, 29, "stone_cold", 3)
    return c


def bag_rail() -> Pix:
    """176 x 10 ceiling rail for the heavy bags (JI-3): a C-channel with end stops and two swivel eyes at
    x 40 and 120 (the bag chain tops)."""
    c = Pix(176, 10)
    for x in range(0, 176):
        c.put(x, 0, "stone_cold", 4)
        c.put(x, 1, "stone_cold", 3)
        c.put(x, 2, "stone_cold", 2)
        c.put(x, 3, "iron", 0 if x % 3 else 1)
        c.put(x, 4, "stone_cold", 2)
        c.put(x, 5, "iron", 1)
    for ex in (0, 1, 174, 175):
        for y in range(0, 8):
            c.put(ex, y, "stone_cold", 3 if ex in (0, 174) else 1)
    for sx in (40, 120):                                      # swivel eyes
        for y in range(6, 10):
            c.put(sx - 1, y, "stone_cold", 3)
            c.put(sx + 1, y, "stone_cold", 1)
        c.put(sx, 9, "stone_cold", 4)
    return c


def hanger_rod() -> Pix:
    """6 x 32 threaded drop rod, tiles vertically: a coupling nut on rows 0..2."""
    c = Pix(6, 32)
    for y in range(0, 32):
        c.put(2, y, "stone_cold", 3 if y % 3 else 4)
        c.put(3, y, "iron", 1)
    for y in range(0, 3):
        for x in range(1, 5):
            c.put(x, y, "stone_cold", 4 if x == 1 else (2 if x < 4 else 1))
    return c


# ================================================================================================ props
def locker_bank(state: str) -> Pix:
    """48 x 64 bank of three steel lockers (JI-6): cap rows 0..3, doors rows 4..59, plinth rows 60..63.
    ``dented`` caves in the middle door, springs the right door open and bends the cap."""
    c = Pix(48, 64)
    for y in range(0, 64):
        for x in range(0, 48):
            col = x // 16
            lx = x % 16
            v = 5.2 + (rnd("lk", col, y // 9) - 0.5) * 0.5
            if lx == 0:
                v = 7.0                                   # door edge catches the tubes
            elif lx == 15:
                v = 2.6
            if y < 4:
                v = 7.6 if y == 0 else 4.0
            elif y >= 60:
                v = 1.6 if y > 60 else 3.0
            c.put(x, y, "gal", v)
    for col in range(3):                                     # vents, handles, number plates (blank), lock
        x0 = col * 16
        for vy in (8, 11, 14):
            for x in range(x0 + 4, x0 + 12):
                c.put(x, vy, "gal", 2)
                c.put(x, vy + 1, "gal", 7)
        for y in range(30, 36):
            c.put(x0 + 12, y, "stone_cold", 4)
            c.put(x0 + 13, y, "iron", 0)
        for x in range(x0 + 6, x0 + 10):
            c.put(x, 20, "stone", 7)
            c.put(x, 21, "stone", 5)
    c.disc(12.5, 38.5, 1.6, "brass", lambda x, y, d: 5 if y < 38 else 3)   # an old padlock on door 1
    for x in range(0, 48):                                    # scuffs on the lower doors
        for y in range(44, 58):
            if rnd("sc", x, y) > 0.93:
                c.put(x, y, "gal", 3.6)
    for x in range(0, 48, 3):                                 # rust creeping from the plinth
        if rnd("lr", x) > 0.5:
            c.put(x, 59, "copper", 2)
            if rnd("lr2", x) > 0.6:
                c.put(x, 58, "copper", 3)
    if state == "dented":
        # the middle door caves in: a dark crease with a lit lip, the vents buckle
        for y in range(18, 52):
            off = int(round(3 * math.sin((y - 18) / 34 * math.pi)))
            for x in range(17 + off, 31 - off):
                d = abs(x - 24) / 7
                c.put(x, y, "gal", 3.2 + d * 1.6)
            c.put(17 + off, y, "gal", 7)
            c.put(30 - off, y, "gal", 2)
        c.line(19, 26, 29, 40, "gal", 1)
        c.line(20, 26, 30, 40, "gal", 7)
        # the right door sprung open: the dark inside, a grey towel, the door edge swung toward us
        for y in range(5, 59):
            for x in range(33, 46):
                c.put(x, y, "iron", 0 if y > 8 else 1)
        for y in range(12, 30):
            for x in range(36, 43):
                if x < 42 or y < 26:
                    c.put(x, y, "stone", 6 if x < 39 else 5)
        for x in range(36, 43):
            c.put(x, 12, "stone", 7)
        for y in range(4, 60):
            c.put(46, y, "gal", 6)
            c.put(47, y, "gal", 3)
        # the cap bent down at the middle
        for x in range(16, 32):
            c.px[0][x] = None
        for x in range(18, 30):
            c.px[1][x] = None
            c.put(x, 2, "gal", 7)
    return c


def locker_toppled() -> Pix:
    """64 x 18 the bank lying on its back (JI-6 toppled): the side panel seen long-ways, a door hanging open
    over the edge, bent corners. Its top row 2 is the 16 px wreck surface in the arena."""
    c = Pix(64, 18)
    for y in range(2, 18):
        for x in range(0, 64):
            v = 4.8 + (rnd("lt", x // 7, y // 4) - 0.5) * 0.6
            if y == 2:
                v = 7.2
            elif y == 3:
                v = 6.0
            elif y >= 16:
                v = 1.6
            if x in (0, 63):
                v -= 1.4
            c.put(x, y, "gal", v)
    for vx in range(6, 58, 16):                               # the vents now face the camera, on their side
        for y in range(6, 13):
            c.put(vx, y, "gal", 2)
            c.put(vx + 1, y, "gal", 7)
            c.put(vx + 3, y, "gal", 2)
            c.put(vx + 4, y, "gal", 7)
    for x in range(40, 58):                                   # a door flapped up off the top
        y = 2 - (x - 40) // 9
        c.put(x, y, "gal", 6)
    for x in range(41, 57):
        if x > 49:
            c.put(x, 0, "gal", 6)
        c.put(x, 1, "gal", 4)
    for x in range(0, 64, 2):                                 # dents and scrapes
        if rnd("tdent", x) > 0.7:
            c.put(x, 4 + int(rnd("ty", x) * 8), "gal", 2.4)
    for x in range(2, 10):
        c.put(x, 17, "iron", 0)
        c.put(x + 52, 17, "iron", 0)
    return c


def tyre(c: Pix, x0: int, y0: int, w: int, h: int, key: str) -> None:
    """One truck tyre lying flat, seen from the side, in the gym kit's tyre language (``gym_tyres``): lit top
    rim, tread blocks on a diagonal, dark underside, the bore shadow on top; the ends rounded off."""
    for y in range(y0, y0 + h):
        for x in range(x0, x0 + w):
            ly, lx = y - y0, x - x0
            if (lx in (0, w - 1)) and ly in (0, h - 1):
                continue                                      # rounded ends
            v = 1.2
            if ly == 0:
                v = 3
            elif ly == 1:
                v = 2.2
            elif ly == h - 1:
                v = 0
            if (x + y) % 4 == 0 and 0 < ly < h - 1:
                v += 1.1
            if lx in (0, w - 1):
                v -= 0.6
            c.put(x, y, "iron", v)
    for x in range(x0 + 6, x0 + w - 6):
        c.put(x, y0 + 1, "iron", 0)


def tyre_stack() -> Pix:
    """40 x 32: three truck tyres stacked off-true (JI-7); its top row is 32 px over the walking line."""
    c = Pix(40, 32)
    tyre(c, 0, 21, 40, 11, "a")
    tyre(c, 3, 11, 36, 10, "b")
    tyre(c, 1, 0, 37, 11, "c")
    return c


def tyre_ring(c: Pix, cx: float, cy: float, r: float, key: str) -> None:
    """A tyre standing on its tread: a ring with tread blocks and a dark bore."""
    c.disc(cx, cy, r, "iron", lambda x, y, d: (3 if y < cy - r * 0.4 else 1.4) + (1.2 if (x + y) % 4 == 0 and d > r - 2 else 0),
           r_in=r * 0.45)
    c.disc(cx, cy, r * 0.45, "iron", 0)
    c.disc(cx, cy, r * 0.25, "stone_cold", lambda x, y, d: 2)


def tyres_scattered() -> Pix:
    """72 x 16: the stack after a charge: two tyres flat at odd angles, one rolled up on its tread."""
    c = Pix(72, 16)
    tyre(c, 0, 8, 34, 8, "s1")
    tyre(c, 28, 10, 30, 6, "s2")
    tyre_ring(c, 62.5, 8.5, 7.6, "s3")
    return c


def plates_on_pallet(c: Pix, x0: int, y0: int, w: int) -> None:
    """Iron plates lying flat, seen edge-on (thick dark lines), with two standing plates and a strap."""
    for i, (inset, th) in enumerate(((2, 3), (4, 3), (3, 4), (6, 3), (5, 3))):
        y = y0 - (i + 1) * 4
        for yy in range(y, y + th):
            for x in range(x0 + inset, x0 + w - inset):
                v = 3.2 if yy == y else (1.8 if yy < y + th - 1 else 0.6)
                c.put(x, yy, "iron", v)
        c.put(x0 + inset, y + 1, "iron", 2.4)
    for px in (x0 + 11, x0 + w - 12):                        # two plates standing on edge: round faces
        c.disc(px, y0 - 25.5, 7.4, "iron", lambda x, y, d: (3.4 if d > 5.6 and y < y0 - 25 else 1.6))
        c.disc(px, y0 - 25.5, 1.8, "stone_cold", lambda x, y, d: 3)
    for y in range(y0 - 21, y0):                              # the strap
        c.put(x0 + w // 2, y, "copper", 4 if y % 2 else 3)
        c.put(x0 + w // 2 + 1, y, "copper", 2)


def pallet(c: Pix, x0: int, y0: int, w: int) -> None:
    """A wooden pallet rows y0..y0+7: top deck boards, three blocks, a bottom board."""
    for x in range(x0, x0 + w):
        c.put(x, y0, "wood", 5)
        c.put(x, y0 + 1, "wood", 4 if x % 9 else 2)
        c.put(x, y0 + 2, "wood", 3)
        c.put(x, y0 + 6, "wood", 4)
        c.put(x, y0 + 7, "wood", 1)
    for bx in (x0, x0 + w // 2 - 3, x0 + w - 6):
        for y in range(y0 + 3, y0 + 6):
            for x in range(bx, bx + 6):
                c.put(x, y, "wood", 3.4 - (y - y0 - 3) * 0.6 + (0.6 if x == bx else 0))


def pallet_hung() -> Pix:
    """64 x 48 (JI-2 hung): a ring on row 0..3 under the jib's hook, two chain legs to the pallet corners,
    the plates, the pallet rows 40..47 (its bottom row 132 px over the walking line in the arena)."""
    c = Pix(64, 48)
    c.disc(32, 2, 2.4, "stone_cold", lambda x, y, d: 4 if y < 2 else 2, r_in=1.0)
    for (ax, bx) in ((31, 3), (33, 60)):
        n = 36
        for i in range(n + 1):
            x = round(ax + (bx - ax) * i / n)
            y = 4 + i
            c.put(x, y, "stone_cold", 4 if i % 3 == 0 else 2)
    plates_on_pallet(c, 2, 40, 60)
    pallet(c, 0, 40, 64)
    return c


def pallet_landed() -> Pix:
    """72 x 24 (JI-2 landed): the pallet split in two, plates slewed off, splinters and the slack chain."""
    c = Pix(72, 24)
    # the broken pallet: left half flat, right half cocked up
    pallet(c, 0, 16, 34)
    for i in range(0, 30):
        x = 38 + i
        y = 15 - i // 6
        for k in range(0, 3):
            c.put(x, y + k, "wood", 5 - k * 1.2)
        c.put(x, y + 3, "wood", 1)
    for x in range(34, 40):                                   # splinters
        c.put(x, 13 + (x % 3), "wood", 5)
    # plates: a flat pile and two lying face-on, one rolled off
    for i in range(3):
        y = 12 - i * 3
        for yy in range(y, y + 3):
            for x in range(4 + i * 2, 30 - i * 2):
                c.put(x, yy, "iron", 3 if yy == y else 1.4)
    c.disc(48.5, 9.5, 6.6, "iron", lambda x, y, d: 3.2 if d > 5 and y < 9 else 1.6)
    c.disc(48.5, 9.5, 1.6, "stone_cold", 3)
    c.disc(65.5, 18.5, 5.2, "iron", lambda x, y, d: 3.2 if d > 3.8 and y < 18 else 1.6)
    # slack chain
    for x in range(20, 46):
        y = 4 + int(2 * math.sin(x / 3.0))
        c.put(x, y, "stone_cold", 4 if x % 3 == 0 else 2)
    # floor scuff of dust at the base
    for x in range(0, 72):
        if rnd("pd", x) > 0.6:
            c.put(x, 23, "floor", 6)
    return c


def bench_broken() -> Pix:
    """48 x 14 (JI-4 broken): the gym bench snapped at its taped split, both halves dropped into a V."""
    src = gym.bench()
    c = Pix(48, 14)
    # left half (pad cols 1..20) tilted down to the right, right half (21..42) tilted down to the left
    for sx in range(1, 43):
        for sy in range(2, 11):
            p = src.get(sx, sy)
            if p is None:
                continue
            if sx <= 20:
                dy = (sx - 1) // 5
                tx = sx
            else:
                dy = (42 - sx) // 5
                tx = sx + 4
            c.px[min(13, sy + dy)][tx] = p
    for lx, ly in ((5, 11), (40, 11)):                        # the legs splayed out
        c.line(lx, ly, lx - 3, 13, "stone_cold", 3)
        c.line(lx + 1, ly, lx + 4, 13, "stone_cold", 1)
    for x in range(20, 28):                                   # torn foam at the break
        c.put(x, 7 + (x % 2), "brass", 5)
    return c


def bag_torn() -> Pix:
    """44 x 14 (JI-3 torn): a heavy bag dropped off its chain, burst on one end, sand spilling."""
    c = Pix(44, 14)
    for y in range(2, 13):
        for x in range(2, 32):
            t = (y - 2) / 10
            v = 4.6 - t * 2.6 + (rnd("bag", x // 4, y // 3) - 0.5) * 0.5
            if x in (2, 31):
                v -= 1
            c.put(x, y, "copper", v)
    for bx in (9, 20):                                        # the tape bands
        for y in range(2, 13):
            c.put(bx, y, "copper", 6 if y < 6 else 4)
            c.put(bx + 1, y, "copper", 5 if y < 6 else 3)
    for x in range(30, 34):                                   # the burst end
        for y in range(3, 12):
            c.put(x, y, "copper", 1)
    for x in range(32, 44):                                   # sand pile
        h = int(5 - abs(x - 37) * 0.6)
        for y in range(13 - max(1, h), 14):
            c.put(x, y, "stone", 7 if y == 13 - max(1, h) else 6)
    for x in range(0, 6):                                     # chain stub on the floor
        c.put(x, 12 + (x % 2), "stone_cold", 3)
    return c


def bag_chain_stub() -> Pix:
    """6 x 24: the chain left on the rail swivel after a bag tears off, swinging empty."""
    c = Pix(6, 24)
    for y in range(0, 22):
        c.put(2 + (y // 8) % 2, y, "stone_cold", 4 if y % 3 == 0 else 2)
    for y in range(20, 24):                                   # the torn shackle
        c.put(1, y, "stone_cold", 3)
        c.put(4, y, "stone_cold", 2)
    c.put(2, 23, "stone_cold", 3)
    return c


def glass_floor() -> Pix:
    """96 x 6: mirror glass on the floor band in P3 (presentation only: never a hazard, JUI2-Q10)."""
    c = Pix(96, 6)
    for x in range(0, 96):
        r = rnd("gl", x)
        if r > 0.55:
            y = 1 + int(rnd("gy", x) * 4)
            c.put(x, y, "gal", 9 if r > 0.85 else 7)
            if r > 0.7 and x + 1 < 96:
                c.put(x + 1, y, "stone_cold", 4)
                c.put(x, min(5, y + 1), "gal", 5)
        if r > 0.95:
            c.put(x, 0, "gal", 10)
            c.put(x, 1, "gal", 9)
    for x in range(0, 96):                                    # keep every glint touching a neighbour
        for y in range(0, 6):
            if c.get(x, y) and not any(c.get(x + dx, y + dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1)
                                       if dx or dy):
                c.put(x, min(5, y + 1), "gal", 5)
    return c


def bench_dust(frame: int) -> Pix:
    """40 x 12 bench-slide dust, frames 0..2: puffs kicked off the floor by the sliding bench legs; dense and
    low in frame 0, spread in 1, thinning out (an ordered dither) in 2."""
    c = Pix(40, 12)
    puffs = (((13, 9, 3.8), (27, 9, 3.8)),
             ((10, 8, 4.4), (20, 7, 3.6), (30, 8, 4.4)),
             ((7, 7, 4.8), (20, 6, 4.0), (33, 7, 4.8)))[frame]
    for cx, cy, r in puffs:
        for y in range(0, 12):
            for x in range(0, 40):
                d = math.hypot(x + 0.5 - cx, (y + 0.5 - cy) * 1.3)
                if d > r:
                    continue
                if frame == 2 and (x + y) % 2 == 0:
                    continue
                if frame == 1 and d > r - 1.2 and (x + y) % 2 == 0:
                    continue
                c.put(x, y, "floor", 8 if y < cy - r * 0.4 else 6.4)
    for x in range(0, 40):                                    # remove isolated grains
        for y in range(0, 12):
            if c.get(x, y) and not any(c.get(x + dx, y + dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1)
                                       if dx or dy):
                c.px[y][x] = None
    return c


# ================================================================================================= wall
def crack(c: Pix, cx: int, cy: int, rays: list[tuple[float, int]], key: str) -> None:
    """Radial cracks from an impact point: a dark line with a lit edge, jittered, inside the glass only."""
    def glass(x, y):
        p = c.get(x, y)
        return p is not None and p[0] in ("stone_cold", "gal", "gal_warm", "brick") and 1 <= y <= 69 \
            and x not in (0, 47, 95)
    for ang, length in rays:
        x, y = float(cx), float(cy)
        a = math.radians(ang)
        for i in range(length):
            a += (rnd(key, ang, i) - 0.5) * 0.35
            x += math.cos(a)
            y += math.sin(a)
            ix, iy = int(round(x)), int(round(y))
            if glass(ix, iy):
                c.put(ix, iy, "gal", 1)
            if glass(ix + 1, iy):
                c.put(ix + 1, iy, "gal", 10)
    c.disc(cx + 0.5, cy + 0.5, 2.2, "gal", lambda x, y, d: 10 if d < 1.2 else 2)


def mirror_cracked() -> Pix:
    """96 x 74 (JI-5 P2): the approved gym mirror bay with two impact stars and a long run crack."""
    c = gym.mirror_bay()
    crack(c, 30, 30, [(10, 16), (70, 22), (150, 14), (200, 12), (260, 18), (320, 12), (110, 30)], "c1")
    crack(c, 70, 44, [(0, 14), (60, 20), (130, 16), (185, 22), (240, 12), (290, 15)], "c2")
    return c


def vnoise(key: str, x: float, y: float, scale: float) -> float:
    """Bilinear value noise in 0..1 from the hash grid (cell = ``scale`` px): soft patches, not blocks."""
    gx, gy = x / scale, y / scale
    ix, iy = int(math.floor(gx)), int(math.floor(gy))
    fx, fy = gx - ix, gy - iy
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    a, b = rnd(key, ix, iy), rnd(key, ix + 1, iy)
    c_, d = rnd(key, ix, iy + 1), rnd(key, ix + 1, iy + 1)
    return (a * (1 - fx) + b * fx) * (1 - fy) + (c_ * (1 - fx) + d * fx) * fy


def mirror_shattered() -> Pix:
    """96 x 74 (JI-5 P3): the middle of each panel has fallen out, the dark backing board and its glue dabs
    show; jagged shards stay in the frame (more at the bottom corners); the frame and skirting of the
    approved bay are unchanged."""
    c = gym.mirror_bay()
    for panel, (x0, x1) in enumerate(gym.GLASS_COLS):
        w = x1 - x0
        for y in range(1, 70):
            for x in range(x0, x1 + 1):
                lx, ly = x - x0, y - 1
                keep = min(lx, w - lx, ly * 0.7, (68 - ly) * 0.5)
                jag = vnoise(f"sh{panel}", lx, ly, 4.0) * 9 + rnd("shf", panel, lx, ly) * 2
                if keep > 3 + jag:
                    v = 1.4 + (1 if (lx + ly) % 2 == 0 and (lx * 3 + ly) % 11 < 4 else 0)
                    c.put(x, y, "wood", v - (0.8 if ly > 62 else 0))
        for gx, gy in ((12, 16), (30, 16), (12, 44), (30, 44), (21, 30)):   # glue dabs on the board
            for dx in (0, 1, 2):
                if c.get(x0 + gx + dx, gy) and c.get(x0 + gx + dx, gy)[0] == "wood":
                    c.put(x0 + gx + dx, gy, "stone", 3)
                    c.put(x0 + gx + dx, gy + 1, "stone", 2)
        # the cut edges of the remaining shards catch the light (left and top edges of each hole)
        for y in range(2, 69):
            for x in range(x0 + 1, x1):
                p, q, u = c.get(x, y), c.get(x + 1, y), c.get(x, y + 1)
                if p and p[0] != "wood" and ((q and q[0] == "wood") or (u and u[0] == "wood")):
                    c.put(x, y, "gal", 9)
                elif p and p[0] == "wood" and q and q[0] != "wood":
                    c.put(x + 1, y, "stone_cold", 1)
    return c


MURAL_W, MURAL_H = 128, 112


def mural_field(x: int, y: int) -> tuple[str, float] | None:
    """The painted ground: a faded sunburst inside a ragged rectangle, three stripes at the bottom."""
    if not (6 <= x <= 121 and 2 <= y <= 103):
        return None
    cx, cy = 64, 46
    if y >= 88:                                               # the three stripes (no lettering)
        band = (y - 88) // 5
        if (y - 88) % 5 == 4:
            return ("mortar", 3)
        return (("brick", 6), ("copper", 5), ("stone", 7))[band % 3]
    ang = math.degrees(math.atan2(y - cy, x - cx)) % 360
    ray = int(ang // 15) % 2
    return ("brick", 5) if ray else ("copper", 4)


def in_figure(x: float, y: float) -> int:
    """0 outside, 1 skin, 2 trunks, 3 sweatband. An anonymous front double-biceps silhouette, symmetric; the
    head is a plain oval (no face, hair or features are ever drawn)."""
    cx = 64.0
    dx = abs(x - cx)
    if (dx / 6.5) ** 2 + ((y - 22) / 8) ** 2 <= 1:           # head
        return 3 if 16.5 <= y <= 18.5 else 1
    if dx <= 4.5 and 28 <= y <= 34:                           # neck
        return 1
    if 31 <= y <= 38 and dx <= 5 + (y - 31) * 3:              # traps into the shoulder line
        return 1
    if math.hypot(dx - 23, y - 41) <= 6.5:                    # deltoids
        return 1
    if 26 <= dx <= 43:                                        # upper arm with the biceps peak on top
        t = (dx - 26) / 17
        top = 41.5 - 7.5 * math.sin(t * math.pi) ** 1.5
        bot = 47.5 - 1.0 * t
        if top <= y <= bot:
            return 1
    if math.hypot(dx - 42.5, y - 43.5) <= 4.5:                # elbow
        return 1
    if 19 <= y <= 46:                                         # forearm, up and slightly out, thick near the elbow
        fc = 44 + (46 - y) / 27 * 2.5
        half = 3.4 + math.sin((y - 19) / 27 * math.pi * 0.8) * 2.6
        if abs(dx - fc) <= half:
            return 1
    if ((dx - 46.5) / 5.5) ** 2 + ((y - 15.5) / 5.5) ** 2 <= 1:   # fists
        return 1
    if 37 <= y <= 73:                                         # torso: the lat flare tapering to the waist
        half = 25 - (y - 37) * 0.25 if y <= 50 else 21.75 - (y - 50) * 0.42
        if dx <= half:
            return 1
    if 72 <= y <= 80 and dx <= 13:                            # trunks
        return 2
    if 80 < y <= 88 and 1.5 <= dx <= 13.5 + (y - 80) * 0.15:  # thighs into the stripes
        return 1
    return 0


def figure_line(x: float, y: float) -> bool:
    """Painted anatomy lines inside the figure (pec line, centre line, ab rows, biceps crease): shapes only."""
    cx = 64.0
    dx = abs(x - cx)
    if 4 <= dx <= 18 and abs(y - (49 + (dx - 4) * 0.12 - 2.5 * math.sin(min(1, (dx - 4) / 14) * math.pi))) < 0.6:
        return True
    if dx < 0.6 and 41 <= y <= 70:
        return True
    if any(abs(y - r) < 0.6 for r in (56, 61, 66)) and 2 <= dx <= 8:
        return True
    if 30 <= dx <= 38 and abs(y - 46) < 0.6:                  # under-arm line
        return True
    return False


def flex_mural() -> Pix:
    """128 x 112 decal (JI-5, the landmark): a faded 1980s gym wall painting on the brick: a sunburst, an
    anonymous flexing figure (blank oval head, no features, no likeness), three stripes, no lettering. Paint
    has flaked off in patches (transparent: the wall's brick shows), mortar courses read through, drips run
    down from the stripes."""
    c = Pix(MURAL_W, MURAL_H)
    for y in range(MURAL_H):
        for x in range(MURAL_W):
            f = mural_field(x, y)
            if f is None:
                continue
            ramp, v = f
            px, py = x + 0.5, y + 0.5
            fig = in_figure(px, py)
            if fig == 1:
                ramp, v = "stone", 7.4
                if in_figure(px - 2, py) == 0 or in_figure(px, py - 2) == 0:
                    v = 8.4                                    # lit from the upper left (the torches)
                elif in_figure(px + 3, py) == 0 or in_figure(px, py + 2) == 0:
                    v = 6.0                                    # form shadow on the right and underneath
                if figure_line(px, py):
                    v = 5.4
            elif fig == 2:
                ramp, v = "brick", 4
            elif fig == 3:
                ramp, v = "brick", 6
            elif in_figure(px - 1, py) or in_figure(px + 1, py) or in_figure(px, py - 1) or in_figure(px, py + 1):
                ramp, v = "brick", 2                           # the painted outline
            # the wall's mortar courses read through the thin paint (every 4th row, staggered joints)
            if y % 4 == 3 and rnd("mj", x // 3, y) > 0.3:
                v -= 0.8
            elif y % 4 != 3 and (x + (y // 4 % 2) * 6) % 12 == 0:
                v -= 0.7
            # fading: the paint is lighter and duller toward the edges and the lower left
            # flaking: soft patches (value noise), more at the lower left, along the bottom and the right edge
            edge = min(x - 6, 121 - x, y - 2, 103 - y)
            peel = 0.18 + (0.16 if x < 44 and y > 58 else 0) + (0.14 if x > 106 else 0) + (0.12 if y > 96 else 0)
            n = vnoise("peel", x, y, 6.0) * 0.8 + rnd("chip", x, y) * 0.2
            if n < peel or (edge < 3 and rnd("ed", x, y) < 0.5):
                continue
            c.put(x, y, ramp, v)
    for dx in (14, 33, 59, 80, 97, 113):                     # drips from the stripes
        n = 3 + int(rnd("dr", dx) * 7)
        for y in range(104, min(MURAL_H, 104 + n)):
            c.put(dx, y, "brick", 5 if y < 106 else 4)
            if y == 104:
                c.put(dx + 1, y, "brick", 5)
    for y in range(MURAL_H):                                  # no isolated flecks (lint rule)
        for x in range(MURAL_W):
            if c.get(x, y) and not any(c.get(x + ddx, y + ddy) for ddx in (-1, 0, 1) for ddy in (-1, 0, 1)
                                       if ddx or ddy):
                c.px[y][x] = None
    return c


# ================================================================================================ upper
# The upper tier (JI-10 running track, JI-11 vent hood) and the structure that fills the room above the old
# roof girder line: the roof truss, the duct run and its drop, the post shared by the gallery and the track,
# and the high wall louvres. Revision 2, orchestrator review: no void above the ceiling girder.
TRACK_W = 264


def track() -> Pix:
    """264 x 48 mezzanine running track (JI-10): handrail rows 0..1 with a mid rail on row 8 and thin
    balusters, a riveted kick plate rows 16..19, the red rubber running surface rows 20..23 (surface row 20:
    224 px over the walking line in the arena) with a dashed lane line, the steel deck edge rows 24..25 and a
    lattice stringer rows 26..33. The left end is a stop post; the right end plate bolts to the shared post."""
    c = Pix(TRACK_W, 48)
    w = TRACK_W
    for x in range(0, w):
        c.put(x, 0, "stone_cold", 4)
        c.put(x, 1, "stone_cold", 2)
        c.put(x, 8, "stone_cold", 3)
        c.put(x, 9, "iron", 1)
        if x % 8 == 4:                                        # balusters
            for y in range(2, 16):
                if y not in (8, 9):
                    c.put(x, y, "stone_cold", 2)
    for px in range(0, w, 32):                                # posts
        for y in range(0, 16):
            c.put(px, y, "stone_cold", 4 if y < 2 else 3)
            c.put(px + 1, y, "stone_cold", 1)
    for y in range(16, 20):                                   # kick plate
        for x in range(0, w):
            c.put(x, y, "stone_cold", 3 if y == 16 else 2 if y < 19 else 1)
    for x in range(6, w, 16):
        c.put(x, 18, "stone_cold", 4)
    for x in range(0, w):                                     # rubber surface and lane line
        c.put(x, 20, "brick", 8)
        c.put(x, 21, "brick", 6)
        c.put(x, 22, "stone", 8 if x % 16 < 11 else 5)
        c.put(x, 23, "brick", 4)
        c.put(x, 24, "stone_cold", 3)
        c.put(x, 25, "iron", 1)
        if rnd("trk", x // 5) > 0.82:                          # worn patches in the rubber
            c.put(x, 21, "brick", 5)
    for x in range(0, w):                                     # lattice stringer
        c.put(x, 26, "iron", 3)
        c.put(x, 33, "iron", 1)
    for x0 in range(0, w - 15, 16):
        for i in range(0, 6):
            c.put(x0 + 1 + i, 27 + i, "iron", 2)
            c.put(x0 + 14 - i, 27 + i, "iron", 2)
            c.put(x0 + 8 + i, 27 + i, "iron", 0)
    for y in range(0, 34):                                    # left stop post, right end plate
        for x in range(0, 3):
            c.put(x, y, "stone_cold", 4 if x == 0 else 2)
        for x in range(w - 4, w):
            c.put(x, y, "stone_cold", 3 if x == w - 4 else 1)
    for y in (4, 14, 24, 31):
        c.put(w - 3, y, "stone_cold", 4)
    return c


def post() -> Pix:
    """8 x 32 square steel post, tiles vertically: lit left face, dark right face, a bolted splice."""
    c = Pix(8, 32)
    for y in range(32):
        for x in range(8):
            c.put(x, y, "stone_cold", (4, 3, 3, 2, 2, 2, 1, 0)[x])
    for x in range(1, 7):
        c.put(x, 0, "stone_cold", 1)
        c.put(x, 1, "stone_cold", 4)
    c.put(2, 6, "stone_cold", 4)
    c.put(5, 6, "iron", 0)
    c.put(2, 22, "stone_cold", 4)
    c.put(5, 22, "iron", 0)
    return c


def roof_truss() -> Pix:
    """128 x 80 roof truss bay, tiles along x: top chord rows 0..4, bottom chord rows 74..79, a vertical on
    x 0..3 and x 62..65, Warren diagonals between them, gusset plates on the nodes. The rolled-iron language
    of the gym girder."""
    c = Pix(128, 80)

    def chord(y0: int) -> None:
        for x in range(128):
            c.put(x, y0, "iron", 5)
            c.put(x, y0 + 1, "iron", 3)
            for y in range(y0 + 2, y0 + 4):
                c.put(x, y, "iron", 1.4 + (rnd("tc", x // 4, y) - 0.5) * 0.6)
            c.put(x, y0 + 4, "iron", 0)
        for rx in range(6, 128, 12):
            c.put(rx, y0 + 2, "iron", 5)
    chord(0)
    chord(74)
    for vx in (0, 62):
        for y in range(5, 74):
            c.put(vx, y, "iron", 4)
            c.put(vx + 1, y, "iron", 3)
            c.put(vx + 2, y, "iron", 2)
            c.put(vx + 3, y, "iron", 0)
    for (ax, ay, bx, by) in ((4, 73, 61, 5), (66, 5, 123, 73)):
        n = max(abs(bx - ax), abs(by - ay))
        for i in range(n + 1):
            x = round(ax + (bx - ax) * i / n)
            y = round(ay + (by - ay) * i / n)
            c.put(x, y, "iron", 4)
            c.put(x + 1, y, "iron", 2)
            c.put(x + 2, y, "iron", 0)
    for gx, gy in ((0, 5), (0, 68), (58, 5), (58, 68), (122, 68)):
        for y in range(gy, gy + 6):
            for x in range(gx, gx + 6):
                if c.get(x, y) is None or c.get(x, y)[1] < 3:
                    c.put(x, y, "iron", 2)
        c.put(gx + 2, gy + 2, "iron", 5)
        c.put(gx + 3, gy + 3, "iron", 0)
    return c


def duct_shade_h(y: int) -> float:
    """Galvanised duct seen side-on: lit top, a slow fall-off, a dark underside."""
    return (9, 8, 7, 7, 7, 6.6, 6.6, 6.4, 6.2, 6, 6, 5.8, 5.6, 5.4, 5.4, 5.2, 5, 5, 4.6, 4.4, 4, 3, 2, 1)[y]


def duct_run() -> Pix:
    """32 x 24 galvanised duct run, tiles along x: a seam flange on x 0..1 with rivets, a crease at x 16,
    rust weeping from the lower edge."""
    c = Pix(32, 24)
    for y in range(24):
        for x in range(32):
            c.put(x, y, "gal", duct_shade_h(y) - (0.6 if x == 16 and 2 < y < 21 else 0))
        c.put(0, y, "gal", 3 if 0 < y < 23 else 2)
        c.put(1, y, "gal", 9 if 0 < y < 23 else 6)
    for y in (4, 11, 18):
        c.put(1, y, "gal", 10)
    for x in range(3, 31):
        if rnd("drust", x) > 0.7:
            c.put(x, 21, "copper", 3)
            if rnd("drust2", x) > 0.5:
                c.put(x, 20, "copper", 4)
    return c


def duct_elbow() -> Pix:
    """32 x 32 elbow from the run (in from the left on rows 0..23) to the drop (out at the bottom on
    x 4..27): a rounded outer corner, a pleated seam on the diagonal, flanges on both open ends."""
    c = Pix(32, 32)
    for y in range(32):
        for x in range(32):
            inside = (y < 24 and x < 28) or (4 <= x < 28)
            if x >= 20 and y < 8 and math.hypot(x + 0.5 - 20, y + 0.5 - 8) > 8:
                inside = False
            if not inside:
                continue
            if y < 24 and x + y < 35:
                v = duct_shade_h(y)                                # the horizontal half
            else:
                v = (9, 8, 6.6, 6.4, 6.2, 6, 6, 5.8, 5.6, 5.4, 5.4, 5.2, 5, 5, 4.8, 4.6, 4.4, 4.2, 4,
                     3.6, 3.2, 3, 2, 1)[min(23, max(0, x - 4))]
            c.put(x, y, "gal", v)
    for i in range(0, 22):                                    # the pleated seam
        x, y = 5 + i, 30 - i
        if c.get(x, y):
            c.put(x, y, "gal", 3)
        if c.get(x + 1, y):
            c.put(x + 1, y, "gal", 8)
    for y in range(24):                                       # flanges
        c.put(0, y, "gal", 3)
        c.put(1, y, "gal", 9)
    for x in range(4, 28):
        c.put(x, 30, "gal", 9)
        c.put(x, 31, "gal", 3)
    return c


def duct_drop() -> Pix:
    """24 x 32 vertical duct, tiles along y: lit left edge, dark right edge, a flange on rows 0..1."""
    c = Pix(24, 32)
    ramp = (9, 8, 6.6, 6.4, 6.2, 6, 6, 5.8, 5.6, 5.4, 5.4, 5.2, 5, 5, 4.8, 4.6, 4.4, 4.2, 4, 3.6, 3.2, 3, 2, 1)
    for y in range(32):
        for x in range(24):
            c.put(x, y, "gal", ramp[x] - (0.6 if y == 16 and 1 < x < 22 else 0))
    for x in range(24):
        c.put(x, 0, "gal", 3)
        c.put(x, 1, "gal", 9)
    for x in (4, 12, 19):
        c.put(x, 1, "gal", 10)
    return c


HOOD_W, HOOD_H = 56, 72


def vent_hood(state: str) -> Pix:
    """56 x 72 vent hood at the end of the duct (JI-11), standing on the track: the collar rows 0..7 under
    the drop, a sloped shoulder rows 8..19, a box rows 20..71 whose front grille is long gone (the dark inside
    is where a hero tucks in), and a front skirt rows 56..71 that covers a standing hero's legs.
    ``torn`` (after the first flush): ripped off the collar and leaning right, a strap left hanging, a dent in
    the left side, the skirt peeled down, so it no longer covers anyone."""
    c = Pix(HOOD_W, HOOD_H)
    ramp = (9, 8, 6.6, 6.4, 6.2, 6, 6, 5.8, 5.6, 5.4, 5.4, 5.2, 5, 5, 4.8, 4.6, 4.4, 4.2, 4, 3.6, 3.2, 3, 2, 1)
    for y in range(0, 8):                                     # collar
        for x in range(16, 40):
            c.put(x, y, "gal", ramp[x - 16])
    for x in range(16, 40):
        c.put(x, 6, "gal", 9)
        c.put(x, 7, "gal", 3)
    for y in range(8, 20):                                    # shoulder
        t = (y - 8) / 11
        xl, xr = round(16 - 16 * t), round(39 + 16 * t)
        for x in range(xl, xr + 1):
            v = 7.6 - t * 1.6
            if x == xl:
                v = 9
            elif x == xr:
                v = 2.4
            c.put(x, y, "gal", v)
    for y in range(20, 72):                                   # the box
        for x in range(0, 56):
            if x < 4:
                v = (9, 8, 7, 6)[x]
            elif x > 51:
                v = (4, 3, 2, 1)[x - 52]
            elif y < 24:
                v = (7, 6, 5, 3)[y - 20]
            elif y < 56:                                      # the open front: dark interior
                c.put(x, y, "iron", 1 if y < 30 else 0)
                if x in (19, 36) and y > 26:
                    c.put(x, y, "iron", 2)
                continue
            else:                                             # the front skirt
                v = 6.4 - (y - 56) * 0.12
                if y == 56:
                    v = 8.6
                elif y >= 70:
                    v = 2 if y == 70 else 1
            c.put(x, y, "gal", v)
    for x in range(6, 52, 9):                                 # skirt rivets
        c.put(x, 59, "gal", 10)
        c.put(x, 67, "gal", 10)
    for y in (26, 38, 50):                                    # side rivets
        c.put(1, y, "gal", 10)
    for i in range(0, 11):                                    # a scrap of the old grille, bent down
        c.put(42 + i // 2, 24 + i, "stone_cold", 3)
        c.put(47 + i // 3, 24 + i, "stone_cold", 2)
    for x in range(8, 50):                                    # rust weeping from the skirt seam
        if rnd("hrust", x) > 0.72:
            c.put(x, 57, "copper", 3)
            if rnd("hrust2", x) > 0.5:
                c.put(x, 58, "copper", 4)
    if state == "intact":
        return c
    # torn: lean the body right (top moves most), drop the collar, peel the skirt, dent the side
    t = Pix(HOOD_W, HOOD_H)
    for y in range(8, 72):
        shift = (71 - y) // 9
        for x in range(0, 56):
            p = c.get(x, y)
            if p is not None and 0 <= x + shift < 56:
                t.px[y][x + shift] = p
    for y in range(8, 12):                                    # the ripped shoulder edge
        for x in range(0, 56):
            if rnd("rip", x, y) > 0.55 - (y - 8) * 0.12:
                t.px[y][x] = None
    for i in range(0, 12):                                    # the strap left hanging from the collar
        t.put(26 + i // 4, i, "stone_cold", 3 if i % 2 else 2)
    for y in range(28, 46):                                   # the dent in the left side
        d = 2 - abs(y - 37) // 5
        for x in range(0, 6):
            p = t.get(x, y)
            if p is not None:
                t.put(x, y, "gal", 3 + d)
    for y in range(56, 72):                                   # the skirt peeled down and out
        for x in range(4, 56):
            p = t.get(x, y)
            if p is not None and p[0] in ("gal", "copper") and x > 12:
                t.put(x, y, "iron", 0)
    for i in range(0, 40):                                    # the peeled flap hangs off the left
        x, y = 13 + i, 57 + i // 4
        if y < 72:
            t.put(x, y, "gal", 7 if i % 7 else 9)
            t.put(x, min(71, y + 1), "gal", 3)
    return t


def wall_louvre() -> Pix:
    """48 x 32 high wall louvre (decal): a steel frame, angled slats, the sill and rust weeping below."""
    c = Pix(48, 32)
    for y in range(0, 28):
        for x in range(0, 48):
            if x < 2 or x > 45 or y < 2 or y > 25:
                v = 3 if (x < 1 or y < 1) else 1
                c.put(x, y, "stone_cold", v)
            else:
                k = (y - 2) % 3
                c.put(x, y, "gal", (6, 3, 0)[k] if k < 2 else 0)
                if k == 2:
                    c.put(x, y, "iron", 0)
    for x in range(0, 48):
        c.put(x, 26, "stone_cold", 4)
        c.put(x, 27, "stone_cold", 2)
    for dx in (9, 10, 30, 31, 38):
        for y in range(28, 28 + 2 + int(rnd("ldrip", dx) * 3)):
            c.put(dx, y, "copper", 2)
    return c


# ========================================================================================= atlases
ATLASES = {
    "floor01_gym2_struct": {
        "stem": "gym2_struct", "width": 240,
        "pieces": [("gym2_jib", jib), ("gym2_catwalk", catwalk), ("gym2_gallery", gallery),
                   ("gym2_bag_rail", bag_rail), ("gym2_hanger_rod", hanger_rod)],
    },
    "floor01_gym2_props": {
        "stem": "gym2_props", "width": 208,
        "pieces": [("gym2_locker_bank", lambda: locker_bank("intact")),
                   ("gym2_locker_bank_dented", lambda: locker_bank("dented")),
                   ("gym2_pallet_hung", pallet_hung), ("gym2_tyre_stack", tyre_stack),
                   ("gym2_locker_bank_toppled", locker_toppled), ("gym2_pallet_landed", pallet_landed),
                   ("gym2_tyres_scattered", tyres_scattered), ("gym2_glass_floor", glass_floor),
                   ("gym2_bench_broken", bench_broken), ("gym2_bag_torn", bag_torn),
                   ("gym2_bag_chain_stub", bag_chain_stub),
                   ("gym2_bench_dust_0", lambda: bench_dust(0)), ("gym2_bench_dust_1", lambda: bench_dust(1)),
                   ("gym2_bench_dust_2", lambda: bench_dust(2))],
    },
    "floor01_gym2_wall": {
        "stem": "gym2_wall", "width": 192,
        "pieces": [("gym2_mirror_cracked", mirror_cracked), ("gym2_mirror_shattered", mirror_shattered),
                   ("gym2_flex_mural", flex_mural)],
    },
    "floor01_gym2_upper": {
        "stem": "gym2_upper", "width": TRACK_W,
        "pieces": [("gym2_track", track), ("gym2_roof_truss", roof_truss),
                   ("gym2_vent_hood", lambda: vent_hood("intact")), ("gym2_vent_hood_torn", lambda: vent_hood("torn")),
                   ("gym2_wall_louvre", wall_louvre), ("gym2_duct_elbow", duct_elbow), ("gym2_duct_run", duct_run),
                   ("gym2_duct_drop", duct_drop), ("gym2_post", post)],
    },
}


def despeckle(c: Pix) -> Pix:
    """Drop opaque pixels with no opaque 8-neighbour (the grid lint treats them as errors)."""
    lone = [(x, y) for y in range(c.h) for x in range(c.w) if c.get(x, y)
            and not any(c.get(x + dx, y + dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1) if dx or dy)]
    for x, y in lone:
        c.px[y][x] = None
    return c


def build(name: str) -> tuple[dict, dict]:
    spec = ATLASES[name]
    pieces = [(pid, despeckle(fn())) for pid, fn in spec["pieces"]]
    sheet_img, rects = gym.pack(pieces, spec["width"])
    return kit.grid_from([sheet_img], layer_names=["main"], durations=[100], pivot=(0, 0)), rects


# ======================================================================================== contract
CONTRACT = ROOT / "assets/source/terrain/floor01/floor01_gym2_kit.json"
MANIFESTS = ROOT / "assets/manifests"
EXTENDS = "assets/source/terrain/floor01/floor01_gym_kit.json"

# piece id -> (role, layer)
ROLES = {
    "gym2_mirror_cracked": ("backwall", "backwall_decal"),
    "gym2_mirror_shattered": ("backwall", "backwall_decal"),
    "gym2_flex_mural": ("backwall", "backwall_decal"),
    "gym2_jib": ("structure", "structure"),
    "gym2_catwalk": ("structure", "structure"),
    "gym2_gallery": ("structure", "structure"),
    "gym2_bag_rail": ("structure", "structure"),
    "gym2_hanger_rod": ("structure", "structure"),
    "gym2_glass_floor": ("structure", "structure"),
    "gym2_track": ("structure", "structure"),
    "gym2_post": ("structure", "structure"),
    "gym2_roof_truss": ("structure", "structure"),
    "gym2_duct_run": ("structure", "structure"),
    "gym2_duct_elbow": ("structure", "structure"),
    "gym2_duct_drop": ("structure", "structure"),
    "gym2_wall_louvre": ("backwall", "backwall_decal"),
}
# piece id -> (state group, state). The sim owns every state; the art only reads it.
STATES = {
    "gym2_locker_bank": ("gym2_locker", "intact"),
    "gym2_locker_bank_dented": ("gym2_locker", "dented"),
    "gym2_locker_bank_toppled": ("gym2_locker", "toppled"),
    "gym2_tyre_stack": ("gym2_tyres", "stacked"),
    "gym2_tyres_scattered": ("gym2_tyres", "scattered"),
    "gym2_pallet_hung": ("gym2_hoist", "hung"),
    "gym2_pallet_landed": ("gym2_hoist", "landed"),
    "gym2_mirror_cracked": ("gym2_mirror", "cracked"),
    "gym2_mirror_shattered": ("gym2_mirror", "shattered"),
    "gym2_bench_broken": ("gym2_bench", "broken"),
    "gym2_bag_torn": ("gym2_bag", "torn"),
    "gym2_bag_chain_stub": ("gym2_bag", "torn"),
    "gym2_vent_hood": ("gym2_vent", "intact"),
    "gym2_vent_hood_torn": ("gym2_vent", "torn"),
}
# the standing surface of the pieces heroes can stand on: row of the surface inside the piece
SURFACE_ROW = {"gym2_catwalk": 24, "gym2_gallery": 20, "gym2_jib": 0, "gym2_locker_bank": 0,
               "gym2_locker_bank_dented": 0, "gym2_locker_bank_toppled": 2, "gym2_tyre_stack": 0,
               "gym2_track": 20}
# fill their whole rect (env_kit: an opaque piece declares it)
OPAQUE = {"gym2_locker_bank", "gym2_duct_run", "gym2_duct_drop", "gym2_post"}
OWNER = ("AI-authored environment pixel art (JUI2-DESIGN: design spec, keys and design art Claude Opus; "
         "medium-tier execution and an independent top-tier review to follow)")


def piece_entry(pid: str, atlas: str, rect: list) -> dict:
    role, layer = ROLES.get(pid, ("prop", "prop"))
    entry = {"id": pid, "atlas": atlas, "rect": rect, "role": role, "layer": layer, "collidable": False,
             "anchor": [0, 0], "anchor_name": "top_left (arena placement, docs/02-art/floor-01-gym2-arena-art-spec.md)",
             "grid_snap": 1, "grammar": ["A"]}
    if layer == "backwall_decal":
        entry["decal"] = True
    if pid in STATES:
        group, state = STATES[pid]
        entry["state_of"] = {"group": group, "state": state}
    if pid in SURFACE_ROW:
        entry["surface_row"] = SURFACE_ROW[pid]
    if pid in OPAQUE:
        entry["opaque"] = True
    if pid.startswith("gym2_bench_dust_"):
        # three static frames of a one-shot puff, played in order by the presenter (not an env-kit animation
        # tag: the atlas is a single-frame sheet)
        entry["frame_sequence"] = {"of": "gym2_bench_dust", "index": int(pid[-1]), "duration_ms": 67}
    return entry


def contract(rects_by_atlas: dict) -> dict:
    atlases, pieces, palette_use = {}, [], {}
    for name, spec in ATLASES.items():
        stem = spec["stem"]
        atlases[name] = {"grid": f"assets/source/props/floor01/{stem}.grid.json",
                         "manifest": f"assets/manifests/{name}.json",
                         "image": f"generated/art/{name}.png", "metadata": f"generated/art/{name}.json"}
        palette_use[name] = rects_by_atlas[name]["colours"]
        for pid, _ in spec["pieces"]:
            pieces.append(piece_entry(pid, name, rects_by_atlas[name]["rects"][pid]))
    return {
        "format": "env-kit-v2",
        "kit_id": "floor01_gym2",
        "extends": EXTENDS,
        "status": "proposed - JUI2-DESIGN design art (docs/02-art/floor-01-gym2-arena-art-spec.md); owner art review "
                  "pending; independent top-tier review pending; not owner-approved; not placed in any room yet",
        "extension_note": "Inherits palette, layers, draw order, coordinates, walking-line rule and lighting schema "
                          "from the ENV-01 contract through the opening and gym kits. Adds four decor atlases for "
                          "the zone 9 boss arena v2; no tiles, nothing collidable (the sim owns every solid and state), "
                          "no light emitter and no new palette colour.",
        "palette_use": palette_use,
        "atlases": atlases,
        "tiles": [],
        "pieces": pieces,
        "state_groups": {
            "gym2_locker": {"states": ["intact", "dented", "toppled"], "note": "JI-6: one state per charge stop "
                            "or pound; toppled after two (presentation reads the sim state)"},
            "gym2_tyres": {"states": ["stacked", "scattered"], "note": "JI-7: scattered by a charge"},
            "gym2_hoist": {"states": ["hung", "landed"], "note": "JI-2: re-hung during each phase roar"},
            "gym2_mirror": {"states": ["intact", "cracked", "shattered"],
                            "note": "JI-5: intact is the gym kit's gym_mirror_bay; P2 cracked, P3 shattered"},
            "gym2_bench": {"states": ["intact", "broken"], "note": "JI-4: intact is the gym kit's gym_bench"},
            "gym2_bag": {"states": ["hanging", "torn"],
                         "note": "JI-3: hanging and swinging are the aftermath kit's aft_heavy_bag frames"},
            "gym2_vent": {"states": ["intact", "torn"],
                          "note": "JI-11: intact holds a hero through one flush; that flush tears it (no re-arm)"},
        },
        "usage_rules": {
            "R1_gym2_arena": "the zone 9 boss arena v2 only: gameplay pieces stand on the walking line with "
                             "their surface_row on the sim surface height (locker 64, tyre stack 32, catwalk 104, "
                             "gallery 144, jib 208, running track 224); decor stands on the floor back line; the "
                             "mural, the mirror states and the louvres are backwall decals; no piece emits light "
                             "(the magenta tube stays the gym kit's accent fluoro).",
            "R2_gym2_upper": "the wall above the roof girder line is brick up to the cornice under the roof slab "
                             "(two rows of ceiling fill); the roof truss spans wall to wall under the cornice; the "
                             "duct hangs from the truss on hanger rods and ends on the left wall; the post rises "
                             "from the gallery deck to the roof girder and carries the track's right end; the "
                             "track also hangs on rods from the roof girder.",
        },
    }


def manifest(name: str, canvas: list) -> dict:
    stem = ATLASES[name]["stem"]
    return {
        "schema_version": 1,
        "id": f"{name}_v1",
        "type": "decor_atlas",
        "source_path": f"assets/source/props/floor01/{stem}.ase",
        "grid_source": f"assets/source/props/floor01/{stem}.grid.json",
        "output_atlas": f"generated/art/{name}.png",
        "output_metadata": f"generated/art/{name}.json",
        "palette_id": "floor01-catacomb-v2",
        "frame_size": canvas,
        "pivot": [0, 0],
        "animation_tags": [],
        "required_alpha": True,
        "kit_contract": "assets/source/terrain/floor01/floor01_gym2_kit.json",
        "owner": OWNER,
        "tool_version": "LibreSprite=1.3 / Aseprite-compatible",
        "license": "Original repo-specific environment art; no standalone asset reuse license; no game/asset-pack "
                   "distribution rights",
        "review_status": "prototype_fixture_unapproved",
        "provenance": {
            "origin": "Original pixel-grid-v1 pieces for the zone 9 boss arena v2 (JUI2-DESIGN on the ENV-01 and gym "
                      "kits); rule-based shapes and ramps, nothing cropped, traced or resampled from concept art; "
                      "the mirror states start from the gym kit's own mirror bay and the broken bench from its "
                      "bench; no text, logos or likenesses (the mural figure has no face and no lettering)",
            "generator": "Deterministic authoring script scripts/author_gym2.py written by an AI agent (designed by "
                         "Claude Opus); no image-model raster output",
            "generated_art": True,
            "input_reference_ids": [
                "floor01-catacomb-kit/env-kit-v2 (owner-approved ENV-01 kit, 2026-11-16)",
                "floor01_gym kit (AREA-GYM-01, assets/source/terrain/floor01/floor01_gym_kit.json)",
                "the Floor 01 gym standalone panorama (owner-selected 2026-11-17; mood reference only)",
            ],
        },
    }


def write() -> dict:
    out = {}
    for name, spec in ATLASES.items():
        grid, rects = build(name)
        path = SRC / f"{spec['stem']}.grid.json"
        path.write_text(json.dumps(grid, indent=1) + "\n", encoding="utf-8")
        subprocess.run([sys.executable, str(ROOT / "scripts" / "pixel_grid_to_ase.py"), "build", str(path),
                        str(SRC / f"{spec['stem']}.ase")], check=True)
        print(f"{name}: {grid['canvas']} {len(grid['palette'])} colours")
        out[name] = {"rects": rects, "canvas": grid["canvas"], "colours": len(grid["palette"])}
        (MANIFESTS / f"{name}.json").write_text(json.dumps(manifest(name, grid["canvas"]), indent=1) + "\n",
                                                encoding="utf-8")
    CONTRACT.write_text(json.dumps(contract(out), indent=1) + "\n", encoding="utf-8")
    return out


def sheet(out_dir: Path) -> None:
    from PIL import Image
    out_dir.mkdir(parents=True, exist_ok=True)
    for name, spec in ATLASES.items():
        grid, _ = build(name)
        pal = {p["key"]: tuple(int(p["rgba"][i:i + 2], 16) for i in (1, 3, 5)) for p in grid["palette"]}
        rows = grid["frames"][0]["cels"]["main"]
        img = Image.new("RGBA", (len(rows[0]), len(rows)), (40, 36, 48, 255))
        for y, row in enumerate(rows):
            for x, ch in enumerate(row):
                if ch != ".":
                    img.putpixel((x, y), pal[ch] + (255,))
        img.resize((img.width * 4, img.height * 4), Image.NEAREST).save(out_dir / f"{spec['stem']}_4x.png")


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "sheet":
        sheet(Path(sys.argv[2]))
    else:
        write()
