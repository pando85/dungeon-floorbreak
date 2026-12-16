#!/usr/bin/env python3
"""Draw-and-look review loop for one pixel-grid key frame (ART-METHOD-01).

One command renders a ``pixel-grid-v1`` frame the way it has to be judged while drawing:

* on neutral grey at 1x, 2x and 4x, next to the current sprite and (display only) a crop of the concept;
* standing on the lit Floor 1 corridor (the Python A1 lighting pass that ``scripts/pixelart/scene.py`` uses) at
  native 640x360 scale in a dark spot (the blue arch) and a bright spot (torch-lit brick), next to the current
  sprite and Donut for scale, with the actor light and contact shadow applied;
* pasted on its feet line into any native 640x360 game capture given with ``--backdrop``.

Nothing is resampled from the concept: the crop is only shown beside the sprite. The kit atlases under
``generated/art`` must exist (``bash scripts/export_assets.sh``) for the lit scenes; ``--no-lit`` skips them.

Usage::

    python3 scripts/eye_review.py NEW.grid.json --out DIR \
        [--frame N] [--current OLD.grid.json[:FRAME]] [--concept PNG --crop x0,y0,x1,y1] \
        [--enemy] [--extra LABEL=GRID[:FRAME]] [--backdrop NAME=PNG:X[:FEET_Y]] [--labels current,new]

Writes ``zoom.png`` (the frame enlarged with a pixel grid and row/column numbers), ``grey.png``, ``scene_dark.png``,
``scene_bright.png``, one ``backdrop_<name>.png`` per backdrop, ``sheet.png`` (all of them stacked; ``--blind`` drops the
scene captions) and ``compare.png``: one sprite per cell, rows are the backgrounds, columns are the compared sprites at
4x and 1x under their ``--labels`` only, the concept crop on the left.
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from scripts.pixelart.common import (BG, GREY, WHITE, ToolkitError, flip, grid_images, label,  # noqa: E402
                                     load_grid_file, opaque_bbox, up)

NEUTRAL = (128, 128, 128)
DONUT_GRID = "assets/source/characters/donut/donut_h40.grid.json"
CAPTURE_FEET_Y = 286          # contact row of the walking lane in a native 640x360 Floor 1 capture
DARK_X, BRIGHT_X = 232, 52    # view-space x of the group's left edge: inside the arch, under the left torch
GAP = 10                      # px between silhouettes in a scene group


def load_frame(spec: str) -> tuple[Image.Image, tuple[int, int]]:
    """``GRID[:FRAME]`` -> (flattened RGBA frame, pivot)."""
    path, _, frame = spec.partition(":") if not Path(spec).exists() else (spec, "", "")
    grid = load_grid_file(Path(path))
    imgs = grid_images(grid)
    index = int(frame) if frame else 0
    if not 0 <= index < len(imgs):
        raise ToolkitError(f"{path}: no frame {index}")
    return imgs[index], tuple(grid["pivot"])


def trimmed(img: Image.Image, pivot: tuple[int, int]) -> tuple[Image.Image, tuple[int, int]]:
    """Crop to the opaque columns (rows stay), so differently sized canvases line up by silhouette."""
    box = opaque_bbox(img)
    if box is None:
        return img, pivot
    return img.crop((box[0], 0, box[2] + 1, img.height)), (pivot[0] - box[0], pivot[1])


def place_group(actors: list[tuple[Image.Image, tuple[int, int]]], x0: int) -> list[tuple[Image.Image, tuple[int, int], int]]:
    """Left to right from ``x0`` with ``GAP`` between silhouettes: ``(image, pivot, pivot_x_in_scene)``."""
    out, x = [], x0
    for img, piv in actors:
        t, tp = trimmed(img, piv)
        out.append((t, tp, x + tp[0]))
        x += t.width + GAP
    return out


def group_span(group) -> tuple[int, int]:
    return min(x - p[0] for _i, p, x in group), max(x - p[0] + i.width for i, p, x in group)


def crop_views(scene: Image.Image, x0: int, x1: int, feet_y: int, head: int) -> list[Image.Image]:
    """The group's surroundings at 1x, 2x and 4x (nearest), the lane a little below the feet."""
    pad = 26
    box = (max(0, x0 - pad), max(0, feet_y - head - 22), min(scene.width, x1 + pad), min(scene.height, feet_y + 20))
    crop = scene.crop(box)
    return [up(crop, k) for k in (1, 2, 4)]


