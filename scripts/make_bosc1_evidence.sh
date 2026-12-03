#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# BOSC-1: the real Bevy evidence of the Ball of Swine's wide arena (`--scene f01_late --f01-room bos`, room 19).
#
# Four GIFs, each at the two rest widths of the automatic camera, all rendered in the real window under xvfb (never on a
# real display; the script unsets DISPLAY and WAYLAND_DISPLAY and runs the binary silent):
#   gate_hit     the `bos_gate` pilot: Carl pulls the floor lever as a roll crosses the gate, the descending gate hits the Ball
#   support      the `bos_weight` pilot: two kicks on the outer support, the post topples, the weight falls on the stunned Ball
#   e0           the `bos` pilot: the intro (E0), the pan to the dormant Ball and back
#   e6           the `bos` pilot: the Ball goes down, the exit opens, the heroes walk to the stairwell landing
# at 640 (`--scale 2`, a 1280x720 output) and 960 (`--scale 3`, 1920x1080) rest widths (`rest_widths`: 640 only at 1280x720, 640 and 960 at 1920x1080).
#
# Every GIF is captured TWICE (two full passes of the same frames) and the two PNG sets must be byte-identical; each capture also checks
# that the window's final COMBAT_STATE hash equals the headless run's of the same tick (the art, the camera and the E0 pan are
# presentation only).
#
# Output: gate_hit_640.gif ... e6_960.gif, capture_lines.txt (one BOSC1_GIF line per GIF) and SHA256SUMS.
#
# Needs the debug binary (cargo build --locked --bin floor01_scene), the exported atlases (bash scripts/export_assets.sh),
# xvfb-run, flock, ffmpeg.
#   BIN=<floor01_scene> (default ./target/debug/floor01_scene)
#   OUT=<evidence dir> (default docs/evidence/bosc-1)
#   CAPTURES=<scratch dir, under artifacts/> (deleted first)
set -euo pipefail
export FLOORBREAK_AUDIO=off
unset DISPLAY WAYLAND_DISPLAY
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN:-./target/debug/floor01_scene}"
out="${OUT:-docs/evidence/bosc-1}"
caps="${CAPTURES:-artifacts/bosc-1-evidence}"
case "$caps" in
  artifacts/?*) ;;
  *) echo "refusing scratch dir '$caps': it must be a path under artifacts/" >&2; exit 2 ;;
esac
[[ -f generated/art/swine-01.png && -f generated/art/floor01_bosc_kit.png ]] || { echo "the swine-01 / floor01_bosc_kit atlases are missing: run scripts/export_assets.sh" >&2; exit 2; }
lock="${ROOM_CAPTURE_LOCK:-${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/dungeon-floorbreak-room-capture-$(id -u).lock}"
if [[ "$lock" != off ]]; then
  exec 9>"$lock"
  flock -x 9
fi
rm -rf "$caps"
mkdir -p "$caps" "$out"
# name:pilot:first:step:count
gifs=(
  gate_hit:bos_gate:620:3:40
  support:bos_weight:460:2:32
  e0:bos:20:3:40
  e6:bos:1950:6:40
)
state() { grep "^COMBAT_STATE " "$1" | tail -n 1 | sed -E 's/.* hash=([0-9a-f]+) .*/\1/'; }
# capture PILOT FIRST STEP COUNT SCALE DIR: the frames of one window run
capture() {
  local pilot="$1" first="$2" step="$3" count="$4" scale="$5" dir="$6"
  for attempt in 1 2 3; do
    rm -rf "$dir"; mkdir -p "$dir"
    xvfb-run -a -s '-screen 0 1920x1080x24' "$bin" --no-save --no-audio --no-record --scale "$scale" \
      --scene f01_late --f01-room bos --room-pilot "$pilot" --companion off \
      --capture-sequence "$first:$step:$count" --capture-dir "$dir" > "$dir.log" 2>&1 || true
    grep -q '^FLOOR1_CAPTURE_SEQUENCE_DONE' "$dir.log" && break
    [[ "$attempt" -lt 3 ]] || { echo "capture $pilot $first failed 3 times: see $dir.log" >&2; exit 1; }
  done
  grep -q '^BALL_ART drawn' "$dir.log" || { echo "the Ball's presenter did not draw: see $dir.log" >&2; exit 1; }
}
last=$(( 0 ))
fail=0
rm -f "$out"/*.gif "$out"/capture_lines.txt
for entry in "${gifs[@]}"; do
  IFS=: read -r name pilot first step count <<<"$entry"
  last=$(( first + step * (count - 1) ))
  for scale in 2 3; do
    width=$(( scale == 2 ? 640 : 960 ))
    for pass in 1 2; do
      capture "$pilot" "$first" "$step" "$count" "$scale" "$caps/$name-$scale-pass$pass"
    done
    "$bin" --no-save --headless-floor01-smoke --scene f01_late --f01-room bos --room-pilot "$pilot" --companion off \
      --capture-tick "$last" > "$caps/$name-$scale.headless.log" 2>&1
    same=yes
    for f in "$caps/$name-$scale-pass1"/frame_*.png; do
      cmp -s "$f" "$caps/$name-$scale-pass2/$(basename "$f")" || same=no
    done
    window="$(state "$caps/$name-$scale-pass1.log")"
    headless="$(state "$caps/$name-$scale.headless.log")"
    match=no; [[ -n "$window" && "$window" == "$headless" ]] && match=yes
    [[ "$same" == yes && "$match" == yes ]] || fail=1
    # The GIF: the frames downscaled to the rest width (one virtual px per output px), 5 hundredths per frame.
    ffmpeg -v error -y -framerate 20 -pattern_type glob -i "$caps/$name-$scale-pass1/frame_*.png" \
      -vf "scale=${width}:-1:flags=neighbor,split[a][b];[a]palettegen=stats_mode=full[p];[b][p]paletteuse=dither=none" -loop 0 "$out/${name}_${width}.gif"
    echo "BOSC1_GIF name=$name pilot=$pilot rest_width=$width scale=$scale first=$first step=$step frames=$count last_tick=$last window_hash=$window headless_hash=$headless hash_match=$match passes_byte_identical=$same sha256=$(sha256sum "$out/${name}_${width}.gif" | cut -d' ' -f1)" >> "$out/capture_lines.txt"
  done
done
(cd "$out" && find . -type f \( -name '*.gif' -o -name '*.txt' \) -print | sort | sed 's#^\./##' | grep -v '^SHA256SUMS$' | xargs sha256sum > SHA256SUMS)
cat "$out/capture_lines.txt"
exit "$fail"
