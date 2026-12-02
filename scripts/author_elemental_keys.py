#!/usr/bin/env python3
"""ENV-FINISH-ELEMENTAL design keys: the scalded (``burned``) and ``dissolved`` key poses of the goblin and the llama.

Usage:

    python3 scripts/author_elemental_keys.py [--check]

Writes (or, with ``--check``, compares) four key grids (pixel-grid-v1), two frames each:

* ``assets/source/characters/goblin/elemental_keys/goblin_a_burned_keys.grid.json``
* ``assets/source/characters/goblin/elemental_keys/goblin_a_dissolved_keys.grid.json``
* ``assets/source/characters/llama/elemental_keys/llama_burned_keys.grid.json``
* ``assets/source/characters/llama/elemental_keys/llama_dissolved_keys.grid.json``

and the contact sheets ``docs/evidence/env-finish-elemental/keys/elemental_keys_x4.png`` (4x) and
``elemental_keys_x1.png`` (1x, gameplay scale).

Provenance (``docs/02-art/env-finish-elemental-spec.md`` sections 2 and 4): every body pixel starts from an approved frame
(GOB-01 frames 24 and 25 and 22, LLAMA-01 frames 11 and 14), read from the committed grids, never retyped. The scald
blotches, blisters, bones, steam, acid and residue are hand-placed literal stamps in this file. Colours come only from
the approved GOB-02 and LLAMA-02 death palettes, the DOZ-01 steam ramp (``dozer_smoke``) and the HZB-AD1 acid ramp
(``dfx_acid``). No concept pixels, Death Lab pixels or image-model output; nothing is wired into the game.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

GOBLIN_A = ROOT / "assets/source/characters/goblin/goblin_a_h36.grid.json"
GOBLIN_DEATH = ROOT / "assets/source/characters/goblin/death/goblin_a_death_h36.grid.json"
LLAMA = ROOT / "assets/source/characters/llama/llama-01.grid.json"
LLAMA_DEATH = ROOT / "assets/source/characters/llama/death/llama_death_h64.grid.json"
STEAM_SRC = ROOT / "assets/source/enemies/dozer/dozer_smoke.grid.json"
ACID_SRC = ROOT / "assets/source/props/floor01/dfx_acid.grid.json"

OUT_GOBLIN = ROOT / "assets/source/characters/goblin/elemental_keys"
OUT_LLAMA = ROOT / "assets/source/characters/llama/elemental_keys"
SHEET = ROOT / "docs/evidence/env-finish-elemental/keys/elemental_keys_x4.png"
SHEET_X1 = ROOT / "docs/evidence/env-finish-elemental/keys/elemental_keys_x1.png"

Pix = dict  # (x, y) -> palette key
T = "."
SKIN_G = set("asml")
FUR_L = set("asmlLp")


# ------------------------------------------------------------------------------------------- source access ====
def load(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def cel(grid: dict, frame: int, layer: str) -> Pix:
    rows = grid["frames"][frame]["cels"].get(layer)
    out: Pix = {}
    for y, row in enumerate(rows or []):
        for x, c in enumerate(row):
            if c != T:
                out[(x, y)] = c
    return out


def flat(grid: dict, frame: int) -> Pix:
    out: Pix = {}
    for layer in grid["layers"]:
        out.update(cel(grid, frame, layer))
    return out


def palette_of(grid: dict, keys: str | None = None) -> list[dict]:
    """Palette entries copied verbatim from an approved grid (optionally only ``keys``, in source order)."""
    return [dict(e) for e in grid["palette"] if keys is None or e["key"] in keys]


# ------------------------------------------------------------------------------------------------- editing ====
def stamp(rows: list[str], x0: int, y0: int) -> Pix:
    """A literal stamp; '.' and ' ' are transparent."""
    out: Pix = {}
    for dy, row in enumerate(rows):
        for dx, c in enumerate(row):
            if c not in ". ":
                out[(x0 + dx, y0 + dy)] = c
    return out


def recolour_where(pix: Pix, marks: Pix, allowed: set) -> Pix:
    """Recolour ``pix`` with ``marks`` only where the underlying key is in ``allowed``."""
    out = dict(pix)
    for xy, c in marks.items():
        if out.get(xy) in allowed:
            out[xy] = c
    return out


def only_over(marks: Pix, base: Pix, allowed: set) -> Pix:
    return {xy: c for xy, c in marks.items() if base.get(xy) in allowed}


def remap(pix: Pix, table: dict) -> Pix:
    return {xy: table.get(c, c) for xy, c in pix.items()}


def shift(pix: Pix, dx: int, dy: int) -> Pix:
    return {(x + dx, y + dy): c for (x, y), c in pix.items()}


def erase(pix: Pix, cells) -> Pix:
    cells = set(cells)
    return {xy: c for xy, c in pix.items() if xy not in cells}


def rect(x0: int, y0: int, x1: int, y1: int) -> set:
    return {(x, y) for x in range(x0, x1 + 1) for y in range(y0, y1 + 1)}


def outline(pix: Pix, key: str = "K", others: Pix | None = None) -> Pix:
    """Close ``pix`` with a 4-connected ``key`` outline wherever it borders transparency (``others`` counts as filled)."""
    filled = set(pix) | set(others or {})
    out = dict(pix)
    for (x, y) in list(pix):
        for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            if (nx, ny) not in filled:
                out[(nx, ny)] = key
    return out


def clip(pix: Pix, size: tuple[int, int]) -> Pix:
    w, h = size
    return {(x, y): c for (x, y), c in pix.items() if 0 <= x < w and 0 <= y < h}


def rows_of(pix: Pix, size: tuple[int, int]) -> list[str]:
    w, h = size
    grid = [[T] * w for _ in range(h)]
    for (x, y), c in pix.items():
        if 0 <= x < w and 0 <= y < h:
            grid[y][x] = c
    return ["".join(r) for r in grid]


def disjoint(layers: dict[str, Pix], order: list[str]) -> dict[str, Pix]:
    """Upper layers win: a pixel lives in one layer only, except under `gore`. Gore is an overlay, as on GOB-02 and
    LLAMA-02: the layers below it stay complete, so hiding gore (preset 1) leaves a closed, bloodless sprite."""
    taken: set = set()
    out: dict[str, Pix] = {}
    for name in reversed(order):
        out[name] = {xy: c for xy, c in layers.get(name, {}).items() if xy not in taken}
        if name != "gore":
            taken |= set(out[name])
    return out


def grid_doc(asset: str, size, pivot, palette, layers, frames, tags) -> dict:
    return {
        "format": "pixel-grid-v1",
        "name": asset,
        "canvas": list(size),
        "pivot": list(pivot),
        "palette": palette,
        "layers": layers,
        "frames": [
            {"duration_ms": ms, "cels": {name: rows_of(f[name], size) for name in layers}} for ms, f in frames
        ],
        "tags": tags,
    }


# ================================================================================================ GENERATORS ===
# Shared shapes. All are deterministic integer drawings; none uses randomness.
SWAY = (0, 0, 1, 1, 1, 0, 0, -1, -1, -1, 0, 0, 1, 1, 1, 0)


def wisp(x: int, y: int, h: int, lean: int = 1, phase: int = 0) -> Pix:
    """A rising steam wisp. (x, y) is its foot (lowest row); the body is 2 px wide (``/`` lit, ``;`` shade on the
    right), the foot 3 px, the top 2 rows a 1 px ``;`` tip. No outline (DOZ-01 steam rule)."""
    out: Pix = {}
    for i in range(h):
        yy = y - i
        ox = x + lean * SWAY[(i + phase) % len(SWAY)]
        if i >= h - 2:
            out[(ox, yy)] = ";"
            continue
        out[(ox, yy)] = "/"
        out[(ox + 1, yy)] = ";"
        if i == 0:
            out[(ox - 1, yy)] = ";"
    return out


def cloud(discs: list[tuple[int, int, int]]) -> Pix:
    """A billow: union of discs, ``/`` body, ``;`` on the underside and the right edge."""
    cells = {(x, y) for cx, cy, r in discs for x in range(cx - r, cx + r + 1) for y in range(cy - r, cy + r + 1)
             if (x - cx) ** 2 + (y - cy) ** 2 <= r * r + r}
    return {(x, y): (";" if (x, y + 1) not in cells or (x + 1, y) not in cells else "/") for (x, y) in cells}


def pool(x0: int, x1: int, top: int, bottom: int, glints: tuple[int, ...] = (), ripples: tuple = ()) -> Pix:
    """A liquid pool lying on the floor: rounded ends, ``$`` rim, ``'`` lit surface, ``&`` body, ``(`` glints on the
    surface, ``'`` ripple dashes ``(x, y, length)`` inside."""
    cells = set()
    for y in range(top, bottom + 1):
        inset = max(0, top + 2 - y) * 2
        cells |= {(x, y) for x in range(x0 + inset, x1 - inset + 1)}
    out: Pix = {}
    for (x, y) in cells:
        if (x - 1, y) not in cells or (x + 1, y) not in cells or y == bottom:
            out[(x, y)] = "$"
        elif (x, y - 1) not in cells:
            out[(x, y)] = "'"
        else:
            out[(x, y)] = "&"
    for gx in glints:
        top_y = min(y for (x, y) in cells if x == gx)
        out[(gx, top_y)] = "("
    for rx, ry, n in ripples:
        for x in range(rx, rx + n):
            if out.get((x, ry)) == "&":
                out[(x, ry)] = "'"
    return out


