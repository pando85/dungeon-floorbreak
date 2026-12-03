#!/usr/bin/env python3
"""Authoring record for ENEMY-2: the Copper Chopper's crash, smoke and dust frames
(``docs/01-design/floor-01-remaining-enemies.md`` section 11.2, route C execution).

Route C (``docs/07-agents/pixel-art-pipeline.md``): the design step (ENEMY-D, Claude Opus) drew the hero key
``chop_crash_burst_peak`` of ``scripts/author_enemyd_keys.py`` and wrote the frame list; this script executes the other
frames from that key by the spec's rules, deterministically (no image-model raster, no tracing, no colour added, only keys of
``chop-floor01-v0``). It reuses the key's own primitives (``_cloud``, ``_line``, ``paint``, the blob, spark and debris
parameters) so every frame shares the key's shading: dithered light, dark rim only on the shadowed lower right.

``chop_crash_vfx`` (80 x 64, pivot (64, 63) = the crash contact point on the floor at the wall face; mirror for a crash to
the left)::

    #  ticks  pose
    0  2      flash: the spark star alone at (61, 45), Y/w core, six rays Y/e/f, plus the floor skid
    1  4      build: sparks at full reach, dust bank to half width (x 30 to 63), no smoke column
    2  6      key ``chop_crash_burst_peak`` unchanged
    3  8      rise: smoke column 6 px higher and thinner at the base, dust bank settled 2 px, sparks gone, plate and
              bolt on the floor
    4  8      thin: smoke blobs halved with z dither, dust only on rows 56 to 63, tread on the floor

``chop_vfx_small`` (32 x 32 cells, pivot (16, 31))::

    exhaust_puff  3 frames, 4 ticks each  a 5, 7, then 9 px z/i puff drifting 3 px up and back, k rim lower right only
    wheel_dust    3 frames, 4 ticks each  a low u/t dust curl from the tyre, 4, 7, then 6 px tall, w crest on frame 1
    wreck_smoke   4 frames, 8 ticks each  a thin z/i column 18 to 24 px tall leaning back, one blob rising per frame (loop)

Rules checked by ``tests/test_art_enemy2_vfx.py``: only keys of the approved palette, the key lands unchanged as frame 2,
isolated pixels 0, no pixel right of the wall face except sparks (crash), the small cells' contact row is 31, the frame
sizes and tick tables are the spec's.

    python3 scripts/author_enemy2_vfx.py            # grids + .ase + manifests
    python3 scripts/author_enemy2_vfx.py check      # the committed files equal this script's output
    python3 scripts/author_enemy2_vfx.py evidence   # docs/evidence/f01-yard/chop_crash_vfx_contact_sheet_x4.png
"""
from __future__ import annotations

import json
import math
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import author_enemyd_keys as keys  # noqa: E402

SRC = ROOT / "assets/source/vfx/chopper"
MANIFESTS = ROOT / "assets/manifests"
EVIDENCE = ROOT / "docs/evidence/f01-yard"
CRASH_STEM = "chop_crash_vfx"
SMALL_STEM = "chop_vfx_small"
W, H = keys.VFX
PIVOT = keys.VFX_PIVOT
WALL_X = keys.VFX_PIVOT[0]
SMALL = (32, 32)
SMALL_PIVOT = (16, 31)

# The key's parameters (author_enemyd_keys.crash_vfx), read here as data.
SMOKE = [(52, 35, 8), (46, 28, 7), (54, 25, 5.5), (42, 20, 6.5), (49, 15, 5.5), (38, 11, 5), (45, 7, 4.5),
         (41, 4.5, 3)]
DUST = [(7, 59, 4.5), (15, 56, 6), (24, 53, 7.5), (34, 51, 8), (44, 50, 8), (54, 52, 7.5), (61, 55, 5.5)]
SPARK_ORIGIN = (61, 45)
SPARK_ENDS = [(50, 36), (54, 31), (59, 28), (63, 33), (47, 42), (66, 38)]
SPARK_KEYS = ["Y", "Y", "e", "f", "f"]
CRESTS = [(22, 46), (23, 46), (35, 42), (36, 42), (37, 42), (47, 41), (48, 41)]
SKID = [(65, 46), (66, 47), (67, 47)]

