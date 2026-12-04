"""ENVR-01: the layout fields (`anchor_kind`, `structural`, `edge_ok`) of every kit-contract piece.

`scripts/piece_layout_fields.py` is the single source of the values; the committed contracts carry them, the
authoring scripts re-emit them, and `scripts/env_kit.py` validates them. The Rust validator
(`src/env_layout.rs`) reads them; a piece without them fails its own test, so a new piece cannot slip in
unclassified.
"""
from __future__ import annotations

import copy
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import env_kit as ek  # noqa: E402
import piece_layout_fields as plf  # noqa: E402


def contracts() -> list[tuple[Path, dict]]:
    return [(p, json.loads(p.read_text(encoding="utf-8"))) for p in plf.contract_files()]


class PieceLayoutFieldsTests(unittest.TestCase):
    def test_every_piece_of_every_contract_carries_the_three_fields_with_the_table_values(self) -> None:
        seen = 0
        for path, data in contracts():
            for piece in data["pieces"]:
                seen += 1
                want = plf.fields_for(piece)
                got = {k: piece.get(k) for k in plf.FIELDS}
                self.assertEqual(got, want, f"{path.name}: {piece['id']}")
        self.assertGreater(seen, 250, "the contracts hold a few hundred pieces")

    def test_the_committed_contracts_are_what_the_apply_command_writes(self) -> None:
        # `python3 scripts/piece_layout_fields.py check` exits 0: nothing is out of date, byte for byte.
        self.assertEqual(plf.main(["piece_layout_fields.py", "check"]), 0)

    def test_the_field_is_idempotent_and_keeps_the_pivot_anchor_untouched(self) -> None:
        for _path, data in contracts():
            again = plf.apply_contract(copy.deepcopy(data))
            self.assertEqual(again, data)
            for piece in data["pieces"]:
                # `anchor` stays the [x, y] pivot inside the piece (ENVR-AD1); the kind is `anchor_kind`.
                self.assertIsInstance(piece["anchor"], list, piece["id"])
                self.assertIn(piece["anchor_kind"], plf.ANCHOR_KINDS)

    def test_the_kind_follows_the_layout_rules(self) -> None:
        by_id = {p["id"]: p for _path, d in contracts() for p in d["pieces"]}
        # LR-1 and LR-9: pipes span between supports, collars rest on the floor or the ceiling.
        self.assertEqual(by_id["pipe_h"]["anchor_kind"], "span")
        self.assertEqual(by_id["pipe_collar_floor"]["anchor_kind"], "floor")
        self.assertEqual(by_id["pipe_collar_ceiling"]["anchor_kind"], "ceiling")
        # LR-2: arches, piers, rings and soffits are structural; torches and decals are not.
        for pid in ("arch_ring_a", "pier_l", "ring_arc_wall_a", "ring_soffit", "act1_gallery_breach"):
            self.assertTrue(by_id[pid]["structural"], pid)
        for pid in ("torch_wall", "torch_pool_a", "grime_a", "door_timber"):
            self.assertFalse(by_id[pid]["structural"], pid)
        # LR-1: a free piece is a backwall decal or a parallax strip, never a prop or a structure piece
        # that a room composes (effects are the exception: they are drawn by presenters).
        for pid, piece in by_id.items():
            if piece["anchor_kind"] == "free" and piece["layer"] in ("prop", "structure"):
                self.assertTrue(pid.startswith(plf.EFFECT_PREFIXES) or pid in plf.OVERRIDES, pid)

    def test_the_contract_validator_rejects_a_bad_kind_or_flag(self) -> None:
        exported = (ROOT / "generated/art/floor01_terrain.png").is_file()
        if not exported:
            self.skipTest("run bash scripts/export_assets.sh first")
        kit = ek.load_kit("assets/source/terrain/floor01/floor01_catacomb_kit.json")
        ek.validate_contract(kit)
        for field, bad in (("anchor_kind", "sideways"), ("structural", "yes"), ("edge_ok", 1)):
            contract = copy.deepcopy(kit.contract)
            next(p for p in contract["pieces"] if p["id"] == "pier_l")[field] = bad
            broken = ek.Kit(contract, kit.atlases, kit.path)
            with self.assertRaises(ek.KitError, msg=field):
                ek.validate_contract(broken)


if __name__ == "__main__":
    unittest.main()
