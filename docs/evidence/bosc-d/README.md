# BOSC-D evidence: the route-C keys and the silhouette gate

Evidence for the two route-C keys of [the BOS-C arena spec](../../01-design/floor-01-bos-c-arena.md) (section 12): the central drop gate's panel and the outer support. **Owner art review pending**; nothing here is accepted. These are keys, not the finished set: the other frames (gate states, latches, lever, damaged and broken support, reliefs, dust) are executed by BOSC-ART ([`../bosc-art/`](../bosc-art/README.md)). **BOSC-Q16 re-pin:** BOSC-ART re-pinned `bosc_support_intact` (the split carries a lit lip, the kick stretch is one ramp step darker, the footing is cool `stone_cold` with `mortar` joints); the silhouette is unchanged, so the gate result below holds, and the images and measurements here were regenerated from the re-pinned key. The BOSC-D key is `q16_support_before_1x.png` in the BOSC-ART evidence.

Regenerate with `python3 scripts/author_bosc_keys.py evidence` (needs Pillow). Every image is built from the committed pixel sources; nothing is a capture of the game window, because the 960 px arena does not exist in the runtime yet (BOSC-1 builds it).

| File | Content |
| --- | --- |
| `keys_x4.png` | The two keys at x4, unlit, on the catacomb brick-dark ground: the gate panel (32 x 160) and the support (24 x 216) |
| `silhouette_1x.png` | The silhouette gate at 1x: both keys as black on mid grey, as white on brick-dark, then in colour. The gate must read as one heavy slab with a blunt shoe; the support as a single post with a ring at the top, a footing at the bottom and a bitten stretch at kick height |
| `scale_composite_1x.png` | A 1x scale composite on the arena's numbers (flat ground, no lighting pass): the sim ceiling at 224 px (white tick at the left), the gate **down** (bottom 64 px over the floor) with a 24 x 52 hero box passing under it, the support standing on the floor, and the gate **raised** (bottom 144 px) over a SWINE-01 roll frame (frame 3, pivot on the floor). The panel is clipped at the ceiling line, as the housing will hide it in game |
| `measurements.txt` | Sizes, colours, ramps, the gate's bottom-edge and the support's contact-row checks, and the `KEY` pins (pinned by `tests/test_art_bosc_keys.py`) |
| `SHA256SUMS` | Checksums of every file here |

## Silhouette gate result

- **Gate panel:** reads as a solid, flat-bottomed block at 1x on both grounds; the shoe's chamfered corners are the only break in the outline, so the bottom edge (the sim's `bottom`) is unambiguous. At the raised height the roll frame's top (about 134 px) passes 10 px under the shoe.
- **Support:** reads as a post, not a pipe or a torch: ring, iron band, a slightly ragged shaft, the bitten stretch at 20..52 px over the floor (the kick height inside the sim's 0..64 strut box) and a wider stone footing.
- **Scale:** the down gate leaves 12 px of clearance over the 52 px hero box; the support stands 216 px, under the 224 px ceiling, so the tie chain leaves its ring at about 210 px.
