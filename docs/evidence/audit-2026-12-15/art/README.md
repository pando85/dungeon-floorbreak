# Art audit evidence, 2026-12-15

Images for the [art audit of 2026-12-15](../../../04-production/audits/2026-12-15-art-audit.md). Evidence of the state of `main` at `af8fa686`, not approved art and not a target.

**How they were made.** A release build of `floor01_scene` at `af8fa686`, in a real window on a private Xvfb display (never the desktop), with `--scene f01_late --f01-room ROOM --no-audio --no-save --no-record` and the room's scripted pilot, `FLOORBREAK_AUDIO=off FLOORBREAK_SAVE=off`. Stills were captured at `--scale 2` (1280x720, each game pixel 2x2) with `--capture-sequence 90:60:26`; motion strips at `--scale 1` (640x360) with a step of 3 ticks and enlarged with nearest-neighbour. Every PNG was then palette-optimised (median cut, no dither, at most 256 colours) to keep the folder small, so fine light gradients band slightly; the overview sheets are also downscaled to two thirds. Sprite sheets are rendered from the exported atlases in `generated/art` (`bash scripts/export_assets.sh`).

| File | What it shows |
| --- | --- |
| `floor_contact_sheet_before.png` | the fight view of all 20 rooms in run order, made by `python3 scripts/room_shots.py --all` (native 640x360 cells shown at half size): the "before" sheet for the new art process |
| `floor_value_report_before.md` | the floor value report of the same run: band luma, where the brightest pixels are, the hero box against its surround |
| `room_shots_juicer_squint.png` | the squint image `room_shots.py` wrote for the Juicer fight view (80x45 grayscale shown at 8x) |
| `rooms_overview_1.png` | `corral`, `warren`, `hoarder`, `dozer`: three moments of each room, one row per room |
| `rooms_overview_2.png` | `yard`, `ring_court`, `ring_split`, `rest_camp`, same layout |
| `rooms_overview_3.png` | `trog_run`, `trog_strength`, `rest_aftermath`, `mastery`, same layout |
| `bos_fight_tick390.png` | the Ball of Swine fight at tick 390 (pilot `--room-pilot bos`) |
| `juicer_fight_tick630.png` | the Juicer fight at tick 630 (pilot `--room-pilot juicer`) |
| `rest_refuge_tick150.png` | the Wrong Restaurant at tick 150 (pilot `--rest-pilot walk`) |
| `hazards_tick630.png` | Slimes and Rot Stickers at tick 630 (pilot `--room-pilot direct`) |
| `env_defects_composite.png` | four crops of 1280x720 stills: `yard` (tick 630), `dozer` (tick 270), `ring_split` (tick 270), `mastery` (tick 270) |
| `anim_strip_juicer_tell.png` | the Juicer room, ticks 240 to 306 every 6 ticks, cropped around Carl, 2x |
| `hit_strip_mastery_kick.png` | the mastery arena, ticks 324, 330, 336 and 342, cropped around a kick on a llama, 2x |
| `sheet_carl_melee_4x.png` | the 24 frames of the exported `carl_book1_h52_melee` atlas at 4x, with frame index, tag and duration in ms |
| `sheet_goblin_a_5x.png` | the 27 frames of the exported `goblin_a_h36` atlas at 5x, same labels |
| `concept_vs_sprite_carl_goblin.png` | left to right: a crop of the approved Carl concept (stage I), Carl's idle frame at 8x, a crop of the approved enemy lineup (goblins), the goblin idle frame at 5x |

**Concept crops.** `concept_vs_sprite_carl_goblin.png` contains two small crops of owner-approved concept images that are already in this repository: [`Carl_Concept_Approved_v1.png`](../../../../assets/concept/carl/approved/Carl_Concept_Approved_v1.png) and [`floor01-enemy-lineup-approved.png`](../../../../assets/concept/floor-01/enemies/floor01-enemy-lineup-approved.png). They are reference only, for comparison, under the same owner-reported `ART-PUBLICATION-ALL-V1` scope as their sources ([rights and release](../../../04-production/rights-and-release.md)); no new rights are implied and they are not production art.

**Reproduce.** `python3 scripts/room_shots.py --all --out DIR` regenerates the contact sheet, the value report and the per-room stills, strips and squint images from the current binary. The tick-exact stills above come from the capture settings named in this file.

Checksums: `SHA256SUMS` (`sha256sum -c SHA256SUMS` from this folder).
