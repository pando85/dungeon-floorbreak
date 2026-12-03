"""ENEMY-D: the route-C keys of the Floor 1 remaining enemies (the egg clutch intact, damaged and broken, and the Copper
Chopper's crash burst at its peak). The authoring script reproduces the committed grids, the .ase files match them, the
colours are keys of the approved SCAT-01/BROOD-01 and CHOP-01 palettes, the sizes and pivots are the spec's, the clutch stays
under the jab band with its contact row on the floor, the broken key is low and dull, the VFX crosses the wall face only
with sparks, the key pins hold and the evidence checksums match."""
import hashlib
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import author_enemyd_keys as keys  # noqa: E402
import pixel_grid_to_ase as pg  # noqa: E402

CLUTCH_GRID = ROOT / "assets/source/props/floor01/egg_clutch_keys.grid.json"
CLUTCH_ASE = ROOT / "assets/source/props/floor01/egg_clutch_keys.ase"
VFX_GRID = ROOT / "assets/source/vfx/chopper/chop_crash_vfx_key.grid.json"
VFX_ASE = ROOT / "assets/source/vfx/chopper/chop_crash_vfx_key.ase"
CLUTCH_MANIFEST = ROOT / "assets/manifests/floor01_egg_clutch_keys.json"
VFX_MANIFEST = ROOT / "assets/manifests/chop_crash_vfx_key.json"
EVIDENCE = ROOT / "docs/evidence/enemy-d"
# The approved palettes the keys may use (the committed grid sources of the enemies they belong to).
CLUTCH_PALETTE_SOURCES = ["assets/source/characters/scatterer/scat-01.grid.json",
                          "assets/source/characters/scatterer/brood/brood-01.grid.json"]
VFX_PALETTE_SOURCES = ["assets/source/characters/goblin/chopper/chop_01.grid.json"]
JAB_BAND_BOTTOM = 29  # px over the feet (src/combat.rs CARL_JAB)
# The key pins: the route-C keys as gated. A key change is a design change (the design step re-gates it).
KEY_SHA = {
    "egg_clutch_intact": "fa51fb9b43ffae46c9a67d101197f132cd7e92d0e7bd18244517b4e0f234337f",
    "egg_clutch_damaged": "5a1054615e0e60be795bddd8ebc9c91f48eee568954a52014d1f27b42db63558",
    "egg_clutch_broken": "9125ea3c998d9d9b61082408ab55b226e6e001392721135f200678457e4f4483",
    "chop_crash_burst_peak": "31dbc18a9c162718b98ed8215e08c5dc6b100bae9824cf7fca01020cb98af6b8",
}


