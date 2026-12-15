"""TRACE-DEBRIEF-01: the playtrace debrief on tiny synthetic sessions (no real recording is read)."""
from __future__ import annotations

import getpass
import json
import os
import shutil
import socket
import struct
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import playtrace_debrief as ptd  # noqa: E402

RIGHT = struct.unpack("<I", struct.pack("<f", 1.0))[0]
DAY = "2026-12-04"
BASE = 1_796_378_400.0  # a fixed instant on 2026-12-04 (UTC); only differences matter


def tick(t: int, buttons: int = 0, axis: int = 0, events: list[tuple[str, str]] | None = None) -> str:
    return json.dumps({
        "t": t, "ep": 0, "et": t + 1, "slots": [[axis, buttons], [0, 0]], "hero": [[axis, buttons], [0, 0]],
        "ev": [{"i": i, "k": k, "d": d} for i, (k, d) in enumerate(events or [])],
    })


class DebriefTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self.root = self.tmp / "playtrace"
        self.root.mkdir()

    def session(self, sid: str, room: str, end: float, ticks: list[str], control: list[dict],
                manifest: dict | None = None, enemies: int = 0) -> Path:
        folder = self.root / sid
        folder.mkdir()
        body = {
            "schema": "playtrace-session/1", "session_id": sid, "run_kind": "human",
            "started_on_utc_day": DAY, "build_commit": "abcdef0123456789", "build_dirty": False,
            "feature_flags": {"f01_room": room, "cf02_rules": "true", "boss": "false"},
            "reset": {"source": "f01_room", "name": f"f01_{room}"}, "status": "completed",
        }
        body.update(manifest or {})
        (folder / "ticks-000000.jsonl").write_text("\n".join(ticks) + "\n", encoding="utf-8")
        (folder / "control.jsonl").write_text(
            "".join(json.dumps({"seq": i, "at_t": at, "ev": ev}) + "\n" for i, (at, ev) in enumerate(control)),
            encoding="utf-8")
        (folder / "diagnostics.jsonl").write_text(
            json.dumps({"t": 0, "hp": [4, 4], "enemies": 2}) + "\n"
            + json.dumps({"t": len(ticks) - 1, "hp": [4, 4], "enemies": enemies}) + "\n", encoding="utf-8")
        (folder / "manifest.json").write_text(json.dumps(body), encoding="utf-8")
        os.utime(folder / "manifest.json", (end, end))
        return folder

    def fight(self) -> None:
        """A 600-tick boss room: two deaths to the Hoarder, a dropped kick, a late punch, a refused special."""
        rows = [tick(t) for t in range(600)]
        rows[10] = tick(10, buttons=2, events=[("MoveStarted", "MoveStarted { tick: 11, move_id: Jab, instance: 1 }")])
        rows[100] = tick(100, buttons=4)                     # a kick press that starts nothing: dropped
        rows[30] = tick(30, buttons=4 | 64, axis=RIGHT)      # Down + Physical: a stomp input, move 5 ticks later
        rows[35] = tick(35, events=[("MoveStarted", "MoveStarted { tick: 36, move_id: Stomp, instance: 2 }")])
        rows[40] = tick(40, buttons=8, events=[("SpecialRejected", "SpecialRejected { tick: 41, hero: 0, reason: Cooldown }")])
        rows[50] = tick(50, events=[("PileBoss", "PileBoss { tick: 51, event: Engaged }")])
        rows[60] = tick(60, events=[("HeroHurt", "HeroHurt { tick: 61, source: 20556, health_left: 2, hero: Carl }")])
        rows[90] = tick(90, events=[
            ("HeroHurt", "HeroHurt { tick: 91, source: 20556, health_left: 0, hero: Carl }"),
            ("HeroDefeated", "HeroDefeated { tick: 91, hero: Carl }")])
        rows[140] = tick(140, events=[("Respawn", "Respawn { tick: 141, checkpoint: 0 }")])
        rows[150] = tick(150, buttons=2)                     # a punch answered 20 ticks later: late at 12, fine at 30
        rows[170] = tick(170, events=[("MoveStarted", "MoveStarted { tick: 171, move_id: Jab, instance: 3 }")])
        rows[200] = tick(200, events=[
            ("HeroHurt", "HeroHurt { tick: 201, source: 20556, health_left: 2, hero: Carl }"),
            ("PileBoss", "PileBoss { tick: 201, event: Hurt { source: Some(1), damage: 3, hp_left: 27 } }")])
        rows[210] = tick(210, events=[
            ("HeroHurt", "HeroHurt { tick: 211, source: 20556, health_left: 0, hero: Carl }"),
            ("HeroDefeated", "HeroDefeated { tick: 211, hero: Carl }")])
        rows[300] = tick(300, events=[
            ("WallSlam", "WallSlam { tick: 301, launch: 3, goblin: 1, instigator: Some(0) }"),
            ("EnemyDefeated", "EnemyDefeated { tick: 301, target: 1, cause: Melee, force: Heavy, instigator: Some(1) }")])
        rows[400] = tick(400, buttons=128)                   # an Interact press
        rows.insert(450, '{"t": 9999, "slots": [[0, 0')      # a truncated line: skipped and counted
        control = [
            (0, {"k": "episode_begin", "episode": 0, "reason": "start"}),
            (0, {"k": "drive_change", "live": True, "controlled": 0}),
            (140, {"k": "episode_begin", "episode": 1, "reason": "demo_defeat_respawn"}),
            (260, {"k": "episode_begin", "episode": 2, "reason": "demo_defeat_respawn"}),
            (599, {"k": "exit", "reason": "f01_run_relaunch"}),
        ]
        self.session("aaaaaa11112222", "hoarder", BASE, rows, control)

    def corridor(self) -> None:
        """A 300-tick combat room 5 s later, from an older build whose manifest lacks most fields."""
        rows = [tick(t, axis=RIGHT) for t in range(300)]
        rows[100] = tick(100, buttons=2, axis=RIGHT, events=[
            ("MoveStarted", "MoveStarted { tick: 101, move_id: Jab, instance: 1 }"),
            ("EnemyDefeated", "EnemyDefeated { tick: 101, target: 0, cause: Melee, force: Routine, instigator: Some(0) }")])
        folder = self.session("bbbbbb33334444", "ring_split", BASE + 10.0, rows,
                              [(299, {"k": "exit", "reason": "app_quit"})],
                              manifest={"feature_flags": {"f01_room": "ring_split"}, "reset": {}})
        (folder / "diagnostics.jsonl").unlink()            # an older session without diagnostics

    def report(self, *args: str) -> str:
        out = self.tmp / "debrief.md"
        self.assertEqual(ptd.main(["--dir", str(self.root), "--out", str(out), *args]), 0)
        return out.read_text(encoding="utf-8")

    def row(self, text: str, room: str, table: int) -> list[str]:
        rows = [line for line in text.splitlines() if line.startswith(f"| `{room}` |")]
        return [cell.strip() for cell in rows[table].strip("|").split("|")]

    def test_room_tables(self) -> None:
        self.fight()
        self.corridor()
        text = self.report("--day", DAY)
        self.assertTrue(text.startswith("# ") and text.endswith("\n"))
        self.assertIn("from 2 recorded human sessions (day 2026-12-04), grouped into 1 runs", text)
        # room | kind | launches | first clear | total | attempts | deaths | causes | hits | hp lost | band
        self.assertEqual(self.row(text, "hoarder", 0),
                         ["`hoarder`", "boss", "1", "10", "10", "3", "2 / 0", "Hoarder 2", "4 / 0", "8 / 0",
                          "CORRIDOR: under 25 s"])
        # room | presses | moves | unanswered | unanswered and not refused | stomp inputs | swaps | rejected |
        # kills | boss damage | systems
        usage = self.row(text, "hoarder", 1)
        self.assertEqual(usage[1], "primary 2, physical 2, down 1, special 1, interact 1")
        self.assertEqual(usage[2], "Jab 2, Stomp 1")
        # Five checked presses: the kick at 100 and the punch at 150 get no move within 12 ticks, the
        # special at 40 is refused on its tick; the punch at 10 and the stomp at 30 are answered.
        self.assertEqual(usage[3:5], ["60 % (3/5)", "40 % (2/5)"])
        self.assertEqual(usage[5:10], ["1", "0", "special (Cooldown) 1", "0 / 1 / 0", "Donut 3"])
        self.assertEqual(usage[10], "WallSlam 1, Interact press 1")
        self.assertEqual(self.row(text, "ring_split", 0)[1:7], ["combat", "1", "5", "5", "1", "0 / 0"])
        self.assertEqual(self.row(text, "ring_split", 0)[10], "CORRIDOR: under 25 s")
        self.assertEqual(self.row(text, "ring_split", 1)[8], "1 / 0 / 0")
        self.assertIn("Carl primary: unanswered 33 % (1/3), unanswered and not refused 33 % (1/3)", text)
        self.assertIn("Carl special: unanswered 100 % (1/1), unanswered and not refused 0 % (0/1)", text)
        self.assertIn("- **The same at 30 ticks**", text)
        self.assertIn("in the 12 ticks after it", text)
        # The first audit's wider window: the late punch is answered, the kick and the special are not.
        wide = self.report("--day", DAY, "--drop-window", "30")
        self.assertEqual(self.row(wide, "hoarder", 1)[3:5], ["40 % (2/5)", "20 % (1/5)"])
        self.assertIn("in the 30 ticks after it", wide)
        self.assertNotIn("The same at 30 ticks", wide)
        self.assertIn("**Where it ended:** `ring_split` (session `bbbbbb`), exit `app_quit`, unknown enemies alive", text)
        self.assertIn("and missing files: ticks 1, missing diagnostics file 1.", text)
        self.assertIn("build abcdef01", text)
        self.assertIn("- **Corridors**", text)
        self.assertIn("`ring_split` (combat, run 1: 5 s, 0 deaths)", text)
        self.assertIn("`hoarder` (boss, run 1: 10 s, 2 deaths)", text)

    def test_a_refused_cast_is_not_a_dropped_press(self) -> None:
        """Donut driven by the human: Primary on an empty mana track is refused, a silent swat press is not."""
        rows = [tick(t) for t in range(120)]
        rows[5] = tick(5, buttons=2, events=[("Mana", "Mana(CastRejected { tick: 6, hero: 1, reason: Dry })")])
        rows[40] = tick(40, buttons=2)
        rows[80] = tick(80, buttons=2, events=[("MoveStarted", "MoveStarted { tick: 81, move_id: MagicMissile, instance: 1 }")])
        folder = self.session("abcabc00001111", "corral", BASE, rows,
                              [(0, {"k": "drive_change", "live": True, "controlled": 1})])
        session = ptd.Session(folder)
        self.assertEqual(ptd.drop_counts([session], "Donut primary", 12), (3, 2, 1))
        self.assertEqual(ptd.drop_counts([session], "Carl", 12), (0, 0, 0))
        self.assertEqual(ptd.drop_rates([session], "", 12), ("67 % (2/3)", "33 % (1/3)"))

    def test_bands_follow_the_room_kind(self) -> None:
        verdict = ptd.band_verdict
        # First room of a floor: no time band, 0 to 1 deaths.
        self.assertEqual(verdict("first", 198, 10), ("wall", "WALL: 10 deaths, limit 1"))
        self.assertEqual(verdict("first", 43, 1), ("in", "in band"))
        self.assertEqual(verdict("first", 5, 0), ("in", "in band"))
        # Combat: 45 to 120 s, 0 to 2 deaths, never under 25 s.
        self.assertEqual(verdict("combat", 60, 2), ("in", "in band"))
        self.assertEqual(verdict("combat", 60, 3), ("wall", "WALL: 3 deaths, limit 2"))
        self.assertEqual(verdict("combat", 148, 4), ("wall", "WALL: over 45 to 120 s; 4 deaths, limit 2"))
        self.assertEqual(verdict("combat", 30, 0), ("under", "under band: under 45 to 120 s"))
        self.assertEqual(verdict("combat", 13, 1), ("corridor", "CORRIDOR: under 25 s"))
        # Boss or miniboss: 60 to 150 s, 1 to 4 deaths.
        self.assertEqual(verdict("boss", 101, 3), ("in", "in band"))
        self.assertEqual(verdict("boss", 150, 4), ("in", "in band"))
        self.assertEqual(verdict("boss", 335, 12), ("wall", "WALL: over 60 to 150 s; 12 deaths, limit 4"))
        self.assertEqual(verdict("boss", 100, 0), ("under", "under band: 0 deaths, band 1 to 4"))
        self.assertEqual(verdict("boss", 100, 5), ("wall", "WALL: 5 deaths, limit 4"))
        # Quiet: no time band, no death.
        self.assertEqual(verdict("quiet", 10, 0), ("in", "in band"))
        self.assertEqual(verdict("quiet", 90, 1), ("wall", "WALL: 1 deaths, limit 0"))

    def test_room_kinds_come_from_the_table(self) -> None:
        self.assertEqual(ptd.room_kind("act1_chase", []), ("first", False))
        self.assertEqual(ptd.room_kind("dozer", []), ("combat", False))
        self.assertEqual(ptd.room_kind("hoarder", []), ("boss", False))
        self.assertEqual(ptd.room_kind("rest_camp", []), ("quiet", False))
        floor = json.loads((ROOT / "assets/levels/f01_late/manifest.json").read_text(encoding="utf-8"))["rooms"]
        self.assertEqual([room["id"] for room in floor if room["id"] not in ptd.ROOM_KINDS], [])
        # A session with nothing in it does not turn a combat room into a quiet one; an unknown id is
        # inferred from the session and says so.
        rows = [tick(t) for t in range(60)]
        self.session("dozdoz00002222", "dozer", BASE, rows, [])
        self.session("mysmys00003333", "mystery_room", BASE + 5, rows, [])
        text = self.report()
        self.assertEqual(self.row(text, "dozer", 0)[1], "combat")
        self.assertEqual(self.row(text, "dozer", 0)[10], "CORRIDOR: under 25 s")
        self.assertEqual(self.row(text, "mystery_room", 0)[1], "combat (inferred)")  # the fixture saw enemies

    def test_out_inside_the_recordings_is_refused(self) -> None:
        self.fight()
        inside = self.root / "debrief.md"
        self.assertEqual(ptd.main(["--dir", str(self.root), "--out", str(inside)]), 2)
        self.assertEqual(ptd.main(["--dir", str(self.root), "--out", str(self.root / "aaaaaa11112222" / "x.md")]), 2)
        self.assertFalse(inside.exists())
        self.assertEqual(sorted(p.name for p in (self.root / "aaaaaa11112222").iterdir()),
                         ["control.jsonl", "diagnostics.jsonl", "manifest.json", "ticks-000000.jsonl"])

    def test_runs_split_on_a_long_gap_and_day_filter(self) -> None:
        self.fight()
        rows = [tick(t) for t in range(60)]
        self.session("cccccc55556666", "corral", BASE + 3 * 3600, rows, [])
        self.session("dddddd77778888", "corral", BASE + 90000, rows, [],
                     manifest={"started_on_utc_day": "2026-12-05"})
        self.session("eeeeee99990000", "corral", BASE + 100, rows, [], manifest={"run_kind": "scripted_bot"})
        (self.root / "ffffff").mkdir()                       # a folder with no manifest at all
        text = self.report("--day", DAY)
        self.assertIn("from 2 recorded human sessions (day 2026-12-04), grouped into 2 runs", text)
        self.assertIn("## Run 2:", text)
        self.assertNotIn("dddddd", text)
        self.assertIn("not a human session 1", text)
        self.assertIn("no readable manifest 1", text)
        self.assertIn("from 3 recorded human sessions (since 2026-12-04)", self.report("--since", DAY))

    def test_no_local_paths_or_identities(self) -> None:
        self.fight()
        self.corridor()
        text = self.report()
        for needle in (str(self.tmp), str(Path.home()), tempfile.gettempdir(), "aaaaaa11112222"):
            self.assertNotIn(needle, text)
        for name in (getpass.getuser(), socket.gethostname()):
            if len(name) >= 3:
                self.assertNotIn(name, text)

    def test_missing_directory_is_an_error(self) -> None:
        self.assertEqual(ptd.main(["--dir", str(self.tmp / "nope")]), 2)

    def test_source_names(self) -> None:
        self.assertEqual(ptd.source_name("17498"), "Dozer wheel")
        self.assertEqual(ptd.source_name(str(0x5357 | (6 << 16))), "Scatterer")
        self.assertEqual(ptd.source_name("3"), "goblin or llama")
        self.assertEqual(ptd.source_name(None), "unknown")


if __name__ == "__main__":
    unittest.main()
