# Agent orchestration rules

These rules apply to any orchestrator and subagent setup working on this repository, whether it runs in opencode, Claude Code or another harness. They are tool-agnostic: they name capability tiers, not products. They complement [AGENTS.md](../../AGENTS.md) (mandatory project rules) and [workorders.md](workorders.md) (work order protocol). Where they conflict with AGENTS.md, AGENTS.md wins.

## Model tiers

| Tier | Role | Claude | opencode |
| --- | --- | --- | --- |
| **Top tier** | Most capable and most expensive. Used sparingly. | Claude Opus | The top model configured for the session's provider. With Anthropic models, same as the Claude column. |
| **Medium tier** | Default workhorse. | Claude Sonnet | The medium model configured for the session's provider. With Anthropic models, same as the Claude column. |
| **Light tier** | Cheap and fast, for mechanical work. | Claude Haiku | The light model configured for the session's provider. With Anthropic models, same as the Claude column. |

Assignment:

- **Top tier:** design where no settled spec exists, independent art or game-feel review, and decisions that need judgment.
- **Medium tier:** all execution: implementation, tests, evidence, CI work and docs, plus checking a fix list against a review.
- **Light tier:** searches, lookups and log triage.

Pixel-art work orders are routed by [difficulty](pixel-art-pipeline.md#routing-by-difficulty).

Default to the medium tier. Using the top tier needs a stated reason in the brief. Split a task before routing it: give only its hard core to the top tier and send the surrounding chores (tests, evidence, docs, CI) to the medium tier in a separate brief.

## Standard brief

Every brief states these items, and no more than needed:

- **Goal:** one observable outcome.
- **Read:** the files and sections to read (paths and headings, not whole trees).
- **Constraints:** non-goals, relevant ADRs, files that must not change, and what is already ruled out.
- **Acceptance criteria:** verifiable bullets.
- **Report format:** see [Reports](#reports).

Boilerplate that applies to every brief (an orchestrator may keep it in one reusable file and point briefs at it instead of retyping it):

- Follow [AGENTS.md](../../AGENTS.md): English only, no attribution lines in commits or PRs, no local machine paths, tokens or private information in commits, PR bodies or evidence.
- Start every shell with `export FLOORBREAK_AUDIO=off FLOORBREAK_SAVE=off; unset DISPLAY WAYLAND_DISPLAY` and run windows only under `xvfb-run` (see [Headless and silent agent runs](#headless-and-silent-agent-runs)).
- Work in your own worktree or branch. Push with `git push origin HEAD:refs/heads/<branch>`. Never merge. Never mark a PR ready for review unless the brief says so.
- Before pushing, run the checks the change needs: `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --all-targets`, and `python3 scripts/validate_assets.py` when art changes. Docs-only changes run `python3 scripts/check_docs.py`.
- Wait for CI as described in [CI waiting](#ci-waiting).
- Kill processes by PID only; never use a broad `pkill`/`pgrep -f` that can hit another agent's runs.
- Do not overwrite a PR body from a shared file. Edit only your own section with `gh pr edit`.
- Edit a PR body only by the explicit number of your own PR (`gh pr edit <own n>`). Never rely on the current branch, a default PR lookup or a shared body file to pick the PR. Reason: PR #161's body was once replaced by another PR's body by a command nobody identified; it was caught in review and restored.
- Art work: record which model designed, executed and reviewed it in the PR's `Rights/Provenance` section, and update `SHA256SUMS` for evidence.
- Long detail (findings, logs, number tables) goes into a file: the PR body, a spec, or a report path named in the brief.

## Reports

A subagent's final report is about 15 lines or fewer: status or verdict, head SHA, CI state, blockers and open questions, and file paths. It contains no file dumps, no pasted logs and no restated brief. Detail goes into a file and the report points to it.

## CI waiting

Wait for CI in the foreground with a blocking command, for example `gh pr checks <n> --watch`, and report once when it finishes. Do not start background monitors or watchers: each one fires its own notification later and adds to the orchestrator's context.

## Reviews

A reviewer writes its full findings to a file and replies with only the verdict, the list of blockers and the file path. Fix lists pass between agents by file path, never pasted inline.

**Fix-round policy (owner, 2026-12-03).** Who fixes a review's findings depends on how much context the executor already carries, measured in cumulative tokens:

- **First fix round:** resume the original executor agent (it already knows the code and the evidence), unless its context is already very large (roughly 600k or more cumulative tokens). In that case follow the second-round rule below.
- **Second or later round on an agent over roughly 400k cumulative tokens:** start a fresh medium-tier fix agent. Its brief is short and exact: the fix list (by file path), the PR number and the worktree path. Do not resume the long-lived agent.
- This sits inside [speed mode](#speed-mode): the fix check, and a top-tier re-review only after a design or logic defect, are unchanged. The policy decides only which agent does the fixing.

## Top-tier budget

Measured reason: in a recorded run, top-tier art agents used about 450-600k tokens each, and several ran twice. The cost came from long, tool-heavy runs in which every tool call re-reads the whole context. One designer made 41 tool calls and used about 518k tokens, much of it regenerating evidence, updating checksums and waiting on CI. A resumed long-lived agent pays for its entire history on every call.

Rules:

- **Designers (top tier):** produce the key frames or design and the written spec, push once, and stop. Evidence regeneration, contact sheets, checksums, README rows, validators and CI fixes go to the medium tier.
- **Reviews (top tier):** one round per review with a fixed input: the spec section plus at most about 3 images (for example a contact sheet, a scene shot and a GIF). Findings go to a file.
- **Re-review (top tier):** only after a design defect. When a review found execution items only, a medium-tier agent checks the fix list instead.
- **Agent lifetime:** start a fresh, short brief for each review round. Do not resume a long-lived top-tier agent.
- **Gameplay checks:** routine visual and feel checks for gameplay PRs go to the medium tier. The top tier is used only for real feel or design decisions.

### Temporary review gate (owner decision 2026-11-20)

- The top-tier weekly quota is exhausted until 2026-11-25.
- Until then, independent reviews are done by a separate medium-tier agent, never by the PR's author.
- PRs merge on green CI on the final head (superseded by the local-validation merge in [Speed mode](#speed-mode), 2026-11-21).
- Every PR merged under this gate owes a top-tier re-review after the reset. Defects found then are fixed in follow-up PRs.
- The PRs that owe a re-review are listed in [the backlog](../04-production/backlog.md#top-tier-re-review-owed-temporary-gate).

## Speed mode

Owner directive, 2026-11-20: optimize the work, merge what you are almost sure works or can be fixed later; intermediate instability is acceptable, the end result must be good. The same rule is recorded in [AGENTS.md](../../AGENTS.md#model-routing-for-art-work).

- **No backlog edits in implementation PRs.** They do not touch `docs/04-production/backlog.md`; status notes go in the PR body (behavior, evidence, adopted defaults, shared-file edits). The orchestrator batch-updates the backlog after merges.
- **Review stays, re-review shrinks.** An independent top-tier review is still required before merge. Non-blocking findings may be fixed forward in a follow-up PR. After a fix list, a medium-tier fix check is enough to merge; a top-tier re-review is needed only when the review found a design or logic defect.
- **Group related stages.** Related stages of one work order may ship as one PR when their dependencies allow it (for example CF02-A+H in [the COMBAT-FUN-02 work order](combat-fun-02-workorder.md#parallel-groups)). The grouped PR keeps the acceptance criteria and fixtures of every stage it contains.

- **Local-validation merge (owner decision 2026-11-21).** Speed beats main-branch stability: "we don't need stability, we need speed". Once a PR's independent review has passed (plus its fix check, or the narrow re-review after a design or logic defect), it may merge as soon as the full local check list passes on its **final head**, without waiting for GitHub CI. The check list is `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --all-targets --no-fail-fast`, `python3 scripts/check_docs.py`, and `bash scripts/ci_floor01_combat.sh headless` for anything touching combat or a CI line. A PR that touches art (a `scripts/author_*.py` generator, `assets/manifests/`, `assets/**/*.json`, `generated/art` or `tests/test_art_*.py`) also runs the three `art.yml` Python commands, after `bash scripts/export_assets.sh` has populated `generated/art` (it needs `libresprite` or `aseprite` on `PATH`, or `ART_CLI`): `python3 -m unittest discover -s tests -p 'test_art_*.py'`, `python3 -m unittest discover -s tests -p 'test_pixelart_*.py'` and `python3 -m unittest discover -s tests -p 'test_agent_cost_report.py'`. The cargo-only list let `art-assets` stay red on `main` for seven merges (from 20617916) before anyone noticed. The implementer reports the exact results and the head SHA they ran on; the orchestrator merges with `--match-head-commit` on that SHA. CI still runs on the PR and on `main`. If it turns red on `main`, the fix-forward PR is the next priority; other merges continue unless the break blocks them. Push once per fix round, not per commit, so the CI queue stays short.
- **Group to cut CI overhead.** Prefer one PR per group of related stages whenever the plan's dependencies allow it (for example BOIL-B+C wire, BOIL-E+F, CA2-B2 with DP-B). A grouped PR still keeps every stage's acceptance criteria and fixtures.
- **What does not change.** Speed mode does not relax the legal, rights and provenance guardrails, byte-identical goldens (unless a PR explicitly changes them), flag gating of new behavior, the independent review, or the owner's game-feel review.

Rationale: serial rebases of the shared backlog file and CI queueing were the bottleneck, not the implementation work. Every PR that edited the backlog conflicted with the previous one and had to rebase and re-run CI; fewer, larger-but-related PRs and no shared hot file remove those cycles. CI-SPEED-01 cuts the other half: documentation-only PRs skip the heavy workflows and the Floor 1 scene workflow compiles its binary once. Game feel is still reviewed by the owner after merge.

**Autonomy (owner, 2026-11-20):** the orchestrator runs every work order already defined in the repo (backlog, work orders, PR sequences) to completion without asking the owner for a go-ahead. When it hits a blocker that is not very big (a design ambiguity, a small scope or sequencing choice, a reversible technical decision), it picks its own recommendation, records it as an adopted default in the PR body (and as data with an ID where the design-defaults rule applies) and continues. It escalates to the owner only for large blockers, legal/rights/provenance questions, contradictions with an accepted ADR, and the owner's game-feel review.

## Local storage for parallel agents

Owner request, 2026-11-21, after the disk filled up: parallel agents must not multiply full debug build directories.

- **One lean target directory per stage, outside the worktree.** Every cargo command in an agent worktree is prefixed with `CARGO_TARGET_DIR=<session scratch>/targets/<stage> CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=line-tables-only`. None of these settings changes gameplay; `sccache` as the rustc wrapper shares compiled dependencies between stages. Rust 1.90 and later already link with `rust-lld` by default on x86_64 Linux, so no linker setting is needed.
- **Concurrency cap (owner, 2026-12-03): at most 3 agents run at once, and reviewers count toward the cap** (executors, fix agents and reviewers alike, whatever they build). This replaces the earlier "at most four Rust-building agents" rule. Reviews run targeted tests only.
- **Cleanup on report and after merge.** An agent removes its own worktree (with `git worktree remove <absolute path>`) and its own `targets/<stage>` directory when CI or the local check list is green, unless a fix round follows. After a merge the orchestrator removes what is left.
- **Deletion safety.** Delete only literal, absolute paths inside the session scratch directory or the agent worktree directory, through a guarded script that runs a dry run first, rejects globs, `..`, symlinks and anything outside those two prefixes, and removes registered worktrees only through `git worktree remove`. Never delete anything elsewhere in the user's home directory.

## Headless and silent agent runs

Owner request, 2026-12-03, after agent runs opened game windows and played sound on the owner's desktop. Agents work on the owner's machine while the owner uses it, so no agent run may show a window or make a sound there. The rule binds every agent, including reviewers and orchestrators, and every harness.

- **Fail closed in every shell.** Each agent shell starts with `export FLOORBREAK_AUDIO=off FLOORBREAK_SAVE=off; unset DISPLAY WAYLAND_DISPLAY`. A window run that forgets the virtual display then errors instead of appearing on the desktop.
- **No campaign save (CAMPAIGN-SAVE-01, ADR-0013, EXT-Q14).** `FLOORBREAK_SAVE=off` (and `--no-save` on the game binary) stops a live floor run from writing the campaign save slot. Only a live-input, non-scripted `--f01-run` session can write one, so a scripted run never does, but the switch is mandatory anyway: every script under `scripts/` that launches the game exports it at its top and passes `--no-save` to each `floor01_scene` call, an agent brief carries it in the shell line above, and `tests/test_scripts_no_save.py` enforces the scripts. Tests and evidence use a temporary `--save-dir` (or the pure `campaign_save` module with a temporary directory), never the owner's data directory (`$XDG_DATA_HOME` or `$HOME/.local/share`).
- **Every window or render run goes through a private virtual display:** `xvfb-run -a -s '-screen 0 1920x1080x24' <command>`, or the agent's own `Xvfb :N` with `DISPLAY=:N` set for that command only. This covers:
  - `scripts/ci_floor01_combat.sh render` and the other render, cine and replay lanes;
  - `scripts/check_f01_owner_commands.sh`;
  - GIF and still captures;
  - anything else that opens a Bevy window.
- **No sound:** pass `--no-audio` to the game binaries wherever they accept it, in addition to `FLOORBREAK_AUDIO=off`.
- **Never** use the owner's real display, their PulseAudio or PipeWire session, `xdotool` against the real display, or `tools/record-run.sh` on the real desktop. Those are for the owner's own manual playtests.
- **Results do not change.** The simulation runs on a fixed tick, and the window and audio are presentation-only (the window hash equals the headless hash), so a run under Xvfb with audio off gives the same hashes, goldens and evidence as one on a real display. Under Xvfb, wall-clock frame timing is bound by the virtual display, so it is not a performance benchmark (see [testing](../03-tech/testing.md)).

## Reading discipline

Read docs by headings first (`grep -n "^#" <file>`), then read only the sections needed, using offsets and limits. Do not read a large file whole "just in case". Look at images sparingly: a reviewer looks at about 3 images per review, and an orchestrator spot check looks at 1. Pixel-level checks belong to the reviewers, not the orchestrator.