def bubble(x: int, y: int, big: bool = False) -> Pix:
    """A bubble breaking the surface: a 3x3 ring (big) or a 2 px bead, ``(`` lit and ``'`` body."""
    if big:
        return stamp([".(.", "'.(", ".'."], x, y)
    return stamp(["(", "'"], x, y)


def no_cover(pix: Pix, body: Pix, below: int = 10**6) -> Pix:
    """Keep the pixels of ``pix`` that do not cover ``body`` (rows at or below ``below`` may cover it)."""
    return {xy: c for xy, c in pix.items() if xy not in body or xy[1] >= below}


def waterline(body: Pix, line: dict[int, int], band: int, table: dict) -> Pix:
    """Recolour the ``band`` rows of ``body`` just above the pool surface ``line[x]`` (acid wetting the body)."""
    out = dict(body)
    for (x, y), c in body.items():
        wl = line.get(x)
        if wl is not None and wl - band <= y < wl:
            out[(x, y)] = table.get(c, c)
    return out


def rib(x: int, y: int, h: int, key: str, flip: bool = False) -> Pix:
    """One standing rib, ``h`` px tall, bowed like ``)`` (``(`` when flipped): 0, 1, 2 px out at mid height, back at
    the foot (bone key only; outline it after)."""
    out: Pix = {}
    for i in range(h):
        t = i / max(1, h - 1)
        dx = 2 if 0.3 <= t <= 0.7 else (1 if 0.1 <= t <= 0.9 else 0)
        out[(x + (-dx if flip else dx), y + i)] = key
    return out


