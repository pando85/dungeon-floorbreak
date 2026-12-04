# JUI2-DESIGN evidence: the Juicer arena v2, revision 2 (with the upper tier and the review fixes 2c and 2d)

Design evidence for [section 5 of the Floor 01 location guide](../../02-art/floor-01-location-guide.md#5-the-juicer-arena-v2) and the [art spec](../../02-art/floor-01-gym2-arena-art-spec.md). **These are mock-ups made with the art-preview renderer, not Bevy screenshots and not gameplay evidence.** The room does not exist in the game yet; JUI2-SIM builds it. Status: owner art review pending (design art and mock-up). Design adopted (orchestrator defaults, JUI2-Q*). Game-feel review pending.

The room is 1600 x 720 and is drawn at native scale. Every element is real kit art: the new `floor01_gym2` design art plus reused approved pieces (gym, opening and ENV-01 kits; the boss rack, strut, pulley and ledge atlases; the aftermath heavy bags). There are no placeholder blocks. The actors are the approved boss, Carl and Donut sprites at gameplay scale.

| File | What it shows |
| --- | --- |
| `room_full_1600x720.png`, `_2x` | the whole room in P1. Top down: the roof slab and cornice, the brick wall with three high louvres and two blank sign boards (plain stains, no letter-like marks), the roof truss spanning wall to wall in bays (two patched bays, stanchions over the pilasters at the bay lines, two hanging chains), the roof duct from the left wall to the elbow and down into a wall louvre, the roof girder line on its rods, a third blank sign and a low louvre on the right. Left to right below it: the reception, the gate pier, JI-1 (the hanging barbell rack, its pulley girder and the strut), benches A and B parked on end against the wall (the lane is open to the left wall from the first tick), the locker bank on the back plane (drawn with its base on the back line and darker than the lane, JUI2-Q31) with the gallery above it and the running track (the upper tier, h 224) above both, hung on rods and on the shared post, with the low (20 px) stack of crash mats on its left end, the bag rail with the two bags in front of the mirror wall and the flex mural (the landmark), the tyre stack, the Juicer at his spawn, the catwalk on the cable tower, the hoisted pallet, the wall jib and the exit. Carl stands behind the crash mats on the track (he shows from the chest up) and Donut stands on the catwalk. The foreground pieces (plate tree, rubble, tyres) stand on the floor lip in the reception and the arena corners |
| `view640_x0.png`, `view640_x320.png`, `view640_x640.png`, `view640_x960.png`, `_2x` | the 640 x 360 rest (y 340..700) at four scroll positions over the room; `view640_x320` and `view640_x640` show the back-plane locker bank and Carl behind the mats |
| `view960_x288.png`, `view960_x640.png`, `_2x` | the 960 x 540 rest (y 164..704) at both ends of its scroll range |
| `view960_x640_p3_states.png`, `_2x` | the same 960 view in P3. The lockers are toppled, bench B was kicked flat and is broken, the tyres are scattered, the mirrors behind the bags are shattered with glass on the floor (the backing shows pale glue smears, not screw heads), the mirror at x 1200 is cracked and the left bag is torn off (stub on the rail). The crash mats have tumbled off the track to the floor below (they absorbed their one flush). The pallet has landed on the pinned boss, Carl punishes and Donut is still on the catwalk |
| `diagram_routes_cover_lanes_2x.png` | the full room at 2x, annotated with the jump arcs (white: both heroes, orange: Carl, cyan: Donut only), the cover spots and perches with their counters (green; the flush is per hero and per frame: the left frame is the lockers, the gallery and the track, the right frame the catwalk and the jib), the charge lane, the pound and shockwave boxes (red), the JI-1 and JI-2 footprints (yellow), and the 640 and 960 camera rests (dashed) |
| `mats_cover_carl_donut.png`, `_2x` | the crash-mat cover read (JUI2-Q24): Carl (left) and Donut (right) standing behind the 20 px stack on the track, the mats drawn in front of each, at 1x and 2x. Carl shows from the chest up; Donut shows her head, eyes, ears and collar |
| `pieces_contact_1x.png`, `pieces_contact_4x.png` | every new `gym2_*` piece on a neutral ground, labelled by id |
| `void_check.txt` | the no-void check below, as written by the script |

**How it was made.** First run `bash scripts/export_assets.sh` under `xvfb-run -a`. Then run `python3 scripts/make_jui2_mockup.py`. The script builds an in-memory `env-kit-layout-v2` on the gym2 kit contract and renders it with `scripts/env_kit.py` and `scripts/env_kit_light.py`. It then pastes the actor sprites from `generated/art` and draws the diagram with Pillow. The numbers on the diagram are the design values of the guide's section 5; none of them is read by the game.

## Check: no camera rest view contains void

The script checks the layout it renders, cell by cell (16 px cells): a cell counts as **empty** when it has neither a backwall tile nor a collision tile, and as **roof fill** when its collision tile is the flat `ceiling_fill` of the roof slab. Every camera rest view must have zero of both; the script exits non-zero otherwise, and `tests/test_art_gym2.py` repeats the check. The full room shows the roof slab (rows 0..1, y 0..32) only above every rest view.

| View | Frame (x, y) | Empty cells | Roof fill cells |
| --- | --- | --- | --- |
| `view640_x0` | 0..640, 340..700 | 0 | 0 |
| `view640_x320` | 320..960, 340..700 | 0 | 0 |
| `view640_x640` | 640..1280, 340..700 | 0 | 0 |
| `view640_x960` | 960..1600, 340..700 | 0 | 0 |
| `view960_x288` | 288..1248, 164..704 | 0 | 0 |
| `view960_x640` | 640..1600, 164..704 | 0 | 0 |
| `room_full` (not a rest view) | 0..1600, 0..720 | 0 | 194 (the roof slab) |

Checksums: `SHA256SUMS` (`sha256sum -c SHA256SUMS` from this folder).
