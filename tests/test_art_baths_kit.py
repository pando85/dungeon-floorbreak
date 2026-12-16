"""TARGET-FRAME-01: the Dry Baths kit of Floor 01 room `hazards` (sources, contract, palette, bounds, room block)."""
import json
import math
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import author_baths_kit as baths  # noqa: E402
import env_kit  # noqa: E402

CONTRACT = ROOT / "assets/source/terrain/floor01/floor01_baths_kit.json"
LAYOUT = ROOT / "assets/data/floor01/room_layout_v1.json"
EXPECTED_ATLASES = ("floor01_baths_wall", "floor01_baths_floor", "floor01_baths_structure",
                    "floor01_baths_props", "floor01_baths_far")


def load(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def room_grid_size(tile=16):
    """The composer's grid of `hazards`, derived from its room file as src/camera_lab/room.rs does."""
    data = load(ROOT / "assets/levels/floor01/f01_hazards.room.json")
    s = next(s for s in data["scenarios"] if s["id"] == "F01-HAZARDS")
    floor_y = math.floor((s["floor"] - 4) / tile + 0.5) * tile + 4
    dy = floor_y - s["floor"]
    cols = -(-s["width"] // tile)
    rows = max(-(-(s["height"] + dy) // tile), (floor_y + 4 * tile) // tile)
    return cols, rows


class BathsKitTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.kit = load(CONTRACT)
        cls.merged = env_kit.resolve_extends(cls.kit, CONTRACT)
        cls.grids = {name: load(ROOT / ref["grid"]) for name, ref in cls.kit["atlases"].items()}

    def test_every_owned_file_matches_the_script(self):
        """`author_baths_kit.py --check` is deterministic and equals the committed grids, manifests and contract."""
        files = baths.outputs()
        self.assertEqual(len(files), 2 * len(self.kit["atlases"]) + 1)
        for rel, text in files.items():
            self.assertEqual((ROOT / rel).read_text(encoding="utf-8"), text, rel)
        self.assertEqual(files, baths.outputs(), "the script is not deterministic")
        out = subprocess.run([sys.executable, str(ROOT / "scripts/author_baths_kit.py"), "--check"],
                             cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(out.returncode, 0, out.stdout + out.stderr)

    def test_atlases_have_sources_and_provenance(self):
        self.assertEqual(tuple(self.kit["atlases"]), EXPECTED_ATLASES)
        for name, ref in self.kit["atlases"].items():
            manifest = load(ROOT / ref["manifest"])
            self.assertEqual(manifest["grid_source"], ref["grid"], name)
            self.assertTrue((ROOT / manifest["source_path"]).is_file(), name)
            self.assertTrue((ROOT / ref["grid"]).is_file(), name)
            self.assertEqual(manifest["palette_id"], "floor01-catacomb-v2", name)
            self.assertEqual(manifest["review_status"], "prototype_fixture_unapproved", name)
            self.assertTrue(manifest["license"], name)
            prov = manifest["provenance"]
            self.assertTrue(prov["origin"] and prov["generator"], name)
            self.assertIs(prov["generated_art"], True, name)
            self.assertTrue(prov["input_reference_ids"], name)

    def test_palette_extra_adds_the_new_ramps_without_clashes(self):
        extra = self.kit["palette_extra"]
        self.assertEqual({e["ramp"] for e in extra}, set(baths.NEW_RAMPS))
        base_palette = env_kit.resolve_extends(load(ROOT / self.kit["extends"]), ROOT / self.kit["extends"])["palette"]
        self.assertEqual(self.merged["palette"], base_palette + extra)
        names = [e["name"] for e in self.merged["palette"]]
        colours = [e["rgba"] for e in self.merged["palette"]]
        self.assertEqual(len(names), len(set(names)), "duplicate palette name")
        self.assertEqual(len(colours), len(set(colours)), "duplicate palette colour")
        self.assertEqual(sum(len(r) for r in baths.NEW_RAMPS.values()), len(extra))

    def test_every_grid_colour_is_a_palette_entry_and_keys_resolve(self):
        palette = {e["name"]: e["rgba"] for e in self.merged["palette"]}
        for name, grid in self.grids.items():
            keys = {p["key"] for p in grid["palette"]}
            self.assertLessEqual(len(grid["palette"]), 63, name)
            for p in grid["palette"]:
                self.assertEqual(palette.get(p["name"]), p["rgba"], f"{name} {p['name']}")
            w, h = grid["canvas"]
            for frame in grid["frames"]:
                for rows in frame["cels"].values():
                    self.assertEqual(len(rows), h, name)
                    for row in rows:
                        self.assertEqual(len(row), w, name)
                        self.assertLessEqual(set(row) - {"."}, keys, name)

    def test_tiles_and_pieces_are_inside_their_atlas(self):
        ids = set()
        for entry in self.kit["tiles"] + self.kit["pieces"]:
            self.assertNotIn(entry["id"], ids, entry["id"])
            ids.add(entry["id"])
            x, y, w, h = entry["rect"]
            cw, ch = self.grids[entry["atlas"]]["canvas"]
            self.assertTrue(w > 0 and h > 0 and x >= 0 and y >= 0, entry["id"])
            self.assertLessEqual(x + w, cw, entry["id"])
            self.assertLessEqual(y + h, ch, entry["id"])
            self.assertTrue(entry["id"].startswith("bath_"), entry["id"])
        for tile in self.kit["tiles"]:
            self.assertEqual(tile["rect"][2:], [16, 16], tile["id"])
        for piece in self.kit["pieces"]:
            self.assertIs(piece["collidable"], False, piece["id"])

    def test_room_block_references_only_known_tiles_and_matches_the_room(self):
        block = self.kit["room_backdrop"]["hazards"]
        cols, rows = room_grid_size()
        self.assertEqual(block["grid_size"], [cols, rows])
        tiles = {t["id"]: t for t in self.kit["tiles"]}
        for ch, tid in block["legend"].items():
            self.assertEqual(len(ch), 1, ch)
            self.assertNotIn(ch, ".=", ch)
            self.assertIn(tid, tiles, tid)
        self.assertEqual(len(set(block["legend"])), len(block["legend"]))
        for grid_name in ("backwall", "collision_skin"):
            grid = block[grid_name]
            self.assertEqual(len(grid), rows, grid_name)
            for line in grid:
                self.assertEqual(len(line), cols, grid_name)
                self.assertLessEqual(set(line) - set(".="), set(block["legend"]), grid_name)
        self.assertNotIn("=", "".join(block["collision_skin"]))
        for line in block["backwall"]:
            for ch in set(line) - set(".="):
                self.assertEqual(tiles[block["legend"][ch]]["role"], "backwall")
        strip = block["parallax_layers"]["parallax_far"]
        self.assertIn(strip["piece"], {p["id"] for p in self.kit["pieces"]})

    def test_room_layout_entry_names_the_kit_and_far_strip(self):
        room = next(r for r in load(LAYOUT)["rooms"] if r["id"] == "hazards")
        self.assertEqual(room["backdrop_kit"], str(CONTRACT.relative_to(ROOT)))
        self.assertEqual(room["parallax_far"], ["bath_hall_far"])
        self.assertEqual(room["backdrop"], self.kit["room_backdrop"]["hazards"]["backdrop"])
        others = [r["id"] for r in load(LAYOUT)["rooms"] if "backdrop_kit" in r]
        self.assertIn("hazards", others)

    def test_contract_validates_against_the_exported_atlases(self):
        if not (ROOT / "generated/art/floor01_baths_wall.png").is_file():
            self.skipTest("atlases not exported (bash scripts/export_assets.sh)")
        out = subprocess.run([sys.executable, str(ROOT / "scripts/env_kit.py"), "validate", "--contract",
                              str(CONTRACT.relative_to(ROOT))], cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(out.returncode, 0, out.stderr)


if __name__ == "__main__":
    unittest.main()
