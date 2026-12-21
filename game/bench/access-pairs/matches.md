# Does planning beyond access win more games?

**We found no win-rate gain over the previous Hard Runner.** On the mix of historical and Reboot decks set before the test, the weighted win rate changed from 44.62% to 44.26% (−0.36 percentage points, 95% interval −1.78 to +1.00). Both Runners already planned several visits. The test compares the complete Runner update in `6bf3ee631` with `970b84768` against one fixed Hard Corp.

| Sample | Pairs | Runner wins before → after | Gained / lost | Change in percentage points (95% interval) |
|---|---:|---:|---:|---:|
| Primary NetrunnerDB | 343 | 146 → 144 | 4 / 6 | −0.58 (−2.75 to +1.44) |
| Primary Reboot | 870 | 408 → 407 | 29 / 30 | −0.11 (−1.90 to +1.66) |
| Additional NetrunnerDB opponents | 616 | 251 → 253 | 11 / 9 | +0.32 (−2.10 to +3.03) |
| Additional Reboot Adam | 506 | 291 → 295 | 15 / 11 | +0.79 (−1.26 to +2.93) |
| All Reboot Adam | 575 | 328 → 329 | 17 / 16 | +0.17 (−1.87 to +2.24) |
| Reboot excluding Adam | 801 | 371 → 373 | 27 / 25 | +0.25 (−1.56 to +2.08) |

All Adam includes 69 primary deals. The Adam preset gained seven wins (211 → 218 of 375) and the trial deck lost six (117 → 111 of 200). The extra historical matches reuse the exact same lists, re-paired with new opponents.

In `access-cross-v1-00e5ef5e0014fa3c0ea5` both pilots kept repeating the approach to HQ after redirects on turn 25, even when they could jack out. Both reached the 4,000-decision limit with the same action sequence. We keep the unfinished rows in the file and exclude the pair from these results. Even assigning that game to just one Runner would leave a gain of one to three wins over all 617 additional shuffles.

### Primary matches by deck group

| Deck group | Pairs | Runner wins before → after | Gained / lost |
|---|---:|---:|---:|
| NetrunnerDB glacier | 150 | 66 → 64 | 0 / 2 |
| NetrunnerDB rush | 149 | 59 → 61 | 4 / 2 |
| Other NetrunnerDB | 44 | 21 → 19 | 0 / 2 |
| Reboot presets | 630 | 294 → 295 | 21 / 20 |
| Reboot trials | 240 | 114 → 112 | 8 / 10 |

## When does the Runner jack out?