def bones(parts: list[Pix]) -> Pix:
    """Union of bone strokes closed with a 4-connected ``K`` outline."""
    pix: Pix = {}
    for p in parts:
        pix.update(p)
    return outline(pix, "K")


def surface_of(acid: Pix) -> dict[int, int]:
    line: dict[int, int] = {}
    for (x, y) in acid:
        line[x] = min(y, line.get(x, 10**6))
    return line


# ====================================================================================================== GOBLIN ===
G_SIZE = (64, 56)
G_PIVOT = (28, 55)
G_PALLOR = {"a": "s", "s": "m", "m": "l"}  # boiled skin: one ramp step paler, the highlight kept
G_WET = {"K": "$", "a": "$", "s": "&", "m": "'", "l": "'", "r": "$", "t": "&", "u": "&", "x": "$", "y": "&"}


def goblin_palettes() -> tuple[list[dict], list[dict]]:
    death = load(GOBLIN_DEATH)
    steam = {e["name"]: e for e in load(STEAM_SRC)["palette"]}
    acid = {e["name"]: e for e in load(ACID_SRC)["palette"]}
    burned = palette_of(death) + [dict(steam["steam_0"]), dict(steam["steam_1"])]
    dissolved = palette_of(death, "KasmlrtuwFGHVvBP") + [
        dict(acid["acid_0_deep"]), dict(acid["acid_2_mid"]), dict(acid["acid_3_light"]),
        dict(acid["acid_4_lit"], accent=True),
    ]
    return burned, dissolved


def scald(body: Pix, pallor: dict, skin: set, raw: list[tuple[list[str], int, int]],
          blisters: list[tuple[int, int]], blister_key: str) -> tuple[Pix, Pix]:
    """Boil a body: pale the skin ramp, put blister beads on the body layer (visible at every preset) and raw
    patches on the gore layer (only over skin)."""
    skin_cells = {xy for xy, c in body.items() if c in skin}
    out = {xy: (pallor.get(c, c) if xy in skin_cells else c) for xy, c in body.items()}
    for xy in blisters:
        if xy in skin_cells:
            out[xy] = blister_key
    gore: Pix = {}
    for rows, x, y in raw:
        gore.update({xy: c for xy, c in stamp(rows, x, y).items() if xy in skin_cells and xy not in blisters})
    return out, gore


RAW_A = ["RR.", "RPR", ".RB"]
RAW_B = [".RR", "RRB"]
RAW_C = ["RR", "BR"]
RAW_D = ["RRR", "BRP", ".B."]


