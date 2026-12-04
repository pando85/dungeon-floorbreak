# ZONE-DESIGN-A: the Ossuary Breach and Dry Baths design art (design spec)

**Status:** design spec and design art. Every new piece of zone 1 (the Ossuary Breach, room `act1_chase`) and zone 6 (the Dry Baths, room `hazards`) exists as a native-resolution `pixel-grid-v1` source in `assets/source/props/floor01/zone_design_a/`, written by `scripts/author_zone_design_a.py`. The two zone mock-ups use this art and have no placeholder boxes ([evidence](../evidence/zone-design-a/README.md)). The independent art review has run once; its findings are fixed in section 8. Not yet done: execution (the `.ase` sources, manifests, atlas export, kit-contract entries and validators) and the silhouette gate on the two landmark keys. Two new colour ramps are requested (section 4; independent review: accept). Owner art review pending (design art and mock-ups); owner lore review pending (zone names). Not owner-approved.

**Authorities.**

- **Design:** [the Floor 01 location guide](floor-01-location-guide.md) (ENV-GUIDE-01):
  - section 3.1, the backdrop types BD-GALLERY and BD-TILE;
  - section 3.2, zones 1 and 6;
  - section 3.3, rows 1 and 11;
  - section 4.2, the layout rules LR-1 to LR-12.
- **Work order:** the [ENV-ROOMS-02 work order](../07-agents/env-rooms-02-workorder.md), kit slices K-OSSUARY and K-BATHS, including their acceptance targets.
- **Locks:**
  - [ADR-0007](../05-decisions/ADR-0007-rendering-resolution-lighting.md) item 4: dry, clean, flat floor; no sewer, toxic, factory or TV look.
  - [Art direction](art-direction.md).
  - [Antihero tone](../01-design/antihero-tone.md).
  - The `floor01-catacomb-v2` ramps in `scripts/author_floor01_kit.py`.
- **Reused approved art (never redrawn):**
  - ENV-01 kit: brick backwall and collision tiles, deck, arch rings and piers, pier spill, `torch_wall`, chain, thresholds, `rubble_a/b`, `grime_a/b`.
  - ENV-02: timber sets, `timber_barricade_full_intact`, `door_timber`, alcove and ledge.
  - AREA-ACT1-01: `act1_gallery_breach`.
  - AREA-HAZARDS-01B: `dfx_acid` frame 0 and the Rot nest.
  - The gallery parallax strips.
  - Actors at gameplay scale: Carl `carl_book1_h52`, Donut `donut_scale_h40`, the Dozer size study, SLIME-01, GOB-01 A and ROT-01.
- **Horizon check:** presentation only. No move, ability, unlock or terrain-combat rule changes, so the [living horizon](../01-design/character-progression-horizon.md) needs no update.

## 1. Tone rules for both zones

- **Places, not themes.** Zone 1 is the lower gallery of a municipal ossuary that the dungeon tore open. Zone 6 is a drained public bathhouse.
  - Both are plain civic buildings, built cheaply and kept up badly.
  - Nothing is ornate, heroic or magical.
  - The antihero tone applies to the rooms too: worn, practical, a little shabby.
- **No remains.** The niche rows are empty: dark loculi with a sill and a scratched tablet stub. There are no bones, skulls or shrouds. The niches read as a place where remains *were*.
- **Dry, not sewer (ADR-0007).** Zone 6 is dry and clean:
  - The tide line is old dry limescale and a brown ring, not wet slime.
  - The drains are floor grates.
  - The acid exists only in the AREA-HAZARDS-01B pockets.
  - The pale tile catches a cold ambient, but no surface is teal.
  - A drain-mouth piece was drawn and then dropped (ZDA-AD3), because at 1x it read as a sewer outfall.
- **Light logic:**
  - Zone 1 keeps the A1 look: warm torch pools on the piers fall into cold blue shadow, and the breach has one weak far lamp.
  - Zone 6 is lit by two cold ceiling lamps, with one warm torch at the brick entry for contrast.

## 2. Pieces

Each piece below is one grid in `assets/source/props/floor01/zone_design_a/<name>.grid.json`. The pivot is in grid pixels. Placement in the mock-ups uses the piece's top-left corner; the anchor states the rule a layout must follow.

