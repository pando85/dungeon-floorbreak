# EXT-2b evidence: REW-08, the Counterweight strap

Spec: [section 4.2 of the extras work order](../../07-agents/f01-extras-workorder.md) (EXT-Q19, EXT-Q20, EXT-Q21, EXT-AD-GATE).

Headless and silent: every window ran under a private Xvfb with `--no-audio` and `--no-record`; nothing touched a real display, audio device or save directory (`FLOORBREAK_SAVE=off`, `--no-save`). Regenerate with `bash scripts/make_ext2b_evidence.sh` (needs `bash scripts/export_assets.sh` first). Every capture is replayed headless to the same tick and the two `COMBAT_STATE` hashes must be equal (`match=yes` on every line of [`capture_lines.txt`](capture_lines.txt)). The checksums are in [`SHA256SUMS`](SHA256SUMS).

**Status: merged, game-feel review pending (the strap); owner lore review pending.** The strap's name, CRT line and blurb are the section 6 draft ("draft, owner lore review pending") and live in the fan layer only.

## What the pictures show

| File | What |
| --- | --- |
| `crate_before_grant_{640x360,1920x1080}.png` | The `rest_aftermath` lane 30 ticks before the grant, under the QA probe `--campaign-probe` (the one way a scripted run arms the `campaign_rewards` gate, EXT-Q62): the `ring_crates_b` stack (the existing prop, no new art) at x 896..952 still ahead of Carl. |
| `crate_after_grant_{640x360,1920x1080}.png` | The same run 20 ticks after the grant (tick 256, Carl's pivot inside the zone x 900..940: one `CapabilityGranted` of `fist_reinforced_launch`). The crate is behind him. The grant's HUD headline `COUNTERWEIGHT` is up in the notice well (EXT-Q63-AD1); nothing else on screen changes, and the strap is a ledger record. This still and its 3x twin were regenerated for EXT-Q63 (every other still and GIF is byte-identical, and the `COMBAT_STATE` hashes did not move). |
| `counterweight_headline_1x.png`, `counterweight_headline_3x_crop.png` | The headline at the grant (EXT-Q63-AD1): the 640x360 gameplay-scale frame at tick 276, and a 720x130 crop of the 1920x1080 frame (scale 3, no resampling) of the notice well: `SYSTEM NOTICE` over `COUNTERWEIGHT` in the existing grant-notice well and Jersey font, the same well `HEAVY FIST` uses. |
| `crate_gate_off_{640x360,1920x1080}.png` | The same tick with the gate off (every fixture, smoke and replay): the same picture as the after-grant still except for the `COUNTERWEIGHT` headline, which is the point: the crate is static decor, always present, and the unarmed room looks the same. |
| `pierce_goblin_with_strap-{1x,3x}.gif` | The fixture `ext_enh_pierce_goblin` (pin `ext_enh_held`: the reinforced fist and the strap): the haymaker lands on tick 65 inside the goblin's committed smear and **launches** it with the push kick's impulse (it flies and lies down). |
| `pierce_goblin_without_strap-{1x,3x}.gif` | The control `carl_prog_pierce_goblin` (the fist alone), the same script and geometry: the same haymaker pierces the swing but **staggers** the goblin for 28 ticks in place. |
| `pierce_engineer_wall_with_strap-{1x,3x}.gif` | `ext_enh_pierce_engineer_wall` (`cf02_rules`, Carl at 664, the Engineer at 700 beside the parapet at x 736): the haymaker launches the Engineer into the parapet: exactly one `WallSlam` (test `ext_enh_pierce_launch_wall`). |
| `capture_lines.txt` | One line per still and GIF, with both hashes, and the grant tick the stills follow. |
| `ext_enh_tests.txt` | The `ext_enh_*` tests and the other new tests of this stage, with their results. |

## How the numbers were checked

- The grant tick (256) is read from the headless probe run (`kind=capability_granted ... capability=fist_reinforced_launch`), not guessed; the stills are 30 ticks before and 20 after it.
- The Tuskling launch and the Ball of Swine contact (BOSB-AD8, a 20-tick freeze for 0 Ball damage) have no GIF: they are proven by the tests `ext_enh_pierce_launch_tuskling` and `ext_enh_tuskling_ball`, which drive the real slot strike path.
- The campaign-save round trip, the exit fallback, the idempotence and the run carry to `mastery` (both seats under `cf02_free`) are tests too, not pictures.

The aftermath stills of [`area-camp-01`](../area-camp-01/README.md) were re-rendered with the crate in the contract (the camp stills moved with them because the committed ones predated the figures' breath cycle).
