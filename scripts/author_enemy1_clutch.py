#!/usr/bin/env python3
"""Authoring record for ENEMY-1: the egg clutch's eight frames (``docs/01-design/floor-01-remaining-enemies.md``
section 11.1, route C execution).

Route C (``docs/07-agents/pixel-art-pipeline.md``): the design step (ENEMY-D, Claude Opus) drew the three hero keys of
``scripts/author_enemyd_keys.py`` (intact, damaged, broken) and wrote the frame list; this script executes the other five
frames from those keys by the spec's rules, deterministically (no image-model raster, no tracing, no colour added, only keys
of ``scatterer-floor01-v1``). The three keys land unchanged as frames 0, 4 and 7.

    #  tag          ticks  pose
    0  intact       hold   key ``egg_clutch_intact`` unchanged
    1  intact_hit   4      key 0, every capsule 1 px down (mound unchanged), sheen ``h`` removed, shell ``s`` -> ``y`` on
                           the hit side half (the left half: the heroes come from the left)
    2  spawn        6      key 0, the front-centre capsule (x 15 to 25) 1 px up, its keel ``j`` -> ``y``
    3  spawn        6      frame 2 with that capsule's top 3 rows split open: a 2 px ``a``/``b`` slit, outline kept
    4  damaged      hold   key ``egg_clutch_damaged`` unchanged
    5  damaged_hit  4      key 4 treated as frame 1
    6  break        6      key 4 with the capsules cut at row 17, three 2 to 3 px shell shards (``s``, ``y``, ``K``) over the
                           mound, no sheen
    7  broken       hold   key ``egg_clutch_broken`` unchanged

Rules checked by ``tests/test_art_enemy1_clutch.py``: contact row 31 on every frame, nothing above row 5 (27 px), frames
1 to 3 and 5 keep the 42 px width, frame 6 is at most 20 px tall, no isolated pixel, the jab band (29 px and up) stays clear.
Reading note (ENEMY-Q28): section 11.1 puts frame 6's shards at "rows 8 to 14", which is 18 to 24 px over the floor and
breaks the same section's "frame 6 <= 20 px tall" rule; the height rule wins and the shards sit at rows 12 to 14.

    python3 scripts/author_enemy1_clutch.py            # grid + .ase + manifest
    python3 scripts/author_enemy1_clutch.py check      # the committed files equal this script's output
    python3 scripts/author_enemy1_clutch.py evidence   # docs/evidence/f01-warren/egg_clutch_contact_sheet_x4.png
"""
from __future__ import annotations

import hashlib
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import author_enemyd_keys as keys  # noqa: E402

STEM = "egg_clutch"
SRC = ROOT / "assets/source/props/floor01"
MANIFEST = ROOT / "assets/manifests/floor01_egg_clutch.json"
EVIDENCE = ROOT / "docs/evidence/f01-warren"
W, H = keys.CLUTCH
PIVOT = keys.CLUTCH_PIVOT
CAPSULE_ROWS = (5, 22)            # the capsule band; rows 23 and below are the mound (row 23 is its crust edge)
FRONT_CENTRE = (15, 25)           # the front-centre capsule's x range (spec section 11.1: "x 15 to 25")
FRONT_INDEX = 4                   # keys.UPRIGHT[4]: cx 20, top row 12, the capsule drawn in front of its neighbours
CUT_ROW = 17
SHARDS = [((13, 12), [(0, 0), (1, 0), (1, 1)], "s"),
          ((22, 12), [(0, 0), (1, 0)], "y"),
          ((30, 13), [(0, 0), (1, 0), (0, 1)], "K")]
TICKS = [0, 4, 6, 6, 0, 4, 6, 0]
TAGS = [("intact", 0, 0), ("intact_hit", 1, 1), ("spawn", 2, 3), ("damaged", 4, 4), ("damaged_hit", 5, 5),
        ("break", 6, 6), ("broken", 7, 7)]
HIT_HALF_X = W // 2


def grid_of(can: keys.Can) -> list[list[str | None]]:
    return [list(row) for row in can.px]


def copy(px):
    return [row[:] for row in px]


def hit_frame(key: keys.Can):
    """Frames 1 and 5: every capsule 1 px down (the capsule band moves, the mound stays), no sheen, the hit side's
    shell paled (``s`` -> ``y`` on the left half)."""
    px = grid_of(key)
    out = copy(px)
    top, bottom = CAPSULE_ROWS
    for y in range(top, bottom + 1):
        for x in range(W):
            out[y][x] = px[y - 1][x] if y > top else None
    for x in range(W):
        # The capsule bottoms sink 1 px into the mound's crust edge.
        out[bottom + 1][x] = px[bottom][x] if px[bottom][x] is not None else px[bottom + 1][x]
    for y in range(H):
        for x in range(W):
            if out[y][x] == "h":
                out[y][x] = "j"
            elif out[y][x] == "s" and x < HIT_HALF_X and y <= bottom + 1:
                out[y][x] = "y"
    return out


