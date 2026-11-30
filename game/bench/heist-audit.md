# Audit trail playtests

The project is the agenda that began in Server 1. You can take it before you breach both centrals, or take a safe exit once both are breached. If the Corp overwrites it, look in Archives. Stealing a second copy of the same agenda does nothing for the contract. A scored project closes the bonus and ends a committed push in defeat. Completing both goals gives a choice at the table. Selling adds nine credits at Headquarters. Publishing gives the final Corp one bad publicity and recruits the Journalist if needed. Neither payout adds the site's ordinary stolen power. A seven-point winning steal that completes both goals publishes automatically.

## Does the opening matter?

We paired 600 fresh deals at Security III, covering all 12 matchups equally. Each heist began with Audit, included a second fixed-route raid, and used the usual gear and deck heuristic based on earned reports. The only constraint was the first run target. After the first run all three pilots could choose any legal line. Count early losses as heist losses.

| Opening | Cleared Audit | Earned the project payout | Won the heist |
|---|---:|---:|---:|
| Project first | 72.2% | 43.7% | 39.3% |
| R&D first | 75.3% | 50.2% | 41.3% |
| Pilot chooses | 76.7% | 50.3% | 40.8% |

The pilot chose R&D on 493 deals, the project on 55, and HQ on 52. It took the safe exit on 106 of 190 offers. Opening flexibly beat project-first for earning the payout (+6.7 ± 4.3 percentage points). Against always scouting R&D it was tied (+0.2 ± 1.9). Full-heist wins were inconclusive against both fixed openings (+1.5 ± 3.1 and −0.5 ± 1.3). The recurring value of early R&D intel is clear. The results do not establish an advantage for adapting the first target.

## Cash or publication?

On each of the pilot's 302 successful retrievals, run both payout branches through Headquarters with the same equipment, deck and public reports. Selling won 48.0%, publishing 44.0%. In 53 pairs only cash won. In 41 only bad publicity won. The 4.0 ± 6.3 point advantage to cash is inconclusive. Smaller Corp plan samples are too noisy to infer reliable matchup rules. This test leaves the Journalist's long-term unlock out of the win metric.

In an initial 720-deal calibration with six credits, publishing led 52.3% to 44.1% on 222 retrievals. We increased the sale to nine. We also changed the pilot after it spent two clicks gaining credits to manufacture the last-click urgency assumed by its own scoring rule. It now values actual advancement on the project, uses R&D intel when fetching a breaker, and considers installation costs before pushing. Differences between calibration and held-out results combine those changes with fresh deals.

Run the final comparison from the game directory.

```sh
./with-bun bun heist/auditBench.ts audit-final 600 > /tmp/audit.csv
```

Group by `open`, averaging `cleared`, `project` and `win` over all deals. For the payout comparison, filter to `open=adaptive` with nonempty `sell` and average `sell` and `publish`. Intervals above are 1.96 standard errors of paired differences. Simulated play can expose weak decisions and pilot errors. It cannot measure human enjoyment or replay intent.
