#!/usr/bin/env bash
# CAMPAIGN-SAVE-01: fail closed, no script or agent run writes a campaign save (ADR-0013).
export FLOORBREAK_SAVE=off
# PT-GATE-B: runs every owner launch command of docs/evidence/f01-playtest/README.md (plan section 9)
# in the real window under xvfb for a short run (`--exit-after-ticks 30`, no audio, no recording) and
# writes one line per command into docs/evidence/f01-playtest/owner_commands_check.txt. A command the
# game refuses (an unlisted room) is a line `refused`, not a failure. It proves the arguments parse and
# the scene starts on this head; it is not a play-through, and it runs the debug binary (the owner's
# commands use `cargo run --release --bin floor01_scene -- ARGS`, which takes the same arguments).
#   BIN=<floor01_scene> (default ./target/debug/floor01_scene)   EVAL=<corral_eval> (default ./target/debug/corral_eval)
#   TROG_EVAL=<trog_eval> (default ./target/debug/trog_eval)
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bin="${BIN:-./target/debug/floor01_scene}"
out=docs/evidence/f01-playtest/owner_commands_check.txt
: > "$out"
fail=0
# Logs of unexpected outcomes (never committed; target/ is ignored).
keep="${OWNER_LOG_DIR:-target/owner_command_logs}"
try() { # expectation(ok|refuse) args...
  local want="$1"; shift
  local log code
  log="$(mktemp -t owner_cmd.XXXXXX)"
  timeout 120 xvfb-run -a -s '-screen 0 1280x720x24' "$bin" --no-save --no-audio --no-record "$@" --exit-after-ticks 30 > "$log" 2>&1
  code=$?
  local res
  if [[ "$code" == 0 ]]; then res=ok; else res="refused (exit $code): $(grep -v '^\s*$' "$log" | tail -n 1 | cut -c1-160)"; fi
  echo "[$want] $res :: floor01_scene $*" >> "$out"
  case "$want:$res" in
    ok:ok|refuse:refused*) ;;
    *)
      # Review F6 of #271: keep the full log of an unexpected outcome.
      mkdir -p "$keep"
      cp "$log" "$keep/$(date +%s)-$$-${RANDOM}.log"
      echo "  (full log kept under $keep)" >> "$out"
      fail=1
      ;;
  esac
  rm -f "$log"
}
S="--scene f01_late --scale 2"
try ok $S
# F01-RUN: the whole floor in one session (the first listed room; a 30-tick run never reaches an exit).
try ok $S --f01-run
try ok $S --f01-run --f01-loadout all
# AUDIENCE-RUN: the viewer counts and the showcase feats are on in a live run; the opt-outs and a direct start in a
# room after the corral (live at the baseline) launch too, and the broadcast flags are refused outside a floor run.
try ok $S --f01-run --audience=off
try ok $S --f01-run --f01-room hoarder
try refuse $S --audience=on
try refuse $S --f01-run --cf02-seed 3
# AREA-RINGS-01: a floor run can start in either Ring room (the kit renders through the one launch path), and
# `--ring-pilot` (the evidence pilot of the Ring rooms) is refused outside them.
for room in ring_court ring_split; do try ok $S --f01-run --f01-room "$room"; done
try refuse $S --f01-room hoarder --ring-pilot
# CORRAL-F: room 0 (the corral) is the first listed room; DR-A lists room 3 (the dozer); REST-WIRE lists the three quiet rooms; ACT1-A lists the shore and the guild before the corral.
for room in act1_chase act1_shore act1_guild corral rest_refuge warren hoarder boiler dozer yard hazards ring_court ring_split rest_camp trog_run trog_strength juicer rest_aftermath mastery bos; do try ok $S --f01-room "$room"; done
# ACT1-A: a floor run can start in either Act I room, and `--act1-pilot` (the evidence pilot of the Act I rooms)
# plays the room it fits and is refused elsewhere.
try ok $S --f01-run --f01-room act1_guild
# ACT1-B: the chase is the first listed room (a floor run starts in it) and has its own evidence pilots.
try ok $S --f01-run --f01-room act1_chase
try ok $S --f01-room act1_chase --act1-pilot hide
try ok $S --f01-room act1_chase --act1-pilot skip
try refuse $S --f01-room act1_shore --act1-pilot hide
try ok $S --f01-room act1_shore --act1-pilot strike
try ok $S --f01-room act1_guild --act1-pilot donut
try refuse $S --f01-room act1_guild --act1-pilot strike
try refuse $S --f01-room hoarder --act1-pilot walk
try refuse $S --f01-run --f01-room act1_shore --act1-pilot walk
# PLAYTEST-READY-01: the evidence pilots of the owner packet (docs/04-production/f01-playtest-ready-01.md section 1).
try ok $S --f01-room act1_chase --act1-pilot watch
try ok $S --f01-room rest_refuge --rest-pilot donut
try ok $S --f01-room rest_camp --rest-pilot walk
try ok $S --f01-room rest_aftermath --rest-pilot punch
try ok $S --f01-room rest_aftermath --rest-pilot blink
try refuse $S --f01-run --f01-room rest_aftermath --rest-pilot punch
try ok $S --f01-room trog_run --trog-pilot carl
try ok $S --f01-room trog_run --trog-pilot donut
try refuse $S --f01-room hoarder --trog-pilot carl
try refuse $S --f01-run --f01-room trog_run --trog-pilot carl
# ENEMY-1: the warren's evidence pilots (carl, donut, bait) play only the warren and never a floor run.
try ok $S --f01-room warren --warren-pilot carl
try ok $S --f01-room warren --warren-pilot donut
try ok $S --f01-room warren --warren-pilot bait
try ok $S --f01-room warren --warren-pilot bite
try ok $S --f01-room warren --warren-pilot wall
try refuse $S --f01-room hoarder --warren-pilot carl
try refuse $S --f01-run --f01-room warren --warren-pilot carl
# ENEMY-2: the yard's evidence pilots (carl, donut, bait) play only the yard and never a floor run.
try ok $S --f01-room yard --yard-pilot carl
try ok $S --f01-room yard --yard-pilot donut
try ok $S --f01-room yard --yard-pilot bait
try refuse $S --f01-room hoarder --yard-pilot carl
try refuse $S --f01-run --f01-room yard --yard-pilot carl
try refuse $S --f01-room yard --warren-pilot carl
try ok $S --f01-room ring_court --ring-pilot
try ok $S --f01-room ring_court --ring-static-gate
try ok $S --f01-run --ring-static-gate
try refuse --ring-static-gate
try ok $S --f01-room dozer --room-pilot dozer:run
try ok $S --f01-room hoarder --room-pilot hoarder:carl_solo:0
try ok $S --f01-room corral --room-pilot corral_rush
try ok $S --f01-run --cine-showcase=off
try ok $S --f01-room hoarder --companion v0
try ok $S --f01-room rest_refuge --rest-pilot carl_door
try ok $S --f01-room rest_refuge --rest-pilot base_jump
try ok $S --f01-room dozer --room-pilot dozer:close_call
try ok $S --f01-room dozer --room-pilot dozer:wait
try ok $S --f01-room dozer --room-pilot dozer:brace
try ok $S --f01-room act1_shore --act1-pilot walk
# The run can start in the middle of the floor (every later room still follows).
try ok $S --f01-run --f01-room rest_camp
try ok $S --f01-run --f01-room trog_strength
# No committed room is unlisted any more: an unknown id is refused.
try refuse $S --f01-room cellar
# RING-A/B wire: the Ring rooms launch only through f01_late (KR22: no scene of their own).
try refuse --scene f01_ring_court --scale 2
# FA-Q24: the Hoarder is listed again (it reverses PTG-AD1); her own scene still launches her too.
try ok --scene f01_hoarder --scale 2
# DR-A: room 3 (the Dozer revenge) is listed, and its own scene launches it too.
try ok --scene f01_dozer --scale 2
try ok $S --f01-room mastery --f01-loadout all
try ok $S --f01-room hoarder --f01-loadout all
try ok $S --f01-room hoarder --companion cf02_assist
try ok $S --f01-room boiler --f01-loadout story
# Plan sections 8 and 9: a room scene defaults the AI partner to cf02_free and --companion overrides it
# (PT-GATE-C1); the placeholder fixture a room scene sets is not a user fixture.
try ok $S --f01-room mastery --companion cf02_free
try ok $S --f01-room boiler --companion cf02_assist
try ok $S --f01-room hazards --companion cf02_free
try ok $S --f01-room hazards --companion off
# FA-Q08: room 5 (the Juicer) takes --companion like rooms 2, 4 and 6; off restores the follow bot.
try ok $S --f01-room juicer --companion cf02_free
try ok $S --f01-room juicer --companion off
try refuse $S --f01-room mastery --fixture cp01_kick --companion cf02_free
try ok $S --f01-room boiler --debug-combat
try ok --cf02 --cf02-engineer --donut-biscuit --scale 2
try ok --cf02 --cf02-engineer --donut-biscuit --carl-dynamite --scale 2
try ok --cf02 --cf02-engineer --donut-biscuit --carl-dynamite --companion cf02_free --scale 2
try ok --cf02 --cf02-engineer --carl-dynamite --carl-gauntlet --donut-puddle --scale 2
try ok --scene boss_f01 --carl-prog --donut-prog --scale 2
try ok --scene f01_boiler --scale 2
# REW-03: a floor run started mid-floor (the owner command `--f01-run --f01-room hoarder`) with the rewards on (the default)
# writes a carry that starts at the Hoarder, and the relaunch into the next listed room (the Boiler) accepts it (headless, one
# relaunch; the 30-tick `try` runs above never reach an exit).
midlog="$(mktemp -t owner_mid.XXXXXX)"
timeout 300 xvfb-run -a -s '-screen 0 1280x720x24' "$bin" --no-save --no-audio --no-record --headless-floor01-smoke $S --f01-run --f01-room hoarder > "$midlog" 2>&1
midcarry="$(sed -n 's/^REWARD_STAGE_CARRY room=hoarder in=0 out=1 .* carry=\(.*\)$/\1/p' "$midlog" | head -n 1)"
if [[ -n "$midcarry" ]] && timeout 300 xvfb-run -a -s '-screen 0 1280x720x24' "$bin" --no-save --no-audio --no-record --headless-floor01-smoke $S --f01-run --f01-room boiler --f01-rewards "$midcarry" > "$midlog" 2>&1 && grep -q '^REWARD_STAGE_CARRY room=boiler in=1 out=2 ' "$midlog"; then
  echo "[ok] ok :: --f01-run --f01-room hoarder, one relaunch into boiler with --f01-rewards (rewards on, headless)" >> "$out"
