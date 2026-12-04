# ENVR-01: room layout validator, report mode

**Status:** implemented in report mode; merged status and owner art review are tracked in the work order, not here. Work order [ENV-ROOMS-02](../../07-agents/env-rooms-02-workorder.md), slice ENVR-01. Rules: LR-1 to LR-12 of [the Floor 01 location guide](../../02-art/floor-01-location-guide.md), section 4. Presentation only: no simulation, golden, recording or hash reads any of it.

## What is here

| File | What it is |
| --- | --- |
| `baseline_violations.txt` | The known violations of the 20 rooms of the run, one line each: `room rule piece x y reason`. **436 lines.** `cargo test --lib room_layout_rules` fails on any violation that is not listed and on any listed line that no longer happens, so the file only shrinks. Duplicate lines count: two identical violations need two fixes. |
| `baseline_apertures.txt` | The pixel half of LR-7 (`scripts/check_room_apertures.py`): the ground arch windows that still show backwall or decal pixels, one line each. **11 lines.** Keyed by room and window centre; the pixel counts may move with the art. |
| `SHA256SUMS` | Checksums of the two baselines. |

## How to run it

- `cargo test --lib room_layout_rules` (plain `cargo test` runs it too, in well under a second).
- `bash scripts/check_room_layout.sh` runs the Rust test, dumps each room's composed layout to `generated/envr01/layouts` and runs the pixel half over it (the atlases must be exported first, `scripts/export_assets.sh`).
- A re-layout slice that fixes rooms regenerates the baseline on purpose: `ENVR_UPDATE_BASELINE=1 cargo test --lib room_layout_rules` and `python3 scripts/check_room_apertures.py generated/envr01/layouts --write-baseline docs/evidence/envr-01/baseline_apertures.txt`, and reviews the diff (lines may only be removed).

## Violations per rule and per room

| Room | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `act1_chase` | 6 | 22 |  |  | 1 | 16 | 1 | 1 |  |  |  |  | 47 |
| `act1_shore` |  |  |  | 1 | 1 | 6 |  | 1 |  |  |  |  | 9 |
| `act1_guild` |  |  | 1 | 1 | 1 | 4 |  | 1 |  | 3 | 1 |  | 12 |
| `corral` |  |  | 5 | 1 | 1 | 13 |  | 1 |  | 3 |  |  | 24 |
| `rest_refuge` | 3 | 6 | 4 | 2 | 1 | 3 | 10 | 1 |  | 3 |  |  | 33 |
| `warren` |  |  | 1 | 1 | 1 | 15 |  | 1 |  | 3 |  |  | 22 |
| `hoarder` |  |  | 1 | 1 | 4 | 8 |  | 1 |  | 3 | 1 |  | 19 |
| `boiler` | 12 |  | 3 | 1 | 1 | 4 |  | 1 |  | 3 | 1 |  | 26 |
| `dozer` | 9 |  | 1 | 1 | 1 | 12 | 1 | 1 | 1 | 3 |  |  | 30 |
| `yard` | 5 | 3 | 1 | 1 | 1 | 15 |  | 1 |  | 3 |  |  | 30 |
| `hazards` |  |  | 3 | 1 | 1 | 3 |  | 1 |  | 3 |  |  | 12 |
| `ring_court` | 2 | 11 | 2 | 1 | 1 | 10 | 1 | 1 |  |  |  |  | 29 |
| `ring_split` |  | 4 | 3 | 1 | 1 | 2 |  | 1 |  | 1 |  |  | 13 |
| `rest_camp` | 1 |  |  | 1 | 1 | 7 |  | 1 |  | 1 |  |  | 12 |
| `trog_run` |  | 1 | 4 | 1 | 1 | 17 | 2 | 1 |  |  |  |  | 27 |
| `trog_strength` | 1 |  | 1 | 1 | 1 | 8 | 1 | 1 |  | 3 |  |  | 17 |
| `juicer` | 5 | 2 |  | 1 | 1 | 6 |  |  |  | 3 |  |  | 18 |
| `rest_aftermath` |  |  | 1 | 1 | 1 | 10 | 1 | 1 |  | 3 |  |  | 18 |
| `mastery` |  | 1 | 5 | 1 | 1 | 7 | 2 | 1 | 1 | 3 |  |  | 22 |
| `bos` | 7 |  |  | 1 | 1 | 3 |  | 1 | 2 |  | 1 |  | 16 |
| **All 20** | **51** | **50** | **36** | **20** | **23** | **169** | **19** | **19** | **4** | **41** | **4** | **0** | **436** |

The counts are lines of `baseline_violations.txt`. Rule columns are the numbers of LR-1 to LR-12.

