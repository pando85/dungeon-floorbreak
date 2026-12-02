"""ENV-FINISH-ELEMENTAL (the scalded and dissolved sheets of the goblin A and B and the llama): spec rules the shared
pixel-art toolkit does not cover. The toolkit validators run with ``python3 -m scripts.pixelart validate`` on the six
``*.pixelart.json`` configs under ``assets/source/characters/{goblin,llama}/death``. See
``docs/02-art/env-finish-elemental-spec.md`` sections 3 to 9 (ELEM-AT2 to AT6)."""
from __future__ import annotations

import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT))

import author_elemental_finish as ef  # noqa: E402
import author_elemental_keys as ek  # noqa: E402
import pixel_grid_to_ase as pg  # noqa: E402
from scripts.pixelart import validators  # noqa: E402
from scripts.pixelart.config import load_config  # noqa: E402

SHEETS = ef.SHEETS
GORE = "gore"


def load(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def cels(grid: dict, frame: int, layer: str) -> dict:
    return {(x, y): c for y, row in enumerate(grid["frames"][frame]["cels"].get(layer, [])) for x, c in enumerate(row)
            if c != "."}


def union(grid: dict, frame: int, layers) -> set:
    out: set = set()
    for layer in layers:
        out |= set(cels(grid, frame, layer))
    return out


class SourceTests(unittest.TestCase):
    def test_committed_sources_manifests_and_fixtures_match_the_generator(self):
        for path, text in ef.outputs():
            self.assertEqual(path.read_text(encoding="utf-8"), text, str(path.relative_to(ROOT)))
        for key, s in SHEETS.items():
            self.assertEqual(s["ase"].read_bytes(), pg.grid_to_ase(load(s["grid"])), key)
            self.assertEqual(s["manifest"].read_text(encoding="utf-8"), ef.dump_json(ef.manifest_for(key)), key)

    def test_the_design_keys_still_match_their_generator(self):
        for path, doc in ek.build().items():
            self.assertEqual(path.read_text(encoding="utf-8"), ek.dump(doc), str(path.relative_to(ROOT)))

    def test_canvas_pivot_tags_and_ticks_follow_the_spec(self):
        counts = {"goblin_a_burned": 8, "goblin_b_burned": 8, "goblin_a_dissolved": 10, "goblin_b_dissolved": 10,
                  "llama_burned": 7, "llama_dissolved": 9}
        for key, s in SHEETS.items():
            g = load(s["grid"])
            self.assertEqual(g["canvas"], [64, 56] if s["species"] == "goblin" else [96, 72], key)
            self.assertEqual(g["pivot"], [28, 55] if s["species"] == "goblin" else [44, 71], key)
            self.assertEqual(len(g["frames"]), counts[key], key)
            for frame, row in zip(g["frames"], s["rows"]):
                self.assertEqual(frame["duration_ms"], ef.ms(row[2]), key)
        # Spec section 5: the ticks of the first tag and the loop lengths.
        ticks = lambda key, tag: [r[2] for r in SHEETS[key]["rows"] if r[1] == tag]  # noqa: E731
        self.assertEqual(ticks("goblin_a_burned", "scald_contact"), [6, 6, 12, 6])
        self.assertEqual(ticks("goblin_a_dissolved", "dissolve_sink"), [6, 8, 8, 12, 12, 12])
        self.assertEqual(ticks("llama_burned", "scald_contact"), [12, 8, 8])
        self.assertEqual(ticks("llama_dissolved", "dissolve_sink"), [6, 8, 12, 12, 12])
        for key in ("goblin_a_burned", "llama_burned"):
            self.assertEqual(ticks(key, "scalded_steam"), [12, 12], key)
        for key in ("goblin_a_dissolved", "llama_dissolved"):
            self.assertEqual(ticks(key, "dissolved_bubbles"), [16, 16], key)
        manifest = load(SHEETS["goblin_a_burned"]["manifest"])["elemental_finish"]["timeline"]
        self.assertEqual(manifest["loop_ticks"], 150)
        self.assertEqual(load(SHEETS["llama_dissolved"]["manifest"])["elemental_finish"]["timeline"]["loop_ticks"], 240)

    def test_layers_are_the_spec_layers_in_order(self):
        want = {"goblin_a_burned": ["body", "weapon", "gore", "steam"],
                "goblin_b_burned": ["body", "weapon", "accessory", "gore", "steam"],
                "goblin_a_dissolved": ["body", "weapon", "acid", "gore"],
                "goblin_b_dissolved": ["body", "weapon", "accessory", "acid", "gore"],
                "llama_burned": ["body", "gore", "molten", "steam"],
                "llama_dissolved": ["body", "acid", "gore", "molten"]}
        for key, layers in want.items():
            self.assertEqual(load(SHEETS[key]["grid"])["layers"], layers, key)
            manifest = load(SHEETS[key]["manifest"])["elemental_finish"]
            self.assertEqual(manifest["layers"], layers, key)
            self.assertEqual(manifest["preset_layer"], GORE)
            self.assertNotIn(GORE, manifest["always_shown_layers"])           # ELEM-AT6
            for fx in ("steam", "acid", "molten"):
                if fx in layers:
                    self.assertIn(fx, manifest["always_shown_layers"], key)


class PaletteTests(unittest.TestCase):
    def test_at_most_twenty_colours_all_from_an_approved_palette(self):
        approved = {}
        for entries in (ef.SOURCE_PALETTE["goblin"], ef.SOURCE_PALETTE["llama"], ef.FX_PALETTE["burned"],
                        ef.FX_PALETTE["dissolved"]):
            for e in entries:
                approved.setdefault(e["rgba"], set()).add(e["name"])
        for key, s in SHEETS.items():
            g = load(s["grid"])
            self.assertLessEqual(len(g["palette"]), 20, key)                  # ELEM-AT2
            source = {e["key"]: e for e in ef.SOURCE_PALETTE[s["species"]] + ef.FX_PALETTE[s["effect"]]}
            for e in g["palette"]:
                self.assertEqual(e["rgba"], source[e["key"]]["rgba"], f"{key} {e['key']}")
                self.assertIn(e["rgba"], approved)
            # Steam uses only the two DOZ-01 keys (never the white spark key), acid only the four HZB-AD1 keys.
            keys = {e["key"] for e in g["palette"]}
            if s["effect"] == "burned":
                self.assertTrue({";", "/"} <= keys and "*" not in keys, key)
            else:
                self.assertTrue({"$", "&", "'", "("} <= keys, key)

    def test_each_layer_uses_only_its_keys(self):
        for key, s in SHEETS.items():
            g = load(s["grid"])
            for n in range(len(g["frames"])):
                for layer in g["layers"]:
                    used = set(cels(g, n, layer).values())
                    if layer == "steam":
                        self.assertLessEqual(used, {";", "/"}, f"{key} {n}")
                    if layer == "acid":
                        self.assertLessEqual(used, set("$&'("), f"{key} {n}")
                    if layer == "molten":
                        self.assertLessEqual(used, set("KORr"), f"{key} {n}")
                    if layer == GORE:
                        self.assertLessEqual(used, set("BPRg"), f"{key} {n}")
                    if layer == "accessory":
                        self.assertNotIn("P", used, f"{key} {n}: P is gore-only")
                    if layer not in ("steam", "acid", "gore"):
                        # The wet band of a dissolve frame (spec section 2, ``waterline``) is body recoloured with the
                        # acid ramp; steam keys and the lit acid key never sit on the body.
                        wet = set("$&'") if s["effect"] == "dissolved" else set()
                        self.assertFalse(used & (set("$&'(;/") - wet), f"{key} {n} {layer}")


class LintTests(unittest.TestCase):
    def test_no_orphan_or_isolated_pixel_with_gore_drawn_or_hidden(self):             # ELEM-AT2
        for key, s in SHEETS.items():
            g = load(s["grid"])
            for grid in (g, ef.without_layer(g, GORE)):
                rep = pg.lint_grid(grid)
                self.assertEqual(sum(rep["orphan_count_per_frame"]), 0, key)
                self.assertEqual(sum(rep["isolated_count_per_frame"]), 0, key)

    def test_the_contact_row_is_the_pivot_row_and_the_margin_holds(self):
        for key, s in SHEETS.items():
            g = load(s["grid"])
            w, h = g["canvas"]
            rep = pg.lint_grid(g)
            self.assertTrue(rep["every_frame_bottom_equals_pivot"], key)
            for f in rep["frames"]:
                left, _top, right, bottom = f["bbox"]
                self.assertEqual(bottom, g["pivot"][1], f"{key} {f['frame']}")
                self.assertGreaterEqual(left, 1, f"{key} {f['frame']}")
                self.assertLessEqual(right, w - 2, f"{key} {f['frame']}")


class KeyTests(unittest.TestCase):
    def test_key_frames_are_the_committed_keys_on_every_layer(self):                  # ELEM-AT3
        for key, s in SHEETS.items():
            g = load(s["grid"])
            keys = load(ef.KEY_SOURCE[s["kind"]])
            for frame, src in s["key_src_frames"].items():
                for layer in keys["layers"]:
                    self.assertEqual(g["frames"][frame]["cels"][layer], keys["frames"][src]["cels"][layer],
                                     f"{key} frame {frame} layer {layer}")
                self.assertEqual(s["rows"][frame][3], "key", key)
        for kind, name in ef.FIXTURE_NAMES.items():
            fixture = load(ef.FIXTURES / name)
            self.assertEqual(len(fixture["keys"]), 2, kind)

    def test_variant_b_is_variant_a_plus_the_accessory_layer(self):
        for kind in ("goblin_burned", "goblin_dissolved"):
            a = load(SHEETS[kind.replace("goblin_", "goblin_a_")]["grid"])
            b = load(SHEETS[kind.replace("goblin_", "goblin_b_")]["grid"])
            self.assertEqual((a["canvas"], a["pivot"], a["tags"]), (b["canvas"], b["pivot"], b["tags"]))
            self.assertEqual([f["duration_ms"] for f in a["frames"]], [f["duration_ms"] for f in b["frames"]])
            for n in range(len(a["frames"])):
                for layer in a["layers"]:
                    self.assertEqual(a["frames"][n]["cels"][layer], b["frames"][n]["cels"][layer],
                                     f"{kind} frame {n} {layer}")
                acc = cels(b, n, "accessory")
                wet = set("$&'") if kind == "goblin_dissolved" else set()      # the waterline recolours its skin repaint
                self.assertLessEqual(set(acc.values()), set("KRBuolsm") | wet, f"{kind} {n}")
                # The cloth never shares a pixel or a side with blood (the keys R and B are shared).
                gore = cels(b, n, GORE)
                for (x, y), c in acc.items():
                    if c in "RB":
                        for p in ((x, y), (x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                            self.assertNotIn(p, gore, f"{kind} frame {n}: cloth at {(x, y)} touches blood")
                if kind == "goblin_dissolved":
                    self.assertNotIn("o", set(acc.values()), "no tooth key in the dissolved palette")
            self.assertEqual(len(b["palette"]) <= 20, True)
            self.assertEqual(b["layers"].index("accessory"), a["layers"].index("weapon") + 1)


class PresetTests(unittest.TestCase):
    def test_gore_is_an_overlay_and_preset_one_draws_no_blood(self):                  # ELEM-AT4, ELEM-AT6
        for key, s in SHEETS.items():
            g = load(s["grid"])
            solid = [n for n in g["layers"] if n != GORE]
            for n in range(len(g["frames"])):
                gore = cels(g, n, GORE)
                under_gore = union(g, n, solid)
                self.assertLessEqual(set(gore), under_gore, f"{key} {n}: gore only recolours drawn pixels")
                for layer in solid:
                    used = set(cels(g, n, layer).values())
                    self.assertFalse(used & set("Pb"), f"{key} {n} {layer}: blood key without gore")
                    if layer != "accessory":
                        self.assertNotIn("B", used, f"{key} {n} {layer}")
                # The layers below the gore are disjoint from the cause feedback (steam, acid, molten).
                fx = [n_ for n_ in ("steam", "acid", "molten") if n_ in g["layers"]]
                body = union(g, n, [n_ for n_ in ("body", "weapon") if n_ in g["layers"]])
                for layer in fx:
                    self.assertFalse(body & set(cels(g, n, layer)), f"{key} {n} {layer} overlaps the body")
                if "accessory" in g["layers"]:
                    for layer in fx:
                        self.assertFalse(set(cels(g, n, "accessory")) & set(cels(g, n, layer)), f"{key} {n}")

    def test_preset_two_muting_touches_only_the_gore_layer(self):
        for key, s in SHEETS.items():
            g = load(s["grid"])
            for n in range(len(g["frames"])):
                for layer in g["layers"]:
                    if layer == GORE:
                        continue
                    used = set(cels(g, n, layer).values())
                    # The preset 2 remap turns the gore keys R and P into B on the gore layer only. P is gore-only,
                    # so no other layer holds it; R is also a plain colour of the molten layer, the red band and
                    # the scalded body (raw flesh), which preset 2 leaves alone, but never of steam, acid or the club.
                    self.assertNotIn("P", used, f"{key} {n} {layer}: P is gore-only")
                    if layer in ("steam", "acid", "weapon"):
                        self.assertNotIn("R", used, f"{key} {n} {layer}: R is not a key of this layer")


class FirstFrameTests(unittest.TestCase):
    def test_the_first_frame_overlaps_the_enemy_frame_it_replaces(self):              # ELEM-AT5
        def bbox(points):
            xs = [x for x, _ in points]
            ys = [y for _, y in points]
            return min(xs), min(ys), max(xs), max(ys)

        for key, s in SHEETS.items():
            g = load(s["grid"])
            src = ef.GA if s["species"] == "goblin" else ef.LL
            enemy = union(src, s["scene_hurt"], src["layers"])
            dx = 1 if s["species"] == "goblin" and s["scene_hurt"] == 16 else 0
            first = set()
            for layer in g["layers"]:
                if layer in ("steam", "acid", "molten"):
                    continue
                first |= set(cels(g, 0, layer))
            a, b = bbox({(x + dx, y) for x, y in enemy}), bbox(first)
            ix = max(0, min(a[2], b[2]) - max(a[0], b[0]) + 1)
            iy = max(0, min(a[3], b[3]) - max(a[1], b[1]) + 1)
            area = (a[2] - a[0] + 1) * (a[3] - a[1] + 1)
            self.assertGreaterEqual(ix * iy / area, 0.8, key)


class ToolkitTests(unittest.TestCase):
    def test_every_config_validates(self):
        for key, s in SHEETS.items():
            cfg = load_config(s["config"])
            ctx = validators.build_context(cfg)
            report = validators.run(ctx)
            self.assertTrue(report["passed"], f"{key}: {validators.summary(report)}")

    def test_every_sealed_pocket_has_a_reason(self):
        for key in SHEETS:
            for entry in ef.holes_allow(key):
                self.assertGreater(len(entry["reason"]), 20, key)


if __name__ == "__main__":
    unittest.main()
