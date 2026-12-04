#!/usr/bin/env bash
# EXT-1B part 2: the evidence of the REW-09B AI-synergy rows (the `ai_synergy` section of the rewards report).
#
# 1. The full report (the REW-09A policies on 16 seeds, then the AI-synergy grid: 2 arms x 2 seats x 6 layouts x
#    5 seat policies x seeds 0..15 x the rewards off and the two REW-D intensities = 5760 episodes, plus the swap
#    configuration of 2 arms x 2 starting heroes x 6 layouts x 5 policies x 2 intensities x 16 seeds = 3840: 9600) through
#    `rewards_report --ai-synergy`, run TWICE: the text and JSON of the two runs must be byte-identical.
# 2. The REW-09A part must not move: the same binary without --ai-synergy gives the same document once `ai_synergy` and
#    the one `not_measured` line it answers are removed, and every policy row equals the committed REW-09A report
#    (docs/evidence/rew-02-momentum/report; only its tuning pin is older: REW-04 re-pinned TUNING_HASH later).
# 3. rewards_ai_synergy_timing.txt: the grid's wall clock (not reproducible, so not part of the identity check).
# 4. throughput_rewards_on.txt: `autoplay benchmark --mode party_solo --rewards on` in release, the EXT-Q44 gates per arm.
#
# Headless and silent: no window, no sound, no display, no save. Needs the release binaries
# (cargo build --locked --release --bin autoplay --bin rewards_report).
#   BIN_DIR=<dir with autoplay and rewards_report>  (default ./target/release)
#   OUT=<evidence dir>                              (default docs/evidence/ext-1b)
#   CAPTURES=<scratch dir, under artifacts/>        (deleted first)
# SHA256SUMS is rewritten for every file of OUT except itself (the part 1 files are listed again, unchanged).
set -euo pipefail
export FLOORBREAK_AUDIO=off FLOORBREAK_SAVE=off
unset DISPLAY WAYLAND_DISPLAY
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN_DIR:-./target/release}"
out="${OUT:-docs/evidence/ext-1b}"
caps="${CAPTURES:-artifacts/ext-1b-ai-evidence}"
case "$caps" in
  artifacts/?*) ;;
  *) echo "refusing scratch dir '$caps': it must be a path under artifacts/" >&2; exit 2 ;;
esac
rm -rf "$caps"
mkdir -p "$caps" "$out"

for run in run1 run2; do
  "$bin/rewards_report" --ai-synergy --out "$caps/$run" > "$caps/$run.log"
done
for f in rewards_report.txt rewards_report.json; do
  cmp "$caps/run1/$f" "$caps/run2/$f" || { echo "$f differs between two runs" >&2; exit 1; }
done
grep -q 'HARD GATES (the PR fails if any is broken): ALL PASS' "$caps/run1/rewards_report.txt" \
  || { echo "an AI-synergy hard gate failed" >&2; exit 1; }
grep -q ' distinct_trajectories=[1-9][0-9]* episodes=9600 ' "$caps/run1/rewards_report.txt" || { echo "the grid did not run its 9600 episodes" >&2; exit 1; }

"$bin/rewards_report" --out "$caps/plain" > "$caps/plain.log"
python3 - "$caps/run1/rewards_report.json" "$caps/plain/rewards_report.json" docs/evidence/rew-02-momentum/report/rewards_report.json <<'PY'
import json, sys
new, plain, committed = (json.load(open(p)) for p in sys.argv[1:4])
assert "ai_synergy" in new and "ai_synergy" not in plain
del new["ai_synergy"]
answered = "AI-synergy rows (need COMPANION-AI 01E and AUTOPLAY-02a)"
assert answered in plain["not_measured"] and answered not in new["not_measured"]
plain["not_measured"].remove(answered)
# 1. The same binary without the flag: every existing section is the same value.
assert new == plain, "the REW-09A part moved when the AI section was added"
# 2. The committed REW-09A report (#351): every policy row is the same; only the tuning pin differs
#    (REW-04 re-pinned TUNING_HASH after that report was written).
committed["not_measured"].remove(answered)
assert committed["tuning_hash"] != new["tuning_hash"]
committed["tuning_hash"] = new["tuning_hash"]
assert committed == new, "a REW-09A policy row differs from the committed report"
print("REW-09A part unchanged (policy rows equal to the committed report; tuning pin is the current one)")
PY

cp "$caps/run1/rewards_report.txt" "$out/rewards_ai_synergy_report.txt"
cp "$caps/run1/rewards_report.json" "$out/rewards_ai_synergy_report.json"
cp "$caps/run1/rewards_ai_synergy_timing.txt" "$out/rewards_ai_synergy_timing.txt"

{
  echo "== seat carl, cf02_rules on, rewards on (the shipped tuning)"
  "$bin/autoplay" benchmark --mode party_solo --seat carl --cf02-rules on --rewards on --episodes 100 --repeat 15
  echo "== seat donut, cf02_rules on, rewards on (the shipped tuning)"
  "$bin/autoplay" benchmark --mode party_solo --seat donut --cf02-rules on --rewards on --episodes 100 --repeat 15
} 2>&1 | grep -v '^  cpu' > "$out/throughput_rewards_on.txt"

(cd "$out" && find . -maxdepth 1 -type f ! -name SHA256SUMS -printf '%f\n' | LC_ALL=C sort | xargs sha256sum > SHA256SUMS)
echo "wrote $out"
