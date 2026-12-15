"""ROOM-SHOTS: the pure parts of scripts/room_shots.py (no game launch, no display).

The pilot table must cover every room of the floor run, the launch line must be silent and
save-free, and the squint and luma maths are checked on synthetic images.
"""
from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import room_shots as rs  # noqa: E402


def grey(value: int) -> tuple[int, int, int]:
    return (value, value, value)


class PilotTableTests(unittest.TestCase):
    def test_the_table_covers_every_room_of_the_manifest(self) -> None:
        manifest = json.loads((ROOT / rs.MANIFEST).read_text(encoding="utf-8"))
        ids = [row["id"] for row in manifest["rooms"]]
        self.assertEqual(len(ids), 20)
        self.assertEqual(sorted(set(ids) - set(rs.PILOTS)), [], "rooms without a pilot entry")
        self.assertEqual(sorted(set(rs.PILOTS) - set(ids)), [], "pilot entries for rooms the manifest does not list")
        self.assertEqual([row["id"] for row in rs.manifest_rooms(ROOT)], ids)

    def test_every_pilot_is_a_known_flag(self) -> None:
        flags = {"--act1-pilot", "--rest-pilot", "--room-pilot", "--warren-pilot", "--yard-pilot", "--trog-pilot",
                 "--ring-pilot"}
        for room, pilot in rs.PILOTS.items():
            if pilot:
                self.assertIn(pilot[0], flags, room)

    def test_the_launch_line_is_save_free_and_silent(self) -> None:
        command = rs.game_command(Path("/x/floor01_scene"), "dozer", (60, 4, 16), Path("/out/dozer/frames"))
        self.assertEqual(command[:2], ["/x/floor01_scene", "--no-save"])
        self.assertIn("--no-audio", command)
        self.assertIn("--no-record", command)
        self.assertEqual(command[command.index("--capture-sequence") + 1], "60:4:16")
        self.assertEqual(command[command.index("--capture-dir") + 1], "/out/dozer/frames")
        self.assertEqual(command[-2:], ["--room-pilot", "dozer:run"])
        self.assertNotIn("--f01-run", command)
        with self.assertRaises(KeyError):
            rs.game_command(Path("/x/floor01_scene"), "no_such_room", (60, 4, 16), Path("/out"))

    def test_the_environment_uses_the_private_display_only(self) -> None:
        env = rs.game_env(173, {"DISPLAY": ":0", "WAYLAND_DISPLAY": "wayland-0", "HOME": "/h"})
        self.assertEqual(env["DISPLAY"], ":173")
        self.assertNotIn("WAYLAND_DISPLAY", env)
        self.assertEqual((env["FLOORBREAK_SAVE"], env["FLOORBREAK_AUDIO"]), ("off", "off"))
        self.assertEqual(env["HOME"], "/h")


class ArgumentTests(unittest.TestCase):
    MANIFEST = [{"id": "boiler", "title": "Goblin Boiler"}, {"id": "hazards", "title": "Slimes"},
                {"id": "juicer", "title": "The Juicer"}]

    def parse(self, *argv: str):
        return rs.build_parser().parse_args(list(argv))

    def test_rooms_come_back_in_run_order(self) -> None:
        rooms = rs.resolve_rooms(self.parse("juicer", "boiler"), self.MANIFEST)
        self.assertEqual([room["id"] for room in rooms], ["boiler", "juicer"])
        self.assertEqual([room["id"] for room in rs.resolve_rooms(self.parse("--all"), self.MANIFEST)],
                         ["boiler", "hazards", "juicer"])

    def test_bad_requests_are_refused(self) -> None:
        for argv in (["--all", "boiler"], [], ["nowhere"], ["boiler", "juicer", "--fight-tick", "300"],
                     ["--all", "--ticks", "100:4:16"], ["boiler", "--horizon", "30"], ["boiler", "--jobs", "0"]):
            with self.assertRaises(ValueError, msg=str(argv)):
                rs.resolve_rooms(self.parse(*argv), self.MANIFEST)
        with self.assertRaises(ValueError):
            rs.resolve_rooms(self.parse("--all"), self.MANIFEST + [{"id": "new_room", "title": "New"}])

    def test_the_tick_sequence(self) -> None:
        self.assertEqual(rs.parse_sequence("150:3:20"), (150, 3, 20))
        for bad in ("150:3", "a:b:c", "150:0:20", "150:3:0", "150:3:2000", "150:3:20:1"):
            with self.assertRaises(ValueError, msg=bad):
                rs.parse_sequence(bad)
        args = self.parse("juicer", "--ticks", "600:3:21", "--out", "/tmp/x")
        self.assertEqual(args.ticks, (600, 3, 21))
        self.assertEqual(args.out, Path("/tmp/x"))
        self.assertEqual((args.start_tick, args.strip_step, args.strip_count, args.jobs), (60, 4, 16, 4))


