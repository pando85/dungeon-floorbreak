#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# PLAYTEST-READY-01: a headless smoke of the whole floor run. One `--headless-floor01-smoke --scene f01_late
# --f01-room ID` launch per manifest row, in manifest (run) order, each of which must print the room's entry line,
# `FLOOR1_HEADLESS_OK` and its `*_SMOKE_OK` marker (the Juicer and the Ball of Swine print `FLOOR1_HEADLESS_OK` only). The order and the
# row count come from `assets/levels/f01_late/manifest.json`, the same data `f01_run::next_room` walks. This proves
# that every listed room builds, runs 600 ticks and reaches its entry state on this head; it is NOT one carried
# `--f01-run` (a floor run relaunches the binary per room, and a piloted run cannot cross a boundary: ROOM-PILOT-RUN).
# The carried hand-off between rooms is covered by the `f01_run` tests (`cargo test f01_run`) and the ignored helper
# `print_the_carried_run_chain`.
# REW-03: the smoke DOES chain the reward carry. Every launch is a `--f01-run` room; room N starts from the
# `--f01-rewards` value that room N-1 printed as `REWARD_STAGE_CARRY room=.. in=.. out=.. carry=<json>` (what its stage
# clear hands on: momentum dropped, floor modifiers kept). A room must report `in=N` stages and `out=N+1`, the carry
# must parse strictly in the next launch (a launch that refuses it fails the room), and the last room's carry must hold
# every listed room. A final launch with a malformed carry must fail with the clear `bad --f01-rewards` error.
# REW-02: it also fails when a room's launch does not print `REWARD_STATE v1 ... rewards=on` (the smoke runs with the rewards on).
# REW-04, REW-05: the carry is the **version 2** carry and the smoke's choice policy is the FIRST CARD (REW-Q9): every
# room of the catalogue's `offer_rooms` (a cleared combat room, never a rest room or the floor end, REW-Q7) must print a
# `REWARD_OFFER` of up to three cards and a `REWARD_CHOICE take=..` (at the team cap of two, `take=.. drop=..`), every other
# room none, the carry must stay valid (the next launch parses it strictly) and the last carry must hold one offer receipt
# per offering room and at most two cards. A version 1 carry must be rejected by name.
# Rewards off: `F01_RUN_REWARDS=off` runs the same launches with `--no-rewards` and expects the opposite: no `REWARD_*` line
# at all and no carry (the rewards-off smoke), `RUN_SMOKE n/n ... rewards=off status=ok`.
# The script fails (exit 1) when the manifest cannot be read, yields no rooms or a count other than the expected one,
# when a launch fails, when the entry line does not name the requested room, or when the room's own marker
# (`F01_<ROOM>_SMOKE_OK`, ROOM upper case) is missing. The boss rooms (the Juicer, `boss_f01`, and the Ball of Swine, `bos`, BOS-A) are the
# documented exceptions: they have no `*_SMOKE_OK` marker, so they need `FLOOR1_HEADLESS_OK` and their entry line only.
#   BIN=<floor01_scene> (default ./target/debug/floor01_scene)   MANIFEST=<manifest.json> (default the committed one)
#   F01_RUN_ROOMS=<count> (default 20, the rooms of the floor run)   F01_RUN_REWARDS=on|off (default on)
#   Output: stdout (one RUN_SMOKE line per room).
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN:-./target/debug/floor01_scene}"
manifest="${MANIFEST:-assets/levels/f01_late/manifest.json}"
expected="${F01_RUN_ROOMS:-20}"
rewards_mode="${F01_RUN_REWARDS:-on}"
[[ "$rewards_mode" == on || "$rewards_mode" == off ]] || { echo "RUN_SMOKE F01_RUN_REWARDS must be on or off" >&2; exit 1; }
catalogue="${CATALOGUE:-assets/data/gameplay/rewards_v0.json}"
offer_rooms="$(python3 - "$catalogue" <<'PY'
import json, sys
print(" ".join(json.load(open(sys.argv[1]))["catalogue"]["offer_rooms"]))
PY
)" || { echo "RUN_SMOKE cannot read the offer rooms from $catalogue" >&2; exit 1; }
list="$(python3 - "$manifest" <<'PY'
import json, sys
for row in json.load(open(sys.argv[1]))["rooms"]:
    print(row["id"])
