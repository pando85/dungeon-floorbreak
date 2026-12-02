#!/usr/bin/env python3
"""ENV-FINISH-ELEMENTAL execution: the in-betweens, the six atlases, their manifests and toolkit configs.

Usage:

    python3 scripts/author_elemental_finish.py all [--check]

Writes (or, with ``--check``, compares) for the six sheets of ``docs/02-art/env-finish-elemental-spec.md`` section 3
(``goblin_{a,b}_burned_h36``, ``goblin_{a,b}_dissolved_h36``, ``llama_burned_h64``, ``llama_dissolved_h64``):

* the pixel-grid-v1 sources (``assets/source/characters/{goblin,llama}/death/*.grid.json``) and their ``.ase`` files,
* the manifests (``assets/manifests/*.json``, with the ``elemental_finish`` block: tick rows, layers, loop lengths),
* the toolkit configs (``*.pixelart.json``) and the frozen-key fixtures (``tests/fixtures/elemental_*_keys.json``).

Provenance (spec sections 2 and 5): the frames marked K are the committed design keys, copied pixel for pixel from
``assets/source/characters/{goblin,llama}/elemental_keys`` (never redrawn); the frames marked I are derived by this
file from the approved GOB-01 / LLAMA-01 frames and from those keys with the same stamps, ramps and palettes the keys
use (``scripts/author_elemental_keys.py``). Goblin B is goblin A plus the GOB-01 B ``accessory`` layer moved with the
head (GOB-02B rules). No concept pixels, Death Lab pixels or image-model output.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import author_elemental_keys as ek  # noqa: E402

Pix = dict
T = "."
NB8 = ek.NB8

GOBLIN_B = ROOT / "assets/source/characters/goblin/goblin_b_h36.grid.json"
KEYS = {
    "goblin_burned": ek.OUT_GOBLIN / "goblin_a_burned_keys.grid.json",
    "goblin_dissolved": ek.OUT_GOBLIN / "goblin_a_dissolved_keys.grid.json",
    "llama_burned": ek.OUT_LLAMA / "llama_burned_keys.grid.json",
    "llama_dissolved": ek.OUT_LLAMA / "llama_dissolved_keys.grid.json",
}


def load(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


GA = load(ek.GOBLIN_A)
GB = load(GOBLIN_B)
LL = load(ek.LLAMA)
KEY_GRIDS = {k: load(p) for k, p in KEYS.items()}


def key_layers(name: str, frame: int) -> dict[str, Pix]:
    """The committed key ``frame`` of key grid ``name`` as ``{layer: Pix}``."""
    g = KEY_GRIDS[name]
    return {layer: ek.cel(g, frame, layer) for layer in g["layers"]}


def src_layers(grid: dict, frame: int, names: tuple[str, ...]) -> dict[str, Pix]:
    return {n: ek.cel(grid, frame, n) for n in names if n in grid["layers"]}


# ------------------------------------------------------------------------------------------------ helpers ====
def squash(pix: Pix, removed: list[int]) -> Pix:
    """Delete the rows ``removed`` and move every row above a deleted one down by the number of deleted rows below it,
    so the bottom stays put (a body folding at the knees; the contact row never moves)."""
    gone = set(removed)
    out: Pix = {}
    for (x, y), c in pix.items():
        if y in gone:
            continue
        out[(x, y + sum(1 for r in removed if r > y))] = c
    return out


def pale(pix: Pix, ramp: dict, where=None) -> Pix:
    """Move skin keys along ``ramp`` (optionally only where ``where(x, y)`` is true)."""
    return {xy: (ramp.get(c, c) if where is None or where(*xy) else c) for xy, c in pix.items()}


def shift_layers(layers: dict[str, Pix], dx: int, dy: int = 0) -> dict[str, Pix]:
    """Every layer moved by ``(dx, dy)``. GOB-01 frame 16's club leaf sits on column 0; the canvas margin of these sheets
    is one column, so the frames derived from it start one column to the right."""
    return {n: ek.shift(p, dx, dy) for n, p in layers.items()}


def under(marks: Pix, *bodies: Pix) -> Pix:
    """``marks`` without the pixels any of ``bodies`` already holds."""
    taken: set = set()
    for b in bodies:
        taken |= set(b)
    return {xy: c for xy, c in marks.items() if xy not in taken}


def finalize(layers: dict[str, Pix], order: list[str], size, accents: set) -> dict[str, Pix]:
    """Clip, make the layers disjoint (gore and an ``accessory`` over the body may overlap) and despeckle."""
    clipped = {n: ek.clip(layers.get(n, {}), size) for n in order}
    return ek.despeckle(ek.disjoint(clipped, order), order, accents)


def rows_of(pix: Pix, size) -> list[str]:
    return ek.rows_of(pix, size)


# -------------------------------------------------------------------------------------------------- goblin ====
G_SIZE, G_PIVOT = ek.G_SIZE, ek.G_PIVOT
G_ORDER_BURNED = ["body", "weapon", "accessory", "gore", "steam"]
G_ORDER_DISSOLVED = ["body", "weapon", "accessory", "acid", "gore"]
HEAD_ROWS = 34  # GOB-01 frame 16: the head and neck end on row 34


def goblin_src(variant: str, frame: int) -> dict[str, Pix]:
    g = GA if variant == "A" else GB
    return src_layers(g, frame, ("body", "weapon", "accessory"))


def g_burned_0(v: str) -> dict[str, Pix]:
    """I 0 scald_contact: GOB-01 frame 16 (hurt) with the steam bank engulfing the legs and the first pallor: one ramp
    step on the face and neck only, two blisters on the cheek."""
    s = goblin_src(v, 16)
    face = lambda x, y: y <= HEAD_ROWS  # noqa: E731
    body = ek.remap(s["body"], {"x": "r"})
    # The face and neck take one ramp step (a to s, s to m, m to l); the rest of the skin only loses its darkest key
    # (the burned palette has no ``a``, spec section 4).
    body = {xy: (ek.G_PALLOR.get(c, c) if face(*xy) else ("s" if c == "a" else c)) for xy, c in body.items()}
    weapon = ek.remap(s["weapon"], {"x": "r"})
    for xy in ((31, 29), (33, 30)):
        if body.get(xy) in ("m", "l"):
            body[xy] = "w"
    bank = ek.cloud([(7, 52, 3), (13, 53, 2), (23, 53, 3), (29, 52, 3), (44, 53, 3), (49, 52, 2)])
    steam = under(bank, body, weapon)
    out = {"body": body, "weapon": weapon, "gore": {}, "steam": steam}
    if "accessory" in s:
        out["accessory"] = pale(s["accessory"], ek.G_PALLOR, face)
    return shift_layers(out, 1)


BUCKLE_CLUB_STEP = (9, 4)  # columns, rows
BUCKLE_16 = [49, 50, 51, 40, 38]  # the rows GOB-01 frame 16 loses when the knees give way (body drops 5 px)


def g_burned_1(v: str) -> dict[str, Pix]:
    """I 1 scald_contact (between 16 and 24): GOB-01 frame 16 with the knees buckled (5 rows folded out of the waist,
    shin and torso, feet kept on row 55), full pallor, blisters and raw patches, the eyes turning white. The club has
    left the hand and moved half of the way toward its planted position in key 0 (ELEM-AD10 keeps it still afterwards
    only in the dissolve; here it is still travelling)."""
    s = {n: squash(p, BUCKLE_16) for n, p in goblin_src(v, 16).items()}
    body = ek.remap(s["body"], {"x": "r"})
    # The club is let go and travels half of the way to where key 0 plants it (about half of the 1 to 19 column travel
    # and of the row travel): the squashed frame 16 club pixels moved as a whole, no new colour.
    weapon = ek.shift(ek.remap(s["weapon"], {"x": "r"}), *BUCKLE_CLUB_STEP)
    body, gore = ek.scald(
        body, ek.G_PALLOR, ek.SKIN_G,
        raw=[(ek.RAW_A, 17, 33), (ek.RAW_C, 24, 35), (ek.RAW_B, 30, 37), (ek.RAW_C, 19, 43), (ek.RAW_D, 20, 52)],
        blisters=[(21, 32), (29, 34), (32, 38), (22, 44), (5, 53), (24, 52)], blister_key="w")
    body[(26, 33)] = "e"  # the near eye half cooked: yellow iris still showing between the white
    bank = ek.cloud([(6, 52, 3), (12, 53, 3), (22, 53, 3), (29, 52, 3), (45, 53, 3), (50, 52, 2), (16, 50, 2)])
    steam = under(bank, body, weapon)
    for x, y, h, lean, ph in [(30, 27, 10, 1, 0), (20, 40, 9, -1, 3)]:
        steam.update(under(ek.wisp(x, y, h, lean, ph), body, weapon))
    out = {"body": body, "weapon": weapon, "gore": gore, "steam": steam}
    if "accessory" in s:
        out["accessory"] = pale(s["accessory"], ek.G_PALLOR)
    return shift_layers(out, 1)


def g_burned_3(v: str) -> dict[str, Pix]:
    """I 3 scald_contact (between 24 and 25): GOB-01 frame 23 (the approved crawl-up pose, played backwards the
    goblin toppling off the club) scalded: full pallor, blisters, raw patches, a steam bank on the floor and wisps.
    The pineapple club already lies where frame 25 leaves it."""
    s = goblin_src(v, 23)
    body = ek.remap(s["body"], {"x": "r"})
    weapon = ek.remap(s["weapon"], {"x": "r"})
    body, gore = ek.scald(
        body, ek.G_PALLOR, ek.SKIN_G,
        raw=[(ek.RAW_A, 25, 32), (ek.RAW_C, 31, 35), (ek.RAW_B, 22, 41), (ek.RAW_D, 27, 44), (ek.RAW_C, 16, 52),
             (ek.RAW_B, 40, 51)],
        blisters=[(22, 31), (30, 34), (33, 37), (28, 43), (17, 53), (44, 50), (29, 40)], blister_key="w")
    bank = ek.cloud([(9, 53, 3), (13, 55, 2), (33, 55, 3), (49, 54, 2), (36, 54, 2)])
    steam = under(bank, body, weapon)
    for x, y, h, lean, ph in [(24, 28, 10, 1, 0), (35, 31, 8, -1, 3), (30, 41, 7, 1, 5)]:
        steam.update(under(ek.wisp(x, y, h, lean, ph), body, weapon))
    out = {"body": body, "weapon": weapon, "gore": gore, "steam": steam}
    if "accessory" in s:
        out["accessory"] = pale(s["accessory"], ek.G_PALLOR)
    return out


REMAINS_WISPS = [(11, 45, 15, 1, 0), (19, 44, 11, -1, 2), (29, 46, 13, 1, 5), (38, 42, 14, -1, 1), (45, 44, 9, 1, 3)]


def g_burned_remains(v: str, drift: int, steam_on: bool = True) -> dict[str, Pix]:
    """The remains key with its five wisps drifted ``drift`` steps along the sway (same columns); ``steam_on`` False is
    the cooled frame (an empty steam layer). Body, weapon and gore are the key's, pixel for pixel."""
    k = key_layers("goblin_burned", 1)
    out = {"body": dict(k["body"]), "weapon": dict(k["weapon"]), "gore": dict(k["gore"]), "steam": {}}
    if steam_on:
        for x, y, h, lean, ph in REMAINS_WISPS:
            out["steam"].update(under(ek.wisp(x, y, h, lean, ph + drift), k["body"], k["weapon"]))
    s = goblin_src(v, 25)
    if "accessory" in s:
        out["accessory"] = pale(s["accessory"], ek.G_PALLOR)
    return out


