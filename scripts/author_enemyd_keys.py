#!/usr/bin/env python3
"""Authoring record for ENEMY-D: the route-C keys of the remaining Floor 1 enemies (``floor-01-remaining-enemies.md``).

Route C (``docs/07-agents/pixel-art-pipeline.md``): the design step draws the hero keys of the new pieces, passes the 1x
silhouette gate and writes the frame lists that ENEMY-1 and ENEMY-2 execute. Two atlases:

- ``egg_clutch_keys``  48 x 32, pivot (24, 31), palette ``scatterer-floor01-v1`` (SCAT-01 plus the BROOD-01 crust key):
                       the Brood Guardian's egg clutch in three keys, intact (3 HP), damaged (2..1 HP) and broken.
                       Seven ridged, keeled egg capsules in two rows bedded in a pale crust mound. The intact
                       clutch stays under 27 px so the jab band (29..35 px) passes over it, while the kick (18..28),
                       stomp, bolt, pounce and blast reach it. The broken key is low husks (12 px), dull, no glow, no splat.
- ``chop_crash_vfx_key`` 80 x 64, pivot (64, 63), palette ``chop-floor01-v0`` (CHOP-01): the Copper Chopper's wall-crash
                       burst at its peak. The pivot is the impact point on the floor at the wall face (the chopper's nose,
                       chopper pivot + 47 px when facing right): a low dust billow, a dark smoke plume over the engine,
                       a spark fan off the wall and three pieces of flying copper and iron debris. Mirror for facing left.

Plain and practical: no text, no faces, no symbols, no gore. Every pixel comes from rules (shapes, a light direction from
the upper left, a hash noise); nothing is traced or resampled from concept art.

    python3 scripts/author_enemyd_keys.py            # grids + .ase + manifests, key pins
    python3 scripts/author_enemyd_keys.py keys       # the key pins only
    python3 scripts/author_enemyd_keys.py measure    # the key measurements
    python3 scripts/author_enemyd_keys.py gate DIR   # the gate sheets (x4, 1x silhouettes, scale composites, Bard check)
    python3 scripts/author_enemyd_keys.py evidence   # docs/evidence/enemy-d: the sheets, measurements.txt, SHA256SUMS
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

import author_floor01_kit as kit  # noqa: E402  (the catacomb ramps, for the evidence grounds only)

# The approved Floor 1 palettes, copied from the committed SCAT-01/BROOD-01 and CHOP-01 grid sources (the tests compare).
SCAT_PALETTE = [
    ("K", "#1c0e12", "outline_char"), ("a", "#3d1519", "chitin_0_deep"), ("b", "#5f1d1d", "chitin_1_shade"),
    ("c", "#84291f", "chitin_2_mid"), ("d", "#ab4329", "chitin_3_light"), ("f", "#d0693a", "chitin_4_lit"),
    ("h", "#ea9c5c", "sheen_torch"), ("H", "#f7dc9c", "glint_cream"), ("g", "#4a2a28", "leg_dark"),
    ("j", "#8a5240", "leg_mid"), ("s", "#b98660", "leg_spine"), ("u", "#3e2f3a", "belly_cold"),
    ("v", "#66545e", "rim_cold"), ("e", "#b81c1c", "eye_rim"), ("r", "#ff4a32", "eye_glow"),
    ("w", "#efe3d3", "eye_flash"), ("y", "#c4a888", "crust_pale"),
]
CHOP_PALETTE = [
    ("K", "#1b1124", "outline_plum"), ("a", "#263a26", "skin_deep"), ("s", "#46682e", "skin_shade"),
    ("m", "#7a9e36", "skin_mid"), ("l", "#b2cc56", "skin_light"), ("e", "#ffd23a", "eye_yellow"),
    ("w", "#efe4c4", "tooth_white"), ("R", "#b8322e", "red_mid"), ("p", "#6e1a22", "red_dark"),
    ("t", "#4c3436", "rag_mid"), ("u", "#73524a", "rag_light"), ("c", "#5a2e1c", "copper_dark"),
    ("C", "#b0602e", "copper_mid"), ("D", "#e69a4e", "copper_light"), ("k", "#2e2630", "rubber"),
    ("i", "#4a4450", "iron"), ("z", "#7a7286", "smoke"), ("f", "#e2631c", "fire_orange"),
    ("Y", "#ffc84a", "fire_hot"),
]
SRC_CLUTCH = ROOT / "assets/source/props/floor01"
SRC_VFX = ROOT / "assets/source/vfx/chopper"
CLUTCH_STEM = "egg_clutch_keys"
VFX_STEM = "chop_crash_vfx_key"
CLUTCH = (48, 32)
CLUTCH_PIVOT = (24, 31)
VFX = (80, 64)
VFX_PIVOT = (64, 63)
JAB_BAND = (29, 35)          # CARL_JAB box y, px over the feet (src/combat.rs)
KICK_BAND = (18, 28)         # CARL_PUSH_KICK box y
CLUTCH_HURT = (-18, 18, 0, 24)   # the clutch's hurtbox x0, x1, y0, y1 (px from the pivot, y up), spec section 6.1


def rnd(*key) -> float:
    h = hashlib.sha256("|".join(map(str, ("enemydkeys",) + key)).encode()).digest()
    return h[0] / 255.0


class Can:
    """A key canvas: one palette key per pixel, ``None`` transparent."""

    def __init__(self, w: int, h: int):
        self.w, self.h = w, h
        self.px = [[None] * w for _ in range(h)]

    def put(self, x, y, k):
        if 0 <= x < self.w and 0 <= y < self.h:
            self.px[y][x] = k

    def get(self, x, y):
        return self.px[y][x] if 0 <= x < self.w and 0 <= y < self.h else None


def paint(c: Can, mask: set, shade, outline="K") -> None:
    """Fill a mask with ``shade(x, y)``; the mask's own edge pixels (a 4-neighbour outside it) take the outline key."""
    for (x, y) in sorted(mask, key=lambda p: (p[1], p[0])):
        edge = any((x + dx, y + dy) not in mask for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))
        k = outline if (edge and outline) else shade(x, y)
        if k:
            c.put(x, y, k)


