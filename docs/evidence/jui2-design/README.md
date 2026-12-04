# JUI2-DESIGN evidence: the Juicer arena v2, revision 2

Design evidence for [section 5 of the Floor 01 location guide](../../02-art/floor-01-location-guide.md#5-the-juicer-arena-v2) and the [art spec](../../02-art/floor-01-gym2-arena-art-spec.md). **These are mock-ups made with the art-preview renderer, not Bevy screenshots and not gameplay evidence.** The room does not exist in the game yet; JUI2-SIM builds it. Status: owner art review pending (design art and mock-up). Design adopted (orchestrator defaults, JUI2-Q*). Game-feel review pending.

The room is 1600 x 720 and is drawn at native scale. Every element is real kit art: the new `floor01_gym2` design art plus reused approved pieces (gym, opening and ENV-01 kits; the boss rack, strut, pulley and ledge atlases; the aftermath heavy bags). There are no placeholder blocks. The actors are the approved boss, Carl and Donut sprites at gameplay scale.

| File | What it shows |
| --- | --- |
| `room_full_1600x720.png`, `_2x` | the whole room in P1. Left to right: the reception, the gate pier, JI-1 (the hanging barbell rack, its pulley girder and the strut), benches A and B, the locker bank with the gallery above it, the bag rail with the two bags in front of the mirror wall and the flex mural (the landmark), the tyre stack, the Juicer at his spawn, the catwalk on the cable tower, the hoisted pallet, the wall jib and the exit. Carl stands on the locker top and Donut on the catwalk |
| `view640_x0.png`, `view640_x320.png`, `view640_x640.png`, `view640_x960.png`, `_2x` | the 640 x 360 rest (y 340..700) at four scroll positions over the room |
| `view960_x288.png`, `view960_x640.png`, `_2x` | the 960 x 540 rest (y 164..704) at both ends of its scroll range |
| `view960_x640_p3_states.png`, `_2x` | the same 960 view in P3. The lockers are toppled, bench B is broken, the tyres are scattered, the mirrors behind the bags are shattered with glass on the floor, the mirror at x 1200 is cracked and the left bag is torn off (stub on the rail). The pallet has landed on the pinned boss, Carl punishes and Donut is still on the catwalk |
| `diagram_routes_cover_lanes_2x.png` | the full room at 2x, annotated with the jump arcs (white: both heroes, orange: Carl, cyan: Donut only), the cover spots and perches with their counters (green), the charge lane, the pound and shockwave boxes (red), the JI-1 and JI-2 footprints (yellow), and the 640 and 960 camera rests (dashed) |
| `pieces_contact_1x.png`, `pieces_contact_4x.png` | every new `gym2_*` piece on a neutral ground, labelled by id |

**How it was made.** First run `bash scripts/export_assets.sh` under `xvfb-run -a`. Then run `python3 scripts/make_jui2_mockup.py`. The script builds an in-memory `env-kit-layout-v2` on the gym2 kit contract and renders it with `scripts/env_kit.py` and `scripts/env_kit_light.py`. It then pastes the actor sprites from `generated/art` and draws the diagram with Pillow. The numbers on the diagram are the design values of the guide's section 5; none of them is read by the game.

Checksums: `SHA256SUMS` (`sha256sum -c SHA256SUMS` from this folder).
