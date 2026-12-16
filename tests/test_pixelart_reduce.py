"""ART-METHOD-01, method C: the concept reduction (``reduce``) and the look loop (``look``) of the toolkit.

The committed ``*_raw.grid.json`` files are the unedited output of their recipes, so a reviewer can tell the
tool's share of a key from the artist's: the first test pins that. Needs Pillow; no exported atlases.
"""
from __future__ import annotations

import copy
import json
import sys
import tempfile
import unittest
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from scripts.pixelart import cli, look, reduce  # noqa: E402
from scripts.pixelart.common import ToolkitError, pg  # noqa: E402

CARL = ROOT / "assets/source/characters/carl/method_bakeoff"
GOBLIN = ROOT / "assets/source/characters/goblin/method_bakeoff"
CASES = [(CARL / "carl_h52_idle_reduce.recipe.json", CARL / "carl_h52_idle_reduce_raw.grid.json", 52),
         (GOBLIN / "goblin_h36_idle_reduce.recipe.json", GOBLIN / "goblin_h36_idle_reduce_raw.grid.json", 36)]
FINALS = [(CARL / "carl_h52_idle_reduce.grid.json", 52, [48, 56], [25, 55]),
          (GOBLIN / "goblin_h36_idle_reduce.grid.json", 36, [64, 56], [28, 55]),
          (GOBLIN / "goblin_h36_idle_reduce_club.grid.json", 36, [64, 56], [28, 55])]


class ReduceTest(unittest.TestCase):
    def test_committed_raw_grids_are_the_recipe_output(self):
        for recipe_path, raw_path, height in CASES:
            with self.subTest(recipe=recipe_path.name):
                grid, info = reduce.reduce(reduce.load_recipe(recipe_path))
                self.assertEqual(reduce.dump_grid(grid), raw_path.read_text(encoding="utf-8"))
                report = pg.lint_grid(grid)
                self.assertEqual(report["frames"][0]["height"], height)
                self.assertTrue(report["contact_row_matches_pivot"])
                self.assertEqual(info["opaque_cells"], sum(c != "." for row in pg.composite_keys(grid, 0) for c in row))

    def test_reduction_is_hard_edged_and_inside_the_palette(self):
        recipe = reduce.load_recipe(CASES[1][0])
        grid, _ = reduce.reduce(recipe)
        keys = {p["key"] for p in reduce.load_palette(recipe["palette"])}
        for entry in grid["palette"]:
            self.assertIn(entry["key"], keys)
            self.assertTrue(entry["rgba"].endswith("ff"))

    def test_a_changed_source_is_refused(self):
        recipe = copy.deepcopy(reduce.load_recipe(CASES[1][0]))
        recipe["source_sha256"] = "0" * 64
        with self.assertRaises(ToolkitError):
            reduce.reduce(recipe)

    def test_downscale_variants_keep_the_height(self):
        base = reduce.load_recipe(CASES[1][0])
        for method in ("area", "nearest", "mode", "group"):
            with self.subTest(method=method):
                recipe = copy.deepcopy(base)
                recipe["downscale"] = method
                grid, _ = reduce.reduce(recipe)
                self.assertEqual(pg.lint_grid(grid)["frames"][0]["height"], 36)

    def test_bands_enlarge_the_head_and_keep_the_height(self):
        recipe = reduce.load_recipe(CASES[0][0])
        plain = copy.deepcopy(recipe)
        plain.pop("bands")
        banded, _ = reduce.reduce(recipe)
        literal, _ = reduce.reduce(plain)
        self.assertEqual(pg.lint_grid(banded)["frames"][0]["height"], 52)
        self.assertEqual(pg.lint_grid(literal)["frames"][0]["height"], 52)
        self.assertGreater(pg.lint_grid(banded)["frames"][0]["width"], pg.lint_grid(literal)["frames"][0]["width"])

    def test_cli_writes_the_grid(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "raw.grid.json"
            self.assertEqual(cli.main(["reduce", str(CASES[1][0]), "--out", str(out), "--preview", str(Path(tmp) / "p.png"),
                                       "--mask", str(Path(tmp) / "m.png")]), 0)
            self.assertEqual(out.read_text(encoding="utf-8"), CASES[1][1].read_text(encoding="utf-8"))
            self.assertEqual(Image.open(Path(tmp) / "p.png").size, (64 * 8, 56 * 8))


class FinalKeysTest(unittest.TestCase):
    def test_final_keys_pass_strict_lint_and_keep_the_frame_contract(self):
        for path, height, canvas, pivot in FINALS:
            with self.subTest(grid=path.name):
                grid = pg.load_grid(path)
                report = pg.lint_grid(grid)
                self.assertEqual((grid["canvas"], grid["pivot"]), (canvas, pivot))
                self.assertEqual(report["frames"][0]["height"], height)
                self.assertEqual(pg.lint_errors(report), [])
                self.assertEqual(pg.lint_problems(report), [])


class LookTest(unittest.TestCase):
    def test_look_sheet_with_a_plate_and_a_concept_crop(self):
        with tempfile.TemporaryDirectory() as tmp:
            plate = Path(tmp) / "plate.png"
            Image.new("RGB", (640, 360), (40, 50, 110)).save(plate)
            spec = {"format": look.FORMAT, "zoom": 4,
                    "columns": [{"id": "raw", "label": "raw", "grid": str(CASES[1][1]), "frame": 0, "flip": True},
                                {"id": "C", "label": "C", "grid": str(FINALS[1][0]), "frame": 0, "flip": True}],
                    "concept": {"image": "assets/concept/floor-01/enemies/floor01-enemy-lineup-approved.png",
                                "crop": [40, 180, 195, 300]},
                    "plates": [{"image": str(plate), "label": "flat", "floor_y": 287, "tint": [0.9, 0.9, 1.0],
                                "slots": {"raw": 100, "C": [160, 220]}, "view": [40, 280]}]}
            path = Path(tmp) / "look.json"
            path.write_text(json.dumps(spec), encoding="utf-8")
            both = look.build(json.loads(path.read_text(encoding="utf-8")))
            one = look.build(spec, columns=["C"], labels=["C"])
            self.assertGreater(both.width, 600)
            self.assertLess(one.width, both.width)
            # the sprite stands on the floor line of the plate: its sole row is no longer the flat wall colour
            self.assertEqual(cli.main(["look", str(path), "--out", str(Path(tmp) / "o.png"), "--columns", "C"]), 0)
            with self.assertRaises(ToolkitError):
                look.build(spec, columns=["nope"])


if __name__ == "__main__":
    unittest.main()
