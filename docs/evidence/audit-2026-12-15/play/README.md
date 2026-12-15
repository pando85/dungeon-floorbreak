# Playability audit captures, 2026-12-15

Four small crops from scripted-pilot captures made for [the playability audit](../../../04-production/audits/2026-12-15-playability-audit.md), release build of head `af8fa686`, 640 x 360 view at scale 1, under a virtual display with audio and saving off. They show scripted pilots, not a human, and they are review stills: none is approved art. Rights: fan-concept art under the owner-reported `ART-PUBLICATION-ALL-V1` scope (see [rights and release](../../../04-production/rights-and-release.md)); no new art was authored for them.

| File | What it shows | Command (after `--scene f01_late`) |
| --- | --- | --- |
| `corral_jab_kill_ticks_58_69_x1p5.png` | Twelve consecutive ticks of a jab kill, cropped and enlarged 1.5x: the flash, the hit-stop, the fling | `--f01-room corral --room-pilot corral --capture-sequence 54:1:24` |
| `hoarder_pilot_overlap_1x.png` | Two frames 36 ticks apart: both heroes standing inside the Hoarder's sprite | `--f01-room hoarder --room-pilot hoarder:carl_solo:0 --capture-sequence 240:36:18` |
| `warren_rats_1x.png` | Two frames 45 ticks apart: rats at gameplay scale against the floor | `--f01-room warren --warren-pilot carl --capture-sequence 120:45:18` |
| `juicer_pound_1x.png` | Two frames 70 ticks apart of the Juicer's pound next to both heroes | `--f01-room juicer --room-pilot juicer --capture-sequence 120:70:18` |

The crops were reduced to 64 or 96 colours to keep the folder under 300 kB, so they are not pixel-exact captures. Checksums are in `SHA256SUMS`.
