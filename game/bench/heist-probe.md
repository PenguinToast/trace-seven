# Ghost Probe playtests

[Heist guide](../HEIST.md) · [Paired benchmark](../heist/probeBench.ts)

Ghost Probe is a rotating site system. Steal it and it patches the first starting breaker in equipment order on each remaining job. At the Relay that means the loan. At headquarters the order is fracter, decoder, killer, independent of how you clicked the two equipment slots. The patch works while a faceup copy of the named program is installed. Losing the last copy switches it off. Reinstalling a copy brings it back.

Once per turn, after an unsuccessful run in which the Corp rezzed ice, draw one card and gain five credits. Repeating the run against the same active ice pays nothing. A run that succeeded and replaced its breach pays nothing either. A stopped run or voluntary jack-out counts. The income arrives after the run, so it cannot fund the current encounter or save a Runner who already flatlined. Leaving the system with the Corp pays it one credit the first time each turn it rezzes ice on a run.

## Development

In a first screen on the earlier five-credit Corp opening, I forced the same first theft and second job loot, then compared several payouts to the three credits from leaving safely. The Runner can prioritize uncertain ice and optionally jack out at low credits to fund a second central attack. The draw-only policy did not jack out just for money.

| Credits plus a draw | Paired maps | Win change from safe exit, percentage points |
|---|---:|---:|
| 0 | 3,204 | -4.74 ± 2.03 |
| 3 | 3,204 | +2.47 ± 2.05 |
| 4 | 1,800 | +5.78 ± 2.72 |
| 5 | 3,204 | +8.18 ± 2.02 |

I kept five credits because a successful theft needs enough upside over taking guaranteed cash to justify risking the card, and the extra income lets you change targets immediately. Holding the five-credit payout fixed, adding the low-credit jack-out rule to a pilot already scouting hidden ice changed wins by +0.50 ± 1.68 points over 1,800 development deals. That comparison alone does not establish that the jack-out rule is superior. At the old two-credit Corp rebate, losing the job changed win rate by -13.55 ± 2.13 points against taking cash. I reduced the rebate to one credit so avoiding that threat is less compulsory.

## Fresh finales

Each of 3,600 fresh maps at Security III–IV gets the same build, scouting reports, first stolen system and hidden enemy for the three successful-job outcomes. The loss condition also forfeits the second loot card. All are real engine games with independent seats, an eleven-credit Corp opening and no triggered security response. Prep jobs are forced, so these numbers condition on already earning the chosen reward. They say nothing about the odds of securing a theft or the win rate across entire heists.

| Outcome | Wins | Flatlines | Mean payout turns | Mean runs into unrezzed ice | Mean jack-outs after a rez |
|---|---:|---:|---:|---:|---:|
| Safe exit (+3 credits) | 41.89% | 8.39% | 0.00 | 4.66 | 0.00 |
| Patch, no tactical guidance | 50.47% | 8.17% | 1.43 | 4.71 | 0.06 |
| Patch, tactical guidance | 53.11% | 8.47% | 2.19 | 5.56 | 0.68 |
| Miss the job, Corp owns Probe | 36.58% | 7.33% | 3.53 | 4.33 | 0.00 |

The same active patch with tactical guidance gained **+2.64 ± 1.79 percentage points** over ignoring it when choosing attacks. Both pilots actually collected the reward. Guidance adds value to testing a facedown guard the Corp can plausibly rez and to jacking out on a central when low on cash, with another click left and at least three points still needed. It does not count the payout toward paying an encounter or surviving damage. The guided pilot beat a safe exit by **+11.22 ± 1.94 points**. A safe exit beat losing by +5.31 ± 1.92 points. Intervals are approximate pointwise 95% bounds on the paired win differences.

In a separate comparison on the first 1,200 of those deals, I replaced the stolen second reward with a different power and skipped any map where it would duplicate an existing system.
Against Voltage, Ghost Probe changed wins by +1.05 ± 3.91 points on 855 paired finales.
Against Perimeter, Ghost Probe changed wins by +1.04 ± 3.90 points on 866 paired finales.

For example, on `ghost-copper/7` Esâ was down to one credit. On turn 11 she tested Archives. The Corp rezzed Sleipnir. She passed it with zero credits left, jacked out and attacked Server 1 immediately with the five-credit payout. The aware pilot won this deal. The masked pilot never made that late pivot. The two pilots diverged much earlier, so the single decision does not explain the entire outcome.

### Reproduce the four final arms

From the game directory, run `node heist/probeBench.ts ghost-copper 3600 > /tmp/ghost-probe.csv`. Group by `mode` and compare wins within each seed. The benchmark samples all 12 matchups, splits evenly between III and IV and grants both reports. The masked arm removes the Runner pilot’s projected patch details while leaving the real trigger intact. Payout turns refer to the owning side. Jack-outs count on runs with a fresh ice rez under the Runner’s patch. The other outcomes have no Runner patch, so those columns do not count all jack-outs. Extra development arms used temporary policy and payout variants.

