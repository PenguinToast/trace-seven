# Is the Runner better at deciding when to jack out?

The Hard Runner can now ask, **“If I take this access, can I still afford the steal on my next run?”** It can learn what's in Archives for free, jack out before a compulsory trash to keep two economy events playable, or change targets after a reveal. It compares both exits using the same clicks, credits and cards across up to three visits this turn. Each possible reveal comes from the Runner's observations and the registered list.

## Does it help the Runner win?

**The Runner stole from two different servers on the same turn more often. Its win rate is still about 44%.** On the preselected mix of historical NetrunnerDB and Reboot decks, the weighted rate changed from 44.25% to 44.21% on fresh shuffles. The 95% interval for the change is −1.43 to +1.32 percentage points.

| Against the same Hard Corp on the same shuffles | Original Runner wins | Revised Runner wins |
| --- | ---: | ---: |
| Historical NetrunnerDB · 343 games | 145 | 144 |
| Reboot · 870 games | 404 | 406 |
| NetrunnerDB with both lists previously untested · 100 games | 38 | 39 |
| Previously untested NetrunnerDB Corp against a reused Runner list · 299 completed games | 108 | 109 |
| All Reboot Adam · 575 games, including 69 in the Reboot row | 324 | 319 |

The two new-list samples are separate from the headline rate. Where both lists were new, 95 of the 100 Runners were Kit. The new Corp sample covered 58 Runner identities. One pair in that sample stalled under both pilots. See the [match report](matches.md) for deck selection, weighting, uncertainty and the unfinished games.

[Same-turn steals from two sites](steals.md) occurred in 57 of 1,213 primary games before the change and 68 afterward. This counts actual steals regardless of whether the Runner announced a plan. The [plans recorded before the first access](plans.md) show when the Runner intended both trips. After a first steal, some plans explicitly skip the second run.

### What did the extra access cost?

We also [replayed identical movement decisions](forks.md) where one pilot proposed leaving for another server. The original Runner accessed cards at both sites in two of the 63 primary cases. The revised Runner did it in 21. **Steals at the intended later targets fell from 24 to 18.** Counting all sites from that decision through turn end, the revised Runner stole four more agendas and suffered one new flatline. Each pilot eventually won 37 of those games.

In seven of those 63 decisions the revised Runner planned both accesses **before seeing the first card**. It reached both in all seven. The clearest mistakes came when it continued without such a plan. In one, the Runner spent six of its last seven credits on known R&D ice. That left too little for the original attack on HQ. The whole-game results above account for how often the Runner reaches such positions.

## The comparison that went wrong

On turn 13, Andromeda needed one point to win. She was already past the last ice on R&D, with two R&D Interfaces, 31 credits and three clicks left. The Corp had one credit. Should she look at three cards now, or jack out, run HQ, **pay through the same three ice again** and then see those cards?

Her registered opponent could not charge for a steal or afford to fire Snare! She could take the three accesses now and still run HQ if she missed. Any agenda would win immediately.

## Why the live Runner left

At decision 203 of `access-reboot-v1-reboot-precon-26-reboot-precon-8-2`, our [first implementation](../access-pairs/README.md) assigned values of 21.08 to leaving and 18.84 to continuing.

Those numbers answered different questions. For **HQ then R&D**, the solver could handle each possible single HQ reveal and value the final three-card breach as a whole. For **R&D then HQ**, it ran out of room to enumerate the R&D reveals. It counted just the value of the first breach. Even asking it to try Continue first produced that unequal comparison.

We checked how often this happened. In 48 Reboot games the first change from the original Runner was a new jack-out after the last ice. The search failed to produce a successor for at least one possible access card in 39 of those decisions. The existing access estimate considered three of those breaches unsafe. On the same 39 menus, the revised Runner continues in 34 cases and still leaves in five, including all three with a modeled flatline risk.

To reproduce that count, take the Reboot pairs in the [first results](../access-pairs/results.csv.gz) where the first different action changes to a jack-out. In the first implementation, count a menu once if there is no ice ahead and `afterAccess` hits `!done` during the first visit. For the revised choice, give it the first implementation's view, memory, lists and roll at that decision.

## Comparing the cost of leaving

| Situation | What the revised planner does |
| --- | --- |
| It finds a funded plan through the first breach | It can choose the next server after the reveal. |
| It wants to leave for a speculative attack | It substitutes Continue at this decision and tries to fit the proposed follow-up attacks into what's left of the turn. |
| Some outcomes or replies remain unpriced | It gives those branches the maximum possible value when testing whether to leave. If the comparison is still open, it keeps the ordinary recommendation. That lets Andromeda take her three accesses here. |
| It has a certain win, a priced safe exit from a flatline risk, or already preferred leaving to avoid a known cost | It can still jack out when the detailed continuation is inconclusive. |

