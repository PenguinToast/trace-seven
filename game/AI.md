# Playing unfamiliar decks

Skirmish, campaign opponents and hints use the [same decision code](rust/ai/src/lib.rs). The [two-sided neural player](bench/neural/README.md) runs offline. For older evaluations and their reproduction steps, see the [AI studies](AI-archive.md). For decks to play now, see [Faction sparring](SPARRING.md).

| Setting | Opponent | What it knows |
| --- | --- | --- |
| Easy | Apprentice | Its own seat’s information |
| Medium | Operator | Its own seat’s information |
| Hard | Architect | Its own seat’s information and, **only in Skirmish**, the opposing starting card counts |
| Hint | A fresh recommendation | The requesting seat’s view and own list, with no saved bot memory or opposing list |

### Forecasting a move

Choose the next action from the engine's [seat observation](rust/rules/src/observation.rs).
Keep physical handles and deck order outside policy code. Opponent hand
inspections must use the [same visible ordering](rust/rules/src/visibility.rs)
for eligible cards and actions. Permuting the opponent's hidden cards
must leave the observation and policy choice unchanged.
Use its quoted price, targets and effects for an offered action. For a future
play, pass the hypothetical changes to [the rules](rust/rules/src/play.rs).
For example, a tag paid now can turn off the next attack. A missing private
fact leaves that line uncertain. Recheck the actual menu after each decision.

Card definitions own the [combat outcomes](rust/cards/src/combat.rs),
[income](rust/cards/src/economy.rs) and [run instructions](rust/cards/src/run.rs).
The policy chooses which lines to explore, how likely the opponent is to
respond and what a gain is worth. Keep estimates separate from costs and
printed amounts, including when adding a card to a strategy.

Before spending clicks on setup or income, check whether a legal play
or activation wins immediately. A Corp ability can put its source in the
score area or add counters to a scored agenda. For a counter gain, apply
the [scoring rule](rust/cards/src/behavior.rs) to that copy before and
after the gain. A second counter on one agenda can be worth less than
the first counter on another copy. Plans and rankings use the same
[point difference](rust/ai/src/lib.rs).

The [Corp scoring schedule](rust/ai/src/corp/schedule.rs) tries the
fewest advances needed now to score and reuse a defended remote next
turn. Reserve the rez cost once, count scoring income only after scoring
and spend each acceleration card at most once across both agendas.
The [follow-up tests](rust/ai/src/corp/tests/score_again.rs) also check
when an early advance would expose the agenda without speeding up a win.

On its last click, Hard Corp can [draw a known agenda](rust/ai/src/corp/breach/forecast.rs)
even with a full HQ if stealing it from R&D would win without an extra payment.
The strongest forecast attack on either central must drop from certain victory
to a chance of missing. This exception requires a fixed HQ limit large
enough to keep every agenda and no winning set of agendas in Archives.

During a direct run on HQ, Hard Corp can use an [optional shuffle](rust/ai/src/corp/breach.rs)
to move a winning agenda into R&D. It considers the Runner's current
resources, steal restrictions and net points. For multiple accesses it
combines only free steals. After each pick it checks the remaining offers
again, leaving cover in HQ once the breach can no longer win the game.
Recovering cards from Archives is a separate decision.

When a run lets the Corp [put a card from Archives on top of R&D](rust/ai/src/corp/optional.rs),
it can replace the next mandatory draw. With no agenda in HQ or installed,
Hard skips operations that only add to an already ample bank when a fresh
draw is safe and the payout would not materially improve defense. It can
still use one to cover an R&D access or buy another turn before deck-out.

When comparing routes, feed only the rows that will fire, in order, to
[`Sequence`](rust/rules/src/observation/row.rs). An earlier tag can enable
the next damage instruction. A broken or replaced tag cannot. A hypothetical
installation can use printed rows while the real encounter uses its visible
grants and replacements. For costs after the run, use the Runner's quoted
tag removal price and exclude unused run credits.

