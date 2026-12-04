#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# GENERIC-BLAST-SLICER: the real Bevy evidence of a generated blast finish (the Tuskling, `--scene f01_late --f01-room bos`).
#
# Two window stills of the same tick (the `bos_kick` pilot, tick 388, where both Tusklings fall at tick 381): the default
# (their `down` frames, unchanged) and the lab flag `--death-lab-blast` (presentation only; every Tuskling defeat plays its
# generated exploded finish, because the pilots kill with a kick, not a point blank blast). Each is captured TWICE and the
# two PNGs must be byte-identical; the window's final COMBAT_STATE hash must equal the headless run's of the same tick.
#
#   BIN=<floor01_scene> (default ./target/debug/floor01_scene)   OUT=<evidence dir>   CAPTURES=<scratch dir under artifacts/>
# Needs the exported atlases (bash scripts/export_assets.sh), xvfb-run, flock and ImageMagick.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN:-./target/debug/floor01_scene}"
out="${OUT:-docs/evidence/generic-blast-slicer}"
caps="${CAPTURES:-artifacts/blast-slicer-evidence}"
case "$caps" in artifacts/?*) ;; *) echo "scratch dir must be under artifacts/" >&2; exit 2 ;; esac
lock="${ROOM_CAPTURE_LOCK:-${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/dungeon-floorbreak-room-capture-$(id -u).lock}"
if [[ "$lock" != off ]]; then exec 9>"$lock"; flock -x 9; fi
rm -rf "$caps"; mkdir -p "$caps" "$out"
pilot=bos_kick; tick=388; res=640x360
state() { grep "^COMBAT_STATE " "$1" | tail -n 1 | sed -E 's/.* hash=([0-9a-f]+) .*/\1/'; }
capture() { # NAME DIR [extra args]
  local dir="$1"; shift
  for attempt in 1 2 3; do
    rm -rf "$dir"; mkdir -p "$dir"
    xvfb-run -a -s '-screen 0 1920x1080x24' "$bin" --no-save --no-audio --no-record --scale 1 --scene f01_late --f01-room bos \
      --room-pilot "$pilot" --companion off "$@" --capture-sequence "$tick:1:1" --capture-dir "$dir" > "$dir.log" 2>&1 || true
    grep -q '^FLOOR1_CAPTURE_SEQUENCE_DONE' "$dir.log" && break
    [[ "$attempt" -lt 3 ]] || { echo "capture failed 3 times: see $dir.log" >&2; exit 1; }
  done
  grep -q '^TUSK_ART drawn' "$dir.log" || { echo "the Tusklings' presenter did not draw: $dir.log" >&2; exit 1; }
  find "$dir" -name 'frame_*.png' | sort | tail -n 1
}
"$bin" --no-save --headless-floor01-smoke --scene f01_late --f01-room bos --room-pilot "$pilot" --companion off \
  --capture-tick "$tick" > "$caps/headless.log" 2>&1
headless="$(state "$caps/headless.log")"
rm -f "$out"/still_*.png "$out"/capture_lines.txt
fail=0
for entry in "tuskling_default_kick:" "tuskling_blast_lab:--death-lab-blast"; do
  name="${entry%%:*}"; flag="${entry#*:}"
  for pass in 1 2; do
    f="$(capture "$caps/$name-$pass" $flag)"; cp "$f" "$caps/$name-$pass.png"
  done
  [[ "$(identify -format '%wx%h' "$caps/$name-1.png")" == "$res" ]] || { echo "bad size" >&2; exit 1; }
  same=no; cmp -s "$caps/$name-1.png" "$caps/$name-2.png" && same=yes
  window="$(state "$caps/$name-1.log")"
  match=no; [[ -n "$window" && "$window" == "$headless" ]] && match=yes
  [[ "$same" == yes && "$match" == yes ]] || fail=1
  cp "$caps/$name-1.png" "$out/still_${name}_$res.png"
  echo "BLASTSLICER_STILL name=$name pilot=$pilot tick=$tick lab=${flag:-none} size=$res window_hash=$window headless_hash=$headless hash_match=$match passes_byte_identical=$same sha256=$(sha256sum "$caps/$name-1.png" | cut -d' ' -f1)" >> "$out/capture_lines.txt"
done
(cd "$out" && find . -type f \( -name '*.png' -o -name '*.txt' \) -print | sort | sed 's#^\./##' | xargs sha256sum > SHA256SUMS)
cat "$out/capture_lines.txt"
exit "$fail"