The [comparison](../../ai/runner/exitComparison.ts) reuses the same modeled moves, payments and observations. Its optimistic estimate applies to the proposed follow-ups in their visit order. It says nothing about other attacks or later turns. It can preserve a poor Continue when a hidden server is dangerous or the budget runs out. Known payments also don't guarantee that leaving will be profitable.

### What happens after a miss?

We replayed Andromeda's choice and reordered only unseen cards in R&D. The seat view, memory, registered counts and policy roll were identical at the decision in all six replays. The first implementation jacked out in all three variants. The final Runner continued in all three.

| What she saw after committing | What the final Runner actually did |
| --- | --- |
| Three misses, as in the recorded game | Trashed one for free. A second run on R&D saw one new card and won. |
| Three misses with nothing to trash | Collected three credits at Archives, accessed HQ with 36 credits left and used Emergency Shutdown on its ice. Won on turn 14. |
| An agenda | Won on the first access. |

The revised Runner kept the first access by declining to override Continue. It planned again after the reveal. The [earlier challenge](../access-pairs/challenges.md) tests cases where it explicitly finds a pair before the reveal.

Run the [three variants](andromeda.mjs) with the fixed engine, first implementation and final game directories as arguments.

On the same 1,213 fresh primary shuffles, the first implementation won 44.10% of games after weighting. Comparing both exits on equal terms brought it to 44.21%. The two versions made different choices in 122 games. At their first disagreement, the revised Runner stayed on a run the first implementation had left in 120 cases. From there to turn end, steals across those 120 games totaled 44 either way.

## Rechecking Adam

Against [Iris](../access-pairs/iris.md), checking Archives did more than give Adam a free chance at an agenda. Once he knew the discard, he spent his compulsory first run next turn on R&D. He could afford the current turn's remote steal under all 18 possible reveals. The revised Runner wins 8–2 on this deal and still jacks out if a known damage trigger would threaten his decoder.

Against [Near-Earth Hub](../access-pairs/detour.md), Adam left a safe remote for a known asset. He had four credits. A rezzed upgrade raised the trash cost to five. Fixing that price alone eliminated the detour. The revised Runner wins 7–1 on this deal.

Against [Gandiva](../access-pairs/fresh-adam.md), Adam would have to pay for a trash if he accessed Sundew now. He leaves, plays both copies of Sure Gamble, returns to trash it and finishes the turn with eleven credits. In the full replay he wins 8–6 on turn 24. These games are now development cases.

In the [first lost Adam win on the fresh shuffles](adam.md), leaving to play Sure Gamble had a different cost. Adam ended his turn two credits richer, with two cards in grip. At three cards he could have denied a rezzed asset its draw **and** kept an outstanding agenda from getting cheaper to score. He even had a way to leave, play the event and preserve the larger grip. The planner still misses that value when choosing how to end the turn. We kept this case out of tuning.

## Playing the update

Searching both exits takes time. Across 917 varied menus, the median Runner decision went from 0.93 to 1.12 ms. On a sample of 101 difficult jack-out decisions, the 95th percentile went from 4.67 to 22.73 ms. These [timings](development.md) measure the pilot alone on a laptop.

The [local build check](service.md) tests what the game actually serves. The [deployed match checks](deployed.md) compare the study versions to the current engine and both current pilots. Each match study had one secondary deal stall for both pilots. Separate Skirmish fixes now let both games finish. The weighted rates are from the frozen comparisons, and the stalls remain in the data.

## Reproduce

Run these commands in `game/` to prepare the three versions used in the match studies and replay Andromeda's decision.

```bash
study=$(bash bench/access-exits/prepare.sh "$(mktemp -d)")
FIXED="$study/fixed/game"
FIRST="$study/first/game"
FINAL="$study/final/game"
./with-bun bun bench/access-exits/andromeda.mjs "$FIXED" "$FIRST" "$FINAL"
```

Both studies keep the engine and Corp fixed. Both Runners get the same seat view, including the observable fact of whether they have accessed a card with a trash cost this turn. The first implementation is `6bf3ee631`. The second experiment froze before a concurrent change to Corp install destinations. Its exact sources are `bf6001b2e` with the policy patch from `4fc6c32d4`. One function parameter annotation was corrected after the freeze. Both Bun and TypeScript produced identical JavaScript for that file before and after the correction.
