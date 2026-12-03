#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# CAMPAIGN-SAVE-01 (EXT-2a): regenerates docs/evidence/ext-2a-save/ (the continue_parity report and the log of
# a live-style save followed by a windowed `--continue`). Headless and silent: every window runs under xvfb-run,
# audio off, `--no-save`, and the save directory is a temporary one (never the owner's data directory).
#   Needs a debug build: `cargo build --locked --bin floor01_scene` (and `cargo test` builds the test binary).
#   Output: docs/evidence/ext-2a-save/{continue_parity.txt,live_style_continue.txt,SHA256SUMS}
set -uo pipefail
export FLOORBREAK_AUDIO=off
unset DISPLAY WAYLAND_DISPLAY
cd "$(dirname "${BASH_SOURCE[0]}")/.."
out=docs/evidence/ext-2a-save
bin="${BIN:-./target/debug/floor01_scene}"
mkdir -p "$out"
work="$(mktemp -d -t ext2a_evidence.XXXXXX)"
trap 'rm -rf "$work"' EXIT

# 1. continue_parity: the state hash after the smoke's 600 ticks, by relaunch and by `--continue`, in every listed room.
cargo test --locked --test campaign_save_cli continue_parity -- --nocapture 2>&1 | grep '^CONTINUE_PARITY' > "$out/continue_parity.txt"
tail -n 1 "$out/continue_parity.txt"

# 2. A live-style save (the binary's own save functions, a temporary --save-dir), then `--continue` in a real window under Xvfb.
{
  echo "# live-style save, then --continue (a temporary --save-dir; FLOORBREAK_SAVE=off and --no-save on the run)"
  CAMPAIGN_SAVE_EVIDENCE_DIR="$work/saves" cargo test --locked --test campaign_save_cli write_the_evidence_slot -- --ignored --nocapture 2>&1 | grep '^EVIDENCE_SAVE'
  echo "# slot position after the three writes"
  python3 - "$work/saves/slot0.json" <<'PY'
import json, sys
s = json.load(open(sys.argv[1]))
print("position", s["position"], "tally", s["floor"]["tally"], "flags", s["gameplay_flags"])
PY
  echo "# xvfb-run -a floor01_scene --scene f01_late --f01-run --continue --save-dir <temp> --exit-after-ticks 90"
  timeout 300 xvfb-run -a -s '-screen 0 1280x720x24' "$bin" --no-save --no-audio --no-record --scale 1 \
    --scene f01_late --f01-run --continue --save-dir "$work/saves" --exit-after-ticks 90 2>&1 \
    | grep -E '^(CAMPAIGN_CONTINUE|F01_LATE_ENTRY|F01_[A-Z_]*_ENTRY|REWARD_STATE)' | cut -c1-220
  echo "exit=${PIPESTATUS[0]}"
} > "$out/live_style_continue.txt"
# The saves directory is left as the run found it: --continue only reads.
ls "$work/saves" >> /dev/null
( cd "$out" && sha256sum continue_parity.txt live_style_continue.txt README.md > SHA256SUMS )
cat "$out/live_style_continue.txt"
