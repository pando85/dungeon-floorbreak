#!/usr/bin/env python3
"""BRUTE-BLOWN authoring record: the heavy boss's dynamite finish, its body parts and its standing remnant.

Usage:

    python3 scripts/author_brute_blown.py sheets [--check]
    python3 scripts/author_brute_blown.py evidence OUT_DIR
    python3 scripts/author_brute_blown.py debug OUT_DIR

``sheets`` (re)writes the parts sheet (``brute_blown_parts``: six body parts, ``head_dead``, five gibs and the blood
drop) and the remnant pose sheet (``brute_blown_pose``: five frames, the legs left standing, sagging, buckling,
falling and lying), their ``.ase`` sources, their ``pixelart-asset-v1`` configs and their manifests under
``assets/source/enemies/brute_boss_f01/`` and ``assets/manifests/``. ``evidence`` writes the design contact sheet at
x4 and the timing strip at x2 (``docs/evidence/brute-blown/design/``). ``debug`` writes the cut map at x4 (review only,
not committed). The rules are ``docs/02-art/brute-blown-spec.md``.

Construction (no concept pixels, no tracing, no image-model output):

* **Parts** are cuts of the committed JUICE-01 idle frame 0. The frame is rebuilt with the JUICE-01 rig
  (``scripts/author_juice01.py``, byte-identical to the committed grid, checked) so each pixel keeps the rig part it was
  drawn for; an ordered rule set maps rig parts and a torn waist line to the six parts and the remnant. A part is its
  pixels moved, unchanged, into a 56 px cell with its bounding-box centre on the cell centre (``frame0_origin``), so
  the parts drawn over ``blown_stand`` reproduce frame 0 on every part pixel.
* **The remnant** is drawn with the same rig rules (``Canvas``, ramps, boils, veins, grime, soles), but only the lower
  body: the far leg, the trunk, the near leg, the calf, the rag and the waist chain, so nothing is missing where an arm,
  the fist or the hanging chain covered the hips in frame 0. The trunk is cut away above the same torn waist line.
* **Gore** (layer ``gore``, keys R, B, P, plus the bone ``w`` of the spine stub on the remnant) is a wound rim on every
  anatomical cut face (never on a face where one part only overlapped another), a blood gout, drips and a floor spill.
* **Gibs** are literal boss-scale stamps in the JUICE-01 keys.

Presentation-only art tooling; nothing here is wired into the game.
"""
from __future__ import annotations

import argparse
import copy
import json
import math
import random
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import author_juice01 as J  # noqa: E402  (the JUICE-01 rig, palette and poses)

OUT = ROOT / "assets/source/enemies/brute_boss_f01"
MANIFESTS = ROOT / "assets/manifests"
SPEC = "docs/02-art/brute-blown-spec.md"
LICENSE = ("Fan-concept art published under owner-reported scope ART-PUBLICATION-ALL-V1; no public reuse license; "
           "no game/asset-pack distribution rights")
PALETTE_ID = "trog-family-v0+juicer+gore"
GORE_KEYS = [("R", "red_mid", "#b8322eff", False), ("B", "blood_dark", "#6e1a22ff", False),
             ("P", "blood_wet", "#e2434bff", True)]
CANVAS = J.CANVAS          # (160, 136), the JUICE-01 frame
PIVOT = J.PIVOT            # (72, 135)
TICK_HZ = 60

# ------------------------------------------------------------------ the rig, captured
_captured: list = []


class _Capture(J.Canvas):
    def __init__(self):
        super().__init__()
        _captured.append(self)


def capture(pose: dict) -> tuple[list[str], J.Canvas]:
    """Run the JUICE-01 ``build`` and keep its canvas (the rig part of every pixel)."""
    original = J.Canvas
    J.Canvas = _Capture
    try:
        _captured.clear()
        rows = J.build(pose)
        return rows, _captured[-1]
    finally:
        J.Canvas = original


