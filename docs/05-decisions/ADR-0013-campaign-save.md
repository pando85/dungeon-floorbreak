# ADR-0013: Campaign save, one slot, versioned, outside the simulation hash

- **Status:** Proposed, adopted by the orchestrator under the design-defaults directive (owner directive of 2026-11-19). Not accepted: the owner may change any value in a follow-up PR, and game feel stays the owner's call after play. Core implemented by EXT-2a (the save, `--continue`, the fail-closed switches, floor transition); the capability record's grant path (item 8) and the `campaign_rewards` gate (item 9) are EXT-2b. Implementation notes and the questions EXT-2a raised (EXT-Q48 to EXT-Q51) are in the [F01-EXTRAS work order](../07-agents/f01-extras-workorder.md).
- **Date:** 2026-12-03
- **Decision scope:** CAMPAIGN-SAVE-01: what a campaign save stores, when it is written, how it is versioned and migrated, how it stays out of the deterministic simulation, what crosses a floor transition, and the record model for persistent capabilities (REW-08 and later `story_capability` grants).
- **Related:** [ADR-0010](ADR-0010-combat-first-progression.md) (items 2, 3 and 8: story-earned capabilities are campaign progression, floor rewards are floor-scoped, grants use idempotent receipts), [ADR-0012](ADR-0012-rewards-on-by-default.md), [REWARDS-01 design](../01-design/combat-rewards-and-no-inventory-v1.md), [REWARDS-01 work order](../07-agents/rewards-01-workorder.md) (CAMPAIGN-SAVE-01, REW-08), [F01-EXTRAS work order](../07-agents/f01-extras-workorder.md) (EXT-2, EXT-Q12..EXT-Q21), [rewards roadmap](../04-production/rewards-roadmap.md)

## Context

Floor 1 runs as a chain of processes: each room is one process, and `src/f01_run.rs` relaunches the next room with the run state on its command line (`--f01-carry` for the story ledger, `--f01-run-tally`, `--f01-audience`, and from REW-B `--f01-rewards` for the floor reward snapshot). Nothing is written to disk, so quitting loses the run, and nothing defines what survives the end of a floor.

ADR-0010 already fixed the principle: story-earned capabilities are campaign progression, floor rewards are not. The story ledger (`UnlockLedger`) already has an idempotent `grant`, `snapshot`/`restore` and a `hash_into` that mixes nothing while the ledger is empty. REW-08 (one persistent enhancement) and REW-07's `story_capability` category both need a defined persistent record before they can ship. This ADR is that contract.

## Decision

1. **One slot, one file.** `slot0.json` in `$XDG_DATA_HOME/dungeon-floorbreak/saves/` (fallback `$HOME/.local/share/dungeon-floorbreak/saves/`); `--save-dir <dir>` overrides the directory. Writes are atomic (write `slot0.json.tmp`, flush, sync, rename). A new run first renames an existing slot to `slot0.prev.json` (one backup). No cloud sync, no multiple slots, no title menu in v1.

2. **Save points.** Written only at a run boundary decided by `f01_run::on_exit`: `room_entry` of the next room after a room is cleared, and `floor_complete` after the floor ends. Never mid-room, on death, on an attempt restart or on quit, so a save always describes a state the relaunch chain already produces.

3. **Who writes: live input only (the ADR-0011 scope, PT-Q12).** Only a live-input, non-scripted `--f01-run` session writes the save: `save_enabled = live_input() && !--no-save && FLOORBREAK_SAVE != "off"`, where `live_input()` is the same predicate that decides PLAYTRACE recording. Scripted, headless, CI, capture, presim, fixture, party-fixture, autopilot, pilot, smoke and PLAYTRACE-replay paths never write a save, whatever else they are given. `--save-dir <dir>` only moves the directory; it never turns writing on.
   - **Fail closed.** `--no-save` and the environment switch `FLOORBREAK_SAVE=off` each disable writing. They are mandatory in every script, check, evidence capture and agent run: the agent shell line in `AGENTS.md` and `docs/07-agents/agent-orchestration.md` gains `FLOORBREAK_SAVE=off` next to `FLOORBREAK_AUDIO=off`, every script that launches a game binary exports it and passes `--no-save`, and a test enforces this.
   - A test proves that scripted and autopilot runs never write the save (an empty temporary `XDG_DATA_HOME` stays empty). A test or a fixture never reads the default save directory.

4. **Schema v1.**

   ```json
   {
     "schema": "floorbreak-campaign-save",
     "version": 1,
     "content": {
       "story_table_hash": "0x...",
       "rewards_tuning_hash": "0x...",
       "manifest_hash": "0x..."
     },
     "position": { "floor": "f01", "kind": "room_entry", "room": "rest_camp" },
     "campaign": {
       "ledger": { "version": 1, "held": [], "receipts": [] },
       "floors_completed": []
     },
     "floor": {
       "rewards": null,
       "tally": "rooms:ticks:deaths:restarts",
       "audience": null
     },
     "gameplay_flags": { "companion": "cf02_free", "rewards": true }
   }
   ```

   - `campaign.ledger` is exactly the existing `LedgerSnapshot` (`held` and `receipts` with `tick` and `source`).
   - `floor.rewards` is the REW-03 floor snapshot (its own versioned JSON), or `null` with rewards off.
   - `floor.tally` and `floor.audience` use the existing carry encodings (`--f01-run-tally`, `--f01-audience`).
   - `position.kind` is `room_entry` or `floor_complete`; `room` is a manifest room id, never an index.
   - `gameplay_flags` is an allowlist of sim-affecting launch flags (the companion profile id, the rewards switch, `campaign_rewards`, the story-flag switches the run passes). Display, audio, window and debug flags are never saved.
   - Every struct uses `deny_unknown_fields`; the file holds no absolute path, user name or host name.
   - `content` hashes are diagnostic: a mismatch prints a one-line warning and the load continues, because content changes between builds are expected during development. Ids are what must resolve (item 5).

