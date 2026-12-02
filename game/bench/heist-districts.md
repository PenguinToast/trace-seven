# Choosing a route in New Angeles

On all four maps, steering with earned R&D reports improved this pilot’s clear rate at Security I and IV. The Floodplain showed the largest effect at Security IV. It lets a player decide which two systems stay connected before choosing which one to raid. The estimates describe automated play with unlocked kits. Human mastery and the strength of different partial collections remain open questions.

## Paired heists

The [route benchmark](../heist/routeBench.ts) drew 9,600 new deals at each tier with the same seeds, Runners, Corps and district assignments. Each tier has 3,200 starts per Runner and 2,400 per Corp. Do not pool tiers as independent deals. A pair shares its entrance, seed and play policy. The preplanned pilot ranks complete legal routes from the visible jobs, loot and systems. The adaptive pilot can change course after scouting. Both equip for the finale using whatever they actually learned.

| Map | Security | Deals | Preplanned wins | Adaptive wins | Won only when adapting / only when preplanned | Gain in points [paired 95% interval] |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| River | 1 | 2,409 | 1,995 (82.81%) | 2,089 (86.72%) | 145 / 51 | +3.90 [2.77, 5.03] |
| Underway | 1 | 2,381 | 1,950 (81.90%) | 2,052 (86.18%) | 149 / 47 | +4.28 [3.14, 5.42] |
| Beanstalk | 1 | 2,386 | 1,981 (83.03%) | 2,085 (87.38%) | 175 / 71 | +4.36 [3.08, 5.64] |
| Floodplain | 1 | 2,424 | 2,043 (84.28%) | 2,129 (87.83%) | 157 / 71 | +3.55 [2.33, 4.76] |
| River | 4 | 2,409 | 1,102 (45.75%) | 1,298 (53.88%) | 278 / 82 | +8.14 [6.63, 9.65] |
| Underway | 4 | 2,381 | 1,099 (46.16%) | 1,262 (53.00%) | 249 / 86 | +6.85 [5.36, 8.33] |
| Beanstalk | 4 | 2,386 | 1,133 (47.49%) | 1,321 (55.36%) | 316 / 128 | +7.88 [6.18, 9.58] |
| Floodplain | 4 | 2,424 | 1,119 (46.16%) | 1,352 (55.78%) | 355 / 122 | +9.61 [7.89, 11.34] |

All starts count, including flatlines and missing reports. For a paired difference, assign each deal +1 for an adaptive-only win, −1 for a preplanned-only win and 0 otherwise. Intervals are the mean ±1.96 sample standard errors, without correction for multiple comparisons.

### Does the information itself help?

The shuffled navigator receives a real R&D report from another deal in the same district, tier, batch and arrival window. The in-match and equipment decisions still use the real report. Missing reports stay missing. The fixed preference column takes the highest win rate of three navigators that always prefer a particular ice type, selected separately per map and tier.

| Map | Security | Shuffled report | Best fixed preference | Real report |
| --- | ---: | ---: | ---: | ---: |
| River | 1 | 81.78% | 83.31% (barrier) | 86.72% |
| Underway | 1 | 81.86% | 81.52% (barrier) | 86.18% |
| Beanstalk | 1 | 81.68% | 82.90% (barrier) | 87.38% |
| Floodplain | 1 | 82.55% | 83.87% (code gate) | 87.83% |
| River | 4 | 45.12% | 47.90% (barrier) | 53.88% |
| Underway | 4 | 45.19% | 46.96% (barrier) | 53.00% |
| Beanstalk | 4 | 45.85% | 47.69% (barrier) | 55.36% |
| Floodplain | 4 | 45.87% | 48.56% (barrier) | 55.78% |

### Would always visiting the landmark work?

The always-visit and always-bypass controls constrain the available routes before entry, then plan and adapt just like the unconstrained navigator. They can start at a different site, so this compares whole strategies. Visit share shows how often the unconstrained navigator chose a route through the landmark.

| Map | Security | Visit share | Always visit | Always bypass | Free choice |
| --- | ---: | ---: | ---: | ---: | ---: |
| Underway | 1 | 33.1% | 85.51% | 85.72% | 86.18% |
| Beanstalk | 1 | 69.4% | 87.18% | 83.36% | 87.38% |
| Floodplain | 1 | 36.8% | 84.41% | 85.40% | 87.83% |
| Underway | 4 | 33.1% | 51.99% | 52.25% | 53.00% |
| Beanstalk | 4 | 69.5% | 53.94% | 49.62% | 55.36% |
| Floodplain | 4 | 36.9% | 46.33% | 48.97% | 55.78% |

At IV the Floodplain gained 9.45 points over always visiting Sluice and 6.81 over bypassing it. The Beanstalk gained 5.74 over always using the local lift. The 1.42-point gain over always taking Skyhook was too small to distinguish from chance. The same caveat applies to both Underway entrance comparisons. The evidence for **using the report at a fork** is stronger than the evidence for always keeping a landmark optional.