def goblin_burned_key() -> dict[str, Pix]:
    """KEY GB1 scald_kneel: GOB-01 frame 24 (kneeling on the club), skin boiled pale, eyes cooked white, raw patches,
    steam wrapped round the back and the knees, wisps rising off the head, shoulder and arm."""
    g = load(GOBLIN_A)
    # x wood_dark -> r rag_dark keeps the atlas at 20 colours (the CF02 slammed sheet also has no x).
    body = remap(cel(g, 24, "body"), {"e": "w", "x": "r"})
    weapon = remap(cel(g, 24, "weapon"), {"x": "r"})
    body, gore = scald(
        body, G_PALLOR, SKIN_G,
        raw=[(RAW_A, 27, 26), (RAW_C, 23, 29), (RAW_B, 36, 31), (RAW_C, 31, 39), (RAW_D, 35, 41), (RAW_B, 26, 53),
             (RAW_C, 18, 53)],
        blisters=[(30, 27), (25, 31), (33, 29), (39, 32), (32, 42), (22, 54), (30, 54)], blister_key="w")
    steam = cloud([(10, 49, 3), (6, 52, 3), (14, 52, 3), (18, 50, 2), (44, 53, 2), (49, 53, 2)])
    steam = no_cover(steam, body | weapon)
    for x, y, h, lean, ph in [(29, 23, 13, 1, 0), (37, 24, 10, -1, 3), (21, 33, 9, 1, 6), (41, 40, 8, -1, 1),
                              (13, 39, 9, 1, 4)]:
        steam.update(no_cover(wisp(x, y, h, lean, ph), body | weapon))
    return {"body": body, "weapon": weapon, "gore": gore, "steam": steam}


def goblin_burned_end() -> dict[str, Pix]:
    """KEY GB2 scalded_remains (hold): GOB-01 frame 25 corpse, boiled pale and blistered, five wisps rising."""
    g = load(GOBLIN_A)
    body = cel(g, 25, "body")
    weapon = cel(g, 25, "weapon")
    body, gore = scald(
        body, G_PALLOR, SKIN_G,
        raw=[(RAW_A, 10, 48), (RAW_B, 14, 51), (RAW_C, 25, 49), (RAW_D, 36, 45), (RAW_C, 40, 51)],
        blisters=[(13, 49), (17, 50), (28, 50), (38, 49), (42, 47), (11, 52)], blister_key="w")
    steam: Pix = {}
    for x, y, h, lean, ph in [(11, 45, 15, 1, 0), (19, 44, 11, -1, 2), (29, 46, 13, 1, 5), (38, 42, 14, -1, 1),
                              (45, 44, 9, 1, 3)]:
        steam.update(no_cover(wisp(x, y, h, lean, ph), body | weapon))
    return {"body": body, "weapon": weapon, "gore": gore, "steam": steam}


def goblin_dissolved_key() -> dict[str, Pix]:
    """KEY GD1 dissolve_slump: GOB-01 frame 22 (down) settled 2 px into a bubbling pool; the acid creeps up the body,
    shin and cheek bone show through eaten skin, drips run back into the pool."""
    g = load(GOBLIN_A)
    body = remap(cel(g, 22, "body"), {"o": "a", "e": "w"})
    weapon = cel(g, 22, "weapon")
    acid = pool(1, 62, 53, 55, glints=(9, 30, 48), ripples=((12, 54, 4), (36, 54, 5)))
    body = waterline(body, surface_of(acid), 2, G_WET)
    body.update(stamp(["KwwK", "KwwK", ".KK."], 38, 44))      # shin bone through the knee
    body.update(stamp(["Kw", "ww", "KK"], 12, 47))            # cheek bone
    body.update(stamp(["KwK", "KwK"], 25, 48))                # rib through the rag
    acid.update(bubble(6, 50, True) | bubble(20, 51) | bubble(32, 50, True) | bubble(58, 50, True))
    acid.update(stamp(["&", "&"], 16, 51) | stamp(["&", "&"], 35, 51) | stamp(["&"], 43, 52))   # drips
    gore = stamp(["BB", "BP"], 21, 53) | stamp(["BPB"], 31, 54) | stamp(["BB"], 42, 54)
    body = {xy: c for xy, c in body.items() if xy not in acid}
    weapon = {xy: c for xy, c in weapon.items() if xy not in acid}
    return {"body": body, "weapon": weapon, "gore": gore, "acid": acid}


GOBLIN_SKULL = [
    "..KKKKK..",
    ".KwwwwwK.",
    "KwKKwKKwK",
    "KwKKwKKwK",
    "KwwwKwwwK",
    ".KwKwKwK.",
    "..KKKKK..",
]
GOBLIN_RIBS = [
    "KK..KK..KK",
    "wK..wK..wK",
    "wK..wK..wK",
    "Kw.KKw.KKw",
    ".wKK.wKK.w",
]


