#!/usr/bin/env python3
"""ROOM-SHOTS: the art-review pictures of a Floor 1 room, from the real game binary.

One command writes what an art designer or reviewer needs in order to judge a room as the
player sees it (art audit 2026-12-15, rules 14 to 16): stills, a motion strip, the squint
image and a value report. `--all` also writes the 20-room floor contact sheet.

    python3 scripts/room_shots.py hazards
    python3 scripts/room_shots.py boiler juicer --out /tmp/shots
    python3 scripts/room_shots.py --all --jobs 4 --out /tmp/floor
    python3 scripts/room_shots.py juicer --fight-tick 630
    python3 scripts/room_shots.py yard --ticks 150:3:20        # strip window FIRST:STEP:COUNT

Per room, under OUT/<room>/:

    start.png, start_2x.png   the start view (tick --start-tick), native 640x360 and 2x
    fight.png, fight_2x.png   the main fight view (the middle frame of the strip)
    strip_1x.png, strip_3x.png  --strip-count frames every --strip-step ticks around the fight
                              tick, cropped around the hero, native and 3x nearest neighbour
    frames/frame_*.png        the full strip frames (the input scripts/room_gif.py takes)
    timeline.png              one thumbnail per --coarse-step ticks of the whole scripted run
    squint.png                the fight still as 80x45 grayscale, shown at 8x (the squint test)
    fight_scale3.png          the fight tick again at --full-scale (default 3: 1920x1080, the output the
                              player sees, with the lighting pass per output pixel; ADR-0007)
    value_report.json / .md   luma of the frame bands and of the actors against their surround
    coarse.log, strip.log     the two game runs
and under OUT/: floor_value_report.md and, with --all (or several rooms), floor_contact_sheet.png
(the fight stills in run order) and floor_contact_sheet_small.png.

How it runs the game. Two window launches per room, each on a private, explicitly numbered
Xvfb display that this script starts and stops itself (never the desktop, never `xvfb-run -a`,
whose automatic numbering races when captures run in parallel). Every launch is
`floor01_scene --no-save --scene f01_late --f01-room ROOM --scale 1 --capture-sequence ...
--no-audio --no-record` plus the room's scripted pilot, with FLOORBREAK_AUDIO=off and
FLOORBREAK_SAVE=off in its environment. The first launch captures the timeline and prints every
COMBAT_EVENT of the run; the fight tick is the centre of the densest stretch of combat events
(`--fight-tick` or `--ticks` override it; a room with no fight uses the middle of its run). The
second launch captures the strip around that tick. The pilot of each room is in `PILOTS` below:
the binary takes a different pilot flag per room family, and this table hides that.

What the value report measures, and what it cannot. The capture path exposes no actor mask and
no sprite rectangle. It prints the controlled hero's position and the camera
(FLOOR1_SCENE_STATE) and the x of common enemies and of a boss (COMBAT_STATE), nothing else.
So the report gives:
  * frame bands (exact): luma of the wall above the lane, the lane band and the floor band, and
    where the brightest 5 % of the pixels are (does the background outshine the lane?);
  * the hero box (located, not masked): a 24x52 box at the logged position, refined and verified
    by finding Carl's shoe colour in the frame, because the presented camera can lead the logged
    one by tens of pixels. Box luma against a 32 px ring around it. A box contains background
    pixels between the limbs, so its contrast is a lower bound on the sprite's;
  * enemy and boss boxes (approximate, flagged): x from the log with the hero's camera shift, y
    assumed on the hero's floor line, a nominal box size. Enemies on platforms or in the air are
    measured wrongly; treat these numbers as a hint.
It does not give a per-sprite contrast. That needs a mask from the sprite layer (an "actors
only" capture in the binary), which does not exist yet.

Needs: the built binary (`--bin`, or $BIN, else target/release or target/debug under the
repository), the exported atlases in generated/art (`bash scripts/export_assets.sh`), Xvfb and
Pillow. `--root DIR` names the checkout the game runs in (default: the one this script is in).
Writes only under --out (default: a new directory under the system temporary directory, printed
at the end).
"""
from __future__ import annotations

import argparse
import json
import os
import queue
import re
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image, ImageDraw

# CAMPAIGN-SAVE-01 (ADR-0013): no script that launches the game can write a campaign save.
os.environ["FLOORBREAK_SAVE"] = "off"
os.environ["FLOORBREAK_AUDIO"] = "off"

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = "assets/levels/f01_late/manifest.json"

# The scripted pilot of each f01_late room (the binary refuses a pilot in the wrong room).
# `()` means the room has no pilot: the hero stands at the entry.
PILOTS: dict[str, tuple[str, ...]] = {
    "act1_chase": ("--act1-pilot", "walk"),
    "act1_shore": ("--act1-pilot", "strike"),
    "act1_guild": ("--act1-pilot", "walk"),
    "corral": ("--room-pilot", "corral"),
    "rest_refuge": ("--rest-pilot", "walk"),
    "warren": ("--warren-pilot", "carl"),
    "hoarder": ("--room-pilot", "direct"),
    "boiler": ("--room-pilot", "direct"),
    "dozer": ("--room-pilot", "dozer:run"),
    "yard": ("--yard-pilot", "carl"),
    "hazards": ("--room-pilot", "direct"),
    "ring_court": ("--ring-pilot",),
    "ring_split": ("--ring-pilot",),
    "rest_camp": ("--rest-pilot", "walk"),
    "trog_run": ("--trog-pilot", "carl"),
    "trog_strength": (),
    "juicer": ("--room-pilot", "juicer"),
    "rest_aftermath": ("--rest-pilot", "punch"),
    "mastery": ("--room-pilot", "mastery"),
    "bos": ("--room-pilot", "bos"),
}

