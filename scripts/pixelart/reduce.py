"""Reduce an approved concept figure to a ``pixel-grid-v1`` starting grid (ART-METHOD-01, method C).

``python3 -m scripts.pixelart reduce RECIPE.json --out GRID.json [--preview PNG]``

The reduction is the *raw start* of a sprite, not a sprite: an artist then corrects it by eye, pixel by pixel, in
the scene. This module only makes that start repeatable. A recipe (``pixelart-reduce-v1`` JSON, committed next to
the grids it feeds) names everything the result depends on:

- ``source`` (repository-relative concept PNG) and ``source_sha256`` (checked before anything is read);
- ``crop`` ``[x0, y0, x1, y1]`` in source pixels (exclusive end);
- ``background``: how the figure is cut out. ``lasso`` is a polygon in source coordinates, everything outside is
  background. ``flood`` grows the background inwards from the lasso edge (or the crop edge) through pixels whose
  Oklab distance to one of the ``reference`` colours is below ``tolerance``; ``gap`` is the radius of the brush the
  flood is done with, so it cannot leak through a ``2 * gap`` px opening in the figure's outline. ``drop`` and
  ``keep`` are polygons forced to background or figure afterwards. ``min_island`` removes loose specks;
- ``target_height`` (opaque rows of the result), ``canvas``, ``pivot`` and ``anchor_x`` (the source x that lands on
  the pivot column, normally the midpoint between the feet); ``phase`` ``[dx, dy]`` shifts the sampling lattice by a
  fraction of a cell; ``flip`` mirrors the figure;
- ``bands``: optional proportion control, top to bottom, each ``{"until_y", "scale"[, "x_scale"][, "center_x"]}``
  (the last band needs no ``until_y``). A band's rows are sampled ``scale`` times larger than the others
  (``x_scale`` defaults to ``scale``, about ``center_x``); the total stays ``target_height``. This is how a concept
  figure with realistic proportions gets the larger head a 52 px sprite needs, without redrawing it;
- ``downscale``: ``area`` (mean of the figure pixels of a cell, in linear light, then the nearest palette colour),
  ``nearest`` (the centre pixel of a cell), ``mode`` (every source pixel is mapped to the palette first, the cell
  takes the heaviest key; ``weights`` lets small features such as an eye white outvote their surround) or
  ``group`` (the cell first picks its material, the heaviest palette *group*, then the shade of that group
  nearest to the mean of the cell's pixels of that material: crisp material edges, kept shading). A key's group is
  its ``group`` field or the part of its name before the first underscore;
- ``posterise``: optional ``median`` filter size and ``colors`` (median-cut quantisation) applied to the crop first;
- ``coverage``: the share of a cell the figure must cover to be opaque (default 0.5);
- ``palette``: a list of ``{"key", "name", "rgba"[, "accent"][, "map": false]}`` entries or ``{"grid": path}`` to
  take a committed grid's palette (``extra`` appends entries, ``skip`` lists keys that must not be mapped to,
  ``override`` replaces fields of an entry by key). Mapping is nearest in Oklab, with ``lightness_weight`` scaling
  the L axis. An entry's optional ``match`` lists the concept colours that mean this key (the entry's own colour is
  used when it is absent), so the sprite palette need not look like the concept's rendering;
- ``outline``: ``none``, ``dark`` (silhouette-edge cells darker than ``threshold`` become the outline key) or
  ``full`` (every silhouette-edge cell does);
- ``despeckle``: passes that replace a pixel with no same-key 8-neighbour by its commonest neighbour key.

Everything is deterministic: no randomness, no dithering, no antialiasing, no partial alpha. The result is a
single-layer, single-frame grid. Pillow only.
"""
from __future__ import annotations

import hashlib
import json
from collections import Counter, deque
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

from .common import ROOT, ToolkitError, load_json, pg, repo_path

FORMAT = "pixelart-reduce-v1"


# ------------------------------------------------------------------ colour

