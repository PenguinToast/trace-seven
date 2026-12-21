# Does comparing both exits help in whole games?

**The final Runner jacked out less often. Its win rate was almost unchanged.** In the primary test, the previous and final versions won a weighted 44.25% and 44.21% of matches, respectively. The estimated change was −0.04 percentage points (95% interval −1.43 to +1.32). This tests fresh shuffles with familiar decks.

## Where it won and lost

| Final vs. previous Runner | Pairs | Wins previous → final | Gained / lost | Change in percentage points (95% interval) |
|---|---:|---:|---:|---:|
| NetrunnerDB, **both lists new** | 100 | 38 → 39 | 1 / 0 | +1.00 (−2.74 to +5.45) |
| NetrunnerDB, **Corp list new** | 299 | 108 → 109 | 4 / 3 | +0.33 (−1.74 to +2.52) |
| Primary NetrunnerDB | 343 | 145 → 144 | 5 / 6 | −0.29 (−2.50 to +1.85) |
| Primary Reboot | 870 | 404 → 406 | 25 / 23 | +0.23 (−1.38 to +1.85) |
| Additional Adam | 506 | 288 → 285 | 15 / 18 | −0.59 (−2.95 to +1.72) |
| All Adam | 575 | 324 → 319 | 15 / 20 | −0.87 (−3.01 to +1.20) |
| Reboot excluding Adam | 801 | 368 → 372 | 25 / 21 | +0.50 (−1.20 to +2.23) |

Kit accounts for 95 of the 100 matches with two new lists and the only gained win. None of the five Chaos Theory games changed. The opponents of the 300 other new Corps covered 58 Runner identities. In one of those games, `exit-test-v1-bf11f79430e0b4c8a1c1`, both Runners hit the 4,000-decision limit during repeated ice encounters and accesses on turn seven. They chose identical actions. We retain the incomplete rows and exclude the pair. Assigning it to either Runner would leave a count difference between zero and two wins across the full 300.

| Primary deck groups | Pairs | Wins previous → final | Gained / lost |
|---|---:|---:|---:|
| NetrunnerDB glacier | 150 | 61 → 59 | 1 / 3 |
| NetrunnerDB rush | 149 | 58 → 60 | 3 / 1 |
| Other NetrunnerDB | 44 | 26 → 25 | 1 / 2 |
| Reboot presets | 630 | 275 → 275 | 14 / 14 |
| Reboot trials | 240 | 129 → 131 | 11 / 9 |

## Did the final change solve the problem we saw?

We replayed the same 1,213 primary deals with the **intermediate Runner** from the [first comparison](../access-pairs/matches.md). This lets us test whether the revision reduced its tendency to leave a server after passing the last ice.

| Intermediate → final | Pairs | Wins | Gained / lost | Change in percentage points (95% interval) |
|---|---:|---:|---:|---:|
| NetrunnerDB | 343 | 144 → 144 | 2 / 2 | 0.00 (−1.58 to +1.58) |
| Reboot | 870 | 404 → 406 | 13 / 11 | +0.23 (−0.94 to +1.43) |

The weighted change was 44.10% → 44.21%, or +0.11 points (−0.89 to +1.12).

- The final Runner made a different choice from the intermediate Runner in **122 games**. In 120 of them the first change was to **continue** instead of jacking out, including 86 with no ice left to pass. No first change was a new jack-out. Steals from that decision through the end of the turn stayed at **44** across the 120 games.
- Compared with the **previous** Runner, 907 of 1,213 primary games had the same Runner action keys throughout. The first difference kept 50 runs going and introduced 15 exits. In 241 games something else changed first. In the 15 matches with newly introduced exits the Runner gained no wins and lost three.

The first differing action identifies where a match changed. The following plays and hidden outcomes can also change. See the [same-position replays](forks.md) for the effect on two-site attacks and the [turn analysis](plans.md) for what the Runner actually accessed.

### Full-game counts

The columns read **previous → intermediate → final**. The second comparison uses exactly the same final games. The [first report](../access-pairs/matches.md) defines the counts.

| Count | Primary NetrunnerDB | Primary Reboot |
|---|---:|---:|
| Jack-outs | 62 → 88 → 44 | 174 → 245 → 139 |
| Jack-outs with no ice ahead | 32 → 58 → 23 | 119 → 179 → 100 |
| Logged individual accesses | 4,113 → 4,188 → 4,136 | 12,439 → 12,507 → 12,577 |
| Steals on later runs | 208 → 223 → 216 | 778 → 813 → 798 |
| All steals | 809 → 811 → 811 | 2,487 → 2,486 → 2,494 |
| Remote steals | 226 → 222 → 219 | 572 → 572 → 572 |
| Flatlines | 20 → 21 → 21 | 50 → 47 → 46 |

