# Playing unfamiliar decks

The [Rust opponent](rust/ai/src/lib.rs) plays Skirmish and campaign games. A [browser hint](ai.ts) ranks the legal actions in the requesting player’s current view. The [two-sided neural player](bench/neural/README.md) runs offline. For older evaluations and their reproduction steps, see the [AI studies](AI-archive.md). For decks to play now, see [Faction sparring](SPARRING.md).

| Setting | Opponent | What it knows |
| --- | --- | --- |
| Easy | Apprentice | Its own seat’s information |
| Medium | Operator | Its own seat’s information |
| Hard | Architect | Its own seat’s information and, **only in Skirmish**, the opposing starting card counts |
| Hint | A fresh recommendation | The requesting seat’s view and own list, with no saved bot memory or opposing list |

### Forecasting a move

Use the seat's point goal for a winning line. At the same point total,
a live victory restriction can prevent the win. Check the actual terminal
state after a simulated instruction, including changes to the restriction.
Price local placement from the printed ability, with its click, credit or
advancement requirement. The later card selection has no additional price.

Choose the next action from the engine's [seat observation](rust/rules/src/observation.rs).
Keep physical handles and deck order outside policy code. Opponent hand
inspections must use the [same visible ordering](rust/rules/src/visibility.rs)
for eligible cards and actions. Permuting the opponent's hidden cards
must leave the observation and policy choice unchanged.
Use the [action, selection, access and row types](rust/rules/src/terms/names.rs)
in the observation. For example, firing a subroutine and copying its
effect can share a forecast while remaining distinct choices. Keeping
a row does not disclose which private breaker exception allows it.
The engine supplies stable text keys for serialized features and
fingerprints. A menu position identifies an offer only in that decision.

Use its quoted price, targets and effects for an offered action. For a future
play, pass the hypothetical changes to [the rules](rust/rules/src/play.rs).
For example, a tag paid now can turn off the next attack. A missing private
fact leaves that line uncertain. Recheck the actual menu after each decision.

The [visible owner](rust/ai/src/lib.rs) supplies the physical card, its
handle, suppression, counters and turn limits. Consult its effective
definition for abilities. For example, DJ Fenris with Quetzal has one
free break across two barriers. Both seats count that use on the resource.
An identity effect can come from the main identity or a visible grant.
When checking the entire rig, count each owner once. The hosted identity
adds no second installation or budget.

