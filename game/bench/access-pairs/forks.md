# Can the Runner keep this access and still reach the next server?

The new planning branches increased turns with an access at both servers from **11 to 19** in 62 main decisions. The Runner reached both servers and stole at the later goal in 13 of those 19. It still gave up valuable accesses. Eventual wins fell from 37 to 35 compared with either the old policy or the control.

## Main results

There were 20 qualifying decisions among 343 disjoint NetrunnerDB pairs and 42 among 870 Reboot pairs. All started where the old Runner wanted to leave. The control has the same card estimates and other changes as Updated, with the new branches through uncertain reveals disabled.

| From the decision to turn end | Baseline | Control | Updated |
| --- | ---: | ---: | ---: |
| Chose Continue | 0 | 25 | 34 |
| Explicitly planned both accesses | 0 | 7 | 15 |
| Planned and accessed both | 0 | 7 | 14 |
| Successful first run | 0 | 21 | 30 |
| Accessed a card there | 0 | 20 | 29 |
| Stole there | 0 | 1 | 1 |
| Attempted the later goal | 62 | 53 | 54 |
| Successful at the goal | 56 | 48 | 49 |
| Accessed the goal | 56 | 48 | 49 |
| Stole at the goal | 24 | 23 | 24 |
| Successful at both | 0 | 12 | 20 |
| Accessed both or won on the first breach | 0 | 11 | 19 |
| Accessed both in consecutive runs | 0 | 11 | 17 |
| Accessed first and stole at the goal | 0 | 7 | 13 |
| Total agendas stolen | 31 | 32 | 33 |
| Total points gained | 60 | 59 | 62 |
| Total credits left | 392 | 434 | 398 |
| Wins this turn | 12 | 11 | 12 |
| Eventual wins | 37 | 37 | 35 |

On the 34 decisions where Updated continued, both Runners stole at the later goal on **the same 15 turns**, taking 18 agendas there with matching titles. Over all 62 turns Updated missed seven later accesses Baseline got. It stole two more agendas elsewhere but gained only one eventual win and lost three. No Runner won on the first breach or flatlined on the forked turn in these three arms.

## Other matchups

Each cell gives Baseline / Control / Updated. The first two rows make up the main table.

| Panel | Decisions | Both accesses or first win | Turns with a later goal steal | Agendas stolen | Eventual wins |
| --- | ---: | --- | --- | --- | --- |
| Disjoint historical | 20 | 0 / 1 / 4 | 5 / 4 / 5 | 5 / 4 / 5 | 15 / 14 / 14 |
| Reboot | 42 | 0 / 10 / 15 | 19 / 19 / 19 | 26 / 28 / 28 | 22 / 23 / 21 |
| Crossed historical | 28 | 0 / 2 / 3 | 12 / 10 / 10 | 15 / 13 / 13 | 18 / 20 / 19 |
| Extra Adam | 71 | 0 / 8 / 19 | 18 / 18 / 18 | 22 / 26 / 26 | 46 / 49 / 53 |

Continuing **did cost steals** in the crossed panel. Updated continued ten times, gained no later steals and lost both that Baseline got. One was an immediate win at the first server. The other, `access-cross-v1-280dc6c6d736d678307c`, added no points that turn. In the 36 extra Adam continuations, both policies stole at the later goal in the same ten cases.

## What if the Runner ignored its own jack-out?

In the 28 main cases where Updated still left, forcing it to continue yielded ten two-site accesses and four immediate wins. It lost three later steals and gained one. Total agendas stolen rose from 12 to 17 and eventual wins from 17 to 22, with six gains and one loss. In the 35 retained extra Adam cases, forcing reduced total steals from 11 to 6 and wins from 28 to 26.

- At decision 256 of `access-reboot-v1-bonus-next-bonus-adam-2`, Adam has six points and faces a rezzed Jackson Howard. Leaving keeps 11 credits for the HQ attack that wins. Forced to continue, Adam pays two to trash the asset and spends the rest of the turn building up.
- At decision 181 of `access-reboot-v1-reboot-precon-18-reboot-precon-4-1`, the Runner leaves R&D with three credits to remove Caprice Nisei elsewhere. When forced to continue it pays two credits and a power counter to pass Wall of Thorns and wins on the second R&D card. The possibility of accessing two cards mattered before the choice. Their identities were unknown.

