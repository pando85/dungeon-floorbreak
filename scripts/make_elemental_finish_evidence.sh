#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# ENV-FINISH-ELEMENTAL evidence: real 640x360 window stills of the scalded and dissolved finishes, captured TWICE
# (the two PNGs must be byte-identical) with the window's final COMBAT_STATE hash equal to the headless run's of the
# same tick (the art is presentation only). No deterministic pilot reaches a real steam or acid kill (ENVF evidence),
# so the stills use the evidence lab `--death-lab-elemental burned|dissolved`, which plays that finish for the jab
# kills of the existing pilots: the boiler room (steam), the hazards room (acid) and the llama fixture.
# Output: still_<name>_640x360.png, capture_lines.txt (one ELEMFIN_STILL line per still) and SHA256SUMS (with the
# contact sheets and GIFs written by `python3 scripts/author_elemental_finish.py contact|gifs`).
#   BIN=<floor01_scene> (default ./target/debug/floor01_scene)   OUT=<evidence dir>   needs xvfb-run, flock and
#   the exported atlases (bash scripts/export_assets.sh).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN:-./target/debug/floor01_scene}"
out="${OUT:-docs/evidence/env-finish-elemental}"
caps="${CAPTURES:-artifacts/elemental-finish-evidence}"
case "$caps" in artifacts/?*) ;; *) echo "scratch dir must be under artifacts/" >&2; exit 2 ;; esac
lock="${ROOM_CAPTURE_LOCK:-${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/dungeon-floorbreak-room-capture-$(id -u).lock}"
if [[ "$lock" != off ]]; then exec 9>"$lock"; flock -x 9; fi
rm -rf "$caps"; mkdir -p "$caps" "$out"
# name|scene flags|lab finish|tick. Goblin 0 (variant A) falls at tick 71 in the boiler and 259 in the hazards room,
# goblin 1 (variant B) at 187 and 699; the llama of cp05_llama_down at 63.
stills=(
  "steam_goblin_a_remains|--scene f01_late --f01-room boiler --room-pilot valve|burned|128"
  "steam_goblin_b_scald|--scene f01_late --f01-room boiler --room-pilot valve|burned|200"
  "steam_llama_scald|--fixture cp05_llama_down|burned|72"
  "steam_llama_remains|--fixture cp05_llama_down|burned|122"
  "acid_goblin_a_sink|--scene f01_late --f01-room hazards --room-pilot haz_tactical|dissolved|276"
  "acid_goblin_a_residue|--scene f01_late --f01-room hazards --room-pilot haz_tactical|dissolved|326"
  "acid_goblin_b_sink|--scene f01_late --f01-room hazards --room-pilot haz_tactical|dissolved|722"
  "acid_llama_slump|--fixture cp05_llama_down|dissolved|82"
  "acid_llama_residue|--fixture cp05_llama_down|dissolved|122"
)
state() { grep "^COMBAT_STATE " "$1" | tail -n 1 | sed -E 's/.* hash=([0-9a-f]+).*/\1/'; }
capture() { # flags lab tick dir
  local flags="$1" lab="$2" tick="$3" dir="$4"
  for attempt in 1 2 3; do
    rm -rf "$dir"; mkdir -p "$dir"
    # shellcheck disable=SC2086
    xvfb-run -a -s '-screen 0 1920x1080x24' "$bin" --no-save --no-audio --no-record --scale 1 $flags --death-lab-elemental "$lab" \
      --capture-sequence "$tick:1:1" --capture-dir "$dir" > "$dir.log" 2>&1 || true
    grep -q '^FLOOR1_CAPTURE_SEQUENCE_DONE' "$dir.log" && break
    [[ "$attempt" -lt 3 ]] || { echo "capture $tick failed 3 times: see $dir.log" >&2; exit 1; }
  done
}
: > "$out/capture_lines.txt"
for spec in "${stills[@]}"; do
  IFS='|' read -r name flags lab tick <<<"$spec"
  capture "$flags" "$lab" "$tick" "$caps/$name.1"
  capture "$flags" "$lab" "$tick" "$caps/$name.2"
  # shellcheck disable=SC2086
  "$bin" --no-save --headless-floor01-smoke $flags --death-lab-elemental "$lab" --capture-tick "$tick" > "$caps/$name.headless.log" 2>&1
  f1="$(find "$caps/$name.1" -name 'frame_*.png' | sort | tail -n 1)"
  f2="$(find "$caps/$name.2" -name 'frame_*.png' | sort | tail -n 1)"
  identical=no; cmp -s "$f1" "$f2" && identical=yes
  wh="$(state "$caps/$name.1.log")"; hh="$(state "$caps/$name.headless.log")"
  match=no; [[ -n "$wh" && "$wh" == "$hh" ]] && match=yes
  cp "$f1" "$out/still_${name}_640x360.png"
  echo "ELEMFIN_STILL name=$name flags=\"$flags\" lab=--death-lab-elemental=$lab tick=$tick size=640x360 window_hash=$wh headless_hash=$hh hash_match=$match passes_byte_identical=$identical sha256=$(sha256sum "$f1" | cut -d' ' -f1)" | tee -a "$out/capture_lines.txt"
  [[ "$match" == yes && "$identical" == yes ]] || { echo "still $name failed its checks" >&2; exit 1; }
done
(cd "$out" && sha256sum ./*.png ./*.gif ./capture_lines.txt | sed 's# \./# #' > SHA256SUMS)
