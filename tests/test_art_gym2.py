"""JUI2-DESIGN: the gym2 kit of the Juicer arena v2 (sources, contract, sizes, palette, states, determinism)."""
import json
import re
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import author_gym2 as gym2  # noqa: E402

PROPS = ROOT / "assets/source/props/floor01"
CONTRACT = ROOT / "assets/source/terrain/floor01/floor01_gym2_kit.json"
SIZES = {  # docs/02-art/floor-01-gym2-arena-art-spec.md section 2
    "gym2_jib": (128, 96), "gym2_catwalk": (96, 128), "gym2_gallery": (96, 48), "gym2_bag_rail": (176, 10),
    "gym2_hanger_rod": (6, 32), "gym2_locker_bank": (48, 64), "gym2_locker_bank_dented": (48, 64),
    "gym2_locker_bank_toppled": (64, 18), "gym2_tyre_stack": (40, 32), "gym2_tyres_scattered": (72, 24),
    "gym2_pallet_hung": (64, 48), "gym2_pallet_landed": (72, 24), "gym2_bench_broken": (48, 14),
    "gym2_bag_torn": (44, 14), "gym2_bag_chain_stub": (6, 24), "gym2_glass_floor": (96, 6),
    "gym2_bench_dust_0": (40, 12), "gym2_bench_dust_1": (40, 12), "gym2_bench_dust_2": (40, 12),
    "gym2_mirror_cracked": (96, 74), "gym2_mirror_shattered": (96, 74), "gym2_flex_mural": (128, 112),
    "gym2_track": (264, 48), "gym2_post": (8, 32), "gym2_roof_truss": (128, 80), "gym2_duct_run": (32, 24),
    "gym2_duct_elbow": (32, 32), "gym2_duct_drop": (24, 32), "gym2_mat_stack": (56, 20),
    "gym2_mats_fallen": (72, 14), "gym2_wall_louvre": (48, 32), "gym2_roof_truss_patched": (128, 80),
    "gym2_stanchion": (16, 32), "gym2_hang_chain": (8, 56), "gym2_sign_blank": (48, 24),
    "gym2_bench_upended": (18, 44),
}
# floor decor that must never be a stand-on surface (round 2: the landed pallet is no Carl step to the catwalk;
# the fallen mats and the parked benches are not surfaces)
NOT_SURFACES = ("gym2_pallet_landed", "gym2_mats_fallen", "gym2_bench_upended")
# floor-standing pieces: with the bottom on the walking line, the surface row sits at the sim height of the
# guide's section 5.2; wall-mounted decks (gallery, jib) are placed so their surface row lands on 144 and 208
FLOOR_SURFACES = {"gym2_catwalk": (24, 104), "gym2_locker_bank": (0, 64), "gym2_locker_bank_dented": (0, 64),
                  "gym2_tyre_stack": (0, 32), "gym2_locker_bank_toppled": (2, 16)}
WALL_SURFACES = {"gym2_gallery": 20, "gym2_jib": 0, "gym2_track": 20}
# the upper tier chain of the guide's section 5.4.1: every step that both heroes take is at most Carl's 80 px
CARL_STEP, UPPER_CHAIN = 80, (0, 64, 144, 224)

