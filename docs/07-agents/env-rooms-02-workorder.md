# ENV-ROOMS-02 work order: Floor 1 rooms as places

**Status:** scheduled; design adopted (orchestrator defaults); owner art review pending; owner lore review pending. Design: [the Floor 01 location guide](../02-art/floor-01-location-guide.md) (ENV-GUIDE-01). Source: the owner feedback of 2026-12-04 quoted there ("The art of the scenarios feels weird and random... we have to fix the background but also there are scenarios that are not well defined." and "The juicer scenario looks cool but we need a bigger one with more interaction with the room.").

**Prerequisite:** ENV-FIX-01 (`fix/env-aperture-mask`: bricks in the arch windows, doubled torches) is merged first. Every slice below starts from main after it.

**For every slice:** a medium-tier agent executes (AGENTS.md, model routing), an independent top-tier review follows, and art goes through the [routing by difficulty](pixel-art-pipeline.md#routing-by-difficulty). Speed mode applies: the PR body carries the status, the orchestrator updates the backlog. Headless and silent runs only. **Presentation-only slices** (everything except JUI2-SIM) must keep every golden, eval log, recording, `COMBAT_STATE` hash, room hash, sidecar hash and `MANIFEST_HASH` (`0x5d73_ab84_38b3_879c` at the time of writing) byte-identical and print the proof in the PR body. A slice that needs a geometry change stops and asks for a sim slice instead.

**Order:** ENVR-01, then ENVR-02, then the kits and re-layouts in the order below (a re-layout batch waits for the kits it names). JUI2-SIM may run in parallel with the re-layouts after ENVR-01; JUI2-ART waits for JUI2-SIM.

## ENVR-01: the room layout validator

- **Scope:** add the optional piece fields (`anchor`, `structural`, `edge_ok`) to the kit contracts' piece schema and fill them for every existing piece; add `assets/data/floor01/room_layout_v1.json` (per room: `zone`, `backdrop`, `landmark`, `foreground_min`, `edge_continues`, `unlit_exempt`; the per-zone kit allowlist) from the guide's section 3; add a Rust test `room_layout_rules` that composes all 20 rooms the way the game does (the `f01_boiler::compose_kit_hooked` path used by the ignored `dump_ring_layouts` helper) and checks LR-1 to LR-12 of the guide's section 4.
- **Report mode first:** the test writes one line per violation (`room rule piece x y reason`) and compares with a checked-in baseline `docs/evidence/envr-01/baseline_violations.txt`; it fails on any violation not in the baseline and on any baseline line that no longer happens (the baseline may only shrink, and each slice shrinks it on purpose).
- **Acceptance:** the test runs in `cargo test` (not ignored) in under 30 s; every rule has a planted-violation unit test (a hand-built layout that breaks it, and one that passes); the baseline lists at least the known defects (the floating pipes of `dozer` and `yard`, the half-arches of `ring_split`, the bare floor bands, no landmark or foreground anywhere); LR-7's pixel half uses the Python kit renderer (`scripts/env_kit.py`, `scripts/env_kit_light.py`) in a script `scripts/check_room_apertures.py` with a test.
- **Pins:** presentation only; all hashes byte-identical.
- **Route:** no art. Medium tier.

## ENVR-02: backdrop types in the composer

- **Scope:** `camera_lab::layout::compose` reads the room's backdrop from `room_layout_v1.json` and builds the eight types of the guide's section 3.1 (parallax strips, aperture kinds, upper tiers); the hard-wired `gallery_far` / `gallery_mid` and the fixed-x workshop pipes go away. Types whose new art does not exist yet use the existing pieces that fit and leave the parallax empty (BD-VAULT, BD-TILE, BD-PENS and BD-INTERIOR have no far parallax by design). No room is re-dressed beyond the backdrop.
- **Acceptance:** LR-3 and LR-10 pass for all 20 rooms (removed from the baseline); the fixed-x pipe flavour is gone so the `dozer` and `yard` LR-1 pipe lines leave the baseline; a "before and after" contact sheet of the 20 rooms (the ENV-GUIDE-01 sheet is the before) in `docs/evidence/envr-02/` with `SHA256SUMS`.
- **Pins:** presentation only.
- **Route:** no new art. Medium tier.

## Zone kits

Each kit follows the [pixel-art pipeline](pixel-art-pipeline.md): editable sources on `floor01-catacomb-v2`, deterministic export, a kit contract with the new piece fields, 1x and 2x contacts, palette and bounds validators. The difficulty score decides the route (C: medium tier from the spec; B: top-tier keys then medium tier; plus the silhouette gate where a new landmark design is drawn). As the pipeline's [routing by difficulty](pixel-art-pipeline.md#routing-by-difficulty) says, a score of 0 or 1 takes route C and a score of 2 or more takes route B plus the silhouette gate.

| Slice | Zone | New pieces (guide section 3.2) | Difficulty and route | Acceptance targets |
| --- | --- | --- | --- | --- |
| **K-OSSUARY** | 1 | `oss_niche_row`, `oss_rubble_lip`, `oss_breach_depth` | 2, route B plus a silhouette gate on the breach (the act1_chase landmark) | the niche row reads as empty niches at 1x (no remains drawn); the rubble lip passes LR-5's 24 px actor-band width; the breach interior shows depth, not flat black |
| **K-PENS** | 2 | `pen_post_fg`, `pen_trough` | 1, route C | posts read as foreground at 1x; ember-pool light data in the kit contract |
| **K-UNDERCROFT** | 4 | `vault_bricked_bay`, `vault_rack`, `burrow_mouth_a/b`, `vault_bulb` | 2, route B plus a silhouette gate on the rack | the burrow mouths replace the black blob holes; the bulb emits a light through the ENV-01 contract; the rack sits on the floor (LR-1) |
| **K-WORKS** | 5 | `works_girder_h`, `works_window_high`, `works_far`, `yard_far`, `yard_mid`, `yard_crane_hook`, `scrap_heap_fg_a/b` | 3, route B plus a gate on the crane hook (the yard landmark) and the scrap far strip | every pipe and girder end anchored (LR-1); the parallax strips tile seamlessly at 0.35 and 0.6; no pipes outside zone 5 (LR-9) |
| **K-BATHS** | 6 | `bath_tile_wall`, `bath_pool_niche`, `bath_bench`, `bath_drain_grate` | 3, route B plus a gate on the pool niche (the landmark) | dry and clean (ADR-0007 locks: no sewer or toxic look); the acid teal stays only in the hazards 01B pockets; the bench tops dress the existing shelf platforms without changing collision |
| **K-GYMBACK** | 8 | `gymback_locker_row`, `gymback_concrete_patch` | 1, route C | no magenta (zone 9 only) |
| **K-BALL** | 10 | `ball_cloak_rail`, `ball_service_door` | 2, route B plus a gate on the rail (the mastery landmark) | reads as a cloakroom at 1x; no floor-end show lighting |

**Pins for every kit:** presentation only; the kit adds pieces, it places none in a room (the re-layouts do).

## Room re-layouts (batches of about four rooms)

Each batch re-lays its rooms to the guide's section 3.3 row (backdrop, landmark, kit pieces, foreground, dressed floor band), removes them from the ENVR-01 baseline (all twelve rules pass for those rooms) and adds a `docs/evidence/envr-rN/` folder: per room a 1x and 2x still from the real binary at the room's start view and its main fight view (xvfb, `--no-audio --no-save`), the before still next to it, and `SHA256SUMS`.

| Slice | Rooms | Needs | Notes |
| --- | --- | --- | --- |
| **ENVR-R1** | act1_chase, act1_shore, act1_guild, corral | ENVR-02, K-OSSUARY, K-PENS | act1_chase: the black blob holes become the torn gallery breach and rubble; act1_guild to BD-INTERIOR |
| **ENVR-R2** | rest_refuge, warren, hoarder, boiler | K-UNDERCROFT, K-WORKS | rest_refuge and boiler already read as places: rules only, no redesign |
| **ENVR-R3** | dozer, yard, hazards, ring_court | K-WORKS, K-BATHS | dozer: no free-floating tile block or pipe; hazards: the bare wall becomes the tiled bath hall |
| **ENVR-R4** | ring_split, rest_camp, trog_run, trog_strength | K-GYMBACK | ring_split: whole arcs only (LR-2) |
| **ENVR-R5** | rest_aftermath, mastery, bos | K-BALL | the juicer is re-laid by JUI2-SIM and JUI2-ART |

**Pins:** presentation only. **Acceptance for the last batch:** the ENVR-01 baseline file is empty, and a final 20-room contact sheet sits next to the ENV-GUIDE-01 "current" sheet for the owner's art review.

## JUI2-SIM: the Juicer arena v2 simulation and room

- **Design:** the guide's section 5, **revision 2** (JUI2-DESIGN): the room is 1600 x 720, JI-1 is unchanged in play and look, and JI-6 to JI-11 (with the upper tier: JI-10 the running track, JI-11 the vent hood), the flush rule and the reachability rule are new. The mock-up and the annotated diagram in `docs/evidence/jui2-design/` show every position.
- **Scope:** the 1600 x 720 room (`assets/levels/f01_late/juicer` room data and sidecar: walking line 628, ceiling 352, the solids and one-way decks of the section 5.2 element table), the arena block of `brute_boss_f01.json` moved to the new walls (320 and 1568, spawn 1236), the `gym_v2` block with every JUI2-Q default as data (Q1 to Q24), the wide-arena camera (`auto`, the BOS-C machinery: bounds clamp to x 288..1600 after the gate, the hashed 640 fairness frame with BOSC-AD-SEEN, the 2P leash 448, the JUI2-Q20 vertical framing), the charge run cap and skid, JI-1 moved by +288 px with nothing else changed, JI-2 the hoist (the `rack.right` design as a `FallingMass` on a catwalk), JI-3 the bags, JI-4 the benches (44 px), JI-5 the mirror phase state, JI-6 the locker bank (three states, a stopper and shockwave blocker, the Juicer cannot walk past it while it stands), JI-7 the tyre stack, JI-8 the gallery (reachable only from the locker top), JI-9 the jib, JI-10 the running track (a one-way deck at 224, reachable only from the gallery, flushed at the gallery post), JI-11 the vent hood (intact or torn; holds its hero through one flush, then torn), the reachability predicate (JUI2-Q19) and the flush rule (JUI2-Q18), the AI rules of section 5.5. Art: place the `floor01_gym2` kit pieces from JUI2-DESIGN (state pieces keyed by the sim state); greybox blocks only where a piece is still missing. The v1 room stays reachable with the QA flag `--juicer-v1` and keeps its goldens.
- **Tests:** a unit test per interaction (tell, effect, counterplay, phase hook, re-arm limits), including the locker states (two stops or pounds topple it), the tyre scatter, the gallery and the track closing to new climbers when the lockers topple, the upper-tier chain (floor, 64, 144, 224: each step within Carl's 80, both heroes reach the track), the vent hood (a hero in an intact hood survives one flush, the hood tears, the next flush shakes him off; no re-arm), and the jump routes of section 5.4.1 with the real jump numbers (each "yes" reachable, each "no" not); the reachability predicate (32 px surfaces reachable, the far side of a standing bank not); the flush rule (150 ticks, the post per structure, one pound at the gallery post clearing the gallery and the track, shake-off with 0 damage, not during a JI-2 drop in progress, counter reset); the device-damage budget test (all devices used: 13 damage); M1 to M3 solo AI clears with devices disabled (regression); an AI scenario where an AI Donut drops the hoist on a stunned Juicer; an AI scenario where the AI holds behind the standing lockers against a charge and steps onto a bench against a shockwave; a test that the AI never stands on the locker top, the gallery, the track, the vent hood or the jib; determinism (two runs, same hash; window hash equals headless hash at 1280x720, 1920x1080 and 1280x800); the fairness test (no charge tell starts off the 640 frame).
- **Pins, re-pinned deliberately and listed in the PR body:** the Juicer room and sidecar hashes, the boss state hash and the Juicer goldens, the `f01-run` goldens and recordings that cross the juicer room, and `MANIFEST_HASH` if the room manifest changes. Every other golden byte-identical with proof. New behaviour on by default.
- **Evidence:** `docs/evidence/jui2-sim/`: stills at the 960 and 640 rests, a GIF per interaction (including the flush on each perch), the AI hoist scenario GIF, `SHA256SUMS`.
- **Route:** gameplay; medium tier from this spec; independent top-tier review; merged as "merged, game-feel review pending". Horizon check: the guide's section 5.7.

## JUI2-ART: the Juicer arena v2 art

- **Scope:** production of the guide's section 5.9 from the JUI2-DESIGN design art: build on the `floor01_gym2` sources (`scripts/author_gym2.py`, `assets/source/props/floor01/gym2_*`) and the [art spec](../02-art/floor-01-gym2-arena-art-spec.md); finish the pieces to the spec's acceptance targets, the reception and lane dressing at 1600 x 720 to the guide (one landmark: the mirror wall with the mural), replacing any greybox blocks left by JUI2-SIM.
- **Route:** a boss arena set with state-keyed hero keys: **route B plus the silhouette gate** on the mural wall, the hoist set (jib, pallet) and the locker bank, route B on the catwalk, route B plus a gate on the running track and the vent hood (intact, torn), route C on the roof truss, the duct pieces, the post and the louvre, route C on the small state pieces (the scores are in the art spec); the JUI2-DESIGN pieces are the top-tier keys; medium-tier production; independent top-tier art review.
- **Acceptance:** the mural has no likeness of a real person and no lettering; magenta only in the accent tube; the mirror, locker, tyre, bench, bag and hoist states read at 1x in P1, P2 and P3; LR-1 to LR-12 pass for the juicer room; presentation only after JUI2-SIM (no hash moves).
- **Evidence:** `docs/evidence/jui2-art/`: contacts at 1x and 2x, the three phase stills at 960 and 640, `SHA256SUMS`.