5. **Versioning and migration.**
   - `version` is an integer. Migrations are chained pure functions `v(n) -> v(n+1)` in `src/campaign_save.rs`, each with a committed example file and a test.
   - A save with a **newer** version than the build knows is refused: it is not loaded, and it is never overwritten without first being renamed to `slot0.v<N>.bak`.
   - An unknown REW-03 snapshot version inside `floor.rewards` resets only the floor section (the player resumes at the saved room with an empty floor reward state; the campaign ledger is kept) and prints a warning.
   - An unknown capability id in the ledger, or a `position.room` that the manifest no longer lists, is an error: `--continue` refuses with a one-line message and never starts a new run over the file.
   - Truncated or invalid JSON is the same error; the game never crashes on a save.

6. **Determinism: the save is not part of the simulation.** Loading a save produces exactly the argv carries that `relaunch_argv` would produce for `position.room` (`--f01-room`, `--f01-carry`, `--f01-rewards`, `--f01-run-tally`, `--f01-audience`, plus the saved `gameplay_flags`), and the room starts as any relaunched room does. The only save data that can influence the sim hash is what those carries already feed (the explicit carried ledger, which `hash_into` mixes only when non-empty, and the floor reward snapshot). The save file, its path, its timestamps and the content-hash block never enter any hash. Parity test: for every manifest room, the state hash after 600 ticks of a fixed scripted input is identical whether the room was reached by relaunch or by `--continue`. On `--continue`, a launch flag that conflicts with a saved gameplay flag prints a warning and the saved value wins.

7. **What crosses a floor transition.** `cross_floor` is a pure function from a `floor_complete` save to the next floor's first `room_entry`:
   - **Kept:** the whole campaign ledger (every held capability and every receipt) and `floors_completed` (the finished floor id is appended).
   - **Dropped:** the floor section: floor modifiers, momentum, pending supplies, notoriety, sponsor eligibility receipts (pending or resolved), the audience carry. The tally is archived into `floors_completed` as `{floor, tally}` and the new floor starts a fresh tally.
   - This is ADR-0010 item 3 (distinct reward lifetimes) made concrete: nothing floor-scoped survives, nothing campaign-scoped is lost.

8. **The capability record.** This item squares with ADR-0010 item 2 ("canon-verified or human-approved exceptional objects"): the owner's scheduling answer of 2026-12-03 (rewards roadmap, section G) is the human approval of the path, namely that named persistent objects are drafted as adopted defaults and flagged for lore review, and nothing appears before its story chapter. Each such object therefore stays a draft under owner lore review until the owner approves its name and text; the engine record below is name-neutral. A persistent capability is one ledger receipt: `{hero, capability, tick, source}`, granted through `UnlockLedger::grant`, which is idempotent (a second grant of a held id returns `None` and records nothing). There is no separate inventory, no equip slot and no removal. Source conventions: `trigger:<trigger id>` for story triggers (with a `:exit` suffix for an exit fallback), `sponsor:<receipt id>` for REW-07 `story_capability` grants. Capability rows that improve another capability name it in an optional `enhances` field (additive and defaulted, so the story table's `schema_version` stays 1); such rows are campaign records and are never held by a room pin or by `Loadout::All`, so existing goldens are unchanged.

9. **Gating.** Writing saves is independent of the rewards switch; what the save carries follows it (with `--no-rewards`, `floor.rewards` is `null` and no sponsor or REW-08 grant happens).
   - **`campaign_rewards`.** Campaign-scoped grants (REW-08 and later campaign records) need both: the gate flag `campaign_rewards` is on exactly when rewards are on **and** the save is enabled (item 3). `--no-rewards`, `--no-save`, `FLOORBREAK_SAVE=off` and every scripted path, fixture, pilot and smoke leave it off. Story triggers read it through the optional `requires_flag` field (F01-EXTRAS EXT-AD-GATE); triggers without that field arm exactly as before.
   - **PLAYTRACE.** The session header records `campaign_rewards` (an appended field), and a replay uses the recorded value instead of recomputing it, so a replay is never a save-enabled session but still re-simulates the grant the live session made.
   - Every existing golden and fixture stays byte-identical because no fixture writes or reads a save and none enables `campaign_rewards`.

## Consequences

- A Floor 1 run survives quitting between rooms, and the contract for the second floor exists before the second floor does.
- REW-08 and REW-07's `story_capability` category have a single, idempotent, testable persistence path.
- The relaunch chain stays the only way a room starts, so determinism, replays and goldens are untouched; the price is that saving mid-room is not possible in v1.
- One slot means a new run replaces the old one (with one backup); multi-slot and a title menu are later work if the owner wants them.
- Content changes between builds can make an old save refuse to load (removed capability or room). During development that is accepted; a release build would need a policy for retired ids, recorded in a later ADR.

## Alternatives considered

- **Save mid-room (full sim state).** Rejected for v1: it would serialize the whole combat state, couple the save schema to every gameplay struct and risk save-dependent divergence. Room boundaries already have a carry format.
- **Saves inside the sim hash.** Rejected: the save must be a transport for the existing carries, not a new input; otherwise every golden would depend on the save format.
- **A separate persistent-item inventory.** Rejected by ADR-0010 and the no-inventory design; the ledger receipt is the record.
- **Carry floor rewards across floors.** Rejected by ADR-0010 item 3 (floor modifiers are a floor lifetime).
