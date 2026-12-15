# Floor 01 room concepts v2: pending image slots

**Scope:** project-generated concept art, one painted concept per Floor 01 room, used as the mood, light and object reference for the room kits and re-layouts of ENV-ROOMS-02. This folder is **not** an editable pixel-art source or a runtime atlas. Keep it under `assets/concept/`, never `generated/art/` or `assets/source/`.

**Status:** all slots are **pending**. No image in this folder exists yet. Hermes adds the original PNGs, unchanged, with a `manifest.json` that follows the `the-crawl-concept-reference-inventory-v1` schema of [`../atlas-v1/manifest.json`](../atlas-v1/manifest.json) (file, sha256, size_bytes, origin, upstream_local_source, review_status), plus the dimensions.

The prompts, the reference images to attach and the review checklist are in [the room concepts v2 prompts](../../../../docs/02-art/floor-01-room-concepts-v2-prompts.md).

| Slot | Room | File | Status |
| --- | --- | --- | --- |
| R01 | `act1_chase` | `r01-ossuary-gallery-breach.png` | pending |
| R02 | `act1_shore` | `r02-ossuary-collapse.png` | pending |
| R03 | `corral` | `r03-scorched-pens.png` | pending |
| R04 | `warren` | `r04-undercroft-vaults.png` | pending |
| R05 | `dozer` | `r05-coal-cart-tunnel.png` | pending |
| R06 | `yard` | `r06-scrap-pit.png` | pending |
| R07 | `hazards` | `r07-dry-baths.png` | pending |
| R08 | `ring_court` | `r08-rotunda-floor.png` | pending |
| R09 | `ring_split` | `r09-outer-ring-fork.png` | pending |
| R10 | `trog_run` | `r10-gym-service-corridor.png` | pending |
| R11 | `trog_strength` | `r11-old-boxing-room.png` | pending |
| R12 | `rest_aftermath` | `r12-wrecked-gym-exit.png` | pending |
| R13 | `mastery` | `r13-ballroom-cloakroom.png` | pending |

A slot the owner does not fill stays pending; its room then follows the existing concept named in the prompts doc, or the location guide alone.

## Limits

- The images are not Bevy screenshots, sprite art, level layouts or evidence of a running scene. The room's gameplay geometry stays authoritative.
- AI-drawn lettering, characters, creatures, numbers or claims are never canon.
- Owner-reported publication rights apply only as limited by `docs/04-production/rights-and-release.md`. No independent legal clearance is asserted.
