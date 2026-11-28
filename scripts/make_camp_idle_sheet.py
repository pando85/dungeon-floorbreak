#!/usr/bin/env python3
"""CAMP-IDLE-01: the 4x contact sheet of the four camp figures, rest (left) and breath (right).

Both frames are drawn on the breath canvas (one row of headroom), so the 1 px lift reads directly. Usage: make_camp_idle_sheet.py OUT.png
"""
from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import author_camp01 as camp  # noqa: E402

SCALE = 4


def rgba(img, dy: int) -> Image.Image:
    """The piece on a canvas one row taller, `dy` rows down (the rest frame sits at 1, the breath frame at 0)."""
    out = Image.new("RGBA", (img.w, max(img.h, 1) + (1 if dy else 0)), (0, 0, 0, 0))
    out.alpha_composite(camp.to_image(img), (0, dy))
    return out


def main(out: Path) -> None:
    pieces = camp.all_pieces()
    pad, gap = 12, 16
    cells = []
    for fig in camp.FIGURES:
        rest, breath = pieces[fig], pieces[fig + camp.BREATH_SUFFIX]
        cells.append((rgba(rest, 1), rgba(breath, 0)))
    w = sum(c[0].width * 2 * SCALE + gap * 3 for c in cells) + pad * 2
    h = max(c[0].height for c in cells) * SCALE + pad * 2
    sheet = Image.new("RGBA", (w, h), (58, 56, 62, 255))
    x = pad
    for rest, breath in cells:
        for im in (rest, breath):
            big = im.resize((im.width * SCALE, im.height * SCALE), Image.NEAREST)
            sheet.alpha_composite(big, (x, h - pad - big.height))
            x += big.width + gap
        x += gap
    sheet.convert("RGB").save(out)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
