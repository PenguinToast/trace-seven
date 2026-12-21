# Can planning several runs improve Runner wins?

[A win and a loss on NetrunnerDB](choices.md) · [What happened after the first pick](follow-through.md) · [Comparison with the deployed game](deployed.md)

## Results

**The longer search changed how the Runner attacked. We could not show that it improved the win rate in either panel.** The Runner won 44.5% → 44.8% of NetrunnerDB deals and 47.1% → 47.2% of Reboot deals. In the one-visit comparison, both variants won 99 of 240, with different Runner choices in only 19 matches.

| Comparison | Wins before → after | Won only after / only before | Change in percentage points (95% interval) |
|---|---:|---:|---:|
| NetrunnerDB, 960 fresh matches | 427 → 430 | 15 / 12 | +0.31 (−0.80 to +1.46) |
| Reboot, 870 fresh shuffles | 410 → 411 | 15 / 14 | +0.11 (−1.16 to +1.41) |
| One → three visits, 120 NetrunnerDB | 43 → 42 | 0 / 1 | −0.83 (−4.57 to +2.29) |
| One → three visits, 120 Reboot | 56 → 57 | 2 / 1 | +0.83 (−3.09 to +5.15) |

The first two rows measure the whole Runner update. The last two isolate the ability to look past the first run. Both variants use the same rules, estimates and threshold for replacing the ordinary decision. Only `maxVisits` changes. Before comparing, we reserved ten shuffles in each NetrunnerDB group and five for each of 24 Reboot Runner decks. We preferred unseen matchups and less represented identities, breaking ties by a hash of the seed. These are [paired score intervals](../nrdbHoldout.py) on the win rate difference by deal.

On NetrunnerDB the selected-card group won 214 → 215 of 480. The rest won 213 → 215. By Corp group the changes were +4 wins against glacier, +1 against rush and −2 against the remainder, each out of 320. In Reboot the presets gained five wins and the trial decks lost four. Against Replicating Perfection the Runner won 10 → 12 of 42. Kit won 25 → 24 of 45 and Adam won 47 → 45 of 69.

In both Adam games where a win became a loss, the first change was the decision to jack out.

- In `multirun-proof-v1-bonus-iris-bonus-adam-0`, both Runners stole three points on turn 11. The new Runner left Archives and drew before attacking the remote. It arrived with one click instead of two and missed the old Runner's R&D steal on turn 12.
- In `multirun-proof-v1-reboot-precon-22-reboot-precon-14-0`, on turn 6 the new Runner left one unprotected remote to visit a face-up Dedicated Response Team in another. It left the asset installed. The old Runner also checked R&D that turn and later won with steals at HQ.

We later [isolated the Iris decision](../access-pairs/iris.md). Both branches began turn 12 with identical clicks, cards and credits. Revealing the discard on turn 11 changed where Adam used his compulsory first run. In the [second loss](../access-pairs/detour.md), Adam had underestimated the cost of trashing the asset by one credit. These two losses do not establish a systematic regression for Adam.

### How often did the new choices matter?

A forecast can endorse the ordinary decision. Count an override only when the selected action key differs from the ordinary recommendation on the **same menu**. Separately, `firstDifference` records whether a game ever diverged from the stock Runner's choices and whether that first difference carried a plan. An updated single-run estimate can also change a decision. None of these counts isolates the effect on winning.

| Count | NetrunnerDB | Reboot |
|---|---:|---:|
| Games where all Runner action keys matched stock | 823 | 740 |
| First difference with a multiple-visit plan | 57 | 81 |
| First difference with a one-visit plan | 27 | 44 |
| First difference with no plan annotation | 53 | 5 |
| Games with a multiple-visit plan anywhere | 78 | 102 |
| Games with a multiple-visit override anywhere | 66 | 86 |
| Multiple-visit decisions that overrode / matched the ordinary choice | 89 / 51 | 127 / 97 |

On NetrunnerDB, among the 57 games where a multiple-visit plan was the first difference, three became wins and four became losses. In the corresponding 81 Reboot games seven became wins and seven became losses.

