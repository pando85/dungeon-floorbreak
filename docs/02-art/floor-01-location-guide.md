# Floor 01 location guide: zones, rooms, layout rules and the Juicer arena v2

**Status:** design adopted (orchestrator defaults); **owner art review pending** (the mock-ups); **owner lore review pending** (every "before the dungeon" line and every place name below is a draft). Nothing here is implemented. Work order ENV-GUIDE-01. The execution slices are in [env-rooms-02-workorder.md](../07-agents/env-rooms-02-workorder.md). Evidence: [`docs/evidence/env-guide-01/`](../evidence/env-guide-01/README.md).

**Source of the work (owner feedback, 2026-12-04):**

> "The game has a really good feeling."
> "The art of the scenarios feels weird and random... we have to fix the background but also there are scenarios that are not well defined."
> "The juicer scenario looks cool but we need a bigger one with more interaction with the room."
> "Let's start with those related to the rooms and the art."

**Authorities, in this order:** [antihero tone](../01-design/antihero-tone.md) (mandatory), [art direction](art-direction.md), [ADR-0007](../05-decisions/ADR-0007-rendering-resolution-lighting.md) (640x360 / 640x400, integer scaling, A1 lighting pass, deep floor), the [ENV-01 catacomb kit](floor-01-catacomb-kit.md) (grammar A, B, C; torch spacing; empty apertures), the [area kits plan](../07-agents/floor-01-area-kits-plan.md) and its no-go list, and the existing area specs (act1, heat, fastfood, hoarder, workshop, hazards 01B, rings, camp, trog, gym, polish, BOS and BOS-C). Where this guide and an executed area spec disagree, the area spec wins until a re-layout slice changes it on purpose.

## 1. What is wrong today (diagnosis)

I captured all 20 rooms of `--scene f01_late` under xvfb (the "current" contact sheet in the evidence folder) and read the composer. Findings:

1. **One backdrop everywhere.** `src/camera_lab/layout.rs::compose` builds every room from the same recipe: a ground tier of 304 px arch bays centred in the gaps between platforms, blind upper arcades every 368 px, torches on every pier plus free anchors, and the same `gallery_far` / `gallery_mid` parallax. The `setting` field only sprinkles a few pieces on top. So about 16 of 20 rooms read as the same catacomb corridor: the gym approach, the scrap yard, the troglodyte rooms, the rings and the boss arena included.
2. **Pieces that float or are cut.** The workshop flavour places a pipe run at y 48 from x 560 and drops `pipe_v` at fixed x 700, 1100 and 1450 whether or not a wall, ceiling or floor is there: in `dozer` and `yard` the vertical pipes end in floor collars that hang about 100 px above the floor. The same cause is behind the rest: nothing checks that a piece is anchored or whole.
   - In `dozer`, the blue tile block hangs on the brick with nothing around it.
   - In `ring_split`, half-arches are cut by the room edge.
   - In `act1_chase`, the black hole is `act1_gallery_breach` drawn straight across an arch ring. Its interior is flat black, with no depth.
   - In `mastery`, the dark wall cavities read the same way.
   - In `hazards`, the wall is bare and flat, with slab shelf platforms on it.
3. **Bricks in the arch windows and doubled torches.** ENV-FIX-01 (`fix/env-aperture-mask`, in progress) fixes these two; this guide does not design around them, it only turns them into validator rules (section 4, LR-6 and LR-7).
4. **No room is composed as a place.** There is no landmark, no foreground layer and the floor band is bare deck.
5. **What already works:** `rest_refuge` (the restaurant), `boiler` (the goblin workshop), `act1_guild` (the guild hearth) and `juicer` (the gym). Each has one strong idea of what the place was, its own kit, a light that belongs to it and props that sit on something. This guide gives every other room the same four things.

## 2. Principles

1. **Every room was somewhere before the dungeon.** The dungeon swallowed pieces of an ordinary city's underground: crypts, service tunnels, shops, a gym, a boiler house, a public bathhouse. The joke and the dread come from ordinary, worn places turned hostile, never from glamour (antihero tone).
2. **A zone is a place, a room is a part of that place.** Rooms of one zone share a kit, a palette shift, a light and a backdrop type. Each room adds one landmark of its own.
3. **The catacomb is the glue, not the wallpaper.** ENV-01 brick, arches and torches stay the floor's shared bones (thresholds, transitions, the opening zone and the Ring), but a zone that is not a catacomb shows its own walls.
4. **Everything rests on something.** Floor, wall or ceiling; a hanging piece shows what it hangs from; a pipe ends in a collar.
5. **One landmark, one foreground, a dressed floor.** Every room has exactly one thing a player would name it by, a foreground layer that frames without hiding, and a floor band that is not bare.
6. **Gameplay reads first.** Dressing never covers a tell, an actor, a door or an exit; it never adds collision. A re-layout is presentation only unless its slice says otherwise and re-pins on purpose.
7. **Inside ADR-0007.** 640x360 pixel layers, palette `floor01-catacomb-v2` per atlas, the A1 lighting pass (cold ambient, warm pools, flame-only bloom, haze), parallax factors 0.35 (far) and 0.6 (mid). A palette shift below is a change in which existing ramps dominate and in light data, not new colours; a kit that truly needs a new colour asks through its own spec, as the hazards acid did.

## 3. The route as zones

Run order (`assets/levels/f01_late/manifest.json`): act1_chase, act1_shore, act1_guild, corral, rest_refuge, warren, hoarder, boiler, dozer, yard, hazards, ring_court, ring_split, rest_camp, trog_run, trog_strength, juicer, rest_aftermath, mastery, bos.

### 3.1 Backdrop types

The composer's single "arcade plus gallery parallax" recipe becomes one of eight backdrop types, chosen per room in presentation data (section 4.1). Upper-tier blind arcades exist only in BD-GALLERY and BD-ROTUNDA.

| Id | Name | Backwall | Apertures | Parallax far / mid | Used by |
| --- | --- | --- | --- | --- | --- |
| BD-GALLERY | Ossuary gallery | ENV-01 brick bands | ground arch bays on the ENV-01 304 px grammar; at most one blind upper tier | `gallery_far` / `gallery_mid` (existing) | zone 1 |
| BD-PENS | Stock pen wall | brick, scorched lower bands | low pen openings (no arches), rails in front | none: a solid wall with pen openings onto black | zone 2 |
| BD-INTERIOR | Interior room | the place's own wall skin (tile, panelling, mirrors) over brick | windows and doors only | none; windows open onto a flat cold dark | zones 3, 9 (and the refuge) |
| BD-VAULT | Bricked storage vault | ENV-01 brick, low barrel vaults | bricked-up bays (filled arches), burrow mouths | none; burrow mouths open onto black | zone 4 |
| BD-HALL | Industrial hall | tall brick with iron girders and anchored pipe runs | high square windows, a big doorway | `works_far` (new: a dim boiler-house hall with one furnace glow), mid none | zone 5 (boiler, dozer) |
| BD-YARD | Open scrap pit | no backwall above the scrap line: a rock cavern face | none | `yard_far` (new: scrap mounds and a crane silhouette under a cavern roof), `yard_mid` (new: a near scrap ridge) | zone 5 (yard) |
| BD-TILE | Tiled bath hall | white and green glazed tile over brick, a tide line of grime | drained pool niches and drain mouths | none | zone 6 |
| BD-ROTUNDA | Rotunda tiers | AREA-RINGS-01 ring masonry | the ring's own arcs | `ring_tiers_far` / `ring_tiers_mid` (existing) | zone 7 |

BD-BALLROOM (zone 10) is the existing BOS and BOS-C dressing and keeps its own recipe.

### 3.2 Zone table

Each zone: what the place was (lore, **owner lore review pending**), its kit (reused and new pieces), the palette shift and light, the backdrop and the foreground. "New" pieces are proposals for the kit slices of the work order; none exist yet.

#### Zone 1: The Ossuary Breach (act1_chase, act1_shore, act1_guild)