class LogTests(unittest.TestCase):
    LOG = "\n".join([
        "FLOOR1_CAPTURE index=0 tick=90 file=/out/frames/frame_0000_tick_00090.png",
        "FLOOR1_SCENE_STATE tick=90 hero=269.833,118.000 cam=54,292 hash=f8e2a5644668470b",
        "COMBAT_STATE fixture=f01_mastery seed=0x1 tick=90 elapsed=90 hero_hp=4 deaths=0 "
        "enemies=e0=372.134/2,e1=490.000/0 hash=1d93441f86d23482 llamas=l0=586.666/3 demo_cp=0",
        "COMBAT_EVENT tick=45 kind=llama_tell llama=0",
        "COMBAT_EVENT tick=129 kind=hit move=magic_missile instance=4 target=0 damage=1",
        "COMBAT_STATE fixture=boss01_scene seed=0x2 tick=150 elapsed=150 hero_hp=4 deaths=0 enemies= hash=5c boss=35/36/stun/p1 boss_x=130.00",
        "FLOOR1_CAPTURE_SEQUENCE_DONE count=1",
    ])

    def test_the_log_is_parsed(self) -> None:
        parsed = rs.parse_log(self.LOG)
        self.assertTrue(parsed["done"])
        self.assertEqual(parsed["scene"][90], {"hero_x": 269.833, "hero_y": 118.0, "cam_left": 54, "cam_top": 292})
        self.assertEqual(parsed["actors"][90]["enemies"],
                         [{"x": 372.134, "hp": 2}, {"x": 490.0, "hp": 0}, {"x": 586.666, "hp": 3}])
        self.assertIsNone(parsed["actors"][90]["boss_x"])
        self.assertEqual(parsed["actors"][150], {"enemies": [], "boss_x": 130.0})
        self.assertEqual(parsed["events"], [(45, "llama_tell"), (129, "hit")])
        self.assertEqual(parsed["frames"], [(0, 90, "/out/frames/frame_0000_tick_00090.png")])
        self.assertFalse(rs.parse_log("FLOOR1_SCENE_STATE tick=1 hero=0.0,0.0 cam=0,0 hash=0")["done"])

    def test_the_fight_tick_is_the_densest_combat_window(self) -> None:
        events = [(70, "move_started"), (300, "hit"), (310, "hero_hurt"), (330, "enemy_defeated"), (700, "hit")]
        tick, source = rs.pick_fight_tick(events, 60, 900, 64)
        self.assertEqual(tick, 332)
        self.assertIn("densest", source)
        # Blows outweigh chatter: three weak events lose against one window with two blows.
        events = [(100, "move_started"), (110, "mana_spent"), (120, "move_started"), (500, "hit"), (520, "hit")]
        self.assertEqual(rs.pick_fight_tick(events, 60, 900, 64)[0], 532)
        # The window never leaves the run, and a quiet room uses the middle of its run.
        self.assertEqual(rs.pick_fight_tick([(340, "hit")], 60, 344, 64)[0], 344)
        tick, source = rs.pick_fight_tick([(70, "evade_armed")], 60, 460, 64)
        self.assertEqual(tick, 260)
        self.assertIn("no fight", source)
        self.assertEqual(rs.pick_fight_tick([(2000, "hit")], 60, 900, 64)[0], 480)


