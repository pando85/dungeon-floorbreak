# BRUTE-BLOWN design evidence

Design-stage evidence for the `brute_blown` finish of `brute_boss`, specified in [brute-blown-spec.md](../../../02-art/brute-blown-spec.md). Both images are rendered by `python3 scripts/author_brute_blown.py evidence` from the committed grids. The output is deterministic (a fixed seed), so a re-render is byte-identical.

These are **design previews, not presenter output**. The timing strip simulates the part flight in Python with the spec's launch rule and the game's knock gravity. The Bevy presenter is wired in the execution step, and its stills replace this strip as the authority.

| File | Scale | What it shows |
| --- | --- | --- |
| `parts_remnant_contact_x4.png` | x4 | Row 1: JUICE-01 `idle` 0, the six body parts re-tiled over `blown_stand` (body layer only, 14 seam pixels differ), and an exploded view at preset 4. Row 2: the five remnant frames `blown_stand` to `blown_remnant`. Rows 3 and 4: every part cell (64x64) with its gore layer, including `head_dead` and the five gibs and the blood drop. Row 5: the preset 2 look (gore muted to the dark blood key). |
| `timing_strip_x2.png` | x2 | Ten panels at X-1, X, X+3, X+8, X+16, X+24, X+32, X+38, X+60 and X+150 ticks (60 Hz): the hidden sprite, the VFX-01 burst at the charge, the part flight, the 6 px camera kick away from the charge, the hanging rack shudder, the remnant sag, buckle and fall, the floor impact at X+38 with dust and a 3 px downward kick, and the pool. Settled parts draw behind the remnant, flying parts in front. |

`SHA256SUMS` lists the checksum of each file in this directory.
