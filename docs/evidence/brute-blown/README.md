# BRUTE-BLOWN presenter evidence

Window stills (640 x 360, scale 1, gore preset as named) of the dynamite kill of the Floor 1 boss, from the deterministic fixture `carl_prog_dyn_boss_blown` (the `carl_prog_dyn_boss` throw on a boss with 4 HP left: the stick lands at tick 83 and blows on tick 195 for 4 damage, so the blast defeats him; the defeat event is `cause=explosion`, tick 195, X). The headless replay is `docs/evidence/carl-prog-01/replays/headless_carl_prog_dyn_boss_blown.txt`.

Command (a windowed run, then the headless run to the same tick):

```
floor01_scene --scale 1 --party-fixture carl_prog_dyn_boss_blown --gore-preset N --capture-sequence TICK:1:1 --capture-dir DIR
floor01_scene --headless-floor01-smoke --party-fixture carl_prog_dyn_boss_blown --gore-preset N --capture-tick TICK
```

| Still | Preset | Tick | What it shows |
| --- | --- | --- | --- |
| `stills/p4_x01.png` | 4 | 196 (X+1) | the blast burst; the body still reads whole (the parts start at their frame 0 origins over the standing remnant, re-tiling the sprite) |
| `stills/p4_x08.png` | 4 | 203 (X+8) | the pieces fly away from the blast point while the legs stand |
| `stills/p4_x38.png` | 4 | 233 (X+38) | the legs meet the floor (dust, the 3 px thump); the pieces lie behind the remnant |
| `stills/p4_x150.png` | 4 | 345 (X+150) | the settled scene: the remnant on its back, the pool under the stump, the kept pieces |
| `stills/p1_x38.png` | 1 | 233 (X+38) | preset 1: no break-up, the `brute_ko_timber` staging (the body, no gore) |

`capture_lines.txt` has one `BBLOWN_STILL` line per still: the window and headless `COMBAT_STATE` hashes (equal: the presentation is read only, so the preset 1 and preset 4 runs share the same hash at the same tick) and the result of a byte comparison of two separate window captures (identical). `SHA256SUMS` lists every file here (the design previews keep their own in `design/`).

Not shown: the camera kicks (6 px away from the charge over 10 ticks, 3 px down over 8 ticks) and the rack shudder are motion, covered by `src/boss_art.rs` tests; the stills are single frames. Presets 2 and 3 are covered by the presenter tests (parts, gibs, drops, no `R` or `P` pixel at preset 2).

Review status: owner art review pending; an independent top-tier review pending.
