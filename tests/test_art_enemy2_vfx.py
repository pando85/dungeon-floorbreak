"""ENEMY-2: the Copper Chopper's crash, smoke and dust frames (floor-01-remaining-enemies.md section 11.2, route C
execution). The authoring script reproduces the committed grids, manifests and .ase files, the ENEMY-D key lands unchanged
as crash frame 2, every frame uses only keys of the approved CHOP-01 palette, no pixel is isolated, nothing but sparks
crosses the wall face of the crash frames, and the frame sizes, tags and tick tables are the spec's."""
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import author_enemy2_vfx as vfx  # noqa: E402
import author_enemyd_keys as keys  # noqa: E402
import pixel_grid_to_ase as pg  # noqa: E402

SRC = ROOT / "assets/source/vfx/chopper"
CRASH = SRC / "chop_crash_vfx.grid.json"
SMALL = SRC / "chop_vfx_small.grid.json"
SPARKS = set("YwefD")


def load(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def rows(grid, frame):
    return grid["frames"][frame]["cels"]["main"]


def pixels(grid, frame):
    return {(x, y): c for y, row in enumerate(rows(grid, frame)) for x, c in enumerate(row) if c != "."}


class ChopperVfxTests(unittest.TestCase):
    def test_the_authoring_script_reproduces_the_committed_files(self):
        for stem, grid in ((vfx.CRASH_STEM, vfx.crash_grid()), (vfx.SMALL_STEM, vfx.small_grid())):
            path = SRC / f"{stem}.grid.json"
            self.assertEqual(json.dumps(grid, indent=1) + "\n", path.read_text(encoding="utf-8"), stem)
            manifest = ROOT / "assets/manifests" / f"{stem}.json"
            self.assertEqual(json.dumps(vfx.manifest(stem), indent=1) + "\n", manifest.read_text(encoding="utf-8"))
            self.assertEqual((SRC / f"{stem}.ase").read_bytes(), pg.grid_to_ase(pg.validate_grid(load(path))))

    def test_the_key_lands_unchanged_as_crash_frame_2(self):
        key = ["".join(c or "." for c in row) for row in keys.crash_vfx().px]
        self.assertEqual(rows(load(CRASH), 2), key)

    def test_sizes_tags_and_ticks_are_the_spec(self):
        crash, small = load(CRASH), load(SMALL)
        self.assertEqual((crash["canvas"], crash["pivot"], len(crash["frames"])), ([80, 64], [64, 63], 5))
        self.assertEqual((small["canvas"], small["pivot"], len(small["frames"])), ([32, 32], [16, 31], 10))
        self.assertEqual(vfx.CRASH_TICKS, [2, 4, 6, 8, 8])
        tags = {t["name"]: (t["from"], t["to"]) for t in small["tags"]}
        self.assertEqual(tags, {"exhaust_puff": (0, 2), "wheel_dust": (3, 5), "wreck_smoke": (6, 9)})
        self.assertEqual(vfx.SMALL_TICKS, [4, 4, 4, 4, 4, 4, 8, 8, 8, 8])

    def test_only_keys_of_the_approved_palette(self):
        approved = {e["key"]: e["rgba"] for e in load(ROOT / "assets/source/characters/goblin/chopper/chop_01.grid.json")["palette"]}
        for grid in (load(CRASH), load(SMALL)):
            for entry in grid["palette"]:
                self.assertEqual(approved.get(entry["key"]), entry["rgba"], entry["key"])

    def test_no_isolated_pixel_and_nothing_but_sparks_past_the_wall_face(self):
        for grid, name in ((load(CRASH), "crash"), (load(SMALL), "small")):
            for frame in range(len(grid["frames"])):
                px = pixels(grid, frame)
                for (x, y) in px:
                    near = any((x + dx, y + dy) in px for dx in (-1, 0, 1) for dy in (-1, 0, 1) if (dx, dy) != (0, 0))
                    self.assertTrue(near, f"{name} frame {frame}: isolated pixel at {(x, y)}")
        crash = load(CRASH)
        for frame in range(5):
            for (x, y), c in pixels(crash, frame).items():
                if x >= vfx.WALL_X:
                    self.assertIn(c, SPARKS, f"frame {frame}: {c} past the wall face at {(x, y)}")

    def test_the_small_cells_sit_on_the_contact_row_or_above_it(self):
        small = load(SMALL)
        for frame in range(10):
            ys = [y for (_, y) in pixels(small, frame)]
            self.assertTrue(ys and max(ys) <= 31, frame)

    def test_the_frames_follow_the_spec_poses(self):
        crash = load(CRASH)
        # Frame 0 is the spark star alone; frame 1 has no smoke column; frame 3's sparks are gone.
        smoke = set("zi")
        self.assertFalse(any(c in smoke for c in pixels(crash, 0).values()))
        self.assertFalse(any(c in smoke for c in pixels(crash, 1).values()))
        self.assertFalse(any(c in set("Yef") for c in pixels(crash, 3).values()))
        # Frame 4's dust sits on rows 56 to 63 only.
        self.assertTrue(all(y >= 56 for (_, y), c in pixels(crash, 4).items() if c in set("ut")))
        # The exhaust puff grows 5, 7, 9 px wide.
        small = load(SMALL)
        widths = []
        for frame in range(3):
            xs = [x for (x, _) in pixels(small, frame)]
            widths.append(max(xs) - min(xs) + 1)
        self.assertEqual(widths, [5, 7, 9])


if __name__ == "__main__":
    unittest.main()
