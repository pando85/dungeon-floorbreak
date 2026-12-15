#!/usr/bin/env python3
"""TRACE-DEBRIEF-01: a Markdown debrief of recorded human play sessions (PLAYTRACE).

Every live session of the game is recorded by default (docs/03-tech/playtrace-01-session-capture.md)
into one directory per session: `manifest.json`, `control.jsonl`, `ticks-NNNNNN.jsonl` and
`diagnostics.jsonl`. This script reads those directories and prints what a human actually did, room by
room, so that tuning and playtest verdicts start from human numbers and not from scripted pilots.

    python3 scripts/playtrace_debrief.py --day 2026-12-04 --out debrief.md
    python3 scripts/playtrace_debrief.py --since 2026-12-01
    python3 scripts/playtrace_debrief.py --dir /some/record-dir --drop-window 30

`--dir` defaults to `$XDG_DATA_HOME/dungeon-floorbreak/playtrace`, else
`~/.local/share/dungeon-floorbreak/playtrace`. Only `run_kind = human` sessions are read. The script
never writes into the recordings and never prints a local path, a user name or a host name: sessions
are named by the first six characters of their id.

Standard library only. Truncated or corrupt lines are skipped and counted; fields that older sessions
do not carry are treated as absent, never guessed.
"""
from __future__ import annotations

import argparse
import bisect
import datetime as dt
import json
import os
import re
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ROOM_MANIFEST = ROOT / "assets/levels/f01_late/manifest.json"
TICK_HZ = 60
# A press of Primary, Physical or Special is unanswered when no move (or special) of the pressing hero
# starts on the press tick or in the drop window after it (`--drop-window`, see the printed definitions).
# 12 ticks is the window of the playability rules; 30 is the wider figure the first audit quoted.
DROP_WINDOW = 12
LEGACY_DROP_WINDOW = 30
CHECKED_BUTTONS = ("primary", "physical", "special")
# Two launches belong to the same run when the second starts within this many seconds of the first's end.
RUN_GAP_S = 20 * 60
# Bands for a first human attempt, from docs/07-agents/playability-process.md section 4 (starting values;
# change them there first). Per room kind: (shortest s, longest s) or None, and (fewest, most) deaths.
BANDS = {
    "first": {"label": "first room", "time": None, "deaths": (0, 1)},
    "combat": {"label": "combat", "time": (45, 120), "deaths": (0, 2)},
    "boss": {"label": "boss", "time": (60, 150), "deaths": (1, 4)},
    "quiet": {"label": "quiet", "time": None, "deaths": (0, 0)},
}
CORRIDOR_S = 25  # "No combat room is under 25 s"
# The kind of every Floor 1 room id. A setpiece (`boiler`, `dozer`) is a combat room; the Hoarder is a
# miniboss and is judged as a boss. An id that is not listed here is inferred from what the session
# recorded and printed as "(inferred)".
ROOM_KINDS = {
    "act1_chase": "first",
    "act1_shore": "combat", "corral": "combat", "warren": "combat", "boiler": "combat", "dozer": "combat",
    "yard": "combat", "hazards": "combat", "ring_court": "combat", "ring_split": "combat",
    "trog_run": "combat", "trog_strength": "combat", "mastery": "combat",
    "hoarder": "boss", "juicer": "boss", "bos": "boss",
    "act1_guild": "quiet", "rest_refuge": "quiet", "rest_camp": "quiet", "rest_aftermath": "quiet",
}

BUTTONS = {1: "jump", 2: "primary", 4: "physical", 8: "special", 16: "pause", 32: "swap", 64: "down", 128: "interact"}
HEROES = ("Carl", "Donut")
MOVES = {
    "Carl": ("Jab", "Haymaker", "PushKick", "FollowKick", "AirKick", "Stomp", "DiveStomp"),
    "Donut": ("Swat", "Pounce", "MagicMissile"),
}
MOVE_OWNER = {move: hero for hero, moves in MOVES.items() for move in moves}
# HeroHurt sources: the low 16 bits are a two-letter ASCII tag (the *_SOURCE_ID constants in src/).
SOURCE_TAGS = {
    "PL": "Hoarder", "BU": "boss", "RA": "rack or rat", "DZ": "Dozer wheel", "BL": "Bomb Bard",
    "CH": "Chopper", "SH": "shore block", "LR": "llama rush", "RT": "Rot Sticker", "SL": "slime",
    "AC": "acid", "SW": "Scatterer", "GR": "Brood Guardian", "TC": "own dynamite", "ST": "dummy",
    "TR": "troglodyte", "TU": "Tuskling",
}
# Events that show a default-on system doing something a player could notice.
SYSTEM_EVENTS = ("WallSlam", "BodyContact", "GoblinContact", "EnvironmentKill", "Blast", "ChargeChained",
                 "HeroEvaded", "BlinkResolved", "CapabilityGranted", "RackDropped", "ShoreBroken")
