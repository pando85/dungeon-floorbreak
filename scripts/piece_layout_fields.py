#!/usr/bin/env python3
"""ENVR-01: the optional layout fields of every kit-contract piece.

The layout validator (``src/env_layout``, rules LR-1..LR-12 of ``docs/02-art/floor-01-location-guide.md``
section 4) needs three facts per piece that the kit contracts did not carry:

* ``anchor_kind``: what the piece rests on (``floor``, ``wall``, ``ceiling``, ``hang``, ``span`` or
  ``free``). The location guide calls this field ``anchor``, but every contract already has an
  ``anchor`` field (the pivot ``[x, y]`` inside the piece, validated by ``scripts/env_kit.py``), so the
  support kind is stored as ``anchor_kind`` (adopted default ENVR-AD1; the pivot keeps its meaning);
* ``structural``: arches, piers, rings, tile blocks, girders, soffits (LR-2 forbids cutting them);
* ``edge_ok``: the piece may run off the room edge (brick fill, soffit runs, floor tiles, parallax).

The three fields are presentation data: the simulation never reads them and the atlas export does not
touch the contracts. This module is the single source of the values (a rule table plus explicit
overrides, so a new piece fails ``tests/test_art_envr01_fields.py`` until it is classified) and the
authoring scripts call :func:`apply_contract` on the contract they write, so a regenerated contract keeps
the fields. ``python3 scripts/piece_layout_fields.py apply`` rewrites the committed contracts in place
(idempotent); ``check`` exits non-zero when one is out of date.
"""

from __future__ import annotations

import functools
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TERRAIN = ROOT / "assets/source/terrain/floor01"
ANCHOR_KINDS = ("floor", "wall", "ceiling", "hang", "span", "free")
FIELDS = ("anchor_kind", "structural", "edge_ok")

