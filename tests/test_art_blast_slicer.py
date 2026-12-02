"""GENERIC-BLAST-SLICER (docs/03-tech/generic-blast-slicer.md): one data-driven slicer for the exploded finish.

Pins: the troglodyte sheets re-expressed as cut tables regenerate byte for byte (SLICE-AD3), the parts of every
generated species re-tile its source frame to the pixel, the automatic fallback gives one to three parts for any
sprite (SLICE-AD2), an excluded species is refused (SLICE-AD4), the registry and the profile overlay the Rust
presenter reads equal the generator, and the toolkit validators pass on every generated config."""
from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import author_blast_parts as bp  # noqa: E402
import pixel_grid_to_ase as pg  # noqa: E402

TROGS = ("trog_pygmy", "trog_basher", "trog_virtuoso")
# Sprites of other species, only to exercise the fallback cut: any idle frame 0 must slice into one to three parts.
FALLBACK_SOURCES = [
    "assets/source/characters/goblin/goblin_a_h36.grid.json",
    "assets/source/characters/goblin/goblin_b_h36.grid.json",
    "assets/source/characters/llama/llama-01.grid.json",
    "assets/source/characters/rat/rat_h18.grid.json",
    "assets/source/characters/mordecai/mordecai_h44.grid.json",
    "assets/source/characters/carl/carl_h52.grid.json",
    "assets/source/characters/troglodyte/trog_01.grid.json",
    "assets/source/characters/swine/tusklings/tusk_01_gown.grid.json",
]


def pix(rows: list[str]) -> dict:
    return {(x, y): ch for y, row in enumerate(rows) for x, ch in enumerate(row) if ch != "."}