def goblin_dissolved_end() -> dict[str, Pix]:
    """KEY GD2 dissolved_residue (hold): a pool with a sludge mound; the skull half sunk, the ribs sticking up, a rag
    scrap afloat. The pineapple club stays exactly where the slump key (GD1, GOB-01 frame 22) holds it, its foot sunk
    in the pool: the club never moves in the dissolve (ELEM-AD10)."""
    g = load(GOBLIN_A)
    pine = cel(g, 22, "weapon")
    acid = pool(3, 62, 51, 55, glints=(8, 27, 41), ripples=((10, 53, 5), (30, 54, 6), (42, 53, 3)))
    mound = {(x, y): ("'" if y == 48 else ("$" if x in (13, 39) else "&")) for x in range(13, 40)
             for y in range(48, 51) if not (y == 48 and (x < 16 or x > 36))}
    acid.update(mound)
    pine = {xy: c for xy, c in pine.items() if xy not in acid}   # the foot of the club lies under the acid
    ribs = bones([rib(22, 43, 7, "w"), rib(27, 42, 8, "w"), rib(32, 44, 6, "w")])
    body = stamp(GOBLIN_SKULL, 9, 45) | ribs | stamp([".KKK", "KtuK", "KutK"], 40, 49)
    body.update(stamp(["sm", "ms"], 17, 50) | stamp(["ms", ".s"], 37, 50) | stamp(["ss"], 26, 52))   # skin shreds in the soup
    body = {xy: c for xy, c in body.items() if xy not in acid or c in "sm"}
    acid = {xy: c for xy, c in acid.items() if xy not in body}
    acid.update(bubble(20, 46, True) | bubble(36, 47) | bubble(47, 48))
    acid = {xy: c for xy, c in acid.items() if xy not in body and xy not in pine}
    gore = stamp(["BB"], 20, 53) | stamp(["BPB"], 29, 52)
    gore = {xy: c for xy, c in gore.items() if xy in acid}
    return {"body": body, "weapon": pine, "gore": gore, "acid": acid}


# ======================================================================================================= LLAMA ===
L_SIZE = (96, 72)
L_PIVOT = (44, 71)
L_SODDEN = {"L": "l", "l": "m"}  # wet, scalded coat: the light fur one step darker
L_WET = {"K": "$", "a": "$", "s": "&", "m": "&", "l": "'", "L": "'", "p": "$", "h": "$"}
SLOUGH_A = ["..ggg..", ".ggggg.", "gggggp.", ".pgggp.", "..pp..."]
SLOUGH_B = [".ggg", "gggg", "gggp", ".pp."]
SLOUGH_C = ["ggg.", "gggg", ".pgg", "..p."]
WEEP = ["BP", ".B"]


def llama_palettes() -> tuple[list[dict], list[dict]]:
    death = load(LLAMA_DEATH)
    steam = {e["name"]: e for e in load(STEAM_SRC)["palette"]}
    acid = {e["name"]: e for e in load(ACID_SRC)["palette"]}
    burned = palette_of(death, "KasmlLphTtogerROBP") + [dict(steam["steam_0"]), dict(steam["steam_1"])]
    dissolved = palette_of(death, "KasmlLphTterROBP") + [
        dict(acid["acid_0_deep"]), dict(acid["acid_2_mid"]), dict(acid["acid_3_light"]),
        dict(acid["acid_4_lit"], accent=True),
    ]
    return burned, dissolved


def slough(body: Pix, patches: list[tuple[list[str], int, int]], weeps: list[tuple[int, int]]) -> tuple[Pix, Pix]:
    """Sodden coat plus sloughed patches. The body layer gets the bald patch (``s`` shade inside a ``p`` mange rim, so
    preset 1 still reads the scald without any red); the gore layer lays the raw ``g`` skin over it, with weeping
    over some patches (presets 2 to 4)."""
    fur = {xy for xy, c in body.items() if c in FUR_L}
    out = {xy: (L_SODDEN.get(c, c) if xy in fur else c) for xy, c in body.items()}
    gore: Pix = {}
    for rows, x, y in patches:
        cells = {xy: c for xy, c in stamp(rows, x, y).items() if xy in fur}
        out.update({xy: ("s" if c == "g" else c) for xy, c in cells.items()})
        gore.update({xy: c for xy, c in cells.items() if c == "g"})
    for x, y in weeps:
        gore.update({xy: c for xy, c in stamp(WEEP, x, y).items() if gore.get(xy) == "g"})
    return out, gore


