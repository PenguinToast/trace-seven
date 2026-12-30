# How an instruction returns

A move can pay for work that will finish several decisions later. Its caller
owns what comes after the instruction. Its child owns what must happen first.
A journal entry records a fact for a viewer. A game can run without a journal.

## One stack

[Stack](rules/src/resolution/stack.rs) holds typed [tasks](rules/src/effects.rs).
Each frame carries its instruction, any encounter guard on an unstarted
reaction, and optional [recording context](rules/src/resolution/stack/recording.rs).
The player-facing decision data stays in its existing typed payload. The
[resolution loop](rules/src/resolution.rs) derives the outstanding answer
from those payloads. It never infers it from a caption, event number, menu
position, or an additional saved flag.

Capture a `Boundary` before making child work. It denotes the prefix belonging
to the caller and retains the old integer encoding. A paid continuation goes
above that prefix and below the work just earned. When there is no child,
decision or trash replacement, the same instruction can run synchronously.
The boundary alone cannot authorize a card, target, activation, encounter or
run. Carry the corresponding identity in the instruction. Two encounters
with the same ice can have identical queue depths.

Dispatch consumes the frame before running its instruction. A prompt or
an allocation takes control until answered. An authorized allocation used
to finish a debit no longer requests input. Check terminal state, retired
encounters, empty servers, score and replacement work before advancing.
Once eligible work is exhausted, check hosts and memory, then return to the
appropriate run or turn. Preserve an install site reserved by a pending
replacement. A win stops resolution immediately.

## Declaring a cost

The [cost](rules/src/resolution/cost.rs) describes what to debit for one
activation. An offer or quote determines the actual terms. Compose those
terms with `and`, `optional` or `each` before charging. A zero credit
price can still need authorization. An absent component does no work.
The declaration is consumed once and never saved.

| Payment | What waits |
| --- | --- |
| One ordinary bill, bid, toll or pump | The payer can still be allocating it. A single debit needs only its return boundary. |
| One restricted price | A required Stealth credit and the remaining balance count as one outside spend. Only the outstanding balance can ask for another allocation. |
| Several components | Activation credits, clicks, power, virus, grip, tags, trash and other costs share a collector. Separate spends keep distinct occurrences. The first observer of a Stealth and power payment sees both balances reduced. |
| A component needs input | End the synchronous sequence with that step. A copied break keeps its unpaid surcharge. A steal keeps the remaining printed obligation during a choice of losses. The saved task owns the remainder. |
| One physical loss or replacement | Corp rez, forfeit and HQ selections retain their own typed batch. An allocation, a selection of objects and an event reporting their movement are different operations. |
| A subsequent payment | A later instruction, another activation in a shortcut or a reaction buying prevention has its own boundary. Never attach it to an earlier payment just because the sources match. |

The collector sits below any outstanding component and above the paid
instruction. Only its own occurrences can join its window. A non-final
debit that pauses cannot proceed into the next debit. For example, a
credit allocation that still needs an answer cannot also consume a
counter. Capture the exact continuation before returning control.

## Who may change a frame

[Interventions](rules/src/resolution/stack/instructions.rs) and
[reaction ordering](rules/src/resolution/stack/reactions.rs) use the current
instruction window. They can change the specified pending hit, row,
target or sibling group. Only dispatch enters the scope of a consumed
instruction. Reclaiming a hit that earned no observers or declining a
group does not dispatch it.

Some changes deliberately outlive a window. Leaving play retires unchosen
observers of that installation. A draw replacement redirects pending draw
instructions. A terminal operation cancels outstanding grants. An interrupted
income plan retires only its own unpaid suffix. An expired schedule below a
child keeps its slot until the child returns, preserving both the return depth
and the save capability. A finished game can discard pending work.
Legacy repairs require the binding value created on live import. Tests can
also manufacture invalid and historical positions.

The [active decision](rules/src/resolution/answer.rs) comes from the typed
questions and their return phases. Enumeration, execution and settlement
use that same decision. A prevention choice can cover an earlier question
and its own funding can cover prevention. An install reservation can supply
the price for a discount question. Neither grants the right to answer the
parent early. Interactive recovery checks that these relationships agree.
Historical playback binds the original handles and offers no commands.

## What can survive a wait

The stack orders work. Each piece of work names the rule that keeps it
valid. Sharing a physical card, a price or a window does not make two
decisions interchangeable.