VIEW_W, VIEW_H = 640, 360
# Rows of the native frame that are not the room: the HUD plates above, the dark band under the deck.
HUD_ROWS = 58
DECK_BOTTOM_ROW = 316
# Measured on main af8fa686 in all 20 rooms: the last opaque row of the hero sprite plus the
# logged hero y is 404 (a hero standing on the main floor, y 118, has its feet on row 286).
FOOT_ROW_PLUS_Y = 404
LANE_HEIGHT = 64
HERO_BOX = (24, 52)
ENEMY_BOX = (32, 40)
BOSS_BOX = (96, 100)
RING_PX = 32
# Rec. 709 luma weights on the encoded sRGB values (0..255), as a Pillow RGB-to-L matrix.
LUMA_MATRIX = (0.2126, 0.7152, 0.0722, 0)
SQUINT_SIZE = (80, 45)
SQUINT_ZOOM = 8
STRIP_CROP = (144, 120)  # width, height of a strip tile; the feet sit 16 px above its bottom
STRIP_FOOT_MARGIN = 16
# Combat events that are a blow landing count three times when the fight tick is chosen.
HEAVY_EVENTS = {"hit", "hero_hurt", "boss_hurt", "boss_strike", "enemy_defeated", "blast",
                "shore_hit", "prop_hit", "rack_hit", "boss_crash"}

SCENE_STATE = re.compile(
    r"^FLOOR1_SCENE_STATE tick=(\d+) hero=(-?[\d.]+),(-?[\d.]+) cam=(-?\d+),(-?\d+)")
COMBAT_STATE = re.compile(r"^COMBAT_STATE .*?\btick=(\d+) ")
COMBAT_EVENT = re.compile(r"^COMBAT_EVENT tick=(\d+) kind=(\w+)")
CAPTURE = re.compile(r"^FLOOR1_CAPTURE index=(\d+) tick=(\d+) file=(.+)$")
ACTOR = re.compile(r"\b[el]\d+=(-?[\d.]+)/(\d+)")
BOSS_X = re.compile(r"\bboss_x=(-?[\d.]+)")


# ----------------------------------------------------------------------------- pure parts

def parse_sequence(text: str) -> tuple[int, int, int]:
    """`FIRST:STEP:COUNT`, the shape of the binary's --capture-sequence."""
    parts = text.split(":")
    if len(parts) != 3 or not all(p.isdigit() for p in parts):
        raise ValueError(f"bad tick sequence {text!r} (expected FIRST:STEP:COUNT)")
    first, step, count = (int(p) for p in parts)
    if step < 1 or not 1 <= count <= 1000:
        raise ValueError(f"bad tick sequence {text!r} (STEP at least 1, COUNT 1..1000)")
    return first, step, count


def manifest_rooms(root: Path) -> list[dict]:
    """The rooms of the floor run, in run order (`id` and `title`)."""
    data = json.loads((root / MANIFEST).read_text(encoding="utf-8"))
    return [{"id": row["id"], "title": row.get("title", row["id"])} for row in data["rooms"]]


def game_command(binary: Path, room: str, sequence: tuple[int, int, int], capture_dir: Path,
                 scale: int = 1) -> list[str]:
    """The launch line. `--no-save` comes right after the binary (tests/test_scripts_no_save.py)."""
    if room not in PILOTS:
        raise KeyError(f"no pilot entry for room {room!r}: add it to PILOTS in scripts/room_shots.py")
    first, step, count = sequence
    return [str(binary), "--no-save", "--scene", "f01_late", "--f01-room", room, "--scale", str(scale),
            "--capture-sequence", f"{first}:{step}:{count}", "--capture-dir", str(capture_dir),
            "--no-audio", "--no-record", *PILOTS[room]]


def game_env(display: int, base: dict[str, str] | None = None) -> dict[str, str]:
    """The environment of a launch: silent, no save, the private display only."""
    env = dict(os.environ if base is None else base)
    env["FLOORBREAK_SAVE"] = "off"
    env["FLOORBREAK_AUDIO"] = "off"
    env["DISPLAY"] = f":{display}"
    env.pop("WAYLAND_DISPLAY", None)
    return env


def parse_log(text: str) -> dict:
    """What a capture run printed: the scene state and actors per tick, the combat events, the frames."""
    scene: dict[int, dict] = {}
    actors: dict[int, dict] = {}
    events: list[tuple[int, str]] = []
    frames: list[tuple[int, int, str]] = []
    for line in text.splitlines():
        match = SCENE_STATE.match(line)
        if match:
            tick, x, y, left, top = match.groups()
            scene[int(tick)] = {"hero_x": float(x), "hero_y": float(y), "cam_left": int(left), "cam_top": int(top)}
            continue
        match = COMBAT_STATE.match(line)
        if match:
            enemies = [{"x": float(x), "hp": int(hp)} for x, hp in ACTOR.findall(line)]
            boss = BOSS_X.search(line)
            actors[int(match.group(1))] = {"enemies": enemies, "boss_x": float(boss.group(1)) if boss else None}
            continue
        match = COMBAT_EVENT.match(line)
        if match:
            events.append((int(match.group(1)), match.group(2)))
            continue
        match = CAPTURE.match(line)
        if match:
            frames.append((int(match.group(1)), int(match.group(2)), match.group(3).strip()))
    return {"scene": scene, "actors": actors, "events": events, "frames": frames,
            "done": "FLOOR1_CAPTURE_SEQUENCE_DONE" in text}