def load(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def approved(sources):
    out = {}
    for rel in sources:
        for e in load(ROOT / rel)["palette"]:
            out[e["key"]] = e["rgba"]
    return out


def height(img, pivot_y):
    top = min(y for y in range(img.h) for x in range(img.w) if img.px[y][x])
    return pivot_y - top + 1


class EnemydKeysTests(unittest.TestCase):
    def test_authoring_script_reproduces_the_grids(self):
        self.assertEqual(json.dumps(keys.clutch_grid(), indent=1) + "\n", CLUTCH_GRID.read_text(encoding="utf-8"))
        self.assertEqual(json.dumps(keys.vfx_grid(), indent=1) + "\n", VFX_GRID.read_text(encoding="utf-8"))

    def test_ase_matches_the_grids(self):
        for ase_path, canvas, frames in ((CLUTCH_ASE, [48, 32], 3), (VFX_ASE, [80, 64], 1)):
            ase = pg.read_ase(ase_path.read_bytes())
            self.assertEqual(ase["canvas"], canvas, ase_path.name)
            self.assertEqual(len(ase["frames"]), frames, ase_path.name)

    def test_palettes_are_the_approved_floor01_ones(self):
        for grid_path, sources in ((CLUTCH_GRID, CLUTCH_PALETTE_SOURCES), (VFX_GRID, VFX_PALETTE_SOURCES)):
            allowed = approved(sources)
            for e in load(grid_path)["palette"]:
                self.assertIn(e["key"], allowed, (grid_path.name, e["key"]))
                self.assertEqual(e["rgba"], allowed[e["key"]], (grid_path.name, e["key"]))

    def test_sizes_and_pivots(self):
        for pid, fn in keys.CLUTCH_PIECES:
            img = fn()
            self.assertEqual((img.w, img.h), (48, 32), pid)
        v = keys.crash_vfx()
        self.assertEqual((v.w, v.h), (80, 64))
        self.assertEqual(load(CLUTCH_GRID)["pivot"], [24, 31])
        self.assertEqual(load(VFX_GRID)["pivot"], [64, 63])

    def test_clutch_stays_under_the_jab_band_and_sits_on_the_floor(self):
        for pid, fn in keys.CLUTCH_PIECES:
            img = fn()
            self.assertLess(height(img, 31), JAB_BAND_BOTTOM, pid)
            self.assertEqual(sum(1 for x in range(img.w) if img.px[31][x]), 42, f"{pid} contact row")
        self.assertEqual(height(keys.clutch_intact(), 31), 27)

    def test_broken_is_low_and_dull(self):
        img = keys.clutch_broken()
        self.assertLessEqual(height(img, 31), 12)
        self.assertFalse(any(k in ("h", "H") for row in img.px for k in row), "no sheen on the broken shells")

    def test_damaged_differs_from_intact_by_a_cavity(self):
        intact, damaged = keys.clutch_intact(), keys.clutch_damaged()
        self.assertNotEqual(intact.px, damaged.px)
        cavity = {k for row in damaged.px for k in row if k} - {k for row in intact.px for k in row if k}
        self.assertTrue(cavity, "the damaged key shows the split capsule's cavity colours")

    def test_crash_vfx_crosses_the_wall_face_with_sparks_only(self):
        v = keys.crash_vfx()
        past = [v.px[y][x] for y in range(v.h) for x in range(64, v.w) if v.px[y][x]]
        self.assertTrue(past, "the spark fan reaches past the wall face")
        self.assertLessEqual(set(past), {"Y", "e", "f", "w", "K", "D"}, "only spark colours past the wall face")
        self.assertFalse(any(v.px[0]), "nothing on the canvas top row")

    def test_key_pins(self):
        self.assertEqual(keys.key_sha(), KEY_SHA)

    def test_manifests(self):
        for path, mid, size, pivot, palette, grid in (
                (CLUTCH_MANIFEST, "floor01_egg_clutch_keys_v1", [48, 32], [24, 31], "scatterer-floor01-v1",
                 "assets/source/props/floor01/egg_clutch_keys.grid.json"),
                (VFX_MANIFEST, "chop_crash_vfx_key_v1", [80, 64], [64, 63], "chop-floor01-v0",
                 "assets/source/vfx/chopper/chop_crash_vfx_key.grid.json")):
            m = load(path)
            self.assertEqual(m["id"], mid)
            self.assertEqual(m["frame_size"], size)
            self.assertEqual(m["pivot"], pivot)
            self.assertEqual(m["palette_id"], palette)
            self.assertEqual(m["grid_source"], grid)
            self.assertEqual(m["review_status"], "prototype_fixture_unapproved")
            self.assertIn("ART-PUBLICATION-ALL-V1", m["provenance"]["publication_scope"])
            self.assertIn("Claude Opus", m["provenance"]["generator"])
            self.assertEqual(m, keys.manifests()[path.name])

    def test_evidence_pins(self):
        if not (EVIDENCE / "SHA256SUMS").is_file():
            self.skipTest("evidence not generated yet")
        names = []
        for line in (EVIDENCE / "SHA256SUMS").read_text().splitlines():
            digest, name = line.split(None, 1)
            names.append(name.strip())
            self.assertEqual(hashlib.sha256((EVIDENCE / name.strip()).read_bytes()).hexdigest(), digest, name)
        self.assertIn("README.md", names)
        text = (EVIDENCE / "measurements.txt").read_text()
        for pid, sha in KEY_SHA.items():
            self.assertIn(f"KEY {pid} sha256={sha}", text)


if __name__ == "__main__":
    unittest.main()