class LumaTests(unittest.TestCase):
    def test_luma_uses_the_rec709_weights(self) -> None:
        image = Image.new("RGB", (3, 1))
        image.putdata([(255, 0, 0), (0, 255, 0), (0, 0, 255)])
        self.assertEqual(list(rs.luma_image(image).tobytes()), [54, 182, 18])
        self.assertEqual(list(rs.luma_image(Image.new("RGB", (1, 1), grey(200))).tobytes()), [200])

    def test_histogram_statistics(self) -> None:
        hist = [0] * 256
        hist[10], hist[20] = 90, 10
        self.assertEqual(rs.hist_stats(hist), {"pixels": 100, "mean": 11.0, "p10": 10, "p90": 10})
        self.assertEqual(rs.hist_stats([0] * 256), {"pixels": 0, "mean": None, "p10": None, "p90": None})

    def test_a_box_against_its_ring(self) -> None:
        image = Image.new("RGB", (200, 200), grey(40))
        image.paste(grey(140), (90, 80, 110, 120))
        luma = rs.luma_image(image)
        result = rs.box_against_ring(luma, (90, 80, 110, 120), ring=10)
        self.assertEqual(result["box_luma"]["mean"], 140.0)
        self.assertEqual(result["box_luma"]["pixels"], 20 * 40)
        self.assertEqual(result["ring_luma"]["mean"], 40.0)
        self.assertEqual(result["ring_luma"]["pixels"], 40 * 60 - 20 * 40)
        self.assertEqual((result["delta"], result["abs_delta"]), (100.0, 100.0))
        # A dark actor on a light wall: the sign is kept, the absolute value is the readability.
        dark = rs.box_against_ring(rs.luma_image(Image.new("RGB", (64, 64), grey(90))), (20, 20, 30, 30), ring=8)
        self.assertEqual(dark["delta"], 0.0)
        # The box and the ring are clipped to the bounds.
        clipped = rs.box_against_ring(luma, (-10, 190, 10, 220), ring=10, bounds=(0, 0, 200, 200))
        self.assertEqual(clipped["box"], [0, 190, 10, 200])
        self.assertEqual(clipped["box_luma"]["pixels"], 100)
        self.assertEqual(clipped["ring_luma"]["pixels"], 20 * 20 - 100)

    def test_the_bands_say_where_the_bright_pixels_are(self) -> None:
        foot = 286
        image = Image.new("RGB", (rs.VIEW_W, rs.VIEW_H), grey(30))
        image.paste(grey(250), (0, 100, 200, 150))  # a bright patch on the upper wall only
        report = rs.band_report(rs.luma_image(image), foot)
        bands = report["bands"]
        self.assertEqual(bands["upper_wall"]["rows"], [rs.HUD_ROWS, foot - rs.LANE_HEIGHT + 1])
        self.assertEqual(bands["lane"]["rows"], [foot - rs.LANE_HEIGHT + 1, foot + 1])
        self.assertEqual(bands["floor"]["rows"], [foot + 1, rs.DECK_BOTTOM_ROW])
        self.assertEqual(report["bright_threshold_luma"], 250)
        self.assertEqual(bands["upper_wall"]["bright_share"], 1.0)
        self.assertEqual(bands["lane"]["bright_share"], 0.0)
        self.assertGreater(bands["upper_wall"]["bright_density"], 1.0)
        self.assertEqual(bands["lane"]["luma"]["mean"], 30.0)
        self.assertAlmostEqual(sum(band["area_share"] for band in bands.values()), 1.0, places=2)


class HeroAndReportTests(unittest.TestCase):
    SHOE = (216, 59, 160)

    def frame(self, hero_x: int, foot: int = 286, shoe: bool = True) -> Image.Image:
        image = Image.new("RGB", (rs.VIEW_W, rs.VIEW_H), grey(50))
        image.paste(grey(150), (hero_x - 12, foot - 51, hero_x + 12, foot + 1))
        if shoe:
            image.paste(self.SHOE, (hero_x - 10, foot - 3, hero_x - 3, foot + 1))
            image.paste(self.SHOE, (hero_x + 3, foot - 3, hero_x + 10, foot + 1))
        image.paste(self.SHOE, (614, 334, 630, 350))  # a pink HUD icon far from the feet is ignored
        return image

    def test_the_hero_is_found_by_the_shoe_colour(self) -> None:
        self.assertTrue(rs.is_shoe_pixel(*self.SHOE))
        self.assertFalse(rs.is_shoe_pixel(246, 236, 236))
        found = rs.locate_hero(self.frame(300), 280.0, 286)
        self.assertTrue(found["located"])
        self.assertAlmostEqual(found["x"], 299.5, delta=1.0)
        self.assertAlmostEqual(found["shift_px"], 19.5, delta=1.0)
        self.assertFalse(rs.locate_hero(self.frame(300, shoe=False), 300.0, 286)["located"])
        self.assertFalse(rs.locate_hero(self.frame(300), 300.0, 200)["located"])

    def test_the_value_report_is_honest_about_what_it_measures(self) -> None:
        scene = {"hero_x": 334.0, "hero_y": 118.0, "cam_left": 54, "cam_top": 292}
        actors = {"enemies": [{"x": 454.0, "hp": 2}, {"x": 500.0, "hp": 0}, {"x": 2000.0, "hp": 2}], "boss_x": None}
        report = rs.value_report(self.frame(300), scene, actors, None)
        self.assertIn("not available", report["actor_masks"])
        hero = report["hero"]
        self.assertTrue(hero["located"])
        self.assertEqual(hero["foot_row"], 286)
        self.assertEqual(hero["logged_screen_x"], 280.0)
        self.assertGreater(hero["delta"], 60)
        self.assertEqual(hero["box"][3] - hero["box"][1], rs.HERO_BOX[1])
        in_view = report["enemies"]["in_view"]
        self.assertEqual(len(in_view), 1, "a defeated enemy and one outside the view are not measured")
        self.assertTrue(in_view[0]["approximate"])
        self.assertAlmostEqual(in_view[0]["screen_x"], 400.0 + hero["shift_px"], delta=0.1)
        self.assertIn("Approximate", report["enemies"]["method"])
        json.dumps(report)
        # No logged state: bands only, nothing invented for the actors.
        bare = rs.value_report(self.frame(300), None, None, None)
        self.assertFalse(bare["hero"]["located"])
        self.assertEqual(bare["enemies"]["in_view"], [])
        self.assertIn("bands", bare)
        text = rs.format_report("x", "X", {"fight_tick": 1, "fight_tick_source": "s", "start_tick": 60,
                                           "strip_sequence": "1:4:16", "pilot": ""}, bare)
        self.assertTrue(text.startswith("# Value report: x"))
        self.assertIn("Not measured", text)
        floor = rs.format_floor_report([{"room": "x", "facts": {"fight_tick": 1}, "report": report},
                                        {"room": "y", "error": "boom"}])
        self.assertIn("| x | 1 |", floor)
        self.assertIn("failed: boom", floor)


