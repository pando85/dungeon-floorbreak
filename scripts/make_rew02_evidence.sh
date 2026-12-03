#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# REW-02: the real Bevy A/B evidence of the momentum kick (RM-CARL-01).
#
# The same fixture and seed (`--party-fixture cf02_jab_over_lying`: Carl's push kick launches a goblin) in a real
# window twice: `--no-rewards` (the legacy kick, 170 px/s) and `--rewards-probe` (rewards on, both heroes start with
# the momentum buff, so the kick is +12 percent, 190 px/s). The QA probe only forces the grant at tick 0 (a natural
# grant needs a 350-point chain; REW-09A measures that on the AUTOPLAY seed set). Each window's final COMBAT_STATE hash
# must equal the headless run's of the same tick (the presentation is read-only), then the GIF stacks the two.
#
#   BIN=<floor01_scene> (default ./target/debug/floor01_scene)   REPORT_BIN=<rewards_report> (default ./target/debug/rewards_report)
#   OUT=<evidence dir>   CAPTURES=<scratch dir under artifacts/>
# Needs the exported atlases (bash scripts/export_assets.sh), xvfb-run, flock, Pillow.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN:-./target/debug/floor01_scene}"
report_bin="${REPORT_BIN:-./target/debug/rewards_report}"
out="${OUT:-docs/evidence/rew-02-momentum}"
caps="${CAPTURES:-artifacts/rew-02-evidence}"
case "$caps" in artifacts/?*) ;; *) echo "scratch dir must be under artifacts/" >&2; exit 2 ;; esac
lock="${ROOM_CAPTURE_LOCK:-${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/dungeon-floorbreak-room-capture-$(id -u).lock}"
if [[ "$lock" != off ]]; then exec 9>"$lock"; flock -x 9; fi
rm -rf "$caps"; mkdir -p "$caps" "$out"
fixture=cf02_jab_over_lying; first=10; count=70; last=$((first + count - 1))
state() { grep "^COMBAT_STATE " "$1" | tail -n 1 | sed -E 's/.* hash=([0-9a-f]+).*/\1/'; }
fail=0
rm -f "$out/capture_lines.txt"
for entry in "off:--no-rewards" "on:--rewards-probe"; do
  name="${entry%%:*}"; flag="${entry#*:}"
  "$bin" --no-save --headless-floor01-smoke --party-fixture "$fixture" --capture-tick "$last" $flag > "$caps/$name.headless.log" 2>&1
  for attempt in 1 2 3; do
    rm -rf "$caps/$name"; mkdir -p "$caps/$name"
    xvfb-run -a -s '-screen 0 1920x1080x24' "$bin" --no-save --no-audio --no-record --scale 1 --party-fixture "$fixture" $flag \
      --capture-sequence "$first:1:$count" --capture-dir "$caps/$name" > "$caps/$name.log" 2>&1 || true
    grep -q '^FLOOR1_CAPTURE_SEQUENCE_DONE' "$caps/$name.log" && break
    [[ "$attempt" -lt 3 ]] || { echo "capture failed 3 times: see $caps/$name.log" >&2; exit 1; }
  done
  headless="$(state "$caps/$name.headless.log")"; window="$(state "$caps/$name.log")"
  match=no; [[ -n "$window" && "$window" == "$headless" ]] && match=yes
  [[ "$match" == yes ]] || fail=1
  goblin="$(grep '^COMBAT_STATE ' "$caps/$name.log" | tail -n 1 | grep -o 'e0=[0-9.]*')"
  line="$(grep '^REWARD_STATE ' "$caps/$name.log" | tail -n 1 || true)"
  echo "REW02_AB name=$name flag=$flag fixture=$fixture tick=$last goblin_$goblin window_hash=$window headless_hash=$headless hash_match=$match ${line:+reward_line=\"$line\"}" >> "$out/capture_lines.txt"
done
python3 scripts/make_rew02_evidence.py "$caps/off" "$caps/on" "$out" --step-ticks 3
# REW-09A: the disabled/enabled seed-set report, committed next to the GIF.
"$report_bin" --out "$out/report" > "$caps/report.stdout"
(cd "$out" && find . -type f \( -name '*.png' -o -name '*.gif' -o -name '*.txt' -o -name '*.json' -o -name '*.md' \) -print | sort | sed 's#^\./##' | xargs sha256sum > SHA256SUMS)
cat "$out/capture_lines.txt"
exit "$fail"
