# ENV-FINISH-ELEMENTAL design keys

Design-stage evidence for [the elemental finish spec](../../../02-art/env-finish-elemental-spec.md). Written by `python3 scripts/author_elemental_keys.py` from the committed key grids; `--check` verifies the grids.

| File | Content |
| --- | --- |
| `elemental_keys_x4.png` | The eight keys at 4x |
| `elemental_keys_x1.png` | The same sheet at 1x (gameplay scale) |

Layout: each key sits on a 96 x 72 tile, bottom-aligned on the contact row and centred on its pivot column.

| Row | Atlas |
| --- | --- |
| 1 | goblin A burned |
| 2 | goblin A dissolved |
| 3 | llama burned |
| 4 | llama dissolved |

| Column | Frame | Gore preset |
| --- | --- | --- |
| 1 | key 0 (contact key) | 4 (all layers) |
| 2 | key 1 (remains key) | 4 |
| 3 | key 0 | 1 (`gore` hidden) |
| 4 | key 1 | 1 |

These are keys only: no in-betweens, no Bevy capture. `SHA256SUMS` lists the two PNGs.
