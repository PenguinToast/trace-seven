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

## Balance at the highest difficulty

Each cell shows Corp wins as a percentage of 1,000 full Architect vs Architect games. Subtract from 100% for Runner wins. The release evaluation used new deals after tuning. No matchup bonuses or scripted openings apply.

| Corp | Anarch | Criminal | Shaper |
| --- | ---: | ---: | ---: |
| Haas-Bioroid | 50.3% | 50.4% | 56.1% |
| Jinteki | 44.7% | 48.2% | 48.7% |
| NBN | 55.1% | 53.5% | 59.3% |
| Weyland | 53.1% | 58.2% | 54.5% |

Corp won 6,321 of 12,000 games (52.7%). The Runner won 5,679. Of the 12,000 games, 11,538 ended on points, 454 by flatline and 8 by R&D exhaustion. All finished without hitting the decision limit. See [the counts by pairing](bench/sparring.csv).

At 1,000 games per pairing, sampling uncertainty near 50% is about ±3 percentage points for a single 95% interval. Policy errors are a separate source of uncertainty. **These are AI results.** Tournament players may sequence turns, bluff, adapt to a known list or exploit a weakness differently. Prioritize NBN against Shaper and Weyland against Criminal in human testing. Swap seats between games and record the winner and cause. Anonymized human results have not been collected.

## AI comparisons

For a separate comparison, each policy pairing played the same 120 deals per faction matchup. The baseline was the Architect policy at `9d9ec20`. Both policies received only the deciding seat’s view, with the same current rules and decklists.

| Corp policy | Runner policy | Corp wins | Runner wins | Runner flatlines |
| --- | --- | ---: | ---: | ---: |
| Baseline | Baseline | 708 | 732 | 106 |
| Revised | Baseline | 777 | 663 | 138 |
| Baseline | Revised | 683 | 757 | 54 |
| Revised | Revised | 730 | 710 | 48 |

The revised Corp reinforces vulnerable central servers and preserves its hand when Anoetic Void has little to protect. The Runner weighs both picks of an ice swap, reserves enough cards to survive ice and possible ambushes, and can risk a bluff at match point when the stack is empty. Against the revised Jinteki, flatlines fell from 93 to 5 in 360 games when switching only the Runner policy.

The [difficulty comparison](bench/sparring-levels.txt) uses the same 48 deals per matchup across nine difficulty pairings. The decks were tuned for the highest level. Lower levels can favor one side more strongly.

## Reproduce the measurements

Run from `game/`. No server, database, user data or network is needed. Set `CORP=spar-hb` or `RUNNER=spar-criminal` to narrow the run. Deck entry order affects the seeded shuffles.

```sh
SPARRING=hard node --experimental-strip-types selfplay.ts 1000 spar-release-01
SPARRING=all node --experimental-strip-types selfplay.ts 48 spar-levels-01
```

For a paired comparison, point `BASELINE` at the baseline checkout's `game/ai.ts`.

```sh
SPARRING=hard LEVEL=hard BASELINE=/path/to/baseline/game/ai.ts node --experimental-strip-types policyEval.ts 120 spar-policy-v1
```

See [the Corp lists](data/sparringCorp.json), [the Runner lists](data/sparringRunner.json) and [format maintenance](FORMATS.md) when adding a set or updating a ban list.