Across the **399 finished matches with new Corp lists**, jack-outs fell from 100 to 86, logged accesses rose from 4,530 to 4,625 and steals rose from 861 to 868. In the two-new-list group alone, steals **fell** from 235 to 232.

### Adam

Adam's two Reboot decks changed in opposite directions. The preset lost nine wins (215 → 206 of 375), and the trial deck gained four (109 → 113 of 200). Across both, successful runs rose from 7,698 to 7,867. He took 136 more logged accesses but only three more agendas. R&D steals rose from 486 to 494 and remote steals fell from 252 to 247. Flatlines fell from 45 to 42.

The first differing choice avoided an exit in 51 games (four wins gained, three lost). It introduced one in 14 games (two gained, two lost). In the other 103 changed games Adam gained nine wins and lost 15. The [replay of a lost win](adam.md) shows how the value of cards left in grip at turn end can outweigh extra credits.

## What was held out?

The [first comparison](../access-pairs/matches.md) revealed that the planner introduced new exits while fixing some old ones. We reserved another 2,119 initial shuffles before evaluating the revision. We kept the previous experiment's Hard Corp, rules and observations. The only change to the `970b84768` engine was reporting a prior trashable access to the active Runner.

- **Primary**. Play the previous 343 public matches and 870 Reboot matches on new shuffles. As before, weight their win-rate changes by 960/1,830 and 870/1,830, combining the paired 95% score intervals from the two pools. These intervals describe new shuffles with familiar decks. Compare the final Runner with both the original and the intermediate versions on exactly these matches.
- **Two new public lists**. Scan the original 35,273 legal Corp and 37,447 legal Runner registrations. Add all 686 historical decks from the first comparison to its exclusions. With the old eligibility rules and 80% overlap cutoff only **five** more Runners qualified, all Chaos Theory. Lifting the identity exclusions yielded no qualifying Adam decks. We filled the 100 slots with those five and 95 new Kit lists, covering 37 Corp identities. Most of the evidence here concerns Kit.
- **New public Corp list**. Another 300 fresh decks faced distinct Runners from the earlier [remote study](../uncontested-remotes.md). These matches cover 36 Corp and 58 Runner identities. This group broadens the Runner sample while continuing to hold out the Corp decks.
- **Extra Adam**. Repeat the 506 additional Adam deals with fresh shuffles. All Adam includes 69 primary deals for 575 in all, 25 per matchup. The extra deals are excluded from the primary estimate.

The 400 new Corp registrations and 100 new Runner registrations share fewer than 80% of their copies relative to mean deck size with prior and currently selected lists on the same side. The maximum overlaps were 79.59% for Corp and 79.12% for Runner. No public registration repeats within the 743 matches. The eight-ice or three-breaker minimum, 55-card maximum, publication window of one calendar year and ban on original archive pairings still apply. After matching the five Chaos Theory decks, take the first eligible pair by priority. Prefer the least represented Corp group, then the least represented identity on either side. Break ties by the SHA-256 of `"exit-test-v1-" + registration ID`, choosing the Corp first. The [manifest](deals.jsonl.gz) fixes every pairing. Its SHA-256 after decompression is `03a1021786ebcc7ab51c28ca7466dfc14954eb3590d41b6377da4522921b8aca`.

## Reproduce

The [original comparison](results.csv.gz) records both versions of every deal. The [intermediate comparison](intermediate.csv.gz) contains the extra pilot's matches and the same final Runner matches, with the first differing action recomputed relative to that pilot. Run these commands from the repository root.

```sh
verify=game/bench/access-pairs/verify.py
python3 -B "$verify" --study exits
python3 -B "$verify" --study intermediate
```

For a replay on Bun 1.4.4 use the [snapshot recipe](README.md) to reconstruct the fixed engine and both candidate pilots. A concurrent change landed between the final freeze and the commit. The recipe applies just the policy patch from `4fc6c32d4` to `bf6001b2e`.

```sh
study=$(mktemp -d)
bash game/bench/access-exits/prepare.sh "$study"
python3 -B "$verify" --study exits --base "$study/fixed/game" \
  --after "$study/final/game" --seed exit-v1-reboot-v1-bonus-archer-bonus-ken-0
python3 -B "$verify" --study intermediate --base "$study/fixed/game" \
  --before "$study/first/game" --after "$study/final/game" --seed exit-v1-reboot-v1-bonus-archer-bonus-ken-0
```

Omit `--seed` and its argument to replay a full comparison. These commands check every outcome, behavior count, first difference and trace digest. CPU time varies on replay.
