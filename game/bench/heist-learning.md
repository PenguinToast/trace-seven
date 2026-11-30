# Learning the first heists and baiting a Corp response

These are offline matches using the game's real rules and the two projected player views. A scripted pilot is a proxy for a level of play. These results do not measure actual new players' win rates, how quickly people learn, or whether a loss feels fair.

## Finding a beatable first wall

An early screen varied Corp pilot strength, starting credits, extra guards, a rezzed guard, a scored Hub, and reducing the Runner's cash. Changing the pilot alone left the stock Runner winning about one in three games in the default matchup. Adding the scored Hub to the opening tier barely helped on its own and spent one of Security IV's distinctive benefits. I kept the two short raids at Medium, gave the Corp a Hard pilot and 11 starting credits at every Headquarters, and retained the existing higher-tier defenses and commanders. There is no special handicap based on streaks, losses, profile age, or prior success. An expert gets the same opening as a beginner.

### Two fresh attempts with the starter

350 pairs of fresh first and second deals for Zahya vs Jinteki. All arms use Docklands Pass at Security I, including after a win. Each pair gets independent draws for attempt 1 and attempt 2, held constant between strategies. The first four rows take Warehouse then Lab on the first attempt and Evidence then Warehouse on the second, with the stock support kit. The game asks players to pick equipment. Here "first two breakers" models a player picking the first two permanent breakers in the list regardless of intel. It is a strategy assumption, not a forced choice.

| Strategy | Win heist 1 | Win heist 2 | Lose both |
|---|---:|---:|---:|
| Edition 6, Medium, first two breakers | 44.9% | 38.0% | 32.6% |
| Edition 7, Medium, first two breakers | 18.3% | 19.4% | 67.1% |
| Same pilot, choose finale equipment and preset using earned reports | 50.0% | 42.0% | 26.3% |
| Hard pilot, first two breakers and stock support | 40.3% | 34.3% | 37.7% |
| Hard pilot, choose sites, adapt prep and finale setup | 77.1% | 63.1% | 6.9% |

Relative to the edition 7 stock arm, adapting only the finale setup earned **27.1 ± 4.2 points**. Stronger execution alone earned **18.4 ± 4.1 points**. Combining both with different job choices and prep yielded **51.3 ± 4.1 points**. Approximate paired 95% intervals cluster the two attempts by seed pair. The guided opening is deliberately generous with tools and an automatic theft, even though the finale is difficult.

A loss still produced at least one pickup on 527 of 568 stock defeats (92.8%). These are cards recovered, some of which could already be owned. A flatline before the first pickup still earns nothing. Early flatlines were 0% on attempt 1 and 11.7% on attempt 2. The new player has a route to improve without a permanent stat increase. There is no evidence here that this exact tuning is right for people. Check with new players how often they understand a loss, try a different loadout, and voluntarily launch one more heist.

## Higher security

A fresh cross-tier check of 240 maps, balanced across all 12 Runner–Corp combinations, used the Hard pilot and adaptive strategy with random non-intro maps. Wins were **56.7%, 52.5%, 47.9% and 39.2%** at I–IV respectively. The response triggered on 48.3% of the high-tier attempts. The first two steps in this sample were only 4.2 ± 7.1 and 4.6 ± 8.1 points. They are directionally consistent with a tougher ladder, but this small check cannot establish exact spacing between levels. An earlier 360-map screen before final Audit and Ghost Probe tuning also went down at each tier (60.0%, 55.0%, 43.3%, 34.7%). No invited contacts or permanent stat boosts were used in these trials.

### Deliberately drawing off a guard

At III and IV the public map watches HQ or R&D. Breach the watched central during *each* raid and Headquarters opens with its Server 1 guard moved outside the watched central's existing ice. An open central gains that guard. The Corp can protect the remote again on its first turn. A rezzed guard stays rezzed. No extra guard enters play. The response uses actual breaches, including on a job lost at lockdown. Repeating a breach twice within the same raid does not suffice.

The route trial forks real heists after the first job. Start with Evidence or Relay on a map containing both Warehouse and Lab. Keep the pairs that reached the second job with both reports. A player trying to pull the guard takes Warehouse if HQ is watched, or Lab if R&D is watched. To avoid the response, take the other job. Use the normal pilot and play out both branches, including failed deadlines and flatlines. Replay each triggered finale with its guard still on Server 1. This separates the effect of the guard from the effects of the two different job rewards, threats, and challenges.

