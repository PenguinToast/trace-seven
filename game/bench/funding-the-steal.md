# Should I spend four credits for one card?

One payable, game-winning agenda among forty unseen cards. A single fresh access gives you 2.5% to win now. On the other 97.5% of runs, what could those four credits have bought?

Across 91 decisions we played both choices to the end. Paying for a costly blind single produced **12 more immediate steals and nine fewer match wins**. The updated Runner budgets for the miss. It steals more often through layered ice, but also leaves more remote scores uncontested. See the [fresh match results](#does-it-win-more-games).

## What the thirty interceptions tell us

Start from the Corp's last score in 125 games it won on points. Trace that exact card backward. In 30 games there was a moment when a central run could have stolen it. This count tells us nothing about how often a plausible run would miss. And the Corp could still win with a different agenda.

We tried anyway. A policy bonus for earlier central attacks took 15 more agendas from HQ and R&D on development deals. It also took eleven fewer from remotes and won two fewer games. We dropped the bonus.

## What happens when we count the misses?

We specified a new rule before reading outcomes. Choose the first affordable basic run through rezzed ice that the Runner expects to cost at least three net credits and yield one blind HQ or R&D access, with an empty root. Of all 290 development deals, 91 qualified, including 44 prior Runner wins.

Change just this decision. Let the same development Runner used in the interception study play out both games.

| Across 91 decisions | Pay now | Pilot's best alternative |
| --- | ---: | ---: |
| Immediate steals, any server | 19 | 7 |
| Average immediate bank change | −4.65 | −0.38 |
| Games where Corp scored within two turns | 29 | 29 |
| Runner wins | 35 | 44 |

Paying won nine games that declining would have lost. It lost eighteen that declining would have won, **even stealing an agenda in three of them**. Five alternatives immediately attacked that server a different way and seventeen ran it later that turn.

The paired win difference for paying was −9.9 percentage points (95% interval −21.2 to +1.4). That's too uncertain to prescribe a spending cutoff. And these runs couldn't [force an ice rez to make a second run cheaper](../tests/ai/rezPressure.test.ts). For reproduction, see BLIND.md in the companion data archive's blind-study.zip.

### The access that cost the Runner its second run

Turn seven, eight credits. The Runner had seen Global Food Initiative in a four-card HQ. R&D was blind. We tried both openings.

- **R&D first.** Stole the exact Nisei that originally ended the game. Tried Dirty Laundry on HQ. With four credits spent on R&D and two on the event, it couldn't pay Tollbooth's three-credit toll. Even after stealing Global Food Initiative later, lost 8–4.
- **Dirty Laundry on HQ first.** Missed, but the Corp paid eight credits to rez Tollbooth. Runner ended the turn on eight credits. Also lost.

Keeping both players' information and decisions identical up to this point, we varied the untouched R&D order and future randomness across 64 more pairs. HQ first yielded 20 immediate steals, R&D first eight. Eventual wins were seven and ten. We can't resolve which opening wins more often here. We chose this position because the original R&D hit looked compelling. See orderStudy.zip for the replays.

## What changed in the planner?

**It counts the blanks.** The old endgame bonus used the fraction of *agendas* that could win. When any agenda wins, that can value a one-in-forty single like a sure thing. Now, for each possible ice layout, the planner asks which *cards the breach could turn over* would win with the grip, clicks and money left on arrival. A stopped run counts as zero.

Three fresh accesses give 7.5% to find that one prize. Repeatedly hitting a known blank gives 0%. Arriving one credit short of the steal fee also gives 0%. If racing an imminent remote score, you need a *different* agenda on the central. The [probability tests](../tests/ai/closing.test.ts) cover these distinctions.

Hard Skirmish supplies registered counts. The Runner combines these with its own observations. In a [decision test](../tests/ai/contest.test.ts) it declines a four-credit HQ run. Publicly account for nine more non-agendas and it takes the run. In the R&D probability test, secretly reversing the deck leaves the grade unchanged.

**It carries resources through the whole play.** A fetched breaker can handle inner ice. Spending a click instead of money can preserve a steal fee. A draw that pays for itself can make the run possible. The [route estimator](../ai/runner/runs.ts), [steal budget](../ai/runner/targets.ts) and [access odds](../ai/runner/closing.ts) compose those effects.

For instance, against Replicating Perfection, banking twice improved the old Runner's grade for a contest without improving its 4.08% estimated chance of getting in ready to steal. It even spent the clicks needed to break Eli. Change one decision on turn five, after satisfying the central prerequisite, to run the remote with zero credits. It can click through Eli, take Pup's damage and steal Nisei. The original pilot resumed from there wins with eight points (`strategy-dev-reboot-precon-19-reboot-anarch-0`).

### Can it tell which accesses will hit?

Summing updated pre-run odds across the 91 decisions predicts 3.4 immediate wins. We saw four. For any payable steal, it predicts 19.9 and we saw 19.

That agreement in total hides a limitation. Of the 46 runs with the lowest estimated chances of a payable steal, nine paid off. Of the 45 highest, ten did. Mean squared probability error was 0.168. Using each deck's starting agenda fraction gives 0.164 (lower is better). This sample gives us little confidence in picking the lucky access.

## Does it win more games?

Keep the Corp and engine at `e62020ca5`. Match decks and opening shuffle and change only the Hard Runner, from that commit to `825164f3e`. Freeze that choice before opening either confirmation set.

| Test | Matched deals | Runner wins before → after | Percentage-point change (95% interval) |
| --- | ---: | ---: | ---: |
| Reboot, six fresh shuffles per matchup | 1,740 | 718 → 763 | +2.59 (+0.80 to +4.39) |
| Reboot confirmation, three more shuffles | 870 | 371 → 374 | +0.34 (−2.18 to +2.87) |
| Reboot against a Corp that varies ice placement | 580 | 277 → 276 | −0.17 (−3.55 to +3.20) |
| Held-out NetrunnerDB archetypes | 1,557 | 679 → 686 | +0.45 (−1.18 to +2.08) |
| Confirmation on different NetrunnerDB lists | 1,200 | 542 → 550 | +0.67 (−1.46 to +2.80) |

On the first Reboot panel the Runner made **126 fewer attacks through two or more ice and took 76 more agendas through them**. On confirmation it again got more steals in fewer attempts. Yet in that same test the Corp scored 44 more agendas from remotes without a preceding Runner attack. Against the alternate Corp, 50 more went uncontested. We didn't measure whether those agendas were reachable. Adam’s win count was unchanged across all three Reboot panels combined.

Of 33 NetrunnerDB Runner strategy groups, 12 gained wins, 14 lost and seven tied. We also saw opposing results on confirmation. For instance, wins rose from 137 to 149 of 300 when both decks had cards from our [list of scoring interactions](nrdbIce.py). Wins fell from 140 to 129 of 300 when only the Corp did. We have yet to demonstrate a general win-rate gain on unfamiliar decks.

**Isolate the odds change.** Keep every other planning improvement. Restoring the old central endgame estimate cost 15 wins in the first Reboot panel (+0.86 percentage points for the new odds, 95% interval −0.48 to +2.22). Of the first differing choices in each deal, 27 declined a costly single the old odds favored and six did the reverse. Those 33 accounted for just two net wins. We can't attribute the overall gain of 45 wins to being more selective about singles.

## Where the planner still gets it wrong

- It assumes unlocated cards are uniformly distributed after accounting for a likely agenda in a remote. The Corp's private decisions can bias what it keeps in HQ. The model also samples only a few hidden ice layouts. For the endgame bonus it counts free extra accesses and models a single winning steal.
- It can independently reward stopping a next-turn score and taking a card worth enough points to end the game for the Corp. A variant that removed the second bonus and used the Corp scoring forecast to decide when to wait for a wider breach gained seven wins and lost twelve in 290 development deals.
- **It sometimes saves for a turn it won't get.** In a last-click test the Runner recognizes a certain winning Corp score next turn. It still draws when spending its last four credits on HQ would give it a 1-in-11 shot.

An experimental search takes that long shot. It can also find a certain defense by combining income, a scoring tax and a run on an empty server. Enabling this search changed decisions in seven of 290 development matches and cost about 21% more Runner decision CPU. No winners changed. Five choices involved Archives, where the search treated cards the Corp *chose to discard* as random draws. We kept the experiment in the research supplement and left it out of the game.

## Reproduce the paired wins

Prepare the panels from the archived NetrunnerDB download as in [the layered-ice benchmark](layered-runs.md). These lists were held out from planner tuning. The earlier tour smoke-tested the engine with the full archive. Keep the deck-size and breaker/ice minimums and the one-year publication window. Exclude earlier panels, fixtures, Kit, Adam and any lists sharing at least 80% of the mean deck size in copies, even across identities. Apply the same overlap rule within and between the new panels.

From the game directory accompanying this report, select the new panels in order.

```sh
set -- /tmp/tour/pool /tmp/effects /tmp/pressure /tmp/repeat \
  /tmp/ice.jsonl /tmp/confirmation.jsonl /tmp/window-main.jsonl /tmp/window-adam.jsonl /tmp/layers.jsonl
python3 -B bench/nrdbIce.py "$@" > /tmp/strategy.jsonl
python3 -B bench/nrdbIce.py "$@" /tmp/strategy.jsonl > /tmp/next.jsonl
```

| Panel | SHA-256 |
| --- | --- |
| strategy (3,114 lists selected by archetype) | `3fac4b4d5cd26d0ac93a6dc4b6214f93d94813c68703268c4d1c4ebd2306eacf` |
| next (2,400 lists selected by scoring interactions) | `7b190f4e2d64c029333bda858de8c697bc41091bfae0230c699093e6b376256e` |

Set B and R to absolute paths to game/ai.ts at `e62020ca5` and `825164f3e` respectively. Play both arms from B's game directory to keep the engine fixed.

```sh
runRunnerPanels() {
  export CORP_PILOT="$B" RUNNER_PILOT="$1"
  for panel in strategy next
  do
    ./with-bun bun --smol bench/nrdbTour.ts play "/tmp/$panel.jsonl" > "/tmp/$panel-$2.jsonl"
  done
  for panel in held next
  do
    rounds=6
    if [ "$panel" = next ]; then rounds=3; fi
    REBOOT=1 ./with-bun bun --smol bench/historicalSkirmish.ts "$rounds" "strategy-$panel" > "/tmp/reboot-$panel-$2.txt"
    REBOOT=1 DECKS=bench/rebootExpansion.json ./with-bun bun --smol bench/historicalSkirmish.ts "$rounds" "strategy-$panel" >> "/tmp/reboot-$panel-$2.txt"
  done
}
runRunnerPanels "$B" old
runRunnerPanels "$R" new
```

Join on seed, include every game and use the paired score interval (`paired_interval` in [nrdbHoldout.py](nrdbHoldout.py)). Treat comparisons by deck or identity as exploratory. These matches don't estimate performance against humans. The companion data archive (`Strategy-data.zip`) includes individual outcomes, replayable decision forks and scripts for the modified Corp and other experimental comparisons.
