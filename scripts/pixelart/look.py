"""The look loop: one review image of a key frame, in the places it has to work (ART-METHOD-01).

``python3 -m scripts.pixelart look LOOK.json --out look.png [--columns current,C] [--labels current,C]``

A ``pixelart-look-v1`` file lists what to look at:

- ``columns``: the sprites, in order, each ``{"id", "label", "grid", "frame"[, "flip"]}`` (``grid`` is a
  repository-relative ``pixel-grid-v1`` or ``.ase`` path);
- ``scale_ref``: an optional sprite ``{"grid", "frame"}`` drawn once per plate for scale (for example Donut);
- ``concept``: optional ``{"image", "crop": [x0, y0, x1, y1]}``, shown beside the enlarged sprites;
- ``plates``: real 640x360 captures of the running game, each ``{"image", "label", "floor_y", "tint": [r, g, b],
  "slots": {"<column id>": x, ..., "scale_ref": x}, "view": [x0, x1]}``. ``floor_y`` is the screen row the pivot row
  of a standing actor lands on, ``tint`` the sRGB multiply the room applies to actor sprites (both measured from
  the capture), ``slots`` the pivot x (or a list of them) of each column and ``view`` the x range of the capture to show
  (``rows`` the y range, ``zoom`` the enlargement). Plates are packed side by side up to ``max_width`` pixels. A column
  without a slot is not drawn on that plate (a capture usually already holds the current sprite).

The image has three bands: the sprites at 1x and ``zoom`` x on neutral grey (and on the outline colour, to
see what a dark wall does to the silhouette), every plate at 1x with the sprites standing on its floor line and
the same view enlarged, and the concept crop. Sprites are pasted with nearest-neighbour scaling only; nothing is
smoothed. ``--columns`` restricts and reorders the columns and ``--labels`` renames them, which is how the blind
sheet (two columns, neutral labels) and the full sheet (with the raw reduction) come from one file.
"""
from __future__ import annotations

from pathlib import Path

from PIL import Image, ImageDraw

from .common import BG, GREY, WHITE, ToolkitError, grid_images, label, load_grid_file, load_json, repo_path, up

FORMAT = "pixelart-look-v1"
NEUTRAL = (128, 128, 128)
DARK = (27, 17, 36)


def _path(raw: str) -> Path:
    return Path(raw) if Path(raw).is_absolute() else repo_path(raw)


def _sprite(spec: dict) -> tuple[Image.Image, tuple[int, int]]:
    grid = load_grid_file(_path(spec["grid"]))
    img, pivot = grid_images(grid)[int(spec.get("frame", 0))], tuple(grid["pivot"])
    if spec.get("flip"):
        img, pivot = img.transpose(Image.Transpose.FLIP_LEFT_RIGHT), (img.width - 1 - pivot[0], pivot[1])
    return img, pivot


def _tinted(img: Image.Image, tint) -> Image.Image:
    if not tint or tuple(tint) == (1, 1, 1):
        return img
    r, g, b, a = img.split()
    chan = [c.point(lambda v, t=t: min(255, round(v * t))) for c, t in zip((r, g, b), tint)]
    return Image.merge("RGBA", (*chan, a))


def _trim(img: Image.Image, pivot, pad: int = 2):
    """Crop a frame to its opaque box (plus padding) so grey cells stay small; returns the image and new pivot."""
    box = img.getchannel("A").getbbox()
    if box is None:
        return img, pivot
    x0, y0 = max(box[0] - pad, 0), max(box[1] - pad, 0)
    x1, y1 = min(box[2] + pad, img.width), min(box[3] + pad, img.height)
    return img.crop((x0, y0, x1, y1)), (pivot[0] - x0, pivot[1] - y0)