Out of 1,800 fresh maps this produced **743 eligible pairs**. The chosen route triggered the move 99.2% versus 1.9% of the time. Deliberately pulling the guard won 41.7% versus 44.1% when avoiding it (−2.4 ± 4.5 points). The response itself changed the average difference between the two paths by −0.8 ± 4.2 points. Baiting works predictably, but there is no evidence for always choosing the job which draws a guard away. On these maps loot and systems can easily outweigh its value.

Two **illustrative deals** can be replayed by passing the seed numbers as the offset with a count of 1 in the bait command below. Both are Security III with R&D watched.

- **1608.** Zahya with Pichação scouted Clinic at Relay. She won through the Lab with Docklands Pass and Salvage offered, and lost through the Warehouse. Replaying the same Lab finale while leaving the guard on Server 1 also lost.
- **442.** Padma with Chisel scouted Fortress at Evidence. She lost through the Lab with Bankhar and Index offered, and won through the Warehouse. Leaving the guard on Server 1 changed that Lab loss into a win.

### What should moving the ice cost?

Development suggested the guard move mattered differently against Clinic and Fortress. A separate controlled experiment on fresh draws tested those two plans at III–IV. Grant two successful raids, use ordinary sites with randomized safe or stolen rewards and both reports, fit the adaptive loadout, then simulate the same deal three ways. A proposed 2-credit transfer cost lowers the Corp budget to 9 once the guard moves.

| Plan | Paired finales | Stay on Server 1 | Move for free | Move for 2 credits | Free move vs stay |
|---|---:|---:|---:|---:|---:|
| Clinic network | 376 | 47.3% | 55.3% | 56.1% | +8.0 ± 6.3 pts |
| Fortress | 593 | 43.5% | 32.5% | 38.6% | −11.0 ± 4.6 pts |

Charging a fee changed wins after movement by +0.8 ± 4.8 points against Clinic and +6.1 ± 3.9 against Fortress. Keeping the guard move free preserves a meaningful reason to avoid baiting Fortress, with a different incentive against Clinic. These estimates exclude the costs and timing of earning the response. They cannot show that players should always change jobs when they see one of these plans. In particular, the two branches may leave very different systems in Corp hands.

## Reproduce the studies

Run these from the game directory. Output is one CSV row per policy/deal (early), level/deal (tiers), eligible route fork (bait), or selected finalist (fee). The tier and fee rows contain counterfactual outcomes as well as the live results. Supply an optional final numerical offset after the sample count to run independent segments.

```sh
node heist/learningBench.ts early fresh-learning-01 350 > /tmp/early.csv
node heist/learningBench.ts tiers fresh-learning-02 240 > /tmp/tiers.csv
node heist/learningBench.ts bait fresh-learning-bait 1800 > /tmp/bait.csv
node heist/learningBench.ts fee fresh-learning-fee 4800 > /tmp/fee.csv
```

For the early trial, group by arm, then by pair index i. Compute wins on each attempt and the fraction of pairs with no wins. For paired gains, average the two attempts per arm within i and take differences. For every interval reported here, use 1.96 times the sample standard deviation of the paired differences divided by the square root of the number of independent pairs. The optional `roster` mode repeats early with equal representation of every matchup when count is a multiple of 12.

## Cross-check across all 12 opening matchups

`node heist/learningBench.ts roster beginner-other-v7 240` ran 240 paired starts, 20 per matchup. All used Docklands Pass and Security I. Each pair plays the first two public maps, even after a win. The mixed roster is easier than the default Zahya versus Jinteki pairing. The stock pilot still loses most individual attempts. Its chance of losing *both* is about even, with substantial uncertainty in the smaller per-matchup samples.

| Pilot | Attempt 1 wins | Attempt 2 wins | Lost both |
|---|---:|---:|---:|
| Previous rules, stock | 49.6% | 45.0% | 30.8% |
| Current rules, stock | 27.1% | 32.9% | 50.4% |
| Stock play, adapt gear and preset | 47.1% | 52.9% | 20.4% |
| Stronger play, stock setup | 42.5% | 41.3% | 33.8% |
| Stronger play and planning | 60.0% | 59.6% | 14.2% |