FIELD = re.compile(r"(\w+): (Some\(\d+\)|None|\w+)")


def default_dir() -> Path:
    base = os.environ.get("XDG_DATA_HOME")
    root = Path(base) if base else Path.home() / ".local/share"
    return root / "dungeon-floorbreak/playtrace"


def read_jsonl(path: Path, bad: Counter) -> list[dict]:
    """Every well-formed JSON object line of `path`; a damaged line is counted in `bad` and skipped."""
    rows: list[dict] = []
    try:
        with path.open(encoding="utf-8", errors="replace") as handle:
            for line in handle:
                if not line.strip():
                    continue
                try:
                    row = json.loads(line)
                except json.JSONDecodeError:
                    bad[path.name.split("-")[0].split(".")[0]] += 1
                    continue
                if isinstance(row, dict):
                    rows.append(row)
    except FileNotFoundError:
        bad[f"missing {path.stem} file"] += 1
    except OSError:
        bad["unreadable file"] += 1
    return rows


def fields(debug: str) -> dict[str, str]:
    """The `name: value` pairs of a Rust debug string of one event (flat; later names win)."""
    return dict(FIELD.findall(debug))


def variant(debug: str, key: str) -> str | None:
    """The enum variant that follows `key: ` in a debug string (`event: Tell { .. }` gives `Tell`)."""
    match = re.search(rf"{key}: (\w+)", debug)
    return match.group(1) if match else None


def source_name(raw: str | None) -> str:
    if raw is None or not raw.isdigit():
        return "unknown"
    value = int(raw)
    if value < 0x100:
        return "goblin or llama"
    tag = bytes(((value >> 8) & 0xFF, value & 0xFF)).decode("ascii", errors="replace")
    return SOURCE_TAGS.get(tag, f"source {tag}" if tag.isalpha() else f"source {value & 0xFFFF:#06x}")


def move_x(bits: int) -> float:
    try:
        return struct.unpack("<f", struct.pack("<I", bits & 0xFFFFFFFF))[0]
    except struct.error:
        return 0.0