else
  echo "[ok] FAILED :: --f01-run --f01-room hoarder, one relaunch into boiler with --f01-rewards" >> "$out"; fail=1
fi
rm -f "$midlog"
evaldir="$(mktemp -d -t corral_eval.XXXXXX)"
if timeout 300 "${EVAL:-./target/debug/corral_eval}" --out "$evaldir" > /dev/null 2>&1; then
  echo "[ok] ok :: corral_eval --out DIR" >> "$out"
else
  echo "[ok] FAILED :: corral_eval --out DIR" >> "$out"; fail=1
fi
rm -rf "$evaldir"
# TROG-B: the Test of Strength evaluator's quick gate (the fixed stationary policies, the movement rows, the system
# failures); the full sweep adds the swept jump-cast, the pockets and the grid and is run by hand (TROG-AD46).
trogdir="$(mktemp -d -t trog_eval.XXXXXX)"
if timeout 300 "${TROG_EVAL:-./target/debug/trog_eval}" --quick --out "$trogdir" > /dev/null 2>&1; then
  echo "[ok] ok :: trog_eval --quick --out DIR" >> "$out"
else
  echo "[ok] FAILED :: trog_eval --quick --out DIR" >> "$out"; fail=1
fi
rm -rf "$trogdir"
[[ -x tools/record-run.sh ]] && echo "[exists] tools/record-run.sh is executable (the window recording itself was NOT RUN: needs a display, xdotool, ffmpeg and a human)" >> "$out"
(cd docs/evidence/f01-playtest && sha256sum ./*.gif ./*.png ./*.txt ./*.md 2>/dev/null | grep -v ' ./README.md$' | sed 's# \./# #' > SHA256SUMS)
exit "$fail"
