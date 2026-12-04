#!/usr/bin/env bash
export FLOORBREAK_AUDIO=off
export FLOORBREAK_SAVE=off
# REW-09B: regenerate docs/evidence/rew-09b from the automated tuning pass.
#
#   bash scripts/make_rew09b_evidence.sh
#
# Builds `autoplay` and `floor01_scene`, runs `autoplay rewards-tuning` (the 20-room run on the real game
# binary, headless and silent, rewards off and at two intensity profiles, plus the arena bots and the threshold
# sweep) TWICE into target/rewards-tuning/{a,b}, requires the two reports to be byte-identical, copies the
# report to docs/evidence/rew-09b/ and rewrites SHA256SUMS. No window, no sound, no display: the binary is
# headless and the script clears DISPLAY and WAYLAND_DISPLAY. JOBS (default 8) is the thread count; it never
# changes the result. SUMS_ONLY=1 only rewrites SHA256SUMS.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
unset DISPLAY WAYLAND_DISPLAY
out=docs/evidence/rew-09b
target="${CARGO_TARGET_DIR:-target}"
if [[ "${SUMS_ONLY:-0}" == 1 ]]; then
  # Rewrite SHA256SUMS only (after editing the README); the report is not regenerated.
  (cd "$out" && find . -type f \( -name '*.txt' -o -name '*.json' -o -name '*.md' \) -print | sort | sed 's#^\./##' | xargs sha256sum > SHA256SUMS)
  echo "REW09B_SUMS_OK"
  exit 0
fi
cargo build --locked --bin autoplay --bin floor01_scene
rm -rf target/rewards-tuning
mkdir -p target/rewards-tuning "$out"
for round in a b; do
  "$target/debug/autoplay" rewards-tuning --jobs "${JOBS:-8}" --scene-bin "$target/debug/floor01_scene" \
    --out "target/rewards-tuning/$round" > "target/rewards-tuning/$round.log"
done
for file in rewards_tuning.txt rewards_tuning.json; do
  cmp "target/rewards-tuning/a/$file" "target/rewards-tuning/b/$file" || { echo "REW09B two runs differ: $file" >&2; exit 1; }
  cp "target/rewards-tuning/a/$file" "$out/$file"
done
(cd "$out" && find . -type f \( -name '*.txt' -o -name '*.json' -o -name '*.md' \) -print | sort | sed 's#^\./##' | xargs sha256sum > SHA256SUMS)
echo "REW09B_EVIDENCE_OK $(sha256sum "$out/rewards_tuning.json" | cut -c1-16)"
