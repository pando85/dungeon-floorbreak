# Work order protocol

## Operating principle

Code and art are made by agents; the owner sets priorities, plays, and decides what is kept. One work order is one finished thing the player (or the next agent) can use. Rules for tiers, briefs, reviews and merging are in [agent-orchestration.md](agent-orchestration.md); what "finished" means is in the [playability process](playability-process.md) and the [art process](art-process.md). Work orders come from the "Now" queue of the [backlog](../04-production/backlog.md), in order.

## What a work order states

A work order is a backlog row plus, when it needs more than a row, one page:

- **For the player:** what gets better and how a person would notice.
- **Evidence:** the debrief or audit rows it answers, and the capture of the current state.
- **Design page:** per the [playability process](playability-process.md#2-the-design-page) or the [art process](art-process.md#2-the-design).
- **Acceptance:** checks an agent can run and things an agent must look at. Never only hashes and tests.
- **Cut:** what is removed or switched off.
- **Not in scope.**

Do not write a work order that is longer than the change deserves. Earlier work orders in this folder run to hundreds of lines and question-ID tables; they are history and are not a template.

## Prompt template

```text
You are working on Dungeon Floorbreak. Read AGENTS.md first.
Work order: [ID and title, backlog row]
For the player: [what gets better]
Read: [files and sections; the debrief/audit rows; what is already ruled out]
Constraints: [non-goals, ADRs, files that must not change]
Acceptance: [checks to run] and [what you must look at in the running game]
Rules: headless shell line; English only; no local paths; your own worktree; never merge;
       no unauthorized franchise assets; no fabricated execution;
       preserve deterministic gameplay and contracts.
Report: verdict, head SHA, check results, what you looked at, what was not run, file paths.
```

## PR template

`Why (for the player)`, `Change`, `Before / After` (captures of the running game for anything visible or playable), `Decisions` (plain sentences), `Acceptance`, `Commands & Results`, `Goldens` (untouched, or re-pinned on purpose and listed), `Performance Data` (for performance-sensitive work), `Rights/Provenance`, `Risks`, `Owned lines` (the checklist lines and standards this work order owns, with the result of each). If work cannot finish, open a clear partial PR with the failing checks and a reproducible blocker; never mark incomplete work as delivered.

## Agent coordination

Do not let two agents rewrite the same canonical sprite, combat schema, room or terrain grid type at once. The integrator owns schema migrations and dependency changes. Parallelise on separate artifacts with stable contracts.

## ADR discipline

Create a new `ADR-XXXX` when changing the engine, the destructive-terrain representation, the camera model, the network strategy, IP packaging or rendering source conventions. An ADR states the decision, the alternatives, the reason, the consequences and what is reversible.
