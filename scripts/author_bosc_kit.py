#!/usr/bin/env python3
"""Authoring record for BOSC-ART: the finished kit of the Ball of Swine's 960 px arena (room 18, ``bos``).

Pixel route C, execution step (``docs/07-agents/pixel-art-pipeline.md``): the design step (BOSC-D, Claude Opus) drew the
two hero keys (the gate panel and the outer support, ``scripts/author_bosc_keys.py``) and wrote the frame list of
``docs/01-design/floor-01-bos-c-arena.md`` section 12.2. This script executes that list, deterministically, from the keys:
every piece is rules (shapes, ramps, a hash noise, integer shifts and row drops of a key), nothing is traced or resampled,
and no design decision is taken here. The pieces share one atlas (canvas 192 x 216, every piece top-left aligned, the
bottom row of a standing piece is its contact row):

    gate         bosc_gate_panel (key) / _shake (2) / _impact / _dust (4) / bosc_gate_housing
    devices      bosc_latch_arm (idle) / _struck, bosc_floor_lever (idle) / _pulled
    support      bosc_support_intact (key, BOSC-Q16 re-pin) / _damaged / _topple (2) / _broken
    reliefs      bosc_relief_step (L1, L3), bosc_relief_ledge (L2, L4), bosc_stairwell (L0)
    effects      bosc_roll_dust (4), bosc_edge_arrow (on, off)

Palette: ``floor01-catacomb-v2`` ramps only, and of those ``stone_cold``, ``iron``, ``brass``, ``wood``, ``stone``, ``mortar``
and ``lichen`` (no new colour; no SWINE-01 or TUSK-01 colour). Light from the upper left. No text, faces, symbols or spikes.

    python3 scripts/author_bosc_kit.py            # grid + .ase + manifest, key pins
    python3 scripts/author_bosc_kit.py keys       # the key pins only
    python3 scripts/author_bosc_kit.py measure    # the measurements
    python3 scripts/author_bosc_kit.py contract   # write the kit contract (atlas, pieces, bos_wide placements)
    python3 scripts/author_bosc_kit.py evidence   # docs/evidence/bosc-art: the sheets, measurements.txt, SHA256SUMS
"""
from __future__ import annotations

import hashlib
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import piece_layout_fields as plf  # noqa: E402  (ENVR-01: the layout fields of every contract piece)

import author_bosc_keys as keys  # noqa: E402  (the two BOSC-D keys, BOSC-Q16 re-pinned)
import author_floor01_kit as kit  # noqa: E402  (kit palette ramps and the grid writer)
from author_bosart import Pix  # noqa: E402  (the same (ramp, index) canvas as the BOS-ART weight)

RAMPS = kit.RAMPS
SRC = ROOT / "assets/source/props/floor01"
STEM = "bosc_kit"
ATLAS = "floor01_bosc_kit"
CANVAS = (192, 216)
ALLOWED_RAMPS = ("stone_cold", "iron", "brass", "wood", "stone", "mortar", "lichen")
CONTRACT = ROOT / "assets/source/terrain/floor01/floor01_bos_kit.json"
TICK_MS = 1000.0 / 60.0

GATE_W, GATE_H, SHOE = keys.GATE_W, keys.GATE_H, keys.SHOE
SUP_W, SUP_H = keys.SUP_W, keys.SUP_H


def rnd(*key) -> float:
    h = hashlib.sha256("|".join(map(str, ("bosckit",) + key)).encode()).digest()
    return h[0] / 255.0


def copy(src: Pix) -> Pix:
    out = Pix(src.w, src.h)
    out.px = [list(row) for row in src.px]
    return out


def shifted(src: Pix, dx: int = 0, dy: int = 0) -> Pix:
    out = Pix(src.w, src.h)
    for y in range(src.h):
        for x in range(src.w):
            p = src.px[y][x]
            if p is not None and 0 <= x + dx < src.w and 0 <= y + dy < src.h:
                out.px[y + dy][x + dx] = p
    return out


def step_ramp(p, delta: int):
    """The same pixel one ramp step lighter (+) or darker (-)."""
    ramp, v = p
    return (ramp, max(0, min(len(RAMPS[ramp]) - 1, v + delta)))


# ------------------------------------------------------------------------------------------------ the gate
def gate_shake(direction: int) -> Pix:
    """Warning: the key offset 1 px left (-1) or right (+1); the shoe's lit arris dimmed one step."""
    c = copy(keys.gate_panel())
    top = GATE_H - SHOE
    for x in range(GATE_W):
        p = c.px[top][x]
        if p is not None:
            c.px[top][x] = step_ramp(p, -1)
    return shifted(c, dx=direction)


def gate_impact() -> Pix:
    """The hit: the shoe's bottom 3 rows brightened one step; two 1 px chips knocked out of each stile's outer column
    (the column is the sim's 32 px, so the splinters are chips of the panel, not pixels outside it)."""
    c = copy(keys.gate_panel())
    for y in range(GATE_H - 3, GATE_H):
        for x in range(GATE_W):
            p = c.px[y][x]
            if p is not None:
                c.px[y][x] = step_ramp(p, 1)
    for (x, y) in ((0, 118), (0, 131), (31, 124), (31, 137)):
        c.px[y][x] = None
        inner = 1 if x == 0 else 30
        c.px[y][inner] = step_ramp(c.px[y][inner], 1) if c.px[y][inner] else None   # the fresh wood glints
    return c


def _puff(w: int, h: int, width: int, height: int, density: float, tag: str, anchor: str,
          warm: bool = False) -> Pix:
    """A low, hash-noise dust puff on the bottom row: a half ellipse of ``width`` x ``height`` px, ``density`` filled."""
    c = Pix(w, h)
    cx = (w - 1) / 2 if anchor == "centre" else (w - 1 - width / 2)
    for y in range(h - height, h):
        for x in range(w):
            dx = (x + 0.5 - cx) / (width / 2)
            dy = (y + 0.5 - (h - 0.5)) / height
            d = dx * dx + dy * dy
            if d > 1.0:
                continue
            if rnd(tag, x, y) > density * (1.15 - d):
                continue
            lit = (x + 0.5 - cx) < 0 and (y + 0.5 - (h - height)) < height * 0.55
            if warm:
                ramp, v = ("stone", 4 + int(rnd(tag, "v", x, y) * 2) + (1 if lit else 0))
            else:
                ramp, v = (("stone", 4 + (1 if lit else 0)) if rnd(tag, "m", x, y) > 0.45
                           else ("mortar", 5 if lit else 4))
            c.put(x, y, ramp, v)
    return c


def gate_dust(frame: int) -> Pix:
    """48 x 16: the Warning trickle from the housing (falling specks) and the landing puff at 64 (a spreading, thinning
    cloud on the bottom row): mortar and stone greys, 2 ticks per frame."""
    width = (10, 26, 40, 46)[frame]
    height = (5, 7, 6, 4)[frame]
    density = (0.95, 0.8, 0.55, 0.3)[frame]
    c = _puff(48, 16, width, height, density, f"gdust{frame}", "centre")
    for k, x in enumerate((19, 24, 29)):                           # the housing's trickle falling to the puff
        y = (1 + 3 * frame + 2 * k) % 9
        if frame < 3:
            c.put(x, y, "stone", 5)
            c.put(x, y + 1, "stone", 4)
    return c