def g_burned_key(v: str, frame: int) -> dict[str, Pix]:
    """K frames: the committed key (frame 0 is ``scald_kneel`` from GOB-01 24, frame 1 ``scalded_remains`` from 25);
    variant B adds the GOB-01 B accessory of the same source frame, its skin repaint paled with the body."""
    out = key_layers("goblin_burned", frame)
    if v == "B":
        out["accessory"] = pale(goblin_src("B", 24 if frame == 0 else 25)["accessory"], ek.G_PALLOR)
    return out


def goblin_burned_frames(v: str) -> list[dict[str, Pix]]:
    """The eight frames of spec section 5 (goblin burned), A or B."""
    assert ek.goblin_burned_key  # the keys come from the committed grid; the generator is only the cross-check
    return [g_burned_0(v), g_burned_1(v), g_burned_key(v, 0), g_burned_3(v), g_burned_key(v, 1),
            g_burned_remains(v, 2), g_burned_remains(v, 4), g_burned_remains(v, 0, steam_on=False)]


# ------------------------------------------------------------------------------------------ goblin dissolved ====
D_REMAP = {"o": "a", "e": "w", "r": "t", "x": "t"}   # keys the dissolved palette does not carry (spec section 4)
D_WEAPON_REMAP = {"x": "t", "r": "t", "y": "F"}


def pool_acid(pool_kw: dict, bubbles=(), drips=(), extra: Pix | None = None) -> Pix:
    acid = ek.pool(**pool_kw)
    for x, y, big in bubbles:
        acid.update(ek.bubble(x, y, big))
    for rows, x, y in drips:
        acid.update(ek.stamp(rows, x, y))
    if extra:
        acid.update(extra)
    return acid


def g_dissolve(v: str, frame: int, pool_kw: dict, band: int, stamps=(), bubbles=(), drips=(), gore=(),
               acc_clear=(), club_frame: int | None = None) -> dict[str, Pix]:
    """A dissolve frame built from GOB-01 ``frame``: the pool, the acid wetting the body up to ``band`` rows above the
    surface (``G_WET``), ``stamps`` (bone showing through, ``(rows, x, y)``) over the wet body, bubbles and drips on
    the acid layer, blood ``gore`` stamps kept to the pool. Body and club are cut where the acid lies."""
    s = goblin_src(v, frame)
    body = ek.remap(s["body"], D_REMAP)
    weapon = ek.remap(goblin_src(v, club_frame)["weapon"] if club_frame else s["weapon"], D_WEAPON_REMAP)
    acid = pool_acid(pool_kw, bubbles, drips)
    body = ek.waterline(body, ek.surface_of(acid), band, ek.G_WET)
    bone: Pix = {}
    for rows, x, y in stamps:
        bone.update(ek.stamp(rows, x, y))
    body.update(bone)
    body = {xy: c for xy, c in body.items() if xy not in acid}
    weapon = {xy: c for xy, c in weapon.items() if xy not in acid}
    blood: Pix = {}
    for rows, x, y in gore:
        blood.update(ek.stamp(rows, x, y))
    out = {"body": body, "weapon": weapon, "acid": acid, "gore": {xy: c for xy, c in blood.items() if xy in acid}}
    if "accessory" in s:
        acc = ek.waterline({xy: c for xy, c in s["accessory"].items() if c != "o"}, ek.surface_of(acid), band, ek.G_WET)
        out["accessory"] = {xy: c for xy, c in acc.items() if xy not in bone and xy not in acid}
    return out


G_BONE_CHEEK = ["KwwK", "wwKw", "KwwK", "KKKK"]
G_BONE_RIB_SHORT = ["KwK", "KwK"]
G_BONE_RIB_LONG = ["KwK", "KwK", "KwK"]


def g_dissolved_0(v: str) -> dict[str, Pix]:
    """I 0 dissolve_sink: GOB-01 frame 16 (hurt) with an acid splash at the feet and a 20 px pool between them."""
    out = g_dissolve(v, 16, dict(x0=14, x1=33, top=54, bottom=55, glints=(22,)), 2,
                     drips=[([".(.", "'.'"], 9, 51), ([".(.", "'.'"], 39, 51)])
    return shift_layers(out, 1)


def g_dissolved_1(v: str) -> dict[str, Pix]:
    """I 1 dissolve_sink: GOB-01 frame 20 (down, first) in a 40 px pool, the band 2 rows at the feet; the club is the
    slump key's (frame 22), so it never moves again (ELEM-AD10)."""
    return g_dissolve(v, 20, dict(x0=7, x1=46, top=53, bottom=55, glints=(15, 38), ripples=((10, 54, 4),)), 2,
                      bubbles=[(22, 50, False)], gore=[(["BB"], 18, 54)], club_frame=22)


def g_dissolved_2(v: str) -> dict[str, Pix]:
    """I 2 dissolve_sink: GOB-01 frame 21 settling into a 56 px pool."""
    return g_dissolve(v, 21, dict(x0=2, x1=57, top=53, bottom=55, glints=(10, 33, 50), ripples=((8, 54, 4), (30, 54, 4))),
                      2, bubbles=[(14, 50, True), (44, 51, False)], gore=[(["BB", "BP"], 21, 53)])


def g_dissolved_4(v: str) -> dict[str, Pix]:
    """I 4 dissolve_sink (melt mid): the slump with the pool two rows higher, the band 4 rows, the cheek bone and two
    ribs through."""
    return g_dissolve(v, 22, dict(x0=1, x1=62, top=51, bottom=55, glints=(9, 30, 48), ripples=((12, 54, 4), (36, 54, 5))),
                      4, stamps=[(G_BONE_CHEEK, 11, 46), (G_BONE_RIB_LONG, 24, 46), (G_BONE_RIB_LONG, 28, 47),
                                 (["KwwK", "KwwK", ".KK."], 38, 45)],
                      bubbles=[(6, 48, True), (32, 49, True), (58, 48, True)],
                      drips=[(["&", "&"], 16, 49), (["&", "&"], 35, 49)],
                      gore=[(["BB", "BP"], 21, 53), (["BPB"], 31, 54), (["BB"], 42, 54)])


G_RESIDUE_GLINTS = (8, 27, 41)
G_RESIDUE_BUBBLES = [(20, 46, True), (36, 47, False), (47, 48, False)]


