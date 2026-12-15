# AGENTS.md — Mandatory instructions for coding and art agents

You are building **Dungeon Floorbreak**, a 2D controller-first Linux action game whose code and art are made by AI agents and judged by one human owner. The repository holds specifications, approved art references and a playable Bevy prototype of Floor 1. It is not a production-ready game. Never report a feature as implemented unless you created and ran it, and never report something as looked at unless you looked.

## The bar

Owner directive, 2026-12-15: *"We have a strong core but the details are not good."* The rules on this page exist to fix that. Dated decisions and what changed are in [owner directives](docs/07-agents/owner-directives.md).

1. **Finished beats more.** One room, enemy or move that holds up when a person plays it is worth more than five that pass their tests. Work the ordered queue in the [backlog](docs/04-production/backlog.md); do not add rooms, enemies, verbs or meta-systems beyond what its "Now" rows name while existing ones are below the bar.
2. **Look at what the player sees.** Anything visible or playable is judged in the running game, in motion, at 1x and enlarged, next to its reference. A spec, a hash, a passing test or three stills are not a look. There is no cap on what a designer or reviewer may look at.
3. **Human evidence outranks bot evidence.** The owner's recorded sessions are read after every playtest. A number taken from a scripted, zero-reaction pilot says a room can be cleared, nothing more.
4. **Decide the details.** If an agent can describe a defect, an agent fixes it. Decisions are recorded as sentences in the PR. The owner gets at most 5 questions per playtest, each one something to feel, not to read.
5. **Merged is not done.** A room or asset is `built`, then `agent-passed`, then `accepted` by the owner. Only `agent-passed` and `accepted` are reported as done.

## Read order and authority

1. `README.md` for status and scope, then this page.
2. **How to work:** [agent orchestration](docs/07-agents/agent-orchestration.md) (tiers, briefs, reviews, merging, headless runs), the [playability process](docs/07-agents/playability-process.md), the [art process](docs/07-agents/art-process.md) and the [backlog](docs/04-production/backlog.md).
3. **What to build:** `docs/01-design/vision.md`, `gameplay.md`, `characters.md`, the binding [combat convention](docs/01-design/combat-convention.md), the approved input semantics in `mvp-controller-contract.md`, and the living, non-binding [character progression horizon](docs/01-design/character-progression-horizon.md).
4. **How it looks:** [`antihero-tone.md`](docs/01-design/antihero-tone.md) (the mandatory, project-wide 1980s–1990s everyman action-antihero creative rule), then `docs/02-art/art-direction.md`, the character bibles (`carl-character-bible.md`, `donut-character-brief.md`, `donut-character-bible.md`, `mongo-character-bible.md`), `animation.md`, `asset-pipeline.md` and the [Floor 01 location guide](docs/02-art/floor-01-location-guide.md). Carl's visual baseline is **approved**, not a blank brief. The approved concept images are under `assets/concept/` with manifests and checksums; they are the fidelity reference for every sprite and room.
5. **How it is built:** `docs/03-tech/architecture.md`, `destruction.md`, `input-camera.md`, `level-data.md`, `testing.md`.
6. **Decisions and rights:** `docs/05-decisions/` (ADRs), `docs/04-production/rights-and-release.md`, `docs/06-research/sources.md`.
7. **What the owner experienced:** the latest debrief in [`docs/04-production/playtests/`](docs/04-production/playtests/README.md) and the audits in `docs/04-production/audits/`.

**Monster-death art reference:** before designing brutal monster deaths, dismemberment, explosive gibs or death-related rendering, read `tools/art-references/death-lab/README.md`, open its standalone `index.html` at **intensity 4**, and read `docs/03-tech/monster-death-system-proposal.md`. The HTML is a visual reference, not a Bevy implementation or an approved production asset; do not mistake its visual fragments for authoritative physics.

**Living-horizon review rule:** for meaningful changes to playable moves, progression, abilities, new floor gameplay, co-op or terrain-combat interactions, compare against the character progression horizon, state in the PR whether it still fits, and update the guide if the direction has materially evolved. A horizon example is never approval to implement it.

