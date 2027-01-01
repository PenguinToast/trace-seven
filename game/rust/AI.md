# Native solo opponent

For a new effect, start with the [shared tactical facts](#shared-tactical-facts).
For a choice that looks tactically legal but strategically poor, follow
the [turn plans](#choosing-between-turn-plans), [score goal](#planning-toward-the-score-goal)
and [options lost to payment](#what-a-payment-precludes). Check the
[actual continuation](#keeping-a-plan-executable), then [compare the
policies](#comparing-native-policies).

The [server](server/src/native/matches/bot.rs) passes the [Rust policy](ai/src/lib.rs)
a typed [seat observation](rules/src/observation.rs), its own registered
cards, difficulty, practice context and the previous memory. Fixed Hard
Skirmish and the [optional admin opponent](../deploy/opponents.md) also
authorize the public counts in the opposing list. The policy
never receives hidden hands, future draws, deck order, or the random seed.
For practice actions and psi bids, the server supplies a deterministic
private sample independent of game randomness.

The [policy](ai/src/order.rs) sorts offers by their typed terms before
planning, breaking ties, sampling or committing memory. It maps the
chosen index and scores back to the caller's menu. The offline rollout
shortlist uses the same comparison. A translated caption, ability display
order or menu position must never determine a decision. When adding a
distinct action, expose its source, targets and costs within the seat's
visibility rules and check reversed menus in the paired decision audit.
For an anonymous search or sample, the engine numbers copies locally
within each group of identical offers. Only those offered copies count.
The number carries no hand or deck offset and no persistent identity.
When the offers come from a hand, duplicate numbering uses the same
canonical order as the visible choices, independent of private hand order.
For example, two copies of a revealed agenda offer the same pair of
numbers regardless of the gaps between them or any unoffered duplicates.

The [loop guard](ai/src/visits.rs) compares repeated encounters from each
seat separately. When the Corp keeps reinstalling an upgrade, a run event
can gain power on each encounter and a program can gain a virus counter
each time the upgrade is trashed. Track credits, power and these trash
rewards per visible copy. Spending a counter or moving another card into
HQ can make the next encounter different. A growing reward alone cannot
keep the bot in the same breach forever. Compare other virus counts
exactly because they can weaken ice or trigger a purge.
The guard recommends an existing exit and leaves the legal menu intact.

The [Neural adapter](server/src/native/neural/worker.rs) also applies the
guard before requesting a choice. It sends eligible offers in their original
order and maps the reply back to the full menu. The policy therefore records
the move it chose, even when the library predates a new loop check. A saved
branch carries the guard alongside the library's private history.

When ice can install a card from Archives, each lap of a run can replace
a facedown card on another server with an equivalent copy. At a decision
to restart the route, compare the cards visible in Archives and the
installed slot on each server. Ignore a fresh handle on a facedown card
that matches an observed copy in Archives. The Runner can compare hidden
slots without learning their titles. A different visible card, a changed
server or a dwindling resource can justify another lap. Otherwise the
Corp can pass on rezzing the ice or the Runner can choose to jack out
when offered.

An ice subroutine can install a second copy from Archives ahead of the
Runner and send the original to Archives. At the optional install prompt,
compare the Corp's visible position without the two rotating handles or
the cumulative encounter count. Keep the remaining distance, other ice,
balances and printed choices. On the third equivalent visit the guard
recommends declining that install. Declining a later replacement would
still install the card. Other targets remain available.

Treat revealed HQ cards as a multiset. The [observation builder](rules/src/observation/board.rs)
orders the visible prints by ID and assigns local slots for that decision.
The current access, focus, and matching offers share a slot, including when
two revealed cards have the same title. A slot carries no identity into the
next decision. Consumers that need card backs append the difference between
the hand size and the number of visible cards. Reconstructing the gaps from
the physical hand would disclose positions even with every hidden title removed.
When a publicly revealed card moves from HQ to the bottom of R&D, record
its departure after the destination resolves. When a private look moves
the top card, invalidate old depth estimates before attributing the next
draw to HQ. The observation omits the identity of that private card.

A remote can contain only one independent asset or agenda under the
[replacement rule](rules/src/corp/install.rs). When its identity
becomes public, [Hard remembers](ai/src/knowledge.rs) that each covered
neighbor is an upgrade. This inference follows the public handle until
it leaves, including when the asset leaves first. It neither assigns a
title to that upgrade nor classifies a fresh installation in its place.
Use the same eligible slot and visible advancement for run reward,
steal odds, deadline and asset risk. Reserve inferred upgrades from
the remaining pool and allow them to impose their own costs. Hosted
cards are outside this row. Older checkpoints start with no remembered
slot types and learn from new observations.

With a public list, [estimate the value of removing a covered
upgrade](ai/src/runner/access.rs) by its possible unlocated copies.
An unaffordable purchase contributes zero to the average. Use the
same trash value and withdrawal costs as for a revealed print. This
approximation charges cash for a possible approach toll when the
Corp can rez it. It has no proof of spare clicks. It considers
one purchase at a time.

In a [route](ai/src/runner/routes.rs), a click paid to prevent the
run from ending covers additional rows only if they fit in the same
activation. Price uncovered core damage and installed-card loss with
the [encounter threat](ai/src/encounter.rs) on each live row. This
penalty approximates a future rig loss. It cannot say which tool
the Corp will destroy, or rebuild every remaining layer for every
possible loss. Recompute at the encounter.

The [rules](rules/src/run/breakers/pumps/profile.rs) determine how long a
breaker increase lasts. Native observations separate the strength already
on the board by expiry. The [forecast](ai/src/runner/strength.rs) keeps
only additional purchases on each branch. Charge whole activations and
carry the actual gain on the installation that bought it. The same print
on another installation gets no benefit. A projected install without a
board handle uses its candidate print within the setup plan. A run ends
at a visit boundary, including a retry on the same server. Reprice later
layers if a purchase survived, and keep those gains in the search key.

The policy observes the public decision and scores the legal offers.
Its result includes a proposed next memory. The server plans without
holding a database row lock, rechecks the head and revision, and records
the proposed memory with the move. A retry, abandoned plan or abandoned
branch cannot update another decision's memory. Rewinding restores the
last observation and intentions on the selected branch.

The engine quotes the current options. A payout depends on the chosen
ability mode and counters on the exact copy. A restricted trash credit
cannot fund an ordinary action. For a hypothetical move, change only the
known inputs and ask the [play evaluator](rules/src/play.rs) again. It
distinguishes a failed prerequisite from one that depends on private
information. Only a legal offer on the current board authorizes a move.

The Runner's [funding search](ai/src/runner/planning/earn.rs) accepts
a net gain of clicks from a charged ability or a self-trashing one.
Count each offered activation at most once. The printed payout on a
charged card cannot prove that it has enough counters or that its
once-per-turn ability is still available. Recheck after using it.

For a [hosted program](ai/src/runner/hosting.rs), distinguish the click
to install from the credits needed to pay for it. Hard can keep a trojan
in grip for an unused identity install during a run. Recheck funding
after the run event, pair the program with an eligible piece of ice on
the attacked server and carry both choices through the prompts. Evaluate
a passage reward before passing that ice. A successful-run reward can
wait until the Runner approaches the server, leaving the activation
available to get through a newly rezzed guard. At an optional click
prompt, use the same turn-wide count as the passage forecast. Take a
free click and weigh later clicks against losing the installed copy.

Use the card's [resource instructions](cards/src/economy.rs),
[access terms](cards/src/combat/access.rs) and [ice rules](cards/src/ice.rs)
to price the result. For example, to forecast credits from cards added to
the grip, price each generated event using its own definition. A click
refund depends on what that particular copy observed while active.
[Hints](cards/src/ai.rs) mark strategic uses to explore. Any printed
quantity or predicate they reference must come from the card's executable
rule. Strategy weights and difficulty settings belong to the policy.
For an operation that pays both players, price both new balances and
check whether the grant enables a winning attack on a known agenda in
HQ or a remote. For a [tag payoff](cards/src/combat.rs), the action
and discard estimates use the removable resources or the affordable
number of free rezzes. Compare the value of sweeping the resource row
with the Runner's option to give up bad publicity. A later target
menu can reveal restrictions the initial estimate missed.

The [card inventory](ai/METADATA.md) compares typed declarations,
callbacks and public hint estimates by side and format. Use its flags
to find gaps worth exercising on real menus.

## Following a decision from planning to resolution

Start with the proposed result and work backwards to the legal click.
For example, access to a staged agenda requires a route, a surviving
grip and payment of both the approach toll and the steal cost. A draw
can make an attack safe and also remove the option to pay with clicks.
An exit on an earlier turn can inform the estimate of the ice without
creating a new instruction to draw.

The run event and its destination are separate decisions. At the
destination prompt, the event has already left the grip. Price the
remaining route against the same access threats as the final movement
window. Reconsider a retreat if the Corp reveals a new defense.

Both seats [count cards lost on access and paid to steal](ai/src/prizes.rs)
before awarding points. A winning steal ends the game before
[retaliation](ai/src/tolls.rs). Otherwise a series of steals pays for
each response and counts effects limited to the first steal once.
For a compulsory steal, Hard checks whether the remaining clicks and
credits can prevent a lethal hit before committing to the breach. Core
damage can leave a negative hand limit even with cards left in the grip.
A voluntary steal still has a separate decision at access. When the
access itself offers a choice between losing clicks and suffering
damage, the observation describes both outcomes from the card's branches.

Hard can [install and advance an agenda](ai/src/corp/install.rs) in an
open server when even the entire remaining stack and grip would fall
short. This estimate allows visible damage prevention. Recovering cards
from the heap can change the result.

| Question | Shared source | Where the forecast can change |
| --- | --- | --- |
| What does this copy do now? | [Card instructions](cards/src/economy.rs), [live offers](rules/src/observation/offers.rs), [remaining balance](ai/src/income/bank.rs) | Balance, counters, active face, legal targets or suppression |
| Can this line reach and take its reward? | [Layer costs](ai/src/tolls.rs), [passage](ai/src/runner/passage.rs), [arrival](ai/src/runner/passage/arrival.rs), [score search](ai/src/corp/score.rs) | Payment order, one-use effects, declining a rez, bypass, a revealed upgrade or a failed target |
| What is worth spending? | [Runner follow-ups](ai/src/runner/tradeoffs.rs), [central samples](ai/src/runner/closing.rs), [Corp breach estimates](ai/src/corp/breach.rs), [contested scores](ai/src/runner/contest.rs) | Matchup, observed cards, time to recover, exposed resources, other attainable scores |
| Does the plan survive its next menu? | [Intention](ai/src/intent.rs), [semantic ordering](ai/src/order.rs), [run memory](ai/src/runs.rs) | Recheck the current legal offer, then confirm the payout or stop before retrying |

### Choosing between turn plans

Hard Skirmish collects candidate first actions before committing to a
turn plan. The [common comparison](ai/src/plans.rs) prefers a funded
finish, then a line that avoids a modeled loss. Estimate the remaining
payoff in the acting seat's units. Compare voluntary alternatives by
their best result. For a choice the opponent controls, consider the
least favorable feasible reply. For chance, use the seat's estimate
of the possible outcomes. Equal offers have a stable semantic order.
Only the chosen action and its matching intention enter memory.

The [Runner searches](ai/src/runner/selection.rs) return the value of
preparing a route, making several visits or drawing for a missing
piece when available. An older search that reports only a first click
enters at the ordinary action's value. It receives no priority over
another search by virtue of being called earlier. Equivalent means of
paying for an action preserve its destination.

In registered Hard play, keep the route quote and arrival wallet for
each legal target of a run, event or activation. Price its follow-up
even when the immediate bid is negative or another route to a different
server pays more. An invalid approach or known lethal access has no
arrival. A server chosen for a paid activation stays attached to the
choice through the target prompt. A [probe](ai/src/runner/pressure.rs)
that can elicit a paid stop submits both the cost of its first click
and the value of the resulting attack as one proposal. The Runner
chooses again once the Corp actually responds.

On a short grip, distinguish an uncertain stop from a harmful hidden
encounter. A [paid hit at rez](ai/src/runner/passage/responses.rs)
can end the game before breaking or bypassing would help. Test the
outer guard against the Corp's payment options, remaining HQ cards,
projected grip and prevention. Use the share of remaining copies that
can do this. A hidden installation is a choice, so this estimate can
differ from how the opponent selected its ice.

The open-list Runner considers a [spare draw](ai/src/runner/preparation/refill.rs)
only after selecting a funded play. For routine ordering, ask the
same turn planner for two more decisions, with reordering disabled.
After paying for the play, would it draw next? After drawing a blank,
would it still choose that play? The blank fills grip without revealing
a title or adding an offer. The real menu after the draw may justify
a different plan. Neither projection changes the live intention.
The separate cover decision can still precede a purchase that leaves
fewer than two cards in grip when the Runner is untagged.

If the selected draw displaces an installation, remember the physical
copy until the next main action. A replay of a different move creates
no such [candidate](ai/src/runner/selection.rs). Check the card in
grip, legal offer and positive bid again. As with other nominated
plans, let the funded continuation compete on equal terms with
another ordinary installation or a basic credit or draw before
comparing danger, funding and scoring. When an event, ability or
attack leads, use the purchase’s own bid. The next main choice or
a change of turn retires the candidate. Following through can
still overvalue a delayed purchase relative to a new installation.

Price both steps together. Check timing, draw modifiers, grip space,
lethal replies and winning scores. A transaction can fund a second
purchase absent from today's menu. An installation can enable
[a wider breach](ai/src/runner/preparation/activation.rs) that needs
a further click for tag removal. Compare contests with and without
the refill. Check that the purchase actually enables the contest by
removing its benefit while keeping its time and payments. These
projections filter current offers. Skip reordering for newly enabled
run or stack-search abilities, a clickless refill recognized by the
[draw planner](ai/src/runner/draw_priority.rs), or an install needing
an [ice target](ai/src/intent.rs) the projection cannot assign.
The projection can miss a sequence outside the modeled routes or
reserve time for an answer the Corp never plays.

The [Corp](ai/src/corp/race.rs) can also move a likely draw ahead of
income if hand space and defenses are preserved. Keep known R&D cover
and enough mandatory draws to finish scoring. When R&D is empty, the
[Corp pilot](ai/src/corp/support.rs) uses a scored agenda's start-of-turn
return from Archives to draw an agenda or buy time to score one in HQ
or a server. It commits one card even when the ability allows a second,
so the next agenda stays out of R&D. With no scoring target left, the
pilot avoids cycling income cards indefinitely.

Hard also recognizes a prolonged HQ flood after drawing at least the
size of its registered deck. After turn 29, five consecutive turns
holding multiple agendas without scoring can trigger the same funded
scoring attempt as a recurring campaign. This covers returns during
runs without relying on a particular identity. A score or a break in
the flood resets the count.

On R&D, the [Runner](ai/src/runner/ordered.rs) can replace a single
access with a chosen position. Prefer a known payable agenda. With a
known miss or an apparent return to the top from Archives, vary the
blind position across turns. The Runner infers a possible return from
the public pile sizes and run effect, without identifying the returned
card. Preserve multiaccess and root accesses. A positional access by
itself supplies no evidence that the top card has changed.

If a discretionary installation would consume the buy-in for a held
transaction, [compare both orders](ai/src/runner/alternatives/financing.rs).
The financing prefix allows one wage and a known, unconditional payout.
The ordinary installation forecast then uses the money, actions and
surviving hand after paying for both cards. Decline a delayed purchase
when it forfeits a more urgent contest. Only the first click is committed.
[Prepared attacks](ai/src/runner/preparation.rs) can return up to
eight distinct first steps. Quote the arrival after paying for setup
and passage, and reprice the other contests from there. Compare
alternatives to attacking now, including drawing, funding, clearing
tags and installing. Copies of a strong play should not displace
all the other ways to spend the click. An installation parameter
such as a specific ice or server belongs to the chosen physical
copy. Carry it to the targeting prompt and check the legal choices
again. Continue to reassess the attack after setup.
When the stack is exhausted, an income program can occupy the memory
needed to reach a central. Compare the same
[funded coverage](ai/src/runner/development.rs) as a trade-in, but
without inventing a rebate for an ordinary installation. Require the
surviving rig to keep its existing coverage and the post-purchase
bank to cover two crossings and meet the working balance. Carry the
chosen release into the live memory prompt.
[Clickless funding](ai/src/runner/investment.rs) uses the offered ability's
power cost, fixed credit gain and the balance on the installed copy. For
a remote attack, Hard Skirmish can compare one withdrawal or the full
payout from a dedicated source, with an optional credit click before
launch. A withdrawal is still possible with only the run click left.
Carry the reduced balance into the next contest. If a new encounter
exceeds the break budget, check whether the offered sources together
can fund an access-preserving break against a stop or lethal damage.
Count each copy once and reassess after each withdrawal. This recovery
check covers the current ice only.
[Project the consequences](ai/src/runner/alternatives.rs) using the
same route and access quotes as the live decision. Check how many
clicks are left to recover from damage, pay for prevention or clear
tags. Then check contests for other agendas with the tools that
remain. An unpaid steal or a withdrawal earns no agenda points.
Even a sole proposal gets a forecast. If every proposal leaves a
modeled loss, reopen the comparison to include draws, tag removal
and useful income. Check for a funded opposing score as well as
damage. A last click spent on recovery could concede the game.

For ordinary action budgets, `action_clicks` includes the implicit
click on basic actions and installations. A zero in the offer's
click field alone cannot establish that an action is free. Keep
the quoted price of abilities and runs, and account for any refund
when it resolves. A paid activation that returns clicks still needs
its initial click.

The [Corp searches](ai/src/corp/plans.rs) compare points scored,
points denied, time to a funded score, a reachable kill, threats
to the centrals and the payoff of development. A draw that might
find an attack competes with an executable score on its chance of
success. A [rez during a run](ai/src/corp/defense/investment.rs)
compares the affordable passage and retreat replies to spending and
saving. It uses the same [staged agenda deadlines](ai/src/runner/race.rs)
as the Runner. Run credits can pay for the current steal and expire
before a contest on another server.

The [scoring search](ai/src/corp/score/frontier.rs) keeps up to
six alternatives by score quality and six by remaining money and
clicks. Merge the two sets. When the ending budget is
known, compare a funded follow-up score or protected installation
and the strongest plausible breach on the Runner's turn. Preserve
the physical scoring target. When [defending](ai/src/corp/development.rs),
compare funding existing defenses with buying another layer. Check
whether the Runner could still contest that objective with its
visible tools. Budget rezzes and advances from the same pool.

The [next score in the same remote](ai/src/corp/horizon/reuse.rs)
can affect an ice installation or a score before the full game-winning
sequence is known. Carry the remaining clicks, credits, draws and
reusable defenses through the third Corp turn. Charge for any unpaid
rezzes and refresh only the income still due. Price the Runner's
reply at each exposure. A lone score earns only the advantage over
other vacant protected rooms. With no second held agenda, weight
eligible outcomes of one compulsory draw by the remaining registered
copies. Treat that return as conditional and keep proven wins separate.

When the sole score needs all remaining clicks for paid advances, Hard
can [earn first](ai/src/corp/horizon/joint/funding.rs) to keep a central
defense affordable. Reserve the money for both centrals and the room
together. Allow a wage and the final advance next turn. Compare the
points held after an immediate score with progress after waiting,
discounting the deferred award by half. Weight both by the estimated
chance of surviving the reply. Require a winning central steal at
stake and count any theft of the deferred agenda as a loss. This
conservative comparison covers plain scores with a known HQ sample.
Hidden answers, mandatory discards and later actions can change the
outcome. An immediate win always takes priority.

#### What is available to spend

Use [the seat's installed cards](rules/src/observation.rs) to count
advancement donors, the proceeds of Mass Commercialization and rezzed
ice. Visit each host before its descendants. Preserve the viewer's masks
and exclude held cards and attached conditions. Keep direct root and
protecting rows for distance, server occupancy and breach targets.
The [scoring regression](ai/src/corp/tests/combo.rs) needs both the
counters on a hosted agenda and those on ice to win, then checks both
sources have been drained exactly once.

For a [prospective rez](ai/src/runner/passage/quote.rs), count the
other unrezzed ice the seat can identify. A Corp installation on a
known ice-only host qualifies without disclosing its name. A hidden
asset on a different host does not. A hosted defender can reduce the
price of Reverb without adding a layer to the route. A program on
that defender can affect the route through the host's server.

A [simulated position](sampling/README.md) must retain what the acting
seat has already done. For example, the third repeated action can
refund a click. Rebind public progress to copies in the proposed deal.
Return no simulation if a live effect needs an unavailable owner.

#### Planning toward the score goal

In fixed Hard Skirmish, both seats can compare plans before locating
enough agendas to win. Keep three questions separate.

1. [When can a player pay?](ai/src/plans/window.rs) Reserve actions
   for installation, passage, scoring and access. Spare clicks can earn
   credits or draw cards. Reprice automatic income, finite sources and
   visible click losses at each turn start. A known profitable operation
   can fund a Corp reply if its initial price fits. The same budget is
   used to forecast a staged score. A later window starts with the
   original inventory, so only the increase is new income.
2. [Which answers can arrive in time?](ai/src/corp/horizon/answers.rs)
   A costly answer may expire a draw earlier than a cheap one. For a
   single-card answer, count each eligible copy once at its latest
   affordable draw. The hidden hand and draws are one ordered sample
   without replacement. Check the event and its damage costs against
   the grip at the projected play step, including draws and earlier
   plays. Both seats use the [same payment split](rules/src/pay/accounts.rs).
   Spend event-only balances first and deduct any shared payment from
   the credits available for passage and theft. Only recurring balances
   refresh between turns. An unrestricted payout can buy a tool after
   the event is paid. Run credits cannot fund an earlier install.
   For overlapping combinations of a tool and
   funding, take the strongest supported lower bound.
3. [What would winning the prize change?](ai/src/plans/goal.rs)
   Remove scored, removed and contested copies from the registered
   agenda supply. Use each seat's award on each remaining print.
   Count how many additional successful scores or steals this prize
   saves on average, using equally likely subsets of the other
   positive prizes. Express the difference in points of an average
   prize. For example, if all other agendas give two, the first point
   toward seven saves a whole contest. Going from six needed to five
   saves none. Use actual points for terminal checks and when the pool
   cannot support this estimate. The calculation stops at the goal
   and caches identical award pairs. It estimates progress conditional
   on captures. It does not predict win probability, the split of
   future prizes between players, or how long a contest takes.

Use these estimates in the ordinary comparison of legal actions.
The [budget](ai/src/plans/budget.rs) carries the remaining bank,
clicks and committed sources through an ordered plan. A payment
due now uses available money. A later payment can spend intervening
actions on [withdrawals](ai/src/plans/window/account.rs) or wages.
Unused clicks expire at the turn boundary. Hosted proceeds from
success enter the balance only after success and still cost an action
to withdraw. Compare plans starting on both sides of a proposed
payment. The opportunity cost is the difference between the best
remaining plans, including the possibility of switching objectives.
The immediate funding search and both seats' forecasts use the same
per-counter sale and remove the spent copy. A renewable account
that pays at least the alternative wage even *after* emptying may
also replace today's wage with a larger withdrawal.

For Hard Skirmish, a once-per-turn payout or the final withdrawal
from a finite account competes with the same wage. Price the follow-up
with the activation spent or the account gone. An installed ability
that pays on success can compete here on an empty approach. Keep its
actual destination, check the known breach costs, and credit the
payment only in the successful branch.

* The [Corp](ai/src/corp/horizon/lane.rs) compares two preparations
  of a scoring remote, starting from up to two held agenda profiles
  or a possible next mandatory draw. Quote the other seat's answers
  after earlier turns spent earning, drawing or splitting those
  actions. The schedule for scoring two agendas when HQ repeatedly
  holds several uses those same replies at each staging date. A
  Runner with the right tools can spend every spare click earning.
  Keep an agenda in HQ when a protected fast score is
  available. The [joint comparison](ai/src/corp/horizon/joint.rs)
  includes the installation and contingent rez of first layers on
  HQ and R&D alongside scoring in either order. Paying for one probe
  can leave the other central exposed or delay a score. A decline
  preserves the bank but exposes the cards behind the ice. Date a
  possible theft from the first exposed turn even when the scoring
  payment arrives later. After installing a stop, count spare clicks
  available to fund both its rez and the next score. Even without
  a profitable score, compare defenses that keep the same number
  of cards in HQ and leave the remote alone. In each plan, measure
  the gain over declining both rezzes. Require an improvement on
  the incumbent's best continuation. Cap it at the extra protection
  the change buys, excluding any defense both plans can afford.
  The simultaneous two-central case covers only simple stops. Use the
  [tactical comparison](ai/src/corp/horizon/central.rs) when the
  joint forecast cannot price a reply.

  In ordinary Hard action windows, the [defensive setup comparison](ai/src/corp/plans/setups.rs)
  keeps the incumbent's best supported continuation and quotes other
  offers against it. A setup spends at most two offered actions. It
  can combine compatible ice and upgrades, a theft current, a cash
  receipt or an agenda placement. Remove the exact copies from HQ,
  debit withdrawals from their sources and reserve the early advances
  needed to threaten a score. Fill spare clicks with wages.
  A blind draw takes a click
  and gets the same opportunity to follow up with an existing defense.
  Evaluate the actual draw on the next menu. Distinct-action bonuses,
  specialized card sequences and verified scores keep their own
  planners. Replan after every action.

  Value a defensive investment by the attack it prevents, the
  scoring window it gives up and the future use of that installation.
  Putting the same ice on a different server changes future coverage,
  so each location keeps its own development value. Keeping a card
  in HQ can reduce the chance of a steal. Price that benefit on the
  actual hand remaining after the play and any required discard.

  A receipt can also fund a defense already on the table, leaving
  the proposed card available for later. Compare that use of money
  on equal terms with protecting a central, taxing thefts or shielding
  a staged agenda. Only the reduction in exposure beyond keeping the
  same hand and leaving a click unused counts toward funding. Take the
  better of the two estimates for the receipt. When recurring draws
  have left the Corp holding agendas long enough to start a funded
  contest, apply the same comparison to standalone income. Keeping
  an agenda safe in HQ for one more turn cannot justify taking another
  credit every turn if it buys no additional protection.
  A plan that depends on
  a second purchase must improve on buying that second card on its own.

  For each resulting board, the [Runner reply](ai/src/corp/breach/split/replies.rs)
  compares staying home, repeat accesses and two different destinations.
  Entries, multiaccess, installed tools, counter limits, agenda payments
  and timing of income use the same rules as the other contest estimates.
  A successful HQ approach can improve the next R&D breach even when
  HQ has no agendas. Use the same [power limits](ai/src/runner/central.rs)
  as Runner planning. After a single-card R&D breach, price a second
  access to a fresh top only on the branch where a nonwinning theft
  removed the first card. A stopped probe can leave enough clicks to
  attack elsewhere. Visible income assets can justify an attack when
  removing them denies more than the cost of doing so.

  Try cheaper sets of ice as the rez budget falls. Carry ordinary
  credits and spent recurring rez credits to the second approach.
  Quote optional root defenses from the remaining bank, including
  credits saved by leaving ice unrezzed. On a live ordinary approach,
  [ice activation](ai/src/corp/defense/investment.rs) uses that same
  comparison if buying ice would forfeit a root defense that shuts
  down the attack. At this point the Runner has paid to launch and
  cannot draw or work for credits in the middle of the run.

  Weight the best improvement per possible event or tool across all
  targets before combining hidden-hand probabilities. The forecast
  allows one such answer at launch. It estimates the strongest threat
  to the Corp's actual hand and remembered R&D, without giving the
  Runner policy access to either. Value expected points up to the
  remaining goal, add a premium for ending the game and charge for
  the actions and money committed. Compare the reduction in this
  threat with the scoring opportunity displaced by the purchase.
  This is a short forecast. It omits repeated ice installations on
  one server, arbitrary rez orders and multi-card Runner combinations.
  It measures potential losses with Corp knowledge. The Runner may
  choose differently with partial information.

  Price the grip needed to [contest a score](ai/src/prizes.rs)
  in the immediate, draw and scoring forecasts. A forced discard
  or plain net damage without a break or alternate payment uses cards
  on the way in. A winning theft still requires its entry and steal
  payments, but the game ends before retaliation. Otherwise include
  the first theft hit. The forecast does not assume spare resources
  to avoid it. It approximates prevention and mixed subroutines.
  Charge draws against both the stack and the clicks left to earn.

  For [repeated HQ visits](ai/src/corp/horizon/joint/probe.rs) and
  discards, use the same passage cost, income actions and accounts
  as for a single visit. Bad publicity renews each time. Spend the
  current installed balance once. Carry the actual number of clicks,
  wage actions and credits consumed into the next contest. This
  estimate repeats one reusable passage and excludes consumable tools
  and uncertain entry or steal costs from the repeated attack.
  Two passable layers can together protect a funded score. Before
  qualifying that room, consider the crossing if the Runner pays only
  for mandatory stops and the chance of drawing a cheaper answer.
* The [Runner](ai/src/runner/alternatives/strategy.rs) reuses prices
  for the rig and up to five held or drawable tools. Compare the
  [ordered attacks](ai/src/runner/alternatives/strategy/schedule.rs)
  on HQ, R&D and a time-sensitive remote over this turn and the next
  two. Budget one persistent installation, an optional future draw,
  recovery and the fees for each attack. Branch on paying a steal fee
  and on losing a conditional income receipt to an affordable stop.
  Discount repeat HQ samples. Count fresh R&D positions once as
  mandatory draws advance the top. A filtered
  draw sees more cards than it adds to the grip. Estimate when the
  Corp can install and rez one new stopper, or activate a single
  identified guard. If the Corp has already chosen among several
  possible hidden guards, leave the attack to the tactical forecast.
  Ordinary changes from the unspent position are limited to one
  point in either direction. When success can fund an extra attack,
  compare the remaining schedule with and without the new deposit,
  wider access or reduced Corp bank. Hold the first payment and
  cards sampled fixed. A previously unaffordable guard can return
  once the Corp recovers its rez money. Convert only the additional
  opportunity to a tactical bid, capped at one further hit, with
  credit for growth already in the first bid. Both the route and
  schedule use [the same counter rules](ai/src/runner/central.rs)
  for what a return visit can access.

Both seats use the same [cost and value of an agenda](ai/src/plans/goal.rs).
Split passage and theft against a single [run grant](ai/src/accounts.rs).
Only the remainder after reaching the prize can pay for it. Success
income arrives after passage. An unused grant expires on exit and
bad publicity supplies a fresh grant on the next run.

Track recurring run credits separately. The Runner's schedule can
install a new source, spend HQ-only credits before central or general
run credits, and carry the unspent balance into another attack.
A projected tactical visit reserves eligible balances for the rest
of that turn when the payment split is uncertain. At activation and
refresh, both seats use the [rules for recurring amounts](cards/src/bonuses.rs)
with visible points, link, ice and counters in the surviving rig. For
example, an active Hivemind contributes to Pheromones at refresh.
It never transfers counters or adds cash to an existing balance mid-turn.
The forecast assumes no future counter gains or unobserved ice changes.

For a fixed-price installation, [the rules](rules/src/runner/install/price.rs)
price the incoming print against the surviving rig, its origin and the
turn's installation history. A program that has left play still used
the first program discount. A new turn clears that history. Discounts
reduce the ordinary cost to a minimum of zero before additional fees
such as a named-card tax apply. A legal offer remains authoritative for
a particular host, an optional payment or X. Pricing a hypothetical card
does not grant permission to install it.
A mandatory installation competes for cash before the run and uses only
eligible sponsors. Reserve prior sponsor spending when buying two tools.
If a changed rig leaves the source uncertain, the longer schedule
quotes the next installation without the sponsor.
Pay access damage before a steal and apply retaliation only if play
continues. The joint forecasts conservatively reserve cards for retaliation
without assuming reusable prevention. Runner continuations try each distinct
cash, click and grip payment and a budget that covers any one of them.
A draw before an access consumes its click, a stack card and part of any
turn limit. On a wide blind breach, the immediate forecast approximates
outcomes with repeated payments of each price separately. Later attacks
reserve one payment per visit. The Corp separates hit and miss when a
central attack samples one card and the possible scores have the same
payment. Wages spent to enter funded count on a miss too. A more complex
payment, another draw needed before entry or a second theft at a different
price can force the joint comparison to defer to the tactical forecast.

#### Recovering after a payment

[Recovery pressure](ai/src/income.rs) is relevant to both offering and
denying a draw limit. Check the unscored prizes in the Corp list and the
live damage sources before pricing its removal. For [blind central
attacks](ai/src/runner/closing/visits/exposure.rs), compare accepting an
optional fee and declining it after the first possible access hit. Estimate
lethal net replies with the remaining Corp money, known damage sources
and chance of a payable operation in HQ or the mandatory draw. A recovery
draw helps against the reply only. This approximation does not price every
later hit or all combinations of operations.

The [net attack calculation](ai/src/tactics.rs) combines distinct charged
assets with a funded operation under the same three clicks, bank and
off-run prevention capacity. The Corp attaches legal first actions to
its sources. The Runner knows public assets and estimates only a
restricted set of possible operations. It considers a second copy
after a run only with evidence for both copies. The immediate defense
estimate divides spare actions between refilling grip and paying for
prevention with the post-purchase balance. Later contests use a
conservative reserve without paid prevention. A draw can also prepare
for a theft. Weight cards still needed by each prize's remaining copies.
Include known start hits and cover for one possible operation only
when the theft leaves play ongoing. Losing those cards to an ambush
can undo preparation for a later steal. On the first blind central
access, compare that shortfall with the chance of a lethal reply.
Charge the larger cost once if the Runner takes the hit without
stealing. A successful theft already prices its own payment.

[Breaks and prevention](ai/src/runner/directives.rs) that consume
an installed card share a selector and an estimate of remaining
expendable cards. A replacement that stays installed facedown can
pay again. Keep the shield and replenish supplies when net damage
is plausible. In the off-run forecast, both seats count at most
one use per shield, limited by available stock and only after the
last opportunity to pay for a break. This can undercount protection
across separate hits. Recheck the rig after each actual payment.

Keep three questions separate when [forecasting an install](ai/src/runner/planning/install.rs).
A facedown card is still a physical copy the Runner can sacrifice. Only
[faceup installations](rules/src/observation.rs) contribute printed types
to strength, including programs hosted on another card. Removing a host
also removes its descendants from the forecast. A blanked faceup breaker
still counts for strength but cannot supply an active break ability.

The [sampler](sampling/src/features/board.rs) keeps the observing seat's
print and the original board slot, even for a facedown installation.
In the 32-column rows, column 6 marks a back, column 19 keeps the
installed-this-turn flag and sets the inactive bit (2) for facedown
Runner installs or blanked cards, and column 26 marks hosted Runner
installs. These are zero-based indices. [Expert features](sampling/src/expert/models.rs)
count active tools separately from physical rig size. Neither estimate
grants permission to break a subroutine. Use the legal menu for that.

The [breaker quote](rules/src/run/breakers.rs) uses the projected faceup
rig, prior successful runs, a Runner trash of their own installation and
the run event. A new attack can keep the turn discounts. It drops the
previous event and any resolved breaker tax. Add the attacked server’s
active fee once per break activation, after discounts.

The [trash quote](rules/src/bonus/trash.rs) accepts a known installation,
a proposed root or a print in a pile. HQ and R&D cards receive global
discounts, facedown Archives taxes and applicable run effects. Only an
installation can incur installation and local fees. A first-trash credit
arrives after payment and can be spent once on the same branch. The
[pricing scenarios](ai/src/runner/fixtures/actions/prices.rs) check these
thresholds from both seats and against actual purchases.

A [paid trash](ai/src/runner/access.rs) carries damage from active
observers to the next card in an ordered breach, even for trashing
from a pile. The departing observer fires before removal. Later trashes
lose its contribution and respect the spent first-installation limit.
Both the tactic and the live prompt check the total against remaining
grip. This forecast does not count speculative rezzes or prevention of
the harm triggered by trashing. Voluntary trashes and steals compare
survival with and without payment. Both reserve the remaining clicks
for drawing cards or funding prevention. If removing a card could
stop a lethal reply, repeat the check after taking it out of the
visible server. Count its final hit before removing it.

The [value of an income card found by a draw](ai/src/runner/economy/acquisition.rs)
is its improvement over held plays and wages available in the same time.
Deduct the purchase, funding and play actions and the cost of consuming
a card. Weight the best attainable margin by its chance of appearing.
Do not spend it in the position that pays for the draw. Separate estimates
for finding useful tools and income can overvalue draws when using both
would exhaust the same bank.

#### Pricing cards whose location is unknown

With a complete Runner stack estimate and an open Corp list, the
[reserve for uncommitted credits](ai/src/runner/tradeoffs.rs)
leaves room for a purchase and a central breach. It estimates the
largest purchase in grip or in two draw actions and includes
visible passage costs and a possible steal fee. A held, unrestricted
one-click income event can pay for the breach after the Runner covers
its printed cost. A future draw may arrive after the breach, so
keep its full purchase price in reserve. Let a later visit take
the cheaper route. Two draws can also replace cards lost to a purchase,
theft and a known start hit. If more recovery is needed, it competes
with the two actions available for income, as do extra clicks spent on
entry or theft. Drawing, earning, trashing and tolerating harm use
this estimate when pricing ordinary credits. Taking the largest cash
cost and time loss separately can overestimate the reserve. The
estimate can also overvalue unused expensive cards and omits hidden ice
and some restricted payments. The ordered schedules still check the
actual purchases and payments before recommending a sequence.

With the Corp list available, the [central estimate](ai/src/knowledge/hq.rs)
adjusts the odds in HQ using relative protection, recent sightings
and likely installations. A higher expected agenda count in HQ leaves
fewer copies for the other locations. When enough slots remain to
identify chosen discards, their estimated agenda odds are one third
those of a random unseen card. Blind mills retain the deck odds.
The [Archives estimate](ai/src/runner/closing.rs) prices one affordable
steal among the cards the Runner saw move unseen from R&D. With a full
Corp list, Hard also considers how many places remain for a winning
agenda. It keeps the usual scouting value for chosen discards unless
Archives covers more eligible hidden slots than all other locations
combined or the remaining payable winners cannot all fit elsewhere.
It then estimates the chance of a payable win across the entire
face-down pile at the lower discard odds. A mixed pile uses the higher
of these two estimates because both can count the same physical card.
Neither estimate identifies a hidden card or guarantees passage.
Hard reserves grip for known hits and the largest trap hits the
remaining hidden slots could hold.
That conservative reserve can miss a profitable risk. A free ability
that trashes its source to breach Archives with an empty root uses
the same estimate without paying for a run or earning run rewards.
These assumptions can fail against a Corp that bluffs or routinely
discards agendas. HQ breaches can revisit
known misses. Confirmed payable winners keep their actual share of the hand
ahead of the estimate for unobserved slots. Taking an affordable fresh R&D card before the mandatory
draw fulfills that part of the schedule. The [route forecast](ai/src/runner/contest.rs)
discounts access for an unseen guard the Corp can afford and the
Runner cannot pass. Keep a [probe](ai/src/runner/pressure.rs) in
the comparison if that very payment opens a second attack.

The [card-by-card forecast](ai/src/runner/closing/access.rs) uses
the corresponding central odds for each unknown draw. It removes the sampled copy
and keeps the chance of drawing a known card unchanged. A
[second visit](ai/src/runner/closing/visits/progress.rs) can draw
a retained card again. For several accesses, applying the odds on
each draw can give a different result from adjusting the chance of
at least one hit across the entire breach.

Recompute after every observed action. The short schedules include
only a few replies and omit many triggered effects, optional draws,
reshuffles and multi-card combinations. The longer estimate retains
the agenda distribution and score deficits without assuming that
today's ice, rig or income persists to game end. Neither estimate
certifies an outcome.

#### Combining known prizes

The [Corp score planner](ai/src/corp/score.rs) can earn a second
award at the first score. Check the card's free zero-draw option
for [adding an eligible agenda from HQ](ai/src/corp/agenda_rewards.rs).
Reserve a distinct held copy through the entire advancement payment.
Use its printed points to check eligibility and its actual value on
entering the score area to price the award. It does not trigger a
second score effect. The recycling prompt checks the same recipient
as the subsequent placement, even with two agendas installed.
If the payment consumes the copy, a later draw cannot guarantee the
award. Replan after receiving it so it cannot count again toward a
future finish from HQ.

When enough distinct agendas are known, both seats can
[chain paid outcomes to the point goal](ai/src/plans/chain.rs).
Each step starts with the previous step's turn, bank, clicks, points
and inventory, and marks the physical prize claimed. Quote the price
of each supported tactic outside the search when it stays valid.
Compare at most six prizes, keeping three positions per depth and
trying at most 51 transitions per call. Pruning can miss a finish.
Missing a finish never certifies a loss. A conditional finish is a
tiebreaker below verified wins, safety and tactical utility.

* [Corp](ai/src/corp/score/frontier/finish.rs) compares immediate
  scores of equal gain and reply risk before the small budget
  tiebreaker. Start with the paid line's remaining bank, exclude
  its target and carry the cost of one reusable guard through the
  known agendas in HQ. Count intervening mandatory draws and score
  payouts. Stop at the goal or when R&D cannot fund another window.
  The room must remain protected against future Runner tools.
* [Runner](ai/src/runner/alternatives/continuation.rs) prices
  repeatable routes with the surviving rig. Spend the same bank and
  grip on successive known remotes and respect steal limits. Allow
  one intervening Corp turn only if recovery is viable and no
  unclaimed known score is due. A known central prize can be the
  final step this turn if the preceding action preserves the read.
  Reuse the [deck exhaustion check](ai/src/runner/exhaustion.rs)
  for a visible recycler that can change Archives or shuffle R&D.
  Assume the priced defenses stay in place. A new install, draw or
  reveal can invalidate a line, so recompute at the next decision.

#### Adding a plan

When adding a plan, describe the reusable effect on the card or
offer. Return its legal first action and the payoff from the search
that verified the budget. Keep the assumptions about uncertain
replies with that search. For example, both seats recognize the
same [repeatable tagged ability](ai/src/runner/exhaustion.rs).
If a central success unlocks the held resource, compare routes with
enough grip, credits and clicks left to install it. Favor an open
central when the main reward is the installation. Once tagged, a
backup in grip or another disposable guard can keep the engine running.
The [Corp](ai/src/corp/attrition.rs) estimates what removing it
prevents given the cards left in R&D, access to Archives and the
cost to get through resource protection. The Runner checks how
many activations it can fit before the next mandatory draw.
Test both a situation where the plan pays and one where changing
the budget or the opponent's reply makes an alternative better.
Follow the winning proposal through the next legal menus.

Hard Corp's [score search](ai/src/corp/score.rs) can pay for an
[operation](ai/src/corp/support.rs) that earns credits and places a
counter. It takes the income first and carries the chosen agenda
through the mode and target prompts. A split placement counts only
that agenda's share. A placement cannot collect a paid advance bonus.
For otherwise equal scores, the search accounts for the income the
Corp could earn by keeping the operation. The next score and defensive
reply use the actual remaining balance. The Runner's
[score forecast](ai/src/runner/contest/window.rs) uses the same
placement and income, checking the opening payment before applying
either. An unlocated operation contributes only its chance of being
available.

When a cost requires trashing an [installed card](ai/src/corp/install.rs),
Hard Corp weighs its remaining income, protection, counters and hosted
cards. A unique installation is never its own spare copy. An unused
identity ability can reduce the expected loss if the cost triggers a
search with free installation and rez. The estimate requires an exact
inventory of R&D, checks the printed price and caps the benefit at the
click and credits saved. It excludes unique replacements and those with
additional rez costs. The subsequent legal menus determine the card and
destination. The estimate does not predict whether it will survive.

The Corp looks for a funded combination of installed net damage and
legal operations with any identity. A recurring hit that requires
an unprotected root competes with other plans and stays hidden until
its first useful turn start. Optional recycling weighs active draw
denial, affordable damage and the value of leaving an ambush in
Archives. A paid, nonlethal [selection](ai/src/corp/attrition/selection.rs)
also considers whether its last click would leave a prize undefended.
The operation that opens Ark Lockdown’s naming prompt is still identified
by print because its callback has no typed preview. Target selection
uses the public heap, installed abilities and any authorized list.
A matching source only suggests that the Runner might be able to
recover the card. Opaque effects such as Trope’s shuffle can be missed.

These searches are bounded. Current-turn scores can carry a complete
budget. Staged agenda deadlines look ahead up to three Corp turns
and two further Runner turns with fixed defenses. Other estimates
usually cover the current turn and the next reply. Some candidates
quote a sequence but project recovery
only after the first irrevocable step. Projections of ice capture
consumed sources and one surviving emergency install. They can miss
partially depleted counters, conditional effects and unknown replies.
The post-score estimate covers one immediate Runner breach. It
can miss a newly drawn breaker or repeated runs. Some changes to
the hand or room on score require a specialized search in place of
the ordinary post-score budget.
Within a specialized search, pruning can still discard an alternative
before the comparison. Lower difficulties and prompts resolving an
already chosen ability retain their separate policies.

### Repricing an attack

The [steal forecast](ai/src/prizes.rs) distinguishes cards from the
grip, eligible installed targets and cards shuffled from the rig. It
checks a proposed installation against the same printed predicate as
an existing target. A known prize can justify buying a program even
when it adds no ice coverage. The more conservative multi-server
search avoids planning another contest with a rig it just spent.

The [strength forecast](rules/src/run/strength/projection.rs) separates
the current value from the change still due on encounter. For active ice
the observed strength already includes public modifiers. A proposed rez
starts from its candidate face, destination and public counters. Both
seats use the [rules calculation](rules/src/run/strength.rs) for printed
strength, attachments, server bonuses and the rig. The Tungsten Tailor
reduces an unadvanced Ice Wall to zero before the encounter. Ice Carver
applies on entry. Neither can lower an active Lotus Field.

The [encounter planner](ai/src/runner/allocation.rs)
can combine an optional strength reduction, virus counters and a
[paid ice removal](ai/src/runner/disrupt.rs). Both seats reserve the
allocated copies across layers. Removal needs ordinary run money and
may also take a tag. The live policy rechecks the exposed strength,
the current prompt and the next legal ability after each payment.
Outside the allocated route the Corp considers at most one additional
expendable reduction. This estimate can miss longer combinations.

When the Corp can spend a tag to end the run, the Runner checks
[encounter effects](ai/src/runner/routes.rs) before pricing subroutine
breaks or trace bids. A bypass skips that encounter. Preventing a tag
can keep the route open when the tag is an effect. A tag required as a
cost must still be paid. The forecast reserves ordinary credits for
paid prevention and counts each expendable response once. A conditional
response can still fail when the actual encounter resolves.

Being required to start a run still leaves the Runner free to let it
end. At the last layer of ice, Hard checks whether spending clicks
would let the Corp return a visible non-agenda from Archives to the
top of R&D. It can save those clicks when HQ is empty, every card in
HQ is a known miss that cannot be trashed, or the returned card would
cover the entire R&D access. Even one unknown card keeps HQ in play.
The Runner still weighs extra accesses and independent rewards. When
success would set up an event requiring all three centrals, both the
launch and the encounter reserve clicks for the other runs and for
playing the event after paying to get through the ice.

The [setup planner](ai/src/runner/preparation.rs) can buy a missing
reduction before the attack. If a basic draw and a flexible income
ability lead the menu, it checks whether drawing first can open a
guarded, advanced remote with the current bank. Only the unordered
remaining stack is available. On a hit it compares the new install
and run with taking the income, including the clicks left to steal.
This is an ordering heuristic when the draw was already competitive.

The [preparation check](ai/src/runner/passage.rs) prices lethal
outer rezzes for basic attacks, events and installed run abilities.
A last-click central attack can wait if one draw retained through
discard would cover the paid hit and any unavoidable row. At
[movement](ai/src/runner/passage/responses.rs), a bypass still leaves
the Runner exposed to an earlier payment on rez. For a hidden inner
guard, the exit check requires a copy seen on this approach, another
possible copy, a funded hit and a way to draw. Visible wins and urgent
score races can justify that risk. A second attack after a steal
competes with recovery in the ordinary turn comparison. The forecast
checks whether even one remaining tag enables a funded lethal reply.

The [allocator](ai/src/runner/allocation.rs) also considers removing
ice whose ordered rows leave the Runner alive but exposed. It compares
letting the rows fire with paying for the removal, including any tags
the removal gives. Both seats use the [operation forecast](ai/src/runner/danger/response.rs)
with the Corp list available to that seat, start-of-turn income and
spare clicks for credits. This filter checks basic tag clearance at
the quoted layer. It treats an unseen operation as possible and does
not search every way of recovering after the breach. The encounter
rechecks the offer against the actual grip and remaining clicks.

Check both directions when a Runner repeatedly starts and abandons a
run. Before launch, including an urgent asset removal, check whether
the bank and remaining clicks can cover a
[reply to success](ai/src/runner/danger/response.rs). At movement,
reprice the [known remaining ice](ai/src/runner/selective.rs) with
the current counters and hosted tools before retreating from lethal
damage. A change in information or a reward paid before access can
justify a different live decision.

The [damage plan](ai/src/tactics/response.rs) can replace a spare
credit click with a withdrawal from a loaded Corp asset. The Runner
checks the same public balance and can reserve a held income event
when the approach leaves the grip intact. A [heap
installation](ai/src/runner/planning/heap.rs) for immediate income
requires a live paid ability, an eligible sacrifice if required and
positive proceeds. Recheck the balance at each menu and again before
an optional discard install. A credit spent then cannot buy out a hit
on the Corp turn. This search omits longer chains of installation
triggers and unknown cards.

For a damage ability that trashes an advanced asset, both seats
[count the missing counters and activation clicks](ai/src/tactics.rs).
The [Corp](ai/src/corp/attrition.rs) checks for a flatline in combination
with legal operations. If the hit alone would force a refill, it can
compete with ordinary actions even before it becomes lethal. The
estimate discounts a delayed hit because the Runner can trash the
asset, and preserves money needed to defend an agenda.

For a discretionary trash, check recovery on both sides of the payment.
If removal costs the last defense, recalculate with the rezzed target
gone. That asset may be the only way to fund the attack. On a second
central run that would spend this defense on the final click, compare
the [sampled win chance](ai/src/runner/closing/pairs.rs) with the
chance of a publicly fundable response. This comparison assumes
unlocated cards are uniformly distributed. It covers a line missing
at most one unknown damage operation, with a separate exception for
an imminent Corp score. At movement, spent credits are sunk. A
retreat that leaves the Runner just as exposed cannot restore them.

Before a successful run, [reserve planning](ai/src/runner/danger/response.rs)
also considers an attack requiring two unseen copies. It compares the
chance of having both in HQ after the mandatory draw with 1/40, a rough
price for a basic click over ten Runner turns. A known copy, visible
recovery, an incomplete registration or exposure on this turn restores
the more cautious test. This estimate assumes uniform draws and cannot
predict what the Corp deliberately kept.

The [Archives inference](ai/src/knowledge/archives.rs) checks whether
an install subroutine fired between observing the encounter and moving
past the same ice. It compares the fully revealed discard piles, the
installed slots and the uninterrupted public record of HQ arrivals.
If all the possible occupants of a new remote root have the same
print, that print enters ordinary root memory before the next agenda
sample. Missing history, shuffles, ambiguous occupants and hidden
discards defeat the inference. It never matches a discarded handle to
the new installation.

A pool debit illustrates which parts to share. The printed rule gives
both seats the same loss and transfer at a balance and tag count. The
Corp knows its operations and can compare the attacks funded before
and after playing one. A last-click Runner can only estimate exposure
from available copies, likely HQ size after drawing and prerequisites.
Neither seat counts a hosted credit as money removed by that operation.
Resource trash uses the basic fee quoted by the rules, the visible
copy's future income and, at the live Corp menu, additional costs.

The [knowledge ledger](ai/src/knowledge.rs) distinguishes known
positions from unlocated copies. A wide breach consumes a position
even when its face is unknown. A draw plan for a winning steal must
use a card that can still occupy one of those positions. A paid psi
contest can fail, so budget the approach and the Corp's next reply
even when a win is possible. On a blind multiaccess the Runner checks
whether a draw covers a possible agenda, its steal cost and a reply.
It does not enumerate every possible ordering of hidden damage cards.

For an effect preventing scores on the turn of installation, the
Runner uses the [scoring deadline](ai/src/runner/contest/window.rs)
of known and possible agendas to decide whether to buy or retain it.
This one-turn estimate excludes staged agendas. Hidden cards may share
an acceleration tool, so the probability of having at least one such
score is approximate. A [Corp search or batch install](cards/src/orders.rs)
can impose a scoring lock, supply income or allow optional draws.
Carry those terms through the search and each placement. Re-evaluate
the room and the bank before taking another optional placement.

When repairing an omission, check acquisition, retention, preparation,
the live choice and the opponent's forecast. Use a position where only
one prerequisite changes. Play the resulting plan through the rules
and check what it achieved. For unusual card sets compare decisions on
the same board, then test the whole policy on fresh deals. A winning
example alone cannot establish that the strategy generalizes.

Forecasts are estimates. The Corp may lack the installation turn of an
opposing card. The Runner prices potential ambushes individually, so a
sequence of paid traps can look more dangerous than the Corp can afford.
Recheck the next legal decision after each actual payment or interruption.

For [remote access](ai/src/runner/preparation.rs), compare the possible
hit with the cards the Runner expects to have at access, including cards
lost on the way in or drawn on success. Hand size matters at discard.
A Runner with a three-card limit can survive six damage with six cards
in grip. With three cards, both four and six damage are lethal. Drawing
may be impossible. Hard still prices an advanced threat supported by
the public list, faction or prior sightings when the stack is empty,
and can risk the run against an immediate scoring threat.

For ice, use the [ordered row terms](rules/src/observation/row.rs).
Whitespace illustrates the distinction between an instruction and its
preview. The public warning flags a credit loss. The first instruction
removes up to three credits, then the next one checks for seven in the
pool. Breaking the first row changes the budget needed to pass. Temporary
run credits cannot satisfy that check. Use the actual rows in policy
tests, including replacements and any broken or fired rows.

The Runner samples candidate prints from the remaining public distribution.
A [layout](ai/src/runner/horizon/layers/defense.rs) fixes the possible
faces. Each defense pays for its rezzes outside first and prices each
encounter against the remaining Corp pool. For example, with 13 credits,
rezzing Ice Wall and then Dark Pool leaves nine and puts Dark Pool at
strength two. Declining Ice Wall leaves ten and puts it at strength
three. The [Corp planner](ai/src/corp/defense.rs) also accounts for
eligible recurring credits. A credit paid from a card leaves the pool
unchanged. The layout search considers the greedy defense and up to
four alternatives. It can miss other combinations and changes caused
by later triggered abilities.

The [Runner planner](ai/src/runner/planning/sequence.rs) checks whether
earlier visits can fund a winning run. It prices the actual order of
payments, saves enough cards for damage and counts temporary credits only
until that run ends. A successful-run reward can pay access costs but
cannot fund the encounter before it. After each decision the planner
rechecks the public defenses and remaining budget.

A successful run can pay without any access. Price both possibilities
when a breaker would forfeit the breach. A separate question is whether
the Runner can live through the trip. [Pass triggers](ai/src/tolls.rs)
can fire even after a full break or bypass. Both seats account for
the damage. The forecast credits free prevention at most once on a
route. Independent quotes for repeated visits may conservatively omit
it. Recheck all available protection and a possible clean stop when
the actual ice is revealed.

[First-success rewards](ai/src/runner/routes.rs) can pay at any server,
including an empty Archives. Evaluate the installed or prospective card's
draws and conditional income with the current link and identity. A chain
of visits can collect that reward only once. A [mid-run program search](ai/src/runner/deployment/reactive.rs)
returns a price and a separate projected rig. When taking the hit, paying
the ice directly or using another breaker, discard that projection.
Only the paid branch can reuse the purchased program on inner ice.

The [Corp planner](ai/src/tactics/dig.rs) checks whether cards from R&D
could complete an affordable score or damage sequence. It treats remembered
cards at the top of R&D as fixed. For the remaining draws it samples
without replacement and counts each winning hand once, even when it
supports multiple plans. It rechecks the actual cards after each draw.
The fast-score search and the live transfer prompt use the same supply
of advancement counters. They protect agendas ready to score and prefer a
non-agenda donor with equivalent supply. The recipient remains the goal
until the operation resolves.

To add a scoring tool, describe its effect, costs and legal targets on
the card. The [score search](ai/src/corp/score.rs) composes those
effects across different cards. Its [counter balances](ai/src/corp/score/balances.rs)
track physical copies separately, including new grants, limited transfers
and transfers of the entire supply. A payout based on counters uses the
balances when that operation resolves. A grant can thus fund the fee for
transferring those same counters if taking the payout leaves them in
place. A second transfer needs counters left on a real donor. Cards spent
from HQ reduce the hand available for subsequent fees and effects.

An agenda can pay an expend cost for a winning score. For an earlier
score, reserve enough [Archives recovery](ai/src/corp/score.rs) for
the agendas already there and the new expenditures. Count the capacity
of one available, free source that survives the proposed install.
Recheck the draw and deck risks. The plan assumes that source remains
available until the retrieval window. When the expend changes the
card's handle, [validate the move](ai/src/intent.rs) from HQ to
Archives before applying its advancement to the planned recipient.

[Searches and recovery](ai/src/corp/retrieval.rs), decisions to preload
ice and decisions to keep an agenda in HQ use that same scoring query.
Price the resulting hand, legal room, clicks and credits after the first
action. Only a live first choice can be executed. Recheck the plan when
the next menu arrives. Forecasts stop at nine steps or 384 expanded
positions per target. They prefer one donor for a limited transfer and
one eligible guard for a grant. They can miss lines involving a different
order, unmodeled restrictions or a more complex target split. Test a
new effect by playing through its prompts to the outcome and by removing
one necessary resource or changing one target.

A [development ability](ai/src/corp/supporting_assets.rs) can require
every remaining click. The [shared payout](ai/src/income.rs) reads
its activation cost, unconditional credits and draws. Before spending a
click elsewhere, check whether the cash covers the forgone basic credits,
HQ can hold the agendas even after an unlucky draw, and R&D can meet
the next mandatory draws. Keep immediate wins and staged scores ahead
of this opportunity. Recheck any optional installs and plays with the
new hand and balances.

For a known remote containing only assets and upgrades, the
[access trace comparison](ai/src/runner/access_trace.rs) asks what
winning adds. Losing still gives access to the source. Compare that
purchase with the best other removal after paying for the trace, entry
and trash. Use an unboosted trace when planning and the actual bid at
the prompt. Keep success and clean-breach rewards in both outcomes.
In a remote with just that upgrade or known income behind it, value
removal by the cheaper of a future tie and removal plus a return trip.
Limit the current denial to the income left after entry and trash.
For a future agenda, estimate the chance of one in HQ after the next
mandatory draw using known locations and the remaining deck list.
Without a reliable list or a known agenda, use only the visible cost of
returning for this estimate. Choose the larger benefit because the
same visit cannot both remove the campaign and steal its replacement.
The Corp uses the same remaining payout and removal cost to bid.
With no other card to defend it bids zero. With a single exposed
income source it bids just enough to leave a tying Runner short of
the removal price, counting visible alternatives and restricted funds.
It preserves a winning score and will not pay the entire payout to
protect it. Mixed rooms and unpriced effects retain separate estimates.
A separate reaction to trace success, such as damage or a tag, can
give a reason to bid even when the cards available would be identical.
Treat unknown cards, agendas and central accesses separately.

When a successful run lets the Corp return the only unrezzed root card
to R&D, Hard checks the target rule against its known title or every
possible agenda in the registered list. It prices the cards left in the
remote after that return, including any other upgrades. It can still
run to prevent a winning score or to trash a defense it can afford
after passing the ice. With several unrezzed cards it cannot assume
that one return would remove every chance to steal.

For an advanced remote behind an access restriction, the
[Runner](ai/src/runner/access_trace.rs) compares beating the trace now
with trashing the upgrade and returning. Both plans pay for passage and
the possible steals from the same starting balance. When the defending
prints are known, the [planning code](ai/src/runner/planning/replies.rs)
checks up to 32 affordable combinations of ice and upgrades. More
complex or concealed defenses fall back to the general route forecast.
The [tag evaluation](ai/src/runner/tags.rs) considers both a score on
the next Corp turn and retaliation at the end of this run. A Runner
facing lethal retaliation needs a way to win or remove its source before
the run ends.

Both seats read the cost of returning a stolen agenda to R&D. Clearing
a tag protects the points only if the recovery spends a removable tag.
The Corp still needs a legal activation on that specific stolen copy.

### Opening plans and changes of target

At the [mulligan](ai/src/opening.rs), Hard considers whether the Corp
can score two agendas on their install turns and recover enough money
from one to fund the other. Otherwise a second agenda can tie up HQ
before the first defense is in place. Against a registered Corp list,
a Runner holding only conditional income or draw looks for an affordable
specialist against early ice that can stop a steal. A redraw needs a
possible improvement in the Runner's own list. Matching a breaker class
is an estimate. Actual passage also requires strength and payment.

[Corp defense](ai/src/corp/defense.rs) accounts for the Runner's ability
to switch servers. A first affordable layer on an exposed central can
outweigh another layer on a closed server. Multiaccess, the points at
risk and an imminent score can reverse that choice. The Corp can risk
a short agenda in a new remote after an unprotected asset has survived a turn.
Evidence that the Runner checks those servers lowers that incentive.
When a trace has only one payoff, selecting an installed Runner card,
the observation checks for an eligible faceup target with the resolver's
selector. A trace with no such target remains legal but gets a play warning.
Both seats also check the remaining stake before increasing a live bid.
Other stakes, including failure and margin effects, keep their own value.

The [Runner](ai/src/runner.rs) weighs the cost of a guarded, single-card
breach against developing repeatable income or wider access. Cheap runs,
successful-run payouts and a possible win for either side preserve the
incentive to run. [HQ estimates](ai/src/runner/closing.rs) use recent
public sightings and the distribution of ice as limited evidence.
Account for the route's expenses before counting payable agendas.
An access-forfeiting breaker can still serve an objective that replaces
the breach. A skipped encounter spends no breaker counters. On all
difficulties, budget grip payments for manual boosts and breaks on
the route and make those payments at the encounter.

For a guarded HQ or R&D, [setup](ai/src/runner/preparation.rs) compares
an attack after buying a tool with the same budget and clicks without
the tool. [Bypass planning](ai/src/runner/planning/bypass.rs) prices
visible layers in encounter order, spending power and turn allowances
per copy. An unused Corp stop can deny a last-click bypass. Both seats
use the card's breach effect to count stored accesses up to its cap.
The Runner can load an R&D breach at HQ and preserve the clicks to
spend the counters. A single-counter confirmation and a numbered choice
both represent an access count.

[Installation quotes](ai/src/runner/development.rs) price a program
search and its target together, including memory. An install intent
retains the physical host through a search with an anonymous menu.
[Heap recovery](ai/src/runner/planning/heap.rs) considers which program
pays for the trade, including whether a spent account can legally
reinstall itself. Its fresh balance only counts after installation.
For a blind central attack, releasing memory must preserve the rig's
known coverage. A breaker that loads on access has prospective setup
value but contributes no counters until a trash actually resolves.

For a proposed program purchase on a [funded route](ai/src/runner/allocation.rs),
both seats re-evaluate the strength of existing breakers using the
[projected rig](ai/src/runner/planning/install.rs). Count the newcomer
and remove a program that would leave play. Apply the change in the
printed bonus to observed strength so unrelated modifiers survive.
A temporary substitution with the same identity does not add a program.

The [alternate route](ai/src/runs/central.rs) for both seats includes
central bonuses that a mandatory tag activates before the breach.
After payment those bonuses enter the ordinary quota. A first tag can
also buy a discounted installation. The initial forecast and live
target selection share the installation bid. When a tag pays for weakening
ice, the install can interrupt before the strength changes. The Runner
projects only the weakening still owed on this encounter, then compares
the [pass cost](ai/src/runner/allocation.rs) before and after paying for
the install. The live strength and legal choices stay unchanged. An optional
grip purchase cannot spend money already needed at the destination. At the final
action choice, check whether a [refunded run](ai/src/runner/boundary.rs)
serves the same destination. Preserve that destination through a second
menu and avoid assuming success through a facedown guard.

If removing the last tag would reduce access to HQ or R&D, Hard
[compares both orders](ai/src/runner/closing.rs) on a known route.
It assumes the same passage costs in either order. Running first
reserves the click and pool credits needed to clear. Only clearing
first makes its payout or extra clicks available for the steal.
The wider breach must improve the chance of a payable steal and
compete with an affordable purchase, draw or credit. After access
the Runner can reconsider the clear if an unexpected steal costs
the reserved click.

### Shared tactical facts

When adding a planner, start with the rules' typed effects and the
current seat observation. Use the same public calculation for the
opponent's reply and the acting seat's forecast. Hidden prints, inferred
responses and each side's opportunity costs belong in the caller.

| Question | Shared path |
| --- | --- |
| What can the Runner pay? | [Hosted accounts](ai/src/accounts.rs) classify each physical balance once. Carry each holder’s remaining balance from installation into later activations, events, visits and the final steal or bid. One credit may qualify for more than one cost. |
| Can the Runner cross this ice? | [LayerCost](ai/src/encounter/cost.rs) distinguishes entry, an already paid encounter and bypass. Settle an emergency install against its own eligible sponsors before pricing the activation. [RouteFunds](ai/src/runner/allocation.rs) pays the sequence and preserves required Stealth on ordinary tolls. Use `layer_cost` to forecast a future break. `row_price` covers only the pump and rows. [Passing and approaching](ai/src/tolls.rs) can incur separate charges. |
| What will a central run yield? | [Run terms](cards/src/run.rs) resolve arrival and the count. [Public allowances](ai/src/runs.rs) distinguish the pile, one-use grants and the bonus for accessing more than one card. |
| Could this room score next turn? | [Requirements](ai/src/tactics/scoring.rs) use the effective known requirement or estimate from public facts. [Local placements](ai/src/corp/score.rs) include the cost in clicks and credits in that room. |

Use [remaining income](ai/src/income.rs) and the
[contest bank](ai/src/corp/contest.rs) to estimate how quickly either
seat expects the Runner to recover. Compare finite withdrawals, including
the last partial one, with the actual repeatable rate. Count each copy
once. A marked layer can allow a paid bypass on successive runs.
Purging counters delays a recurring attack only until the Runner can
replace them. Check installed-card payments as well as cash for a steal.

For an attack on an unknown guard, [installation
planning](ai/src/runner/preparation.rs) uses the same physical host
choice and per-row payment as the live bypass. Compare the proposed
attack with the identical payment and no mark. A lucrative success
by itself does not justify buying a tool for the wrong layer.
Both seats check whether the Corp can [sacrifice a local
guard](ai/src/encounter.rs) after it is passed. An ordinary run can
still pressure the Corp to consume that defense. The Runner cannot
count on a contingent event receipt for the return visit.

For an [optional breach replacement](ai/src/runner/drain.rs), compare
the funded access with the transfer, including tags and the strongest
contest lost in another room. Use the same comparison at launch and
on the replacement menu. Apply the chosen change to the pools once.
A stop removes success receipts and preserves the Corp's balance
after its encounter expenses. Run-only funds can pay for a theft
or drain and expire before the follow-up. For a variable paid drain
also compare the smallest payment that denies as much of the next
score window as the maximum affordable payment. This assumes score
affordability increases monotonically with available cash. Other
partial payments and arbitrary counterplay are outside this comparison.
Check the time and money to clear tags and the Corp's affordable
punishment with the resulting balances. The fallback estimate for
optional transfers still prices nonlethal exposure in click units.

Use the [physical install](ai/src/runner/planning/install.rs) for a
discounted purchase or mid-run deployment. Before the picker opens,
`grip_install_candidates` includes visible cards on active hosts that
allow their cards to be installed as if in the grip. Once the picker
opens, `offered_install` uses the exact copies the rules offer. A
storage discount applies only to a copy on the host granting it.
Installing a card from Bling leaves the grip intact, even if a second
copy is in hand. Only actual grip cards protect against damage or pay
a discard. The Runner accepts the free hosting offer with a click
left to use the card and at least one more card in the stack to draw.

Use `program_install_price` in [hosted accounts](ai/src/accounts.rs)
for an immediate purchase or an install through a tutor. Carry the
restricted spend from the first purchase to the next. First-use
rebates expire, persistent discounts remain, and a retired source
cannot pay. Dedicated companion balances respect the subtype of the
purchase. An installed bank that pays at run initiation must reach
its printed threshold. Its payout arrives after the event and entry
charges and can fund the encounter. A live lethal encounter can justify recovering a tutor
from the heap before buying the breaker. Recheck after releasing memory.
Check the Corp's ability to intercept a trashed program before relying
on reinstalling it. A search for a growing central access program can
use the repeated-run budget and bind the title through the install
menu. Only quote this purchase when two visits to a known route leave
a possible agenda affordable before a purge.

For a [purge](ai/src/corp/purge.rs), project the counter changes on
the visible rig and run the same encounter allocation again. Keep
protected counters and non-virus solutions. If an exposed R&D lets
the Runner rebuild the full threat on the next turn, compare the
purge with a funded layer that stops or slows the repeated attacks.

[Corp retrieval](ai/src/corp/retrieval.rs) compares the score with and
without the extra physical card. Ask the same completion search about
both staged and held agendas. Extra copies can matter when there are
enough transferable counters. A local discount can enable a score in
combination with a saved placement. Recheck cost, target, timing and
counters when each menu arrives. For an access restriction, estimate
the bid needed to deny a **funded steal**. A restriction that leaves its
source accessible may still permit removal followed by a second run.

[Retrieval](ai/src/corp/retrieval.rs) and [cleanup](ai/src/corp/loss.rs)
ask whether the Corp can still complete a score without one physical
copy of an operation. At cleanup use the same search before
discounting a duplicate operation that can add counters or clicks.
A copy needed to score a held or staged agenda next turn keeps its
ordinary retention value. Include automatic income and ignore unknown
draws. The quote assumes that the position and remaining bank survive
the Runner's turn. Recheck after each selection.

For a last-click score with optional recovery and room in HQ,
test whether moving one physical agenda out of Archives interrupts a
funded, freely stealable win. Compare the new HQ, R&D and split
attacks with the same central exposure calculation used to place
guards. Prefer a rescue only when it reduces that risk. This bounded
comparison cannot price every future on-steal effect.

Use the card's power-purchase rule at the projected encounter as well as
the live installation. Carry the purchased strength forward without
buying the same counters twice. For conditional income, report spare
memory and link to the same payout function from either seat. A change
in the rig can switch the income off. Public score-area abilities that
cost a removable tag are part of the same tag threat used for bidding,
subroutine choices and clearing tags. A tagged status alone cannot
pay that cost.

Tag forecasts use [the next Corp action](ai/src/optional.rs) as the
deadline for operation damage, exchange and resource loss. Keep every
physical tag for the current encounter, breach and immediate abilities.
For an unconditional turn-start callback, share its queued instructions
through `MandatoryTurnStart`. A rezzed, active copy can supply a clear.
Recheck the reply without it before paying to trash it. During the
Corp's action phase that removal has already happened, so a fresh tag
can still enable an attack this turn. A later operation adds its tags
after any automatic removal. Reassess if a source leaves play.

For two possible tag attacks, [the damage sequence](ai/src/tactics.rs)
charges clicks, funding, physical tags and prevention from one balance
for both seats. Corp uses real cards in HQ. Runner allows a second
listed hit only if the pair could reach HQ by the mandatory draw.
Outside a last-chance decision, require evidence of at least one
location. Paying off just one tag can deny the second hit even if the
first remains affordable. This bounds possible damage without estimating
the probability of holding the pair.

The [funding menu](rules/src/pay/accounts.rs) exposes a one-credit
substitution when a hosted source earns an otherwise missed reward.
Keep the recommended payment if a warning, a required Stealth payment
or the loss of the source makes the substitution unsafe.

Test a shared forecast against the actual rules menu and continuation
from the same position. Include a nearby position where one resource,
permission or target is missing. Two seats can agree on an incorrect
forecast. In particular, passing unrezzed ice can trigger a payment
without triggering an encounter.

Aggregated forecasts pool a restricted balance only if it applies to
every relevant breaker. This can undervalue mixed rigs. Repeated runs
do not assume that spent accounts refill. For an unbroken approach the
Corp covers a possible bypass while the Runner requires evidence it can
retain the bonus. A live menu supersedes either estimate.

For a decisive remote, price a replacement at full memory using the
remaining rig. Remember the program to release only when the chosen
install starts that plan. The search can replace one program and checks
the actual release menu. Current strength and other projected statistics
on surviving cards may change after the replacement. When discarding
from grip, keep copies that add coverage on another physical host or
enable repeatable access.

Passing ice, making a successful run, breaching and stealing are separate
outcomes. Both seats check whether breaking a row forfeits access when
forecasting an ordinary remote breach. A public success blocker can
suppress a payout without suppressing the breach. Forecast end-of-run
money separately from the money available during access.
In a two-card remote, an active [success reaction](ai/src/runner/access_trace.rs)
can return the only possible agenda to the top of R&D. Check the
printed target predicate for the known face or every registered
agenda. Exclude the protected steal from the itinerary. Use the
ordinary arrival balance and trash quote to price removing the
defense. Also [value delaying a winning score](ai/src/runner/contest.rs)
if the Runner could take the agenda and survive when left in place.
Discount that delay if the Corp can draw, reinstall and score on
its next turn. The forecast does not assign a hidden return or
precommit to a second attack on R&D.

[Breach replacements](ai/src/runner/receipts.rs) compete with access.
Price a hosted withdrawal or a program recovered from the heap in
the position after passage. Count the replacement on the successful
branch only, then compare the actual offers again at the breach.
A first subroutine that unconditionally ends the run may guarantee a
draw on a stopped run if the initiating event pays for resolved rows.
Do not fund that outcome from rows after the stop.

[Breaker retention](ai/src/runner/retention.rs) distinguishes payment
to break from payment to keep the breaker. Charge before departure
when later encounters require it. A disposable activation can open
one last layer. Both seats track that use on the route. When the
outer guard is unknown, estimate whether each remaining print can
be rezzed and would consume this particular copy. A second program
only protects it against guards that the second program can answer.
Weight the draw and purchase needed to replace it by that risk before
investing a click in a spare charge. A winning breach need not save
the tool. Future runs
currently carry forward an exact spent balance for only one breaker.
Inspect the typed steps of optional triggers for retention, free
turn-start runs and on-score damage. A free run that prohibits paid
abilities has a different set of routes from an ordinary run.

For an [optional run reward](ai/src/runner/benefits/grants.rs),
use the typed instruction on the legal target when available. A recurring
credit refill can go to either side. Choose a depleted Runner account,
including an identity, and prefer credits that can pay more of the
installed abilities. This estimates flexibility without forecasting which
payment will come first. For an untyped target, require the observed
source's sole printed trigger.
A power counter can open a visible R&D guard, pay a dedicated ability
or replace a counter spent on access. Compare one layer at a time.
Raising exact-match strength can strand a breaker. A grip exchange can
also collect a printed trash reward if a replacement draw is available.
Skip ambiguous offers. [Rig sales](ai/src/runner/development.rs)
compare a refund and draw with the remaining payout on the offered copy.
Preserve a disposable last break against matching or unknown ice. A
possible first-run sale cannot pay the upfront cost of launching the run.

[Paid accesses](ai/src/runner/cross_access.rs) use the rules' account
eligibility, suggested payment and public pile size. The launch estimate
prices one purchase. The actual menu rechecks remaining accesses and
funds. A contiguous remembered R&D prefix or known HQ contents can
justify a [winning run or a setup click](ai/src/runner/closing/pairs.rs)
before clearing tags. Unknown responses can still defeat an estimate.

The [Corp and Runner income forecasts](ai/src/income.rs) use the same
turn-start payout for each active source, given the current balances and
hand sizes. For a finite campaign, the Runner values only the remaining
installments. A click spent collecting from a bank has an opportunity
cost. The [scoring forecast](ai/src/runner/contest/window.rs) compares
the opponent's next score with and without the source, keeping its
duplicates. Even a last installment can matter if it makes a winning
score affordable.

When considering a [new Runner campaign](ai/src/runner/setup.rs),
Hard prices each copy separately for both installation and discard.
Compare attainable payouts with the purchase price and a basic credit
for the install click. Spending a hosted credit on an eligible held
card reduces the balance available for later payouts. Count at most
five turn starts, capped by the remaining cards in R&D. Use two starts
when a [remaining agenda](ai/src/plans/goal.rs) could win the game for
the Corp in one score. Without a usable list, assume a three-point
agenda is possible. This rough horizon cannot predict when the Corp
will draw, defend or score that agenda.

[Run selection and access](ai/src/runner/access.rs) use the live fee for
each visible or remembered installation. Unknown cards have no quote.
The rules and both seats read the remote entry fee from the active
identity's [access terms](cards/src/combat/access.rs). Charge it before
each installation, including a replacement access from another server.
Forecast a whole steal when planning a run or bid. During an ordered
breach, debit entry once before pricing the remaining steal or trash.
Temporary credits used for entry cannot pay again. Trash-only credits
cannot fund entry. When the breaker would prevent access, also consider
passing without it if the remaining damage is survivable and no row
would stop the run.
The rules expose which installed alternatives are ready, including the
charges and per-turn use required to trash without paying credits.
The Runner can therefore recheck a known remote when the fee, funds,
available tools or value of preventing a score changes. A forecast is
conditional on the current board. The access menu remains authoritative
after any intervening rez or change in funds.
Compare the payoff of each installation separately. Leaving one known
card does not remove another card's value or an independent run reward.
An access tool and a pool payment share the same target valuation.
Account separately for a charge, grip cost and draw after removal.
An empty stack removes the draw payoff, but the tool can still deny
the Corp a valuable card. For a known card on an unguarded server,
also try buying a dedicated trash account before paying for removal.
Include only an allowance or load available on installation. Both
seats check the same target and location restrictions on the current
balance. Money only usable against installed cards cannot clear R&D.
Price event sponsors before an attack,
including replay from the heap. They cannot pay an entry toll or
install the replay tool. Compare spending a companion balance with
saving it for one other offered event before or after refresh.
If the first payment from an installed card charges a breach ability,
include its unused, capped bonus on paths that make that payment.

When an attack plan needs cash or a card, [the setup click](ai/src/runner/draw_priority.rs)
can use an unconditional repeatable payout with the same draw and more
credits. Preserve first-draw rewards, finite resources and scripted clicks.

For [Corp scoring](ai/src/corp/score.rs), price extra advancement with
the card's actual point schedule. Keep the recipient through payment
and repeated counter allocation while the same copy remains eligible.
Price the foregone use of counters on a donor. A funding click can
preserve an operation that would be unaffordable after installing ice,
or fund a score from HQ next turn without exposing the agenda now.

Use [trace](ai/src/trace.rs) and [psi](ai/src/psi.rs) consequences from
both seats. The ordinary trace ceiling can yield to lethal damage or a
known winning steal if the remaining balances cover its independent
fees. Check steal restrictions before spending on a psi game.

Face-down discards alone are weak evidence that the Corp is holding
agendas in Archives. Price the [payoff of a miss](ai/src/runner/directives.rs)
separately. An open Archives can charge a growing breaker against a
stronger visible guard, or reveal the next R&D card while the Runner
still has a click. Count this opportunity once while there is a fresh
discard to check and the run actually breaches Archives.

### What a payment precludes

Separate legal cost, consequences on resolution and the value of the
remaining options. The rules expose the physical copy's counters,
effect, eligible targets and current price in the acting seat's menu.
Prefer executable instructions for simple optional branches. For a
callback, supply a typed preview when a competing decision needs its
payoff. A price on its own says little about whether a player should
accept. An amount of zero may select the first subroutine.

[Partial breaks](ai/src/runner/selective.rs) compare executable prefixes
of the same ordered picker at launch and during the encounter. Test
the marginal price of each *activation*, including rows left in a paid
batch. Carry ordinary, temporary and hosted money through the known
inner ice and steal. Admit typed damage, tags or credit loss only within
the supported cases. Protect against lethal damage and effects that
prevent the intended access. Conditional harm, unrevealed inner ice,
finite activations and unresolved trigger order limit this forecast.
For a mandatory payment from the grip, use the same retention bids
as for discarding. Recognize an unlabeled interface payment only
when the focused breaker has a printed grip cost and all eligible
choices are physical cards in hand. A staged multi-card payment
compares the copies still available in the menu.
The same attachment forecast can preserve an affordable tool that
immediately removes a visible guard after the run. Compare a toll
with a card-funded break through the remaining known ice and theft
before deciding to let the row fire. Paying the outer toll frees
cards reserved for its break. Reallocate those cards to inner ice.

[Runner tradeoffs](ai/src/runner/tradeoffs.rs) price a delayed purchase
through the end of the next Runner turn. A held income event or a breaker
that opens a known central competes with a paid trash, trace, break or
sequence of visits. Counts of surviving copies reflect random damage.
Repeatable income changes how soon the bank recovers. Credible tag and
net damage replies also change which costs are tolerable.

A [paid tag and hit](cards/src/combat/access.rs) can be a single
instruction or two steps. Read the same consequences for the Corp's
payment, the Runner's launch and the last opportunity to leave. For
an unadvanced unknown singleton, a possible lethal operation after
the hit can justify checking the room earlier next turn. Test surviving
grip and tag protection, the Corp's *remaining* bank, known income and
spare actions. This precaution applies on the last click, when neither
seat has a plausible one-agenda finish. It checks possibility rather
than estimating the joint probability of the trap and the operation.

[Contests for staged agendas](ai/src/runner/race.rs) compare positions
after spending and saving. From the rest of the Runner turn, alternate
up to three Corp turns and two more Runner turns. Compare the earliest
funded score with the earliest affordable contest, including the needed
clicks, grip and time to clear a dangerous tag. Hard uses this comparison
on discretionary central runs, certain exits after a reveal, break
subsets, trash payments, bids and the Corp's choice to rez elsewhere.
Reconsider a clean stop on the last layer revealed after the chance
to jack out. Count the other contests *before* committing the payment.
The Corp considers the Runner saving their money by retreating. Use
still-located public reveals for a specific card in the other hand.
A projected random loss invalidates that certainty. An advanced unknown single root is weighted
over remaining listed agendas and the public probability of an agenda.

The forecast holds defenses fixed, skips unrezzed ice and approach
choices, and considers limited setup and income, including one held
install or transaction. It cannot anticipate every combination, future
draw or bluff. Use the current menu again when a fact changes. Basic
reserve and ranking heuristics still apply outside the modeled options.

The [Runner's observations](ai/src/knowledge.rs) distinguish a known
installation from a new face-down card in the same room. Repeated
non-agenda accesses lower the estimate for a fresh placement there.
This evidence decays over turns. It cannot identify the replacement.

At the opening, price a designated server's balance through two
possible early runs on an open central. Reconsider after the Corp
installs defenses. Near the end, compare the time for a repeatable
income purchase to out-earn basic credits with a fresh, payable
chance to win on an open central or contest a likely final score.

### Keeping a plan executable

For ordinary run events with an open opponent list, compare the same
[ice forecasts](ai/src/runner/contest.rs) before playing the card and
when choosing the destination. Value guaranteed income on failure,
income for ice passed, and the breach separately. Hard estimates each
unknown guard independently using encounter costs, the remaining prints
and both banks. This can miss cumulative costs and interactions between
guards. The risk discount is heuristic. Scoring remotes use their
existing contest estimate to avoid discounting the same stop twice.

For on-rez subtype declarations, the Corp quotes each offered layer
against the visible rig. Both seats then see which conditional rows
apply under the current subtypes. The quote is local to that layer.

For the Runner's once-per-turn virus payment to add an ice subtype,
try each missing primary class before quoting the available breakers.
The same allocation applies to installation, passage, the Corp's
defense forecast and the live encounter. Charge the counter and use
on the granting copy, in addition to the breaker's bill. At the
subtype prompt the counter is already spent. Choose a legal typed
mode on the current ice. Another layer needs another unused grant.
When an event adds the primary subtypes for the whole turn,
compare the resulting breach and surviving rig at arrival with
the other prepared attacks. Recheck the layer when selecting it.
The live choice of rows can use a counter-funded strength boost
only from the matching account allocated to this layer. At launch,
check click loss after paying for setup and starting the attack.
Clicks reserved for later expenses are still vulnerable to loss.
When choosing between core damage and losing a point, Hard checks
whether basic draws and income leave enough cover for the next Corp
reply under the reduced grip limit. Special mission choices have
their own scoring priorities.

Use [public income and scoring effects](ai/src/income.rs) when installing,
activating, or denying assets. A selective discard can prepare an agenda
that scores from Archives. A defended remote can finance a multi-mode
operation. An asset that pays only when unprotected loses that payoff
behind ice. Evaluate each using the relevant list, physical counters
and current server. Then compare the local cost of installing, rezzing
or removing it. A shared payoff does not imply equal bids by the two seats.

For a granted install, ask for the same eligible destinations that
a direct install would consider. Price the action and its follow-up
together, including any clicks returned, required discards, remaining
slots and income available before scoring. Keep a pending scoring
agenda in place when a nested search grants another install.
Apply the same principle
to the Runner's [setup](ai/src/runner/setup.rs),
[program replacement](ai/src/runner/development.rs) and
[ice hosts](ai/src/runner/hosting.rs). When deciding whether to draw
first, compare the chosen action using its full menu price, including
activation targets and rewards from a first successful run.

Share the [purchase quote](ai/src/runner/access.rs) across ordinary
breaches and accesses to another root. A replacement that cannot
steal an agenda must forgo the original central access. Recheck
the chosen target and live offers after passing the ice. Include
manual paid breaks even if the engine cannot automate the whole
encounter. Count committed grip, unavoidable damage and steal
costs together at launch and when deciding whether to jack out.
With an authorized Corp list, Hard checks whether paying with cards
would leave the Runner facing a lethal access, even with spare clicks.
Unconditional income from an encounter can fund a previously
unaffordable ambush. For a guarded central with every ice rezzed,
the Runner tests whether drawing up to its hand limit first would
open a worthwhile attack this turn.

### Damage and expiring abilities

Both sides price [conditional hits](ai/src/tactics/response.rs) with
the card's damage type, amount and buyout. For a sequence of hits,
track cash, remaining protection and previous attempts, including a
fully prevented first hit. A tag followed by a lethal operation needs
two possible cards, enough clicks and the combined play cost. The
Runner can draw before a risky success and can leave a tag when the
exposed resources are worth less than clearing it. A mixed sequence
can still overvalue protection usable against several damage types.

[Smart timing](rules/src/priority/corp.rs) keeps a counter window when
payable counters from distinct scored cards could be lethal, including
before live damage rows end the run. The check uses grip size and public
ice instructions. [Card timing](cards/src/eligibility/timing.rs) can also
request an end-of-turn window for a newly installed Runner ability before
an income opportunity or a heap-install cost waiver expires. Each seat
still chooses from the legal menu.

### Dividing sabotage between HQ and R&D

The [loss policy](ai/src/corp/loss.rs) compares finishing from R&D now with
giving up more cards from HQ. It reprices the remaining copies after each
selection. Keeping a second copy can be less useful than retaining the last
one. Emptying R&D risks missing the next draw.

The [breach forecast](ai/src/corp/breach.rs) estimates the points a Runner
can steal as well as the chance of an immediate win. HQ accesses sample
the remaining cards without replacement. A breach of Archives can steal
all its agendas, so adding another agenda matters even when the first
steal is already certain. The Corp knows its registered list and remembers
cards it saw at specific depths. The policy never consults the hidden deck
order. With incomplete counts it estimates one two-point agenda per five
unknown cards.

[Immediate recovery](ai/src/corp/loss/exposure.rs) reduces the risk only
when an installed source can actually save a card. Combine the credits
needed to rez those sources and the mandatory draws they require after
sabotage. Each activation can protect a limited number of physical copies.
In each possible sample, recover the agendas worth the most to the Runner
first. A ready Spin Doctor with three agendas at risk leaves one exposed.
An unrezzed one needs two draws left in R&D. A copy still in HQ offers
no immediate protection.

### Corp rez decisions

If paying for a layer purges viruses, carry that result from the
approach into the Runner's access forecast. Use the remaining counters
for the first breach and subsequent attacks, including redirects and
attacks on a second central. The pass branch retains the old stock.
For the Runner, a fresh non-unique breaker can restore capacity whether
power pays for strength or for breaking. Check the charges on each
installed copy before valuing a spare or selecting a power recipient.

The Corp compares [paying and passing](ai/src/corp/defense/investment.rs)
at the current approach. Both forecasts start with the same visible rig,
clicks, credits and remaining ice. The [live quote](rules/src/observation/offers/rez.rs)
includes eligible funding and consequences from the actual trigger queue.
Shared accounts can pay for multiple layers only while credits remain.
The forecast values publicly announced mission or Heist targets alongside
the risks of access and theft.

For an optional HQ payment that prevents a card from breaking subroutines,
compare the remaining route with and without each visible copy's break
abilities. Do this when deciding to rez the ice and again when offered the
payment. Keep other copies, credit sources and bypasses available. A
new stop is worth more than an increase in the cost of getting through.
Decline when the best improvement cannot justify the card lost from HQ.
At the target prompt, repeat the comparison on the board after payment.
If a payment is already committed and all the tools are redundant, prefer
the cheapest installed copy that could provide passage on its own. A
breaker the Runner could fetch later affects the decision to pay, but it
cannot be chosen for the lock. A lock applies to the named
installation until it leaves play or the run ends. Both seats use the
same public targeting information as the game board.

For a [defensive Current](ai/src/corp/upgrade/placement.rs), compare the same
rooms before and after paying. Recompute variable ice stops and the
global steal cost from the card rules. Rank the strongest threatened
prize with the same estimate used for a local upgrade. A normal play
also costs an earning click. If every remaining click is needed to
defend and advance an installed agenda, favor the credit unless the
Current prevents a possible winning theft or protects that agenda.
An opportunity to play a Current after scoring costs no normal action.
This estimate covers visible routes and the next scoring turn. It can
miss replacement effects and ways the Runner can add funds or tools.

When deciding where to score, [price the theft](ai/src/corp/contest.rs)
after crossing the ice. Charge the global credit tax once. A local fee
or a trace can instead be removed by trashing its source and coming
back. Allow the cheaper path and check if the Corp can also afford to
raise that trash price. Use this estimate when choosing a room for an
upgrade, staging or advancing an agenda, and considering attacks from
the Runner's list. Before taking an optional draw, check whether losing
an action would weaken the proposed placement. A Current, a held ice
whose stop it activates and a funded agenda can form one sequence.
A payment lock can prevent a theft that requires credits on every
route. Drop that protection if a visible alternative clears the lock.
An attack can still take a free agenda. The ice and upgrade planners
can prepare both layers for a longer agenda if a stop or the price
survives another turn of saving, subject to immediate central danger.

The comparison uses the unboosted trace. It can underestimate the
cost of the second run, particularly the extra click and finite uses
of a trash tool. It estimates credit costs and leaves more complex
access restrictions to their own rules. It does not predict every
way to remove or bypass a defense.

Both pilots use the [run instruction](cards/src/run.rs) and the number of
encounters so far. Passing unrezzed ice consumes no encounter. When a bypass
is automatic, buying the first encounter can protect a second one. The
Runner skips the break costs on the first layer while the Corp still pays
for it and can use its rez effects.

The [reserve](ai/src/corp/defense/reserve.rs) covers each installed agenda
that can be defended or scored with available money, spare clicks and
expected turn-start income. A credible stop on an inner layer can leave
cash available to score next turn. A lethal hit or preventing an immediate
winning steal can justify spending that reserve.

The same [root policy](ai/src/corp/roots.rs) applies during actions and
paid windows. It checks the next eligible reaction and the first actual
payout before exposing an asset. It prefers to wait on approach taxes
until a Runner can reach the gate. Support that changes a purchase, an
encounter or passing a layer must be active earlier. The presence of an
agenda or a central server alone gives no reason to rez an upgrade.

## Historical decision comparisons

The following results describe the original Rust cutover. They used the
TypeScript opponent and a second rules implementation. Their comparison
drivers are available in `fc21b43f7` with the matching source. See
[checking a refactor](#checking-a-refactor) for the current procedure.

### Following games to the result

The two-seed run at 512 steps finished all 24 games. The engines agreed
on the offered menus and all compared memory fields. Rust chose the
same action on 1,672 of 1,676 decisions. Three differences were Corp
discards. The [HQ loss estimate](ai/src/corp/loss.rs) kept the only copy
of a piece of ice in one case and protected income in two others.

In the fourth case the reference policy left HQ to try again. On that
deal it left the second run without accessing a card. Playing forward
with Rust from the same decision, the Runner broke one damage row,
took two net damage and spent the last credit on the inner ice. The
second access won the game. The [reservation tests](ai/src/runner/fixtures/actions/runs.rs)
also cover the case where the remaining damage would be lethal.
These outcomes check that the plans can execute. One deal cannot
establish the relative strength of the policies.

### Eight-seed comparison

Two deck pairs, three difficulties and both seats give 96 runs. The cap is
161 steps so the comparison includes the decision after step 160, when
a Runner may return to a remote that no longer exists.

| Comparison | Matching decisions | Hard Runner | Games finished | At cap | Stopped at first difference |
| --- | ---: | ---: | ---: | ---: | ---: |
| Independent | 6,109 / 6,120 | 1,188 / 1,192 | 42 | 43 | 11 |
| Following the reference choices | 6,398 / 6,411 | 1,317 / 1,323 | 48 | 48 | 0 |

Following the reference choices, 2,721 of 2,728 Corp decisions matched.
The seven differences were discards. Rust uses the same retention values
for discarding and [sabotage](ai/src/corp/loss.rs). All 2,360 Easy and
Medium Runner decisions matched. The compared boards,
menus and observed memory fields agreed throughout both runs. The check
covers nine Runner memory fields at every difficulty and additional
card knowledge on Hard. It excludes private intentions, including
[plans for later visits](ai/src/runner/closing/visits.rs). Native
self-play checks completion separately.

All six Hard Runner differences concerned [Whitespace](cards/src/system_gateway/ice.rs).
Passing without breaking its subroutines costs three credits, then ends
the run below seven. Passing two copies needs 13 credits. The seven
remaining credits are available to spend after passage. When reusing
a route at a lower balance, the reference planner dropped that reserve.
Retaining it in a separate reference run brought the choices into
agreement on the same observations and policy rolls. The unchanged
reference differs on Starter `compare-2/71`, `compare-3/67`,
`compare-3/137` and `compare-5/105`, plus Boosted `compare-6/121` and
`compare-6/122`. The table reports the unchanged reference.

## Checks

From `game/rust`, run the scenarios after changing choices or card hints.
They cover closing paid windows, declining optional actions, completing games
at all three difficulties and explaining unavailable abilities.

```sh
cargo test --locked --offline -p trace7-ai
cargo test --locked --offline -p trace7-server -- \
  native::matches::bot::tests native::matches::hints::tests
```

Use the longer comparison when a change could alter deck matchups, run
frequency or the ability to finish a game.

```sh
cargo test --locked --offline -p trace7-server -- \
  native::matches::bot::tests::compare_library_decks --ignored --exact --nocapture
```

The comparison loads both lists through the room deck resolver. Each deal
starts with `ManualMatch::from_decks`. Both bots choose from their respective
`observation` menus and every decision goes through `ManualMatch::apply` at
the current revision. Each game must include a run and have a winner within
4,200 decisions. Count runs when the engine reports a run start, including
runs from events and abilities. Count basic run actions separately. The
comparison runs in memory without a database or network.

The seed is `t7-native-{corp}-{runner}-{i}` with the list IDs printed in the
output and `i` starting at zero. Both seats use `i % 3`, cycling through
Apprentice, Operator and Architect.

With the revised [scoring schedule](ai/src/corp/schedule.rs) and
[visit planner](ai/src/runner/closing/visits.rs), all 99 games across
27 pairings finished. The Corp won 43 and the Runner won 56. The bots
made 58,423 decisions and started 1,198 runs, including 710 basic runs.
The previous comparison had 46 Corp wins, 53 Runner wins, 59,521 decisions
and 1,232 runs, including 726 basic runs. These counts describe complete
native games. Check [individual actions and memory](#checking-a-refactor)
separately when comparing two versions of the policy.

With the shared installation and refill calculations, all 99 matched
deals finished. Compared with build 419, five of the 27 pairings changed
their totals. Corp wins went from 49 to 48, decisions from 59,298 to
59,232 and runs from 1,153 to 1,152. The pricing cases above establish
the expected charges. This small comparison checks that the bots can
finish games and gives no reliable estimate of playing strength.

With the per-holder installation and route payments, all 99 deals
finished against the same seeds as build 424. Both versions recorded
50 Corp wins and 49 Runner wins. Only `spar-jinteki` versus
`spar-shaper` changed its totals. Across all pairings, decisions went
from 58,918 to 58,992 and runs from 1,141 to 1,140, including 621 and
620 basic runs respectively. The manual and automatic funding tests
check the charge and the balances remaining on each physical card.

## Comparing native policies

Use [paired deals](ai/paired/run.py) for strategy changes. The driver links two
trusted, API-compatible policy sources to the **same current engine**. It runs
the baseline against itself, then replaces one seat at a time. Every game starts
with empty memory. The deal and independent policy rolls use the same seed
across all three games. The AI sees its seat observation and registered counts.
Only fixed Hard practice supplies the opposing registration.
Add `--extended` for native comparisons that include the [Startup](../SPARRING.md#startup-sparring), Eternal,
Reboot and original deck registries. This pairs only matching formats,
records the format on each deal and reports each format separately.

Each invocation removes its private Cargo target after building and its
executable after the games. Set `RESULTS_PARENT` to a durable directory outside
the checkout. See [disposable experiments](README.md#disposable-experiments)
for keeping per-deal output and summaries without build logs.
`--output` writes deals in schedule order as batches return. An interrupted
run can leave a partial report. Check the exit status, summary and deal count
before treating it as complete.

### Review tactical decisions

Add `--audit --output <new-file>` to retain reviewable decisions even in
games the bot wins. The audit is offline. Both seats keep their ordinary
observations and never see a fork or its result. Use the seed, arm and
one-based decision number to locate a finding.

* The operation check counts targetless fixed-margin selections using the
  resolution predicate. It also looks for a click and card spent without
  an immediate change in the observed board. Review bids, independent
  triggers and delayed effects before concluding the play was wasted.
  Unresolved operations are counted separately.
* `order_sensitive_effects` probes every native menu with at least
  two offers, including actions and bids. Reverse the offers with the same
  private policy sample and memory. If the actual recommendation changes,
  play both legal commands on independent branches. Record the first
  differing public consequence, including assignments and board changes,
  and a seed and decision number for replay. `identical` means the two
  commands had identical seat projections. `identical_offers` counts
  menus with another command projecting to the selected offer even when
  reversal keeps the same command. `comparison_collisions` flags a
  menu when distinct projected commands compare equal under the
  candidate's ordering, including unselected offers. Keys omit private sources,
  target identities and dynamic mode names. Compare `menu_changes` with
  `menu_probes` for the overall incidence before checking consequences.
  This single-step screen can miss delayed effects, hidden outcomes and
  ties that reversal does not expose. A sampled choice can change with
  ordering even if its distribution does not. A difference cannot establish
  a better play.
* The reward check groups unclassified yes/no menus by source, purpose
  and price. It also executes basic Runner clicks and competing repeatable
  income abilities on separate branches, looking for extra cash with the
  same grip, clicks, draw allowance and board. It records each ordinary
  return after a leave that ends in another leave of the same sole card
  in that remote. The summary separates same-turn and later returns and
  counts streaks of at least three consecutive such runs. Check for
  independent payouts, newly revealed information or changed defenses.
* `repeated_stops` records successive failed attempts at the same server,
  including run events and jack-outs. Each must start and end with the same
  rezzed ice copies in order. Other actions and turns may intervene. A
  completed breach, redirect or changed lineup breaks the streak. The
  summary counts retries and streaks of three or more. Review the linked
  decisions for changed counters, resources and independent run payouts.
* `lethal_on_run` records the launch and lethal decision numbers, grip
  just after launch and final hit. It identifies the source only if the
  same ice copy was already rezzed there. Look for usable draw clicks,
  damage on passing and safe exits before assuming the loss was forced.
* `roots` counts offered and chosen asset and upgrade rezzes once per
  physical handle per game. Completed rezzes come from rules events,
  including effects without a separate rez menu. `never_rezzed` flags
  prints with four or more offers and no completed rez. This local
  diagnostic includes installed prints visible only to the Corp.
  Inspect the first offered step for timing, funding and relevant
  targets before assuming a missed payoff.
* `optional` counts menus with an explicit decline, skip, unlabelled No
  or empty batch submission and at least one other choice. Each arm reports
  both counts and the first seed and step for each outcome. A key gives the
  seat, phase, public source print, trigger event when available, offer kind
  and public terms. `focus` means only the public card in focus is known.
  The check omits private sources, pick targets, numeric bids, ordinary
  passes and explicit exchanges. A zero amount alone never means decline.
  Review the cost and alternatives before treating a refusal as a mistake.
* The Runner check investigates repeatedly deferred tools. It compares a
  direct run with an install and run through visible ice, using the current
  policies for subsequent decisions in both branches. A witness requires
  actual access and a break or bypass by the new tool. The search stops
  after eight probes or the first witness. That demonstrates a route on
  this deal. It leaves the cost of delaying other plans and alternative
  Corp replies to further evaluation.

These public examples exercise both sides. To recreate the original
failures, export `b40352971` and copy only the new `ai/paired` directory
over its driver. Using an old policy with a new engine can already fix
failures caused by missing offer terms. From the exported `game/rust`,
use `ai` as the baseline to keep both policies identical.

```sh
results=$(mktemp -d "${RESULTS_PARENT:?}/review.XXXXXXXX")
python3 -B ai/paired/run.py ai --audit --corp worlds26-07-corp --runner spar-criminal \
  --seed target-24d-83ef07 --output "$results/operation-review.jsonl" > "$results/operation-summary.txt"
python3 -B ai/paired/run.py ai --audit --corp worlds26-12-corp --runner worlds26-16-runner \
  --seed tactical/resources/archive-and-threats-final --rounds 25 \
  --output "$results/run-review.jsonl" > "$results/run-summary.txt"
```

The first example found a targetless trace on decision 249. The second
found a payable install and R&D access on decision 250 of round 24.
Full-game comparisons on fresh deals serve a different purpose. They test
whether consistently choosing a particular family of moves helps the seat.

### Compare win rates

From `game/rust`, supply a baseline `ai` directory or extract one from Git.
For old policies that read `Interaction::PaidAccess { extra }`, change
the pattern to `Interaction::PaidAccess { extra, .. }` in the temporary
copy. The current observation also quotes these terms for stealth
purchases and caps the count at the number of additional cards available.
For `BASELINE=b286787f1`, in the extracted `ai/src` tree replace
`d.timing.preventable_damage` wherever it is unpacked as a tuple with
`d.timing.preventable_damage.map(|t| (usize::from(t.amount), t.credits))`.
The four reads are in `runner/danger/response.rs`,
`runner/danger/survival.rs`, `runner/faceup.rs` and `tactics/response.rs`.
This projects the current typed hit to the original two fields. Both
policies still see the current legal offers and Smart timing windows.

For `BASELINE=9d75a8bae`, adapt only the temporary copy under `$old/ai/src`
after extraction and before running the comparison. In `optional.rs`, add
`Interaction::OptionalDraw(_)`, `Interaction::IcePick(_)`,
`Interaction::Sabotage(_)` and `Interaction::CommitSelection { .. }` to the
alternatives returning `None` so the baseline uses generic choice scoring.
The original comparison predates the recurring credit API change. To repeat
it with current rules, copy four methods from the corresponding files in
`ai/src` into the temporary copy. Use `stealth_next_turn` in
`corp/breach/tools.rs`, `run_accounts` in `corp/contest.rs`, `breaker_funding`
in `runner/passage.rs` and `trash_credits` in `runner/routes.rs`. These use
the shared recurring credit rules and the target and reason in `Spend::Trash`.
Record these adaptations with the results. For the MirrorMorph sample use
`--seed local --corp adv-hb --runner adv-anarch --rounds 128`.

For the run-long break restriction, the unmodified `73501f8f2` policy
won 35 of 96 deals as Corp. Replacing the Corp policy gained eight wins
and lost five. Replacing only the Runner changed no winners. All 288
games finished. This checks decks with Hafrún and does not establish
an overall win rate. To repeat, use `--seed hafrun-330 --rounds 8` with
`--corp` for each of `adv-jinteki`, `adv-hb`, `worlds26-16-corp` and
`--runner` for each of `spar-shaper`, `adv-anarch`, `adv-criminal`, `adv-shaper`.

```sh
python3 -B ../bench/scratch.py "${RESULTS_PARENT:?}" bash -euc '
  set -o pipefail
  old=$TRACE7_SCRATCH
  git rev-parse "$1" HEAD > "$TRACE7_RESULTS/revisions.txt"
  git archive "$1" ai | tar -x -C "$old"
  # Apply any required baseline adaptations here and record them with the results.
  python3 -B ai/paired/run.py "$old/ai" --seed challenge --jobs 2 \
    --output "$TRACE7_RESULTS/challenge.jsonl" > "$TRACE7_RESULTS/challenge.txt"
  python3 -B ai/paired/run.py "$old/ai" --seed attrition --runner adv-anarch \
    --runner snowmelt --rounds 5 --jobs 2 \
    --output "$TRACE7_RESULTS/attrition.jsonl" > "$TRACE7_RESULTS/attrition.txt"
' _ "$BASELINE"
```

The default schedule crosses all same-format pairs in the public sparring,
advanced, challenger, archetype and Worlds files. A seed includes the round
and both preset IDs, so filtering to `--corp` and `--runner` preserves the
deal. For each changed seat, compare gained and lost wins over completed
pairs. A different trace means the chosen sequence of typed offers changed.
Rez and sabotage totals count resolved events, including automatic effects.
Use them to see which behaviors the sample exercised. Inspect any errors or
decision caps before interpreting the win totals.

### Checking a refactor

Use `--require-identical` with a trusted native baseline using the same
observation and memory schema. The baseline and candidate each keep
their own memory. On every candidate turn they receive the same seat
observation, menu, authorized registration counts, difficulty and private
sample. A different menu index or serialized memory fails the comparison
at that step. The exception identifies the seat and step without dumping
the private observation. A pass covers only the scheduled deals.

From `game/rust`, use the temporary baseline and durable results directory
described above. The following run covers four matchups in all three arms.

```sh
python3 -B ai/paired/run.py "$old/ai" --require-identical --audit --jobs 2 \
  --seed retirement --corp spar-hb --corp adv-jinteki \
  --runner spar-shaper --runner adv-anarch --print-coverage 1 \
  --output "$TRACE7_RESULTS/native-ai.jsonl"
```

For intentional strategy changes omit `--require-identical`.
`--print-coverage N` keeps per-seat play and install counts from the rule
journal. It highlights cards that the baseline used at least `N` times
and the candidate never used. Check the offers, opportunity and cost
on each affected deal before treating an omission as a defect.

### Opening, access and damage comparison

With the adapted `b286787f1` baseline, use the default deck set and
Smart timing for both seats. Inside the scratch command above, replace
the two comparisons with this run.

```sh
python3 -B ai/paired/run.py "$old/ai" --seed access-and-damage --rounds 8 --jobs 1 \
  --output "$TRACE7_RESULTS/deals.jsonl" > "$TRACE7_RESULTS/summary.txt"
```

Across 5,416 matched Hard deals, all three games per deal finished.
The half-widths below are approximate 95% paired intervals for this
schedule. They do not describe how well a strategy transfers to a
different set of decks or a human opponent.

| Updated seat | Original wins | Updated wins | Wins gained | Wins lost | Win rate change |
| --- | ---: | ---: | ---: | ---: | ---: |
| Corp | 3,144 | 3,753 | 1,124 | 515 | +11.24 ± 1.43 points |
| Runner | 2,272 | 2,651 | 1,106 | 727 | +7.00 ± 1.54 points |

### Corp policy comparison during the migration

We compared the adapted `9d75a8bae` policy with the rez and sabotage
changes on a shared rules build. Each pair changed just one seat.
These are sample results from before the subsequent replay fixes.

| Deals | Games per policy | Baseline Corp wins | Updated Corp wins |
| --- | ---: | ---: | ---: |
| MirrorMorph against Esa | 128 | 44 | 60 |
| Attrition matchups | 270 | 135 | 126 |
| Wider deck sample | 677 | 391 | 385 |
| All three samples | 1,075 | 570 | 571 |

Changing just the Runner produced 508 Runner wins against a baseline of
505. The local matchup improved, while the wider results were mixed.

A separate Smart timing, Hard practice comparison used all 27 Standard
Corp decks against `adv-anarch` and `snowmelt`, 40 deals per pair with
seed `sabotage-confirm-3`. Across these 2,160 deals, the Corp won 1,023
with the baseline, 1,076 with only the sabotage change, 1,035 with all
changes except sabotage and 1,086 with all changes. The last comparison
estimates a gain of 2.36 percentage points for sabotage with the other
changes present. The approximate paired 95% interval was −0.15 to +4.87
points. The Runner stole fewer points from HQ and R&D and more from
Archives. Inspect each source and whether the Corp could actually recover
cards from Archives when evaluating future changes.
