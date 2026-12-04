# Floor 01 location guide: zones, rooms, layout rules and the Juicer arena v2

**Status:** design adopted (orchestrator defaults); **owner art review pending** (the mock-ups); **owner lore review pending** (every "before the dungeon" line and every place name below is a draft). The room layout validator of section 4 is implemented in report mode (ENVR-01, [`docs/evidence/envr-01/`](../evidence/envr-01/README.md)); nothing else here is implemented. Work order ENV-GUIDE-01. The execution slices are in [env-rooms-02-workorder.md](../07-agents/env-rooms-02-workorder.md). Evidence: [`docs/evidence/env-guide-01/`](../evidence/env-guide-01/README.md).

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
- **Kit:** reuse the gym kit, the boss rack, strut and ledge atlases, the aftermath kit. New for v2: section 5.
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
| 17 | `juicer` | the Juicer's gym | the mirror wall with the flex mural (v2, section 5) | BD-INTERIOR | gym kit, v2 pieces (section 5.9) |
| 18 | `rest_aftermath` | the wrecked gym's back exit | `aft_mirror_wreck` | BD-INTERIOR | aftermath kit |
| 19 | `mastery` | the ballroom cloakroom | `ball_cloak_rail` (new) | BD-INTERIOR | CF02 pieces, `ball_service_door` (new) |
| 20 | `bos` | the buried ballroom | the drop gate and its housing | BD-BALLROOM | BOS, BOS-C kits |

## 4. Room layout rules (validator contract)

Every rule is written so that a test can check it on the **composed layout** of a room, the JSON that `camera_lab::layout::compose` plus the room dressing produces (the same data the existing ignored `dump_ring_layouts` helper writes), plus the kit contracts' piece rects. The validator is a Rust test over all 20 rooms (work order ENVR-01). It starts in report mode (a baseline file of known violations per room, which may only shrink) and each re-layout slice removes its rooms from the baseline.

### 4.1 Data the rules need

