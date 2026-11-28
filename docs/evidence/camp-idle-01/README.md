# CAMP-IDLE-01: the camp figures breathe

Evidence for [CAMPI-AD1..AD4](../../02-art/area-camp-01-spec.md#camp-idle-01-the-figures-breathe-answer-to-camp-q3). Prototype art, owner art review pending. Presentation only: each window still's `COMBAT_STATE` hash equals the headless run's of the same tick.

- `contact_sheet_x4.png`: rest (left) and breath (right) of the sentry, repair, seated and map figures at 4x, both on the breath canvas (one row of headroom) so the 1 px lift reads directly.
- `scene_camp_two_breathing_640x360.png`: tick 281, the sentry (off screen, x 500) and the map figure (right edge) are on the breath frame, the repair and seated figures rest.
- `scene_camp_none_breathing_640x360.png`: tick 260, no figure is on the breath frame.
- `scene_camp_sentry_breathing_640x360.png`: tick 170, the sentry is on the breath frame.
- `breath_table.txt`: each still's per-figure state. By the adopted phases the only two figures that ever breathe together are the sentry and the map figure, 650 px apart, so no 640 px window holds both: the pair is read from the table. The camera eases per frame, so the stills are not pixel-aligned with each other.
- `capture_lines.txt`: one line per still; each was captured twice (`scripts/make_camp_idle_evidence.sh`) and the passes are byte-identical, with the window hash equal to the headless hash. `SHA256SUMS` lists every file.

The stills of [`area-camp-01`](../area-camp-01/README.md) were captured before the breath existed and keep their recorded hashes; re-capturing them would show the figures breathing at their phase.