def hstack(tiles: list[Image.Image], gap: int = 12, bg=BG) -> Image.Image:
    h = max(t.height for t in tiles)
    out = Image.new("RGB", (sum(t.width for t in tiles) + gap * (len(tiles) - 1), h), bg)
    x = 0
    for t in tiles:
        out.paste(t.convert("RGB"), (x, h - t.height))
        x += t.width + gap
    return out


def vstack(tiles: list[Image.Image], gap: int = 14, bg=BG) -> Image.Image:
    out = Image.new("RGB", (max(t.width for t in tiles), sum(t.height for t in tiles) + gap * (len(tiles) - 1)), bg)
    y = 0
    for t in tiles:
        out.paste(t.convert("RGB"), (0, y))
        y += t.height + gap
    return out


def captioned(img: Image.Image, text: str) -> Image.Image:
    out = Image.new("RGB", (max(img.width, 8 * len(text)), img.height + 16), BG)
    label(ImageDraw.Draw(out), (2, 1), text, GREY, 11)
    out.paste(img.convert("RGB"), (0, 16))
    return out


def grey_panel(named: list[tuple[str, Image.Image]], concept: Image.Image | None) -> Image.Image:
    """Each sprite on neutral grey at 1x, 2x and 4x, bottoms aligned, plus the concept crop at the 4x height."""
    tiles = []
    for k in (1, 2, 4):
        for name, img in named:
            box = opaque_bbox(img)
            cut = img.crop((box[0] - 2, box[1] - 2, box[2] + 3, box[3] + 3)) if box else img
            tile = Image.new("RGBA", cut.size, NEUTRAL + (255,))
            tile.alpha_composite(cut)
            tiles.append(captioned(up(tile, k), f"{name} {k}x"))
    if concept is not None:
        target = max(t.height for t in tiles) - 16
        ref = concept.resize((max(1, round(concept.width * target / concept.height)), target), Image.Resampling.LANCZOS)
        tiles.insert(0, captioned(ref, "concept"))
    return hstack(tiles)


def zoom_panel(img: Image.Image, k: int = 10) -> Image.Image:
    """The frame at ``k`` x on neutral grey with a 1 px grid and row/column numbers, for finding coordinates."""
    box = opaque_bbox(img) or (0, 0, img.width - 1, img.height - 1)
    x0, y0, x1, y1 = max(0, box[0] - 2), max(0, box[1] - 2), min(img.width - 1, box[2] + 2), min(img.height - 1, box[3] + 2)
    w, h, m = x1 - x0 + 1, y1 - y0 + 1, 18
    tile = Image.new("RGBA", img.size, NEUTRAL + (255,))
    tile.alpha_composite(img)
    out = Image.new("RGB", (m + w * k + 1, m + h * k + 1), BG)
    out.paste(up(tile.crop((x0, y0, x1 + 1, y1 + 1)), k).convert("RGB"), (m, m))
    d = ImageDraw.Draw(out)
    for i in range(w + 1):
        x = x0 + i
        d.line([(m + i * k, m), (m + i * k, m + h * k)], fill=(96, 96, 96) if x % 5 else (40, 40, 40))
        if i < w and x % 5 == 0:
            label(d, (m + i * k + 1, 3), str(x), WHITE, 10)
    for j in range(h + 1):
        y = y0 + j
        d.line([(m, m + j * k), (m + w * k, m + j * k)], fill=(96, 96, 96) if y % 5 else (40, 40, 40))
        if j < h and (y % 5 == 0 or k >= 10):
            label(d, (1, m + j * k - 1), str(y), WHITE, 9)
    return out


def lit_scene(floor, group, k: int = 1) -> Image.Image:
    vx = floor.view[0]
    return floor.render([(img, piv, vx + x, 0) for img, piv, x in group], k)


