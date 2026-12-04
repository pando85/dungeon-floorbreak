#!/usr/bin/env bash
# ENVR-01: the whole room layout check in one command. Headless and silent (no window, no sound).
#   1. the Rust validator over the 20 rooms (LR-1..LR-12) against docs/evidence/envr-01/baseline_violations.txt,
#      which also dumps each room's composed layout;
#   2. the pixel half of LR-7 (scripts/check_room_apertures.py) over those layouts against
#      docs/evidence/envr-01/baseline_apertures.txt (needs the exported atlases: scripts/export_assets.sh).
# A re-layout slice that fixes a room removes its lines from both baselines:
#   ENVR_UPDATE_BASELINE=1 cargo test ${ENVR_CARGO_FLAGS:---locked} --lib room_layout_rules
#   python3 scripts/check_room_apertures.py generated/envr01/layouts --write-baseline docs/evidence/envr-01/baseline_apertures.txt
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
export FLOORBREAK_AUDIO=off FLOORBREAK_SAVE=off
unset DISPLAY WAYLAND_DISPLAY
dump="${ENVR_DUMP_DIR:-generated/envr01/layouts}"
rm -rf "$dump"
ENVR_DUMP_DIR="$dump" cargo test ${ENVR_CARGO_FLAGS:---locked} --lib room_layout_rules
python3 scripts/check_room_apertures.py "$dump" --baseline docs/evidence/envr-01/baseline_apertures.txt
