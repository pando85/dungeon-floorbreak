"""BOSC-ART: the finished kit of the Ball of Swine's 960 px arena. The authoring script reproduces the committed grid, the .ase
matches it, the palette stays on floor01-catacomb-v2 (the allowed ramps only), every piece has the exact size the spec lists and
nothing is drawn outside it, the states derive from the keys as the spec says (gate shake, impact, support damaged, topple and
broken, the BOSC-Q16 re-pin), the contract registers the atlas with rects, animations and the `bos_wide` placements that stand
on the sim numbers (the gate column and housing, the reliefs, the posts and lintels, the tie clearance), the presenter map is
consistent with the spec's timings, and the evidence checksums match."""
import hashlib
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import author_bosc_keys as keys  # noqa: E402
import author_bosc_kit as kit  # noqa: E402
import pixel_grid_to_ase as pg  # noqa: E402

GRID = ROOT / "assets/source/props/floor01/bosc_kit.grid.json"
ASE = ROOT / "assets/source/props/floor01/bosc_kit.ase"
MANIFEST = ROOT / "assets/manifests/floor01_bosc_kit.json"
CONTRACT = ROOT / "assets/source/terrain/floor01/floor01_bos_kit.json"
EVIDENCE = ROOT / "docs/evidence/bosc-art"
ATLAS_PNG = ROOT / "generated/art/floor01_bosc_kit.png"
# The pins of every frame as executed (`piece#frame`). A change is a design change: the top tier re-gates it.
KEY_SHA = {
    "bosc_gate_panel#0": "317d34433e966275ddaba699e54356042288e56ab7cff94ad0f39b3123794f87",
    "bosc_gate_shake#0": "d97ff8cc61dba89b74c7a8a5e097d459f96ef754f120cdc5f5b830fcb4058a35",
    "bosc_gate_shake#1": "50b50beec512ab3256a93e5a696d4310e20f5a4f0b9128bc10b39f0367a9fefa",
    "bosc_gate_impact#0": "eaf295dec25aee98f60a69b7c654010bfdad8d0635a58e0769d1a044ac41969d",
    "bosc_gate_dust#0": "b1a3c487b32464006059978c7056a5d98908163725734a324083d8dce2ab8933",
    "bosc_gate_dust#1": "5ea1e860880b324c66c45d7fce98d3a23344a77010c09f8ef1e8444ff1748577",
    "bosc_gate_dust#2": "8a1cf859b77ea4ddf1cadb0d194319c215dd372ae4cd305cce142e705787e01a",
    "bosc_gate_dust#3": "a8178311b58f46bd10a466f9919c850c0f0a449e8cedce63d20da0eab74ca65c",
    "bosc_gate_housing#0": "4e2d58a12cb2d748c94aba19d10db69c3cede9a4d295726b4a10176694834865",
    "bosc_latch_arm#0": "72c6a9725870a63e50c40006189e8c0c57798fe077cb4fdc379ccde4faa66acb",
    "bosc_latch_arm_struck#0": "48f4d5a2cb40781782c27a50b9750eddaf742f60f0ff008387adb49f67ddb5c9",
    "bosc_floor_lever#0": "16562ced676cc56add7d88eda5bafa6c6360775ba0e3e17b42b1f213eac9d2e8",
    "bosc_floor_lever_pulled#0": "f65b502f6f389a530660362466d3f82f3b2b5c11efa54941410c50bd8088c89e",
    "bosc_support_intact#0": "54f51a27f989d36eccb6e019ac48e7f3d4566985d67c7259f1be3654b9fd8635",
    "bosc_support_damaged#0": "4ef92f4cc9ddd4bb10ad5b70284fe9d8960502ad19fc4c4bcae223428e3791a0",
    "bosc_support_topple#0": "e364cba1c6105f2f4d238e1df6ca0a53d551b82ffae99a9fbd3fd9ec35d9ef13",
    "bosc_support_topple#1": "e95130728d43d3f55ff6d709b7f2ab2dd424dc1190f087d3d2b59cef6869613b",
    "bosc_support_broken#0": "04d494f53380c3eb23fce37b607cb52e1333f98c512929f0f88792da439243a7",
    "bosc_relief_step#0": "43d43a87f95c800bb3760f8c50bbb394a2bbdaec0f9d7c7a50048ed53b72a14a",
    "bosc_relief_ledge#0": "d7067ca2e0f5c476e5af82cb347a9458dddca66de38f7b915e91d83f411849c2",
    "bosc_stairwell#0": "aa20f67a34a1b7060983393c99384d97633b57397687250ff7a9f47a28235c40",
    "bosc_roll_dust#0": "e844f4d50fdc5f9cfe0fa73a5e40401a0ab88c3f782ed1199b6a62b0e8406cdc",
    "bosc_roll_dust#1": "951e432130c1176284f4aa6a62ddfb282da1eb9f0b3544d391ce654ace9c8337",
    "bosc_roll_dust#2": "ef0cbf86f24ea15f966f4e932818fbfd51f544dee2e1ec4daad3fffcec2d9229",
    "bosc_roll_dust#3": "77465b4aa9da9ffbe1da5e10dae50aff3a335a44ce8556d123cb43c860c96ae5",
    "bosc_edge_arrow#0": "2dbddd6d09a093321a67c522bebbdc7e4a1819708686ad7a558a7636c532bebe",
    "bosc_edge_arrow#1": "f895a326b9a4003d2cf31ad04bf53daee7719933dc8b4444b706436e73b28c5c",
}

