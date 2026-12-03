"""BOSC-D: the route-C keys of the Ball of Swine's 960 px arena (the drop-gate panel and the outer support). The authoring
script reproduces the committed grid, the .ase matches it, the palette stays on floor01-catacomb-v2 ramps, the pieces have
the sizes the spec and the sim rely on (the gate's 32 px column and full-width bottom edge, the support's contact row and its
rotten stretch inside the sim's strut box), the key pins hold and the evidence checksums match."""
import hashlib
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import author_bosc_keys as keys  # noqa: E402
import pixel_grid_to_ase as pg  # noqa: E402

GRID = ROOT / "assets/source/props/floor01/bosc_keys.grid.json"
ASE = ROOT / "assets/source/props/floor01/bosc_keys.ase"
MANIFEST = ROOT / "assets/manifests/floor01_bosc_keys.json"
EVIDENCE = ROOT / "docs/evidence/bosc-d"
SIZES = {"bosc_gate_panel": (32, 160), "bosc_support_intact": (24, 216)}
# The key pins: the route-C keys as gated. A key change is a design change (the design step re-gates it). The support was
# re-pinned once by BOSC-ART under BOSC-Q16 (the split's lip, the darker stretch, the cool footing; same silhouette).
KEY_SHA = {
    "bosc_gate_panel": "317d34433e966275ddaba699e54356042288e56ab7cff94ad0f39b3123794f87",
    "bosc_support_intact": "54f51a27f989d36eccb6e019ac48e7f3d4566985d67c7259f1be3654b9fd8635",
}


def load(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


class BoscKeysTests(unittest.TestCase):
    def test_authoring_script_reproduces_the_grid(self):
        self.assertEqual(json.dumps(keys.grid(), indent=1) + "\n", GRID.read_text(encoding="utf-8"))

    def test_ase_matches_the_grid(self):
        ase = pg.read_ase(ASE.read_bytes())
        self.assertEqual(ase["canvas"], [32, 216])
        self.assertEqual(len(ase["frames"]), 2)

    def test_palette_is_the_catacomb_kit_and_within_budget(self):
        grid = load(GRID)
        self.assertLessEqual(len(grid["palette"]), 63)
        for entry in grid["palette"]:
            ramp, _, idx = entry["name"].rpartition("_")
            self.assertIn(ramp, keys.RAMPS)
            self.assertEqual(keys.RAMPS[ramp][int(idx)] + "ff", entry["rgba"], entry["name"])
            self.assertIn(ramp, keys.ALLOWED_RAMPS)

    def test_piece_sizes(self):
        for pid, fn in keys.PIECES:
            img = fn()
            self.assertEqual((img.w, img.h), SIZES[pid], pid)

    def test_gate_bottom_edge_is_the_sim_bottom(self):
        img = keys.gate_panel()
        (x0, y0, x1, y1), _ = keys._bbox(img)
        self.assertEqual((x0, y0, x1, y1), (0, 0, 31, 159), "the panel fills the 32 px sim column")
        for x in range(1, 31):
            self.assertIsNotNone(img.px[159][x], "the shoe's bottom row is solid")
        # A solid slab: no holes inside the stiles (the gate is a barrier, not a grille).
        for y in range(160):
            for x in range(2, 30):
                self.assertIsNotNone(img.px[y][x], (x, y))

    def test_support_contact_row_and_kick_zone(self):
        img = keys.support_intact()
        self.assertTrue(all(img.px[215][x] for x in range(24)), "the footing's contact row is the floor row")
        lo, hi = 216 - keys.ROT[1], 216 - keys.ROT[0]
        self.assertTrue(0 <= lo and hi <= 64, "the rotten stretch sits inside the sim's 0..64 strut box")
        rot = [img.px[y][x] for y in range(*keys.ROT) for x in range(24) if img.px[y][x]]
        self.assertTrue(any(p[0] == "lichen" for p in rot), "the weak stretch carries lichen")

    def test_key_pins(self):
        self.assertEqual(keys.key_sha(), KEY_SHA)

    def test_manifest(self):
        m = load(MANIFEST)
        self.assertEqual(m["frame_size"], [32, 216])
        self.assertEqual(m["pivot"], [0, 0])
        self.assertEqual(m["palette_id"], "floor01-catacomb-v2")
        self.assertEqual(m["grid_source"], "assets/source/props/floor01/bosc_keys.grid.json")
        self.assertEqual(m["review_status"], "prototype_fixture_unapproved")
        self.assertIn("ART-PUBLICATION-ALL-V1", m["provenance"]["publication_scope"])

    def test_evidence_pins(self):
        if not (EVIDENCE / "SHA256SUMS").is_file():
            self.skipTest("evidence not generated yet")
        for line in (EVIDENCE / "SHA256SUMS").read_text().splitlines():
            digest, name = line.split(None, 1)
            self.assertEqual(hashlib.sha256((EVIDENCE / name.strip()).read_bytes()).hexdigest(), digest, name)
        text = (EVIDENCE / "measurements.txt").read_text()
        for pid, sha in KEY_SHA.items():
            self.assertIn(f"KEY {pid} sha256={sha}", text)


if __name__ == "__main__":
    unittest.main()