## What the navigator sees

The original job, loot and system values come from the [earlier public-offer study](heist-river.md). The three new jobs use simple starting values of 0 for Switchyard and −80 each for Skyhook and Sluice in their respective rows. The benchmark ranks legal routes using those values before seeing the Corp. It plays every shared prefix just once.

1. If raid one earned the ice report, route to the matching final site. Otherwise prefer a route that avoids strengthening the reported type, then use offer order.
2. Without the early report, keep a choice of final sites when the flexible route is within 400 offer-score units. Commit to the middle job, play it, and use any earned report only for destinations still reachable from there.
3. Apply the same lead, sideboard, equipment and in-game policies in all comparisons. The pilot sees the projected board and learns about the finale from real breaches. A hypothetical future win never informs a move.

## Design trials

The first two unrestricted sweeps covered 446 and 904 non-river deals at IV, playing every legal continuation until Headquarters or an earlier flatline. Switchyard needed all three centrals and Skyhook needed two R&D breaches around an HQ run. The pilot now recognizes the required targets and plans for the second trip. Adding an inner guard on Sluice’s prize server left the single-guard cargo office as a quick line. In the two development samples, Sluice completion was 96.5% and 96.4%, while theft fell from 62.9% to 38.0%. Those samples used different seeds and included pilot changes.

On the paired `circuit-adv` deals, adding an inner guard at Switchyard reduced the always-visit result from 54.5% to 50.8% across 796 starts. At Skyhook the same change alone left little reason to give up the transfer. On 743 Beanstalk starts, zero, three and five local freight credits gave adaptive win rates of 51.0%, 54.0% and 52.0% with the same route policy. We kept three, matching the existing safe-exit payout. These were tuning deals and the size of the bonus effect is uncertain.

The first Underway layout let both lines split after Switchyard. In the initial all-map sweep (`aerial-check`) its navigator made all 732 route adjustments on the last leg at IV. We compared that version with through trains on 1,151 more Underway starts (`transfer-check`). Overall clears were 55.43% and 55.17%. With through trains, 130 navigators changed the second job. On those deals the adaptive choice won 47 otherwise lost heists and lost 14 otherwise won. The other 69 results matched. We kept through trains so the entrance determines **when** the player chooses a line. On the fresh `terminus` deals used in the tables above, 265 of the 2,381 Underway starts at IV changed their middle job, with 96 wins unique to the adaptive route and 31 unique to the original route.

## Early collections

We repeated heists 3, 4 and 5 with Swift, Docklands Pass, the corresponding two-signature sideboard pool and Security I. Each district used 216 seeds, 18 per Runner and Corp pairing. The same entry and middle results carry into every continuation. An early flatline counts against each route it closes. Route results are correlated. Landmark visits below count each distinct prefix once.

| First visit | Landmark visits | Job completed | Prize secured | Average turns | All legal routes | Whole-heist wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Underway | 216 | 89.8% | 38.0% | 2.54 | 1,296 | 80.6% |
| Beanstalk | 430 | 92.8% | 41.6% | 2.83 | 1,296 | 80.9% |
| Floodplain | 834 | 98.1% | 44.5% | 1.82 | 1,728 | 78.0% |

## Decision walkthroughs

I chose routes from visible offers and reports on three Security IV deals. The match pilot played the cards and chose equipment. I compared branches on the same seeds and replayed the Underway example after changing its last junction.

- **Underway, `last-tram/1`**. Switchyard lost to NBN but revealed code gates. Neither line weakened gates. I wanted Bankhar from Exchange and the untimed route to Test lab. That line won the finale in turn 8. Replaying the through line via Relay and Warehouse lost in turn 14.
- **Beanstalk, `last-tram/0`**. Vault paid out without an ice report. I took Skyhook to keep both exits open and found a barrier-heavy rush deck. Neither exit cut barriers. I took the Audit to keep Express away from the Corp and lost at Headquarters in turn 11. Taking Exchange instead won on turn 4 despite leaving Express behind.
- **Floodplain, `last-tram/4`**. Test lab revealed code gates. I took Exchange to keep the Evidence room feed connected and isolate the Vault. Evidence room weakened gates and won on turn 9. Taking Sluice from the same position strengthened gates and lost on turn 10.

## Reproduction

From the game directory, run each tier in six batches. The batch boundaries determine the shuffled control. Each JSON line records the district, earned report timing, route changes and wins for every policy.

```sh
for tier in 1 4; do
  for start in 0 1600 3200 4800 6400 8000; do
    ./with-bun bun heist/routeBench.ts terminus 1600 "$tier" "$start"
  done > "/tmp/terminus-$tier.jsonl"
done
```