The [replays of the old Runner's jack-outs](forks.md) ask how many unnecessary exits the update eliminated. Whole games also tell us how often the update **introduced** an exit. Find the first different Runner action key in each pair. The decisions before it match. Count eventual wins that change in each direction.

| First difference | NetrunnerDB pairs (gained / lost) | Reboot pairs (gained / lost) |
|---|---:|---:|
| None | 275 (0 / 0) | 613 (0 / 0) |
| Old Runner jacked out, updated Runner continued | 6 (0 / 1) | 21 (1 / 3) |
| Updated Runner jacked out, old Runner continued | 9 (0 / 0) | 62 (7 / 14) |
| Something else | 53 (4 / 5) | 174 (21 / 13) |

This breakdown is exploratory. The two Runners can make many different decisions before the game ends. In the 62 newly introduced Reboot exits, steals from that decision to the end of the turn fell from 18 to 12. In 48 of these runs there was no ice left to pass. Those 48 account for only one of the six lost steals (11 → 10). In the 21 Reboot cases where the Runner stayed on the run instead, steals rose from 13 to 14.

For example, in `access-reboot-v1-reboot-precon-26-reboot-precon-8-2` on turn 13, the Runner had already passed the last ice on R&D. Its new plan called for jacking out, visiting HQ and then running R&D again through three ice. The old Runner missed, went to Archives and stole on its second trip to R&D. The updated Runner actually left R&D twice before reaching HQ and stole nothing that turn. The eventual winner was the same. See the [follow-up study](../access-exits/README.md) for how the planner compared these decisions.

## What changed over a full game?

| Count before → after | NetrunnerDB | Reboot | All Adam |
|---|---:|---:|---:|
| Individual access receipts | 4,136 → 4,180 | 12,357 → 12,477 | 9,641 → 9,710 |
| All steals | 833 → 835 | 2,541 → 2,532 | 1,839 → 1,841 |
| Steals on later runs | 205 → 212 | 795 → 836 | 276 → 298 |
| HQ steals | 160 → 158 | 544 → 538 | 981 → 984 |
| R&D steals | 367 → 369 | 1,198 → 1,209 | 603 → 603 |
| Archives steals | 56 → 56 | 221 → 211 | 40 → 39 |
| Remote steals | 250 → 252 | 578 → 574 | 215 → 215 |
| Jack-outs | 117 → 117 | 151 → 242 | 209 → 241 |
| Jack-outs with no ice ahead | 44 → 43 | 104 → 177 | 150 → 171 |
| Reached a goal after a planned jack-out | 32/35 → 32/36 | 55/58 → 135/142 | 91/110 → 122/128 |
| Flatlines | 21 → 20 | 48 → 43 | 48 → 45 |

Reboot shifted steals to later runs while losing nine overall. For Adam, the planner more often got through to its intended server but had almost the same number of steals. Of 31 Adam games where the first different action continued a run that the old Runner had left, seven became wins and none became losses. When the first change introduced an exit, Adam gained four wins and lost six in 41 matches. Other changes cost him four wins on balance. See the [Adam replays](fresh-adam.md) for a useful jack-out and a lost game.

Access counts use individual log events. Archives can also resolve cards in a batch. Later runs start after another run that turn. We attribute steals to a run until another run, a new Runner action menu or the end of the turn. A planned jack-out ends a run on a decision with an itinerary spanning at least two visits. It reaches a goal if a later run that turn succeeds on any of the itinerary's possible final servers. Success can yield no access or no steal.

The mean CPU time spent choosing Runner actions per game rose from 359 to 647 ms on NetrunnerDB and from 266 to 561 ms in Reboot. CPU includes all threads of the Bun process during each decision. The updated jobs overlapped with much heavier work on the host, and the two pilots faced different later decisions. The readings are included per game but the conditions make the overhead hard to estimate.

## Choosing the matches

We reserved the lists, shuffle seeds and primary comparison before measuring their win rates. Hard Skirmish shows each player the opponent's registered counts. Each deal uses the same initial shuffle, Hard Corp and engine in both games. The Corp, baseline Runner and rules come from `970b84768`. In both arms, we include one line from the new board projection. It tells the active Runner when there has already been a trashable access this turn, if it has the directive that tracks this. Every eligible baseline match (all 575 Adam games) was replayed with this flag. Every recorded baseline choice, annotation, run, access, look, steal and game outcome matched. The CPU readings use the initial baseline runs. The benchmark observes the submitted choices and receipts after play. It never passes either bot a hidden card title from outside its own seat view.

- **Disjoint NetrunnerDB lists**. Using the [previous study's filters](../sequences/README.md), we tried to fill 12 groups with 80 new matches each. After excluding 51,602 earlier registrations, 174 local fixtures and decks with 80% or more shared copies relative to their mean size, the selection returned **343 pairs**. Each list appears once. They cover 38 Corp and 21 Runner identities. Chaos Theory and Kate alone account for 193 Runners. Neither Adam nor Kit was eligible. No Replicating Perfection list made the sample. An older engine smoke test used the archive. These are holdouts from tuning and earlier policy comparisons.
- **Reboot**. Three new seeds for each of 210 preset and 80 trial deck pairs make **870** deals. The decks themselves were used in development. Adam plays 69 of those games.
- **Secondary checks**. We kept the strict similarity cutoff and re-paired the historical lists in **617** fresh matchups, each deck facing one or two more opponents. We kept publication dates within one calendar year, avoided tour pairings and prioritized different opposing identities. Separately we reserved another **506** Reboot deals for Adam, 22 shuffles per matchup. Together with his 69 primary deals this gives 25 per matchup or **575** in all.

### Exclusions and pairing order

Start with the archive, fixture normalization and prior panels used by [the remote selector](../nrdbIce.py) and the [instructions for its inputs](../uncontested-remotes.md). To its 45,842 reserved registration IDs add both seats from the following.

1. The resulting remote panel (3,072 IDs).
2. Every `corpDeck` and `runnerDeck` in [crossed-scores.csv.gz](../crossed-scores.csv.gz), including both the broad and ambush groups (768 more).
3. Every public deck ID in the [multi-run deals](../sequences/deals.jsonl.gz), with seed prefix `multirun-v1-` (1,920 more).

Keep the eight-ice or three-breaker minimum, 55-card limit and publication years at most one apart. Never use a tour pairing. Ignore identity when comparing copies. An exhaustive check against the excluded lists, fixtures and other primary lists gave maximum overlaps of 79.63% for Corp and 79.59% for Runner.

Use the [same group definitions](../sequences/README.md). In each of 80 passes visit glacier, rush and other in order. Within each, take taxes first, then no taxes. Try a Runner with one of the study's 16 selected cards first, then one without. Take the first eligible Corp with an eligible Runner. Rank each side by its least represented feature in that group, breaking ties by rarity among the initial candidates, then the SHA-256 of `"access-v1-" + archive key`. Features are selected prints for the targeted Runners and identity plus archive strategy tags for the rest. Increment the feature counts of both chosen lists and exclude them and near-duplicates. Skip unfillable cells. The seed is the prefix followed by the first 20 hex digits of the SHA-256 of Corp ID concatenated with Runner ID.

### Intervals

The primary measure is the change in Runner win probability. To keep the intended mix of the two pools, weight the disjoint NetrunnerDB estimate by 960/1,830 and Reboot by 870/1,830. Neither extra sample enters the primary estimate. Compute paired 95% score intervals per pool, then combine the independent pools using the square root of the sum of squared, weighted distances to each bound. In the 617 additional historical deals, resample Corp and Runner deck lists independently 5,000 times, weighting each observed pair by the product of the two frequencies. Take the 2.5th and 97.5th percentiles. Reboot intervals describe shuffle variation with these familiar decks. Gains against this fixed opponent cannot establish strength against other pilots or humans.

## Reproduce

The [deal manifest](deals.jsonl.gz) contains both lists and their registered counts. SHA-256 of the decompressed manifest is `dafc050d6ef6306897b3c0d78943df5c795aef3a53f22aab7603b91db2f30dc8`. Each of 2,336 seed pairs has two [result rows](results.csv.gz). Run the following from the repository root. The first command computes the primary and secondary win estimates. The second part lets you replay a single pair on Bun 1.4.4 with the game code from the two revisions.

```sh
python3 -B game/bench/access-pairs/verify.py

study=$(mktemp -d)
mkdir "$study/before" "$study/after"
git archive 970b84768:game '*.ts' '*.mjs' '*.json' | tar -xf - -C "$study/before"
git archive 6bf3ee631:game '*.ts' '*.mjs' '*.json' | tar -xf - -C "$study/after"
cp "$study/after/engine/projection.ts" "$study/before/engine/projection.ts"
python3 -B game/bench/access-pairs/verify.py \
  --base "$study/before" --after "$study/after" --seed access-reboot-v1-reboot-precon-26-reboot-precon-8-2
```

Omit `--seed` and its value to replay every pair. Replay checks all recorded fields except CPU time, including the winner, first differing decision, behavior counts and a digest of the Runner action keys and captured run, access, steal and look events.