class Session:
    """One recorded launch: a room (or fixture) played from start to quit or relaunch."""

    def __init__(self, folder: Path) -> None:
        self.bad: Counter = Counter()
        self.sid = folder.name[:6]
        try:
            self.manifest = json.loads((folder / "manifest.json").read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            self.manifest = {}
        flags = self.manifest.get("feature_flags") or {}
        reset = self.manifest.get("reset") or {}
        self.room = flags.get("f01_room") or reset.get("f01_room") or reset.get("name") or "unknown"
        self.human = self.manifest.get("run_kind") == "human"
        self.commit = (self.manifest.get("build_commit") or "unknown")[:8]
        self.dirty = bool(self.manifest.get("build_dirty"))
        self.day = self.manifest.get("started_on_utc_day") or ""
        self.boss_rules = flags.get("boss") == "true"
        self.rewards = reset.get("f01_rewards") if isinstance(reset.get("f01_rewards"), dict) else None
        self.status = self.manifest.get("status") or "no manifest"
        try:
            self.end = (folder / "manifest.json").stat().st_mtime
        except OSError:
            self.end = 0.0
        self.ticks = 0
        self.attempts = 1
        self.deaths: Counter = Counter()          # hero -> deaths
        self.death_causes: Counter = Counter()    # cause -> deaths
        self.hurts: Counter = Counter()           # hero -> hits taken
        self.hp_lost: Counter = Counter()         # hero -> health points lost
        self.presses: Counter = Counter()         # button -> press edges by the human slot
        self.moves: Counter = Counter()           # move id -> starts (both heroes)
        # Every checked press: ("Carl primary", ticks until that hero's next move or None, refused on the tick).
        self.press_log: list[tuple[str, int | None, bool]] = []
        self.rejected: Counter = Counter()        # "special: Cooldown", "cast" -> count
        self.kills: Counter = Counter()           # Carl / Donut / none -> defeats
        self.kill_causes: Counter = Counter()
        self.finishes: Counter = Counter()        # defeat force -> count
        self.boss_damage: Counter = Counter()     # Carl / Donut / other -> damage dealt to a boss
        self.systems: Counter = Counter()
        self.stomp_inputs = 0
        self.swaps = 0
        self.boss_engaged = False
        self.idle_ticks = 0
        self.exit_reason = "none recorded"
        self.enemies_left: int | None = None
        self.max_enemies = 0
        self._load(folder)
        self.start = self.end - self.ticks / TICK_HZ

    def _load(self, folder: Path) -> None:
        control = read_jsonl(folder / "control.jsonl", self.bad)
        drives: list[tuple[int, int]] = []  # (tick, hero index the human drives)
        for row in control:
            event = row.get("ev") or {}
            kind = event.get("k")
            if kind == "drive_change" and isinstance(event.get("controlled"), int):
                drives.append((int(row.get("at_t", 0)), event["controlled"]))
            elif kind == "solo_swap":
                self.swaps += 1
            elif kind == "exit":
                self.exit_reason = str(event.get("reason", "exit"))
            elif kind == "episode_begin" and event.get("reason") not in (None, "start"):
                self.attempts += 1
        self._hp_ticks: list[int] = []
        self._hp_rows: list[list] = []
        for row in read_jsonl(folder / "diagnostics.jsonl", self.bad):
            if isinstance(row.get("t"), int) and isinstance(row.get("hp"), list):
                self._hp_ticks.append(row["t"])
                self._hp_rows.append(row["hp"])
            enemies = row.get("enemies")
            if isinstance(enemies, int):
                self.enemies_left = enemies
                self.max_enemies = max(self.max_enemies, enemies)
        ticks: list[dict] = []
        for chunk in sorted(folder.glob("ticks-*.jsonl")):
            ticks.extend(row for row in read_jsonl(chunk, self.bad) if "t" in row)
        self.ticks = len(ticks)
        # Ticks on which something answered a button, per (hero, "move" or "special"), and refusals.
        starts: dict[tuple[str, str], list[int]] = {(hero, what): [] for hero in HEROES for what in ("move", "special")}
        refused: set[tuple[int, str, str]] = set()   # (tick, hero, "cast" or "special")
        pending: list[tuple[int, str, str]] = []     # (tick, hero, button) presses to check
        hp = {hero: None for hero in HEROES}
        previous = 0
        drive_at = 0
        controlled = 0
        for row in ticks:
            tick = int(row.get("t", 0))
            while drive_at < len(drives) and drives[drive_at][0] <= tick:
                controlled = drives[drive_at][1]
                drive_at += 1
            slot = (row.get("slots") or [[0, 0]])[0]
            axis, buttons = (slot + [0, 0])[:2] if isinstance(slot, list) else (0, 0)
            edge = buttons & ~previous
            previous = buttons
            if not buttons and abs(move_x(axis)) < 0.01:
                self.idle_ticks += 1
            hero = HEROES[controlled] if controlled in (0, 1) else "Carl"
            for bit, name in BUTTONS.items():
                if edge & bit:
                    self.presses[name] += 1
                    if name in CHECKED_BUTTONS:
                        pending.append((tick, hero, name))
            if edge & 4 and buttons & 64:
                self.stomp_inputs += 1
            if edge & 128:
                self.systems["Interact press"] += 1
            for event in row.get("ev") or []:
                self._event(event.get("k", ""), event.get("d", ""), tick, starts, refused, hp)
        for tick, hero, name in pending:
            answers = starts[(hero, "special" if name == "special" else "move")]
            at = bisect.bisect_left(answers, tick)
            delay = answers[at] - tick if at < len(answers) else None
            # A refusal is the sim's own event on the press tick: an empty mana track for a cast (Primary),
            # a cooldown or a busy hero for the Special.
            was_refused = (tick, hero, "special" if name == "special" else "cast") in refused and name != "physical"
            self.press_log.append((f"{hero} {name}", delay, was_refused))

    def _event(self, kind: str, debug: str, tick: int, starts: dict, refused: set, hp: dict) -> None:
        data = fields(debug)
        by = {"0": "Carl", "1": "Donut"}.get(data.get("hero", ""))
        if kind == "MoveStarted":
            move = data.get("move_id", "unknown")
            self.moves[move] += 1
            owner = MOVE_OWNER.get(move)
            if owner:
                starts[(owner, "move")].append(tick)
        elif kind == "SpecialStarted" and by:
            starts[(by, "special")].append(tick)
        elif kind == "HeroHurt":
            hero = data.get("hero", "unknown")
            left = int(data["health_left"]) if data.get("health_left", "").isdigit() else None
            before = hp.get(hero)
            if before is None:
                before = self._hp_before(tick, hero)
            self.hurts[hero] += 1
            self.hp_lost[hero] += max(before - left, 0) if before is not None and left is not None else 1
            hp[hero] = left
            if left == 0:
                self.death_causes[source_name(data.get("source"))] += 1
        elif kind == "HeroDefeated":
            self.deaths[data.get("hero", "unknown")] += 1
        elif kind in ("Respawn", "Restart"):
            for hero in hp:
                hp[hero] = None
        elif kind == "EnemyDefeated":
            who = data.get("instigator", "None")
            self.kills[{"Some(0)": "Carl", "Some(1)": "Donut"}.get(who, "none")] += 1
            self.kill_causes[variant(debug, "cause") or "unknown"] += 1
            self.finishes[data.get("force", "unknown")] += 1
        elif kind == "SpecialRejected":
            self.rejected[f"special ({data.get('reason', 'unknown')})"] += 1
            if by:
                refused.add((tick, by, "special"))
        elif kind == "Mana":
            if "CastRejected" in debug:
                self.rejected["cast (no mana)"] += 1
                if by:
                    refused.add((tick, by, "cast"))
        elif kind == "BossEngaged":
            self.boss_engaged = True
        elif kind == "BossHurt":
            self._boss_damage(data.get("source"), data.get("damage"))
        elif kind == "PileBoss":
            what = variant(debug, "event")
            if what == "Engaged":
                self.boss_engaged = True
            elif what == "Hurt":
                self._boss_damage(data.get("source"), data.get("damage"))
            elif what in ("Exposed", "Jammed", "NestPush"):
                self.systems[f"Hoarder {what}"] += 1
        if kind in SYSTEM_EVENTS:
            self.systems[kind] += 1

    def _hp_before(self, tick: int, hero: str) -> int | None:
        """The hero's health on the last diagnostics row before `tick` (None when the session has none)."""
        at = bisect.bisect_left(self._hp_ticks, tick) - 1
        if at < 0 or hero not in HEROES:
            return None
        row = self._hp_rows[at]
        index = HEROES.index(hero)
        return row[index] if index < len(row) and isinstance(row[index], int) else None

    def _boss_damage(self, source: str | None, damage: str | None) -> None:
        who = {"0": "Carl", "Some(0)": "Carl", "1": "Donut", "Some(1)": "Donut"}.get(source or "", "other")
        self.boss_damage[who] += int(damage) if damage and damage.isdigit() else 1

    @property
    def seconds(self) -> float:
        return self.ticks / TICK_HZ

    @property
    def inferred_kind(self) -> str:
        """The kind of a room id the table does not know, from what this session recorded."""
        if self.boss_engaged or self.boss_rules:
            return "boss"
        if self.kills or self.max_enemies or self.deaths:
            return "combat"
        return "quiet"


def load_sessions(folder: Path, day: str | None, since: str | None) -> tuple[list[Session], Counter]:
    skipped: Counter = Counter()
    sessions: list[Session] = []
    if not folder.is_dir():
        return sessions, skipped
    for child in sorted(folder.iterdir()):
        if not child.is_dir():
            continue
        session = Session(child)
        if not session.manifest:
            skipped["no readable manifest"] += 1
        elif not session.human:
            skipped["not a human session"] += 1
        elif day and session.day != day:
            continue
        elif since and session.day < since:
            continue
        elif session.ticks == 0:
            skipped["no recorded tick"] += 1
        else:
            sessions.append(session)
    sessions.sort(key=lambda s: (s.end, s.sid))
    return sessions, skipped


def group_runs(sessions: list[Session]) -> list[list[Session]]:
    runs: list[list[Session]] = []
    for session in sessions:
        if runs and session.start - runs[-1][-1].end <= RUN_GAP_S:
            runs[-1].append(session)
        else:
            runs.append([session])
    return runs


def total(sessions: list[Session], name: str) -> Counter:
    out: Counter = Counter()
    for session in sessions:
        out.update(getattr(session, name))
    return out


def pairs(counter: Counter, empty: str = "-") -> str:
    return ", ".join(f"{key} {count}" for key, count in counter.most_common()) or empty


def per_hero(counter: Counter) -> str:
    return " / ".join(str(counter.get(hero, 0)) for hero in HEROES)


def room_kind(room: str, launches: list[Session]) -> tuple[str, bool]:
    """The room's kind and whether it had to be inferred (an id outside the Floor 1 table)."""
    if room in ROOM_KINDS:
        return ROOM_KINDS[room], False
    kinds = [s.inferred_kind for s in launches]
    return next((kind for kind in ("boss", "combat") if kind in kinds), "quiet"), True


def kind_label(kind: str, inferred: bool) -> str:
    return BANDS[kind]["label"] + (" (inferred)" if inferred else "")


def drop_counts(sessions: list[Session], prefix: str, window: int) -> tuple[int, int, int]:
    """Checked presses whose key starts with `prefix`: (all, unanswered, unanswered and not refused)."""
    checked = unanswered = silent = 0
    for session in sessions:
        for key, delay, refused in session.press_log:
            if not key.startswith(prefix):
                continue
            checked += 1
            if delay is None or delay > window:
                unanswered += 1
                silent += not refused
    return checked, unanswered, silent


def rate(part: int, whole: int) -> str:
    return f"{100 * part / whole:.0f} % ({part}/{whole})" if whole else "-"


def drop_rates(sessions: list[Session], prefix: str, window: int) -> tuple[str, str]:
    """The two printed rates: unanswered presses, and unanswered presses that were not refused either."""
    checked, unanswered, silent = drop_counts(sessions, prefix, window)
    return rate(unanswered, checked), rate(silent, checked)


def band_verdict(kind: str, seconds: float, deaths: int) -> tuple[str, str]:
    """(class, text) of a first launch against its kind's band. Class: wall, corridor, under, in."""
    band = BANDS[kind]
    low_d, high_d = band["deaths"]
    notes: list[str] = []
    verdict = "in"
    if band["time"]:
        low, high = band["time"]
        if seconds > high:
            verdict = "wall"
            notes.append(f"over {low} to {high} s")
        elif seconds < CORRIDOR_S:
            verdict = "corridor"
            notes.append(f"under {CORRIDOR_S} s")
        elif seconds < low:
            verdict = "under"
            notes.append(f"under {low} to {high} s")
    if deaths > high_d:
        verdict = "wall"
        notes.append(f"{deaths} deaths, limit {high_d}")
    elif deaths < low_d:
        if verdict == "in":
            verdict = "under"
        notes.append(f"{deaths} deaths, band {low_d} to {high_d}")
    name = {"wall": "WALL", "corridor": "CORRIDOR", "under": "under band", "in": "in band"}[verdict]
    return verdict, f"{name}: {'; '.join(notes)}" if notes else name


def room_order() -> list[str]:
    try:
        return [room["id"] for room in json.loads(ROOM_MANIFEST.read_text(encoding="utf-8"))["rooms"]]
    except (OSError, json.JSONDecodeError, KeyError, TypeError):
        return []


SHOW_CLOCK = False  # --clock: print the time of day too (off by default: a committed debrief carries days only)


def clock(stamp: float) -> str:
    moment = dt.datetime.fromtimestamp(stamp, dt.timezone.utc)
    return moment.strftime("%Y-%m-%d %H:%M UTC") if SHOW_CLOCK else moment.strftime("%Y-%m-%d")


def room_groups(run: list[Session]) -> list[tuple[str, list[Session]]]:
    """The run's launches grouped by room, in the order each room was first entered."""
    groups: dict[str, list[Session]] = defaultdict(list)
    for session in run:
        groups[session.room].append(session)
    return list(groups.items())


def render_run(index: int, run: list[Session], order: list[str], window: int) -> list[str]:
    last = run[-1]
    commits = sorted({s.commit + ("+dirty" if s.dirty else "") for s in run})
    out = [f"## Run {index}: {clock(run[0].start)}, {len(run)} launches, build {', '.join(commits)}", ""]
    out += ["| Room | Kind | Launches | First clear s | Total s | Attempts | Deaths Carl / Donut | Death causes | "
            "Hits taken Carl / Donut | HP lost Carl / Donut | Band |",
            "| --- | --- | ---: | ---: | ---: | ---: | --- | --- | --- | --- | --- |"]
    for room, launches in room_groups(run):
        first = launches[0]
        kind, inferred = room_kind(room, launches)
        deaths = total(launches, "deaths")
        out.append(
            f"| `{room}` | {kind_label(kind, inferred)} | {len(launches)} | {first.seconds:.0f} | "
            f"{sum(s.seconds for s in launches):.0f} | "
            f"{sum(s.attempts for s in launches)} | {per_hero(deaths)} | {pairs(total(launches, 'death_causes'))} | "
            f"{per_hero(total(launches, 'hurts'))} | {per_hero(total(launches, 'hp_lost'))} | "
            f"{band_verdict(kind, first.seconds, sum(first.deaths.values()))[1]} |")
    out += ["", f"| Room | Presses (human slot) | Moves started (both heroes) | Unanswered presses ({window} ticks) | "
            "Unanswered and not refused | Stomp inputs | Swaps | "
            "Rejected | Kills Carl / Donut / uncredited | Boss damage | Systems that fired |",
            "| --- | --- | --- | --- | --- | ---: | ---: | --- | --- | --- | --- |"]
    for room, launches in room_groups(run):
        kills = total(launches, "kills")
        unanswered, silent = drop_rates(launches, "", window)
        out.append(
            f"| `{room}` | {pairs(total(launches, 'presses'))} | {pairs(total(launches, 'moves'))} | "
            f"{unanswered} | {silent} | {sum(s.stomp_inputs for s in launches)} | {sum(s.swaps for s in launches)} | "
            f"{pairs(total(launches, 'rejected'))} | {kills.get('Carl', 0)} / {kills.get('Donut', 0)} / {kills.get('none', 0)} | "
            f"{pairs(total(launches, 'boss_damage'))} | {pairs(total(launches, 'systems'))} |")
    left = "unknown" if last.enemies_left is None else str(last.enemies_left)
    out += ["", f"**Where it ended:** `{last.room}` (session `{last.sid}`), exit `{last.exit_reason}`, "
            f"{left} enemies alive on the last recorded tick, recording status `{last.status}`."]
    quits = [f"`{s.room}` after {s.seconds:.0f} s ({'unknown' if s.enemies_left is None else s.enemies_left} enemies alive)"
             for s in run[:-1] if s.exit_reason != "f01_run_relaunch"]
    if quits:
        out.append(f"**Launches that ended without going on to the next room:** {'; '.join(quits)}.")
    if order:
        missing = [room for room in order if room not in {s.room for s in run}]
        if missing:
            out.append(f"**Floor rooms never loaded in this run:** {', '.join(f'`{room}`' for room in missing)}.")
    carry = next((s.rewards for s in reversed(run) if s.rewards), None)
    if carry:
        taken: list[str] = []
        seen: set[tuple] = set()
        for offer in carry.get("offers") or []:
            key = (offer.get("stage"), offer.get("taken")) if isinstance(offer, dict) else None
            if key and key[1] and key not in seen:
                seen.add(key)
                taken.append(f"{key[1]} (after `{key[0]}`)")
        momentum = sum(int(m.get("grants", 0)) for m in carry.get("momentum") or [] if isinstance(m, dict))
        sponsor = carry.get("sponsor") if isinstance(carry.get("sponsor"), dict) else {}
        out.append(f"**Rewards carried into the last launch that had them:** cards taken {', '.join(taken) or 'none'}; "
                   f"momentum grants {momentum}; sponsor grants {len(sponsor.get('grants') or [])}, "
                   f"notoriety feats {(sponsor.get('notoriety') or {}).get('feats', 0)}.")
    out.append("")
    return out


def press_lines(sessions: list[Session], window: int) -> list[str]:
    """One line per hero and checked button: both rates at `window` ticks."""
    lines = []
    for hero in HEROES:
        for button in CHECKED_BUTTONS:
            checked, unanswered, silent = drop_counts(sessions, f"{hero} {button}", window)
            if checked:
                lines.append(f"{hero} {button}: unanswered {rate(unanswered, checked)}, "
                             f"unanswered and not refused {rate(silent, checked)}")
    return lines


def render_summary(runs: list[list[Session]], sessions: list[Session], order: list[str], window: int) -> list[str]:
    out = ["## Floor summary", ""]
    groups: dict[str, list[str]] = {"wall": [], "corridor": [], "under": [], "in": [], "quiet": []}
    for index, run in enumerate(runs, start=1):
        for room, launches in room_groups(run):
            first = launches[0]
            kind, inferred = room_kind(room, launches)
            deaths = sum(first.deaths.values())
            verdict, text = band_verdict(kind, first.seconds, deaths)
            label = (f"`{room}` ({kind_label(kind, inferred)}, run {index}: {first.seconds:.0f} s, "
                     f"{deaths} death{'' if deaths == 1 else 's'})")
            groups["quiet" if kind == "quiet" and verdict == "in" else verdict].append(label)
    out.append(f"- **Walls** (first launch over its kind's time band, or more deaths than its limit): "
               f"{', '.join(groups['wall']) or 'none'}.")
    out.append(f"- **Corridors** (a combat or boss room whose first launch ended in under {CORRIDOR_S} s): "
               f"{', '.join(groups['corridor']) or 'none'}.")
    out.append(f"- **Under band** (shorter than the time band, or a boss beaten with no death): "
               f"{', '.join(groups['under']) or 'none'}.")
    out.append(f"- **In band:** {', '.join(groups['in']) or 'none'}.")
    out.append(f"- **Quiet rooms with no death:** {', '.join(groups['quiet']) or 'none'}.")
    moves = total(sessions, "moves")
    out.append(f"- **Moves started, all sessions:** {pairs(moves)}.")
    out.append(f"- **Presses, all sessions:** {pairs(total(sessions, 'presses'))}.")
    out.append(f"- **Unanswered presses within {window} ticks** (the rule: unanswered and not refused stays under 5 %): "
               f"{'; '.join(press_lines(sessions, window)) or 'none checked'}.")
    if window != LEGACY_DROP_WINDOW:
        out.append(f"- **The same at {LEGACY_DROP_WINDOW} ticks** (the wider window of the first audit, for comparison): "
                   f"{'; '.join(press_lines(sessions, LEGACY_DROP_WINDOW)) or 'none checked'}.")
    out.append(f"- **Rejected inputs:** {pairs(total(sessions, 'rejected'), 'none')}.")
    kills = total(sessions, "kills")
    out.append(f"- **Kill credit:** Carl {kills.get('Carl', 0)}, Donut {kills.get('Donut', 0)}, uncredited {kills.get('none', 0)}; "
               f"causes: {pairs(total(sessions, 'kill_causes'), 'none')}; defeat force: {pairs(total(sessions, 'finishes'), 'none')}.")
    out.append(f"- **Boss damage dealt:** {pairs(total(sessions, 'boss_damage'), 'none')}.")
    out.append(f"- **Systems that fired:** {pairs(total(sessions, 'systems'), 'none')}.")
    if order:
        never = [room for room in order if room not in {s.room for s in sessions}]
        out.append(f"- **Floor rooms never loaded in any session:** {', '.join(f'`{room}`' for room in never) or 'none'}.")
    out.append("")
    return out


def render(sessions: list[Session], skipped: Counter, scope: str, window: int = DROP_WINDOW) -> str:
    order = room_order()
    runs = group_runs(sessions)
    out = ["# Playtrace debrief", "",
           f"Generated by `scripts/playtrace_debrief.py` from {len(sessions)} recorded human sessions ({scope}), "
           f"grouped into {len(runs)} runs. Times are 60 Hz ticks divided by 60. Everything here is read from the "
           "recordings; nothing is a judgment of fun.", "",
           "**Definitions.**", "",
           "- **Run:** consecutive launches with less than 20 minutes between one's end and the next one's start. "
           "A floor run relaunches the game for every room, so one room is one launch.",
           "- **First clear s:** the length of the first launch of that room in the run, panel time included; "
           "**Total s** adds any repeated launches.",
           "- **Attempts:** 1 plus every respawn or restart episode. **Death causes:** the source of the hit that "
           "took a hero to 0 HP.",
           f"- **Unanswered press:** a press of Primary, Physical or Special by the human-driven hero with no move "
           f"(for Special: no special) of that hero starting on the press tick or in the {window} ticks after it. It "
           "includes presses made while hurt or mid-move.",
           "- **Unanswered and not refused:** the unanswered presses left after removing those the simulation refused "
           "on the press tick with an event of its own (`CastRejected`: Primary on an empty mana track; "
           "`SpecialRejected`: cooldown or busy). The recording holds no refusal event for Physical. A refusal event "
           "is not proof that the player saw or heard a cue; that is a feel-check item.",
           "- **Moves started** counts both heroes (the recording does not name the hero of a move; Jab, Haymaker, the "
           "kicks and stomps are Carl's, Swat, Pounce and MagicMissile are Donut's, AI partner included).",
           "- **Kind and band:** the kind of a Floor 1 room comes from a fixed table in the script (first room, "
           "combat, boss, quiet; a setpiece is a combat room and the Hoarder is judged as a boss), not from what "
           "happened in the session; an id outside the table is inferred and marked. The bands are those of "
           "`docs/07-agents/playability-process.md` section 4, for the first launch of a room in a run: "
           + "; ".join(
               f"{band['label']} "
               + (f"{band['time'][0]} to {band['time'][1]} s, " if band["time"] else "no time band, ")
               + (f"{band['deaths'][0]} to {band['deaths'][1]} deaths" if band["deaths"][1] else "0 deaths")
               for band in BANDS.values())
           + f". No combat or boss room under {CORRIDOR_S} s (a corridor). A wall is over the time band or over the "
           "death limit. Deaths count every hero defeat, the partner's included.", ""]
    for index, run in enumerate(runs, start=1):
        out += render_run(index, run, order, window)
    if sessions:
        out += render_summary(runs, sessions, order, window)
    out += ["## Sessions", "", "| Session | Ended | Room | Build | Ticks | Exit | Status |",
            "| --- | --- | --- | --- | ---: | --- | --- |"]
    for s in sessions:
        out.append(f"| `{s.sid}` | {clock(s.end)} | `{s.room}` | {s.commit}{'+dirty' if s.dirty else ''} | {s.ticks} | "
                   f"{s.exit_reason} | {s.status} |")
    bad = total(sessions, "bad")
    idle = sum(s.idle_ticks for s in sessions)
    ticks = sum(s.ticks for s in sessions) or 1
    out += ["", "## Unknowns", "",
            f"- Sessions skipped: {pairs(skipped, 'none')}. Damaged or truncated lines skipped, and missing files: {pairs(bad, 'none')}.",
            "- Session times come from the manifest file's modification time minus the recorded ticks; a copied or "
            "touched recording shifts them.",
            f"- {100 * idle / ticks:.0f} % of recorded ticks have no input from the human slot. The recording cannot tell "
            "waiting from being away from the pad, so long rooms may include idle time.",
            "- Why a launch ended (`app_quit` against a relaunch into the next room) is recorded; the player's reason is not.",
            "- Hits on enemies other than goblins and llamas are not `Hit` events, so no whiff rate is given.",
            "- A hurt source is a two-letter tag; `rack or rat` share one tag, and `boss` is the Juicer or the Ball of Swine.",
            "- Momentum, card and sponsor state is read from the carry of the next launch's manifest; a system that fired in "
            "the run's last room is not visible.",
            "- Sound, camera comfort and anything about how a moment looked are not in a recording.", ""]
    return "\n".join(out)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--dir", type=Path, default=None, help="the playtrace directory (one folder per session)")
    when = parser.add_mutually_exclusive_group()
    when.add_argument("--day", help="only sessions started on this UTC day (YYYY-MM-DD)")
    when.add_argument("--since", help="only sessions started on or after this UTC day (YYYY-MM-DD)")
    parser.add_argument("--out", type=Path, default=None, help="write the Markdown here instead of stdout")
    parser.add_argument("--drop-window", type=int, default=DROP_WINDOW, metavar="N",
                        help=f"ticks a press may wait for its move before it counts as unanswered "
                             f"(default {DROP_WINDOW}; {LEGACY_DROP_WINDOW} gives the first audit's figure)")
    parser.add_argument("--clock", action="store_true",
                        help="print the time of day of runs and sessions (default: the day only)")
    args = parser.parse_args(argv)
    global SHOW_CLOCK
    SHOW_CLOCK = args.clock
    for value in (args.day, args.since):
        if value and not re.fullmatch(r"\d{4}-\d{2}-\d{2}", value):
            parser.error(f"not a YYYY-MM-DD day: {value}")
    if args.drop_window < 0:
        parser.error("--drop-window must be 0 or more")
    folder = args.dir if args.dir is not None else default_dir()
    if not folder.is_dir():
        print("playtrace_debrief: no playtrace directory found (pass --dir)", file=sys.stderr)
        return 2
    if args.out is not None and args.out.resolve().is_relative_to(folder.resolve()):
        print("playtrace_debrief: refusing --out inside the recordings directory (the recordings are read-only)",
              file=sys.stderr)
        return 2
    sessions, skipped = load_sessions(folder, args.day, args.since)
    scope = f"day {args.day}" if args.day else f"since {args.since}" if args.since else "all days"
    text = render(sessions, skipped, scope, args.drop_window)
    if args.out:
        args.out.write_text(text, encoding="utf-8")
        print(f"playtrace_debrief: {len(sessions)} sessions, wrote {args.out.name}")
    else:
        sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