With R&D empty, Hard Runner [checks the mandatory draw](rust/ai/src/runner/exhaustion.rs)
before planning income. A run can give the Corp a chance to refill R&D.
If the Runner can wait safely, it takes basic credits or draws enough
cards to survive known damage. It checks again after each click. A
forced draw or a winning steal can end the game sooner. A visible
score or final countdown can give the Corp time to act first. Hard
values removing a recurring refill throughout the game. With at most
one card left, it prioritizes an exposed refill when it
can pay for removal, survive the reactions and cover the next start
window. The approach and access spend the trash fee before reserving
pool credits for repeatable net damage prevention.

The [visit planner](rust/ai/src/runner/closing/visits.rs) counts attacks and
breaches separately. A failed HQ run leaves first-breach access available.
When pricing another run after jacking out, settle exit effects first,
discard temporary credits and charge the new route from the outside.
Keep only the objective in memory and check the next offered attack again.
Hard uses the [visible subroutine and its triggers](rust/ai/src/runner/trace_passage.rs)
to compare the destinations reached by breaking and by letting it fire.
When firing would redirect the run from another server to Archives, count
the full cost of keeping the original breach, including any installation,
boosts and final break. A cheaper breaker that prevents access cannot
deliver that breach. When breaking the only printed row would cause the
redirect, Hard lets the Corp cycle HQ instead. That keeps the run on
course but can change both HQ and the top of R&D. A bypass avoids both
effects. Reassess a replacement damage row for survival.

Before spending clicks on a break, [check the whole route](rust/ai/src/runner/directives.rs).
A bioroid's printed break can cost more clicks than the Runner would
have left. When the run can end safely and the inner ice would stop it
anyway, save the clicks for other actions.

For full breaks compare the price with the combined damage of the
remaining subroutines. Consider funded heap installs and repeated
boost-and-break abilities alongside automatic breaks. Keep the option of
giving up access to survive or earn a separate reward for a successful run.

When a click spent during the run lets the Corp put a visible non-agenda
from Archives on top of R&D, count that card against the first access.
The [run estimate](rust/ai/src/runner.rs) and [winning hand search](rust/ai/src/runner/planning/dig.rs)
must both check which known or unseen cards the remaining accesses reach.
Check the actual crossing before refunds. A paid break, a bypass or a
trigger already used this turn can leave the original pile within reach.

During a run the [break planner](rust/ai/src/runner/planning/reserves.rs)
can leave damage unbroken to pay for known inner ice if the Runner can
survive the remaining hits and the expected access costs.

On a basic run, if the last guard offers only unconditional stops,
Hard Runner [checks the next movement decision](rust/ai/src/encounter.rs)
before spending to pass it. The estimate deducts the break, pass fees
and unprevented damage. It uses the remaining grip size without guessing
which cards survive. When the Runner would jack out anyway, it lets the
stop fire. Hosted tools, extra rewards and uncertain payments can leave
the decision to the usual encounter policy.

When an event changes one piece of ice, Hard Runner [prices the next
run](rust/ai/src/runner/benefits/events.rs) after paying for the event.
It checks the remaining guards and known steal fees again when picking
the target. A derez can open a route if the Corp lacks the credits or
required forfeit. Otherwise its value depends on what the Corp might
spend to defend that server again. For a visible winning steal, the
Runner can first visit unguarded HQ to unlock the event. It reassesses
after that access, which may change its grip or funds.

For a possible attack from a hidden grip, [`opening_run_price`](rust/rules/src/runner/install.rs)
holds the visible board fixed apart from the proposed ice placement. It
checks the known prerequisites and whether the Runner can survive the
additional damage cost. The policy estimates the chance that the card is
in hand. Only a live offer authorizes a play.

The [loop guard](rust/ai/src/visits.rs) remembers each seat's visible progress.
It can favor a legal exit when swaps repeat a layout, or try a different
copy target. A redirect can also repeat across several servers when the
Corp recovers its bids on the way back. If zero is the Runner's only
possible psi bid, the Corp can tie to let the run continue. Compare
the same source, server, visible board and funding before doing so.
Each extra card required to jack out matters until the Runner has too
few installed cards to pay. Never assume the Runner's hidden bid.
Replaying a committed choice records it unchanged. Human
play retains the full menu. The [copy rules](rust/rules/src/run/copying.rs)
separately check whether a mandatory copy chain has any way to finish.