def gate_housing() -> Pix:
    """192 x 32 (x 384..576, 192..224 px over the floor, flush with the ceiling): a heavy timber beam banded in iron with an
    open 32 px slot for the gate's column (the panel shows through it) and an iron guide either side of the slot."""
    c = Pix(192, 32)
    slot0, slot1 = 80, 112                                         # the column, 464..496 in room px
    for y in range(32):
        for x in range(192):
            if slot0 <= x < slot1:
                continue
            v = 3
            if y == 0:
                v = 5                                              # the lit top arris
            elif y == 1:
                v = 4
            elif y >= 27:
                v = 1                                              # the underside falls into shade
            elif y >= 24:
                v = 2
            if x % 24 == 23:
                v = 1                                              # plank seams
            g = rnd("hgrain", x // 2, y // 3)
            if 2 <= v <= 3 and g > 0.84:
                v -= 1
            elif 2 <= v <= 3 and g < 0.05:
                v += 1
            c.put(x, y, "wood", v)
    for x in range(192):                                           # the bottom row: the beam's darkest edge
        if not (slot0 <= x < slot1):
            c.put(x, 31, "wood", 0)
    for (x0, x1) in ((6, 14), (66, 74), (118, 126), (178, 186)):   # iron straps
        for y in range(32):
            for x in range(x0, x1 + 1):
                v = 4 if x == x0 else (2 if x < x1 else 1)
                if y < 2:
                    v = 4
                if y >= 28:
                    v = 1
                c.put(x, y, "stone_cold", v)
        for y in (6, 24):
            c.put(x0 + 3, y, "brass", 5)
            c.put(x0 + 4, y, "iron", 3)
    for gx0, shades in ((slot0 - 5, (4, 3, 2, 2, 1)), (slot1, (1, 2, 2, 3, 3))):   # iron guides flush with the slot edge
        for y in range(32):
            for k, v in enumerate(shades):
                c.put(gx0 + k, y, "stone_cold", v)
        for y in (3, 15, 27):
            c.put(gx0 + 2, y, "brass", 4)
        for k in range(5):
            c.put(gx0 + k, 31, "stone_cold", 0)
    # The corners are chamfered: no flat greybox, and the rect holds transparency.
    for (x, y) in ((0, 0), (1, 0), (0, 1), (191, 0), (190, 0), (191, 1)):
        c.px[y][x] = None
    return c


# ---------------------------------------------------------------------------------------------- the devices
LATCH_W, LATCH_H = 80, 24


def latch_arm(struck: bool) -> Pix:
    """80 x 24 (x 384..464, 168..192 px over the floor): a bracket plate bolted under the housing at the gate end (right),
    a timber arm hinged on a brass pin there with an iron cap at the outer end (left). Struck: the outer end tips 4 px down."""
    base = Pix(LATCH_W, LATCH_H)
    for y in range(0, 6):                                          # the bracket plate under the housing
        for x in range(60, 80):
            v = 4 if y == 0 else (3 if x < 64 else (2 if y < 5 else 1))
            base.put(x, y, "stone_cold", v)
    for x in range(62, 79):
        base.put(x, 5, "stone_cold", 0)
    for y in range(8, 16):                                         # the timber arm, 8 px deep
        for x in range(2, 76):
            v = 3
            if y == 8:
                v = 5
            elif y == 9:
                v = 4
            elif y >= 14:
                v = 1 if y == 14 else 0
            g = rnd("latch", x // 2, y)
            if 2 <= v <= 3 and g > 0.85:
                v -= 1
            base.put(x, y, "wood", v)
    for y in range(7, 17):                                         # the iron cap on the outer end
        for x in range(0, 6):
            v = (4, 3, 2, 2, 1, 1)[x]
            base.put(x, y, "stone_cold", v if y not in (7, 16) else 1)
    base.put(2, 11, "brass", 4)
    for y in range(5, 15):                                         # the hinge: an iron strap from the plate to the pin
        base.put(68, y, "stone_cold", 3)
        base.put(69, y, "stone_cold", 4)
        base.put(70, y, "stone_cold", 3)
        base.put(71, y, "stone_cold", 2)
    base.put(70, 11, "brass", 5)
    base.put(71, 11, "brass", 3)
    if not struck:
        return base
    out = Pix(LATCH_W, LATCH_H)
    for y in range(LATCH_H):
        for x in range(LATCH_W):
            p = base.px[y][x]
            if p is None:
                continue
            if y < 6 and x >= 60:                                   # the bracket stays on the housing
                out.px[y][x] = p
                continue
            dy = round(4 * max(0, 70 - x) / 70)                    # the hinge at x 70: 0 px there, 4 px at the outer end
            if 0 <= y + dy < LATCH_H:
                out.px[y + dy][x] = p
    return out


LEVER_W, LEVER_H = 16, 40
LEVER_PIVOT = (12, 34)
LEVER_LEN = 24


def floor_lever(pulled: bool) -> Pix:
    """16 x 40 (x 880..896, 8..40 px over the floor): a wooden handle in an iron socket. Idle leans 6 degrees away from the
    gate (right); pulled leans 30 degrees toward the gate (left)."""
    import math
    c = Pix(LEVER_W, LEVER_H)
    ang = math.radians(-30 if pulled else 6)
    px0, py0 = LEVER_PIVOT
    for i in range(LEVER_LEN * 4 + 1):
        t = i / 4
        cx = px0 + t * math.sin(ang)
        cy = py0 - t * math.cos(ang)
        half = 1.5 if t < LEVER_LEN * 0.55 else 1.0
        for dx in range(-2, 3):
            x = round(cx + dx)
            if abs(x + 0.5 - (cx + 0.5)) <= half + 0.01:
                v = 4 if dx < 0 else (3 if dx == 0 else 2)
                if t > LEVER_LEN - 2:
                    v += 1                                          # the worn grip
                c.put(x, round(cy), "wood", v)
    # The iron socket, 16 x 8, rows 32..39: a collar around the handle's foot, bolted to a stone block.
    for y in range(32, 40):
        r = y - 32
        inset = 2 if r == 0 else (1 if r == 1 else 0)
        for x in range(inset, LEVER_W - inset):
            v = 4 if r == 0 else (3 if r < 4 else 1)
            if x >= LEVER_W - 3:
                v = max(0, v - 1)
            c.put(x, y, "stone_cold", v)
    for x in range(LEVER_W):
        c.put(x, 39, "stone_cold", 0)                               # the contact row
    c.put(3, 35, "brass", 4)
    c.put(3, 36, "stone_cold", 0)
    c.put(LEVER_PIVOT[0], 33, "brass", 5)                           # the pivot bolt
    return c


# ---------------------------------------------------------------------------------------------- the support
def support_broken() -> Pix:
    """24 x 216: the footing and the bottom 20 px stump with splintered ends; the rest of the column is empty (the post
    is lost in the niche's dark)."""
    full = keys.support_intact()
    c = Pix(SUP_W, SUP_H)
    top = SUP_H - 20                                               # rows 196..215: the footing (12) and 8 px of post
    for y in range(top, SUP_H):
        c.px[y] = list(full.px[y])
    for x in range(6, 18):                                         # splintered ends: a ragged top edge on the stump
        depth = int(rnd("splinter", x) * 5)
        for y in range(top, top + depth):
            c.px[y][x] = None
        if depth and c.px[top + depth][x]:
            c.px[top + depth][x] = step_ramp(c.px[top + depth][x], 2)    # the bright fresh break
    for x in (7, 11, 15):                                          # two long splinters standing up
        c.put(x, top - 2 - int(rnd("spl", x) * 3), "wood", 4)
        c.put(x, top - 1, "wood", 3)
    return c


def support_topple(frame: int) -> Pix:
    """48 x 216, pivot (24, 216) = the footing's bottom-left: the upper post snaps at the rot and tips back, left, into the
    dark niche. Frame 0: the snap, the upper post lifted 3 px and sheared 9 px left at its top. Frame 1: the same integer
    shear and crop, further over (36 px at the top, lifted 6 px) and one ramp step darker; every source row is drawn once
    (no row is dropped or repeated). The stump and the footing stay."""
    full = keys.support_damaged()
    c = Pix(48, SUP_H)
    off = 24
    stump = SUP_H - 20
    for y in range(stump, SUP_H):                                  # footing and stump stay (right half)
        for x in range(SUP_W):
            if full.px[y][x] is not None:
                c.px[y][x + off] = full.px[y][x]
    broken = support_broken()
    for y in range(stump - 4, stump):
        for x in range(SUP_W):
            if broken.px[y][x] is not None:
                c.px[y][x + off] = broken.px[y][x]
    upper_rows = list(range(0, stump))
    if frame == 0:
        for y in upper_rows:
            dx = -round(9 * (stump - y) / stump)
            ny = y - 3
            for x in range(SUP_W):
                p = full.px[y][x]
                if p is not None and 0 <= ny < SUP_H and 0 <= x + off + dx < 48:
                    c.px[ny][x + off + dx] = p
    else:                                                          # frame 1: the same shear and crop, further over and lifted
        for y in upper_rows:
            dx = -round(36 * (stump - y) / stump)                  # the top swings 36 px left (cropped at the canvas edge)
            ny = y - 6
            for x in range(SUP_W):
                p = full.px[y][x]
                if p is not None and 0 <= ny < SUP_H and 0 <= x + off + dx < 48:
                    c.px[ny][x + off + dx] = step_ramp(p, -1)      # one ramp step darker: it falls into the niche's dark
    return c


# ---------------------------------------------------------------------------------------------- the reliefs
def relief_step() -> Pix:
    """28 x 8 (L1, L3; mirrored for L3): a worn stone step on the kit's `stone` ramp."""
    c = Pix(28, 8)
    for y in range(8):
        inset = 2 if y == 0 else (1 if y == 1 else 0)
        for x in range(inset, 28 - inset):
            v = 5
            if y == 0:
                v = 7
            elif y == 1:
                v = 6
            elif y >= 6:
                v = 3
            elif y >= 4:
                v = 4
            if x < 2:
                v += 1
            if x >= 26:
                v -= 2
            if rnd("step", x // 3, y // 2) > 0.85:
                v -= 1
            c.put(x, y, "stone", v)
        c.put(inset, y, "stone", 6 if y < 6 else 3)
        c.put(27 - inset, y, "stone", 2)
    for x in range(28):
        c.put(x, 7, "mortar", 1)                                    # the contact row
    for x in range(1, 27):
        c.put(x, 4, "mortar", 3)                                    # the tread's mortar line
    for x in (9, 19):
        for y in range(5, 7):
            c.put(x, y, "mortar", 3)
    c.put(13, 1, "stone", 4)                                        # a chip worn in the tread
    c.put(14, 1, "stone", 4)
    return c


def relief_ledge() -> Pix:
    """56 x 16 (L2, L4): an arch-top ledge on the lintel: a `stone_cold` cap row, a `stone` body, mortar joints."""
    c = Pix(56, 16)
    for y in range(16):
        inset = 2 if y == 0 else (1 if y == 1 else 0)
        for x in range(inset, 56 - inset):
            if y <= 2:
                v = (4, 4, 3)[y]
                ramp = "stone_cold"
                if x >= 54:
                    v -= 1
            else:
                ramp = "stone"
                v = 5
                if y >= 12:
                    v = 2
                elif y >= 9:
                    v = 4
                if x < 2:
                    v += 1
                if x >= 54:
                    v -= 2
                if rnd("ledge", x // 3, y // 3) > 0.86:
                    v -= 1
            c.put(x, y, ramp, v)
    for x in range(56):
        c.put(x, 15, "mortar", 1)                                   # the underside / contact row
    for x in range(1, 55):
        c.put(x, 8, "mortar", 3)                                    # a mortar course
    for (x, y0) in ((10, 3), (27, 3), (44, 3), (18, 9), (36, 9)):
        for y in range(y0 + (1 if y0 == 3 else 0), y0 + 5 if y0 == 3 else 15):
            c.put(x, y, "mortar", 3)                                # staggered vertical joints
    for (x, y) in ((5, 5), (6, 5), (33, 11), (49, 6)):
        c.put(x, y, "lichen", 1)
    return c


STAIR_W, STAIR_H = 32, 124


def stairwell() -> Pix:
    """32 x 124 (L0, 928..960): a stair going down behind the right wall. A doorway of cool stone (jambs, lintel) with the
    threshold on the contact row, and, through it, the flight seen from the threshold: the first tread is the threshold's
    own lit slab at the bottom; each tread beyond it sits higher on the screen (farther and lower in the dark), narrower,
    darker and thinner, separated by a black drop line, until the last treads fall into black."""
    c = Pix(STAIR_W, STAIR_H)
    for y in range(STAIR_H):                                       # the void behind the doorway
        for x in range(STAIR_W):
            c.put(x, y, "mortar", 0)
    # tread heights from the threshold up (the 1 px black drop line below each is part of its height)
    heights = (13, 11, 9, 8, 6, 5, 4, 3)
    lit = (4, 4, 3, 3, 2, 2, 1, 1)
    y_bottom = STAIR_H - 6                                          # the row above the threshold slab
    for i, h in enumerate(heights):
        top = y_bottom - h + 1
        inset = 3 + i                                               # the flight narrows with depth
        for y in range(top, y_bottom + 1):
            r = y - top
            for x in range(inset, STAIR_W - inset):
                v = lit[i] if r < 3 else max(0, lit[i] - 2)         # the lit tread top, then its shaded front
                if x < inset + 2:
                    v = min(4, v + 1)                              # the left edge catches the light
                if y == y_bottom:
                    v = 0                                          # the black drop line under the tread
                if rnd("stair", i, x // 2, y) > 0.9:
                    v = max(0, v - 1)
                c.put(x, y, "stone_cold", v)
        y_bottom = top - 1
    # doorway: jambs 3 px, a lintel 6 px, the threshold slab on the contact row
    for y in range(STAIR_H):
        for x, v in ((0, 3), (1, 4), (2, 2), (29, 1), (30, 3), (31, 1)):
            c.put(x, y, "stone_cold", v)
        if y % 17 == 9:
            for x in (0, 1, 2, 29, 30, 31):
                c.put(x, y, "mortar", 3)                           # the jambs' coursing
    for y in range(0, 6):
        for x in range(STAIR_W):
            c.put(x, y, "stone_cold", (4, 4, 3, 2, 1, 0)[y])
    for y in range(STAIR_H - 5, STAIR_H):                          # the threshold slab, lit on its edge
        for x in range(STAIR_W):
            c.put(x, y, "stone_cold", (4, 3, 3, 2, 1)[y - (STAIR_H - 5)] if x < 29 else 0)
    for x in range(STAIR_W):
        c.put(x, STAIR_H - 1, "mortar", 1)                         # the contact row
    c.px[0][0] = None                                              # chamfered corners: no flat greybox
    c.px[0][STAIR_W - 1] = None
    return c


# ---------------------------------------------------------------------------------------------- the effects
def roll_dust(frame: int) -> Pix:
    """32 x 16: a low dust trail behind the rolling Ball (it sits against the right edge: the Ball is to its right when it
    faces right; the presenter mirrors it), spawned every 8 ticks, 2 ticks per frame."""
    width = (12, 20, 28, 32)[frame]
    height = (4, 6, 7, 6)[frame]
    density = (0.95, 0.8, 0.55, 0.3)[frame]
    c = _puff(32, 16, width, height, density, f"rdust{frame}", "right", warm=True)
    return c


def edge_arrow(on: bool) -> Pix:
    """16 x 24: the extra-cue chevron of the spec's 4.3, plain `brass`, pointing right (the presenter mirrors it for the left
    edge); blinks every 8 ticks: `on` bright, `off` dimmed two ramp steps (never empty)."""
    c = Pix(16, 24)
    d = 0 if on else -2
    for i in range(10):                                            # two bars forming a '>' chevron, 3 px thick
        for t in range(3):
            y_up = 2 + i + 0
            y_dn = 21 - i
            x = 2 + i + t
            if x < 16:
                v = 5 - t if t < 2 else 3
                c.put(x, y_up, "brass", max(0, v + d))
                c.put(x, y_dn, "brass", max(0, v + d - 1))
    return c


# --------------------------------------------------------------------------------------------- the frame table
# (id, builder, frame ticks or None) in atlas order. A piece with several frames is one id with an animation tag.
def _frames() -> list[tuple[str, str, Pix, int]]:
    """(piece id, tag or "", pixels, hold in sim ticks) for every atlas frame, in order."""
    out: list[tuple[str, str, Pix, int]] = []

    def add(pid, tag, pix, ticks=6):
        out.append((pid, tag, pix, ticks))

    add("bosc_gate_panel", "", keys.gate_panel())
    add("bosc_gate_shake", "gate_shake", gate_shake(-1), 6)
    add("bosc_gate_shake", "gate_shake", gate_shake(+1), 6)
    add("bosc_gate_impact", "", gate_impact(), 6)
    for f in range(4):
        add("bosc_gate_dust", "gate_dust", gate_dust(f), 2)
    add("bosc_gate_housing", "", gate_housing())
    add("bosc_latch_arm", "", latch_arm(False))
    add("bosc_latch_arm_struck", "", latch_arm(True))
    add("bosc_floor_lever", "", floor_lever(False))
    add("bosc_floor_lever_pulled", "", floor_lever(True))
    add("bosc_support_intact", "", keys.support_intact())
    add("bosc_support_damaged", "", keys.support_damaged())
    add("bosc_support_topple", "support_topple", support_topple(0), 4)
    add("bosc_support_topple", "support_topple", support_topple(1), 4)
    add("bosc_support_broken", "", support_broken())
    add("bosc_relief_step", "", relief_step())
    add("bosc_relief_ledge", "", relief_ledge())
    add("bosc_stairwell", "", stairwell())
    for f in range(4):
        add("bosc_roll_dust", "roll_dust", roll_dust(f), 2)
    add("bosc_edge_arrow", "edge_arrow", edge_arrow(True), 8)
    add("bosc_edge_arrow", "edge_arrow", edge_arrow(False), 8)
    return out


FRAMES = _frames()
# The piece sizes the spec fixes (section 12.2), exact.
SIZES = {
    "bosc_gate_panel": (32, 160), "bosc_gate_shake": (32, 160), "bosc_gate_impact": (32, 160),
    "bosc_gate_dust": (48, 16), "bosc_gate_housing": (192, 32), "bosc_latch_arm": (80, 24),
    "bosc_latch_arm_struck": (80, 24), "bosc_floor_lever": (16, 40), "bosc_floor_lever_pulled": (16, 40),
    "bosc_support_intact": (24, 216), "bosc_support_damaged": (24, 216), "bosc_support_topple": (48, 216),
    "bosc_support_broken": (24, 216), "bosc_relief_step": (28, 8), "bosc_relief_ledge": (56, 16),
    "bosc_stairwell": (32, 124), "bosc_roll_dust": (32, 16), "bosc_edge_arrow": (16, 24),
}


def _framed(img: Pix) -> Pix:
    out = Pix(*CANVAS)
    for y in range(img.h):
        for x in range(img.w):
            out.px[y][x] = img.px[y][x]
    return out


def key_sha() -> dict:
    """The pins: SHA-256 of every frame's pixel list, in atlas order, `piece#frame`."""
    seen: dict[str, int] = {}
    out = {}
    for pid, _, pix, _ in FRAMES:
        k = seen.get(pid, 0)
        seen[pid] = k + 1
        out[f"{pid}#{k}"] = hashlib.sha256(json.dumps(pix.px).encode()).hexdigest()
    return out


def tags() -> list[dict]:
    spans: dict[str, list[int]] = {}
    for i, (_, tag, _, _) in enumerate(FRAMES):
        if tag:
            spans.setdefault(tag, [i, i])[1] = i
    return [{"name": n, "from": a, "to": b, "direction": "forward"} for n, (a, b) in spans.items()]


def durations() -> list[int]:
    return [round(t * TICK_MS) for (_, _, _, t) in FRAMES]


def grid() -> dict:
    return kit.grid_from([_framed(p) for _, _, p, _ in FRAMES], layer_names=["main"], durations=durations(),
                         tags=tags(), pivot=(0, 0))


def write() -> None:
    g = grid()
    path = SRC / f"{STEM}.grid.json"
    path.write_text(json.dumps(g, indent=1) + "\n", encoding="utf-8")
    subprocess.run([sys.executable, str(ROOT / "scripts" / "pixel_grid_to_ase.py"), "build", str(path),
                    str(SRC / f"{STEM}.ase")], check=True)
    manifest = {
        "schema_version": 1,
        "id": "floor01_bosc_kit_v1",
        "type": "decor_atlas",
        "source_path": f"assets/source/props/floor01/{STEM}.ase",
        "grid_source": f"assets/source/props/floor01/{STEM}.grid.json",
        "output_atlas": f"generated/art/{ATLAS}.png",
        "output_metadata": f"generated/art/{ATLAS}.json",
        "palette_id": "floor01-catacomb-v2",
        "frame_size": list(CANVAS),
        "pivot": [0, 0],
        "animation_tags": [t["name"] for t in tags()],
        "required_alpha": True,
        "kit_contract": "assets/source/terrain/floor01/floor01_bos_kit.json",
        "owner": "AI-authored environment pixel art (BOSC-ART, route C execution by Claude Sonnet from the BOSC-D keys "
                 "drawn and gated by Claude Opus; independent art review by Claude Opus pending)",
        "tool_version": "LibreSprite=1.3 / Aseprite-compatible",
        "license": "Original repo-specific environment art; no standalone asset reuse license; "
                   "no game/asset-pack distribution rights",
        "review_status": "prototype_fixture_unapproved",
        "provenance": {
            "origin": "The finished kit of the Ball of Swine's 960 px arena (BOSC-ART): the drop gate's states, housing, "
                      "dust, latch arms and floor lever, the outer support's states, the reliefs, the stairwell, the "
                      "roll dust and the edge arrow; cool iron, timber, brass, stone; nothing cropped, traced or "
                      "resampled from concept art; no text, logos, brands, faces or likenesses",
            "generator": "Deterministic authoring script scripts/author_bosc_kit.py written by an AI agent (route C: "
                         "keys by Claude Opus, frames executed by Claude Sonnet); no image-model raster output",
            "generated_art": True,
            "publication_scope": "ART-PUBLICATION-ALL-V1 (owner-reported; docs/04-production/rights-and-release.md)",
            "input_reference_ids": [
                "floor01-catacomb-kit/env-kit-v2 (owner-approved ENV-01 kit, 2026-11-16)",
                "floor-01-ball-of-swine-arena-concept (mood reference only; no pixel cropped, traced or resampled)",
                "docs/01-design/floor-01-bos-c-arena.md section 12 (BOSC-D spec and keys)",
            ],
        },
    }
    (ROOT / f"assets/manifests/floor01_{STEM}.json").write_text(json.dumps(manifest, indent=1) + "\n",
                                                               encoding="utf-8")
    print(f"{STEM}: {len(FRAMES)} frames, {len(set(p for p, *_ in FRAMES))} pieces, {g['canvas']}, "
          f"{len(g['palette'])} colours")


# --------------------------------------------------------------------------------------------------- the contract
FLOOR_WIDE = 520          # the 960 room's walking line (layout y): the 640 room's 420 plus the +100 of the spec's 2.1
ROOM_W, ROOM_H = 960, 600
CEILING = 224             # px over the floor (the sim ceiling)
PIECE_LAYER = {"bosc_gate_panel": "structure", "bosc_gate_shake": "structure", "bosc_gate_impact": "structure",
               "bosc_gate_housing": "structure", "bosc_relief_ledge": "structure"}   # every other piece is `prop` (L1/L3 steps draw over the copper run)
ANCHORS = {"bosc_support_topple": ([24, 216], "pivot: the footing's bottom-left (the piece is placed 24 px left of the support)")}


def atlas_rows() -> list[dict]:
    """Per atlas frame: piece id, tag, frame index within the piece, rect [x, y, w, h], hold ticks and duration (ms)."""
    seen: dict[str, int] = {}
    rows = []
    for i, (pid, tag, _, ticks) in enumerate(FRAMES):
        k = seen.get(pid, 0)
        seen[pid] = k + 1
        w, h = SIZES[pid]
        rows.append({"piece": pid, "tag": tag, "frame": k, "rect": [i * CANVAS[0], 0, w, h], "ticks": ticks,
                     "duration_ms": durations()[i], "atlas_frame": i})
    return rows


def piece_defs() -> list[dict]:
    rows = atlas_rows()
    defs = []
    for pid in SIZES:
        mine = [r for r in rows if r["piece"] == pid]
        layer = PIECE_LAYER.get(pid, "prop")
        anchor, anchor_name = ANCHORS.get(pid, ([0, 0], "top-left; the bottom row is the contact row"))
        d = {"id": pid, "atlas": ATLAS, "rect": mine[0]["rect"], "role": layer, "layer": layer, "collidable": False,
             "anchor": anchor, "anchor_name": anchor_name, "grid_snap": 1, "grammar": ["A"]}
        if len(mine) > 1:
            tag = next(t for t in tags() if t["name"] == mine[0]["tag"])
            d["animation"] = {"tag": tag, "frames": [{"frame": dict(zip("xywh", r["rect"])),
                                                     "duration": r["duration_ms"]} for r in mine]}
        defs.append(d)
    return defs


# BOSC-AD-TORCH: the torches stand on the lane-facing faces of the outer piers of each arch (the posts at cx 152 and cx 808),
# one tile under the lintel (lintel bottom 112 px over the floor, torch top 2 px under it): x 164 and 780 (16 px wide, the
# shaft faces at 164 and 796), y 410..466. That is 54 px above the ledges' standing boxes, 2 px above a hero's head
# on the floor, and clear of every ledge's box and of the floor lane.
TORCHES = ((164, 410), (780, 410))
TORCH_POOLS = ((60, 326), (676, 326))                 # torch_pool_a at the old offset (torch - 104, torch - 84)
TORCH_W, TORCH_H = 16, 56
HERO_H = 52
# The standing boxes of the reliefs (x0, x1, top over the floor): a hero stands from `top` to `top + HERO_H`.
STAND = {"L0": (928, 960, 0), "L1": (30, 58, 72), "L2": (96, 152, 152), "L3": (898, 926, 72), "L4": (808, 864, 152)}


def stand_box(name: str) -> tuple[int, int, int, int]:
    """(x0, y0, x1, y1) in room px (y down, half-open) of the space a hero occupies standing on relief `name`."""
    x0, x1, top = STAND[name]
    return x0, FLOOR_WIDE - top - HERO_H, x1, FLOOR_WIDE - top


def wide_dressing(bos_block: dict) -> dict:
    """The `bos_wide` room dressing of the 960 px arena (spec 12.2, 'Placements on the 960 room'): the BOS-ART left half
    keeps its x and moves +100 in y (walking line 520); the right arch moves to cx 808 and 856 with its lintel at 800..864;
    the torches stand on the lane-facing pier faces (BOSC-AD-TORCH); the right UV tube goes to (892, 362). The static
    pieces the BOSC-ART kit adds (the gate housing and the reliefs L0..L4) are NOT here: they have one owner,
    `bosc_presenter`, which supports mirroring. `remove_at` stays empty: the composer's pieces of the 960 room do not exist
    until BOSC-1 builds the room (it lists its own removals then)."""
    place = []
    for pl in bos_block["place"]:
        if pl["x"] >= 400 or pl["piece"] in ("torch_wall", "torch_pool_a"):
            continue                                               # re-specified below
        place.append({**pl, "y": pl["y"] + 100})
    for cx in (808, 856):
        for piece, dx, y in (("bos_post_base", 14, 404), ("bos_post_shaft", 12, 327), ("bos_post_cap", 14, 308)):
            place.append({"layer": "structure", "piece": piece, "x": cx - dx, "y": y + 100})
    for x in (792, 832):
        place.append({"layer": "structure", "piece": "bos_lintel", "x": x, "y": 296 + 100})
    for (x, y), (px, py) in zip(TORCHES, TORCH_POOLS):
        place.append({"layer": "prop", "piece": "torch_wall", "x": x, "y": y})
        place.append({"layer": "backwall_decal", "piece": "torch_pool_a", "x": px, "y": py})
    place.append({"layer": "prop", "piece": "gym_fluoro_accent", "x": 892, "y": 362})
    return {"remove": [], "remove_at": [], "backwall_fill": [], "place": place, "parallax": {},
            "note": "BOSC-ART placement data for the 960 px arena (walking line y 520). Presentation only; BOSC-1 builds the "
                    "room, lists the composer removals and applies this block. The kit's own pieces (gate, housing, "
                    "devices, support, reliefs, stairwell, dust, edge arrow) are driven from bosc_presenter, not placed here."}


def presenter_block() -> dict:
    """What BOSC-1 drives: the sim state to piece map with hold ticks, positions and mirror flags (room px, y down)."""
    rows = atlas_rows()

    def ticks(pid):
        return [r["ticks"] for r in rows if r["piece"] == pid]

    return {
        "coordinate_convention": "every x, y is the top-left of the piece's rect in room px (y down), mirrored pieces keep "
                                 "the same box; a piece with an `anchor` in the contract (bosc_support_topple, [24, 216]) "
                                 "lists its `pivot_room` too: top-left plus anchor",
        "room": {"width": ROOM_W, "height": ROOM_H, "walking_line_y": FLOOR_WIDE, "ceiling_y": FLOOR_WIDE - CEILING},
        "gate": {
            "column_x": 464, "panel_height": GATE_H, "clip_y": FLOOR_WIDE - CEILING,
            "bottom_over_floor": {"raised": 144, "down": 64},
            "panel_y": "walking_line_y - bottom - panel_height (the panel above clip_y is hidden by the housing)",
            "housing": {"piece": "bosc_gate_housing", "x": 384, "y": FLOOR_WIDE - CEILING, "z": "over the panel"},
            "states": {
                "Raised": {"piece": "bosc_gate_panel"},
                "Warning": {"piece": "bosc_gate_shake", "hold_ticks": ticks("bosc_gate_shake"), "loop": True,
                            "trickle": {"piece": "bosc_gate_dust", "x": 456, "y": FLOOR_WIDE - 192,
                                        "hold_ticks": ticks("bosc_gate_dust")[0]}},
                "Descending": {"piece": "bosc_gate_panel"},
                "Down": {"piece": "bosc_gate_panel", "landing_puff": {"piece": "bosc_gate_dust", "x": 456,
                                                                       "y": FLOOR_WIDE - 64 - 16,
                                                                       "hold_ticks": ticks("bosc_gate_dust")[0]}},
                "Ascending": {"piece": "bosc_gate_panel"},
            },
            "events": {"Hit": {"note": "the GateHit sim event (a swept hit), not a GateState: the gate is Descending or "
                                       "Ascending around it",
                               "piece": "bosc_gate_impact", "hold_ticks": 6}},
            "latch_arms": {"idle": "bosc_latch_arm", "struck": "bosc_latch_arm_struck", "y": FLOOR_WIDE - 192,
                           "left": {"x": 384, "mirror_x": False}, "right": {"x": 496, "mirror_x": True},
                           "struck_hold_ticks": 12, "struck_hold_ticks_id": "BOSC-AD-STRUCK"},
        },
        "floor_lever": {"idle": "bosc_floor_lever", "pulled": "bosc_floor_lever_pulled", "x": 880, "y": FLOOR_WIDE - 40},
        "support": {
            "x": 60, "y": FLOOR_WIDE - SUP_H,
            "states": {"Intact": "bosc_support_intact", "Damaged": "bosc_support_damaged", "Broken": "bosc_support_broken"},
            "topple": {"piece": "bosc_support_topple", "x": 36, "y": FLOOR_WIDE - SUP_H, "pivot_room": [60, FLOOR_WIDE],
                       "hold_ticks": ticks("bosc_support_topple"), "then": "Broken"},
            "tie": {"piece": "bos_chain_h", "from_x": 72, "to_x": 168, "rows_over_floor": [206, 214],
                    "clears_relief_head_px": 204},
        },
        "reliefs": {"L1": {"piece": "bosc_relief_step", "x": 30, "y": FLOOR_WIDE - 72, "mirror_x": False,
                           "z": "over the `prop` layer (in front of the BOS-ART copper run at x 32)"},
                    "L2": {"piece": "bosc_relief_ledge", "x": 96, "y": FLOOR_WIDE - 152, "mirror_x": False},
                    "L3": {"piece": "bosc_relief_step", "x": 898, "y": FLOOR_WIDE - 72, "mirror_x": True,
                           "z": "over the `prop` layer"},
                    "L4": {"piece": "bosc_relief_ledge", "x": 808, "y": FLOOR_WIDE - 152, "mirror_x": True}},
        "stairwell": {"piece": "bosc_stairwell", "x": 928, "y": FLOOR_WIDE - STAIR_H, "shown_when": "exit_released",
                      "before_release": "the closed bay (BOSC-Q19)"},
        "effects": {
            "roll_dust": {"piece": "bosc_roll_dust", "spawn_every_ticks": 8, "hold_ticks": ticks("bosc_roll_dust")[0],
                          "y": FLOOR_WIDE - 16, "rear_offset_px": 56, "mirror_x_when_facing": "left"},
            "edge_arrow": {"piece": "bosc_edge_arrow", "blink_ticks": ticks("bosc_edge_arrow")[0],
                           "y": FLOOR_WIDE - 62 - 12, "x": "the presentation view's edge, 8 px in",
                           "mirror_x_on_edge": "left", "shown_when": "ball tells or rolls outside the presentation view"},
        },
    }


def write_contract() -> None:
    d = json.loads(CONTRACT.read_text(encoding="utf-8"))
    d["atlases"][ATLAS] = {"grid": f"assets/source/props/floor01/{STEM}.grid.json",
                           "manifest": f"assets/manifests/floor01_{STEM}.json",
                           "image": f"generated/art/{ATLAS}.png", "metadata": f"generated/art/{ATLAS}.json"}
    d["palette_use"] = sorted(set(d["palette_use"]) | {ATLAS})
    d["pieces"] = [p for p in d["pieces"] if not p["id"].startswith("bosc_")] + piece_defs()
    d["room_dressing"]["bos_wide"] = wide_dressing(d["room_dressing"]["bos"])
    d["bosc_presenter"] = presenter_block()
    d["usage_rules"]["R3_bosc"] = ("BOSC-ART (presentation only; BOSC-1 drives it): the `floor01_bosc_kit` atlas holds the "
                                   "960 px arena's gate, devices, support, reliefs, stairwell and effects (one 192 x 216 "
                                   "canvas per frame); `room_dressing.bos_wide` is the static placement data (walking line "
                                   "520) and `bosc_presenter` the sim-state to piece map")
    plf.apply_contract(d)  # ENVR-01: the layout fields of every contract piece
    CONTRACT.write_text(json.dumps(d, indent=1) + "\n", encoding="utf-8")
    print(f"contract: {len(piece_defs())} bosc pieces, {len(d['room_dressing']['bos_wide']['place'])} bos_wide placements")


# ------------------------------------------------------------------------------------------------- measurements
def _rgb(p):
    h = RAMPS[p[0]][p[1]]
    return int(h[1:3], 16), int(h[3:5], 16), int(h[5:7], 16)


def _luma(rgb) -> float:
    r, g, b = rgb
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def _bbox(img: Pix):
    opaque = [(x, y) for y in range(img.h) for x in range(img.w) if img.px[y][x]]
    xs, ys = [p[0] for p in opaque], [p[1] for p in opaque]
    return (min(xs), min(ys), max(xs), max(ys)), len(opaque)


BEFORE_PNG = ROOT / "docs/evidence/bosc-art/q16_support_before_1x.png"


def _image_luma(im, x, y) -> float:
    r, g, b, a = im.getpixel((x, y))
    return _luma((r, g, b))


def q16_metrics() -> dict:
    """BOSC-Q16 numbers on the 24 x 216 support: the split's contrast (the mean luma step between a split pixel and the
    pixel on its right), the kick zone's mean luma against the post above it, and the footing's warmth (mean R minus B)."""
    from PIL import Image
    before = Image.open(BEFORE_PNG).convert("RGBA")
    after = keys.to_image(keys.support_intact())
    out = {}
    r0, r1 = keys.ROT
    for name, im in (("before", before), ("after", after)):
        steps = []
        dark = _rgb(("wood", 0))
        for y in range(r0, r1):                                     # the split column (1 px), then the pixel right of it
            sx = 11 + (1 if (y - r0) % 11 > 5 else 0)
            if im.getpixel((sx, y))[:3] == dark and im.getpixel((sx + 1, y))[3]:
                steps.append(_image_luma(im, sx + 1, y) - _image_luma(im, sx, y))
        zone = [_image_luma(im, x, y) for y in range(r0, r1) for x in range(6, 18) if im.getpixel((x, y))[3]]
        above = [_image_luma(im, x, y) for y in range(40, r0 - 4) for x in range(6, 18) if im.getpixel((x, y))[3]]
        foot = [im.getpixel((x, y))[:3] for y in range(SUP_H - 12, SUP_H) for x in range(24) if im.getpixel((x, y))[3]]
        out[name] = {"split_step": sum(steps) / len(steps), "zone_vs_post": sum(above) / len(above) - sum(zone) / len(zone),
                     "footing_warmth": sum(r - b for r, _, b in foot) / len(foot)}
    return out


def q16_silhouette_identical() -> bool:
    """The 1x silhouette gate of BOSC-Q16: the re-pinned support has exactly the alpha mask of the BOSC-D key."""
    from PIL import Image
    before = Image.open(BEFORE_PNG).convert("RGBA")
    after = keys.to_image(keys.support_intact())
    return all((before.getpixel((x, y))[3] > 0) == (after.getpixel((x, y))[3] > 0)
               for y in range(SUP_H) for x in range(SUP_W))


def kick_zone_luma() -> dict:
    """Mean luma of the opaque pixels of the kick zone (rows 164..195 of the 24 x 216 support) per state."""
    def zone(img):
        v = [_luma(_rgb(p)) for y in range(keys.ROT[0], keys.ROT[1]) for p in img.px[y] if p]
        return sum(v) / len(v)
    return {"intact": zone(keys.support_intact()), "damaged": zone(keys.support_damaged())}


def _overlap(a, b) -> bool:
    return a[0] < b[2] and b[0] < a[2] and a[1] < b[3] and b[1] < a[3]


def measurements() -> list[str]:
    out = []
    pal = set()
    rows = atlas_rows()
    for pid, (w, h) in SIZES.items():
        mine = [(r, FRAMES[r["atlas_frame"]][2]) for r in rows if r["piece"] == pid]
        for r, img in mine:
            cols = {p for row in img.px for p in row if p}
            pal |= cols
            (x0, y0, x1, y1), n = _bbox(img)
            lum = [_luma(_rgb(p)) for row in img.px for p in row if p]
            out.append(f"{pid}#{r['frame']} {img.w}x{img.h} opaque={n} bbox=({x0},{y0})-({x1},{y1}) colours={len(cols)} "
                       f"mean_luma={sum(lum) / len(lum):.1f} max_luma={max(lum):.0f} hold_ticks={r['ticks']} "
                       f"atlas_rect={r['rect']}")
    out.append(f"all pieces: {len(FRAMES)} frames of {len(SIZES)} pieces, {len(pal)} distinct palette entries (per-atlas "
               f"budget 63); ramps {sorted({p[0] for p in pal})}")
    q = q16_metrics()
    for name in ("before", "after"):
        m = q[name]
        out.append(f"Q16 {name}: split step {m['split_step']:.1f} luma, kick zone {m['zone_vs_post']:.1f} luma darker than "
                   f"the post above, footing warmth (mean R-B) {m['footing_warmth']:.1f}")
    z = kick_zone_luma()
    out.append(f"BOSC-AD-DAMAGE kick zone (rows 164..195, 20..52 px over the floor) mean luma: intact {z['intact']:.1f}, "
               f"damaged {z['damaged']:.1f}, delta {z['damaged'] - z['intact']:.1f} (acceptance: at least 8)")
    out.append("BOSC-AD-TORCH torches " + " ".join(f"({x}, {y})" for x, y in TORCHES) + " (16 x 56): standing boxes "
               + " ".join(f"{n} {stand_box(n)}" for n in STAND) + "; overlaps with a torch: "
               + str(sum(1 for t in TORCHES for n in STAND if _overlap((*t, t[0] + TORCH_W, t[1] + TORCH_H), stand_box(n)))))
    out.append(f"Q16 silhouette of bosc_support_intact identical to the BOSC-D key: "
               f"{'yes' if q16_silhouette_identical() else 'NO'}")
    out += [f"KEY {k} sha256={v}" for k, v in key_sha().items()]
    return out


# ---------------------------------------------------------------------------------------------------- the sheets
def to_image(img: Pix, silhouette=None):
    return keys.to_image(img, silhouette)


def _ground():
    return tuple(int(RAMPS["brick"][3][i:i + 2], 16) for i in (1, 3, 5)) + (255,)


def contact_sheet(path: Path, scale: int = 4) -> None:
    """Every frame at x4, unlit, on catacomb brick-dark, in atlas order, grouped in rows by piece family."""
    from PIL import Image
    rows_def = [("gate", ["bosc_gate_panel", "bosc_gate_shake", "bosc_gate_impact"]),
                ("support", ["bosc_support_intact", "bosc_support_damaged", "bosc_support_topple", "bosc_support_broken"]),
                ("devices", ["bosc_latch_arm", "bosc_latch_arm_struck", "bosc_floor_lever", "bosc_floor_lever_pulled",
                             "bosc_relief_step", "bosc_relief_ledge", "bosc_edge_arrow"]),
                ("housing", ["bosc_gate_housing"]),
                ("effects", ["bosc_gate_dust", "bosc_roll_dust"]),
                ("stairwell", ["bosc_stairwell"])]
    pad = 8
    placed = []
    y = pad
    width = 0
    for _, pids in rows_def:
        x = pad
        row_h = 0
        for pid in pids:
            for r in [r for r in atlas_rows() if r["piece"] == pid]:
                w, h = SIZES[pid]
                if pid == "bosc_gate_housing":
                    sc = 2
                elif pid in ("bosc_support_intact", "bosc_support_damaged", "bosc_support_topple", "bosc_support_broken"):
                    sc = 3
                else:
                    sc = scale
                if pid in ("bosc_gate_panel", "bosc_gate_shake", "bosc_gate_impact"):
                    sc = 3
                placed.append((FRAMES[r["atlas_frame"]][2], x, y, sc))
                x += w * sc + pad
                row_h = max(row_h, h * sc)
            if pid in ("bosc_support_broken",):
                pass
        width = max(width, x)
        y += row_h + pad
    sheet = Image.new("RGBA", (width, y), _ground())
    for pix, x, yy, sc in placed:
        im = to_image(pix)
        sheet.alpha_composite(im.resize((im.width * sc, im.height * sc), Image.NEAREST), (x, yy))
    sheet.save(path)


def enlarged_keys(path: Path) -> None:
    """The key frames enlarged x8: the gate shoe (key, shake, impact), the support's kick zone (before BOSC-Q16, after,
    damaged), the devices and the reliefs."""
    from PIL import Image
    ground = _ground()
    pad = 12
    sc = 8
    cells = []
    gate = {pid: [FRAMES[r["atlas_frame"]][2] for r in atlas_rows() if r["piece"] == pid] for pid in SIZES}
    for pix in (gate["bosc_gate_panel"][0], gate["bosc_gate_shake"][0], gate["bosc_gate_impact"][0]):
        cells.append((to_image(pix).crop((0, GATE_H - 48, GATE_W, GATE_H)), sc))
    before = Image.open(BEFORE_PNG).convert("RGBA")
    for im in (before, to_image(keys.support_intact()), to_image(keys.support_damaged())):
        cells.append((im.crop((0, 156, 24, 216)), sc))
    for pid in ("bosc_latch_arm", "bosc_latch_arm_struck", "bosc_floor_lever", "bosc_floor_lever_pulled",
                "bosc_relief_step", "bosc_relief_ledge"):
        cells.append((to_image(gate[pid][0]), 6))
    # layout in rows of cells
    rows, cur, cur_w = [], [], 0
    for im, scale in cells:
        w = im.width * scale + pad
        if cur_w + w > 1700 and cur:
            rows.append(cur)
            cur, cur_w = [], 0
        cur.append((im, scale))
        cur_w += w
    rows.append(cur)
    height = pad + sum(max(im.height * scale for im, scale in row) + pad for row in rows)
    sheet = Image.new("RGBA", (max(sum(im.width * sc_ + pad for im, sc_ in row) + pad for row in rows), height), ground)
    y = pad
    for row in rows:
        x = pad
        for im, scale in row:
            sheet.alpha_composite(im.resize((im.width * scale, im.height * scale), Image.NEAREST), (x, y))
            x += im.width * scale + pad
        y += max(im.height * scale for im, scale in row) + pad
    sheet.save(path)


def state_strip(path: Path) -> None:
    """The gate's state flow (drawn at 1x, saved enlarged x2): Raised, Warning (shake + trickle), Descending (mid-travel), the Hit, Down (bypass under
    the shoe with a 52 px hero box and the landing puff) and Ascending, each in its own cell with the ceiling line."""
    from PIL import Image, ImageDraw
    panel = {pid: [FRAMES[r["atlas_frame"]][2] for r in atlas_rows() if r["piece"] == pid] for pid in SIZES}
    cell_w, cell_h = 132, 260
    names = ["Raised", "Warning", "Descending", "Hit", "Down", "Ascending"]
    sheet = Image.new("RGBA", (cell_w * len(names), cell_h), _ground())
    d = ImageDraw.Draw(sheet)
    floor = cell_h - 8
    floor_rgb = tuple(int(RAMPS["floor"][4][i:i + 2], 16) for i in (1, 3, 5)) + (255,)
    for i, name in enumerate(names):
        ox = i * cell_w
        d.rectangle([ox, floor, ox + cell_w - 1, cell_h - 1], fill=floor_rgb)
        ceil_y = floor - CEILING
        if i:
            d.line([ox, ceil_y, ox, cell_h], fill=(20, 16, 28, 255))
        bottom, pix, dust = {
            "Raised": (144, panel["bosc_gate_panel"][0], None),
            "Warning": (144, panel["bosc_gate_shake"][i % 2], panel["bosc_gate_dust"][1]),
            "Descending": (104, panel["bosc_gate_panel"][0], None),
            "Hit": (90, panel["bosc_gate_impact"][0], None),
            "Down": (64, panel["bosc_gate_panel"][0], panel["bosc_gate_dust"][1]),
            "Ascending": (104, panel["bosc_gate_panel"][0], None),
        }[name]
        gx = ox + 50
        top = floor - bottom - GATE_H
        im = to_image(pix)
        crop_y = max(0, ceil_y - top)
        sheet.alpha_composite(im.crop((0, crop_y, GATE_W, GATE_H)), (gx, top + crop_y))
        sheet.alpha_composite(to_image(dict(zip(SIZES, [None] * 99)) and panel["bosc_gate_housing"][0]).crop((72, 0, 120, 32)),
                              (gx - 8, ceil_y))
        if name in ("Raised", "Warning"):
            hero = (230, 210, 120, 255)
        else:
            hero = (230, 210, 120, 255)
        if name == "Down":
            d.rectangle([gx + 4, floor - 52, gx + 27, floor - 1], outline=hero)
        if dust is not None:
            dy = ceil_y + 32 - 16 if name == "Warning" else floor - 64 - 16
            sheet.alpha_composite(to_image(dust), (gx - 8, dy))
        d.line([ox + 2, ceil_y, ox + 12, ceil_y], fill=(255, 255, 255, 255))
    sheet.resize((sheet.width * 2, sheet.height * 2), Image.NEAREST).save(path)


def _contract_pieces():
    out = {}
    base = ROOT / "assets/source/terrain/floor01"
    for n in ("floor01_catacomb_kit", "floor01_opening_kit", "floor01_gym_kit", "floor01_bos_kit"):
        c = json.loads((base / f"{n}.json").read_text(encoding="utf-8"))
        atlases = c.get("atlases", {})
        for pid, a in atlases.items():
            out.setdefault("__atlas__", {})[pid] = a["image"]
        for p in c["pieces"]:
            out[p["id"]] = p
    return out


def _sprite_from_manifest(name: str, frame: int):
    from PIL import Image
    m = json.loads((ROOT / f"assets/manifests/{name}.json").read_text(encoding="utf-8"))
    meta = json.loads((ROOT / m["output_metadata"]).read_text(encoding="utf-8"))
    f = meta["frames"][frame]["frame"]
    img = Image.open(ROOT / m["output_atlas"]).convert("RGBA").crop((f["x"], f["y"], f["x"] + f["w"], f["y"] + f["h"]))
    return img, tuple(m["pivot"])


def scene_960(path: Path, variant: str) -> None:
    """The 960 arena at 1x (layout px, walking line y 520), unlit: the `bos_wide` placements and every state-driven piece at
    the `bosc_presenter` positions, with Carl, Donut and the Ball for scale (their idle and roll frames, pivots on the
    contact row). `raised`: gate raised, support intact, the Ball rolling, Donut on L4. `down`: gate down, support
    broken (the weight landed), the Ball stunned at the gate, Carl passing under the shoe."""
    from PIL import Image, ImageDraw
    pieces = _contract_pieces()
    atlases = pieces.pop("__atlas__")
    cache = {}

    def crop(pid):
        p = pieces[pid]
        img = cache.setdefault(p["atlas"], Image.open(ROOT / atlases[p["atlas"]]).convert("RGBA"))
        x, y, w, h = p["rect"]
        return img.crop((x, y, x + w, y + h))

    pr = presenter_block()
    W, H = ROOM_W, ROOM_H
    floor = FLOOR_WIDE
    ground = _ground()
    sheet = Image.new("RGBA", (W, H), tuple(max(0, c - 20) for c in ground[:3]) + (255,))
    d = ImageDraw.Draw(sheet)
    floor_rgb = tuple(int(RAMPS["floor"][4][i:i + 2], 16) for i in (1, 3, 5)) + (255,)
    d.rectangle([0, 0, W - 1, floor - CEILING - 1], fill=(10, 8, 16, 255))      # outside the room: above the sim ceiling
    d.rectangle([0, floor, W - 1, H - 1], fill=floor_rgb)
    d.rectangle([0, floor - 1, W - 1, floor - 1], fill=tuple(int(RAMPS["floor"][2][i:i + 2], 16) for i in (1, 3, 5)) + (255,))
    block = json.loads(CONTRACT.read_text(encoding="utf-8"))["room_dressing"]["bos_wide"]
    order = {"backwall_decal": 0, "structure": 1, "prop": 2}
    rel = pr["reliefs"]

    def draw_relief(name):
        r = rel[name]
        im = crop(r["piece"])
        sheet.alpha_composite(im.transpose(Image.FLIP_LEFT_RIGHT) if r["mirror_x"] else im, (r["x"], r["y"]))
    ledges_done = False
    for pl in sorted(block["place"], key=lambda q: order.get(q["layer"], 3)):
        if pl["layer"] == "prop" and not ledges_done:
            draw_relief("L2")
            draw_relief("L4")
            ledges_done = True
        sheet.alpha_composite(crop(pl["piece"]), (pl["x"], pl["y"]))
    draw_relief("L1")                                              # the steps draw over the `prop` layer (the copper run)
    draw_relief("L3")
    frames = {pid: [FRAMES[r["atlas_frame"]][2] for r in atlas_rows() if r["piece"] == pid] for pid in SIZES}
    raised = variant == "raised"
    # the gate panel behind the housing, clipped at the ceiling
    bottom = 144 if raised else 64
    top = floor - bottom - GATE_H
    clip = floor - CEILING
    pim = to_image(frames["bosc_gate_panel"][0])
    cy = max(0, clip - top)
    sheet.alpha_composite(pim.crop((0, cy, GATE_W, GATE_H)), (pr["gate"]["column_x"], top + cy))
    hs = pr["gate"]["housing"]
    sheet.alpha_composite(crop(hs["piece"]), (hs["x"], hs["y"]))
    for pid, x, mirror in (("bosc_latch_arm", 384, False), ("bosc_latch_arm", 496, True)):
        im = to_image(frames[pid][0])
        sheet.alpha_composite(im.transpose(Image.FLIP_LEFT_RIGHT) if mirror else im, (x, floor - 192))
    sheet.alpha_composite(to_image(frames["bosc_floor_lever"][0]), (880, floor - 40))
    # the support, its tie and the chain weight
    sup = frames["bosc_support_intact" if raised else "bosc_support_broken"][0]
    sheet.alpha_composite(to_image(sup), (60, floor - SUP_H))
    weight = crop("bos_weight_hung" if raised else "bos_weight_landed")
    wy = floor - 189 - 36 if raised else floor - 36
    sheet.alpha_composite(weight, (169, wy))
    chain = crop("bos_chain_h")
    if raised:
        for x in range(72, 168, 16):
            sheet.alpha_composite(chain, (x, floor - 214))
    # the exit is not released in either state: the closed bay (a flat stand-in; BOSC-1 draws the real closed bay, BOSC-Q19)
    stone = tuple(int(RAMPS["stone_cold"][1][i:i + 2], 16) for i in (1, 3, 5)) + (255,)
    d.rectangle([928, floor - STAIR_H, 959, floor - 1], fill=stone)
    # actors for scale
    carl, cp = _sprite_from_manifest("carl_book1_h52_locomotion", 0)
    donut, dp = _sprite_from_manifest("donut_h40_locomotion", 0)
    ball = keys._swine_frame(3 if raised else 13)
    contact = floor - 1
    if raised:
        sheet.alpha_composite(ball, (704 - 88, contact - 143))
        sheet.alpha_composite(carl.transpose(Image.FLIP_LEFT_RIGHT), (860 - (carl.width - 1 - cp[0]), contact - cp[1]))
        sheet.alpha_composite(donut, (832 - dp[0], floor - 152 - 1 - dp[1]))
    else:
        sheet.alpha_composite(ball.transpose(Image.FLIP_LEFT_RIGHT), (584 - 88, contact - 143))
        sheet.alpha_composite(carl, (480 - cp[0], contact - cp[1]))
        sheet.alpha_composite(donut, (420 - dp[0], contact - dp[1]))
    sheet.save(path)


def support_states(path: Path) -> None:
    """BOSC-AD-DAMAGE: the support's states side by side at 1x (intact, damaged, broken) on the catacomb ground, with the
    kick zone (20..52 px over the floor) marked by two ticks at the left."""
    from PIL import Image, ImageDraw
    pad = 12
    sheet = Image.new("RGBA", (pad * 4 + 3 * 24 + 6, pad * 2 + SUP_H), _ground())
    d = ImageDraw.Draw(sheet)
    for i, pid in enumerate(("bosc_support_intact", "bosc_support_damaged", "bosc_support_broken")):
        sheet.alpha_composite(to_image(frames_of(pid)[0]), (pad + 6 + i * (24 + pad), pad))
    for y in (SUP_H - 52, SUP_H - 20):
        d.line([2, pad + y, 8, pad + y], fill=(255, 255, 255, 255))
    sheet.save(path)


def frames_of(pid):
    return [FRAMES[r["atlas_frame"]][2] for r in atlas_rows() if r["piece"] == pid]


def evidence() -> None:
    out = ROOT / "docs/evidence/bosc-art"
    out.mkdir(parents=True, exist_ok=True)
    contact_sheet(out / "contact_x4.png")
    enlarged_keys(out / "keys_enlarged_x8.png")
    state_strip(out / "gate_state_strip_2x.png")
    scene_960(out / "scene_960_raised_1x.png", "raised")
    scene_960(out / "scene_960_down_1x.png", "down")
    support_states(out / "support_states_1x.png")
    (out / "measurements.txt").write_text("\n".join(measurements()) + "\n", encoding="utf-8")
    names = sorted(p.name for p in out.iterdir() if p.is_file() and p.name not in ("SHA256SUMS", "README.md"))
    names.append("README.md")
    sums = [f"{hashlib.sha256((out / n).read_bytes()).hexdigest()}  {n}" for n in sorted(names) if (out / n).is_file()]
    (out / "SHA256SUMS").write_text("\n".join(sums) + "\n", encoding="utf-8")
    print("\n".join(sums))


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "all"
    if cmd == "keys":
        for k, v in key_sha().items():
            print(f"KEY {k} {v}")
    elif cmd == "contract":
        write_contract()
    elif cmd == "measure":
        print("\n".join(measurements()))
    elif cmd == "evidence":
        evidence()
    else:
        write()
        write_contract()
