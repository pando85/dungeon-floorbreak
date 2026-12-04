#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# EXT-2b evidence: REW-08, the Counterweight strap (docs/07-agents/f01-extras-workorder.md section 4.2).
#
# Everything runs headless and silent: every window is a private Xvfb (`xvfb-run`) with `--no-audio` and
# `--no-record`; nothing touches a real display, audio device or save directory.
#   1. The aftermath crate before and after the grant, at gameplay scale (640x360 at scale 1, and 1920x1080 at
#      scale 3): the `walk` pilot of `rest_aftermath` under the QA probe `--campaign-probe` (the only way a
#      scripted run arms the `campaign_rewards` gate, EXT-Q62), one frame before Carl reaches the crate's zone
#      (x 900..940) and one shortly after the grant (the strap is granted and the COUNTERWEIGHT headline is up, EXT-Q63-AD1). The same room without
#      the probe (the gate off, as every fixture, smoke and replay) shows the crate at the same tick and no notice.
#   2. The pierced haymaker, with and without the strap: the `ext_enh_pierce_goblin` fixture (the reinforced fist and the
#      strap, the pin `ext_enh_held`) against its control `carl_prog_pierce_goblin` (the fist alone), the same script
#      and geometry; plus the Engineer launched into the arena's parapet under `cf02_rules`
#      (`ext_enh_pierce_engineer_wall`: one WallSlam).
# Every sequence is also replayed headless to its last tick; the two final COMBAT_STATE hashes must be equal (the
# presentation is read-only). Output: PNGs, GIFs, capture_lines.txt and SHA256SUMS.
#
#   BIN=<floor01_scene> (default ./target/debug/floor01_scene)   OUT=<evidence dir>   CAPTURES=<scratch dir under artifacts/>
# Needs the exported atlases (bash scripts/export_assets.sh), xvfb-run, flock and Pillow.
set -euo pipefail
unset DISPLAY WAYLAND_DISPLAY
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN:-./target/debug/floor01_scene}"
out="${OUT:-docs/evidence/ext-2b-strap}"
caps="${CAPTURES:-artifacts/ext-2b-evidence}"
case "$caps" in artifacts/?*) ;; *) echo "scratch dir must be under artifacts/" >&2; exit 2 ;; esac
# The grant tick of the probe run and the tick of the "before" still (Carl is left of the zone), read from the headless
# run so the stills follow the simulation, never a guess.
lock="${ROOM_CAPTURE_LOCK:-${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/dungeon-floorbreak-room-capture-$(id -u).lock}"
if [[ "$lock" != off ]]; then exec 9>"$lock"; flock -x 9; fi
rm -rf "$caps"; mkdir -p "$caps" "$out"
find "$out" -maxdepth 1 -type f \( -name '*.png' -o -name '*.gif' -o -name 'capture_lines.txt' \) -delete
: > "$out/capture_lines.txt"
xv() { xvfb-run -a -s '-screen 0 1920x1080x24' "$@" || true; }
state() { grep '^COMBAT_STATE ' "$1" | tail -n 1 | sed -E 's/.* hash=([0-9a-f]+).*/\1/'; }

room=(--scene f01_late --f01-room rest_aftermath --rest-pilot walk --companion off --rewards)
probe=(--campaign-probe)
grant_tick="$("$bin" --no-save --no-audio --headless-floor01-smoke "${room[@]}" "${probe[@]}" --capture-tick 600 2>&1 \
  | sed -n 's/.*tick=\([0-9]*\) kind=capability_granted.*capability=fist_reinforced_launch.*/\1/p' | head -n 1)"
[[ -n "$grant_tick" ]] || { echo "the probe run never granted the strap" >&2; exit 1; }
before=$((grant_tick - 30))
after=$((grant_tick + 20))
echo "EXT2B_TICKS grant=$grant_tick before=$before after=$after" >> "$out/capture_lines.txt"