**Difficulty points** follow the [routing by difficulty](../07-agents/pixel-art-pipeline.md#routing-by-difficulty) rubric:

- **N:** a new design.
- **H:** taller than about 40 px.
- **C:** a construction with many parts.
- **V:** carries VFX.

### 2.1 Zone 1: the Ossuary Breach (K-OSSUARY)

| Piece | Canvas | Pivot | Layer | Anchor | Points | Score |
| --- | --- | --- | --- | --- | --- | --- |
| `oss_breach_depth` | 192x218 | 0,0 | structure | top-left equals the `act1_gallery_breach` placement, drawn after it. It sits in a wall section between bays and never crosses an arch ring (LR-2) | N, H | 2 (landmark key) |
| `oss_niche_row` | 110x70 | 0,0 | backwall_decal | mid band (y 128..208), wall sections only, never over an aperture (LR-7) | N, H | 2 |
| `oss_niche_row_b` | 76x70 | 0,0 | backwall_decal | as `oss_niche_row` | H (a variant) | 1 |
| `oss_rubble_lip` | 96x84 | 48,83 | foreground | bottom-centre on the view's bottom edge | N, H | 2 |
| `oss_timber_end_l` / `_r` | 24x360 | 0,359 / 23,359 | foreground | bottom on the view's bottom edge, at the left or right room edge (`edge_ok`) | H (a variant of the ENV-02 timber set) | 1 |
| `oss_floor_grit_a` / `_b` | 48x8 / 32x8 | 24,6 / 16,6 | prop | on the deck, pivot on the walking line minus 14 | N | 1 |
| `oss_breach_threshold` | 176x16 | 88,15 | prop | bottom-centre under the breach centre, on the deck | N | 1 |

**What each piece is:**

- **`oss_breach_depth`** reworks the breach interior.
  - A brick barrel tunnel runs back through a line of receding shoring frames (dark timber posts and caps).
  - The rubble floor falls off from warm near tones to cold dark.
  - One small far lamp hangs at the vanishing point.
  - The torn edge of `act1_gallery_breach` stays the frame; this piece fills its black.
  - Light data: `far_lamp`, offset 94,120, `#f2b060`, radius 70, intensity 0.22, glow radius 10, additive 0.16, group `scene`.
- **`oss_niche_row`** is a dressed-stone frame holding 3x2 empty arched loculi (26x22 each).
  - Each loculus has a plain dark interior with faint courses, a lit sill, and a small brass tablet stub under it.
  - The stone sits one value step under the wall stone, so the row reads as set into the wall.
- **`oss_niche_row_b`** is a 2x2 variant with one broken loculus (lower right).
- **`oss_rubble_lip`** is a heap of broken brick and dressed stone with one leaning brick slab.
  - The silhouette is low and wide; only 2 px of it rises into the actor band.
- **`oss_timber_end_l` and `_r`** are full-height shoring posts with an iron strap and a wedge, for the room edges. The right post is the mirror of the left.
- **`oss_floor_grit_a` and `_b`** are two irregular grit and brick-crumb scatters for the floor band (LR-8).
- **`oss_breach_threshold`** is the spill of breach rubble across the deck in front of the breach.

### 2.2 Zone 6: the Dry Baths (K-BATHS)

| Piece | Canvas | Pivot | Layer | Anchor | Points | Score |
| --- | --- | --- | --- | --- | --- | --- |
| `bath_tile_wall` (tileset) | 128x64 (30 tiles of 16x16) | 0,0 | backwall (tiles) | backwall rows 2..16 from column 4 (columns 0..3 stay ENV-01 brick: the entry) | N, C (30 tiles with seams) | 2 |
| `bath_pool_niche` | 160x144 | 80,143 | structure | bottom-centre on the deck's back edge (y 288). An aperture with its own interior; fully opaque | N, H, C | 3 (landmark key) |
| `bath_lamp_cold` | 24x48 | 12,0 | prop | top-centre on the ceiling underside (`hang`: the rod is part of the piece) | N, H | 2 |
| `bath_bench` | 48x64 | 24,63 | structure | slab top equals the top of the 48 px shelf platform; the foot is on the walking line | N, H | 2 |
| `bath_bench_ledge` | 128x28 | 0,0 | structure | slab top equals the top of the 128 px shelf platform; the brackets reach the wall | none (a variant of the bench) | 0 |
| `bath_soffit` | 80x144 | 0,0 | structure | top-left on the ceiling underside, over the ceiling solid that carries the second Rot track | H (a variant of the tile wall) | 1 |
| `bath_drain_grate` | 32x8 | 16,4 | prop | on the deck, centre on the walking line minus 14 | N | 1 |
| `bath_kerb_end` | 40x56 | 0,55 | foreground | bottom-left on the view's bottom edge, at the left room edge | N, H | 2 |
| `bath_drain_kerb_fg` | 64x24 | 32,23 | foreground | bottom-centre on the view's bottom edge | none (a variant of the kerb) | 0 |

**What each piece is:**

- **`bath_tile_wall`** (backdrop BD-TILE) is a tileset of glazed tile over brick.
  - 8 px cream glazed tiles with grey grout form the field. The wall is capped with a bottle-green bullnose band, and a bottle-green dado sits in a 16x8 running bond.
  - Tiles, by row:
    - `bt_cap_1..4`: the cap row.
    - `bt_field_{plain_a, plain_b, crazed, chipped, stained, patched}_{1,2}`: the field.
    - `bt_band_1/2`: a cream course over a green border.
    - `bt_dado_{clean, tide, low}_{1,2}`.
    - `bt_edge_*`: the bullnose where the tile meets the brick entry.
  - The **grime tide line** is on `bt_dado_tide`: a limescale crust, the brown ring, sparse dry drips and a fade below it. It is the drained water level, about one metre above the floor.
  - `chipped` is chipped glaze: a knock has taken the top-left corner off one tile, showing the fired body as a small light brick-tone notch with a shadow on its top row and a bright broken-glaze rim on its diagonal. (The first design showed the dark brick behind a fallen tile; at 1x it read as an isolated dark-red dot.) `bath_bench` uses the same chip.
- **`bath_pool_niche`** (the landmark) is a drained plunge pool seen through a round-headed tiled recess.
  - A green bullnose arch surround has a cream inner lip.
  - The back wall is the pool's far wall: the same 8 px cream tile in shadow, two value steps under the lit hall wall, so the recess reads as set back. Its grout is one tile step darker than the face, never iron (near-black grout at this pitch read as a grille); the two tile rows under the crown sit one step darker again. It has a green border band and two tide rings (old water levels): soft, continuous bands of pale limescale laid over the grout, each with a level top edge and a sparse fade below, and no dark underline.
  - Inside: a green-tiled tank with a coping, three tiled steps and a brass handrail on the left, and a broken hole in the tank front that shows dark.
  - Nothing in it is wet.
- **`bath_lamp_cold`** is an enamelled green shade on a rod. Its light data:
  - `bulb`: offset 12,42, `#cfe8e0`, radius 190, intensity 0.3, glow radius 24, additive 0.1, group `scene`.
  - `floor_pool`: projected on `walk_line`, dy -6, squash 0.34, `#cfe8e0`, radius 120, intensity 0.2, group `scene`.
- **`bath_bench`** is a tiled changing bench: a cream slab with a green nosing on a tiled pedestal with a green plinth. It dresses the existing 48 px shelf platform.
- **`bath_bench_ledge`** is a long tiled ledge on iron brackets. It dresses the existing 128 px shelf platform.
- **`bath_soffit`** is a cream tile cladding for the ceiling solid. Its foot is a green band with dry drip stains, and the Rot track runs along it.
- **`bath_drain_grate`** is an iron floor grate in a stone frame.
- **`bath_kerb_end`** is the end of a tiled pool kerb for the left room edge. It is green tile with a broken brick core.
- **`bath_drain_kerb_fg`** is a short tiled kerb with a grate for the foreground.

### 2.3 Routes

- **Kit routes:** K-OSSUARY scores 2 and K-BATHS scores 3, so both take **route B plus the silhouette gate** (on the breach and on the pool niche), as the pipeline's routing by difficulty says. The per-piece scores above agree with these as kit maxima.
- **This stage draws every piece as a design key.** That is more than either route requires. Execution therefore does not redraw anything: it turns the grids into `.ase` sources, manifests, atlases and kit-contract entries (section 7).
- **Silhouette gate:** it runs on `oss_breach_depth` and `bath_pool_niche`. Its input is `landmark_read.png` in the evidence folder:
  - each landmark in its lit room at 1x;
  - a value map;
  - a 2x view.

  A wall-set key has no outline of its own, so the gate judges its value shape against the wall.
- **Route contradiction, resolved:** the work order first routed the score-2 slices (K-OSSUARY, K-UNDERCROFT, K-BALL) to C. The independent review sided with the pipeline table (score 2 is route B plus the gate), and the work order's route table is corrected to match.

## 3. Placement rules the art assumes

- **ENV-FIX-01 rule: no backwall decal is painted into an aperture.**
  - `oss_niche_row`, `grime_a/b` and any other `backwall_decal` placement must lie fully inside a wall section, outside every arch window, door opening and breach.
  - The mock-up script proves this with a pixel test: it renders the decal layer, multiplies it by the kit's window mask (`env_kit.window_mask`), and requires zero opaque pixels (`layout_checks.json`, `lr7_decal_pixels_in_apertures`).
  - The first zone 1 layout failed this test: `grime_a` put 128 px into bay 2's window. It was moved.
- **The breach interior covers its aperture.** `oss_breach_depth` is opaque across the breach opening, so no backwall tile shows through it.
- **The pool niche covers its aperture.** `bath_pool_niche` is a fully opaque rectangle, so the tile wall behind it never shows.
- **The benches dress, they do not collide.** Both bench pieces sit on the structure layer at the shelf platforms' existing rectangles. They add no solid and change no room, sidecar or hash.
- **Foreground:**
  - Zone 1 needs at least one foreground piece per 640 px. Zone 6 needs two for its 1152 px room.
  - Inside the actor band (the walking line minus 64 px), no foreground piece is wider than 24 px.
  - The timber ends are edge pieces: the room edge may crop them (`edge_ok`).

## 4. Palette request

The bath tile cannot be drawn from `floor01-catacomb-v2`: that palette has no cream glaze and no bottle green. Two ramps are requested (index 0 is darkest):

| Ramp | Colours |
| --- | --- |
| `tile` (cream glaze and grout) | `#4a4d48` `#7b7e74` `#a9aa9c` `#c9c8b6` `#e2dfcb` `#f6f0dc` |
| `tile_green` (bottle-green glaze) | `#12241d` `#1d3d30` `#2a5a44` `#3f7d5c` `#74b08c` |

Every other pixel uses the existing ramps. Colour counts per kit stay under the 63-colour atlas limit:

| Kit | Colours |
| --- | --- |
| Zone 1 (`oss_*`) | 51 distinct |
| Zone 6 (`bath_*`) | 39 distinct |

**Separation (CIEDE2000)** from the identity colours the zone 6 actors and hazards carry:

- acid: all ten AREA-HAZARDS-01B acid and fume colours;
- slime gel: SLIME-01 `gel_*` and `sheen_torch`;
- goblin skin: GOB-01 `skin_*`.

The nearest identity colour is given in brackets.

| Colour | Hex | Acid | Slime gel | Goblin skin |
| --- | --- | --- | --- | --- |
| `tile_00` | `#4a4d48` | 15.1 (`#124c50`) | 15.8 (`gel_0_deep`) | 13.4 (`skin_deep`) |
| `tile_01` | `#7b7e74` | 12.0 (`#587a78`) | 21.4 (`gel_2_mid`) | 20.5 (`skin_shade`) |
| `tile_02` | `#a9aa9c` | 12.8 (`#a4c4c0`) | 23.4 (`gel_3_light`) | 21.3 (`skin_mid`) |
| `tile_03` | `#c9c8b6` | 12.9 (`#a4c4c0`) | 20.5 (`sheen_torch`) | 20.0 (`skin_light`) |
| `tile_04` | `#e2dfcb` | 12.0 (`#eafffa`) | 19.0 (`sheen_torch`) | 20.9 (`skin_light`) |
| `tile_05` | `#f6f0dc` | 11.6 (`#eafffa`) | 19.5 (`sheen_torch`) | 22.8 (`skin_light`) |
| `tile_green_00` | `#12241d` | 7.8 (`#0d3034`) | 9.5 (`gel_0_deep`) | 8.7 (`skin_deep`) |
| `tile_green_01` | `#1d3d30` | 10.0 (`#0d3034`) | 9.4 (`gel_0_deep`) | 4.7 (`skin_deep`) |
| `tile_green_02` | `#2a5a44` | 12.6 (`#124c50`) | 12.7 (`gel_1_shade`) | 11.4 (`skin_deep`) |
| `tile_green_03` | `#3f7d5c` | 13.1 (`#587a78`) | 16.3 (`gel_2_mid`) | 11.9 (`skin_shade`) |
| `tile_green_04` | `#74b08c` | 12.2 (`#2eb2a8`) | 19.8 (`gel_3_light`) | 16.8 (`skin_mid`) |

**Honest reading:** the target is ΔE00 of at least 15, and the request does **not** meet it everywhere.

- **The minimum is 4.7:** `tile_green_01` against the goblin's `skin_deep`. The dark ends of any two ramps converge.
- **Against the acid's identity teal** (`#197a7e` `#2eb2a8` `#78e2d4`), the minimum is 12.2 (`tile_green_04`). Every cream step is at least 20.1.
- **The cream steps sit 11.6 to 12.9 from the acid's pale foam and fume colours.** Those colours appear only in the small splash and fume frames.
- **Mitigations:**
  - The dark green steps are used only for grout, joints and shadow lines.
  - The goblins and the slime carry their own dark outlines.
  - Every backwall pixel is multiplied by the cold scene ambient (0.56, 0.66, 0.72), so the in-scene difference is larger than the palette-level one.
  - In the mock-ups every goblin, slime and acid pocket reads clearly against the dado (see the evidence README).
- **Independent review: accept.** The reviewer composited the goblins, slimes and acid on the green tile wall in its real lighting and accepted `tile` and `tile_green` as requested. The owner art review is still pending; the palette owner may still move `tile_green_01/02` toward blue-grey. The adopted default is to keep them (ZDA-AD2).

## 5. Acceptance targets and where to see them

| Target | Evidence |
| --- | --- |
| The niche row reads as empty niches at 1x, with no remains drawn | `zone1_ossuary_breach_room.png`; `pieces_contact_2x.png` |
| The rubble lip passes LR-5's 24 px actor-band width | `layout_checks.json`: 2 px for both lips |
| The breach interior shows depth, not flat black | `zone1_ossuary_breach_2x.png`; `landmark_read.png` (value map) |
| Zone 6 is dry and clean: no sewer or toxic look, and the acid teal appears only in the 01B pockets | `zone6_dry_baths_room.png` |
| The bench tops dress the existing shelf platforms without changing collision | `zone6_dry_baths_room.png`; no room, sidecar or hash file is touched |
| No backwall decal is painted into an aperture (ENV-FIX-01) | `layout_checks.json`: 0 px in both zones |
| The landmark keys pass the 1x silhouette read | `landmark_read.png`, for the gate |

## 6. Adopted defaults

| Id | Default |
| --- | --- |
| ZDA-AD1 | This stage commits grid sources only, with no `.ase`, manifest or export entry (the `hz01b_keys` precedent). Existing exports therefore stay byte-identical. Execution adds the rest |
| ZDA-AD2 | The two ramps `tile` and `tile_green` are requested as listed in section 4, kept despite the dark-end ΔE00 (mitigations in section 4) |
| ZDA-AD3 | BD-TILE apertures are the pool niche only. The guide's "drain mouths" are floor grates (`bath_drain_grate`, `bath_drain_kerb_fg`), because a wall drain mouth read as a sewer outfall at 1x |
| ZDA-AD4 | The niche rows are `backwall_decal` pieces in the mid band, in wall sections only, empty, with stone one value step under the wall |
| ZDA-AD5 | `oss_breach_depth` is a separate structure piece drawn over `act1_gallery_breach` at the same top-left. The approved breach is not edited |
| ZDA-AD6 | The timber ends are `edge_ok` foreground pieces at the two room edges. The room edge may crop them |
| ZDA-AD7 | The two shelf platforms are dressed by `bath_bench` (48 px) and `bath_bench_ledge` (128 px). The ceiling solid over the second Rot track is dressed by `bath_soffit`. The art has no collision |
| ZDA-AD8 | The cold lamp light values are as listed in section 2.2. In zone 6 the scene ambient is (0.56, 0.66, 0.72) and the brightest cream (`tile_05`) joins the emissive colours, so the lamp-lit tile blooms slightly |
| ZDA-AD9 | Layout data for the field tiles: `plain_a` 0.60, `plain_b` 0.17, `crazed` 0.08, `stained` 0.07, `patched` 0.06, `chipped` 0.02. Chipped tiles appear only in the lower field rows, where knocks land, so they never read as a pattern of dots |
| ZDA-AD10 | The bath entry (columns 0..3) keeps the ENV-01 brick and carries the one warm torch |
| ZDA-AD11 | Zone 1 floor-band dressing: grit at irregular pitch, alternating the two shapes, plus the breach threshold. No bare run is longer than 320 px |

**Open questions:**

- the zone names (owner lore review);
- the two new ramps (palette owner);
- the light cap: **ENVR-01 should cap static lights at about 24 per 640x360 view**, leaving headroom under the 30-light array (COMP-02) for dynamic lights. The zone 1 mock-up peaked at 26 before the LR-6 fix and is 22 after it.

## 7. Execution (next stage, medium tier)

- **Sources and exports:**
  - Turn each grid into an `.ase` source with `scripts/pixel_grid_to_ase.py build`.
  - Add manifests and export entries for two atlases, `floor01_zone_ossuary` and `floor01_zone_baths`, plus the tileset.
  - Extend the palette validator with the two ramps once they are accepted.
- **Kit contract:** add kit-contract entries with the fields of section 2 (`anchor`, `structural`, `edge_ok`), the `lights` blocks, and the `bath_tile_wall` tile ids.
- **Tests:** add bounds, pivot, transparency and palette validator tests. Keep `--check` on the authoring script.
- **Do not redraw any key.** Design problems found during execution go back to design.
- **Placement:** placing the pieces in the real rooms is ENVR-R1 (act1_chase) and ENVR-R3 (hazards), not this stage.

## 8. Independent review, round 1 (fixed)

| Finding | Class | Fix |
| --- | --- | --- |
| `bath_pool_niche`: the recess back wall read as an iron grille or cage at 1x and 2x (near-black `iron_03` grout on grey `tile_01` at an 8 px pitch, plus two dashed tide rings that read as rails) | blocking (design) | Grout one tile step darker than the face; the face raised to `tile_02` (`tile_01` under the crown); the tide rings redrawn as soft continuous limescale bands with no dark underline. The arch, the landmark position, the tank and the steps are unchanged. Checked at 1x and 2x beside Carl and Donut: it reads as an empty tiled pool (`zone6_dry_baths_2x.png`, `landmark_read.png`) |
| Zone 1 LR-6: 400 px between torch pairs leaves no unlit stretch, because a torch flame reaches 250 px | fix | One pair of bay torches per 1280 px is `torch_wall_unlit` in the mock-up (bays 2 and 4). The sweep over the torch flames now records two real unlit stretches, 842..1382 (540 px) and 2122..3008 (886 px), in `layout_checks.json` |
| `bath_tile_wall`: the chipped tiles read as isolated dark-red dots at 1x | non-blocking, fixed here | A chipped-glaze notch (section 2.2), also used on `bath_bench` |
| The route table, the light cap and the palette verdict | docs | Sections 2.3, 4 and 6 |

**Input to ENVR-R1 (act1_chase):** the 640 px bay rhythm with a torch on each pier leaves no unlit stretch (torches 400 px apart, flames 250 px). The re-layout must make one pair of bay torches per 1280 px `torch_wall_unlit`, or mark the room `unlit_exempt`. The mock-up darkens bays 2 and 4; the barricade bay stays readable in its arch window's cool bounce. The LR-6 sweep counts torch flames only: the window bounce (radius 150) does not end a stretch, as in the ENV-01 sample.