[Older Adaptive games](ADAPTIVE.md) resume on Medium. The [server](rust/server/src/native/matches/bot.rs) supplies registered counts separately from the seat view. These include custom decks. The bot still has to infer hidden cards from observations. It never receives the deal seed, a hidden pile order or the contents of an unrevealed opposing hand. Even when a player can inspect the opposing deck, a hint does not receive that list.

## Where decisions are made

The [Rust server](rust/server/src/native/matches/bot.rs) asks the [native policy](rust/ai/src/lib.rs) for one move from the acting seat’s view. The TypeScript reference follows the same decision process.

1. [Memory](ai/memory.ts) records observations. [Context](ai/context.ts) builds lookups and estimates lazily for this decision. Use `x.face(uid)` for visible copies, including hosted cards and ice encountered during access.
2. [Policy](ai/policy.ts) evaluates legal actions and compares possible plans. [Choices](ai/choices.ts) handle prompts. [Intent](ai/intent.ts) connects a planned target to its resolving ability. Bind it to the source copy and check the offer again. If a target, price or window changes, reconsider from the live menu.
3. [Selection](ai.ts) handles tutor targets and repeated optional choices, then remembers the selected action. Hypothetical lines must leave seat memory untouched. On a rewind the server restores the observations for that branch.
4. [Browser hints](ui/table/useTableControls.ts) load the strategy module on demand. `recommend` calls the ranker with fresh memory. It can suggest a different move from a Hard opponent that has tracked the game or can see the opposing list.

| Decision | Shared code |
| --- | --- |
| What a deck can do | [Deck strategies](ai/decks.ts), [Corp](ai/traits.ts) and [Runner traits](ai/runner/traits.ts) |
| Installing and defending | [Corp actions](ai/corp/actions.ts), [installs](ai/corp/install.ts), [defense](ai/corp/defense.ts) |
| Building a rig or starting a run | [Runner actions](ai/runner/actions.ts), [cards](ai/runner/cards.ts), [targets](ai/runner/targets.ts), [choices](ai/runner/choices.ts) |
| Pricing ice | [Encounter costs for both seats](ai/encounters.ts), [Runner tactics](ai/runner/encounter.ts) |
| Pursuing a campaign objective | [Corp](ai/corp/mission.ts) and [Runner](ai/runner/mission.ts) mission decisions |

Keep scenario goals in [Corp strategy](ai/corp/strategy.ts) and [Heist decisions](ai/runner/heist.ts). A Heist prize can change the value of a breach. The same ice, passage costs and public threats should still receive the same estimates in other modes.

### Adding an effect