def pick_fight_tick(events: list[tuple[int, str]], first_tick: int, last_tick: int, window: int) -> tuple[int, str]:
    """The centre of the `window` ticks with the most combat (blows count three times), else the
    middle of the run. Returns the tick and how it was chosen."""
    weighted = [(tick, 3 if kind in HEAVY_EVENTS else 1) for tick, kind in events if first_tick <= tick <= last_tick]
    best_score, best_start = 0, first_tick
    for start in sorted({tick for tick, _ in weighted}):
        score = sum(weight for tick, weight in weighted if start <= tick < start + window)
        if score > best_score:
            best_score, best_start = score, start
    if best_score < 3:
        return first_tick + (last_tick - first_tick) // 2, "middle of the run (no fight found)"
    return min(last_tick, best_start + window // 2), f"densest combat window (score {best_score})"


def luma_image(image: Image.Image) -> Image.Image:
    """Rec. 709 luma of the encoded pixel values, 0..255, as an L image."""
    return image.convert("RGB").convert("L", LUMA_MATRIX)


def clip_box(box: tuple[int, int, int, int], bounds: tuple[int, int, int, int]) -> tuple[int, int, int, int]:
    return (max(box[0], bounds[0]), max(box[1], bounds[1]), min(box[2], bounds[2]), min(box[3], bounds[3]))


def hist_stats(hist: list[int]) -> dict:
    total = sum(hist)
    if total == 0:
        return {"pixels": 0, "mean": None, "p10": None, "p90": None}

    def percentile(share: float) -> int:
        target, seen = share * total, 0
        for value, count in enumerate(hist):
            seen += count
            if seen >= target:
                return value
        return 255

    mean = sum(value * count for value, count in enumerate(hist)) / total
    return {"pixels": total, "mean": round(mean, 1), "p10": percentile(0.10), "p90": percentile(0.90)}


def box_hist(luma: Image.Image, box: tuple[int, int, int, int]) -> list[int]:
    if box[2] <= box[0] or box[3] <= box[1]:
        return [0] * 256
    return luma.crop(box).histogram()


def box_against_ring(luma: Image.Image, box: tuple[int, int, int, int], ring: int = RING_PX,
                     bounds: tuple[int, int, int, int] | None = None) -> dict:
    """Luma of a box and of the `ring` px frame around it (both clipped to `bounds`), and their
    difference. `delta` is box mean minus ring mean; `abs_delta` is the readability number."""
    bounds = bounds or (0, 0, luma.width, luma.height)
    inner = clip_box(box, bounds)
    outer = clip_box((box[0] - ring, box[1] - ring, box[2] + ring, box[3] + ring), bounds)
    inner_hist, outer_hist = box_hist(luma, inner), box_hist(luma, outer)
    ring_hist = [o - i for o, i in zip(outer_hist, inner_hist)]
    box_stats, ring_stats = hist_stats(inner_hist), hist_stats(ring_hist)
    delta = None
    if box_stats["mean"] is not None and ring_stats["mean"] is not None:
        delta = round(box_stats["mean"] - ring_stats["mean"], 1)
    return {"box": list(inner), "box_luma": box_stats, "ring_luma": ring_stats, "delta": delta,
            "abs_delta": None if delta is None else abs(delta)}


def band_report(luma: Image.Image, foot_row: int) -> dict:
    """The three bands of the room picture and where the brightest 5 % of its pixels are."""
    lane_top = max(HUD_ROWS, foot_row - LANE_HEIGHT + 1)
    lane_bottom = min(DECK_BOTTOM_ROW, foot_row + 1)
    rows = {"upper_wall": (HUD_ROWS, lane_top), "lane": (lane_top, lane_bottom), "floor": (lane_bottom, DECK_BOTTOM_ROW)}
    hists = {name: box_hist(luma, (0, top, luma.width, bottom)) for name, (top, bottom) in rows.items()}
    whole = [sum(values) for values in zip(*hists.values())]
    total = sum(whole)
    threshold, seen = 255, 0
    for value in range(255, -1, -1):
        seen += whole[value]
        if seen >= 0.05 * total:
            threshold = value
            break
    bright_total = sum(whole[threshold:]) or 1
    bands = {}
    for name, hist in hists.items():
        stats = hist_stats(hist)
        area_share = stats["pixels"] / total if total else 0.0
        bright_share = sum(hist[threshold:]) / bright_total
        bands[name] = {"rows": list(rows[name]), "luma": stats, "area_share": round(area_share, 3),
                       "bright_share": round(bright_share, 3),
                       "bright_density": round(bright_share / area_share, 2) if area_share else None}
    return {"bright_threshold_luma": threshold, "bands": bands}


def is_shoe_pixel(r: int, g: int, b: int) -> bool:
    """Carl's shoe pink as the lit frame shows it (atlas 226,61,154; about 216,59,160 in the scene)."""
    return r > 190 and g < 90 and 120 < b < 200


def locate_hero(image: Image.Image, predicted_x: float, foot_row: int, search: int = 110) -> dict:
    """Find the hero's feet near the logged position by Carl's shoe colour. The logged camera is
    the simulation's; the presented one can lead it, so x is refined and the shift is reported."""
    rgb = image.convert("RGB")
    left = max(0, int(predicted_x) - search)
    right = min(rgb.width, int(predicted_x) + search)
    top, bottom = max(0, foot_row - 7), min(rgb.height, foot_row + 2)
    if right <= left or bottom <= top:
        return {"located": False, "why": "the logged position is outside the view"}
    pixels = rgb.crop((left, top, right, bottom)).load()
    columns = [x for x in range(right - left) if any(is_shoe_pixel(*pixels[x, y]) for y in range(bottom - top))]
    if len(columns) < 3:
        return {"located": False, "why": "Carl's shoe colour was not found at the logged feet"}
    # The run of shoe columns nearest the prediction (a pink HUD or prop pixel elsewhere is ignored).
    runs, start = [], columns[0]
    for previous, current in zip(columns, columns[1:] + [None]):
        if current is None or current - previous > 12:
            runs.append((start, previous))
            start = current
    centre = min(((a + b) / 2 + left for a, b in runs), key=lambda c: abs(c - predicted_x))
    return {"located": True, "x": round(centre, 1), "shift_px": round(centre - predicted_x, 1)}


def value_report(image: Image.Image, scene: dict | None, actors: dict | None, floor_foot_row: int | None) -> dict:
    """The value report of one fight still. See the module docstring for what is exact and what is not."""
    luma = luma_image(image)
    bounds = (0, HUD_ROWS, luma.width, DECK_BOTTOM_ROW)
    report: dict = {
        "luma": "Rec. 709 weights on encoded sRGB values, 0..255",
        "actor_masks": "not available from the capture path: boxes, not sprite masks",
    }
    if scene is None:
        report["note"] = "the run printed no FLOOR1_SCENE_STATE for this tick: bands use the main floor line"
    hero_foot = FOOT_ROW_PLUS_Y - round(scene["hero_y"]) if scene else FOOT_ROW_PLUS_Y - 118
    floor_foot = floor_foot_row if floor_foot_row is not None else hero_foot
    report["floor_foot_row"] = floor_foot
    report.update(band_report(luma, floor_foot))
    hero: dict = {"method": "logged position, refined and verified by Carl's shoe colour; a 24x52 box, not a mask"}
    shift = 0.0
    if scene is None:
        hero.update({"located": False, "why": "no logged position"})
    else:
        predicted = scene["hero_x"] - scene["cam_left"]
        found = locate_hero(image, predicted, hero_foot)
        hero.update({"logged_screen_x": round(predicted, 1), "foot_row": hero_foot, **found})
        if found["located"]:
            shift = found["shift_px"]
            width, height = HERO_BOX
            x0 = round(found["x"] - width / 2)
            hero.update(box_against_ring(luma, (x0, hero_foot - height + 1, x0 + width, hero_foot + 1), bounds=bounds))
    report["hero"] = hero
    others = []
    if scene is not None and actors is not None:
        def add(kind: str, world_x: float, size: tuple[int, int]) -> None:
            screen_x = world_x - scene["cam_left"] + shift
            if not 0 <= screen_x < VIEW_W:
                return
            x0 = round(screen_x - size[0] / 2)
            entry = {"kind": kind, "screen_x": round(screen_x, 1), "approximate": True}
            entry.update(box_against_ring(luma, (x0, floor_foot - size[1] + 1, x0 + size[0], floor_foot + 1), bounds=bounds))
            others.append(entry)
        for enemy in actors["enemies"]:
            if enemy["hp"] > 0:
                add("enemy", enemy["x"], ENEMY_BOX)
        if actors["boss_x"] is not None:
            add("boss", actors["boss_x"], BOSS_BOX)
    report["enemies"] = {
        "method": "x from COMBAT_STATE plus the hero's camera shift; y assumed on the hero's floor line; "
                  "nominal box sizes. Approximate: the binary prints no y and no sprite size",
        "in_view": others,
    }
    return report


def squint(image: Image.Image) -> tuple[Image.Image, Image.Image]:
    """The squint test: the still as 80x45 grayscale (box filter), and that shown at 8x."""
    small = luma_image(image).resize(SQUINT_SIZE, Image.Resampling.BOX)
    large = small.resize((SQUINT_SIZE[0] * SQUINT_ZOOM, SQUINT_SIZE[1] * SQUINT_ZOOM), Image.Resampling.NEAREST)
    return small, large


def zoom(image: Image.Image, factor: int) -> Image.Image:
    return image.resize((image.width * factor, image.height * factor), Image.Resampling.NEAREST)


def strip_crop_box(centre_x: float, foot_row: int) -> tuple[int, int, int, int]:
    width, height = STRIP_CROP
    left = int(min(max(centre_x - width / 2, 0), VIEW_W - width))
    bottom = min(VIEW_H, foot_row + 1 + STRIP_FOOT_MARGIN)
    top = max(0, bottom - height)
    return (left, top, left + width, top + height)


def tile(images: list[Image.Image], columns: int, labels: list[str] | None = None,
         background: tuple[int, int, int] = (16, 14, 22)) -> Image.Image:
    width, height = images[0].size
    rows = (len(images) + columns - 1) // columns
    sheet = Image.new("RGB", (columns * width, rows * height), background)
    draw = ImageDraw.Draw(sheet)
    for index, image in enumerate(images):
        x, y = (index % columns) * width, (index // columns) * height
        sheet.paste(image.convert("RGB"), (x, y))
        if labels:
            draw.rectangle((x, y, x + 6 * len(labels[index]) + 5, y + 11), fill=(0, 0, 0))
            draw.text((x + 2, y), labels[index], fill=(255, 235, 120))
    return sheet


def format_report(room: str, title: str, facts: dict, report: dict) -> str:
    def luma(stats: dict) -> str:
        return "n/a" if stats["mean"] is None else f"{stats['mean']} (p10 {stats['p10']}, p90 {stats['p90']})"

    lines = [f"# Value report: {room} ({title})", "",
             f"Fight still at tick {facts['fight_tick']} ({facts['fight_tick_source']}); start still at tick "
             f"{facts['start_tick']}; strip {facts['strip_sequence']}; pilot `{facts['pilot'] or 'none'}`.", "",
             f"Luma: {report['luma']}. Actor masks: {report['actor_masks']}.", "",
             "## Frame bands (exact)", "",
             "| Band | Rows | Mean luma (p10, p90) | Share of area | Share of the brightest 5 % | Bright density |",
             "| --- | --- | --- | --- | --- | --- |"]
    for name, band in report["bands"].items():
        lines.append(f"| {name} | {band['rows'][0]}..{band['rows'][1] - 1} | {luma(band['luma'])} | "
                     f"{band['area_share']} | {band['bright_share']} | {band['bright_density']} |")
    lines += ["", "A bright density above 1 means the band holds more of the brightest pixels than its area: "
              "the lane should have the highest, the upper wall the lowest.", "", "## Hero box (located, not masked)", ""]
    hero = report["hero"]
    if hero.get("located"):
        lines += [f"Found at screen x {hero['x']} (logged {hero['logged_screen_x']}, camera shift {hero['shift_px']} px), "
                  f"feet on row {hero['foot_row']}.", "",
                  f"- box luma: {luma(hero['box_luma'])}", f"- ring luma ({RING_PX} px around): {luma(hero['ring_luma'])}",
                  f"- delta: {hero['delta']} (absolute {hero['abs_delta']})"]
    else:
        lines.append(f"Not measured: {hero.get('why', 'unknown')}.")
    lines += ["", "## Enemy and boss boxes (approximate)", "", report["enemies"]["method"] + ".", ""]
    if report["enemies"]["in_view"]:
        lines += ["| Kind | Screen x | Box luma | Ring luma | Delta |", "| --- | --- | --- | --- | --- |"]
        for entry in report["enemies"]["in_view"]:
            lines.append(f"| {entry['kind']} | {entry['screen_x']} | {luma(entry['box_luma'])} | "
                         f"{luma(entry['ring_luma'])} | {entry['delta']} |")
    else:
        lines.append("None in view at the fight tick (or the room prints none).")
    return "\n".join(lines) + "\n"


def format_floor_report(results: list[dict]) -> str:
    lines = ["# Floor value report", "",
             "One row per room, from each room's fight still. Bands are exact; the hero is a located box, not a "
             "mask; the enemy column is approximate (see each room's value_report.md).", "",
             "| Room | Fight tick | Upper wall luma | Lane luma | Lane bright density | Upper bright density | "
             "Hero delta | Enemy deltas (approx.) |",
             "| --- | --- | --- | --- | --- | --- | --- | --- |"]
    for result in results:
        if "error" in result:
            lines.append(f"| {result['room']} | failed: {result['error']} | | | | | | |")
            continue
        bands, hero = result["report"]["bands"], result["report"]["hero"]
        enemies = ", ".join(str(e["delta"]) for e in result["report"]["enemies"]["in_view"]) or "none"
        lines.append(f"| {result['room']} | {result['facts']['fight_tick']} | {bands['upper_wall']['luma']['mean']} | "
                     f"{bands['lane']['luma']['mean']} | {bands['lane']['bright_density']} | "
                     f"{bands['upper_wall']['bright_density']} | "
                     f"{hero['delta'] if hero.get('located') else 'not located'} | {enemies} |")
    return "\n".join(lines) + "\n"


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Art-review stills, strip, squint image and value report of Floor 1 rooms.")
    parser.add_argument("rooms", nargs="*", metavar="ROOM", help="room ids of assets/levels/f01_late/manifest.json")
    parser.add_argument("--all", action="store_true", help="every room of the floor run, plus the floor contact sheet")
    parser.add_argument("--out", type=Path, help="output directory (default: a new directory under the system temp dir)")
    parser.add_argument("--bin", type=Path, help="the floor01_scene binary (default: $BIN, else target/release, else target/debug)")
    parser.add_argument("--root", type=Path, default=ROOT, help="the checkout the game runs in (default: this script's)")
    parser.add_argument("--ticks", type=parse_sequence, metavar="FIRST:STEP:COUNT", help="the strip window, instead of the chosen one")
    parser.add_argument("--fight-tick", type=int, help="the fight tick, instead of the densest combat window")
    parser.add_argument("--start-tick", type=int, default=60, help="tick of the start-view still (default 60)")
    parser.add_argument("--horizon", type=int, default=900, help="last tick of the timeline run (default 900)")
    parser.add_argument("--coarse-step", type=int, default=60, help="ticks between timeline frames (default 60)")
    parser.add_argument("--strip-step", type=int, default=4, help="ticks between strip frames (default 4)")
    parser.add_argument("--strip-count", type=int, default=16, help="frames in the strip (default 16)")
    parser.add_argument("--full-scale", type=int, default=3, choices=(1, 2, 3),
                        help="also capture the fight tick at this window scale (default 3: 1920x1080, the primary "
                             "target of ADR-0007); 1 skips it")
    parser.add_argument("--jobs", type=int, default=4, help="rooms captured at once, one private Xvfb display each (default 4)")
    parser.add_argument("--display-base", type=int, default=170, help="first X display number to try (default 170)")
    return parser


def resolve_rooms(args: argparse.Namespace, manifest: list[dict]) -> list[dict]:
    """The rooms to capture, in run order; refuses unknown ids and a room without a pilot entry."""
    known = {row["id"]: row for row in manifest}
    if args.all and args.rooms:
        raise ValueError("give room ids or --all, not both")
    if not args.all and not args.rooms:
        raise ValueError("give at least one room id, or --all")
    if (args.ticks or args.fight_tick is not None) and (args.all or len(args.rooms) != 1):
        raise ValueError("--ticks and --fight-tick apply to one room")
    wanted = list(known) if args.all else args.rooms
    unknown = [room for room in wanted if room not in known]
    if unknown:
        raise ValueError(f"unknown room(s) {', '.join(unknown)}: the manifest lists {', '.join(known)}")
    missing = [room for room in wanted if room not in PILOTS]
    if missing:
        raise ValueError(f"no pilot entry for {', '.join(missing)}: add it to PILOTS in scripts/room_shots.py")
    if args.start_tick < 1 or args.horizon <= args.start_tick or min(args.coarse_step, args.strip_step, args.strip_count, args.jobs) < 1:
        raise ValueError("ticks, steps, counts and jobs must be positive and the horizon after the start tick")
    return [known[room] for room in manifest_order(wanted, manifest)]


def manifest_order(wanted: list[str], manifest: list[dict]) -> list[str]:
    seen = set(wanted)
    return [row["id"] for row in manifest if row["id"] in seen]


# ------------------------------------------------------------------- displays and launches

class PrivateDisplay:
    """One Xvfb server on an explicitly numbered display, started and stopped by this script."""

    def __init__(self, first: int) -> None:
        self.number = first
        self.process: subprocess.Popen | None = None
        for number in range(first, first + 200):
            if Path(f"/tmp/.X{number}-lock").exists() or Path(f"/tmp/.X11-unix/X{number}").exists():
                continue
            process = subprocess.Popen(
                ["Xvfb", f":{number}", "-screen", "0", "1920x1080x24", "-nolisten", "tcp", "-noreset"],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            deadline = time.monotonic() + 10
            while time.monotonic() < deadline and process.poll() is None:
                if Path(f"/tmp/.X11-unix/X{number}").exists():
                    self.number, self.process = number, process
                    return
                time.sleep(0.05)
            if process.poll() is None:
                process.terminate()
        raise RuntimeError(f"no free X display from :{first}")

    def stop(self) -> None:
        if self.process is not None and self.process.poll() is None:
            self.process.terminate()  # this script's own Xvfb, by its PID
            try:
                self.process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.process.kill()


def run_capture(binary: Path, root: Path, room: str, sequence: tuple[int, int, int], capture_dir: Path,
                log_path: Path, display: int, scale: int = 1) -> dict:
    """One window launch on the private display; returns the parsed log. Two attempts."""
    command = game_command(binary, room, sequence, capture_dir, scale)
    for attempt in (1, 2):
        shutil.rmtree(capture_dir, ignore_errors=True)
        capture_dir.mkdir(parents=True)
        with log_path.open("wb") as log:
            try:
                subprocess.run(command, cwd=root, env=game_env(display), stdout=log, stderr=subprocess.STDOUT,
                               timeout=600, check=False)
            except subprocess.TimeoutExpired:
                pass
        parsed = parse_log(log_path.read_text(encoding="utf-8", errors="replace"))
        frames = sorted(capture_dir.glob("frame_*.png"))
        if parsed["done"] and len(frames) == sequence[2]:
            parsed["files"] = frames
            return parsed
    raise RuntimeError(f"{room}: the capture {sequence[0]}:{sequence[1]}:{sequence[2]} did not finish, see {log_path}")


MARKER = ".room_shots"


def claim_room_dir(room_dir: Path) -> None:
    """Make `room_dir` an empty directory of this tool. An existing directory is replaced only when an
    earlier run of this tool made it (it holds the marker file); anything else is left alone and the
    capture stops, so `--out` can never delete a folder the tool did not create."""
    if room_dir.is_symlink() or (room_dir.exists() and not room_dir.is_dir()):
        raise RuntimeError(f"{room_dir.name}: the output path exists and is not a directory of this tool")
    if room_dir.is_dir():
        if any(room_dir.iterdir()) and not (room_dir / MARKER).is_file():
            raise RuntimeError(f"{room_dir.name}: the output directory exists and was not made by room_shots.py; "
                               "choose another --out or remove it yourself")
        shutil.rmtree(room_dir)
    room_dir.mkdir(parents=True)
    (room_dir / MARKER).write_text("made by scripts/room_shots.py\n", encoding="utf-8")


def shoot_room(room: dict, args: argparse.Namespace, binary: Path, out: Path, display: int) -> dict:
    room_id = room["id"]
    room_dir = out / room_id
    claim_room_dir(room_dir)

    # Launch 1: the timeline, which also prints every combat event of the run.
    coarse_count = (args.horizon - args.start_tick) // args.coarse_step + 1
    coarse = run_capture(binary, args.root, room_id, (args.start_tick, args.coarse_step, coarse_count),
                         room_dir / "coarse", room_dir / "coarse.log", display)
    by_index = {index: tick for index, tick, _ in coarse["frames"]}
    last_tick = max(coarse["scene"], default=args.horizon)
    timeline, labels, seen = [], [], set()
    for index, path in enumerate(coarse["files"]):
        tick = by_index.get(index, args.start_tick + index * args.coarse_step)
        if tick in seen:  # the room ended: the scene tick no longer advances
            continue
        seen.add(tick)
        timeline.append(Image.open(path).convert("RGB").resize((VIEW_W // 2, VIEW_H // 2), Image.Resampling.BOX))
        labels.append(f"tick {tick}")
    start = Image.open(coarse["files"][0]).convert("RGB")
    start.save(room_dir / "start.png")
    zoom(start, 2).save(room_dir / "start_2x.png")
    tile(timeline, 4, labels).save(room_dir / "timeline.png")
    shutil.rmtree(room_dir / "coarse")

    # The strip window.
    if args.ticks:
        sequence = args.ticks
        fight_tick = args.fight_tick if args.fight_tick is not None else sequence[0] + sequence[1] * (sequence[2] // 2)
        source = "--ticks"
    else:
        span = args.strip_step * args.strip_count
        if args.fight_tick is not None:
            fight_tick, source = args.fight_tick, "--fight-tick"
        else:
            fight_tick, source = pick_fight_tick(coarse["events"], args.start_tick, last_tick, span)
        sequence = (max(1, fight_tick - args.strip_step * (args.strip_count // 2)), args.strip_step, args.strip_count)

    # Launch 2: the strip.
    strip = run_capture(binary, args.root, room_id, sequence, room_dir / "frames", room_dir / "strip.log", display)
    ticks = {index: tick for index, tick, _ in strip["frames"]}
    frame_ticks = [ticks.get(index, sequence[0] + index * sequence[1]) for index in range(len(strip["files"]))]
    # The fight still is the strip frame nearest the fight tick in which the hero is found: a hero
    # that was just hurt blinks translucent on alternate frames and cannot be measured in those.
    images = [Image.open(path).convert("RGB") for path in strip["files"]]
    located = []
    for image, tick in zip(images, frame_ticks):
        state = strip["scene"].get(tick)
        located.append(locate_hero(image, state["hero_x"] - state["cam_left"], FOOT_ROW_PLUS_Y - round(state["hero_y"]))
                       if state else {"located": False})
    wanted_index = min(range(len(frame_ticks)), key=lambda i: abs(frame_ticks[i] - fight_tick))
    fight_index = wanted_index
    for index in sorted(range(len(frame_ticks)), key=lambda i: abs(i - wanted_index)):
        if abs(index - wanted_index) > 3:
            break
        if located[index]["located"]:
            fight_index = index
            break
    if frame_ticks[fight_index] != fight_tick:
        source += f"; nearest frame with the hero found, wanted tick {fight_tick}"
    fight_tick = frame_ticks[fight_index]
    fight = images[fight_index]
    fight.save(room_dir / "fight.png")
    zoom(fight, 2).save(room_dir / "fight_2x.png")
    squint(fight)[1].save(room_dir / "squint.png")

    # Launch 3: the same fight tick at the game's primary output (ADR-0007: 1920x1080 at 3x, where the
    # lighting pass is evaluated per output pixel). The 2x and 3x images above are nearest-neighbour
    # enlargements of the 640x360 capture and do not show that.
    if args.full_scale > 1:
        full = run_capture(binary, args.root, room_id, (fight_tick, 1, 1), room_dir / "full", room_dir / "full.log",
                           display, scale=args.full_scale)
        Image.open(full["files"][0]).convert("RGB").save(room_dir / f"fight_scale{args.full_scale}.png")
        shutil.rmtree(room_dir / "full")

    # The floor the hero stands on in this window: the lowest feet row seen.
    foot_rows = [FOOT_ROW_PLUS_Y - round(strip["scene"][t]["hero_y"]) for t in frame_ticks if t in strip["scene"]]
    floor_foot = max(foot_rows) if foot_rows else None
    scene, actors = strip["scene"].get(fight_tick), strip["actors"].get(fight_tick)
    report = value_report(fight, scene, actors, floor_foot)

    # The strip tiles follow the hero: each frame's own located x, else the logged x with the last camera shift.
    shift = 0.0
    tiles, tile_labels = [], []
    for image, tick, found in zip(images, frame_ticks, located):
        state = strip["scene"].get(tick)
        if found["located"]:
            shift = found["shift_px"]
        centre = (state["hero_x"] - state["cam_left"] + shift) if state else VIEW_W / 2
        tiles.append(image.crop(strip_crop_box(centre, floor_foot or FOOT_ROW_PLUS_Y - 118)))
        tile_labels.append(str(tick))
    tile(tiles, 8, tile_labels).save(room_dir / "strip_1x.png")
    tile([zoom(image, 3) for image in tiles], 4, tile_labels).save(room_dir / "strip_3x.png")

    facts = {"room": room_id, "title": room["title"], "pilot": " ".join(PILOTS[room_id]),
             "start_tick": args.start_tick, "fight_tick": fight_tick, "fight_tick_source": source,
             "strip_sequence": f"{sequence[0]}:{sequence[1]}:{sequence[2]}", "last_tick_of_run": last_tick,
             "view": f"{VIEW_W}x{VIEW_H}", "scale": 1}
    (room_dir / "value_report.json").write_text(json.dumps({"capture": facts, **report}, indent=2) + "\n", encoding="utf-8")
    (room_dir / "value_report.md").write_text(format_report(room_id, room["title"], facts, report), encoding="utf-8")
    return {"room": room_id, "title": room["title"], "facts": facts, "report": report, "fight": room_dir / "fight.png"}


def contact_sheet(results: list[dict], out: Path) -> None:
    cells, labels = [], []
    for number, result in enumerate(results, 1):
        if "error" in result:
            cells.append(Image.new("RGB", (VIEW_W, VIEW_H), (60, 0, 0)))
            labels.append(f"{number:02d} {result['room']}: capture failed")
        else:
            cells.append(Image.open(result["fight"]).convert("RGB"))
            labels.append(f"{number:02d} {result['room']}  tick {result['facts']['fight_tick']}")
    sheet = tile(cells, 4, labels)
    sheet.save(out / "floor_contact_sheet.png")
    small = sheet.resize((sheet.width // 2, sheet.height // 2), Image.Resampling.BOX)
    small.quantize(colors=128, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).save(
        out / "floor_contact_sheet_small.png", optimize=True)


def find_binary(args: argparse.Namespace) -> Path:
    candidates = [args.bin] if args.bin else []
    if not args.bin and os.environ.get("BIN"):
        candidates.append(Path(os.environ["BIN"]))
    if not candidates:
        candidates = [args.root / "target/release/floor01_scene", args.root / "target/debug/floor01_scene"]
    for candidate in candidates:
        if candidate.is_file():
            return candidate.resolve()
    raise FileNotFoundError("floor01_scene not found: build it (cargo build --release --locked --bin floor01_scene) "
                            "or name it with --bin or $BIN; tried " + ", ".join(str(c) for c in candidates))


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    args.root = args.root.resolve()
    try:
        rooms = resolve_rooms(args, manifest_rooms(args.root))
        binary = find_binary(args)
    except (ValueError, FileNotFoundError) as error:
        print(f"room_shots: {error}", file=sys.stderr)
        return 2
    if not (args.root / "generated/art").is_dir():
        print(f"room_shots: {args.root}/generated/art is missing: run bash scripts/export_assets.sh there", file=sys.stderr)
        return 2
    if shutil.which("Xvfb") is None:
        print("room_shots: Xvfb is not installed (the game window must not open on the desktop)", file=sys.stderr)
        return 2
    out = args.out.resolve() if args.out else Path(tempfile.mkdtemp(prefix="room_shots_"))
    out.mkdir(parents=True, exist_ok=True)
    started = time.monotonic()
    displays: list[PrivateDisplay] = []
    free: queue.Queue[PrivateDisplay] = queue.Queue()
    try:
        for _ in range(min(args.jobs, len(rooms))):
            display = PrivateDisplay(displays[-1].number + 1 if displays else args.display_base)
            displays.append(display)
            free.put(display)

        def work(room: dict) -> dict:
            display = free.get()
            try:
                result = shoot_room(room, args, binary, out, display.number)
                hero = result["report"]["hero"]
                print(f"ROOM_SHOTS room={room['id']} fight_tick={result['facts']['fight_tick']} "
                      f"hero_delta={hero['delta'] if hero.get('located') else 'not_located'} dir={out / room['id']}", flush=True)
                return result
            except Exception as error:  # one room failing must not lose the others
                print(f"ROOM_SHOTS room={room['id']} FAILED: {error}", file=sys.stderr, flush=True)
                return {"room": room["id"], "title": room["title"], "error": str(error)}
            finally:
                free.put(display)

        with ThreadPoolExecutor(max_workers=len(displays)) as pool:
            results = list(pool.map(work, rooms))
    finally:
        for display in displays:
            display.stop()
    (out / "floor_value_report.md").write_text(format_floor_report(results), encoding="utf-8")
    if args.all or len(rooms) > 1:
        contact_sheet(results, out)
    failed = [result["room"] for result in results if "error" in result]
    print(f"ROOM_SHOTS_DONE rooms={len(results)} failed={len(failed)} seconds={time.monotonic() - started:.0f} out={out}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