def load(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def dump(grid: dict) -> str:
    return json.dumps(grid, indent=1) + "\n"


def pix_of(rows: list[str]) -> dict:
    return {(x, y): ch for y, row in enumerate(rows) for x, ch in enumerate(row) if ch != "."}


def rows_of(pix: dict, size: tuple[int, int]) -> list[str]:
    w, h = size
    grid = [["."] * w for _ in range(h)]
    for (x, y), ch in pix.items():
        if not (0 <= x < w and 0 <= y < h):
            raise ValueError(f"pixel outside the {w}x{h} canvas: {(x, y)}")
        grid[y][x] = ch
    return ["".join(r) for r in grid]


FRAME0 = load(J.GRID)["frames"][0]["cels"]["body"]

# rig part ids of ``J.build`` (creation order): far 0, farfist 1, far2 2, far_iron 3, skin 4, leg 5, cloth 6, waist 7,
# hd 8, hair 9, arm 10, arm2 11, chain 12, fist 13, thumb 14, iron 15, ear 16
RIG_GROUP = {1: "fist_far", 2: "fist_far", 3: "fist_far", 5: "remnant", 6: "remnant", 7: "remnant", 8: "head",
             9: "head", 16: "head", 10: "arm_near", 11: "arm_near", 12: "fist_near", 13: "fist_near",
             14: "fist_near", 15: "fist_near"}
FAR_ARM_X = 76             # pixels of the far limb ramp right of this column are the far arm (left: the far leg)
SPLIT = {"at": (-4, 69), "tilt": 0.0}   # trunk pixels above this torn line (and the waist cut) are the hump

# ------------------------------------------------------------------ the torn waist cut
# A cut is a line through C (design units) with a normal pointing into the removed half, tilted back by ``tilt``
# degrees (0: upright, the removed half is up). JAG offsets the line, per pixel step along it, into a torn edge.
JAG = [0, 0, 1, 2, 2, 1, -1, -1, 0, 1, 1, -2, -2, -1]


def P(x: float, y: float) -> tuple[float, float]:
    """Design units -> pixel space (the JUICE-01 ``Canvas.P``)."""
    return (PIVOT[0] + 0.5 + x, PIVOT[1] - y)


def removed(x: int, y: int, cut: dict) -> bool:
    cx, cy = P(*cut["at"])
    a = math.radians(cut["tilt"])
    nx, ny = -math.sin(a), -math.cos(a)          # pixel space (y down): tilt 0 -> (0, -1), up
    qx, qy = x + 0.5 - cx, y + 0.5 - cy
    s = qx * nx + qy * ny
    t = qx * -ny + qy * nx
    return s > JAG[math.floor(t) % len(JAG)]


def cut_point(cut: dict) -> tuple[int, int]:
    x, y = P(*cut["at"])
    return int(x), int(y)


CUT0 = {"at": (-4, 47), "tilt": 0.0}        # frame 0: 13 px above the hip line, above the waist chain


# ------------------------------------------------------------------ the parts: each rig group drawn alone
# Rig part ids of ``J.build`` (creation order): far 0, farfist 1, far2 2, far_iron 3, skin 4, leg 5, cloth 6, waist 7,
# hd 8, hair 9, arm 10, arm2 11, chain 12, fist 13, thumb 14, iron 15, ear 16. The far limb ramp (0) draws the far leg
# first (its call 0) and the far arm second (call 1).
GROUPS = {
    "head": lambda pid, k: pid in (8, 9, 16),
    "arm_near": lambda pid, k: pid in (10, 11),
    "fist_near": lambda pid, k: pid in (12, 13, 14, 15),
    "fist_far": lambda pid, k: pid in (1, 2, 3) or (pid == 0 and k >= 1),
    "trunk": lambda pid, k: pid == 4,
}
PART_ORDER = ["head", "hump", "gut", "arm_near", "fist_near", "fist_far"]
DRAW_ORDER = ["fist_far", "gut", "hump", "head", "arm_near", "fist_near"]     # back to front (rig order)
SPLIT = {"at": (-4, 69), "tilt": 0.0}     # the trunk above the waist cut tears again here: hump above, gut below
NEIGHBOURS4 = [(1, 0), (-1, 0), (0, 1), (0, -1)]
NEIGHBOURS8 = [(dx, dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1) if (dx, dy) != (0, 0)]
SKIN = set("dsmlbvq")


class _Only(J.Canvas):
    """A rig canvas that draws only the shapes ``keep(pid, k)`` accepts (k: the call count of that pid), so a part is
    rendered whole, as if nothing stood in front of it."""
    keep = staticmethod(lambda pid, k: True)

    def __init__(self):
        super().__init__()
        self._calls: dict = {}
        _captured.append(self)

    def _ok(self, pid):
        k = self._calls.get(pid, 0)
        self._calls[pid] = k + 1
        return _Only.keep(pid, k)

    def disc(self, cx, cy, rx, ry, pid):
        if self._ok(pid):
            super().disc(cx, cy, rx, ry, pid)

    def thick(self, pts, radii, pid):
        if self._ok(pid):
            super().thick(pts, radii, pid)

    def poly(self, pts, pid):
        if self._ok(pid):
            super().poly(pts, pid)


def render_group(pose: dict, group: str) -> tuple[dict, J.Canvas]:
    original = J.Canvas
    _Only.keep = staticmethod(GROUPS[group])
    J.Canvas = _Only
    try:
        _captured.clear()
        rows = J.build(pose)
        canvas = _captured[-1]
    finally:
        J.Canvas = original
    pix = {}
    for (x, y), ch in pix_of(rows).items():
        # the face stamp may overhang the silhouette; it belongs to the head only
        if canvas.part[y][x] is None and ch != "K" and group != "head":
            continue
        pix[(x, y)] = ch
    return pix, canvas


def trunk_chunks(pose: dict) -> dict[str, dict]:
    """The trunk drawn alone, above the torn waist cut, split again into the hump and the gut."""
    pix, canvas = render_group(pose, "trunk")
    chunk = {}
    for (x, y), _ch in pix.items():
        if canvas.part[y][x] is not None and removed(x, y, CUT0):
            chunk[(x, y)] = "hump" if removed(x, y, SPLIT) else "gut"
    for (x, y), ch in pix.items():               # outline pixels follow the trunk pixel they outline
        if canvas.part[y][x] is None:
            for dx, dy in NEIGHBOURS4:
                c = chunk.get((x + dx, y + dy))
                if c is not None and canvas.part[y + dy][x + dx] is not None:
                    chunk[(x, y)] = c
                    break
    out = {"hump": {}, "gut": {}}
    for q, c in chunk.items():
        out[c][q] = pix[q]
    out["_trunk"] = {q for q in pix if canvas.part[q[1]][q[0]] is not None}
    return out


# Joint wounds (design units, radius px): where a part was torn from the body. A raw disc of R with one P, ringed
# with B, painted on the part's skin only; the rest of the part keeps its JUICE-01 pixels.
JOINT_WOUNDS = {
    "head": [((17, 77), 4.5)],                       # the neck, behind the shoulder in frame 0
    "hump": [((14, 81), 4.0), ((2, 71), 6.0)],       # the neck socket and the shoulder socket
    "arm_near": [((1, 71), 6.0), ((32, 36), 3.5)],   # the shoulder end and the wrist under the cuff
    "fist_near": [((31, 37), 3.0)],                  # the wrist above the fist
    "fist_far": [((14, 68), 5.0)],                   # the far shoulder
}


def wounds(pid: str, pix: dict, chunks: dict | None = None) -> dict:
    gore = {}
    for (jx, jy), r in JOINT_WOUNDS.get(pid, []):
        cx, cy = P(jx, jy)
        disc = sorted(((math.hypot(x + 0.5 - cx, y + 0.5 - cy), (x, y)) for (x, y), k in pix.items()
                       if k in SKIN and math.hypot(x + 0.5 - cx, y + 0.5 - cy) <= r))
        for i, (d, q) in enumerate(disc):
            gore[q] = "R" if d <= 0.55 * r else ("R" if i % 3 == 2 else "B")
        if disc:
            core = min((q for _d, q in disc), key=lambda q: (q[0] + q[1], q))
            gore[core] = "P"
    if chunks is not None and pid in ("hump", "gut"):
        other = chunks["gut" if pid == "hump" else "hump"]
        face = []
        for (x, y), k in sorted(pix.items()):
            if k not in SKIN:
                continue
            for dx, dy in NEIGHBOURS4:
                q = (x + dx, y + dy)
                if q in other or (q in chunks["_trunk"] and not removed(*q, CUT0)):
                    face.append((x, y))
                    break
        for i, q in enumerate(face):
            gore[q] = "R" if i % 3 == 2 else "B"
        for i, (x, y) in enumerate(face):         # one row in: sparse wet red
            for q in ((x, y - 1), (x, y + 1)):
                if i % 2 == 0 and q in pix and pix[q] in SKIN and q not in gore and q not in face:
                    gore[q] = "R"
                    break
        if face:
            gore[face[len(face) // 2]] = "P"
    return gore


def body_parts(pose: dict) -> dict[str, dict]:
    chunks = trunk_chunks(pose)
    out = {}
    for pid in PART_ORDER:
        pix = chunks[pid] if pid in ("hump", "gut") else render_group(pose, pid)[0]
        xs = [x for x, _ in pix]
        ys = [y for _, y in pix]
        box = (min(xs), min(ys), max(xs), max(ys))
        out[pid] = {"pix": pix, "bbox": box, "origin": ((box[0] + box[2]) // 2, (box[1] + box[3]) // 2),
                    "gore": wounds(pid, pix, chunks)}
    return out


if capture(J.POSES["idle0"])[0] != FRAME0:
    raise SystemExit("the JUICE-01 rig no longer rebuilds the committed idle frame 0; re-cut the parts")
PARTS0 = body_parts(J.POSES["idle0"])


def head_dead() -> dict:
    """The head with the JUICE-01 ``dead`` face (crossed eye, tongue out), at the frame-0 head's cell placement."""
    pose = copy.deepcopy(J.POSES["idle0"])
    pose["face"] = "dead"
    pix = render_group(pose, "head")[0]
    return {"pix": pix, "origin": PARTS0["head"]["origin"], "gore": wounds("head", pix)}


def cell_size() -> int:
    big = max(max(p["bbox"][2] - p["bbox"][0], p["bbox"][3] - p["bbox"][1]) + 1 for p in PARTS0.values())
    cell = 32
    while cell < big + 4:
        cell += 8
    return cell


CELL = cell_size()


# ------------------------------------------------------------------ gibs: boss-scale stamps in the JUICE-01 keys
GIBS = {
    # a torn lump of lit muscle, the wet face down and right
    "gib_flesh_a": (["...KKKK...",
                     ".KKlmmmKK.",
                     "KlmmmsmmsK",
                     "KmmssmsddK",
                     ".KsmsddsdK",
                     "..KsddddK.",
                     "...KKKKK.."],
                    ["..........",
                     "..........",
                     "..........",
                     "......RRP.",
                     "....BRRB..",
                     "...BRB....",
                     ".........."]),
    # a small dark scrap
    "gib_flesh_b": ([".KKK..",
                     "KmmsK.",
                     "KmsddK",
                     ".KsddK",
                     "..KKK."],
                    ["......",
                     "......",
                     "...RB.",
                     "..BR..",
                     "......"]),
    # a chunk of hide with one of his boils on it (the boss's signature skin)
    "gib_boil": (["..KKKK...",
                  ".KmlqbKK.",
                  "KmmqbbbdK",
                  "KmsbbbbdK",
                  "KsmsbbddK",
                  ".KsddddK.",
                  "..KKKKK.."],
                 [".........",
                  ".........",
                  ".........",
                  ".........",
                  ".........",
                  "...BRP...",
                  "........."]),
    # a rib shard, snapped at one end
    "gib_bone": (["KKK........",
                  "KwwKKKKKK..",
                  ".KwwwwwwwKK",
                  "..KKKKKwwwK",
                  ".......KKK."],
                 None),
    # three links of the waist chain, snapped: two rings and the edge-on link between them (clean iron)
    "gib_links": ([".KKK.....KKK.",
                   "KjjjK...KjjjK",
                   "KjKiKKKKKjKiK",
                   "KiKiKjjiKiKiK",
                   "KiiiKKKKKiiiK",
                   ".KKK.....KKK."],
                  None),
    # the blood drop (gore only)
    "drop_blood": (None,
                   [".P.",
                    "RPR",
                    "BRB",
                    ".B."]),
}
GIB_ORDER = ["gib_flesh_a", "gib_flesh_b", "gib_boil", "gib_bone", "gib_links", "drop_blood"]


def stamp_cel(stamp: list[str] | None, size: tuple[int, int]) -> list[str]:
    if stamp is None:
        return rows_of({}, (CELL, CELL))
    w, h = size
    ox, oy = CELL // 2 - w // 2, CELL // 2 - h // 2
    return rows_of({(x + ox, y + oy): ch for (x, y), ch in pix_of(stamp).items()}, (CELL, CELL))


# ------------------------------------------------------------------ the remnant: lower-body rig
def build_lower(pose: dict) -> tuple[list[str], dict, set]:
    """The JUICE-01 rig rules for the lower body only (far leg, trunk, near leg, calf, rag, waist chain), with the
    trunk cut away above ``pose["cut"]``. Returns the body rows, the trunk pixels kept, and the removed trunk pixels."""
    c = J.Canvas()
    far = c.add("far"); skin = c.add("skin"); leg = c.add("skin"); cloth = c.add("cloth"); waist = c.add("iron")
    for limb in pose["far_legs"]:
        c.thick(limb["pts"], limb["r"], far)
    c.thick(pose["torso"]["pts"], pose["torso"]["r"], skin)
    for b in pose["blobs"].values():
        c.disc(*b, skin)
    for limb in pose["near_legs"]:
        c.thick(limb["pts"], limb["r"], leg)
    c.disc(*pose["calf"], leg)
    c.poly(pose["loin"], cloth)
    c.thick(pose["waist_chain"], [1.3] * len(pose["waist_chain"]), waist)
    rows = c.render()
    anchors = dict(pose["blobs"]); anchors["calf"] = pose["calf"]
    for y in range(c.h):                                       # waist chain links (rig rule)
        for x in range(c.w):
            if c.part[y][x] == waist and rows[y][x] in "ij":
                rows[y][x] = "j" if (x // 2) % 2 == 0 else "i"
    for y in range(c.h):                                       # mottled rim (rig rule)
        run = 0
        for x in range(c.w + 1):
            if x < c.w and rows[y][x] == "l":
                run += 1
                continue
            if run >= 6:
                rows[y][x - run + 3] = rows[y][x - run + 4] = "m"
            run = 0
    J.despeckle(rows)
    for name, pts in J.VEINS:
        if name in anchors:
            ax, ay = anchors[name][:2]
            J.stroke(rows, c, [(ax + x, ay + y) for x, y in pts], "v", "mls")
    skin_parts = {skin, leg}
    for name, dx, dy, r in J.BOILS:
        if name not in anchors:
            continue
        ax, ay = anchors[name][:2]
        cx, cy = c.P(ax + dx, ay + dy)
        hl = (int(cx - 0.45 * r), int(cy - 0.45 * r))
        for y in range(int(cy - r) - 2, int(cy + r) + 3):
            for x in range(int(cx - r) - 2, int(cx + r) + 3):
                if not (0 <= x < c.w and 0 <= y < c.h) or c.part[y][x] not in skin_parts or rows[y][x] not in "dsml":
                    continue
                ox, oy = x + 0.5 - cx, y + 0.5 - cy
                d = math.hypot(ox, oy)
                if d <= r:
                    rows[y][x] = "l" if (r >= 2.0 and (x, y) == hl) else ("q" if (-ox - oy) / r > 0.75 else "b")
                elif d <= r + 1.0 and r >= 2.0 and ox + oy > 0.3 * r:
                    rows[y][x] = "d"
    for name, gx, gy in J.GRIME:
        if name not in anchors:
            continue
        ax, ay = anchors[name][:2]
        px, py = c.P(ax + gx, ay + gy)
        for dx in (0, 1):
            if 0 <= int(py) < c.h and 0 <= int(px) + dx < c.w and rows[int(py)][int(px) + dx] in "ml":
                rows[int(py)][int(px) + dx] = "d"
    for y in (PIVOT[1] - 2, PIVOT[1] - 1):
        rows[y] = ["d" if ch in "lms" else ch for ch in rows[y]]
    # the cut: trunk pixels and loose outline pixels in the removed half go; legs, rag and chain always stay
    gone = set()
    for y in range(c.h):
        for x in range(c.w):
            if rows[y][x] == "." or not removed(x, y, pose["cut"]):
                continue
            if c.part[y][x] in (skin, waist, None):        # the waist chain snaps where the trunk is gone
                if c.part[y][x] == skin:
                    gone.add((x, y))
                rows[y][x] = "."
    kept_trunk = {(x, y) for y in range(c.h) for x in range(c.w) if c.part[y][x] == skin and rows[y][x] != "."}
    return ["".join(r) for r in rows], kept_trunk, gone


def rotate_about(v, centre, deg):
    """Rotate every point of a pose value (limb dicts, blob dicts, point lists, single points) about ``centre``."""
    cx, cy = centre

    def r(x, y):
        dx, dy = J.rot(x - cx, y - cy, deg)
        return (cx + dx, cy + dy)
    if isinstance(v, dict) and "pts" in v:
        return {"pts": [r(*p) for p in v["pts"]], "r": v["r"]}
    if isinstance(v, dict):
        return {k: rotate_about(w, centre, deg) for k, w in v.items()}
    if isinstance(v, list) and v and isinstance(v[0], dict):
        return [rotate_about(w, centre, deg) for w in v]
    if isinstance(v, list):
        return [r(*p) for p in v]
    return r(v[0], v[1]) + tuple(v[2:])


def knee(hip, ankle, thigh, shin, forward):
    """Two-bone knee: the point at ``thigh`` from the hip and ``shin`` from the ankle, on the ``forward`` side."""
    (hx, hy), (ax, ay) = hip, ankle
    d = math.hypot(ax - hx, ay - hy)
    d = min(d, thigh + shin - 0.01)
    a = (thigh * thigh - shin * shin + d * d) / (2 * d)
    h = math.sqrt(max(0.0, thigh * thigh - a * a))
    mx, my = hx + a * (ax - hx) / d, hy + a * (ay - hy) / d
    ox, oy = -(ay - hy) / d * h, (ax - hx) / d * h
    k1, k2 = (mx + ox, my + oy), (mx - ox, my - oy)
    return max(k1, k2, key=lambda k: k[0] * forward)


LOWER = ["far_legs", "torso", "blobs", "near_legs", "calf", "loin", "waist_chain"]


def lower_of(name: str) -> dict:
    return {k: copy.deepcopy(J.POSES[name][k]) for k in LOWER}


def bent(drop: float, tilt: float, knee_push: float = 1.0) -> dict:
    """Idle 0 with the hips ``drop`` lower and the trunk tipped back ``tilt`` degrees about the hips; feet and ankles
    stay planted and the knees bend forward (two-bone rule, the idle segment lengths)."""
    p = lower_of("idle0")
    hips = (-7, 34 - drop)
    J.shift(p, ["torso", "blobs", "loin", "waist_chain"], 0, -drop)
    for part in ("torso", "blobs", "loin", "waist_chain"):
        p[part] = rotate_about(p[part], hips, tilt)
    for key, fwd in (("near_legs", 1), ("far_legs", -1 if knee_push < 0 else 1)):
        pts = p[key][0]["pts"]
        h0, k0, a0, f0 = pts
        thigh, shin = math.dist(h0, k0), math.dist(k0, a0)
        h1 = rotate_about([(h0[0], h0[1] - drop)], hips, tilt)[0]
        k1 = knee(h1, a0, thigh, shin, fwd)
        p[key] = [J.L([h1, k1, a0, f0], p[key][0]["r"])]
    J.set_calf(p)
    p["cut"] = {"at": rotate_about([(CUT0["at"][0], CUT0["at"][1] - drop)], hips, tilt)[0], "tilt": tilt}
    return p


def lying() -> dict:
    """The JUICE-01 defeat key 15 lower body, moved 33 px back so the feet stay near where they stood (the legs
    topple backward about the planted feet), the trunk cut 12 px behind the hips."""
    p = lower_of("down15")
    J.shift(p, LOWER, -33, 0)
    p["cut"] = {"at": (-33, 12), "tilt": 90.0}
    return p


def falling() -> dict:
    a, b = bent(10, 14), lying()
    p = J.lerp({k: a[k] for k in LOWER}, {k: b[k] for k in LOWER}, 0.5)
    J.set_calf(p)
    p["cut"] = {"at": J.lerp(a["cut"]["at"], b["cut"]["at"], 0.5), "tilt": 52.0}
    return p


def standing() -> dict:
    p = lower_of("idle0")
    p["cut"] = dict(CUT0)
    return p


# (tag frame name, pose, ticks, gore extra)
REMNANT = [("blown_stand", standing, 6, "gout"), ("blown_sag", lambda: bent(3, 0), 18, "drips"),
           ("blown_buckle", lambda: bent(10, 14), 8, "drips_long"), ("blown_fall", falling, 6, "drips_long"),
           ("blown_remnant", lying, None, "spill")]


def remnant_gore(rows: list[str], kept: set, gone: set, pose: dict, extra: str) -> dict:
    """Rim on the cut face, a spine stub at the back of the cut, and the frame's gout, drips or floor spill."""
    body = pix_of(rows)
    face = sorted(p for p in kept if any((p[0] + dx, p[1] + dy) in gone for dx, dy in NEIGHBOURS4)
                  and body.get(p, ".") in SKIN)
    gore = {}
    for i, p in enumerate(face):
        gore[p] = "R" if i % 3 == 2 else "B"
    if face:
        gore[face[len(face) // 2]] = "P"
    # second row in: sparse wet red
    for i, (x, y) in enumerate(face):
        a = math.radians(pose["cut"]["tilt"])
        q = (x + round(math.sin(a)), y + round(math.cos(a)))
        if i % 2 == 0 and body.get(q, ".") in SKIN and q not in gore:
            gore[q] = "R"
    cx, cy = cut_point(pose["cut"])
    a = math.radians(pose["cut"]["tilt"])
    ux, uy = math.cos(a), -math.sin(a)                     # along the cut (toward the front)
    nx, ny = -math.sin(a), -math.cos(a)                    # out of the cut (into the removed half)
    # spine stub: 2 px of bone standing 3 px out of the cut, 8 px behind the cut centre, with a dark marrow pixel
    sx, sy = cx - 8 * ux, cy - 8 * uy
    for k in range(-1, 3):
        for w in (0, 1):
            x, y = round(sx + k * nx + w * ux), round(sy + k * ny + w * uy)
            gore[(x, y)] = "B" if (k == 2 and w == 1) else ("w" if k >= 0 else gore.get((x, y), "B"))
    if extra == "gout":
        for j, (off, hgt) in enumerate(((-6, 2), (-3, 4), (-1, 5), (1, 3), (3, 5), (5, 2), (8, 3))):
            for k in range(1, hgt + 1):
                x, y = round(cx + off * ux + k * nx), round(cy + off * uy + k * ny)
                if body.get((x, y), ".") == ".":
                    gore[(x, y)] = "P" if k == hgt or (j + k) % 3 == 0 else "R"
    if extra in ("drips", "drips_long"):
        lengths = ((-10, 6), (4, 9), (10, 4)) if extra == "drips" else ((-10, 10), (4, 14), (10, 7))
        for off, n in lengths:
            x0 = round(cx + off * ux)
            ys = sorted(y for (x, y) in face if x == x0)
            if not ys:
                continue
            for k in range(1, n + 1):
                q = (x0, ys[-1] + k)
                if body.get(q, ".") == ".":
                    break
                gore[q] = "B" if k == n else "R"
    if extra == "spill":
        floor = PIVOT[1] - 1
        xs = [x for x, _y in face]
        left = min(xs) if xs else cx
        for k in range(1, 9):
            for dy in (0, 1):
                q = (left - k, floor - dy)
                if body.get(q, ".") == "." and (dy == 0 or k < 6):
                    gore[q] = "B" if (k + dy) % 3 else "R"
    return gore


def remnant_frames() -> list[dict]:
    out = []
    for name, make, ticks, extra in REMNANT:
        pose = make()
        rows, kept, gone = build_lower(pose)
        gore = remnant_gore(rows, kept, gone, pose, extra)
        out.append({"name": name, "ticks": ticks, "body": rows, "gore": rows_of(gore, CANVAS), "pose": pose,
                    "stump": list(cut_point(pose["cut"]))})
    return out


# ------------------------------------------------------------------ grids
def palette_json(keys: set[str]) -> list[dict]:
    out = J.palette_json(keys)
    out += [dict({"key": k, "name": n, "rgba": c}, **({"accent": True} if a else {})) for k, n, c, a in GORE_KEYS
            if k in keys]
    return out


def parts_grid() -> dict:
    frames, tags, keys = [], [], set()
    c = CELL // 2
    entries = [(pid, PARTS0[pid]) for pid in PART_ORDER] + [("head_dead", head_dead())]
    for pid, p in entries:
        ox, oy = p["origin"]
        body = {(x - ox + c, y - oy + c): ch for (x, y), ch in p["pix"].items()}
        gore = {(x - ox + c, y - oy + c): ch for (x, y), ch in p["gore"].items()}
        frames.append({"body": rows_of(body, (CELL, CELL)), "gore": rows_of(gore, (CELL, CELL))})
        tags.append(pid)
    for gid in GIB_ORDER:
        b, g = GIBS[gid]
        size = (len((b or g)[0]), len(b or g))
        frames.append({"body": stamp_cel(b, size), "gore": stamp_cel(g, size)})
        tags.append(gid)
    for cels in frames:
        for rows in cels.values():
            keys |= {ch for row in rows for ch in row if ch != "."}
    return {"format": "pixel-grid-v1", "canvas": [CELL, CELL], "pivot": [c, c], "palette": palette_json(keys),
            "layers": ["body", "gore"],
            "frames": [{"duration_ms": 100, "cels": cels} for cels in frames],
            "tags": [{"name": t, "from": i, "to": i, "direction": "forward"} for i, t in enumerate(tags)]}


def duration_ms(ticks: int | None) -> int:
    return 100 if ticks is None else round(ticks * 1000 / TICK_HZ)


def pose_grid(frames: list[dict] | None = None) -> dict:
    frames = frames or remnant_frames()
    keys = set()
    for f in frames:
        for rows in (f["body"], f["gore"]):
            keys |= {ch for row in rows for ch in row if ch != "."}
    return {"format": "pixel-grid-v1", "canvas": list(CANVAS), "pivot": list(PIVOT), "palette": palette_json(keys),
            "layers": ["body", "gore"],
            "frames": [{"duration_ms": duration_ms(f["ticks"]), "cels": {"body": f["body"], "gore": f["gore"]}}
                       for f in frames],
            "tags": [{"name": "blown", "from": 0, "to": len(frames) - 1, "direction": "forward"}]}


# ------------------------------------------------------------------ manifests and configs
def rel(path: Path) -> str:
    return str(path.relative_to(ROOT))


PATHS = {kind: (OUT / f"brute_blown_{kind}.grid.json", OUT / f"brute_blown_{kind}.ase",
                OUT / f"brute_blown_{kind}.pixelart.json", MANIFESTS / f"brute_blown_{kind}.json", f"brute_blown_{kind}")
         for kind in ("pose", "parts")}

# id -> (class, mass, spin, settle, bounce, ttl, presets, material)
PART_FLAGS = {
    "head": ("wound", "medium", "fast", "roll", 0.3, "keep", [2, 3, 4], "troglodyte_flesh"),
    "hump": ("wound", "heavy", "slow", "flop", 0.15, "keep", [2, 3, 4], "troglodyte_flesh"),
    "gut": ("wound", "heavy", "slow", "flop", 0.15, "keep", [4], "troglodyte_flesh"),
    "arm_near": ("wound", "heavy", "slow", "flop", 0.2, "long", [4], "troglodyte_flesh"),
    "fist_near": ("wound", "heavy", "slow", "flop", 0.2, "keep", [2, 3, 4], "troglodyte_flesh"),
    "fist_far": ("wound", "heavy", "slow", "flop", 0.2, "long", [3, 4], "troglodyte_flesh"),
    "head_dead": ("wound", "medium", "fast", "roll", 0.3, "keep", [2, 3, 4], "troglodyte_flesh"),
    "gib_flesh_a": ("gib", "light", "fast", "bounce", 0.45, "short", [3, 4], "troglodyte_flesh"),
    "gib_flesh_b": ("gib", "light", "fast", "bounce", 0.45, "short", [3, 4], "troglodyte_flesh"),
    "gib_boil": ("gib", "light", "fast", "bounce", 0.4, "short", [3, 4], "troglodyte_flesh"),
    "gib_bone": ("gib", "light", "fast", "clatter", 0.4, "short", [4], "bone"),
    "gib_links": ("clean", "light", "fast", "clatter", 0.4, "long", [2, 3, 4], "iron"),
    "drop_blood": ("blood", "light", "none", "static", 0.0, "short", [2, 3, 4], "blood"),
}


def base_manifest(kind: str, grid: dict) -> dict:
    g, ase, _cfg, _man, stem = PATHS[kind]
    what = "standing remnant (legs, rag and waist chain)" if kind == "pose" else "body parts, head_dead and gibs"
    return {
        "schema_version": 1, "id": f"{stem}_v1", "type": "character_animation",
        "source_path": rel(ase), "grid_source": rel(g), "output_atlas": f"generated/art/{stem}.png",
        "output_metadata": f"generated/art/{stem}.json", "palette_id": PALETTE_ID,
        "frame_size": grid["canvas"], "pivot": grid["pivot"], "animation_tags": [t["name"] for t in grid["tags"]],
        "required_alpha": True,
        "owner": ("AI-authored boss death art (fan-concept layer: Floor 1 Gym troglodyte boss; runtime role IP-neutral "
                  "brute_boss)"),
        "tool_version": "LibreSprite=1.3 / Aseprite-compatible",
        "provenance": {
            "origin": (f"BRUTE-BLOWN ({SPEC}): the brute_boss dynamite finish {what}, generated by "
                       "scripts/author_brute_blown.py from the committed JUICE-01 idle frame 0 and the JUICE-01 rig "
                       "rules (parts are unchanged cuts of frame 0; the remnant is the rig's lower body); no image-model "
                       "output, no tracing, no resampling"),
            "generator": ("Cut rules, remnant keys, gibs and spec: Claude Opus. Presenter wiring, validators, tests and "
                          "evidence: Claude Sonnet. Independent review pending (Claude Opus)"),
            "generated_art": True,
            "input_reference_ids": ["assets/source/characters/troglodyte/juicer/juice_01.grid.json"],
        },
        "license": LICENSE, "review_status": "prototype_fixture_unapproved",
    }


def pose_manifest(frames: list[dict]) -> dict:
    grid = pose_grid(frames)
    m = base_manifest("pose", grid)
    m["death_poses"] = {
        "spec": SPEC, "variant": "BRUTE", "finish": "brute_blown", "tick_hz": TICK_HZ, "hold_preview_ms": 100,
        "facing": "right", "mirror": "x' = W - x around the pivot column", "layers": grid["layers"],
        "status": "wired into the presenter, the boss art and the camera; independent review pending",
        "floor_impact_frame": len(frames) - 1,
        "frames": [{"index": i, "tag": "blown", "name": f["name"], "ticks": f["ticks"],
                    "duration_ms": duration_ms(f["ticks"]), "author": "key",
                    "anchors": {"stump": f["stump"]}} for i, f in enumerate(frames)],
    }
    return m


def parts_manifest() -> dict:
    grid = parts_grid()
    m = base_manifest("parts", grid)
    out = []
    dead = head_dead()
    for i, t in enumerate(grid["tags"]):
        pid = t["name"]
        cls, mass, spin, settle, bounce, ttl, presets, material = PART_FLAGS[pid]
        entry = {"id": pid, "frame": i, "cell": [CELL, CELL], "pivot": [CELL // 2, CELL // 2], "anchors": {},
                 "frame0_origin": None, "class": cls, "material": material, "presets": presets,
                 "gore_layer": pid not in ("gib_bone", "gib_links"), "mass": mass, "spin": spin, "settle": settle,
                 "bounce": bounce}
        if pid in PARTS0:
            entry["frame0_origin"] = list(PARTS0[pid]["origin"])
        if pid == "head_dead":
            entry["frame0_origin"] = list(dead["origin"])
        if pid == "head":
            entry["swap_on_first_contact"] = "head_dead"
        if cls == "blood":
            entry["on_contact"] = "decal_splat_s"
        if cls in ("wound", "gib", "blood"):
            entry["stain"] = "decal_splat_s"
        if pid in ("head", "head_dead"):
            entry["trail"] = "decal_smear"
        entry["ttl"] = ttl
        out.append(entry)
    m["death_parts"] = {
        "spec": SPEC, "variant": "BRUTE", "finish": "brute_blown", "cell": [CELL, CELL],
        "pivot": [CELL // 2, CELL // 2], "layers": grid["layers"], "mirror": f"x' = {CELL} - x around the cell pivot",
        "status": "wired into the presenter, the boss art and the camera; independent review pending",
        "key_frames": [], "preset_filter": {"1": "none (brute_ko_timber staging)",
                                            "2": "head, hump, fist_near, links, drops (gore muted)",
                                            "3": "adds fist_far and the flesh and boil gibs", "4": "all"},
        "base_spec": "docs/02-art/gob-02-death-spec.md", "always_shown_layers": ["body"],
        "frame0_reference": "assets/source/characters/troglodyte/juicer/juice_01.grid.json#frame0",
        "parts": out,
    }
    return m


def config(kind: str, grid: dict) -> dict:
    g, _ase, _cfg, man, stem = PATHS[kind]
    import pixel_grid_to_ase as pg
    rep = pg.lint_grid(grid)
    n = len(grid["frames"])
    if kind == "pose":
        frames = [[i, None if f["duration_ms"] == 100 and i == n - 1 else round(f["duration_ms"] * TICK_HZ / 1000)]
                  for i, f in enumerate(grid["frames"])]
        tags = {"blown": {"playback": "hold", "contact": "free", "frames": frames}}
    else:
        tags = {t["name"]: {"playback": "hold", "contact": "free", "frames": [[t["from"], None]]} for t in grid["tags"]}
    return {
        "format": "pixelart-asset-v1", "asset_id": stem.replace("_", "-"),
        "title": (f"BRUTE-BLOWN {'remnant pose sheet' if kind == 'pose' else 'parts sheet'} ({SPEC}); "
                  f"{n} frame{'s' if n != 1 else ''}"),
        "grid": rel(g), "manifest": rel(man),
        "frame_size": grid["canvas"], "pivot": grid["pivot"], "contact_row": None, "tick_hz": TICK_HZ, "hold_ms": 100,
        "facing": "right",
        "rules": {"max_colors": 20, "max_isolated_per_frame": 0,
                  "max_orphans_per_frame": max(rep["orphan_count_per_frame"]),
                  "canvas_margin": [0, 0, 0, 0], "unique_frames": True, "holes": False},
        "tags": tags,
    }


def outputs() -> list[tuple[Path, Path, dict, Path, dict, Path, dict]]:
    frames = remnant_frames()
    outs = []
    for kind, grid, man in (("pose", pose_grid(frames), pose_manifest(frames)),
                            ("parts", parts_grid(), parts_manifest())):
        g, ase, cfg, mpath, _stem = PATHS[kind]
        outs.append((g, ase, grid, mpath, man, cfg, config(kind, grid)))
    return outs


# ------------------------------------------------------------------ evidence
def rgba(grid: dict) -> dict:
    return {p["key"]: tuple(int(p["rgba"][i:i + 2], 16) for i in (1, 3, 5, 7)) for p in grid["palette"]}


MUTED = {"R": "B", "P": "B"}


def cel_image(cels: dict, size, pal, preset: int = 4):
    from PIL import Image
    im = Image.new("RGBA", tuple(size), (0, 0, 0, 0))
    for layer in ("body", "gore"):
        rows = cels.get(layer)
        if rows is None or (layer == "gore" and preset == 1):
            continue
        for (x, y), ch in pix_of(rows).items():
            if layer == "gore" and preset == 2:
                ch = MUTED.get(ch, ch)
            im.putpixel((x, y), pal[ch])
    return im


def text(draw, xy, s, fill=(220, 210, 190)):
    draw.text(xy, s, fill=fill)


def contact(out: Path, scale: int = 4) -> None:
    """Design contact sheet at x4: idle 0, the parts drawn over blown_stand (the re-tile), an exploded view; the five
    remnant frames; every part cell; and the preset 2 (muted) look of the remnant and the head."""
    from PIL import Image, ImageDraw
    parts = parts_grid()
    pose = pose_grid()
    ppal, opal = rgba(parts), rgba(pose)
    base = load(J.GRID)
    bpal = rgba(base)
    bg, panel = (26, 22, 34), (40, 34, 52)
    crop = (34, 32, 140, 136)                     # around the standing boss
    lcrop = (20, 86, 140, 136)                    # around the remnant frames
    pad, lab = 10, 14
    rows: list[list[tuple[str, object]]] = []
    # row A
    idle = cel_image({"body": FRAME0}, CANVAS, bpal)
    stand = cel_image({"body": pose["frames"][0]["cels"]["body"]}, CANVAS, opal)
    over = stand.copy()
    for name in DRAW_ORDER:
        i = PART_ORDER.index(name)
        cell = cel_image({"body": parts["frames"][i]["cels"]["body"]}, (CELL, CELL), ppal)
        ox, oy = PARTS0[name]["origin"]
        over.alpha_composite(cell, (ox - CELL // 2, oy - CELL // 2))
    exploded = Image.new("RGBA", (220, 136), (0, 0, 0, 0))
    exploded.alpha_composite(stand, (30, 0))
    push = {"head": (14, -22), "hump": (-16, -26), "gut": (-24, -6), "arm_near": (24, -12), "fist_near": (34, 6),
            "fist_far": (44, -10)}
    for i, t in enumerate(parts["tags"][:6]):
        cell = cel_image(parts["frames"][i]["cels"], (CELL, CELL), ppal)
        ox, oy = PARTS0[t["name"]]["origin"]
        dx, dy = push[t["name"]]
        exploded.alpha_composite(cell, (30 + ox - CELL // 2 + dx, oy - CELL // 2 + dy))
    rows.append([("JUICE-01 idle 0", idle.crop(crop)), ("parts over blown_stand", over.crop(crop)),
                 ("exploded view (preset 4)", exploded.crop((crop[0] + 10, 0, crop[2] + 70, crop[3])))])
    rows.append([(f"{i} {f['cels'] and pose_frame_name(i)}", cel_image(f["cels"], CANVAS, opal).crop(lcrop))
                 for i, f in enumerate(pose["frames"])])
    cells = [(t["name"], cel_image(parts["frames"][i]["cels"], (CELL, CELL), ppal)) for i, t in enumerate(parts["tags"])]
    rows.append(cells[:7])
    rows.append(cells[7:])
    rows.append([("blown_stand preset 2", cel_image(pose["frames"][0]["cels"], CANVAS, opal, 2).crop(lcrop)),
                 ("blown_remnant preset 2", cel_image(pose["frames"][-1]["cels"], CANVAS, opal, 2).crop(lcrop)),
                 ("head preset 2", cel_image(parts["frames"][0]["cels"], (CELL, CELL), ppal, 2))])
    width = max(sum(im.width * scale + pad for _n, im in r) for r in rows) + pad
    height = sum(max(im.height for _n, im in r) * scale + lab + pad for r in rows) + pad
    sheet = Image.new("RGB", (width, height), bg)
    draw = ImageDraw.Draw(sheet)
    y = pad
    for r in rows:
        x = pad
        h = max(im.height for _n, im in r) * scale
        for name, im in r:
            big = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
            draw.rectangle([x, y + lab, x + big.width - 1, y + lab + big.height - 1], fill=panel)
            sheet.paste(big, (x, y + lab), big)
            text(draw, (x, y), name)
            x += big.width + pad
        y += h + lab + pad
    out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out, optimize=False)


def pose_frame_name(i: int) -> str:
    return REMNANT[i][0]


# --- the timing strip: a deterministic design preview of the spec's staging (not the presenter)
GRAVITY = 1050.0           # px/s^2, feel::KNOCK_GRAVITY
MASS = {"heavy": 0.7, "medium": 1.0, "light": 1.0}
PRESET4 = {"parts": ["head", "hump", "gut", "arm_near", "fist_near", "fist_far"],
           "gibs": {"gib_flesh_a": 3, "gib_flesh_b": 3, "gib_boil": 3, "gib_bone": 2, "gib_links": 2},
           "drops": 12}
CHARGE_DX = 18             # the stick lies 18 px in front of the boss pivot (preview)
IMPACT_DY = 70             # I is 70 px above the floor at the charge x (clamped, spec section 6)


def vfx_frame(grid: dict, tag: str, age: int):
    """Frame index of a once-played tag at ``age`` ticks (None before or after)."""
    t = next(t for t in grid["tags"] if t["name"] == tag)
    acc = 0
    for i in range(t["from"], t["to"] + 1):
        acc += round(grid["frames"][i]["duration_ms"] * TICK_HZ / 1000)
        if age < acc:
            return i
    return None


def simulate(seed: int = 0x0B10, ticks: int = 200):
    """Pieces as (id, x, y, angle) per tick, pivot-relative px (y up)."""
    rng = random.Random(seed)
    meta = PART_FLAGS
    rest: dict = {}
    ix, iy = CHARGE_DX, IMPACT_DY
    pieces = []
    for pid in PRESET4["parts"]:
        ox, oy = PARTS0[pid]["origin"]
        sx, sy = ox - PIVOT[0], PIVOT[1] - oy
        dx, dy = sx - ix, sy - iy
        d = math.hypot(dx, dy)
        ux, uy = (0.0, 1.0) if d < 2 else (dx / d, dy / d)
        sp = rng.uniform(160, 300) * MASS[meta[pid][1]]
        pieces.append([pid, sx, sy, ux * sp, uy * sp + rng.uniform(60, 120), 0.0, spin(rng, meta[pid][2]), meta[pid]])
        b = PARTS0[pid]["bbox"]
        rest[pid] = (b[2] - b[0], b[3] - b[1])
    for gid, n in PRESET4["gibs"].items():
        for _ in range(n):
            a = math.radians(rng.uniform(20, 160))
            sp = rng.uniform(180, 340)
            pieces.append([gid, ix + rng.uniform(-10, 10), iy + rng.uniform(-10, 10), math.cos(a) * sp,
                           math.sin(a) * sp, 0.0, spin(rng, meta[gid][2]), meta[gid]])
    for _ in range(PRESET4["drops"]):
        a = math.radians(rng.uniform(15, 165))
        sp = rng.uniform(140, 300)
        pieces.append(["drop_blood", ix + rng.uniform(-8, 8), iy, math.cos(a) * sp, math.sin(a) * sp, 0.0, 0.0,
                       meta["drop_blood"]])
    frames = []
    dt = 1 / TICK_HZ
    resting = [False] * len(pieces)
    for _t in range(ticks):
        frames.append([(p[0], p[1], p[2], p[5], resting[k]) for k, p in enumerate(pieces)])
        for k, p in enumerate(pieces):
            if resting[k]:
                continue
            p[4] -= GRAVITY * dt
            p[1] += p[3] * dt
            p[2] += p[4] * dt
            p[5] += p[6] * dt
            w, h = rest.get(p[0], (6, 6))
            lie = 0.0 if w >= h else 90.0                  # a heavy part settles on its long side
            ground = 9 if p[7][3] == "roll" else min(w, h) / 2 - 2
            if p[2] <= ground:
                p[2] = ground
                if p[7][0] == "blood" or abs(p[4]) * p[7][4] < 40:
                    resting[k] = True
                    if p[7][3] != "roll":
                        p[5] = lie + round((p[5] - lie) / 180) * 180
                else:
                    p[4] = -p[4] * p[7][4]
                    p[3] *= 0.6
    return frames


def spin(rng, cls):
    if cls == "none":
        return 0.0
    lo, hi = (720, 1080) if cls == "fast" else (180, 360)
    return rng.uniform(lo, hi) * (1 if rng.random() < 0.5 else -1)


STRIP_TICKS = [-1, 0, 3, 8, 16, 24, 32, 38, 60, 150]
EVENTS = {-1: "design preview, not presenter output", 0: "X: sprite hidden, parts, burst, kick 6 px, racks shudder", 3: "", 8: "", 16: "", 24: "buckle",
          32: "fall", 38: "X+38: floor impact, dust, kick 3 px, pool", 60: "", 150: "rest"}


def strip(out: Path, scale: int = 2) -> None:
    from PIL import Image, ImageDraw
    parts, pose = parts_grid(), pose_grid()
    ppal, opal = rgba(parts), rgba(pose)
    base = load(J.GRID)
    vfx01 = load(ROOT / "assets/source/vfx/explosion/vfx_01.grid.json")
    bvfx = load(OUT / "brute_boss_f01_vfx.grid.json")
    rack = load(OUT / "brute_boss_f01_rack.grid.json")
    sim = simulate()
    tag_index = {t["name"]: t["from"] for t in parts["tags"]}
    W, H = 260, 170
    floor_y = 150
    px0 = 150                                     # the boss pivot column in the panel
    start = [0]
    for _n, _m, ticks, _e in REMNANT:
        start.append(start[-1] + (ticks or 10 ** 6))
    panels = []
    for t in STRIP_TICKS:
        im = Image.new("RGBA", (W, H), (34, 28, 40, 255))
        d = ImageDraw.Draw(im)
        d.rectangle([0, floor_y, W, H], fill=(58, 46, 44, 255))
        d.line([0, floor_y, W, floor_y], fill=(90, 72, 60, 255))
        # a hanging rack (behind), shuddering for 12 ticks from X
        rk = rack["tags"]
        hang = next(x for x in rk if x["name"] == "rack_hang")["from"]
        shud = next(x for x in rk if x["name"] == "rack_shudder")
        fr = hang if not (0 <= t < 12) else shud["from"] + (t // 3) % 2
        rim = cel_image(rack["frames"][fr]["cels"], rack["canvas"], rgba(rack))
        im.alpha_composite(rim, (20 - rack["pivot"][0] + 48, 70 - rack["pivot"][1]))
        if t < 0:
            body = cel_image({"body": FRAME0}, CANVAS, rgba(base))
            im.alpha_composite(body, (px0 - PIVOT[0], floor_y - PIVOT[1]))
            d.rectangle([px0 + CHARGE_DX - 2, floor_y - 3, px0 + CHARGE_DX + 2, floor_y - 1], fill=(200, 60, 40, 255))
        else:
            k = max(i for i in range(len(REMNANT)) if start[i] <= t)
            rem = cel_image(pose["frames"][k]["cels"], CANVAS, opal)
            pieces = sim[min(t, len(sim) - 1)]

            def draw(rest_now):
                for pid, x, y, ang, rest in pieces:
                    if rest != rest_now:
                        continue
                    cell = cel_image(parts["frames"][tag_index[pid]]["cels"], (CELL, CELL), ppal)
                    if ang:
                        cell = cell.rotate(ang, resample=Image.NEAREST)
                    im.alpha_composite(cell, (round(px0 + x - CELL / 2), round(floor_y - y - CELL / 2)))
            draw(True)                                  # settled parts lie behind the remnant (BBLOWN-AD)
            im.alpha_composite(rem, (px0 - PIVOT[0], floor_y - PIVOT[1]))
            impact = start[-2]
            if t >= impact:
                for tag, dy in (("floor_dust", 0), ("blood_pool", 0)):
                    age = t - impact - (6 if tag == "blood_pool" else 0)
                    i = vfx_frame(bvfx, tag, age) if age >= 0 else None
                    if i is None and tag == "blood_pool" and age >= 0:
                        i = next(x for x in bvfx["tags"] if x["name"] == tag)["to"]
                    if i is not None:
                        v = cel_image(bvfx["frames"][i]["cels"], bvfx["canvas"], rgba(bvfx))
                        stump = pose_manifest_stump(pose, k)
                        cx = px0 + (stump - PIVOT[0]) if tag == "blood_pool" else px0 - 20
                        im.alpha_composite(v, (cx - bvfx["pivot"][0], floor_y - bvfx["pivot"][1] + dy))
            draw(False)                                 # parts in flight pass in front
            i = vfx_frame(vfx01, "burst", t)
            if i is not None:
                v = cel_image(vfx01["frames"][i]["cels"], vfx01["canvas"], rgba(vfx01))
                im.alpha_composite(v, (px0 + CHARGE_DX - 24, floor_y - IMPACT_DY - 24))
        kick, axis = 0, "x"                       # X: 6 px away from the charge; X+38: 3 px down (the floor hit)
        if 0 <= t < 10:
            kick = round(6 * (10 - t) / 10)
        elif 38 <= t < 46:
            kick, axis = round(3 * (46 - t) / 8), "y"
        label = f"X{'+' if t >= 0 else ''}{t}" if t else "X"
        if t < 0:
            label = "X-1 (idle 0)"
        panels.append((im, label, kick, axis, EVENTS.get(t, "")))
    cols = 5
    lab = 26
    sheet = Image.new("RGB", (cols * (W * scale + 8) + 8, 2 * (H * scale + lab + 8) + 8), (22, 18, 28))
    dd = ImageDraw.Draw(sheet)
    for n, (im, label, kick, axis, ev) in enumerate(panels):
        x = 8 + (n % cols) * (W * scale + 8)
        y = 8 + (n // cols) * (H * scale + lab + 8)
        big = im.resize((W * scale, H * scale), Image.NEAREST)
        shifted = Image.new("RGB", big.size, (34, 28, 40))
        shifted.paste(big, (-kick * scale, 0) if axis == "x" else (0, kick * scale))
        sheet.paste(shifted, (x, y + lab))
        text(dd, (x, y), f"{label}   camera kick {kick} px {'back' if axis == 'x' else 'down'}" if kick else label)
        if ev:
            text(dd, (x, y + 12), ev, fill=(200, 170, 120))
    out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out, optimize=False)


def pose_manifest_stump(pose: dict, k: int) -> int:
    return remnant_frames()[k]["stump"][0]


def debug(out_dir: Path) -> None:
    from PIL import Image
    out_dir.mkdir(parents=True, exist_ok=True)
    colours = {"head": (230, 80, 80), "hump": (80, 200, 90), "gut": (80, 140, 230), "arm_near": (240, 200, 60),
               "fist_near": (255, 255, 255), "fist_far": (200, 90, 220), "remnant": (90, 90, 90)}
    S = 4
    im = Image.new("RGB", (CANVAS[0] * S, CANVAS[1] * S), (30, 30, 40))
    for (x, y) in pix_of(remnant_frames()[0]["body"]):
        im.paste(colours["remnant"], (x * S, y * S, x * S + S, y * S + S))
    for part in DRAW_ORDER:
        for (x, y) in PARTS0[part]["pix"]:
            im.paste(colours[part], (x * S, y * S, x * S + S, y * S + S))
    im.save(out_dir / "cuts_x4.png")
    for pid, p in PARTS0.items():
        b = p["bbox"]
        print(pid, "bbox", b, "size", (b[2] - b[0] + 1, b[3] - b[1] + 1), "px", len(p["pix"]), "rim", len(p["gore"]))


def retile_diff() -> int:
    """Pixels where (parts over blown_stand) differ from idle frame 0 (the seams the arm, fist and chain covered)."""
    stand = pix_of(remnant_frames()[0]["body"])
    composed = dict(stand)
    for pid in DRAW_ORDER:
        composed.update(PARTS0[pid]["pix"])
    f0 = pix_of(FRAME0)
    return sum(1 for p in set(f0) | set(composed) if f0.get(p) != composed.get(p))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("command", choices=["sheets", "evidence", "debug"])
    parser.add_argument("out", nargs="?")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    if args.command == "debug":
        debug(Path(args.out or "."))
        print("re-tile differences:", retile_diff())
        return 0
    if args.command == "evidence":
        out = Path(args.out or ROOT / "docs/evidence/brute-blown/design")
        contact(out / "parts_remnant_contact_x4.png")
        strip(out / "timing_strip_x2.png")
        print(f"wrote {out}/parts_remnant_contact_x4.png and timing_strip_x2.png")
        return 0
    outs = outputs()
    if args.check:
        same = all(g.is_file() and g.read_text(encoding="utf-8") == dump(grid)
                   and m.is_file() and m.read_text(encoding="utf-8") == json.dumps(man, indent=2) + "\n"
                   and c.is_file() and c.read_text(encoding="utf-8") == json.dumps(cfg, indent=1) + "\n"
                   for g, _a, grid, m, man, c, cfg in outs)
        print("BRUTE-BLOWN sheets up to date" if same else "BRUTE-BLOWN sheets differ from the generator")
        return 0 if same else 1
    import pixel_grid_to_ase as pg
    for g, ase, grid, m, man, c, cfg in outs:
        g.write_text(dump(grid), encoding="utf-8")
        pg.write_ase(grid, ase)
        m.write_text(json.dumps(man, indent=2) + "\n", encoding="utf-8")
        c.write_text(json.dumps(cfg, indent=1) + "\n", encoding="utf-8")
        print(f"wrote {rel(g)}, {rel(ase)}, {rel(m)}, {rel(c)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