# ------------------------------------------------------------------------------------------------- the clutch
# Upright capsules: (cx at the base, top row, bottom row, half width, lean in px per row up).
# Drawn back row first; the front row overlaps the back row's lower halves, so the outline is a lumpy pod cluster with
# three crowns, not a row of fingers.
UPRIGHT = [(17.0, 7, 26, 4.6, -0.12), (25.0, 5, 26, 4.8, 0.03), (33.0, 8, 26, 4.5, 0.14),
           (11.5, 14, 28, 4.0, -0.24), (20.0, 12, 29, 4.5, -0.06), (28.5, 13, 29, 4.5, 0.07),
           (36.5, 16, 28, 3.9, 0.22)]
SPLIT, CHIP, CRACK = 1, 3, 5     # the damaged key: the tall back capsule splits, the left one chips, one front one cracks


def _capsule_mask(cx, top, bottom, hw, lean, cut=None):
    m, centre = set(), {}
    for y in range(top, bottom + 1):
        t = (y - top) / max(1, bottom - top)
        if t < 0.25:
            f = (t / 0.25) ** 0.55 * 0.92 + 0.08                  # a blunt-pointed cap: the keel's crown
        else:
            f = 1.0 - 0.18 * max(0.0, (t - 0.55) / 0.45) ** 1.5   # a bean: widest above the middle
        cxr = cx + lean * (bottom - y)
        centre[y] = cxr
        if cut is not None and y < cut(round(cxr)):
            continue
        for x in range(int(cxr - hw) - 1, int(cxr + hw) + 2):
            if abs(x + 0.5 - cxr) <= hw * f:
                m.add((x, y))
    return m, centre


def _capsule_shade(top, hw, centre, dull=False, interior=None):
    def shade(x, y):
        u = (x + 0.5 - centre[y]) / hw
        k = "s" if u < -0.35 else ("j" if u < 0.4 else "g")
        if (y - top) % 3 == 2 and abs(u) < 0.8:
            k = {"s": "j", "j": "g", "g": "g"}[k]                 # the egg ridges, one every 3 rows
        if y <= top + 1:
            k = "y" if (x % 2 == 0 and not dull) else "j"         # the serrated keel along the cap
        if not dull and top + 3 <= y <= top + 6 and -0.75 <= u < -0.3:
            k = "h"                                               # the wet sheen streak (the clutch is alive)
        if interior and (x, y) in interior:
            k = interior[(x, y)]
        return k
    return shade


