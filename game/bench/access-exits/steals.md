# How often did the Runner steal from two servers in a turn?

On **68 of 1,213 primary deals (5.61%)**, the revised Runner stole from two different servers on separate runs in one turn. The original did so on **57 deals (4.70%)**. This exploratory count includes every game in the [second study](README.md), regardless of [displayed plans](plans.md), movement choices or winner.

| Deals | Games per pilot | Original | Revised | Revised only | Original only |
|---|---:|---:|---:|---:|---:|
| Primary, pooled | 1,213 | 57 (4.70%) | 68 (5.61%) | 14 | 3 |
| ↳ NetrunnerDB | 343 | 11 (3.21%) | 14 (4.08%) | 3 | 0 |
| ↳ Reboot | 870 | 46 (5.29%) | 54 (6.21%) | 11 | 3 |
| Two new public lists | 100 | 4 (4.00%) | 3 (3.00%) | 0 | 1 |
| New public Corp list | 300 | 12 (4.00%) | 14 (4.67%) | 2 | 0 |
| Extra Adam | 506 | 24 (4.74%) | 27 (5.34%) | 5 | 2 |
| All Adam, overlapping | 575 | 24 (4.17%) | 28 (4.87%) | 6 | 2 |

Each qualifying game had exactly one such turn. The last two columns compare the same deals. The primary row counts each deal once. All Adam includes 69 Reboot deals. Games can diverge well before these steals, so the count cannot tell us whether a particular plan caused them or whether they improved the chance of winning.

## Reproduce

From `game/`, run `python3 -B bench/access-exits/steals.py`. It checks every pilot and seed against the [manifest](deals.jsonl.gz) and each game's total steals against the [results](results.csv.gz).

The [receipts](steals.jsonl.gz) record the turn, run's starting decision and agenda's server of origin for every steal. Count a turn once if any two steals have different run identifiers and different origins. Three steals per pilot had no associated run. Each was alone on its turn.

To extract the receipts from [full game logs](../access-pairs/play.mjs), pipe the original pilot's JSONL into `python3 -B bench/access-exits/steals.py --arm B` and the revised pilot's into the same command with `--arm Final`. Combine the two outputs, sort with `LC_ALL=C sort` and compress with `gzip -n`.