def _lin(c: float) -> float:
    c /= 255.0
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def _unlin(v: float) -> int:
    v = max(0.0, min(1.0, v))
    c = v * 12.92 if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055
    return max(0, min(255, round(c * 255)))


_OKLAB_CACHE: dict[tuple[int, int, int], tuple[float, float, float]] = {}


def oklab(rgb: tuple[int, int, int]) -> tuple[float, float, float]:
    """sRGB (0..255) to Oklab (Ottosson 2020)."""
    hit = _OKLAB_CACHE.get(rgb)
    if hit is not None:
        return hit
    r, g, b = (_lin(v) for v in rgb)
    l_ = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b) ** (1 / 3)
    m_ = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b) ** (1 / 3)
    s_ = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b) ** (1 / 3)
    out = (0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
           1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
           0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_)
    _OKLAB_CACHE[rgb] = out
    return out


def _dist2(a, b, lw: float = 1.0) -> float:
    return (lw * (a[0] - b[0])) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2


def _hex(text: str) -> tuple[int, int, int]:
    return pg.parse_rgba(text if len(text) == 9 else text + "ff")[:3]


# ------------------------------------------------------------------ recipe

def load_palette(spec) -> list[dict]:
    if isinstance(spec, dict):
        entries = [dict(p) for p in pg.load_grid(repo_path(spec["grid"]))["palette"]]
        skip = set(spec.get("skip", []))
        for p in entries:
            if p["key"] in skip:
                p["map"] = False
            p.update(spec.get("override", {}).get(p["key"], {}))
        entries += [dict(p) for p in spec.get("extra", [])]
    else:
        entries = [dict(p) for p in spec]
    keys = [p["key"] for p in entries]
    if len(set(keys)) != len(keys):
        raise ToolkitError("reduce: duplicate palette keys")
    return entries


def load_recipe(path: Path) -> dict:
    recipe = load_json(path)
    if recipe.get("format") != FORMAT:
        raise ToolkitError(f"{path.name}: not a {FORMAT} recipe")
    for field in ("source", "crop", "target_height", "canvas", "pivot", "palette"):
        if field not in recipe:
            raise ToolkitError(f"{path.name}: missing {field!r}")
    return recipe


def open_source(recipe: dict) -> Image.Image:
    src = repo_path(recipe["source"])
    data = src.read_bytes()
    want = recipe.get("source_sha256")
    got = hashlib.sha256(data).hexdigest()
    if want and want != got:
        raise ToolkitError(f"reduce: {recipe['source']} has SHA-256 {got}, the recipe pins {want}")
    img = Image.open(src).convert("RGB")
    x0, y0, x1, y1 = recipe["crop"]
    if not (0 <= x0 < x1 <= img.width and 0 <= y0 < y1 <= img.height):
        raise ToolkitError("reduce: crop outside the source image")
    return img.crop((x0, y0, x1, y1))


# ------------------------------------------------------------------ figure mask

def _poly_mask(size, polygons, origin) -> Image.Image:
    mask = Image.new("1", size, 0)
    d = ImageDraw.Draw(mask)
    for poly in polygons:
        pts = [(x - origin[0], y - origin[1]) for x, y in poly]
        if len(pts) == 2:
            d.rectangle([pts[0], pts[1]], fill=1)
        else:
            d.polygon(pts, fill=1)
    return mask


