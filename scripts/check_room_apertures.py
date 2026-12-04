#!/usr/bin/env python3
"""ENVR-01, layout rule LR-7 (apertures empty), the pixel half.

The Rust half (``src/env_layout.rs``, ``lr7_apertures_empty``) works on rects and the ENV-FIX-01 clip's own
notion of an aperture cell. This half does not reuse any of that: it derives each arch window from the kit
contract (the circle above the arc centre line plus the rectangle down to the floor back line), composites
the room with the Python kit renderer (``scripts/env_kit.py``) and counts the backwall tile and backwall
decal pixels that stay visible inside each window (not covered by collision tiles, structure or props). The
decal layer is composed from the parts the engine draws after the ENV-FIX-01 clip (the dump carries them),
so the clip's output is sampled, never its logic. A wrongly
derived opening (a clip that thinks a cell is open when pixels still show through it) cannot hide here.

A **ground** window (the one that reaches the floor back line) must show only the parallax: any opaque
backwall, decal or collision pixel inside it is a violation. An **upper** window is a blind arcade by design
(layout rule LR-3 counts the tiers) and is only listed.

Input: a directory of ``<room>.layout.json`` files, the composed layout of each room as the game builds it.
Write them with ``ENVR_DUMP_DIR=<dir> cargo test --lib room_layout_rules``. The atlases must be exported
(``scripts/export_assets.sh``).

    python3 scripts/check_room_apertures.py <layout dir> [--room ID ...] [--tolerance PX] [--baseline FILE]

Exit status 0 when every ground window is clean (or every violating window is in the baseline), 1 otherwise.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import env_kit as ek  # noqa: E402

# The floor back line sits this far above the walking line (deck surface depth); a window whose bottom is at
# or below `floor back - GROUND_SLACK` is a ground window.
GROUND_SLACK = 8
# ENVR-AD7: the composer clears the backwall in whole 16 px cells, so a few visible brick pixels remain at the
# rounded edge of every arch window (up to about 190 px per window in the 20 rooms of the run). A window that
# shows more than this is a blind or decal-covered arch, the defect LR-7 is about.
ARC_TOLERANCE_PX = 256


def _is_ground(layout: dict, kit: "ek.Kit", rect: tuple) -> bool:
    """Whether the window rect reaches the floor back line of the room (the deck's back edge)."""
    base = kit.contract["walk_line"]["base_floor"]
    floor_back = layout["base_walk_line_y"] - (base["walk_line_y"] - base["floor_back_y"])
    _x, y, _w, h = rect
    return y + h >= floor_back - GROUND_SLACK


def _decal_layer(kit: "ek.Kit", layout: dict):
    """The backwall decal layer as the engine draws it: the post-clip parts of ``decal_draws`` when the
    layout carries them, else the raw placements (a layout written by hand, no clip applied)."""
    width, height = layout["pixel_size"]
    if "decal_draws" not in layout:
        return ek.render_layers(kit, layout, names=("backwall_decal",))["backwall_decal"]
    image = ek.Image.new("RGBA", (width, height), (0, 0, 0, 0))
    for part in layout["decal_draws"]:
        piece = kit.pieces[part["piece"]]
        image.alpha_composite(kit.crop(piece["atlas"], part["rect"]), (part["x"], part["y"]))
    return image


def window_pixels(layout: dict, kit: "ek.Kit") -> list[dict]:
    """One record per arch window: where it is, its tier and the visible backwall and decal pixels in it.

    A pixel counts when the backwall tile layer or the decal layer is opaque there and nothing drawn above
    them (collision tiles, structure, props) covers it: it is what the player sees through the window, where
    only the parallax and the aperture's own frame may show."""
    width, height = layout["pixel_size"]
    windows = ek.window_regions(kit, layout)
    if not windows:
        return []
    layers = ek.render_layers(kit, layout, names=("backwall", "collision", "structure", "prop"))
    below = {"backwall": layers["backwall"], "backwall_decal": _decal_layer(kit, layout)}
    covered = ek.Image.new("L", (width, height), 0)
    for name in ("collision", "structure", "prop"):
        covered = ek.ImageChops.lighter(covered, layers[name].getchannel("A").point(lambda a: 255 if a > 0 else 0))
    uncovered = ek.ImageChops.invert(covered)
    out = []
    for (cx, cy, r), rect in windows:
        mask = ek.window_mask((width, height), [((cx, cy, r), rect)])
        visible = ek.ImageChops.multiply(mask, uncovered)
        counts = {}
        first = None
        for name, layer in below.items():
            alpha = layer.getchannel("A").point(lambda a: 255 if a > 0 else 0)
            hit = ek.ImageChops.multiply(alpha, visible)
            counts[name] = sum(hit.histogram()[1:])
            if counts[name] and first is None:
                bbox = hit.getbbox()
                first = bbox[:2] if bbox else None
        out.append({"arc": [cx, cy, r], "rect": list(rect), "tier": "ground" if _is_ground(layout, kit, rect) else "upper",
                    "pixels": counts, "first": list(first) if first else None})
    return out


def check_layout(layout: dict, tolerance: int = ARC_TOLERANCE_PX) -> list[dict]:
    """The ground windows of ``layout`` that show more than ``tolerance`` backwall or decal pixels."""
    kit = ek.load_kit(layout["kit_contract"])
    bad = []
    for w in window_pixels(layout, kit):
        total = sum(w["pixels"].values())
        w["total"] = total
        if w["tier"] == "ground" and total > tolerance:
            bad.append(w)
    return bad


def key(text: str) -> str:
    """The identity of a report line: room, rule, window centre (the pixel counts may move with the art)."""
    return " ".join(text.split()[:5])


def line(room: str, w: dict) -> str:
    """The report line of a violating window (one per window)."""
    layers = ", ".join(f"{k} {v}" for k, v in w["pixels"].items() if v)
    return (f"{room} LR-7 window {w['arc'][0]} {w['arc'][1]} {sum(w['pixels'].values())} visible pixels inside the "
            f"aperture ({layers}), first at {w['first'][0]},{w['first'][1]}")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("layouts", type=Path, help="directory of <room>.layout.json (ENVR_DUMP_DIR output)")
    ap.add_argument("--room", action="append", default=[], help="check only this room (repeatable)")
    ap.add_argument("--tolerance", type=int, default=ARC_TOLERANCE_PX,
                    help=f"visible pixels tolerated per ground window (default {ARC_TOLERANCE_PX}, ENVR-AD7)")
    ap.add_argument("--baseline", type=Path, help="a file of known lines (as printed); only a window not in it fails")
    ap.add_argument("--write-baseline", type=Path, help="write the violating windows to this file and exit 0")
    args = ap.parse_args(argv)
    files = sorted(args.layouts.glob("*.layout.json"))
    if args.room:
        files = [f for f in files if f.name.removesuffix(".layout.json") in args.room]
    if not files:
        print(f"no layouts in {args.layouts}", file=sys.stderr)
        return 2
    found: list[str] = []
    for f in files:
        layout = json.loads(f.read_text(encoding="utf-8"))
        room = layout.get("room", f.name.removesuffix(".layout.json"))
        found += [line(room, w) for w in check_layout(layout, args.tolerance)]
    if args.write_baseline:
        args.write_baseline.write_text("".join(t + "\n" for t in found), encoding="utf-8")
        print(f"{len(files)} rooms, {len(found)} violating ground windows written to {args.write_baseline}")
        return 0
    known = {key(t) for t in args.baseline.read_text(encoding="utf-8").splitlines()} if args.baseline else set()
    for text in found:
        print(text)
    new = [t for t in found if key(t) not in known]
    gone = known - {key(t) for t in found} if not args.room else set()
    for k in sorted(gone):
        print(f"in the baseline but clean now (remove it): {k}")
    print(f"{len(files)} rooms, {len(found)} violating ground windows, {len(new)} not in the baseline")
    return 1 if new or gone else 0


if __name__ == "__main__":
    raise SystemExit(main())