def build(look: dict, columns: list[str] | None = None, labels: list[str] | None = None) -> Image.Image:
    if look.get("format") != FORMAT:
        raise ToolkitError(f"not a {FORMAT} file")
    cols = look["columns"]
    if columns:
        by_id = {c["id"]: c for c in cols}
        missing = [c for c in columns if c not in by_id]
        if missing:
            raise ToolkitError(f"look: unknown column(s) {missing}")
        cols = [dict(by_id[c]) for c in columns]
    if labels:
        if len(labels) != len(cols):
            raise ToolkitError("look: --labels needs one label per column")
        for c, text in zip(cols, labels):
            c["label"] = text
    sprites = [(c, *_sprite(c)) for c in cols]
    zoom = int(look.get("zoom", 4))
    pad, cap = 10, 14
    bands: list[Image.Image] = []

    # ---- band 1: on neutral grey and on the outline colour, 1x and zoomed, plus the concept crop
    trimmed = [(c, *_trim(img, piv)) for c, img, piv in sprites]
    cell_w = max(t[1].width for t in trimmed)
    cell_h = max(t[1].height for t in trimmed)
    concept = None
    if look.get("concept"):
        src = Image.open(_path(look["concept"]["image"])).convert("RGB").crop(tuple(look["concept"]["crop"]))
        k = (cell_h * zoom) / src.height
        concept = src.resize((max(1, round(src.width * k)), cell_h * zoom), Image.Resampling.LANCZOS)
    n = len(trimmed)
    one_w = n * (cell_w + 6) + 6
    big_w = n * (cell_w * zoom + 6) + 6
    width1 = pad + 2 * (one_w + pad) + 2 * (big_w + pad) + (concept.width + pad if concept else 0)
    band = Image.new("RGB", (width1, cell_h * zoom + cap * 2 + pad), BG)
    d = ImageDraw.Draw(band)
    x = pad
    for bg_col, k in ((NEUTRAL, 1), (DARK, 1), (NEUTRAL, zoom), (DARK, zoom)):
        w = n * (cell_w * k + 6) + 6
        panel = Image.new("RGBA", (w, cell_h * k + 6), bg_col + (255,))
        for i, (c, img, _piv) in enumerate(trimmed):
            big = up(img, k)
            panel.alpha_composite(big, (6 + i * (cell_w * k + 6) + (cell_w * k - big.width) // 2, 3 + cell_h * k - big.height))
            if k > 1:
                label(d, (x + 6 + i * (cell_w * k + 6), cap + cell_h * k + 8), c["label"], WHITE, 11)
        band.paste(panel.convert("RGB"), (x, cap + (cell_h * zoom - cell_h * k)))
        label(d, (x, 1), f"{k}x", GREY, 11)
        x += w + pad
    if concept:
        band.paste(concept, (x, cap))
        label(d, (x, 1), "concept crop (reference)", GREY, 11)
    bands.append(band)

    # ---- band 2: the plates
    ref = _sprite(look["scale_ref"]) if look.get("scale_ref") else None
    for plate in look.get("plates", []):
        base = Image.open(_path(plate["image"])).convert("RGBA")
        tint, floor_y = plate.get("tint"), int(plate["floor_y"])
        entries = []
        if ref and "scale_ref" in plate["slots"]:
            entries.append((ref[0], ref[1], plate["slots"]["scale_ref"], None))
        for c, img, piv in sprites:
            if c["id"] in plate["slots"]:
                entries.append((img, piv, plate["slots"][c["id"]], c["label"]))
        marks = []
        for img, piv, sx, text in entries:
            xs = sx if isinstance(sx, list) else [sx]
            for one in xs:
                base.alpha_composite(_tinted(img, tint), (one - piv[0], floor_y - piv[1]))
                if text:
                    marks.append((one, text))
        x0, x1 = plate.get("view", [0, base.width])
        y0, y1 = plate.get("rows", [floor_y - 110, floor_y + 22])
        view = base.crop((x0, y0, x1, y1)).convert("RGB")
        k = int(plate.get("zoom", 3))
        band = Image.new("RGB", (pad + view.width + pad + view.width * k + pad, view.height * k + cap * 2 + pad), BG)
        d = ImageDraw.Draw(band)
        label(d, (pad, 1), f"{plate.get('label', '')}: 1x (native 640x360)", GREY, 11)
        band.paste(view, (pad, cap))
        label(d, (pad + view.width + pad, 1), f"{k}x", GREY, 11)
        band.paste(up(view, k), (pad + view.width + pad, cap))
        for one, text in marks:
            label(d, (pad + view.width + pad + (one - x0) * k - 3 * len(text), cap + view.height * k + 1), text, WHITE, 11)
        bands.append(band)

    # pack the bands into rows no wider than ``max_width`` (the first band always starts a row)
    limit = max(int(look.get("max_width", 1500)), max(b.width for b in bands))
    rows: list[list[Image.Image]] = []
    for b in bands:
        if rows and len(rows) > 1 and sum(x.width for x in rows[-1]) + b.width <= limit:
            rows[-1].append(b)
        else:
            rows.append([b])
        if len(rows) == 1:
            rows.append([])
    rows = [r for r in rows if r]
    sheet = Image.new("RGB", (max(sum(b.width for b in r) for r in rows), sum(max(b.height for b in r) for r in rows)), BG)
    y = 0
    for r in rows:
        x = 0
        for b in r:
            sheet.paste(b, (x, y))
            x += b.width
        y += max(b.height for b in r)
    return sheet


def run(path: Path, out: Path, columns: list[str] | None = None, labels: list[str] | None = None) -> Path:
    sheet = build(load_json(path), columns, labels)
    out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out)
    return out
