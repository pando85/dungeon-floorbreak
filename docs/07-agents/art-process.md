# Art process: how a room, character, animation or effect is designed, drawn, reviewed and accepted

**Status:** binding since 2026-12-15 (owner directive; see [owner directives](owner-directives.md)). It replaces the routing and budget rules of the earlier pixel-art pipeline; that page is kept as [tooling notes and cost history](pixel-art-pipeline.md). Evidence for every rule is in the [art audit of 2026-12-15](../04-production/audits/2026-12-15-art-audit.md).

**Why it exists.** The audit found a sound base (one pixel grid, a cohesive palette, clean tile craft, a legible HUD, a few strong assets) and three defects at the level nobody designed or reviewed, the screen: about 14 of 20 rooms are the same brick arcade; the background is brighter and more saturated than the actors; sprites and animation built from code rigs are tidy but stiff and thinner than their approved concepts. The old process designed and reviewed pieces (a kit, a 16-frame sprite) against proxies (validators, 3 images, a 25-point rubric with no floor) under a cost-per-frame budget, and left every whole-picture judgment to one owner review at the end.

## 1. Three states

| State | Meaning |
| --- | --- |
| `built` | drawn, exported and wired; not yet reviewed in the running game at the bar of section 5 |
| `agent-passed` | the art review of section 5 passed on captures from the game binary |
| `accepted` | the owner said keep in a batch review (section 6) |

Art merged before 2026-12-15 is `built`. The owner approvals of November 2026 stand: the concepts, the three character heights, Carl's locomotion set, the A1 look-dev frame and its lighting balance (ADR-0007), and the ENV-01 kit with its torch spacing. Where the audit asks to re-open one, the backlog says so and the owner decides at a checkpoint.

## 2. The design

**The unit of design is the screen, not the asset.** A room, a fight view or a character standing in its room is what gets designed, reviewed and accepted. A kit atlas or a sprite sheet on its own is never a finished art work order.

Before pixels, a top-tier designer writes one page and makes the look it describes:

1. **Reference.** The approved concept for this room or character, side by side with a fresh capture of how it looks in the game today. The owner-approved concepts under `assets/concept/` are the **fidelity reference** for identity: silhouette, signature shapes, palette and light; not for geometry, scale or mechanics (the room atlas is a concept-direction baseline and defines no playable geometry), and not for the details a concept's provenance note marks as unapproved. The designer lists the three to five features that must survive at 1x. (The two mood references of `assets/references/mood/` stay style-only, as the owner ruled on 2026-11-15.)
2. **The target frame.** For a zone: one finished 640x360 frame **captured from the game binary**, with the heroes, the zone's enemies and the HUD in it. It is the style target for everything else in the zone. One zone at a time is taken to a target frame; pieces for a zone are not fanned out before its target frame is `agent-passed` and has the owner's verdict (section 6).
3. **For a room:** its identity in one sentence (a player shown an unlabelled screenshot can name the place), its landmark, its one or two motivated light sources and their colour, its value plan (where the actors stand must be the calmest, most contrasting part of the frame), its depth layers, and what the floor is made of.
4. **For a character or enemy:** the silhouette at 1x in its room, the construction (volumes, not tubes), the face, and the key poses of every action with the torso and head taking part.
5. **For an animation or effect:** the beats (anticipation, contact, recovery), the timing in ticks, and what moves besides the limb.
6. **Play first.** Art does not change what the room does to the player. If the look needs a change of framing, lane height or platform shape, the designer says so and the change goes through the [playability process](playability-process.md); presentation-only pins are not a reason to dress a bad frame.

Palette: the floor palette is a discipline, not a lock. A zone may add a ramp when its target frame needs it (a clean white in the restaurant, a magenta sign in the gym, show light in the arena). The art director decides; it is one line in the design page.

## 3. Drawing

