# Combat convention: the checkable rules of fair, readable combat

**Status:** adopted default, 2026-12-15 (not owner-accepted; the numbers are starting values from the [playability audit](../04-production/audits/2026-12-15-playability-audit.md) and its [frame-data appendix](../04-production/audits/2026-12-15-frame-data.md)). It is binding for new and changed moves, enemies and rooms. The owner can change any value after playing; a change to this page is its own PR.

One tick is 1/60 s. "Hero HP" is 4 today.

## 1. Hero moves

| Rule | Value |
| --- | --- |
| C1. Light attack, total length | at most 16 ticks |
| C2. Heavy attack, total length | at most 30 ticks |
| C3. A move longer than 20 ticks buys something the light attack does not | more damage, a launch, armour or reach, stated in its design |
| C4. Recovery against the room | a hero move's recovery is shorter than the shortest enemy tell in the same room minus 12 ticks (human reaction), or the move has a defensive cancel |
| C5. A press during a move | always produces the next step of a string or a visible, audible refusal; never silence |
| C6. Dropped presses | in a human recording, presses followed by no move within 12 ticks stay under 5 %; above that is a bug |
| C7. A rejected special or cast | an immediate "not ready" cue on the hero and the plate, with sound; the recharge is visible on the hero |
| C8. Defence | from the first combat room the player has one defensive input with a few invulnerable ticks; every enemy tell on the floor is answerable with it or with a jump |
| C9. Input hygiene (kept as is) | jump buffer 7, coyote 6, attack buffer 8 that does not age in hit-stop; a press made while hurt is buffered, not lost |

## 2. Enemy attacks

| Rule | Value |
| --- | --- |
| E1. Tell on screen, 1-damage hit | at least 30 ticks (24 for a light enemy that at most 2 of attack at once) |
| E2. Tell on screen, hit of half the hero's HP or more | at least 42 ticks |
| E3. Instant kills | none without a non-lethal warning in the same attempt; the first room of a floor has none |
| E4. A tell starts on screen | an attack whose tell begins outside the view is delayed until it is inside |
| E5. Tell contrast | the tell region is measurably distinct from the room behind it at 1x (the feel check measures it on captured frames) |
| E6. Simultaneous attackers | at most 2 with tells at least 12 ticks apart, unless the room's design page says why |

## 3. Enemy classes

Every enemy belongs to one class. A class has one interrupt rule and one tell language, so a rule learned on one enemy transfers.

| Class | Hit reaction | Interrupt | Launch and bowling |
| --- | --- | --- | --- |
| **Light** (goblin, rat, Scatterer, Pygmy, Tuskling) | staggers on any hit | any hit in the tell cancels it | launched by heavy moves; bowls into others |
| **Heavy** (llama, Engineer, slime, Guardian, Bard, Basher, Virtuoso) | staggers on heavy hits | a heavy hit in the first half of the tell cancels it | pushed, not launched |
| **Armoured** (bosses, Chopper, Dozer) | flinches on poise break only | never by a single hit; a visible poise or weak-point rule | never; the room supplies the big-damage route |

A new enemy states its class in its design page. A new interrupt rule is a change to this page, not a local data key. An enemy that today breaks its class row is listed in the backlog under COMBAT-CORE.

## 4. Damage and bosses

- D1. Commitment out-damages the jab: heavy hits deal at least 2.
- D2. A boss is 60 to 150 s for a first human attempt and readable in three attempts.
- D3. A boss room has one designed big-damage route that the room makes obvious, and no safer plain route (a hero standing still and casting must be slower and less safe).
- D4. A death does not erase all boss progress: the boss keeps its phase, or the retry starts at the phase reached.
- D5. The partner never loses the attempt: a partner at 0 HP is downed and can be revived; it is not a party defeat.

## 5. Feedback

- F1. Every hit has a contact effect at the point of contact, a reaction on the victim and a sound hook. Heavy hits have more hit-stop and camera kick than light hits.
- F2. Every hero hurt has a hurt pose, a sound and a HUD response.
- F3. A living enemy and its corpse are distinguishable at 1x.
- F4. One ruleset per floor: the same buttons do the same things in every room, boss rooms included.

## 6. Known violations on 2026-12-15

Listed so nobody reads the convention as a description of the game. Each is covered by a work order in the [backlog](../04-production/backlog.md).

- C2, C3, C4: the push kick is 36 ticks rooted for 1 damage; the Hoarder swipe tell is 34 and the Juicer pound tell 36.
- C5, C6: 29 % of the owner's kick presses and 11 % of punch presses on 2026-12-04 produced no move within 30 ticks.
- C7: 136 rejected specials and 138 rejected casts on 2026-12-04, with no cue.
- C8: no defensive input exists; the bail-out hop has 0 invulnerable ticks.
- E2, E3: the Dozer wheel kills from full health in the first room; four sources deal 2 with tells of 34 to 48.
- D1 to D5: every melee hit deals 1; bosses have 24 to 36 HP and reset on death; either hero at 0 HP is a party defeat.
- F4: `juicer` and `bos` run the boss ruleset without the stomp, air kick, follow kick, cancels and the 8-tick buffer.
