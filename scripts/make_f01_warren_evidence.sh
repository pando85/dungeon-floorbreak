#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# ENEMY-1: the real Bevy evidence of the warren (`--scene f01_late --f01-room warren --warren-pilot bait|bite|wall`).
#
# Each clip is a window capture (`--capture-sequence TICK:STEP:COUNT`) rendered under xvfb at 640x360 (`--scale 1`, so every
# GIF is 1x) and assembled by scripts/room_gif.py at game speed. Every clip and the room still are captured TWICE (two full
# passes) and the two outputs must be byte-identical; each capture also checks that the window's final COMBAT_STATE hash
# equals the headless run's of the same tick (the art is presentation only).
#
# Output (OUT, default docs/evidence/f01-warren): rat-bite.gif, scatterer-bite.gif, scatterer-scatter.gif, guard-armor.gif,
# guard-wall-impact.gif, clutch-spawn.gif, clutch-break.gif,
# scene_warren_640x360.png and capture_lines.txt (one WARREN_CLIP / WARREN_STILL line per file).
#
# Needs the debug binary (cargo build --locked --bin floor01_scene), the exported atlases (bash scripts/export_assets.sh),
# xvfb-run, flock, Pillow and ImageMagick.
#   BIN=<floor01_scene> (default ./target/debug/floor01_scene)
#   OUT=<evidence dir> (default docs/evidence/f01-warren)
#   CAPTURES=<scratch dir, under artifacts/> (deleted first)
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN:-./target/debug/floor01_scene}"
out="${OUT:-docs/evidence/f01-warren}"
caps="${CAPTURES:-artifacts/f01-warren-evidence}"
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
#   rat-bite           (bait) the first rat: wake, tell (head down), the lunge that bites Carl (the pilot holds still), the stomp
#   scatterer-bite     (bite) a Scatterer's tell, its bite on an idle Carl (no bot) and the stomp that defeats it
#   scatterer-scatter  (bait) a Scatterer's tell and its defeat, the second one scattering and then regrouping
#   guard-armor        (bait) the Brood Guardian: tell, the armored window, Carl backing off and jabbing, the defeat
#   guard-wall-impact  (wall) the F-W7 geometry: the resting Guardian 17 px from the left bank, one push kick slams it
#                      into the bank (the fixture setup, not a played route), the nearby Scatterer scatters
#   clutch-spawn       (bait) the egg clutch's spawn twitch and the Scatterer that climbs out (frames 2 and 3)
#   clutch-break       (bait) the clutch's last hit and break (frames 5 and 6, then the broken remnant)
clips=(
  rat-bite:bait:150:3:34
  scatterer-bite:bite:630:3:34
  scatterer-scatter:bait:630:3:42
  guard-armor:bait:725:6:46
  guard-wall-impact:wall:4:2:24
  clutch-spawn:bait:812:2:26
  clutch-break:bait:1085:2:26
)
still_tick=140
state() { grep "^COMBAT_STATE " "$1" | tail -n 1 | sed -E 's/.* hash=([0-9a-f]+).*/\1/'; }
common=(--companion off --scene f01_late --f01-room warren)
# capture PILOT FIRST STEP COUNT DIR: window frames, then the headless hash of the last tick
capture() {
  local pilot="$1" first="$2" step="$3" count="$4" dir="$5"
  local last=$((first + step * (count - 1)))
  for attempt in 1 2 3; do
    rm -rf "$dir"; mkdir -p "$dir"
    xvfb-run -a -s '-screen 0 1920x1080x24' "$bin" --no-save --no-audio --no-record --scale 1 "${common[@]}" --warren-pilot "$pilot" \
      --capture-sequence "$first:$step:$count" --capture-dir "$dir" > "$dir/run.log" 2>&1 || true
    grep -q '^FLOOR1_CAPTURE_SEQUENCE_DONE' "$dir/run.log" && break
    [[ "$attempt" -lt 3 ]] || { echo "capture $dir failed 3 times: see $dir/run.log" >&2; exit 1; }
  done
  grep -q '^F01_WARREN_ART drawn' "$dir/run.log" || { echo "the warren presenter did not draw: see $dir/run.log" >&2; exit 1; }
  "$bin" --no-save --headless-floor01-smoke "${common[@]}" --warren-pilot "$pilot" --capture-tick "$last" > "$dir/headless.log" 2>&1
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
  capture bait "$still_tick" 1 1 "$caps/pass$pass-still"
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
  echo "WARREN_CLIP name=$name pilot=$pilot first_tick=$first step=$step frames=$count size=$res window_hash=$window headless_hash=$headless hash_match=$match passes_byte_identical=$same sha256=$(sha256sum "$a" | cut -d' ' -f1)" >> "$out/capture_lines.txt"
done
a="$caps/pass1-still.png" b="$caps/pass2-still.png"
same=no; cmp -s "$a" "$b" && same=yes
window="$(state "$caps/pass1-still/run.log")"
headless="$(state "$caps/pass1-still/headless.log")"
match=no; [[ -n "$window" && "$window" == "$headless" ]] && match=yes
[[ "$same" == yes && "$match" == yes ]] || fail=1
cp "$a" "$out/scene_warren_$res.png"
echo "WARREN_STILL name=warren tick=$still_tick size=$res window_hash=$window headless_hash=$headless hash_match=$match passes_byte_identical=$same sha256=$(sha256sum "$a" | cut -d' ' -f1)" >> "$out/capture_lines.txt"
cat "$out/capture_lines.txt"
exit "$fail"
