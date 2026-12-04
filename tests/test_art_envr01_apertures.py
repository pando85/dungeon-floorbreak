"""ENVR-01, rule LR-7 (apertures empty), the pixel half: `scripts/check_room_apertures.py`.

The unit tests plant a violation in the committed ENV-01 sample corridor (a clean layout with arch windows) and
prove the script finds it; the room test runs the script over the composed layout of the 20 rooms of the run
from the dump in `ENVR_LAYOUT_DIR` or `generated/envr01/layouts`; without one it writes the dump itself
(`ENVR_DUMP_DIR=<dir> cargo test --lib room_layout_rules`) and skips only when there is no Rust toolchain. It compares with `docs/evidence/envr-01/baseline_apertures.txt`.
"""
from __future__ import annotations

import copy
import io
import json
import os
import shutil
import subprocess
import sys
import unittest
from contextlib import redirect_stdout
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import check_room_apertures as cra  # noqa: E402
import env_kit as ek  # noqa: E402

CONTRACT = "assets/source/terrain/floor01/floor01_catacomb_kit.json"
SAMPLE = "assets/levels/floor01/corridor_abc_sample.json"
BASELINE = ROOT / "docs/evidence/envr-01/baseline_apertures.txt"
EXPORTED = (ROOT / "generated/art/floor01_terrain.png").is_file()


def sample() -> dict:
    layout = copy.deepcopy(ek.load_json(SAMPLE))
    layout["kit_contract"] = CONTRACT
    return layout


@unittest.skipUnless(EXPORTED, "run bash scripts/export_assets.sh first")
class ApertureScriptTests(unittest.TestCase):
    def test_the_clean_sample_corridor_has_no_visible_pixel_in_any_window(self) -> None:
        layout = sample()
        kit = ek.load_kit(CONTRACT)
        windows = cra.window_pixels(layout, kit)
        self.assertGreaterEqual(len(windows), 2, "the sample has arch windows to look through")
        for w in windows:
            self.assertEqual(sum(w["pixels"].values()), 0, w)
        self.assertEqual(cra.check_layout(layout, tolerance=0), [])

    def test_a_decal_painted_inside_a_window_is_found(self) -> None:
        layout = sample()
        kit = ek.load_kit(CONTRACT)
        (cx, cy, _r), _rect = ek.window_regions(kit, layout)[0]
        layout["piece_layers"]["backwall_decal"].append({"piece": "grime_a", "x": (cx // 16) * 16, "y": (cy // 16) * 16})
        bad = cra.check_layout(layout, tolerance=0)
        self.assertEqual(len(bad), 1)
        self.assertGreater(bad[0]["pixels"]["backwall_decal"], 0)

    def test_the_post_clip_decal_parts_are_what_is_sampled(self) -> None:
        # The placement sits in the window but the engine's clip removed it: the draws are empty, so no pixel.
        layout = sample()
        kit = ek.load_kit(CONTRACT)
        (cx, cy, _r), _rect = ek.window_regions(kit, layout)[0]
        layout["piece_layers"]["backwall_decal"].append({"piece": "grime_a", "x": (cx // 16) * 16, "y": (cy // 16) * 16})
        layout["decal_draws"] = []
        self.assertEqual(cra.check_layout(layout, tolerance=0), [])
        # A part the clip left behind inside the window is found even though the placement list is silent.
        clean = sample()
        piece = kit.pieces["grime_a"]
        clean["decal_draws"] = [{"piece": "grime_a", "x": (cx // 16) * 16, "y": (cy // 16) * 16, "rect": piece["rect"]}]
        self.assertEqual(len(cra.check_layout(clean, tolerance=0)), 1)

    def test_a_backwall_tile_left_in_a_ground_window_is_found(self) -> None:
        layout = sample()
        kit = ek.load_kit(CONTRACT)
        windows = ek.window_regions(kit, layout)
        (cx, cy, _r), (rx, ry, rw, rh) = windows[0]
        # A brick in the middle of the window, then the same brick where a structure piece covers it.
        col, row = (rx + rw // 2) // 16, (ry + rh // 2) // 16
        brick = next(t for row_ in layout["tile_layers"]["backwall"] for t in row_ if t)
        layout["tile_layers"]["backwall"][row][col] = brick
        bad = cra.check_layout(layout, tolerance=0)
        self.assertEqual(len(bad), 1)
        self.assertGreater(bad[0]["pixels"]["backwall"], 0)
        # The tolerance of ENVR-AD7 absorbs arc-edge rounding (a single brick is exactly 256 px), not a wall.
        self.assertEqual(cra.check_layout(layout, tolerance=cra.ARC_TOLERANCE_PX), [])
        for k in range(3):
            layout["tile_layers"]["backwall"][row][col + 1 + k] = brick
        self.assertEqual(len(cra.check_layout(layout, tolerance=cra.ARC_TOLERANCE_PX)), 1)

    def test_an_upper_window_is_listed_not_flagged(self) -> None:
        layout = sample()
        kit = ek.load_kit(CONTRACT)
        for w in cra.window_pixels(layout, kit):
            self.assertIn(w["tier"], ("ground", "upper"))

    def test_the_report_line_is_keyed_by_room_and_window(self) -> None:
        w = {"arc": [664, 438, 96], "pixels": {"backwall": 5, "backwall_decal": 0}, "first": [1, 2]}
        text = cra.line("mastery", w)
        self.assertEqual(cra.key(text), "mastery LR-7 window 664 438")


def layout_dir() -> Path | None:
    raw = os.environ.get("ENVR_LAYOUT_DIR")
    path = Path(raw) if raw else ROOT / "generated/envr01/layouts"
    return path if path.is_dir() and any(path.glob("*.layout.json")) else None


def dump_layouts() -> tuple[Path | None, str]:
    """The composed layouts of the 20 rooms: an existing dump, else the one the Rust test writes
    (`ENVR_DUMP_DIR=<dir> cargo test --lib room_layout_rules`). Returns (directory, why not) ; the only
    reason to give up is a missing Rust toolchain."""
    found = layout_dir()
    if found:
        return found, ""
    if shutil.which("cargo") is None:
        return None, "no layout dump and no Rust toolchain (cargo) to write one: run `bash scripts/check_room_layout.sh`"
    target = ROOT / "generated/envr01/layouts"
    env = dict(os.environ, ENVR_DUMP_DIR=str(target), FLOORBREAK_AUDIO="off", FLOORBREAK_SAVE="off")
    env.pop("DISPLAY", None)
    env.pop("WAYLAND_DISPLAY", None)
    done = subprocess.run(["cargo", "test", "--lib", "room_layout_rules"], cwd=ROOT, env=env, capture_output=True,
                          text=True, timeout=1800)
    if done.returncode != 0:
        raise RuntimeError("the Rust room layout test failed:\n" + done.stdout[-3000:] + done.stderr[-3000:])
    return layout_dir(), "the Rust test wrote no layouts"


@unittest.skipUnless(EXPORTED, "run bash scripts/export_assets.sh first")
class MainRoomsTests(unittest.TestCase):
    def test_the_20_rooms_of_the_run_match_the_aperture_baseline(self) -> None:
        directory, why = dump_layouts()
        if directory is None:
            self.skipTest(why)
        out = io.StringIO()
        with redirect_stdout(out):
            code = cra.main([str(directory), "--baseline", str(BASELINE)])
        self.assertEqual(code, 0, out.getvalue())
        self.assertIn("20 rooms", out.getvalue())


if __name__ == "__main__":
    unittest.main()
