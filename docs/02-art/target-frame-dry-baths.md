# TARGET-FRAME-01: the Dry Baths (room `hazards`), design page

**Status:** `built` ([art process](../07-agents/art-process.md), section 1): drawn, exported and running in the game binary. The first independent art review asked for changes (the wall read as wallpaper, the entry torch lit nothing, the showers ran); this page describes the room after that fix round. The re-review and the owner's checkpoint 1 are pending. Backlog row A2. This page is the design of section 2 of the art process; the room is the style target the other Floor 1 rooms are judged against.

**Reference.** The [zone 6 mock-up](../evidence/zone-design-a/zone6_dry_baths_2x.png) of [ZONE-DESIGN-A](zone-ossuary-baths-01-spec.md) and the [location guide](floor-01-location-guide.md) (zone 6, backdrop BD-TILE). No owner concept image exists for this room. What must survive at 1x: pale glazed tile on the wall, bottle-green bullnose trim, one arched landmark with a drained pool in it, cold lamp light, a dry and clean place (ADR-0007: no sewer look, no running water, the acid teal only in the acid).

## The room

- **Identity:** the pool-side hall of a drained public bathhouse: you walk the pool's surround, the empty basin drops away under your feet, and the old water line is still on every wall.
- **Landmark:** `bath_pool_niche`, a round-headed opening in the hall's wall (bottle-green surround, stone sill) that looks into the drained main pool in profile: the entry steps and their handrail at the shallow end, the floor falling to the deep end, a ladder that comes up over the coping, one water ring.
- **Lights.** Each view has its own; there is dark between them.
  - View 1 (the entry, pocket A): the warm torch on the entry brick (x 40), its pool painted on the brick it hangs on; a shaded pendant lamp over the niche (x 352), cold white `#d6efe6`.
  - View 2 (pocket B, the Rot Sticker's shelf): a caged bulkhead lamp on the tile over the shelf (x 560), yellowed `#e2ecc6` and weaker, so the Rot fight is lit and the shelf's top reads.
  - View 3 (pocket C, the exit): a second pendant (x 888) over the acid and the showers.
  - A pendant's shade cuts its light: on the tile under it there is a scallop that widens downward and falls off (painted into the tile and carried by the lighting pass), and above the rim the wall stays dark. Scene ambient (0.40, 0.46, 0.56).
- **Value plan:** the lane is the calmest band and holds the light; the wall above it is dark except under the lamps; the pool below it falls into the dark.
  - Behind the actors (walking line up to 108 px): pale lilac-grey marble slabs, 32 px wide, a faint vein on some. No green and no navy in it, a mid-light value: the green slime and goblins separate by hue, Carl's dark jacket and the Rot Stickers by value, Donut's white chest by value from the other side.
  - Above the lane: 8 px cream glazed tile. Under a lamp it is the mock-up's cream glaze with a highlight on each tile; away from the lamps it is in shadow steps. The grout is half a step under the face.
  - The old water line is a flat limescale band with a brown ring and six short authored runs, 92 px above the walking line: above every standing head, under the dado rail.
- **One picture, not a pattern.** The wall (x 64 to 1072), the surround and the basin wall are each painted once across the room and cut into panels. Nothing repeats along the room but what a builder repeats: tile, slab joints, coping stones. The wear is authored per view: by the entry a patch of lost tiles and a leak's rust thread from the cap; right of the niche a patch of newer, lighter tiles; in view 2 lost tiles beside the cistern; in view 3 a settlement crack that follows the grout under the lamp, and crazed and chipped tiles in small groups.
- **Depth layers, back to front:** the drained main pool through the niche (`bath_hall_far`, parallax 0.35, hazed pale so it never competes); the wall; what stands off the wall and throws a shadow on it (the stone shelves on corbels, the cistern, the showers, the lamps); the lane; at the pool's edge one ladder at the exit end and a life ring on its post (foreground).
- **Floor:** pale stone flags in three courses, a bullnosed coping at the front edge, then the basin wall: a bottle-green gutter course and cream tile going down into the dark with its own water line. The band under the walking line is the pool, not a dead strip.
- **Platforms and solids:**
  - The two shelf platforms are stone slabs with a 2 px lit nose and a front two steps darker than the wainscot, on stone corbels (light, so the dark Rot Sticker that waits beside one stays its own shape).
  - The ceiling solid of the second Rot track is the showers' header cistern: a galvanised drum hung from the ceiling on straps, with hoops, a manhole plate, a sight glass and the brass outlet the shower header leaves from. The Rot nest hangs from its flat underside.
  - The showers are dry: a brass header along the tile, three drops with stop taps, three roses with their mouths 80 px above the walking line (one and a half Carls). Nothing falls from them.
- **Where the kit meets the catacomb:** a bottle-green bullnose jamb closes the tile against the brick at the entry and at the exit gate.

## What changed from the mock-up, and why

| Mock-up | Here | Why |
| --- | --- | --- |
| a bottle-green tile dado behind the lane | pale marble wainscot; green only in the cap, the rail, the jambs, the arch and the gutter | green slimes and goblins stood on green (audit, "in-flight ENV plan") |
| the niche held a green tank with a broken hole, at lane height | the niche's lower 48 px is plain wainscot under a sill; the pool, with the steps and the handrail, is seen through the opening, above every head | the busiest part of the landmark sat behind the fight |
| no far layer (BD-TILE: none) | one far strip, seen only through the niche | S5 asks for a far layer of the zone's own; the room rules entry declares it (`parallax_far`) |
| a white pedestal bench and a ledge in the cream tile | darker stone shelves with a lit nose, in front of the wainscot | a pale slab on pale tile did not read as a platform; nothing new stands in the lane |
| a tiled soffit over the second Rot track | the showers' cistern | a tiled box with a louvre was a black rectangle and said nothing; a cistern with its showers is a thing a bath has |
| ENV-01 deck and the navy band under it | flags, coping and the basin wall | S5 (the floor changes with the zone) and audit defect 3 (the dead bottom band) |
| two lamps anywhere, the wall evenly lit | a light per view where its fight is, a scallop under each pendant, shadow elsewhere | S1 and S3 |
| chipped and crazed tiles spread by weight | the same variety, placed by hand in groups per view | a spread pattern repeated; a group is a thing that happened |
| a kerb end and a drain kerb on the view's bottom edge | one pool ladder and a life ring post standing on the coping | a foreground piece may not sit inside the floor solid (LR-11) |

**Not taken from the mock-up:** the changing bench (it would stand in the actors' band).

## Palette additions

Five ramps join `floor01-catacomb-v2` for this zone (the kit contract's `palette_extra`): `tile` and `tile_green` as ZONE-DESIGN-A requested them; `tile_mid` `#62655e #92958a #b9b9a9` (half steps of the cream glaze, for the falloff under the lamps); `marble` `#3e3a44 #5f5a66 #827c88 #a39da6 #c1bbc0 #dcd6d6` (the wainscot, the shelves, the cistern); `glass` `#8fb8b0 #cfe8e0 #f4fffb` (lamp glass; the two light steps join the bloom colours of this room).

## How it is built

- Sources: `scripts/author_baths_kit.py` writes seven `pixel-grid-v1` atlases, their manifests and the kit contract `assets/source/terrain/floor01/floor01_baths_kit.json` (`--check` compares). The pictures were tuned on captures of the game binary, not on atlas previews.
- Composer: `src/room_backdrop.rs`. The room's entry in `assets/data/floor01/room_layout_v1.json` names a `backdrop_kit`; that contract's `room_backdrop` block replaces the backwall grid, re-skins the collision tile layer and sets the far strip and the lighting profile, and its `room_dressing` block drops the ENV-01 arcade and places the pieces. A collision cell is re-skinned only by a tile with the same collision data, so play cannot move; a room without a `backdrop_kit` composes as before.
- The wall panels are backwall decals and the floor panels structure pieces over plain tiles of the same materials (one tile per wall row and per floor family).

## Known debt

- The catacomb arcade is still composed for this room and then removed by piece id (`room_dressing.remove`); a backdrop type should not build what it does not show.
- `=` cells of the backwall grid borrow the composer's brick (`backwall_brick_id`) for the entry and the exit end; the entry's brick is then painted over by `bath_entry_brick`.
- The far strip departs from the location guide's BD-TILE definition (no parallax); the room rules entry declares it.
- The `room_backdrop` block is a grid dump for this one room, not a recipe a second BD-TILE room could reuse.
- `scripts/author_baths_kit.py` hard-codes the room's 72 x 42 grid, its shelves, the ceiling solid and the niche rect instead of reading the room and sidecar files.
- The wall and the floor are room-sized pictures: right for the one room of this zone, not a kit another room could be laid from.
- From the review's list, item 11 is only partly taken: the chipped, crazed and patched tile variety is in; the changing bench and a tank with steps in the hall itself are not (the steps are in the far strip only).
- The niche's far strip, the single ladder, the life ring post and view 2's bulkhead lamp (review items 5, 8 and 10) were drawn in the same pass as the blockers and looked at in the engine for one to three capture rounds; they have not had a round of their own.

## Requests (not done here: they are not presentation)

- **Framing.** The walking line sits at 288 of 360, so 44 px under the coping show the pool wall and nothing can ever happen there. A walking line 16 px lower would give that height back to the wall above the lane. Playability process.
- **Actor spacing.** In the fight still Carl, Donut, a slime and a goblin stand on one spot. That is S6, row COMPANION-SPACING-01, not this room.

## Open, for the reviewer

- The exit keeps the Guild door's two warm emitters (EXIT-AD4); view 3 therefore has a pendant and a faint warm glow at the gate.
- The life ring post stands between pockets B and C, not at a screen edge: the room's two ends are the protected spawn and the exit, where a foreground piece may not stand.
