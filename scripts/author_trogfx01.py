#!/usr/bin/env python3
"""TROG-FX-01 authoring record, now a thin wrapper of the generic slicer (GENERIC-BLAST-SLICER, SLICE-AD3).

The troglodytes' death parts (the Pygmy, the Basher and the Virtuoso), cut from the approved TROG-01/02/03 idle frame 0,
are produced by ``scripts/author_blast_parts.py`` from their cut tables
``assets/data/death/blast_cuts/trog_{pygmy,basher,virtuoso}.json``; the output is byte-identical to the sheets this
script authored before the migration (``tests/test_art_blast_slicer.py``). The old commands keep working:

    python3 scripts/author_trogfx01.py sheets [--check]
    python3 scripts/author_trogfx01.py debug OUT_DIR
    python3 scripts/author_trogfx01.py contact OUT.png

The cut rules are ``docs/02-art/trog-fx-01-spec.md`` section 2 and ``docs/03-tech/generic-blast-slicer.md``.
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import author_blast_parts as bp  # noqa: E402

# The short kind names the earlier script used, and the species ids of their cut tables.
SPECIES = {"pygmy": "trog_pygmy", "basher": "trog_basher", "virtuoso": "trog_virtuoso"}
GENERIC = bp.GENERIC
_CUTS: dict | None = None


def cuts() -> dict:
    global _CUTS
    if _CUTS is None:
        _CUTS = {short: bp.Cut(bp.tables([sid])[sid]) for short, sid in SPECIES.items()}
    return _CUTS


class _CutsView(dict):
    """``CUTS[kind]["grid"]``: the source sprite grid of each kind (the earlier script's table)."""

    def __missing__(self, key):
        raise KeyError(key)


CUTS = _CutsView({short: {"grid": ROOT / bp.tables([sid])[sid]["source"]["grid"], "label": bp.tables([sid])[sid]["label"]}
                  for short, sid in SPECIES.items()})


def paths(species: str) -> dict:
    cut = cuts()[species]
    return {"pose": cut.paths("pose"), "parts": cut.paths("parts")}


def outputs() -> list:
    return bp.outputs({short: c for short, c in cuts().items()})


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("command", choices=["sheets", "debug", "contact"])
    parser.add_argument("out", nargs="?")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    mine = {sid: c for sid, c in zip(SPECIES.values(), cuts().values())}
    if args.command == "contact":
        bp.contact(mine, Path(args.out or "contact_sheet_x4.png"))
        return 0
    if args.command == "debug":
        bp.debug(mine, Path(args.out or "."))
        return 0
    if args.check:
        same = bp.check_all(mine, None)
        print("TROG-FX-01 sheets up to date" if same else "TROG-FX-01 sheets differ from the generator")
        return 0 if same else 1
    bp.write_all(mine, None)
    return 0


if __name__ == "__main__":
    sys.exit(main())
