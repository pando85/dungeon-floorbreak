#!/usr/bin/env python3
"""JUI2-DESIGN mock-up: the Juicer arena v2 (revision 2) composed from real kit art at native scale.

Builds the 1600 x 720 arena of ``docs/02-art/floor-01-location-guide.md`` section 5 as an in-memory
``env-kit-layout-v2`` on the gym2 kit contract (which extends the gym, opening and ENV-01 kits), renders it
with the kit lighting (``scripts/env_kit_light.py``) and adds the approved boss, hero and aftermath sprites
at gameplay scale in the actor layer. Every element is kit or approved sprite art: no placeholder boxes.

    python3 scripts/make_jui2_mockup.py [--out docs/evidence/jui2-design]

Needs ``generated/art`` from ``scripts/export_assets.sh``. Presentation only: nothing here is game data; the
sim numbers drawn on the diagram are the design values of the guide's section 5.
"""
from __future__ import annotations

import argparse
import copy
import hashlib
import json
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import env_kit as ek  # noqa: E402
import env_kit_light as ekl  # noqa: E402

ART = ROOT / "generated/art"
CONTRACT = "assets/source/terrain/floor01/floor01_gym2_kit.json"
SAMPLE = ROOT / "assets/levels/floor01/corridor_abc_sample.json"

W, H = 1600, 720
COLS, ROWS = W // 16, H // 16
WALK = 628                    # walking line (row 39 top + 4); feet stand on row 627
BACK = 608                    # the floor back line: decor stands here
ROOF = 276                    # underside of the roof girder line: ceiling_px 352
TRUSS_Y = 136                 # the roof truss under the cornice (rows 136..215); the duct hangs under it
DUCT_Y = 228                  # the duct run (rows 228..251)
LEFT_WALL, RIGHT_WALL = 320, 1568
BACK_SHADE = 0.72             # the back-plane shade of the JI-6 locker bank (mock-up presentation, JUI2-Q31)

# --- the sim geometry of section 5 (design values, layout px) ---------------------------------
G = {
    "strut": (480, 496), "rack_centre": 411, "rack_foot": (371, 451), "rack_under": 189, "pulley_h": 224,
    "bench_a": (624, 668), "bench_b": (720, 764), "bench_h": 16,
    "locker": (800, 848), "locker_h": 64,
    "gallery": (848, 944), "gallery_h": 144,
    "bags": (1000, 1080), "rail": (960, 1136), "rail_h": 140,
    "tyres": (1136, 1176), "tyres_h": 32,
    "catwalk": (1328, 1424), "catwalk_h": 104, "plate": (1376, 1424),
    "hoist_foot": (1437, 1517), "hoist_centre": 1477, "pallet": (1445, 1508), "pallet_h": (132, 180),
    "jib": (1440, 1568), "jib_h": 208,
    "track": (640, 904), "track_h": 224, "mats": (644, 700), "mats_h": 20, "post": (892, 900),
}


def rnd(*key) -> float:
    return hashlib.sha256("|".join(map(str, ("jui2mock",) + key)).encode()).digest()[0] / 255.0


