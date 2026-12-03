#!/usr/bin/env python3
"""REW-05: compose the choose-then-use GIF of the floor cards from real Bevy captures.

  make_rew05_evidence.py CHOOSE_FRAMES OFF_FRAMES ON_FRAMES OUT.gif [--step-ticks N]

CHOOSE_FRAMES: the `frame_NNNN_*.png` sequence of a scripted floor run whose room-clear panel the card
menu script (`--f01-card-keys down,confirm`) walks: the focus starts on the first card, moves down to
RF-03 FELINE FOLLOW-UP and confirms. OFF_FRAMES / ON_FRAMES: two window runs of the same fixture and seed
(`--party-fixture cf02_pounce_hold`), without the card and with `--rewards-probe-cards RF-03` (the probe
hands the card over exactly as the next room's `--f01-rewards` carry would). The GIF shows the panel
frames that differ (the choice), then the two runs stacked, every STEP ticks: the card holds the goblin
down 6 ticks longer. Needs Pillow."""
from __future__ import annotations

import argparse
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

W, H = 640, 462
LABEL_H = 20
CROP = (214, 226, 427, 296)  # the floor strip around Carl, Donut and the goblin, 213 x 70
ZOOM = 3
MAX_GIF_BYTES = 3_670_016


def frames(folder: Path) -> list[Image.Image]:
    return [Image.open(p).convert("RGB") for p in sorted(folder.glob("frame_*.png"))]


def distinct(images: list[Image.Image], tolerance: int = 0) -> list[Image.Image]:
    """The panel frames that differ from the last kept one (the caret blink is ignored: only
    the card rows and the hint are compared)."""
    box = (96, 128, 544, 290)
    kept: list[Image.Image] = []
    for im in images:
        if not kept:
            kept.append(im)
            continue
        diff = ImageChops.difference(im.crop(box), kept[-1].crop(box)).convert("L")
        # a changed row is a changed pixel count above the caret's few pixels
        changed = sum(1 for v in diff.getdata() if v > 40)
        if changed > 60 + tolerance:
            kept.append(im)
    return kept


def caption(im: Image.Image, text: str) -> Image.Image:
    out = Image.new("RGB", (W, H), (16, 16, 20))
    out.paste(im, (0, LABEL_H))
    ImageDraw.Draw(out).text((6, 5), text, fill=(240, 240, 240))
    return out


def stacked(a: Image.Image, b: Image.Image, tick: int) -> Image.Image:
    out = Image.new("RGB", (W, H), (16, 16, 20))
    d = ImageDraw.Draw(out)
    labels = ("NEXT ROOM, NO CARD", "NEXT ROOM, RF-03 FELINE FOLLOW-UP ACTIVE")
    for i, (im, label) in enumerate(((a, labels[0]), (b, labels[1]))):
        crop = im.crop(CROP).resize(((CROP[2] - CROP[0]) * ZOOM, (CROP[3] - CROP[1]) * ZOOM), Image.NEAREST)
        y0 = i * (crop.height + LABEL_H + 2)
        d.text((6, y0 + 5), f"{label}   (tick {tick})", fill=(240, 240, 240))
        out.paste(crop, (0, y0 + LABEL_H))
    return out


def save_gif(images: list[Image.Image], path: Path, delays: list[int]) -> None:
    sheet = Image.new("RGB", (W, H * min(len(images), 12)))
    for i, im in enumerate(images[:: max(1, len(images) // 12)][:12]):
        sheet.paste(im, (0, i * H))
    palette = sheet.quantize(colors=128, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    quant = [im.quantize(palette=palette, dither=Image.Dither.NONE) for im in images]
    quant[0].save(path, save_all=True, append_images=quant[1:], duration=delays, loop=0, optimize=True, disposal=1)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("choose", type=Path)
    ap.add_argument("off", type=Path)
    ap.add_argument("on", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--step-ticks", type=int, default=3)
    ap.add_argument("--first-tick", type=int, default=50)
    args = ap.parse_args()
    choose = distinct(frames(args.choose))
    off, on = frames(args.off), frames(args.on)
    if len(choose) < 3 or not off or len(off) != len(on):
        raise SystemExit(f"need at least 3 distinct panel frames and equal A/B counts: {len(choose)}, {len(off)}/{len(on)}")
    notes = ["1  ROOM CLEARED: THREE FLOOR CARDS, FOCUS ON THE FIRST",
             "2  DOWN: FOCUS ON RF-03 FELINE FOLLOW-UP",
             "3  CONFIRM: THE CARD IS TAKEN, THE RUN GOES ON"]
    images, delays = [], []
    for i, im in enumerate(choose[:3]):
        images.append(caption(im, notes[i]))
        delays.append(1100)
    for k, (a, b) in enumerate(zip(off, on)):
        images.append(stacked(a, b, args.first_tick + k * args.step_ticks))
        delays.append(round(args.step_ticks * 1000 / 60 / 10) * 10)
    images.extend([images[-1]] * 1)
    delays.append(1500)
    save_gif(images, args.out, delays)
    if args.out.stat().st_size > MAX_GIF_BYTES:
        args.out.unlink()
        raise SystemExit("the GIF is over the 3.5 MiB budget")
    print(f"REW05_GIF {args.out.name} frames={len(images)} bytes={args.out.stat().st_size}")


if __name__ == "__main__":
    main()