Use the [seat's effective text](rust/rules/src/abilities.rs) for active
modifiers. A remembered ice can inform a forecast after a possible rez.
Only its rezzed text can prevent a program from being hosted now. When a
program blanks the ice, keep the printed subroutines and price the hosted
tools that regain their abilities. Read the original instruction when
settling an effect that has already triggered.

For an [installation](rust/ai/src/runner/planning/install.rs), retire the
chosen cards first and quote the purchase against the surviving rig.
Move the incoming copy out of its previous zone before computing strength,
available memory and initial counters. For example, a Rising Tide recovered
from the heap counts any other fracters still there. Both seats use the
same transition with the information available to that seat.
The card's strength function sees the counters actually bought for the
proposed installation. Recheck the result at the destination, since a
breaker can depend on the number of ice protecting that server.

Use the [shared memory allocator](rust/rules/src/runner/memory.rs) for
each proposed rig. A program must fit before it can supply a bonus.
Taking a card out of the grip can also change capacity under Ekomind.
A free virus slot can take a virus even with no general memory left.
It counts toward Sage’s strength even when the next program cannot use it.
The [seat projection](rust/rules/src/runner/memory/projection.rs)
recalculates grants, waivers and demand for the surviving installations
using public cards, counts and counters.

Keep [credit balances](rust/ai/src/accounts.rs) by holder. Spending changes
the amount left on that card. At refresh, top each recurring account up to
its target and keep any surplus. A purge can lower Pheromones' target
without removing credits already there. A purchase next turn uses that
turn's sponsor balances and discounts together. A finite account can carry
its unspent balance forward without refilling.

A projected purchase records the amount drawn from each eligible holder
in `InstallSpend`. A holder can fund both installation and later abilities.
For example, installing a two-credit program from seven credits on EPIPH4NY
can leave five there with the pool unchanged. Feed the surviving balances
into the next purchase and the run. Keep the first-use rebate separate
from credits actually paid.

A [layer quote](rust/ai/src/encounter/cost.rs) keeps the entry cost
separate from the selected ability, its user and any required Stealth
credits. Check the user's eligibility for each account before comparing
routes. An unrelated decoder does not stop Dyson Fractal Generator from
paying for a fracter. A different fracter still needs its own legal
funding on the next ice. Each candidate starts with the same balances.
Debit only the selected route and carry the remaining balances forward.

Both seats [track breaker strength](rust/ai/src/runner/strength.rs) on the
copy that actually paid to increase it. Two Lotus Fields cost Gordian
Blade three credits for the first and one for the second in the same
run. A bypass buys no strength. A second visit starts at three again.
An encounter boost normally expires before the next ice, while a turn
boost can still help on a second visit. Price an encounter using the
legal strength reductions on that ice. Ice Carver and Datasucker cannot
weaken Lotus Field.

[RouteFunds](rust/ai/src/runner/allocation.rs) and the
[step-by-step forecast](rust/ai/src/runner/passage.rs) use the same
[visit boundaries](rust/ai/src/accounts.rs). Price the steal at access
while unspent run credits remain available and before any end-of-run
income. On exit, settle the purchases against their holders and expire
the grants. Recheck eligibility on entering the next server. For example,
two Cezve credits remain available for HQ after jacking out of a remote.
If both pay for passage through HQ, neither remains for a return trip.
The [central sample forecast](rust/ai/src/runner/closing/visits.rs)
also carries a first steal or trash into the next approach. When defenses
are unknown it uses a conservative estimate of permanent expenses and
assumes no spare run credits at access.

A route must pay each fee before the corresponding activation. A defensive
estimate can report a pool shortfall, but cannot create a missing Stealth source.
Track the Stealth portion of ordinary run credits when a visit ends.
When the installed rig needs Stealth, preserve it on a toll that the pool
can pay. Bad publicity left over after a required Stealth payment cannot
refill Ghost Runner. A flexible account such as Net Mercur can fund a
purchase, event or run, so carry its balance through all three. Compare
competing assignments of finite breaker counters
using the balances left by each candidate.

At the [first breach](rust/ai/src/runner/alternatives/strategy/schedule.rs),
spend expiring grants first. Carry only the unused portion of eligible
accounts to the next run. A settled theft already includes its fee.
For a possible theft, keep separate balances for the hit and miss.
The live trash comparison has only a pool estimate, so it reserves the
eligible run funds when it cannot identify a remaining balance. The
two-program preparation estimate prices both purchases in one window.

For known and sampled agendas, the [access quote](rust/ai/src/runner/prize.rs)
uses the actual slot's advancements and suppression. The [shared taxes](rust/ai/src/prizes.rs)
combine printed costs, local defenses and active public modifiers. Reaching an
agenda can cost credits to reveal it. At a hosting offer that fee has already
been paid, but on-access damage can still be avoided. After the hit the
[ordered forecast](rust/ai/src/runner/access.rs) pays only the steal cost.
Leaving cannot refund the fee or undo damage. Carry both the number of
steals and any spent turn allowance to the next run. Original Haarpsichord
permits one steal per turn. Its Reboot version allows additional steals in
Archives.

Use the [seat observation](rust/rules/src/observation.rs) to distinguish
occupied root slots, accessible root contents, protecting ice and all
installed Corp cards. Count a hosted campaign once. A hosted Eli can be
accessed at R&D without becoming either a protecting ice or a deck read.
Only an indexed, top-down deck access contributes a new top card to
Runner memory. The run audit reads the origin captured at access start,
even when the card moves before the next decision. The sampler still
assigns physical slots and attachments separately, keeping the board
feature positions stable.

Keep installation, storage and active text separate. The two physical
rows on each host keep the same order as the table. A condition cannot
fill Film Critic’s agenda slot. Evaluate an installed host’s modifiers
with its operation conditions, including the free rez that can make a
Blue Sun refund valuable. A visible operation in storage grants no text.

For an unknown attachment, infer only kinds admitted by the public
host. A visible ice-only host rules out an agenda. If a simple forecast
cannot represent the restricted pool, skip that forecast. The
[world sampler](rust/sampling/src/worlds.rs) can check a complete
assignment. A projection that spends, withdraws or trashes a child
looks up its own handle and leaves its host and siblings in place.

Use the [steal window](rust/rules/src/run/breach/steal/limits.rs) for both
seats. An access restriction expires with that copy. A title revealed by
Perfect Recall stays protected during additional breaches of the same run,
without identifying any hidden copies. A later run uses its own initiating
event and keeps the turn's limits. Leverage can still forbid a damage
payment on that run, while The Noble Path protects only its own attack.
Check mandatory prevention against the rig projected at payment. Six cards
in the grip can cover a six-card net damage cost only if damage is payable.

The [card definition](rust/cards/src/run.rs) supplies each server charge and
global fee to rules and forecasts. A trashed local defense can keep charging
during this breach. The global fee ends when its source stops applying.
Use the live quote for an actual access and the acting seat's visible facts
for a forecast. Rebuild estimates when the applicable restrictions change.
The native policy receives these scopes directly in the seat observation,
including after reopening a game. The v1 export keeps its turn limits.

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

The [run fee forecast](rust/rules/src/run/fees.rs) gives both seats the
public cost of initiating a run. Charge the original server once, even
when the Runner redirects. The first run and first basic run can be
different actions. Pay this cost before using bad publicity, run credits
or a payout from a successful run. For example, two power counters on
Cold Site Server leave only one income click on a fresh four-click turn.
A Runner with one credit can enter. A Runner with zero credits needs
another source of income, even with plenty of bad publicity.

For a direct contest and a longer scoring plan, use the
[same steal forecast](rust/ai/src/corp/contest.rs) with the advancement
counters expected at access. Account for funded upgrades, the printed
cost and any charge per advancement. Reserve clicks and cards in grip
alongside credits. The Corp may estimate the price of removing a defender
and returning on a second run. Count its flat tax once on the chosen
route. The [contest scenarios](rust/ai/src/corp/tests/contest.rs) check
the last affordable credit, click and card. The [split run scenarios](rust/ai/src/corp/tests/split.rs)
also check the original entrance after redirection.

Returning an installed agenda to the top of R&D can cost the Corp its
advancement and its next draw over and over. Hard Corp
[checks the target](rust/ai/src/corp/defense/reactions.rs)
before using that option. If the Runner lacks the credits or clicks for
the agenda’s own steal cost, the Corp can leave it installed. It counts
remaining run funds and eligible accounts, without relying on a tax an
earlier access could remove. A visible way to host or trash the agenda
or an empty R&D still favors returning it. If the Runner can strip the
defense and run again, the Corp protects the agenda now. Otherwise
the Corp can reconsider on the next successful run.

Two withdrawals from the same remote on consecutive turns can leave both
sides stuck. Hard Corp remembers the actual withdrawals. If its score and
R&D size stay the same and the Runner is still able to pay for the run,
it can spend a spare click looking for new protection. It checks that
the list still has an answer, the Runner’s credits are holding steady
or increasing, and the agenda can still win next turn if left alone.
With only two or three cards left in R&D, it can still look for help
if it can account for every remaining card and none is an agenda.
It keeps a card for the mandatory draw before it can score.

Hard Runner can plan to trash a rezzed upgrade that moves a possible
agenda before access, even without the Corp’s decklist. It budgets for
both the run and the trash. Two setup clicks can use the same unrestricted
income ability twice. If the Runner has to contest a possible winning
score immediately, it can still run without enough to trash the upgrade.

When [placing an asset](rust/ai/src/corp/assets.rs) in Hard Skirmish,
the Corp compares legal destinations for the same copy at the same cost.
If an agenda is in HQ or known on top of R&D, it keeps the strongest
empty remote available. It uses a spare if the ice can still stop or tax
the Runner after reserving the asset’s rez cost. The Corp checks again
after each install. Assets that need an unprotected server, ambushes and
plans that earn credits from creating a remote keep their own priorities.

Before [saving for a later score](rust/ai/src/corp/horizon/lane.rs),
Hard Corp checks how many successful HQ runs the visible rig can afford
when the Runner lets optional effects fire and pays only required costs.
If those runs could drain the whole bank, advancing a protected agenda
keeps progress across turns. A funded stop on HQ or a newly exposed
steal can still justify waiting.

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

Hard distinguishes the points the Corp could score from the points the
Runner gains immediately. When planning a steal it uses the agenda's entry
effect, its origin and visible point penalties. A steal worth zero points
can still cost credits and deny the Corp a win. At access the Runner uses
the [rules quote](rust/rules/src/corp/scoring.rs) for the actual copy.
Only an immediate win prevents retaliation. For example, Project Vacheron
can win on entry from Archives, but normally enters with four counters
from R&D. The Runner can [decline a lethal steal](rust/ai/src/runner/fixtures/actions/last_access.rs)
only when the rules offer a choice.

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
score or final countdown can give the Corp time to act first.
Hard uses the same evidence about facedown cards when deciding to wait
and when pricing a run that could refill R&D. Once the Corp has passed
a scoring opportunity, an unchanged advanced card alone no longer
justifies giving up the mandatory draw for run income. A new install,
more advancement or a change in the points needed reopens the question.
A known agenda still counts even after the Corp passes.
Once the remaining cards in HQ and R&D fit in a single hand, earning
credits alone does not justify a run that lets the Corp replace its
draws indefinitely. Hard can still contest
a prize within reach, remove a threat or use a success to complete a
plan such as running all three central servers.

Hard values removing a recurring refill throughout the game. With at most
one card left, it prioritizes an exposed refill when it
can pay for removal, survive the reactions and cover the next start
window. The approach and access spend the trash fee before reserving
pool credits for repeatable net damage prevention.

An asset that can return to R&D when trashed reverses that incentive.
Hard checks the visible balance and payouts before a run and again at
access. If the Runner can wait safely, it avoids giving the Corp an
extra draw. A campaign that will empty on its own in time can already
recycle, even on the start of the turn when the Corp would fail to draw.
In that case Hard still weighs the income it can deny.

A scored agenda or a Current copying it can put a card from Archives
back in R&D before the mandatory draw. Hard checks for an available
card, including one the proposed mill would trash. The start-of-turn
ability cannot prevent an immediate forced draw or move a prize during
the run.

When an income ability costs a scored card, the Runner considers it
ordinary income only if a legal payment preserves or improves its score.
Once a forfeit is required, the Runner compares the effective points
of the offered copies. Cards with the same title can be worth different
amounts.

Some upgrades let the Corp return cards from HQ to R&D on access.
When the cards left in HQ and R&D together fit in one Corp hand, Hard
prioritizes trashing a known installed copy. Counting both zones keeps
the estimate stable as the Corp moves cards between them. Before making
a speculative HQ run, Hard checks what it could remove after paying for
the ice and access. If the remaining pool fits in one hand or returning
HQ could double R&D, Hard prefers to save up or attack elsewhere when
it would leave the upgrade installed. It still considers known agendas,
separate run rewards and urgent threats. The Runner can avoid triggering
the refill by waiting, so the upgrade alone never rules out a win on
the next mandatory draw.

An ice subroutine can also [return cards from HQ to R&D](rust/ai/src/runner/passage.rs)
before access. For NEXT Sapphire, count the rezzed NEXT cards the Runner
can see across all servers. Each unresolved shuffle can move that many
cards. A bypass skips only its own layer. A break protects the breach
when the Runner can pay for it and would actually choose it under the
[encounter spending rule](rust/ai/src/runner/selective.rs). An extra
end-the-run subroutine still needs an answer.

Count returns up to the size of HQ. If one agenda is known in HQ and
the Corp can move one card, the Runner can no longer count on finding
the agenda there. A shuffle also invalidates a read of the top of R&D.
Project these changes only for the planned breach. Keep the Runner's
actual knowledge until the Corp acts.

Even when R&D is larger than HQ, a visit can replace the next mandatory
draw. Hard backs off a shuffle it cannot prevent after two consecutive
successful HQ runs and blank samples on both preceding Corp draw counts.
This requires at least two observed R&D order changes. Multiple accesses
after one draw do not establish a pattern. Seeing an agenda or an extra
hidden card returning to HQ interrupts it. A prize that survives the
shuffle still counts.

When passing the ice would keep the Corp drawing and Hard
can safely wait, a central upgrade only justifies the run if the Runner
knows that copy and would remove it with the funds left at access.
This uses the same trash tools, costs and reserves as a breach. A known
agenda still in reach or a separate run reward can justify the run.

When pricing a future rez, both seats use the
[strength at the encounter](rust/ai/src/runner/planning/install.rs).
For example, Gatekeeper gains six strength on the turn the Corp rezzes
it. If it stays rezzed, the bonus expires. If it gets derezzed and
the Corp can afford to rez it again, the next encounter gets the bonus
again. The Runner can use a remembered print or compare possibilities
from a known list. The [projected layer](rust/ai/src/runner/horizon.rs)
keeps the slot's visible counters. When the forecast has already paid
for the rez, strength uses the remaining Corp balance. The original
observation stays unchanged.

Hard Runner values a credit-only break at the cost of
replacing the spare credits. It first sets aside the full break price,
the remaining known approach, any known steal cost and its cash reserve.
A broken, fired or replaced subroutine cannot trigger this decision.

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

For each such encounter, allow the Corp to decline its draw and shuffle
one card from HQ into R&D. Price the breach against the smaller hand and
the shuffled deck. A known agenda can leave HQ, but a second known copy
survives one return. The same uncertainty applies when planning a winning
run or saving credits for a steal. Emptying HQ this way can undo the
mandatory draw every turn. Hard discounts a matching credit loss while
still valuing a delayed score, installed targets and income from success.

Blind runs on HQ or R&D can keep replacing the Corp's mandatory draw.
Hard prefers to wait when safe if the remaining cards fit in one hand
or HQ holds at least as many cards as R&D. It still considers bypasses,
root cards and independent rewards. If the Corp can return fewer cards
than the number of known agendas in HQ, the Runner still has a chance
to steal one, even if their titles differ. In R&D, a full breach can
reach a known agenda despite the shuffle. The repeat-run planner cannot
rely on the original size or order of a pile that the encounter can change.

With both lists available, Hard still races a possible winning score.
A possible score that falls short of a win can still justify contesting
that remote. On its own it no longer makes a blind refill worthwhile.
When R&D is already empty, Hard checks for any score that can resolve
before the draw.

Hard distinguishes contesting a remote from racing it with a blind
central run. If the same hidden card keeps its advancement counters
through a Corp turn and the Corp is no closer to winning, that card
alone stops justifying a run that would replenish R&D. Hard still
considers attacking the remote. A new install, a change in advancement
or a change in the points needed to win prompts a fresh assessment.
A revealed agenda keeps its usual scoring estimate.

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

For a possible attack from a hidden grip, [`opening_event`](rust/rules/src/runner/install/price.rs)
holds the visible board fixed apart from the proposed ice placement. It
checks known prerequisites, survival of additional damage and the price
after recurring credits refresh. With Student Loans active and The Maker's
Eye in the heap, another copy costs four credits. Public Terminal can
cover one of those four before the run. A later play such as Deep Dive
uses the same quote with the three successful central runs supplied by
the route. The policy still has to estimate whether the Runner holds
the card. Only a live offer authorizes a play.

The [loop guard](rust/ai/src/visits.rs) remembers each seat's visible progress.
For example, revealing an agenda can protect every copy of its title for
the turn. Both seats see that restriction once, even when reopening an
older game. Another reveal still counts as progress if it spends counters
or earns credits. A free repeat with the same board can lead to a pass.
The guard may take a local decline. Skipping a group requires a decision
about that group. For example, declining to remove an agenda in Archives
still leaves the option to remove a hazard on the next faceup card.

The guard can favor a legal exit when swaps repeat a layout, or try a different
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

The [Rust server](rust/server/src/native/matches/bot.rs) asks the
[native policy](rust/ai/src/lib.rs) for one move from the acting seat's
view. The policy returns a legal menu index and the memory to commit
with that choice. Scripted replies use the same memory update. A rewind
restores that branch's observations. Keep speculative branches independent.
See [native strategy, offers and search](rust/AI.md) for the planner and
[sampling](rust/sampling/README.md) for offline world generation.

Both native seats use the rules to [quote a break](rust/rules/src/run/breakers.rs)
and [price a trash](rust/rules/src/bonus/trash.rs) on the projected board.
A first-trash gain can pay for a later card only after the current purchase
succeeds. The [pricing scenarios](rust/ai/src/runner/fixtures/actions/prices.rs)
check the amounts against legal moves and remaining credits.

[Browser hints](ui/table/useTableControls.ts) load [recommend](ai.ts) on
demand. Each request creates a fresh [context](ai/context.ts). The
[ranker](ai/policy.ts) can recommend a different action from an opponent
with saved knowledge or deck counts. It cannot issue options, apply moves,
advance the match or inspect hidden state. The following modules estimate
plans for this one visible menu.

| Decision | Browser hints |
| --- | --- |
| What a deck can do | [Deck strategies](ai/decks.ts), [Corp](ai/traits.ts) and [Runner traits](ai/runner/traits.ts) |
| Installing and defending | [Corp actions](ai/corp/actions.ts), [installs](ai/corp/install.ts), [defense](ai/corp/defense.ts) |
| Building a rig or starting a run | [Runner actions](ai/runner/actions.ts), [cards](ai/runner/cards.ts), [targets](ai/runner/targets.ts), [choices](ai/runner/choices.ts) |
| Pricing ice | [Encounter costs for both seats](ai/encounters.ts), [Runner tactics](ai/runner/encounter.ts) |
| Pursuing a campaign objective | [Corp](ai/corp/mission.ts) and [Runner](ai/runner/mission.ts) mission decisions |

Keep scenario goals in [Corp strategy](ai/corp/strategy.ts) and [Heist decisions](ai/runner/heist.ts). A Heist prize can change the value of a breach. The same ice, passage costs and public threats should still receive the same estimates in other modes.

### Adding an effect

- Use [declared rewards](rust/cards/src/modes.rs) for the next automatic benefit and for benefits below a threat threshold. A change in display order must preserve the forecast. Use the same distinction for tie breaks between named benefits. In a payment decision, include the consequences of a branch in its evaluation, while checking affordability against its price alone.
- Start with the [native card declarations](rust/cards/src). Reuse the rule’s cost, trigger, modifier or [public hint](engine/cardHints.ts). Put a missing fact beside its rule, then consume it in the shared evaluator. Describe timing, payment and lifetime explicitly so combinations of known effects work across printings and decks.
- The engine determines legality and exact prices. Use structured action kinds, purposes, modes, targets and [encounter effects](engine/encounterData.ts). Price remaining subroutines on the actual ice copy in their current order. A translation, caption or change of artwork must leave the move and its supporting observations unchanged.
- For a reason with parameters, pass [`msg` or `named`](engine/messages.ts) to [`plan`](ai/shared.ts) with the visible card or server reference. The [hint panel](ui/table/DecisionPanel.tsx) translates `reasonMessage` in the active language. [Check the translations](TERMINOLOGY.md#reviewing-a-change) and switch languages with the hint open. Keep offline diagnostics and hidden information out of player messages.
- Reuse the traits above and [the browser’s generated hint data](ui/hintData.ts). The optional hint module needs public facts, while executable rules stay on the server. Describe a conditional reward explicitly in the [public hints](engine/cardHints.ts). Distinguish an extra Runner draw from a credit earned for drawing. A ranking hint by itself adds nothing to the available budget.
- Keep estimates local to a decision. Share observation reads when projecting a different hand or rig, and recompute costs that depend on the changed state. Restrict expensive searches to decisions where they can change the outcome. Compare decision time on matched menus and whole games, including the slowest percentiles. See the [Runner timing study](bench/sequences/README.md#cost-of-deciding) and [browser checks](COLD_LOAD.md).

## Finding combinations in Hard Skirmish

The following examples describe tactical questions shared by the opponent
and hints. Links under `ai/` show the browser's estimates. For the live
opponent, follow [a native decision](rust/AI.md#following-a-decision-from-planning-to-resolution)
and the linked Rust scenarios.

The [effect search](ai/search.ts) explores short sequences of projected decisions. Only an action on the live menu can start a line. The search tracks spent copies and timing restrictions as well as clicks, credits and grip. It defaults to 256 states and limits a line to eight steps. After one move, the pilot evaluates the next real decision. Project the small set of changing facts instead of copying a whole game.

- [Corp planning](ai/corp/discovery.ts) combines [scoring](ai/corp/scoreSteps.ts), [tags](ai/corp/tagSteps.ts), damage and [income](ai/resources.ts). A scoring line can consume the same credit or ability that a later rez would need. [Funded defense](ai/corp/fundedDefense.ts) weighs the cost of defending another server.
- [Runner planning](ai/runner/discovery.ts) prices the rig and remaining memory, then checks passage and the steal. [Installation choices](ai/runner/installEffects.ts) belong to a specific copy. An installed breaker keeps the chosen setting across the run. [Mid-run installs](ai/runner/reactiveInstall.ts) can use a matching tool from the stack or heap if the real ability and its cost permit it.
- [Drawing and searching](ai/dig.ts) start with the registered list minus accounted-for copies. The pilot checks whether a useful line is affordable after paying for the draw. [Draw probabilities](ai/drawOdds.ts) account for overlap and repeated titles. Unknown draws are estimates. A considered line can still fail against an unmodeled effect or a later change in the board.

### Revealed cards and planning the turn

[Revealed cards](ai/revealed.ts) track information available to one seat. A public movement can invalidate a remembered position. Use the [opponent estimate](ai/opponent.ts) for unaccounted copies and [sequencing](ai/sequencing.ts) to weigh when to draw. In offline comparisons, vary hidden cards while keeping the observations fixed and check that decisions agree.

### Planning several runs this turn

The [Hard Runner](ai/runner/runSequence.ts) can consider up to three visits this turn. A first trip might earn credits or prompt a rez. The Runner can jack out and change targets after seeing how much the Corp spent. In [reply search](ai/replySearch.ts), defenses that look the same to the Runner must stay together until a public observation distinguishes them. The first move must have a continuation for every modeled defense.

Use the ordinary attack and development estimates for speculative openings. Search several visits when there is a located scoring opportunity, a possible winning steal, an imminent Corp victory or a plan in progress. Before making a basic run to trash a known valuable card, look for a cheaper way to pay. At the last jack-out opportunity, consider both the resources an access might consume and the income forfeited by leaving. This allocation of search time can miss profitable sequences of uncertain steals. Each [breach estimate](ai/runner/breachGoals.ts) can share counts of unseen cards with other routes from the same observation. Recompute the counts when the locations change and price each route with its own budget.

Use one budget across visits. Once a counter has been spent, another breaker cannot use it. A discount that expires at the end of the run must not pay for a later trip. Compare against [actual decisions](rust/ai/src/runner/planning/sequence/tests.rs), including insufficient resources and a funded immediate win. See [how to add an effect](bench/run-sequences.md#giving-the-planner-a-new-effect) and the [paired games](bench/sequences/README.md).

Before jacking out, the Runner tries finishing the breach and resuming play with what each possible access leaves it. It can choose a different second target after learning what's on top of R&D. The [possible reveals](ai/runner/accessObservations.ts) come from registered counts and the Runner's observations. The search averages random access outcomes and requires a reply to each modeled Corp choice, including which card was discarded. [Access payments](ai/runner/accessResult.ts) also account for active cost modifiers and whether a required trash has already triggered.

The detailed continuation handles up to 64 outcomes per breach. An incomplete enumeration, an unpriced reaction or a consequential choice of access order can leave the line unresolved. For large piles there's a separate [check for a free access](ai/runner/freeAccess.ts).

To change a Continue into a speculative jack-out, [compare both exits](ai/runner/exitComparison.ts) with the same follow-up attacks available. Give unresolved outcomes full value when estimating what continuing could achieve. Preserve priced wins and reasons to leave such as a known cost or flatline risk. See the [paired evaluation](bench/access-exits/README.md) for why the extra comparison matters and how often the Runner actually takes both accesses.

Skirmish has a separate [check for repeated decisions](rust/ai/src/visits.rs). Mark ice that sends the Runner outside and derezzes with `restartAndDerez`. If a trip through the same ice only earns credits, the Runner has an extra trip to spend them before exiting. The Corp can leave the ice down if the Runner can't jack out. This limits how long the bots will farm even a profitable loop.

An access ability can reinstall its source and offer the same encounter again. The [loop guard](rust/ai/src/visits.rs) lets either bot use its own legal exit. The Corp can decline the encounter. The Runner can decline to add the new root to the breach when a subroutine installs it. The Runner uses only the visible board and still pursues a known agenda.

Compare the ice, run, remaining accesses and board. Ignore new handles on interchangeable copies in the same root. Count the observed copies in HQ and Archives separately so exchanging identical copies cannot keep the encounter going forever. Damage, changes in hand contents and depleted resources can still justify another encounter. Track each balance separately so a credit gained on one card cannot hide a spent counter on another. The [paired regressions](rust/ai/src/visits/loops.rs) cover reward loops, finite payments, breaking ice and lethal damage.

The Hard Runner [prices the destination](rust/ai/src/runner.rs) it expects to reach. When visible ice would redirect the run outside Archives, charge for the launch and outer ice once, then price the way into Archives. When a trace can cut the number of accesses, [budget the defense](rust/ai/src/runner/trace_passage.rs) across the run. Count extra accesses and installed roots before deciding whether any cards remain accessible. A successful run can still earn a reward or replace the breach. The [route tests](rust/ai/src/runner/fixtures/actions/boundary.rs) cover those incentives, bypasses and affordable trace bids.

### Discounted installs after a successful run

The Runner [checks the rig](rust/ai/src/runner/development.rs) before choosing an install reward and again when picking a card from the grip. A draw can change the options between choices. The Runner checks the discounted price, free memory after the card leaves the grip and whether it can survive damage from the install. It then values each offered copy at the price it would pay. A second interface can add accesses, while replacing a unique card can lose its counters and trigger damage again.

### Shared virus counters

For an upcoming breach, compare eligible initiators independently. Count a shared balance for the program using it, including when the program has no counters of its own. When a purge is possible, first apply protection to each physical holder. A donor on Progenitor can therefore keep one counter for several effects while supplying just one counter to spend. An ongoing run uses its actual source, and an access already awarded stays in that breach’s quota.

A route reserves the same donor balance across all virus breakers. Two breakers cannot each plan to spend the last shared counter. The [allocation](rust/ai/src/runner/allocation.rs) assigns the selected costs to physical holders. It reserves restricted costs first, then allocates counters that can come from any installed card. A bypass skips the corresponding payment. Later runs retain the power and virus balances on every changed copy. Follow installed programs through nested hosts and ice. A visible card held outside play contributes no counters.

The [projected position](rust/ai/src/runner/position.rs) applies the same procedure after a payment or a purge. It settles each holder’s stock before recalculating strength. For example, if Hivemind holds all six counters, Aumakua can still lose six strength when the Corp purges. If Progenitor protects Hivemind, one counter survives and every eligible program counts it. The Corp separately estimates how much a breaker can regrow in the clicks before the next run.

### Paying for access after the ice

A successful run can leave the Runner unable to access or steal the agenda. [Defended breaches](ai/runner/accessDefense.ts) price the public defense against the money left after the ice. A restricted run can earn success income or buy the removal of the upgrade. Neither payoff counts as taking the hidden agenda. The [turn planner](ai/runner/boundary.ts) can spend a click gaining credits first or project the trash and another trip through the ice.

Distinguish the server approached, the server where the run succeeds and the cards breached. Use a single Corp bank for ice, [known upgrade rezzes](ai/serverSteal.ts) and trace boosts. Include declining rezzes to save for later. The ordinary forecast compares combinations of up to three optional named ice when a known defense competes for credits. Both searches cap the number of affordable upgrade combinations at 32.

First reserve enough to tie the largest affordable access trace. In the [multi-run search](ai/runner/runSequence.ts), commit to continuing before observing the upgrades, and to approach payments before observing the bid. For an ordinary Corp-first trace funded from a bank of up to 12 credits, the search can consider every boost and carry the remaining Corp bank to other servers. Larger bids, reversed order, special Corp trace funds and bid refunds use the maximum-strength estimate. At the [live bid](ai/trace.ts), reassess with the actual strength and legal menu. With registered lists, compare what the payment can buy against letting the trace succeed, trashing its source and returning.

Steal costs stack per copy. Check for a prize before spending on a tax that lasts for the whole run. At the last optional installed trash, search both legal payments again when saving the cash might buy a win. The [two-server test](rust/ai/src/runner/fixtures/actions/server_replies.rs) covers winning on either server according to the bid, compulsory trashing and taking a free second prize.

For an [ice subroutine that installs cards](ai/iceConditions.ts), use only known cards, pile sizes and outstanding deck counts. An unbroken subroutine can restore a defense, move the prize or put ice ahead of the Runner. Prefer breaking an immediate threat. For one installation with only eligible faceup defenses in Archives, the [search](ai/runner/passage.ts) checks possible destinations and includes declining when optional. If another eligible card is hidden or an effect is unpriced, leave the continuation unresolved. The ordinary pilot can still probe. See the [replay analysis](bench/server-defenses/replay.md) and [paired historical games](bench/server-defenses/README.md).

See the [shared replay analysis](bench/server-defenses/replay.md), [paired matches](bench/server-defenses/README.md) and [engine turns](rust/ai/src/runner/fixtures/actions/access_trace.rs).

### Planning a run across turns

The [longer forecast](ai/runner/routeHorizon.ts) compares saving with drawing and installing complementary tools. [Run pricing](ai/runner/runs.ts) shares the budget across layers of ice and the steal. The [scoring forecast](ai/runner/scoreWindow.ts) can discount a remote that the Corp could have scored already, or contest it once a shortage of credits ends. Check both the cost of a miss on [blind central runs](bench/funding-the-steal.md) and [scores the Runner left uncontested](bench/uncontested-remotes.md).

### Choosing where to keep agendas

[Central exposure](ai/corp/centralAccess.ts) compares the distinct cards at risk in HQ and R&D. [Split runs](ai/corp/splitRuns.ts) spend one turn’s resources across two attacks. The Corp weighs keeping [cover in HQ](ai/corp/hqCover.ts) against committing to a remote. For a bluff, [decoy selection](ai/corp/decoy.ts) asks whether a plausible agenda would justify the same server and advancement counters. See [the ambush study](bench/credible-scores.md).

### Scoring before R&D runs out

[Scoring](ai/corp/scoring.ts) and [ice placement](ai/corp/icePlacement.ts) weigh a protected score later against an immediate attempt. The mandatory draw can make waiting too expensive. Check the remaining turns and the credits available for both defense and advancement.

### Planning two scores

[The next scoring window](ai/corp/nextWindow.ts) accounts for when income arrives and which credits a first score leaves for a second. [The schedule](ai/corp/scoreSchedule.ts) helps compare these lines with protecting the centrals. See [paired contest results](bench/worlds2026/contests.md).

### When the Corp rezzes

[Turn triggers](ai/corp/turnAssets.ts), [assets](ai/corp/rezAssets.ts) and [upgrades](ai/corp/rezUpgrades.ts) can have different deadlines. Preserve the option to spend credits on ice until the ability must be active. The engine’s [Smart timing rules](rust/DECISIONS.md) determine when the bot gets the opportunity to act.

For native play see [Corp rez decisions](rust/AI.md#corp-rez-decisions), [sabotage and Archives risk](rust/AI.md#dividing-sabotage-between-hq-and-rd) and [comparing native policies](rust/AI.md#comparing-native-policies).

### Magdalene and hosted programs

A hosted card can be installed or merely stored. Use the public installation state when estimating the active rig. Include the cost and timing of bringing a stored program into play. The [Magdalene study](bench/worlds2026/magdalene.md) separates seeing a chance to install, choosing to use it and completing the install.

### Deep Dive windows and damage after a run

For a payoff that requires several successful central runs, reserve the event’s own click and credits. A replacement breach can still count as a success. Consider the risk from tags and damage after the last access. See [the central-run study](bench/worlds2026/deep-dive.md).

### Psi games and close decisions

[Psi bids](ai/psi.ts) use the sealed menu, the public bid cap and what each seat can still pay after the reveal. Income from success can fund a steal only if success is still ahead and the pool is spendable. Account for damage before access, points from trashing and whether the Runner can survive a forced encounter by breaking just its damage subroutine.

The attacked remote can disappear before a paid ability window closes. Only plan a route, redirect or encounter while that server remains on the board. Both seats still rank the legal offers, including [choosing cards from Archives](rust/ai/src/psi/tests/decisions/access.rs) and [passing movement priority](rust/ai/src/runner/planning/sequence/tests.rs).

Take a guaranteed win or block when possible. When survival or immediate victory depends on guessing a secret bid, maximize the minimum chance across the replies that can be answered. If one legal reply defeats every bid, [Hard Skirmish memory](ai/revealed.ts) can also use the last eight voluntary, revealed opposing bids. Count observations of the same card with the same limit. Keep at least half the balanced distribution even against a predictable opponent. An unanswered legal bid remains a risk. [A production case and controls](bench/server-defenses/psi.md) illustrate the difference.

[Variation](rust/ai/src/variation.rs) can select among comparable ordinary plays. Skirmish callers supply a [private sample](rust/server/src/native/matches/bot.rs). Extra priority passes, payment prompts and reissued menus must not change it. Keep this separate from the engine’s random draws, accesses and damage.

## Reboot through New Normal

Use the active [Reboot](REBOOT.md) printing for costs, stats and abilities. A patch retaining the same rule can reuse its estimates. A replacement needs its own facts. Count a revealed reverse against the registered front and exclude pieces created outside the deck. See [the registry](registry.ts) and [historical estimates](engine/cardHints.ts).

Use the [metadata inventory](rust/ai/METADATA.md) to compare public hint
inputs with the compiled rule definitions across formats. Evaluate legal
continuations and strength separately.

## Checking a refactor

Run the affected [native scenarios](rust/AI.md#checks) first. For a
behavior-preserving change, [compare the same decisions](rust/AI.md#checking-a-refactor)
in both native policies. For a deliberate strategy change, use
[paired games](rust/AI.md#compare-win-rates) with the same decks,
difficulty and private samples. Keep registrations and the order of
deals fixed. A matching win count can hide a different decision.

From `game/` run `node --experimental-strip-types --test tests/ai/hints.test.ts`
for the browser recommendation contract. For offline search and neural
observation changes, run `cargo test --offline --locked -p trace7-sampling --lib`
from `game/rust/`. These checks use public deck lists and synthetic games.
Keep any private learning records outside the repository.

The retired TypeScript interpreter, opponents, simulator and comparison
commands are available at `fc21b43f7` for reproducing the archived studies
with their original inputs. See the [paired deck recipes](AI-archive.md#independent-damage-and-comparison-decks).

## Learned model

The Runner’s [remote estimate](ai/remoteBelief.ts) uses [board-only weights](data/belief.json) or, with an opposing list, [open-list weights](data/openBelief.json). Only the offline training process uses hidden outcomes as labels. The model influences which server to attack. Legal moves still come from the engine. See [training data and reproduction](AI-archive.md#learned-model) for the original evaluation.
