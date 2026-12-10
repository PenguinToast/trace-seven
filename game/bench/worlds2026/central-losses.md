# Where the Hard Corp keeps agendas

## What the replays showed

The [December 9 sample](steal-risks.md) included 56 fixed Hard Corp games across 33 deck pairings. Of 40 losses, 17 ended on HQ and 17 on R&D. At the final Corp action menu with clicks remaining, 13 of the 17 HQ hands held multiple agendas. The winning central already had at least two ice in 24 of the 34 games.

We restored the original offers and reproduced all 5,129 recorded Corp decisions with the original pilot. Relative to the subsequent `bd6ac90f` pilot, the new policy chooses differently at 26 menus in 14 games, including 12 central losses. Repeated opportunities in the same game are dependent.

At those last menus the full-turn estimate found a possible winning steal on the eventual target in all 34 losses. A single ordinary breach, even assuming entry, missed four. The average reachable window in the losing pile was 2.92 cards in HQ and 2.24 in R&D. These estimates include cards the Runner could inspect and choose among. They describe a sample selected for losses and do not measure forecast accuracy or how often a save was possible.

## Decisions that changed

* With two winning agendas in four HQ cards, the Corp spent its last click taking mining income. An early revision added N-Pot to Ansel. Replaying the human’s R&D and HQ runs showed that nine credits paid for N-Pot and two clicks got through Ansel. Separating credits from clicks led the Corp to install and rez Palisade, stopping that HQ run.
* In two losses, Let Them Dream searched HQ when it contained no agendas. The Corp now searched R&D and put an agenda on the bottom. We repeated 17 and 12 recorded actions respectively before the changed cards forced a different choice. Neither winning steal occurred that turn. The search also shuffles R&D, so the order change contributed.
* An early rule offered contestable scores with clicks still available. Isolated on 1,188 development deals, it recovered 24 wins and lost 27. The revised rule reserves those clicks for better defenses or income and offers an unadvanced agenda on the last click when the Runner cannot win by stealing it and the Corp can fund the next turn’s score.

Continuing from the first changed menu with the old Hard Runner in place of the human was less encouraging. The previous Corp won 8 of 14, the new Corp 5 of 14. Two losses became wins and five wins became losses. These continuations restore the Corp’s observations and start the substitute Runner with empty memory. Preventing the next steal can still leave the Corp losing later.

## Fresh matched deals

Both pilots received their seat view and starting lists. Each pair used the same engine, seed and private decision sampling rule. The Runner and reference Corp were frozen at `bd6ac90f`. We replayed with the revised Corp when its first decision differed. We counted a central loss only when the winning steal came from that pile.

| Deals | Corp wins before → after | HQ losses | R&D losses | Remote losses | First score by turn 5 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1,584 on replay pairings | 876 → 888 | 241 → 242 | 330 → 314 | 94 → 102 | 858 → 869 |
| 5,046 on presets and Worlds lists | 2,566 → 2,608 | 923 → 902 | 1,042 → 1,010 | 348 → 339 | 2,317 → 2,333 |
| 6,630 combined | 3,442 → 3,496 | 1,164 → 1,144 | 1,372 → 1,324 | 442 → 441 | 3,175 → 3,202 |

The Corp recovered 239 wins and lost 185. Its win rate rose from 51.92% to 52.73%. An approximate 95% interval based on paired deal differences is +0.21 to +1.42 percentage points for this opponent and sample. The increase includes 43 more wins on points and 11 more by flatline. Archives losses rose by ten and exhaustion losses by five.

At the start of the Runner’s turn, HQ held at least two agendas making up at least half the hand 29.54% of the time before and 29.07% afterward. We counted the first explicit score action for the turn-five measure. In games where the first policy difference was a Let Them Dream search or destination, the Corp gained 31 net wins. For last-click central ice it gained 14. Later decisions also change, so these counts do not isolate the effects of individual rules.

The replay comparison used 48 fresh deals per distinct pairing with seeds `central-replays/i/j`. For the public set, combine `library` and `worlds2026().decks`, deduplicate by identity and sorted counts, and take every third pairing from zero in the Corp-major product of 86 Corp and 88 Runner lists. Use `central-transfer/i/j` with i from 0 to 1, the original zero-based pair index j and no policy salt. This includes cross-format practice games. No recordings or private decklists are included.

After refining Overclock funding and click breaks, we reran every pairing containing the affected cards and checked that the baseline results were identical. The final counts use the latest result for each seed. The two samples share card pools and the comparison is against a single fixed bot. It does not establish a win rate against people.

## Limits

The two central estimates each spend the full turn. They cannot be added. The forecast considers one additional card from the grip and uses the public rig to estimate the cost of the route. It can miss combinations, draws, attacks split across servers and cards uncovered by trashing or stealing. Repeated break costs, cumulative steal fees and multiple Cataloguer picks are approximations. The [pilot documentation](../../AI.md#choosing-where-to-keep-agendas) describes how the estimates affect play.
