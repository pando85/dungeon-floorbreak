#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# REW-05: the real Bevy evidence of the floor cards on the room-clear panel.
#
# Panel screenshots (the Hoarder's room-clear panel, `--room-pilot hoarder`, rewards on) at 640x360 and 640x400, in
# the default look, with `--hud-reduced-motion` and with `--hud-high-contrast`; the replacement screen (the team already
# holds two cards, so a pick must name the card to give up); and a short GIF of choosing a card (the scripted menu keys
# `--f01-card-keys down,confirm` take RF-03) and then using it: the same fixture and seed (`cf02_pounce_hold`) without the
# card and with `--rewards-probe-cards RF-03`, which hands the card over the way the next room's `--f01-rewards` carry
# does. Every window runs under a private Xvfb with no audio and no recording; the A/B windows' final COMBAT_STATE hash
# must equal the headless run's (the presentation is read-only).
#
#   BIN=<floor01_scene> (default ./target/debug/floor01_scene)   OUT=<evidence dir>   CAPTURES=<scratch dir under artifacts/>
# Needs the exported atlases (bash scripts/export_assets.sh), xvfb-run, flock, Pillow.
set -euo pipefail
export FLOORBREAK_AUDIO=off
unset DISPLAY WAYLAND_DISPLAY
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN:-./target/debug/floor01_scene}"
out="${OUT:-docs/evidence/rew-05-cards}"
caps="${CAPTURES:-artifacts/rew-05-evidence}"
case "$caps" in artifacts/?*) ;; *) echo "scratch dir must be under artifacts/" >&2; exit 2 ;; esac
lock="${ROOM_CAPTURE_LOCK:-${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/dungeon-floorbreak-room-capture-$(id -u).lock}"
if [[ "$lock" != off ]]; then exec 9>"$lock"; flock -x 9; fi
rm -rf "$caps"; mkdir -p "$caps" "$out"
xv() { xvfb-run -a -s '-screen 0 1920x1080x24' "$@"; }
state() { grep "^COMBAT_STATE " "$1" | tail -n 1 | sed -E 's/.* hash=([0-9a-f]+).*/\1/'; }
smoke() { xv "$bin" --no-save --no-audio --headless-floor01-smoke --scene f01_late --f01-run "$@" 2>&1; }

# capture NAME FIRST:STEP:COUNT ARGS...  (3 attempts, like the other evidence scripts)
capture() {
  local name="$1" seq="$2"; shift 2
  for attempt in 1 2 3; do
    rm -rf "$caps/$name"; mkdir -p "$caps/$name"
    xv "$bin" --no-save --no-audio --no-record --scale 1 "$@" --capture-sequence "$seq" --capture-dir "$caps/$name" > "$caps/$name.log" 2>&1 || true
    grep -q '^FLOOR1_CAPTURE_SEQUENCE_DONE' "$caps/$name.log" && return 0
    [[ "$attempt" -lt 3 ]] || { echo "capture $name failed 3 times: see $caps/$name.log" >&2; exit 1; }
  done
}
hoarder=(--scene f01_late --f01-run --f01-room hoarder --room-pilot hoarder --rewards)
rm -f "$out"/panel_*.png "$out/capture_lines.txt"

# 1. The panel at both sizes in the three looks (an empty team: three cards on offer).
for size in 640x360 640x400; do
  deck=(); [[ "$size" == 640x400 ]] && deck=(--deck)
  for mode in normal reduced_motion high_contrast; do
    flag=(); [[ "$mode" == reduced_motion ]] && flag=(--hud-reduced-motion); [[ "$mode" == high_contrast ]] && flag=(--hud-high-contrast)
    capture "panel_${size}_${mode}" 1500:1:2 "${hoarder[@]}" "${deck[@]}" "${flag[@]}"
    cp "$caps/panel_${size}_${mode}/frame_0001_"*.png "$out/panel_${size}_${mode}.png"
    echo "REW05_PANEL size=$size mode=$mode $(grep -m1 '^REWARD_OFFER ' "$caps/panel_${size}_${mode}.log")" >> "$out/capture_lines.txt"
  done
done

# 2. The replacement screen: carry the first-card policy from the shore to the warren (two cards, then a replacement at
# the warren), so the Hoarder's offer meets a full team. The script presses Confirm: the focused card needs a replacement.
carry=""
for room in act1_shore act1_guild corral rest_refuge warren; do
  extra=(); [[ -n "$carry" ]] && extra=(--f01-rewards "$carry")
  carry="$(smoke --f01-room "$room" "${extra[@]}" | sed -n 's/^REWARD_STAGE_CARRY .* carry=//p')"
  [[ -n "$carry" ]] || { echo "no reward carry after $room" >&2; exit 1; }
done
for entry in "640x360:normal:" "640x400:high_contrast:--deck --hud-high-contrast"; do
  size="${entry%%:*}"; rest="${entry#*:}"; mode="${rest%%:*}"; flags="${rest#*:}"
  # shellcheck disable=SC2206
  flagv=($flags)
  capture "replace_${size}_${mode}" 1500:1:16 "${hoarder[@]}" --f01-rewards "$carry" --f01-card-keys confirm "${flagv[@]}"
  last="$(ls "$caps/replace_${size}_${mode}"/frame_*.png | tail -n 1)"
  cp "$last" "$out/panel_replace_${size}_${mode}.png"
  echo "REW05_REPLACE size=$size mode=$mode $(grep -m1 '^REWARD_OFFER ' "$caps/replace_${size}_${mode}.log")" >> "$out/capture_lines.txt"
done

# 3. Choose, then use: the scripted choice (down, confirm: RF-03), then the A/B of the card on the fixture.
capture choose 1500:30:14 "${hoarder[@]}" --f01-card-keys down,confirm
grep -E '^REWARD_(OFFER|CHOICE) ' "$caps/choose.log" | sed 's/^/REW05_CHOOSE /' >> "$out/capture_lines.txt"
grep -q '^REWARD_CHOICE .* take=RF-03' "$caps/choose.log" || { echo "the scripted choice did not take RF-03" >&2; exit 1; }
fixture=cf02_pounce_hold; first=50; step=3; count=40; last=$((first + (count - 1) * step))
fail=0
for name in off on; do
  flag=(); [[ "$name" == on ]] && flag=(--rewards-probe-cards RF-03)
  "$bin" --no-save --no-audio --headless-floor01-smoke --party-fixture "$fixture" --rewards "${flag[@]}" --capture-tick "$last" > "$caps/$name.headless.log" 2>&1
  capture "$name" "$first:$step:$count" --party-fixture "$fixture" --rewards "${flag[@]}"
  headless="$(state "$caps/$name.headless.log")"; window="$(state "$caps/$name.log")"
  match=no; [[ -n "$window" && "$window" == "$headless" ]] && match=yes
  [[ "$match" == yes ]] || fail=1
  cards="$(grep '^REWARD_CARDS ' "$caps/$name.log" | tail -n 1 || true)"
  echo "REW05_AB name=$name fixture=$fixture tick=$last window_hash=$window headless_hash=$headless hash_match=$match${cards:+ cards_line=\"$cards\"}" >> "$out/capture_lines.txt"
done
python3 scripts/make_rew05_evidence.py "$caps/choose" "$caps/off" "$caps/on" "$out/choose_then_use.gif" --step-ticks "$step" --first-tick "$first"
(cd "$out" && find . -type f \( -name '*.png' -o -name '*.gif' -o -name '*.txt' -o -name '*.md' \) -print | sort | sed 's#^\./##' | xargs sha256sum > SHA256SUMS)
cat "$out/capture_lines.txt"
exit "$fail"