def load(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


class Gym2KitTest(unittest.TestCase):
    def test_sources_contract_and_manifests_are_deterministic(self):
        rects = {}
        for name, spec in gym2.ATLASES.items():
            grid, r = gym2.build(name)
            self.assertEqual(grid, load(PROPS / f"{spec['stem']}.grid.json"), name)
            self.assertTrue((PROPS / f"{spec['stem']}.ase").is_file(), name)
            rects[name] = {"rects": r, "canvas": grid["canvas"], "colours": len(grid["palette"])}
            self.assertEqual(gym2.manifest(name, grid["canvas"]), load(ROOT / f"assets/manifests/{name}.json"))
        self.assertEqual(gym2.contract(rects), load(CONTRACT))

    def test_native_sizes_and_colour_budget(self):
        kit = load(CONTRACT)
        self.assertEqual({p["id"]: tuple(p["rect"][2:]) for p in kit["pieces"]}, SIZES)
        for spec in gym2.ATLASES.values():
            self.assertLessEqual(len(load(PROPS / f"{spec['stem']}.grid.json")["palette"]), 63, spec["stem"])

    def test_palette_is_the_kit_palette_without_magenta(self):
        kit_colours = {c for ramp in gym2.RAMPS.values() for c in ramp}
        for spec in gym2.ATLASES.values():
            for p in load(PROPS / f"{spec['stem']}.grid.json")["palette"]:
                self.assertIn(p["rgba"][:7], kit_colours, f"{spec['stem']} {p['name']}")
                r, g, b = (int(p["rgba"][i:i + 2], 16) for i in (1, 3, 5))
                self.assertFalse(r > 150 and b > 120 and g < 0.6 * min(r, b), f"magenta {spec['stem']} {p}")

    def test_contract_shape_decor_only_and_neutral_ids(self):
        kit = load(CONTRACT)
        self.assertEqual(kit["kit_id"], "floor01_gym2")
        self.assertEqual(kit["extends"], "assets/source/terrain/floor01/floor01_gym_kit.json")
        self.assertEqual(kit["tiles"], [])
        self.assertNotIn("juicer", json.dumps(kit).lower())
        for p in kit["pieces"]:
            self.assertIs(p["collidable"], False, p["id"])
            self.assertTrue(p["id"].startswith("gym2_"), p["id"])
            self.assertNotIn("lights", p, p["id"])

    def test_state_groups_name_existing_pieces(self):
        kit = load(CONTRACT)
        ids = {p["id"] for p in kit["pieces"]}
        groups = kit["state_groups"]
        self.assertEqual(groups["gym2_locker"]["states"], ["intact", "dented", "toppled"])
        self.assertEqual(groups["gym2_mirror"]["states"], ["intact", "cracked", "shattered"])
        for p in kit["pieces"]:
            if "state_of" in p:
                self.assertIn(p["state_of"]["state"], groups[p["state_of"]["group"]]["states"], p["id"])
        self.assertEqual(groups["gym2_mats"]["states"], ["stacked", "fallen"])
        self.assertEqual(groups["gym2_bench"]["states"], ["parked", "intact", "broken"])
        self.assertNotIn("gym2_vent", groups)
        for pid in ("gym2_locker_bank", "gym2_locker_bank_dented", "gym2_locker_bank_toppled",
                    "gym2_tyre_stack", "gym2_tyres_scattered", "gym2_pallet_hung", "gym2_pallet_landed",
                    "gym2_mat_stack", "gym2_mats_fallen", "gym2_bench_upended"):
            self.assertIn(pid, ids)

    def test_upper_tier_chain_fits_carls_jump(self):
        steps = [b - a for a, b in zip(UPPER_CHAIN, UPPER_CHAIN[1:])]
        self.assertTrue(all(0 < s <= CARL_STEP for s in steps), steps)

    def test_mockup_rest_views_have_no_void(self):
        if not (ROOT / "generated/art/floor01_gym2_upper.png").is_file():
            self.skipTest("atlases not exported (bash scripts/export_assets.sh)")
        import env_kit as ek
        import make_jui2_mockup as mock
        lay = mock.layout(ek.load_kit(ROOT / mock.CONTRACT))
        for name, empty, roof in mock.void_report(lay, mock.VIEWS):
            self.assertEqual((empty, roof), (0, 0), name)

    def test_surface_rows_match_the_sim_heights(self):
        kit = {p["id"]: p for p in load(CONTRACT)["pieces"]}
        for pid, (row, height) in FLOOR_SURFACES.items():
            self.assertEqual(kit[pid]["surface_row"], row, pid)
            self.assertEqual(kit[pid]["rect"][3] - row, height, pid)
        for pid, row in WALL_SURFACES.items():
            self.assertEqual(kit[pid]["surface_row"], row, pid)
        for pid in NOT_SURFACES:
            self.assertNotIn("surface_row", kit[pid], pid)

    def test_no_isolated_pixels(self):
        for spec in gym2.ATLASES.values():
            out = subprocess.run([sys.executable, str(ROOT / "scripts/pixel_grid_to_ase.py"), "lint",
                                  str(PROPS / f"{spec['stem']}.grid.json")], cwd=ROOT, capture_output=True,
                                 text=True)
            m = re.search(r"isolated pixels per frame: \[([0-9, ]*)\]", out.stdout)
            self.assertIsNotNone(m, out.stdout + out.stderr)
            self.assertEqual([int(v) for v in m.group(1).split(",")], [0], spec["stem"])

    def test_contract_validates_against_the_exported_atlases(self):
        if not (ROOT / "generated/art/floor01_gym2_wall.png").is_file():
            self.skipTest("atlases not exported (bash scripts/export_assets.sh)")
        out = subprocess.run([sys.executable, str(ROOT / "scripts/env_kit.py"), "validate", "--contract",
                              str(CONTRACT.relative_to(ROOT))], cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(out.returncode, 0, out.stderr)


if __name__ == "__main__":
    unittest.main()