| Rule | What a line says |
| --- | --- |
| LR-1 anchored | a floor piece off the deck, a ceiling piece off the ceiling, a wall piece off the wall or over an aperture, a pipe run that does not reach a real support (a solid or an anchored structural piece; a collar or flange at its end must touch one), a flange, bracket or valve wheel on such a run (the floating pipes of `boiler`, `dozer` and `yard`) |
| LR-2 whole | a structural piece cut by the room edge or by a solid it is not designed to meet: a drawn solid, a soffit or a wall opening (the half-arches of `ring_split` are cut by the `ring_soffit` run; `act1_gallery_breach` cuts two arch rings in `act1_chase`); a girder over a pier is not a cut (ENVR-AD8) |
| LR-3 arch rhythm | uneven bay pitch, unequal end margins, or more upper tiers than the backdrop allows |
| LR-4 one landmark | no landmark declared (it is not a kit piece yet), placed 0 times, too short, or out of view |
| LR-5 foreground | too little foreground per 640 px (none anywhere today), or foreground wide in the actor band (the hoarder rubble) |
| LR-6 torches | a light pool at a pier torch (the composer still adds one at every pier torch, against the catacomb kit's grammar B; reported, not fixed here), torches too close or too many per view, no unlit stretch, more than 24 static lights in a view |
| LR-7 apertures empty | a blind arch (backwall tiles inside a ground window) or a backwall decal drawn over a window |
| LR-8 floor band | a bare run of floor band longer than 320 px (every room but `juicer`), or a decal repeated at one pitch |
| LR-9 zone kit | a piece outside the zone's kit list, or magenta light outside zone 9 (the `bos` accent tubes) |
| LR-10 backdrop | the parallax strips or arch rings do not match the declared backdrop type (the one gallery recipe everywhere) |
| LR-11 gameplay clear | a prop in a drawn solid, or foreground over the exit, a door, a hazard telegraph or an enemy spawn column |
| LR-12 same light rules | more than `MAX_LIGHTS` (64) lights reach a 640x360 view (never today: the 24-light cap of LR-6 is the working budget) |

## Blind bricked arches

The blind ground arches (backwall tiles in a window that reaches the floor back line) are LR-7 lines in both halves; the Rust half reports the arch and the pixel half the visible pixels. The work order named `mastery`, `trog_run`, `rest_aftermath` and `act1_chase`; the validator also finds `dozer` (AREA-POLISH-01 bricks one bay on purpose, `R2_dozer`), `ring_court`, `trog_strength` and `rest_refuge`:

| Room | Windows (pixel half) | Rule lines |
| --- | --- | --- |
| `act1_chase` | 1 (x 664) | LR-7, and LR-2 where `act1_gallery_breach` is drawn across two arch rings |
| `mastery` | 2 (x 568, 936) | LR-7 |
| `trog_run` | 2 (x 296, 1304) | LR-7 |
| `rest_aftermath` | 1 (x 632) | LR-7 |
| `dozer` | 1 (x 504) | LR-7 |
| `ring_court` | 1 (x 200) | LR-7 |
| `trog_strength` | 1 (x 840) | LR-7 |
| `rest_refuge` | 2 (x 232, 984) | LR-7 (bricks, and the wainscot decals drawn over the window) |

ENV-ROOMS-02 resolves them. Every other ground window shows 112 to 184 visible brick pixels at its rounded arc edge: the composer clears whole 16 px cells (ENVR-AD7 tolerates 256 px).

## Adopted defaults (data in `assets/data/floor01/room_layout_v1.json`, `adopted`)

| Id | Decision |
| --- | --- |
| ENVR-AD1 | The support kind is the contract field `anchor_kind`: every contract piece already has an `anchor` field (the pivot `[x, y]` inside the piece), so the guide's `anchor` cannot share the name. `structural` and `edge_ok` keep their guide names. |
| ENVR-AD2 | LR-6 caps the static lights that reach a 640x360 view at 24 (the zone 1 and 6 spec), under the `MAX_LIGHTS` (64) of LR-12. |
| ENVR-AD3 | A floor piece stands on the deck: its bottom lies from the deck's back edge (the 20 px `deck_top_px`) to the walking line, 1 px tolerance, or on another floor piece. |
| ENVR-AD4 | The main fight view is the 640 px window centred on the mean x of the sidecar's roster; the first view is centred on the spawn. |
| ENVR-AD5 | `edge_continues` is empty for every room and `landmark` is null where the landmark is not a kit piece, until the re-layout slices decide. |
| ENVR-AD6 | The zone kit lists follow the guide's section 3.2; the AREA-POLISH-01 kit stays allowed in zones 5 and 10. |
| ENVR-AD7 | LR-7 looks at ground windows (upper tiers are blind by design, LR-3 counts them) with a tolerance of 4 tiles (Rust) and 256 pixels (pixel half); LR-11 means solids that a collision tile draws and foreground pieces over the gameplay rects. |
| ENVR-AD8 | LR-2 is the guide's scope (the room edge and solids, which include soffits and wall openings drawn over an arch); LR-1 walks each pipe run back to a real support and checks fittings against their run. |

## How the data fields were filled

`scripts/piece_layout_fields.py` holds the rule table and the overrides for the three piece fields; the committed contracts carry them (`python3 scripts/piece_layout_fields.py check` proves it), and the authoring scripts re-emit them, so a regenerated contract keeps them. The atlas export does not read the contracts: `scripts/export_assets.sh` output is byte-identical.