def figure_mask(crop: Image.Image, recipe: dict) -> list[list[bool]]:
    """True where the crop shows the figure."""
    w, h = crop.size
    spec = recipe.get("background", {})
    origin = recipe["crop"][:2]
    px = crop.load()
    inside = [[True] * w for _ in range(h)]
    if spec.get("lasso"):
        lasso = _poly_mask((w, h), [spec["lasso"]], origin).load()
        inside = [[bool(lasso[x, y]) for x in range(w)] for y in range(h)]
    figure = [row[:] for row in inside]
    flood = spec.get("flood")
    if flood:
        refs = [oklab(_hex(c)) for c in flood["reference"]]
        tol2 = float(flood.get("tolerance", 0.06)) ** 2
        like = [[inside[y][x] and min(_dist2(oklab(px[x, y]), r) for r in refs) <= tol2 for x in range(w)]
                for y in range(h)]
        gap = int(flood.get("gap", 1))
        # a pixel is "core" when the whole brush around it is background-like or outside the lasso
        def bg_or_out(x, y):
            return not (0 <= x < w and 0 <= y < h) or not inside[y][x] or like[y][x]
        core = [[like[y][x] and all(bg_or_out(x + dx, y + dy) for dy in range(-gap, gap + 1)
                                    for dx in range(-gap, gap + 1)) for x in range(w)] for y in range(h)]
        seen = [[False] * w for _ in range(h)]
        queue: deque[tuple[int, int]] = deque()
        for y in range(h):
            for x in range(w):
                if not core[y][x]:
                    continue
                edge = x in (0, w - 1) or y in (0, h - 1) or any(
                    not inside[y + dy][x + dx] for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))
                if edge:
                    seen[y][x] = True
                    queue.append((x, y))
        for sx, sy in flood.get("seeds", []):
            x, y = sx - origin[0], sy - origin[1]
            if 0 <= x < w and 0 <= y < h and core[y][x] and not seen[y][x]:
                seen[y][x] = True
                queue.append((x, y))
        while queue:
            x, y = queue.popleft()
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                nx, ny = x + dx, y + dy
                if 0 <= nx < w and 0 <= ny < h and core[ny][nx] and not seen[ny][nx]:
                    seen[ny][nx] = True
                    queue.append((nx, ny))
        # grow the flooded core back by the brush radius, through background-like pixels only
        for y in range(h):
            for x in range(w):
                if not seen[y][x]:
                    continue
                for dy in range(-gap, gap + 1):
                    for dx in range(-gap, gap + 1):
                        nx, ny = x + dx, y + dy
                        if 0 <= nx < w and 0 <= ny < h and like[ny][nx]:
                            figure[ny][nx] = False
    for name, value in (("drop", False), ("keep", True)):
        if spec.get(name):
            forced = _poly_mask((w, h), spec[name], origin).load()
            for y in range(h):
                for x in range(w):
                    if forced[x, y]:
                        figure[y][x] = value
    minimum = int(spec.get("min_island", 0))
    if minimum:
        _drop_islands(figure, minimum)
    return figure


def _drop_islands(mask: list[list[bool]], minimum: int) -> None:
    h, w = len(mask), len(mask[0])
    seen = [[False] * w for _ in range(h)]
    for y0 in range(h):
        for x0 in range(w):
            if not mask[y0][x0] or seen[y0][x0]:
                continue
            comp, queue = [], deque([(x0, y0)])
            seen[y0][x0] = True
            while queue:
                x, y = queue.popleft()
                comp.append((x, y))
                for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    nx, ny = x + dx, y + dy
                    if 0 <= nx < w and 0 <= ny < h and mask[ny][nx] and not seen[ny][nx]:
                        seen[ny][nx] = True
                        queue.append((nx, ny))
            if len(comp) < minimum:
                for x, y in comp:
                    mask[y][x] = False


# ------------------------------------------------------------------ reduction

