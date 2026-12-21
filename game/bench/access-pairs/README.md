# Can the Runner afford both accesses?

This report records the first implementation at `6bf3ee631`. The [follow-up](../access-exits/README.md) explains a bias these tests exposed and evaluates the revised policy on a second sample.

The previous search often found a second server worth running. Jacking out left a definite budget for that run. Finishing the access in front of it could leave several different budgets, so the search often stopped there. That made leaving look like the only way to reach the better server.

**The first implementation found more ways to take both accesses. We measured no increase in wins.** In 62 fresh positions where the previous Runner planned to jack out for a different server, the update accessed cards at both in 19 cases. It still stole 27 agendas at its second targets, matching the previous Runner. Disabling the new branches through uncertain reveals reduced the paired accesses to 11.

Across the primary match sample the weighted win rate changed from 44.62% to 44.26% (95% interval for the change −1.78 to +1.00 percentage points). The Runner also **introduced** new jack-outs. That prompted the follow-up study.

On one secondary deal both policies stalled in the same run. We kept those results and [repaired the loop separately](../access-exits/deployed.md).

## What changed in Hard Skirmish

The [shared planner](../../AI.md#planning-several-runs-this-turn) can now compare the whole turn for each exit. After committing to success, it can use what it learns to decide where to run next. A forced trash can price it out of a steal. Removing a tax can make the next run affordable. An early win ends the line.

We found a second problem while testing. On game point, even a poor chance to win looks valuable compared with conceding. That comparison inflated the score of a blind central run even when the ordinary pilot wanted to pursue a stronger attack. The search now compares both proposed openings on the same scale and accounts for an agenda the Corp could score if left alone.

## Revisiting the two Adam losses

| What the Runner knew at the decision | What changed on the original deal |
| --- | --- |
| [One unseen discard in Archives](iris.md). All 18 possible titles still left enough to cross three ice and take the remote agenda. | Adam finishes Archives, then takes the agenda. Knowing the discard changes where he runs next turn. |
| [An unprotected remote with an unknown card](detour.md). Adam could survive checking it. His alternative was an asset that cost five to trash, with only four credits available. | Adam checks the remote. Correcting the price was enough to drop the detour. |

Both replays became wins. These decisions can be justified from Adam's seat. The later cards he happened to access are specific to those shuffles.

### Does the saved game actually make these choices?

We also ran the two deals against the current Corp through the server's [bot turn](../../server/botTurn.ts). Iris initially stopped on the fourth move with “This recording is incomplete.” The Corp hosted an asset on an upgrade. The recorder tried to save the host as a server name. We fixed this separately. It affects the saved move and its caption. Neither the rules nor the evaluated policy changed.

The [check](live.mjs) plays the current Corp's moves into a real match store with a disposable PostgreSQL schema. Before every Runner movement decision it creates a fresh store to exercise recovery. All 350 menus and all 192 Runner choices matched the offline games, including after 32 reloads. The scores were 8–2 against Iris and 7–1 against Near-Earth Hub. Both the current reader and the reader at `970b84768` opened each game from all three perspectives. The Runner replay kept every Corp decision private.

To repeat this check from `game/`, set `STOCK` to the earlier game directory and run

```sh
PREVIOUS_GAME="$STOCK" ./with-bun ./postgres run node --experimental-strip-types --test bench/access-pairs/live.mjs
```

## Testing beyond the examples

- [Whole matches](matches.md) measure changes in wins on fresh pairs against a fixed Corp.
- [Movement decisions](forks.md) hold the game identical up to a proposed jack-out. A control switches off just the new branches through uncertain reveals.
- [The whole-game control](ablation.md) and the [first fresh Adam gain and loss](fresh-adam.md) examine what caused the results.
- [Examples from those decisions](examples.md) reconstruct what was known and what the Runner could pay.
- [Constructed positions](challenges.md) test which attacks are possible, including cases where jacking out wins. These positions and the [older replay sample](development.md) informed development.
- [Both seats updated](deployed.md) and [local build checks](service.md) compare the deployed game with the experimental conditions.

Chance estimates still depend on assumptions about what the Corp installed. The search can miss a line through unpriced ice or effects, a large set of hidden outcomes, or choices of access order. It makes fresh decisions when the actual card, payment or legal offer becomes known.
