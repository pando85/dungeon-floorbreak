# Common goblin idle key, method C: reduce the approved concept, then clean up by hand (ART-METHOD-01)

**Status:** a method-test key for the drawing-method bake-off. **Not approved art, not wired into any manifest or the game**, not a replacement for `goblin_a_h36` or `goblin_b_h36`. Owner review decides whether the method is used.

**Provenance change, read this first.** The [GOB-01 spec](../../../../../docs/02-art/gob-01-goblin-spec.md) records that the concept references "were used for mood only; no pixel is traced or derived from them". This key does the opposite on purpose: its starting pixels are a machine reduction of the approved lineup image. That image is an owner-approved, AI-generated concept committed with a SHA-256 manifest (`assets/concept/floor-01/enemies/manifest.json`); nothing but that repository file was used. Publication rests on the owner-reported `ART-PUBLICATION-ALL-V1` record in the [rights register](../../../../../docs/04-production/rights-and-release.md): not independently verified, no reuse licence, no game or asset-pack distribution right.

## Files

| File | What it is |
| --- | --- |
| `goblin_h36_idle_reduce.recipe.json` | The `pixelart-reduce-v1` recipe: every parameter of the reduction |
| `goblin_h36_idle_reduce_raw.grid.json` | The unedited tool output of that recipe; `tests/test_pixelart_reduce.py` pins it byte for byte |
| `goblin_h36_idle_reduce.grid.json` | **The final key**: one frame, layers `body` and `weapon`, canvas 64 x 56, pivot [28, 55], 36 px opaque height, contact row 55, authored facing right, 20 colours. Weapon: a pineapple on a stick |
| `goblin_h36_idle_reduce_club.grid.json` | The same body with the concept's spiked club on the `weapon` layer (16 colours), for comparison only |

`scripts/pixel_grid_to_ase.py lint <grid> --strict --expect-height 36` exits 0 for both finals; `python3 -m scripts.pixelart holes` finds no enclosed pocket. No `.ase` is built and nothing is exported.

## The reduction, exactly

1. **Source:** `assets/concept/floor-01/enemies/floor01-enemy-lineup-approved.png`, SHA-256 `22e44bcb4e336e07b5041c36b802c7a8d56e9ccd921b3519c201f3ec42779378` (checked by the tool). Figure: the "GRUNT" of the goblin panel.
2. **Crop:** `[36, 176, 200, 304]` (x0, y0, x1, y1, exclusive end). No pre-filter.
3. **Background removal:** a flood from the crop edge through pixels within Oklab distance 0.045 of four sampled panel colours, with a 3 x 3 brush; the ground shadow below y 297 dropped as a rectangle; islands under 12 px dropped. Figure box in the source: x 43 to 189, y 184 to 296.
4. **Proportions:** literal, one scale (about 3.14 source px per cell). The concept head is already half the figure.
5. **Downscale:** `group`: every source pixel mapped to the nearest palette colour in Oklab, a cell takes the heaviest material, then the shade of that material nearest to the mean of its pixels. Weights: tooth white 2.5, eye yellow 2, red 1.3. Coverage 0.5. No dithering, no antialiasing, no partial alpha, no outline reconstruction, no despeckle.
6. **Palette:** the 20 keys of `goblin_b_h36.grid.json` (variant B has the bandana reds), each with the concept colours that mean it (`match` in the recipe); the leaf keys are not mapped to.

Tried and looked at before choosing: nearest, area, mode and group downscale; median 3 and 5; a 24-colour pre-posterise; half-cell sampling phases; dark outline reconstruction; coverage 0.35.

## The hand clean-up

Six looks at 1x and 3x in four real room views (torch-lit brick, mid brick, navy tile, dark arch and lit stone) and at 9x on grey and navy. The concept is only about 113 px tall, so one sprite pixel is three source pixels and the raw is a blur with the right masses in the right places. Every row was repainted over the raw layout:

- **Head:** bald crown, bandana with one fold and a lighter top plane, knot and two tails behind the ear, both ears with a dark inner, a lit brow ridge, slanted brows, a three-pixel near eye and two-pixel far eye with pupils, hooked nose with a nostril, a nine-pixel mouth with offset upper and lower teeth and a tongue, jutting chin.
- **Body:** near arm and fist, far arm reaching to the stick with a shade break at the wrist, chest and belly planes, belt with a ring buckle, ragged loincloth, short bowed legs, big feet with lit toes.
- **Outline:** a one-pixel plum outline on the sides and underside was added by a one-off helper pass and then corrected by hand; the lit top of the crown has none, so the height stays 36.
- **Removed from the concept:** the red-handled blade in the near fist and the ground shadow. The neck cord is kept as three dark pixels.
- **Weapon:** the spec's canon is "a pineapple on a wooden stick. It is not a studded or metal club", while the approved lineup shows a spiked club. The final key carries the pineapple (drawn new, in the existing pineapple and leaf keys); the `_club` file keeps the concept's club so the owner can see both. Either is one layer.

**Facing.** The concept grunt is three-quarter to the right with the body almost front-on; the key keeps that turn (the nose and the weapon lead) and is mirrored by the runtime rule to face Carl. It was not turned to the profile the current goblin has. Body width without the weapon is about 33 px against the 24 x 38 standing box.

**How much is the tool and how much is the hand.** Of the final key's 981 opaque pixels, 88 % lie inside the raw silhouette and 32 % still carry the raw's palette key in the same cell. The masses and proportions are the tool's; every readable feature is hand-placed.

## Palette changes against `goblin_b_h36`

| Key | Change | Why |
| --- | --- | --- |
| `P` red_light | new, `#d8463a` | the lit top plane of the bandana |
| `u` rag_light | not used | the concept grunt wears a loincloth, not the leather vest |

All other keys and values are unchanged; 20 colours, the spec's cap.

## Lint and validator notes

- Strict orphan rule: the dark gaps between the teeth are `K` instead of `mouth_dark` (single `mouth_dark` pixels are orphans), and toe, ear-tip and fist highlights are two pixels instead of one. None hurts the picture.
- V17 (enclosed pockets): the gap between the bandana tail and the jaw is filled with `K`, and the stick stub ends just below the fist so that no pocket is sealed between forearm, stick and thigh.

## Engine check

The pineapple key was pasted into every cell of the exported `goblin_a_h36` atlas and the club key into `goblin_b_h36`, in a git-ignored `generated/art` (no manifest change, restored afterwards), and captured from the release `floor01_scene` binary run from this worktree, headless and silent, in the Goblin Boiler at the same ticks as captures of the current atlases. Both draw, flip, light and cast their shadow like the current sprite. Only the idle key exists, so every animation showed it.

## Who did what

One top-tier Claude agent (Fable 5.2), as arm C of the bake-off, wrote the tool, chose the reduction and did the whole clean-up. No independent review has taken place.
