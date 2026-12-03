#!/usr/bin/env python3
"""GENERIC-BLAST-SLICER authoring record: one data-driven slicer for the exploded (blast) finish of any species.

Usage:

    python3 scripts/author_blast_parts.py sheets [--check] [SPECIES ...]
    python3 scripts/author_blast_parts.py auto SPECIES --grid GRID.grid.json [--label LABEL] [--layers body,costume]
    python3 scripts/author_blast_parts.py debug OUT_DIR [SPECIES ...]
    python3 scripts/author_blast_parts.py contact OUT.png [SPECIES ...]

The input is a per-species **cut table**, ``assets/data/death/blast_cuts/<species>.json`` (schema
``docs/03-tech/generic-blast-slicer.md``): the source sprite, frame and layers, the ordered region rules of the part
cuts (or none, which selects the automatic fallback: three horizontal bands of the opaque bounding box), the gib
recolour maps and an optional signature gag piece. ``sheets`` (re)writes, for every table, a one-frame pose grid (the
idle frame the parts re-tile), a parts grid (the cuts, the five generic gibs and the blood drop), their ``.ase`` sources,
their ``pixelart-asset-v1`` configs and their manifests, the runtime registry
(``assets/data/death/blast_species.json``) and the profile overlay (``assets/data/death/species_death_profiles_blast.json``)
of the species the generic Rust wiring covers. A species listed in ``assets/data/death/blast_cuts/exclusions.json`` is refused.

Construction (no concept pixels, no tracing, no new character key): each opaque pixel of the approved idle frame goes to
exactly one part by the ordered region rules; a part is its pixels moved, unchanged, into a cell with its bounding-box
centre on the cell centre (``frame0_origin`` is that centre in sprite pixels), so the parts re-tile the sprite to the
pixel. The gore layer adds a wound rim on every cut face (dark clot, a few wet reds, one bright pixel). The gibs and the
blood drop are the GOB-02 cels recoloured to the species' keys. Presentation-only art tooling. The rules and the
troglodyte sheets it reproduces byte for byte are ``docs/02-art/trog-fx-01-spec.md`` section 2.
"""
from __future__ import annotations

import argparse
import copy
import json
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

CUTS_DIR = ROOT / "assets/data/death/blast_cuts"
EXCLUSIONS = CUTS_DIR / "exclusions.json"
REGISTRY = ROOT / "assets/data/death/blast_species.json"
OVERLAY = ROOT / "assets/data/death/species_death_profiles_blast.json"
GLOBAL_PROFILES = ROOT / "assets/data/death/species_death_profiles.json"
# ENEMY-1: the warren's own profile overlay. The blast overlay is layered over it, so its species are "known": the
# exploded recipe goes in front of theirs (`recipes_first`) instead of adding a second row.
SWARM_PROFILES = ROOT / "assets/data/death/species_death_profiles_swarm.json"
# ENEMY-2: the yard's own profile overlay, merged the same way (the Bard's exploded recipe goes in front of its own).
YARD_PROFILES = ROOT / "assets/data/death/species_death_profiles_yard.json"
MANIFESTS = ROOT / "assets/manifests"
GOB_PARTS = ROOT / "assets/source/characters/goblin/death/goblin_a_death_parts.grid.json"
GOB_MANIFEST = MANIFESTS / "goblin_a_death_parts.json"
SPEC = "docs/03-tech/generic-blast-slicer.md"
LICENSE = ("Fan-concept art published under owner-reported scope ART-PUBLICATION-ALL-V1; no public reuse license; "
           "no game/asset-pack distribution rights")
GORE_KEYS = [("R", "red_mid", "#b8322eff", False), ("B", "blood_dark", "#6e1a22ff", False),
             ("P", "blood_wet", "#e2434bff", True)]
CELL_STEP = 8
MIN_CELL = 32
PRESETS = {  # the GOB-02 preset filters of the same part kinds (trog-fx-01 spec section 4)
    "head": [1, 2, 3, 4], "torso_upper": [2, 3, 4], "torso_lower": [4], "arm_near": [3, 4], "arm_far": [4],
    "leg_near": [3, 4], "leg_far": [3, 4],
}
PART_FLAGS = {  # id -> (class, mass, spin, settle, bounce, ttl)
    "head": ("wound", "medium", "fast", "roll", 0.35, "keep"),
    "torso_upper": ("wound", "heavy", "slow", "flop", 0.2, "keep"),
    "torso_lower": ("wound", "heavy", "slow", "flop", 0.2, "keep"),
    "arm_near": ("wound", "light", "fast", "flop", 0.3, "long"),
    "arm_far": ("wound", "light", "fast", "flop", 0.3, "long"),
    "leg_near": ("wound", "medium", "slow", "flop", 0.25, "long"),
    "leg_far": ("wound", "medium", "slow", "flop", 0.25, "long"),
}
# The part vocabulary in manifest order; a signature gag piece (a table's ``gag``) always comes last.
PART_ORDER = ["head", "torso_upper", "torso_lower", "arm_near", "arm_far", "leg_near", "leg_far"]
GENERIC = ["gib_flesh_a", "gib_flesh_b", "gib_bone", "gib_rag", "drop_blood"]
# The explosion presets (spec section 4): preset 2 throws the head and the upper torso, preset 3 adds an arm and a leg,
# preset 4 every cut. A gag piece rides along at presets 2 to 4.
PRESET2 = ["head", "torso_upper"]
PRESET3 = ["head", "torso_upper", "arm_near", "leg_near"]
# The automatic fallback (SLICE-AD2): rows of the opaque bounding box, in percent of its height.
FALLBACK_BANDS = [("head", 30), ("torso_upper", 65), ("leg_near", 100)]
# GOB-02 gib body keys: the flesh shades, the outline, the tooth and the rag keys.
GIB_SKIN_KEYS = ["a", "s", "m", "l", "K", "w"]
GIB_RAG_KEYS = ["r", "t", "u"]
NEIGHBOURS8 = [(dx, dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1) if (dx, dy) != (0, 0)]
ROLES = ("pose", "parts")