- **Per piece, in the kit contracts** (new optional fields, presentation only; ENVR-01 filled them for every piece): the support kind, one of `floor`, `wall`, `ceiling`, `hang`, `span`, `free`, stored as **`anchor_kind`** (every contract piece already has an `anchor` field, the `[x, y]` pivot inside the piece, so the guide's `anchor` could not keep its name: ENVR-AD1); `structural` (bool: arches, piers, rings, tile blocks, girders); `edge_ok` (bool: pieces allowed to run off the room edge, such as brick fill, soffit runs, floor tiles, parallax).
- **Per room, in a new presentation file `assets/data/floor01/room_layout_v1.json`** (not read by the simulation, so no sim hash moves): `zone`, `backdrop` (section 3.1), `landmark` (the piece id of the landmark placement, null while the landmark is not a kit piece), `foreground_min` (default 1 per 640 px), `edge_continues` (`left`/`right` sides where the place visibly continues past the room edge), and optional `unlit_exempt`. The room JSON files are hashed and are **not** edited for this.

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
| **LR-12 Same light rules** | Light emitters come from pieces (ENV-01 contract); at most `MAX_LIGHTS` (`src/lighting.rs`, the size of the lighting pass's uniform array, 64 today) lights per 640x360 view; the stricter static budget is LR-6's cap of 24 (ENVR-AD2). Read the constant, not a copy of its value | count emitters per sliding 640 px view |

**Not a rule but a check for review:** the 1x silhouette read of the landmark against its backdrop at 640x360 (the silhouette gate, for new landmark keys).

## 5. The Juicer arena v2

Inputs: the [standalone gym concept](floor-01-juicer-gym-standalone-concept.md) (reception, central lane, machines and exit; candidate interactions), [AREA-GYM-01](area-gym-01-spec.md), the [boss design](floor-01-boss-design.md), `src/boss.rs`, `src/boss_scene.rs`, `assets/data/bosses/brute_boss_f01.json`, `src/env_prop.rs` (`FallingMass`, `Shutter`, `Stimulus`), the [camera lab](../03-tech/camera-lab.md) decisions and the [BOS-C wide arena](../01-design/floor-01-bos-c-arena.md), whose wide-room machinery v2 reuses.

### 5.1 The fight in one paragraph

The Juicer gets his whole gym. The heroes walk through the reception (turnstile, desk) into a 960 px training floor: a mirror wall with a faded flex mural, two benches on the mats, a plate tree by the left crash wall, two heavy bags on a rail in the middle, and at the right a cable tower with a steel catwalk where a pallet of plates hangs on the hoist. The direct fight still works with no device at all (bait the charge into a wall, punish the stun). The room adds options: Carl kicks the rotten strut of the plate tree or kicks a bag or a bench into the charge lane; Donut jumps to the catwalk and drops the hoisted plates. Each phase wears the gym down: bags tear off, benches break, the mirrors crack and fall, and the hoist is winched up again during each phase roar.

### 5.2 Size and geometry (JUI2-Q1)

- **Room:** 1280 x 600 (two screens wide at 1x; 600 tall so the presentation camera may rest at 960, as BOS-C). Walking line 516 (BOS-C's value). Ceiling collider 224 px above the walking line (unchanged).
- **Bands along x:**

| x | Band | Contents |
| --- | --- | --- |
| 0..32 | left wall | entry arch (ENV-01 threshold) |
| 32..288 | A, reception (protected) | desk, terminal, lockers, turnstile; the regroup spot; no boss move reaches it |
| 288..320 | the gate pier | the arena's existing entry gate (the `gate` block of `brute_boss_f01.json`) in a pier with a mirror face; closed, it is the left crash wall |
| 320..1248 | B and C, the training floor (928 px lane) | plate tree and strut (left), benches, bag rail (middle), catwalk, cable tower and hoist (right) |
| 1248..1280 | right wall | the mirror-faced right crash wall with the existing gym exit door, which opens on `Boss::released()` |

- **Arena data (targets for the sim slice):** `left_wall_x` 320, `right_wall_x` 1248, `centre_x` 784, `boss_spawn_x` 1040 facing left; the `gate` block keeps its distances, measured from the new left wall (the arena moves by +288 px; `regroup_ticks` 120 unchanged). Everything else in `brute_boss_f01.json` keeps its value unless a JUI2 row below changes it.
- **Why not bigger:** at the 960 rest the training floor fits the view almost exactly (928 + the gate pier), so at 1080p and 4K the whole fight is on screen once the gate drops; a wider lane would make the 960 rest scroll and make charges longer than the fairness frame allows (5.3).

### 5.3 Camera (JUI2-Q2) and charge fairness (JUI2-Q3)

- **Presentation camera:** `auto` (the camera-lab decision, `src/scene_camera.rs`), the Juicer's body box as one more interest, as BOS-C does for the Ball. Rests only on integer scales: **960** at 1920x1080 and 3840x2160, **640** at 1280x800 (Deck), 1280x720 and 2560x1440. Before the gate drops the camera follows the heroes through the reception; once it drops the camera bounds clamp to x 288..1248 (the gate pier plus the lane), so the 960 rest shows the whole lane and the 640 rest scrolls inside it. Eased transits of 0.6 to 1.2 s as decided. Deck keeps D+C (the fair-fire rule plus the opt-in wider view).
- **2P:** the separation leash in the lane is 448 px (the BOS-C value for a room wider than 640).
- **Sim fairness frame:** the hashed 640 px scroll camera (`view_x` in `BossCtx`), exactly the BOS-C rule BOSC-AD-SEEN: a charge tell may start only on a tick when the Juicer's body box lies fully inside `view_x`; otherwise he walks in. The window hash equals the headless hash at every output size.
- **Charge run cap (JUI2-Q3):** a charge travels at most **480 px** (the BOS-C travel band's top). A charge that reaches the cap without meeting a wall or a stopper ends in a **skid**: 24 ticks of recovery, punishable, no stun, no crash. A charge into a wall or a stopper (JI-3, JI-4) crashes as today. The tell lengths (40/36/30), speed (300 px/s), ram box and launch stay.

### 5.4 Room interactions

All four gameplay interactions are optional; the fight is complete without them (the concept's rule: direct combat stays a viable route). Every interaction is integer-tick and rule-based (no RNG), its state is mixed into the boss hash (`mix_into`), and every effect on the Juicer goes through his existing reactions (pin, crash stun, damage, poise). No interaction adds a button: they use jump, primary (melee) and the existing kicks and pounce.

| Id | What | Who uses it | Tell | Counterplay (for the Juicer and for the heroes) | Phase hook |
| --- | --- | --- | --- | --- | --- |
| **JI-1 Plate tree** | the existing left rack, moved with the wall: strut at x 480..496 (3 hits), fall 36 ticks, 4 boss damage, 90-tick pin, 80 px footprint at the crash pivot plus facing x 7 | Carl's melee (any hero melee counts, as today) | the strut's three damage states; the falling-plate shadow during the 36-tick fall | it only lands on a Juicer that crashed into the left wall; a hero in the footprint takes the rack's 1 damage and hop (unchanged) | **one use per fight.** If it is still standing when the P3 roar ends, the roar shakes the strut down by one damage state (at least 1 hit left), so the last phase offers it cheaper |
| **JI-2 Hoist** | a pallet of plates hung on the hoist over the right crash footprint (x 1128..1208); the release plate is on the steel catwalk at x 1104..1200, **104 px** over the floor (the disabled `rack.right` design, now with room): standing on the plate for 12 ticks releases it | Donut (her 114.92 px apex reaches 104; Carl's 88.54 does not, so the catwalk is hers) | the plate's pressed frame, then a 24-tick shadow warning on the footprint (`FallingMass` warning, the gw weight-shadow tell), then an 8-tick fall | **3 boss damage, 60-tick pin** (JUI2-Q5: lower than JI-1 because it can be used three times); a hero in the footprint takes 1 damage (the `FallingMass` default) and the warning lets him step out; the Juicer ignores a hero on the catwalk (unreachable, existing targeting rule) and, while only unreachable heroes remain, walks to centre and growls | **re-hoisted at each phase roar** (cosmetic winch during the 60-tick roar), so at most one drop per phase and three per fight. In P3 the crash stun (60) is shorter than rise 16 + dwell 12 + warning 24 + fall 8 = 60, so Donut must already stand on the catwalk when he crashes |
| **JI-3 Heavy bags** | two heavy bags on a ceiling rail at x 800 and 880 | any hero: a hit or kick from Carl, a pounce or melee from Donut sets a bag swinging | a 48-tick swing from a fixed lookup table (integer px per tick), visible both ways | a charge whose ram box meets a **swinging** bag stops: a crash with stun = the phase's wall stun minus 30 (60 / 45 / 30), **0 damage**; a still bag is shoved aside and the charge goes on; bags never hurt heroes (no hero contact) | from P2, a bag that stops a charge tears off its chain and drops as a debris decal (gone): at most two bag stops after P1 |
| **JI-4 Benches** | two benches on the mats at x 592 and 704, 64 x 16 px solids heroes can stand on | Carl's push kick slides a bench 64 px (8 px per tick for 8 ticks, stops at any solid); Donut cannot move it | the slide is visible; a bench in the charge lane is plain to see | a charge that meets a bench stops (the JI-3 crash, 0 damage) and the bench breaks (one use each, `trog_bench` style debris); benches never hurt anyone | **from P2 a hero standing on a bench is above the shockwave** (bench 16 px, shockwave 10 px): the benches become refuges once the shockwave starts; their breaking costs the team that refuge |
| **JI-5 Mirror wall** (cosmetic) | the mirror bays on both crash walls and the central mirror wall | the Juicer | none needed | none: no gameplay effect, no glass damage (the concept's rule) | P1 intact, P2 cracked (the existing `mirror_crack` VFX lands on the glass), P3 shattered with glass on the floor band: the room shows the phase |

**Damage budget:** with every device used the room deals 4 + 3 x 3 = 13 of the Juicer's 36 HP (36 %); bags and benches deal none. The fight stays a melee fight with environmental punctuation.

### 5.5 The AI companion (JUI2-Q9)

The solo milestones M1 to M3 must still pass with no device used (regression gate). On top of that, the companion follows plain rules (no RNG; each rule is a predicate on the boss and hero state of this tick):

- **Avoid, always:** the JI-1 and JI-2 footprints during their warning and fall (fed to the follow layer as hazard rows, the way the Dozer's lead zone is), and the charge lane as today (jump with a lead of 18).
- **JI-2, used by an AI Donut:** when the Juicer is in a crash stun or pin with his body inside the hoist footprint, at least 48 ticks of it left, and the hoist hoisted, an AI Donut within 160 px of the catwalk climbs and stands on the plate. In P3 she pre-positions on the catwalk when the Juicer tells a charge toward the right wall.
- **JI-3, used by either AI hero:** when the Juicer tells a charge toward the human hero and a bag hangs between them within 96 px of the AI hero, and the AI hero can reach the bag before the charge commits, it strikes the bag.
- **Never used by the AI:** JI-1 (the strut; three hits on a moving target are left to the human, as today) and JI-4 (pushing benches). The AI stands on a bench as a shockwave refuge only if it is already next to one.
- **2P:** no AI; both humans keep a purposeful job (Carl the strut, the bags and the benches; Donut the catwalk and the bags).

### 5.6 Determinism

All new state (bag swing tick, bench x, hoist state, strut state, mirror phase) is integer, advanced only on the fixed tick and mixed into the boss state hash. The bag swing is a fixed table, the bench slide a fixed step, the hoist a `FallingMass` with the 24-tick warning. Presentation (winch, glass, debris, dust) reads the state and never feeds it. The hashed fairness frame is the 640 scroll camera, so the window hash equals the headless hash at every output size (5.3).

### 5.7 Living-horizon check

It fits [the horizon](../01-design/character-progression-horizon.md): the Juicer is step 6, the cooperative climax; no new button; Carl strikes and kicks and never grabs; Donut uses only her pre-biscuit feline mobility (the DONUT-MOBILITY-01 apex) and physical presses, no magic; there is no inventory (ADR-0010). Nothing here is approval to implement anything else from the horizon.

### 5.8 What stays apart from the Ball of Swine

No rings, no pig emblems, no audience stands, no floor-wide neon, no drop gate device (the gate is the entry gate only). The Juicer's room is a gym: mirrors, mats, iron and cold fluoros with one magenta tube.

### 5.9 Art needed (for the art slice)

Reused: the gym kit (desk, turnstile, mirror bays, dumbbell rack, plate tree, bench, cable tower, tyres, mats, girder, fluoros, exit door), the boss rack, strut and ledge atlases, the entry gate art, the aftermath heavy bag frames (as the bag's swing base), `trog_bench` debris, `mirror_crack`. New: `gym2_catwalk` (a steel catwalk with railing on the cable tower, span), `gym2_hoist_pallet` (hung, landed), `gym2_bag_rail` and the bag's torn state, `gym2_bench_slide` dust, `gym2_mirror_wall` (cracked and shattered states) and `gym2_flex_mural` (an anonymous faded flexing figure painted on brick: no face likeness, no lettering, no real person). Route: a boss arena set with state-keyed hero keys, so **B + silhouette gate** on the mural wall and the hoist (scored in the work order).

### 5.10 Adopted defaults (data, with question ids)

Every value lives in `brute_boss_f01.json` (a new `gym_v2` block) or the room file, so the owner can change it after play. Game feel stays the owner's call.

| Id | Question | Adopted default | Alternative kept in mind |
| --- | --- | --- | --- |
| JUI2-Q1 | How big | 1280 x 600 room; 256 px reception, 928 px training floor | a 960 px room (lane 640) with the reception off-screen |
| JUI2-Q2 | Camera | `auto`, rests 960 / 640 only, bounds clamp to the lane after the gate; fairness frame = the hashed 640 scroll camera (BOSC-AD-SEEN); 2P leash 448 | a locked 960 view where available |
| JUI2-Q3 | Long charges | run cap 480 px, then a 24-tick skid (no stun) | charge to the wall always |
| JUI2-Q4 | JI-1 | unchanged numbers, moved with the wall; the P3 roar weakens an unused strut by one state | no P3 hook |
| JUI2-Q5 | JI-2 numbers | dwell 12, warning 24, fall 8, 3 damage, 60-tick pin, hero damage 1 | 4 damage and 90 pin once per fight |
| JUI2-Q6 | JI-2 re-arm | re-hoisted during each phase roar, one drop per phase | one drop per fight |
| JUI2-Q7 | JI-3 | 2 bags, 48-tick swing, stop stun = wall stun minus 30, 0 damage, torn from P2 on a stop | 3 bags |
| JUI2-Q8 | JI-4 | 2 benches, 64 px slide by Carl's push kick, 16 px stand-on, shockwave refuge from P2, break on a charge stop | benches fixed in place |
| JUI2-Q9 | AI use | AI uses JI-2 (Donut) and JI-3 (either) by the rules of 5.5; never JI-1 or JI-4; avoids footprints | the AI uses no device |
| JUI2-Q10 | Mirrors | cosmetic only, phase readout | glass shards as a floor hazard (rejected: unfair) |
| JUI2-Q11 | Reception | protected: the Juicer never enters x < 320 (the gate pier is a wall once closed) | none |
| JUI2-Q12 | The mural | an anonymous faded flex mural, no likeness and no text (owner art review pending) | no mural; mirrors only |
| JUI2-Q13 | v1 room | the 640 room stays as the `--juicer-v1` QA flag for one release (its goldens keep running); v2 is on by default | remove v1 at once |

**Open for the owner (game feel):** whether the room's devices make the Juicer feel too easy or too busy; the clear-time band once humans have played it.

## 6. Mock-ups

Three stills in the evidence folder, each labelled "mock-up, not production art": the entry catacomb (zone 1, `act1_chase` re-laid), one mid-floor zone (zone 6, `hazards` as the Dry Baths) and the Juicer arena v2 at the 960 rest. They are composited with Pillow from the exported, existing kit atlases; any proposed new piece is a flat, hatched block with its name on it. Next to them, `current_contact_sheet.png` shows the 20 rooms as they render today. See the evidence [README](../evidence/env-guide-01/README.md).