def compare_sheet(named, concept, backgrounds, margin: int = 9) -> Image.Image:
    """One sprite per cell: rows are backgrounds, columns each named sprite at 4x then at 1x; concept on the left.

    ``named`` is ``[(label, image, pivot)]`` (already mirrored where needed); ``backgrounds`` is
    ``[(name, paint)]`` with ``paint(image, pivot, cell_w, cell_h, margin) -> RGB cell`` at 1x.
    """
    trims = [trimmed(img, piv) for _n, img, piv in named]
    cell_w = max(t.width for t, _p in trims) + 2 * margin
    cell_h = max(t.height for t, _p in trims) + margin
    head, side, gap = 18, 92, 8
    cols = [(n, 4) for n, _i, _p in named] + [(n, 1) for n, _i, _p in named]
    width = side + sum(cell_w * k + gap for _n, k in cols)
    body = Image.new("RGB", (width, head + len(backgrounds) * (cell_h * 4 + gap)), BG)
    d = ImageDraw.Draw(body)
    x = side
    for n, k in cols:
        label(d, (x + 2, 2), f"{n} {k}x" if k > 1 else n, WHITE, 12 if k > 1 else 10)
        x += cell_w * k + gap
    for r, (name, paint) in enumerate(backgrounds):
        y = head + r * (cell_h * 4 + gap)
        label(d, (2, y + 2), name, GREY, 11)
        x = side
        for i, (_n, k) in enumerate(cols):
            img, piv = trims[i % len(named)]
            body.paste(up(paint(img, piv, cell_w, cell_h, margin), k), (x, y + (4 - k) * cell_h))
            x += cell_w * k + gap
    if concept is None:
        return body
    target = min(body.height - head, 2 * (cell_h * 4 + gap))
    ref = concept.resize((max(1, round(concept.width * target / concept.height)), target), Image.Resampling.LANCZOS)
    out = Image.new("RGB", (ref.width + 12 + body.width, body.height), BG)
    label(ImageDraw.Draw(out), (2, 2), "concept", WHITE, 12)
    out.paste(ref, (0, head))
    out.paste(body, (ref.width + 12, 0))
    return out


