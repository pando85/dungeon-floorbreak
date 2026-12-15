# Owner playtests: preparation pages, debriefs and scores

Each owner playtest leaves two pages here: the one-page preparation (build, one command, at most 15 minutes, at most 5 questions) and the debrief written from the recordings within one day. The rules are in the [playability process, section 7](../../07-agents/playability-process.md#7-the-owner-playtest).

## How to make a debrief

```sh
python3 scripts/playtrace_debrief.py --day YYYY-MM-DD --out /tmp/debrief.md
```

The tool reads the PLAYTRACE directory (`$XDG_DATA_HOME/dungeon-floorbreak/playtrace`, else `~/.local/share/dungeon-floorbreak/playtrace`) read-only and prints Markdown with no local paths. It prints days, not times of day; `--clock` output is never committed (the repository is public). Paste the tables into `YYYY-MM-DD-debrief.md`, add at most ten findings marked observed or inferred, and leave the verdict table for the owner. Earlier owner feedback that predates the recordings: [DEMO-01, 2026-11-20](../demo-01-playtest-2026-11-20.md).

## Pages

| Date | Build | Page | What was played |
| --- | --- | --- | --- |
| 2026-12-04 | `e9313b4a`, `41a8afab` | [debrief](2026-12-04-debrief.md) | two floor runs, 36 sessions; ended at `mastery` and at `dozer`; `bos` never reached |

## Scores across playtests

The owner scores the same five axes from 1 to 5 after every playtest. A blank cell means not scored.

| Date | Control | Combat depth | Fairness | Partner | Pacing | Rooms kept / fix / cut |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| 2026-12-04 | | | | | | not yet marked |

For comparison, the DEMO-01 questionnaire of 2026-11-20 (different axes): Carl movement 3, basic combat 3, enemy-on-enemy impact 1, tone 2, solo swap 2, AI Donut 2.