def retiled(cut: "bp.Cut") -> dict:
    """Every pixel of every non-generic part, back in sprite coordinates (an overlap raises)."""
    grid = bp.parts_grid(cut)
    man = bp.parts_manifest(cut)["death_parts"]
    cell = grid["canvas"][0]
    seen: dict = {}
    for meta in man["parts"]:
        if meta["frame0_origin"] is None:
            continue
        ox, oy = meta["frame0_origin"]
        for (x, y), ch in pix(grid["frames"][meta["frame"]]["cels"]["body"]).items():
            p = (x - cell // 2 + ox, y - cell // 2 + oy)
            assert p not in seen, f"{cut.species} {meta['id']} overlaps at {p}"
            seen[p] = ch
    return seen


class SlicerTests(unittest.TestCase):
    def test_the_troglodyte_sheets_regenerate_byte_identical_from_their_cut_tables(self):
        """SLICE-AD3: pose and parts grids, .ase sources, pixelart configs and manifests of the three troglodytes."""
        cuts = bp.build(list(TROGS))
        self.assertEqual(set(cuts), set(TROGS))
        for g, ase, grid, m, man, c, cfg in bp.outputs(cuts):
            self.assertEqual(g.read_bytes(), bp.dump(grid).encode(), g.name)
            self.assertEqual(m.read_bytes(), bp.json_text(man).encode(), m.name)
            self.assertEqual(c.read_bytes(), (json.dumps(cfg, indent=1) + "\n").encode(), c.name)
            self.assertEqual(ase.read_bytes(), bp.ase_bytes(pg, grid), ase.name)
        # The thin wrapper still answers the old commands and agrees.
        import author_trogfx01 as fx
        self.assertEqual(fx.main(["sheets", "--check"]), 0)

    def test_registry_and_profile_overlay_equal_the_generator(self):
        cuts = bp.build()
        self.assertEqual(REGISTRY_TEXT(), bp.json_text(bp.registry(cuts)))
        self.assertEqual(bp.OVERLAY.read_text(encoding="utf-8"), bp.json_text(bp.overlay(cuts)))
        self.assertTrue(bp.check_all(cuts, cuts), "a generated sheet differs from its cut table")

    def test_the_parts_re_tile_the_source_frame_to_the_pixel_for_every_generated_species(self):
        cuts = bp.build()
        self.assertTrue(set(TROGS) < set(cuts))
        for species, cut in cuts.items():
            self.assertEqual(retiled(cut), cut.body, f"{species}: the cuts are not the sprite")
            self.assertEqual(pix(bp.pose_grid(cut)["frames"][0]["cels"]["body"]), cut.body, species)

    def test_every_cut_fits_its_cell_with_a_margin_and_has_a_wound_only_on_cut_faces(self):
        for species, cut in bp.build().items():
            grid = bp.parts_grid(cut)
            cell = grid["canvas"][0]
            for i, frame in enumerate(grid["frames"]):
                points = set()
                for layer in frame["cels"].values():
                    points |= set(pix(layer))
                xs, ys = [x for x, _ in points], [y for _, y in points]
                self.assertGreaterEqual(min(xs + ys), 1, f"{species} frame {i}")
                self.assertLessEqual(max(xs + ys), cell - 2, f"{species} frame {i}")
            for pid in cut.parts:
                gore = bp.wound_rim(cut, pid)
                body = cut.parts[pid]["pix"]
                self.assertFalse([p for p in gore if p not in body], f"{species} {pid}")
                outline = bp.outline_key(cut)
                self.assertNotIn(outline, [body[p] for p in gore], f"{species} {pid}")

    def test_the_fallback_gives_one_to_three_parts_for_any_sprite(self):
        for source in FALLBACK_SOURCES:
            table = bp.auto_table("fallback_probe", source, "Probe")
            bp.validate_table(table, source)
            cut = bp.Cut(table)
            self.assertTrue(cut.auto)
            self.assertTrue(1 <= len(cut.parts) <= 3, f"{source}: {list(cut.parts)}")
            self.assertLessEqual(set(cut.parts), {"head", "torso_upper", "leg_near"}, source)
            self.assertEqual(retiled(cut), cut.body, source)
            # The bands cut the opaque bounding box top to bottom: the head is the highest part, the legs the lowest.
            tops = {pid: p["bbox"][1] for pid, p in cut.parts.items()}
            order = [pid for pid in ("head", "torso_upper", "leg_near") if pid in tops]
            self.assertEqual(order, sorted(tops, key=lambda k: (tops[k], order.index(k))), source)
            # The gibs take the sprite's own two most common non-outline colours; the sheet stays inside its palette.
            maps = bp.recolour_maps(cut)
            sprite_keys = set(cut.body.values())
            for key in {*maps["skin"].values(), *maps["rag"].values()}:
                self.assertIn(key, sprite_keys, f"{source}: gib key {key}")
            self.assertLessEqual(len({v for m in maps.values() for v in m.values()}), 3, source)
            keys = {p["key"] for p in bp.parts_grid(cut)["palette"]}
            base = {p["key"] for p in cut.src_grid["palette"]} | {"R", "B", "P"}
            self.assertLessEqual(keys, base, source)
            self.assertEqual(sorted(bp.generic_cels(cut, "gib_flesh_a")), ["body", "gore", "prop"])
            # The cut faces get the wound rim like every other cut.
            if len(cut.parts) > 1:
                self.assertTrue(any(bp.wound_rim(cut, pid) for pid in cut.parts), source)
            # The burst lists only parts the cut has and always includes the torso the gibs leave from.
            for preset, ids in cut.explosion_tables().items():
                self.assertLessEqual(set(ids), set(cut.parts), f"{source} preset {preset}")
            self.assertIn("torso_upper", cut.explosion_tables()["4"], source)

    def test_the_fallback_drops_a_band_with_no_opaque_pixel(self):
        # Two opaque rows 20 rows apart: the middle band is empty.
        rows = ["." * 8] * 24
        rows[0] = "..KK...."
        rows[1] = "..KK...."
        rows[2] = "..KK...."
        rows[23] = "..KK...."
        with tempfile.TemporaryDirectory(dir=ROOT) as tmp:
            grid = {"format": "pixel-grid-v1", "canvas": [8, 24], "pivot": [4, 23],
                    "palette": [{"key": "K", "name": "outline", "rgba": "#101010ff"},
                                {"key": "m", "name": "skin", "rgba": "#80a040ff"}],
                    "layers": ["body"], "frames": [{"duration_ms": 100, "cels": {"body": rows}}],
                    "tags": [{"name": "idle", "from": 0, "to": 0, "direction": "forward"}]}
            # A torso needs pixels: put the middle opaque rows in the grid so only a band can be empty.
            rows[8] = "..mm...."
            rows[9] = "..mm...."
            path = Path(tmp) / "probe.grid.json"
            path.write_text(json.dumps(grid), encoding="utf-8")
            cut = bp.Cut(bp.auto_table("probe", str(path.relative_to(ROOT)), None))
        self.assertEqual(list(cut.parts), ["head", "torso_upper", "leg_near"])

    def test_an_excluded_species_is_refused(self):
        banned = bp.exclusions()
        self.assertEqual(set(banned), {"pile_boss", "rolling_brute", "slime"})
        for species in banned:
            with self.assertRaises(bp.Refused):
                bp.refuse_if_excluded(species)
            with self.assertRaises(bp.Refused):
                bp.auto_table(species, FALLBACK_SOURCES[0], None)
            table = bp.auto_table("fallback_probe", FALLBACK_SOURCES[0], None)
            table["species"] = species
            with self.assertRaises(bp.Refused):
                bp.validate_table(table, "probe")
            # The command line refuses too, with its own exit code, and writes nothing.
            out = subprocess.run([sys.executable, "scripts/author_blast_parts.py", "auto", species,
                                  "--grid", FALLBACK_SOURCES[0]], cwd=ROOT, capture_output=True, text=True)
            self.assertEqual(out.returncode, 2, out.stdout + out.stderr)
            self.assertIn("excluded", out.stderr)
            self.assertFalse((bp.CUTS_DIR / f"{species}.json").exists(), species)
        for species in bp.tables():
            self.assertNotIn(species, banned, "a cut table exists for an excluded species")

    def test_the_derived_tables_of_the_troglodytes_are_the_hand_written_rust_ones(self):
        """The registry rule (presets 2 to 4) reproduces TROG_EXPLOSION_TABLES, so a table needs no code."""
        want = {
            "trog_pygmy": {"2": ["head", "torso_upper"], "3": ["head", "torso_upper", "arm_near", "leg_near"],
                           "4": ["head", "torso_upper", "torso_lower", "arm_near", "leg_near"]},
            "trog_basher": {"2": ["head", "torso_upper"], "3": ["head", "torso_upper", "arm_near", "leg_near"],
                            "4": ["head", "torso_upper", "torso_lower", "arm_near", "arm_far", "leg_near",
                                  "leg_far"]},
            "trog_virtuoso": {"2": ["head", "torso_upper", "bell"],
                              "3": ["head", "torso_upper", "arm_near", "leg_near", "bell"],
                              "4": ["head", "torso_upper", "torso_lower", "arm_near", "leg_near", "leg_far", "bell"]},
        }
        cuts = bp.build(list(TROGS))
        for species, tables in want.items():
            self.assertEqual(cuts[species].explosion_tables(), tables, species)

    def test_the_manifest_contract_the_presenter_reads_for_every_generic_species(self):
        for species, cut in bp.build().items():
            if cut.t["wired"] != "generic":
                continue
            man = json.loads(cut.paths("parts")[3].read_text(encoding="utf-8"))
            sec = man["death_parts"]
            ids = [p["id"] for p in sec["parts"]]
            self.assertEqual(ids, man["animation_tags"])
            self.assertTrue(set(bp.GENERIC) <= set(ids), species)
            for i, p in enumerate(sec["parts"]):
                self.assertEqual(p["frame"], i)
                self.assertEqual(p["cell"], sec["cell"])
                self.assertEqual(p["frame0_origin"] is None, p["id"] in bp.GENERIC, p["id"])
            pose = json.loads(cut.paths("pose")[3].read_text(encoding="utf-8"))
            self.assertEqual(pose["frame_size"], cut.src_grid["canvas"])
            self.assertEqual(pose["pivot"], cut.src_grid["pivot"], "the pose pivot is the sprite's own")
            for m in (man, pose):
                self.assertEqual(m["review_status"], "prototype_fixture_unapproved")
                self.assertIn("ART-PUBLICATION-ALL-V1", m["license"])
            reg = {r["species"]: r for r in json.loads(REGISTRY_TEXT())["species"]}[species]
            self.assertEqual(reg["tables"], cut.explosion_tables())
            self.assertEqual(reg["finish"], f"{species}_exploded")

    def test_the_toolkit_validators_pass_on_every_generated_config(self):
        for species, cut in bp.build().items():
            if cut.t["wired"] != "generic":
                continue
            for kind in bp.ROLES:
                cfg = cut.paths(kind)[2]
                out = subprocess.run([sys.executable, "-m", "scripts.pixelart", "validate", str(cfg)],
                                     cwd=ROOT, capture_output=True, text=True)
                self.assertEqual(out.returncode, 0, out.stdout + out.stderr)


def REGISTRY_TEXT() -> str:  # noqa: N802
    return bp.REGISTRY.read_text(encoding="utf-8")


if __name__ == "__main__":
    unittest.main()
