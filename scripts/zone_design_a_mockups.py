#!/usr/bin/env python3
"""ZONE-DESIGN-A mock-ups: zone 1 (Ossuary Breach, room act1_chase) and zone 6 (Dry Baths, room
hazards) composed from real art only, with no placeholder boxes.

Inputs: the approved Floor 01 kit (``floor01_act1_kit.json`` and the kits it extends, from the
exported atlases in ``generated/art``), the new ZONE-DESIGN-A grid sources
(``assets/source/props/floor01/zone_design_a``, rendered in memory), the approved danger-FX atlases
(acid, Rot nest) and the approved actor atlases (Carl, Donut, Dozer size study, slime, goblin, Rot).
The layouts are built here as data (``env-kit-layout`` shape) from the room geometry in the
``f01_act1_chase`` and ``f01_hazards`` room files; the lighting pass is ``env_kit_light.render_lit``
(presentation only). Nothing here is runtime data or a Bevy capture.

Outputs in ``docs/evidence/zone-design-a/``:
``zone1_ossuary_breach_640x360.png``, ``zone1_ossuary_breach_2x.png``, ``zone1_ossuary_breach_room.png``
and the same three for ``zone6_dry_baths``, ``pieces_contact_2x.png`` (every new grid with its pivot),
``landmark_read.png`` (the two landmark keys in their lit rooms at 1x, as a value map and at 2x: the
silhouette-gate input),
plus ``layout_checks.json`` (machine checks that back the
LR table in the README). Run ``bash scripts/export_assets.sh`` first (it builds ``generated/art``).

Usage::

    python3 scripts/zone_design_a_mockups.py [--out docs/evidence/zone-design-a]
"""
from __future__ import annotations

import argparse
import copy
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import env_kit as ek  # noqa: E402
import env_kit_light as el  # noqa: E402
import author_zone_design_a as za  # noqa: E402

KIT = "assets/source/terrain/floor01/floor01_act1_kit.json"
SAMPLE = "assets/levels/floor01/corridor_abc_sample.json"
GEN = ROOT / "generated" / "art"
TILE = ek.TILE
HEIGHT = 400
ROOM_Y = 272  # layout y = room y - 272 (room floor 580 -> walking line 308)
WALK = 308
HEADER = 44


# ---------------------------------------------------------------------------
# Kit injection: new grids, danger-FX frames and a blank parallax strip
# ---------------------------------------------------------------------------

def grid_image(grid: dict) -> Image.Image:
    pal = {e["key"]: tuple(int(e["rgba"][i:i + 2], 16) for i in (1, 3, 5, 7)) for e in grid["palette"]}
    w, h = grid["canvas"]
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    px = img.load()
    for y, row in enumerate(grid["frames"][0]["cels"]["body"]):
        for x, c in enumerate(row):
            if c != ".":
                px[x, y] = pal[c]
    return img


def add_atlas(kit: ek.Kit, name: str, image: Image.Image) -> None:
    kit.atlases[name] = {"image": image, "manifest": {"type": "sprite"}, "metadata": {}, "ref": {}, "grid": None}


def add_piece(kit: ek.Kit, pid: str, atlas: str, rect, role: str, lights=None) -> None:
    piece = {"id": pid, "atlas": atlas, "rect": list(rect), "role": role}
    if lights:
        piece["lights"] = copy.deepcopy(lights)
    kit.pieces[pid] = piece


def gen_frame(name: str, index: int) -> tuple[Image.Image, dict]:
    meta = json.loads((GEN / f"{name}.json").read_text(encoding="utf-8"))
    frames = meta["frames"] if isinstance(meta["frames"], list) else list(meta["frames"].values())
    fr = frames[index]["frame"]
    with Image.open(GEN / f"{name}.png") as opened:
        atlas = opened.convert("RGBA")
    return atlas.crop((fr["x"], fr["y"], fr["x"] + fr["w"], fr["y"] + fr["h"])), meta


