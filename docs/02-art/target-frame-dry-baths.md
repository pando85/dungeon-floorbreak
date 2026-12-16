# TARGET-FRAME-01: the Dry Baths (room `hazards`), design page

**Status:** `built` ([art process](../07-agents/art-process.md), section 1): drawn, exported and running in the game binary; the independent art review and the owner's checkpoint 1 are pending. Backlog row A2. This page is the design of section 2 of the art process; the room is the style target the other Floor 1 rooms are judged against.

**Reference.** The [zone 6 mock-up](../evidence/zone-design-a/zone6_dry_baths_2x.png) of [ZONE-DESIGN-A](zone-ossuary-baths-01-spec.md) and the [location guide](floor-01-location-guide.md) (zone 6, backdrop BD-TILE). No owner concept image exists for this room. What must survive at 1x: pale glazed tile on the wall, bottle-green bullnose trim, one arched landmark with a drained pool in it, cold lamp light, a dry and clean place (ADR-0007: no sewer look, the acid teal only in the acid).

## The room

- **Identity:** the pool-side hall of a drained public bathhouse: you walk the pool's surround, the empty basin drops away under your feet, and the old water line is still on every wall.
- **Landmark:** `bath_pool_niche`, a round-headed opening in the hall's wall (bottle-green surround, stone sill) that looks into the drained main pool: its far coping, gutter band, water rings, a ladder and the dry basin floor.
- **Lights (two per view, dark between):**
  - two shaded pendant lamps, cold white `#d6efe6`, at x 352 (over the niche and pocket A) and x 888 (over pocket C): a cone that lights the lane and the wainscot, a flat pool on the floor, a small bulb glow. The fights of pockets A and C happen under them; the 500 px between them (pocket B, the Rot Sticker's shelf) is lit by the ambient only;
  - one warm torch on the brick at the entry (x 40), where the heroes spawn: the catacomb the room was torn out of;
  - scene ambient (0.40, 0.46, 0.56), darker than the floor's default, so the lamps matter. No baked light pools, so no brick-sized light edges.
- **Value plan:** the lane is the lightest and calmest band, the wall above it falls into shadow, the pool below it into the dark.
  - Behind the actors (walking line up to 108 px): pale lilac-grey marble slabs, 32 px wide, one faint vein each, no pattern. It has no green and no navy in it and sits at a mid-light value, so the green slime and goblins separate by hue, Carl's dark jacket and the Rot Stickers by value, and Donut's white chest by value from the other side.
  - Above the lane: 8 px cream tile, painted in shadow steps that darken toward the ceiling (the lamps are shaded, their light goes down). The grout is half a step under the face.
  - The old water line (limescale, a faint brown ring, dry runs) sits at 91 px above the walking line: above every standing head, under the dado rail.
  - Measured on the fight still (`scripts/room_shots.py`): bright density of the lane 2.9 (before 1.68), of the upper wall 0.3 (before 0.85).
- **Depth layers, back to front:** the drained pool hall through the niche (`bath_hall_far`, parallax 0.35, hazed pale so it never competes); the wall; what stands off the wall (the stone shelves on iron brackets, the vent-duct downstand with its cast shadow, the dry showers, the lamps on their rods); the lane; two pool ladders on the coping (foreground rails, their lower halves on the pool wall).
- **Floor:** pale stone flags in three courses, a bullnosed coping at the front edge, then the basin wall: a bottle-green gutter course and cream tile going down into the dark with its own water line. The band under the walking line is the pool, not a dead strip.
- **Platforms and solids:** the two shelf platforms are pale stone slabs on iron brackets with a shadow on the wainscot; the ceiling solid of the second Rot track is a tiled vent-duct downstand (a louvre says what it is), so the Rot nest hangs from something.

## What changed from the mock-up, and why

| Mock-up | Here | Why |
| --- | --- | --- |
| a bottle-green tile dado behind the lane | pale marble wainscot; green only in the cap, the rail, the arch and the gutter | green slimes and goblins stood on green (audit, "in-flight ENV plan") |
| the niche held a green tank with a broken hole, at lane height | the niche's lower 48 px is plain wainscot under a sill; the pool is seen through the opening, above every head | the busiest part of the landmark sat behind the fight |
| no far layer (BD-TILE: none) | one far strip, seen only through the niche | S5 asks for a far layer of the zone's own; the room rules entry declares it (`parallax_far`) |
| a white pedestal bench and a ledge in the cream tile | stone shelves on brackets in front of the wainscot | a pale slab on pale tile did not read as a platform; nothing new stands in the lane |
| ENV-01 deck and the navy band under it | flags, coping and the basin wall | S5 (the floor changes with the zone) and audit defect 3 (the dead bottom band) |
| two lamps anywhere, wall evenly lit | lamps over the two fight pockets, the field painted in shadow | S1 and S3 |
| a kerb end and a drain kerb on the view's bottom edge | pool ladders standing on the coping | a foreground piece may not sit inside the floor solid (LR-11) |

## Palette additions

Four ramps join `floor01-catacomb-v2` for this zone (the kit contract's `palette_extra`): `tile` and `tile_green` as ZONE-DESIGN-A requested them; `tile_mid` `#62655e #92958a #b9b9a9` (half steps of the cream glaze, for the shadow gradient); `marble` `#3e3a44 #5f5a66 #827c88 #a39da6 #c1bbc0 #dcd6d6` (the wainscot); `glass` `#8fb8b0 #cfe8e0 #f4fffb` (lamp glass; the two light steps join the bloom colours of this room).

## How it is built

- Sources: `scripts/author_baths_kit.py` writes five `pixel-grid-v1` atlases, their manifests and the kit contract `assets/source/terrain/floor01/floor01_baths_kit.json` (`--check` compares). The pictures were tuned on captures of the game binary, not on atlas previews.
- Composer: `src/room_backdrop.rs`. The room's entry in `assets/data/floor01/room_layout_v1.json` names a `backdrop_kit`; that contract's `room_backdrop` block replaces the backwall grid, re-skins the collision tile layer and sets the far strip and the lighting profile, and its `room_dressing` block drops the ENV-01 arcade and places the pieces. A collision cell is re-skinned only by a tile with the same collision data, so play cannot move; a room without a `backdrop_kit` composes as before.

## Requests (not done here: they are not presentation)

- **Framing.** The walking line sits at 288 of 360, so 44 px under the coping show the pool wall and nothing can ever happen there. A walking line 16 px lower would give that height back to the wall above the lane. Playability process.
- **Actor spacing.** In the fight still Carl, Donut, a slime and a goblin stand on one spot. That is S6, row COMPANION-SPACING-01, not this room.

## Open, for the reviewer

- In the squint image the actors sit in the brightest patch of the frame, but the niche's arch and the shelf brackets are shapes of similar contrast. Judge S1 by eye there.
- The far strip is the only place where this room leaves the location guide's BD-TILE definition.
- The exit keeps the Guild door's two warm emitters (EXIT-AD4); view 2 therefore has a lamp and a faint warm glow at the gate.
