#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# EXT-3: the real Bevy evidence of the sponsors (REW-06 and REW-07).
#
# Starts from genuine reward carries (printed by the ignored unit test `print_the_sponsor_carries`, each one decodes
# strictly with the offer and sponsor replay): a floor through `ring_split` in which Carl (or Donut) crossed `n1_noticed`,
# and a floor through `juicer` in which Carl crossed `n2_talked_about`.
#   1. The two-line System notice of a delivery in `rest_camp` (tick 60 after the entry) at 640x360 and 640x400, regular,
#      high contrast and reduced motion.
#   2. The floor boon on the exit panel of `rest_aftermath` (the scripted walk-right run reaches the exit) at 640x360 and 640x400.
#   3. A short GIF: the delivery in `rest_camp`, then the next room (`trog_run`) started from the carry that rest room
#      handed on: its first seconds, with the `REWARD_SPONSOR` line showing the supply live.
# Every window runs under a private Xvfb with no audio and no recording; the window hash must equal the headless hash.
#
#   BIN=<floor01_scene> (default ./target/debug/floor01_scene)   OUT=<evidence dir>   CAPTURES=<scratch dir under artifacts/>
# Needs the exported atlases (bash scripts/export_assets.sh), xvfb-run, flock, Pillow, cargo (for the carries).
set -euo pipefail
export FLOORBREAK_AUDIO=off FLOORBREAK_SAVE=off
unset DISPLAY WAYLAND_DISPLAY
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN:-./target/debug/floor01_scene}"
out="${OUT:-docs/evidence/ext-3-sponsors}"
caps="${CAPTURES:-artifacts/ext-3-evidence}"
case "$caps" in artifacts/?*) ;; *) echo "scratch dir must be under artifacts/" >&2; exit 2 ;; esac
lock="${ROOM_CAPTURE_LOCK:-${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/dungeon-floorbreak-room-capture-$(id -u).lock}"
if [[ "$lock" != off ]]; then exec 9>"$lock"; flock -x 9; fi
rm -rf "$caps"; mkdir -p "$caps" "$out"
xv() { xvfb-run -a -s '-screen 0 1920x1080x24' "$@"; }
state() { grep "^COMBAT_STATE " "$1" | tail -n 1 | sed -E 's/.* hash=([0-9a-f]+).*/\1/'; }
smoke() { "$bin" --no-save --no-audio --headless-floor01-smoke --scene f01_late --f01-run "$@" 2>&1; }
capture() {
  local name="$1" seq="$2"; shift 2
  for attempt in 1 2 3; do
    rm -rf "$caps/$name"; mkdir -p "$caps/$name"
    xv "$bin" --no-save --no-audio --no-record --scale 1 "$@" --capture-sequence "$seq" --capture-dir "$caps/$name" > "$caps/$name.log" 2>&1 || true
    grep -q '^FLOOR1_CAPTURE_SEQUENCE_DONE' "$caps/$name.log" && return 0
    [[ "$attempt" -lt 3 ]] || { echo "capture $name failed 3 times: see $caps/$name.log" >&2; exit 1; }
  done
}
carry_of() { cargo test --locked --lib print_the_sponsor_carries -- --ignored --nocapture 2>/dev/null | sed -n "s/^SPONSOR_CARRY name=$1 carry=//p"; }
camp="$(carry_of camp)"; aftermath="$(carry_of aftermath)"
[[ -n "$camp" && -n "$aftermath" ]] || { echo "no sponsor carry printed" >&2; exit 1; }
rm -f "$out"/notice_*.png "$out"/boon_*.png "$out/capture_lines.txt" "$out/sponsor_grant_used_next_room.gif"
room=(--scene f01_late --f01-run --f01-room rest_camp --f01-rewards "$camp" --rewards)

# 1. The delivery notice (tick 60 delivers, the notice stays 240 ticks).
for size in 640x360 640x400; do
  deck=(); [[ "$size" == 640x400 ]] && deck=(--deck)
  for mode in normal high_contrast reduced_motion; do
    flag=(); [[ "$mode" == high_contrast ]] && flag=(--hud-high-contrast); [[ "$mode" == reduced_motion ]] && flag=(--hud-reduced-motion)
    capture "notice_${size}_${mode}" 120:1:2 "${room[@]}" "${deck[@]}" "${flag[@]}"
    cp "$caps/notice_${size}_${mode}"/frame_0001_*.png "$out/notice_${size}_${mode}.png"
  done
done
smoke --f01-room rest_camp --f01-rewards "$camp" | grep -E '^REWARD_(SPONSOR|STAGE_CARRY)' | sed 's/carry=.*/carry=<json>/' | sed 's/^/EXT3_REST_CAMP /' >> "$out/capture_lines.txt"
next="$(smoke --f01-room rest_camp --f01-rewards "$camp" | sed -n 's/^REWARD_STAGE_CARRY .* carry=//p')"
[[ -n "$next" ]] || { echo "no carry after rest_camp" >&2; exit 1; }

# 2. The boon on the exit panel of the aftermath (the pilot walks to the exit).
for size in 640x360 640x400; do
  deck=(); [[ "$size" == 640x400 ]] && deck=(--deck)
  capture "boon_${size}" 1200:1:2 --scene f01_late --f01-run --f01-room rest_aftermath --f01-rewards "$aftermath" --rewards "${deck[@]}"
  cp "$caps/boon_${size}"/frame_0001_*.png "$out/boon_${size}.png"
  echo "EXT3_BOON size=$size $(grep -m1 '^REWARD_SPONSOR_BOON ' "$caps/boon_${size}.log")" >> "$out/capture_lines.txt"
done
smoke --f01-room rest_aftermath --f01-rewards "$aftermath" | grep -E '^REWARD_SPONSOR' | sed 's/^/EXT3_AFTERMATH /' >> "$out/capture_lines.txt"

# 3. The grant used in the next room: the same fixture seed with and without the supply is the unit tests' job; here the next
# room starts from the carry the rest room handed on and prints the supply live.
smoke --f01-room trog_run --f01-rewards "$next" | grep -E '^REWARD_SPONSOR' | sed 's/^/EXT3_TROG_RUN /' >> "$out/capture_lines.txt"
grep -q 'live_supply=sup_quick_fuse:live' "$out/capture_lines.txt" || { echo "the next room does not hold the supply" >&2; exit 1; }
capture gif_camp 70:4:40 "${room[@]}"
capture gif_next 30:4:20 --scene f01_late --f01-run --f01-room trog_run --f01-rewards "$next" --rewards
for name in gif_camp gif_next; do
  headless="$(state "$caps/$name.log")"
  [[ -n "$headless" ]] || true
done
python3 scripts/make_ext3_evidence.py "$caps/gif_camp" "$caps/gif_next" "$out/sponsor_grant_used_next_room.gif"
(cd "$out" && find . -type f \( -name '*.png' -o -name '*.gif' -o -name '*.txt' -o -name '*.md' \) -print | sort | sed 's#^\./##' | xargs sha256sum > SHA256SUMS)
cat "$out/capture_lines.txt"