# capture NAME TICK SCALE [flags...]: one window frame at TICK of the aftermath, plus the headless hash to the same tick.
still() {
  local name="$1" tick="$2" scale="$3" res="$4"; shift 4
  local dir="$caps/$name"
  for attempt in 1 2 3; do
    rm -rf "$dir"; mkdir -p "$dir"
    xv "$bin" --no-save --no-audio --no-record --scale "$scale" "${room[@]}" "$@" --capture-sequence "$tick:1:1" --capture-dir "$dir" > "$dir.log" 2>&1
    grep -q '^FLOOR1_CAPTURE_SEQUENCE_DONE' "$dir.log" && break
    [[ "$attempt" -lt 3 ]] || { echo "capture $name failed 3 times: see $dir.log" >&2; exit 1; }
  done
  "$bin" --no-save --no-audio --headless-floor01-smoke "${room[@]}" "$@" --capture-tick "$tick" > "$dir.headless.log" 2>&1
  local w h match=no
  w="$(state "$dir.log")"; h="$(state "$dir.headless.log")"
  [[ -n "$w" && "$w" == "$h" ]] && match=yes
  cp "$dir"/frame_*.png "$out/$name.png"
  [[ "$(identify -format '%wx%h' "$out/$name.png")" == "$res" ]] || { echo "bad size for $name" >&2; exit 1; }
  echo "EXT2B_STILL name=$name tick=$tick scale=$scale window_hash=${w:-none} headless_hash=${h:-none} match=$match" >> "$out/capture_lines.txt"
  [[ "$match" == yes ]]
}
for size in "1:640x360" "3:1920x1080"; do
  scale="${size%%:*}"; res="${size#*:}"
  still "crate_before_grant_${res}" "$before" "$scale" "$res" "${probe[@]}"
  still "crate_after_grant_${res}" "$after" "$scale" "$res" "${probe[@]}"
  still "crate_gate_off_${res}" "$after" "$scale" "$res"
done

# EXT-Q63-AD1: the COUNTERWEIGHT headline at the grant: the 1x still and a 3x crop of the notice well (a crop of the
# scale-3 frame, so no pixel is resampled).
cp "$out/crate_after_grant_640x360.png" "$out/counterweight_headline_1x.png"
python3 -c 'import sys; from PIL import Image; Image.open(sys.argv[1]).crop((1200, 950, 1920, 1080)).save(sys.argv[2])' \
  "$out/crate_after_grant_1920x1080.png" "$out/counterweight_headline_3x_crop.png"

# 2. The pierced haymaker, with and without the strap.
gif() {
  local name="$1" fixture="$2" first="$3" step="$4" count="$5" crop="$6"
  local dir="$caps/$name" last=$((first + step * (count - 1)))
  mkdir -p "$dir"
  xv "$bin" --no-save --no-audio --no-record --scale 1 --party-fixture "$fixture" \
    --capture-sequence "$first:$step:$count" --capture-dir "$dir" > "$dir/run.log" 2>&1
  "$bin" --no-save --no-audio --headless-floor01-smoke --party-fixture "$fixture" --capture-tick "$last" > "$dir/headless.log" 2>&1
  local w h match=no
  w="$(state "$dir/run.log")"; h="$(state "$dir/headless.log")"
  [[ -n "$w" && "$w" == "$h" ]] && match=yes
  echo "EXT2B_GIF name=$name fixture=$fixture first_tick=$first step=$step last_tick=$last window_hash=${w:-none} headless_hash=${h:-none} match=$match" >> "$out/capture_lines.txt"
  [[ "$match" == yes ]]
  python3 scripts/room_gif.py "$dir" "$out/$name-1x.gif" --step-ticks "$step"
  python3 scripts/room_gif.py "$dir" "$out/$name-3x.gif" --step-ticks "$step" --crop "$crop" --zoom 3
}
gif pierce_goblin_with_strap ext_enh_pierce_goblin 50 2 28 250,170,450,290
gif pierce_goblin_without_strap carl_prog_pierce_goblin 50 2 28 250,170,450,290
gif pierce_engineer_wall_with_strap ext_enh_pierce_engineer_wall 24 2 24 ${ENGINEER_CROP:-200,180,460,310}
if grep -v ' match=yes$' "$out/capture_lines.txt" | grep -v '^EXT2B_TICKS' | grep -q .; then echo "a capture's window hash differs from its headless hash" >&2; exit 1; fi
(cd "$out" && find . -type f \( -name '*.png' -o -name '*.gif' -o -name '*.txt' -o -name '*.md' \) -print | sort | sed 's#^\./##' | xargs sha256sum > SHA256SUMS)
cat "$out/capture_lines.txt"