PY
)" || { echo "RUN_SMOKE cannot read the room list from $manifest" >&2; exit 1; }
mapfile -t rooms <<< "$list"
n=${#rooms[@]}
[[ -n "$list" ]] && (( n > 0 )) || { echo "RUN_SMOKE no rooms read from $manifest" >&2; exit 1; }
(( n == expected )) || { echo "RUN_SMOKE expected $expected rooms, $manifest lists $n" >&2; exit 1; }
fail=0
carry=""
offers=0
for i in "${!rooms[@]}"; do
  room="${rooms[$i]}"
  next="end"
  if (( i + 1 < n )); then next="${rooms[$((i + 1))]}"; fi
  log="$(mktemp -t f01_run_smoke.XXXXXX)"
  extra=(--f01-run)
  if [[ "$rewards_mode" == off ]]; then extra+=(--no-rewards); fi
  if [[ -n "$carry" ]]; then extra+=(--f01-rewards "$carry"); fi
  timeout 300 "$bin" --no-save --headless-floor01-smoke --scene f01_late --f01-room "$room" "${extra[@]}" > "$log" 2>&1
  code=$?
  entry="$(grep -m1 "^F01_LATE_ENTRY room=$room " "$log" | cut -c1-200)"
  ok="$(grep -c '^FLOOR1_HEADLESS_OK' "$log")"
  want="F01_${room^^}_SMOKE_OK"
  marker="$(grep -m1 "^$want" "$log" | awk '{print $1}')"
  hash="$(grep '^COMBAT_STATE' "$log" | tail -n 1 | grep -o 'hash=[0-9a-f]*' | head -n 1)"
  status=ok
  if [[ "$rewards_mode" == on ]]; then
    # REW-02 (ADR-0012): the smoke runs with the rewards on (the default of a smoke), so every room must print its
    # versioned reward line; a room that prints none ran without rewards.
    reward="$(grep -m1 '^REWARD_STATE v1 .* rewards=on ' "$log" | grep -o 'digest=[0-9a-f]*')"
    # REW-03: the stage-clear carry of this room: `in` stages came in, `out` = in + 1 go out, once (`first=true`).
    stage="$(grep -m1 '^REWARD_STAGE_CARRY ' "$log")"
    rin="$(sed -n 's/.* in=\([0-9]*\) .*/\1/p' <<< "$stage")"
    rout="$(sed -n 's/.* out=\([0-9]*\) .*/\1/p' <<< "$stage")"
    carry="$(sed -n 's/.* carry=\(.*\)$/\1/p' <<< "$stage")"
    # REW-04: an offering room prints one offer and its first-card choice, any other room none.
    offer="$(grep -c '^REWARD_OFFER ' "$log")"; choice="$(grep -c '^REWARD_CHOICE .* take=' "$log")"
    want=0; for r in $offer_rooms; do [[ "$r" == "$room" ]] && want=1; done
    if [[ "$offer" != "$want" || "$choice" != "$want" ]]; then status=FAILED; fail=1; fi
    offers=$((offers + want))
    if [[ -z "$reward" ]]; then status=FAILED; fail=1; fi
    if [[ "$rin" != "$i" || "$rout" != "$((i + 1))" || -z "$carry" || "$stage" != *" first=true "* ]]; then status=FAILED; fail=1; fi
  else
    # Rewards off (`--no-rewards`): no reward line, no carry, nothing to hand on (REW-AD-STAGE-OFF).
    reward=""; rin=""; rout=""; carry=""
    if grep -q '^REWARD_' "$log"; then status=FAILED; fail=1; fi
  fi
  if [[ "$code" != 0 || "$ok" == 0 || -z "$entry" ]]; then status=FAILED; fail=1; fi
  if [[ -z "$marker" && "$room" != juicer && "$room" != bos ]]; then status=FAILED; fail=1; fi
  echo "RUN_SMOKE $((i + 1))/$n room=$room next=$next status=$status exit=$code marker=${marker:--} ${hash:-hash=-} rewards=$rewards_mode ${reward:-digest=-} carry=${rin:--}>${rout:--}"
  echo "  $entry"
  rm -f "$log"
done
# REW-03, REW-04: the last carry holds every listed room, one offer receipt per offering room and at most two cards (the
# floor exit then removes it, covered by the run tests), and a malformed or a version 1 carry is rejected by name before
# any room is built.
if [[ "$rewards_mode" == on ]]; then
  if [[ -n "$carry" ]]; then
    stages="$(grep -o '"stage":"' <<< "$carry" | wc -l)"
    # Each offer receipt names its cards (`"cards":[`); a card in the team has `"charges":`.
    receipts="$(grep -o '"cards":\[' <<< "$carry" | wc -l)"
    held="$(grep -o '"charges":[0-9]*,\?' <<< "$carry" | wc -l)"
    # A stage entry has "stage" once, an offer receipt once more; a hero's buff has "charges" too (two idle ones).
    stages=$((stages - receipts))
    held=$((held - 2))
    if (( stages != n )); then echo "RUN_SMOKE reward carry holds $stages stages, expected $n" >&2; fail=1; fi
    if (( receipts != offers )); then echo "RUN_SMOKE reward carry holds $receipts offer receipts, expected $offers" >&2; fail=1; fi
    if (( held > 2 )); then echo "RUN_SMOKE reward carry holds $held cards, the team cap is 2" >&2; fail=1; fi
    echo "RUN_SMOKE_CARDS offers=$offers cards_held=$held policy=first_card"
  fi
  bad="$("$bin" --no-save --headless-floor01-smoke --scene f01_late --f01-room "${rooms[0]}" --f01-run --f01-rewards '{"version":2}' 2>&1)"
  if [[ $? == 0 || "$bad" != *"bad --f01-rewards"* ]]; then
    echo "RUN_SMOKE a malformed reward carry was not rejected" >&2; fail=1
  else
    echo "RUN_SMOKE_CARRY_REJECT status=ok $(grep -m1 'bad --f01-rewards' <<< "$bad" | cut -c1-120)"
  fi
  old='{"version":1,"rules":1,"floor":"f01","stages":[],"modifiers":[],"momentum":[{"charges":0,"ticks_left":0,"grants":0},{"charges":0,"ticks_left":0,"grants":0}]}'
  bad="$("$bin" --no-save --headless-floor01-smoke --scene f01_late --f01-room "${rooms[0]}" --f01-run --f01-rewards "$old" 2>&1)"
  if [[ $? == 0 || "$bad" != *"bad --f01-rewards"* || "$bad" != *"version 1 is not supported"* ]]; then
    echo "RUN_SMOKE a version 1 reward carry was not rejected by name" >&2; fail=1
  else
    echo "RUN_SMOKE_CARRY_V1_REJECT status=ok $(grep -m1 'bad --f01-rewards' <<< "$bad" | cut -c1-120)"
  fi
fi
exit "$fail"
