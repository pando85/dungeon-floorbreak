#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# CAMP-IDLE-01: the window stills of the breathing camp figures (rest_camp). Each still is the REST-WIRE capture command
# (`--scene f01_late --f01-room rest_camp --rest-pilot walk --companion off --capture-sequence TICK:1:1`) rendered in a
# real window under xvfb at 640x360 (`--scale 1`), captured TWICE (byte-identical) and checked against the headless
# run's COMBAT_STATE hash of the same tick (the breath is presentation only). Tick 281: the sentry (off screen, x 500) and
# the map figure (right edge) are on their breath frame, the repair and seated figures rest; tick 260: no figure is;
# tick 170: the sentry is. (The only two figures that ever breathe together are the sentry and the map figure, 650 px
# apart: no 640 px window holds both, so the pair is read from breath_table.txt.)
#   BIN=<floor01_scene> (default ./target/debug/floor01_scene)   OUT=<evidence dir> (default docs/evidence/camp-idle-01)
#   CAPTURES=<scratch dir under artifacts/> (deleted first)
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN:-./target/debug/floor01_scene}"
out="${OUT:-docs/evidence/camp-idle-01}"
caps="${CAPTURES:-artifacts/camp-idle-evidence}"
case "$caps" in artifacts/?*) ;; *) echo "scratch dir must be under artifacts/" >&2; exit 2 ;; esac
[[ -f generated/art/floor01_camp_figures.png ]] || { echo "run scripts/export_assets.sh first" >&2; exit 2; }
lock="${ROOM_CAPTURE_LOCK:-${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/dungeon-floorbreak-room-capture-$(id -u).lock}"
if [[ "$lock" != off ]]; then exec 9>"$lock"; flock -x 9; fi
rm -rf "$caps"; mkdir -p "$caps" "$out"
stills=(camp_two_breathing:281 camp_none_breathing:260 camp_sentry_breathing:170)
state() { grep "^COMBAT_STATE " "$1" | tail -n 1 | sed -E 's/.* hash=([0-9a-f]+).*/\1/'; }
capture() { # TICK DIR
  local tick="$1" dir="$2"
  for attempt in 1 2 3; do
    rm -rf "$dir"; mkdir -p "$dir"
    xvfb-run -a -s '-screen 0 1920x1080x24' "$bin" --no-save --no-audio --no-record --scale 1 \
      --scene f01_late --f01-room rest_camp --rest-pilot walk --companion off \
      --capture-sequence "$tick:1:1" --capture-dir "$dir" > "$dir.log" 2>&1 || true
    grep -q '^FLOOR1_CAPTURE_SEQUENCE_DONE' "$dir.log" && break
    [[ "$attempt" -lt 3 ]] || { echo "capture $tick failed 3 times: see $dir.log" >&2; exit 1; }
  done
  "$bin" --no-save --headless-floor01-smoke --scene f01_late --f01-room rest_camp --rest-pilot walk --companion off \
    --capture-tick "$tick" > "$dir.headless.log" 2>&1
  find "$dir" -name 'frame_*.png' | sort | tail -n 1
}
for pass in 1 2; do
  for still in "${stills[@]}"; do
    IFS=: read -r name tick <<<"$still"
    f="$(capture "$tick" "$caps/pass$pass-$name")"
    [[ "$(identify -format '%wx%h' "$f")" == 640x360 ]] || { echo "bad size: $f" >&2; exit 1; }
    cp "$f" "$caps/pass$pass-$name.png"
  done
done
rm -f "$out"/scene_*.png "$out"/capture_lines.txt
fail=0
for still in "${stills[@]}"; do
  IFS=: read -r name tick <<<"$still"
  a="$caps/pass1-$name.png"; b="$caps/pass2-$name.png"
  same=no; cmp -s "$a" "$b" && same=yes
  window="$(state "$caps/pass1-$name.log")"; headless="$(state "$caps/pass1-$name.headless.log")"
  match=no; [[ -n "$window" && "$window" == "$headless" ]] && match=yes
  [[ "$same" == yes && "$match" == yes ]] || fail=1
  cp "$a" "$out/scene_${name}_640x360.png"
  echo "CAMP_IDLE_STILL name=$name tick=$tick size=640x360 window_hash=$window headless_hash=$headless hash_match=$match passes_byte_identical=$same sha256=$(sha256sum "$a" | cut -d' ' -f1)" >> "$out/capture_lines.txt"
done
python3 - "$out" "${stills[@]}" > "$out/breath_table.txt" <<'PY'
import sys
sys.path.insert(0, "scripts")
import author_camp01 as camp  # noqa: F401  (the generator is the source of the figure list)
out, stills = sys.argv[1], sys.argv[2:]
phases = {"sentry": 0, "repair": 31, "seated": 55, "map": 79}   # CAMPI-AD2; src/camp_kit.rs FIGURE_BREATH
for st in stills:
    name, tick = st.split(":"); t = int(tick)
    state = {f: "breath" if (t + ph) % 96 >= 72 else "rest" for f, ph in phases.items()}
    print(f"{name} tick={t} " + " ".join(f"{f}={v}" for f, v in state.items()))
PY
python3 scripts/make_camp_idle_sheet.py "$out/contact_sheet_x4.png"
(cd "$out" && find . -type f \( -name '*.png' -o -name '*.txt' \) | sort | sed 's#^\./##' | grep -v '^SHA256SUMS$' | xargs sha256sum > SHA256SUMS)
cat "$out/capture_lines.txt"
exit "$fail"