def g_residue(v: str, glints=G_RESIDUE_GLINTS, bubbles=G_RESIDUE_BUBBLES, ripples=((10, 53, 5), (30, 54, 6), (42, 53, 3)),
              flesh=(), rag=None) -> dict[str, Pix]:
    """The dissolved remains of ``ek.goblin_dissolved_end`` with its acid decoration parametrised: with the defaults the
    body, club, acid and gore equal key 1. ``flesh`` (``(rows, x, y)`` skin shreds) and a larger ``rag`` stamp make the
    melt-late frame; variant B wears its red band across the skull."""
    g = GA
    pine = ek.cel(g, 22, "weapon")   # the club never moves in the dissolve (ELEM-AD10): the slump key's club
    acid = ek.pool(3, 62, 51, 55, glints=glints, ripples=ripples)
    mound = {(x, y): ("'" if y == 48 else ("$" if x in (13, 39) else "&")) for x in range(13, 40)
             for y in range(48, 51) if not (y == 48 and (x < 16 or x > 36))}
    acid.update(mound)
    pine = {xy: c for xy, c in pine.items() if xy not in acid}   # the foot of the club lies under the acid
    ribs = ek.bones([ek.rib(22, 43, 7, "w"), ek.rib(27, 42, 8, "w"), ek.rib(32, 44, 6, "w")])
    body = ek.stamp(ek.GOBLIN_SKULL, 9, 45) | ribs | ek.stamp(rag or [".KKK", "KtuK", "KutK"], 40, 49)
    body.update(ek.stamp(["sm", "ms"], 17, 50) | ek.stamp(["ms", ".s"], 37, 50) | ek.stamp(["ss"], 26, 52))
    for rows, x, y in flesh:
        body.update(ek.stamp(rows, x, y))
    body = {xy: c for xy, c in body.items() if xy not in acid or c in "sm"}
    acid = {xy: c for xy, c in acid.items() if xy not in body}
    for x, y, big in bubbles:
        acid.update(ek.bubble(x, y, big))
    acid = {xy: c for xy, c in acid.items() if xy not in body and xy not in pine}
    gore = ek.stamp(["BB"], 20, 53) | ek.stamp(["BPB"], 29, 52)
    gore = {xy: c for xy, c in gore.items() if xy in acid}
    out = {"body": body, "weapon": pine, "gore": gore, "acid": acid}
    if v == "B":
        out["accessory"] = ek.stamp(["RRRRR"], 11, 46)   # the red band lies across the skull's brow
    return out


def g_dissolved_5(v: str) -> dict[str, Pix]:
    """I 5 dissolve_sink (melt late): the remains key's pool and mound with the last flesh still on the skull, the
    ribs and the rag: skin shreds along the mound, a larger rag, fewer bubbles."""
    return g_residue(v, bubbles=[(20, 46, True)], flesh=[(["smm", "mss"], 12, 44), (["sml", "mmm", ".ms"], 15, 48),
                                                       (["smm", "msm"], 24, 48), (["mms", ".ms"], 33, 48),
                                                       (["ssm", "mms"], 36, 48)],
                     rag=[".KKKK", "KtuutK", "KuttuK", ".KttK"])


def g_dissolved_bubbles(v: str, phase: int) -> dict[str, Pix]:
    """I 7 and 8 dissolved_bubbles: key 1 with the bubbles and glints moved (the acid layer only)."""
    if phase == 0:
        return g_residue(v, glints=(14, 33, 46), ripples=((12, 54, 4), (26, 53, 6), (44, 54, 4)),
                         bubbles=[(16, 47, False), (30, 46, True), (44, 49, False), (24, 44, False)])
    return g_residue(v, glints=(5, 22, 36), ripples=((8, 54, 5), (34, 53, 5), (44, 54, 4)),
                     bubbles=[(23, 45, False), (34, 46, True), (47, 47, False), (14, 44, False)])


def g_dissolved_settled(v: str) -> dict[str, Pix]:
    """I 9 dissolved_settled: key 1 with no bubbles and one glint."""
    return g_residue(v, glints=(27,), ripples=((10, 53, 5), (30, 54, 6)), bubbles=[])


def g_dissolved_key(v: str, frame: int) -> dict[str, Pix]:
    """K frames: the committed key (3 is ``dissolve_slump`` from GOB-01 22, 6 ``dissolved_residue``), variant B with
    the GOB-01 B accessory of frame 22 (never an ``o`` tooth: the dissolved palette has no key for it) or the red band."""
    out = key_layers("goblin_dissolved", frame)
    if v == "B":
        if frame == 0:
            acc = {xy: c for xy, c in goblin_src("B", 22)["accessory"].items() if c != "o"}
            out["accessory"] = ek.waterline(acc, ek.surface_of(out["acid"]), 2, ek.G_WET)
        else:
            out["accessory"] = ek.stamp(["RRRRR"], 11, 46)
    return out


def goblin_dissolved_frames(v: str) -> list[dict[str, Pix]]:
    """The ten frames of spec section 5 (goblin dissolved), A or B."""
    return [g_dissolved_0(v), g_dissolved_1(v), g_dissolved_2(v), g_dissolved_key(v, 0), g_dissolved_4(v),
            g_dissolved_5(v), g_dissolved_key(v, 1), g_dissolved_bubbles(v, 0), g_dissolved_bubbles(v, 1),
            g_dissolved_settled(v)]


# --------------------------------------------------------------------------------------------------- llama ====
L_SIZE, L_PIVOT = ek.L_SIZE, ek.L_PIVOT
L_ORDER_BURNED = ["body", "gore", "molten", "steam"]
L_ORDER_DISSOLVED = ["body", "acid", "gore", "molten"]


def llama_src(frame: int) -> Pix:
    return ek.cel(LL, frame, "body")


def l_burned_down(frame: int, patches, weeps, molten: Pix, bank, wisps) -> dict[str, Pix]:
    """I 1 and 2 scald_contact: LLAMA-01 ``frame`` (12 and 13, the approved down sequence) sodden and sloughed like the
    keys, the gland's dribble falling or pooling at the mouth, a thinning steam bank and a few wisps."""
    body, gore = ek.slough(llama_src(frame), patches, weeps)
    molten = {xy: c for xy, c in molten.items() if xy not in body or c in "rRO"}
    steam = under(ek.cloud(bank), body, molten) if bank else {}
    for x, y, h, lean, ph in wisps:
        steam.update(under(ek.wisp(x, y, h, lean, ph), body, molten))
    return {"body": body, "gore": gore, "molten": molten, "steam": steam}


def l_burned_1() -> dict[str, Pix]:
    return l_burned_down(
        12, [(ek.SLOUGH_B, 58, 33), (ek.SLOUGH_A, 62, 41), (ek.SLOUGH_A, 30, 40), (ek.SLOUGH_A, 42, 44),
             (ek.SLOUGH_C, 24, 46), (ek.SLOUGH_C, 54, 49), (ek.SLOUGH_C, 28, 56)],
        [(63, 43), (32, 42), (44, 46)],
        ek.stamp(["RO", "RR", "rR", ".r"], 78, 43),
        [(14, 69, 3), (22, 70, 3), (30, 69, 3), (38, 70, 3), (47, 69, 3), (55, 70, 3), (62, 69, 2)],
        [(26, 41, 10, 1, 0), (40, 42, 9, -1, 3), (50, 45, 12, 1, 6), (64, 30, 9, -1, 2)])


def l_burned_2() -> dict[str, Pix]:
    return l_burned_down(
        13, [(ek.SLOUGH_A, 27, 55), (ek.SLOUGH_B, 40, 57), (ek.SLOUGH_A, 52, 58), (ek.SLOUGH_C, 64, 60),
             (ek.SLOUGH_C, 20, 60), (ek.SLOUGH_A, 34, 62)],
        [(29, 56), (54, 59)],
        ek.stamp([".rr.", "rRRr"], 86, 69),
        [(14, 70, 2), (28, 70, 2), (45, 70, 2), (60, 70, 2)],
        [(24, 53, 12, 1, 0), (36, 51, 11, -1, 2), (49, 51, 14, 1, 5), (63, 55, 10, -1, 1)])


L_REMAINS_WISPS = [(22, 54, 14, 1, 0), (34, 52, 12, -1, 2), (47, 52, 16, 1, 5), (61, 56, 12, -1, 1), (74, 58, 11, 1, 3)]


def l_burned_remains(drift: int, steam_on: bool = True) -> dict[str, Pix]:
    k = key_layers("llama_burned", 1)
    out = {"body": dict(k["body"]), "gore": dict(k["gore"]), "molten": dict(k["molten"]), "steam": {}}
    if steam_on:
        for x, y, h, lean, ph in L_REMAINS_WISPS:
            out["steam"].update(under(ek.wisp(x, y, h, lean, ph + drift), k["body"], k["molten"]))
    return out


def llama_burned_frames() -> list[dict[str, Pix]]:
    """The seven frames of spec section 5 (llama burned)."""
    return [key_layers("llama_burned", 0), l_burned_1(), l_burned_2(), key_layers("llama_burned", 1),
            l_burned_remains(2), l_burned_remains(4), l_burned_remains(0, steam_on=False)]


