# GENERIC-BLAST-SLICER evidence

Spec: [generic-blast-slicer.md](../../03-tech/generic-blast-slicer.md). **Owner art review pending**; `prototype_fixture_unapproved`, unchanged pixels of approved sprites (TUSK-01 tux idle frame 0, GOB-02 gib and blood cels) cut by `scripts/author_blast_parts.py`. Presentation only: each still's window hash equals the headless `COMBAT_STATE` hash of the same tick (and the default and lab stills share it), each was captured twice byte-identical (`capture_lines.txt`).

| File | What is in frame | How |
| --- | --- | --- |
| `tuskling_contact_sheet_x4.png` | The Tuskling tux and gown cuts (hand tables, same rules): idle frame 0, head, torso_upper, torso_lower, arm_near, leg_near and the five gib pieces, x4 | `python3 scripts/author_blast_parts.py contact OUT.png tuskling tuskling_gown` |
| `fallback_demo_contact_sheet_x4.png` | The automatic fallback (three bands) on goblin B, llama, rat and Mordecai; in memory only, no table is committed or wired for them | `... contact OUT.png --fallback <grid> ...` |
| `still_tuskling_default_kick_640x360.png` | `bos_kick` tick 388, default: both Tusklings lie in their `down` frames after the kick (unchanged) | `bash scripts/make_blast_slicer_evidence.sh` |
| `still_tuskling_blast_lab_640x360.png` | Same tick with `--death-lab-blast`: the tux (index 0) and the gown (index 1) Tusklings each burst into their own generated parts, gibs and blood (the lab flag only chooses the finish; the pilot kills with a kick) | same script |
| `capture_lines.txt`, `SHA256SUMS` | Hash-equality fields and checksums | same script |

The Ball's room is crowded; the pieces are small at 1x. Nothing here claims audio, a recording or accepted game feel.