def llama_burned_key() -> dict[str, Pix]:
    """KEY LB1 scald_rear: LLAMA-01 frame 11 (hurt, reared), coat sodden and sloughing, the gland venting a hot dribble
    and a steam puff from the mouth, steam wrapped round the legs and chest."""
    g = load(LLAMA)
    body = cel(g, 11, "body")
    body, gore = slough(body, [(SLOUGH_B, 54, 9), (SLOUGH_A, 48, 22), (SLOUGH_A, 27, 38), (SLOUGH_A, 39, 41),
                               (SLOUGH_C, 17, 41), (SLOUGH_C, 24, 52)],
                        weeps=[(50, 24), (29, 40), (41, 43)])
    molten = stamp(["RO", "RR", "rR", ".r"], 67, 12)
    steam = cloud([(70, 6, 3), (75, 4, 3), (79, 6, 2)])
    steam.update(cloud([(10, 68, 3), (15, 67, 4), (21, 68, 4), (27, 67, 4), (33, 68, 4), (39, 67, 4), (45, 68, 4),
                        (51, 67, 4), (57, 68, 4), (62, 69, 3)]))
    steam = no_cover(steam, body, below=68)
    for x, y, h, lean, ph in [(20, 33, 12, 1, 0), (33, 32, 10, -1, 3), (44, 30, 14, 1, 6), (41, 14, 10, -1, 2),
                              (58, 2, 3, 1, 0)]:
        steam.update(no_cover(wisp(x, y, h, lean, ph), body))
    molten = {xy: c for xy, c in molten.items() if xy not in steam}
    return {"body": body, "gore": gore, "molten": molten, "steam": steam}


def llama_burned_end() -> dict[str, Pix]:
    """KEY LB2 scalded_remains (hold): LLAMA-01 frame 14 (down), coat sodden and sloughed, the gland drained into a
    crusting dribble at the mouth, five wisps rising."""
    g = load(LLAMA)
    body = cel(g, 14, "body")
    body, gore = slough(body, [(SLOUGH_A, 25, 56), (SLOUGH_B, 40, 58), (SLOUGH_A, 51, 59), (SLOUGH_C, 64, 62),
                               (SLOUGH_C, 17, 61)],
                        weeps=[(27, 57), (53, 60)])
    molten = stamp([".rRr.", "rROOr", "KrrrK"], 86, 69)
    molten = {xy: c for xy, c in molten.items() if xy not in body or c in "rRO"}
    steam: Pix = {}
    for x, y, h, lean, ph in [(22, 54, 14, 1, 0), (34, 52, 12, -1, 2), (47, 52, 16, 1, 5), (61, 56, 12, -1, 1),
                              (74, 58, 11, 1, 3)]:
        steam.update(no_cover(wisp(x, y, h, lean, ph), body | molten))
    return {"body": body, "gore": gore, "molten": molten, "steam": steam}


LLAMA_RIB_HOLE = [
    ".KKKKKKK.",
    "KeKeKeKeK",
    "KeKeKeKeK",
    "KeKeKeKeK",
    ".KKKKKKK.",
]


def llama_dissolved_key() -> dict[str, Pix]:
    """KEY LD1 dissolve_slump: LLAMA-01 frame 14 settled 2 px into a wide bubbling pool; acid creeping up the flank,
    ribs through a hole in the coat, the gland fizzing hot at the mouth."""
    g = load(LLAMA)
    body = remap(cel(g, 14, "body"), {"o": "a", "g": "a"})
    acid = pool(6, 93, 68, 71, glints=(14, 40, 66), ripples=((18, 70, 6), (46, 70, 8), (70, 70, 5)))
    body = waterline(body, surface_of(acid), 2, L_WET)
    body.update(stamp(LLAMA_RIB_HOLE, 38, 59))
    body.update(stamp(["KeK", "KeK"], 74, 63))   # neck vertebra
    molten = stamp([".OO.", "ROOR", ".RR."], 91, 64)
    acid.update(bubble(20, 64, True) | bubble(52, 65) | bubble(64, 64, True) | bubble(88, 63, True))
    gore = stamp(["BBP"], 30, 68) | stamp(["BB"], 58, 69) | stamp(["PB"], 45, 68)
    body = {xy: c for xy, c in body.items() if xy not in acid}
    molten = {xy: c for xy, c in molten.items() if xy not in acid and xy not in body}
    acid = {xy: c for xy, c in acid.items() if xy not in molten}
    return {"body": body, "gore": gore, "molten": molten, "acid": acid}


