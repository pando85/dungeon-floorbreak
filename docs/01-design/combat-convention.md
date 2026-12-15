# Combat convention: the checkable rules of fair, readable combat

**Status:** adopted default, 2026-12-15 (not owner-accepted; the numbers are starting values from the [playability audit](../04-production/audits/2026-12-15-playability-audit.md) and its [frame-data appendix](../04-production/audits/2026-12-15-frame-data.md)). It is binding for new and changed moves, enemies and rooms. The owner can change any value after playing; a change to this page is its own PR. Where a rule here changes something the owner already decided (CC-C8, CC-D5), the rule says so and the owner decides. Rule IDs carry the prefix `CC-` because C1 to C6 already name the cancel routes in the code and D1 to D6 name owner decisions.

One tick is 1/60 s. "Hero HP" is 4 today.

## 1. Hero moves

| Rule | Value |
| --- | --- |
| CC-C1. Light attack, total length | at most 16 ticks |
| CC-C2. Heavy attack, total length | at most 30 ticks |
| CC-C3. A move longer than 20 ticks buys something the light attack does not | more damage, a launch, armour or reach, stated in its design |
| CC-C4. Commitment against the room | a hero move started 12 ticks (human reaction) into the shortest enemy tell of its room either ends before that tell hits, or can cancel into the CC-C8 defence during its recovery |
| CC-C5. A press during a move | always produces the next step of a string or a visible, audible refusal; never silence |
| CC-C6. Dropped presses | in a human recording, presses that get neither a move nor a refusal cue within 12 ticks stay under 5 %; above that is a bug (`scripts/playtrace_debrief.py` reports the rate with and without refused presses) |
| CC-C7. A rejected special or cast | an immediate "not ready" cue on the hero and the plate, with sound; the recharge is visible on the hero |
| CC-C8. Defence | from the first combat room the player has a defensive option with a few invulnerable ticks **on the existing verbs** (for example invulnerable ticks on the bail-out hop, or Down + Jump). No new required button: [controller contract](mvp-controller-contract.md), pillars 1 and 2 and its "Move / dodge" line. A dedicated button would be a contract change and an owner decision. Every enemy tell on the floor is answerable with it or with a jump |
| CC-C9. Input hygiene | jump buffer 7, coyote 6, attack buffer 8 that does not age in hit-stop (all three exist today and are kept); a press made while hurt is buffered, not lost (new) |

## 2. Enemy attacks

| Rule | Value |
| --- | --- |
| CC-E1. Tell on screen, 1-damage hit | at least 30 ticks (24 for a light enemy when at most 2 attack at once) |
| CC-E2. Tell on screen, hit of half the hero's HP or more | at least 42 ticks |
| CC-E3. Instant kills | none without a non-lethal warning in the same attempt; the first room of a floor has none |
| CC-E4. A tell starts on screen | an attack whose tell begins outside the view is delayed until it is inside |
| CC-E5. Tell contrast | the tell is plainly distinct from the room behind it at 1x, judged by eye on captured frames in the feel check until a contrast measure exists |
| CC-E6. Simultaneous attackers | at most 2 with tells at least 12 ticks apart, unless the room's design page says why |

## 3. Enemy classes

Every enemy that attacks belongs to one class. A class has one interrupt rule and one tell language, so a rule learned on one enemy transfers. Hazard objects (the Rot Sticker, the egg clutch) are not in a class; their warnings follow CC-E1.

| Class | Hit reaction | Interrupt | Launch and bowling |
| --- | --- | --- | --- |
| **Light** (goblin, rat, Scatterer, Pygmy, Tuskling) | staggers on any hit | any hit in the tell cancels it | launched by heavy moves; bowls into others |
| **Heavy** (llama, Engineer, slime, Guardian, Bard, Basher, Virtuoso) | staggers on heavy hits | a heavy hit in the first half of the tell cancels it | pushed, not launched |
| **Armoured** (bosses, Chopper, Dozer) | flinches on poise break only | never by a single hit; a visible poise or weak-point rule | never; the room supplies the big-damage route |

A new enemy states its class in its design page. A new interrupt rule is a change to this page, not a local data key. An enemy that today breaks its class row is brought to its class row by ROOM-PASS-01 (backlog row P8).

## 4. Damage and bosses

- CC-D1. Commitment out-damages the jab: heavy hits deal at least 2.
- CC-D2. A boss is 60 to 150 s for a first human attempt and readable in three attempts.
- CC-D3. A boss room has one designed big-damage route that the room makes obvious, and no safer plain route (a hero standing still and casting must be slower and less safe).
- CC-D4. A death does not erase all boss progress: the boss keeps its phase, or the retry starts at the phase reached.
- CC-D5. The partner never loses the attempt: a partner at 0 HP is downed and can be revived; it is not a party defeat. This would replace owner decision D1 ([party open questions](party-2p-open-questions.md): either hero at 0 HP is a party defeat). It ships as an A/B question of the next playtest, and D1 stays the default until the owner picks.

## 5. Feedback

- CC-F1. Every hit has a contact effect at the point of contact, a reaction on the victim and a sound hook. Heavy hits have more hit-stop and camera kick than light hits.
- CC-F2. Every hero hurt has a hurt pose, a sound and a HUD response.
- CC-F3. A living enemy and its corpse are distinguishable at 1x.
- CC-F4. One ruleset per floor: the same buttons do the same things in every room, boss rooms included.

## 6. Known violations on 2026-12-15

Listed so nobody reads the convention as a description of the game. Each is covered by a work order in the [backlog](../04-production/backlog.md).

- CC-C2, CC-C3, CC-C4: the push kick is 36 ticks rooted for 1 damage (a kick started 12 ticks into the Hoarder's 34-tick swipe tell or the Juicer's 36-tick pound tell is still running when the hit lands, and its only cancel, the bail-out hop, protects nothing); the follow kick is 32 ticks and Donut's pounce about 44.
- CC-C9: a press made while hurt is dropped today.
- CC-C5, CC-C6: on 2026-12-04, 57 % of the owner's kick presses and 25 % of his punch presses as Carl got no move and no refusal within 12 ticks (29 % and 11 % within 30 ticks). Most are presses made during a longer move, which today answers with silence.
- CC-C7: 136 rejected specials and 138 rejected casts on 2026-12-04, with no cue.
- CC-C8: no defensive option exists; the bail-out hop has 0 invulnerable ticks.
- CC-E1: Tuskling 28 with up to 3 alive, Scatterer 26, the Rot Sticker's warning 24.
- CC-E2: 2-damage hits with short tells: the Hoarder swipe (34), the Juicer pound (36) and its second pound (24, the worst case on the floor); the Ball's siege debris is unchecked. The Chopper's 48 meets the rule.
- CC-E3: the Dozer wheel kills from full health in the first room.
- CC-E4 to CC-E6 have never been measured.
- CC-D1 to CC-D5: every melee hit deals 1; bosses have 24 to 36 HP and reset on death; either hero at 0 HP is a party defeat (owner decision D1, see CC-D5).
- CC-F4: `juicer` and `bos` run the boss ruleset without the stomp, air kick, follow kick, cancels and the 8-tick buffer.
- Section 3: each enemy has its own interrupt rule today; none has been brought to its class row.
