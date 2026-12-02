# ENV-FINISH-ELEMENTAL evidence

Spec: [env-finish-elemental-spec.md](../../02-art/env-finish-elemental-spec.md). Executed by Claude Sonnet from the Claude Opus keys; independent art review pending; owner art review and game-feel review pending. The art is `prototype_fixture_unapproved`. Presentation only: every still's window hash equals the headless `COMBAT_STATE` hash of the same tick, and every still was captured twice with byte-identical PNGs (`capture_lines.txt`).

| File | What |
| --- | --- |
| `elemental_finish_preset4_x4.png`, `..._preset2_x4.png`, `..._preset1_x4.png` | Every frame of the six sheets at 4x (rows: goblin A burned, goblin B burned, goblin A dissolved, goblin B dissolved, llama burned, llama dissolved; five frames to a row, in sheet order) at gore presets 4 (3 is the same), 2 (gore muted) and 1 (gore hidden); `python3 scripts/author_elemental_finish.py contact` |
| `gif_{goblin,llama}_{scalded,dissolved}_x{1,3}.gif` | The four finishes (goblin variant A and the llama) as GIFs at 1x and 3x, gore preset 4, the manifest ticks at 60 ticks a second, the loop frames alternating for the loop length and the last hold frame shown 1.5 s; `python3 scripts/author_elemental_finish.py gifs` |
| `still_steam_*`, `still_acid_*` | 640x360 window stills at gameplay scale (goblin A and B, llama; scald, remains, sink, residue) |
| `capture_lines.txt`, `SHA256SUMS` | One `ELEMFIN_STILL` line per still (hash equality, `passes_byte_identical`) and the checksums |

**How the stills were made.** No deterministic pilot or fixture reaches a real steam or acid kill of an enemy (ENV-FINISH-A found the same). The stills use the evidence lab `--death-lab-elemental burned|dissolved` (presentation only, not a recording run), which plays the finish for the jab kills of existing pilots: the boiler room (`--room-pilot valve`), the hazards room (`--room-pilot haz_tactical`) and the `cp05_llama_down` fixture; `bash scripts/make_elemental_finish_evidence.sh`. A real steam or acid kill selects the same finish through the profiles (unit tests in `src/death.rs` and `src/death_present.rs`). Nothing here claims audio, a recording or accepted game feel. `keys/` holds the design-stage key sheets.
