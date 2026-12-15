# Playability process: how a mechanic, enemy or room is designed, checked and accepted

**Status:** binding since 2026-12-15 (owner directive: "we have a strong core but the details are not good"; see [owner directives](owner-directives.md)). It replaces "merged, game-feel review pending" as the end state of gameplay work. Evidence for every rule is in the [playability audit of 2026-12-15](../04-production/audits/2026-12-15-playability-audit.md).

**Why it exists.** Until now numbers were tuned against scripted pilots that read the simulation with zero reaction time, nobody was required to watch play, and every describable defect became an owner question. The owner's first recorded floor run showed the result: the scripted pilot cleared the first room in 23 s, the owner needed 198 s and died 10 times; five later rooms were crossed in under 26 s each without taking damage.

## 1. Three states

| State | Meaning | Where it runs |
| --- | --- | --- |
| `built` | implemented and tested, not yet through the feel check | behind a switch, **off** in the owner run (`--f01-run`) |
| `agent-passed` | sections 2 to 5 are green on the final head | on in the owner run |
| `accepted` | the owner marked it "keep" in a playtest debrief (section 7) | on; changes need a reason |

"Merged, game-feel review pending" is no longer a status. The [backlog](../04-production/backlog.md) lists every playable thing with one of the three states. Content merged before 2026-12-15 is `built` until it passes, except that it stays on in the owner run until its room's quality pass reaches it (switching twenty rooms off would leave nothing to play).

## 2. The design page

Before code, a mechanic, enemy or room has a design of **at most one page** that states:

1. **The player problem** and the single idea. A room states its idea in one sentence; a second idea needs a second room or a cut.
2. **The answer:** which verb answers it, and the room where that verb was taught before this one tests it.
3. **Frame data**, checked against the [combat convention](../01-design/combat-convention.md).
4. **The expected first attempt of a human:** clear time and deaths, inside the bands of section 4.
5. **The degenerate strategy** the designer tried (stand still and cast, mash one button, camp a corner, let the partner do it) and how it is closed.
6. **What is cut or switched off** to make room for it.
7. **How the game teaches it:** the first safe use the room forces and the prompt the player sees. A lesson that lives only in a document for the owner is not taught.

Long design documents are allowed as appendices; the page is what reviewers check.

## 3. Human evidence before bot evidence

- **A perfect pilot proves that a room can be cleared. It proves nothing about difficulty, fairness or pacing.** A number taken from a zero-reaction pilot is labelled `bot-only` wherever it is written and is never called "tuned".
- **Recordings are read.** PLAYTRACE records every live session. Within one day of an owner session an agent runs `python3 scripts/playtrace_debrief.py` and commits the debrief under [`docs/04-production/playtests/`](../04-production/playtests/README.md) (section 7). Before changing a room, read its row in the latest debrief.
- **The human-model pilot** (work order HUMAN-PILOT-01): a `novice` pilot with a reaction delay on every tell, a wrong-answer rate, no knowledge of a scripted answer until it has died to it once, and mashing when adjacent. It is calibrated against the owner's recordings until it reproduces their deaths within a factor of two, and re-calibrated after every playtest. Once it exists, the bands of section 4 are read from it. Until it exists, they are read from the latest human debrief, and a room no human has played has no difficulty claim at all.
- **Degenerate-strategy sweep.** Four fixed pilots run every combat room before merge: stand still and cast, mash one button, corner camp, companion only. If one of them clears faster or more safely than the intended route, the PR fixes it. It is never an owner question.

## 4. Bands (starting values, adopted defaults)

| Room kind | First human attempt | Deaths |
| --- | --- | --- |
| First room of a floor | teaches run and jump | 0 to 1 |
| Combat room | 45 to 120 s | 0 to 2 |
| Boss or miniboss | 60 to 150 s | 1 to 4 |
| Quiet room | follows a peak; under 30 s is fine | 0 |

