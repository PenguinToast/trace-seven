# Faction sparring

After the teaching games, open **Skirmish → Faction sparring**. Pick a faction on each side and use **Guide & decklist** to inspect the cards and plan your opening. Switch seats to try the same matchup from the other side. In multiplayer, choose Core Sets, Startup or Standard and select a faction deck. The workshop can export a list or save your own version.

All seven decks use System Gateway and Elevation and meet both [competitive ban lists](FORMATS.md). They play to seven agenda points, with normal flatline and R&D exhaustion rules. Each Runner has 40 cards, each Corp 44 cards and 18 agenda points. These are original teaching lists for the seven main factions. The neutral identities with singleton deck rules are outside this set.

## What to practice

| Faction | Deck | Try this |
| --- | --- | --- |
| Anarch | Wrecking Crew · Loup | Trash the top card of R&D with Gourmand. With a fresh card on top, a second run might find an agenda. Save duplicates to pay for Carnivore. |
| Criminal | Duty Free · Zahya | Stack Docklands Pass with Jailbreak on your first HQ breach. Use Red Team on an open central to fund a second run. Claim Zahya’s payout on the run with the most accesses. |
| Shaper | Sleight of Hand · Tāo | Build a full rig and shift costly ice away from R&D. Start the run from Conduit for extra accesses. Cash out Fermenter before the Corp purges your virus counters. |
| Haas-Bioroid | Overtime · Precision Design | Tax clicks with bioroids and Manegarm Skunkworks. With 7 credits and a fresh turn, use Nanomanagement to install, advance and score Project Ingatan. Recover Nanomanagement with your identity. |
| Jinteki | False Bloom · Restoring Humanity | Make Urtica Cipher and an agenda look alike. Spend cards from HQ on Anoetic Void to stop a run, then collect income for a facedown card in Archives. |
| NBN | On the Record · Reality Plus | A tag buys money or cards even if the Runner clears it. After a successful run, Public Trail and Retribution can take a breaker out of play on your turn. |
| Weyland | High Rise · Built to Last | Use your first advancement on a fresh card to fund the next one. Grow a Pharos to secure the remote or score Greenmail directly from HQ. |

For a first pairing, try Zahya against Precision Design. You can see why protecting HQ matters even when the Corp has built a scoring remote. To practice reading a bluff, try Loup against Restoring Humanity. Check how many cards will remain in your grip **after** the ice. Net damage equal to your grip empties it. One more card of damage flatlines you.

## What changed when the Runner played better?

We replayed 1,500 fresh deals for each of 12 matchups with the same Architect Corp, rules, initial shuffles and decks from `652cc44`. Only the Runner policy changed. Later draws and random effects can diverge as the players make different decisions. Both bots see only their own seat's view.

| Corp win rate | Original Runner | Better defense and Conduit play | Plus better spending | Runner gain in percentage points, 95% interval |
| --- | ---: | ---: | ---: | ---: |
| NBN vs Shaper | 57.8% | 53.4% | 48.4% | +9.4 [+6.4, +12.4] |
| Weyland vs Criminal | 56.7% | 54.5% | 45.0% | +11.7 [+8.7, +14.7] |

The old Runner left tags on the table with clicks and credits to spare. Now it clears tags before routine setup unless its deck benefits from them. It also presses cheap Conduit runs to reach fresh cards before a purge. Against Weyland, the Runner keeps four cards or eight credits when possible after a successful run at threat 4. It can decline the Manegarm toll when the upgrade is alone and out of reach. It infers Measured Response from the Corp faction or a public copy in Archives, so it can be cautious against a deck that lacks the card.

Better defense alone left both Corps ahead. The largest gain for Criminal came when the Runner started valuing credits lost to ice more highly and using Red Team or Clean Getaway on open Archives to rebuild its bank. The middle column omits this Archives incentive and uses the original 0.26 weight per credit spent on a run. NBN flatlines fell from 137 to 57 and Weyland flatlines from 81 to 25. Corp wins on points also fell, by 61 and 120 games respectively.

Across all factions, Corp wins fell from 9,455 to 8,380 of 18,000 (52.5% to 46.6%). On 1,320 paired deals across 11 other teaching and constructed matchups, Runner wins rose from 599 to 731. Replaying the two original 1,000-deal samples below gave 48.2% NBN and 48.4% Weyland. These older deals helped identify mistakes and are excluded from the fresh comparison.