def load(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def dump(grid: dict) -> str:
    return json.dumps(grid, indent=1) + "\n"


def rel(path: Path) -> str:
    return str(path.relative_to(ROOT))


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


# --------------------------------------------------------------------------------------------- the data -----------

def exclusions() -> dict[str, str]:
    """Species id -> why the slicer refuses it (SLICE-AD4; the list lives in data)."""
    return {e["id"]: e["reason"] for e in load(EXCLUSIONS)["species"]}


class Refused(ValueError):
    """The species is excluded from the blast finish (SLICE-AD4)."""


def refuse_if_excluded(species: str) -> None:
    banned = exclusions()
    if species in banned:
        raise Refused(f"{species}: excluded from the generic blast slicer ({banned[species]})")


def validate_table(t: dict, name: str) -> dict:
    need = ["species", "stem", "label", "wired", "source", "recolour"]
    missing = [k for k in need if k not in t]
    if missing:
        raise ValueError(f"{name}: cut table lacks {missing}")
    if t.get("format") != "blast-cuts-v1":
        raise ValueError(f"{name}: format must be blast-cuts-v1")
    if t["wired"] not in ("legacy", "generic"):
        raise ValueError(f"{name}: wired must be legacy or generic")
    refuse_if_excluded(t["species"])
    variant = t.get("variant")
    if variant is not None and not ({"of", "index"} <= set(variant) and variant["of"] != t["species"]):
        raise ValueError(f"{name}: variant must be {{\"of\": <species>, \"index\": <n>}} naming another species")
    return t


def tables(only: list[str] | None = None) -> dict[str, dict]:
    """Species id -> its cut table, in file name order. A species id that is excluded is refused."""
    out = {}
    for path in sorted(CUTS_DIR.glob("*.json")):
        if path == EXCLUSIONS:
            continue
        t = validate_table(load(path), path.name)
        if path.stem != t["species"]:
            raise ValueError(f"{path.name}: the file name must be the species id {t['species']!r}")
        out[t["species"]] = t
    if only:
        unknown = [s for s in only if s not in out]
        for s in unknown:
            refuse_if_excluded(s)
        if unknown:
            raise ValueError(f"no cut table for {unknown}")
        out = {s: out[s] for s in only}
    return out


def in_range(v: int, rng: list) -> bool:
    lo, hi = rng
    return (lo is None or v >= lo) and (hi is None or v <= hi)


def line_side(line: list, x: int, y: int) -> int:
    """Sign of ``y`` against the line through (x0, y0) and (x1, y1) (x1 > x0), in integers: positive = below it
    (larger y), zero = on it, negative = above it."""
    x0, y0, x1, y1 = line
    return (y - y0) * (x1 - x0) - (y1 - y0) * (x - x0)


def box_holds(box: dict, x: int, y: int, key: str) -> bool:
    """A box: inclusive ``x`` and ``y`` ranges, optional ``keys``, and optional lines ``below`` (y on or under the line
    [x0, y0, x1, y1]) and ``above`` (y on or over it): a diagonal cut that follows the silhouette."""
    return (in_range(x, box.get("x", [None, None])) and in_range(y, box.get("y", [None, None]))
            and ("keys" not in box or key in box["keys"])
            and ("below" not in box or line_side(box["below"], x, y) >= 0)
            and ("above" not in box or line_side(box["above"], x, y) <= 0))


def rule_holds(rule: dict, x: int, y: int, key: str) -> bool:
    """A rule is one box (``x``, ``y`` inclusive ranges, ``keys`` optional) or ``any`` of several."""
    boxes = rule["any"] if "any" in rule else [rule]
    return any(box_holds(b, x, y, key) for b in boxes)


# ----------------------------------------------------------------------------------------------- the cut ---------

class Cut:
    """One species' cut: the source frame, the part assignment and everything derived from them."""

    def __init__(self, table: dict):
        self.t = table
        self.species = table["species"]
        self.stem = table["stem"]
        self.label = table["label"]
        src = table["source"]
        self.src_grid = load(ROOT / src["grid"])
        frame = src.get("frame", 0)
        cels = self.src_grid["frames"][frame]["cels"]
        self.layers = src.get("layers") or self.src_grid["layers"]   # default: every layer, bottom to top
        merged: dict = {}
        for layer in self.layers:
            merged.update(pix_of(cels.get(layer, [])))
        self.body = merged
        self.auto = "rules" not in table
        self.rest = table.get("rest", "torso_upper")
        # Each generated part one 8-connected component (SLICE-AD7), unless the table says otherwise: the legacy
        # troglodyte tables keep their small islands (byte-identical sheets) and the fallback bands keep a pair of legs.
        self.connected = table.get("connected", table["wired"] != "legacy" and "rules" in table)
        self.out_dir = ROOT / table.get("out_dir", "assets/source/characters/generic_blast/death")
        self.owner = assign_parts(self)
        self.parts = parts_of(self)
        if "torso_upper" not in self.parts:
            raise ValueError(f"{self.species}: no torso_upper part (the burst leaves from it)")
        self.variant = table.get("variant")
        self.cell = cell_of(self.parts)
        self.gag = table.get("gag")
        self.flags = dict(PART_FLAGS)
        if self.gag:
            g = self.gag
            self.flags[g["id"]] = (g["class"], g["mass"], g["spin"], g["settle"], g["bounce"], g["ttl"])

    # ----- the part ids of this species, in manifest order
    def part_ids(self) -> list[str]:
        return list(self.parts)

    def explosion_tables(self) -> dict[str, list[str]]:
        """Preset (2, 3, 4) -> the part ids the burst throws (SLICE-AD1; same rule as the troglodyte tables)."""
        ids = set(self.parts)
        gag = [self.gag["id"]] if self.gag else []
        p2 = [p for p in PRESET2 if p in ids] + gag
        p3 = [p for p in PRESET3 if p in ids] + gag
        p4 = [p for p in PART_ORDER if p in ids] + gag
        return {"2": p2, "3": p3, "4": p4}

    def paths(self, kind: str) -> tuple[Path, Path, Path, Path, str]:
        stem = f"{self.stem}_death_{kind}"
        return (self.out_dir / f"{stem}.grid.json", self.out_dir / f"{stem}.ase",
                self.out_dir / f"{stem}.pixelart.json", MANIFESTS / f"{stem}.json", stem)


def fallback_part(cut_rows: tuple[int, int], y: int) -> str:
    y0, y1 = cut_rows
    height = y1 - y0 + 1
    pct = (y - y0) * 100
    for part, upto in FALLBACK_BANDS:
        if pct < upto * height or upto == 100:
            return part
    raise AssertionError("unreachable")


def assign_parts(cut: Cut) -> dict:
    """Every opaque pixel of the source frame -> its part id (the ordered rules, or the automatic bands)."""
    out = {}
    if cut.auto:
        ys = [y for _, y in cut.body]
        span = (min(ys), max(ys))
        for (x, y) in cut.body:
            out[(x, y)] = fallback_part(span, y)
    else:
        for (x, y), key in cut.body.items():
            for rule in cut.t["rules"]:
                if rule_holds(rule, x, y, key):
                    out[(x, y)] = rule["part"]
                    break
            else:
                out[(x, y)] = cut.rest
    out = heal(out)
    if cut.auto:
        out = name_torso(out)
    if cut.connected:
        out = connect(out)
    return out


def name_torso(owner: dict) -> dict:
    """The burst leaves from ``torso_upper``. A fallback whose middle band is empty drops it cleanly: the largest
    surviving part takes the id (a single surviving band is the torso)."""
    sizes = Counter(owner.values())
    if "torso_upper" in sizes or not sizes:
        return owner
    best = max(sorted(sizes), key=lambda k: sizes[k])
    return {p: ("torso_upper" if o == best else o) for p, o in owner.items()}


def components(owner: dict, part: str) -> list[list]:
    """The 8-connected components of ``part``, largest first (ties by first pixel)."""
    todo = {p for p, o in owner.items() if o == part}
    out = []
    for start in sorted(todo):
        if start not in todo:
            continue
        comp, stack = [], [start]
        todo.discard(start)
        while stack:
            x, y = stack.pop()
            comp.append((x, y))
            for dx, dy in NEIGHBOURS8:
                q = (x + dx, y + dy)
                if q in todo:
                    todo.discard(q)
                    stack.append(q)
        out.append(sorted(comp))
    return sorted(out, key=lambda c: (-len(c), c[0]))


def connect(owner: dict) -> dict:
    """Make every part one connected component: each smaller piece of a split part goes to the neighbouring part it
    touches most (a piece touching no other part is left, the source frame itself being split there)."""
    for _ in range(64):
        changed = False
        for part in sorted(set(owner.values())):
            for comp in components(owner, part)[1:]:
                votes: dict = {}
                for x, y in comp:
                    for dx, dy in NEIGHBOURS8:
                        q = (x + dx, y + dy)
                        if q in owner and owner[q] != part:
                            votes[owner[q]] = votes.get(owner[q], 0) + 1
                if votes:
                    best = max(sorted(votes), key=lambda k: votes[k])
                    for c in comp:
                        owner[c] = best
                    changed = True
        if not changed:
            break
    return owner


def heal(owner: dict) -> dict:
    """A scrap of 1 or 2 pixels cut off from its part joins the neighbouring part it touches most (V05)."""
    changed = True
    while changed:
        changed = False
        seen: set = set()
        for start in sorted(owner):
            if start in seen:
                continue
            part = owner[start]
            comp, stack = [], [start]
            seen.add(start)
            while stack:
                x, y = stack.pop()
                comp.append((x, y))
                for dx, dy in NEIGHBOURS8:
                    q = (x + dx, y + dy)
                    if q in owner and q not in seen and owner[q] == part:
                        seen.add(q)
                        stack.append(q)
            if len(comp) > 2:
                continue
            votes: dict = {}
            for x, y in comp:
                for dx, dy in NEIGHBOURS8:
                    q = (x + dx, y + dy)
                    if q in owner and owner[q] != part:
                        votes[owner[q]] = votes.get(owner[q], 0) + 1
            if votes:
                best = max(sorted(votes), key=lambda k: votes[k])
                for c in comp:
                    owner[c] = best
                changed = True
    return owner


def parts_of(cut: Cut) -> dict[str, dict]:
    """Part id -> {pix: {(x, y): key} in sprite pixels, bbox, origin}."""
    ids = list(dict.fromkeys(list(PART_ORDER) + [r["part"] for r in cut.t.get("rules", [])] + [cut.rest]))
    gag = cut.t.get("gag", {}).get("id")
    order = [p for p in ids if p != gag and p in PART_ORDER] + ([gag] if gag else [])
    unknown = [p for p in ids if p not in order]
    if unknown:
        raise ValueError(f"{cut.species}: unknown part ids {unknown} (vocabulary {PART_ORDER}, gag {gag})")
    out: dict[str, dict] = {}
    for pid in order:
        pix = {p: cut.body[p] for p, o in cut.owner.items() if o == pid}
        if not pix:
            continue
        xs = [x for x, _ in pix]
        ys = [y for _, y in pix]
        box = (min(xs), min(ys), max(xs), max(ys))
        out[pid] = {"pix": pix, "bbox": box, "origin": ((box[0] + box[2]) // 2, (box[1] + box[3]) // 2)}
    return out


def cell_of(parts: dict[str, dict]) -> int:
    big = max(max(p["bbox"][2] - p["bbox"][0] + 1, p["bbox"][3] - p["bbox"][1] + 1) for p in parts.values())
    need = big + 4
    cell = MIN_CELL
    while cell < need:
        cell += CELL_STEP
    return cell


def wound_rim(cut: Cut, pid: str) -> dict:
    """The gore layer of a cut part: a dark clot on every pixel facing another part (outline pixels excepted)."""
    if cut.gag and pid == cut.gag["id"] and not cut.gag.get("gore_layer", False):
        return {}                                   # a clean prop, not flesh
    part = cut.parts[pid]
    outline = outline_key(cut)
    rim = {}
    n = 0
    for (x, y), key in sorted(part["pix"].items()):
        if key == outline:
            continue
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            other = cut.owner.get((x + dx, y + dy))
            if other is not None and other != pid:
                n += 1
                rim[(x, y)] = "R" if n % 3 == 0 else "B"
                break
    if rim:
        wet = sorted(rim)[len(rim) // 2]
        rim[wet] = "P"
    return rim


def outline_key(cut: Cut) -> str:
    """The sprite's outline key: the palette entry named ``outline*``, else ``K``."""
    for p in cut.src_grid["palette"]:
        if p["name"].startswith("outline"):
            return p["key"]
    return "K"


def palette_for(cut: Cut, keys: set[str]) -> list[dict]:
    base = {p["key"]: p for p in cut.src_grid["palette"]}
    out = [dict(base[k]) for k in sorted(keys & set(base))]
    # ENEMY-2: a sprite that already carries a gore key at the very same colour (the Bard's scarf: R and B) shares it
    # instead of declaring it twice; a key of another colour still fails the duplicate check.
    out += [dict({"key": k, "name": n, "rgba": c}, **({"accent": True} if a else {}))
            for k, n, c, a in GORE_KEYS
            if k in keys and not (k in base and base[k]["rgba"].lower() == c.lower())]
    return out


def luminance(rgba: str) -> float:
    r, g, b = (int(rgba[i:i + 2], 16) for i in (1, 3, 5))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def fallback_recolour(cut: Cut) -> dict:
    """SLICE-AD2: the gibs take the sprite's two most common non-outline colours (the darker for the deep shades and the
    rag keys, the lighter for the light shades, the tooth and the rag highlight)."""
    outline = outline_key(cut)
    counts = Counter(k for k in cut.body.values() if k != outline)
    common = [k for k, _ in sorted(counts.items(), key=lambda kv: (-kv[1], kv[0]))][:2]
    if not common:
        raise ValueError(f"{cut.species}: no non-outline colour in the source frame")
    pal = {p["key"]: p["rgba"] for p in cut.src_grid["palette"]}
    common.sort(key=lambda k: luminance(pal[k]))
    dark, light = common[0], common[-1]
    return {"skin": {"a": dark, "s": dark, "m": light, "l": light, "K": outline, "w": light},
            "rag": {"r": dark, "t": dark, "u": light}}


def recolour_maps(cut: Cut) -> dict:
    return fallback_recolour(cut) if cut.t["recolour"] == "auto" else cut.t["recolour"]


def generic_cels(cut: Cut, gid: str) -> dict:
    gob = load(GOB_PARTS)
    index = {t["name"]: t["from"] for t in gob["tags"]}[gid]
    cels = gob["frames"][index]["cels"]
    shift = (cut.cell - 32) // 2
    maps = recolour_maps(cut)
    mapping = dict(maps["skin"])
    mapping.update(maps["rag"])

    def moved(rows: list[str], recolour_body: bool) -> list[str]:
        pix = {}
        for (x, y), ch in pix_of(rows).items():
            pix[(x + shift, y + shift)] = mapping.get(ch, ch) if recolour_body else ch
        return rows_of(pix, (cut.cell, cut.cell))

    return {"body": moved(cels["body"], True), "prop": rows_of({}, (cut.cell, cut.cell)),
            "gore": moved(cels["gore"], False)}


def parts_grid(cut: Cut) -> dict:
    cell = cut.cell
    frames, tags, keys = [], [], set()
    ids = list(cut.parts) + GENERIC
    for i, pid in enumerate(ids):
        if pid in cut.parts:
            p = cut.parts[pid]
            ox, oy = p["origin"]
            c = cell // 2
            body = {(x - ox + c, y - oy + c): ch for (x, y), ch in p["pix"].items()}
            gore = {(x - ox + c, y - oy + c): ch for (x, y), ch in wound_rim(cut, pid).items()}
            cels = {"body": rows_of(body, (cell, cell)), "prop": rows_of({}, (cell, cell)),
                    "gore": rows_of(gore, (cell, cell))}
        else:
            cels = generic_cels(cut, pid)
        remap = cut.t.get("remap_keys")
        if remap:   # SLICE-AD8: fold a key into another in this parts sheet only (the gown sheet's 20-colour limit)
            cels = {layer: ["".join(remap.get(ch, ch) for ch in row) for row in rows] for layer, rows in cels.items()}
        for rows in cels.values():
            keys |= {ch for row in rows for ch in row if ch != "."}
        frames.append({"duration_ms": 100, "cels": cels})
        tags.append({"name": pid, "from": i, "to": i, "direction": "forward"})
    return {"format": "pixel-grid-v1", "canvas": [cell, cell], "pivot": [cell // 2, cell // 2],
            "palette": palette_for(cut, keys), "layers": ["body", "prop", "gore"], "frames": frames, "tags": tags}


def pose_grid(cut: Cut) -> dict:
    src = cut.src_grid
    w, h = src["canvas"]
    body = rows_of(cut.body, (w, h))
    keys = {ch for row in body for ch in row if ch != "."}
    empty = ["." * w] * h
    return {"format": "pixel-grid-v1", "canvas": src["canvas"], "pivot": src["pivot"],
            "palette": palette_for(cut, keys), "layers": ["body", "prop", "gore"],
            "frames": [{"duration_ms": 100, "cels": {"body": body, "prop": empty, "gore": empty}}],
            "tags": [{"name": "idle0", "from": 0, "to": 0, "direction": "forward"}]}


# ---------------------------------------------------------------------------------------- manifests and configs ---

def base_manifest(cut: Cut, kind: str, grid: dict) -> dict:
    t = cut.t
    g, ase, _cfg, _man, stem = cut.paths(kind)
    label = cut.label
    wo = t["work_order"]
    spec = t["spec"]
    return {
        "schema_version": 1, "id": f"{stem}_v1", "type": "character_animation",
        "source_path": rel(ase), "grid_source": rel(g), "output_atlas": f"generated/art/{stem}.png",
        "output_metadata": f"generated/art/{stem}.json", "palette_id": t["palette_id"],
        "frame_size": grid["canvas"], "pivot": grid["pivot"], "animation_tags": [x["name"] for x in grid["tags"]],
        "required_alpha": True,
        "owner": f"AI-authored enemy art (fan-concept layer: {t['family']} {label}; runtime role IP-neutral)",
        "tool_version": "LibreSprite=1.3 / Aseprite-compatible",
        "provenance": {
            "origin": (f"{wo} ({spec}): the {label}'s death {'reference pose' if kind == 'pose' else 'parts'} cut by "
                       f"{t['script']} from the committed {t['source_label']} idle frame 0 (parts re-tile the sprite; "
                       "gibs and the blood drop are the GOB-02 cels recoloured); no image-model output, no tracing, "
                       "no new key"),
            "generator": ("Cut rules and spec: Claude Sonnet (execution tier, reuse of approved pixels). "
                          "Independent review by Claude Opus pending"),
            "generated_art": True,
            "input_reference_ids": t["reference_ids"],
        },
        "license": LICENSE, "review_status": "prototype_fixture_unapproved",
    }


STATUS = "executor pass complete; independent review pending; wired into the Bevy presenter"


def pose_manifest(cut: Cut) -> dict:
    grid = pose_grid(cut)
    m = base_manifest(cut, "pose", grid)
    m["death_poses"] = {
        "spec": cut.t["spec"], "variant": cut.t["variant_tag"], "tick_hz": 60, "hold_preview_ms": 100,
        "facing": cut.t.get("facing", "right"), "mirror": "x' = W - x around the pivot column",
        "layers": grid["layers"], "status": STATUS,
        "frames": [{"index": 0, "tag": "idle0", "ticks": None, "duration_ms": 100, "author": "executor", "anchors": {}}],
    }
    return m


def generic_meta(cut: Cut, pid: str, frame: int) -> dict:
    gob = {p["id"]: p for p in load(GOB_MANIFEST)["death_parts"]["parts"]}
    p = copy.deepcopy(gob[pid])
    cell = cut.cell
    p["frame"] = frame
    p["cell"] = [cell, cell]
    p["pivot"] = [cell // 2, cell // 2]
    shift = (cell - 32) // 2
    p["anchors"] = {k: [v[0] + shift, v[1] + shift] for k, v in p["anchors"].items()}
    p["material"] = cut.t["material"] if p["material"] == "goblin_flesh" else p["material"]
    return p


def parts_manifest(cut: Cut) -> dict:
    grid = parts_grid(cut)
    m = base_manifest(cut, "parts", grid)
    cell = grid["canvas"][0]
    gag_id = cut.gag["id"] if cut.gag else None
    out = []
    for i, t in enumerate(grid["tags"]):
        pid = t["name"]
        if pid in cut.parts:
            cls, mass, spin, settle, bounce, ttl = cut.flags[pid]
            if pid == gag_id:
                g = cut.gag
                presets, material, gore = g["presets"], g["material"], bool(g.get("gore_layer", False))
            else:
                presets, material, gore = PRESETS[pid], cut.t["material"], True
            out.append({"id": pid, "frame": i, "cell": [cell, cell], "pivot": [cell // 2, cell // 2], "anchors": {},
                        "frame0_origin": list(cut.parts[pid]["origin"]), "class": cls,
                        "material": material, "presets": presets,
                        "gore_layer": gore, "mass": mass, "spin": spin, "settle": settle, "bounce": bounce,
                        "stain": "decal_splat_s" if gore else None, "ttl": ttl})
            if out[-1]["stain"] is None:
                del out[-1]["stain"]
            continue
        out.append(generic_meta(cut, pid, i))
    m["death_parts"] = {
        "spec": cut.t["spec"], "variant": cut.t["variant_tag"], "cell": [cell, cell], "pivot": [cell // 2, cell // 2],
        "layers": grid["layers"], "mirror": f"x' = {cell} - x around the cell pivot", "status": STATUS,
        "key_frames": [],
        "preset_filter": {"1": "clean parts and head", "2": "wound (gore muted), clean, blood drops",
                          "3": "wound, clean, gib, blood", "4": "all"},
        "base_spec": "docs/02-art/gob-02-death-spec.md", "always_shown_layers": ["body", "prop"], "parts": out,
    }
    return m


def config(cut: Cut, kind: str) -> dict:
    g, _ase, _cfg, man, stem = cut.paths(kind)
    grid = pose_grid(cut) if kind == "pose" else parts_grid(cut)
    import pixel_grid_to_ase as pg
    rep = pg.lint_grid(grid)
    n = len(grid["frames"])
    return {
        "format": "pixelart-asset-v1", "asset_id": stem.replace("_", "-"),
        "title": (f"{cut.t['work_order']} {cut.label} death {'reference pose' if kind == 'pose' else 'parts sheet'} "
                  f"({cut.t['spec']}); {n} frame{'s' if n != 1 else ''}"),
        "grid": rel(g), "manifest": rel(man),
        "frame_size": grid["canvas"], "pivot": grid["pivot"], "contact_row": None, "tick_hz": 60, "hold_ms": 100,
        "facing": "right",
        "rules": {"max_colors": cut.t.get("max_colors", 20), "max_isolated_per_frame": 0,
                  "max_orphans_per_frame": max(rep["orphan_count_per_frame"]),
                  "canvas_margin": [0, 0, 0, 0], "unique_frames": True, "holes": False},
        "tags": {x["name"]: {"playback": "hold", "contact": "free", "frames": [[x["from"], None]]}
                 for x in grid["tags"]},
    }


def outputs(cuts: dict[str, Cut]) -> list[tuple[Path, Path, dict, Path, dict, Path, dict]]:
    outs = []
    for cut in cuts.values():
        for kind, grid, man in (("pose", pose_grid(cut), pose_manifest(cut)),
                                ("parts", parts_grid(cut), parts_manifest(cut))):
            g, ase, cfg, mpath, _stem = cut.paths(kind)
            outs.append((g, ase, grid, mpath, man, cfg, config(cut, kind)))
    return outs


# ------------------------------------------------------------------------- registry and profile overlay ----------

def exploded_finish(species: str) -> str:
    return f"{species}_exploded"


def registry(cuts: dict[str, Cut]) -> dict:
    """The runtime list of the species the generic Rust wiring covers (``wired`` generic), with the burst's part lists."""
    rows = []
    for cut in cuts.values():
        if cut.t["wired"] != "generic":
            continue
        row = {"species": cut.species, "stem": cut.stem, "finish": exploded_finish(cut.species),
               "tables": cut.explosion_tables()}
        if cut.variant:
            row["costume_of"], row["costume"] = cut.variant["of"], cut.variant["index"]
        rows.append(row)
    return {
        "format": "blast-species-v1",
        "comment": ("Generated by scripts/author_blast_parts.py from assets/data/death/blast_cuts/. The species the "
                    "generic blast wiring covers: each has the pose and parts manifests "
                    "assets/manifests/<stem>_death_{pose,parts}.json, the exploded finish id, and the part ids the "
                    "burst throws at gore presets 2 to 4. Presentation only."),
        "species": rows,
    }


def overlay(cuts: dict[str, Cut]) -> dict:
    """The profile rows: a point blank blast plays ``<species>_exploded``. A species the global file has gets the recipe
    in front of its own; any other species is added, and every other defeat takes its (artless) fallback."""
    base_profiles = {s["id"]: s for s in load(GLOBAL_PROFILES)["species"]}
    known = set(base_profiles)
    for extra in (SWARM_PROFILES, YARD_PROFILES):
        if extra.is_file():
            known |= {s["id"] for s in load(extra).get("add_species", [])}
    recipe = lambda sp: {"kind": "exploded", "finish": exploded_finish(sp), "causes": ["blast"],  # noqa: E731
                         "min_force": "catastrophic"}
    first, added = [], []
    for cut in cuts.values():
        if cut.t["wired"] != "generic":
            continue
        if cut.variant:
            # A costume variant (SLICE-AD7) is its own species key (the slot hook picks it by spawn parity): the blast row
            # first, then every recipe and the fallback of the species it is a costume of.
            base = base_profiles[cut.variant["of"]]
            added.append({"id": cut.species, "body_material": base["body_material"],
                          "fallback_finish": base["fallback_finish"],
                          "recipes": [recipe(cut.species)] + copy.deepcopy(base["recipes"])})
        elif cut.species in known:
            first.append({"id": cut.species, "recipes_first": [recipe(cut.species)]})
        else:
            added.append({"id": cut.species, "body_material": "organic",
                          "fallback_finish": f"{cut.species}_down", "recipes": [recipe(cut.species)]})
    return {
        "schema_version": 2,
        "comment": ("GENERIC-BLAST-SLICER (docs/03-tech/generic-blast-slicer.md): generated by "
                    "scripts/author_blast_parts.py. A point blank blast explodes the listed species into its own cut "
                    "parts; every other defeat keeps the finish it already had. Read as an overlay in front of "
                    "whichever profiles the presenter has; the global file stays byte-identical. Presentation only."),
        "species": first, "add_species": added,
    }


def json_text(value: dict, indent: int = 2) -> str:
    return json.dumps(value, indent=indent) + "\n"


# --------------------------------------------------------------------------------------------- review tools ------

def debug(cuts: dict[str, Cut], out_dir: Path) -> None:
    from PIL import Image
    out_dir.mkdir(parents=True, exist_ok=True)
    colours = {"head": (230, 80, 80), "torso_upper": (80, 200, 90), "torso_lower": (80, 140, 230),
               "arm_near": (240, 200, 60), "arm_far": (200, 90, 220), "leg_near": (60, 220, 220),
               "leg_far": (240, 140, 60), "bell": (255, 255, 255)}
    for species, cut in cuts.items():
        xs = [x for x, _ in cut.body]
        ys = [y for _, y in cut.body]
        x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
        S = 8
        im = Image.new("RGB", ((x1 - x0 + 1) * S, (y1 - y0 + 1) * S), (30, 30, 40))
        for (x, y), part in cut.owner.items():
            c = colours.get(part, (255, 255, 255))
            for dy in range(S):
                for dx in range(S):
                    im.putpixel(((x - x0) * S + dx, (y - y0) * S + dy), c)
        im.save(out_dir / f"{species}_cuts.png")
        print(species, "cell", cut.cell, {k: (v["bbox"], len(v["pix"])) for k, v in cut.parts.items()})


def contact(cuts: dict[str, Cut], out: Path, scale: int = 4) -> None:
    """The parts at x4 (body and gore layers, the preset 4 look), one row per species, each part in its own cell with its
    id; the pose (idle frame 0) leads the row. Review evidence, byte-deterministic."""
    from PIL import Image, ImageDraw
    pad, label_h = 6, 12
    rows = []
    for cut in cuts.values():
        grid = parts_grid(cut)
        pal = {p["key"]: tuple(int(p["rgba"][i:i + 2], 16) for i in (1, 3, 5, 7)) for p in grid["palette"]}
        cell = grid["canvas"][0]
        pose = pose_grid(cut)
        pw, ph = pose["canvas"]
        pal_pose = {p["key"]: tuple(int(p["rgba"][i:i + 2], 16) for i in (1, 3, 5, 7)) for p in pose["palette"]}
        tiles = [(f"{cut.label} idle 0", pose["frames"][0]["cels"], pw, ph, pal_pose)]
        tiles += [(t["name"], grid["frames"][t["from"]]["cels"], cell, cell, pal) for t in grid["tags"]]
        rows.append(tiles)
    width = max(sum(t[2] * scale + pad for t in tiles) for tiles in rows) + pad
    height = sum(max(t[3] for t in tiles) * scale + label_h + pad for tiles in rows) + pad
    im = Image.new("RGB", (width, height), (26, 22, 34))
    draw = ImageDraw.Draw(im)
    y = pad
    for tiles in rows:
        x = pad
        h = max(t[3] for t in tiles) * scale
        for name, cels, w, hh, pal in tiles:
            draw.rectangle([x, y + label_h, x + w * scale - 1, y + label_h + hh * scale - 1], fill=(92, 86, 108))
            for layer in ("body", "prop", "gore"):
                for (px, py), ch in pix_of(cels[layer]).items():
                    draw.rectangle([x + px * scale, y + label_h + py * scale, x + px * scale + scale - 1,
                                    y + label_h + py * scale + scale - 1], fill=pal[ch])
            draw.text((x, y), name, fill=(220, 210, 190))
            x += w * scale + pad
        y += h + label_h + pad
    out.parent.mkdir(parents=True, exist_ok=True)
    im.save(out, optimize=False)


# --------------------------------------------------------------------------------------------- the fallback -------

def auto_table(species: str, grid: str, label: str | None, layers: list[str] | None = None) -> dict:
    """SLICE-AD2: a minimal cut table (no rules, automatic gib colours): the fallback cut of ``species``."""
    refuse_if_excluded(species)
    return {
        "format": "blast-cuts-v1", "species": species, "stem": species,
        "label": label or species.replace("_", " ").title(), "wired": "generic",
        "work_order": "GENERIC-BLAST-SLICER", "spec": SPEC, "variant_tag": "BLAST",
        "script": "scripts/author_blast_parts.py", "family": "Floor 1", "source_label": "approved",
        "palette_id": f"{species}-blast-v0", "material": f"{species}_flesh", "reference_ids": [],
        "out_dir": f"assets/source/characters/generic_blast/{species}/death",
        "source": {"grid": grid, "frame": 0, **({"layers": layers} if layers else {})},
        "recolour": "auto",
    }


def write_auto_table(species: str, grid: str, label: str | None, layers: list[str] | None) -> Path:
    """Write the fallback cut table of ``species`` to ``assets/data/death/blast_cuts/`` (see [`auto_table`])."""
    path = CUTS_DIR / f"{species}.json"
    path.write_text(json_text(auto_table(species, grid, label, layers), 1), encoding="utf-8")
    return path


# --------------------------------------------------------------------------------------------------- CLI ---------

def build(only: list[str] | None = None) -> dict[str, Cut]:
    return {s: Cut(t) for s, t in tables(only).items()}


def write_all(cuts: dict[str, Cut], all_cuts: dict[str, Cut] | None) -> None:
    """Write the sheets of ``cuts``; with ``all_cuts`` also the runtime registry and the profile overlay."""
    import pixel_grid_to_ase as pg
    for g, ase, grid, m, man, c, cfg in outputs(cuts):
        g.parent.mkdir(parents=True, exist_ok=True)
        g.write_text(dump(grid), encoding="utf-8")
        pg.write_ase(grid, ase)
        m.write_text(json_text(man), encoding="utf-8")
        c.write_text(json.dumps(cfg, indent=1) + "\n", encoding="utf-8")
        print(f"wrote {rel(g)}, {rel(ase)}, {rel(m)}, {rel(c)}")
    if all_cuts is not None:
        REGISTRY.write_text(json_text(registry(all_cuts)), encoding="utf-8")
        OVERLAY.write_text(json_text(overlay(all_cuts)), encoding="utf-8")
        print(f"wrote {rel(REGISTRY)}, {rel(OVERLAY)}")


def check_all(cuts: dict[str, Cut], all_cuts: dict[str, Cut] | None) -> bool:
    import pixel_grid_to_ase as pg
    same = True
    for g, ase, grid, m, man, c, cfg in outputs(cuts):
        same &= (g.is_file() and g.read_text(encoding="utf-8") == dump(grid)
                 and m.is_file() and m.read_text(encoding="utf-8") == json_text(man)
                 and c.is_file() and c.read_text(encoding="utf-8") == json.dumps(cfg, indent=1) + "\n"
                 and ase.is_file() and ase.read_bytes() == ase_bytes(pg, grid))
    if all_cuts is not None:
        same &= REGISTRY.is_file() and REGISTRY.read_text(encoding="utf-8") == json_text(registry(all_cuts))
        same &= OVERLAY.is_file() and OVERLAY.read_text(encoding="utf-8") == json_text(overlay(all_cuts))
    return bool(same)


def ase_bytes(pg, grid: dict) -> bytes:
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        p = Path(d) / "x.ase"
        pg.write_ase(grid, p)
        return p.read_bytes()


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("command", choices=["sheets", "auto", "debug", "contact"])
    parser.add_argument("args", nargs="*", help="sheets: species ids; auto: the species id; debug, contact: OUT then species ids")
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--grid", help="auto: the source pixel-grid-v1 file (repository relative)")
    parser.add_argument("--fallback", action="append", default=[], metavar="GRID",
                        help="contact: also show the automatic fallback cut of this sprite grid (not written to disk)")
    parser.add_argument("--label")
    parser.add_argument("--layers", help="auto: the source layers to composite, comma separated (default: all, bottom to top)")
    args = parser.parse_args(argv)
    try:
        if args.command == "auto":
            if len(args.args) != 1 or not args.grid:
                parser.error("auto needs SPECIES and --grid")
            path = write_auto_table(args.args[0], args.grid, args.label,
                                    args.layers.split(",") if args.layers else None)
            print(f"wrote {rel(path)}")
            cuts = build([args.args[0]])
            write_all(cuts, build())
            return 0
        if args.command == "debug":
            debug(build(args.args[1:] or None), Path(args.args[0] if args.args else "."))
            return 0
        if args.command == "contact":
            shown = build(args.args[1:]) if args.args[1:] else (build() if not args.fallback else {})
            for grid in args.fallback:
                name = Path(grid).name.split(".")[0]
                shown[f"fallback_{name}"] = Cut(auto_table(f"fallback_{name}", grid, name))
            contact(shown, Path(args.args[0] if args.args else "contact_sheet_x4.png"))
            return 0
        cuts = build(args.args or None)
        if args.check:
            same = check_all(cuts, build())
            print("blast sheets up to date" if same else "blast sheets differ from the generator")
            return 0 if same else 1
        write_all(cuts, build())
        return 0
    except Refused as err:
        print(f"refused: {err}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
