# BOSC-ART evidence: the finished kit of the Ball of Swine's 960 px arena

Evidence for the BOSC-ART stage of [the BOS-C arena spec](../../01-design/floor-01-bos-c-arena.md) (section 12.2): the frames listed there, executed from the two BOSC-D keys ([`../bosc-d/`](../bosc-d/README.md)), plus the placement data and the presenter map BOSC-1 will drive. **Owner art review pending**; nothing here is accepted, and the independent art review (Claude Opus) is still to run.

Everything is **presentation only**: no sim state, hash, golden or `MANIFEST_HASH` changed, and nothing is wired to the runtime yet (BOSC-1 builds the 960 px room and drives these frames). Nothing here is a capture of the game window, because the 960 px room does not exist in the runtime: every image is built from the committed pixel sources and the kit contract, unlit, with no lighting pass. Regenerate with `python3 scripts/author_bosc_kit.py evidence` after `scripts/export_assets.sh` (needs Pillow); the sources are written by `python3 scripts/author_bosc_kit.py` (`.aseprite`-compatible `.ase` from a `pixel-grid-v1` text grid, deterministic, no resampling).

## The atlas

`assets/source/props/floor01/bosc_kit.{grid.json,ase}`, manifest `assets/manifests/floor01_bosc_kit.json`, exported to `generated/art/floor01_bosc_kit.{png,json}`: **27 frames of 18 pieces**, one 192 x 216 canvas per frame (every piece top-left aligned; a standing piece's bottom row is its contact row), 39 palette entries of `floor01-catacomb-v2` (`stone_cold`, `iron`, `brass`, `wood`, `stone`, `mortar`, `lichen`; no new colour, nothing from the SWINE-01 or TUSK-01 palettes). Five animation tags: `gate_shake`, `gate_dust`, `support_topple`, `roll_dust`, `edge_arrow`.

| Piece | Size | Frames | Hold (sim ticks) |
| --- | --- | --- | --- |
| `bosc_gate_panel` (the key) | 32 x 160 | 1 | |
| `bosc_gate_shake` | 32 x 160 | 2 (1 px left, 1 px right, shoe arris dimmed one step) | 6 each, loop |
| `bosc_gate_impact` | 32 x 160 | 1 (shoe bottom 3 rows brighter, chips knocked from the stiles) | 6 |
| `bosc_gate_dust` | 48 x 16 | 4 (trickle and landing puff) | 2 each |
| `bosc_gate_housing` | 192 x 32 | 1 (open 32 px slot, iron guides) | |
| `bosc_latch_arm`, `_struck` | 80 x 24 | 1 + 1 (mirror for the right arm; struck tips 4 px down at the outer end) | |
| `bosc_floor_lever`, `_pulled` | 16 x 40 | 1 + 1 (idle 6 degrees away, pulled 30 degrees toward the gate) | |
| `bosc_support_intact` (the key, BOSC-Q16 re-pin) | 24 x 216 | 1 | |
| `bosc_support_damaged` | 24 x 216 | 1 (split opened to 2 px, band's right half 2 px lower, post leaned right) | |
| `bosc_support_topple` | 48 x 216 | 2 (pivot (24, 216), the footing's bottom-left) | 4 each, once |
| `bosc_support_broken` | 24 x 216 | 1 (footing and the bottom 20 px stump, splintered) | |
| `bosc_relief_step` | 28 x 8 | 1 (L1; mirror for L3) | |
| `bosc_relief_ledge` | 56 x 16 | 1 (L2; mirror for L4) | |
| `bosc_stairwell` | 32 x 124 | 1 (L0) | |
| `bosc_roll_dust` | 32 x 16 | 4 | 2 each, spawned every 8 ticks |
| `bosc_edge_arrow` | 16 x 24 | 2 (on, off) | 8 each, loop |

## Placement data and the presenter map

`assets/source/terrain/floor01/floor01_bos_kit.json` now registers the atlas and the 18 pieces (the animated ones carry their `animation` block), adds `room_dressing.bos_wide` (62 static placements for the 960 px arena, walking line y 520: the BOS-ART left half moved +100 in y, the right arch at cx 808 and 856 with its lintel at 800..864, the torches at (122, 340) and (830, 340), the right UV tube at (892, 362), the gate housing flush with the ceiling, L1..L4) and the `bosc_presenter` block (the sim-state to piece map with positions, mirror flags, clip line and hold ticks). `remove_at` of `bos_wide` is empty on purpose: the composer's pieces of the 960 px room do not exist until BOSC-1 builds it, and BOSC-1 lists its removals then. The existing `bos` block is untouched.

## Files

| File | Content |
| --- | --- |
| `contact_x4.png` | every frame, unlit, on catacomb brick-dark: the gate states, the support states, the devices, reliefs and edge arrow, the housing (x2), the dust sheets and the stairwell. Large pieces are shown at x3 or x2 to fit one sheet |
| `keys_enlarged_x8.png` | the key frames x8: the gate shoe (key, shake, impact), the support's kick zone (the BOSC-D key, the re-pinned key, the damaged state), then the latch arms, lever and reliefs at x6 |
| `scene_960_raised_1x.png` | the 960 arena at 1x (walking line y 520), unlit: every `bos_wide` placement, the gate raised under its housing, both latch arms, the lever, the support intact with its tie to the hung chain weight, the stairwell, with the Ball (roll frame) in the lane, Carl by the lever alcove and Donut on L4 for scale |
| `scene_960_down_1x.png` | the same room with the gate down (12 px over a hero), the support broken (the weight landed), the Ball stunned at the gate face and Carl passing under the shoe |
| `gate_state_strip_2x.png` | the gate's state flow, one cell per state (Raised, Warning with shake and trickle, Descending, Hit, Down with the 52 px hero box and the landing puff, Ascending), saved at x2 |
| `q16_support_before_1x.png` | the BOSC-D support key before the BOSC-Q16 re-pin (a static input of the before/after comparison and of the silhouette check) |
| `measurements.txt` | per frame: size, opaque count, bounding box, colours, luma, hold ticks and atlas rect; the BOSC-Q16 numbers; the `KEY` pins of every frame (pinned by `tests/test_art_bosc_kit.py`) |
| `SHA256SUMS` | the checksums of every file here |

## BOSC-Q16 result

The support key's kick zone (rows 164..196, 20..52 px over the floor, inside the sim's 0..64 strut box) and its footing, within the key's design: the split carries a lit lip (`wood` 4 on its right side), the rotten stretch is one ramp step darker, and the footing is `stone_cold` with `mortar` joints instead of the warm `stone` ramp (`measurements.txt`):

| Measure | Before | After |
| --- | --- | --- |
| Split step (luma of the pixel right of the split minus the split) | 17.5 | 47.5 |
| Kick zone darker than the post above | 12.6 | 16.1 |
| Footing warmth (mean R minus B) | 53.0 | -40.3 |
| Silhouette (alpha mask) | | identical to the BOSC-D key |

The 1x silhouette gate therefore still passes (`../bosc-d/silhouette_1x.png`, regenerated from the re-pinned key).

## Execution notes and questions raised

Nothing in the spec was redesigned. Where the spec could not be drawn exactly, the execution took the smallest reading and raises a BOSC-Q item (the spec's section 13.2 lists them) for the owner or a later design pass:

- **BOSC-Q17 (topple direction):** the spec says "tipping back into the dark niche" and a 48 px piece with the pivot at the footing's bottom-left. The execution tips the post to the left (into the alcove's niche side) with the footing in the right half of the canvas, so the piece is placed 24 px left of the support (x 36). Frame 0 is the snap (upper post lifted 3 px, sheared left), frame 1 the fall (rows dropped to 55 %, swung 20 px left, one ramp step darker). A tip to the right would run into the arch and L2.
- **BOSC-Q18 (gate impact splinters):** the panel fills the sim's 32 px column, so "two 1 px splinters off each stile" cannot leave the piece; they are drawn as four 1 px chips knocked out of the stiles' outer columns. If the flying splinters should read, the presenter spawns a generic debris effect; no new frame is needed.
- **BOSC-Q19 (stairwell before release):** `bosc_stairwell` is shown when the exit is released (the BOS-ART rule, `shown_when: exit_released`); before that the bay keeps the composer's closed door, which BOSC-1 keeps or replaces when it builds the 960 px room.
- The floor lever's 30 degree pull and the 16 px width leave a 24 px handle (the 32 px sim box is not filled); the `edge_arrow` "off" frame is the chevron two ramp steps darker (a decor piece may not be empty); "2 holds" of the dust and roll-dust frames are read as 2 sim ticks (4 frames x 2 ticks = the 8 tick spawn period), stored as 33 ms in the `.ase`.

## Provenance

Keys and spec by Claude Opus (#345); frames executed by Claude Sonnet; independent art review by Claude Opus pending; `ART-PUBLICATION-ALL-V1`. No pixel is cropped, traced or resampled from concept art; the only reused pixels are the SWINE-01, Carl and Donut frames drawn into the scale composites (evidence only, never written to an atlas).