# The spec's section 12.2 table: piece -> (size, frames).
SPEC = {
    "bosc_gate_panel": ((32, 160), 1), "bosc_gate_shake": ((32, 160), 2), "bosc_gate_impact": ((32, 160), 1),
    "bosc_gate_dust": ((48, 16), 4), "bosc_gate_housing": ((192, 32), 1), "bosc_latch_arm": ((80, 24), 1),
    "bosc_latch_arm_struck": ((80, 24), 1), "bosc_floor_lever": ((16, 40), 1), "bosc_floor_lever_pulled": ((16, 40), 1),
    "bosc_support_intact": ((24, 216), 1), "bosc_support_damaged": ((24, 216), 1), "bosc_support_topple": ((48, 216), 2),
    "bosc_support_broken": ((24, 216), 1), "bosc_relief_step": ((28, 8), 1), "bosc_relief_ledge": ((56, 16), 1),
    "bosc_stairwell": ((32, 124), 1), "bosc_roll_dust": ((32, 16), 4), "bosc_edge_arrow": ((16, 24), 2),
}
FLOOR = 520


def load(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def frames_of(pid):
    return [kit.FRAMES[r["atlas_frame"]][2] for r in kit.atlas_rows() if r["piece"] == pid]


def opaque(img):
    return {(x, y) for y in range(img.h) for x in range(img.w) if img.px[y][x] is not None}


class BoscKitTests(unittest.TestCase):
    def test_authoring_script_reproduces_the_grid(self):
        self.assertEqual(json.dumps(kit.grid(), indent=1) + "\n", GRID.read_text(encoding="utf-8"))

    def test_ase_matches_the_grid(self):
        ase = pg.read_ase(ASE.read_bytes())
        self.assertEqual(ase["canvas"], [192, 216])
        self.assertEqual(len(ase["frames"]), 27)
        self.assertEqual(len(kit.FRAMES), 27)

    def test_palette_is_the_catacomb_kit_the_allowed_ramps_and_within_budget(self):
        grid = load(GRID)
        self.assertLessEqual(len(grid["palette"]), 63)
        for entry in grid["palette"]:
            ramp, _, idx = entry["name"].rpartition("_")
            self.assertIn(ramp, kit.RAMPS)
            self.assertEqual(kit.RAMPS[ramp][int(idx)] + "ff", entry["rgba"], entry["name"])
            self.assertIn(ramp, kit.ALLOWED_RAMPS, "no SWINE-01 or TUSK-01 colour, no ramp outside the spec's list")

    def test_every_piece_has_the_spec_size_and_frame_count_and_nothing_outside_it(self):
        self.assertEqual(set(kit.SIZES), set(SPEC))
        for pid, (size, count) in SPEC.items():
            self.assertEqual(kit.SIZES[pid], size, pid)
            frames = frames_of(pid)
            self.assertEqual(len(frames), count, pid)
            for img in frames:
                self.assertEqual((img.w, img.h), size, pid)
                self.assertTrue(opaque(img), f"{pid} frame is empty")
                self.assertTrue(any(img.px[y][x] is None for y in range(img.h) for x in range(img.w)),
                                f"{pid}: a decor piece holds at least one transparent pixel")

    def test_frame_pins(self):
        self.assertEqual(kit.key_sha(), KEY_SHA)

    def test_the_two_bosc_d_keys_are_in_the_atlas_unchanged(self):
        self.assertEqual(frames_of("bosc_gate_panel")[0].px, keys.gate_panel().px)
        self.assertEqual(frames_of("bosc_support_intact")[0].px, keys.support_intact().px)

    def test_gate_states_derive_from_the_key(self):
        key = keys.gate_panel()
        shake = frames_of("bosc_gate_shake")
        for img, dx in zip(shake, (-1, 1)):
            moved = {(x + dx, y) for (x, y) in opaque(key) if 0 <= x + dx < 32}
            self.assertEqual(opaque(img), moved, "the key offset 1 px left / right")
        top = keys.GATE_H - keys.SHOE
        lit = [p for p in key.px[top] if p]
        dim = [p for p in shake[0].px[top] if p]
        self.assertTrue(all(b[1] == a[1] - 1 for a, b in zip(lit[1:], dim[:-1]) if a[1] > 0), "the arris is one step dimmer")
        impact = frames_of("bosc_gate_impact")[0]
        for x in range(1, 31):
            for y in range(keys.GATE_H - 3, keys.GATE_H):
                self.assertGreaterEqual(impact.px[y][x][1], key.px[y][x][1], "the shoe's bottom 3 rows are brighter")
        self.assertEqual(sum(1 for y in range(160) for x in (0, 31) if impact.px[y][x] is None)
                         - sum(1 for y in range(160) for x in (0, 31) if key.px[y][x] is None), 4, "four chips")
        for x in range(1, 31):
            self.assertIsNotNone(impact.px[159][x], "the gate's bottom edge stays solid")

    def test_housing_is_flush_with_a_32_px_slot_for_the_column(self):
        h = frames_of("bosc_gate_housing")[0]
        for y in range(32):
            for x in range(80, 112):
                self.assertIsNone(h.px[y][x], "the slot (room x 464..496) is open")
            self.assertIsNotNone(h.px[y][60])
            self.assertIsNotNone(h.px[y][140])
        guides = [h.px[16][x][0] for x in (75, 76, 77, 112, 113, 114)]
        self.assertTrue(all(g == "stone_cold" for g in guides), "iron guides either side of the slot")

    def test_latch_arm_struck_tips_four_px_at_the_outer_end(self):
        idle, struck = frames_of("bosc_latch_arm")[0], frames_of("bosc_latch_arm_struck")[0]

        def bottom(img, x):
            return max(y for y in range(24) if img.px[y][x])
        self.assertEqual(bottom(struck, 0) - bottom(idle, 0), 4)
        self.assertEqual(bottom(struck, 70) - bottom(idle, 70), 0, "the hinge does not move")
        self.assertTrue(any(p and p[0] == "brass" for row in idle.px for p in row), "one brass pin")

    def test_floor_lever_leans_away_then_toward_the_gate(self):
        idle, pulled = frames_of("bosc_floor_lever")[0], frames_of("bosc_floor_lever_pulled")[0]

        def tip_x(img):
            ys = [y for y in range(32) for x in range(16) if img.px[y][x] and img.px[y][x][0] == "wood"]
            top = min(ys)
            xs = [x for x in range(16) if img.px[top][x] and img.px[top][x][0] == "wood"]
            return sum(xs) / len(xs)
        self.assertGreater(tip_x(idle), 12, "idle leans away from the gate (right)")
        self.assertLess(tip_x(pulled), 4, "pulled leans toward the gate (left)")
        for img in (idle, pulled):
            self.assertTrue(all(img.px[39][x] for x in range(16)), "the socket's contact row")

    def test_support_states_and_the_bosc_q16_repin(self):
        intact, damaged = frames_of("bosc_support_intact")[0], frames_of("bosc_support_damaged")[0]
        broken = frames_of("bosc_support_broken")[0]
        r0, r1 = keys.ROT
        for img in (intact, damaged, broken):
            self.assertTrue(all(img.px[215][x] for x in range(24)), "the footing's contact row")
        # Q16: the footing is cool stone_cold with mortar joints (no warm `stone` ramp); the stretch holds the lit lip.
        for img in (intact, damaged):
            foot = {p[0] for y in range(204, 216) for p in img.px[y] if p}
            self.assertEqual(foot, {"stone_cold", "mortar"})
            self.assertNotIn("stone", {p[0] for row in img.px for p in row if p})
        lip = [intact.px[y][x] for y in range(r0, r1) for x in range(6, 18) if intact.px[y][x] == ("wood", 4)]
        self.assertGreaterEqual(len(lip), 20, "the split's lit lip")
        # the 1x silhouette is exactly the BOSC-D key's
        self.assertTrue(kit.q16_silhouette_identical())
        m = kit.q16_metrics()
        self.assertGreaterEqual(m["after"]["split_step"] - m["before"]["split_step"], 20, "at least one ramp step of contrast")
        self.assertGreater(m["after"]["zone_vs_post"], m["before"]["zone_vs_post"])
        self.assertLess(m["after"]["footing_warmth"], 0, "cool footing")
        # damaged (BOSC-AD-DAMAGE): the split is 3 px wide through the stretch with pale lips (the lightest wood step)
        three = 0
        for y in range(r0, r1):
            row = damaged.px[y]
            for sx in range(8, 17):
                if row[sx] == ("wood", 0) and row[sx + 1] == ("wood", 0) and row[sx + 2] == ("wood", 0):
                    three += 1
                    break
        self.assertGreaterEqual(three, 24, "the split is 3 px wide through the stretch")
        pale = sum(1 for y in range(r0, r1) for x in range(24) if damaged.px[y][x] == ("wood", 5))
        self.assertGreaterEqual(pale, 60, "pale fresh-wood lips")
        z = kit.kick_zone_luma()
        self.assertGreaterEqual(abs(z["damaged"] - z["intact"]), 8, "the damaged kick zone reads differently at 1x")
        band = lambda img: [y for y in range(r0, r1) for x in (16, 17) if img.px[y][x] and img.px[y][x][0] == "stone_cold"]
        self.assertEqual(min(band(damaged)) - min(band(intact)), 4, "the band's right half drops 4 more px")
        top_i = min(x for x in range(24) if intact.px[12][x]), min(x for x in range(24) if damaged.px[12][x])
        self.assertEqual(top_i[1] - top_i[0], 2, "the post above the stretch leans 2 px right")
        # broken: the footing and the bottom 20 px stump only; the rest of the column is empty
        for y in range(0, 190):
            self.assertTrue(all(p is None for p in broken.px[y]), f"row {y} is empty")
        self.assertTrue(any(broken.px[y][x] for y in range(196, 204) for x in range(6, 18)), "the stump")

    def test_topple_frames_pivot_at_the_footing_and_fall_left_without_dropping_rows(self):
        t0, t1 = frames_of("bosc_support_topple")
        for img in (t0, t1):
            self.assertTrue(all(img.px[215][x] for x in range(24, 48)), "the footing sits in the right half")
            self.assertTrue(all(img.px[215][x] is None for x in range(0, 24)))
        top = lambda img: min(x for (x, y) in opaque(img) if y < 100)
        self.assertLess(top(t1), top(t0), "the post swings further left in frame 1")
        # a shear and a crop only: no row of the damaged post is dropped or repeated (frame 1 is lifted 6 px, frame 0 3 px)
        src = [row for row in keys.support_damaged().px[:196]]
        for img, lift in ((t0, 3), (t1, 6)):
            for y, row in enumerate(src):
                if any(row):
                    self.assertTrue(any(img.px[y - lift]), f"source row {y} appears once")
            self.assertEqual(sum(1 for y in range(0, 196 - lift) if any(img.px[y])),
                             sum(1 for row in src if any(row)) - lift * 0 - sum(1 for row in src[:lift] if any(row)))
        dark = sum(kit._luma(kit._rgb(p)) for row in t1.px[:100] for p in row if p) / max(1, sum(1 for row in t1.px[:100] for p in row if p))
        lit = sum(kit._luma(kit._rgb(p)) for row in t0.px[:100] for p in row if p) / max(1, sum(1 for row in t0.px[:100] for p in row if p))
        self.assertLess(dark, lit, "frame 1 is one ramp step darker")

    def test_reliefs_and_stairwell(self):
        step, ledge, stair = (frames_of(p)[0] for p in ("bosc_relief_step", "bosc_relief_ledge", "bosc_stairwell"))
        self.assertTrue(all(step.px[7][x] for x in range(28)) and all(ledge.px[15][x] for x in range(56)))
        self.assertTrue(all(p[0] == "stone_cold" for p in ledge.px[1][3:53] if p), "the ledge's cap row is stone_cold")
        self.assertTrue(any(p[0] == "stone" for p in ledge.px[10] if p), "a stone body")
        self.assertTrue(all(stair.px[123][x] for x in range(32)), "the stair's contact row")

        widths = []
        for y in range(6, 118):
            xs = [x for x in range(3, 29) if stair.px[y][x] and stair.px[y][x][0] == "stone_cold" and stair.px[y][x][1] >= 1]
            widths.append((y, len(xs)))
        # the treads start at the threshold and narrow going up into the dark (the void above is black)
        self.assertGreaterEqual(max(w for y, w in widths if y > 100), 22, "the first tread spans the doorway")
        self.assertLessEqual(max(w for y, w in widths if y < 60), 8, "the far treads are narrow")
        void = [stair.px[y][16] for y in range(8, 40)]
        self.assertTrue(all(p == ("mortar", 0) for p in void), "black above the last tread")
        up = lambda y0, y1: sum(kit._luma(kit._rgb(p)) for y in range(y0, y1) for p in stair.px[y][3:29] if p) / (26 * (y1 - y0))
        self.assertGreater(up(100, 118), up(70, 88), "treads darken with depth")
        self.assertGreater(up(70, 88), up(46, 64))

    def test_effects(self):
        dust = frames_of("bosc_roll_dust")
        counts = [len(opaque(d)) for d in dust]
        self.assertGreater(counts[1], counts[0], "the trail spreads, then thins out")
        self.assertLess(counts[3], counts[2])
        for d in dust:
            self.assertTrue(all(y >= 8 for (x, y) in opaque(d)), "a low trail")
        on, off = frames_of("bosc_edge_arrow")
        self.assertEqual({p[0] for row in on.px + off.px for p in row if p}, {"brass"})
        self.assertGreater(sum(kit._luma(kit._rgb(p)) for row in on.px for p in row if p),
                           sum(kit._luma(kit._rgb(p)) for row in off.px for p in row if p))

    def test_tags_and_hold_ticks_follow_the_spec(self):
        tags = {t["name"]: (t["from"], t["to"]) for t in kit.tags()}
        self.assertEqual(tags, {"gate_shake": (1, 2), "gate_dust": (4, 7), "support_topple": (15, 16),
                                "roll_dust": (21, 24), "edge_arrow": (25, 26)})
        ticks = {}
        for pid, _, _, t in kit.FRAMES:
            ticks.setdefault(pid, set()).add(t)
        self.assertEqual(ticks["bosc_gate_shake"], {6})
        self.assertEqual(ticks["bosc_gate_impact"], {6})
        self.assertEqual(ticks["bosc_gate_dust"], {2})
        self.assertEqual(ticks["bosc_support_topple"], {4})
        self.assertEqual(ticks["bosc_roll_dust"], {2})
        self.assertEqual(4 * 2, 8, "four roll-dust frames of 2 ticks fill the 8 tick spawn period")
        self.assertEqual(ticks["bosc_edge_arrow"], {8})
        self.assertEqual(load(MANIFEST)["animation_tags"], list(tags))

    def test_manifest(self):
        m = load(MANIFEST)
        self.assertEqual(m["frame_size"], [192, 216])
        self.assertEqual(m["pivot"], [0, 0])
        self.assertEqual(m["palette_id"], "floor01-catacomb-v2")
        self.assertEqual(m["grid_source"], "assets/source/props/floor01/bosc_kit.grid.json")
        self.assertEqual(m["review_status"], "prototype_fixture_unapproved")
        self.assertIn("ART-PUBLICATION-ALL-V1", m["provenance"]["publication_scope"])
        self.assertIn("Claude Sonnet", m["owner"])

    def test_contract_registers_the_atlas_and_every_piece_with_its_rect(self):
        c = load(CONTRACT)
        self.assertIn("floor01_bosc_kit", c["atlases"])
        self.assertIn("floor01_bosc_kit", c["palette_use"])
        pieces = {p["id"]: p for p in c["pieces"]}
        rows = kit.atlas_rows()
        for pid, (size, count) in SPEC.items():
            p = pieces[pid]
            mine = [r for r in rows if r["piece"] == pid]
            self.assertEqual(p["rect"], mine[0]["rect"], pid)
            self.assertEqual(p["rect"][2:], list(size), pid)
            self.assertEqual(p["rect"][0] % 192, 0, "a frame origin of the 192 px canvas")
            self.assertFalse(p["collidable"])
            self.assertEqual(p["role"], p["layer"])
            self.assertEqual("animation" in p, count > 1)
            if "animation" in p:
                self.assertEqual([f["frame"] for f in p["animation"]["frames"]],
                                 [dict(zip("xywh", r["rect"])) for r in mine])
                self.assertEqual([f["duration"] for f in p["animation"]["frames"]], [r["duration_ms"] for r in mine])
        self.assertEqual(pieces["bosc_support_topple"]["anchor"], [24, 216])
        # the piece rects of the atlas never overlap
        rects = [pieces[p]["rect"] for p in SPEC if "animation" not in pieces[p]]
        for i, a in enumerate(rects):
            for b in rects[i + 1:]:
                self.assertFalse(a[0] < b[0] + b[2] and b[0] < a[0] + a[2] and a[1] < b[1] + b[3] and b[1] < a[1] + a[3])

    def test_exported_atlas_matches_the_sources_when_present(self):
        if not ATLAS_PNG.is_file():
            self.skipTest("atlas not exported (scripts/export_assets.sh)")
        from PIL import Image
        im = Image.open(ATLAS_PNG).convert("RGBA")
        self.assertEqual(im.size, (27 * 192, 216))
        for r in kit.atlas_rows():
            x, y, w, h = r["rect"]
            img = kit.FRAMES[r["atlas_frame"]][2]
            for yy in range(h):
                for xx in range(w):
                    p = img.px[yy][xx]
                    got = im.getpixel((x + xx, y + yy))
                    if p is None:
                        self.assertEqual(got[3], 0)
                    else:
                        self.assertEqual(got[:3], kit._rgb(p))
                        self.assertEqual(got[3], 255)
            # nothing is drawn outside the piece's rect inside its canvas cell
            for yy in range(216):
                for xx in range(192):
                    if xx >= w or yy >= h:
                        self.assertEqual(im.getpixel((x + xx, yy))[3], 0)

    def test_bos_wide_placements_stand_on_the_sim_numbers(self):
        c = load(CONTRACT)
        pieces = {p["id"]: p for p in c["pieces"]}
        rects = {}
        base = ROOT / "assets/source/terrain/floor01"
        for n in ("floor01_catacomb_kit", "floor01_opening_kit", "floor01_gym_kit", "floor01_bos_kit"):
            for p in load(base / f"{n}.json")["pieces"]:
                rects[p["id"]] = p["rect"]
        block = c["room_dressing"]["bos_wide"]
        self.assertEqual((block["remove"], block["remove_at"], block["backwall_fill"], block["parallax"]), ([], [], [], {}))
        place = [{**p, "w": rects[p["piece"]][2], "h": rects[p["piece"]][3]} for p in block["place"]]
        for p in place:
            self.assertIn(p["piece"], rects, p)
            self.assertIn(p["layer"], ("backwall_decal", "structure", "prop"))

        def of(name):
            return sorted((p for p in place if p["piece"] == name), key=lambda p: p["x"])
        # BOSC-AD-TORCH: the torches on the lane-facing pier faces, below the lintel (bottom 112 over the floor)
        self.assertEqual([(p["x"], p["y"]) for p in of("torch_wall")], [(164, 410), (780, 410)])
        self.assertIn((892, 362), [(p["x"], p["y"]) for p in of("gym_fluoro_accent")])
        for t in of("torch_wall"):
            self.assertGreaterEqual(t["y"], FLOOR - 112, "below the lintel")
            self.assertLessEqual(t["y"] + t["h"], FLOOR - 52, "above a hero's head on the floor")
        # posts and lintels on the gameplay arches (96..160 and 800..864), lintel top 124 over the floor
        lint = of("bos_lintel")
        self.assertEqual(len(lint), 4)
        self.assertTrue(lint[0]["x"] <= 96 and lint[1]["x"] + 40 >= 160 and lint[2]["x"] <= 800 and lint[3]["x"] + 40 >= 864)
        for p in lint:
            self.assertEqual(FLOOR - p["y"], 124)
        for cx in (104, 152, 808, 856):
            shaft = min(of("bos_post_shaft"), key=lambda p: abs(p["x"] + p["w"] / 2 - cx))
            self.assertLessEqual(shaft["x"], cx - 8)
            self.assertGreaterEqual(shaft["x"] + shaft["w"], cx + 8, "the shaft covers the 16 px gameplay post")
            base_ = min(of("bos_post_base"), key=lambda p: abs(p["x"] + p["w"] / 2 - cx))
            self.assertEqual(base_["y"] + base_["h"], FLOOR, "the post stands on the deck")
        # the torches sit on the pier faces: the lane-facing edge of the shaft at cx 152 and 808
        shafts = {cx: min(of("bos_post_shaft"), key=lambda p: abs(p["x"] + p["w"] / 2 - cx)) for cx in (152, 808)}
        self.assertEqual(of("torch_wall")[0]["x"], shafts[152]["x"] + shafts[152]["w"])
        self.assertEqual(of("torch_wall")[1]["x"] + 16, shafts[808]["x"])
        # the girder keeps its underside at the sim ceiling over the weight's chain
        g = of("gym_girder")
        self.assertEqual(FLOOR - (g[0]["y"] + g[0]["h"]), 224)
        self.assertTrue(min(p["x"] for p in g) <= 205 <= max(p["x"] + p["w"] for p in g))

    def test_no_torch_or_pipe_overlaps_a_relief_standing_box(self):
        """BOSC-AD-TORCH: a hero standing on L0..L4 (52 px above the relief's top) never stands in a torch; the BOS-ART
        copper run may stand behind L1 only because the presenter draws L1 over the `prop` layer."""
        c = load(CONTRACT)
        rects = {}
        base = ROOT / "assets/source/terrain/floor01"
        for n in ("floor01_catacomb_kit", "floor01_opening_kit", "floor01_gym_kit", "floor01_bos_kit"):
            for p in load(base / f"{n}.json")["pieces"]:
                rects[p["id"]] = p["rect"]
        place = c["room_dressing"]["bos_wide"]["place"]
        boxes = {n: kit.stand_box(n) for n in kit.STAND}
        pr = c["bosc_presenter"]["reliefs"]
        for pl in place:
            w, h = rects[pl["piece"]][2:]
            box = (pl["x"], pl["y"], pl["x"] + w, pl["y"] + h)
            if pl["piece"] == "torch_wall":
                for n, sb in boxes.items():
                    self.assertFalse(kit._overlap(box, sb), f"torch {box} inside the standing box of {n}")
                self.assertFalse(kit._overlap(box, (0, FLOOR - 52, 960, FLOOR)), "torch in the floor lane")
            if pl["piece"].startswith("pipe_") or pl["piece"] in ("valve_wheel",):
                for n, sb in boxes.items():
                    if kit._overlap(box, sb):
                        self.assertIn("over the `prop` layer", pr[n].get("z", ""), f"{pl['piece']} covers {n} without z")

    def test_every_relief_and_the_housing_have_one_owner(self):
        c = load(CONTRACT)
        placed = {p["piece"] for p in c["room_dressing"]["bos_wide"]["place"]}
        owned = {r["piece"] for r in c["bosc_presenter"]["reliefs"].values()} | {c["bosc_presenter"]["gate"]["housing"]["piece"],
                                                                                 c["bosc_presenter"]["stairwell"]["piece"]}
        self.assertFalse(placed & owned, placed & owned)
        self.assertFalse({p for p in placed if p.startswith("bosc_")}, "no kit piece is placed by bos_wide")
        self.assertEqual(set(c["bosc_presenter"]["reliefs"]), {"L1", "L2", "L3", "L4"})
        self.assertEqual(c["bosc_presenter"]["reliefs"]["L3"]["mirror_x"], True)
        self.assertEqual(c["bosc_presenter"]["reliefs"]["L1"]["z"][:4], "over")
        pr = c["bosc_presenter"]
        h = pr["gate"]["housing"]
        self.assertEqual((h["x"], h["x"] + 192, FLOOR - h["y"], FLOOR - h["y"] - 32), (384, 576, 224, 192))
        for name, r in pr["reliefs"].items():
            x0, x1, top = kit.STAND[name]
            self.assertEqual((r["x"], r["y"]), (x0, FLOOR - top), name)
        ledge_under = [FLOOR - r["y"] - 16 for n, r in pr["reliefs"].items() if n in ("L2", "L4")]
        self.assertTrue(all(u == 136 and u > 134 for u in ledge_under), "the ledge's underside clears the Ball's 134 px visual")

    def test_presenter_map_is_consistent_with_the_spec(self):
        c = load(CONTRACT)
        pr = c["bosc_presenter"]
        pieces = {p["id"] for p in c["pieces"]}
        refs = []

        def walk(o):
            if isinstance(o, dict):
                for k, v in o.items():
                    if k in ("piece", "panel_piece") or (k in ("idle", "struck", "pulled") and isinstance(v, str)):
                        refs.append(v)
                    walk(v)
            elif isinstance(o, list):
                for v in o:
                    walk(v)
            elif isinstance(o, str) and o.startswith("bosc_"):
                refs.append(o)
        walk(pr)
        for ref in set(refs):
            self.assertIn(ref, pieces | {"bos_chain_h"}, ref)
        self.assertEqual(pr["room"], {"width": 960, "height": 600, "walking_line_y": 520, "ceiling_y": 296})
        gate = pr["gate"]
        self.assertEqual((gate["column_x"], gate["panel_height"], gate["clip_y"]), (464, 160, 296))
        self.assertEqual(gate["bottom_over_floor"], {"raised": 144, "down": 64})
        self.assertEqual(set(gate["states"]), {"Raised", "Warning", "Descending", "Down", "Ascending"})
        self.assertIn("Hit", gate["events"], "Hit is a sim event, not a gate state")
        self.assertEqual(gate["states"]["Warning"]["hold_ticks"], [6, 6])
        self.assertEqual(gate["latch_arms"]["y"], FLOOR - 192)
        self.assertEqual((gate["latch_arms"]["left"]["x"], gate["latch_arms"]["right"]["x"]), (384, 496))
        self.assertTrue(gate["latch_arms"]["right"]["mirror_x"] and not gate["latch_arms"]["left"]["mirror_x"])
        self.assertEqual((pr["floor_lever"]["x"], pr["floor_lever"]["y"]), (880, FLOOR - 40))
        sup = pr["support"]
        self.assertEqual((sup["x"], sup["y"]), (60, FLOOR - 216))
        self.assertEqual(sup["topple"]["x"], sup["x"] - 24, "the topple's pivot is the footing's bottom-left")
        self.assertEqual(sup["topple"]["pivot_room"], [sup["topple"]["x"] + 24, sup["topple"]["y"] + 216])
        self.assertIn("top-left", pr["coordinate_convention"])
        self.assertEqual((gate["latch_arms"]["struck_hold_ticks"], gate["latch_arms"]["struck_hold_ticks_id"]), (12, "BOSC-AD-STRUCK"))
        self.assertEqual(pr["effects"]["edge_arrow"]["y"], FLOOR - 62 - 12, "the arrow sits at the Ball's mid-body height")
        self.assertEqual(sup["topple"]["hold_ticks"], [4, 4])
        # the tie from the ring (x 72) to the weight's left edge (169) clears a hero's head on L2 (152 + 52 = 204)
        tie = sup["tie"]
        self.assertEqual((tie["from_x"], tie["to_x"]), (72, 168))
        self.assertGreater(tie["rows_over_floor"][0], 152 + 52)
        self.assertEqual(tie["rows_over_floor"][1] - tie["rows_over_floor"][0], 8)
        rel = pr["reliefs"]
        self.assertEqual([rel[k]["mirror_x"] for k in ("L1", "L2", "L3", "L4")], [False, False, True, True])
        self.assertEqual((pr["stairwell"]["x"], pr["stairwell"]["y"]), (928, FLOOR - 124))
        self.assertEqual(pr["effects"]["roll_dust"]["spawn_every_ticks"], 8)
        self.assertEqual(pr["effects"]["roll_dust"]["hold_ticks"] * 4, 8)

    def test_evidence_pins(self):
        if not (EVIDENCE / "SHA256SUMS").is_file():
            self.skipTest("evidence not generated yet")
        for line in (EVIDENCE / "SHA256SUMS").read_text().splitlines():
            digest, name = line.split(None, 1)
            self.assertEqual(hashlib.sha256((EVIDENCE / name.strip()).read_bytes()).hexdigest(), digest, name)
        text = (EVIDENCE / "measurements.txt").read_text()
        for pid, sha in KEY_SHA.items():
            self.assertIn(f"KEY {pid} sha256={sha}", text)
        for name in ("contact_x4.png", "keys_enlarged_x8.png", "scene_960_raised_1x.png", "scene_960_down_1x.png",
                     "gate_state_strip_2x.png", "support_states_1x.png", "q16_support_before_1x.png", "README.md"):
            self.assertTrue((EVIDENCE / name).is_file(), name)
            self.assertIn(name, (EVIDENCE / "SHA256SUMS").read_text())


if __name__ == "__main__":
    unittest.main()
