# ENEMY-D evidence: the egg-clutch and crash-VFX keys, the 1x gates and the Bomb Bard check

Evidence for the route-C keys of [the Floor 1 remaining-enemies spec](../../01-design/floor-01-remaining-enemies.md) (section 11): the egg clutch (intact, damaged, broken) and the Copper Chopper's crash burst at its peak. **Owner art review pending**; nothing here is accepted. These are keys, not the finished sets: the other clutch frames follow in ENEMY-1, the other VFX frames in ENEMY-2.

Regenerate with `python3 scripts/author_enemyd_keys.py evidence` (needs Pillow). Every image is built from the committed pixel sources (the keys plus the committed Carl, SCAT-01, BROOD-01, CHOP-01 and BARD-01 grids for scale); nothing is a capture of the game window, because the `warren` and `yard` rooms do not exist in the runtime yet.

| File | Content |
| --- | --- |
| `keys_x4.png` | The four keys at x4 on brick-dark: `egg_clutch_intact`, `egg_clutch_damaged`, `egg_clutch_broken` (48 x 32 each) and `chop_crash_burst_peak` (80 x 64) |
| `silhouette_1x.png` | The 1x silhouette gate: every key black on mid grey, white on brick-dark, then in colour on brick-dark and on cold stone |
| `warren_nest_1x.png`, `warren_nest_x3.png` | The nest at 1x (and x3): Carl, two Scatterers, the Brood Guardian, then the intact, damaged and broken clutch, on brick-dark and on cold stone. Red ticks: the jab band (29 to 35 px); yellow: the kick band (18 to 28 px); the dotted red line is the jab band's bottom edge across the clutches |
| `yard_crash_1x.png`, `yard_crash_x3.png` | The crash at 1x (and x3): Carl for scale, the Chopper's down key (CHOP-01 frame 13) with its nose at a stone wall, the burst key anchored at the wall face on the floor |
| `bard_check_1x.png`, `bard_check_x3.png` | The Bomb Bard check (ENEMY-Q12): Carl, BARD-01 idle (frame 0) and the lit-bomb tell hold (frame 8), both mirrored to face Carl (facing -1, as in the yard roster), on brick-dark and on cold stone. A check of the committed key, not a redraw |
| `measurements.txt` | Sizes, opaque counts, bounding boxes, colour keys, the jab and kick band checks, the broken height, the contact rows, the VFX wall-face check and the `KEY` pins (pinned by `tests/test_art_enemyd_keys.py`) |
| `SHA256SUMS` | Checksums of every file here |

## Silhouette gate result

- **Intact clutch:** reads at 1x as a cluster of upright pods on a pale mound, not a rock, a fist or a mushroom, on all four bands. Its top is 27 px over the floor, under the jab band (29 px): the dotted line passes clear over it, and the kick band reaches its 24 px hurtbox.
- **Damaged clutch:** the same cluster with one split capsule and its dark cavity; the difference from the intact key reads at 1x on brick and on cold stone, and in black silhouette by the missing cap.
- **Broken clutch:** a flat 12 px ring of shell stumps on the mound, no sheen; it reads as spent, not as a smaller intact clutch.
- **In the nest:** next to the Scatterers and the Guardian the clutch shares their shell colours and reads as their eggs, and it stays lower than the Guardian's back.
- **Crash burst:** reads at 1x as three separate things: a smoke column rising from the wreck, a dust bank along the floor, and a spark fan at the wall face. Only the sparks cross the wall face (7 px); the wall cuts the dust bank with a dark edge; the column stays clear of the canvas top.

## Bomb Bard check (ENEMY-Q12)

- **Goggles:** do not read at 1x; they merge into a brow band on both grounds.
- **Pack bomb (idle):** dark on dark; weak on brick and weaker on cold stone.
- **Lit bomb (tell hold, frame 8):** reads, so the tell itself is readable.

Recorded as ENEMY-Q12 with a proposed key-0 edit (spec section 14.2); the BARD-01 art is not redrawn here.
