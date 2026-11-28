# DOZ-02-FU evidence: the dozer wreck reads at 1x (F4 to F7)

Touch-ups of existing approved DOZ-02 pieces ([spec section 15](../../02-art/doz-02-dozer-damage-spec.md#15-follow-ups-doz-02-fu-f4-to-f7)): the sconce behind the tub (F4, DOZFU-AD1), the hull crack core and the tub crumple rim (F5, DOZFU-AD2), the `landed_hit` remnant layer (F6, DOZFU-AD3) and the bar-free upper gate tiles (F7, DOZFU-AD4). Status: **owner art review pending.**

All of it is presentation. The simulation hashes and the headless goldens are unchanged, and the window's final `COMBAT_STATE` hash equals the headless run's in every capture (`hash_match=yes` in `dozfu_capture_lines.txt`: for example `disabled_machine` window and headless `33750fe45ea23648`).

| File | What it shows |
| --- | --- |
| `dozfu_before_disabled_640x360.png`, `dozfu_after_disabled_640x360.png`, `dozfu_pair_disabled_1x.png` | The disabled dozer at 640x360 (`dozer:brace`, tick 364), before (the DOZ-02 still on main, `9fd75d64`) and after, and the pair side by side at 1x: the flame that sat above the cab is gone (F4), the remnant beam now lies in front of the wheel foot (F6) |
| `dozfu_tub_wheel_x4_before_after.png` | A 4x crop of the tub, the hull crack and the wheel, before and after: the darker crack core and the lit rim on the crumpled tub lip (F5), the remnant over the wheel (F6) |
| `dozfu_before_gate_stack_640x360.png`, `dozfu_after_gate_stack_640x360.png`, `dozfu_gate_stack_x4_before_after.png` | The closed rear gate stack at 1x (`dozer:brace`, tick 10) and a 4x crop: seven tiles that read as a ladder before, one bar and lock on the bottom tile now (F7) |
| `dozfu_before_gate_burst_640x360.png`, `dozfu_after_gate_burst_640x360.png` | The burst stack (`dozer:retry`, tick 438): the bar stubs repeat before, only the bottom tile keeps them now (F7) |
| `dozfu_capture_lines.txt` | The `DOZ02_STILL` lines of the three after stills: window and headless hash, `hash_match=yes`, `passes_byte_identical=yes` (every still is captured twice, two full passes, byte-identical) and the PNG hash |
| `SHA256SUMS` | The hash of every file here except itself and this README |

## Stills that changed

Every `doz02_bevy_*` still of [`../doz-02/`](../doz-02/README.md) (28 files, 14 states at 640x360 and 640x400) changed, because the sconce moved and the gate, the remnant and the damage frames changed. They are committed DOZ-02 evidence, so they were regenerated with `scripts/make_dozer_doz02_evidence.sh` (two passes each, byte-identical, `hash_match=yes` on all 28) and the review sheets that show the changed frames with `scripts/make_dozer_doz02_review.py`: the contact sheets, `doz02_frames_x6.png`, the key sheet, `doz02_lit_after_640x360.png`, `doz02_lit_pair_x2.png`, the state diagram, the Bevy contact sheet and the x2 crops, the reversal GIFs and `SHA256SUMS`. The glance GIFs and `doz02_lit_before_640x360.png` did not change.

**Stale, not regenerated (not DOZ-02 evidence):** stills of other work orders that show room 3 keep the old sconce, gate and remnant until their own evidence is regenerated: `docs/evidence/f01-dozer-revenge/`, `docs/evidence/area-polish-01/`, `docs/evidence/hud-try-01/`, `docs/evidence/hud-art-02/` and the `f01-playtest` and `rest-wire` stills of room 3.

## Weakest points (for the reviewer)

- The crack core only moves from plum `K` (`#1b1124`) to `iron_0` (`#121220`): a faint gain at 1x, as the adopted rule asks (same palette, no outline change). The rim on the tub crumple is the glint key `7` where the lip was already `6`.
- The sconce moves 72 px left (the smallest 8 px step that clears the tub's bounding box by 8 px with the 88 px glow box): the torch stands on the bricked bay and sits just off screen at the disable frame.