| Question | Authority | What can change while waiting |
| --- | --- | --- |
| Which pending ability did the player order? | [InstructionId](rules/src/triggers/instruction.rs) | A sibling may leave the group. The surviving occurrences keep their IDs. |
| Is the ability still pending? | [Observer](rules/src/triggers/observer.rs) and its window | A loss of activity permanently retires an unchosen instance. A target or a payment option can become available again without the ability becoming inactive. |
| Which installation receives the effect? | [InstalledTarget](rules/src/installation.rs) | Relocation within play preserves the installation. Leaving play ends it. A grant to install a physical card can first identify the resulting installation at placement. |
| Which protection applies? | [StealWindow](rules/src/run/breach/steal/limits.rs) | The current access, the rest of a run, another run and a new turn can have different restrictions. Plan from the facts visible to that seat. |
| Did the player authorize this action? | [ExecutionTerms](rules/src/terms/offer.rs) | Recheck the offer and its applicable funding, program review and decline choices. Keep a committed payment separate from the next purchase. |
| Is a setting a recorded decision? | [Preference](server/src/native/matches/timing/preferences.rs) | A live request can repeat a setting. An authored control must change it for the acting seat. |

### Pending abilities

Under [CR 1.12 and 9.6.10–12](https://rules.nullsignal.games/), distinguish
matching an event, waiting for priority and starting resolution. Match once.
Queue even a single observer if other instructions can run first. Enter
the ability only when its frame gets control. After it starts, its own
instructions decide which targets and costs remain necessary.

Track loss of activity at movement, derez and the checkpoint for continuous
blanking. Apply the same rule in unfinished costs, ordinary reaction groups,
run-end groups and parked encounters. Remove an expired occurrence in place
so return boundaries keep their meaning. The remaining group is the durable
record. A second activity flag or a search through prior turns could disagree
with it. Check live eligibility again when offering the group.

An ability on a rezzed asset can expire without the card moving. Derezzing
and rezzing again does not recover it. A card explicitly active while
installed can still work unrezzed. A run event, a delayed consequence, a
matched simultaneous leave-play batch, a persistent upgrade and access text
each follow their own window. A trace reduction can represent a choice of
several original copies. Losing one removes just that option. Prevention
that has already been paid belongs to the interrupted hit.

When adding a family, test an unchanged source, loss, recovery of the same
physical card and departure after triggering. Check the actual offer or
balance as well as the parent after the child returns. Comparing several
drivers that use the same interpreter cannot establish that outcome.

## Decisions at a return boundary

A policy inspects the current menu. The [priority driver](rules/src/priority.rs)
charges the limit once for each automatic or prepared answer. A stop
consumes nothing. Combining a response with the click menu retains the
responder's policy and returns the combined menu immediately, even when
the last permitted pass just ran. The server owns holds, prepared input,
disclosure and per-seat preferences. Simulations own their step counts.
A combined movement question must still include the option to jack out.

[Order markers](rules/src/triggers/schedule.rs) have three distinct uses.
The checkpoint bit covers every stack marker and the current run marker,
including an empty suffix occupying a return slot. A parked stack marker
preserves the older signed individual bypass decline alongside any joint
decline. Only the current caller can review or cancel its own remaining
instructions. Consuming the next instruction checks the live occurrences
and sources again. A stored marker alone never orders a reaction.

## Card movements and replacements

A [replacement](rules/src/state/heap.rs) chooses the destination of one
movement. For damage or a grip payment the batch retains the chosen cards
in hand. A resolving event belongs to its cleanup instruction. Only cards
already detached from their former location need a staged origin. A card
that moves again loses that staged offer, even if it returns to the heap.
One payment can include the source and the entire grip. Replacing the
source sends the grip to its ordinary destinations. A decline settles the
batch and leaves the replacement ability unused.

The active instruction supplies the eligible copies and receives the
answer. The checkpoint writer projects the former target rows for previous
readers. Import checks those rows against the owner and discards the
duplicate representation. A concession has no suspended instruction to
restore. Keep only staged cards needed for the final board, even on older
finished heads opened to share a replay. Neither a journal nor a scan for
a matching card in older frames can select a parent.

## Ownership inventory

| Family | Commitment and return | Independent checks |
| --- | --- | --- |
| Credit allocation, triggered costs and nested costs | [Funding](rules/src/pay.rs) owns the remaining allocation. [Cost observers](rules/src/resolution/cost.rs) collect earned reactions until all components, including a pending choice of losses, are complete. A single Stealth split can earn one reaction. Separate spends can earn several occurrences in one simultaneous window. Each occurrence keeps its own cause. | Lampades balances at the first reaction, restored second allocation, nested Corp spending, both orders of click and credit reactions, trash and spend before a search, pool-empty damage before returning Networking |
| Installs, rez, score and trash | Keep the reserved site, surviving installation and affected copies. Pay a selected forfeit and its balance together. Preserve individual disclosure in a single HQ loss. Count the actual destination after replacement. | Two HQ charges, Jemison at the forfeiture checkpoint, removed/reinstalled target, facedown peer view, simultaneous uninstall |
| Bids, damage, tags and prevention | A bid owes the next bidder or reveal. A paid prevention returns to the exact pending hit or encounter. A prevention cost can itself create a hit. Mandatory prevention and an optional retention payment remain separate. | Nested damage and tags, first observer before reduction, last-credit tag removal, saved trace and psi bids |
| Run initiation, tolls, movement, replacement and access | Keep committed destination and X. Observe the current site before entering or redirecting. Recheck protection, available cards and live totals at resolution. Keep the accessed copy in place while paying. If it moves during a reaction, close its access and retire the outstanding steal. | Cold Site Server, Rigged Results, Baker, Vamp and Wanton Destruction, simultaneous steal taxes, moving the paid agenda out of Archives, removal receipt |
| Breaks and subroutines | Pay one activation and finish its reactions. Announce targets from the current legal set. After announcement an interrupt can invalidate individual rows. Do not substitute a different row or transfer a prepaid break to a different encounter. Remaining shortcut activations are unpaid. | E3 and interrupted grouped breaks, granted prefix loss, manual funding and signed restore |
| Borrowed priority and nested runs | [Suspended priority](rules/src/run/forced.rs) parks the owning toll, break, installation or trash answer with its caller. A separately fired row returns at its own encounter depth. | Two tolls on the same ice, terminated external fire, repeated visits and saved outer decisions |
| Simultaneous triggers, selections and replacements | Stack each seat's work in active-player order. Keep each occurrence and explicit player order. Inspect only instructions above the current caller when consuming an order or interrupt. Set comparisons apply only to the options that have no specified ordering. | Ordered siblings after a nested interruption, reversed Archives tools, repeated copies and grouped picks |
| Turn, start, mission, raid, priority and automation | [Decision entry](rules/src/turns.rs) and [search](rules/src/turns/decision.rs) share the resolution loop. An early answer, Smart pass or signed plan is valid only when the corresponding ordinary decision is reached. | Scripted walks, restored direct and signed siblings, both seat projections, silent execution, mission and Heist fixtures |

## Persistence

The [checkpoint](live/src/manual/save.rs) records a capability while new
resolution data is outstanding. A reader that cannot understand it must
reject the position. The original reader `070001e6c` preceded the first
writer. For new frame formats, deploy a reader to all replicas and verify
both hosts before enabling the writer. Keep rollback targets able to read
every outstanding capability.

The access grant reader recognizes a captured steal waiver, trash,
removal or prediction inside a pending Runner order. Capability bit 14
follows the grant from the order prompt to a waiting sibling on the stack
and clears on resolution or expiry. Readers without this support reject
the checkpoint. Deploy and verify the reader before emitting these orders.

Resume an old continuation at its actual remaining step. A split after
Stealth may still owe a counter. A saved rez may already have forfeited.
An earlier steal can still owe its printed cost. Check that remainder
against the cards, clicks and damage the Runner can pay after the old
spending reactions. If payment has become impossible, keep the earlier
debits, correct the provisional steal receipt and end that access once.
The agenda stays put. Record the access without a voluntary decline.
New steals finish the whole payment before spending reactions can remove
a required card.

An old prevention report already applied the reduction. An older run
with a single unambiguous suspended owner can park its existing answer
there. If an earlier save overwrote a slot, there is no reliable way to
recover the missing choice.
Keep the old semantics in that case. Never reconstruct it from activity.

See [payment details](PAYMENTS.md), [choice authority](DECISIONS.md) and
[transition checks](../CHECKS.md). Agreement between implementations of
the same rule cannot prove that rule correct. Retain intermediate-state and
terminal outcome checks alongside the comparison suite.