Count follow-through once per turn from the first multiple-visit plan, including a run in progress. The visit count is the maximum across the Corp replies considered. Reaching a goal means making a successful run to a server the plan accepts under at least one reply. A shorter route counts too. A run can succeed without seeing an agenda or even accessing a card. A deliberate jack-out can help a later attack.

| Multiple-visit turns | NetrunnerDB | Reboot |
|---|---:|---:|
| Total | 94 | 130 |
| Reached a goal server on a later run | 80 | 115 |
| Reached one only on the first run | 3 | 3 |
| First arrival needed more visits than projected | 3 | 1 |
| Never reached one | 11 | 12 |

The successes include late arrivals. Of the 11 NetrunnerDB misses, nine tried a later attack on a goal and failed, one switched targets and one made no further run. Seven saw a rez. In Reboot the 12 misses included five failed attacks, two switches, four with no further run and one win elsewhere. The board and the objective can change after the first pick. See the [same-position replays](follow-through.md) for the effect of shortening the search **at** a changed decision.

### What changed across whole games?

| Count before → after | NetrunnerDB | Reboot |
|---|---:|---:|
| Turns with two or more runs | 3,366 → 3,370 | 3,270 → 3,300 |
| Successful later runs | 3,730 → 3,732 | 3,870 → 3,873 |
| Steals on later runs | 637 → 655 | 764 → 774 |
| Steals on later runs starting at remotes | 82 → 91 | 116 → 125 |
| Repeat runs at the same server | 921 → 959 | 964 → 968 |
| All steals | 2,319 → 2,321 | 2,507 → 2,502 |
| All remote steals | 593 → 590 | 614 → 624 |
| Eligible agenda windows | 2,676 → 2,625 | 2,449 → 2,452 |
| Corp scores in those windows | 1,718 → 1,701 | 1,613 → 1,608 |
| Uncontested scores in those windows | 1,107 → 1,111 | 951 → 936 |
| Blind remote attempts with no agenda | 1,071 → 1,065 | 868 → 867 |
| Flatlines | 81 → 80 | 49 → 48 |

Later runs start after another run that turn. Repeat runs start at a server already attacked that turn. We attribute steals to a successful run until the next run, Runner action menu or turn. [Remote windows](../uncontested-remotes.md) count each installed agenda the Runner could attack from a menu, once per turn. A score counts when the Corp scores that copy there on the following turn. The games can present different opportunities.

On NetrunnerDB later runs starting at remotes gained 0.94 steals per 100 games (95% interval +0.21 to +1.77), while total remote steals fell by 0.31 (−1.88 to +1.25). In Reboot total remote steals rose by ten, while HQ and R&D lost seven each. Much of the change looks like a shift in **when and where** the Runner steals. Count intervals resample whole seed pairs 10,000 times. These are exploratory comparisons with no correction for multiple outcomes.

### Cost of deciding

| Runner time in milliseconds, before → after | NetrunnerDB | Reboot |
|---|---:|---:|
| CPU per game, all decisions | 137 → 322 | 123 → 318 |
| CPU per action menu, 95th percentile | 5.93 → 13.74 | 6.34 → 15.34 |
| CPU per action menu, 99th percentile | 14.81 → 27.46 | 16.07 → 30.76 |
| Updated elapsed per action menu, 95th / 99th percentile | 11.81 / 25.66 | 13.98 / 30.98 |

These timers bracket the Runner's decisions and exclude board projection, application, observation and Corp decisions. Action menus are Runner decisions during the action phase with clicks left. CPU includes all process threads, even concurrent compilation and collection. We used Bun 1.4.4 with one thread each for the two optimizing compilers and garbage collection marking. The updated panels overlapped and host load varied. The reported cost includes runtime and workload differences. See the [matched menu comparison](../run-sequences.md) for a separate timing check on identical decisions.

## Study design

