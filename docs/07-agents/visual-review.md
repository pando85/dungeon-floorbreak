# Visual review protocol

The binding rules are in the [art process](art-process.md): the standards (section 4), the review and its pass bar (section 5) and the owner's batch review (section 6). This page keeps the order of looking and the questions a reviewer asks.

## Order of looking

1. The approved concept next to the candidate at 1x and 4x, no smoothing.
2. The room's start view and main fight view **captured from the game binary** (`python3 scripts/room_shots.py <room>`), at 1x and enlarged, with the HUD.
3. The squint image (the fight view at 80x45 grayscale) and the value report.
4. A frame strip of each action in play: idle, run, each attack from tell to recovery, hurt, defeat.
5. The busy cases: an explosion, an overlapping ally, the boss beside the hero.
6. The floor contact sheet, for how the room sits among the others.

Record what was looked at, the score per line, and at most a handful of actionable changes per round.

## Questions

- Can I find Carl, Donut and every enemy in under a second without reading text?
- With the title cropped off, can I name this room?
- Does the eye go to where the player acts, or to a torch, an arch or the HUD?
- Can I see whether an explosion broke something or only made sparks?
- Is the dark atmospheric without hiding projectiles, tells and breakable edges?
- Does the run feel energetic instead of sliding? Do the torso and head move?
- Are the active frames of melee and magic obvious, and does a hit show a spark and a recoil?
- Does it still read at 1280x800 handheld scale?

## Automated checks (the floor, not the bar)

- Atlas files exist and metadata matches the declared animations; every frame rectangle lies inside the atlas; alpha is respected.
- Pivots vary within the allowed bounds; no missing or duplicate frame indexes; no negative duration.
- Every asset identifier and source has a licence and provenance entry.
- Silhouette bounding-box jumps and palette drift are reported as warnings.