**Priority on conflict:** legal/rights guardrails and platform safety > accepted ADRs > the bar above > acceptance criteria > design specifications > implementation convenience. Flag contradictions in a PR; do not silently rewrite design intent.

## Rules

- **Headless and silent runs.** Never show a window or play sound on the owner's desktop.
  - Every agent shell starts with `export FLOORBREAK_AUDIO=off FLOORBREAK_SAVE=off; unset DISPLAY WAYLAND_DISPLAY`. `FLOORBREAK_SAVE=off` (ADR-0013) keeps an agent run from writing a campaign save; a script also passes `--no-save` to each game launch.
  - Every render, window or capture run goes through `xvfb-run -a` (or a private `Xvfb :N`), with `--no-audio` where the binary accepts it. Results are identical: the window and audio are presentation-only.
  - Details: [headless and silent agent runs](docs/07-agents/agent-orchestration.md#headless-and-silent-agent-runs).
- **No private agent memory.** Never use an agent tool's persistent memory for this repository. Owner rules, decisions and process changes are recorded in the repository so every agent and harness sees them.
- **English only** in source code, comments, documentation, PR descriptions, issues, commit messages, tests and generated prompts. No attribution lines in commits or PRs.
- **Creative canon:** apply `docs/01-design/antihero-tone.md` across characters, writing, enemies, VFX, animation, level art, UX and audio. Carl is a believable, somewhat plain-looking everyman whose practical strength and charisma grow **gradually through hardship**. Reject superhero anatomy, handsome action-star faces, effortless bravado and gratuitous armor or capes. Use 1980s–1990s action cinema for attitude and tone, never copied designs or dialogue. **Fun over canon:** when book canon and good gameplay disagree, gameplay wins and the deviation is recorded as a game adaptation.
- **Rust + Bevy only** (ADR-0001). Do not propose a Godot migration or make a Godot prototype. Verify compatible crate versions against primary sources before adding dependencies.
- **Deterministic game logic** under a fixed update and seeded RNG. Rendering and particles must not change authoritative outcomes. Keep `gameplay` domain logic separate from the Bevy rendering and adapter layer so it can be unit-tested headlessly.
- **Evidence:** every significant mechanic has an automated test, a reproducible scenario and a capture of real play that a reviewer has looked at.
- **Pixel-art source files,** not only final PNGs: editable sources, deterministic export to atlas PNG plus metadata, validated bounds, pivots, transparency and palette.
- **Rights.** Do not invent or import art, voices, copyrighted quotes, ripped sprites, music, recognizable third-party game assets or GitHub releases. Independently created art of the fan-concept characters (concept images and production art) can enter this public repository under the recorded owner-reported `ART-PUBLICATION-ALL-V1` scope with provenance, manifest and checksum, as documented in `docs/04-production/rights-and-release.md`. This is not independently verified consent and not a public reuse licence; do not infer rights to distribute a playable game, Steam build, trailer, merchandise or standalone asset pack.
- Treat Carl, Donut and Mongo names and franchise-derived abilities as a **replaceable fan-concept layer**; engine and data contracts stay IP-neutral.
- Do not post tokens, local machine paths, user-specific private information, secret configuration or unauthorized screenshots.
- Never declare "Steam Deck Verified", legal clearance or successful benchmarks without evidence.
- Add an ADR for material architecture changes. Do not create new floors, a large bestiary, online networking, Steam integration or a loot system ahead of the backlog.

## Work cycle

1. Take the top open item of the backlog's "Now" queue. Restate its goal for the player, its constraints and its acceptance.
2. **Read the evidence first:** the room's or asset's row in the latest playtest debrief and audit, and a fresh capture of how it looks and plays today.
3. **Design on one page** before code or pixels ([playability](docs/07-agents/playability-process.md#2-the-design-page), [art](docs/07-agents/art-process.md#2-the-design)).
4. Make the change. Changing existing behaviour is normal: re-pin goldens on purpose and list them.
5. Run the checks ([merging](docs/07-agents/agent-orchestration.md#merging)). If blocked, record the actual blocker; never fabricate a result.
6. **Look at the result in the running game** and compare it with step 2's capture and with the reference. Iterate until it meets the bar, not until it passes the validators.
7. Independent top-tier review at its pass bar; fix; the orchestrator looks, merges and updates the backlog state.
8. The owner plays or reviews at the end; the debrief or batch review records keep, fix or cut.

## Model routing for art work

Tiers and their assignment are defined in [agent orchestration](docs/07-agents/agent-orchestration.md#model-tiers). In short: **the top tier (Claude Fable; Opus where Fable is not available) designs, draws, tunes and reviews everything the player sees or feels; the medium tier (Claude Sonnet) executes settled specs and chores.** The same holds for playability work. Variants, tiles and in-betweens of an `agent-passed` design may go to the medium tier ([art process, section 3](docs/07-agents/art-process.md#3-drawing)).

- Every art work order follows the [art process](docs/07-agents/art-process.md): reference and room or character definition, a look at the current state, design, drawing with visual iteration in the scene, an independent art-director review in the running game, the owner's review at the end.
- The owner sees `agent-passed` results only, in small batches, as images (in-scene compositions at gameplay scale, contact sheets, enlarged frames, GIFs) next to their concept reference: at the three checkpoints of the [art process](docs/07-agents/art-process.md#6-owner-review) and at the end. Agents ask for no other approval.
- Record which model designed, executed and reviewed the art in the PR's `Rights/Provenance` section.

## Review, merge and acceptance

- The orchestrator may squash-merge a PR without waiting for the owner once an independent top-tier review has passed at its bar, the orchestrator has looked at the result, and the full local check list passes on the final head ([merging](docs/07-agents/agent-orchestration.md#merging)).
- A defect the player can see or feel **that the PR introduces, or that its work order exists to fix,** blocks the merge. A pre-existing defect is recorded against the backlog row that owns it. Only imperceptible findings may be fixed forward.
- Game feel and art are accepted by the owner alone, after merge, by playing ([playability process, section 7](docs/07-agents/playability-process.md#7-the-owner-playtest)) and by the art batch review ([art process, section 6](docs/07-agents/art-process.md#6-owner-review)). The owner can reopen anything.
- The orchestrator escalates only: large blockers, legal, rights and provenance questions, contradictions with an accepted ADR, cuts of accepted features, and the playtest questions.
- A PR the owner marked "do not merge" stays unmerged.

## Definition of done for a game feature

- It does what its one-page design says, preserves controller usability, and the game itself teaches it.
- It meets the [combat convention](docs/01-design/combat-convention.md) and its room's time and death band, on human evidence where that exists.
- The feel check or art review passed on every line the work order owns, with none made worse, on captures of real play.
- Unit and scenario tests pass; goldens are either untouched or re-pinned on purpose.
- No licensing uncertainty from copied or generated assets.
- Frame-time and memory regressions are reported for performance-sensitive work.
- The backlog row carries its state and what the owner should try.

## Agent roles (logical; one model may fill several)

`gameplay` (movement, combat, progression), `terrain` (collision, materials, destruction), `art` (style, sprites, animation, rooms), `levels` (room data, encounters), `qa` (replay, pilots, recordings, performance), `integrator` (contracts, dependencies, CI, ADRs).

## Where to start

The playable prototype is the 20-room Floor 1 run (`--scene f01_late --f01-run`). Start from the [backlog](docs/04-production/backlog.md) "Now" queue and the latest [playtest debrief](docs/04-production/playtests/README.md).

## ChatGPT → Hermes mobile concept-image handoffs

When the owner requests a PR containing ChatGPT-generated concept images, follow [the mobile PR handoff protocol](docs/07-agents/chatgpt-hermes-image-pr.md). Prepare a draft PR with documented pending image slots and produce a **PR-specific ZIP** (Spanish instructions, Hermes task and JSON mapping) in the same response. Hermes receives original PNGs separately and commits them to **that PR branch**, updating provenance, manifests and validation. Never claim missing images or hashes exist, mark an incomplete image PR ready, or auto-merge.