# Explicit values by piece id: (anchor_kind, structural, edge_ok). Checked before the rules below.
OVERRIDES: dict[str, tuple[str, bool, bool]] = {
    # ENV-01 arch grammar B: the arch and its piers are the structure LR-2 and LR-3 are about.
    "arch_ring_a": ("wall", True, False),
    "arch_ring_b": ("wall", True, False),
    "pier_l": ("wall", True, False),
    "pier_r": ("wall", True, False),
    "arch_threshold": ("wall", True, False),
    "arch_chain": ("wall", False, False),
    "pilaster_plain": ("ceiling", True, False),
    # Grammar C pipes: a run is a span that ends in a collar, elbow or flange.
    "pipe_h": ("span", False, False),
    "pipe_h_seam": ("span", False, False),
    "pipe_v": ("span", False, False),
    "pipe_v_seam": ("span", False, False),
    "pipe_elbow_rd": ("span", False, False),
    "pipe_elbow_ld": ("span", False, False),
    "pipe_elbow_ru": ("span", False, False),
    "pipe_elbow_lu": ("span", False, False),
    "pipe_flange_v": ("span", False, False),
    "pipe_flange_h": ("span", False, False),
    "pipe_bracket_v": ("span", False, False),
    "pipe_bracket_h": ("span", False, False),
    "pipe_collar_ceiling": ("ceiling", False, False),
    "pipe_collar_floor": ("floor", False, False),
    "valve_wheel": ("span", False, False),
    "lichen_crust": ("wall", False, False),
    "door_timber": ("floor", False, False),
    "torch_wall": ("wall", False, False),
    "torch_wall_unlit": ("wall", False, False),
    # Opening kit (ENV-02, AREA-ACT1-01).
    "hazard_grit": ("floor", False, True),
    "maint_hatch": ("wall", False, False),
    "guild_sign": ("wall", False, False),
    "guild_portal_closed": ("floor", False, False),
    "guild_portal_open": ("floor", False, False),
    "guild_portal_ajar": ("floor", False, False),
    "alcove_niche": ("free", False, False),
    "wall_cavity": ("free", False, False),
    "loose_block_seated": ("wall", False, False),
    "loose_block_settling": ("wall", False, False),
    "loose_block_slipped": ("wall", False, False),
    "loose_block_falling": ("free", False, False),
    "loose_block_landed": ("floor", False, False),
    "shore_dust_trickle": ("free", False, False),
    "block_impact_dust": ("free", False, False),
    "timber_splinter_burst": ("free", False, False),
    "act1_gallery_breach": ("wall", True, False),
    "act1_alcove_niche": ("wall", True, False),
    "act1_grant_box_closed": ("floor", False, False),
    "act1_grant_box_open": ("floor", False, False),
    # Hung and chained pieces (a hang piece needs a chain, rod or cable piece up to a ceiling or girder).
    "bos_chain_v": ("hang", False, False),
    "bos_chain_h": ("span", False, False),
    "bos_weight_hung": ("hang", False, False),
    "bos_weight_landed": ("floor", False, False),
    "bos_post_cap": ("floor", True, False),
    "bos_post_shaft": ("floor", True, False),
    "bos_post_base": ("floor", True, False),
    "bos_lintel": ("span", True, False),
    "bosc_gate_housing": ("ceiling", True, False),
    "bosc_gate_panel": ("hang", True, False),
    "bosc_gate_shake": ("hang", True, False),
    "bosc_gate_impact": ("hang", True, False),
    "bosc_gate_dust": ("free", False, False),
    "bosc_roll_dust": ("free", False, False),
    "bosc_edge_arrow": ("free", False, False),
    "bosc_relief_ledge": ("wall", True, False),
    "bosc_relief_step": ("floor", False, False),
    "bosc_stairwell": ("floor", True, False),
    "bosc_support_topple": ("free", False, False),
    "ring_keystone_crowned": ("wall", False, False),
    "ring_marker_a": ("floor", False, False),
    "ring_camp_a": ("floor", False, False),
    "ring_shutter_housing": ("ceiling", True, False),
    "ring_shutter_closed": ("floor", True, False),
    "ring_shutter_jamb_l": ("floor", True, False),
    "ring_shutter_jamb_r": ("floor", True, False),
    "ring_fallen_voussoir_a": ("floor", False, False),
    "ring_fallen_voussoir_b": ("floor", False, False),
    "ring_crates_b": ("floor", False, False),
    "trog_bell": ("wall", False, False),
    "gym_cable_tower": ("floor", True, False),
    "gym_girder": ("span", True, True),
    "gym_mirror_bay": ("wall", True, False),
    "gym_gate_lintel": ("span", True, False),
    "heat_bumper": ("floor", True, False),
    "ff_window_frame": ("wall", True, False),
    "ff_play_posts": ("floor", True, False),
    "ff_tile_seam": ("wall", False, False),
    "ff_counter_canopy": ("free", False, False),
    # Zone 4, the Undercroft (ZONE4-WIRE): the wall is the backdrop itself and runs off the room edge; the
    # ceiling and its conduit run the room's length; piers, bay arches, the lair mouth and the lift front
    # are the masonry LR-2 keeps whole; burrow mouths are gnawed into the wall; bulbs hang on a flex.
    "vault_wall": ("free", False, True),
    "vault_ceiling": ("ceiling", True, True),
    "vault_conduit": ("ceiling", False, True),
    "vault_pier": ("floor", True, False),
    "vault_pier_worn": ("floor", True, False),
    "vault_bay_a": ("floor", True, False),
    "vault_bay_b": ("floor", True, False),
    "vault_bay_burst": ("floor", True, False),
    "vault_lair_mouth": ("floor", True, False),
    "vault_lift_front": ("floor", True, False),
    "burrow_mouth_a": ("wall", False, False),
    "burrow_mouth_b": ("wall", False, False),
    "vault_bulb": ("hang", False, False),
    "vault_bulb_dead": ("hang", False, False),
    "vault_bulb_short": ("hang", False, False),
    # TARGET-FRAME-01 (the Dry Baths, scripts/author_baths_kit.py): the kit's own classification, where it
    # differs from the rules below. A new bath_* piece whose rule value differs is listed here too.
    "bath_ceiling": ("ceiling", True, True),
    "bath_soffit": ("ceiling", True, False),
    "bath_bracket_l": ("wall", False, False),
    "bath_bracket_r": ("wall", False, False),
    "bath_lamp": ("hang", False, False),
    "bath_ladder": ("floor", False, False),
    "bath_ladder_low": ("floor", True, False),
    "bath_showers": ("wall", False, False),
    "bath_soffit_shadow": ("free", False, False),
}

