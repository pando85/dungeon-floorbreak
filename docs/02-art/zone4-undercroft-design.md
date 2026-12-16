# Zone 4, The Undercroft: design page for `warren` and `hoarder` (ZONE4-DESIGN)

**Status:** design page and design art, `built` by the [art process](../07-agents/art-process.md) (section 2). Every piece exists as a native-resolution `pixel-grid-v1` source in `assets/source/props/floor01/zone4_undercroft/`, written by `scripts/author_zone4_undercroft.py`. The target frames are **design composites, not engine captures**. **Wired (ZONE4-WIRE):** `scripts/author_zone4_kit.py` packs the pieces into two atlases and a floor tileset, exports their `.ase` and manifests, and writes the kit contract `floor01_undercroft_kit.json` (`palette_extra`, the pieces with their lights, a `room_dressing` and a `room_backdrop` block for each room); `warren` and `hoarder` compose through `src/room_backdrop.rs`, presentation only (the requests R1 to R3 and every collision change of section 10 are **not** applied). In engine captures the two rooms match the target frames except for the actors' poses and the Hoarder stack's hang. No independent art review has run. Owner art review pending; owner lore review pending (the zone name and the "before the dungeon" line are the location guide's drafts).

**Authorities.** The [art process](../07-agents/art-process.md) (standards S1 to S6), the [art audit of 2026-12-15](../04-production/audits/2026-12-15-art-audit.md) (defects 1 to 5, 10, 11, 13), the [location guide](floor-01-location-guide.md) (zone 4, BD-VAULT, LR-1 to LR-12), the [ENV-ROOMS-02 work order](../07-agents/env-rooms-02-workorder.md) (K-UNDERCROFT), [ADR-0007](../05-decisions/ADR-0007-rendering-resolution-lighting.md), the [antihero tone](../01-design/antihero-tone.md), and for the boss room [HOARD-02](hoarder-hoard-02.md). Evidence: [`docs/evidence/zone4-undercroft-design/`](../evidence/zone4-undercroft-design/README.md).

**Horizon check:** presentation only. No move, ability, unlock or terrain-combat rule changes, so the [living horizon](../01-design/character-progression-horizon.md) needs no update.

## 1. Reference: the concept and the game today

| Approved concept (atlas panel 05) | The game today, `warren` | The game today, `hoarder` |
| --- | --- | --- |
| ![Atlas panel 05](../../assets/concept/floor-01/atlas-v1/05-hoarder-lair.png) | ![warren before](../evidence/zone4-undercroft-design/before_warren_fight_640x360.png) | ![hoarder before](../evidence/zone4-undercroft-design/before_hoarder_fight_640x360.png) |

Today both rooms are the brick arcade: tall round arches onto the blue gallery, a torch on every pier, the lit catacomb deck. Nothing in "The Warren" is a warren and nothing in the Hoarder's room is a lair.

The concept is the fidelity reference for identity, palette and light, not for geometry. Its features, and what this design does with each:

| Concept feature | Kept? | Where |
| --- | --- | --- |
| The lair is an opening off the corridor onto a deep, dark space full of heaps | yes | `vault_lair_mouth`, the Hoarder's landmark |
| A cold shaft of light from a barred light in the roof of that space | yes | the pavement light inside the lair mouth; the room's second light |
| A torn red cloth, a chain and a hook hung in the mouth | yes | drawn in the lair mouth |
| Hazard-striped iron at the mouth | yes, moved | the worn hazard bands of the piers, the lift header and the floor box |
| A stuffed bear on the heap | yes | on the far heap, in the shaft |
| Egg clusters by the wall | yes, moved | the warren's burst bay |
| Burning barrels, torches, the warm fire light | **dropped** | section 3 says why |

## 2. Identity and landmarks

- **The zone, in one sentence:** the storage vaults under a demolished department store: low brick bays bricked up with pale blockwork, iron racks of unsold stock, one caged work bulb where somebody still needs to see, and dark everywhere else.
- **`warren`:** the stock vault the vermin took: racks picked half empty, rat holes gnawed through the foot of the wall, and one bricked bay burst open from inside by a cell packed with eggs.
  - **Landmark:** `vault_bay_burst`, the burst bay, centred on the clutch (room x 1600). It is a window in the wall above head height, so it is the picture of the room without sitting behind the fighters.
- **`hoarder`:** the end of the vault by the goods lift, where the Hoarder broke one bay open and filled the vault behind it.
  - **Landmark:** `vault_lair_mouth`, the open bay, centred on her mound (room x 608). It is the only open bay of the zone.
  - **Second fixture:** `vault_lift_front`, the goods lift from the shop above, behind the post and the hanging stack. It is not a second landmark: it is the backdrop of the thing the player must hit.

## 3. Light

One or two motivated lights per view, real dark between them (S3). **No wall torches and no fire in this zone.**

| Light | Colour | Where | Why |
| --- | --- | --- | --- |
| The caged work bulb (`vault_bulb`, `vault_bulb_short`) | sick yellow `#f2e27c` | on a flex from the conduit under the ceiling joists | The guide's proposal, adopted. It is the light a storeroom has, and its colour is not the orange of the other rooms. An enamel shade throws it down: the pool lies on the lower wall and the floor, where the fight is, and the wall above the bulb stays dark |
| The pavement light (inside `vault_lair_mouth`) | cold daylight `#9db9ea` | glass lenses at the head of the Hoarder's vault, a shaft down onto her heaps | The concept's cold shaft. A pavement light is what lights a vault under a shop front, so it also says where we are |
| Dead bulbs (`vault_bulb_dead`) | none | same mount | They motivate the long unlit stretches |

- **`warren`:** bulbs at room x 144 (spawn), 640 (the rat holes), 1544 (the nest) and 1992 (the exit); a dead bulb at 1100. At most two lit bulbs in any 640 px view; one in each fight view. The unlit stretch between 820 and 1364 is 544 px (LR-6 asks for 400).
- **`hoarder`:** one short bulb over the stack, in the lift shaft (room x 840), and the pavement light in the lair mouth. The left third of the fight view (the bank) is dark on purpose.
- **Dropped: the concept's fire barrels.** Reasons: a third light in one view breaks S3 (the blind reader counted three when a warm glow was still in the lair); torch orange is the look of the fourteen rooms this zone must not resemble; a flame at barrel height sits in the actor band. The lair keeps the concept's cold shaft and its red cloth. This is the one concept feature the design gives up, and the owner can overturn it.
- **Zone light profile** (data in section 10): scene ambient `[0.44, 0.53, 0.68]`, darker and bluer than zone 1's `[0.60, 0.62, 0.82]`; actors ambient `[0.88, 0.92, 0.96]` with light scale 0.5, so whoever stands under a bulb is lifted by it.
- **No baked light.** One tone of floor and wall; the pools come from the light pass only, so there are no brick-sized staircases at a pool's edge (audit defect 10).

## 4. Value plan

The actors' values (unlit atlas luma, 0..255): Carl's jacket about 20, his legs and face light; Donut light; rats mid grey, about 95; Scatterers and the Brood Guardian rust red, about 55 to 70; the Hoarder's shirt about 150, her hair near black.

Two of them pull opposite ways: Carl's dark jacket wants a wall lighter than 20, the grey rats want a ground darker than 95. So the lane is three bands:

| Band (screen y) | What it is | Lit value in the composite | Who reads against it |
| --- | --- | --- | --- |
| Upper wall and arches (60..212) | old dark brick, arch rings, the top of the bay infill | 15 to 35 (about 18 above the arches) | nobody stands here; it is the quiet band. Only the bulb is bright in it |
| Lower wall (212..268), the 56 px behind the heads | the palest, plainest blockwork of the room | 38 to 45 unlit, up to 90 in a pool | Carl's jacket (dark on pale); the Hoarder's dark hair; the tops of the Guardian |
| Floor surface (268..292) | dark poured concrete | 21 to 26 unlit, about 60 right under a bulb (the floor is the darkest material and its own pool is kept weak, so it stays under the wall everywhere) | rats, Scatterers, feet, Donut, the Hoarder's legs (light on dark) |

Rules that follow from it:

- **Nothing pale or busy in the lowest 56 px of wall.** A rack keeps its cartons, coats and cloth above head height; its lowest bay is dark crates. The burst bay's hole starts at layout y 252, above Carl's hair (256) and the Guardian (264). The lift shutter's slats are almost flat below layout y 232.
- **Piers** are 48 px in 256 and carry a pale concrete collar in the lowest 38 px, so a hero in front of a pier still has a mid value behind him.
- **Measured on the composites** (sprite masks, actor against the non-actor pixels within 32 px; the art process's advisory mark is 25): Donut +79 to +81, Carl +46 to +53, the Hoarder +55, rats +31 to +43, Scatterers +23 and +31, the Guardian +19. The band means are upper wall 31 to 33, lane 43 to 51, floor 22; in today's captures they are 61 to 67, 62 to 64 and 58 to 64, so the lane is now the brightest band instead of the wall above it. [`value_checks.json`](../evidence/zone4-undercroft-design/value_checks.json) has the numbers.
- **What this plan does not solve:** the rust-red swarm sits at the same value as a mid wall. It separates by hue (rust on grey-green) and by its edge against the dark floor, not by mean value. See section 8.

## 5. Depth layers

| Layer | Content |
| --- | --- |
| Far, the zone's own | The inside of the two open bays: the egg cell behind the burst bay (`warren`), the Hoarder's vault with its heaps, its shaft and the bear (`hoarder`). There is **no parallax strip** in BD-VAULT: every other bay is bricked up, which is the point of the place |
| Backwall | `vault_wall`, the old dark brick, from the ceiling to the floor back line |
| Structure | piers, bay arches and their infill, the lift front, the ceiling of brick jack arches on iron joists, the conduit |
| Mid (props, behind the actors) | racks, burrow mouths, the nest spill, the floor box, the bulbs, the stock banks, and the existing AREA-HOARDER-01 props |
| Actors | unchanged |
| Foreground | `vault_fg_boxes` and `vault_fg_trolley`, on the bottom edge of the view, never above layout y 320 (the walking line is 308), so they never enter the actor band (LR-5) |

## 6. The floor

A poured concrete slab (`vault_floor`, a 16 px tile sheet with the same five rows as the catacomb deck): dark, cold, almost without texture, with day joints every 64 px. A worn yellow aisle line runs 1 to 2 px in front of the walking line: storeroom language, and it marks the lane's front edge without lying under any silhouette. Under the slab's arris the cut shows a strip of concrete and then dark footing brick.

## 7. How the art points at what to do

- **Rats come out of the holes.** `burrow_mouth_a/b` are gnawed through the foot of the infill at the rats' roster positions (room x 576, 640, 704), under the corridor's one lit bulb, each with a pale gnawed rim and a fan of spoil on the floor. They replace the black blob holes.
- **The clutch is the lit thing in the pit.** The burst bay is full of eggs above it, eggs tip down a notch in the wall straight onto the clutch, and the bulb hangs on the player's side of it. The eggs in the wall are in shadow and outlined dark; the clutch on the floor is the only clutch in the light.
- **The post begs to be hit.** The post and the stack stand in front of the lift shutter, the palest and plainest wall of the room; the room's only bulb hangs directly over them in the dark of the lift shaft; a worn keep-clear box (`vault_floor_hazard`) is painted on the floor exactly on the stack's footprint (room x 752..880), with the post at its middle; the header above carries a hazard band. Everything left of it is dark. The blind reader's answer to "what is the player meant to hit?" was "the timber post holding up the roped crates looks made to be knocked out so the load drops".
- **The banks read as platforms.** The warren's two 48 px banks become pallets of boxed stock (`vault_stock_bank`) with a flat lit top line and vertical sides.

## 8. Target frames, squint pairs and an honest reading against S1 to S5

Design composites lit with the kit's light model (`scripts/env_kit_light.py`); the actors are the exported atlases; the HUD panels are copied from an engine capture of the same room.

### `warren`, main fight view (the nest pit, room x 1280..1920)

![warren target, 2x](../evidence/zone4-undercroft-design/zone4_warren_nest_2x.png)

![warren squint pair](../evidence/zone4-undercroft-design/zone4_warren_nest_squint_pair.png)

### `warren`, the rat run (room x 384..1024), a second view for the rats and the holes

![warren rat run, 2x](../evidence/zone4-undercroft-design/zone4_warren_run_2x.png)

![warren rat run squint pair](../evidence/zone4-undercroft-design/zone4_warren_run_squint_pair.png)

### `hoarder`, main fight view (room x 320..960)

![hoarder target, 2x](../evidence/zone4-undercroft-design/zone4_hoarder_lair_2x.png)

![hoarder squint pair](../evidence/zone4-undercroft-design/zone4_hoarder_lair_squint_pair.png)

### Reading

| Standard | `warren` | `hoarder` |
| --- | --- | --- |
| **S1** actors own the frame | **Partly.** In the squint Donut and Carl are the two strongest shapes and the lit wall is third. The rats read (the run view). **The Guardian and the Scatterers do not make the top three in grayscale**: they are rust red at the value of the wall. In colour they are the most saturated things in the frame. The wall above the lane is no longer the bright band | **Yes.** The Hoarder is the strongest shape, Donut second, the lit shutter third; Carl is fourth, small but clear against the shutter |
| **S2** name the room | **Yes**, blind: a fresh agent with the title blacked out called it "a brick-vaulted storage cellar under a shop" and picked The Undercroft, in both warren views | **Yes, with less margin**: "a cellar loading bay beside a collapsed room", The Undercroft, "with less confidence; the gear and the lift pull toward The Goblin Works". The gear it names is the pram wheel of the existing stack sprite and a sheave I have since removed from the lift |
| **S3** one or two lights, real dark | Yes: one bulb per fight view | Yes: the bulb and the pavement light (the blind reader counted three while the fire glow was still drawn; it is gone) |
| **S4** everything rests on, hangs from or is built into something | Yes: bulbs hang on a flex from a conduit clipped under the joists; racks and pallets stand on the slab; holes are in the wall | Yes for the new art. **Open:** the Hoarder is about 100 px tall and the stack's underside is 96 px up, so her head overlaps the beam and the blind reader could not tell whether she is in front of or under it (request R3) |
| **S5** depth, floor of its own | Floor yes. Foreground yes, sparse. Far layer: only the egg cell in the burst bay; the other bays are flat by design | Floor yes. Far layer yes (the lair). **The near heap in the lair is too dark to read as things at 1x**; the bear, the lamp and the shaft carry it |

**What reads worse than I want:**

1. The swarm against this wall, in grayscale (above). A lighter top plane or a rim on the Guardian and Scatterer sprites would fix it; a wall dark enough to fix it would lose Carl's jacket. Not solved here.
2. The burst bay's hole is still made of block-sized steps. An earlier version was called "a flat black, stair-stepped cutout that looks like a missing texture" by the blind reader; it now has a readable back wall, eggs on it, jagged stubs and a mound, but I have not had it re-read.
3. The lair's near heap (above).
4. The bottom 68 px of every frame is the slab's cut and dark footing. The blind reader called it "wasted darkness" and the floor strip "thin". That is framing, not dressing (request R1).
5. The frames are dark: mean luma 32 against 53 to 57 today. That is the design (a storeroom on one bulb), and the lane is now the brightest band, but it has not been judged at `--scale 3` or on a handheld panel.
6. A live rat and a dead one: in the run view the idle rat arches and the dead one lies flat and shows pink, but the blind reader's first read was "all three rats lie flat". That is the sprite's (S6), not the room's.

## 9. The location guide's zone 4 entry: kept, changed, dropped

| Guide | Decision | Why |
| --- | --- | --- |
| "Before": storage vaults under a demolished department store | kept | it is the identity |
| BD-VAULT: ENV-01 brick, low barrel vaults, bricked bays, no parallax | kept, sharpened | the old brick stays as the bones (piers, rings, upper wall: the dark end of the catacomb `brick` ramp); the infill is pale blockwork so a bricked bay reads as bricked; the ceiling is jack arches on iron joists |
| `vault_bricked_bay`, 304 px rhythm | changed | 256 px pitch (48 px pier, 208 px opening) with flat segmental arches: lower and wider than the 304 px round arcade, so it cannot be taken for it. Shipped as `vault_bay_a/b` plus `vault_pier` |
| `vault_rack`, 48x96, floor-anchored | kept | three variants (`a`, `b`, `c`) so a row is not a stamp |
| `burrow_mouth_a/b` in the base course | kept | section 7 |
| `vault_bulb`, caged, ceiling-anchored; two or three bulbs, long unlit stretches, no wall torches | kept | section 3; plus a short and a dead variant and the conduit it hangs from |
| Reuse `wall_cavity`, `alcove_niche`, `ring_crates_b` | dropped | the cavity is the black blob the audit names; the niche is catacomb grammar; the ring crates are another zone's kit. Racks, pallets and cartons do the job |
| Landmark of `warren`: the egg-clutch nest in a burst storage bay | kept | drawn as `vault_bay_burst` |
| Landmark of `hoarder`: the lair mound | **changed** | the mound is a 72 px prop that drops to a 24 px spill when the fight starts, so the room would lose its landmark in the first seconds. The landmark is the lair mouth behind it; the mound sits in the mouth |
| Foreground: crate corners and rack ends at the floor lip; burrow lips | changed | cartons and a shop trolley on the bottom edge. A rack end tall enough to read would cross the actor band |
| (not in the guide) | added | `vault_lift_front`, `vault_floor_hazard`, `vault_stock_bank`, `vault_nest_spill`, `vault_ceiling`, `vault_conduit`, `vault_floor` |

**Palette additions** (the art director's call under the art process; index 0 is darkest):

| Ramp | Colours | Use |
| --- | --- | --- |
| `slate` | `#0b0e12 #12171c #1a2127 #242d33 #303a3e #3e4a4b #4f5c58 #646f66 #7d8778 #9aa08c` | the blockwork, the concrete floor, the shutter, enamel. A cold grey-green that goes blue in the ambient and olive under the bulb |
| `card` | `#2b241f #453a30 #635444 #84725a #a59375 #c4b596` | cardboard, packing, cloth, old paper |
| `bulb` | `#3b3a14 #6a6620 #9d972f #cfc84c #eee98a #fbfad2` | the bulb's glass and the worn hazard paint that matches it |

Everything else is on the existing `floor01-catacomb-v2` ramps. The pieces use 63 colours between them, which is the per-atlas limit: execution should export two atlases (structure, props).

## 10. Hand-off notes for the engine wiring

**Machine-readable:** [`placements.json`](../evidence/zone4-undercroft-design/placements.json) lists every placement of both composites in room coordinates (top-left corner, size, layer), the light data per piece, the light profile and the floor tile rects. The tables below are the same data, grouped. Room y is the room file's own (walking line 580); the floor back line is 560; the ceiling underside is 352.

### Pieces

Sources: `assets/source/props/floor01/zone4_undercroft/<name>.grid.json`. The pivot is in piece pixels. Layers are the kit contract's; "mid" in the brief is `prop`.

| Piece | Canvas | Pivot | Layer | Anchor (LR-1 kind) |
| --- | --- | --- | --- | --- |
| `vault_wall` | 256x216, seamless in x | 0,0 | backwall | free; top at room y 344, tiled across the room |
| `vault_ceiling` | 64x80, seamless in x | 0,0 | structure | ceiling; room y 272..352. Drawn over the ceiling tiles; the underside is flat at 352 on the joists and rises 8 px between them (drawn only) |
| `vault_conduit` | 64x6, seamless in x | 0,0 | structure | ceiling; top at room y 354 |
| `vault_pier`, `vault_pier_worn` | 52x92 | 2,91 | structure | floor; pivot on (pier left face, 559). The impost overhangs 2 px each side |
| `vault_bay_a`, `vault_bay_b` | 244x154 | 18,153 | structure | floor; pivot on (left end of the 208 px opening, 559). Draw after the piers: each ring foot bears 18 px on a pier |
| `vault_bay_burst` | 244x154 | 18,153 | structure | as a bay; the room's landmark |
| `vault_lair_mouth` | 260x165 | 18,164 | structure | as a bay, 224 px opening; the room's landmark; opaque over its opening |
| `vault_lift_front` | 144x208 | 0,207 | structure | floor to ceiling, between two piers |
| `vault_rack_a/b/c` | 48x96 | 0,95 | prop | floor; bottom on the floor back line (559), against bay infill only |
| `vault_stock_bank` | 64x48 | 0,47 | prop | floor; pivot on (solid left edge, 579): its bottom row is the last row above the walking line; exactly a 64x48 solid |
| `burrow_mouth_a/b` | 46x25, 36x25 | 23,18 / 19,18 | prop | wall; pivot on the floor back line. The 7 px below the pivot lie on the floor surface |
| `vault_nest_spill` | 176x16 | 88,4 | prop | floor; pivot on the floor back line under the burst bay's centre |
| `vault_floor_hazard` | 128x24 | 0,0 | prop | floor; top on the floor back line (560), under every actor |
| `vault_bulb`, `vault_bulb_dead` | 18x86 | 9,0 | prop | hang; top at room y 356, on the conduit |
| `vault_bulb_short` | 18x48 | 9,0 | prop | hang; same mount |
| `vault_fg_boxes` | 104x60 | 0,59 | foreground | bottom on the view's bottom edge (room y 651) |
| `vault_fg_trolley` | 88x58 | 87,57 | foreground | the same |
| `vault_floor` (tiles) | 128x80, 8 columns x 5 rows of 16 px | - | collision tiles | `vault_deck_back_1..8`, `vault_deck_front_1..8`, `vault_face_a_1..8`, `vault_face_b_1..8`, `vault_fill_1..8`: the same rows, walking line and colliders as the catacomb deck, one tone, column = `x / 16 mod 8` |

### Light data

| Piece | Light | Offset (piece px) | Colour | Radius | Intensity | Other |
| --- | --- | --- | --- | --- | --- | --- |
| `vault_bulb` | `shade_pool` | 9,124 | `#f2e27c` | 180 | 1.10 | scene; 44 px below the glass on purpose |
| | `floor_pool` | 9,80 | `#f2e27c` | 170 | 0.32 | `project: walk_line`, `project_dy: -8`, `squash_y: 0.30` |
| | `glass` | 9,80 | `#f2e27c` | 36 | 0.35 | glow radius 18, additive 0.34 |
| `vault_bulb_short` | the same three | 9,86 / 9,42 / 9,42 | | | | |
| `vault_lair_mouth` | `pavement_light` | 150,66 | `#9db9ea` | 110 | 1.0 | glow radius 10, additive 0.10 |
| | `pavement_floor` | 132,150 | `#9db9ea` | 120 | 0.30 | `project: walk_line`, `project_dy: -8`, `squash_y: 0.30` |

Zone profile: scene ambient `[0.44, 0.53, 0.68]`; actors ambient `[0.88, 0.92, 0.96]`, light scale 0.5; foreground ambient `[0.46, 0.50, 0.56]`; add `#eee98a` and `#fbfad2` to the bloom's emissive colours; no parallax groups in use. These numbers were tuned in the art-preview model and need a look in the engine's pass.

### `warren` (2048 px)

| What | Room x (left edge unless said) | Notes |
| --- | --- | --- |
| Shell | `vault_wall` every 256 from 0; `vault_ceiling` and `vault_conduit` every 64 | the room's end walls keep their ENV-01 end tiles |
| Piers | 168, 424, 680, 936, 1192, 1448, 1704, 1960 (left faces) | every third one `vault_pier_worn` (424, 1192, 1960) |
| Bays (opening starts at) | 216 `a`, 472 `b`, 728 `a`, 984 `b`, 1240 `a`, **1496 `vault_bay_burst`**, 1752 `b` | 256 px pitch; the burst bay is centred on the clutch (1600) |
| Bulbs (centre) | 144, 640, 1544, 1992 lit; 1100 dead | |
| Racks | 232 `a`, 284 `c`, 480 `b`, 792 `b`, 844 `a`, 1000 `c`, 1052 `a`, 1368 `b`, 1790 `c` | none in the burst bay, none behind the rat holes |
| Burrow mouths (centre) | 574 `a`, 642 `b`, 760 `a` | at the rats' roster x (576, 640, 704; the third sits beside the pier at 680..728) |
| Nest spill (centre) | 1600 | the clutch fixture itself is unchanged |
| Banks | 1280 and 1856, `vault_stock_bank` | replaces the lane-step art of the two sidecar solids |
| Foreground | `vault_fg_boxes` 384 and 1816; `vault_fg_trolley` 936 and 1300 | the edges of the two fight views |
| Unchanged | the grate (room x 1152), the checkpoint, the exit | the grate hangs in front of bay 984..1192 |

### `hoarder` (1056 px)

| What | Room x | Notes |
| --- | --- | --- |
| Shell | as above | the entry pocket (16..190) and the exit pocket (962..1040) are plain `vault_wall` |
| Piers (left faces) | 192, 448 (`worn`), 720, 912 | the entry gate (208) stands in front of the first, the exit door (928) in front of the last |
| Bay | 240 `vault_bay_a` | behind bank A |
| **Lair mouth** | 496 (opening 496..720) | centred on the mound (608) |
| **Lift front** | 768 (768..912) | behind the post (808) and the stack (752..880) |
| Floor box | 752, `vault_floor_hazard` | the stack's footprint |
| Bulb (centre) | 840, `vault_bulb_short` | over the stack, inside the lift shaft |
| Racks | 252 `a`, 392 `b` | |
| Foreground | `vault_fg_trolley` 24, `vault_fg_boxes` 320 | |
| Unchanged | every AREA-HOARDER-01 prop where the game puts it: mound, bank A, post, stack, door, gate, the three dressing heaps | |

### Remove from today's composition, for these two rooms only

- The ground arch bays: `pier_l`, `arch_ring_a/b`, `pier_r`, `arch_threshold`, `arch_chain`, `pier_spill_l/r`.
- Every `torch_wall`, its `torch_pool` decals and its lights. No torch in zone 4.
- The `gallery_far` and `gallery_mid` parallax strips (BD-VAULT has none).
- The brick backwall tiles and the base course (replaced by `vault_wall`, piers and bays).
- The catacomb deck tiles and their `lit`/`mid`/`dim` variants (replaced by `vault_floor`, one tone).
- The black blob holes of the warren (`wall_cavity`), the lane-step art of the two warren banks.

### Must not change

Collision, the lane and the ceiling line, the two warren banks and the grate, bank A and its slide, the post's hit rect, the stack's rects and timings, every lock, spawn, checkpoint and exit rect, the sidecar and room files and their hashes, every golden. Everything above is presentation only: no piece is collidable.

### Requests (not designed around)

- **R1, framing.** The floor surface is a 24 px strip and the bottom 68 px of the view is below the floor in every room. Dressing does not fix that. If the owner wants it fixed it is a camera or lane-height change through the [playability process](../07-agents/playability-process.md).
- **R2, actors in the light.** The composites light actors at 0.5 of a bulb. The engine lights no actor today (audit defect 10). The zone reads without it, but the lift under a bulb is part of why Carl and the Hoarder read at the lift.
- **R3, the stack over her head.** The stack's underside (96 px) is lower than the Hoarder's head. Either raise `hrdq25_stack` by about 16 px (a sim change) or always draw the supported stack behind her and accept the overlap. I recommend the first.
- **R4, the post sprite.** The room now points at the post; the post itself (`hoarder_post_b`) is a dark timber with a rope lashing. A wrap of hazard tape or a paler split on its lane side would finish the job. Not drawn here (existing art).
- **R5, sprites.** A value lift or rim for the Guardian and the Scatterer (section 8, item 1); a clearer difference between a live rat and its corpse (S6).
- **R6, the layout data.** `assets/data/floor01/room_layout_v1.json`: the zone 4 kit list needs the new piece ids; `landmark` becomes `vault_bay_burst` and `vault_lair_mouth`; the `landmark_note` of `hoarder` changes with section 9.

## 11. How the pixels were made

Masonry, concrete and the floor come from small painters in `scripts/author_zone4_undercroft.py` (one flat value per brick or block on a value plan by height). The small pieces the eye lands on (the bulb, the eggs, the bear, the hook, the bay plates) are typed pixel maps in the same file. That is the practice of the ENV-01 kit and of ZONE-DESIGN-A; it is code, not a hand-edited grid, and I say so because the brief asked. What made it "by eye" is the loop: more than a dozen full renders of the lit rooms with the real actors, looked at at 1x, 2x and 3x, and a blind read by a fresh agent, each followed by changes (the burst bay was redrawn three times and lifted above the heads, the floor was darkened twice, the heaps were rebuilt from boxes after they read as a mountain range, the lair's fire and a narrow blind bay were dropped, the lift front and the floor box were added). The committed grids are the editable sources from here on; `--check` proves the script reproduces them.

```text
python3 scripts/author_zone4_undercroft.py --check
python3 scripts/zone4_undercroft_mockups.py --before <a scripts/room_shots.py output directory>
```

## Rights/Provenance

- **Designed and drawn by:** a top-tier Claude agent (art director, this page). **Blind read (S2):** a separate fresh agent, given only three stills with the title blacked out. **Independent art review:** not run. **Execution (export, manifests, wiring):** ZONE4-WIRE, a medium-tier Claude agent (Sonnet) following this page; it drew nothing and changed no piece.
- **Sources of the pixels:** original, authored in `scripts/author_zone4_undercroft.py` on the `floor01-catacomb-v2` ramps plus the three ramps above. Nothing is traced, cropped or resampled from the concept, from the mood references or from any third-party image. The composites reuse this repository's own exported actor, HUD and AREA-HOARDER-01 art.
- **Reference used for identity only:** `assets/concept/floor-01/atlas-v1/05-hoarder-lair.png` (owner-approved concept direction, recorded in its folder's README and manifest).
- **Scope:** fan-concept environment art under the recorded `ART-PUBLICATION-ALL-V1` scope ([rights and release](../04-production/rights-and-release.md)). No lettering, no logos, no brand shapes: the bay plates carry pips, the cartons are blank.