# ============================================================================================ tiles
def tile_grid(kit: ek.Kit) -> tuple[list, list]:
    have = set(kit.tiles)

    def pick(family: str, variants: str, col: int, row_key) -> str:
        group = (col - 1) // 4
        v = variants[int(rnd(family, group, row_key) * len(variants)) % len(variants)]
        tid = f"{family}_{v}_{(col - 1) % 4 + 1}"
        return tid if tid in have else f"{family}_a_{(col - 1) % 4 + 1}"

    back = [[None] * COLS for _ in range(ROWS)]
    coll = [[None] * COLS for _ in range(ROWS)]
    bands = {CORNICE + 1: "brick_top", CORNICE + 2: "brick_top", 33: "brick_lower", 34: "brick_lower", 35: "brick_low",
             36: "brick_low", 37: "base_course"}
    for r in range(ROWS):
        coll[r][0] = "wall_end_l" if r % 2 == 0 else "wall_end_l_b"
        coll[r][COLS - 2] = "wall_end_r" if r % 2 == 0 else "wall_end_r_b"
        coll[r][COLS - 1] = "wall_fill" if r % 2 == 0 else "wall_fill_b"
    for c in range(1, COLS - 2):
        for r in range(0, CORNICE):
            coll[r][c] = pick("ceiling_fill", "a", c, r)
        coll[CORNICE][c] = pick("cornice", "ab", c, CORNICE)
        for r in range(CORNICE + 1, 38):
            fam = bands.get(r, "brick_upper" if r < 23 else "brick_mid")
            back[r][c] = pick(fam, "ab" if fam == "base_course" else "abcd", c, r)
        lit = any(abs(c * 16 + 8 - tx) < 72 for tx in TORCH_X)
        tone = "lit" if lit else ("mid" if rnd("tone", (c - 1) // 4) > 0.3 else "dim")
        coll[38][c] = pick(f"deck_back_{tone}", "abc", c, 38)
        coll[39][c] = pick(f"deck_front_{tone}", "abc", c, 39)
        coll[40][c] = pick(f"face_a_{tone}", "ac", c, 40)
        coll[41][c] = pick("face_b", "abc", c, 41)
        coll[42][c] = pick("fill_1_j0", "ac", c, 42)
        coll[43][c] = pick("fill_2_j16", "ac", c, 43)
        coll[44][c] = pick("fill_2_j0", "ac", c, 44)
    for r in range(0, CORNICE):
        coll[r][1] = coll[r][COLS - 3] = "ceiling_fill_s"
    coll[CORNICE][1], coll[CORNICE][COLS - 3] = "ceiling_corner_in_l", "ceiling_corner_in_r"
    for r in range(CORNICE + 1, 38):
        back[r][1] = back[r][1] or "brick_mid_a_1"
    coll[38][1], coll[39][1] = "deck_back_wall_l", "deck_front_wall_l"
    coll[40][1], coll[41][1] = "face_a_wall_l", "face_b_wall_l"
    coll[42][1], coll[43][1], coll[44][1] = "fill_wall_l_1", "fill_wall_l_2", "fill_wall_l_2"
    return back, coll


TORCH_X = (304, 568, 1248)
CORNICE = 2                   # the roof slab: ceiling rows 0..1, cornice row 2 (y 32..48); brick from row 3 down


# =========================================================================================== pieces
def pieces(late: bool = False) -> dict:
    """``late``: the P3 state of every destructible (lockers toppled, mirrors shattered, a kicked bench broken,
    tyres scattered, the pallet landed, the crash mats tumbled to the floor, the left bag torn)."""
    decal, struct, prop, fg = [], [], [], []
    # grime on the brick, kept off the mural and the mirrors
    for x, y, g in ((60, 420, "grime_a"), (420, 300, "grime_b"), (700, 360, "grime_a"), (1180, 300, "grime_b"),
                    (1360, 380, "grime_a"), (200, 330, "grime_b"), (880, 340, "grime_a"),
                    (300, 90, "grime_b"), (760, 180, "grime_a"), (1240, 100, "grime_b"), (1480, 230, "grime_a")):
        decal.append({"piece": g, "x": x, "y": y})
    # the high wall above the roof truss: three louvres and two blank sign boards (backwall decals); the duct's
    # own louvre and a second one sit low enough to read inside the camera rests
    for x in (456, 1048, 1384):
        decal.append({"piece": "gym2_wall_louvre", "x": x, "y": 72})
    decal.append({"piece": "gym2_wall_louvre", "x": 644, "y": 292})          # the duct drops into it
    decal.append({"piece": "gym2_wall_louvre", "x": 1336, "y": 380})
    for x, y in ((600, 76), (1240, 76), (1236, 292)):
        decal.append({"piece": "gym2_sign_blank", "x": x, "y": y})
    # JI-5, the landmark: the mirror wall (approved gym bays) under the faded mural
    for x in (944, 1040):
        decal.append({"piece": "gym2_mirror_shattered" if late else "gym_mirror_bay", "x": x, "y": BACK - 74})
    decal.append({"piece": "gym2_flex_mural", "x": 976, "y": 344})
    decal.append({"piece": "gym_mirror_bay", "x": 512, "y": BACK - 74})     # the left bay (JI-1 side)
    decal.append({"piece": "gym2_mirror_cracked" if late else "gym_mirror_bay", "x": 1200, "y": BACK - 74})
    # the roof: a truss spans wall to wall under the cornice; rods tie the roof girder line to it; the girder
    # line runs the width (the ceiling collider 352 over the lane); the duct hangs under the truss
    # the truss bays: two patched panels break the run; stanchions over the pilasters mark the bay lines
    for x in range(32, RIGHT_WALL, 128):
        struct.append({"piece": "gym2_roof_truss_patched" if x in (544, 1184) else "gym2_roof_truss", "x": x,
                       "y": TRUSS_Y})
    for sx in (288 + 8, 720 + 8, 1152 + 8):
        for y in (216, 248, 280, 312, 320):
            struct.append({"piece": "gym2_stanchion", "x": sx, "y": y})
    for cx in (470, 1004):                                     # hanging chains with empty hooks
        struct.append({"piece": "gym2_hang_chain", "x": cx, "y": TRUSS_Y + 80})
    for x in range(32 + 62, RIGHT_WALL, 256):
        for y in (TRUSS_Y + 80, ROOF - 32):
            struct.append({"piece": "gym2_hanger_rod", "x": x, "y": y})
    for x in (157, 413, 573):
        struct.append({"piece": "gym2_hanger_rod", "x": x, "y": TRUSS_Y + 80})
    for x in range(16, 652, 32):
        struct.append({"piece": "gym2_duct_run", "x": x, "y": DUCT_Y})
    struct.append({"piece": "gym2_duct_elbow", "x": 652, "y": DUCT_Y})
    struct.append({"piece": "gym2_duct_drop", "x": 656, "y": DUCT_Y + 32})    # ends in the louvre at y 292
    for x in range(32, RIGHT_WALL, 32):
        struct.append({"piece": "gym_girder", "x": x, "y": ROOF - 10})
    # gate pier and lintel: reception (protected) | the lane
    struct.append({"piece": "pilaster_plain", "x": 288, "y": BACK - 256})
    struct.append({"piece": "gym_gate_lintel", "x": 280, "y": 388})
    for px in (720, 1152):                                     # pilasters break the long lane wall
        struct.append({"piece": "pilaster_plain", "x": px, "y": BACK - 256})
    # JI-1: the low girder that carries the barbell pulley (decor; the pulley row is 224 px over the floor)
    for rx in (336, 592):
        for y in range(ROOF, 394, 32):
            struct.append({"piece": "gym2_hanger_rod", "x": rx - 3, "y": y})
    for x in range(320, 608, 32):
        struct.append({"piece": "gym_girder", "x": x, "y": WALK - G["pulley_h"] - 10})
    # fluorescent tubes on drop rods (cold, the magenta accent over the mural, one over the left bay)
    tubes = ((520, "gym_fluoro_cold", 356), (760, "gym_fluoro_cold", 340),
             (1040, "gym_fluoro_accent", 318), (1180, "gym_fluoro_cold", 340), (1300, "gym_fluoro_cold", 340),
             (150, "gym_fluoro_cold", 356))
    for cx, pid, y in tubes:
        top = ROOF if cx != 520 else WALK - G["pulley_h"]
        for ry in range(top, y - 4, 32):
            struct.append({"piece": "gym2_hanger_rod", "x": cx - 3, "y": ry})
        prop.append({"piece": pid, "x": cx - 20, "y": y})
    # JI-8 the spotter's gallery (deck 144 over the walking line) and JI-3 the bag rail (140)
    gx0 = G["gallery"][0]
    for y in range(ROOF, WALK - G["gallery_h"] - 20, 32):      # the shared post: gallery deck to roof girder
        struct.append({"piece": "gym2_post", "x": G["post"][0], "y": y})
    struct.append({"piece": "gym2_gallery", "x": gx0, "y": WALK - G["gallery_h"] - 20})
    # JI-10 the running track (deck 224) on two rods and the shared post; JI-11 the crash mats on its left end
    for rx in (712, 800):
        for y in range(ROOF, WALK - G["track_h"] - 20, 32):
            struct.append({"piece": "gym2_hanger_rod", "x": rx - 3, "y": y})
    struct.append({"piece": "gym2_track", "x": G["track"][0], "y": WALK - G["track_h"] - 20})
    if late:   # the flush tumbled them to the floor under the track end (decor, not a surface)
        prop.append({"piece": "gym2_mats_fallen", "x": 652, "y": WALK - 14})
    else:      # stacked on the track: the bottom row sits on the deck surface (y 404)
        prop.append({"piece": "gym2_mat_stack", "x": G["mats"][0], "y": WALK - G["track_h"] - G["mats_h"]})
    struct.append({"piece": "gym2_bag_rail", "x": G["rail"][0], "y": WALK - G["rail_h"] - 2})
    # JI-2 the hoist: catwalk (deck 104), the cable tower under its right end, the jib (208) with the pallet
    struct.append({"piece": "gym2_catwalk", "x": G["catwalk"][0], "y": WALK - 128})
    prop.append({"piece": "gym_cable_tower", "x": 1380, "y": WALK - 104})
    struct.append({"piece": "gym2_jib", "x": G["jib"][0], "y": WALK - G["jib_h"]})
    if not late:   # P3 draws the landed pallet over the pinned Juicer in actors()
        prop.append({"piece": "gym2_pallet_hung", "x": G["hoist_centre"] - 32, "y": WALK - G["pallet_h"][1]})
    # reception (protected): desk, two decor locker banks, dumbbell rack, turnstile
    prop.append({"piece": "gym_reception_desk", "x": 52, "y": BACK - 32})
    prop.append({"piece": "gym2_locker_bank", "x": 128, "y": BACK - 64})
    prop.append({"piece": "gym2_locker_bank_dented", "x": 176, "y": BACK - 64})
    prop.append({"piece": "gym_dumbbell_rack", "x": 226, "y": BACK - 28})
    prop.append({"piece": "gym_turnstile", "x": 300, "y": BACK - 30 + 2})
    # the lane: mats under the benches and the boss spawn, decor plate trees
    for i, x in enumerate((608, 656, 704, 752, 1168, 1216, 1264)):
        struct.append({"piece": "gym_mat_a" if i % 2 == 0 else "gym_mat_b", "x": x, "y": BACK + 1})
    prop.append({"piece": "gym_plate_tree", "x": 900, "y": BACK - 36})
    prop.append({"piece": "gym_dumbbell_rack", "x": 1272, "y": BACK - 28})
    # JI-4 benches parked on end against the wall (not surfaces; the left lane is open from tick 0); JI-6 the
    # locker bank on the back plane (its base on the back line, darker: the lane runs in front of it; it topples
    # forward into the lane as the wreck); JI-7 the tyre stack on the walking line
    prop.append({"piece": "gym2_bench_upended", "x": G["bench_a"][0], "y": BACK - 44})
    if late:   # bench B was kicked into the lane, stopped a charge and broke
        prop.append({"piece": "gym2_bench_broken", "x": G["bench_b"][0] + 24, "y": WALK - 14})
        prop.append({"piece": "gym2_locker_bank_toppled", "x": G["locker"][0], "y": WALK - 18})
        prop.append({"piece": "gym2_tyres_scattered", "x": G["tyres"][0] - 8, "y": WALK - 16})
        for gx in (944, 1040):
            struct.append({"piece": "gym2_glass_floor", "x": gx, "y": BACK + 2})
    else:
        prop.append({"piece": "gym2_bench_upended", "x": G["bench_b"][0], "y": BACK - 44})
        struct.append({"piece": "mock_locker_bank_back", "x": G["locker"][0], "y": BACK - G["locker_h"]})
        prop.append({"piece": "gym2_tyre_stack", "x": G["tyres"][0], "y": WALK - G["tyres_h"]})
    # exit and torches
    prop.append({"piece": "gym_exit_closed", "x": 1540, "y": BACK - 96})
    for i, tx in enumerate(TORCH_X):
        prop.append({"piece": "torch_wall", "x": tx - 8, "y": 452, "frame_offset": i % 4})
    # foreground: every piece stands on the floor lip (bottom edge y 640, the deck front row), kept to the
    # reception and the arena corners so nothing hides a fight
    fg.append({"piece": "gym_plate_tree", "x": 240, "y": 640 - 36})
    fg.append({"piece": "rubble_a", "x": 108, "y": 640 - 32})
    fg.append({"piece": "gym_tyres", "x": 324, "y": 640 - 18})
    fg.append({"piece": "rubble_b", "x": 1520, "y": 640 - 24})
    return {"backwall_decal": decal, "structure": struct, "prop": prop, "foreground": fg}


def back_plane(kit: ek.Kit) -> None:
    """Register, in memory, a back-plane copy of the JI-6 locker bank: the kit piece at ``BACK_SHADE`` value, so
    the bank reads as standing behind the lane (JUI2-Q31). Presentation only; the kit and its atlases are not
    changed."""
    if "mock_back_plane" in kit.atlases:
        return
    src = kit.pieces["gym2_locker_bank"]
    img = kit.crop(src["atlas"], src["rect"])
    r, g, b, a = img.split()
    dark = Image.merge("RGBA", [ch.point(lambda v: int(v * BACK_SHADE)) for ch in (r, g, b)] + [a])
    kit.atlases["mock_back_plane"] = {**kit.atlases[src["atlas"]], "image": dark}
    kit.pieces["mock_locker_bank_back"] = {**src, "id": "mock_locker_bank_back", "atlas": "mock_back_plane",
                                           "rect": [0, 0, img.width, img.height]}


def layout(kit: ek.Kit, late: bool = False) -> dict:
    back_plane(kit)
    sample = json.loads(SAMPLE.read_text(encoding="utf-8"))
    back, coll = tile_grid(kit)
    light = copy.deepcopy(sample["lighting"])
    for g in ("parallax_far", "parallax_mid"):
        fog = light["groups"][g]["haze"].get("floor_fog")
        if fog:
            fog["from_y"], fog["to_y"] = WALK - 60, WALK - 20
    return {
        "format": "env-kit-layout-v2", "layout_id": "floor01_jui2_mockup", "kit": "floor01_gym2",
        "kit_contract": CONTRACT, "tile_size": [16, 16], "grid_size": [COLS, ROWS], "pixel_size": [W, H],
        "coordinate_system": sample["coordinate_system"], "base_walk_line_y": WALK,
        "segments": [{"id": "A1", "grammar": "A", "x": [0, W]}], "markers": [],
        "views": {}, "parallax_layers": {"parallax_far": {"piece": "gallery_far", "x_origin": 0, "y": 60},
                                         "parallax_mid": {"piece": "gallery_mid", "x_origin": 0, "y": 60}},
        "lighting": light, "tile_layers": {"backwall": back, "collision": coll}, "piece_layers": pieces(late),
    }


# =========================================================================================== actors
def sheet(name: str):
    meta = json.loads((ART / f"{name}.json").read_text(encoding="utf-8"))
    return Image.open(ART / f"{name}.png").convert("RGBA"), meta


def frame(name: str, tag: str, i: int = 0) -> Image.Image:
    img, meta = sheet(name)
    t = next(t for t in meta["meta"]["frameTags"] if t["name"] == tag)
    f = meta["frames"][t["from"] + i]["frame"]
    return img.crop((f["x"], f["y"], f["x"] + f["w"], f["y"] + f["h"]))


def put(canvas: Image.Image, spr: Image.Image, pivot: tuple[int, int], at: tuple[int, int], flip=False) -> None:
    px, py = pivot
    if flip:
        spr = spr.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
        px = spr.width - 1 - px
    canvas.alpha_composite(spr, (at[0] - px, at[1] - py))


def actors(late: bool = False) -> tuple[Image.Image, list]:
    a = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    feet = WALK - 1
    # JI-1 kept exactly: the hanging barbell and its pulley (boss rack art) and the timber strut
    under = WALK - G["rack_under"]
    put(a, frame("brute_boss_f01_rack", "rack_pulley"), (48, 71), (G["rack_centre"], under))
    put(a, frame("brute_boss_f01_rack", "rack_hang"), (48, 71), (G["rack_centre"], under))
    put(a, frame("brute_boss_f01_strut", "strut_sound"), (20, 195), (sum(G["strut"]) // 2, feet))
    # JI-2 release plate on the catwalk: the boss ledge's plate rows only (the catwalk is the shelf)
    plate = frame("brute_boss_f01_ledge", "plate_raised").crop((0, 0, 64, 13))
    put(a, plate, (32, 12), (sum(G["plate"]) // 2, WALK - G["catwalk_h"]))
    # JI-3 the heavy bags (aftermath kit art) on the rail swivels
    aft = Image.open(ART / "floor01_aft_bag.png").convert("RGBA")
    for cx, rect in zip(G["bags"], ([0, 0, 40, 122], [40, 0, 40, 122])):
        if late and cx == G["bags"][0]:
            con = json.loads((ROOT / CONTRACT).read_text(encoding="utf-8"))
            sheet_img = Image.open(ROOT / con["atlases"]["floor01_gym2_props"]["image"]).convert("RGBA")
            rects = {p["id"]: p["rect"] for p in con["pieces"]}
            for pid, at in (("gym2_bag_chain_stub", (cx - 3, WALK - G["rail_h"] + 6)),
                            ("gym2_bag_torn", (cx - 18, WALK - 14))):
                x, y, w, h = rects[pid]
                a.alpha_composite(sheet_img.crop((x, y, x + w, y + h)), at)
            continue
        x, y, w, h = rect
        a.alpha_composite(aft.crop((x, y, x + w, y + h)), (cx - 20, WALK - G["rail_h"] + 2))
    # the Juicer at the spawn, facing left; Carl ducked behind the crash mats on the track; Donut on the catwalk
    if late:   # P3: the pallet has landed on the stunned Juicer; Carl hits from the toppled lockers
        put(a, frame("brute_boss_f01", "pinned"), (72, 135), (G["hoist_centre"] - 8, feet), flip=True)
        con = json.loads((ROOT / CONTRACT).read_text(encoding="utf-8"))
        sheet_img = Image.open(ROOT / con["atlases"]["floor01_gym2_props"]["image"]).convert("RGBA")
        x, y, w, h = next(p["rect"] for p in con["pieces"] if p["id"] == "gym2_pallet_landed")
        a.alpha_composite(sheet_img.crop((x, y, x + w, y + h)), (G["hoist_centre"] - 30, feet - 40))
        put(a, frame("carl_book1_h52_locomotion", "idle"), (25, 55), (1380, feet), flip=True)
        put(a, frame("donut_h40_locomotion", "idle"), (46, 43), (1400, WALK - G["catwalk_h"] - 1), flip=True)
        return a, [(1420, feet - 100, 1500, feet), (1368, feet - 52, 1392, feet)]
    put(a, frame("juice_01", "idle"), (72, 135), (1236, feet), flip=True)
    deck = WALK - G["track_h"] - 1
    put(a, frame("carl_book1_h52_locomotion", "idle"), (25, 55), (670, deck))
    # the mat stack is drawn over him: the partial cover (the presenter draws it in front of a hero behind it)
    con = json.loads((ROOT / CONTRACT).read_text(encoding="utf-8"))
    up = Image.open(ROOT / con["atlases"]["floor01_gym2_upper"]["image"]).convert("RGBA")
    x, y, w, h = next(p["rect"] for p in con["pieces"] if p["id"] == "gym2_mat_stack")
    a.alpha_composite(up.crop((x, y, x + w, y + h)), (G["mats"][0], deck + 1 - G["mats_h"]))
    put(a, frame("donut_h40_locomotion", "idle"), (46, 43), (1356, WALK - G["catwalk_h"] - 1), flip=True)
    boxes = [(1236 - 44, feet - 100, 1236 + 24, feet), (658, deck - 52, 682, deck),
             (1340, WALK - 145, 1372, WALK - 105)]
    return a, boxes


# =========================================================================================== evidence
VIEWS = {
    "view640_x0": [0, 340, 640, 360], "view640_x320": [320, 340, 640, 360],
    "view640_x640": [640, 340, 640, 360], "view640_x960": [960, 340, 640, 360],
    "view960_x288": [288, 164, 960, 540], "view960_x640": [640, 164, 960, 540],
}


def font(size: int):
    return ImageFont.load_default(size=size)


def arc(d: ImageDraw.ImageDraw, k: int, x0, h0, x1, h1, apex, colour, width=2) -> None:
    """A jump arc from (x0, h0) to (x1, h1) (heights over the walking line) peaking at ``apex`` over h0."""
    top = h0 + apex
    pts = []
    for i in range(41):
        t = i / 40
        x = x0 + (x1 - x0) * t
        # rise to the apex at t_a, fall to h1 (two parabola halves)
        ta = math.sqrt(apex) / (math.sqrt(apex) + math.sqrt(max(0.0, top - h1)))
        if t <= ta:
            h = top - apex * ((ta - t) / ta) ** 2
        else:
            h = top - (top - h1) * ((t - ta) / (1 - ta)) ** 2
        pts.append((x * k, (WALK - h) * k))
    d.line(pts, fill=colour, width=width)
    ex, ey = pts[-1]
    d.polygon([(ex, ey), (ex - 5, ey - 9), (ex + 5, ey - 9)], fill=colour)


def diagram(base: Image.Image, k: int = 2) -> Image.Image:
    img = base.resize((W * k, H * k), Image.Resampling.NEAREST).convert("RGBA")
    over = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(over)
    f, fb = font(15), font(18)
    y = lambda h: (WALK - h) * k  # noqa: E731
    CARL, DONUT, BOTH = (255, 170, 60, 255), (90, 220, 255, 255), (245, 245, 245, 255)
    COVER, HIT, CAM = (120, 255, 140, 255), (255, 70, 70, 255), (255, 255, 120, 200)

    # camera frames (dashed): one 640 x 360 rest and one 960 x 540 rest, both at the lane's centre
    for (vx, vy, vw, vh), col, text in (([640, 340, 640, 360], CAM, "640 x 360 rest (x 640)"),
                                        ([640, 164, 960, 540], (200, 160, 255, 220), "960 x 540 rest (x 640)")):
        x0, y0, x1, y1 = vx * k, vy * k, (vx + vw) * k - 1, (vy + vh) * k - 1
        for i in range(0, x1 - x0, 20):
            d.line([(x0 + i, y0), (min(x0 + i + 10, x1), y0)], fill=col, width=2)
            d.line([(x0 + i, y1), (min(x0 + i + 10, x1), y1)], fill=col, width=2)
        for i in range(0, y1 - y0, 20):
            d.line([(x0, y0 + i), (x0, min(y0 + i + 10, y1))], fill=col, width=2)
            d.line([(x1, y0 + i), (x1, min(y0 + i + 10, y1))], fill=col, width=2)
        d.text((x0 + 8, y0 + 6), text, font=f, fill=col)
    # attack lanes: charge box (0..72) along the lane, pound boxes, shockwave band (10)
    d.rectangle([LEFT_WALL * k, y(72), RIGHT_WALL * k, y(0)], outline=(255, 90, 90, 140), width=1)
    d.text((340 * k, y(72) - 20), "charge lane: box 0..72 over the floor, cap 480 px + 24-tick skid", font=f,
           fill=HIT)
    d.rectangle([(1236 - 72) * k, y(22), (1236 - 30) * k, y(0)], fill=(255, 60, 60, 70), outline=HIT)
    d.text(((1236 - 120) * k, y(22) - 18), "pound 30..72, h 22", font=f, fill=HIT)
    d.rectangle([(1236 - 72 - 120) * k, y(10), (1236 - 72) * k, y(0)], fill=(255, 140, 60, 70))
    d.text(((1236 - 200) * k, y(10) + 4), "shockwave h 10, reach 120", font=f, fill=(255, 160, 90, 255))
    # the two falling-mass footprints
    for (a, b), label in ((G["rack_foot"], "JI-1 hanging barbell footprint 371..451 (kept, both heroes)"),
                          (G["hoist_foot"], "JI-2 hoist footprint 1437..1517 (Donut drops it)")):
        d.rectangle([a * k, y(24), b * k, y(0)], fill=(255, 220, 0, 60), outline=(255, 220, 0, 255), width=2)
        d.text((a * k, y(0) + 6), label, font=f, fill=(255, 220, 0, 255))
    d.line([(G["rack_centre"] * k, y(G["rack_under"])), (G["rack_centre"] * k, y(24))], fill=(255, 220, 0, 200),
           width=1)
    d.line([(G["hoist_centre"] * k, y(G["pallet_h"][0])), (G["hoist_centre"] * k, y(24))],
           fill=(255, 220, 0, 200), width=1)
    # jump routes with apex arcs (Carl apex 88.5, step +80; Donut apex 114.9, base step 104)
    arc(d, k, 776, 0, 806, 64, 88, BOTH)                                   # floor -> lockers (both)
    arc(d, k, 836, 64, 864, 144, 88, CARL)                                 # lockers -> gallery (Carl +80)
    arc(d, k, 822, 64, 858, 144, 114, DONUT, 1)                            # (Donut too)
    arc(d, k, 1290, 0, 1336, 104, 114, DONUT)                              # floor -> catwalk (Donut only)
    arc(d, k, 1412, 104, 1452, 208, 114, DONUT)                            # catwalk -> jib (Donut only)
    arc(d, k, 1100, 0, 1144, 32, 88, BOTH)                                 # floor -> tyres (both)
    arc(d, k, 744, 0, 770, 16, 88, BOTH)                                   # floor -> kicked bench (both)
    arc(d, k, 928, 144, 884, 224, 88, BOTH)                                # gallery -> track (both, +80)
    d.text((660 * k, y(318)), "upper tier: gallery 144 -> track 224, both heroes (+80; Carl at his limit)", font=fb,
           fill=BOTH)
    d.text((700 * k, y(200)), "lockers 64 -> gallery 144: Carl (+80) and Donut", font=fb, fill=CARL)
    d.text((1180 * k, y(262)), "catwalk 104, jib 208: Donut only (Carl apex 88.5)", font=fb, fill=DONUT)
    # cover spots and their counters
    notes = [
        (G["bench_a"][0], 16, "JI-4 benches parked on end; Carl's kick lays one in the lane: h16, stops one charge,"
                              " breaks"),
        (G["locker"][0], 64, "JI-6 lockers (back plane): one-way top h64; a charge passes in front and hits a hero"
                             " on top; 2 left-frame flushes -> toppled 16"),
        (G["gallery"][0], 144, "left frame = lockers + gallery + track: a pound at the bank or post x896 shakes all"
                               " three; per-hero counter 150, -1 per reachable tick"),
        (G["tyres"][0], 32, "JI-7 tyres h32: over pound and wave; a charge scatters them"),
        (G["catwalk"][0], 104, "JI-2 catwalk: plate drops the pallet (12 dwell, 24 warn, 3 dmg)"),
        (G["jib"][0], 208, "right frame = catwalk + jib: a pound at the leg x1328 or wall post x1560 shakes both"),
        (G["rail"][0], 140, "JI-3 bags: strike to swing; a swinging bag stops a charge (torn from P2)"),
        (G["strut"][0], 196, "JI-1 strut: 3 hits drops the barbell (unchanged; left lane open from tick 0)"),
        (G["track"][0] + 120, 224, "JI-10 running track h224 (upper tier): unreachable; flushed with the left frame"),
        (G["mats"][0] + 8, 252, "JI-11 crash mats (20 px): hold a hero through one flush, which tumbles them to the"
                                " floor; the next flush shakes him off"),
    ]
    ys = [180, 236, 300, 156, 380, 450, 212, 136, 108, 84]
    for (x, h, text), ty in zip(notes, ys):
        d.line([(x * k + 4, y(h)), (x * k + 4, ty * k + 18)], fill=COVER, width=1)
        tw = d.textlength(text, font=f)
        tx = min(x * k, W * k - tw - 8)
        d.rectangle([tx - 3, ty * k - 2, tx + tw + 3, ty * k + 18], fill=(10, 10, 16, 210))
        d.text((tx, ty * k), text, font=f, fill=COVER)
    # bands
    d.text((40 * k, 300 * k), "reception (protected)", font=fb, fill=BOTH)
    d.text((340 * k, 18 * k), "roof slab, cornice, high louvres, the roof truss and the duct: wall and structure up to"
           " the roof, no void", font=f, fill=BOTH)
    d.line([(LEFT_WALL * k, 270 * k), (LEFT_WALL * k, WALK * k)], fill=(255, 255, 255, 120), width=1)
    d.line([(RIGHT_WALL * k, 270 * k), (RIGHT_WALL * k, WALK * k)], fill=(255, 255, 255, 120), width=1)
    d.text(((LEFT_WALL + 6) * k, 280 * k), "arena 320..1568 (1248 px), ceiling 352", font=f, fill=BOTH)
    # legend
    lx, ly = 16, 16
    d.rectangle([lx, ly, lx + 640, ly + 150], fill=(10, 10, 16, 220))
    for i, (col, text) in enumerate(((BOTH, "jump route: both heroes"), (CARL, "jump route: Carl"),
                                     (DONUT, "jump route: Donut only"), (COVER, "cover / perch and its counter"),
                                     (HIT, "Juicer attack lanes"), ((255, 220, 0, 255), "falling-mass footprints"),
                                     (CAM, "camera rests (dashed): 640 x 360 yellow, 960 x 540 violet"))):
        d.line([(lx + 10, ly + 14 + i * 20), (lx + 40, ly + 14 + i * 20)], fill=col, width=3)
        d.text((lx + 50, ly + 5 + i * 20), text, font=f, fill=(236, 230, 220, 255))
    img.alpha_composite(over)
    return img.convert("RGB")


MATS_VIEW = [612, 336, 120, 80]   # the track's left end: the crash mats and a hero behind them


def mats_cover(kit: ek.Kit, lay: dict, out: Path, written: list) -> None:
    """JI-11 read check: Carl, then Donut, standing behind the crash mats on the track (body centre x 672), each
    in the lit scene at 1x, side by side; saved at 1x and 2x. The mats are drawn in front of the hero, as the
    presenter does for a hero behind them."""
    con = json.loads((ROOT / CONTRACT).read_text(encoding="utf-8"))
    up = Image.open(ROOT / con["atlases"]["floor01_gym2_upper"]["image"]).convert("RGBA")
    x, y, w, h = next(p["rect"] for p in con["pieces"] if p["id"] == "gym2_mat_stack")
    mats = up.crop((x, y, x + w, y + h))
    deck = WALK - G["track_h"] - 1
    panels = []
    for name, pivot in (("carl_book1_h52_locomotion", (25, 55)), ("donut_h40_locomotion", (46, 43))):
        a = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        put(a, frame(name, "idle"), pivot, (672, deck))
        a.alpha_composite(mats, (G["mats"][0], deck + 1 - G["mats_h"]))
        panels.append(ekl.render_lit(kit, lay, MATS_VIEW, 1, actors=a, boxes=[(660, deck - 52, 684, deck)]))
    vw, vh = MATS_VIEW[2], MATS_VIEW[3]
    both = Image.new("RGB", (vw * 2 + 4, vh), (20, 18, 26))
    both.paste(panels[0], (0, 0))
    both.paste(panels[1], (vw + 4, 0))
    ekl.save(both, out / "mats_cover_carl_donut.png", written)
    ekl.save(both.resize((both.width * 2, both.height * 2), Image.Resampling.NEAREST),
             out / "mats_cover_carl_donut_2x.png", written)


def contacts(out: Path, written: list) -> None:
    """Every new gym2 piece at 1x and 4x on a neutral ground, labelled by id."""
    con = json.loads((ROOT / CONTRACT).read_text(encoding="utf-8"))
    sheets = {n: Image.open(ROOT / a["image"]).convert("RGBA") for n, a in con["atlases"].items()}
    tiles = [(p["id"], sheets[p["atlas"]].crop((p["rect"][0], p["rect"][1], p["rect"][0] + p["rect"][2],
                                                p["rect"][1] + p["rect"][3]))) for p in con["pieces"]]
    for k in (1, 4):
        pad, cw = 8 * k, 1100 if k == 1 else 2400
        rows, x, yy, rh = [], pad, pad, 0
        place = []
        for pid, im in tiles:
            w, h = im.width * k, im.height * k + 14
            if x + w > cw:
                x, yy, rh = pad, yy + rh + pad, 0
            place.append((pid, im, x, yy))
            x += max(w, 8 * len(pid)) + pad
            rh = max(rh, h)
        out_img = Image.new("RGB", (cw, yy + rh + pad), (52, 48, 60))
        d = ImageDraw.Draw(out_img)
        for pid, im, px, py in place:
            out_img.paste(im.resize((im.width * k, im.height * k), Image.Resampling.NEAREST), (px, py + 14),
                          im.resize((im.width * k, im.height * k), Image.Resampling.NEAREST))
            d.text((px, py), pid, font=font(11), fill=(236, 230, 220))
        ekl.save(out_img, out / f"pieces_contact_{k}x.png", written)


def void_report(lay: dict, views: dict) -> list[tuple[str, int, int]]:
    """Per view: (name, empty cells, roof-fill cells). A 16 px cell is void when it has neither a backwall nor a
    collision tile; the roof slab's ``ceiling_fill`` counts too, since a flat dark band is what this check
    exists to catch. Every camera rest view must report 0 and 0."""
    back, coll = lay["tile_layers"]["backwall"], lay["tile_layers"]["collision"]
    out = []
    for name, (vx, vy, vw, vh) in views.items():
        empty = roof = 0
        for r in range(vy // 16, (vy + vh - 1) // 16 + 1):
            for c in range(vx // 16, (vx + vw - 1) // 16 + 1):
                if back[r][c] is None and coll[r][c] is None:
                    empty += 1
                elif coll[r][c] and coll[r][c].startswith("ceiling_fill"):
                    roof += 1
        out.append((name, empty, roof))
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", default="docs/evidence/jui2-design")
    args = ap.parse_args()
    out = ROOT / args.out
    kit = ek.load_kit(ROOT / CONTRACT)
    lay = layout(kit)
    acts, boxes = actors()
    written: list[Path] = []
    report = void_report(lay, {**VIEWS, "room_full": [0, 0, W, H]})
    lines = ["# JUI2-DESIGN void check: 16 px cells with no wall tile (empty) or with roof fill, per view",
             "# view  empty  roof_fill"]
    lines += [f"{n} {e} {r}" for n, e, r in report]
    for n, e, r in report:
        if n != "room_full" and (e or r):
            raise SystemExit(f"void in camera rest view {n}: {e} empty, {r} roof-fill cells")
    (out / "void_check.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    written.append(out / "void_check.txt")
    full = ekl.render_lit(kit, lay, [0, 0, W, H], 1, actors=acts, boxes=boxes)
    ekl.save(full, out / "room_full_1600x720.png", written)
    ekl.save(full.resize((W * 2, H * 2), Image.Resampling.NEAREST), out / "room_full_1600x720_2x.png", written)
    for name, view in VIEWS.items():
        img = ekl.render_lit(kit, lay, view, 1, actors=acts, boxes=boxes)
        ekl.save(img, out / f"{name}.png", written)
        ekl.save(img.resize((img.width * 2, img.height * 2), Image.Resampling.NEAREST), out / f"{name}_2x.png",
                 written)
    ekl.save(diagram(full), out / "diagram_routes_cover_lanes_2x.png", written)
    late_lay = layout(kit, late=True)
    late_acts, late_boxes = actors(late=True)
    late = ekl.render_lit(kit, late_lay, VIEWS["view960_x640"], 1, actors=late_acts, boxes=late_boxes)
    ekl.save(late, out / "view960_x640_p3_states.png", written)
    ekl.save(late.resize((late.width * 2, late.height * 2), Image.Resampling.NEAREST),
             out / "view960_x640_p3_states_2x.png", written)
    mats_cover(kit, lay, out, written)
    contacts(out, written)
    for p in written:
        print(p.relative_to(ROOT))


if __name__ == "__main__":
    main()