# Runtime effect frames: they are drawn where the effect happens, never composed into a room layout.
EFFECT_PREFIXES = ("ff_reward_sparkle", "ff_bell_ding", "ring_shutter_dust", "ring_shutter_shadow",
                   "ring_shutter_grit", "bosc_roll_dust", "bosc_edge_arrow")
# Structure-layer pieces that dress a floor or a platform top (they are the top of what they sit on).
FLOOR_STRUCTURE_PREFIXES = ("ff_floor_", "ring_ledge", "heat_shelf", "trog_shelf", "trog_step", "act1_step",
                            "ff_deck_skin", "ff_pass_ledge", "ff_slide_top_skin", "gym_mat", "aft_sand_spill",
                            "aft_lane_chalk", "camp_chalk_floor", "trog_impact_crater", "trog_threshold",
                            "heat_scorch_floor", "heat_ash_floor", "heat_trace_spit")
# Floor-structure pieces that are platform tops (structural) rather than marks on the deck.
PLATFORM_TOP_PREFIXES = ("ring_ledge", "heat_shelf", "trog_shelf", "trog_step", "act1_step", "ff_deck_skin",
                         "ff_pass_ledge", "ff_slide_top_skin")
# Pieces that run off the room edge with the floor or the wall they dress.
EDGE_OK_PREFIXES = ("ring_ledge_mid", "heat_shelf_mid", "trog_shelf48_mid", "trog_step_mid", "act1_step_mid",
                    "ff_floor_checker", "gym_mat", "ff_ceiling_tile", "ff_soffit_stone", "ring_soffit")
WASH_PREFIXES = ("torch_pool_", "pier_spill_", "grime_", "ring_arc_wall", "ff_wall_tile", "ff_wainscot",
                 "ff_rock_fill", "heat_scorch_wall_", "heat_trace_wall_")
# Decals that are tile blocks or arcs of masonry (LR-2: not cut by the room edge or by a drawn solid).
STRUCTURAL_DECAL_PREFIXES = ("ring_arc_wall", "ring_arc_upper", "ring_breach")


def _structural_soffit(pid: str) -> bool:
    return "soffit" in pid or pid == "ff_ceiling_tile"


def classify(piece: dict) -> tuple[str, bool, bool]:
    """(anchor_kind, structural, edge_ok) of a contract piece dict."""
    pid = piece["id"]
    layer = piece["layer"]
    if pid in OVERRIDES:
        return OVERRIDES[pid]
    if layer in ("parallax_far", "parallax_mid"):
        return ("free", False, True)
    if pid.startswith(EFFECT_PREFIXES):
        return ("free", False, False)
    if _structural_soffit(pid):
        return ("ceiling", True, True)
    if layer == "backwall_decal":
        # Decals paint the backwall: free by definition (LR-1). Wall washes and fills run off the room
        # edge with the wall they decorate; arcs and breaches are masonry blocks LR-2 keeps whole.
        return ("free", pid.startswith(STRUCTURAL_DECAL_PREFIXES), pid.startswith(WASH_PREFIXES))
    if layer == "foreground":
        return ("floor", False, True)
    if layer == "structure":
        if pid.startswith(FLOOR_STRUCTURE_PREFIXES):
            return ("floor", pid.startswith(PLATFORM_TOP_PREFIXES), pid.startswith(EDGE_OK_PREFIXES))
        return ("wall", True, False)
    # prop layer
    if pid.startswith(("ff_light_strip", "gym_fluoro")):
        return ("ceiling", False, False)
    if pid.startswith("aft_heavy_bag"):
        return ("hang", False, False)
    return ("floor", False, False)