# ----------------------------------------------------------------------------------------- llama dissolved ====
L_D_REMAP = {"o": "a", "g": "a", "h": "a", "t": "T"}
L_RIB_HOLE_WIDE = [
    ".KKKKKKKKK.",
    "KeKeKeKeKeK",
    "KeKeKeKeKeK",
    "KeKeKeKeKeK",
    "KeKeKeKeKeK",
    ".KKKKKKKKK.",
]


def l_dissolve(frame: int, pool_kw: dict, band: int, stamps=(), bubbles=(), drips=(), gore=(),
               molten: Pix | None = None) -> dict[str, Pix]:
    """A dissolve frame built from LLAMA-01 ``frame``: pool, acid wetting the coat ``band`` rows up (``L_WET``), bone
    ``stamps`` through the coat, bubbles and drips on the acid layer, blood and the gland's heat kept off the body."""
    body = ek.remap(llama_src(frame), L_D_REMAP)
    acid = pool_acid(pool_kw, bubbles, drips)
    body = ek.waterline(body, ek.surface_of(acid), band, ek.L_WET)
    for rows, x, y in stamps:
        body.update(ek.stamp(rows, x, y))
    body = {xy: c for xy, c in body.items() if xy not in acid}
    blood: Pix = {}
    for rows, x, y in gore:
        blood.update(ek.stamp(rows, x, y))
    heat = {xy: c for xy, c in (molten or {}).items() if xy not in acid and xy not in body}
    acid = {xy: c for xy, c in acid.items() if xy not in heat}
    return {"body": body, "acid": acid, "gore": {xy: c for xy, c in blood.items() if xy in acid}, "molten": heat}


def l_dissolved_0() -> dict[str, Pix]:
    """I 0 dissolve_sink: LLAMA-01 frame 11 (hurt, reared) with a splash under the hooves and a 30 px pool."""
    return l_dissolve(11, dict(x0=14, x1=43, top=70, bottom=71, glints=(24,)), 2,
                      drips=[([".(.", "'.'"], 10, 67), ([".(.", "'.'"], 46, 67)],
                      molten=ek.stamp(["RO", "RR", "rR"], 67, 12))


def l_dissolved_1() -> dict[str, Pix]:
    """I 1 dissolve_sink: LLAMA-01 frame 13 (down) in a 70 px pool, the band at the legs."""
    return l_dissolve(13, dict(x0=10, x1=79, top=68, bottom=71, glints=(20, 44, 66), ripples=((16, 70, 6), (46, 70, 7))),
                      2, bubbles=[(30, 65, False), (58, 64, True)], gore=[(["BBP"], 34, 70)],
                      molten=ek.stamp([".OO.", "ROOR", ".RR."], 87, 64))


def l_dissolved_3() -> dict[str, Pix]:
    """I 3 dissolve_sink (melt mid): the slump with the pool two rows higher, the band 4 rows, the rib hole widened and
    the spine and skull ridge showing."""
    return l_dissolve(14, dict(x0=6, x1=93, top=66, bottom=71, glints=(14, 40, 66),
                               ripples=((18, 70, 6), (46, 70, 8), (70, 70, 5))),
                      4, stamps=[(L_RIB_HOLE_WIDE, 37, 58), (["KeK", "KeK", "KeK"], 74, 62), (["KeeK", "KeeK"], 80, 63)],
                      bubbles=[(20, 62, True), (52, 63, False), (64, 62, True), (88, 61, True)],
                      gore=[(["BBP"], 30, 68), (["BB"], 58, 69), (["PB"], 45, 68)],
                      molten=ek.stamp([".OO.", "ROOR", ".RR."], 91, 62))


L_RESIDUE_BUBBLES = [(24, 61, True), (46, 62, False), (80, 62, True)]


def l_residue(glints=(12, 36, 60, 80), ripples=((16, 69, 6), (40, 70, 8), (66, 69, 6)), bubbles=L_RESIDUE_BUBBLES,
              flesh=(), tuft=None) -> dict[str, Pix]:
    """``ek.llama_dissolved_end`` with its acid decoration parametrised (the defaults equal key 1). ``flesh`` shreds and
    ``tuft`` make the melt-late frame."""
    acid = ek.pool(4, 90, 67, 71, glints=glints, ripples=ripples)
    mound = {(x, y): ("'" if y == 65 else "&") for x in range(24, 76) for y in range(65, 67)
             if not (y == 65 and (x < 27 or x > 72))}
    acid.update(mound)
    ribs = ek.bones([ek.rib(29, 57, 9, "e"), ek.rib(34, 56, 10, "e"), ek.rib(39, 56, 10, "e"), ek.rib(44, 58, 8, "e")])
    body = ribs | ek.stamp(ek.LLAMA_SPINE, 48, 63) | ek.stamp(ek.LLAMA_SKULL, 60, 61)
    body.update(ek.stamp(tuft or [".KKK.", "KLlLK", "KlmlK"], 12, 64))
    body.update(ek.stamp(["mm", "sm"], 22, 68) | ek.stamp(["ss"], 52, 69))
    for rows, x, y in flesh:
        body.update(ek.stamp(rows, x, y))
    body = {xy: c for xy, c in body.items() if xy not in acid or c in "msl"}
    molten = ek.stamp([".KrrK", "KrROr", "rROOr"], 84, 64)
    acid = {xy: c for xy, c in acid.items() if xy not in body and xy not in molten}
    acid.update({xy: c for xy, c in sum((list(ek.bubble(x, y, big).items()) for x, y, big in bubbles), [])
                 if xy not in body and xy not in molten})
    gore = {xy: c for xy, c in (ek.stamp(["BB"], 40, 69) | ek.stamp(["BPB"], 62, 68)).items() if xy in acid}
    return {"body": body, "acid": acid, "gore": gore, "molten": molten}


def l_dissolved_4() -> dict[str, Pix]:
    """I 4 dissolve_sink (melt late): the remains key's pool and mound with the last coat still clinging: flesh along the
    ribs and the neck, a bigger wool tuft, fewer bubbles."""
    return l_residue(bubbles=[(24, 61, True)],
                     flesh=[(["smm", "mss"], 27, 61), (["mlm", "sms"], 31, 59), (["smm", "mms"], 42, 61),
                            (["mmss", ".sms"], 56, 63), (["ssm", "mmm", ".ms"], 70, 64)],
                     tuft=[".KKKKK.", "KLlLLlK", "KlmlmlK", ".KsmmK."])


def l_dissolved_bubbles(phase: int) -> dict[str, Pix]:
    """I 6 and 7 dissolved_bubbles: key 1 with the bubbles and glints moved (the acid layer only)."""
    if phase == 0:
        return l_residue(glints=(18, 44, 66, 84), ripples=((20, 70, 6), (46, 69, 7), (70, 70, 6)),
                         bubbles=[(30, 62, True), (52, 62, False), (68, 61, False), (14, 66, False)])
    return l_residue(glints=(8, 30, 52, 74), ripples=((12, 70, 7), (38, 69, 6), (60, 70, 6)),
                     bubbles=[(20, 61, False), (40, 61, True), (74, 62, True), (56, 62, False)])


def l_dissolved_settled() -> dict[str, Pix]:
    """I 8 dissolved_settled: key 1, a quiet surface (no bubbles, one glint)."""
    return l_residue(glints=(36,), ripples=((16, 69, 6), (66, 69, 6)), bubbles=[])


def llama_dissolved_frames() -> list[dict[str, Pix]]:
    """The nine frames of spec section 5 (llama dissolved)."""
    return [l_dissolved_0(), l_dissolved_1(), key_layers("llama_dissolved", 0), l_dissolved_3(), l_dissolved_4(),
            key_layers("llama_dissolved", 1), l_dissolved_bubbles(0), l_dissolved_bubbles(1), l_dissolved_settled()]


# =========================================================================================== sheets, grids ====
import pixel_grid_to_ase as pg  # noqa: E402

SPEC = "docs/02-art/env-finish-elemental-spec.md"
DEATH_G = ROOT / "assets/source/characters/goblin/death"
DEATH_L = ROOT / "assets/source/characters/llama/death"
MANIFESTS = ROOT / "assets/manifests"
FIXTURES = ROOT / "tests/fixtures"
TICK_HZ = 60
HOLD_MS = 100
STEAM_LOOP_TICKS = 150     # ELEM-AD6
BUBBLE_LOOP_TICKS = 240    # ELEM-AD6

SOURCE_PALETTE = {
    "goblin": ek.palette_of(load(ek.GOBLIN_DEATH)),
    "llama": ek.palette_of(load(ek.LLAMA_DEATH)),
}
_steam = {e["name"]: e for e in load(ek.STEAM_SRC)["palette"]}
_acid = {e["name"]: e for e in load(ek.ACID_SRC)["palette"]}
FX_PALETTE = {
    "burned": [dict(_steam["steam_0"]), dict(_steam["steam_1"])],
    "dissolved": [dict(_acid["acid_0_deep"]), dict(_acid["acid_2_mid"]), dict(_acid["acid_3_light"]),
                  dict(_acid["acid_4_lit"], accent=True)],
}


