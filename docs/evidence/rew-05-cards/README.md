# REW-05 floor cards on the room-clear panel: evidence

Real Bevy captures (the debug build under a private Xvfb, no audio, no recording) of the floor-card menu that REW-04 and REW-05 put on `room_clear_panel`. The behaviour, the numbers and the adopted questions (REW-Q7 to REW-Q11) are in [the work order](../../07-agents/rewards-01-workorder.md) (REW-04 and REW-05 sections); the catalogue is the `catalogue` block of `assets/data/gameplay/rewards_v0.json`. Every number is an adopted default for the owner's game-feel review, not approved balance. Regenerate everything with `bash scripts/make_rew05_evidence.sh` (needs the exported atlases, `xvfb-run`, `flock`, Pillow).

The panel is the Hoarder's: `--scene f01_late --f01-run --f01-room hoarder --room-pilot hoarder --rewards` (a pilot run defaults to rewards off, REW-AD-SCRIPTED, so the capture asks for them), captured after the exit. The team is empty, so three cards are on offer, in the seeded order for that stage (`REWARD_OFFER stage=hoarder ordinal=0 ... cards=RF-01,RF-03,RF-05`).

| File | Size | Look | What it shows |
| --- | --- | --- | --- |
| `panel_640x360_normal.png`, `panel_640x400_normal.png` | 640x360, 640x400 (`--deck`) | default | the facts-only panel and, under it, the card menu: a header naming the chooser and the team's holdings (`FLOOR CARD - P1 CHOOSES ONE (TEAM HOLDS 0 OF 2)`), one row and one description line per card, a SKIP row and the key hint. The focus is `>` plus brackets (`> [RF-03] ...`); the caret blinks, so a capture may catch it off, the brackets stay |
| `panel_640x360_reduced_motion.png`, `panel_640x400_reduced_motion.png` | both | `--hud-reduced-motion` | the same panel with the caret steady (always on) |
| `panel_640x360_high_contrast.png`, `panel_640x400_high_contrast.png` | both | `--hud-high-contrast` | every tone lifted to at least 7:1 on the panel's near-black (a unit test measures it) and the panel opaque |
| `panel_replace_640x360_normal.png`, `panel_replace_640x400_high_contrast.png` | both | default, high contrast | the replacement screen: the team already holds two cards (the first-card policy carried RF-03 and RF-01 from the shore to the warren), so the Hoarder's single offered card needs an explicit choice, `TEAM IS FULL: REPLACE WHICH CARD WITH LAST SECOND PATCH?`, with the held cards and a BACK row (Backspace or B) |
| `choose_then_use.gif` | 640x462 | default | 1 to 3: the room-clear panel, the focus moves down to RF-03 FELINE FOLLOW-UP (the scripted menu keys `--f01-card-keys down,confirm`) and Confirm takes it (`REWARD_CHOICE ... take=RF-03`); then the use: the same fixture and seed (`--party-fixture cf02_pounce_hold`) twice, stacked, without the card (top) and with `--rewards-probe-cards RF-03` (bottom). The probe hands the card over exactly as the next room's `--f01-rewards` carry does; the card gives Donut's first pounce 6 more hold ticks (20 become 26), so the goblin gets up 6 ticks (0.1 s) later |
| `capture_lines.txt` | | | the offers and choices the captures printed, and for the A/B pair the window's final `COMBAT_STATE` hash against the headless run's (`hash_match=yes` for both: the presentation is read-only) and the `REWARD_CARDS` line of the card run |
| `SHA256SUMS` | | | the checksum of every file here |

## Controls and layout

- Up and down (W, S, the arrows, the d-pad) move the focus and wrap; Enter, A or Start picks the focused card or SKIP; Backspace or B leaves the replacement screen for the offer. There is nothing behind Back on the offer: SKIP declines.
- At the cap (two cards) picking a card opens the replacement screen first; the choice is complete only when a held card is named. Back returns with the card still focused.
- In two-player only the chooser counts (P1: the keyboard and P1's pad; P2: P2's pad). The chooser alternates per offered stage and the companion never chooses. If the chooser's pad is not connected anyone may choose, so a run never locks.
- The panel opens at the room's exit, never during combat; a Confirm pressed through the exit is swallowed for the first 30 frames.
- Everything uses the lab overlay's own font, tones and panel (no new pixel art). The panel (the facts, the header, the rows and the hint, at most 22 lines) fits under the HUD band at 640x360 and 640x400 (a unit test checks the panel box and the line budget for the offer and the replacement screen, in all three looks).

## Honest limits

- **Not run:** a human on a real pad, two real pads (the 2P chooser rule is unit-tested, not played), the whole run played with cards, real hardware. Game feel is the owner's call.
- The GIF's "use" half is the QA probe (`--rewards-probe-cards`, fixture runs only, never recorded), not a play-through of the next room: the room pilots do not reliably trigger a card (RF-01 needs a wall crash that leaves a goblin alive, RF-05 a hit that leaves a hero on 1 HP). The unit tests drive each card's effect (`combat_scene::rewards::tests::rf01_*`, `rf03_*`, `rf05_*`).
- No cue shows a card firing (momentum has its plate chip; a card has none): raised as REW-Q12 for after the owner plays it.
- `docs/evidence/rew-02-momentum/rewards_on_golden.txt` changed only its `tuning=` hash (the data file grew with the catalogue); its `COMBAT_STATE` and `REWARD_STATE` digests are the ones it had. The committed REW-02 report files still show the REW-02 tuning hash; they are not regenerated.
