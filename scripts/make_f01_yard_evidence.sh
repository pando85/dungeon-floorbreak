#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# ENEMY-2: the real Bevy evidence of the yard (`--scene f01_late --f01-room yard --yard-pilot carl --cf02-seed 5`).
#
# Each clip is a window capture (`--capture-sequence TICK:STEP:COUNT`) rendered under xvfb at 640x360 (`--scale 1`, so every
# GIF is 1x) and assembled by scripts/room_gif.py at game speed. Every clip and the room still are captured TWICE (two full
# passes) and the two outputs must be byte-identical; each capture also checks that the window's final COMBAT_STATE hash
# equals the headless run's of the same tick (the art is presentation only).
#
# Output (OUT, default docs/evidence/f01-yard): bard.gif, chopper.gif, scene_yard_640x360.png and capture_lines.txt (one
# YARD_CLIP / YARD_STILL line per file).
#
# Needs the debug binary (cargo build --locked --bin floor01_scene), the exported atlases (bash scripts/export_assets.sh),
# xvfb-run, flock, Pillow and ImageMagick.
#   BIN=<floor01_scene> (default ./target/debug/floor01_scene)
#   OUT=<evidence dir> (default docs/evidence/f01-yard)
#   CAPTURES=<scratch dir, under artifacts/> (deleted first)
# Every window runs under xvfb-run (never the real display) with --no-audio.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN:-./target/debug/floor01_scene}"
out="${OUT:-docs/evidence/f01-yard}"
caps="${CAPTURES:-artifacts/f01-yard-evidence}"
case "$caps" in
  artifacts/?*) ;;
  *) echo "refusing scratch dir '$caps': it must be a path under artifacts/" >&2; exit 2 ;;
esac
lock="${ROOM_CAPTURE_LOCK:-${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/dungeon-floorbreak-room-capture-$(id -u).lock}"
if [[ "$lock" != off ]]; then
  exec 9>"$lock"
  flock -x 9
fi
rm -rf "$caps"
mkdir -p "$caps" "$out"
res=640x360
# name:pilot:first:step:count
#   bard     (carl) the Goblin Bomb Bard: the 40-tick tell (frames 7 and 8), the throw (9 and 10), the VFX-01 bomb in flight and on the
#            floor, Carl's push kick sending it back, and its burst that fells the Bard (the returned bomb is Carl's)
#   chopper  (carl) the Goblin Copper Chopper: the 48-tick engine tell, the charge with its exhaust puffs and wheel dust, the ram,
#            Carl's jump over it, the crash into the scrap stack (the crash burst, the stack breaking) and the wreck smoke
clips=(
  bard:carl:250:4:40
  chopper:carl:610:4:42
)
still_tick=330
state() { grep "^COMBAT_STATE " "$1" | tail -n 1 | sed -E 's/.* hash=([0-9a-f]+).*/\1/'; }
common=(--companion off --scene f01_late --f01-room yard --cf02-seed 5)
# capture PILOT FIRST STEP COUNT DIR: window frames, then the headless hash of the last tick
capture() {
  local pilot="$1" first="$2" step="$3" count="$4" dir="$5"
  local last=$((first + step * (count - 1)))
  for attempt in 1 2 3; do
    rm -rf "$dir"; mkdir -p "$dir"
    xvfb-run -a -s '-screen 0 1920x1080x24' "$bin" --no-save --no-audio --no-record --scale 1 "${common[@]}" --yard-pilot "$pilot" \
      --capture-sequence "$first:$step:$count" --capture-dir "$dir" > "$dir/run.log" 2>&1 || true
    grep -q '^FLOOR1_CAPTURE_SEQUENCE_DONE' "$dir/run.log" && break
    [[ "$attempt" -lt 3 ]] || { echo "capture $dir failed 3 times: see $dir/run.log" >&2; exit 1; }
  done
  grep -q '^F01_YARD_ART drawn' "$dir/run.log" || { echo "the yard presenter did not draw: see $dir/run.log" >&2; exit 1; }
  "$bin" --no-save --headless-floor01-smoke "${common[@]}" --yard-pilot "$pilot" --capture-tick "$last" > "$dir/headless.log" 2>&1
  local frames; frames="$(find "$dir" -name 'frame_*.png' | wc -l)"
  [[ "$frames" == "$count" ]] || { echo "$dir: $frames frames, expected $count" >&2; exit 1; }
  local frame; frame="$(find "$dir" -name 'frame_*.png' | sort | head -n 1)"
  [[ "$(identify -format '%wx%h' "$frame")" == "$res" ]] || { echo "bad size: $frame" >&2; exit 1; }
}
for pass in 1 2; do
  for clip in "${clips[@]}"; do
    IFS=: read -r name pilot first step count <<<"$clip"
    capture "$pilot" "$first" "$step" "$count" "$caps/pass$pass-$name"
    python3 scripts/room_gif.py "$caps/pass$pass-$name" "$caps/pass$pass-$name.gif" --step-ticks "$step"
  done
  capture carl "$still_tick" 1 1 "$caps/pass$pass-still"
  cp "$(find "$caps/pass$pass-still" -name 'frame_*.png' | sort | tail -n 1)" "$caps/pass$pass-still.png"
done
rm -f "$out"/*.gif "$out"/scene_*.png "$out"/capture_lines.txt
fail=0
for clip in "${clips[@]}"; do
  IFS=: read -r name pilot first step count <<<"$clip"
  a="$caps/pass1-$name.gif" b="$caps/pass2-$name.gif"
  same=no; cmp -s "$a" "$b" && same=yes
  window="$(state "$caps/pass1-$name/run.log")"
  headless="$(state "$caps/pass1-$name/headless.log")"
  match=no; [[ -n "$window" && "$window" == "$headless" ]] && match=yes
  [[ "$same" == yes && "$match" == yes ]] || fail=1
  cp "$a" "$out/$name.gif"
  echo "YARD_CLIP name=$name pilot=$pilot first_tick=$first step=$step frames=$count size=$res window_hash=$window headless_hash=$headless hash_match=$match passes_byte_identical=$same sha256=$(sha256sum "$a" | cut -d' ' -f1)" >> "$out/capture_lines.txt"
done
a="$caps/pass1-still.png" b="$caps/pass2-still.png"
same=no; cmp -s "$a" "$b" && same=yes
window="$(state "$caps/pass1-still/run.log")"
headless="$(state "$caps/pass1-still/headless.log")"
match=no; [[ -n "$window" && "$window" == "$headless" ]] && match=yes
[[ "$same" == yes && "$match" == yes ]] || fail=1
cp "$a" "$out/scene_yard_$res.png"
echo "YARD_STILL name=yard tick=$still_tick size=$res window_hash=$window headless_hash=$headless hash_match=$match passes_byte_identical=$same sha256=$(sha256sum "$a" | cut -d' ' -f1)" >> "$out/capture_lines.txt"
cat "$out/capture_lines.txt"
exit "$fail"