def fields_for(piece: dict) -> dict:
    kind, structural, edge_ok = classify(piece)
    assert kind in ANCHOR_KINDS, (piece["id"], kind)
    return {"anchor_kind": kind, "structural": structural, "edge_ok": edge_ok}


def apply_contract(contract: dict) -> dict:
    """Add the three fields to every piece of ``contract`` (in place, returned for chaining).

    Existing values are kept, so a hand-set exception in a contract survives a regeneration only when the
    authoring script re-emits it; the table above is the source of truth."""
    for piece in contract.get("pieces", []):
        for key, value in fields_for(piece).items():
            piece.setdefault(key, value)
    return contract


def contract_fields(build):
    """Decorator for a function that returns a contract dict: the result carries the layout fields."""
    @functools.wraps(build)
    def wrapper(*args, **kwargs):
        return apply_contract(build(*args, **kwargs))
    return wrapper


# ---------------------------------------------------------------------------------------------- CLI

def _dump_variants(data: dict) -> dict[str, str]:
    """The serialisations the authoring scripts use: ``json.dumps(indent=1)`` and the kit's ``dump_json``."""
    sys.path.insert(0, str(ROOT / "scripts"))

    def kit_dump(value: dict) -> str:
        def inline(v) -> bool:
            if isinstance(v, list):
                return all(not isinstance(x, (list, dict)) for x in v)
            if isinstance(v, dict):
                return len(json.dumps(v)) <= 96 and all(inline(x) or not isinstance(x, (list, dict))
                                                        for x in v.values())
            return True

        def render(v, indent: int) -> str:
            pad = "  " * (indent + 1)
            if inline(v) or not isinstance(v, (list, dict)):
                return json.dumps(v)
            if isinstance(v, list):
                return "[\n" + ",\n".join(pad + render(x, indent + 1) for x in v) + "\n" + "  " * indent + "]"
            body = ",\n".join(f"{pad}{json.dumps(k)}: {render(x, indent + 1)}" for k, x in v.items())
            return "{\n" + body + "\n" + "  " * indent + "}"

        return render(value, 0) + "\n"

    return {"indent1": json.dumps(data, indent=1) + "\n", "kit_dump": kit_dump(data)}


def contract_files() -> list[Path]:
    return sorted(p for p in TERRAIN.glob("floor01_*_kit.json"))


def rewrite(path: Path, write: bool) -> bool:
    """Whether ``path`` needed the fields; writes it when ``write`` (same serialisation as before)."""
    text = path.read_text(encoding="utf-8")
    data = json.loads(text)
    variants = _dump_variants(data)
    style = next((name for name, out in variants.items() if out == text), None)
    before = json.dumps(data, sort_keys=False)
    apply_contract(data)
    if json.dumps(data, sort_keys=False) == before:
        return False
    if style is None:
        raise SystemExit(f"{path}: its formatting matches no known authoring dump; add the fields by hand")
    if write:
        path.write_text(_dump_variants(data)[style], encoding="utf-8")
    return True


def main(argv: list[str]) -> int:
    mode = argv[1] if len(argv) > 1 else "check"
    if mode not in ("apply", "check"):
        print(__doc__)
        return 2
    stale = [p for p in contract_files() if rewrite(p, write=mode == "apply")]
    for p in stale:
        print(("updated " if mode == "apply" else "out of date: ") + str(p.relative_to(ROOT)))
    return 1 if stale and mode == "check" else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