def _owner_cap_behind():
    """Replay the key's painting order (``keys.clutch("intact")``): the capsule that owns each visible pixel
    (``0``..``6``, ``"mound"``), the front-centre capsule drawn alone (its whole body, the part bedded in the crust
    included) and the canvas as it looks WITHOUT it (what its vacated pixels show)."""
    owner: dict[tuple[int, int], object] = {}
    behind, cap = keys.Can(*keys.CLUTCH), keys.Can(*keys.CLUTCH)
    for i, (cx, top, bottom, hw, lean) in enumerate(keys.UPRIGHT):
        m, centre = keys._capsule_mask(cx, top, bottom, hw, lean, None)
        for p in m:
            owner[p] = i
        shade = keys._capsule_shade(top, hw, centre)
        keys.paint(cap if i == FRONT_INDEX else behind, m, shade)
    mound = keys._mound_mask(flatten=0)
    for p in mound:
        owner[p] = "mound"
    keys.paint(behind, mound, keys._mound_shade(mound))
    return owner, cap, behind


def spawn_frames(key: keys.Can):
    """Frames 2 and 3: the front-centre capsule (x 15 to 25) rises 1 px out of the crust with its keel's ``j`` pixels
    paled to ``y``, then its top is split open by a 2 px ``a``/``b`` slit centred on the capsule. Only that capsule's
    own pixels move: its neighbours (the back-left capsule at x 15 to 16 included) and the front capsules that overlap
    it keep their pixels; the vacated pixels show what lies behind (the crust, the back capsules)."""
    px = grid_of(key)
    owner, cap, behind = _owner_cap_behind()
    x0, x1 = FRONT_CENTRE
    body = sorted((x, y) for y in range(cap.h) for x in range(x0, x1 + 1) if cap.px[y][x] is not None)
    top = min(y for (_, y) in body)
    f2 = copy(px)
    for (x, y), o in owner.items():
        if o == FRONT_INDEX and x0 <= x <= x1:
            f2[y][x] = behind.px[y][x]
    for (x, y) in body:
        o = owner.get((x, y - 1))
        if o == "mound" or (isinstance(o, int) and o > FRONT_INDEX):
            continue                                  # still bedded in the crust, or behind a front capsule
        k = cap.px[y][x]
        f2[y - 1][x] = "y" if (y <= top + 1 and k == "j") else k
    f3 = copy(f2)
    cx, _, bottom, _, lean = keys.UPRIGHT[FRONT_INDEX]
    for y in (top, top + 1):                          # the lifted capsule's rows 1 and 2 (row 0 is its crown)
        centre = cx + lean * (bottom - (y + 1))
        left = round(centre) - 1                      # a 2 px slit centred on the capsule
        for dx, k in ((0, "a"), (1, "b")):
            if f3[y][left + dx] not in (None, "K"):
                f3[y][left + dx] = k
    return f2, f3


def break_frame(key: keys.Can):
    """Frame 6: the damaged key with the capsules cut at row 17 (a dark cut edge), no sheen, three shell shards."""
    px = grid_of(key)
    out = copy(px)
    for y in range(0, CUT_ROW):
        for x in range(W):
            out[y][x] = None
    for x in range(W):
        if out[CUT_ROW][x] not in (None, "K") and px[CUT_ROW][x] is not None:
            out[CUT_ROW][x] = "K"
    for y in range(H):
        for x in range(W):
            if out[y][x] == "h":
                out[y][x] = "j"
    for (x, y), shape, k in SHARDS:
        for dx, dy in shape:
            out[y + dy][x + dx] = k
    return out


def frames() -> list[list[list[str | None]]]:
    intact, damaged, broken = keys.clutch_intact(), keys.clutch_damaged(), keys.clutch_broken()
    f2, f3 = spawn_frames(intact)
    return [grid_of(intact), hit_frame(intact), f2, f3, grid_of(damaged), hit_frame(damaged), break_frame(damaged),
            grid_of(broken)]


def grid() -> dict:
    imgs = frames()
    pal = [{"key": k, "name": n, "rgba": rgb + "ff"} for (k, rgb, n) in keys.SCAT_PALETTE
           if k in {c for img in imgs for row in img for c in row if c}]
    frame_list = []
    for img, ticks in zip(imgs, TICKS):
        frame_list.append({"duration_ms": round((ticks or 60) * 1000 / 60), "cels": {"main": ["".join(c or "." for c in row) for row in img]}})
    return {"format": "pixel-grid-v1", "canvas": [W, H], "pivot": list(PIVOT), "palette": pal, "layers": ["main"],
            "frames": frame_list,
            "tags": [{"name": n, "from": a, "to": b, "direction": "forward"} for (n, a, b) in TAGS]}


