# Carl idle key, method C: reduce the approved concept, then clean up by hand (ART-METHOD-01)

**Status:** a method-test key for the drawing-method bake-off. **Not approved art, not wired into any manifest or the game**, not a replacement for `carl_h52*.grid.json`. Owner review decides whether the method is used.

**Provenance change, read this first.** Every earlier Carl master records that "no pixel of the concept board was copied, traced or quantised". This key does the opposite on purpose: its starting pixels are a machine reduction of the approved concept image. The concept is the owner's own AI-generated, owner-selected image, committed with its own [provenance](../../../../concept/carl/approved/provenance.md); nothing but that repository file was used. Publication of this derived production art rests on the same owner-reported `ART-PUBLICATION-ALL-V1` record in the [rights register](../../../../../docs/04-production/rights-and-release.md): not independently verified, no reuse licence, no game or asset-pack distribution right. If the method is adopted, the rights register should say that production pixels may be derived from the approved concept images.

## Files

| File | What it is |
| --- | --- |
| `carl_h52_idle_reduce.recipe.json` | The `pixelart-reduce-v1` recipe: every parameter of the reduction |
| `carl_h52_idle_reduce_raw.grid.json` | The unedited tool output of that recipe (`python3 -m scripts.pixelart reduce`); `tests/test_pixelart_reduce.py` pins it byte for byte |
| `carl_h52_idle_reduce.grid.json` | The final key after the hand clean-up: one frame, one layer, canvas 48 x 56, pivot [25, 55] (the locomotion master's canvas and pivot), 52 px opaque height, contact row 55, facing right, 25 colours |

`scripts/pixel_grid_to_ase.py lint carl_h52_idle_reduce.grid.json --strict --expect-height 52` exits 0 (no orphan, no isolated pixel). `python3 -m scripts.pixelart holes` finds no enclosed pocket. No `.ase` is built and nothing is exported.

## The reduction, exactly

1. **Source:** `assets/concept/carl/approved/Carl_Concept_Approved_v1.png`, SHA-256 `b90fb91c3995449cd4a3c909c8407e767de3c706bcc4910c9ef1d7a69de50e31` (checked by the tool before it reads a pixel). Figure: stage I "Survivor".
2. **Crop:** `[40, 190, 260, 645]` (x0, y0, x1, y1, exclusive end).
3. **Pre-filter:** a 3 x 3 median on the crop.
4. **Background removal:** a hand-placed lasso polygon of 33 points a few pixels outside the figure (in the recipe), then a flood from the lasso edge and one seed between the legs through pixels within Oklab distance 0.05 of eight sampled wall and floor colours, done with a 3 x 3 brush so it cannot leak through the figure's outline; islands under 30 px dropped. Figure box in the source: x 62 to 248, y 199 to 634.
5. **Proportions:** two bands. The head (above y 289) is sampled 1.5 times larger than the rest about x 165; the body keeps the total at 52 rows and is sampled 1.22 times wider than literal. The literal reduction has a 10 px head and reads slim at 1x; this is the tool's way to the big-haired, stocky sprite read, and it is still tool output.
6. **Downscale:** `group`, about 9.25 source px per cell. Every source pixel is mapped to the nearest palette colour in Oklab; a cell takes the heaviest material (palette group), then the shade of that material nearest to the mean of its pixels. Weights: eye white 3, pin yellow 2, heart red 1.5. Coverage threshold 0.5. No dithering, no antialiasing, no partial alpha.
7. **Palette:** the 23 keys of `carl_h52_locomotion.grid.json`, each with the list of concept colours that mean it (`match` in the recipe); `pupil` is not mapped to. No outline reconstruction and no despeckle in the chosen recipe (both exist in the tool and were looked at).

Tried and looked at before choosing: nearest, area, mode and group downscale; median 3 and 5; a 24-colour median-cut pre-posterise; lightness-weighted mapping; dark-only and full outline reconstruction; despeckle; head scale 1.0, 1.2, 1.34, 1.5 and 1.6 with body widths 1.0 to 1.3, the last set compared at 1x in the scene.

## The hand clean-up, pixel by pixel in the scene

Eight edit passes on top of the raw grid, each followed by a look at 1x and 3x in four real room views and at 9x on grey and navy:

1. **Silhouette.** Near shin and Croc 1 px in and far toe shortened (narrower stance); hair mass enlarged with tufts; the reduction's white specks on the back edge replaced by a deliberate rim light.
2. **Clusters.** Every row from the shoulders down repainted inside the raw silhouette: jacket planes, seam between sleeve and body, forearm, watch, fist, chest and belly, waistband, boxers with four clean hearts, both legs, Crocs.
3. **Neck and face.** Popped collar over the neck, jaw line, ear; eyes as white plus a two-row pupil looking right; open mouth.
4. **Rim and build.** Rim light kept only on the shoulder, collar and cuff; thicker thighs and calves; plain 2 x 2 pin.
5. **Bulk.** Rounder, wider near shoulder and sleeve; a soft belly that pushes the far panel; jagged hair back.
6. **Pixel polish.** Stray single shades joined to clusters, baggier boxer hem, three-pixel watch, Croc holes.
7. **Expression.** Forehead shown under the fringe and the brows raised clear of the eyes (stage I: surprised, irritated).
8. **Crocs.** One pixel longer each with a taller toe box.

**Removed from the concept, as its provenance requires:** the heavy stubble, the abdominal definition and highlights (one soft belly highlight and two short pec underlines remain; no six-pack), the jacket studs and pocket hardware. There is no cigarette on the stage I figure. Chest hair and the navel were left out as noise at 1x.

**Facing.** The concept figure already stands three-quarter to the right with the near arm on the left, as the game masters do. The turn was kept, the stance narrowed to the pivot and the eyes turned to the facing side. Nothing was mirrored.

**How much is the tool and how much is the hand.** Of the final key's 876 opaque pixels, 91 % lie inside the raw silhouette and 99 % of the raw silhouette is still opaque, so the gesture, proportions and placement are the tool's. 38 % still carry the raw's palette key in the same cell (29 % the same RGBA, because the jacket ramp changed). The face, the hair clusters, the hearts, the hands and all edges are hand-placed.

## Palette changes against the 23-key master palette

| Key | Change | Why |
| --- | --- | --- |
| `J` jacket_shadow | `#251a2e` to `#1a1016` | near-black leather (bible), separates from navy and blue walls by value and temperature |
| `j` jacket_base | `#352540` to `#30212a` | same |
| `T` jacket_sheen | `#5a4068` to `#5e4244` | warm worn-leather highlight instead of violet |
| `Y` jacket_glint | `#9478a8` to `#b7aad0` | now the edge light on shoulder, collar and cuff, so the jacket holds against dark walls |
| `B` jacket_warm | new, `#8a553c` | torch-side and worn-edge warmth (far shoulder, cuff) |
| `O` croc_hole | new, `#7c1866`, accent | the single-pixel Croc holes |

All other keys are unchanged. 25 colours.

## Lint and validator notes

- The strict orphan rule (a non-accent pixel needs a same-key 8-neighbour) cost three things: the single-pixel navel was dropped, a one-pixel forehead highlight was merged, and the Croc holes needed their own accent key instead of reusing `croc_shade`. None hurts the picture at 1x.
- The raw reduction fails the same rule by design (dozens of orphans): it is a starting point.

## Engine check

The final key was pasted into every cell of the exported `carl_book1_h52_locomotion` atlas in a git-ignored `generated/art` (no manifest change, restored afterwards) and captured from the release `floor01_scene` binary run from this worktree, headless and silent, in two rooms at the same ticks as captures of the current atlas. The key draws, lights and casts its shadow like the current sprite. Only the idle key exists, so every animation showed it.

## Who did what

One top-tier Claude agent (Fable 5.2), as arm C of the bake-off, wrote the tool, chose the reduction and did the whole clean-up. No independent review has taken place.