No combat room is under 25 s. A room outside its band in the latest human debrief is a defect with a work order, not a note. **A band does not move in the PR that fails it:** changing a band or a threshold is its own PR, with the human trace that justifies it.

## 5. The agent feel check

Required for every PR that touches a playable move, an enemy, a room or the camera. The reviewer did not write the change, runs on the top tier and has **no image cap**.

1. **Watch it.** A frame sequence of a full attempt of the room at game speed, including one death: a contact sheet every 4 ticks through each tell-to-hit and each hero attack, at 1x and enlarged. Use the existing capture scripts under xvfb.
2. **Checklist**, each answered yes, no or cannot tell:
   - Is every tell visible at 1x against this room's background, and on screen when it starts?
   - Are the hero and the target distinguishable at the hit frame (no actor standing inside another)?
   - Does every hit have a contact effect, a reaction on the victim and a sound hook? Does every hero hurt?
   - Does a rejected press (cooldown, no mana) give an immediate cue?
   - Does the partner leave the area of a tell, and never lose the attempt for the player?
   - Do the hit boxes match the drawn limbs within 4 px on the `--debug-combat` overlay?
   - Does the frame data meet the [combat convention](../01-design/combat-convention.md)?
3. **One sentence:** what the player is meant to feel, and whether the sequence shows it.

"No" or "cannot tell" on any line blocks `agent-passed`. The review file lists the frames looked at.

## 6. What agents decide and what the owner decides

| An agent decides (and logs the decision in the PR) | The owner decides |
| --- | --- |
| Frame data against the convention; tell length, visibility and contrast | Whether a move feels heavy, snappy, satisfying |
| Hit boxes against drawn limbs; overlap and clutter at the hit frame | Controller feel, rumble, sound mix |
| Clear time, deaths, verb usage, dropped presses from pilots and recordings | Fun, tone, humour; whether a room is worth keeping |
| Degenerate strategies; partner behaviour; whether a system ever fires | Camera comfort in motion; real two-pad co-op |
| Any value that can be changed later without rework | Canon, scope, rights, a cut of an accepted feature |

**At most 5 questions reach the owner per playtest.** Each is an A/B the owner can feel in under two minutes, with the agent's recommendation. Everything else is decided by the agent and recorded as a plain sentence in the PR body. New question-ID series (`XX-Q12`, `XX-AD3`) are not created; existing IDs stay valid as data keys only.

## 7. The owner playtest

- **Before:** one page in [`docs/04-production/playtests/`](../04-production/playtests/README.md): the build SHA, one command, at most 15 minutes of play, the questions (at most 5). No instructions on where to stand or when to jump: a room that needs them fails section 2.
- **During:** the game records the session (PLAYTRACE, on by default for live play).
- **After, within one day:** the debrief. Generated: per room time, deaths and cause, verb usage, dropped-press rate, rejected specials, which systems fired, where the run ended. Hand-written: at most ten findings. The owner adds one line per room (**keep, fix, cut**) and a 1 to 5 score on the same five axes every time: control, combat depth, fairness, partner, pacing. Scores are tracked across playtests in the playtests README.
- A room marked keep is `accepted`. A room marked fix gets a work order at the top of the backlog. A room marked cut is removed from the run in the next PR.

## 8. Depth before breadth

- **No new room, enemy, verb or meta-system** while a boss room or the first room is outside its band, or while any room in the run is below `agent-passed`. Art that changes no play is exempt.
- **One ruleset per floor.** No room changes what a button does. A flag that does is a defect.
- **Default-on must earn its place.** A system that no human recording shows firing and being used within two playtests is switched off or cut.
- **Changing beats adding.** Retuning an existing move is normal work: the PR re-pins the affected goldens on purpose and lists them. A legacy switch for the old behaviour is kept only when the next playtest compares the two, and is deleted after it.
- **Work in progress:** one room at a time goes through section 5; a room is finished before the next starts.
