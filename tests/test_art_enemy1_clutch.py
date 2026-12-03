"""ENEMY-1: the egg clutch's eight runtime frames (floor-01-remaining-enemies.md section 11.1, route C execution). The
authoring script reproduces the committed grid, manifest and .ase, the three ENEMY-D keys land unchanged as frames 0, 4 and 7,
every frame uses only keys of the approved palette, keeps its contact row on the floor, stays under the jab band, has no
isolated pixel, frames 1 to 3 and 5 keep the 42 px width and frame 6 is at most 20 px tall."""
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import author_enemy1_clutch as clutch  # noqa: E402
import author_enemyd_keys as keys  # noqa: E402
import pixel_grid_to_ase as pg  # noqa: E402

GRID = ROOT / "assets/source/props/floor01/egg_clutch.grid.json"
ASE = ROOT / "assets/source/props/floor01/egg_clutch.ase"
MANIFEST = ROOT / "assets/manifests/floor01_egg_clutch.json"
JAB_BAND_BOTTOM = 29
FLOOR_ROW = 31


def load(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def rows(frame):
    return load(GRID)["frames"][frame]["cels"]["main"]


def bbox(frame):
    r = rows(frame)
    ys = [y for y, row in enumerate(r) if any(c != "." for c in row)]
    xs = [x for row in r for x, c in enumerate(row) if c != "."]
    return min(xs), min(ys), max(xs), max(ys)


class EggClutchFrameTests(unittest.TestCase):
    def test_the_authoring_script_reproduces_the_committed_files(self):
        self.assertEqual(json.dumps(clutch.grid(), indent=1) + "\n", GRID.read_text(encoding="utf-8"))
        self.assertEqual(json.dumps(clutch.manifest(), indent=1) + "\n", MANIFEST.read_text(encoding="utf-8"))
        self.assertEqual(ASE.read_bytes(), pg.grid_to_ase(pg.validate_grid(load(GRID))))

    def test_the_three_keys_land_unchanged_as_frames_0_4_and_7(self):
        for frame, key in ((0, keys.clutch_intact()), (4, keys.clutch_damaged()), (7, keys.clutch_broken())):
            self.assertEqual(rows(frame), ["".join(c or "." for c in row) for row in key.px], frame)

    def test_eight_frames_with_the_spec_tags_and_ticks(self):
        grid = load(GRID)
        self.assertEqual(len(grid["frames"]), 8)
        self.assertEqual(grid["canvas"], [48, 32])
        self.assertEqual(grid["pivot"], [24, 31])
        tags = {t["name"]: (t["from"], t["to"]) for t in grid["tags"]}
        self.assertEqual(tags, {"intact": (0, 0), "intact_hit": (1, 1), "spawn": (2, 3), "damaged": (4, 4),
                                "damaged_hit": (5, 5), "break": (6, 6), "broken": (7, 7)})
        self.assertEqual(clutch.TICKS, [0, 4, 6, 6, 0, 4, 6, 0])

    def test_only_keys_of_the_approved_palette(self):
        approved = {e["key"]: e["rgba"] for rel in ("assets/source/characters/scatterer/scat-01.grid.json",
                                                     "assets/source/characters/scatterer/brood/brood-01.grid.json")
                    for e in load(ROOT / rel)["palette"]}
        grid = load(GRID)
        for entry in grid["palette"]:
            self.assertEqual(approved.get(entry["key"]), entry["rgba"], entry["key"])
        used = {c for f in grid["frames"] for row in f["cels"]["main"] for c in row if c != "."}
        self.assertLessEqual(used, set(approved))

    def test_contact_row_jab_clearance_and_width(self):
        for frame in range(8):
            x0, y0, x1, y1 = bbox(frame)
            self.assertEqual(y1, FLOOR_ROW, f"frame {frame}: the contact row is on the floor")
            self.assertGreaterEqual(y0, 5, f"frame {frame}: nothing above row 5 (27 px)")
            self.assertLess(FLOOR_ROW - y0 + 1, JAB_BAND_BOTTOM, f"frame {frame}: under the jab band")
        for frame in (0, 1, 2, 3, 4, 5, 6):
            x0, _, x1, _ = bbox(frame)
            self.assertEqual(x1 - x0 + 1, 42, f"frame {frame}: the 42 px width")
        _, y0, _, y1 = bbox(6)
        self.assertLessEqual(y1 - y0 + 1, 20, "the break frame is at most 20 px tall")
        _, y0, _, y1 = bbox(7)
        self.assertEqual(y1 - y0 + 1, 12, "the broken key is 12 px")

    def test_no_isolated_pixel(self):
        for frame in range(8):
            r = rows(frame)
            for y, row in enumerate(r):
                for x, c in enumerate(row):
                    if c == ".":
                        continue
                    near = sum(1 for dy in (-1, 0, 1) for dx in (-1, 0, 1) if (dx or dy)
                               and 0 <= y + dy < 32 and 0 <= x + dx < 48 and r[y + dy][x + dx] != ".")
                    self.assertGreater(near, 0, f"frame {frame} pixel ({x}, {y}) is isolated")

    def test_the_hit_frames_lose_the_sheen_and_the_break_has_none(self):
        for frame in (1, 5, 6):
            self.assertFalse(any("h" in row for row in rows(frame)), f"frame {frame}: no sheen")
        self.assertTrue(any("h" in row for row in rows(0)), "the intact key has its sheen")

    def test_the_manifest_is_unapproved_fixture_with_provenance(self):
        m = load(MANIFEST)
        self.assertEqual(m["review_status"], "prototype_fixture_unapproved")
        self.assertEqual(m["frame_size"], [48, 32])
        self.assertEqual(m["pivot"], [24, 31])
        self.assertIn("ART-PUBLICATION-ALL-V1", m["provenance"]["publication_scope"])
        self.assertIn("Claude Opus", m["owner"])
        self.assertIn("Claude Sonnet", m["owner"])


if __name__ == "__main__":
    unittest.main()
