# ZONE4-DESIGN evidence: The Undercroft (`warren`, `hoarder`)

These files are the evidence for the [zone 4 design page](../../02-art/zone4-undercroft-design.md).

**The target frames are design composites, not engine captures and not gameplay evidence.** They are composed from the ZONE4-DESIGN grid sources (`assets/source/props/floor01/zone4_undercroft/`), the exported AREA-HOARDER-01 props and the exported actor atlases, and lit with the art-preview light model (`scripts/env_kit_light.py`). The layouts are presentation data built in `scripts/zone4_undercroft_mockups.py`, not room files. The HUD panels are copied from an engine capture of the same room. The `before_*` stills are engine captures (`scripts/room_shots.py`, a release build of main at `09f5e12e`). The native 640x360 files carry no label inside the frame; the 2x files carry the "design composite" header.

**Status:** `built` design art; no independent art review yet; owner art review pending; owner lore review pending (zone name).

## Files

| File | What it shows |
| --- | --- |
| `before_warren_start_640x360.png`, `before_warren_fight_640x360.png` | The warren today: the start view and the fight view (tick 820, the nest pit) |
| `before_hoarder_start_640x360.png`, `before_hoarder_fight_640x360.png` | The Hoarder's room today: the start view and the fight view (tick 476, the stack falling) |
| `zone4_warren_nest_640x360.png`, `zone4_warren_nest_2x.png` | **Target frame, `warren`:** the main fight view, room x 1280..1920: the burst bay with the egg cell, the clutch, the Brood Guardian, two Scatterers, Carl, Donut, the two pallet banks, one bulb |
| `zone4_warren_run_640x360.png`, `zone4_warren_run_2x.png` | A second warren view, room x 384..1024: the rat run with the three burrow mouths, one dead rat, one idle and one walking |
| `zone4_hoarder_lair_640x360.png`, `zone4_hoarder_lair_2x.png` | **Target frame, `hoarder`:** the main fight view, room x 320..960: bank A, the lair mouth with the opened mound in front of it, the Hoarder in her swipe tell, the post and the hanging stack in front of the goods lift, Carl and Donut |
| `zone4_warren_nest_squint_pair.png`, `zone4_warren_run_squint_pair.png`, `zone4_hoarder_lair_squint_pair.png` | The squint test: the "before" fight capture and the target, each as 80x45 grayscale (box filter) at 8x |
| `pieces_contact_2x.png` | Every grid source at 2x, unlit, with its name, canvas and pivot (red dot) |
| `value_checks.json` | Per actor in each composite, by sprite mask: its mean luma against the non-actor pixels within 32 px |
| `placements.json` | The hand-off data: every placement of both rooms in room coordinates, the lights per piece, the zone light profile and the floor tile rects |

## Blind read (S2), one fresh agent, titles blacked out

The agent saw the three target stills at 2x with the room title covered and no other context. Its answers, shortened:

| Still | "What place is this?" | Zone picked | Asked what the player is meant to hit |
| --- | --- | --- | --- |
| warren, nest pit | "A brick-vaulted storage cellar under a shop: metal shelving with cartons, palletised boxes at both edges, shopping trolley in the foreground" | The Undercroft | "The egg mound on the floor and the egg cluster in the broken wall" |
| hoarder | "A cellar loading bay beside a collapsed room: roller shutter in a caged goods lift, roped crates on a timber prop, arch full of rubble with a teddy bear silhouette" | The Undercroft, "with less confidence; the gear and the lift pull toward The Goblin Works" | "The timber post holding up the roped crates looks made to be knocked out so the load drops" |
| warren, rat run | "The same shop storage vault: rows of shelving with cartons, hazard-striped bay dividers, trolley" | The Undercroft | "The three rat holes at the wall base" |

Its complaints, and what happened to each:

| Complaint | Outcome |
| --- | --- |
| The wall breach was "a flat black, stair-stepped cutout that looks like a missing texture" | Redrawn: a readable back wall, eggs on it, jagged stubs. Not re-read |
| A "grey blob" on the rack tops (a dress form) | Replaced by a rail of coats on hangers |
| The foreground cartons with a dummy's arm read as "box-and-cable" | The arm is gone |
| The bay plates "look like unlit fittings" | Dark enamel with pale pips |
| A "dark gridded panel" hanging in one bay | Removed (the bay keeps its vent) |
| The lair and the bays "look like two different games"; the shaft's dither is coarse; a ladder floats; three lights | The lair is repainted on the zone's own dark brick, the shaft has two tones and one fringe, the ladder and the fire glow are gone: two lights |
| A gear in the lift | The sheave is gone (the other "gear" is the pram wheel of the existing stack sprite) |
| Carl "tiny, against the busy shutter", stripes behind his feet | The shutter's slats are almost flat behind the actors, its bottom rail is plain, the floor box has short quiet ends |
| The spoil around the rat holes is "messy" | A small tight fan |
| "All three rats lie flat, so I cannot tell alive from dead" | The view now shows an idle rat beside the dead one; the rest is the sprite's (design page, R5) |
| Small enemies "sink into the floor"; "the lamp lights the wall but not the characters" | The floor is darker and actors take half of a bulb's light; the swarm's value is still open (design page, section 8) |
| Depth of the Hoarder against the stack | Request R3 |
| "The floor strip is thin, the bottom third is wasted darkness" | Framing; request R1 |

The fixed items were checked by the author only. A second blind read was not run.

## Reproduce

```text
python3 scripts/author_zone4_undercroft.py --check
python3 scripts/room_shots.py warren hoarder --out <dir>
python3 scripts/zone4_undercroft_mockups.py --before <dir>
```

The composites need the exported art (`bash scripts/export_assets.sh`).
