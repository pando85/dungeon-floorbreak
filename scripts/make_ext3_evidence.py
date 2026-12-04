#!/usr/bin/env python3
"""EXT-3: compose the sponsor GIF from real Bevy captures.

  make_ext3_evidence.py CAMP_FRAMES NEXT_FRAMES OUT.gif

CAMP_FRAMES: the `frame_NNNN_*.png` sequence of `rest_camp` started from a carry in which Carl crossed
`n1_noticed` (the delivery lands 60 ticks after the entry and its two-line System notice stays 240 ticks).
NEXT_FRAMES: the first seconds of `trog_run` started from the carry the rest room handed on (the supply is
live for that room). Each frame gets a one-line caption. Needs Pillow."""
from __future__ import annotations

import argparse
from pathlib import Path

from PIL import Image, ImageDraw

LABEL_H = 20
MAX_GIF_BYTES = 3_670_016


def frames(folder: Path) -> list[Image.Image]:
    return [Image.open(p).convert("RGB") for p in sorted(folder.glob("frame_*.png"))]


def captioned(im: Image.Image, text: str) -> Image.Image:
    out = Image.new("RGB", (im.width, im.height + LABEL_H), (16, 16, 20))
    out.paste(im, (0, LABEL_H))
    ImageDraw.Draw(out).text((6, 5), text, fill=(240, 240, 240))
    return out


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("camp", type=Path)
    ap.add_argument("nxt", type=Path)
    ap.add_argument("out", type=Path)
    args = ap.parse_args()
    camp, nxt = frames(args.camp), frames(args.nxt)
    if not camp or not nxt:
        raise SystemExit("no frames")
    seq = [captioned(f, "REST CAMP: THE SPONSOR'S GRANT LANDS (60 TICKS IN)") for f in camp]
    seq += [captioned(f, "NEXT ROOM: THE SUPPLY IS LIVE FOR THIS ROOM ONLY") for f in nxt]
    size = None
    for step in (1, 2, 3):
        pick = seq[::step]
        pick[0].save(args.out, save_all=True, append_images=pick[1:], duration=120, loop=0, optimize=True)
        size = args.out.stat().st_size
        if size <= MAX_GIF_BYTES:
            break
    print(f"EXT3_GIF frames={len(pick)} bytes={size}")


if __name__ == "__main__":
    main()
