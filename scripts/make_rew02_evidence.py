#!/usr/bin/env python3
"""REW-02: compose the A/B evidence GIF of the momentum kick from two real Bevy captures.

  make_rew02_evidence.py OFF_FRAMES ON_FRAMES OUT_DIR --step-ticks N

OFF_FRAMES and ON_FRAMES are the `frame_NNNN_tick_TTTTT.png` sequences of two window runs of the
same fixture and seed (`--no-rewards` and `--rewards-probe`). The GIF stacks the two crops (rewards off
on top, rewards on below), every STEP ticks, and draws one vertical line at the x where the kicked goblin
came to rest in the *off* run, so the longer flight of the buffed kick reads at a glance. Needs Pillow.
"""
from __future__ import annotations

import argparse
from pathlib import Path

from PIL import Image, ImageDraw

CROP = (176, 196, 496, 306)  # the floor strip around Carl and the goblin, 320 x 110
ZOOM = 2
LABEL_H = 18
MAX_GIF_BYTES = 3_670_016


def frames(folder: Path) -> list[Image.Image]:
    return [Image.open(p).convert("RGB") for p in sorted(folder.glob("frame_*.png"))]


def goblin_x(im: Image.Image) -> float:
    """Mean x of the goblin's green pixels on the floor strip (screen px of the full frame)."""
    xs = []
    px = im.load()
    for y in range(CROP[1], CROP[3]):
        for x in range(CROP[0], CROP[2]):
            r, g, b = px[x, y]
            if g > r + 22 and g > b + 30 and g > 90:
                xs.append(x)
    if not xs:
        raise SystemExit("no goblin pixels found in the last frame")
    return sum(xs) / len(xs)


def panel(im: Image.Image, label: str, marker_x: float) -> Image.Image:
    crop = im.crop(CROP).resize(((CROP[2] - CROP[0]) * ZOOM, (CROP[3] - CROP[1]) * ZOOM), Image.NEAREST)
    out = Image.new("RGB", (crop.width, crop.height + LABEL_H), (16, 16, 20))
    out.paste(crop, (0, LABEL_H))
    d = ImageDraw.Draw(out)
    d.text((4, 3), label, fill=(235, 235, 235))
    mx = round((marker_x - CROP[0]) * ZOOM)
    for y in range(LABEL_H, out.height, 6):
        d.line([(mx, y), (mx, y + 2)], fill=(255, 240, 120))
    return out


def save_gif(images: list[Image.Image], path: Path, ms: int) -> None:
    sample = images[::4] or images[:1]
    w, h = images[0].size
    sheet = Image.new("RGB", (w, h * len(sample)))
    for i, im in enumerate(sample):
        sheet.paste(im, (0, i * h))
    palette = sheet.quantize(colors=96, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    quant = [im.quantize(palette=palette, dither=Image.Dither.NONE) for im in images]
    quant[0].save(path, save_all=True, append_images=quant[1:], duration=ms, loop=0, optimize=True, disposal=1)


def chip_still(off: list[Image.Image], on: list[Image.Image], path: Path) -> None:
    """REW-AD-CUE: the momentum chip under each plate, rewards off versus on (start flash, then one kick left)."""
    cols = [(0, 0, 232, 76), (408, 0, 640, 76)]  # Carl's plate corner, Donut's plate corner
    rows = [("REWARDS OFF (tick 12)", off[2]), ("REWARDS ON, buff live (tick 12): the chip under the plate", on[2]),
            ("REWARDS ON, one kick left after the kick (last frame)", on[-1])]
    zoom = 2
    cw, ch = (cols[0][2] - cols[0][0]) * zoom, (cols[0][3] - cols[0][1]) * zoom
    sheet = Image.new("RGB", (cw * 2 + 6, (ch + LABEL_H) * len(rows)), (60, 60, 64))
    d = ImageDraw.Draw(sheet)
    for r, (label, im) in enumerate(rows):
        y0 = r * (ch + LABEL_H)
        d.text((4, y0 + 3), label, fill=(235, 235, 235))
        for c, box in enumerate(cols):
            crop = im.crop(box).resize((cw, ch), Image.NEAREST)
            sheet.paste(crop, (c * (cw + 6), y0 + LABEL_H))
    sheet.save(path, optimize=True)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("off", type=Path)
    ap.add_argument("on", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--step-ticks", type=int, default=3)
    ap.add_argument("--name", default="rew02_ab_kick_impulse")
    args = ap.parse_args()
    off, on = frames(args.off), frames(args.on)
    if not off or len(off) != len(on):
        raise SystemExit(f"frame counts differ or are empty: {len(off)} off, {len(on)} on")
    marker = goblin_x(off[-1])
    step = args.step_ticks
    stacked = []
    for a, b in zip(off[::step], on[::step]):
        top = panel(a, "REWARDS OFF  (--no-rewards)", marker)
        bottom = panel(b, "REWARDS ON  (momentum buff live: +12% kick impulse)", marker)
        im = Image.new("RGB", (top.width, top.height + bottom.height + 2), (60, 60, 64))
        im.paste(top, (0, 0))
        im.paste(bottom, (0, top.height + 2))
        stacked.append(im)
    # Hold the last frame so the resting positions can be read.
    stacked.extend([stacked[-1]] * 8)
    args.out.mkdir(parents=True, exist_ok=True)
    gif = args.out / f"{args.name}.gif"
    save_gif(stacked, gif, round(step * 1000 / 60 / 10) * 10)
    if gif.stat().st_size > MAX_GIF_BYTES:
        gif.unlink()
        raise SystemExit("the GIF is over the 3.5 MiB budget")
    stacked[len(stacked) - 9].save(args.out / f"{args.name}_last.png", optimize=True)
    chip_still(off, on, args.out / "rew02_momentum_chip.png")
    print(f"REW02_GIF {gif.name} frames={len(stacked)} bytes={gif.stat().st_size} marker_x={marker:.1f}")


if __name__ == "__main__":
    main()