def load_kit() -> ek.Kit:
    kit = ek.load_kit(KIT)
    grids = za.build_all()
    for name, meta in za.PIECES.items():
        atlas = f"zda_{name}"
        img = grid_image(grids[name])
        add_atlas(kit, atlas, img)
        add_piece(kit, name, atlas, [0, 0, img.width, img.height], meta["layer"], meta.get("lights"))
    tiles_img = grid_image(grids[za.TILESET])
    add_atlas(kit, "zda_bath_tile_wall", tiles_img)
    for tid, rect in za.tile_rects().items():
        kit.tiles[tid] = {"id": tid, "atlas": "zda_bath_tile_wall", "rect": rect}
    acid, _ = gen_frame("f01-dfx-acid", 0)
    add_atlas(kit, "dfx_acid", acid)
    add_piece(kit, "dfx_acid_l", "dfx_acid", [0, 0, 32, 10], "prop")
    add_piece(kit, "dfx_acid_r", "dfx_acid", [48, 0, 32, 10], "prop")
    nest, _ = gen_frame("f01-dfx-rot-nest", 0)
    add_atlas(kit, "dfx_rot_nest", nest)
    add_piece(kit, "dfx_rot_nest", "dfx_rot_nest", [0, 0, nest.width, nest.height], "prop")
    add_atlas(kit, "zda_blank", Image.new("RGBA", (640, 8), (0, 0, 0, 0)))
    add_piece(kit, "zda_blank_strip", "zda_blank", [0, 0, 640, 8], "parallax_far")
    return kit


# ---------------------------------------------------------------------------
# Tile layer construction from the approved sample's panel vocabulary
# ---------------------------------------------------------------------------

def panel_prefixes(kit: ek.Kit, row: list) -> list[str]:
    """Panel prefixes of a sample row, read from its plain run (columns 18..31: no pit, step or
    window there), plus their sibling letters when the kit has all four tiles."""
    out = []
    for tid in row[18:32]:
        if not tid or tid[-2] != "_" or tid[-1] not in "1234":
            continue
        pre = tid[:-2]
        for cand in [pre] + [pre[:-1] + l for l in "abcd" if pre[-2] == "_"]:
            if cand not in out and all(f"{cand}_{i}" in kit.tiles for i in range(1, 5)):
                out.append(cand)
    return out


def fill_row(kit: ek.Kit, prefixes: list[str], cols: int, phase0: int, seed: int,
             tone=None) -> list:
    """Panels of 4 tiles; ``_1`` falls on columns with ``(c - phase0) % 4 == 0``."""
    row = []
    for c in range(cols):
        p = (c - phase0) // 4
        pre = prefixes[int(za.hn(p, seed, 7) * len(prefixes))]
        if tone:
            t = tone(c)
            for cand in ("_lit_", "_mid_", "_dim_"):
                if cand in pre and f"{pre.replace(cand, f'_{t}_')}_1" in kit.tiles:
                    pre = pre.replace(cand, f"_{t}_")
        row.append(f"{pre}_{(c - phase0) % 4 + 1}")
    return row


def mend_edges(kit: ek.Kit, row: list, copied: set[int]) -> None:
    """Carry a copied column's panel letter into the free columns of the same panel."""
    n = len(row)
    for c in range(n):
        if c in copied or not row[c] or c - 1 not in copied or not row[c - 1]:
            continue
        prev = row[c - 1]
        if prev[-2] != "_" or prev[-1] not in "123":
            continue
        k = int(prev[-1]) + 1
        while c < n and c not in copied and k <= 4:
            cand = f"{prev[:-2]}_{k}"
            if cand in kit.tiles:
                row[c] = cand
            c, k = c + 1, k + 1


