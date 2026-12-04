# ZONE-DESIGN-A evidence

These images are the evidence for the [zone 1 and zone 6 design spec](../../02-art/zone-ossuary-baths-01-spec.md).

**The mock-ups are mock-ups, not production art and not gameplay evidence.** Every pixel in them is real art: the approved kit, danger-FX and actor atlases, plus the new ZONE-DESIGN-A grid sources. **There are no placeholder boxes.**

The pictures come from the art-preview lighting model (`scripts/env_kit_light.py`), not from a Bevy capture. The layouts are presentation data built in the script, not room files.

**Status:**

- Owner art review pending (design art and mock-ups).
- Owner lore review pending (zone names).

These mock-ups supersede `mockup_zone1_ossuary_breach.png` and `mockup_zone6_dry_baths.png` in [ENV-GUIDE-01](../env-guide-01/README.md).

## Files

| File | What it shows |
| --- | --- |
| `zone1_ossuary_breach_640x360.png` | Zone 1 (`act1_chase` as the Ossuary Breach): a native 640x360 view at x 480. It shows the breach landmark with `oss_breach_depth` between a torch-lit bay and the unlit bay 2 (burnt-out sconces, LR-6), with Carl and Donut on the walking line |
| `zone1_ossuary_breach_2x.png` | The same view at nearest 2x, with the mock-up header |
| `zone1_ossuary_breach_room.png` | The whole 3008 px room at 1x, with the Dozer coming out of the breach and Carl and Donut ahead of it (gameplay scale) |
| `zone6_dry_baths_640x360.png` | Zone 6 (`hazards` as the Dry Baths): a native view at x 0. It shows the brick entry with the warm torch, the tile wall, the bench on the first shelf, the pool-niche landmark under a cold lamp, and the first acid pocket |
| `zone6_dry_baths_2x.png` | The same view at nearest 2x |
| `zone6_dry_baths_room.png` | The whole 1152 px room at 1x, with Carl, Donut, two slimes, two goblins and two Rot Stickers on their ceiling surfaces |
| `pieces_contact_2x.png` | Every new grid at 2x, with its name, canvas and pivot (red dot) |
| `landmark_read.png` | The silhouette-gate input: `oss_breach_depth` and `bath_pool_niche` in their lit rooms without actors, at 1x, as a 1x value map, and at 2x |
| `layout_checks.json` | The machine checks behind the LR table below |

**The native zone 1 view shows no niche row.** The breach fills the wall section at 624..960. The niche rows sit in the other wall sections and can be seen in the room composite.

**Actors and positions** (room x, gameplay scale, approved atlases):

- **Zone 1:**
  - Carl at 1010 and Donut at 975.
  - The Dozer size study (frame 1) has its front at 888, coming out of the breach (the spawn at 690..888).
- **Zone 6:**
  - Carl at 112 and Donut at 80.
  - SLIME-01 at 280 and 800.
  - GOB-01 A at 380 and 952.
  - ROT-01 at 560 under the ledge and at 790 under the soffit.

## Layout rules (guide section 4.2), checked by eye on these images

The machine numbers come from `layout_checks.json`.