CRASH_TICKS = [2, 4, 6, 8, 8]
CRASH_TAGS = [("flash", 0, 0), ("build", 1, 1), ("peak", 2, 2), ("rise", 3, 3), ("thin", 4, 4)]
SMALL_TAGS = [("exhaust_puff", 0, 2, 4, "forward"), ("wheel_dust", 3, 5, 4, "forward"),
              ("wreck_smoke", 6, 9, 8, "forward")]
SMALL_TICKS = [4, 4, 4, 4, 4, 4, 8, 8, 8, 8]


def grid_of(can: keys.Can) -> list[list[str | None]]:
    return [list(row) for row in can.px]


def mix(a, b, t):
    return (round(a[0] + (b[0] - a[0]) * t), round(a[1] + (b[1] - a[1]) * t))


def sparks(c: keys.Can, reach: float, with_skid: bool = True) -> None:
    """The spark star and its six rays at ``reach`` of their full length (the key's parameters)."""
    c.put(62, 44, "w")
    for (dx, dy) in ((0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)):
        c.put(SPARK_ORIGIN[0] + dx, SPARK_ORIGIN[1] + dy, "Y" if (dx, dy) != (0, 0) else "w")
    for end in SPARK_ENDS:
        x1, y1 = mix(SPARK_ORIGIN, end, reach)
        keys._line(c, SPARK_ORIGIN[0], SPARK_ORIGIN[1], x1, y1, SPARK_KEYS)
    if with_skid:
        for (x, y) in SKID:
            c.put(x, y, "f")


def floor_and_wall(c: keys.Can, rim: bool = True) -> None:
    """The dust sits on the floor line, and the wall (x 64) stops smoke and dust: nothing but sparks crosses it."""
    for x in range(2, 66):
        if c.get(x, 63):
            c.put(x, 63, "k")
    if rim:
        for y in range(c.h):
            if c.get(WALL_X - 1, y):
                c.put(WALL_X - 1, y, "k")


def clip_wall(c: keys.Can) -> None:
    for y in range(c.h):
        for x in range(WALL_X, c.w):
            if c.px[y][x] in ("u", "t", "w", "k", "z", "i"):
                c.px[y][x] = None


def smoke(c: keys.Can, blobs, lit="z", mid="i", dark="k", seed="smoke") -> None:
    keys._cloud(c, blobs, lit, mid, dark, seed)


def dust(c: keys.Can, blobs, seed="dust") -> None:
    keys._cloud(c, blobs, "u", "t", "k", seed)


def drop_isolated(c: keys.Can, protect=()) -> None:
    """No isolated pixel (no 8-neighbour): the rule of the clutch and of this atlas."""
    for y in range(c.h):
        for x in range(c.w):
            if c.px[y][x] is None or (x, y) in protect:
                continue
            if not any(c.get(x + dx, y + dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1) if (dx, dy) != (0, 0)):
                c.px[y][x] = None