- **The method is being chosen by experiment.** Until 2026-12-15 pixels were authored as Python geometry (`scripts/author_*.py`), which is the direct cause of the stiff, thin sprites. The backlog's ART-METHOD-01 compares that with drawing by eye on the frame grid and with reducing the approved concept to the target height and palette and cleaning it by hand. Until the owner picks, the art director uses the method the blind review scored highest; the owner's pick can overturn it, and the winner replaces this paragraph. No new sprite is authored as code geometry in the meantime; edits to existing frames may use any method. A frame made by reducing a concept records the source concept file, its SHA-256 and the reduction steps in `Rights/Provenance`, and commits an editable source.
- **Draw by eye.** Whoever draws renders and looks after every change, in the scene, at 1x and enlarged, next to the reference. A frame its author never looked at is not drawn. There is no cap on renders, images or tool calls.
- **Who draws.** The top tier draws what the player looks at most: the heroes, bosses, new enemy designs, target frames, landmarks and hit effects, every frame. The medium tier may produce variants, tiles and in-betweens of an already `agent-passed` design, and all export, manifest and validator work.
- **Routing by difficulty and the silhouette gate** are in the [pixel-art pipeline](pixel-art-pipeline.md#routing-by-difficulty); both still apply.
- **Rigs are for blocking.** A parametric rig or a typed joint table may block out a pose. The final frames are corrected per frame (clusters, silhouette, face, overlap). A frame set made only by translating a master torso does not pass.
- **Sources stay editable and deterministic:** editable sources, a deterministic export to atlas PNG and metadata, provenance and checksums ([asset pipeline](../02-art/asset-pipeline.md)). Validators (palette, bounds, pivots, orphans, foot drift) must pass, and they are the floor, not the bar.

## 4. Standards

**Every screen**

- S1. **Actors own the frame.** The squint image is the test: in the main fight view reduced to 80x45 grayscale, the actors are among the three highest-contrast shapes, judged by eye. The value report's luma delta (actor against the 32 px around it, 25 of 255 as a first mark) is advisory: in the baseline it rates the Juicer view best although the audit names it the worst for readability, and enemy boxes are approximate. It becomes a rule only after it is recalibrated on two accepted target frames and actors can be masked.
- S2. **Name the room.** A fresh agent given only the still, with the HUD title cropped off, and the list of the floor's zone names plus "none of these", picks the right zone.
- S3. **One or two motivated lights per view, with real dark between them.** No torch on every pier. Light edges are soft or deliberately dithered, not brick-sized staircases.
- S4. **Everything rests on, hangs from or is built into something visible.** A platform reads as a platform at a glance. Nothing tall and diagonal crosses the actor band.
- S5. **Depth.** A far layer of the zone's own, and sparse foreground at the screen edges. The floor material changes with the zone.
- S6. **Actors do not merge.** The companion keeps a body-width offset; the played hero sorts on top; a living enemy and its corpse differ at 1x.

**Characters and enemies**

- S7. The concept's listed features survive at 1x, shown in a side-by-side at 1x and 4x. Carl reads as the stocky, stubbled everyman of his bible and is the first figure found in any frame.
- S8. Limbs have volume; flat fills carry at least a light and a shadow cluster; the face has a readable expression at 1x.

**Animation**

- S9. The torso and head take part in every action (lean, twist, squash).
- S10. Hero: an idle that breathes, a run of 8 frames, each attack with anticipation, contact and recovery.
- S11. A tell held longer than 12 ticks has secondary motion. A pose change larger than a third of the sprite height has an in-between.
- S12. The "readability set" (12 to 20 frames) is a blocking stage. An enemy that is in the owner run has its full set.

**Effects**

- S13. Every confirmed hit shows a 2 to 3 frame contact spark sized to at least a third of the target, a recoil pose and a brief value flash, readable at 1x.
- S14. Warnings, rings and telegraphs are drawn in the pixel language of the game, not as 1 px vector shapes.

## 5. The art review

By a top-tier agent that did not design or draw the work, on the final head, **on captures from the game binary** (`python3 scripts/room_shots.py <room>`), with no image cap. The reviewer runs the capture itself at least once and looks at: the target frame, the room's start view and main fight view, one fight still at `--scale 3` (1920x1080, the primary target of ADR-0007, where the lighting pass is evaluated per output pixel), a frame strip of each new or changed action in play, the squint image, the value report and the concept side-by-side.

Scored 1 to 5 on each line:

1. Readability in the real scene (S1, S6, the squint image attached).
2. Identity and concept fidelity (S2, S7, the side-by-side attached).
3. Composition and light (S3 to S5).
4. Construction and pixel craft (S8).
5. Motion, from in-game strips (S9 to S12): tell, hit and recovery are identifiable without the spec.
6. Hit and effect read (S13, S14), where the work has any.

**Pass bar:** every applicable line is 4 or 5. A 3 on any line fails whatever the total. "Pass with items" exists only when every item is a one-line pixel fix that the reviewer has specified. A readability, identity or motion finding is never deferred to another asset's review, to a later batch or to the owner: it is fixed in this PR, or the PR does not merge. A finding on a standard that another backlog row owns (today S6, with COMPANION-SPACING-01) is recorded against that row and does not fail this review; the row's "Owns" cell says which standards count.

The review file lists what was looked at and attaches the squint image and the side-by-side. After a design fix, the same reviewer re-reviews narrowly.

## 6. Owner review

This section amends the owner's rule of 2026-11-17 ("owner review at the end only"): the review moves earlier and gets smaller, because one review of a month of art at the end is what the audit found. The owner sees finished, `agent-passed` results only, in small batches of at most about five new things, as images next to their reference: in-engine stills and a clip or strip, the concept side-by-side, before and after.

Checkpoints, in this order for a zone:

1. **The target frame** of the zone. Fan-out to the zone's other rooms waits for the owner's verdict; while waiting, work moves to the next queue item, and at most one further zone is taken to a target frame ahead of the owner.
2. **The first finished room** of the zone.
3. **Each new or redrawn hero or boss key pose,** before its full set.

The owner answers keep, fix (with a sentence) or cut. Keep makes it `accepted`. Agents do not ask for approvals in between, and do not hand the owner lists of art questions: a doubt an art director can settle is settled.

When the owner supplies concept images for rooms (the concept-first process of 2026-12-04), the picked concept becomes the room's fidelity reference in step 1 of section 2. A room whose slot stays empty follows the existing concept or the [location guide](../02-art/floor-01-location-guide.md).

## 7. The standing art director

One top-tier role holds the whole-floor view across PRs (the orchestrator, or an agent it briefs for the session, with this page, the audit and the floor contact sheet as its inputs):

- owns the target frames and the cross-asset problems no single review sees (value, scale, palette, light, actor spacing);
- regenerates the **floor contact sheet** (`python3 scripts/room_shots.py --all`) after every art merge and compares it with the last one;
- decides palette additions and re-opens of older art;
- keeps the art rows of the [backlog](../04-production/backlog.md) ordered by what the player notices most.

Per-asset reviewers stay independent and blind to who drew the work; their findings go to this role, not to the owner.

## 8. Tools

- `scripts/room_shots.py`: in-game captures of a room (start still, fight still, action strips at 1x and enlarged, the squint image, a value report) and the 20-room floor contact sheet. Headless under its own Xvfb.
- `scripts/pixelart/`: packets, validators, contact sheets and per-tag GIFs for sprite sources ([asset pipeline](../02-art/asset-pipeline.md)).
- Missing: a direct pixel-editing loop (edit a frame grid, render, look, repeat), which ART-METHOD-01 delivers; a per-actor mask export for an exact value report and a tell-contrast measure (both "Later" rows of the backlog).