def manifest() -> dict:
    return {
        "schema_version": 1,
        "id": "floor01_egg_clutch_v1",
        "type": "decor_atlas",
        "source_path": f"assets/source/props/floor01/{STEM}.ase",
        "grid_source": f"assets/source/props/floor01/{STEM}.grid.json",
        "output_atlas": "generated/art/floor01_egg_clutch.png",
        "output_metadata": "generated/art/floor01_egg_clutch.json",
        "palette_id": "scatterer-floor01-v1",
        "frame_size": [W, H],
        "pivot": list(PIVOT),
        "animation_tags": [n for (n, _, _) in TAGS],
        "required_alpha": True,
        "owner": "AI-authored prop pixel art (fan-concept layer: the Brood Guardian's egg clutch; runtime role IP-neutral "
                 "destructible spawner prop). The three keys (intact, damaged, broken) designed and drawn by Claude "
                 "Opus (ENEMY-D); the other five frames executed by Claude Sonnet (ENEMY-1); independent top-tier review "
                 "pending",
        "tool_version": "LibreSprite=1.3 / Aseprite-compatible",
        "license": keys.LICENSE,
        "review_status": "prototype_fixture_unapproved",
        "provenance": {
            "origin": "Egg clutch runtime atlas (ENEMY-1, floor-01-remaining-enemies.md section 11.1): eight frames, the "
                      "three ENEMY-D keys unchanged (0, 4, 7) and five derived frames (hit flashes, the spawn twitch and "
                      "its slit, the break) built by rule from the keys; nothing cropped, traced or resampled from concept "
                      "art; no colour added; no text, logos, brands, faces or likenesses",
            "generator": "Deterministic authoring script scripts/author_enemy1_clutch.py written by an AI agent (keys by "
                         "Claude Opus in ENEMY-D, execution by Claude Sonnet in ENEMY-1); no image-model raster output",
            "generated_art": True,
            "publication_scope": keys.SCOPE,
            "input_reference_ids": [
                "floor01_egg_clutch_keys_v1 (the ENEMY-D keys, frames 0, 4 and 7)",
                "scatterer_floor01_v1_candidate (SCAT-01 palette)",
            ],
        },
        "egg_clutch": {
            "status": "executed in ENEMY-1, independent top-tier review pending; drawn by the warren presenter",
            "spec": "docs/01-design/floor-01-remaining-enemies.md",
            "frames": [{"index": i, "tag": next(n for (n, a, b) in TAGS if a <= i <= b), "ticks": t or None}
                       for i, t in enumerate(TICKS)],
            "key_frames": [0, 4, 7],
        },
    }


def pins() -> dict:
    return {i: hashlib.sha256(json.dumps(img).encode()).hexdigest() for i, img in enumerate(frames())}


def write() -> None:
    path = SRC / f"{STEM}.grid.json"
    path.write_text(json.dumps(grid(), indent=1) + "\n", encoding="utf-8")
    subprocess.run([sys.executable, str(ROOT / "scripts" / "pixel_grid_to_ase.py"), "build", str(path),
                    str(SRC / f"{STEM}.ase")], check=True)
    MANIFEST.write_text(json.dumps(manifest(), indent=1) + "\n", encoding="utf-8")
    print(f"{STEM}: {len(frames())} frames {W}x{H}")


def check() -> int:
    ok = (SRC / f"{STEM}.grid.json").read_text(encoding="utf-8") == json.dumps(grid(), indent=1) + "\n"
    ok &= MANIFEST.read_text(encoding="utf-8") == json.dumps(manifest(), indent=1) + "\n"
    print("OK" if ok else "DIFFERS")
    return 0 if ok else 1


def evidence() -> None:
    from PIL import Image

    palette = {k: tuple(int(rgb[i:i + 2], 16) for i in (1, 3, 5)) for (k, rgb, _) in keys.SCAT_PALETTE}
    scale, gap = 4, 6
    sheet = Image.new("RGBA", (len(frames()) * (W * scale + gap) + gap, H * scale + 2 * gap), (40, 36, 44, 255))
    for i, img in enumerate(frames()):
        tile = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        for y in range(H):
            for x in range(W):
                if img[y][x]:
                    tile.putpixel((x, y), palette[img[y][x]] + (255,))
        sheet.paste(tile.resize((W * scale, H * scale), Image.NEAREST), (gap + i * (W * scale + gap), gap))
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    sheet.save(EVIDENCE / "egg_clutch_contact_sheet_x4.png")
    print(EVIDENCE / "egg_clutch_contact_sheet_x4.png")


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "write"
    if cmd == "check":
        raise SystemExit(check())
    if cmd == "evidence":
        evidence()
    elif cmd == "pins":
        print(json.dumps(pins(), indent=1))
    else:
        write()