def accents_of(kind: str) -> set:
    return {p["key"] for p in KEY_GRIDS[kind]["palette"] if p.get("accent")}


# (name, tag, ticks, author, derived_from) per frame; ticks None is a state-driven hold
GOBLIN_BURNED_ROWS = [
    ("scald_contact_a", "scald_contact", 6, "derived", "GOB-01 frame 16 (hurt) with the steam bank engulfing the legs and the first pallor (skin m to l on the face and neck only)"),
    ("scald_contact_b", "scald_contact", 6, "derived", "GOB-01 frame 16 with the knees buckled (5 rows folded out, feet on row 55), the club let go and moved half of the way to its planted place, full pallor, blisters, raw patches, the near eye turning (e and w)"),
    ("scald_kneel", "scald_contact", 12, "key", None),
    ("scald_topple", "scald_contact", 6, "derived", "GOB-01 frame 23 (the approved crawl-up pose, toppling off the club) scalded, the pineapple club already where frame 25 leaves it"),
    ("scalded_remains", "scalded_remains", 12, "key", None),
    ("scalded_steam_a", "scalded_steam", 12, "derived", "key 1 with the five wisps drifted two steps (same columns)"),
    ("scalded_steam_b", "scalded_steam", 12, "derived", "key 1 with the five wisps drifted four steps (same columns)"),
    ("scalded_cooled", "scalded_cooled", None, "derived", "key 1 with an empty steam layer"),
]
GOBLIN_DISSOLVED_ROWS = [
    ("dissolve_splash", "dissolve_sink", 6, "derived", "GOB-01 frame 16 (hurt) with an acid splash at the feet and a 20 px pool"),
    ("dissolve_down_first", "dissolve_sink", 8, "derived", "GOB-01 frame 20 (down, first) in a 40 px pool, waterline band at the feet, the club of GOB-01 frame 22 (the club never moves in the dissolve)"),
    ("dissolve_settling", "dissolve_sink", 8, "derived", "GOB-01 frame 21 settling into a 56 px pool"),
    ("dissolve_slump", "dissolve_sink", 12, "key", None),
    ("dissolve_melt_mid", "dissolve_sink", 12, "derived", "key 0 (GOB-01 frame 22) with the pool two rows higher, the band 4 rows, cheek bone, ribs and shin through"),
    ("dissolve_melt_late", "dissolve_sink", 12, "derived", "key 1 with the last flesh on the mound, a larger rag and fewer bubbles"),
    ("dissolved_residue", "dissolved_residue", 12, "key", None),
    ("dissolved_bubbles_a", "dissolved_bubbles", 16, "derived", "key 1 with bubbles and glints moved (acid layer only)"),
    ("dissolved_bubbles_b", "dissolved_bubbles", 16, "derived", "key 1 with bubbles and glints moved again (acid layer only)"),
    ("dissolved_settled", "dissolved_settled", None, "derived", "key 1, quiet surface: no bubbles, one glint"),
]
LLAMA_BURNED_ROWS = [
    ("scald_rear", "scald_contact", 12, "key", None),
    ("scald_down_a", "scald_contact", 8, "derived", "LLAMA-01 frame 12 sodden and sloughed, the dribble falling, a thinning steam bank"),
    ("scald_down_b", "scald_contact", 8, "derived", "LLAMA-01 frame 13 sodden and sloughed, the dribble pooling, the steam bank thinner"),
    ("scalded_remains", "scalded_remains", 12, "key", None),
    ("scalded_steam_a", "scalded_steam", 12, "derived", "key 1 with the five wisps drifted two steps (same columns)"),
    ("scalded_steam_b", "scalded_steam", 12, "derived", "key 1 with the five wisps drifted four steps (same columns)"),
    ("scalded_cooled", "scalded_cooled", None, "derived", "key 1 with an empty steam layer (the molten crust stays)"),
]
LLAMA_DISSOLVED_ROWS = [
    ("dissolve_splash", "dissolve_sink", 6, "derived", "LLAMA-01 frame 11 (hurt, reared) with a splash under the hooves and a 30 px pool"),
    ("dissolve_down", "dissolve_sink", 8, "derived", "LLAMA-01 frame 13 (down) in a 70 px pool, band at the legs"),
    ("dissolve_slump", "dissolve_sink", 12, "key", None),
    ("dissolve_melt_mid", "dissolve_sink", 12, "derived", "key 0 (LLAMA-01 frame 14) with the pool two rows higher, the band 4 rows, the rib hole widened, spine and skull ridge through"),
    ("dissolve_melt_late", "dissolve_sink", 12, "derived", "key 1 with the last coat on the ribs and neck, a bigger wool tuft and fewer bubbles"),
    ("dissolved_residue", "dissolved_residue", 12, "key", None),
    ("dissolved_bubbles_a", "dissolved_bubbles", 16, "derived", "key 1 with bubbles and glints moved (acid layer only)"),
    ("dissolved_bubbles_b", "dissolved_bubbles", 16, "derived", "key 1 with bubbles and glints moved again (acid layer only)"),
    ("dissolved_settled", "dissolved_settled", None, "derived", "key 1, quiet surface: no bubbles, one glint"),
]
PLAYBACK = {"scald_contact": "once", "scalded_remains": "hold", "scalded_steam": "loop", "scalded_cooled": "hold",
            "dissolve_sink": "once", "dissolved_residue": "hold", "dissolved_bubbles": "loop", "dissolved_settled": "hold"}


def _sheet(stem, folder, kind, variant, species, effect, layers, rows, frames, size, pivot, key_src_frames, palette_id,
           scene_hurt):
    return dict(stem=stem, dir=folder, kind=kind, variant=variant, species=species, effect=effect, layers=layers,
                rows=rows, frames=frames, size=size, pivot=pivot, key_src_frames=key_src_frames,
                palette_id=palette_id, scene_hurt=scene_hurt, grid=folder / f"{stem}.grid.json",
                ase=folder / f"{stem}.ase", config=folder / f"{stem}.pixelart.json",
                manifest=MANIFESTS / f"{stem}.json")


G_PAL, L_PAL = "goblin-death-floor01-v0", "llama-death-floor01-v0"
SHEETS = {
    "goblin_a_burned": _sheet("goblin_a_burned_h36", DEATH_G, "goblin_burned", "A", "goblin", "burned",
                              ["body", "weapon", "gore", "steam"], GOBLIN_BURNED_ROWS, goblin_burned_frames,
                              ek.G_SIZE, ek.G_PIVOT, {2: 0, 4: 1}, G_PAL, 16),
    "goblin_b_burned": _sheet("goblin_b_burned_h36", DEATH_G, "goblin_burned", "B", "goblin", "burned",
                              ["body", "weapon", "accessory", "gore", "steam"], GOBLIN_BURNED_ROWS,
                              goblin_burned_frames, ek.G_SIZE, ek.G_PIVOT, {2: 0, 4: 1}, G_PAL, 16),
    "goblin_a_dissolved": _sheet("goblin_a_dissolved_h36", DEATH_G, "goblin_dissolved", "A", "goblin", "dissolved",
                                 ["body", "weapon", "acid", "gore"], GOBLIN_DISSOLVED_ROWS, goblin_dissolved_frames,
                                 ek.G_SIZE, ek.G_PIVOT, {3: 0, 6: 1}, G_PAL, 16),
    "goblin_b_dissolved": _sheet("goblin_b_dissolved_h36", DEATH_G, "goblin_dissolved", "B", "goblin", "dissolved",
                                 ["body", "weapon", "accessory", "acid", "gore"], GOBLIN_DISSOLVED_ROWS,
                                 goblin_dissolved_frames, ek.G_SIZE, ek.G_PIVOT, {3: 0, 6: 1}, G_PAL, 16),
    "llama_burned": _sheet("llama_burned_h64", DEATH_L, "llama_burned", None, "llama", "burned",
                           ["body", "gore", "molten", "steam"], LLAMA_BURNED_ROWS, None, ek.L_SIZE, ek.L_PIVOT,
                           {0: 0, 3: 1}, L_PAL, 11),
    "llama_dissolved": _sheet("llama_dissolved_h64", DEATH_L, "llama_dissolved", None, "llama", "dissolved",
                              ["body", "acid", "gore", "molten"], LLAMA_DISSOLVED_ROWS, None, ek.L_SIZE, ek.L_PIVOT,
                              {2: 0, 5: 1}, L_PAL, 11),
}
SHEET_ORDER = list(SHEETS)
ORDER_OF = {"goblin_burned": G_ORDER_BURNED, "goblin_dissolved": G_ORDER_DISSOLVED,
            "llama_burned": L_ORDER_BURNED, "llama_dissolved": L_ORDER_DISSOLVED}


def key_indexes(sheet: dict) -> list[int]:
    return sorted(sheet["key_src_frames"])


def cloth_near(acc: Pix, xy) -> bool:
    x, y = xy
    return any(acc.get(p) in ("R", "B") for p in ((x, y), (x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)))


