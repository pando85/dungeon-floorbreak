#!/usr/bin/env bash
# EXT-1B part 1: the evidence of the COMPANION-AI-01 01E report (the never against factual comparison).
#
# 1. The full 16-seed grid of EXT-Q07 (6 arms x 2 seats x 6 layouts x 3 policies x 16 seeds = 3456 episodes, all under
#    cf02_rules on) through `autoplay companion-report`, run TWICE: companion_01e.txt, companion_01e.json and
#    companion_01e_arms.csv of the two runs must be byte-identical (the report is reproducible).
# 2. companion_01e_timing.txt: the companion layer's CPU time per tick (wall-clock, so not part of the identity check).
# 3. throughput.txt: `autoplay benchmark --mode party_solo` in release with the EXT-Q44 gates printed per arm.
#
# No window, no GIF and no sound are involved: this is a headless statistics report.
#
# Needs the release binary (cargo build --locked --release --bin autoplay).
#   AUTOPLAY=<autoplay>  (default ./target/release/autoplay; the report numbers do not depend on the profile)
#   OUT=<evidence dir>   (default docs/evidence/ext-1b)
#   CAPTURES=<scratch dir, under artifacts/> (deleted first)
# SHA256SUMS is rewritten for every file of OUT except itself.
set -euo pipefail
export FLOORBREAK_AUDIO=off
unset DISPLAY WAYLAND_DISPLAY
cd "$(dirname "${BASH_SOURCE[0]}")/.."
auto="${AUTOPLAY:-./target/release/autoplay}"
out="${OUT:-docs/evidence/ext-1b}"
caps="${CAPTURES:-artifacts/ext-1b-evidence}"
case "$caps" in
  artifacts/?*) ;;
  *) echo "refusing scratch dir '$caps': it must be a path under artifacts/" >&2; exit 2 ;;
esac
rm -rf "$caps"
mkdir -p "$caps" "$out"

"$auto" companion-report --out "$caps/run1" > "$caps/run1.log"
"$auto" companion-report --out "$caps/run2" > "$caps/run2.log"
for f in companion_01e.txt companion_01e.json companion_01e_arms.csv; do
  cmp "$caps/run1/$f" "$caps/run2/$f" || { echo "$f differs between two runs" >&2; exit 1; }
  cp "$caps/run1/$f" "$out/$f"
done
cp "$caps/run1/companion_01e_timing.txt" "$out/companion_01e_timing.txt"
grep -q '= 3456 episodes' "$out/companion_01e.txt" || { echo "the grid did not run 3456 episodes" >&2; exit 1; }

{
  echo "== seat carl, cf02_rules on (the EXT-Q44 gate setting)"
  "$auto" benchmark --mode party_solo --seat carl --cf02-rules on --episodes 100 --repeat 15
  echo "== seat donut, cf02_rules on (the EXT-Q44 gate setting)"
  "$auto" benchmark --mode party_solo --seat donut --cf02-rules on --episodes 100 --repeat 15
} 2>&1 | grep -v '^  cpu' > "$out/throughput.txt"

(cd "$out" && find . -maxdepth 1 -type f ! -name SHA256SUMS -printf '%f\n' | LC_ALL=C sort | xargs sha256sum > SHA256SUMS)
echo "wrote $out"