def _mound_mask(flatten=0):
    m = set()
    for x in range(3, 45):
        d = (x + 0.5 - 24) / 21.0
        hgt = 8.5 * math.sqrt(max(0.0, 1 - d * d)) - flatten
        hgt += (1 if rnd("mound", x // 3) > 0.7 else 0) - (1 if rnd("dip", x // 4) > 0.8 else 0)
        top = 31 - max(1, round(hgt))
        for y in range(top, 32):
            m.add((x, y))
    return m


def _mound_shade(mask):
    def shade(x, y):
        top = min(yy for (xx, yy) in mask if xx == x)
        r = y - top
        k = "y" if r <= 2 else ("v" if r <= 4 else "u")
        if k == "y" and x > 33:
            k = "v"                                               # the crust's lit side is the left
        if k == "y" and rnd("crust", x, y) > 0.78:
            k = "v"
        if k == "v" and rnd("resin", x // 2, y) > 0.86:
            k = "j"                                               # resin seams in the crust
        return k
    return shade


def _chips(c: Can, chips):
    for (x, y, k) in chips:
        c.put(x, y, k)


def clutch(state: str) -> Can:
    c = Can(*CLUTCH)
    dull = state == "broken"
    # The upright capsules, back row first, then the front row.
    for i, (cx, top, bottom, hw, lean) in enumerate(UPRIGHT):
        cut = None
        if state == "broken":
            base = 20 if i < 3 else 22                            # the back cups stand a little taller than the front

            def cut(x, base=base, i=i):
                return base + (1 if rnd("jag", i, x) > 0.5 else 0) + (1 if rnd("jag2", i, x) > 0.7 else 0)
        m, centre = _capsule_mask(cx, top, bottom, hw, lean, cut)
        interior = {}
        if state == "damaged" and i == SPLIT:
            # The tallest capsule splits open: the right half of its cap is gone (a bite out of the outline) and the
            # dark red cavity shows below the break, down to mid height.
            for y in range(top, top + 4):
                for x in range(round(centre[y]), round(centre[y] + hw) + 2):
                    m.discard((x, y))
            for y in range(top + 4, top + 12):
                x_in = round(centre[y]) - (1 if y in (top + 6, top + 9) else 0)
                for x in range(x_in, round(centre[y] + hw) - 1):
                    interior[(x, y)] = "b" if (x + y) % 4 == 0 or y >= top + 10 else "a"
        if state == "damaged" and i == CHIP:
            for y in range(top, top + 3):
                for x in range(round(centre[y]), round(centre[y] + hw) + 2):
                    m.discard((x, y))                             # a chip off the left capsule's cap
        if state == "damaged" and i == CRACK:
            for j in range(5):
                interior[(round(centre[top + 6 + j]) - 1 + j // 2, top + 6 + j)] = "K"   # a hairline crack
        if state == "broken":
            for (x, y) in m:
                if y == min(yy for (xx, yy) in m if xx == x):
                    interior[(x, y + 1)] = "a"                    # the open cup's dark inside rim
        paint(c, m, _capsule_shade(top, hw, centre, dull=dull or (state == "damaged" and i == SPLIT), interior=interior))
    # The crust mound beds them in.
    mound = _mound_mask(flatten=1 if state == "broken" else 0)
    paint(c, mound, _mound_shade(mound))
    # Broken: two flat shell halves lie on the crust.
    if state == "broken":
        for (x0, x1, y0) in ((12, 19, 27), (27, 34, 28)):
            m = {(x, y) for x in range(x0, x1 + 1) for y in (y0, y0 + 1, y0 + 2)
                 if not (y == y0 and x in (x0, x1))}
            paint(c, m, lambda x, y: "j" if y < 29 else "g")
    if state == "damaged":
        _chips(c, [(41, 30, "j"), (42, 30, "g"), (6, 30, "g"), (7, 29, "j")])
    if state == "broken":
        _chips(c, [(43, 30, "j"), (44, 30, "g"), (4, 30, "g"), (5, 30, "j"), (38, 30, "g"), (39, 29, "j")])
    return c


def clutch_intact() -> Can:
    return clutch("intact")


def clutch_damaged() -> Can:
    return clutch("damaged")


def clutch_broken() -> Can:
    return clutch("broken")


# ------------------------------------------------------------------------------------------- the crash burst
def _cloud(c: Can, blobs, lit, mid, dark, seed):
    """Overlapping round billows lit from the upper left; the union's lower-right rim takes ``dark``."""
    for n, (cx, cy, r) in enumerate(blobs):
        for y in range(int(cy - r) - 1, int(cy + r) + 2):
            for x in range(int(cx - r) - 1, int(cx + r) + 2):
                dx, dy = x + 0.5 - cx, y + 0.5 - cy
                d = math.hypot(dx, dy)
                wob = (rnd(seed, n, round(math.atan2(dy, dx) * 3)) - 0.5) * 1.6
                if d > r + wob:
                    continue
                light = -(dx * 0.71 + dy * 0.71) / max(r, 1) + (rnd(seed, "dither", x, y) - 0.5) * 0.35
                k = lit if light > 0.3 else (mid if light > -0.6 else dark)
                if d > r + wob - 1.2 and light <= -0.15:
                    k = dark                                      # only the shadowed lower-right rim darkens
                c.put(x, y, k)


def _line(c: Can, x0, y0, x1, y1, keys):
    n = max(abs(x1 - x0), abs(y1 - y0))
    for i in range(n + 1):
        x = round(x0 + (x1 - x0) * i / max(n, 1))
        y = round(y0 + (y1 - y0) * i / max(n, 1))
        c.put(x, y, keys[min(len(keys) - 1, i * len(keys) // (n + 1))])


def crash_vfx() -> Can:
    c = Can(*VFX)
    # The smoke plume over the engine: dark rubber-smoke core, iron body, a cold lit rim.
    _cloud(c, [(52, 35, 8), (46, 28, 7), (54, 25, 5.5), (42, 20, 6.5), (49, 15, 5.5), (38, 11, 5), (45, 7, 4.5),
               (41, 4.5, 3)], "z", "i", "k", "smoke")
    # The dust billow along the floor, thrown back from the wall: rag browns with a pale crown.
    _cloud(c, [(7, 59, 4.5), (15, 56, 6), (24, 53, 7.5), (34, 51, 8), (44, 50, 8), (54, 52, 7.5), (61, 55, 5.5)],
           "u", "t", "k", "dust")
    for (x, y) in ((22, 46), (23, 46), (35, 42), (36, 42), (37, 42), (47, 41), (48, 41)):
        if c.get(x, y) == "u":
            c.put(x, y, "w")                                      # sunlit crests of the billow
    for x in range(2, 66):
        if c.get(x, 63):
            c.put(x, 63, "k")                                     # the dust sits on the floor line
    # The wall stops the smoke and dust: nothing but sparks crosses the wall face (x 64); the cut edge is the dark rim.
    for y in range(c.h):
        for x in range(VFX_PIVOT[0], c.w):
            c.px[y][x] = None
        if c.get(VFX_PIVOT[0] - 1, y):
            c.put(VFX_PIVOT[0] - 1, y, "k")
    # The spark fan off the wall face (x 64): hot core, fire tails, thrown up and back.
    c.put(62, 44, "w")
    for (dx, dy) in ((0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)):
        c.put(61 + dx, 45 + dy, "Y" if (dx, dy) != (0, 0) else "w")
    for (x1, y1) in ((50, 36), (54, 31), (59, 28), (63, 33), (47, 42), (66, 38)):
        _line(c, 61, 45, x1, y1, ["Y", "Y", "e", "f", "f"])
    for (x, y) in ((65, 46), (66, 47), (67, 47)):
        c.put(x, y, "f")                                          # a spark skidding along the floor at the wall
    # Debris: a torn copper plate, a nut on a bolt, a scrap of rubber tread.
    plate = {(x, y) for y in range(17, 22) for x in range(19 + (21 - y) // 2, 27 + (21 - y) // 2)}
    paint(c, plate, lambda x, y: "D" if y == 18 else ("C" if y < 20 else "c"))
    bolt = {(32, 5), (33, 5), (32, 6), (33, 6), (34, 6), (33, 7), (34, 7)}
    paint(c, bolt, lambda x, y: "z", outline=None)
    c.put(32, 5, "w")
    c.put(34, 7, "i")
    tread = {(x, y) for x in range(9, 15) for y in range(33, 36) if not (y == 33 and x in (9, 14))}
    paint(c, tread, lambda x, y: "k" if x % 2 else "i")
    return c


CLUTCH_PIECES = [("egg_clutch_intact", clutch_intact), ("egg_clutch_damaged", clutch_damaged),
                 ("egg_clutch_broken", clutch_broken)]
VFX_PIECES = [("chop_crash_burst_peak", crash_vfx)]
PIECES = CLUTCH_PIECES + VFX_PIECES


def key_sha() -> dict:
    """The key pins: SHA-256 of each key's pixel list (the execution's byte-identity check)."""
    return {pid: hashlib.sha256(json.dumps(fn().px).encode()).hexdigest() for pid, fn in PIECES}


def _grid(pieces, palette, pivot) -> dict:
    imgs = [fn() for _, fn in pieces]
    used = {k for img in imgs for row in img.px for k in row if k}
    pal = [{"key": k, "name": n, "rgba": rgb + "ff"} for (k, rgb, n) in palette if k in used]
    frames = [{"duration_ms": 100, "cels": {"main": ["".join(k or "." for k in row) for row in img.px]}}
              for img in imgs]
    return {"format": "pixel-grid-v1", "canvas": [imgs[0].w, imgs[0].h], "pivot": list(pivot), "palette": pal,
            "layers": ["main"], "frames": frames, "tags": []}


def clutch_grid() -> dict:
    return _grid(CLUTCH_PIECES, SCAT_PALETTE, CLUTCH_PIVOT)


def vfx_grid() -> dict:
    return _grid(VFX_PIECES, CHOP_PALETTE, VFX_PIVOT)


LICENSE = ("Fan-concept art published under owner-reported scope ART-PUBLICATION-ALL-V1; no public reuse license; "
           "no game/asset-pack distribution rights")
SCOPE = "ART-PUBLICATION-ALL-V1 (owner-reported; docs/04-production/rights-and-release.md)"
GENERATOR = ("Deterministic authoring script scripts/author_enemyd_keys.py written by an AI agent (route C keys "
             "designed and drawn by Claude Opus; execution of the other frames by Claude Sonnet in {stage}); "
             "no image-model raster output")


def manifests() -> dict:
    return {
        "floor01_egg_clutch_keys.json": {
            "schema_version": 1,
            "id": "floor01_egg_clutch_keys_v1",
            "type": "decor_atlas",
            "source_path": f"assets/source/props/floor01/{CLUTCH_STEM}.ase",
            "grid_source": f"assets/source/props/floor01/{CLUTCH_STEM}.grid.json",
            "output_atlas": "generated/art/floor01_egg_clutch_keys.png",
            "output_metadata": "generated/art/floor01_egg_clutch_keys.json",
            "palette_id": "scatterer-floor01-v1",
            "frame_size": list(CLUTCH),
            "pivot": list(CLUTCH_PIVOT),
            "animation_tags": [],
            "required_alpha": True,
            "owner": "AI-authored prop pixel art (fan-concept layer: the Brood Guardian's egg clutch; runtime role "
                     "IP-neutral destructible spawner prop). ENEMY-D route-C keys intact, damaged and broken, designed "
                     "and drawn by Claude Opus; execution of the other frames follows in ENEMY-1",
            "tool_version": "LibreSprite=1.3 / Aseprite-compatible",
            "license": LICENSE,
            "review_status": "prototype_fixture_unapproved",
            "provenance": {
                "origin": "Egg clutch keys (ENEMY-D): seven ridged, keeled egg capsules on a pale crust mound in the "
                          "approved SCAT-01/BROOD-01 palette; nothing cropped, traced or resampled from concept art; "
                          "no text, logos, brands, faces or likenesses",
                "generator": GENERATOR.format(stage="ENEMY-1"),
                "generated_art": True,
                "publication_scope": SCOPE,
                "input_reference_ids": [
                    "scatterer_floor01_v1_candidate (SCAT-01 palette and chitin language)",
                    "scatterer_brood_guardian_floor01_v1_candidate (BROOD-01 crust key; the spec's future egg-clutch "
                    "prop order)",
                ],
            },
        },
        "chop_crash_vfx_key.json": {
            "schema_version": 1,
            "id": "chop_crash_vfx_key_v1",
            "type": "vfx_animation",
            "source_path": f"assets/source/vfx/chopper/{VFX_STEM}.ase",
            "grid_source": f"assets/source/vfx/chopper/{VFX_STEM}.grid.json",
            "output_atlas": "generated/art/chop_crash_vfx_key.png",
            "output_metadata": "generated/art/chop_crash_vfx_key.json",
            "palette_id": "chop-floor01-v0",
            "frame_size": list(VFX),
            "pivot": list(VFX_PIVOT),
            "animation_tags": [],
            "required_alpha": True,
            "owner": "AI-authored VFX pixel art (fan-concept layer: the Copper Chopper's wall crash; runtime role "
                     "IP-neutral sidecar_ram wreck burst). ENEMY-D route-C hero key designed and drawn by Claude Opus; "
                     "execution of the other frames follows in ENEMY-2",
            "tool_version": "LibreSprite=1.3 / Aseprite-compatible",
            "license": LICENSE,
            "review_status": "prototype_fixture_unapproved",
            "provenance": {
                "origin": "Crash burst peak key (ENEMY-D): dust billow, smoke plume, spark fan and copper/iron debris "
                          "in the CHOP-01 palette; nothing cropped, traced or resampled from concept art; no text, "
                          "logos, brands, faces or likenesses",
                "generator": GENERATOR.format(stage="ENEMY-2"),
                "generated_art": True,
                "publication_scope": SCOPE,
                "input_reference_ids": [
                    "goblin_copper_chopper_candidate_v1 (CHOP-01 palette; the spec's deferred CHOP-VFX-01 order)",
                ],
            },
        },
    }


def write() -> None:
    SRC_VFX.mkdir(parents=True, exist_ok=True)
    for grid, src, stem in ((clutch_grid(), SRC_CLUTCH, CLUTCH_STEM), (vfx_grid(), SRC_VFX, VFX_STEM)):
        path = src / f"{stem}.grid.json"
        path.write_text(json.dumps(grid, indent=1) + "\n", encoding="utf-8")
        subprocess.run([sys.executable, str(ROOT / "scripts" / "pixel_grid_to_ase.py"), "build", str(path),
                        str(src / f"{stem}.ase")], check=True)
        print(f"{stem}: {len(grid['frames'])} keys {grid['canvas']} {len(grid['palette'])} colours")
    for name, data in manifests().items():
        (ROOT / "assets/manifests" / name).write_text(json.dumps(data, indent=1) + "\n", encoding="utf-8")
    for pid, sha in key_sha().items():
        print(f"KEY {pid} {sha}")


# ------------------------------------------------------------------------------------------ measurements
def _bbox(img: Can):
    opaque = [(x, y) for y in range(img.h) for x in range(img.w) if img.px[y][x]]
    xs, ys = [p[0] for p in opaque], [p[1] for p in opaque]
    return (min(xs), min(ys), max(xs), max(ys)), len(opaque)


def measurements() -> list[str]:
    out = []
    for pid, fn in PIECES:
        img = fn()
        cols = sorted({k for row in img.px for k in row if k})
        (x0, y0, x1, y1), n = _bbox(img)
        piv = CLUTCH_PIVOT if pid.startswith("egg") else VFX_PIVOT
        out.append(f"{pid} {img.w}x{img.h} pivot={piv} opaque={n} bbox=({x0},{y0})-({x1},{y1}) "
                   f"height_over_floor={piv[1] - y0 + 1} width={x1 - x0 + 1} keys={''.join(cols)}")
    top = _bbox(clutch_intact())[0][1]
    out.append(f"egg_clutch_intact top {CLUTCH_PIVOT[1] - top + 1} px over the floor; jab band {JAB_BAND[0]}..{JAB_BAND[1]} "
               f"passes over: {'ok' if CLUTCH_PIVOT[1] - top + 1 < JAB_BAND[0] else 'FAIL'}; kick band "
               f"{KICK_BAND[0]}..{KICK_BAND[1]} reaches the hurtbox y {CLUTCH_HURT[2]}..{CLUTCH_HURT[3]}: "
               f"{'ok' if KICK_BAND[0] < CLUTCH_HURT[3] else 'FAIL'}")
    btop = _bbox(clutch_broken())[0][1]
    out.append(f"egg_clutch_broken height {CLUTCH_PIVOT[1] - btop + 1} px (target <= 12); no sheen (h/H) "
               f"{'ok' if not any(k in ('h', 'H') for row in clutch_broken().px for k in row) else 'FAIL'}")
    for pid, fn in CLUTCH_PIECES:
        img = fn()
        out.append(f"{pid} contact row {CLUTCH_PIVOT[1]}: "
                   f"{sum(1 for x in range(img.w) if img.px[CLUTCH_PIVOT[1]][x])} px")
    v = crash_vfx()
    out.append(f"chop_crash_burst_peak right of the wall face (x >= {VFX_PIVOT[0]}): "
               f"{sum(1 for y in range(v.h) for x in range(VFX_PIVOT[0], v.w) if v.px[y][x])} px (sparks only)")
    out += [f"KEY {pid} sha256={sha}" for pid, sha in key_sha().items()]
    return out


# ------------------------------------------------------------------------------------- the silhouette gate
def _hex(h):
    return tuple(int(h[i:i + 2], 16) for i in (1, 3, 5)) + (255,)


def to_image(img: Can, palette, silhouette=None):
    from PIL import Image
    pal = {k: _hex(rgb) for (k, rgb, _) in palette}
    out = Image.new("RGBA", (img.w, img.h), (0, 0, 0, 0))
    for y in range(img.h):
        for x in range(img.w):
            k = img.px[y][x]
            if k:
                out.putpixel((x, y), silhouette or pal[k])
    return out


def grid_frame(rel: str, index: int, silhouette=None):
    """One frame of a committed pixel-grid source, every layer composited bottom to top (scale reference only)."""
    from PIL import Image
    g = json.loads((ROOT / rel).read_text(encoding="utf-8"))
    pal = {e["key"]: e["rgba"] for e in g["palette"]}
    w, h = g["canvas"]
    im = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    for layer in g["layers"]:
        for y, row in enumerate(g["frames"][index]["cels"].get(layer) or []):
            for x, k in enumerate(row):
                if k != ".":
                    rgba = tuple(int(pal[k][i:i + 2], 16) for i in (1, 3, 5, 7))
                    if rgba[3]:
                        im.putpixel((x, y), silhouette or rgba)
    return im, g["pivot"]


CARL = "assets/source/characters/carl/carl_h52_locomotion.grid.json"
SCAT = "assets/source/characters/scatterer/scat-01.grid.json"
BROOD = "assets/source/characters/scatterer/brood/brood-01.grid.json"
CHOP = "assets/source/characters/goblin/chopper/chop_01.grid.json"
BARD = "assets/source/characters/goblin/bard/bard_01.grid.json"


def gate_sheets(out_dir: Path) -> list[Path]:
    from PIL import Image, ImageDraw
    out_dir.mkdir(parents=True, exist_ok=True)
    brick = _hex(kit.RAMPS["brick"][3])
    cold = _hex(kit.RAMPS["stone_cold"][1])
    floor_rgb = _hex(kit.RAMPS["floor"][4])
    keys = {pid: to_image(fn(), SCAT_PALETTE if pid.startswith("egg") else CHOP_PALETTE) for pid, fn in PIECES}
    written = []
    pad = 12
    # 1. x4 contact sheet of every key on brick-dark.
    cw, ch = CLUTCH
    vw, vh = VFX
    sheet = Image.new("RGBA", (pad * 5 + 4 * (3 * cw + vw), pad * 2 + 4 * vh), brick)
    x = pad
    for pid, _ in PIECES:
        im = keys[pid]
        sheet.alpha_composite(im.resize((im.width * 4, im.height * 4), Image.NEAREST),
                              (x, pad + 4 * vh - 4 * im.height))
        x += 4 * im.width + pad
    p = out_dir / "keys_x4.png"
    sheet.save(p)
    written.append(p)
    # 2. 1x silhouettes: black on mid grey, white on brick-dark, then colour on brick-dark and on cold stone.
    rows = []
    for ground, sil in (((128, 128, 128, 255), (0, 0, 0, 255)), (brick, (235, 235, 235, 255)), (brick, None),
                        (cold, None)):
        band = Image.new("RGBA", (pad * 5 + 3 * cw + vw, pad * 2 + vh), ground)
        x = pad
        for pid, fn in PIECES:
            im = to_image(fn(), SCAT_PALETTE if pid.startswith("egg") else CHOP_PALETTE, sil)
            band.alpha_composite(im, (x, pad + vh - im.height))
            x += im.width + pad
        rows.append(band)
    sil = Image.new("RGBA", (rows[0].width, sum(r.height for r in rows)))
    for i, r in enumerate(rows):
        sil.paste(r, (0, i * r.height))
    p = out_dir / "silhouette_1x.png"
    sil.save(p)
    written.append(p)
    # 3. The warren nest at 1x: Carl, two Scatterers, the Brood Guardian beside the intact clutch, the damaged and the
    #    broken clutch, on brick-dark and on cold stone; the jab band (red ticks) and the kick band (yellow) at the left.
    W, H = 400, 84
    nest = Image.new("RGBA", (W, H * 2))
    carl, cp = grid_frame(CARL, 0)
    scat, sp = grid_frame(SCAT, 0)
    brood, bp = grid_frame(BROOD, 0)
    for row, ground in enumerate((brick, cold)):
        band = Image.new("RGBA", (W, H), ground)
        d = ImageDraw.Draw(band)
        fl = 72
        d.rectangle([0, fl, W - 1, H - 1], fill=floor_rgb)
        band.alpha_composite(carl, (40 - cp[0], fl - cp[1] - 1))
        for y0, y1, col in ((JAB_BAND[0], JAB_BAND[1], (220, 60, 60, 255)), (KICK_BAND[0], KICK_BAND[1],
                                                                              (230, 210, 80, 255))):
            d.line([4, fl - y1, 4, fl - y0], fill=col)
            d.line([5, fl - y1, 5, fl - y0], fill=col)
        band.alpha_composite(scat, (100 - sp[0], fl - sp[1] - 1))
        band.alpha_composite(scat.transpose(Image.FLIP_LEFT_RIGHT), (130 - (scat.width - 1 - sp[0]), fl - sp[1] - 1))
        band.alpha_composite(brood.transpose(Image.FLIP_LEFT_RIGHT), (190 - (brood.width - 1 - bp[0]), fl - bp[1] - 1))
        for cx, pid in ((240, "egg_clutch_intact"), (300, "egg_clutch_damaged"), (360, "egg_clutch_broken")):
            band.alpha_composite(keys[pid], (cx - CLUTCH_PIVOT[0], fl - CLUTCH_PIVOT[1] - 1))
        for xx in range(232, 392, 2):
            d.point((xx, fl - JAB_BAND[0]), fill=(220, 60, 60, 255))  # the jab band's bottom edge across the clutch
        nest.paste(band, (0, row * H))
    p = out_dir / "warren_nest_1x.png"
    nest.save(p)
    written.append(p)
    p = out_dir / "warren_nest_x3.png"
    nest.resize((nest.width * 3, nest.height * 3), Image.NEAREST).save(p)
    written.append(p)
    # 4. The yard crash at 1x: the Chopper's down key (frame 13) with its nose at a wall, the burst over it, Carl for
    #    scale, on brick-dark; then the same at x3.
    W, H = 260, 100
    crash = Image.new("RGBA", (W, H), brick)
    d = ImageDraw.Draw(crash)
    fl = 88
    d.rectangle([0, fl, W - 1, H - 1], fill=floor_rgb)
    wall_x = 200
    d.rectangle([wall_x, 0, W - 1, fl - 1], fill=_hex(kit.RAMPS["stone"][4]))
    chop, chp = grid_frame(CHOP, 13)
    crash.alpha_composite(carl, (30 - cp[0], fl - cp[1] - 1))
    crash.alpha_composite(chop, (wall_x - 47 - chp[0], fl - chp[1] - 1))
    crash.alpha_composite(keys["chop_crash_burst_peak"], (wall_x - VFX_PIVOT[0], fl - VFX_PIVOT[1] - 1))
    p = out_dir / "yard_crash_1x.png"
    crash.save(p)
    written.append(p)
    p = out_dir / "yard_crash_x3.png"
    crash.resize((W * 3, H * 3), Image.NEAREST).save(p)
    written.append(p)
    # 5. The Bomb Bard 1x check (ENEMY-Q12): Carl, Bard idle (frame 0) and the lit-bomb hold (frame 8) facing Carl, on brick-dark
    #    and on cold stone, at 1x and x3. A check of the committed BARD-01 key, not a redraw.
    W, H = 240, 80
    bard = Image.new("RGBA", (W, H * 2))
    b0, bpv = grid_frame(BARD, 0)
    b8, _ = grid_frame(BARD, 8)
    # The Bard faces Carl (facing -1, as in the yard roster): mirror the frames about the pivot column.
    b0 = b0.transpose(Image.FLIP_LEFT_RIGHT)
    b8 = b8.transpose(Image.FLIP_LEFT_RIGHT)
    bpx = b0.width - 1 - bpv[0]
    for row, ground in enumerate((brick, cold)):
        band = Image.new("RGBA", (W, H), ground)
        ImageDraw.Draw(band).rectangle([0, 70, W - 1, H - 1], fill=floor_rgb)
        band.alpha_composite(carl, (40 - cp[0], 70 - cp[1] - 1))
        band.alpha_composite(b0, (110 - bpx, 70 - bpv[1] - 1))
        band.alpha_composite(b8, (180 - bpx, 70 - bpv[1] - 1))
        bard.paste(band, (0, row * H))
    p = out_dir / "bard_check_1x.png"
    bard.save(p)
    written.append(p)
    p = out_dir / "bard_check_x3.png"
    bard.resize((W * 3, H * 6), Image.NEAREST).save(p)
    written.append(p)
    return written


def main(argv: list[str]) -> None:
    cmd = argv[1] if len(argv) > 1 else "all"
    if cmd == "keys":
        for pid, sha in key_sha().items():
            print(f"KEY {pid} {sha}")
    elif cmd == "measure":
        print("\n".join(measurements()))
    elif cmd == "gate":
        for p in gate_sheets(Path(argv[2])):
            print(p.name)
    elif cmd == "evidence":
        out = ROOT / "docs/evidence/enemy-d"
        files = gate_sheets(out)
        (out / "measurements.txt").write_text("\n".join(measurements()) + "\n", encoding="utf-8")
        names = sorted([p.name for p in files] + ["measurements.txt", "README.md"])
        sums = [f"{hashlib.sha256((out / n).read_bytes()).hexdigest()}  {n}" for n in names if (out / n).is_file()]
        (out / "SHA256SUMS").write_text("\n".join(sums) + "\n", encoding="utf-8")
        print("\n".join(sums))
    else:
        write()


if __name__ == "__main__":
    main(sys.argv)