def reduce(recipe: dict) -> tuple[dict, dict]:
    """``(grid, info)``: the reduced ``pixel-grid-v1`` grid and what was measured on the way."""
    crop = open_source(recipe)
    post = recipe.get("posterise") or {}
    if post.get("median"):
        crop = crop.filter(ImageFilter.MedianFilter(int(post["median"])))
    mask = figure_mask(crop, recipe)      # on the filtered crop: a median also closes pinholes in the outline
    if post.get("colors"):
        crop = crop.quantize(int(post["colors"]), method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).convert("RGB")
    if recipe.get("flip"):
        crop = crop.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
        mask = [row[::-1] for row in mask]
    w, h = crop.size
    px = crop.load()
    rows = [y for y in range(h) if any(mask[y])]
    if not rows:
        raise ToolkitError("reduce: the background removal left no figure")
    top, bottom = rows[0], rows[-1]
    cols = [x for x in range(w) if any(mask[y][x] for y in range(top, bottom + 1))]
    left, right = cols[0], cols[-1]
    height = int(recipe["target_height"])
    cw, ch = recipe["canvas"]
    pivot_x, pivot_y = recipe["pivot"]
    phase = recipe.get("phase", [0.0, 0.0])
    anchor = recipe.get("anchor_x")
    anchor = (left + right + 1) / 2 if anchor is None else (
        w - (anchor - recipe["crop"][0]) if recipe.get("flip") else anchor - recipe["crop"][0])
    # at scale 1, cell (cx, cy) of the canvas covers source x in [anchor + (cx - pivot_x - 0.5 + phase_x) * step, + step)
    palette = load_palette(recipe["palette"])
    mappable = [(p["key"], oklab(_hex(c))) for p in palette if p.get("map", True)
                for c in (p.get("match") or [p["rgba"]])]
    group_of = {p["key"]: p.get("group", p["name"].split("_")[0]) for p in palette}
    lw = float(recipe.get("lightness_weight", 1.0))
    weights = recipe.get("weights", {})
    method = recipe.get("downscale", "area")
    coverage = float(recipe.get("coverage", 0.5))
    nearest_cache: dict[tuple[int, int, int], str] = {}

    def nearest_key(rgb) -> str:
        hit = nearest_cache.get(rgb)
        if hit is None:
            lab = oklab(rgb)
            hit = min(mappable, key=lambda kv: _dist2(lab, kv[1], lw))[0]
            nearest_cache[rgb] = hit
        return hit

    def mean_of(pixels) -> tuple[int, int, int]:
        acc = [0.0, 0.0, 0.0]
        for x, y in pixels:
            r, g, b = px[x, y]
            acc[0] += _lin(r); acc[1] += _lin(g); acc[2] += _lin(b)
        return tuple(_unlin(v / len(pixels)) for v in acc)

    keys = [["."] * cw for _ in range(ch)]
    light = [[1.0] * cw for _ in range(ch)]
    first_row = pivot_y - height + 1
    # bands: (source y end, vertical scale, horizontal scale, centre x), in crop coordinates
    bands = []
    for b in recipe.get("bands") or [{"scale": 1.0}]:
        end = bottom + 1 if b.get("until_y") is None else min(bottom + 1, b["until_y"] - recipe["crop"][1])
        centre = b.get("center_x")
        centre = anchor if centre is None else (
            w - (centre - recipe["crop"][0]) if recipe.get("flip") else centre - recipe["crop"][0])
        bands.append((end, float(b.get("scale", 1.0)), float(b.get("x_scale", b.get("scale", 1.0))), centre))
    if bands[-1][0] != bottom + 1:
        raise ToolkitError("reduce: the last band must not set until_y")
    starts = [top] + [b[0] for b in bands[:-1]]
    step0 = sum((b[0] - s0) * b[1] for s0, b in zip(starts, bands)) / height   # source px per row at scale 1
    row_spans = []                                # per output row: (source y0, y1, band index)
    y_src, bi = float(top), 0
    for _ in range(height):
        y_start, need, used = y_src, 1.0, bi
        while need > 1e-9:                         # consume one row's worth of source across band borders
            band_step = step0 / bands[bi][1]
            room = (bands[bi][0] - y_src) / band_step
            if room >= need or bi == len(bands) - 1:
                y_src += need * band_step
                need = 0.0
            else:
                need -= room
                y_src = float(bands[bi][0])
                bi += 1
        mid = (y_start + y_src) / 2
        used = next(i for i, b in enumerate(bands) if mid < b[0] or i == len(bands) - 1)
        row_spans.append((y_start, y_src, used))
    step = step0
    for cy in range(ch):
        r = cy - first_row
        if not 0 <= r < height:
            continue
        y_a, y_b, used = row_spans[r]
        shift = phase[1] * (y_b - y_a)
        a, b = int(round(y_a + shift)), int(round(y_b + shift))
        ys = [y for y in range(a, max(b, a + 1)) if 0 <= y < h]
        if not ys:
            continue
        x_step = step0 / bands[used][2]
        centre = bands[used][3]
        centre_col = pivot_x + 0.5 + (centre - anchor) / step0       # where the band centre lands at scale 1
        for cx in range(cw):
            lo = centre + (cx - centre_col + phase[0]) * x_step
            a, b = int(round(lo)), int(round(lo + x_step))
            xs = [x for x in range(a, max(b, a + 1)) if 0 <= x < w]
            if not xs:
                continue
            total = len(xs) * len(ys)
            fg = [(x, y) for y in ys for x in xs if mask[y][x]]
            if len(fg) < coverage * total or not fg:
                continue
            mean = mean_of(fg)
            light[cy][cx] = oklab(mean)[0]
            if method == "area":
                keys[cy][cx] = nearest_key(mean)
            elif method == "nearest":
                x, y = xs[len(xs) // 2], ys[len(ys) // 2]
                keys[cy][cx] = nearest_key(px[x, y] if mask[y][x] else mean)
            elif method == "mode":
                votes: Counter[str] = Counter()
                for x, y in fg:
                    k = nearest_key(px[x, y])
                    votes[k] += float(weights.get(k, 1.0))
                best = max(votes.values())
                tied = sorted(k for k, v in votes.items() if v == best)
                mean_key = nearest_key(mean)
                keys[cy][cx] = mean_key if mean_key in tied else tied[0]
            elif method == "group":
                votes = Counter()
                members: dict[str, list] = {}
                for x, y in fg:
                    k = nearest_key(px[x, y])
                    votes[group_of[k]] += float(weights.get(k, 1.0))
                    members.setdefault(group_of[k], []).append((x, y))
                best = max(votes.values())
                winner = sorted(g for g, v in votes.items() if v == best)[0]
                lab = oklab(mean_of(members[winner]))
                keys[cy][cx] = min((kv for kv in mappable if group_of[kv[0]] == winner),
                                   key=lambda kv: _dist2(lab, kv[1], lw))[0]
            else:
                raise ToolkitError(f"reduce: unknown downscale {method!r}")

    outline = recipe.get("outline") or {"mode": "none"}
    if outline.get("mode", "none") != "none":
        okey, thr = outline.get("key", "K"), float(outline.get("threshold", 0.45))
        edge = [(x, y) for y in range(ch) for x in range(cw) if keys[y][x] != "." and any(
            not (0 <= x + dx < cw and 0 <= y + dy < ch) or keys[y + dy][x + dx] == "."
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))]
        for x, y in edge:
            if outline["mode"] == "full" or light[y][x] < thr:
                keys[y][x] = okey
    accents = {p["key"] for p in palette if p.get("accent")}
    for _ in range(int(recipe.get("despeckle", 0))):
        changed = False
        nxt = [row[:] for row in keys]
        for y in range(ch):
            for x in range(cw):
                k = keys[y][x]
                if k == "." or k in accents:
                    continue
                around = [keys[y + dy][x + dx] for dy in (-1, 0, 1) for dx in (-1, 0, 1)
                          if (dx or dy) and 0 <= x + dx < cw and 0 <= y + dy < ch and keys[y + dy][x + dx] != "."]
                if around and k not in around:
                    nxt[y][x] = sorted(Counter(around).items(), key=lambda kv: (-kv[1], kv[0]))[0][0]
                    changed = True
        keys = nxt
        if not changed:
            break
    used = {k for row in keys for k in row if k != "."}
    grid = {
        "format": pg.FORMAT, "canvas": [cw, ch], "pivot": [pivot_x, pivot_y],
        "palette": [{k: v for k, v in p.items() if k != "map"} for p in palette if p["key"] in used],
        "layers": [recipe.get("layer", "body")],
        "frames": [{"duration_ms": int(recipe.get("duration_ms", 200)),
                    "cels": {recipe.get("layer", "body"): ["".join(row) for row in keys]}}],
        "tags": [{"name": recipe.get("tag", "idle"), "from": 0, "to": 0, "direction": "forward"}],
    }
    pg.validate_grid(grid)
    info = {"figure_bbox_in_source": [left + recipe["crop"][0], top + recipe["crop"][1],
                                      right + recipe["crop"][0], bottom + recipe["crop"][1]],
            "source_px_per_cell": round(step, 4), "opaque_cells": sum(k != "." for row in keys for k in row),
            "keys_used": sorted(used)}
    return grid, info