The [paired counts](bench/runner-response.csv) include games that switched winners in each direction. Each interval uses the mean paired change in Runner wins (−1, 0 or +1 per deal) ± 1.96 standard errors. A single faction win rate near 50% in 1,500 games has about ±2.5 points of sampling uncertainty. Neither interval measures policy errors or human skill. There is no evidence here to strengthen Shaper or weaken either Corp.

### Reproduce the policy comparison

Run from `game/` with the **original** decklists. Set `BASELINE` to the absolute path to `game/ai.ts` at `652cc44`. For a replay, set `TRACE` to a deal such as `runner-response-01-spar-nbn-spar-shaper-0`. The ordered outcomes record C for Corp points, F for flatline, R for Runner points and E for R&D exhaustion. Pair the outcomes by prefix, matchup and index.

```sh
export BASELINE=/path/to/652cc44/game/ai.ts
SPARRING=hard LEVEL=hard MODES="bb bn" OUTCOMES=1 node --experimental-strip-types policyEval.ts 1500 runner-response-01
LEVEL=hard MODES="bb bn" node --experimental-strip-types policyEval.ts 120 response-transfer-01
```

## Initial sparring evaluation at `652cc44`

Each cell shows Corp wins as a percentage of 1,000 full Architect vs Architect games. Subtract from 100% for Runner wins. The release evaluation used new deals after tuning. No matchup bonuses or scripted openings apply.

| Corp | Anarch | Criminal | Shaper |
| --- | ---: | ---: | ---: |
| Haas-Bioroid | 50.3% | 50.4% | 56.1% |
| Jinteki | 44.7% | 48.2% | 48.7% |
| NBN | 55.1% | 53.5% | 59.3% |
| Weyland | 53.1% | 58.2% | 54.5% |

Corp won 6,321 of 12,000 games (52.7%). The Runner won 5,679. Of the 12,000 games, 11,538 ended on points, 454 by flatline and 8 by R&D exhaustion. All finished without hitting the decision limit. See [the counts by pairing](bench/sparring.csv).

At 1,000 games per pairing, sampling uncertainty near 50% is about ±3 percentage points for a single 95% interval. Policy errors are a separate source of uncertainty. **These are AI results.** Tournament players may sequence turns, bluff, adapt to a known list or exploit a weakness differently. Prioritize NBN against Shaper and Weyland against Criminal in human testing. Swap seats between games and record the winner and cause. Anonymized human results have not been collected.

### Initial AI comparisons

For a separate comparison, each policy pairing played the same 120 deals per faction matchup. The baseline was the Architect policy at `9d9ec20`. Both policies received only the deciding seat’s view, with the same current rules and decklists.

| Corp policy | Runner policy | Corp wins | Runner wins | Runner flatlines |
| --- | --- | ---: | ---: | ---: |
| Baseline | Baseline | 708 | 732 | 106 |
| Revised | Baseline | 777 | 663 | 138 |
| Baseline | Revised | 683 | 757 | 54 |
| Revised | Revised | 730 | 710 | 48 |

The revised Corp reinforces vulnerable central servers and preserves its hand when Anoetic Void has little to protect. The Runner weighs both picks of an ice swap, reserves enough cards to survive ice and possible ambushes, and can risk a bluff at match point when the stack is empty. Against the revised Jinteki, flatlines fell from 93 to 5 in 360 games when switching only the Runner policy.

The [difficulty comparison](bench/sparring-levels.txt) uses the same 48 deals per matchup across nine difficulty pairings. The decks were tuned for the highest level. Lower levels can favor one side more strongly.

### Reproduce the initial measurements

Run from `game/` at `652cc44`. No server, database, user data or network is needed. Set `CORP=spar-hb` or `RUNNER=spar-criminal` to narrow the run. Card IDs are sorted before the shuffle.

```sh
SPARRING=hard node --experimental-strip-types selfplay.ts 1000 spar-release-01
SPARRING=all node --experimental-strip-types selfplay.ts 48 spar-levels-01
```

For a paired comparison, point `BASELINE` at the baseline checkout's `game/ai.ts`.

```sh
SPARRING=hard LEVEL=hard BASELINE=/path/to/baseline/game/ai.ts node --experimental-strip-types policyEval.ts 120 spar-policy-v1
```

See [the Corp lists](data/sparringCorp.json), [the Runner lists](data/sparringRunner.json) and [format maintenance](FORMATS.md) when adding a set or updating a ban list.