| Rule | Zone 1, Ossuary Breach | Zone 6, Dry Baths |
| --- | --- | --- |
| LR-1 Anchored | Pass. The torches are on pier faces and the chains hang from the arch rings. The timber sets, barricade and door stand on the deck, the alcove ledge is set in the wall, the niche rows are in wall sections, and the grit and threshold are on the deck | Pass. The lamps hang on rods from the ceiling underside. The bench and ledge sit on the shelf platform tops (the ledge on wall brackets), and the soffit hangs on the ceiling solid. The grates are in the deck, the pool niche stands on the deck's back edge, and the torch is on a bracket on the entry brick |
| LR-2 Whole | Pass. No arch ring is cut. The breach sits in the wall section between bays 1 and 2. The timber ends are edge pieces (`edge_ok`) | Pass. The pool niche is whole and the tile wall stops at the wall end |
| LR-3 Arch rhythm | Pass. Four bays of 304 px at a 640 px pitch, with a left margin of 320. The right-hand leftover is taken by the declared pier group (2736..2888) and the exit door | Not applicable (BD-TILE has no arch bays) |
| LR-4 One landmark | Pass. The breach with its depth is 192x218. It is in the main fight view (the chase starts there) and emits its far lamp, with pier torches 104 px away. It is not the `act1_shore` landmark | Pass. The pool niche is 160x144 and is in the first view. The cold lamp hangs directly over it. It is not the `dozer` or `ring_court` landmark |
| LR-5 Foreground | Pass. 6 foreground pieces (5 needed). Actor-band widths: timber ends 18, lips 2, `rubble_a/b` 0. Each piece covers at most 3.8 % of a view. Nothing overlaps the door or the spawn | Pass. 2 foreground pieces (2 needed), actor-band width 0, and nothing overlaps the acid rects or the spawns |
| LR-6 Torch spacing | Pass. 4 lit pier torches (bays 1 and 3), a minimum gap of 240 and at most 2 per 640. Bays 2 and 4 carry `torch_wall_unlit` (burnt-out sconces on the same mounts), one pair per 1280 px. The light sweep over the torch flames (radius 250) gives two unlit stretches of at least 400 px, as the 3008 px room needs: 842..1382 (540 px) and 2122..3008 (886 px). Only the cool gallery bounce of each dark bay's arch window falls inside them, as in the ENV-01 sample's unlit stretch. By eye the dark bays read as burnt out, and the barricade in bay 4 stays readable in its window's bounce | Pass. One torch (the entry). The room is under 1280 px, so the unlit-stretch rule does not apply |
| LR-7 Apertures empty (ENV-FIX-01) | Pass. 0 decal pixels across the 4 arch windows. The windows show only the gallery parallax, and the breach shows only its own interior | Pass. 0 decal pixels. The pool niche is opaque over its aperture |
| LR-8 Floor band dressed | Pass. Grit at an irregular pitch in two alternating shapes, plus the breach threshold and the steps. No bare run is longer than 320 px | Pass. Four grates and two acid pockets, no bare run longer than 320 px, no fixed pitch |
| LR-9 Zone kit | Pass. Only ENV-01, ENV-02, AREA-ACT1-01 and the new `oss_*` pieces; no pipes | Pass. Only the ENV-01 base and entry, AREA-HAZARDS-01B and the new `bath_*` pieces; no pipes, no magenta |
| LR-10 Backdrop type | Pass. BD-GALLERY: the gallery far and mid parallax, ground arch bays, no upper tier | Pass. BD-TILE: no parallax (blank strips) and the pool niche as the aperture. The drain mouth was dropped (spec ZDA-AD3) |
| LR-11 Gameplay clear | Pass by rect. No dressing overlaps the door, the exit or the spawn, and nothing new is collidable. The hash half does not apply to a mock-up; no sim file is touched | Pass by rect. The benches dress the platforms without adding a solid, and nothing overlaps the acid rects. The hash half does not apply |
| LR-12 Same light rules | Pass. All emitters come from pieces, with at most 22 lights per 640 px view (the limit is 30; the spec proposes an ENVR-01 cap of about 24) | Pass. At most 5 lights per view |

**Tone checks by eye:**

- **Zone 1:** the niches are empty and read as empty at 1x.
- **Zone 6:**
  - The room reads dry and clean.
  - The only teal is in the two acid pockets.
  - The tide line reads as a dry brown ring.
  - The pool niche reads as an empty tiled pool at 1x and 2x, beside Carl and Donut: its back wall is cream tile in shadow with grout one step darker (no grille read), and the two old water levels are soft pale limescale bands.
  - A chipped field tile reads as chipped glaze: a small light brick-tone corner notch, not a dark dot.
  - The goblins, slimes and acid read clearly against the green dado.

## Reproduce

Run from a clean tree, headless and silent:

```sh
bash scripts/export_assets.sh   # builds generated/art (run under xvfb-run -a)
python3 scripts/author_zone_design_a.py --check
python3 scripts/zone_design_a_mockups.py
```

**Checksums:** see `SHA256SUMS`. To verify, run `sha256sum -c SHA256SUMS` from this folder.