These small groups measure effects at specific decisions. [Whole-game results](matches.md) cover how often the pilots create or avoid such positions. [Two other replays](examples.md) compare the control with the updated planner.

## Choosing positions

Before comparing policies we specified a rule based on the old Runner's choice. Scan each of the 2,336 [registered deals](deals.jsonl.gz) once. Take the **first** movement decision where both continuing and jacking out are legal, the old Runner jacks out, its plan spans at least two visits and at least one intended final server differs from the current one. Keep all those other intended servers as the goals. Decisions to repeat the same run without another goal fall outside this study.

The choice of position and goals uses only the seat view and the old recommendation. Neither the identity of an unrevealed card nor the result of the first run determines inclusion. These same deals appear in the whole-game comparison. Cross-pairings reuse decks and the separate Adam panel deliberately oversamples one identity.

## What changes at the decision

Both seats play Hard with registered deck counts and seeded variation. All arms use the engine and Corp from `970b84768` with one addition to the Runner's view. It reports whether the Runner has already accessed a card with a trash cost this turn. The old Runner plays up to the decision. Every arm must agree on the Runner's view, memory and action history at that point.

- **Baseline** keeps the old Runner throughout.
- **Updated** switches to the Runner at `6bf3ee631` for the rest of that Runner turn. The old Runner resumes afterward.
- **Control** makes the same switch but skips the new search branches through an uncertain access or a card revealed on first success. The other card and decision changes remain, including the ability to plan beyond a breach with predictable costs. This comparison isolates those branches on the same positions.
- **Force** tests decisions where the updated Runner declined to continue. It sees only the legal Continue option for this prompt. The normal menu returns on the next prompt. It can still stop or choose a different target later.

All 161 baseline replays matched their independently recorded Runner action keys and game summaries, including the four decisions where the new trash-cost flag was already set. All branches finished. Gains and losses measure the effect of replacing part of a turn in these selected positions. They include revised later choices, information acquired and changed outcomes of random effects.

## Counting results

- **First** refers to the ongoing run. **Later** requires another run this turn and a goal named before the fork. We count successful runs by their final server, accessed cards and steals by their origin. An access on a replacement breach cannot count as a second run.
- **Both or first win** counts a card accessed at each site or the engine declaring a Runner win on the first breach. A win does not require making an unnecessary second trip.
- **Planned both** requires a multi-visit itinerary at this very decision. Its displayed sequence must finish the ongoing run with access and later access one of the original goals. Continuing toward another ice with a plan to jack out later is insufficient.
- **Access** includes batched cards in Archives. We also count individual log receipts and physical cards not accessed before in the match. A previously unaccessed card can already be known. An empty breach may be successful without yielding any card.
- Turn outcomes start at the fork and end with the Runner's turn or the game. **Eventual win** plays out the rest of the game with the same policies in both arms.
- A forced continuation tests the cost on this shuffle. A hidden card that turned out to be harmless or lucrative was still unknown at the decision. A worse result on one branch alone cannot establish that leaving was the right choice.

## Reproduce

From the repository root, the first command summarizes the [archived decisions](forks.jsonl.gz). To replay, prepare `$study/before` and `$study/after` as in the [whole-game comparison](matches.md#reproduce), including the shared seat projection. Make a separate copy of the updated pilot with one change to the branches marked `joint`.

```sh
python3 game/bench/access-pairs/fork_report.py

cp -R "$study/after" "$study/control"
python3 - "$study/control/ai/runner/runSequence.ts" <<'PY'
from pathlib import Path
import sys
source = Path(sys.argv[1])
text = source.read_text()
condition = 'if (!scope.explore || scope.immediate) continue'
assert text.count(condition) == 1
source.write_text(text.replace(condition, 'continue'))
PY
python3 game/bench/access-pairs/fork_report.py --stock "$study/before" \
    --updated "$study/after" --control "$study/control"
```

Append `--all` to check all registered deals for missing decisions. Append `--seed SEED` to inspect or replay one pair. Each step records the decision number, available credits, hand size and selected label. Each access records the origin, title ID and whether this is the first time that physical copy was accessed.
