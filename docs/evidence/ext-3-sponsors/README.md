# EXT-3 evidence: the sponsors (REW-06 and REW-07)

Headless and silent: every window ran under a private Xvfb with `--no-audio` and `--no-record`. Regenerate with
`bash scripts/make_ext3_evidence.sh` (needs `bash scripts/export_assets.sh` first). The checksums are in `SHA256SUMS`.

**Lore status: every line on these screens is "draft, owner lore review pending"** (the fan-concept layer,
`assets/data/fan_layer/sponsors_f01_v0.json`). Sponsor values are adopted defaults for the owner's game-feel review.

## What the pictures show

| File | What |
| --- | --- |
| `notice_640x360_{normal,high_contrast,reduced_motion}.png`, `notice_640x400_*.png` | The two-line System notice of a delivery in `rest_camp`, 120 ticks into the room (the delivery is at tick 60 and the notice stays 240 ticks). Carl crossed `n1_noticed`, so `sponsor_a` hands him the first eligible supply, `sup_quick_fuse` (`SHORT FUSE`), because he holds the dynamite. |
| `boon_640x360.png`, `boon_640x400.png` | The floor boon on the exit panel of `rest_aftermath`: Carl's `n2_talked_about` receipt resolves to `RF-01 WALL DANCER` (the first legal card of the boon priority list), chosen by the chooser (P1 in solo), with the keep row. The team holds 0 of 2 cards here, so the boon is simply offered. |
| `sponsor_grant_used_next_room.gif` | The delivery in `rest_camp`, then the first seconds of `trog_run` started from the carry the rest room handed on, with the supply live for that room only (`live_supply=sup_quick_fuse:live` in `capture_lines.txt`). The GIF shows only that the supply is active in the next room; it does not show the supply's effect. The supply has no HUD element during combat (EXT-Q34), and its effect (the first thrown-charge recharge of the room takes 210 ticks instead of 420, or the first hit deals 0 damage, or the first missile is free) is proven by the unit tests (not by the GIF) `sup_quick_fuse_halves_the_first_recharge_of_the_room`, `sup_patch_absorbs_the_first_hit_of_the_room_and_only_for_its_hero` and `a_free_spark_casts_one_missile_at_zero_mana_and_never_without_the_supply`. |
| `capture_lines.txt` | The `REWARD_SPONSOR*` lines of the runs (the carry text is elided). |

## How the carries were made

The scenes start from genuine carries printed by the ignored unit test `print_the_sponsor_carries`
(`cargo test --lib print_the_sponsor_carries -- --ignored --nocapture`): a floor through `ring_split` on which Carl crossed
`n1_noticed`, and a floor through `juicer` on which Carl crossed both milestones and `n1` was given at the camp. Each one
decodes strictly (the offer and sponsor replay of the carry included). Playing 12 rooms to earn the notoriety live is not
part of this evidence: the counting rule is covered by the `spn_*` tests, which feed real combat events to the runtime.