We reserved these opponents and shuffle seeds before comparing the two Runners. For each deal we kept the Hard Corp and the game engine at `e54f24719`. The Hard Runner changed from that revision to `4cc86b8b4`. Both Runners knew the registered Corp card counts. They could learn the ice positions through play. Observers recorded decisions and events without feeding any results or hidden card identities to either player.

- **NetrunnerDB** supplied 960 pairs from 1,920 distinct public lists dated 2013–2026, covering 56 Corp and 31 Runner identities. We used the [previous remote study's](../uncontested-remotes.md) archive and filters. Exclude 49,682 earlier registrations, including both crossed panels, and 174 local fixtures. Also exclude a deck if shared copies with an excluded or selected deck on that side reach 80% of their mean deck size. Require at least eight ice or three breakers, at most 55 cards, and publication years at most one apart. Omit Kit and Adam. No historical Replicating Perfection list made this sample.
- Six Corp groups each face 80 Runners with a selected card and 80 without. Glacier has at least 16 ice including four costing at least five. Among the rest, rush has at least four agendas requiring at most three advancements. Split both groups and the remainder by the presence of a [listed steal or server tax](../nrdbIce.py). This describes deck composition. Actual lines of play vary.
- **Reboot** uses three fresh shuffles of each of 210 preset and 80 trial matchups. These decks include Adam, Kit and Replicating Perfection and were already available in development.

The selected Runner cards can make a later run easier, reward repeat access, or require visits to several servers. We looked for Apocalypse, Chain Reaction, Conduit, Datasucker, Deep Dive, Desperado, Encore, Exploit, Lamprey, Leech, Medium, Nerve Agent, Notoriety, Quest Completed, Security Testing and The Turning Wheel. This list affects sampling only. A selected card need never reach play, and both groups can find sequences.

The holdout concerns policy tuning. An earlier engine smoke test used the archive. The similarity filter favors unusual decks, and 486 of 960 public Runners are Criminal. Results measure these matches against one computer opponent. The selected mix and Reboot preset repeats limit inference about other decks and human play.

We stopped two partial runs without inspecting their outcomes. Independent rules checks found a missing event cost, distinct states that could be merged, and income from counters being skipped. A separate development replay found a line that relied on the Corp spending its whole bank on an optional trace. We corrected these issues, froze both Runner variants and started each comparison from scratch. The committed `passage.ts` adds a generator return type to the frozen source. Its executable code is unchanged.

## Reproduce the paired comparison

[deals.jsonl.gz](deals.jsonl.gz) includes the complete deck registrations and seeds. [results.csv.gz](results.csv.gz) has a row per deal and pilot. `one` rows identify the 240 reserved deals used to isolate the planning horizon. CPU totals are in microseconds. `traceDigest` covers both sides' decisions, scores and sequence annotations in the new runs. The stock runs omitted this digest.

From the repository root, print the results and check the seed pairs and counts.

```sh
python3 -B game/bench/sequences/verify.py
```

With the game's dependencies and Bun installed, make temporary copies of the two revisions and a third that changes only the visit limit. This leaves the checkout untouched.

```sh
study=$(mktemp -d)
mkdir "$study/before" "$study/after" "$study/one"
git archive e54f24719:game '*.ts' '*.mjs' '*.json' | tar -xf - -C "$study/before"
git archive 4cc86b8b4:game '*.ts' '*.mjs' '*.json' | tar -xf - -C "$study/after"
git archive 4cc86b8b4:game '*.ts' '*.mjs' '*.json' | tar -xf - -C "$study/one"
file=ai/runner/runSequence.ts
sed 's/const maxVisits = 3/const maxVisits = 1/' "$study/after/$file" > "$study/one/$file"
python3 -B game/bench/sequences/verify.py \
  --base "$study/before/ai.ts" \
  --full "$study/after/ai.ts" \
  --one "$study/one/ai.ts" \
  --seed multirun-v1-ff6b35487cfa92f77bb5
```

Remove `--seed` and its argument to replay all 3,900 games. Replay checks the winner, turn count and flatline for each game. It does not reproduce the CPU measurements. The linked follow-through and deployment checks cover decisions in more detail.