- **Before:** the lower gallery of a municipal ossuary, the kind of crypt a city builds when its old cemetery is moved: long brick galleries, niche shelves, a caretaker's room by the stair. The dungeon tore in through the gallery wall.
- **Kit:** reuse ENV-01 (brick, arches, torches), ENV-02 (timber sets, barricade, soffits, alcove niche, guild portal), AREA-ACT1-01 (gallery breach, grant box), the refuge kit (guild hearth). New: `oss_niche_row` (a row of empty bone niches in the wall, decal, no remains drawn), `oss_rubble_lip` (foreground rubble at the floor lip), `oss_breach_depth` (a rework of the breach's interior: shoring timbers and a dark falloff to a far lamp instead of flat black; the breach sits in a wall section between bays, never across an arch ring, LR-2).
- **Palette and light:** the base A1 look, the reference for the rest of the floor: warm torch pools on red-brown brick falling into cold blue shadow. Torches on piers only.
- **Backdrop:** BD-GALLERY. **Foreground:** `rubble_a/b` and `oss_rubble_lip` on the floor lip, timber ends at the room edges.

#### Zone 2: The Scorched Pens (corral)

- **Before:** the stalls of an old city stable and carters' yard under the market, later used as storage; the goblins pen their llamas here and the llamas burnt it.
- **Kit:** reuse AREA-HEAT-01 (partition, scorch, pen rails, shelves, ash). New: `pen_post_fg` (a foreground pen post, 16 px wide), `pen_trough` (a stone trough, floor).
- **Palette and light:** soot-darkened lower bands, ash grey floor; light is warmer and lower: two hot ember pools (light data) at floor level instead of a wall-torch rhythm.
- **Backdrop:** BD-PENS. **Foreground:** pen posts and rails, never in front of a llama's rush lane height for more than 16 px.

#### Zone 3: The Wrong Restaurant (rest_refuge)

- **Before:** a 1990s family fast-food restaurant that the dungeon swallowed whole, counter, booths and play corner. Already a place (AREA-FASTFOOD-01).
- **Kit:** reuse AREA-FASTFOOD-01 as executed. New: none.
- **Palette and light:** blue and white tile, cold strip lights (light data) with one warm lamp pair; no torches inside the dining room.
- **Backdrop:** BD-INTERIOR. **Foreground:** booth backs and the counter end. Re-layout only to pass the rules (section 4).

#### Zone 4: The Undercroft (warren, hoarder)

- **Before:** the storage vaults under a demolished department store: bricked bays, iron storage racks, crates of unsold stock, lost-and-found. Rats burrowed into the soft mortar; the Hoarder made a lair of the stock.
- **Kit:** reuse ENV-01 brick and fill, AREA-HOARDER-01 (heaps, banks, stack, lair), `ring_crates_b`, `wall_cavity`, `alcove_niche`. New: `vault_bricked_bay` (a filled arch, decal on the backwall, 304 px rhythm), `vault_rack` (an iron storage rack against the wall, floor-anchored, 48x96), `burrow_mouth_a/b` (rat burrow holes in the base course, replacing the black blobs), `vault_bulb` (a caged ceiling bulb on a cord, ceiling-anchored).
- **Palette and light:** dimmer and colder than zone 1: no wall torches. Light comes from two or three caged bulbs (a weak, slightly green-yellow warm) and long unlit stretches (at least 400 px per screen pair, ENV-01 rule, used hard here).
- **Backdrop:** BD-VAULT. **Foreground:** crate corners and rack ends at the floor lip; burrow lips.

#### Zone 5: The Goblin Works (boiler, dozer, yard)

- **Before:** a district boiler house and its coal yard, with the maintenance tunnel the coal carts used. The goblins turned it into a workshop and a scrap yard. The only zone where pipes and machinery are dense (area kits no-go list).
- **Kit:** reuse the Goblin Workshop kit (boiler, drum, valve, weight rig, chains, scorch), ENV-01 pipe grammar C (pipe runs, elbows, collars, valves), DOZ-02 (gate, lintel, fill), `maint_hatch`. New: `works_girder_h` (an iron girder spanning the hall, wall-to-wall), `works_window_high` (a high square window onto dark), `yard_far` and `yard_mid` (parallax strips), `yard_crane_hook` (the yard landmark: a crane hook on a cable from the cavern roof), `scrap_heap_fg_a/b` (foreground scrap). Replaces: the fixed-x pipe flavour of the composer (every pipe must pass LR-1).
- **Palette and light:** soot and copper: the copper and brass ramps dominate, brick is darker; one big furnace glow (orange, low, wide falloff) per hall, few torches. The yard is the coldest open space of the floor: cold ambient, two work lamps on poles.
- **Backdrop:** BD-HALL (boiler, dozer), BD-YARD (yard). **Foreground:** chain ends from the ceiling, pipe stubs with floor collars, scrap.

#### Zone 6: The Dry Baths (hazards)

- **Before:** a municipal public bathhouse: tiled halls, plunge pools, changing benches. Drained long ago and dry; slime and Rot Stickers nest in the drains and the old pool niches. This is not a sewer (ADR-0007 locks: dry, clean; no sewer or toxic look): the acid is local, in pockets, as AREA-HAZARDS-01B draws it.
- **Kit:** reuse AREA-HAZARDS-01B (acid, splash, corrosion, Rot marks), ENV-01 base course and fill. New: `bath_tile_wall` (glazed tile backwall tileset with a grime tide line), `bath_pool_niche` (a drained plunge pool seen in the wall, the room landmark), `bath_bench` (a tiled changing bench; the existing shelf platforms are dressed as bench tops and tiled ledges instead of bare slabs), `bath_drain_grate` (floor).
- **Palette and light:** pale tile picks up the cold ambient (a blue-green cast), with the acid teal kept only in the pockets. Two cold ceiling lamps, one warm torch at the entry for contrast.
- **Backdrop:** BD-TILE. **Foreground:** a tiled kerb end and drain grates.

#### Zone 7: The Broken Ring (ring_court, ring_split, rest_camp)

- **Before:** a buried round civic hall (a rotunda with tiered benches) and the ring gallery around it. Survivors camp in a dry corner of the outer gallery.
- **Kit:** reuse AREA-RINGS-01 (ring masonry, shutter, arcs, keystone, ledges, camp silhouettes, tiers parallax) and AREA-CAMP-01 (hearth, figures, map table). New: none; the work is layout (no half-arches at the room edge, LR-2).
- **Palette and light:** amber torch rings on pale ring stone; the camp is the warmest light of the zone (its hearth), with cold gallery shadow around it.
- **Backdrop:** BD-ROTUNDA (ring_court, ring_split), BD-GALLERY with the ring tiers in the far layer (rest_camp). **Foreground:** fallen voussoirs, crates.

#### Zone 8: Back of the Gym (trog_run, trog_strength)

- **Before:** the service corridors and the old boxing room behind the strip-mall gym, cut into the catacomb: concrete patches on brick, lockers, a ring bell. The troglodytes claimed it.
- **Kit:** reuse AREA-TROG-01 (fist hole, bell, knuckle marks, crater, threshold, bench stack, mirror shards), the gym kit (dumbbell rack, plate tree, mats, girder, cold fluoro). New: `gymback_locker_row` (a bent locker row, floor-anchored), `gymback_concrete_patch` (a concrete patch on brick, decal).
- **Palette and light:** the brick of the catacomb meets the cold fluorescent of the gym: torches give way to cold tubes towards `trog_strength`. No magenta yet (it belongs to the Juicer's gym).
- **Backdrop:** BD-GALLERY with bricked bays only (trog_run), BD-INTERIOR (trog_strength). **Foreground:** a locker end, mats.

#### Zone 9: The Juicer's Gym (juicer, rest_aftermath)

- **Before:** a cheap 1990s strip-mall gym squatting in the catacomb (AREA-GYM-01, concept: reception, central lane with mirrors, machines and the onward arch).
- **Kit:** reuse the gym kit, the boss rack, strut and ledge atlases, the aftermath kit. New for v2: the `floor01_gym2` kit (section 5.9).
- **Palette and light:** the floor's only magenta accent tube, cold fluoros over warm brick; amber hanging lamps from the concept as light data.
- **Backdrop:** BD-INTERIOR (mirror walls, the reception) with ENV-01 arches only at the threshold and the onward exit. **Foreground:** equipment ends, the turnstile.

#### Zone 10: The Ballroom (mastery, bos)

- **Before:** a buried banquet and dance hall with its cloakroom and service stair (the Tusklings' tuxedos and gowns belong here).
- **Kit:** reuse BOS, BOS-C (`floor01_bosc_kit`) and the CF02 microarena pieces. New: `ball_cloak_rail` (a coat rail, the mastery landmark), `ball_service_door` (floor). The mastery room becomes the cloakroom antechamber of the hall.
- **Palette and light:** brass and candle warm on dark panelling; the floor-end show lighting stays out until the late arena event (no-go list).
- **Backdrop:** BD-BALLROOM (bos), BD-INTERIOR (mastery). **Foreground:** chair and table silhouettes at the floor lip (bos), coat-rail ends (mastery).

### 3.3 Per room

One line of identity, the landmark (exactly one, LR-4), the backdrop and the kit pieces. "(new)" marks a proposed piece.

| # | Room | Identity | Landmark | Backdrop | Kit pieces |
| --- | --- | --- | --- | --- | --- |
| 1 | `act1_chase` | the gallery the machine tears open behind you | `act1_gallery_breach` with `oss_breach_depth` (the torn wall, between bays) | BD-GALLERY | ENV-01, ENV-02 timbers and barricade, `oss_niche_row` (new), `oss_rubble_lip` (new) |
| 2 | `act1_shore` | where the machine wedged in the collapse | the wedged DOZ-01 rig | BD-GALLERY | ENV-01, ENV-02 shore, `oss_rubble_lip` (new) |
| 3 | `act1_guild` | the caretaker's room turned guild door | the hearth and guild portal (one group) | BD-INTERIOR | refuge kit, ENV-02 guild portal, grant box |
| 4 | `corral` | the burnt stalls where the llamas are kept | the timber partition | BD-PENS | heat kit, `pen_post_fg` (new), `pen_trough` (new) |
| 5 | `rest_refuge` | a family restaurant swallowed whole | the counter and canopy | BD-INTERIOR | fastfood kit |
| 6 | `warren` | the rat-gnawed vault of unsold stock | the egg-clutch nest in a burst storage bay | BD-VAULT | `vault_bricked_bay`, `vault_rack`, `burrow_mouth_a/b`, `vault_bulb` (new), crates |
| 7 | `hoarder` | the lost-and-found vault made a lair | the lair mound | BD-VAULT | hoarder kit, `vault_rack`, `vault_bulb` (new) |
| 8 | `boiler` | the boiler house floor | the boiler | BD-HALL | workshop kit, `works_girder_h`, `works_window_high` (new) |
| 9 | `dozer` | the coal-cart tunnel out of the boiler house | the low escape tunnel lintel | BD-HALL (tunnel variant: low soffit, no windows) | DOZ-02, workshop pipes on anchors only, `works_girder_h` (new) |
| 10 | `yard` | the goblins' scrap pit under the cavern roof | `yard_crane_hook` (new) | BD-YARD | `yard_far`, `yard_mid`, `scrap_heap_fg_a/b` (new), the stack, cart and tank solids (the ENEMY-2 follow-up) |
| 11 | `hazards` | the drained bathhouse where the slime nests | `bath_pool_niche` (new) | BD-TILE | hazards 01B kit, `bath_tile_wall`, `bath_bench`, `bath_drain_grate` (new) |
| 12 | `ring_court` | the rotunda floor behind the shutter | the crowned keystone arc | BD-ROTUNDA | rings kit |
| 13 | `ring_split` | the outer ring where the passage forks | `ring_relief_landmark` | BD-ROTUNDA | rings kit, whole arcs only |
| 14 | `rest_camp` | the survivors' corner of the outer gallery | the camp hearth | BD-GALLERY plus ring tiers far | camp kit, rings crates |
| 15 | `trog_run` | the service corridor the troglodytes punched through | `trog_fist_hole` | BD-GALLERY, bricked bays only | trog kit, `gymback_concrete_patch` (new) |
| 16 | `trog_strength` | the old boxing room, the Test of Strength | the bench stack | BD-INTERIOR | trog kit, gym pieces, `gymback_locker_row` (new) |
| 17 | `juicer` | the Juicer's gym | the mirror wall with the flex mural (v2 revision 2, section 5) | BD-INTERIOR | gym kit, `floor01_gym2` kit (section 5.9) |
| 18 | `rest_aftermath` | the wrecked gym's back exit | `aft_mirror_wreck` | BD-INTERIOR | aftermath kit |
| 19 | `mastery` | the ballroom cloakroom | `ball_cloak_rail` (new) | BD-INTERIOR | CF02 pieces, `ball_service_door` (new) |
| 20 | `bos` | the buried ballroom | the drop gate and its housing | BD-BALLROOM | BOS, BOS-C kits |

## 4. Room layout rules (validator contract)

Every rule is written so that a test can check it on the **composed layout** of a room, the JSON that `camera_lab::layout::compose` plus the room dressing produces (the same data the existing ignored `dump_ring_layouts` helper writes), plus the kit contracts' piece rects. The validator is a Rust test over all 20 rooms (work order ENVR-01). It starts in report mode (a baseline file of known violations per room, which may only shrink) and each re-layout slice removes its rooms from the baseline.

### 4.1 Data the rules need

- **Per piece, in the kit contracts** (new optional fields, presentation only): `anchor` one of `floor`, `wall`, `ceiling`, `hang`, `span`, `free`; `structural` (bool: arches, piers, rings, tile blocks, girders); `edge_ok` (bool: pieces allowed to run off the room edge, such as brick fill, soffit runs, floor tiles, parallax).
- **Per room, in a new presentation file `assets/data/floor01/room_layout_v1.json`** (not read by the simulation, so no sim hash moves): `zone`, `backdrop` (section 3.1), `landmark` (a placement id), `foreground_min` (default 1 per 640 px), `edge_continues` (`left`/`right` sides where the place visibly continues past the room edge), and optional `unlit_exempt`. The room JSON files are hashed and are **not** edited for this.

### 4.2 Rules

| Id | Rule | How the validator checks it |
| --- | --- | --- |
| **LR-1 Anchored** | Every `prop` and `structure` placement rests on a support: `floor` pieces have their bottom on the walking line or on a platform top (exact px); `wall` pieces lie fully inside a backwall band and not over an aperture; `ceiling` pieces have their top on the ceiling underside or a soffit bottom; `hang` pieces have a chain, rod or cable piece connecting their top to a ceiling or girder; `span` pieces (girders, pipe runs) end at both ends on a wall, pier or collar; a pipe run ends in a collar, elbow or flange that touches a wall, ceiling or floor (ENV-01 grammar C). `free` is allowed only for backwall decals and parallax | rect arithmetic against the walking line, platform tops, ceiling line and backwall bands of the composed layout; for `hang` and `span`, a connectivity search over touching rects (1 px tolerance) that must reach a support. Fails today: the workshop flavour's pipes in `dozer` and `yard` |
| **LR-2 Whole** | No `structural` piece is cut by the room edge (x < 0 or right > room width) or by a solid it is not designed to meet, unless the piece is `edge_ok` or the room lists that side in `edge_continues` | rect test against `[0, width]` and against solids. Fails today: the half-arches of `ring_split` |
| **LR-3 Arch rhythm** | Arch bays on one tier share one pitch; the bays fit the span between the room's end walls with equal end margins (difference at most 16 px), or the leftover is taken by one declared pier group or the landmark; no bay is narrower than 304 px; at most one blind upper tier, and only for BD-GALLERY and BD-ROTUNDA | collect `arch_ring_*` placements per tier (same y), check pitch equality, margins and tier count against the backdrop type |
| **LR-4 One landmark** | Exactly one placement is the room's landmark; it is at least 64 px tall (96 px in rooms taller than 360 px of walls), lies inside the first or the main fight view, has a light within 160 px or emits one, and is not the landmark of the previous or next room in the run | lookup of `landmark` in `room_layout_v1.json`, rect size, distance to the nearest light emitter, comparison with the neighbours in the manifest order |
| **LR-5 Foreground** | At least `foreground_min` placements on the `foreground` layer per 640 px of room width; no foreground piece covers more than 12 % of a 640x360 view; inside the actor band (walking line minus 64 px up to the walking line) no foreground piece is wider than 24 px; nothing on the foreground layer overlaps a door, exit, hazard telegraph rect or enemy spawn column | count and rect tests against the composed layout and the encounter sidecar's rects |
| **LR-6 Torch spacing** | Pooled torches on one tier are at least 240 px apart; no two torch sprites (pooled or pier) within 48 px of each other; at most 3 torches per 640 px; rooms at least 1280 px wide have an unlit stretch of at least 400 px per 1280 px unless `unlit_exempt`; every torch is on a pier face or a wall bracket (LR-1). ENV-FIX-01's torch rule is the base; this rule adds the per-zone parts | pairwise x distances of `torch_wall` placements per tier, a sweep over the light emitters for the unlit stretch |
| **LR-7 Apertures empty** | Inside every aperture (arch window, door opening, breach, window) no backwall tile or backwall decal pixel is drawn; only parallax or the aperture's own interior shows | rect test of backwall tiles and decals against the aperture rects (the arch window rect from the structure piece); after ENV-FIX-01, also a pixel test: render the backwall and decal layers of the room to a mask with the Python kit renderer and require zero opaque pixels inside each aperture |
| **LR-8 Floor band dressed** | In every 320 px window of the floor band (walking line minus 24 px to the bottom of the deck) at least one floor dressing (threshold, decal, mat, crack, grit, drain, debris, scorch) is placed; no bare run of deck longer than 320 px; the same floor decal is not repeated at a fixed pitch more than 3 times in a row | coverage sweep of floor-band placements along x |
| **LR-9 Zone kit** | A room uses only pieces from its zone's kit list plus the shared base (ENV-01 brick, fill, deck, torches, thresholds); in particular `pipe_*` and `valve_wheel` only in zone 5 and in listed exceptions (the BOS chain weight); magenta light only in zone 9 | piece ids of the composed layout against an allowlist per zone in `room_layout_v1.json` |
| **LR-10 Backdrop type** | The room is composed with its declared backdrop type: parallax strips, aperture kinds and upper tiers match section 3.1 | compare the layout's `parallax_layers` and structure pieces with the type's definition |
| **LR-11 Gameplay clear** | No dressing overlaps a solid, a door, an exit, a hazard telegraph rect or a pickup; no dressing is collidable; the window `COMBAT_STATE` hash equals the headless hash | rect tests against the sidecar; the existing window-versus-headless capture check |
| **LR-12 Same light rules** | Light emitters come from pieces (ENV-01 contract); at most 30 lights per 640x360 view (the COMP-02 uniform array) | count emitters per sliding 640 px view |

**Not a rule but a check for review:** the 1x silhouette read of the landmark against its backdrop at 640x360 (the silhouette gate, for new landmark keys).

## 5. The Juicer arena v2

**Revision 2 (JUI2-DESIGN).** Revision 1 (a 1280 x 600 room) was reviewed by the owner: "In the mockups we have to complete the design art for all the elements. I like the juicer v2 but don't remove the current dumbbell from the left side that can be dropped onto the juicer. Also, make the scenario bigger and with places to jump and hide a bit." Revision 2 keeps JI-1 (the hanging barbell on the left) identical in play and look, makes the room 1600 x 720, adds perches and partial cover (JI-6 to JI-9), each with a counter, and replaces the hatched placeholder blocks with design art (section 5.9, the [art spec](floor-01-gym2-arena-art-spec.md)). The orchestrator's review of revision 2 found the top 260 px of the room an empty dark band; the room now uses its height: an upper tier (JI-10, the running track, with JI-11, the crash mats, its partial hiding spot) that both heroes climb, and real wall and structure up to the roof (section 5.2), so no camera rest view shows void. The review fix of revision 2 (revision 2c) makes the flush rule per hero (no permanent safe spot, solo or 2P), opens the left lane from the first tick so JI-1 plays exactly as today (the locker bank stands on the back plane and the benches are parked on end), and replaces the vent hood with a stack of folded crash mats. The mock-up and the annotated diagram are in [`docs/evidence/jui2-design/`](../evidence/jui2-design/README.md).

Inputs: the [standalone gym concept](floor-01-juicer-gym-standalone-concept.md) (reception, central lane, machines and exit; candidate interactions), [AREA-GYM-01](area-gym-01-spec.md), the [boss design](floor-01-boss-design.md), `src/boss.rs`, `src/boss_scene.rs`, `assets/data/bosses/brute_boss_f01.json`, `src/env_prop.rs` (`FallingMass`, `Shutter`, `Stimulus`), the [camera lab](../03-tech/camera-lab.md) decisions and the [BOS-C wide arena](../01-design/floor-01-bos-c-arena.md), whose wide-room machinery v2 reuses. Jump numbers: Carl's apex 88.54 px (he lands on a surface up to 80 px above his take-off), Donut's apex 114.92 px (DONUT-MOBILITY-01; her base step class is **104 px**: she lands on a surface up to 104 px above her take-off).

### 5.1 The fight in one paragraph

The Juicer gets his whole gym. The heroes walk through the reception (turnstile, desk) into a 1248 px training floor. On the left, the hanging barbell rack over the left crash wall waits for Carl's strut kicks exactly as today. Two benches stand on end against the wall by the mats; a steel locker bank stands against the back wall mid-lane with a small storage gallery above it; two heavy bags hang on a rail in front of the mirror wall and its faded flex mural; a tyre stack sits before the cable tower; at the right a steel catwalk on the tower holds the release plate of a hoisted pallet of plates, and a wall jib above the right crash wall is Donut's high perch. Above the lockers and the gallery an old mezzanine running track hangs from the roof girders, and at its left end somebody dumped a stack of folded crash mats: the upper tier, climbed from the locker top by way of the gallery. The direct fight still works with no device at all (bait the charge into a wall, punish the stun). The room adds options and places to breathe: Carl kicks the strut or kicks a bench down flat into the charge lane; Donut drops the hoisted plates from the catwalk; both heroes hop onto benches, tyres or the locker top when the shockwave comes, or climb to the running track and duck behind the crash mats for a breather. No hiding spot is safe for long: the Juicer breaks low cover with his charge and pound, and once any one hero has been out of his reach for 150 ticks he pounds the post of that hero's perch and shakes everyone off it (the crash mats hold their hero through one such shake and tumble to the floor). Each phase wears the gym down: lockers dent and topple, bags tear off, kicked benches break, tyres scatter, the mirrors crack and fall, and the hoist is winched up again during each phase roar.

### 5.2 Size and geometry (JUI2-Q1)

- **Room:** 1600 x 720 (two and a half screens wide at the 640 rest; 720 tall so the 960 rest frames the lane, the perches and the upper tier). Walking line **628**. Ceiling collider **352** px above the walking line (the underside of the roof girder line at y 276); it was 224, raised for the gallery, the jib and the running track. Tile grid 100 x 45.
- **Above the ceiling line (no void):** the brick wall rises to the roof. From the top: the roof slab (rows 0..1, y 0..32, in no camera rest view), the cornice (y 32..48), the high wall with three louvres (y 72..104), the roof truss spanning wall to wall (y 136..216), the duct hung from the truss (y 228..252, from the left wall to the elbow at x 652, then down into a wall louvre at x 644..692, y 292..324), hanger rods tying the roof girder line (y 266..276) to the truss. The run is broken into bays: steel stanchions over the three pilasters carry the truss (y 216..352), two truss bays are patched (x 544 and 1184), two chains with empty hooks hang from the truss (x 470 and 1004), and three blank sign boards (no lettering) and a second low louvre (x 1336, y 380) sit on the brick. The 960 rest (y 164..704) shows the truss's lower chord, the duct and its louvre, the stanchions, the rods, a chain and the brick; no rest view shows the roof slab or an empty cell (the void check in the evidence README).
- **Bands along x:**

| x | Band | Contents |
| --- | --- | --- |
| 0..32 | left wall | entry arch (ENV-01 threshold) |
| 32..288 | A, reception (protected) | desk, terminal, lockers, turnstile; the regroup spot; no boss move reaches it |
| 288..320 | the gate pier | the arena's existing entry gate (the `gate` block of `brute_boss_f01.json`) in a pier; closed, it is the left crash wall |
| 320..1568 | B, C and D, the training floor (1248 px lane) | B 320..784: JI-1 the hanging barbell and its strut, the benches; C 784..1184: the locker bank and gallery, the bag rail before the mirror wall, the tyres; D 1184..1568: the Juicer's spawn, the catwalk and cable tower, the hoist, the jib |
| 1568..1600 | right wall | the right crash wall with the existing gym exit door (at x 1540, opening on `Boss::released()`) |

- **Arena data (targets for the sim slice):** `left_wall_x` 320, `right_wall_x` 1568, `centre_x` 944, `boss_spawn_x` 1236 facing left; the `gate` block keeps its distances, measured from the new left wall (+288 px; `regroup_ticks` 120 unchanged). Everything else in `brute_boss_f01.json` keeps its value unless a JUI2 row below changes it.
- **Element positions (sim, layout px; heights above the walking line):**

| Element | x | Height (top surface) | Collision |
| --- | --- | --- | --- |
| JI-1 strut | 480..496 | (the rack: underside h 189, pulley h 224 on a low girder over x 320..608) | strut hit box as today |
| JI-1 footprint | 371..451 (centre 411, crash pivot 418) | 0 | `FallingMass` footprint as today |
| JI-4 bench A, bench B | parked on end against the wall at 624..642 and 720..738; kicked flat into the lane at 624..668 and 720..764 | parked: none; flat: 16 | parked: decor, not a surface and not a stopper; flat: stand-on solid (JUI2-Q8: 44 px wide, the gym kit's `gym_bench`) |
| JI-6 locker bank | 800..848 (toppled 800..864) | 64 (toppled 16) | back plane (JUI2-Q25): a one-way top; heroes and the Juicer walk and charge in front of it, it is never a wall |
| JI-8 gallery | 848..944 | 144 | one-way deck, reachable only from the locker top |
| JI-3 bag rail, bags | rail 960..1136 at h 140; bags at 1000 and 1080 | (bags 0..122) | the rail is not a surface; bags as revision 1 |
| JI-7 tyre stack | 1136..1176 | 32 | stand-on solid |
| JI-2 catwalk | 1328..1424 (release plate 1376..1424) | 104 | one-way deck; the cable tower stands under its right end (x 1380) |
| JI-2 footprint | 1437..1517 (centre 1477) | 0 | pallet bottom at h 132, top at h 180 while hung; landed, it is floor decor and not solid (JUI2-Q27) |
| JI-9 jib | 1440..1568 | 208 | one-way deck on the right wall |
| JI-10 running track (the upper tier) | 640..904 | 224 | one-way deck hung on two rods (x 712, 800) and the shared post (x 892..900, from the gallery deck to the roof girder line); its right end lies over the gallery's left half |
| JI-11 crash mats | 644..700 on the track's left end (the cover zone: body centre 648..696) | 224 (a 56 x 40 stack standing on the track) | not solid: a hero whose body centre is in the zone is "behind the mats" |

- **Why this size:** the lane now holds eleven readable elements with gaps of at least one hero width between them, two ground-level cover spots, three perches and the upper tier with its hiding spot; at the 640 rest the camera shows about half of the lane, at the 960 rest three quarters, so the fight scrolls a little at every output size and the perches sit inside the frames (5.3). The extra height carries the gallery, the jib and the running track under a ceiling that still caps every jump from the track, and above the ceiling line it is wall and roof structure, not empty space. **Height check:** the upper tier sits at 224 because a hero on it must stay inside the 640 frame (head at y 352, frame top 340); a tier in the old empty band (224 + 80 = 304 or more) would need a vertical camera follow that pushes the floor out of the 640 frame. The room keeps 720: cutting it to 540 would leave the 960 rest with no vertical room, and the band above the ceiling line is now structure, so it reads as a tall gym hall.

### 5.3 Camera (JUI2-Q2) and charge fairness (JUI2-Q3)

- **Presentation camera:** `auto` (the camera-lab decision, `src/scene_camera.rs`), the Juicer's body box as one more interest, as BOS-C does for the Ball. Rests only on integer scales: **960** at 1920x1080 and 3840x2160, **640** at 1280x800 (Deck), 1280x720 and 2560x1440. Before the gate drops the camera follows the heroes through the reception; once it drops the camera bounds clamp to x 288..1600 (the gate pier, the lane and the right wall). The 640 rest frames y 340..700 and scrolls over the lane (rest positions x 320 to 960 in the mock-up); the 960 rest frames y 164..704 and scrolls between x 288 and 640. Eased transits of 0.6 to 1.2 s as decided. Deck keeps D+C (the fair-fire rule plus the opt-in wider view).
- **Vertical framing (JUI2-Q20):** the walking line stays 72 px above the bottom edge of the 640 frame, so the Juicer's feet, the floor band and every footprint are always in view; a hero on the gallery (head at y 429), on the jib (head at y 380) or on the running track (Carl's head at y 352, Donut's at y 364) is inside the 640 frame without a vertical move. A jump from the jib or the track may leave the 640 frame by up to 64 px for a few ticks (the ceiling at y 276 caps it); the camera does not follow it.
- **No void (JUI2-Q1, JUI2-Q20):** no camera rest view contains an empty cell or the roof slab: the 640 rest (y 340..700) sees brick, the girder-hung tubes, the track, the crash mats and, at x 960, a louvre; the 960 rest (y 164..704) also sees the truss's lower chord, the duct ending in its louvre, the stanchions, a chain and the rods. The mock-up script checks it on the layout (`void_check.txt`).
- **2P:** the separation leash in the lane is 448 px (the BOS-C value for a room wider than 640).
- **Sim fairness frame:** the hashed 640 px scroll camera (`view_x` in `BossCtx`), exactly the BOS-C rule BOSC-AD-SEEN: a charge tell may start only on a tick when the Juicer's body box lies fully inside `view_x`; otherwise he walks in. The window hash equals the headless hash at every output size.
- **Charge run cap (JUI2-Q3):** a charge travels at most **480 px**. A charge that reaches the cap without meeting a wall or a stopper ends in a **skid**: 24 ticks of recovery, punishable, no stun, no crash. A charge into a wall or a stopper (a swinging bag, JI-3, or a kicked bench, JI-4) crashes as today; the locker bank is not a stopper (JUI2-Q25). The tell lengths (40/36/30), speed (300 px/s), ram box (0..72 over the floor) and launch stay. With the 480 px cap, a crash on the left wall (JI-1) needs a charge that starts at x 800 or less; a crash on the right wall (JI-2) one that starts at x 1088 or more.

### 5.4 Room interactions

All gameplay interactions are optional; the fight is complete without them (the concept's rule: direct combat stays a viable route). Every interaction is integer-tick and rule-based (no RNG), its state is mixed into the boss hash (`mix_into`), and every effect on the Juicer goes through his existing reactions (pin, crash stun, damage, poise). No interaction adds a button: they use jump, primary (melee) and the existing kicks and pounce. The Juicer's attack boxes, for reference: the charge ram box 0..72 px over the floor; the pound 30..72 px in front of him, 22 px high; the shockwave (from P2) 10 px high, 120 px reach.

| Id | What | Who uses it | Tell | Counterplay (for the Juicer and for the heroes) | Phase hook |
| --- | --- | --- | --- | --- | --- |
| **JI-1 The hanging barbell (left rack)** | **unchanged in play and look** (owner, revision 2): the existing left rack and strut (the boss rack, strut and pulley art), moved with the wall by +288 px: strut at x 480..496 (3 hits), fall 36 ticks, 4 boss damage, 90-tick pin, 80 px footprint 371..451 at the crash pivot (418) plus facing x 7 | Carl's melee (any hero melee counts, as today) | the strut's three damage states; the falling-plate shadow during the 36-tick fall | it only lands on a Juicer that crashed into the left wall; a hero in the footprint takes the rack's 1 damage and hop (unchanged) | **one use per fight**, no phase hook (as today). The lane to the left wall is open from the first tick (JUI2-Q21). A P3 roar that weakens an unused strut is an open owner question (JUI2-Q-open-1), not adopted |
| **JI-2 Hoist** | a pallet of plates hung on the hoist over the right crash footprint (x 1437..1517); the release plate is on the steel catwalk at x 1376..1424, **104 px** over the floor: standing on the plate for 12 ticks releases it | Donut (her apex reaches 104; Carl's does not, and no surface within his reach lies near the catwalk: the tyres end 152 px away) | the plate's pressed frame, then a 24-tick shadow warning on the footprint (`FallingMass` warning), then an 8-tick fall | **3 boss damage, 60-tick pin**; a hero in the footprint takes 1 damage (the `FallingMass` default) and the warning lets him step out; a Donut on the catwalk is unreachable, so the flush rule applies to her (5.4.2) | **re-hoisted at each phase roar** (cosmetic winch during the 60-tick roar): at most one drop per phase and three per fight. In P3 the crash stun (60) is shorter than rise 16 + dwell 12 + warning 24 + fall 8 = 60, so Donut must already stand on the catwalk when he crashes |
| **JI-3 Heavy bags** | two heavy bags on a ceiling rail at x 1000 and 1080 in front of the mirror wall | any hero: a hit or kick from Carl, a pounce or melee from Donut sets a bag swinging | a 48-tick swing from a fixed lookup table (integer px per tick), visible both ways | a charge whose ram box meets a **swinging** bag stops: a crash with stun = the phase's wall stun minus 30 (60 / 45 / 30), **0 damage**; a still bag is shoved aside and the charge goes on; bags never hurt heroes | from P2, a bag that stops a charge tears off its chain and drops (torn bag on the floor, chain stub on the rail): at most two bag stops after P1 |
| **JI-4 Benches** | two benches **parked on end** against the wall by the mats (x 624 and 720, 18 x 44 decor): not surfaces and not stoppers, so the lane is open from the first tick | Carl's push kick on a parked bench knocks it **flat into the lane** at its spot (a 44 x 16 solid heroes can stand on); a further push kick slides a flat bench 64 px (8 px per tick for 8 ticks, stops at any solid); Donut cannot move it | the fall and the slide (with its dust puff) are visible; a flat bench in the charge lane is plain to see | **the room's charge stopper (with the swinging bags):** a charge that meets a flat bench stops (the JI-3 crash, 0 damage) and the bench breaks (one use each); a hero on a flat bench is above the shockwave (16 > 10) but inside the pound (22) and the charge | from P2 a flat bench is a shockwave refuge; its breaking costs the team that refuge |
| **JI-5 Mirror wall** (cosmetic) | the mirror bays of the lane (x 512, 944, 1040, 1200) | the Juicer | none needed | none: no gameplay effect, no glass damage (the concept's rule) | P1 intact, P2 cracked (the existing `mirror_crack` VFX lands on the glass), P3 shattered with glass on the floor band: the room shows the phase |
| **JI-6 Locker bank** (new) | a steel locker bank, 48 x 64, at x 800..848, standing against the back wall on the **back plane** (JUI2-Q25): a one-way top at 64, never a wall | anyone stands on its top (64: both heroes jump onto it from the floor); it is the first step of the upper-tier chain | its states read at 1x: intact, dented, toppled | **a low perch, not a wall:** the Juicer walks and charges in front of it, so it never stops a charge and never blocks the shockwave (there is no "behind the bank"). A hero on its top is above the pound (22) and the shockwave (10) but **inside the charge's ram box**: the box reaches 72 and his feet stand at 64, so a charge passing under him hits him as it hits a hero on the floor (damage and launch). **Counter:** the top (64) is unreachable for targeting, so the per-hero flush applies (5.4.2) with the bank itself as the flush post; each flush pound at the bank advances it one state (ordinary pounds pass in front of it); the second topples it into a 64 x 16 wreck (x 800..864) with a one-way top at 16 | none extra |
| **JI-7 Tyre stack** (new) | a stack of gym tyres, 40 x 32, at x 1136..1176 | both heroes step on it (32) | the stack and its scattered state | **low cover:** a hero on the tyres is above the pound (22) and the shockwave (10) but inside the charge's ram box; **counter:** a charge scatters the stack (a 16 px floor pile, no stop, the charge goes on) and a hero on it takes the charge hit as on the floor. It stays reachable for targeting (32, JUI2-Q19). Kept 152 px from the catwalk so Carl cannot use it to reach the plate | none |
| **JI-8 Storage gallery** (new) | a steel gallery deck, 96 px wide, at x 848..944, 144 px up, on wall brackets above the lockers | both heroes, only from the locker top (64 to 144: Carl's +80, Donut's +80 within 104) | the deck and its railing | **a perch, not a refuge:** out of every attack's reach, so the flush rule applies (5.4.2) with the flush post at x 896 (the gallery's bracket post); **counter:** once the lockers topple nobody can climb to it any more (144 from the floor is above both apexes), and heroes already on it stay until shaken off | none |
| **JI-9 Wall jib** (new) | a steel jib on the right wall, 128 px wide, x 1440..1568, top 208 px up, with a trolley hook | Donut only, from the catwalk (104 to 208: +104, her base step) | the jib beam | **a perch:** out of every attack's reach; a jump from it hits the ceiling (208 + 115 + her body is above 352); flush post at the wall post (x 1560); **counter:** the flush shakes her off onto the hoist footprint side of the lane, so she lands in front of the Juicer | none |
| **JI-10 Running track** (new, the upper tier) | an old mezzanine running track, a one-way deck 264 px wide at x 640..904, **224 px** up, hung on two rods (x 712, 800) from the roof girder line, its right end bolted to the shared post (x 892..900) that rises from the gallery deck to the girder line; its right end lies over the gallery | both heroes, only from the gallery (144 to 224: Carl's +80 at his limit, Donut's +80 within 104), so the chain is floor, locker top 64, gallery 144, track 224 | the deck, its handrail and the red rubber lane | **a perch, not a refuge:** out of every attack's reach; a jump from it hits the ceiling at 352 (224 + 88.5 + Carl's body is above it); the per-hero flush applies (5.4.2) with the **gallery's flush post (x 896)**: the track hangs on that post, so one pound there shakes off every hero on the gallery and on the track (a hero behind the crash mats holds once, JI-11). **Counter:** once the lockers topple nobody can climb to the gallery, so nobody new reaches the track either | none |
| **JI-11 Crash mats** (new, the upper tier's hiding spot) | a stack of three folded gym crash mats, 56 x 40, dumped on the track's left end (x 644..700); a hero whose body centre is at x 648..696 on the track is "behind the mats", ducked down with his head and shoulders showing over the stack | both heroes, from the track | the stacked and fallen states read at 1x; the hero stays visible over the stack (partial cover) | **partial, one-shot cover:** a hero behind the mats is unreachable like anyone on the track; **counter:** he **holds through one flush**, which tumbles the mats off the track to the floor below (state `fallen`, floor decor, not solid, no re-arm) and resets his counter; the next flush (150 ticks later) shakes him off as usual. So the mats buy about 300 ticks at most, once per fight. With the mats fallen the track end is plain track for every rule | none; the AI never uses it |

**Damage budget:** unchanged. With every device used the room deals 4 + 3 x 3 = 13 of the Juicer's 36 HP (36 %); bags, benches, lockers, tyres, perches, the track and the mats deal none. The fight stays a melee fight with environmental punctuation.

#### 5.4.1 Jump routes (real jump numbers)

| Route | Height step | Carl (apex 88.54, step +80) | Donut (apex 114.92, base step 104) |
| --- | --- | --- | --- |
| floor to a kicked (flat) bench | 16 | yes | yes |
| floor to tyres | 32 | yes | yes |
| floor to locker top | 64 | yes | yes |
| locker top to gallery | +80 (to 144) | yes (at his limit) | yes |
| gallery to running track (the upper tier) | +80 (to 224) | yes (at his limit) | yes |
| track to behind the crash mats | 0 (the mats stand on the track) | yes | yes |
| floor to catwalk | 104 | no | yes (her base step) |
| catwalk to jib | +104 (to 208) | no | yes (her base step) |
| floor to gallery, floor to jib, tyres to catwalk, locker top to track | 144, 208, 72 over 152 px, 160 | no | no (the gallery only from the lockers, the track only from the gallery, the jib only from the catwalk) |
| parked bench, landed pallet, fallen mats | none (decor, not surfaces) | no step | no step |

The upper tier is a chain both heroes climb (floor, 64, 144, 224: every step at most Carl's 80 from a standing surface); Donut keeps her own shortcuts (floor to catwalk 104, catwalk to jib 208, both at her 104 base step and above Carl's apex), and the catwalk and jib stay hers: the landed pallet is non-solid decor (JUI2-Q27), so Carl never gains a step toward the catwalk. **Playtest fallback (JUI2-Q26):** if Carl's +80 steps prove unreliable in play, the chain drops to +72 steps (gallery 136, track 208) with the same x layout.

#### 5.4.2 Reachability and the flush rule (JUI2-Q18, JUI2-Q19)

- **Reachability:** for targeting, a hero counts as reachable when he stands on the floor or on a surface no more than **32 px** up (a flat bench, the tyres, the toppled lockers). Heroes on the locker top, the gallery, the running track (behind the crash mats or not), the catwalk or the jib are unreachable. The locker bank stands on the back plane, so there is no "behind the bank". The parked benches, the landed pallet and the fallen mats are not surfaces. This replaces revision 1's "unreachable heroes: walk to centre and growl".
- **Per-hero counter (round 2):** every hero has his own **unreachable counter**. It advances by one on each tick that the hero is alive and unreachable, and it resets to 0 on any tick that he is reachable. While no hero is reachable the Juicer walks toward the flush post of the nearest one; while one hero is reachable the Juicer fights him as usual, and the other hero's counter keeps running. So a human cannot camp a perch in solo (the AI hero on the floor does not stop his counter) or in 2P.
- **Flush:** when a hero's counter reaches **150**, the Juicer finishes his current move (attack, stun, pin or roar), walks to the flush post of the structure that holds that hero and does a normal pound there (its usual tell, so the heroes see it coming). Every hero on that structure is shaken off (hop 140, 0 damage) and their counters reset; the locker bank advances one state when it is the post. If two counters are due on the same tick, the higher counter goes first, then the hero nearest to the Juicer, then Carl. Flush posts: the locker bank (x 800..848, either face), the gallery post (x 896, shared by the gallery and the running track, so one pound there clears both), the catwalk leg (x 1328), the jib wall post (x 1560). A Donut standing on the release plate with a drop in progress (dwell, warning or fall) is not flushed until the drop ends; her counter keeps running and the flush follows the drop.
- **The crash mats (JI-11):** a hero behind the stacked mats is not shaken off by a flush of the gallery post; the mats tumble to the floor instead and his counter resets to 0. That one extra flush counts against the same per-hero counter, so his next flush comes 150 ticks later and shakes him off. Once fallen, the mats give no cover.

### 5.5 The AI companion (JUI2-Q9)

The solo milestones M1 to M3 must still pass with no device used (regression gate). On top of that, the companion follows plain rules (no RNG; each rule is a predicate on the boss and hero state of this tick):

- **Avoid, always:** the JI-1 and JI-2 footprints during their warning and fall (fed to the follow layer as hazard rows, the way the Dozer's lead zone is) and the charge lane as today (jump with a lead of 18). There is no cover rule for the locker bank: it stands on the back plane and blocks nothing.
- **Shockwave refuge:** when a shockwave tell starts and a flat (kicked) bench, the tyre stack or the toppled lockers lie within 48 px of the AI hero, it steps onto that surface; otherwise it jumps the wave as today.
- **JI-2, used by an AI Donut:** when the Juicer is in a crash stun or pin with his body inside the hoist footprint, at least 48 ticks of it left, and the hoist hoisted, an AI Donut within 160 px of the catwalk climbs and stands on the plate. In P3 she pre-positions on the catwalk when the Juicer tells a charge toward the right wall. She leaves the catwalk once the drop has landed, or at once when that charge ends without a crash inside the hoist footprint, so her counter normally never reaches 150; if it does, she is flushed like any hero.
- **JI-3, used by either AI hero:** when the Juicer tells a charge toward the human hero and a bag hangs between them within 96 px of the AI hero, and the AI hero can reach the bag before the charge commits, it strikes the bag.
- **Never used by the AI:** JI-1 (the strut; three hits on a moving target are left to the human, as today), JI-4 kicks, and the high perches: **the AI never climbs** the locker top, the gallery, the running track, the crash mats or the jib, and AI Donut stands on the catwalk only under the JI-2 rule. The flush counters are per hero, so a human on a perch is flushed while the AI fights on the floor.
- **2P:** no AI; both humans keep a purposeful job (Carl the strut, the bags and the benches; Donut the catwalk, the jib and the bags). Each human has his own flush counter.

### 5.6 Determinism

All new state (bag swing tick, bench state and x, hoist state, strut state, locker state, tyre state, mats state, the per-hero unreachable counters, mirror phase) is integer, advanced only on the fixed tick and mixed into the boss state hash. Reachability is a pure predicate on hero positions and the surface states; "behind the mats" is a pure predicate on the hero's position on the track and the mats state; the flush order (higher counter, then nearest, then Carl) is a total order, so no tie is left to iteration order. The bag swing is a fixed table, the bench fall and slide fixed steps, the hoist a `FallingMass` with the 24-tick warning. Presentation (winch, glass, debris, dust, the gym2 state art) reads the state and never feeds it. The hashed fairness frame is the 640 scroll camera, so the window hash equals the headless hash at every output size (5.3).

### 5.7 Living-horizon check

Revision 2 still fits [the horizon](../01-design/character-progression-horizon.md): the Juicer is step 6, the cooperative climax; no new button; Carl strikes and kicks and never grabs; Donut uses only her pre-biscuit feline mobility (the DONUT-MOBILITY-01 apex, which is what makes the catwalk and the jib hers) and physical presses, no magic; there is no inventory (ADR-0010). The perches and cover are terrain-combat interactions of the kind the horizon describes (the room as a tool for both heroes, each with a different reach), and the flush rule keeps them from turning into safe camping. Nothing here is approval to implement anything else from the horizon.

### 5.8 What stays apart from the Ball of Swine

No rings, no pig emblems, no audience stands, no floor-wide neon, no drop gate device (the gate is the entry gate only). The Juicer's room is a gym: mirrors, mats, iron, lockers, tyres and cold fluoros with one magenta tube.

### 5.9 Art (design art delivered with revision 2)

Every element now has design art; the [art spec](floor-01-gym2-arena-art-spec.md) lists the pieces, their states, sizes, surface rows, acceptance targets and difficulty routes.

- **Reused, not redrawn:** the gym kit (desk, turnstile, lockers of the reception, mirror bays, dumbbell rack, plate tree, bench, cable tower, mats, girder, fluoros, exit door, pilasters), the opening and ENV-01 kits (brick, deck, torches, thresholds), the boss rack, strut, pulley and ledge atlases (JI-1 and the release plate), the entry gate art, the aftermath heavy bag frames (the bags), the existing `mirror_crack` VFX.
- **New, in the `floor01_gym2` kit** (sources `assets/source/props/floor01/gym2_*.grid.json` and `.ase`, script `scripts/author_gym2.py`, palette `floor01-catacomb-v2`): `gym2_catwalk`, `gym2_gallery`, `gym2_jib`, `gym2_bag_rail`, `gym2_hanger_rod`, `gym2_locker_bank` (intact, dented, toppled), `gym2_tyre_stack` and `gym2_tyres_scattered`, `gym2_pallet_hung` and `gym2_pallet_landed`, `gym2_bench_upended` (parked) and `gym2_bench_broken`, `gym2_bench_dust_0..2`, `gym2_bag_torn` and `gym2_bag_chain_stub`, `gym2_glass_floor`, `gym2_mirror_cracked`, `gym2_mirror_shattered`, `gym2_flex_mural` (an anonymous faded flexing figure painted on brick: blank face, no likeness, no lettering, no real person); for the upper tier (atlas `gym2_upper`): `gym2_track`, `gym2_post`, `gym2_mat_stack` and `gym2_mats_fallen`, `gym2_roof_truss` and `gym2_roof_truss_patched`, `gym2_stanchion`, `gym2_hang_chain`, `gym2_duct_run`, `gym2_duct_elbow`, `gym2_duct_drop`, `gym2_wall_louvre` and `gym2_sign_blank` (backwall decals; the sign is a blank board, no lettering). Above the old ceiling line the room is brick, the cornice, the louvres, the truss bays and the duct up to the roof slab, so no camera rest view shows void.
- **Routes (scored in the art spec):** the mural and the hoist set are difficulty 3, **route B plus the silhouette gate**; the catwalk and the lockers 2 to 3, route B plus a gate; the gallery and the mirror states 2; the running track and the crash mats 2, route B plus a gate; the truss (plain and patched), the stanchion, the chain, the duct pieces, the post, the louvre and the sign 1, route C; the small state pieces 1, route C.

### 5.10 Adopted defaults (data, with question ids)

Every value lives in `brute_boss_f01.json` (a new `gym_v2` block) or the room file, so the owner can change it after play. Game feel stays the owner's call. Revision 2 changes Q1, Q2, Q8, Q9 and Q12 and adds Q14 to Q22; the upper-tier fix (revision 2b) changes Q1, Q9, Q18, Q19 and Q20 and adds Q23 and Q24; the review fix (revision 2c) changes Q4, Q8, Q9, Q14, Q18, Q19, Q21, Q22 and Q24, adds Q25 to Q27 and lists JUI2-Q-open-1 for the owner.

| Id | Question | Adopted default | Alternative kept in mind |
| --- | --- | --- | --- |
| JUI2-Q1 | How big | **1600 x 720** room (revision 2, owner: "make the scenario bigger"); 256 px reception, 1248 px training floor, walking line 628, ceiling 352; the height is used: an upper tier at 224 (JUI2-Q23) and wall and roof structure above the ceiling line, never void | revision 1's 1280 x 600; a 1600 x 540 room (rejected: the 960 rest needs 540 of headroom and the upper tier would not fit) |
| JUI2-Q2 | Camera | `auto`, rests 960 / 640 only, bounds clamp to x 288..1600 after the gate; fairness frame = the hashed 640 scroll camera (BOSC-AD-SEEN); 2P leash 448 | a locked 960 view where available |
| JUI2-Q3 | Long charges | run cap 480 px, then a 24-tick skid (no stun) | charge to the wall always |
| JUI2-Q4 | JI-1 | **unchanged numbers, look and play** (owner: keep the dumbbell on the left), moved with the wall; the lane to the left wall is open from the first tick; no P3 hook | a P3 roar that weakens an unused strut (new behaviour: JUI2-Q-open-1, not adopted) |
| JUI2-Q5 | JI-2 numbers | dwell 12, warning 24, fall 8, 3 damage, 60-tick pin, hero damage 1 | 4 damage and 90 pin once per fight |
| JUI2-Q6 | JI-2 re-arm | re-hoisted during each phase roar, one drop per phase | one drop per fight |
| JUI2-Q7 | JI-3 | 2 bags at x 1000 and 1080, 48-tick swing, stop stun = wall stun minus 30, 0 damage, torn from P2 on a stop | 3 bags |
| JUI2-Q8 | JI-4 | 2 benches **parked on end** against the wall at x 624 and 720 (decor, not surfaces, not stoppers); Carl's push kick knocks one flat into the lane (**44** x 16, the gym kit's bench), a further kick slides it 64 px; a flat bench stops one charge and breaks; shockwave refuge from P2 | benches flat in the lane from the start (rejected: a bench between the Juicer and the left wall would stop the charge and change JI-1) |
| JUI2-Q9 | AI use | AI uses JI-2 (Donut) and JI-3 (either), steps onto a low surface (a flat bench, the tyres, the toppled lockers) against the shockwave; never climbs, never JI-1, JI-4 kicks, the high perches, the running track or the crash mats; AI Donut leaves the catwalk after the drop or a charge that missed the footprint; avoids footprints | the AI uses no device |
| JUI2-Q10 | Mirrors | cosmetic only, phase readout | glass shards as a floor hazard (rejected: unfair) |
| JUI2-Q11 | Reception | protected: the Juicer never enters x < 320 (the gate pier is a wall once closed) | none |
| JUI2-Q12 | The mural | an anonymous faded flex mural, blank face, no likeness and no text; design art delivered (owner art review pending) | no mural; mirrors only |
| JUI2-Q13 | v1 room | the 640 room stays as the `--juicer-v1` QA flag for one release (its goldens keep running); v2 is on by default | remove v1 at once |
| JUI2-Q14 | JI-6 lockers | a 48 x 64 bank at x 800 on the back plane (JUI2-Q25): a one-way top at 64, never a charge stopper or a wave block; a perch above pound and wave, inside the ram box; flushed at the bank, intact, dented, toppled (64 x 16, one-way top 16): one state per flush pound | a solid bank that stops the charge (revision 2b; rejected: it closed the left lane and changed JI-1) |
| JUI2-Q15 | JI-8 gallery | a 96 px deck at h 144 over x 848..944, reachable only from the locker top; closed to new climbers once the lockers topple | a ladder |
| JUI2-Q16 | JI-7 tyres | a 40 x 32 stack at x 1136, above pound and shockwave, scattered by a charge (no stop), 152 px from the catwalk | two stacks |
| JUI2-Q17 | JI-9 jib | a 128 px jib at h 208 over x 1440..1568, Donut only from the catwalk; the ceiling caps her jump from it | no jib |
| JUI2-Q18 | Flush | **per hero:** each hero's unreachable counter runs while he is alive and unreachable and resets when he is reachable; at **150** the Juicer pounds the flush post of that hero's structure (normal tell); every hero on it is shaken off (hop 140, 0 damage) and their counters reset; the locker bank advances one state; the gallery post serves the gallery and the track; order when two are due: higher counter, then nearest, then Carl; the crash mats hold their hero through one flush (counted on the same counter); not during a JI-2 drop in progress | a shared "no hero reachable" counter (revision 2b; rejected: a human camping beside a floor-bound AI was never flushed); 90 ticks; a ranged throw |
| JUI2-Q19 | Reachability | surfaces up to 32 px (a flat bench, the tyres, the toppled lockers) count as floor for targeting; higher surfaces (the locker top, the track and the mats included) are unreachable; there is no far side of the bank; the parked benches, the landed pallet and the fallen mats are not surfaces | 22 px (the pound height) |
| JUI2-Q20 | Vertical framing | the walking line 72 px above the bottom of the 640 frame; a hero on the track is inside the 640 frame (Carl's head at y 352, the frame top at 340); no vertical follow for jumps from the jib or the track; no camera rest view contains void (the mock-up's void check) | vertical follow on the perches |
| JUI2-Q21 | The left lane | **open from the first tick:** the locker bank stands on the back plane and the benches are parked on end, so a leftward charge reaches the left wall and JI-1 plays exactly as today; the charge-stop role is held by kicked benches (JI-4) and swinging bags (JI-3) | the lane opens once a solid bank topples (revision 2b; rejected: JI-1 came late) |
| JUI2-Q22 | Cover per phase | no re-arm: toppled lockers, scattered tyres, broken benches and the fallen crash mats stay so for the fight; perches stay | the roar re-stacks the tyres |
| JUI2-Q23 | JI-10 upper tier | a 264 px one-way running track at h 224 over x 640..904, hung on rods from the roof girder line and on the gallery's post; both heroes climb it from the gallery (+80); flushed at the gallery post (x 896); closed to new climbers once the lockers topple | a girder walkway at h 288 (rejected: out of the 640 frame and out of Carl's reach) |
| JUI2-Q24 | JI-11 crash mats | a 56 x 40 stack of folded crash mats on the track's left end (x 644..700); a hero behind them (body centre 648..696) holds through one flush, which tumbles the mats to the floor (fallen, decor, no re-arm) and resets his counter; the next flush shakes him off | the vent hood of revision 2b (rejected: a hero in a duct mouth read like a sentry box); mats that are never flushed (rejected: safe camping) |
| JUI2-Q25 | Locker back plane | the bank stands on the back plane: a one-way top, never a wall; the Juicer walks and charges in front of it; a charge's ram box (0..72) hits a hero standing on the 64 top (8 px overlap) as on the floor; the pound (22) and the wave (10) do not reach him | the ram box ignores a hero on the top (rejected: a perch safe from every attack between flushes) |
| JUI2-Q26 | Step classes | Carl +80 (apex 88.54), Donut base step 104 (apex 114.92); the upper tier is 0, 64, 144, 224; **playtest fallback:** if Carl's +80 steps prove unreliable, every chain step drops to +72 (gallery 136, track 208) | +80 only |
| JUI2-Q27 | Landed pallet | floor decor, non-solid: no step for Carl toward the catwalk | a solid pile at most 16 px tall |

**Open for the owner (game feel):** whether the room's devices and perches make the Juicer feel too easy, too busy or too long; whether the 150-tick per-hero flush is patient enough; whether the crash mats' extra flush (JUI2-Q24) is too generous; whether a hero on the locker top should be hit by a passing charge (JUI2-Q25); the clear-time band once humans have played it.

**JUI2-Q-open-1 (owner question, not adopted):** should the P3 roar shake an unused JI-1 strut down by one damage state (at least 1 hit left), so the last phase offers the barbell cheaper? It is new behaviour; JI-1 plays exactly as today until the owner decides.

## 6. Mock-ups

Three stills in the evidence folder, each labelled "mock-up, not production art": the entry catacomb (zone 1, `act1_chase` re-laid), one mid-floor zone (zone 6, `hazards` as the Dry Baths) and the Juicer arena v2 at the 960 rest. They are composited with Pillow from the exported, existing kit atlases; any proposed new piece is a flat, hatched block with its name on it. Next to them, `current_contact_sheet.png` shows the 20 rooms as they render today. See the evidence [README](../evidence/env-guide-01/README.md). The Juicer still there is revision 1 and is **superseded** by the revision 2 mock-up in [`docs/evidence/jui2-design/`](../evidence/jui2-design/README.md): the 1600 x 720 room composed from real kit art (no hatched blocks) with its upper tier and no void in any camera rest view, per-view stills at the 640 and 960 rests, a P3 state still and the annotated diagram of jump routes, cover and counters, attack lanes and footprints.