def build_tiles(kit: ek.Kit, sample: dict, cols: int, bays: list[int], tone, ceiling_rows: int = 1,
                backwall_rows: dict | None = None) -> tuple[list, list]:
    sb, sc = sample["tile_layers"]["backwall"], sample["tile_layers"]["collision"]
    rows = 25
    back = [[None] * cols for _ in range(rows)]
    coll = [[None] * cols for _ in range(rows)]
    # collision: ceiling, cornice, deck/face/fill (``_1`` on columns = 2 mod 4, as in the sample)
    for r in range(ceiling_rows):
        coll[r] = fill_row(kit, panel_prefixes(kit, sc[0]), cols, 2, 100 + r)
    coll[ceiling_rows] = fill_row(kit, panel_prefixes(kit, sc[1]), cols, 2, 101)
    for r in range(18, 25):
        coll[r] = fill_row(kit, panel_prefixes(kit, sc[r]), cols, 2, 100 + r, tone if r <= 21 else None)
    # backwall: brick bands (``_1`` on columns = 1 mod 4) unless a zone supplies its own rows
    first = ceiling_rows + 1
    for r in range(first, 18):
        if backwall_rows and r in backwall_rows:
            back[r] = backwall_rows[r]
        else:
            back[r] = fill_row(kit, panel_prefixes(kit, sb[r]), cols, 1, 200 + r)
    # arch bays: the sample bay (columns 32..50) copied whole, window cells and all
    copied: set[int] = set()
    for b in bays:
        bc = b // TILE
        for i in range(19):
            for r in range(2, 18):
                back[r][bc + i] = sb[r][32 + i]
            for r in (0, 1, 18, 19, 20, 21, 22, 23, 24):
                coll[r][bc + i] = sc[r][32 + i] if r < 18 else coll[r][bc + i]
            copied.add(bc + i)
    for r in range(rows):
        mend_edges(kit, back[r], copied)
    # room ends: the left end as in the sample, the right end mirrored from the kit's end tiles
    for r in range(rows):
        coll[r][0] = sc[r][0]
        coll[r][cols - 1] = "wall_end_r" if r % 2 == 0 else "wall_end_r_b"
        back[r][0] = None
        back[r][cols - 1] = None
    for r in range(ceiling_rows + 1, 18):
        coll[r][1] = None
    coll[ceiling_rows][1] = "ceiling_corner_in_l"
    coll[ceiling_rows][cols - 2] = "ceiling_corner_in_r"
    for r in range(ceiling_rows):
        coll[r][1] = "ceiling_fill_s"
        coll[r][cols - 2] = "ceiling_fill_s"
    for r, tid in zip(range(18, 25), ("deck_back_wall_l", "deck_front_wall_l", "face_a_wall_l", "face_b_wall_l",
                                      "fill_wall_l_1", "fill_wall_l_2", "fill_wall_l_2")):
        coll[r][1] = tid
    return back, coll


def tone_by_lights(xs: list[float]):
    def tone(c: int) -> str:
        centre = c * TILE + 8
        d = min((abs(centre - x) for x in xs), default=9999)
        return "lit" if d <= 96 else "mid" if d <= 200 else "dim"
    return tone


