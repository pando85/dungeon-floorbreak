#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# EXT-1A: the evidence of the party_solo harness (AUTOPLAY 02a-C and 02a-D).
#
# 1. One `party_eval.txt` per arm and seat (6 companion ids x 2 seats, `--cf02-rules on`, seeds 0..3) and the `compare` table.
# 2. Two short GIFs at 1x (640x360) of `ap2a_two_goblins_biscuit` with `cf02_free`, seat Carl and seat Donut: a `party_solo`
#    episode (`--cf02-rules off`, the pinned construction the window rebuilds; the viewer refuses a cf02-on artifact) is
#    recorded as an `autoplay-episode/2` artifact (policy `approach_and_attack`), replayed in the real Bevy scene
#    through `floor01_scene --autoplay-replay` under xvfb and assembled by scripts/room_gif.py at game speed. Each clip is
#    captured TWICE and the two GIFs must be byte-identical; the window's COMBAT_STATE hash must equal the headless run's, and
#    the headless PARTY_STATE hash of the last tick must equal the artifact's own final checkpoint.
#
# Output (OUT, default docs/evidence/ext-1a): party_eval_<arm>_<seat>.txt, party_compare_4seeds.txt, grid16_invariants.txt, carl_cf02_free.gif,
# donut_cf02_free.gif and capture_lines.txt (one EXT1A_CLIP line per GIF).
#
# Needs the debug binaries (cargo build --locked --bin autoplay --bin floor01_scene), the exported atlases
# (bash scripts/export_assets.sh), xvfb-run, flock, Pillow and ImageMagick.
#   AUTOPLAY=<autoplay>  (default ./target/debug/autoplay)
#   BIN=<floor01_scene>  (default ./target/debug/floor01_scene)
#   OUT=<evidence dir>   (default docs/evidence/ext-1a)
#   CAPTURES=<scratch dir, under artifacts/> (deleted first)
# Every window runs under xvfb-run (never the real display) with --no-audio and no sound device.
set -euo pipefail
export FLOORBREAK_AUDIO=off
unset DISPLAY WAYLAND_DISPLAY
cd "$(dirname "${BASH_SOURCE[0]}")/.."
auto="${AUTOPLAY:-./target/debug/autoplay}"
bin="${BIN:-./target/debug/floor01_scene}"
out="${OUT:-docs/evidence/ext-1a}"
caps="${CAPTURES:-artifacts/ext-1a-evidence}"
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
rm -f "$out"/party_eval_*.txt "$out"/party_compare_4seeds.txt "$out"/grid16_invariants.txt "$out"/*.gif "$out"/capture_lines.txt

arms=(follow_and_jump_bot cf02_assist companion_v0_never companion_v0_factual cf02_free cf02_free_never)
runs=()
for arm in "${arms[@]}"; do
  for seat in carl donut; do
    dir="$caps/eval/${arm}_$seat"
    "$auto" eval --mode party_solo --seat "$seat" --companion "$arm" --cf02-rules on --seeds 0..3 --replays none \
      --out "$dir" > "$caps/eval_${arm}_$seat.log"
    cp "$dir/party_eval.txt" "$out/party_eval_${arm}_$seat.txt"
    runs+=("$dir")
  done
done
joined="$(IFS=,; echo "${runs[*]}")"
"$auto" compare --runs "$joined" > "$out/party_compare_4seeds.txt"

# The full grid of EXT-Q07: 6 arms x 2 seats x 6 layouts x 3 policies x 16 seeds = 3456 episodes, all under cf02_rules on.
# Only the attribution invariants are kept (text), one block per arm and seat.
grid="$out/grid16_invariants.txt"
{
  echo "EXT-1A attribution invariants on the full 16-seed grid (seeds 0..15, cf02_rules on, 3 policies, 6 layouts)"
  total=0
  for arm in "${arms[@]}"; do
    for seat in carl donut; do
      dir="$caps/grid16/${arm}_$seat"
      "$auto" eval --mode party_solo --seat "$seat" --companion "$arm" --cf02-rules on --seeds 0..15 --replays none \
        --out "$dir" > "$caps/grid16_${arm}_$seat.log"
      n="$(sed -n '1s/.*: \([0-9]*\) episodes/\1/p' "$dir/party_eval.txt")"
      total=$((total + n))
      echo "== $arm $seat: $n episodes"
      grep -E '^  (PASS|FAIL) ' "$dir/party_eval.txt"
    done
  done
  echo "total episodes: $total"
} > "$grid"
cat "$grid"
if grep -q '^  FAIL' "$grid" || [[ "$(sed -n 's/^total episodes: //p' "$grid")" != 3456 ]]; then
  echo "the 16-seed grid failed an invariant or did not run 3456 episodes" >&2
  exit 1
fi

res=640x360
scenario=ap2a_two_goblins_biscuit
step=2
state() { grep "^COMBAT_STATE " "$1" | tail -n 1 | sed -E 's/.* hash=([0-9a-f]+).*/\1/'; }
party_state() { grep "^PARTY_STATE " "$1" | tail -n 1 | sed -E 's/.* hash=([0-9a-f]+).*/\1/'; }
fail=0
for seat in carl donut; do
  ep="$caps/ep_$seat.jsonl"
  "$auto" run --mode party_solo --seat "$seat" --companion-profile cf02_free --cf02-rules off --scenario "$scenario" \
    --policy approach_and_attack --seed 0 --out "$ep" > "$caps/ep_$seat.metrics.json"
  "$auto" replay --episode "$ep" --verify > "$caps/ep_$seat.verify.txt"
  total="$(tail -n 1 "$ep" | sed -E 's/.*"ticks":([0-9]+).*/\1/')"
  final_cp="$(grep '"type":"checkpoint"' "$ep" | tail -n 1 | sed -E 's/.*"state_hash":"([0-9a-f]+)".*/\1/')"
  # frames at tick 2, 2 + step, ... up to the last tick (tick 1 is the injected seat entry)
  count=$(( (total - 2) / step + 1 ))
  last=$(( 2 + step * (count - 1) ))
  for pass in 1 2; do
    dir="$caps/pass$pass-$seat"
    for attempt in 1 2 3; do
      rm -rf "$dir"; mkdir -p "$dir"
      xvfb-run -a -s '-screen 0 1920x1080x24' "$bin" --no-save --no-audio --no-record --scale 1 --autoplay-replay "$ep" \
        --capture-sequence "2:$step:$count" --capture-dir "$dir" > "$dir/run.log" 2>&1 || true
      grep -q '^FLOOR1_CAPTURE_SEQUENCE_DONE' "$dir/run.log" && break
      [[ "$attempt" -lt 3 ]] || { echo "capture $dir failed 3 times: see $dir/run.log" >&2; exit 1; }
    done
    frames="$(find "$dir" -name 'frame_*.png' | wc -l)"
    [[ "$frames" == "$count" ]] || { echo "$dir: $frames frames, expected $count" >&2; exit 1; }
    frame="$(find "$dir" -name 'frame_*.png' | sort | head -n 1)"
    [[ "$(identify -format '%wx%h' "$frame")" == "$res" ]] || { echo "bad size: $frame" >&2; exit 1; }
    python3 scripts/room_gif.py "$dir" "$caps/pass$pass-$seat.gif" --step-ticks "$step"
  done
  "$bin" --no-save --headless-floor01-smoke --autoplay-replay "$ep" --capture-tick "$last" > "$caps/headless_$seat.log" 2>&1
  "$bin" --no-save --headless-floor01-smoke --autoplay-replay "$ep" --capture-tick "$total" > "$caps/headless_end_$seat.log" 2>&1
  a="$caps/pass1-$seat.gif" b="$caps/pass2-$seat.gif"
  same=no; cmp -s "$a" "$b" && same=yes
  window="$(state "$caps/pass1-$seat/run.log")"
  headless="$(state "$caps/headless_$seat.log")"
  match=no; [[ -n "$window" && "$window" == "$headless" ]] && match=yes
  end_hash="$(party_state "$caps/headless_end_$seat.log")"
  artifact=no; [[ -n "$end_hash" && "$end_hash" == "$final_cp" ]] && artifact=yes
  [[ "$same" == yes && "$match" == yes && "$artifact" == yes ]] || fail=1
  cp "$a" "$out/${seat}_cf02_free.gif"
  echo "EXT1A_CLIP name=${seat}_cf02_free scenario=$scenario seat=$seat companion=cf02_free policy=approach_and_attack cf02_rules=off first_tick=2 step=$step frames=$count last_tick=$last episode_ticks=$total size=$res window_hash=$window headless_hash=$headless hash_match=$match artifact_final_hash=$final_cp headless_end_hash=$end_hash artifact_match=$artifact passes_byte_identical=$same sha256=$(sha256sum "$a" | cut -d' ' -f1)" >> "$out/capture_lines.txt"
done
cat "$out/capture_lines.txt"
exit "$fail"
