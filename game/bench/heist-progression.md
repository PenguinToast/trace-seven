# Heist progression and loot trials · December 3, 2026

## What changes over a career

Loup’s first trash and Lat’s hand-size check are easy to recognize while playing a normal turn. Esâ asks the player to judge when to take lasting damage. Mercury rewards making an entire run without breaking a subroutine. Arissana asks the player to time a program install during a run and plan for what survives. Those decisions guided the [recruit order](../HEIST.md#build-a-crew). This is a design judgment. AI win rate alone cannot tell us which identity a new player will find hard to pilot.

An early version unlocked a sideboard bundle for every signature. In the browser, winning the first two finales as Zahya could bring both Deny and Protect to the second debrief alongside Padma, Sable, PAN-Weave, mastery trials and a new site kit. We spaced the eight bundles two signatures apart. Winning a mastery kit and keeping site loot together now opens at most one bundle.

Twelve Security I careers played **440 heists**. The pilot chased unowned site kits and unfinished mastery, chose the Runner before meeting the Corp and always took site loot. It had to earn the sideboard choices it used. The table shows the debrief that unlocked each feature.

| Unlock | Median heist | Range |
|---|---:|---:|
| Pressure | 1 | 1–1 |
| Deny | 3 | 3–3 |
| Protect | 5 | 4–5 |
| Alternate breakers | 6.5 | 6–8 |
| Personal tactics | 11.5 | 7–16 |
| Guest from the same faction | 19 | 12–26 |
| All twelve Runners | 23.5 | 20–36 |
| Guest from any faction | 26 | 16–33 |
| Two different guests | 29.5 | 23–35 |
| All twenty starting kits | 35.5 | 31–44 |

All eight shared kits took seven or eight attempts. The later goals rely on beating different factions with different Runners. Playing a favorite Runner repeatedly or passing unowned loot for trials can take longer. These are simulated careers, so treat the pace as a check on what is possible.

With 512 career seeds, all 512 second maps were different. They produced 36 distinct district sequences over heists 6–13. The [map tests](../tests/heist/mapDeals.test.ts) check that the first map stays fixed, no district repeats back to back after the introduction and every missing shared kit remains on offer somewhere within each three-map block.

## When to take the trial

In the first 144 matched deals, always taking two copies of a trial won 106 games at Security I and 61 at IV. One copy won 111 and 70 respectively. Keeping the extra economy or draw card also makes the lead choice matter. You can guarantee that single copy in your opening grip. On new deals, the difference between one and two copies was small. We kept one copy for the deck-building tradeoff.

The comparison below used 288 other deals at each level. All four policies played the same route against the same opponent with the same shuffle seed. Each Runner met all 12 Corp identities twice per level. The pilot had access to the full ordinary sideboard, no guests and no contact loans. It only saw intel earned in play. Losses before Headquarters counted.

| Loot policy | Security I | Security IV |
|---|---:|---:|
| Always take site loot | 208/288 (72.2%) | 151/288 (52.4%) |
| Always take the trial | 213/288 (74.0%) | 144/288 (50.0%) |
| Choose using the next job, Runner, deck and reports | 214/288 (74.3%) | 147/288 (51.0%) |
| Same choice, also pin a matching support when available | 213/288 (74.0%) | 141/288 (49.0%) |

Taking only trials changed the outcome on 81 base deals and 87 top-level deals. Wins went both ways. The selective pilot took 395 trials across 1,589 rewards. Against always taking site loot it gained 23 wins and lost 17 at I, then gained 20 and lost 24 at IV. Both net differences are within sampling uncertainty. The extra pin rule also failed to show a reliable gain, so it stays in the benchmark. The pilot favors HQ and R&D multiaccess and rarely builds around the more specialized trials. This test leaves the value of skilled adaptation open.

In a separate check on 48 Security IV routes, swapping a guest card into an eligible six-card sideboard helped some deals and hurt others. Self-modifying Code won 22 of 44 eligible comparisons against 19 without it. Forcing both Penumbral Toolkit and Pinhole Threading won 12 of 40 against 19 without them. The small samples support keeping each card optional and charging a slot for it.

## Reproduce

From the game directory, sum the shared and mastery columns for the sideboard milestones. Group the draft results by security, arm and deal index. The benchmark keeps identical positions in a cache within each deal.

```sh
./with-bun bun --no-env-file --no-install heist/rosterBench.ts career slow-burn 12
./with-bun bun --no-env-file --no-install heist/draftBench.ts relay-check 288
```

The [system study](heist-systems.md) separately compares stolen hardware, a cash exit and an active Corp upgrade.