def plate_on_floor(c: keys.Can) -> None:
    """The torn copper plate lying on the floor (rows 58 to 62) and the nut on its bolt beside it."""
    plate = {(x, y) for y in range(58, 63) for x in range(20 + (62 - y) // 2, 29 + (62 - y) // 2)}
    keys.paint(c, plate, lambda x, y: "D" if y == 59 else ("C" if y < 61 else "c"))
    bolt = {(33, 61), (34, 61), (33, 62), (34, 62), (35, 62)}
    keys.paint(c, bolt, lambda x, y: "z", outline=None)
    c.put(33, 61, "w")
    c.put(35, 62, "i")


def tread_on_floor(c: keys.Can) -> None:
    tread = {(x, y) for x in range(9, 15) for y in range(61, 64) if not (y == 61 and x in (9, 14))}
    keys.paint(c, tread, lambda x, y: "k" if x % 2 else "i")


def frame_flash() -> keys.Can:
    c = keys.Can(W, H)
    sparks(c, 0.55)
    return c


def frame_build() -> keys.Can:
    c = keys.Can(W, H)
    dust(c, DUST[3:])
    for (x, y) in CRESTS:
        if c.get(x, y) == "u":
            c.put(x, y, "w")
    floor_and_wall(c)
    clip_wall(c)
    sparks(c, 1.0)
    drop_isolated(c)
    return c


def frame_rise() -> keys.Can:
    c = keys.Can(W, H)
    # The smoke column 6 px higher and thinner at the base (the two lowest billows shrink).
    order = sorted(range(len(SMOKE)), key=lambda i: -SMOKE[i][1])
    raised = []
    for i, (cx, cy, r) in enumerate(SMOKE):
        r2 = r * 0.7 if i in order[:2] else r
        raised.append((cx, cy - 6, r2))
    smoke(c, raised)
    # The dust bank settled 2 px.
    settled = [(cx, min(cy + 2, 61), r) for (cx, cy, r) in DUST]
    dust(c, settled, seed="dust2")
    floor_and_wall(c)
    clip_wall(c)
    plate_on_floor(c)
    drop_isolated(c)
    return c


def frame_thin() -> keys.Can:
    c = keys.Can(W, H)
    # The smoke halved (every billow at 55 per cent of its radius, 8 px higher), the mid tone dithered into z.
    thinned = [(cx, cy - 8, r * 0.55) for (cx, cy, r) in SMOKE]
    smoke(c, thinned, seed="smoke3")
    for y in range(H):
        for x in range(W):
            if c.px[y][x] == "i" and (x + y) % 2 == 0:
                c.px[y][x] = "z"
    # Dust only on rows 56 to 63: the bank flattens to a low band on the floor.
    dust(c, [(cx, cy + 7, r) for (cx, cy, r) in DUST], seed="dust3")
    for y in range(0, 56):
        for x in range(W):
            if c.px[y][x] in ("u", "t"):
                c.px[y][x] = None
    floor_and_wall(c)
    clip_wall(c)
    tread_on_floor(c)
    drop_isolated(c)
    return c


def crash_frames() -> list[keys.Can]:
    return [frame_flash(), frame_build(), keys.crash_vfx(), frame_rise(), frame_thin()]


# ---------------------------------------------------------------------------------------- the small cells
def disc(c: keys.Can, cx: float, cy: float, r: float, lit: str, mid: str, dark: str, rim: bool = True) -> None:
    """A round billow lit from the upper left: ``lit`` upper left, ``mid`` between (dithered where they meet),
    ``dark`` only on the shadowed lower-right rim (the key's shading rules, with no random wobble at this size)."""
    for y in range(int(cy - r) - 1, int(cy + r) + 2):
        for x in range(int(cx - r) - 1, int(cx + r) + 2):
            dx, dy = x + 0.5 - cx, y + 0.5 - cy
            d = math.hypot(dx, dy)
            if d > r:
                continue
            light = -(dx * 0.71 + dy * 0.71) / max(r, 1.0)
            k = lit if light > 0.35 else (mid if light > -0.1 else mid)
            if 0.1 < light <= 0.35 and (x + y) % 2 == 0:
                k = lit
            if rim and d > r - 1.0 and light <= -0.2:
                k = dark
            c.put(x, y, k)


def exhaust_puff() -> list[keys.Can]:
    out = []
    for i, d in enumerate((5, 7, 9)):
        c = keys.Can(*SMALL)
        # Drifting 3 px up and back (left) over the three frames.
        # Pixel-centre aligned (x.5), so a 5, 7 or 9 px diameter is exactly that wide.
        drift = (0, 1, 3)[i]
        disc(c, 22.5 - drift, 24.5 - drift, d / 2, "z", "i", "k")
        out.append(c)
    return out


def wheel_dust() -> list[keys.Can]:
    out = []
    # A low dust curl thrown back from the tyre: 4, then 7, then 6 px tall, rising from the contact row.
    spec = [([(14.5, 29.0, 2.0)], 4), ([(13.5, 27.5, 3.5), (18.5, 29.0, 2.0)], 7), ([(12.5, 28.0, 3.0), (17.5, 29.0, 2.0)], 6)]
    for i, (blobs, height) in enumerate(spec):
        c = keys.Can(*SMALL)
        for (cx, cy, r) in blobs:
            disc(c, cx, cy, r, "u", "t", "k", rim=False)
        bottom = max(y for y in range(c.h) for x in range(c.w) if c.px[y][x])
        for y in range(c.h):
            if y <= bottom - height:
                for x in range(c.w):
                    c.px[y][x] = None
        if i == 1:
            top = min(y for y in range(c.h) for x in range(c.w) if c.px[y][x])
            xs = [x for x in range(c.w) if c.px[top][x]]
            for x in xs[: max(1, len(xs) // 2)]:
                c.px[top][x] = "w"
        out.append(c)
    return out


def wreck_smoke() -> list[keys.Can]:
    out = []
    # A thin column of billows leaning back (left) as it rises, 18 to 24 px tall; each frame lifts the whole column
    # by a quarter of a billow spacing, the top billow thinning out and a new one growing at the foot.
    for k in range(4):
        c = keys.Can(*SMALL)
        for n in range(6):
            cx = 17.0 - 0.9 * n - 0.2 * k
            cy = 28.0 - 4.0 * n - k
            r = 2.4 - 0.2 * n
            if n == 5:
                r = 1.3 - 0.2 * k
            if r < 0.9:
                continue
            disc(c, cx, cy, r, "z", "i", "k", rim=n < 5)
        out.append(c)
    return out


def small_frames() -> list[keys.Can]:
    return exhaust_puff() + wheel_dust() + wreck_smoke()


# ------------------------------------------------------------------------------------------------ files
def grid_json(frames: list[keys.Can], ticks: list[int], tags, pivot) -> dict:
    used = {k for img in frames for row in img.px for k in row if k}
    pal = [{"key": k, "name": n, "rgba": rgb + "ff"} for (k, rgb, n) in keys.CHOP_PALETTE if k in used]
    return {"format": "pixel-grid-v1", "canvas": [frames[0].w, frames[0].h], "pivot": list(pivot), "palette": pal,
            "layers": ["main"],
            "frames": [{"duration_ms": round(t * 1000 / 60), "cels": {"main": ["".join(k or "." for k in row)
                                                                              for row in img.px]}}
                       for img, t in zip(frames, ticks)],
            "tags": tags}


def crash_grid() -> dict:
    tags = [{"name": n, "from": a, "to": b, "direction": "forward"} for (n, a, b) in CRASH_TAGS]
    return grid_json(crash_frames(), CRASH_TICKS, tags, PIVOT)


def small_grid() -> dict:
    tags = [{"name": n, "from": a, "to": b, "direction": d} for (n, a, b, _, d) in SMALL_TAGS]
    return grid_json(small_frames(), SMALL_TICKS, tags, SMALL_PIVOT)


def manifest(stem: str) -> dict:
    crash = stem == CRASH_STEM
    return {
        "schema_version": 1,
        "id": "chop_crash_vfx_v1" if crash else "chop_vfx_small_v1",
        "type": "vfx_animation",
        "source_path": f"assets/source/vfx/chopper/{stem}.ase",
        "grid_source": f"assets/source/vfx/chopper/{stem}.grid.json",
        "output_atlas": f"generated/art/{stem}.png",
        "output_metadata": f"generated/art/{stem}.json",
        "palette_id": "chop-floor01-v0",
        "frame_size": list(keys.VFX if crash else SMALL),
        "pivot": list(PIVOT if crash else SMALL_PIVOT),
        "animation_tags": [n for (n, _, _) in CRASH_TAGS] if crash else [n for (n, *_rest) in SMALL_TAGS],
        "required_alpha": True,
        "owner": "AI-authored VFX pixel art (fan-concept layer: the Copper Chopper's crash, smoke and dust; runtime role "
                 "IP-neutral sidecar_ram wreck VFX). The hero key (the crash burst peak) designed and drawn by Claude "
                 "Opus (ENEMY-D); the other frames executed by Claude Sonnet (ENEMY-2); independent top-tier review "
                 "pending",
        "tool_version": "LibreSprite=1.3 / Aseprite-compatible",
        "license": keys.LICENSE,
        "review_status": "prototype_fixture_unapproved",
        "provenance": {
            "origin": ("Crash VFX runtime atlas (ENEMY-2, floor-01-remaining-enemies.md section 11.2): five frames, the "
                       "ENEMY-D key unchanged as frame 2 and four derived frames (flash, build, rise, thin) built by "
                       "rule from the key's own primitives" if crash else
                       "Chopper small VFX atlas (ENEMY-2, floor-01-remaining-enemies.md section 11.2): the exhaust puff, "
                       "the wheel dust and the wreck smoke loop, built by rule from the ENEMY-D key's cloud primitives")
                      + "; nothing cropped, traced or resampled from concept art; no colour added; no text, logos, "
                        "brands, faces or likenesses",
            "generator": "Deterministic authoring script scripts/author_enemy2_vfx.py written by an AI agent (key by "
                         "Claude Opus in ENEMY-D, execution by Claude Sonnet in ENEMY-2); no image-model raster output",
            "generated_art": True,
            "publication_scope": keys.SCOPE,
            "input_reference_ids": [
                "chop_crash_vfx_key_v1 (the ENEMY-D key, frame 2)",
                "goblin_copper_chopper_candidate_v1 (CHOP-01 palette)",
            ],
        },
        "chop_vfx": {
            "status": "executed in ENEMY-2, independent top-tier review pending; drawn by the yard presenter",
            "spec": "docs/01-design/floor-01-remaining-enemies.md",
            "frames": ([{"index": i, "tag": next(n for (n, a, b) in CRASH_TAGS if a <= i <= b), "ticks": t}
                        for i, t in enumerate(CRASH_TICKS)] if crash else
                       [{"index": i, "tag": next(n for (n, a, b, *_r) in SMALL_TAGS if a <= i <= b), "ticks": t}
                        for i, t in enumerate(SMALL_TICKS)]),
            "key_frames": [2] if crash else [],
        },
    }


def write() -> None:
    SRC.mkdir(parents=True, exist_ok=True)
    for stem, grid in ((CRASH_STEM, crash_grid()), (SMALL_STEM, small_grid())):
        path = SRC / f"{stem}.grid.json"
        path.write_text(json.dumps(grid, indent=1) + "\n", encoding="utf-8")
        subprocess.run([sys.executable, str(ROOT / "scripts" / "pixel_grid_to_ase.py"), "build", str(path),
                        str(SRC / f"{stem}.ase")], check=True)
        (MANIFESTS / f"{stem}.json").write_text(json.dumps(manifest(stem), indent=1) + "\n", encoding="utf-8")
        print(f"{stem}: {len(grid['frames'])} frames {grid['canvas']}")


def check() -> int:
    ok = True
    for stem, grid in ((CRASH_STEM, crash_grid()), (SMALL_STEM, small_grid())):
        ok &= (SRC / f"{stem}.grid.json").read_text(encoding="utf-8") == json.dumps(grid, indent=1) + "\n"
        ok &= (MANIFESTS / f"{stem}.json").read_text(encoding="utf-8") == json.dumps(manifest(stem), indent=1) + "\n"
    print("OK" if ok else "DIFFERS")
    return 0 if ok else 1


def evidence() -> None:
    from PIL import Image

    palette = {k: tuple(int(rgb[i:i + 2], 16) for i in (1, 3, 5)) for (k, rgb, _) in keys.CHOP_PALETTE}
    scale, gap = 4, 6
    sheets = [("crash", crash_frames()), ("small", small_frames())]
    width = max(len(f) * (f[0].w * scale + gap) + gap for _, f in sheets)
    height = sum(f[0].h * scale + 2 * gap for _, f in sheets)
    sheet = Image.new("RGBA", (width, height), (62, 56, 70, 255))
    y = 0
    for _, frames in sheets:
        for i, img in enumerate(frames):
            tile = Image.new("RGBA", (img.w, img.h), (0, 0, 0, 0))
            for yy in range(img.h):
                for xx in range(img.w):
                    if img.px[yy][xx]:
                        tile.putpixel((xx, yy), palette[img.px[yy][xx]] + (255,))
            sheet.paste(tile.resize((img.w * scale, img.h * scale), Image.NEAREST), (gap + i * (img.w * scale + gap), y + gap))
        y += frames[0].h * scale + 2 * gap
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    out = EVIDENCE / "chop_crash_vfx_contact_sheet_x4.png"
    sheet.save(out)
    print(out)


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "write"
    if cmd == "check":
        raise SystemExit(check())
    if cmd == "evidence":
        evidence()
    else:
        write()