LLAMA_SKULL = [
    "...KKKKKKK....",
    "..KeeeeeeeKK..",
    ".KeKKKeeeeeeK.",
    "KeeKKKeeeeeTTK",
    ".KeeeeeeeeKTtK",
    "..KKKKKKKKKKK.",
]
LLAMA_RIBS = [
    ".KK...KK...KK...KK.",
    "KeK..KeK..KeK..KeK.",
    "KeK..KeK..KeK..KeK.",
    "KeK..KeK..KeK..KeK.",
    ".KeK..KeK..KeK..KeK",
    "..Ke...Ke...Ke...Ke",
]
LLAMA_SPINE = ["KKKKKKKKKKK", "KeeKeeKeeKe", "KKKKKKKKKKK"]


def llama_dissolved_end() -> dict[str, Pix]:
    """KEY LD2 dissolved_residue (hold): a wide pool with a sludge mound; ribcage arcs standing up, the spine, the long
    skull with its teeth, a wool tuft afloat; the drained gland crusts and still glows at the edge."""
    acid = pool(4, 90, 67, 71, glints=(12, 36, 60, 80), ripples=((16, 69, 6), (40, 70, 8), (66, 69, 6)))
    mound = {(x, y): ("'" if y == 65 else "&") for x in range(24, 76) for y in range(65, 67)
             if not (y == 65 and (x < 27 or x > 72))}
    acid.update(mound)
    ribs = bones([rib(29, 57, 9, "e"), rib(34, 56, 10, "e"), rib(39, 56, 10, "e"), rib(44, 58, 8, "e")])
    body = ribs | stamp(LLAMA_SPINE, 48, 63) | stamp(LLAMA_SKULL, 60, 61)
    body.update(stamp([".KKK.", "KLlLK", "KlmlK"], 12, 64))
    body.update(stamp(["mm", "sm"], 22, 68) | stamp(["ss"], 52, 69))
    body = {xy: c for xy, c in body.items() if xy not in acid or c in "msl"}
    molten = stamp([".KrrK", "KrROr", "rROOr"], 84, 64)
    acid = {xy: c for xy, c in acid.items() if xy not in body and xy not in molten}
    acid.update({xy: c for xy, c in (bubble(24, 61, True) | bubble(46, 62) | bubble(80, 62, True)).items()
                 if xy not in body and xy not in molten})
    gore = {xy: c for xy, c in (stamp(["BB"], 40, 69) | stamp(["BPB"], 62, 68)).items() if xy in acid}
    return {"body": body, "gore": gore, "molten": molten, "acid": acid}


# ====================================================================================================== OUTPUT ===
def build() -> dict[Path, dict]:
    gb, gd = goblin_palettes()
    lb, ld = llama_palettes()
    out: dict[Path, dict] = {}

    def two(path, asset, size, pivot, pal, layers, k, e, tag_k, tag_e):
        accents = {p["key"] for p in pal if p.get("accent")}
        frames = [(100, despeckle(disjoint({n: clip(v, size) for n, v in k.items()}, layers), layers, accents)),
                  (100, despeckle(disjoint({n: clip(v, size) for n, v in e.items()}, layers), layers, accents))]
        used = {c for _ms, f in frames for cel_ in f.values() for c in cel_.values()}
        pal = [p for p in pal if p["key"] in used]
        tags = [{"name": tag_k, "from": 0, "to": 0, "direction": "forward"},
                {"name": tag_e, "from": 1, "to": 1, "direction": "forward"}]
        out[path] = grid_doc(asset, size, pivot, pal, layers, frames, tags)

    two(OUT_GOBLIN / "goblin_a_burned_keys.grid.json", "goblin_a_burned_keys", G_SIZE, G_PIVOT, gb,
        ["body", "weapon", "gore", "steam"], goblin_burned_key(), goblin_burned_end(), "scald_kneel", "scalded_remains")
    two(OUT_GOBLIN / "goblin_a_dissolved_keys.grid.json", "goblin_a_dissolved_keys", G_SIZE, G_PIVOT, gd,
        ["body", "weapon", "acid", "gore"], goblin_dissolved_key(), goblin_dissolved_end(), "dissolve_slump",
        "dissolved_residue")
    two(OUT_LLAMA / "llama_burned_keys.grid.json", "llama_burned_keys", L_SIZE, L_PIVOT, lb,
        ["body", "gore", "molten", "steam"], llama_burned_key(), llama_burned_end(), "scald_rear", "scalded_remains")
    two(OUT_LLAMA / "llama_dissolved_keys.grid.json", "llama_dissolved_keys", L_SIZE, L_PIVOT, ld,
        ["body", "acid", "gore", "molten"], llama_dissolved_key(), llama_dissolved_end(), "dissolve_slump",
        "dissolved_residue")
    return out