def fill_pockets(f: dict[str, Pix], order: list[str], size, max_pixels: int = 4) -> dict[str, Pix]:
    """Close the little sealed transparent pockets an in-between's folds and overlays leave (at most ``max_pixels`` each,
    8-connected): each pixel takes the commonest key around it, on the layer that owns that key (body first)."""
    sys.path.insert(0, str(ROOT))
    from scripts.pixelart import validators
    f = {n: dict(v) for n, v in f.items()}
    comp: Pix = {}
    owner: dict = {}
    for n in order:
        for xy, c in f.get(n, {}).items():
            comp[xy] = c
            owner.setdefault(xy, set()).add(n)
    w, h = size
    flat = [[comp.get((x, y), ".") for x in range(w)] for y in range(h)]
    for pocket in validators.find_holes(flat, 8):
        if len(pocket) > max_pixels:
            continue
        for (x, y) in pocket:
            around = [(comp[(x + dx, y + dy)], (x + dx, y + dy)) for dx, dy in NB8 if (x + dx, y + dy) in comp]
            keys = [c for c, _ in around]
            best = sorted(set(keys), key=lambda k: (-keys.count(k), k))[0]
            src = next(xy for c, xy in around if c == best)
            layer = "body" if "body" in owner[src] else sorted(owner[src])[0]
            f[layer][(x, y)] = best
    return f


def sheet_layers_a(kind: str) -> list[dict[str, Pix]]:
    """Frames of the A sheet of ``kind`` with every layer final (K frames copied, I frames finalised) and, for the
    goblin kinds, the raw B accessory per frame already reconciled with the gore (see ``reconcile``)."""
    order = ORDER_OF[kind]
    size = ek.G_SIZE if kind.startswith("goblin") else ek.L_SIZE
    accents = accents_of(kind)
    if kind.startswith("goblin"):
        raw_a = (goblin_burned_frames if kind == "goblin_burned" else goblin_dissolved_frames)("A")
        raw_b = (goblin_burned_frames if kind == "goblin_burned" else goblin_dissolved_frames)("B")
    elif kind == "llama_burned":
        raw_a, raw_b = llama_burned_frames(), None
    else:
        raw_a, raw_b = llama_dissolved_frames(), None
    keys = set(key_indexes(next(s for s in SHEETS.values() if s["kind"] == kind)))
    out = []
    for i, raw in enumerate(raw_a):
        if i in keys:
            out.append({n: dict(raw.get(n, {})) for n in order if n != "accessory"})
            continue
        if raw_b is not None:
            acc = raw_b[i].get("accessory", {})
            raw = dict(raw, gore={xy: c for xy, c in raw.get("gore", {}).items() if not cloth_near(acc, xy)})
        flat_order = [n for n in order if n != "accessory"]
        done = finalize({n: v for n, v in raw.items() if n != "accessory"}, flat_order, size, accents)
        out.append(fill_pockets(done, flat_order, size))
    return out


