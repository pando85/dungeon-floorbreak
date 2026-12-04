# ENV-FIX-01 evidence

Owner report: the arch openings of the Floor 1 rooms showed stepped wedges of lit brick, and several rooms had doubled wall torches.

- `contact_before.png` and `contact_after.png`: all 20 rooms of the Floor 1 run (`--scene f01_late --f01-room <id> --scale 2`, capture at tick 230, headless under Xvfb with `--no-audio --no-save`), each downscaled 2x to 640x360, in run order (act1_chase, act1_shore, act1_guild, corral, rest_refuge, warren, hoarder, boiler, dozer, yard, hazards, ring_court, ring_split, rest_camp, trog_run, trog_strength, juicer, rest_aftermath, mastery, bos).
- `corral_arch_before_1x.png`, `corral_arch_after_1x.png` and the pair `corral_arch_before_after_1x.png`: the leftmost corral arch at 1x.

The fix is presentation only: a wall-wash decal (torch pool, pier spill, grime) is clipped off the cleared cells of an arch window and the composer places no free wall torch within 120 px of another torch (so no pool for it either). See `docs/02-art/floor-01-catacomb-kit.md` (Arch windows) and `src/env_aperture_tests.rs`.