def base_layout(sample: dict, width: int, back, coll, scene_ambient=None) -> dict:
    lighting = copy.deepcopy(sample["lighting"])
    if scene_ambient:
        lighting["groups"]["scene"]["ambient"] = scene_ambient
    return {"format": ek.LAYOUT_FORMAT, "pixel_size": [width, HEIGHT], "grid_size": [width // TILE, 25],
            "lighting": lighting, "tile_layers": {"backwall": back, "collision": coll},
            "piece_layers": {"backwall_decal": [], "structure": [], "prop": [], "foreground": []},
            "parallax_layers": {}}


def put(layout: dict, layer: str, piece: str, x: int, y: int) -> None:
    layout["piece_layers"][layer].append({"piece": piece, "x": int(x), "y": int(y)})


# ---------------------------------------------------------------------------
# Zone 1: Ossuary Breach (act1_chase, 3008 px)
# ---------------------------------------------------------------------------
Z1_BAYS = [320, 960, 1600, 2240]
# LR-6: one pair of bay torches per 1280 px is a burnt-out sconce (``torch_wall_unlit``, same mount),
# so the 400 px torch rhythm leaves a real unlit stretch (a torch flame reaches 250 px). Bay 2 (x 960)
# and bay 4 (x 2240, the barricade bay, still lit by its own gallery bounce) are dark.
Z1_UNLIT_BAYS = (960, 2240)
Z1_PIER_TORCHES = [b + o for b in Z1_BAYS for o in (24, 264) if b not in Z1_UNLIT_BAYS]
Z1_BREACH = (696, 70)


def zone1(kit: ek.Kit, sample: dict) -> dict:
    width = 3008
    cols = width // TILE
    torch_x = [x + 8 for x in Z1_PIER_TORCHES]
    back, coll = build_tiles(kit, sample, cols, Z1_BAYS, tone_by_lights(torch_x))
    lay = base_layout(sample, width, back, coll)
    lay["parallax_layers"] = copy.deepcopy(sample["parallax_layers"])
    # arch bays (approved kit, the sample bay grammar), bay 4 holds the barricade lock
    for i, b in enumerate(Z1_BAYS):
        put(lay, "structure", "pier_l", b, 32)
        put(lay, "structure", "arch_ring_a" if i % 2 == 0 else "arch_ring_b", b + 16, 32)
        put(lay, "structure", "pier_r", b + 224, 32)
        put(lay, "structure", "arch_threshold", b + 64, 272)
        if i in (0, 2):
            put(lay, "structure", "arch_chain", b + 80, 112)
        put(lay, "backwall_decal", "pier_spill_l", b - 48, 96)
        put(lay, "backwall_decal", "pier_spill_r", b + 288, 96)
        sconce = "torch_wall_unlit" if b in Z1_UNLIT_BAYS else "torch_wall"
        put(lay, "prop", sconce, b + 24, 176)
        put(lay, "prop", sconce, b + 264, 176)
    # the declared pier group taking the 144 px end leftover (LR-3)
    put(lay, "structure", "pier_l", 2736, 32)
    put(lay, "structure", "pier_r", 2808, 32)
    # the landmark: the gallery breach with its new depth overlay
    put(lay, "structure", "act1_gallery_breach", *Z1_BREACH)
    put(lay, "structure", "oss_breach_depth", *Z1_BREACH)
    put(lay, "prop", "oss_breach_threshold", Z1_BREACH[0] + 96 - 88, 286)
    # ossuary niche rows in the wall sections (mid band), never in an aperture
    put(lay, "backwall_decal", "oss_niche_row", 120, 132)
    put(lay, "backwall_decal", "oss_niche_row", 1280, 132)
    put(lay, "backwall_decal", "oss_niche_row_b", 1484, 132)
    put(lay, "backwall_decal", "oss_niche_row", 1924, 132)
    put(lay, "backwall_decal", "oss_niche_row_b", 2600, 132)
    put(lay, "backwall_decal", "grime_a", 1400, 208)
    put(lay, "backwall_decal", "grime_b", 2150, 144)
    # room furniture from the act1 kit: steps (humps), the alcove ledge, timber sets, the barricade
    for hx in (1168, 1456):
        put(lay, "structure", "act1_step_end_l", hx, 292)
        for k in range(3):
            put(lay, "structure", "act1_step_mid", hx + 8 + 16 * k, 292)
        put(lay, "structure", "act1_step_end_r", hx + 56, 292)
    put(lay, "structure", "act1_alcove_niche", 2064, 196)
    put(lay, "structure", "act1_step_end_l", 2064, 292)
    for k in range(5):
        put(lay, "structure", "act1_step_mid", 2072 + 16 * k, 292)
    put(lay, "structure", "act1_step_end_r", 2152, 292)
    put(lay, "prop", "timber_set_intact", 1064, 204)
    put(lay, "prop", "timber_set_intact", 1384, 204)
    put(lay, "prop", "timber_barricade_full_intact", 2304, 28)
    put(lay, "prop", "door_timber", 2936, 220)
    # floor band dressing (LR-8): grit, irregular pitch, two shapes
    for x, piece in ((150, "oss_floor_grit_a"), (452, "oss_floor_grit_b"), (1040, "oss_floor_grit_a"),
                     (1300, "oss_floor_grit_b"), (1560, "oss_floor_grit_a"), (1838, "oss_floor_grit_b"),
                     (2010, "oss_floor_grit_a"), (2200, "oss_floor_grit_b"), (2460, "oss_floor_grit_a"),
                     (2700, "oss_floor_grit_b")):
        w = kit.pieces[piece]["rect"][2]
        put(lay, "prop", piece, x - w // 2, 292)
    # foreground (LR-5): bottom edge on the view bottom (y 380)
    put(lay, "foreground", "oss_timber_end_l", 0, 20)
    put(lay, "foreground", "rubble_b", 600, 356)
    put(lay, "foreground", "oss_rubble_lip", 1300 - 48, 296)
    put(lay, "foreground", "rubble_a", 1960 - 32, 348)
    put(lay, "foreground", "oss_rubble_lip", 2620 - 48, 296)
    put(lay, "foreground", "oss_timber_end_r", 2992, 20)
    return lay


# ---------------------------------------------------------------------------
# Zone 6: Dry Baths (hazards, 1152 px)
# ---------------------------------------------------------------------------
Z6_LAMPS = [400, 960]


def bath_rows(cols: int) -> dict:
    """Backwall rows 2..16 in BD-TILE (cols 0..3 stay brick: the entry); row 17 keeps the kit's
    base course."""
    rows = {}
    weights = [("plain_a", 0.60), ("plain_b", 0.17), ("crazed", 0.08), ("stained", 0.07),
               ("chipped", 0.02), ("patched", 0.06)]

    def field(c, r):
        v = za.hn(c, r, 300)
        acc = 0.0
        for name, w in weights:
            acc += w
            if v < acc:
                if name == "chipped" and r < 10:  # fallen tiles only low on the wall, where knocks land
                    name = "plain_a"
                return f"bt_field_{name}_{c % 2 + 1}"
        return f"bt_field_plain_a_{c % 2 + 1}"

    for r in range(2, 17):
        row = [None] * cols
        for c in range(4, cols - 1):
            edge = c == 4
            if r == 5:
                row[c] = "bt_edge_cap" if edge else f"bt_cap_{c % 4 + 1}"
            elif r < 13:
                row[c] = "bt_edge_field" if edge else field(c, r)
            elif r == 13:
                row[c] = "bt_edge_band" if edge else f"bt_band_{c % 2 + 1}"
            else:
                kind = {14: "clean", 15: "tide", 16: "low"}[r]
                row[c] = f"bt_edge_dado_{kind}" if edge else f"bt_dado_{kind}_{c % 2 + 1}"
        rows[r] = row
    return rows


def zone6(kit: ek.Kit, sample: dict) -> dict:
    width = 1152
    cols = width // TILE
    bw = bath_rows(cols)
    back, coll = build_tiles(kit, sample, cols, [], tone_by_lights([48] + Z6_LAMPS), ceiling_rows=4)
    # entry brick (cols 1..3) keeps the kit bands; the tile wall starts at col 4
    for r, row in bw.items():
        for c in range(4, cols - 1):
            back[r][c] = row[c]
    lay = base_layout(sample, width, back, coll, scene_ambient=[0.56, 0.66, 0.72])
    lay["parallax_layers"] = {"parallax_far": {"piece": "zda_blank_strip", "x_origin": 0, "y": 0},
                              "parallax_mid": {"piece": "zda_blank_strip", "x_origin": 0, "y": 0}}
    kit.layers  # BD-TILE: no parallax (LR-10); the strips are blank
    lay["lighting"]["bloom"]["emissive_colours"] = list(lay["lighting"]["bloom"]["emissive_colours"]) + \
        [za.RAMPS["tile"][5]]
    # entry torch (the one warm source), on the brick entry
    put(lay, "prop", "torch_wall", 32, 160)
    # the landmark: the drained plunge pool niche (bottom on the deck back edge, y 288)
    put(lay, "structure", "bath_pool_niche", 320, 288 - 144)
    # benches dressing the two shelf platforms (tops 244 and 228), the soffit over the Rot surface
    put(lay, "structure", "bath_bench", 160, 244)
    put(lay, "structure", "bath_bench_ledge", 496, 228)
    put(lay, "structure", "bath_soffit", 744, 80)
    # cold lamps from the ceiling underside (y 80)
    for x in Z6_LAMPS:
        put(lay, "prop", "bath_lamp_cold", x - 12, 80)
    # floor: drain grates (LR-8) and the two dry acid pockets (approved danger FX)
    for x in (128, 440, 690, 1040):
        put(lay, "prop", "bath_drain_grate", x - 16, 292)
    for x0 in (248, 856):
        put(lay, "prop", "dfx_acid_l", x0, WALK - 10)
        put(lay, "prop", "dfx_acid_r", x0 + 32, WALK - 10)
    # Rot nests on the two sticker surfaces (under the shelf, under the soffit)
    put(lay, "prop", "dfx_rot_nest", 556 - 16, 240)
    put(lay, "prop", "dfx_rot_nest", 788 - 16, 224)
    # foreground (LR-5)
    put(lay, "foreground", "bath_kerb_end", 0, 380 - 56)
    put(lay, "foreground", "bath_drain_kerb_fg", 688 - 32, 380 - 24)
    return lay


# ---------------------------------------------------------------------------
# Actors (approved atlases, presentation only)
# ---------------------------------------------------------------------------

def actor_layer(kit: ek.Kit, layout: dict, entries: list[dict]) -> tuple[Image.Image, list]:
    width, height = layout["pixel_size"]
    cols, rows = layout["grid_size"]
    tops = ek.collider_tops(kit, layout["tile_layers"]["collision"], cols, rows)
    image = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    boxes = []
    for e in entries:
        sprite, _meta = gen_frame(e["atlas"], e.get("frame", 0))
        manifest = json.loads((ROOT / "assets/manifests" / f"{e['atlas']}.json").read_text(encoding="utf-8"))
        px, py = manifest["pivot"]
        if e.get("flip_h"):
            sprite = sprite.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
            px = sprite.width - 1 - px
        if e.get("ceiling_y") is not None:  # Rot sticker: upside down, back on the surface
            sprite = sprite.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
            bbox = sprite.getbbox()
            pos = (e["x"] - px, e["ceiling_y"] - bbox[1])
        elif e.get("front") is not None:  # place by the opaque front edge (the Dozer emerging)
            bbox = sprite.getbbox()
            top = tops[e["front"] // TILE - 2]
            pos = (e["front"] - bbox[2], top - 1 - py)
        else:
            top = tops[e["x"] // TILE]
            pos = (e["x"] - px, top - 1 - py)
        image.alpha_composite(sprite, (int(pos[0]), int(pos[1])))
        bbox = sprite.getbbox()
        boxes.append((pos[0] + bbox[0], pos[1] + bbox[1], pos[0] + bbox[2], pos[1] + bbox[3]))
    return image, boxes


Z1_HEROES = [{"atlas": "carl_book1_h52", "x": 1010}, {"atlas": "donut_scale_h40", "x": 975}]
Z1_ENEMIES = [{"atlas": "dozer_size_study", "frame": 1, "front": 888}]
Z6_HEROES = [{"atlas": "carl_book1_h52", "x": 112}, {"atlas": "donut_scale_h40", "x": 80}]
Z6_ENEMIES = [{"atlas": "slime-01", "x": 280, "flip_h": True}, {"atlas": "goblin_a_h36", "x": 380, "flip_h": True},
              {"atlas": "slime-01", "x": 800, "flip_h": True}, {"atlas": "goblin_a_h36", "x": 952, "flip_h": True},
              {"atlas": "rot-01", "x": 560, "ceiling_y": 240}, {"atlas": "rot-01", "x": 790, "ceiling_y": 224}]


# ---------------------------------------------------------------------------
# Machine checks (backing the LR table in the README)
# ---------------------------------------------------------------------------

def rect_of(kit: ek.Kit, item: dict) -> tuple[int, int, int, int]:
    r = kit.pieces[item["piece"]]["rect"]
    return item["x"], item["y"], item["x"] + r[2], item["y"] + r[3]


def unlit_sweep(kit: ek.Kit, layout: dict) -> dict:
    """LR-6 light sweep: a deck column x is torch-lit when it lies within the radius of a torch
    flame (every light of a ``torch_wall`` placement; the flame reaches 250 px). The unlit stretches
    are the maximal runs of columns no flame reaches; rooms of at least 1280 px need one stretch of
    at least 400 px per 1280 px. The cool gallery bounce of an arch window (radius 150) is not a
    torch and does not end a stretch, as in the ENV-01 sample's unlit stretch; it is listed so the
    reader sees what light remains inside each stretch."""
    width = layout["pixel_size"][0]
    spans, other = [], []
    for items in layout["piece_layers"].values():
        for item in items:
            for light in kit.pieces[item["piece"]].get("lights", []):
                x, r = item["x"] + light["offset"][0], light["radius"]
                if item["piece"] == "torch_wall":
                    spans.append((x - r, x + r))
                else:
                    other.append({"piece": item["piece"], "x": x, "radius": r})
    runs, start = [], None
    for x in range(width + 1):
        lit = x == width or any(a <= x < b for a, b in spans)
        if not lit and start is None:
            start = x
        elif lit and start is not None:
            runs.append([start, x, x - start])
            start = None
    needed = width // 1280
    long_runs = [r for r in runs if r[2] >= 400]
    inside = [o for o in other if any(a <= o["x"] < b for a, b, _ in long_runs)]
    return {"lr6_sweep": "torch flames (torch_wall lights, radius 250)",
            "lr6_unlit_stretches": runs,
            "lr6_longest_unlit_stretch": max((r[2] for r in runs), default=0),
            "lr6_unlit_stretches_needed": needed,
            "lr6_unlit_stretches_400": len(long_runs),
            "lr6_unlit_pass": len(long_runs) >= needed,
            "lr6_non_torch_lights_in_stretches": inside}


def checks(kit: ek.Kit, layout: dict, name: str, hazards=(), doors=(), spawns=()) -> dict:
    out: dict = {"zone": name}
    # LR-7 / ENV-FIX-01: no opaque backwall-decal pixel inside an arch window (arc + rect)
    mask = ek.window_mask(tuple(layout["pixel_size"]), ek.window_regions(kit, layout))
    decal = ek.render_layers(kit, layout, names=("backwall_decal",))["backwall_decal"].getchannel("A")
    from PIL import ImageChops
    hit = ImageChops.multiply(mask, decal.point(lambda v: 255 if v else 0))
    out["lr7_decal_pixels_in_apertures"] = sum(1 for v in hit.tobytes() if v)
    out["arch_windows"] = len(ek.window_regions(kit, layout))
    fg = [rect_of(kit, i) for i in layout["piece_layers"]["foreground"]]
    width = layout["pixel_size"][0]
    out["lr5_foreground_count"] = len(fg)
    out["lr5_needed"] = -(-width // 640)
    band = []
    for item in layout["piece_layers"]["foreground"]:
        img = kit.crop(kit.pieces[item["piece"]]["atlas"], kit.pieces[item["piece"]]["rect"])
        a = img.getchannel("A")
        widest = 0
        for yy in range(img.height):
            ly = item["y"] + yy
            if WALK - 64 <= ly < WALK:
                xs = [x for x in range(img.width) if a.getpixel((x, yy))]
                if xs:
                    widest = max(widest, max(xs) - min(xs) + 1)
        band.append({"piece": item["piece"], "x": item["x"], "actor_band_width": widest})
    out["lr5_actor_band_widths"] = band
    clash = []
    for r in fg:
        for kind, spans in (("hazard", hazards), ("door_or_exit", doors), ("spawn_column", spawns)):
            for a, b in spans:
                if r[0] < b and r[2] > a:
                    clash.append({"rect": r, kind: [a, b]})
    out["lr5_overlaps"] = clash
    torches = sorted(i["x"] + 8 for i in layout["piece_layers"]["prop"] if i["piece"] == "torch_wall")
    out["lr6_torches_x"] = torches
    out["lr6_min_gap"] = min((b - a for a, b in zip(torches, torches[1:])), default=None)
    out["lr6_max_per_640"] = max((sum(1 for t in torches if s <= t < s + 640) for s in range(0, width, 16)),
                                 default=0)
    out["lr6_unlit_sconces_x"] = sorted(i["x"] + 8 for i in layout["piece_layers"]["prop"]
                                        if i["piece"] == "torch_wall_unlit")
    out.update(unlit_sweep(kit, layout))
    lights_per_view = 0
    for s in range(0, max(1, width - 640 + 1), 32):
        lights_per_view = max(lights_per_view, len(el.gather_lights(kit, layout, [s, 20, 640, 360])))
    out["lr12_max_lights_per_view"] = lights_per_view
    return out


# ---------------------------------------------------------------------------
# Output
# ---------------------------------------------------------------------------

def header(img: Image.Image, text: str) -> Image.Image:
    out = Image.new("RGB", (img.width, img.height + HEADER), (16, 14, 20))
    out.paste(img, (0, HEADER))
    d = ImageDraw.Draw(out)
    d.text((10, 8), "MOCK-UP, NOT PRODUCTION ART (ZONE-DESIGN-A design keys, presentation-only lighting)",
           fill=(236, 200, 120))
    d.text((10, 24), text, fill=(226, 214, 200))
    return out


def contact_sheet(out: Path, written: list[Path]) -> None:
    """Every new grid at 2x on a mid-dark ground with its name, canvas and pivot (red dot)."""
    names = sorted(p.name[:-len(".grid.json")] for p in za.OUT_DIR.glob("*.grid.json"))
    grids = {n: ek.load_json(za.OUT_DIR / f"{n}.grid.json") for n in names}
    # tall pieces first in a top band, the rest packed in rows
    k, pad, label, width = 2, 12, 26, 1600
    cells = []
    x = y = pad
    row_h = 0
    for n in sorted(names, key=lambda n: (-grids[n]["canvas"][1], n)):
        w, h = grids[n]["canvas"]
        cw, ch = max(w * k, 150), h * k + label
        if x + cw + pad > width:
            x, y, row_h = pad, y + row_h + pad, 0
        cells.append((n, x, y))
        x += cw + pad
        row_h = max(row_h, ch)
    sheet = Image.new("RGB", (width, y + row_h + pad), (52, 50, 58))
    d = ImageDraw.Draw(sheet)
    for n, cx, cy in cells:
        g = grids[n]
        img = grid_image(g).resize((g["canvas"][0] * k, g["canvas"][1] * k), Image.Resampling.NEAREST)
        sheet.paste(img, (cx, cy + label), img)
        px, py = g["pivot"]
        d.rectangle([cx + px * k, cy + label + py * k, cx + px * k + 1, cy + label + py * k + 1],
                    fill=(230, 40, 40))
        d.text((cx, cy + 2), n, fill=(236, 228, 214))
        d.text((cx, cy + 13), f"{g['canvas'][0]}x{g['canvas'][1]} pivot {px},{py}", fill=(170, 166, 176))
    p = out / "pieces_contact_2x.png"
    header(sheet, "ZONE-DESIGN-A grid sources at 2x (red dot: pivot); the tileset is shown as its 128x64 sheet"
           ).save(p, format="PNG", optimize=False)
    written.append(p)


def landmark_read(kit: ek.Kit, layouts: list[tuple[str, dict, list[int]]], out: Path,
                  written: list[Path]) -> None:
    """Silhouette-gate input for wall-set landmarks: each landmark in its lit room at 1x, the same
    crop as a value (greyscale) map, and at 2x. A wall-set key has no outline of its own; it reads
    by its value shape against the wall, so that is what the gate looks at."""
    tiles = []
    for name, layout, view in layouts:
        lit = el.render_lit(kit, layout, view, 1, None, boxes=[]).convert("RGB")
        grey = lit.convert("L").convert("RGB")
        big = lit.resize((lit.width * 2, lit.height * 2), Image.Resampling.NEAREST)
        tiles.append((name, lit, grey, big))
    w = 20 + max(t[1].width * 4 + 60 for t in tiles)
    h = 20 + sum(t[3].height + 40 for t in tiles)
    sheet = Image.new("RGB", (w, h), (52, 50, 58))
    d = ImageDraw.Draw(sheet)
    y = 20
    for name, lit, grey, big in tiles:
        d.text((20, y - 14), f"{name}: lit 1x | value map 1x | lit 2x", fill=(236, 228, 214))
        sheet.paste(lit, (20, y))
        sheet.paste(grey, (40 + lit.width, y))
        sheet.paste(big, (60 + lit.width * 2, y))
        y += big.height + 40
    p = out / "landmark_read.png"
    header(sheet, "Silhouette-gate input: the two landmark keys in their lit rooms, without actors").save(
        p, format="PNG", optimize=False)
    written.append(p)


def render_zone(kit: ek.Kit, layout: dict, stem: str, title: str, view: list[int], heroes, enemies,
                out: Path, written: list[Path]) -> None:
    actors, boxes = actor_layer(kit, layout, heroes)
    native = el.render_lit(kit, layout, view, 1, actors, boxes=boxes)
    p = out / f"{stem}_640x360.png"
    native.save(p, format="PNG", optimize=False)
    written.append(p)
    p = out / f"{stem}_2x.png"
    header(native.resize((1280, 720), Image.Resampling.NEAREST),
           f"{title}: native 640x360 view x={view[0]}, nearest 2x").save(p, format="PNG", optimize=False)
    written.append(p)
    all_actors, all_boxes = actor_layer(kit, layout, heroes + enemies)
    w = layout["pixel_size"][0]
    room = el.render_lit(kit, layout, [0, 20, w, 360], 1, all_actors, boxes=all_boxes)
    p = out / f"{stem}_room.png"
    header(room, f"{title}: whole room {w} px at 1x with Carl, Donut and the room's enemies "
                 "(approved atlases, gameplay scale)").save(p, format="PNG", optimize=False)
    written.append(p)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", default="docs/evidence/zone-design-a")
    args = ap.parse_args(argv)
    out = ROOT / args.out
    out.mkdir(parents=True, exist_ok=True)
    kit = load_kit()
    sample = ek.load_json(SAMPLE)
    written: list[Path] = []
    z1 = zone1(kit, sample)
    render_zone(kit, z1, "zone1_ossuary_breach", "Zone 1 Ossuary Breach (act1_chase)", [480, 20, 640, 360],
                Z1_HEROES, Z1_ENEMIES, out, written)
    z6 = zone6(kit, sample)
    render_zone(kit, z6, "zone6_dry_baths", "Zone 6 Dry Baths (hazards)", [0, 20, 640, 360],
                Z6_HEROES, Z6_ENEMIES, out, written)
    contact_sheet(out, written)
    landmark_read(kit, [("zone 1 oss_breach_depth in act1_gallery_breach", z1, [616, 20, 352, 300]),
                        ("zone 6 bath_pool_niche", z6, [240, 20, 320, 300])], out, written)
    report = {
        "format": "zone-design-a-layout-checks-v1",
        "note": "Presentation-only mock-up checks; the LR verdicts by eye are in README.md.",
        "zone1": checks(kit, z1, "ossuary_breach", hazards=(), doors=((2312, 2392), (2928, 2992)),
                        spawns=((690, 888),)),
        "zone6": checks(kit, z6, "dry_baths", hazards=((248, 312), (856, 920)), doors=((1072, 1136),),
                        spawns=((240, 320), (356, 404), (760, 840), (928, 976))),
    }
    (out / "layout_checks.json").write_text(json.dumps(report, indent=1) + "\n", encoding="utf-8")
    for p in written:
        print(p.relative_to(ROOT))
    print(json.dumps(report, indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