class PictureTests(unittest.TestCase):
    def test_the_squint_image(self) -> None:
        image = Image.new("RGB", (rs.VIEW_W, rs.VIEW_H), grey(0))
        image.paste(grey(200), (0, 0, 320, 360))  # left half light
        image.paste(grey(100), (320, 0, 324, 8))  # half of one 8x8 block
        small, large = rs.squint(image)
        self.assertEqual((small.size, small.mode), ((80, 45), "L"))
        self.assertEqual(large.size, (640, 360))
        self.assertEqual(small.getpixel((0, 0)), 200)
        self.assertEqual(small.getpixel((79, 44)), 0)
        self.assertEqual(small.getpixel((40, 0)), 50)  # the box filter averages the block
        self.assertEqual(large.getpixel((327, 7)), 50)  # nearest neighbour at 8x
        self.assertEqual(large.getpixel((328, 0)), 0)

    def test_the_strip_tile_follows_the_hero_and_stays_in_the_view(self) -> None:
        width, height = rs.STRIP_CROP
        self.assertEqual(rs.strip_crop_box(320.0, 286), (248, 303 - height, 248 + width, 303))
        self.assertEqual(rs.strip_crop_box(5.0, 286)[0], 0)
        self.assertEqual(rs.strip_crop_box(639.0, 286)[2], rs.VIEW_W)
        box = rs.strip_crop_box(320.0, 359)
        self.assertEqual((box[3], box[3] - box[1]), (rs.VIEW_H, height))

    def test_tiles_and_zoom(self) -> None:
        cells = [Image.new("RGB", (10, 6), grey(v)) for v in (10, 20, 30)]
        sheet = rs.tile(cells, 2)
        self.assertEqual(sheet.size, (20, 12))
        self.assertEqual(sheet.getpixel((15, 3)), grey(20))
        self.assertEqual(sheet.getpixel((5, 9)), grey(30))
        self.assertEqual(rs.zoom(cells[0], 3).size, (30, 18))



class ClaimRoomDir(unittest.TestCase):
    """The output directory guard: the tool replaces only directories it made itself."""

    def test_a_new_directory_is_made_and_marked(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            room = Path(tmp) / "boiler"
            rs.claim_room_dir(room)
            self.assertTrue((room / rs.MARKER).is_file())

    def test_its_own_directory_is_replaced(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            room = Path(tmp) / "boiler"
            rs.claim_room_dir(room)
            (room / "fight.png").write_bytes(b"old")
            rs.claim_room_dir(room)
            self.assertFalse((room / "fight.png").exists())
            self.assertTrue((room / rs.MARKER).is_file())

    def test_a_foreign_directory_is_refused_and_left_alone(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            room = Path(tmp) / "boiler"
            room.mkdir()
            (room / "keep.txt").write_text("mine", encoding="utf-8")
            with self.assertRaises(RuntimeError):
                rs.claim_room_dir(room)
            self.assertEqual((room / "keep.txt").read_text(encoding="utf-8"), "mine")

    def test_a_file_in_the_way_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            room = Path(tmp) / "boiler"
            room.write_text("not a directory", encoding="utf-8")
            with self.assertRaises(RuntimeError):
                rs.claim_room_dir(room)
            self.assertTrue(room.is_file())

    def test_the_launch_line_carries_the_scale(self) -> None:
        command = rs.game_command(Path("bin"), "boiler", (10, 1, 1), Path("out"), scale=3)
        self.assertEqual(command[1], "--no-save")
        self.assertEqual(command[command.index("--scale") + 1], "3")

if __name__ == "__main__":
    unittest.main()
