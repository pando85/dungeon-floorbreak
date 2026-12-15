# Agent orchestration rules

These rules apply to any orchestrator and subagent setup working on this repository, in any harness. They complement [AGENTS.md](../../AGENTS.md); where they conflict, AGENTS.md wins. The dated owner decisions behind them are in [owner directives](owner-directives.md).

**Revised 2026-12-15 (quality first).** The earlier version of this page rationed the top tier, capped what a reviewer could look at and optimised for merge throughput. Two audits ([playability](../04-production/audits/2026-12-15-playability-audit.md), [art](../04-production/audits/2026-12-15-art-audit.md)) traced the weak details of the game to those rules. Cost discipline now applies to chores, not to judgment.

## Model tiers

| Tier | Claude | Used for |
| --- | --- | --- |
| **Top tier** | Claude Fable (Claude Opus where Fable is not available) | everything the player sees or feels, and every judgment: design pages, the pixels of heroes, bosses, new enemy designs, target frames, landmarks and hit effects, combat and room tuning, every review, the orchestrator itself |
| **Medium tier** | Claude Sonnet | execution from a settled spec that leaves no design choice: wiring, tests, validators, exports, manifests, evidence regeneration, docs, CI fixes, checking a fix list; variants, tiles and in-betweens of an `agent-passed` design ([art process, section 3](art-process.md#3-drawing)) |
| **Light tier** | Claude Haiku | searches, lookups, checksums, log triage |

Other harnesses use the model of the same tier that the session's provider offers.

- When in doubt whether a task holds a design choice, it does: use the top tier.
- A design problem found during execution goes back to the top tier. The medium tier does not re-decide it.
- Split a task before routing it: the hard core to the top tier, the surrounding chores to a separate medium-tier brief.

## Standard brief

Every brief states:

- **Goal:** one observable outcome, and why it matters to the player.
- **Read:** the files and sections to read (paths and headings, not whole trees), and what is already known or ruled out.
- **Constraints:** non-goals, relevant ADRs, files that must not change.
- **Acceptance:** verifiable bullets, including what the agent must look at (captures, recordings) before it reports.
- **Report format:** see [Reports](#reports).

Boilerplate for every brief (an orchestrator may keep it in one reusable file):

- Follow [AGENTS.md](../../AGENTS.md): English only, no attribution lines in commits or PRs, no local machine paths, tokens or private information in commits, PR bodies or evidence.
- Start every shell with `export FLOORBREAK_AUDIO=off FLOORBREAK_SAVE=off; unset DISPLAY WAYLAND_DISPLAY` and run windows only under `xvfb-run` (see [Headless and silent agent runs](#headless-and-silent-agent-runs)).
- Work in your own worktree or branch. Push with `git push origin HEAD:refs/heads/<branch>`. Never merge. Never mark a PR ready unless the brief says so.
- Before pushing, run the checks the change needs (see [Merging](#merging)).
- Kill processes by PID only; never a broad `pkill` or `pgrep -f` that can hit another agent's runs.
- Edit a PR body only by the explicit number of your own PR (`gh pr edit <own n>`), and only your own section. Never overwrite a PR body from a shared file.
- Art work: record which model designed, executed and reviewed it in the PR's `Rights/Provenance` section, and update `SHA256SUMS` for evidence.
- Long detail (findings, logs, number tables) goes into a file: the PR body, a spec, or a report path named in the brief.

## Reports

A subagent's final report is short: status or verdict, head SHA, check results, what it looked at, blockers, file paths. No file dumps, no pasted logs, no restated brief. Detail goes into a file and the report points to it. A report says plainly what was **not run** and what is **inferred** rather than observed.

## Reviews

Every PR has an independent review by a top-tier agent that did not write it. The review kind follows the change:

| The PR changes | Review | Pass bar |
| --- | --- | --- |
| A playable move, enemy, room or the camera | code review plus the [agent feel check](playability-process.md#5-the-agent-feel-check) | every checklist line the work order owns is "yes", and none got worse |
| Art (sprites, rooms, effects, HUD) | the [art review](art-process.md#5-the-art-review) | the rubric's bar, in the running game |
| Code with no player-visible effect, tools, docs | code or document review | no open blocker |

- **A reviewer looks at whatever it needs.** There is no image cap and no tool-call cap. A review of something the player sees is done on the running game (captures under xvfb, frame sequences, GIFs), not on a spec and three stills. The review file lists what was looked at.
- **The orchestrator looks too.** Before merging a PR the player can see, the orchestrator opens the final in-scene result at 1x and enlarged, and names the captures it opened in a comment on the PR. An orchestrator that merges on a verdict alone has not done its job.
- **Findings go to a file.** The reviewer replies with the verdict, the blockers and the file path. Fix lists pass between agents by file path.
- **What blocks.** A defect the player can see or feel **that the PR introduces, or that its work order exists to fix,** blocks the merge. A pre-existing defect is recorded against the backlog row that owns it. Only findings the player cannot perceive (naming, refactors, a missing test for an unreachable case) may be fixed forward in a follow-up PR.
- **After fixes.** A design or logic defect gets a narrow top-tier re-review, by the same reviewer when its context is small. An execution-only fix list is checked by a medium-tier agent, and any visible fix is looked at again in the scene.
- **Who fixes (owner, 2026-12-03).** The first fix round resumes the original executor unless its context is already very large (roughly 600k cumulative tokens or more). A second or later round on an agent over roughly 400k cumulative tokens goes to a fresh agent whose brief is the fix list (by file path), the PR number and the worktree path.

## Spending

Where the budget goes: design, drawing, tuning and review of what the player sees. Where it is saved:

- **Chores to the cheaper tiers:** evidence regeneration, contact sheets, checksums, README rows, validators, CI fixes.
- **Fresh agents for reviews;** do not resume a long-lived agent for a new task (a resumed agent pays for its whole history on every call).
- **Pass file paths, not pasted content.** Read docs by headings first (`grep -n "^#" <file>`), then only the sections needed.
- **Do not poll.** Wait for CI or a long build with one blocking command and report once.
- **Do not produce paper.** No question-ID series, no per-batch packets, no adopted-default appendices. A decision is one sentence in the PR body; a status is one row in the backlog.

- **When the top-tier quota runs out,** player-visible work and reviews stop until it resets; the cheaper tiers do chores only. There are no medium-tier stand-in reviews.

Measured costs of past art routes are kept in [the pixel-art pipeline history](pixel-art-pipeline.md) and [cost-ledger.csv](cost-ledger.csv). Cost is recorded, not capped: after a work order merges, the orchestrator adds its agents' rows with `scripts/agent_cost_report.py`.

## What the orchestrator works on

- **The [backlog](../04-production/backlog.md) "Now" queue, top down.** It is ordered by what the player notices most. The orchestrator does not start items from "Later" or "Paused" and does not invent work orders outside the queue; a new idea becomes a "Later" row.
- **Finish before starting.** One work order in flight per lane (play, art), so at most two at once; one room in the feel check and one room in the art pass may run at the same time. A work order is done when the checklist lines it owns pass and it is merged; a room is done when it is `agent-passed` (see [playability process](playability-process.md#1-three-states) and [art process](art-process.md#1-three-states)). A row waiting for the owner does not hold its lane. Each lane with an open row that is not waiting keeps at least one of the three agent slots; the third goes to the play lane (combat first, owner, 2026-11-17). The art lane is not left idle for the play lane (owner, 2026-12-04 and 2026-12-15).
- **Depth before breadth** ([playability process, section 8](playability-process.md#8-depth-before-breadth)): no new room, enemy, verb or meta-system beyond what a "Now" row names while the existing ones are below the bar.
- **Decide.** The orchestrator and its designers decide every detail an agent can judge and record it in the PR. They escalate to the owner only: large blockers, legal, rights and provenance questions, contradictions with an accepted ADR, cuts of accepted features, and at most 5 playtest questions per playtest.
- **First action of every session:** `python3 scripts/playtrace_debrief.py --since <the day after the last debrief>`. If it lists human sessions, the [debrief](playability-process.md#7-the-owner-playtest) comes before any other work.

## Merging

The orchestrator may mark a PR ready and squash-merge it without waiting for the owner (owner delegation, 2026-11-18 and 2026-11-19) when all of these hold on the **final head**:

1. The independent review passed at its bar (see [Reviews](#reviews)), including any re-review or fix check.
2. The orchestrator has looked at the result (for player-visible changes).
3. The full local check list passes (owner, 2026-11-21: no waiting for GitHub CI):
   - `cargo fmt --all -- --check`
   - `cargo clippy --locked --all-targets -- -D warnings`
   - `cargo test --locked --all-targets --no-fail-fast`
   - `python3 scripts/check_docs.py`
   - `bash scripts/ci_floor01_combat.sh headless` for anything touching combat or a CI line
   - for art (a `scripts/author_*.py` generator, `assets/manifests/`, `assets/**/*.json`, `generated/art` or `tests/test_art_*.py`), after `bash scripts/export_assets.sh` (it needs `libresprite` or `aseprite` on `PATH`, or `ART_CLI`): **every test and check command of `.github/workflows/art.yml`**, today `bash scripts/check_room_layout.sh` and `python3 -m unittest discover -s tests -p '<pattern>'` for `test_art_*.py`, `test_pixelart_*.py`, `test_agent_cost_report.py` and `test_room_shots.py`. A cargo-only list once left the art lane red on `main` for seven merges
   - docs-only changes run `python3 scripts/check_docs.py` and the Python tests of any script they touch.
4. The implementer reported the exact results and the head SHA; the merge uses `gh pr merge <n> --squash --match-head-commit <sha>`.

Also:

- **Few, complete PRs.** Group the stages of one work order into one PR when their dependencies allow it. A PR is one finished thing the player (or the next agent) can use, not a slice of one. (This replaces the earlier "smallest vertical change" rule; it is no licence for speculative rewrites.)
- **Implementation PRs do not edit the backlog.** Status goes in the PR body; the orchestrator updates the backlog after the merge (the shared file conflicted on every PR).
- **Goldens.** A PR that does not mean to change behaviour keeps every golden byte-identical. A PR that means to change behaviour re-pins the affected goldens on purpose and lists them in its body. Both are normal.
- **Switches.** Merged behaviour is on by default (owner, 2026-11-26; ADR-0012), so the gate is the merge itself. A switch is kept only for a planned A/B in the next playtest, or where an ADR names one (`--no-rewards`), and an A/B switch is deleted after its playtest. No room may run a different ruleset.
- **Red main** is fixed forward by the next PR, which takes priority.
- **Merged is not accepted.** The owner accepts by playing (see [playability process, section 7](playability-process.md#7-the-owner-playtest)) and by the art batch review ([art process, section 6](art-process.md#6-owner-review)). A PR the owner marked "do not merge" stays unmerged.
- Legal, rights and provenance guardrails are never relaxed.

## Local storage for parallel agents

Owner request, 2026-11-21, after the disk filled up.

- **One lean target directory per stage, outside the worktree.** Every cargo command in an agent worktree is prefixed with `CARGO_TARGET_DIR=<session scratch>/targets/<stage> CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=line-tables-only`. None of these settings changes gameplay; `sccache` as the rustc wrapper shares compiled dependencies between stages. Agents that only run the game share one release target directory.
- **Concurrency cap (owner, 2026-12-03): at most 3 agents run at once, reviewers included.**
- **Cleanup on report and after merge.** An agent removes its own worktree (`git worktree remove <absolute path>`) and its own target directory when its checks are green, unless a fix round follows. After a merge the orchestrator removes what is left.
- **Deletion safety.** Delete only literal, absolute paths inside the session scratch directory or the agent worktree directory, through a guarded script that runs a dry run first, rejects globs, `..`, symlinks and anything outside those two prefixes, and removes registered worktrees only through `git worktree remove`. Never delete anything elsewhere in the user's home directory.

## Headless and silent agent runs

Owner request, 2026-12-03, after agent runs opened game windows and played sound on the owner's desktop. Agents work on the owner's machine while the owner uses it, so no agent run may show a window or make a sound there. The rule binds every agent, including reviewers and orchestrators, and every harness.

- **Fail closed in every shell.** Each agent shell starts with `export FLOORBREAK_AUDIO=off FLOORBREAK_SAVE=off; unset DISPLAY WAYLAND_DISPLAY`. A window run that forgets the virtual display then errors instead of appearing on the desktop.
- **No campaign save (CAMPAIGN-SAVE-01, ADR-0013).** `FLOORBREAK_SAVE=off` (and `--no-save` on the game binary) stops a live floor run from writing the campaign save slot. Every script under `scripts/` that launches the game exports it at its top and passes `--no-save` to each `floor01_scene` call; `tests/test_scripts_no_save.py` enforces the scripts. Tests and evidence use a temporary `--save-dir`, never the owner's data directory (`$XDG_DATA_HOME` or `$HOME/.local/share`).
- **Every window or render run goes through a private virtual display:** `xvfb-run -a -s '-screen 0 1920x1080x24' <command>`, or the agent's own `Xvfb :N` with `DISPLAY=:N` set for that command only. This covers the render, cine and replay lanes of `scripts/ci_floor01_combat.sh`, `scripts/check_f01_owner_commands.sh`, GIF and still captures, and anything else that opens a Bevy window.
- **No sound:** pass `--no-audio` to the game binaries wherever they accept it, in addition to `FLOORBREAK_AUDIO=off`.
- **Never** use the owner's real display, their PulseAudio or PipeWire session, `xdotool` against the real display, or `tools/record-run.sh` on the real desktop. Those are for the owner's own playtests.
- **The owner's recordings are read-only.** Agents read the PLAYTRACE directory to debrief a playtest; they never write, move or delete anything in the owner's data directory, and nothing copied from it carries a local path, a user name, a host name or a time of day into the repository.
- **Results do not change.** The simulation runs on a fixed tick, and the window and audio are presentation-only, so a run under Xvfb with audio off gives the same hashes, goldens and evidence as one on a real display. Under Xvfb, wall-clock frame timing is not a performance benchmark (see [testing](../03-tech/testing.md)).
- **What a headless agent cannot judge:** sound, controller feel and comfort in motion. Reports say so instead of guessing.
