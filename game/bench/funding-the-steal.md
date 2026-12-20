# Should I spend four credits for one card?

With both players one point from winning, “any agenda ends the game” sounds like a good reason to run. Suppose the list contains one payable agenda among forty unseen cards. Through rezzed ice, one fresh access has a 2.5% chance of ending the game. On a miss, those four credits may have been the Runner's only way to contest the next remote.

Whether to pay depends on what else those credits can buy and whether the Runner will get another turn.

## What the Runner knows

Hard Skirmish supplies registered card counts. The Runner remembers what it saw and where, including when a draw or shuffle invalidates that knowledge. The forecast never reads a hidden card or its position. Swapping the top and bottom of R&D leaves the decision unchanged.

The old Runner gave a central run a bonus for the fraction of remaining *agendas* that could end the game. At match point that fraction could be 100%, however few agendas remained. It also used that fraction to discount the cost of the run, on the grounds that a player who wins needn't rebuild their bank.

Now, in each possible ice layout, the planner asks how many of the *cards this breach could turn over* would win with the grip, clicks and money left on arrival. It averages over layouts, counting a run stopped by the Corp as zero. Three fresh accesses have a 7.5% chance of finding that prize. Three runs at an unchanged, known blank on top of R&D find it 0% of the time. Arriving one credit short of the steal fee also gives 0%.

The policy compares that value with other legal actions. If a remote is ready to win next turn and all affordable contests fail, a small chance now may be the best available play. That race has to find a *different* agenda. It can't include the card about to be scored in its count of possible hits.

[The probability tests](../tests/ai/closing.test.ts) cover those numbers, partially known HQ and unaffordable steals. [A decision test](../tests/ai/contest.test.ts) holds the agenda in HQ throughout. The Runner saves its last four credits even with the Corp close to winning. When nine non-agendas are publicly accounted for, it pays the same four credits to attack.

## Where the four credits went

We found the same mistake on remotes. Taking a credit could raise the grade for “can pay to steal” even when the outer ice could still stop the run. In one Replicating Perfection game, banking twice raised that grade without changing the 4.08% forecast for getting through ready to steal. It also used the clicks needed to break Eli.

Change just the next click after the Archives prerequisite on turn five (seed `strategy-dev-reboot-precon-19-reboot-anarch-0`). Running the remote at zero credits leaves time to click through Eli, take Pup's damage and steal Nisei. The original pilot, resumed from there, wins with eight points. On the original line the Runner later *did* access Fetal AI on R&D but had spent the steal money breaking Eli. This replay identifies a consequential choice. Other decisions in a full game with the updated pilot can still lose the matchup.

Both problems require tracking what remains after each action. A one-use installer can fetch a permanent breaker for the inner ice. A click spent breaking a subroutine can keep two credits available to steal. Spending on a first run to see or order R&D can leave too little for a second trip. Drawing can fund the run if the draw itself earns the needed credit. The [route estimator](../ai/runner/runs.ts), [steal budget](../ai/runner/targets.ts) and [access odds](../ai/runner/closing.ts) price those effects together.

## What the thirty interceptions tell us

On 125 development games already lost on points, we traced the Corp's last recorded score *backward*, then tried running the central while that exact card was there. Thirty games had an earlier interception. That denominator excludes runs at the wrong pile, games where the Corp drew a different agenda next, and wins spoiled by unnecessary runs. It cannot estimate the hit rate, or the value, of choosing a central with the Runner's information.

A policy bonus for earlier interception took eight more HQ agendas and seven more from R&D on development deals. It also took eleven fewer from remotes and won two fewer games. We dropped it. To measure the actual trade, we chose the first affordable expensive blind single using only the Runner's information and played out both alternatives, including misses and games already on course to win.

## What happens when we count the misses?

We specified the decision rule before reading outcomes. Take the first affordable basic run that would net one blind HQ or R&D access through already-rezzed ice, with an empty root and at least three credits of projected net expense. Compare taking it with the preferred alternative. After that one decision, let the same development Runner play both games to completion. Sample from all 290 development deals, including prior wins and losses.

| Across 91 qualifying decisions | Take the single | Take the alternative |
| --- | ---: | ---: |
| Immediate steals, any server | 19 | 7 |
| Average immediate bank change | −4.65 | −0.38 |
| Games where Corp scored within two turns | 29 | 29 |
| Runner wins | 35 | 44 |

Paying found an agenda on the nominated central in 22 of the 91 games. Nine wins came from taking the run and eighteen from declining it. The paired win difference for taking the run was −9.9 percentage points (95% interval −21.2 to +1.4). The alternative could include running that server later in the same turn, which happened 22 times. The development pilot normally took only eight of these first opportunities.

This test excludes value from forcing a rez, which can buy a profitable second run [even if the first one never gets in](../tests/ai/rezPressure.test.ts). It doesn't identify a universal price cutoff.

## Limits of the forecast

Unlocated cards are treated as uniformly distributed after accounting for evidence of one likely agenda installed in a remote. The Corp's private decisions can bias what it keeps in HQ. Against hidden ice the planner tests a bounded sample of layouts and rez choices. It can miss a legal attack if its initial budget estimate rules it out. For the endgame bonus it counts free extra accesses and models a single winning steal. It doesn't simulate every sequence of ambushes, paid extra accesses and multiple smaller steals in a breach. These estimates help rank actions. They aren't calibrated game win probabilities.

A last-click test exposed another limitation. Both R&D and a faceup Oaktown are blocked by barriers. HQ costs the last four credits for a 1-in-11 estimated chance to win. One advancement makes Oaktown a certain winning score next turn. The bot recognizes that change but still draws for safety. Its grade for resources to spend next turn doesn't account for whether it will get that turn.