def repair_accessory(f: dict[str, Pix], order: list[str], accents: set, passes: int = 4) -> dict[str, Pix]:
    """Variant B lint hygiene: an orphan owned by the accessory is deleted (the body under it shows); an orphan the
    accessory left on a frozen key's body takes the commonest neighbouring key on the accessory layer."""
    f = {n: dict(v) for n, v in f.items()}
    for _ in range(passes):
        comp: Pix = {}
        owner: dict = {}
        for n in order:
            for xy, c in f.get(n, {}).items():
                comp[xy] = c
                owner[xy] = n
        changed = False
        for (x, y), c in sorted(comp.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            around = [comp[(x + dx, y + dy)] for dx, dy in NB8 if (x + dx, y + dy) in comp]
            if c in accents or c in around or not around:
                continue
            if owner[(x, y)] == "accessory":
                del f["accessory"][(x, y)]
                changed = True
            else:
                near = [f["accessory"][(x + dx, y + dy)] for dx, dy in NB8 if (x + dx, y + dy) in f["accessory"]]
                gore = f.get("gore", {})
                touches_blood = any(p in gore for p in ((x, y), (x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)))
                near = [k for k in near if not (k in ("R", "B") and touches_blood)]   # cloth never touches blood
                if near:
                    f["accessory"][(x, y)] = sorted(set(near), key=lambda k: (-near.count(k), k))[0]
                    changed = True
                else:   # the cloth around it hid its neighbours: trim the cloth so the body shows again
                    trim = [(x + dx, y + dy) for dx, dy in NB8 if f["accessory"].get((x + dx, y + dy)) in ("R", "B")]
                    for xy in trim:
                        del f["accessory"][xy]
                    changed = changed or bool(trim)
        if not changed:
            break
    return f


def sheet_frames(key: str) -> list[dict[str, Pix]]:
    """The final layers of every frame of sheet ``key`` (variant B: A's layers plus the accessory)."""
    s = SHEETS[key]
    kind = s["kind"]
    frames = sheet_layers_a(kind)
    if s["variant"] != "B":
        return frames
    raw_b = (goblin_burned_frames if kind == "goblin_burned" else goblin_dissolved_frames)("B")
    keys = set(key_indexes(s))
    out = []
    for i, (f, rb) in enumerate(zip(frames, raw_b)):
        acc = ek.clip(rb.get("accessory", {}), s["size"])
        acc = {xy: c for xy, c in acc.items() if xy not in f.get("acid", {}) and xy not in f.get("steam", {})}
        if i in keys:
            gore = f.get("gore", {})
            acc = {xy: c for xy, c in acc.items()
                   if not (c in ("R", "B") and any(p in gore for p in ((xy[0] + 1, xy[1]), (xy[0] - 1, xy[1]),
                                                                       (xy[0], xy[1] + 1), (xy[0], xy[1] - 1), xy)))}
        f = dict(f, accessory=acc)
        for _ in range(2):   # clean with the gore drawn (presets 2 to 4) and hidden (preset 1)
            for order in (ORDER_OF[kind], [n for n in ORDER_OF[kind] if n != "gore"]):
                f = repair_accessory(f, order, accents_of(kind))
        out.append(f)
    return out


def palette_for(s: dict, frames: list[dict[str, Pix]]) -> list[dict]:
    used = {c for f in frames for pix in f.values() for c in pix.values()}
    pal = [e for e in SOURCE_PALETTE[s["species"]] if e["key"] in used]
    pal += [e for e in FX_PALETTE[s["effect"]] if e["key"] in used]
    missing = used - {e["key"] for e in pal}
    assert not missing, f"{s['stem']}: palette keys with no source entry: {sorted(missing)}"
    return pal


def ms(ticks) -> int:
    return HOLD_MS if ticks is None else round(ticks * 1000 / TICK_HZ)


def grid_for(key: str) -> dict:
    s = SHEETS[key]
    frames = sheet_frames(key)
    assert len(frames) == len(s["rows"]), key
    pal = palette_for(s, frames)
    assert len(pal) <= 20, f"{s['stem']}: {len(pal)} colours"
    out_frames = [{"duration_ms": ms(row[2]), "cels": {n: rows_of(f.get(n, {}), s["size"]) for n in s["layers"]}}
                  for f, row in zip(frames, s["rows"])]
    tags, start = [], 0
    order: list[str] = []
    for row in s["rows"]:
        if row[1] not in order:
            order.append(row[1])
    for name in order:
        idx = [i for i, row in enumerate(s["rows"]) if row[1] == name]
        tags.append({"name": name, "from": idx[0], "to": idx[-1], "direction": "forward"})
    return {"format": "pixel-grid-v1", "name": s["stem"], "canvas": list(s["size"]), "pivot": list(s["pivot"]),
            "palette": pal, "layers": list(s["layers"]), "frames": out_frames, "tags": tags}


def dump_json(data) -> str:
    return json.dumps(data, indent=2) + "\n"


def without_layer(grid: dict, layer: str) -> dict:
    """The grid as the preset 1 renderer sees it: ``layer`` (gore) hidden."""
    return dict(grid, layers=[n for n in grid["layers"] if n != layer],
                frames=[dict(f, cels={n: c for n, c in f["cels"].items() if n != layer}) for f in grid["frames"]])


# ================================================================================================ manifests ====
FIXTURE_NAMES = {"goblin_burned": "elemental_goblin_burned_keys.json",
                 "goblin_dissolved": "elemental_goblin_dissolved_keys.json",
                 "llama_burned": "elemental_llama_burned_keys.json",
                 "llama_dissolved": "elemental_llama_dissolved_keys.json"}
KEY_SOURCE = {"goblin_burned": ek.OUT_GOBLIN / "goblin_a_burned_keys.grid.json",
              "goblin_dissolved": ek.OUT_GOBLIN / "goblin_a_dissolved_keys.grid.json",
              "llama_burned": ek.OUT_LLAMA / "llama_burned_keys.grid.json",
              "llama_dissolved": ek.OUT_LLAMA / "llama_dissolved_keys.grid.json"}
ALWAYS_SHOWN = {"burned": ["body", "weapon", "accessory", "steam", "molten"],
                "dissolved": ["body", "weapon", "accessory", "acid", "molten"]}
PROVENANCE_GEN = ("Design: Claude Opus (ENV-FINISH-ELEMENTAL spec and keys). Execution: Claude Sonnet (in-betweens, "
                  "export, validators, wiring). Independent review: pending (Claude Opus). No image-model output, no "
                  "tracing")
FACTS = {
    "goblin": ("AI-authored enemy animation (fan-concept layer: common Floor 1 goblin; runtime role IP-neutral small "
               "melee enemy)"),
    "llama": ("AI-authored enemy death art (fan-concept layer: Floor 1 Bad Llama; runtime role IP-neutral ranged "
              "spitter)"),
}
ORIGIN = {
    "burned": ("ENV-FINISH-ELEMENTAL scalded finish ({spec} sections 2 and 5): the frames marked key are the committed "
               "design keys ({keys}) copied pixel for pixel; the in-betweens are derived by "
               "scripts/author_elemental_finish.py from the approved {src} frames and those keys with the keys' own "
               "stamps, ramps and palettes (the GOB-02 / LLAMA-02 death palettes and the DOZ-01 dozer_smoke steam ramp)"),
    "dissolved": ("ENV-FINISH-ELEMENTAL dissolved finish ({spec} sections 2 and 5): the frames marked key are the "
                  "committed design keys ({keys}) copied pixel for pixel; the in-betweens are derived by "
                  "scripts/author_elemental_finish.py from the approved {src} frames and those keys with the keys' own "
                  "stamps, ramps and palettes (the GOB-02 / LLAMA-02 death palettes and the HZB-AD1 dfx_acid ramp)"),
}
B_NOTE = (" Variant B is variant A plus the GOB-01 B accessory layer (red headband, vest patch; the missing tooth only "
          "on the burned sheet, the dissolved palette has no key for it) moved with each head, the band lying across the "
          "skull on the residue frames; the body, weapon, gore, steam and acid cels are variant A's, byte for byte.")


def rel(path: Path) -> str:
    return str(path.relative_to(ROOT))


def frame_rows(s: dict) -> list[dict]:
    keys = set(key_indexes(s))
    rows = []
    for i, (name, tag, ticks, author, derived) in enumerate(s["rows"]):
        assert (author == "key") == (i in keys), (s["stem"], i)
        row = {"index": i, "name": name, "tag": tag, "ticks": ticks, "duration_ms": ms(ticks), "author": author}
        if derived:
            row["derived_from"] = derived
        rows.append(row)
    return rows


def manifest_for(key: str) -> dict:
    s = SHEETS[key]
    kind, effect = s["kind"], s["effect"]
    src = {"goblin": "GOB-01", "llama": "LLAMA-01"}[s["species"]]
    loop_tag, cooled_tag = (("scalded_steam", "scalded_cooled") if effect == "burned"
                            else ("dissolved_bubbles", "dissolved_settled"))
    remains_tag = "scalded_remains" if effect == "burned" else "dissolved_residue"
    loop_ticks = STEAM_LOOP_TICKS if effect == "burned" else BUBBLE_LOOP_TICKS
    mirror = 2 * s["pivot"][0] if s["species"] == "llama" else 56
    block = {
        "spec": SPEC, "species": s["species"], "effect": effect, "variant": s["variant"] or "none",
        "tick_hz": TICK_HZ, "hold_preview_ms": HOLD_MS, "facing": "right",
        "mirror": f"x' = {mirror} - x around the pivot column",
        "status": "executor pass complete; independent review pending",
        "layers": list(s["layers"]), "preset_layer": "gore", "always_shown_layers": ALWAYS_SHOWN[effect],
        "default_preset": 4,
        "key_frames": key_indexes(s), "key_fixture": rel(FIXTURES / FIXTURE_NAMES[kind]),
        "key_source": rel(KEY_SOURCE[kind]), "key_source_frames": {str(k): v for k, v in s["key_src_frames"].items()},
        "playback": {t: PLAYBACK[t] for t in dict.fromkeys(r[1] for r in s["rows"])},
        "frames": frame_rows(s),
        "timeline": {
            "start_tag": s["rows"][0][1],
            "remains_tag": remains_tag, "remains_hold_ticks": 12,
            "loop_tag": loop_tag, "loop_ticks": loop_ticks, "loop_frame_ticks": 12 if effect == "burned" else 16,
            "end_tag": cooled_tag,
            "reduced_motion": f"no loop: after the remains frame's first hold ({12} ticks) the sheet jumps to {cooled_tag}; "
                              "the first tag still plays (it is the death, not ambient motion)",
        },
        "scene_hurt_frame": s["scene_hurt"],
        "gore_layer": ("the gore layer holds the blood and raw skin: hidden at preset 1, muted (R and P to B) at preset 2; "
                       "steam, acid, molten, bones and the accessory are shown at every preset"),
    }
    if s["variant"] == "B":
        block["variant_of"] = rel(SHEETS[key.replace("_b_", "_a_")]["grid"])
    origin = ORIGIN[effect].format(spec=SPEC, keys=rel(KEY_SOURCE[kind]), src=src) + (B_NOTE if s["variant"] == "B" else "")
    return {
        "schema_version": 1,
        "id": f"{s['stem']}_candidate_v1",
        "type": "character_animation",
        "source_path": rel(s["ase"]),
        "grid_source": rel(s["grid"]),
        "output_atlas": f"generated/art/{s['stem']}.png",
        "output_metadata": f"generated/art/{s['stem']}.json",
        "palette_id": s["palette_id"],
        "frame_size": list(s["size"]),
        "pivot": list(s["pivot"]),
        "animation_tags": list(dict.fromkeys(r[1] for r in s["rows"])),
        "required_alpha": True,
        "owner": FACTS[s["species"]],
        "tool_version": "LibreSprite=1.3 / Aseprite-compatible",
        "provenance": {"origin": origin, "generator": PROVENANCE_GEN, "generated_art": True,
                       "input_reference_ids": ["floor-01-opening-concept-references-v1"]},
        "license": "Fan-concept art published under owner-reported scope ART-PUBLICATION-ALL-V1; no public reuse license; no game/asset-pack distribution rights",
        "review_status": "prototype_fixture_unapproved",
        "elemental_finish": block,
    }


# ------------------------------------------------------------------------------ toolkit configs and fixtures
def config_for(key: str) -> dict:
    s = SHEETS[key]
    grid = grid_for(key)
    tags = {}
    for name in dict.fromkeys(r[1] for r in s["rows"]):
        tags[name] = {"playback": PLAYBACK[name], "contact": "grounded",
                      "frames": [[i, r[2]] for i, r in enumerate(s["rows"]) if r[1] == name]}
    fx = "steam" if s["effect"] == "burned" else "acid"
    disjoint = [["body", "weapon", fx] if "weapon" in s["layers"] else ["body", fx]]
    if "molten" in s["layers"]:
        disjoint.append(["body", "molten"])
    if "accessory" in s["layers"]:
        disjoint.append(["accessory", fx])
    layers = [n for n in s["layers"] if n != "accessory"]   # the key digests are variant A's: B shares them
    return {
        "format": "pixelart-asset-v1",
        "asset_id": f"elem-{s['stem'].replace('_', '-')}",
        "title": (f"ENV-FINISH-ELEMENTAL {s['species']} {s['effect']}{' ' + s['variant'] if s['variant'] else ''} sheet "
                  f"({SPEC}): {len(s['rows'])} frames, {len(s['key_src_frames'])} frozen keys"),
        "grid": rel(s["grid"]),
        "manifest": rel(s["manifest"]),
        "frame_size": list(s["size"]),
        "pivot": list(s["pivot"]),
        "contact_row": s["pivot"][1],
        "tick_hz": TICK_HZ,
        "hold_ms": HOLD_MS,
        "facing": "right",
        "tags": tags,
        "roles": {},
        "rules": {
            "max_colors": 20,
            "max_isolated_per_frame": 0,
            "max_orphans_per_frame": 0,
            "canvas_margin": [1, 0, 1, 0],
            "unique_frames": True,
            "holes": {"connectivity": 8, "allow": holes_allow(key)},
            "manifest_tick_rows": "elemental_finish.frames",
            "manifest_tick_hz": "elemental_finish.tick_hz",
            "frozen_keys": {"fixture": rel(FIXTURES / FIXTURE_NAMES[s["kind"]]), "frames": key_indexes(s),
                            "layers": layers},
            "layers_disjoint": disjoint,
            "bbox": [{"id": "grounded-on-the-pivot-row", "frames": list(range(len(grid["frames"]))),
                      "bottom": s["pivot"][1]}],
        },
        "review": {"strip_tags": list(tags)},
    }


HOLE_REASONS = {
    ("goblin_burned", 0): "inherited verbatim from the approved GOB-01 frame 16 (hurt): the gaps between the raised arm, the head and the club, moved one column right with the frame (margin)",
    ("goblin_burned", 1): "inherited from the approved GOB-01 frame 16 (hurt): the gap between the raised arm and the club, folded with the buckle",
    ("goblin_burned", 2): "frozen design key scald_kneel (spec section 5, K): negative space between the kneeling figure, the club and the steam bank; fixing it is a design change, not an execution one",
    ("goblin_burned", 3): "inherited verbatim from the approved GOB-01 frame 23 (crawl-up): the gap under the bent knee (the ENG-02 allowlist rules the same pocket intended)",
    ("goblin_dissolved", 0): "inherited verbatim from the approved GOB-01 frame 16 (hurt): the gaps between the raised arm, the head and the club, moved one column right with the frame (margin)",
    ("llama_burned", 0): "frozen design key scald_rear (spec section 5, K): negative space between the legs closed by the steam bank, and two small pockets beside the neck and the muzzle wisps; fixing it is a design change",
    ("llama_dissolved", 0): "the gap between the hind and front legs of the approved LLAMA-01 frame 11 (hurt), closed below by the new 30 px pool",
}


def holes_allow(key: str) -> list[dict]:
    """The sealed pockets (8-connected) of the sheet, each with the reason it is intended; a pocket with no reason fails."""
    sys.path.insert(0, str(ROOT))
    from scripts.pixelart import validators
    s = SHEETS[key]
    out = []
    for frame, pocket in validators.unallowed_holes(grid_for(key), [], 8):
        reason = HOLE_REASONS.get((s["kind"], frame))
        assert reason, f"{s['stem']}: frame {frame}: an unexplained sealed pocket {pocket[:4]}"
        out.append({"frames": [frame], "pixels": [list(p) for p in pocket], "reason": reason})
    return out


def fixture_for(kind: str) -> dict:
    sys.path.insert(0, str(ROOT))
    from scripts.pixelart import validators
    from scripts.pixelart.config import AssetConfig
    key = next(k for k, s in SHEETS.items() if s["kind"] == kind and s["variant"] in (None, "A"))
    s = SHEETS[key]
    cfg = AssetConfig(config_for(key))
    layers = [n for n in s["layers"] if n != "accessory"]
    return validators.freeze(cfg, grid_for(key), key_indexes(s), layers)


def outputs() -> list[tuple[Path, str]]:
    """Every generated text file as ``(path, text)``; the .ase files are written separately."""
    out = []
    for key, s in SHEETS.items():
        out.append((s["grid"], dump_json(grid_for(key))))
    for kind, name in FIXTURE_NAMES.items():
        out.append((FIXTURES / name, dump_json(fixture_for(kind))))
    for key, s in SHEETS.items():
        out.append((s["config"], dump_json(config_for(key))))
    return out


def write_all() -> None:
    for path, text in outputs():
        path.write_text(text, encoding="utf-8")
        print(f"wrote {rel(path)}")
    for key, s in SHEETS.items():
        pg.write_ase(load(s["grid"]), s["ase"])
        print(f"wrote {rel(s['ase'])}")
    for key, s in SHEETS.items():                      # the manifests read the committed grids
        s["manifest"].write_text(dump_json(manifest_for(key)), encoding="utf-8")
        print(f"wrote {rel(s['manifest'])}")


def check_all() -> int:
    bad = [rel(p) for p, t in outputs() if not p.is_file() or p.read_text(encoding="utf-8") != t]
    bad += [rel(s["ase"]) for s in SHEETS.values()
            if not s["ase"].is_file() or s["ase"].read_bytes() != pg.grid_to_ase(load(s["grid"]))]
    bad += [rel(s["manifest"]) for k, s in SHEETS.items()
            if not s["manifest"].is_file() or s["manifest"].read_text(encoding="utf-8") != dump_json(manifest_for(k))]
    print("elemental finish sources up to date" if not bad else "differ from the generator: " + ", ".join(bad))
    return 1 if bad else 0


# ------------------------------------------------------------------------------------------ contact sheets ====
GORE = "gore"
SHEET_BG = (36, 30, 46, 255)
CELL_BG = (58, 52, 70, 255)
MUTE = {"R": "B", "P": "B", "b": "B"}
PER_ROW = 5
GAP = 2


def render_frame(grid: dict, frame: int, preset: int):
    """One frame composed as the presenter composes it: preset 4 and 3 draw every layer, preset 2 mutes the gore layer
    (R, P and b to B), preset 1 hides it; steam, acid, molten and the accessory are drawn at every preset."""
    from PIL import Image

    pal = {e["key"]: tuple(int(e["rgba"][i:i + 2], 16) for i in (1, 3, 5, 7)) for e in grid["palette"]}
    w, h = grid["canvas"]
    tile = Image.new("RGBA", (w, h), CELL_BG)
    for layer in grid["layers"]:
        if layer == GORE and preset == 1:
            continue
        for y, row in enumerate(grid["frames"][frame]["cels"][layer]):
            for x, c in enumerate(row):
                if c != T:
                    tile.putpixel((x, y), pal[MUTE.get(c, c) if layer == GORE and preset == 2 else c])
    return tile


def contact_sheet(preset: int, scale: int):
    """Every frame of the six sheets, one block per sheet (five frames to a row), goblin A, goblin B and llama,
    burned then dissolved, with the tag boundaries visible as the frame order of the manifests."""
    from PIL import Image

    blocks = []
    for key in SHEET_ORDER:
        grid = load(SHEETS[key]["grid"])
        w, h = grid["canvas"]
        n = len(grid["frames"])
        rows = -(-n // PER_ROW)
        block = Image.new("RGBA", (PER_ROW * (w + GAP) + GAP, rows * (h + GAP) + GAP), SHEET_BG)
        for i in range(n):
            block.paste(render_frame(grid, i, preset), (GAP + (i % PER_ROW) * (w + GAP), GAP + (i // PER_ROW) * (h + GAP)))
        blocks.append(block)
    width = max(b.width for b in blocks)
    sheet = Image.new("RGBA", (width, sum(b.height for b in blocks)), SHEET_BG)
    y = 0
    for b in blocks:
        sheet.paste(b, (0, y))
        y += b.height
    return sheet.resize((sheet.width * scale, sheet.height * scale), Image.NEAREST)


def write_contact_sheets(out_dir: Path) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
    for preset in (4, 2, 1):
        path = out_dir / f"elemental_finish_preset{preset}_x4.png"
        contact_sheet(preset, 4).save(path, optimize=False)
        print(f"wrote {rel(path)}")


GIF_TICK_MS = 1000 / 60      # the fixed update is 60 ticks a second
GIF_HOLD_TICKS = 90          # a hold frame with no tick count (the last frame) is shown this long
GIF_SHEETS = {"goblin_scalded": "goblin_a_burned", "goblin_dissolved": "goblin_a_dissolved",
              "llama_scalded": "llama_burned", "llama_dissolved": "llama_dissolved"}


def gif_timeline(key: str) -> list[tuple[int, int]]:
    """``(frame, ticks)`` in playing order: the once frames and the keys with their manifest ticks, the two loop frames
    alternating for the loop length (ELEM-AD6), then the last hold frame."""
    rows = SHEETS[key]["rows"]
    loop_ticks = STEAM_LOOP_TICKS if SHEETS[key]["effect"] == "burned" else BUBBLE_LOOP_TICKS
    out: list[tuple[int, int]] = []
    loop = [i for i, r in enumerate(rows) if PLAYBACK[r[1]] == "loop"]
    for i, r in enumerate(rows):
        ticks = r[2] or GIF_HOLD_TICKS
        if i in loop:
            if i == loop[0]:
                n = loop_ticks // r[2]
                out += [(loop[k % len(loop)], r[2]) for k in range(n)]
            continue
        out.append((i, ticks))
    return out


def write_gifs(out_dir: Path) -> None:
    """The four finishes (goblin variant A and the llama, scalded and dissolved) as GIFs at 1x and 3x, preset 4, the
    ticks of the manifests at 60 ticks a second (spec section 12, item 5)."""
    from PIL import Image

    out_dir.mkdir(parents=True, exist_ok=True)
    for name, key in GIF_SHEETS.items():
        grid = load(SHEETS[key]["grid"])
        line = gif_timeline(key)
        for scale in (1, 3):
            frames = []
            for f, _ in line:
                tile = render_frame(grid, f, 4).convert("RGB")
                frames.append(tile.resize((tile.width * scale, tile.height * scale), Image.NEAREST))
            ms = [max(20, round(t * GIF_TICK_MS / 10) * 10) for _, t in line]
            path = out_dir / f"gif_{name}_x{scale}.gif"
            frames[0].save(path, save_all=True, append_images=frames[1:], duration=ms, loop=0, optimize=False,
                           disposal=1)
            print(f"wrote {rel(path)}")


def main(argv: list[str] | None = None) -> int:
    import argparse
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("command", choices=["all", "contact", "gifs"])
    parser.add_argument("--check", action="store_true", help="compare instead of writing")
    parser.add_argument("--out", type=Path, default=ROOT / "docs/evidence/env-finish-elemental",
                        help="contact: the evidence directory")
    args = parser.parse_args(argv)
    if args.command == "contact":
        write_contact_sheets(args.out)
        return 0
    if args.command == "gifs":
        write_gifs(args.out)
        return 0
    return check_all() if args.check else (write_all() or 0)


if __name__ == "__main__":
    sys.exit(main())