NB8 = ((-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1))


def despeckle(layers: dict[str, Pix], order: list[str], accents: set, passes: int = 4) -> dict[str, Pix]:
    """Lint hygiene of the keys: an orphan (a non-accent pixel with no same-key pixel among its 8 neighbours) takes the
    commonest neighbouring key of its own layer (an overlay pixel with no neighbour in its layer is dropped); an
    isolated pixel is dropped. Same rule as the GOB-01 authoring."""
    layers = {n: dict(v) for n, v in layers.items()}
    for _ in range(passes):
        comp: Pix = {}
        owner: dict = {}
        for n in order:
            for xy, c in layers[n].items():
                comp[xy] = c
                owner[xy] = n
        changed = False
        for (x, y), c in sorted(comp.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            around = [comp[(x + dx, y + dy)] for dx, dy in NB8 if (x + dx, y + dy) in comp]
            if not around:
                del layers[owner[(x, y)]][(x, y)]
                changed = True
                continue
            if c in accents or c in around:
                continue
            same = [layers[owner[(x, y)]][(x + dx, y + dy)] for dx, dy in NB8
                    if (x + dx, y + dy) in layers[owner[(x, y)]]]
            if same:
                best = sorted(set(same), key=lambda k: (-same.count(k), k))[0]
                layers[owner[(x, y)]][(x, y)] = best
                changed = True
            elif owner[(x, y)] != "body":
                del layers[owner[(x, y)]][(x, y)]
                changed = True
        if not changed:
            break
    return layers


# ------------------------------------------------------------------------------------------- contact sheet ====
CELL = (96, 72)
GAP = 2
SHEET_BG = (36, 30, 46, 255)
CELL_BG = (58, 52, 70, 255)
MUTE = {"R": "B", "P": "B", "b": "B"}


def render_cell(doc: dict, frame: int, preset: int):
    """One key on a CELL-sized tile, bottom-aligned on its contact row, centred on its pivot column. Preset 4 and 3
    show the gore layer, 2 mutes it (R, P, b to B), 1 hides it."""
    from PIL import Image

    pal = {e["key"]: tuple(int(e["rgba"][i:i + 2], 16) for i in (1, 3, 5, 7)) for e in doc["palette"]}
    w, h = doc["canvas"]
    tile = Image.new("RGBA", CELL, CELL_BG)
    ox = CELL[0] // 2 - doc["pivot"][0]
    oy = CELL[1] - h
    for layer in doc["layers"]:
        if layer == "gore" and preset == 1:
            continue
        for y, row in enumerate(doc["frames"][frame]["cels"][layer]):
            for x, c in enumerate(row):
                if c == T:
                    continue
                if layer == "gore" and preset == 2:
                    c = MUTE.get(c, c)
                if 0 <= x + ox < CELL[0]:
                    tile.putpixel((x + ox, y + oy), pal[c])
    return tile


def contact_sheet(docs: list[dict], scale: int):
    """Rows: goblin burned, goblin dissolved, llama burned, llama dissolved. Columns: key and end at preset 4, then
    key and end at preset 1 (gore hidden)."""
    from PIL import Image

    cols = [(0, 4), (1, 4), (0, 1), (1, 1)]
    w = len(cols) * CELL[0] + (len(cols) + 1) * GAP
    h = len(docs) * CELL[1] + (len(docs) + 1) * GAP
    sheet = Image.new("RGBA", (w, h), SHEET_BG)
    for r, doc in enumerate(docs):
        for c, (frame, preset) in enumerate(cols):
            sheet.paste(render_cell(doc, frame, preset), (GAP + c * (CELL[0] + GAP), GAP + r * (CELL[1] + GAP)))
    return sheet.resize((w * scale, h * scale), Image.NEAREST)


def dump(doc: dict) -> str:
    return json.dumps(doc, indent=2) + "\n"


def main(argv: list[str]) -> int:
    check = "--check" in argv
    docs = build()
    bad = 0
    for path, doc in docs.items():
        text = dump(doc)
        if check:
            if not path.exists() or path.read_text(encoding="utf-8") != text:
                print(f"DIFFERS {path.relative_to(ROOT)}")
                bad += 1
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
            print(f"wrote {path.relative_to(ROOT)}")
    if not check:
        SHEET.parent.mkdir(parents=True, exist_ok=True)
        ordered = list(docs.values())
        contact_sheet(ordered, 4).save(SHEET, optimize=False)
        contact_sheet(ordered, 1).save(SHEET_X1, optimize=False)
        print(f"wrote {SHEET.relative_to(ROOT)} and {SHEET_X1.name}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