def mask_preview(recipe: dict, scale: int = 2) -> Image.Image:
    """The crop with the removed background tinted, for checking the cut-out by eye."""
    crop = open_source(recipe)
    post = recipe.get("posterise") or {}
    if post.get("median"):
        crop = crop.filter(ImageFilter.MedianFilter(int(post["median"])))
    mask = figure_mask(crop, recipe)
    out = crop.copy()
    px = out.load()
    for y in range(out.height):
        for x in range(out.width):
            if not mask[y][x]:
                r, g, b = px[x, y]
                px[x, y] = (r // 4, 96 + g // 3, b // 4)
    return out.resize((out.width * scale, out.height * scale), Image.Resampling.NEAREST)


def dump_grid(grid: dict) -> str:
    """The grid as JSON with one cel row per line (the diff-friendly layout of the committed masters)."""
    head = {k: v for k, v in grid.items() if k not in ("frames", "palette")}
    lines = ["{"]
    for k in ("format", "canvas", "pivot"):
        lines.append(f' "{k}": {json.dumps(head[k])},')
    lines.append(' "palette": [')
    lines += [f"  {json.dumps(p)}{',' if i < len(grid['palette']) - 1 else ''}" for i, p in enumerate(grid["palette"])]
    lines.append(" ],")
    lines.append(f' "layers": {json.dumps(grid["layers"])},')
    lines.append(' "frames": [')
    for fi, frame in enumerate(grid["frames"]):
        lines.append(f'  {{"duration_ms": {frame["duration_ms"]}, "cels": {{')
        names = list(frame["cels"])
        for li, name in enumerate(names):
            lines.append(f'   "{name}": [')
            rows = frame["cels"][name]
            lines += [f'    "{row}"{"," if i < len(rows) - 1 else ""}' for i, row in enumerate(rows)]
            lines.append(f'   ]{"," if li < len(names) - 1 else ""}')
        lines.append(f'  }}}}{"," if fi < len(grid["frames"]) - 1 else ""}')
    lines.append(" ],")
    lines.append(f' "tags": {json.dumps(grid["tags"])}')
    lines.append("}")
    return "\n".join(lines) + "\n"


def run(recipe_path: Path, out: Path, preview: Path | None = None, mask_out: Path | None = None) -> dict:
    recipe = load_recipe(recipe_path)
    grid, info = reduce(recipe)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(dump_grid(grid), encoding="utf-8")
    if preview is not None:
        from .common import grid_images, up
        img = grid_images(grid)[0]
        base = Image.new("RGBA", img.size, (128, 128, 128, 255))
        base.alpha_composite(img)
        preview.parent.mkdir(parents=True, exist_ok=True)
        up(base, 8).convert("RGB").save(preview)
    if mask_out is not None:
        mask_out.parent.mkdir(parents=True, exist_ok=True)
        mask_preview(recipe).save(mask_out)
    info["grid"] = str(out.resolve().relative_to(ROOT)) if out.resolve().is_relative_to(ROOT) else out.name
    return info