def flat_paint(colour, mirror: bool = False):
    """``mirror`` undoes the scene mirror of an enemy, so the flat row faces the way the concept does."""
    def paint(img, piv, cell_w, cell_h, margin):
        if mirror:
            img = img.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
        cell = Image.new("RGBA", (cell_w, cell_h), colour + (255,))
        cell.alpha_composite(img, ((cell_w - img.width) // 2, cell_h - 3 - piv[1] - 1))
        return cell.convert("RGB")
    return paint


def lit_paint(floor, x0: int):
    def paint(img, piv, cell_w, cell_h, margin):
        x = floor.view[0] + x0
        full = floor.render([(img, piv, x, 0)], 1)
        feet = floor.ground(x) - floor.view[1]
        left = x0 - piv[0] - (cell_w - img.width) // 2
        return full.crop((left, feet + 4 - cell_h, left + cell_w, feet + 4))
    return paint


def capture_paint(back: Image.Image, x0: int, feet: int):
    def paint(img, piv, cell_w, cell_h, margin):
        scene = back.copy()
        scene.alpha_composite(img, (x0 - piv[0], feet - piv[1]))
        left = x0 - piv[0] - (cell_w - img.width) // 2
        return scene.convert("RGB").crop((left, feet + 4 - cell_h, left + cell_w, feet + 4))
    return paint


def run(a) -> int:
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    labels = a.labels.split(",")
    new, new_piv = load_frame(f"{a.grid}:{a.frame}")
    named = [(labels[-1], new)]
    actors: list[tuple[str, Image.Image, tuple[int, int]]] = []
    donut, donut_piv = load_frame(str(ROOT / DONUT_GRID))
    actors.append(("donut", donut, donut_piv))
    if a.current:
        cur, cur_piv = load_frame(a.current)
        named.insert(0, (labels[0], cur))
        actors.append((labels[0], cur, cur_piv))
    actors.append((labels[-1], new, new_piv))
    for spec in a.extra:
        name, _, src = spec.partition("=")
        img, piv = load_frame(src)
        actors.append((name, img, piv))
    scene_actors = []
    for name, img, piv in actors:
        if a.enemy and name in labels:      # enemies face the heroes on their left (the runtime mirror rule)
            img, piv = flip(img, piv)
        scene_actors.append((img, piv))
    order = "left to right: " + ", ".join(n for n, _i, _p in actors)
    head = max(i.height for i, _p in scene_actors)

    concept = None
    if a.concept:
        concept = Image.open(a.concept).convert("RGB")
        if a.crop:
            concept = concept.crop(tuple(int(v) for v in a.crop.split(",")))
    panels = [("grey", grey_panel(named, concept), "neutral grey")]
    zoom_panel(new, a.zoom).save(out / "zoom.png")
    solo = [(n, i, p) for (n, _i, _p), (i, p) in zip(actors, scene_actors) if n in labels]
    backgrounds = [("neutral grey", flat_paint(NEUTRAL, a.enemy))]

    if not a.no_lit:
        from scripts.pixelart import scene as sc
        floor = sc.Floor()
        backgrounds += [("dark (lit kit)", lit_paint(floor, a.dark_x + 70)), ("bright (lit kit)", lit_paint(floor, a.bright_x + 70))]
        for name, x0 in (("scene_dark", a.dark_x), ("scene_bright", a.bright_x)):
            group = place_group(scene_actors, x0)
            full = lit_scene(floor, group)
            feet = floor.ground(floor.view[0] + group[0][2]) - floor.view[1]
            full.save(out / f"{name}_640x360.png")
            lo, hi = group_span(group)
            panels.append((name, hstack(crop_views(full, lo, hi, feet, head)), f"{name} (lit Floor 1 kit), {order}"))
    for spec in a.backdrop:
        name, _, rest = spec.partition("=")
        parts = rest.split(":")
        back = Image.open(parts[0]).convert("RGBA")
        if back.size == (1280, 720):
            back = back.resize((640, 360), Image.Resampling.NEAREST)
        x0 = int(parts[1]) if len(parts) > 1 else 300
        feet = int(parts[2]) if len(parts) > 2 else CAPTURE_FEET_Y
        backgrounds.append((f"capture {name}", capture_paint(back.copy(), x0 + 60, feet)))
        group = place_group(scene_actors, x0)
        for img, piv, x in group:
            back.alpha_composite(img, (x - piv[0], feet - piv[1]))
        back.convert("RGB").save(out / f"backdrop_{name}_640x360.png")
        lo, hi = group_span(group)
        panels.append((f"backdrop_{name}", hstack(crop_views(back.convert("RGB"), lo, hi, feet, head)),
                       f"capture {name} (unlit paste), {order}"))

    rows = []
    for name, img, caption in panels:
        img.save(out / f"{name}.png")
        rows.append(img if a.blind and name != "grey" else captioned(img, caption))
    vstack(rows).save(out / "sheet.png")
    compare_sheet(solo, concept, backgrounds).save(out / "compare.png")
    print(f"wrote {len(panels) + 3} review images to {out}")
    return 0


def main(argv=None) -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("grid")
    p.add_argument("--frame", type=int, default=0)
    p.add_argument("--out", required=True)
    p.add_argument("--current", help="GRID[:FRAME] of the sprite to compare against")
    p.add_argument("--concept", help="concept image shown beside the sprite (display only)")
    p.add_argument("--crop", help="x0,y0,x1,y1 of the concept crop")
    p.add_argument("--enemy", action="store_true", help="mirror the compared sprites in scenes (enemies face the heroes)")
    p.add_argument("--extra", action="append", default=[], metavar="LABEL=GRID[:FRAME]", help="more actors for scale")
    p.add_argument("--backdrop", action="append", default=[], metavar="NAME=PNG:X[:FEET_Y]",
                   help="native 640x360 (or 1280x720) capture to paste the group into")
    p.add_argument("--labels", default="current,new", help="column labels for --current and the new frame")
    p.add_argument("--dark-x", type=int, default=DARK_X)
    p.add_argument("--bright-x", type=int, default=BRIGHT_X)
    p.add_argument("--zoom", type=int, default=10, help="scale of the gridded zoom.png")
    p.add_argument("--no-lit", action="store_true", help="skip the lit Floor 1 kit scenes")
    p.add_argument("--blind", action="store_true", help="no scene captions on the sheet")
    a = p.parse_args(argv)
    try:
        return run(a)
    except ToolkitError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
