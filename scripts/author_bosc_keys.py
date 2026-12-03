#!/usr/bin/env python3
"""Authoring record for BOSC-D: the two route-C keys of the Ball of Swine's 960 px arena (room 18, ``bos``).

Route C (kit-extension environment pieces, ``docs/07-agents/pixel-art-pipeline.md``): the design step draws the hero key
of the new mechanism and of the new breakable, passes the silhouette gate, and writes the frame lists for BOSC-ART.
Two keys share one atlas (canvas 32 x 216, top-left aligned like ``bos_props``):

- ``bosc_gate_panel``      32 x 160, the central drop gate's panel: two cool-iron stiles, three timber planks, four
                           riveted iron bands and a heavy blunt iron shoe. The sim column is 32 px wide
                           (``drop_gate.x``); the shoe's bottom row is the gate's bottom edge (the sim's ``bottom``).
- ``bosc_support_intact``  24 x 216, the outer support: a rough timber shore post on a stone footing, an iron band at
                           the top, the chain tie's ring above it, and a rotten, split stretch at kick height (20..52 px
                           over the floor) bound by a cracked iron band. Bottom row = the floor contact row.

Palette: ``floor01-catacomb-v2`` ramps only (stone_cold, iron, brass, wood, stone, mortar, lichen); no new colour.
Plain and practical: no text, no faces, no symbols, no spikes. Every pixel comes from rules (shapes, ramps, a hash
noise); nothing is traced or resampled. Light from the upper left.

    python3 scripts/author_bosc_keys.py            # grid + .ase + manifest, key pins
    python3 scripts/author_bosc_keys.py keys       # the key pins only
    python3 scripts/author_bosc_keys.py measure    # the key measurements
    python3 scripts/author_bosc_keys.py gate DIR   # the silhouette gate sheets (x4, 1x, silhouettes, scale composite)
    python3 scripts/author_bosc_keys.py evidence   # docs/evidence/bosc-d: the sheets, measurements.txt, SHA256SUMS
"""
from __future__ import annotations

import hashlib
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import author_floor01_kit as kit  # noqa: E402  (kit palette ramps and the grid writer)
from author_bosart import Pix  # noqa: E402  (the same (ramp, index) canvas as the BOS-ART weight)

RAMPS = kit.RAMPS
SRC = ROOT / "assets/source/props/floor01"
STEM = "bosc_keys"
CANVAS = (32, 216)
GATE_W, GATE_H = 32, 160
SUP_W, SUP_H = 24, 216
SHOE = 14                      # the gate's iron shoe rows (bottom)
BANDS = (12, 48, 84, 120)      # the gate's band tops (4 rows each)
ROT = (164, 196)               # support rows of the rotten stretch (52..20 px over the floor)
ALLOWED_RAMPS = ("stone_cold", "iron", "brass", "wood", "stone", "mortar", "lichen")


def rnd(*key) -> float:
    h = hashlib.sha256("|".join(map(str, ("bosckeys",) + key)).encode()).digest()
    return h[0] / 255.0


