# Juicer arena v2 art spec (JUI2-DESIGN)

**Status:** design art delivered (top tier); owner art review pending; production (JUI2-ART, medium tier) and the independent top-tier art review follow. Design: [the Floor 01 location guide, section 5](floor-01-location-guide.md#5-the-juicer-arena-v2) (revision 2). Mock-up and diagram: [`docs/evidence/jui2-design/`](../evidence/jui2-design/README.md).

This spec covers the new pieces of the Juicer arena v2. Every other element of the room reuses approved art and is **not** redrawn (section 4).

## 1. Sources and pipeline

- **Script:** `scripts/author_gym2.py` writes the pixel-grid sources, the `.ase` files, the manifests and the kit contract. It is deterministic (seeded hashes, no RNG), and running it twice gives byte-identical files.
- **Sources:** `assets/source/props/floor01/gym2_{struct,props,wall,upper}.grid.json` (pixel-grid-v1, the editable source) and `.ase` (built with `scripts/pixel_grid_to_ase.py`).
- **Manifests:** `assets/manifests/floor01_gym2_{struct,props,wall,upper}.json`; `scripts/export_assets.sh` exports `generated/art/floor01_gym2_*.png` and `.json`.
- **Kit contract:** `assets/source/terrain/floor01/floor01_gym2_kit.json` (`env-kit-v2`, `kit_id` `floor01_gym2`). It extends `floor01_gym_kit.json`, which extends the opening and catacomb kits. It adds no tiles and no collision: every piece is presentation only. The sim reads its own data, and the state pieces are keyed by the sim state through `state_groups`.
- **Palette:** `floor01-catacomb-v2`, using only ramps from `author_floor01_kit.RAMPS` (brick, mortar, stone, stone_cold, floor, gal, gal_warm, copper, brass, iron, wood). At most 63 colours per atlas. No magenta: magenta belongs only to the gym kit's accent tube.
- **Ids:** every id is IP-neutral (`gym2_*`). No character or boss name appears in an id or in the JSON.
- **Tests:** `tests/test_art_gym2.py` checks determinism against the committed sources, sizes, the colour budget, the palette subset, the contract shape, the ids, no magenta and no isolated pixels.

## 2. Pieces

Heights and surface rows are in pixels. A surface row is the sprite row where a standing actor's feet sit; it must match the sim surface heights of the guide's section 5.2.

| Id | Atlas | Size (w x h) | Layer | Sim element | Surface row | States |
| --- | --- | --- | --- | --- | --- | --- |
| `gym2_catwalk` | struct | 96 x 128 | structure | JI-2 catwalk: a riveted deck at h 104 with railing, one braced leg with a hazard-striped foot on the left; the cable tower carries the right end | 24 | — |
| `gym2_gallery` | struct | 96 x 48 | structure | JI-8 gallery: a wooden deck at h 144 on two braced wall brackets, railing with a sagging rope net | 20 | — |
| `gym2_jib` | struct | 128 x 96 | structure | JI-9 wall jib: beam top at h 208, wall post, diagonal brace, brass trolley, hook and one hand-chain loop | 0 | — |
| `gym2_bag_rail` | struct | 176 x 10 | structure | JI-3 rail at h 140, with two swivels at x 40 and 120 | — | — |
| `gym2_hanger_rod` | struct | 6 x 32 | structure | hangs the low girder that carries JI-1's pulley; also used for the rail | — | — |
| `gym2_locker_bank` | props | 48 x 64 | prop | JI-6, intact | 0 | `gym2_locker`: intact |
| `gym2_locker_bank_dented` | props | 48 x 64 | prop | JI-6 after one stop or pound | 0 | dented |
| `gym2_locker_bank_toppled` | props | 64 x 18 | prop | JI-6 wreck (sim 64 x 16) | 2 | toppled |
| `gym2_tyre_stack` | props | 40 x 32 | prop | JI-7, stacked | 0 | `gym2_tyres`: stacked |
| `gym2_tyres_scattered` | props | 72 x 16 | prop | JI-7 after a charge | — | scattered |
| `gym2_pallet_hung` | props | 64 x 48 | prop | JI-2 pallet of stacked plates on a chain sling with a spreader | — | `gym2_hoist`: hung |
| `gym2_pallet_landed` | props | 72 x 24 | prop | JI-2 after the drop: the stack slumped, a plate rolled off, the sling loose (on the floor or on the pinned boss) | — | landed |
| `gym2_bench_broken` | props | 48 x 14 | prop | JI-4 after a charge stop (from the gym kit's `gym_bench` pixels) | — | `gym2_bench`: broken (intact = `gym_bench`) |
| `gym2_bench_dust_0..2` | props | 40 x 12 each | prop | JI-4 slide dust: three static frames of a one-shot puff, 67 ms each (`frame_sequence` in the contract) | — | sequence |
| `gym2_bag_torn` | props | 44 x 14 | prop | JI-3 bag torn off its chain, lying on the floor | — | `gym2_bag`: torn (hanging = `aft_heavy_bag`) |
| `gym2_bag_chain_stub` | props | 6 x 24 | prop | JI-3 chain stub left on the rail | — | torn |
| `gym2_glass_floor` | props | 96 x 6 | structure | JI-5 P3 glass on the floor band under a shattered mirror | — | — |
| `gym2_mirror_cracked` | wall | 96 x 74 | backwall | JI-5 P2 (built on the gym kit's `gym_mirror_bay`) | — | `gym2_mirror`: cracked (intact = `gym_mirror_bay`) |
| `gym2_mirror_shattered` | wall | 96 x 74 | backwall | JI-5 P3: glass gone, wood backing with glue dabs, jagged shards | — | shattered |
| `gym2_flex_mural` | wall | 128 x 112 | backwall | the landmark: an anonymous faded flexing figure painted on brick | — | — |
| `gym2_track` | upper | 264 x 48 | structure | JI-10 running track (the upper tier): a one-way deck at h 224 with handrail, balusters, kick plate, red rubber lane with a dashed line, deck edge and a lattice stringer | 20 | — |
| `gym2_post` | upper | 8 x 32 (tiled) | structure | the shared post from the gallery deck to the roof girder line at x 892..900: carries the gallery's inner end and the track's right end (the flush post of both) | — | — |
| `gym2_vent_hood` | upper | 56 x 72 | prop | JI-11 vent hood, intact: the dead end of the roof duct standing on the track's left end; the front skirt (rows 56..71) covers a hero's legs, the inside is dark; its bottom row 71 stands on the track deck (not a standing surface) | — | `gym2_vent`: intact |
| `gym2_vent_hood_torn` | upper | 56 x 72 | prop | JI-11 after the flush it absorbs: the hood leans right, the shoulder ripped, a strap hanging, the skirt dented and a flap peeled | — | torn |
| `gym2_roof_truss` | upper | 128 x 80 (tiled) | structure | the roof truss, wall to wall at y 136..216, a Warren truss in iron; carries the hanger rods of the girder line and the duct | — | — |
| `gym2_duct_run` | upper | 32 x 24 (tiled) | structure | the roof duct from the left wall to the elbow, on hanger rods from the truss | — | — |
| `gym2_duct_elbow` | upper | 32 x 32 | structure | the elbow at x 652 where the duct turns down | — | — |
| `gym2_duct_drop` | upper | 24 x 32 (tiled) | structure | the duct drop from the elbow into the vent hood | — | — |
| `gym2_wall_louvre` | upper | 48 x 32 | backwall decal | a high wall louvre with rust drips (three on the wall above the truss) | — | — |

## 3. Design targets (acceptance for production and review)

1. **Read at 1x in the lit scene** at the 640 rest: every state is distinct from the one before it without colour cues alone. The locker bank goes from intact (three closed doors) to dented (the middle door buckled, the right door sprung open on a dark locker) to toppled (lying on its side). The tyres go from a stack to a scattered pile. The pallet goes from hung on its sling to landed, with a plate rolled off. The mirrors go from intact to cracked to bare backing with glass on the floor. The bag goes from hanging to a torn bag on the floor plus the stub on the rail.
2. **Surfaces match the sim.** The surface rows above put feet at the sim heights: catwalk 104, gallery 144, running track 224, jib 208, locker top 64, tyres 32, toppled lockers 16; the vent hood's bottom row stands on the track deck. A standing actor never floats or sinks.
3. **Anchored (LR-1).** The catwalk stands on its legs and the cable tower. The gallery sits on two wall brackets. The jib is fixed to the right wall by its post and brace. The rail and the low girder hang on rods from the roof girder. The running track hangs on two rods from the roof girder line and is bolted at its right end to the shared post, which stands on the gallery deck and meets the girder line. The roof girder line hangs on rods from the roof truss, which spans wall to wall. The duct hangs on rods from the truss and ends on the left wall; the vent hood is the end of the duct drop and stands on the track. Every prop rests on the walking line or on a deck. **No void:** above the ceiling line the room is brick, louvres, the cornice and the truss up to the roof slab; no camera rest view shows an empty cell (the evidence README's void check).
4. **The mural** is an anonymous figure: a blank oval head with a sweatband and no face, no likeness of any real person, and no lettering, logo or number. It is faded paint on brick: mortar courses show through, the paint peels in patches and drips at the bottom. It is the room's landmark (LR-4: 112 px tall, lit by the accent fluoro). Tone: a cheap gym's sun-faded wall painting, not heroic; the antihero rule ([antihero tone](../01-design/antihero-tone.md)) applies.
5. **Language:** the steel pieces (catwalk, gallery, jib, rail, lockers) use the gym kit's cold `stone_cold`, `iron` and `gal` ramps with lit top edges and riveted joints. The tyres follow the gym01 tyre language (rounded ends, dark rubber). The pallet uses the `wood` ramp and the gym kit's plate look. Nothing glows, so no light data is added.
6. **Palette and budget:** palette `floor01-catacomb-v2` only. Colours per atlas: struct 22, props 44, wall 40, upper 30 (all at most 63). No magenta. No isolated single pixels (the `pixel_grid_to_ase.py lint` rule).
7. **The upper tier** reads as a worn mezzanine running track (red rubber lane, handrail) under a roof of truss and duct, not as a BOS gantry; the vent hood reads as sheet steel with a dark mouth, its intact and torn states distinct at 1x (the torn one leans and gapes).
8. **Silhouettes:** the catwalk and the jib must not read as scaffolding of the BOS rooms (no rings, no pig emblems). The hoist set (jib, hook and pallet) reads as one machine over the right crash footprint.

## 4. Reused approved art (not redrawn)

The gym kit pieces: desk, turnstile, reception lockers, `gym_mirror_bay`, dumbbell rack, plate tree, `gym_bench`, cable tower, mats, girder, fluoros and the magenta accent tube, exit door, pilasters. The opening and ENV-01 kits: brick, deck, cornice, ceiling fill, torches, thresholds. The boss rack, strut and pulley atlases, which are JI-1, unchanged. The boss ledge atlas plate rows, as the release plate. The entry gate art. The aftermath kit's `aft_heavy_bag` frames, as the hanging bags. The existing `mirror_crack` VFX. The actors in the mock-up are the approved boss, Carl and Donut sprites at gameplay scale.

## 5. Difficulty scores and routes

Scored with the [routing by difficulty](../07-agents/pixel-art-pipeline.md#routing-by-difficulty) (one point each: new design; native height above about 40 px; complex construction or moving parts; states beyond the readability set). This PR is the design step: the top tier drew every piece, and these pieces are the keys for production.

| Piece or set | Score | Points | Route for JUI2-ART |
| --- | --- | --- | --- |
| `gym2_flex_mural` | 3 | new design, 112 px, figure anatomy | **B + silhouette gate** |
| Hoist set: `gym2_jib`, `gym2_pallet_hung`, `gym2_pallet_landed` | 3 | new design, 96 and 48 px, rig with trolley, hook and chains | **B + silhouette gate** |
| Locker bank: intact, dented, toppled | 3 | new design, 64 px, three gameplay states | **B + silhouette gate** |
| `gym2_catwalk` | 2 | new design, 128 px | **B + silhouette gate** |
| `gym2_gallery` | 2 | new design, 48 px | B + silhouette gate |
| `gym2_track` | 2 | new design, 264 px wide deck with rail and stringer | B + silhouette gate |
| Vent hood: intact, torn | 2 | new design, 72 px, two gameplay states | B + silhouette gate |
| `gym2_roof_truss`, `gym2_duct_run`, `gym2_duct_elbow`, `gym2_duct_drop`, `gym2_post`, `gym2_wall_louvre` | 1 | tiled structure or a decal | **C** |
| Mirror states: cracked, shattered | 2 | 74 px, phase states (variants of `gym_mirror_bay`) | B (gate optional: variant) |
| `gym2_tyre_stack`, `gym2_tyres_scattered`, `gym2_bench_broken`, `gym2_bag_torn`, `gym2_bag_chain_stub`, `gym2_glass_floor`, `gym2_bench_dust_0..2`, `gym2_hanger_rod`, `gym2_bag_rail` | 1 | small variants or state pieces | **C** |

The room as a whole is part of a boss arena, but the boss's own art is not touched here. The route A rule for bosses applies to the Juicer sprite, not to these environment pieces.

## 6. Roles

- **Design:** top tier (Claude Opus): this spec, every piece above, the mock-up and the diagram.
- **Execution:** medium tier (JUI2-ART), from this spec.
- **Review:** an independent top-tier art review against this spec, including the silhouette gates in section 5.
- **Owner:** final art review of the finished result.
