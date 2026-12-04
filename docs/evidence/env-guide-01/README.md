# ENV-GUIDE-01 evidence

Design evidence for the [Floor 01 location guide](../../02-art/floor-01-location-guide.md). **The mock-ups are mock-ups, not production art.** Status: owner art review pending (the mock-ups); owner lore review pending.

| File | What it shows | How it was made |
| --- | --- | --- |
| `current_contact_sheet.png` | the 20 rooms of `--scene f01_late` as they render today, in run order | `floor01_scene --scene f01_late --f01-room <id> --scale 2 --capture-sequence 30:200:3 --no-audio --no-save --no-record` under `xvfb-run` at main `e9313b4a`, the tick-230 frame of each room (1280x720 output) shown at 640x360 |
| `mockup_zone1_ossuary_breach.png` | **Superseded** by the [ZONE-DESIGN-A zone 1 mock-ups](../zone-design-a/README.md) (real art, no placeholder boxes); kept as the record of the guide. Zone 1, `act1_chase` re-laid as the Ossuary Breach (BD-GALLERY): one arch bay with pier torches, no pipes, the breach as the landmark between bays, an alcove, foreground rubble, a dressed floor band | the ENV-01 sample corridor layout re-dressed and rendered with the kit's lit model (`scripts/env_kit.py`, `scripts/env_kit_light.py`) from the exported atlases at 2x, plus hatched blocks |
| `mockup_zone6_dry_baths.png` | **Superseded** by the [ZONE-DESIGN-A zone 6 mock-ups](../zone-design-a/README.md) (real art, no placeholder boxes); kept as the record of the guide. Zone 6, `hazards` re-laid as the Dry Baths (BD-TILE): the tiled wall, the drained pool niche as the landmark, bench tops dressing the existing shelf platforms, drains, an acid pocket, one warm torch at the entry and cold lamps | the same lit render with the arches and windows removed; the tiled wall is a flat grid block, not art |
| `mockup_juicer_v2_960.png` | the Juicer arena v2 at the 960 rest (room x 288..1248, the lower 400 px of the 540 px view): the gate pier, the plate tree and strut (JI-1), benches on the mats (JI-4), the bag rail and two heavy bags (JI-3), the catwalk, hoist pallet and footprint by the cable tower (JI-2), mirror bays, the mural wall as the landmark, cold fluoros and one magenta tube | existing gym and aftermath kit pieces in the lit render; the crash-wall and centre markers are annotations |

**Reading the mock-ups:** every orange (or coloured) hatched block with a name is a **placeholder** for a piece the guide proposes or a gameplay rect; everything else is an existing, exported kit piece. Positions follow the guide's numbers where it gives them; the lit model is the art-preview renderer, not a Bevy screenshot, and the mock-ups are not gameplay evidence. No new production art, no new palette colours.

Checksums: `SHA256SUMS` (`sha256sum -c SHA256SUMS` from this folder).