# ------------------------------------------------------------------------------------------------ the gate
def gate_panel() -> Pix:
    c = Pix(GATE_W, GATE_H)
    body_end = GATE_H - SHOE                                       # rows 0..145 stiles and planks
    # Timber planks between the stiles: three 8 px planks, seams at x 11/12 and 19/20, grain by hash.
    for y in range(body_end):
        for x in range(4, 28):
            plank = (x - 4) // 8
            v = (3, 2.6, 2.2)[plank]                               # the left plank catches the light
            if (x - 4) % 8 == 0:
                v += 0.8                                           # each plank's lit left arris
            if (x - 4) % 8 == 7:
                v = 0.6                                            # the seam shadow
            g = rnd("grain", x, y // 3)
            if g > 0.86:
                v -= 1
            elif g < 0.05:
                v += 1
            if rnd("knot", plank, y // 23) > 0.93 and (x - 4) % 8 in (3, 4) and y % 23 in (9, 10):
                v = 0                                              # a knot
            c.put(x, y, "wood", v)
    # The stiles: cool iron, lit outer-left edge, dark inner edge, a guide groove.
    for y in range(body_end):
        for x, v in ((0, 2), (1, 4), (2, 3), (3, 1), (28, 1), (29, 3), (30, 2), (31, 0)):
            c.put(x, y, "stone_cold", v)
        if y % 9 == 4:
            c.put(1, y, "stone_cold", 3)                           # wear on the lit face
    # Riveted bands across the planks.
    for top in BANDS:
        for y in range(top, top + 4):
            for x in range(0, GATE_W):
                v = {0: 4, 1: 3, 2: 2, 3: 1}[y - top]
                if x >= 28:
                    v = max(0, v - 1)
                if x == 0:
                    v = max(0, v - 1)
                c.put(x, y, "stone_cold", v)
        for x in (7, 15, 23):                                      # one rivet per plank, brass-capped on the lit side
            c.put(x, top + 1, "brass", 5 if x == 7 else 4)
            c.put(x + 1, top + 1, "iron", 3)
            c.put(x, top + 2, "iron", 2)
        c.put(4, top + 4, "wood", 0)                               # the band's shadow under its lit end
    # Cap band at the top (it slides into the housing).
    for y in range(0, 4):
        for x in range(GATE_W):
            c.put(x, y, "stone_cold", (3, 4, 2, 1)[y] if x < 30 else 0)
    # The shoe: heavy, blunt, chamfered bottom corners; a lit top arris and a dark contact row.
    for y in range(body_end, GATE_H):
        r = y - body_end
        inset = 1 if r >= SHOE - 2 else 0
        for x in range(inset, GATE_W - inset):
            v = 2
            if r == 0:
                v = 4
            elif r == 1:
                v = 3
            elif r >= SHOE - 4:
                v = 1
            if x < 2:
                v += 1
            if x >= GATE_W - 2:
                v -= 1
            if v == 2 and rnd("pit", x // 2, r) > 0.88:
                v = 1
            c.put(x, y, "stone_cold", v)
    for x in range(1, GATE_W - 1):
        c.put(x, GATE_H - 1, "stone_cold", 0)                      # the gate's bottom edge, the darkest row
    for x in range(9, 17):
        c.put(x, GATE_H - 3, "stone_cold", 3)                      # a bright scrape where it met something heavy
    c.put(10, GATE_H - 4, "stone_cold", 4)
    for x in (4, 27):
        c.put(x, body_end + 5, "stone_cold", 4)                    # shoe bolts
        c.put(x, body_end + 6, "stone_cold", 0)
    return c


# --------------------------------------------------------------------------------------------- the support
def _support(damaged: bool = False) -> Pix:
    """The outer support. ``damaged`` is BOSC-ART's second state (the spec's 12.2 row): BOSC-AD-DAMAGE: the split opened to 3 px
    through the rotten stretch with pale fresh-wood lips (the lightest step of the wood ramp) on both sides, the sprung band's
    right half dropped 4 more px and the post above the stretch leaned right (2 px above the stretch, 1 px through its upper
    half). BOSC-Q16: the split carries a lit lip (a bevel, so the kick zone reads at 1x)
    and the footing is cool ``stone_cold`` with ``mortar`` joints (the warm ``stone`` ramp pulled the eye at the floor)."""
    c = Pix(SUP_W, SUP_H)
    x0, x1 = 6, 17                                                 # the post's 12 columns
    # Ring and chain stub at the top (the tie to the weight's chain leaves from here, rows 0..9).
    for x in range(9, 15):
        c.put(x, 0, "iron", 5)
        c.put(x, 6, "iron", 2)
    for y in range(1, 6):
        c.put(8, y, "iron", 4)
        c.put(9, y, "iron", 3)
        c.put(14, y, "iron", 2)
        c.put(15, y, "iron", 1)
    for y in range(7, 10):
        c.put(11, y, "iron", 4)
        c.put(12, y, "iron", 2)
    # The timber post, rows 10..203, rough hewn: the silhouette steps by a pixel here and there.
    for y in range(10, SUP_H - 12):
        jag_l = 1 if rnd("jag_l", y // 7) > 0.8 else 0
        jag_r = 1 if rnd("jag_r", y // 9) > 0.82 else 0
        for x in range(x0 + jag_l, x1 + 1 - jag_r):
            v = 3
            if x == x0 + jag_l:
                v = 1
            elif x == x0 + jag_l + 1:
                v = 4
            elif x == x0 + jag_l + 2:
                v = 4 if rnd("lit", y) > 0.5 else 3
            elif x >= x1 - 1 - jag_r:
                v = 1 if x == x1 - jag_r else 2
            g = rnd("grain", x, y // 4)
            if 2 <= v <= 3 and g > 0.82:
                v -= 1                                             # long grain lines
            c.put(x, y, "wood", v)
    # The iron band at the top, under the ring.
    for y in range(12, 17):
        for x in range(x0 - 1, x1 + 2):
            v = (4, 3, 2, 2, 1)[y - 12]
            if x >= x1:
                v = max(0, v - 1)
            c.put(x, y, "stone_cold", v)
    c.put(x0 + 1, 14, "brass", 4)
    # The rotten stretch at kick height: darker, split, lichen, a cracked iron band holding it.
    r0, r1 = ROT
    for y in range(r0, r1):
        for x in range(x0, x1 + 1):
            p = c.get(x, y)
            if p is None:
                continue
            v = p[1] - 2                                           # BOSC-Q16: the stretch one ramp step darker than before
            if rnd("rot", x, y // 2) > 0.7:
                v -= 1
            c.put(x, y, "wood", max(0, v))
    for y in range(r0, r1):
        split = 11 + (1 if (y - r0) % 11 > 5 else 0)               # a vertical split down the middle
        width = 3 if damaged else 1
        for k in range(width):
            c.put(split + k, y, "wood", 0)
        if (y - r0) % 7 == 3:
            c.put(split + width, y, "wood", 0)
        # BOSC-Q16: a lit lip on the split's right side (one bevel, wood 4) so the crack reads as a crack at 1x.
        lip = split + width + (1 if (y - r0) % 7 == 3 else 0)
        if c.get(lip, y) is not None:
            c.put(lip, y, "wood", 5 if damaged else 4)
        if damaged:                                                # BOSC-AD-DAMAGE: fresh pale wood, 2 px on both lips
            for dx in (1, 2):
                if c.get(split - dx, y) is not None:
                    c.put(split - dx, y, "wood", 5)
                if c.get(lip + dx - 1, y) is not None and dx == 2:
                    c.put(lip + 1, y, "wood", 5)
    for (x, y) in ((x0, r0 + 3), (x0 + 1, r0 + 4), (x0, r0 + 12), (x1, r0 + 20), (x1 - 1, r0 + 21), (x0, r0 + 26)):
        c.px[y][x] = None                                          # bites out of the edges
    for (x, y) in ((x0 + 2, r0 + 6), (x0 + 3, r0 + 6), (x0 + 2, r0 + 7), (x1 - 2, r0 + 15), (x1 - 3, r0 + 16),
                   (x0 + 3, r0 + 24), (x0 + 4, r0 + 25)):
        c.put(x, y, "lichen", 1 if y % 2 else 2)
    band = r0 + 14                                                 # the cracked band, its right half sprung
    drop = 5 if damaged else 1                                     # damaged: the right half dropped 4 more px
    for y in range(band, band + 4):
        for x in range(x0 - 1, 12):
            c.put(x, y, "stone_cold", (4, 3, 2, 1)[y - band])
        for x in range(13 + (2 if damaged else 0), x1 + 2):
            c.put(x, y + drop, "stone_cold", (3, 2, 1, 0)[y - band])
    c.put(12, band + 1, "iron", 1)
    # The stone footing (24 x 12), rows 204..215; the bottom row is the floor contact row. BOSC-Q16: cool stone_cold
    # with mortar joints instead of the warm stone ramp.
    for y in range(SUP_H - 12, SUP_H):
        r = y - (SUP_H - 12)
        inset = 2 if r == 0 else (1 if r == 1 else 0)
        for x in range(inset, SUP_W - inset):
            v = 3
            if r <= 1:
                v = 4
            elif r >= 9:
                v = 1
            if x >= SUP_W - 2:
                v -= 1
            if rnd("stone", x // 3, r // 2) > 0.85:
                v -= 1
            c.put(x, y, "stone_cold", v)
        c.put(inset, y, "stone_cold", 4 if r < 9 else 2)
        c.put(SUP_W - 1 - inset, y, "stone_cold", 1)
    for x in range(SUP_W):
        c.put(x, SUP_H - 1, "mortar", 1)
    for x in range(1, SUP_W - 1):
        c.put(x, SUP_H - 7, "mortar", 3)                           # a mortar course across the footing
    for (x, y0, y1) in ((8, SUP_H - 12, SUP_H - 7), (17, SUP_H - 12, SUP_H - 7), (4, SUP_H - 7, SUP_H - 1),
                        (13, SUP_H - 7, SUP_H - 1), (20, SUP_H - 7, SUP_H - 1)):
        for y in range(y0 + (1 if y0 == SUP_H - 7 else 2), y1):
            c.put(x, y, "mortar", 3)                               # staggered vertical joints
    for x in range(x0, x1 + 1):
        c.put(x, SUP_H - 13, "wood", 0)                            # the post's shadow on the footing
    if damaged:
        lean(c, r0)
    return c


def lean(c: Pix, rot_top: int) -> None:
    """Shift the post rows above the footing right: 2 px above the rotten stretch, 1 px through its upper half (the lean
    of the damaged state). The footing stays put."""
    rows = {}
    for y in range(0, SUP_H - 12):
        rows[y] = list(c.px[y])
        dx = 2 if y < rot_top else (1 if y < rot_top + 16 else 0)
        c.px[y] = [None] * c.w
        for x, p in enumerate(rows[y]):
            if p is not None and 0 <= x + dx < c.w:
                c.px[y][x + dx] = p


def support_intact() -> Pix:
    return _support(False)


def support_damaged() -> Pix:
    return _support(True)


PIECES = [("bosc_gate_panel", gate_panel), ("bosc_support_intact", support_intact)]
SIZES = {"bosc_gate_panel": (GATE_W, GATE_H), "bosc_support_intact": (SUP_W, SUP_H)}


def _framed(img: Pix) -> Pix:
    out = Pix(*CANVAS)
    for y in range(img.h):
        for x in range(img.w):
            out.px[y][x] = img.px[y][x]
    return out


def key_sha() -> dict:
    """The key pins: SHA-256 of each piece's pixel list (the execution's byte-identity check)."""
    return {pid: hashlib.sha256(json.dumps(fn().px).encode()).hexdigest() for pid, fn in PIECES}


def grid() -> dict:
    return kit.grid_from([_framed(fn()) for _, fn in PIECES], layer_names=["main"],
                         durations=[100] * len(PIECES), pivot=(0, 0))


def write() -> None:
    g = grid()
    path = SRC / f"{STEM}.grid.json"
    path.write_text(json.dumps(g, indent=1) + "\n", encoding="utf-8")
    subprocess.run([sys.executable, str(ROOT / "scripts" / "pixel_grid_to_ase.py"), "build", str(path),
                    str(SRC / f"{STEM}.ase")], check=True)
    manifest = {
        "schema_version": 1,
        "id": "floor01_bosc_keys_v1",
        "type": "decor_atlas",
        "source_path": f"assets/source/props/floor01/{STEM}.ase",
        "grid_source": f"assets/source/props/floor01/{STEM}.grid.json",
        "output_atlas": "generated/art/floor01_bosc_keys.png",
        "output_metadata": "generated/art/floor01_bosc_keys.json",
        "palette_id": "floor01-catacomb-v2",
        "frame_size": list(CANVAS),
        "pivot": [0, 0],
        "animation_tags": [],
        "required_alpha": True,
        "owner": "AI-authored environment pixel art (BOSC-D route-C keys: drop-gate panel and outer support, "
                 "designed and drawn by Claude Opus; execution of the other frames follows in BOSC-ART)",
        "tool_version": "LibreSprite=1.3 / Aseprite-compatible",
        "license": "Original repo-specific environment art; no standalone asset reuse license; "
                   "no game/asset-pack distribution rights",
        "review_status": "prototype_fixture_unapproved",
        "provenance": {
            "origin": "The central drop gate's panel and the outer support (timber shore post) of the Ball of Swine's "
                      "960 px arena (BOSC-D keys): cool iron, timber, brass rivets, stone footing; nothing cropped, "
                      "traced or resampled from concept art; no text, logos, brands, faces or likenesses",
            "generator": "Deterministic authoring script scripts/author_bosc_keys.py written by an AI agent "
                         "(route C keys designed and drawn by Claude Opus); no image-model raster output",
            "generated_art": True,
            "publication_scope": "ART-PUBLICATION-ALL-V1 (owner-reported; docs/04-production/rights-and-release.md)",
            "input_reference_ids": [
                "floor01-catacomb-kit/env-kit-v2 (owner-approved ENV-01 kit, 2026-11-16)",
                "floor-01-ball-of-swine-arena-concept (mood reference only; no pixel cropped, traced or resampled)",
            ],
        },
    }
    (ROOT / "assets/manifests/floor01_bosc_keys.json").write_text(json.dumps(manifest, indent=1) + "\n",
                                                                 encoding="utf-8")
    print(f"{STEM}: {[pid for pid, _ in PIECES]} {g['canvas']} {len(g['palette'])} colours")
    for pid, sha in key_sha().items():
        print(f"KEY {pid} {sha}")


# ------------------------------------------------------------------------------------------ measurements
def _luma(rgb) -> float:
    r, g, b = rgb
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def _rgb(p):
    h = RAMPS[p[0]][p[1]]
    return int(h[1:3], 16), int(h[3:5], 16), int(h[5:7], 16)


def _bbox(img: Pix):
    opaque = [(x, y) for y in range(img.h) for x in range(img.w) if img.px[y][x]]
    xs, ys = [p[0] for p in opaque], [p[1] for p in opaque]
    return (min(xs), min(ys), max(xs), max(ys)), len(opaque)


def measurements() -> list[str]:
    out = []
    pal = set()
    for pid, fn in PIECES:
        img = fn()
        cols = {p for row in img.px for p in row if p}
        pal |= cols
        (x0, y0, x1, y1), n = _bbox(img)
        lum = [_luma(_rgb(p)) for row in img.px for p in row if p]
        out.append(f"{pid} {img.w}x{img.h} opaque={n} bbox=({x0},{y0})-({x1},{y1}) colours={len(cols)} "
                   f"mean_luma={sum(lum) / len(lum):.1f} max_luma={max(lum):.0f} ramps={sorted({p[0] for p in cols})}")
    gate = gate_panel()
    out.append(f"bosc_gate_panel bottom edge row {GATE_H - 1} full width: "
               f"{'ok' if all(gate.px[GATE_H - 1][x] for x in range(1, GATE_W - 1)) else 'FAIL'}; "
               f"shoe rows {GATE_H - SHOE}..{GATE_H - 1}; bands at {list(BANDS)}")
    sup = support_intact()
    out.append(f"bosc_support_intact contact row {SUP_H - 1} full width: "
               f"{'ok' if all(sup.px[SUP_H - 1][x] for x in range(SUP_W)) else 'FAIL'}; rotten stretch "
               f"{SUP_H - ROT[1]}..{SUP_H - ROT[0]} px over the floor (sim strut box 0..64)")
    out.append(f"all pieces: {len(pal)} distinct palette entries (per-atlas budget 63); ramps "
               f"{sorted({p[0] for p in pal})}")
    out += [f"KEY {pid} sha256={sha}" for pid, sha in key_sha().items()]
    return out


# ------------------------------------------------------------------------------------- the silhouette gate
def to_image(img: Pix, silhouette=None):
    from PIL import Image
    out = Image.new("RGBA", (img.w, img.h), (0, 0, 0, 0))
    for y in range(img.h):
        for x in range(img.w):
            p = img.px[y][x]
            if p is not None:
                out.putpixel((x, y), silhouette or (_rgb(p) + (255,)))
    return out


def _swine_frame(index: int, silhouette=None):
    """One SWINE-01 frame from the committed pixel-grid source (scale reference only)."""
    from PIL import Image
    g = json.loads((ROOT / "assets/source/characters/swine/swine-01.grid.json").read_text(encoding="utf-8"))
    pal = {e["key"]: e["rgba"] for e in g["palette"]}
    w, h = g["canvas"]
    im = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    for y, row in enumerate(g["frames"][index]["cels"]["body"]):
        for x, k in enumerate(row):
            if k != ".":
                c = pal[k]
                rgba = tuple(int(c[i:i + 2], 16) for i in (1, 3, 5, 7))
                if rgba[3]:
                    im.putpixel((x, y), silhouette or rgba)
    return im


def gate_sheets(out_dir: Path) -> list[Path]:
    """x4 contact (unlit), 1x silhouettes, and a 1x scale composite at the arena's gameplay numbers."""
    from PIL import Image, ImageDraw
    out_dir.mkdir(parents=True, exist_ok=True)
    ground = tuple(int(RAMPS["brick"][3][i:i + 2], 16) for i in (1, 3, 5)) + (255,)
    ims = {pid: to_image(fn()) for pid, fn in PIECES}
    written = []
    # 1. x4 contact sheet, unlit, on catacomb brick-dark.
    pad = 16
    sheet = Image.new("RGBA", (pad * 3 + 4 * (GATE_W + SUP_W), pad * 2 + 4 * SUP_H), ground)
    sheet.alpha_composite(ims["bosc_gate_panel"].resize((GATE_W * 4, GATE_H * 4), Image.NEAREST), (pad, pad))
    sheet.alpha_composite(ims["bosc_support_intact"].resize((SUP_W * 4, SUP_H * 4), Image.NEAREST),
                          (pad * 2 + GATE_W * 4, pad))
    p = out_dir / "keys_x4.png"
    sheet.save(p)
    written.append(p)
    # 2. 1x silhouettes: black on a mid grey and white on the brick-dark ground, plus the keys at 1x.
    grey = (128, 128, 128, 255)
    sil = Image.new("RGBA", (pad * 9 + 3 * (GATE_W + SUP_W), pad * 2 + SUP_H), grey)
    x = pad
    for pid in ("bosc_gate_panel", "bosc_support_intact"):
        sil.alpha_composite(to_image(dict(PIECES)[pid](), (0, 0, 0, 255)), (x, pad + SUP_H - SIZES[pid][1]))
        x += SIZES[pid][0] + pad
    dark = Image.new("RGBA", (pad * 3 + GATE_W + SUP_W, pad * 2 + SUP_H), ground)
    xx = pad
    for pid in ("bosc_gate_panel", "bosc_support_intact"):
        dark.alpha_composite(to_image(dict(PIECES)[pid](), (235, 235, 235, 255)), (xx, pad + SUP_H - SIZES[pid][1]))
        xx += SIZES[pid][0] + pad
    sil.alpha_composite(dark, (x, 0))
    x += dark.width + pad
    for pid in ("bosc_gate_panel", "bosc_support_intact"):
        sil.alpha_composite(ims[pid], (x, pad + SUP_H - SIZES[pid][1]))
        x += SIZES[pid][0] + pad
    p = out_dir / "silhouette_1x.png"
    sil.save(p)
    written.append(p)
    # 3. 1x scale composite on the arena's numbers: the gate column with its bottom at the down (64) and raised (144)
    #    heights, a SWINE-01 roll frame at the gate, a 24 x 52 hero box under the down gate, the ceiling at 224 and the
    #    support at the left alcove. Flat ground, no lighting pass.
    W, H = 420, 300
    floor = 260
    comp = Image.new("RGBA", (W, H), ground)
    d = ImageDraw.Draw(comp)
    floor_rgb = tuple(int(RAMPS["floor"][4][i:i + 2], 16) for i in (1, 3, 5)) + (255,)
    d.rectangle([0, floor, W - 1, H - 1], fill=floor_rgb)
    ceil_rgb = tuple(int(RAMPS["stone_cold"][1][i:i + 2], 16) for i in (1, 3, 5)) + (255,)
    d.rectangle([0, floor - 224 - 8, W - 1, floor - 224 - 1], fill=ceil_rgb)
    panel = ims["bosc_gate_panel"]

    def gate_at(gx, bottom):
        top = floor - bottom - GATE_H
        clip_top = floor - 224                                     # the panel above the ceiling line is hidden
        crop_y = max(0, clip_top - top)
        comp.alpha_composite(panel.crop((0, crop_y, GATE_W, GATE_H)), (gx, top + crop_y))

    gate_at(60, 64)                                                # Down: the hero bypass under the shoe
    gate_at(300, 144)                                              # Raised: the ball rolls under it
    hero = (230, 210, 120, 255)
    d.rectangle([64, floor - 52, 64 + 23, floor - 1], outline=hero)  # a 24 x 52 hero box under the down gate
    roll = _swine_frame(3)
    comp.alpha_composite(roll, (316 - 88, floor - 143 - 1))       # the roll key at the raised gate, pivot on the floor
    sup = ims["bosc_support_intact"]
    comp.alpha_composite(sup, (150, floor - SUP_H))
    d.line([0, floor - 224, 8, floor - 224], fill=(255, 255, 255, 255))
    p = out_dir / "scale_composite_1x.png"
    comp.save(p)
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
            print(p.relative_to(ROOT) if p.is_relative_to(ROOT) else p.name)
    elif cmd == "evidence":
        out = ROOT / "docs/evidence/bosc-d"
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