- Start with the [card authoring guide](engine/cards/README.md#public-estimates-for-bots-and-hints). Reuse the rule’s cost, trigger, modifier or [public hint](engine/cardHints.ts). Put a missing fact beside its rule, then consume it in the shared evaluator. Describe timing, payment and lifetime explicitly so combinations of known effects work across printings and decks.
- The engine determines legality and exact prices. Use structured action kinds, purposes, modes, targets and [encounter effects](engine/encounterData.ts). Price remaining subroutines on the actual ice copy in their current order. A translation, caption or change of artwork must leave the move and its supporting observations unchanged.
- For a reason with parameters, pass [`msg` or `named`](engine/messages.ts) to [`plan`](ai/shared.ts) with the visible card or server reference. The [hint panel](ui/table/DecisionPanel.tsx) translates `reasonMessage` in the active language. [Check the translations](TERMINOLOGY.md#reviewing-a-change) and switch languages with the hint open. Keep offline diagnostics and hidden information out of player messages.
- Reuse the traits above and [the browser’s generated hint data](ui/hintData.ts). The optional hint module needs public facts, while executable rules stay on the server. If a conditional reward is visible only inside a callback, set [`runnerPayoff`](engine/api.ts) beside it. Distinguish an extra Runner draw from a credit earned for drawing. A ranking hint by itself adds nothing to the available budget.
- Keep estimates local to a decision. Share observation reads when projecting a different hand or rig, and recompute costs that depend on the changed state. Restrict expensive searches to decisions where they can change the outcome. Compare decision time on matched menus and whole games, including the slowest percentiles. See the [Runner timing study](bench/sequences/README.md#cost-of-deciding) and [browser checks](COLD_LOAD.md).

## Finding combinations in Hard Skirmish

The [effect search](ai/search.ts) explores short sequences of projected decisions. Only an action on the live menu can start a line. The search tracks spent copies and timing restrictions as well as clicks, credits and grip. It defaults to 256 states and limits a line to eight steps. After one move, the pilot evaluates the next real decision. Project the small set of changing facts instead of copying a whole game.

- [Corp planning](ai/corp/discovery.ts) combines [scoring](ai/corp/scoreSteps.ts), [tags](ai/corp/tagSteps.ts), damage and [income](ai/resources.ts). A scoring line can consume the same credit or ability that a later rez would need. [Funded defense](ai/corp/fundedDefense.ts) weighs the cost of defending another server.
- [Runner planning](ai/runner/discovery.ts) prices the rig and remaining memory, then checks passage and the steal. [Installation choices](ai/runner/installEffects.ts) belong to a specific copy. An installed breaker keeps the chosen setting across the run. [Mid-run installs](ai/runner/reactiveInstall.ts) can use a matching tool from the stack or heap if the real ability and its cost permit it.
- [Drawing and searching](ai/dig.ts) start with the registered list minus accounted-for copies. The pilot checks whether a useful line is affordable after paying for the draw. [Draw probabilities](ai/drawOdds.ts) account for overlap and repeated titles. Unknown draws are estimates. A considered line can still fail against an unmodeled effect or a later change in the board.

### Revealed cards and planning the turn

[Revealed cards](ai/revealed.ts) track information available to one seat. A public movement can invalidate a remembered position. Use the [opponent estimate](ai/opponent.ts) for unaccounted copies and [sequencing](ai/sequencing.ts) to weigh when to draw. In offline comparisons, vary hidden cards while keeping the observations fixed and check that decisions agree.

### Planning several runs this turn

The [Hard Runner](ai/runner/runSequence.ts) can consider up to three visits this turn. A first trip might earn credits or prompt a rez. The Runner can jack out and change targets after seeing how much the Corp spent. In [reply search](ai/replySearch.ts), defenses that look the same to the Runner must stay together until a public observation distinguishes them. The first move must have a continuation for every modeled defense.

Use the ordinary attack and development estimates for speculative openings. Search several visits when there is a located scoring opportunity, a possible winning steal, an imminent Corp victory or a plan in progress. Before making a basic run to trash a known valuable card, look for a cheaper way to pay. At the last jack-out opportunity, consider both the resources an access might consume and the income forfeited by leaving. This allocation of search time can miss profitable sequences of uncertain steals. Each [breach estimate](ai/runner/breachGoals.ts) can share counts of unseen cards with other routes from the same observation. Recompute the counts when the locations change and price each route with its own budget.

Use one budget across visits. Once a counter has been spent, another breaker cannot use it. A discount that expires at the end of the run must not pay for a later trip. Compare against [actual decisions](tests/ai/runSequence.test.ts), including insufficient resources and a funded immediate win. See [how to add an effect](bench/run-sequences.md#giving-the-planner-a-new-effect) and the [paired games](bench/sequences/README.md).

Before jacking out, the Runner tries finishing the breach and resuming play with what each possible access leaves it. It can choose a different second target after learning what's on top of R&D. The [possible reveals](ai/runner/accessObservations.ts) come from registered counts and the Runner's observations. The search averages random access outcomes and requires a reply to each modeled Corp choice, including which card was discarded. [Access payments](ai/runner/accessResult.ts) also account for active cost modifiers and whether a required trash has already triggered.

The detailed continuation handles up to 64 outcomes per breach. An incomplete enumeration, an unpriced reaction or a consequential choice of access order can leave the line unresolved. For large piles there's a separate [check for a free access](ai/runner/freeAccess.ts).

To change a Continue into a speculative jack-out, [compare both exits](ai/runner/exitComparison.ts) with the same follow-up attacks available. Give unresolved outcomes full value when estimating what continuing could achieve. Preserve priced wins and reasons to leave such as a known cost or flatline risk. See the [paired evaluation](bench/access-exits/README.md) for why the extra comparison matters and how often the Runner actually takes both accesses.

Skirmish has a separate [check for repeated decisions](ai/optionalVisits.ts). Mark ice that sends the Runner outside and derezzes with `restartAndDerez`. If a trip through the same ice only earns credits, the Runner has an extra trip to spend them before exiting. The Corp can leave the ice down if the Runner can't jack out. This limits how long the bots will farm even a profitable loop.

An access ability can reinstall its source and offer the same encounter again. The [loop guard](rust/ai/src/visits.rs) lets either bot use its own legal exit. The Corp can decline the encounter. The Runner can decline to add the new root to the breach when a subroutine installs it. The Runner uses only the visible board and still pursues a known agenda.

Compare the ice, run, remaining accesses and board. Ignore new handles on interchangeable copies in the same root. Count the observed copies in HQ and Archives separately so exchanging identical copies cannot keep the encounter going forever. Damage, changes in hand contents and depleted resources can still justify another encounter. Track each balance separately so a credit gained on one card cannot hide a spent counter on another. The [paired regressions](rust/ai/src/visits/loops.rs) cover reward loops, finite payments, breaking ice and lethal damage.

The Hard Runner [prices the destination](rust/ai/src/runner.rs) it expects to reach. When visible ice would redirect the run outside Archives, charge for the launch and outer ice once, then price the way into Archives. When a trace can cut the number of accesses, [budget the defense](rust/ai/src/runner/trace_passage.rs) across the run. Count extra accesses and installed roots before deciding whether any cards remain accessible. A successful run can still earn a reward or replace the breach. The [route tests](rust/ai/src/runner/fixtures/actions/boundary.rs) cover those incentives, bypasses and affordable trace bids.

### Paying for access after the ice

A successful run can leave the Runner unable to access or steal the agenda. [Defended breaches](ai/runner/accessDefense.ts) price the public defense against the money left after the ice. A restricted run can earn success income or buy the removal of the upgrade. Neither payoff counts as taking the hidden agenda. The [turn planner](ai/runner/boundary.ts) can spend a click gaining credits first or project the trash and another trip through the ice.

Distinguish the server approached, the server where the run succeeds and the cards breached. Use a single Corp bank for ice, [known upgrade rezzes](ai/serverSteal.ts) and trace boosts. Include declining rezzes to save for later. The ordinary forecast compares combinations of up to three optional named ice when a known defense competes for credits. Both searches cap the number of affordable upgrade combinations at 32.

First reserve enough to tie the largest affordable access trace. In the [multi-run search](ai/runner/runSequence.ts), commit to continuing before observing the upgrades, and to approach payments before observing the bid. For an ordinary Corp-first trace funded from a bank of up to 12 credits, the search can consider every boost and carry the remaining Corp bank to other servers. Larger bids, reversed order, special Corp trace funds and bid refunds use the maximum-strength estimate. At the [live bid](ai/trace.ts), reassess with the actual strength and legal menu. With registered lists, compare what the payment can buy against letting the trace succeed, trashing its source and returning.

Steal costs stack per copy. Check for a prize before spending on a tax that lasts for the whole run. At the last optional installed trash, search both legal payments again when saving the cash might buy a win. The [two-server test](tests/ai/serverReplies.test.ts) covers winning on either server according to the bid, compulsory trashing and taking a free second prize.

For an [ice subroutine that installs cards](ai/iceConditions.ts), use only known cards, pile sizes and outstanding deck counts. An unbroken subroutine can restore a defense, move the prize or put ice ahead of the Runner. Prefer breaking an immediate threat. For one installation with only eligible faceup defenses in Archives, the [search](ai/runner/passage.ts) checks possible destinations and includes declining when optional. If another eligible card is hidden or an effect is unpriced, leave the continuation unresolved. The ordinary pilot can still probe. See the [replay analysis](bench/server-defenses/replay.md) and [paired historical games](bench/server-defenses/README.md).

See the [shared replay analysis](bench/server-defenses/replay.md), [paired matches](bench/server-defenses/README.md) and [engine turns](tests/ai/accessTrace.test.ts).

### Planning a run across turns

The [longer forecast](ai/runner/routeHorizon.ts) compares saving with drawing and installing complementary tools. [Run pricing](ai/runner/runs.ts) shares the budget across layers of ice and the steal. The [scoring forecast](ai/runner/scoreWindow.ts) can discount a remote that the Corp could have scored already, or contest it once a shortage of credits ends. Check both the cost of a miss on [blind central runs](bench/funding-the-steal.md) and [scores the Runner left uncontested](bench/uncontested-remotes.md).

### Choosing where to keep agendas

[Central exposure](ai/corp/centralAccess.ts) compares the distinct cards at risk in HQ and R&D. [Split runs](ai/corp/splitRuns.ts) spend one turn’s resources across two attacks. The Corp weighs keeping [cover in HQ](ai/corp/hqCover.ts) against committing to a remote. For a bluff, [decoy selection](ai/corp/decoy.ts) asks whether a plausible agenda would justify the same server and advancement counters. See [the ambush study](bench/credible-scores.md).

### Scoring before R&D runs out

[Scoring](ai/corp/scoring.ts) and [ice placement](ai/corp/icePlacement.ts) weigh a protected score later against an immediate attempt. The mandatory draw can make waiting too expensive. Check the remaining turns and the credits available for both defense and advancement.

### Planning two scores

[The next scoring window](ai/corp/nextWindow.ts) accounts for when income arrives and which credits a first score leaves for a second. [The schedule](ai/corp/scoreSchedule.ts) helps compare these lines with protecting the centrals. See [paired contest results](bench/worlds2026/contests.md).

### When the Corp rezzes

[Turn triggers](ai/corp/turnAssets.ts), [assets](ai/corp/rezAssets.ts) and [upgrades](ai/corp/rezUpgrades.ts) can have different deadlines. Preserve the option to spend credits on ice until the ability must be active. The engine’s [Smart timing rules](engine/cards/README.md#legal-plays-and-smart-timing) determine when the bot gets the opportunity to act.

For native play see [Corp rez decisions](rust/AI.md#corp-rez-decisions), [sabotage and Archives risk](rust/AI.md#dividing-sabotage-between-hq-and-rd) and [comparing native policies](rust/AI.md#comparing-native-policies).

### Magdalene and hosted programs

A hosted card can be installed or merely stored. Use the public installation state when estimating the active rig. Include the cost and timing of bringing a stored program into play. The [Magdalene study](bench/worlds2026/magdalene.md) separates seeing a chance to install, choosing to use it and completing the install.

### Deep Dive windows and damage after a run

For a payoff that requires several successful central runs, reserve the event’s own click and credits. A replacement breach can still count as a success. Consider the risk from tags and damage after the last access. See [the central-run study](bench/worlds2026/deep-dive.md).

### Psi games and close decisions

[Psi bids](ai/psi.ts) use the sealed menu, the public bid cap and what each seat can still pay after the reveal. Income from success can fund a steal only if success is still ahead and the pool is spendable. Account for damage before access, points from trashing and whether the Runner can survive a forced encounter by breaking just its damage subroutine.

The attacked remote can disappear before a paid ability window closes. Only plan a route, redirect or encounter while that server remains on the board. Both seats still rank the legal offers, including [choosing cards from Archives](tests/ai/psiAccess.test.ts) and [passing movement priority](tests/ai/runSequence.test.ts).

Take a guaranteed win or block when possible. When survival or immediate victory depends on guessing a secret bid, maximize the minimum chance across the replies that can be answered. If one legal reply defeats every bid, [Hard Skirmish memory](ai/revealed.ts) can also use the last eight voluntary, revealed opposing bids. Count observations of the same card with the same limit. Keep at least half the balanced distribution even against a predictable opponent. An unanswered legal bid remains a risk. [A production case and controls](bench/server-defenses/psi.md) illustrate the difference.

[Variation](ai/variation.ts) can select among comparable ordinary plays. Skirmish callers supply a [private sample](policyRoll.ts). Extra priority passes, payment prompts and reissued menus must not change it. Keep this separate from the engine’s random draws, accesses and damage.

## Reboot through New Normal

Use the active [Reboot](REBOOT.md) printing for costs, stats and abilities. A patch retaining the same rule can reuse its estimates. A replacement needs its own facts. Count a revealed reverse against the registered front and exclude pieces created outside the deck. See [the registry](registry.ts) and [historical estimates](engine/publicHistoricalHints.ts).

The [metadata inventory](bench/rebootMetadata.ts) checks public inputs, inheritance and encounter estimates. The [midgame probe](bench/architectPool.ts) directs an opening play and tests subsequent decisions. These checks establish coverage and legal continuations. Assess the quality of play separately.

## Checking a refactor

The [native server](rust/server/src/native/matches/bot.rs) gives the [Rust policy](rust/ai/src/lib.rs) an acting-seat observation, authorized deck counts and the agent’s private memory. A per-decision sample supplies variation independently of game randomness. The server checks that the planned move still belongs to the same branch and revision before committing its updated memory.

See [native AI comparisons](rust/AI.md) for the direct comparison of choices and remembered information against the TypeScript reference. Keep the [draw](tests/ai/drawOdds.test.ts), [agenda](tests/ai/agendaRisk.test.ts), [route](tests/ai/remoteOdds.test.ts) and [break allocation](tests/ai/breakDiscounts.test.ts) scenarios as independent checks.

For complete headless games, set `BASELINE` to an earlier checkout's game directory and run `./with-bun bun bench/hardTiming.mjs old 40 trial`. Repeat with `engine`, `corp`, `runner` and `both` in place of `old`. The [benchmark](bench/hardTiming.mjs) holds the decks, deals and policy rolls fixed. Compare the individual seats against the fixed opponent for strength and alternate versions in separate processes for timing. Keep raw game results outside Git.

Run from `game/`. Choose tests that exercise a real decision, including a changed offer or one missing resource. These examples cover open lists, private variation, target selection, repeated runs, access encounters and Reboot choices.

```sh
node --experimental-strip-types --test tests/ai/openLists.test.ts tests/ai/variation.test.ts \
  tests/ai/installIntent.test.ts tests/ai/runSequence.test.ts tests/ai/historicalBreakers.test.ts \
  tests/ai/rebootChoices.test.ts
./with-bun bun --no-env-file --no-install bench/rebootMetadata.ts > /tmp/reboot-effects.jsonl
REBOOT=1 LEVEL=2 ./with-bun bun --no-env-file --no-install bench/architectPool.ts
```

For an unchanged policy, set `REFERENCE_AI` to a separate trusted checkout’s absolute **game directory** and compare identical menus at each difficulty. [The sampler](fuzz.ts) compares the chosen key, updated memory and recommendation. Every twentieth seed also exercises cold restore and replay. Set `CHECK_CONTINUATIONS=1` to do that for every seed.

```sh
for level in easy medium hard; do
  REFERENCE_AI=/path/to/reference/game BOT=$level node --experimental-strip-types fuzz.ts 400 5251
done
```

For an intentional policy change, keep the engine, lists and shuffles fixed. Change each seat alone before changing both, and check games where the result went in either direction. Report stalls, paired uncertainty and the cost of the extra search. See [sparring](SPARRING.md#paired-pilot-and-deck-check) for a short comparison and [the larger study](bench/sequences/README.md#reproduce-the-paired-comparison) for an example with held-out lists.

### Inspecting a decision

[`reviewDecision`](ai.ts) copies the saved memory and uses the same view, opponent counts, mode and private roll as `decide`. It records the [estimates](ai/judgment.ts), changes of plan and selected move. Scores are preferences. A trace can reveal the acting player’s hand, so keep it out of public logs and opponent views. To inspect a single public benchmark deal, run the following from `game/`. The trace goes to standard error.

```sh
WORLDS_2026=1 CORP=nrdb99046 RUNNER=nrdb98898 \
  JUDGMENT=horizon-pair/nrdb99046/nrdb98898/0 \
  ./with-bun bun --no-env-file --no-install league.ts evaluate horizon-pair 1 new,new
```

### Independent damage and comparison decks

The [archived panel recipe](AI-archive.md#independent-damage-and-comparison-decks) documents the data and filters used in earlier comparisons. Keep a benchmark’s list IDs and ordering fixed even when presets change. The [Reboot benchmark](AI-archive.md#paired-hard-matches) includes four former presets alongside the 25 community decks available in the game.

## Learned model

The Runner’s [remote estimate](ai/remoteBelief.ts) uses [board-only weights](data/belief.json) or, with an opposing list, [open-list weights](data/openBelief.json). Only the offline training process uses hidden outcomes as labels. The model influences which server to attack. Legal moves still come from the engine. See [training data and reproduction](AI-archive.md#learned-model) for the original evaluation.
