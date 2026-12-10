# Hard Skirmish replay review · December 9, 2026

The largest remaining opportunity for the Corp is on the centrals. Of 40 losses, 17 ended on HQ, 17 on R&D, five on remotes and one on Archives. **25 of the 34 decisive HQ and R&D breaches went through servers with at least two pieces of ice.** At the winning steal, 12 of 17 HQ hands held multiple agendas. The Twinning, Cupellation or Conduit was installed in 18 of the 34 games. A useful next comparison would price repeated accesses over the whole Runner turn against an earlier scoring attempt or a way to move agendas out of HQ. The Corp finished 12 losses on zero points.

## What we reviewed

The read-only production sample covers 102 completed fixed Hard Skirmishes with activity since release 202, the first release with the previous planning changes. They spanned 47 distinct pairings, 27 Corp lists and 28 Runner lists. There were 24 distinct human seat owners, one with 20 games. We excluded puzzles, story games, Heist, Adaptive and unfinished games. Only the branch leading to the recorded result counted.

| AI seat | Wins by points | Wins by flatline | Human concessions | Losses by points | Losses by flatline |
| --- | ---: | ---: | ---: | ---: | ---: |
| Corp | 7 | 3 | 6 | 40 | 0 |
| Runner | 13 | 0 | 3 | 17 | 13 |

We restored the legal offers, rebuilt observation history and compared the action with the recorded move. The policy at `f3c596d7` reproduced all 5,129 Corp and 4,885 Runner decisions. Each bot received its seat view, registered card counts and the original private sample for close choices. Only the evaluator could restore the hidden board. Holding history fixed, the revised policy chose differently at 25 menus in seven Corp games and 37 menus in 12 Runner games. Repeated opportunities in one game are dependent.

## What changed at the table

* **Remote contests.** In 13 ordinary installs into existing remotes, a steal would win and the Corp had no immediate score. Six choices changed, including all five that led to a winning steal. In one, a cheaper agenda to lose still let the Corp try for a score. The sixth originally scored after the Corp added ice. The one-card estimate can miss a defense the Corp could add later in the turn. It uses a one-third chance of an affordable answer as the cutoff, or one-half for a score worth the winning points.
* **Crowded HQ.** In two games the Corp never spent a counter on a stolen Next Big Thing. From the first opportunity, both new lines shuffled down to one agenda and kept options for the two remaining clicks. One kept both a tag operation and its damage payoff. There were 18 changes to this ability on the recorded branches because an unspent counter remained available.
* **Run costs.** In one game, six unsuccessful attacks on HQ gave the Corp 12 credits. The route budget counted Debbie's credit but the encounter budget omitted it. All six menus now start the Leech-assisted break. Playing out the first reached three HQ cards without a steal. In two other games, one extra credit before a run or declining paid multiaccess covered Magistrate Revontulet. Both restored positions ended in an immediate winning steal without an intervening Corp choice.
* **Retaliation.** Measured Response ended seven of the 13 Runner flatlines across three Corp identities. In six, a nonwinning steal activated threat 4. In two, The Basalt Spire supplied another hit. We resumed each fatal turn from a decision with the actual board and Runner memory, replacing the human with a Hard Corp starting with fresh memory. Against the previous Corp, survival through the next Corp turn rose from three to six of seven. Against the revised Corp it rose from one to six. The remaining loss involved two unseen copies.

These are local interventions. An earlier change can keep a pilot from reaching the same position. Some surviving Runners gave up points, and the Corp could still win later.

We also tried reserving grip for Bladderwort before a tagged damage operation. False Lead left too few clicks in one loss. In the other, drawing instead of running left the Corp enough money for a stronger combination. Survival against the previous Corp fell from one of two to zero. We dropped that change.

## Fresh matched deals

Each comparison changed one Hard pilot against the same opponent at `f3c596d7`. Both seats received their starting lists. We used the same engine, shuffle and policy sampling rule in each pair. The evaluator compared decisions on the baseline path and replayed the deal with the new pilot if they diverged. The two seats share the baseline deals.

| Sample | Deals | Corp wins before → after | Recovered / lost | Runner wins before → after | Recovered / lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Replay pairings | 1,128 | 634 → 639 | 22 / 17 | 494 → 509 | 23 / 8 |
| Presets and Worlds | 2,523 | 1,258 → 1,271 | 35 / 22 | 1,265 → 1,268 | 39 / 36 |
| Combined | 3,651 | 1,892 → 1,910 | 57 / 39 | 1,759 → 1,777 | 62 / 44 |

Both sides gained 0.49 percentage points. Approximate 95% intervals from paired win differences span −0.03 to +1.02 points for the Corp and −0.06 to +1.05 for the Runner. These results leave the overall gain uncertain. The Corp earned 35 more flatlines, won 17 fewer games on points and lost five more to exhaustion. The Runner suffered 14 fewer flatlines. Human opponents may respond differently.

The private sample used 24 new deals per distinct pairing with seeds `dec9-pairs/i/j`. For the public comparison, combine `library` and `worlds2026().decks` in insertion order, deduplicate by identity and sorted card counts, and take every third pairing starting at zero in the Corp-major product of 86 Corp and 88 Runner lists. Use `dec9-public/0/j` with the original zero-based pair index and no policy salt. This includes cross-format practice games. No match IDs, recordings or private decklists are included here.

## Checks

The build, TypeScript, rules and translation checks and release history passed. Of 2,603 tests with local PostgreSQL, 2,600 passed on the first run. Three server tests hit their 20-second timeout. All 22 tests in those three files passed on a serial rerun. The restarted local server returned the current rules version and served the matching browser bundle. The only player-facing text change is a translated release note. No controls or layouts changed.
