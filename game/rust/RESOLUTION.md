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

### When a score wins

A point award records its cause. [Settlement](rules/src/corp/scoring.rs)
checks both players against their current goals, including restrictions,
after a complete score change and at every ordinary checkpoint. An exchange
commits both halves first. Unresolved funding still owns its decision.

A card can stop preventing victory without any points moving. For example,
blanking The Black File while the Corp has seven points can end the game
before the next choice. In that case the rule supplies the result and
there is no new scoring receipt to attribute to a card. A simultaneous
win uses the same two comparisons and ends in a draw.

## Declaring a cost

The [cost](rules/src/resolution/cost.rs) describes what to debit for one
activation. An offer or quote determines the actual terms. Compose those
terms with `and`, `optional` or `each` before charging. A zero credit
price can still need authorization. An absent component does no work.
The declaration is consumed once and never saved.

### What a click means

Affordability, spending and loss are separate questions. The
[click debit](rules/src/state.rs) checks the amount, updates the balance
and releases the applicable observers once. A run ability that watches
both spending and losing sees either. An ability that only watches
spending cannot claim the first spend on a loss.

| Instruction | Must have the full amount | Counts as a spend | Eligible for a lost-click refund |
| --- | --- | --- | --- |
| Take an action, pay a toll, install Jeitinho from the heap or take a second Deep Dive access | Yes | Yes | No |
| Lose clicks as a trigger cost to break a row | Yes | No | No |
| Choose a loss instead of another penalty on a successful Tempus or Troll trace | Yes, to choose that alternative | No | Yes |
| Resolve an unconditional loss | Remove up to the remaining balance | No | Only on an actual loss |

An activation, an independent payment during resolution and a compound
payment can reduce the same balance. Give the occurrence to the instruction
that owns the charge. A break carries the cost through row selection. A
compound payment such as Thule's has one receipt including both amounts.
An independent payment during access cannot reassign the earlier play's
receipt. These distinctions also apply with recording disabled.

### Crossing a release during payment

The ability owns the cost. A payment choice can supply X or a required
physical card. After payment the saved instruction owns only what the
effect needs. A local placement keeps the server, a strength increase
keeps the server and X, and a withdrawal after self-trash keeps the
former balance. None has chosen a target yet. Build that list from the
board after the last payment reaction, even on another replica. Losing
the last target ends the instruction without reversing the charge.

Deploy support for reading and completing these instructions on every
replica before enabling their producers. Retain readers for the older
unpaid prompts. Once a paid prompt can be saved, the earliest rollback
is the build that can complete it. The
[reopen test](rules/src/run/tests/upgrades.rs) exercises the amount
decision and then the ice decision after the source has left play.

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

## Which text applies

Start with the question the caller is asking. A card has a physical owner,
a face and zone, and possibly some text it borrowed. These facts have
different lifetimes. Evaluate them against the current position. Never
store a second copy of the active modifiers.

| Question | Rule source | Examples |
| --- | --- | --- |
| What is printed on this card? | Catalog characteristics and printed definition | Printed MU, basic subtype, deck face and the requirements for installing the incoming card survive a loss of abilities. |
| Whose text supplies the instruction? | [Ability print](rules/src/current.rs) or a bound instruction | Borrowing a scored agenda or hosted identity keeps costs and usage on the owner. A copied ability and a continuous grant from an attachment have different sources. |
| Which ability applies now? | [Live text](rules/src/abilities.rs) on a source eligible in the relevant zone | Use the rezzed query for installed Corp protections, host restrictions and ice modifiers. The rules for advancement and access can operate unrezzed. A Runner ability requires an eligible face, including explicit heap and hosted exceptions. Existing active-source iterators already filter suppression. |
| What happened before the wait? | [Pending occurrence](rules/src/triggers/observer.rs), then the bound stack instruction | Once the move earns a departure reaction, suppressing a later installation cannot erase that reaction or make the later installation its target. |
| What may this seat use? | Observed card and the typed offer | Apply the same text rules to the known face and grants. A forecast can model a future rez. It cannot use an undisclosed face. |

For [dependent effects](https://rules.nullsignal.games/) (9.12.1d–e), apply
the suppressor before deriving the affected card's contributions. For
example, a hosted Hush stops Mother Goddess mirroring another ice's types.
Hush itself can lose its ability. Resolve the host dependency in
[one direction](rules/src/run.rs) to avoid asking recursively whether the
two cards suppress each other. Hush preserves printed subroutines. A subtype
from a separate active attachment still has its own source.

[Active and blanked positions](rules/src/abilities/tests.rs) cover access
to replacement installs, paid trash, projected MU, hosted subtypes,
restoration, destination changes and order. Recheck the actual debit,
surviving copies and both resulting zones as well as the menu.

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

The [stack](rules/src/resolution/stack/reactions.rs) declares each kind
of pending group once for both reading and editing. A collecting cost
can hold both seats. A trace group has one ordering occurrence and
several eligible installations. [Run frames](rules/src/run/forced.rs)
also own their parked encounter and end-of-run groups. The
[occurrence walk](rules/src/triggers/observer.rs) covers those owners
for blanking and recovery. A Runner order currently awaiting an answer
holds its own group. Its siblings return to the stack before the chosen
ability can change the board. During recovery a bound occurrence can
appear only once across all of these locations. An older unbound
singleton has no instruction number to compare.

On returning to success or run end, [reconcile the pending group](rules/src/run/events.rs)
before consulting any submitted order. This also runs in manual play and
after cancellation. A resolving event can still own the run. A console
that left play loses an unstarted reaction. A temporarily unaffordable
instruction can wait. [Smart ordering](rules/src/triggers/ordering.rs)
keeps the occurrence with its hint and returns the selected instruction
directly. A filtered position cannot identify an instruction in another
list.

[Copy equivalence](rules/src/interchangeable.rs) asks whether substituting
one installation for another could change a later choice or result.
Two programs can have the same counters while one owes an end-of-run
trash or an end-of-turn removal. Check pending installation follow-ups
before that obligation is registered, then check the owner that will
settle it. An interrupted encounter can still own the parent's choices.
An unrelated run does not inherit its caller's marks. If a distinction
survives, preserve each source and its individual refusal. A joint
refusal can still be legal. It never authorizes selecting a source.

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

### Where a card is installed

Ask separate questions about [a card's location](rules/src/state/location.rs).

| Question | Source | Example |
| --- | --- | --- |
| Which slot does it occupy? | A direct root slot, a protecting position or a position on a host | Eli on Awakening Center has a host and no protecting position. |
| Is it in the root? | A direct root card or a Corp installation whose host chain ends in that root | The Runner can access Eli in the root. An effect requiring ice protecting the server cannot choose Eli. |
| Which server is it associated with? | Follow its chain of hosts to a server | When Daruma exchanges the Center with another root, Eli goes with the Center. |
| Is this an installation? | The installed cards on the board, including installed children | A hosted agenda contributes advancement counters. A card held for later installation does not. |

Use [CR 1.13, 4.6, 7.4, 8.5 and 8.8](https://rules.nullsignal.games/)
with [rulings 616, 1260 and 1272](../tests/rulings/outcomes.json).
The immediate host and membership in a root answer different questions.
Trashing World's Plaza during access removes its hosted assets through
host loss. Those copies cease to be candidates. Light the Fire! explicitly
blanks and trashes every card in the root, including the assets. In that
case each trash is by the Runner. Move explicitly targeted descendants
first, preserving sibling order. An in-play relocation preserves the
subtree's installations. Reconcile flat storage on movement and
on recovery of earlier live positions. A pending
[host loss](rules/src/state/trash.rs) can own a child while its host
is already in HQ. Retain the child until the trash replacement returns.
Without that owner, reject a missing host. The physical offsets do not
go into a prompt, signature or replay.

The saved row also stores installed children. Production code outside
[state](rules/src/state/location.rs) cannot read it directly. Use
`root_slots` for conflict checks and board positions, `root_contents`
for effects and access in that root, `protects` for a defending position
and `installations` for the whole site. A [replay address](rules/src/install_plan.rs)
can still describe an attachment. The authorized replacements come from
the same placement row and funding checks as the ordinary install picker.

Test [host eligibility](rules/src/corp/install.rs) at the point of entry.
For a swap, evaluate the live incoming ice before moving either partner.
Mother Goddess can borrow Bioroid from a rezzed Eli, then stay on Awakening
Center after Eli derezzes. A new swap at that point cannot borrow it.
An existing attachment must have a possible entry and a structurally
valid host. An ordinary Ice Wall cannot pass this check. Check capacity
after constructing the entire rig, including every NetChip. The
[sampler](rules/src/observation/simulation.rs) uses the same restrictions
on the visible evidence and validates the completed assignment.

The [access slot](rules/src/run/breach.rs) owns the origin. Read the
installation, HQ, R&D, Archives or set-aside location at access start.
Use it for access rules and capture it in the occurrence before observers
can move the subject. A reaction can retire the live slot. Neither the
server name nor a missing slot proves that a card came from the deck.
The [Runner view](rules/src/visibility.rs) links the audience to the
access while a child owns focus. [One allocator](visibility/aliases/src/lib.rs)
sorts disclosed HQ cards and links the current copy first among duplicates.
Only this view uses these aliases. An older archive with just a focus
can link only the subject its own projection discloses.
Contest terms have a different audience. A private HQ or R&D source
retains the anonymous contest handle across both bids and the result,
even when one player can identify its current hand slot.

At a decision, [account for each physical copy](rules/src/state/integrity.rs)
once. A task returning, shuffling, installing or moving a set-aside batch
owns that batch. An uninstalled card released from a host needs its own
pending discard. Walk each remaining host link, including Runner cards
attached to ice. A condition or held card can belong to a scored agenda.
An identity in play can hold an opening supply. Check that exact copy
even when another copy of its print exists. Neither a scored agenda
nor an identity supplies an installation slot.
Under [CR 4.8](https://rules.nullsignal.games/), a facedown set-aside
group can outlast its source. Keep the original effect's physical
reference with those cards. The new identity cannot claim the group.
The Runner can inspect its cards. The Corp sees the count alone.
An installed child needs a live installation or a pending host loss.

Use [installed ice](rules/src/state/location.rs) for a choice of any ice,
including a mark, a rez or a payment. A hosted card can pay Mutate.
The [payment](rules/src/effects/payment.rs) records a trash without a
vacated position. The reveal and shuffle still happen. The revealed
ice stays in R&D. Waiving the cost can also leave no position, but
only an actual trash fires its observers.

A program installed on that ice can refer to the server through its
host. Stowaway watches successful runs there. Living Mural can break
a sentry **protecting** that server. A second hosted sentry has no
such position. For [movement](rules/src/runner/hosting.rs), a program
off ice, a program on hosted ice and one on a protector have distinct
starting conditions. Adjacency compares two positions. A mark records
the selected copy. Its public label numbers siblings within their host
and keeps a hidden face private.

An exchange asks for a complete legal pair. Check both final locations
before offering the first half. On live recovery an old partial choice
can have no legal partner. Withdraw that pick, retain the cost already
paid, and offer the remaining pairs. If there are none, return from the
current prompt once. Only the active prompt can be repaired. A recording
does not run this recovery path.

Use [the same pair check](rules/src/state/location.rs) when offering a
swap, choosing a partner and executing it. Reserve both outgoing slots
before checking host capacity, card restrictions and ancestry. A hosted
ice can change places with a legal protector. Each card keeps its
attachments and the destination supplies its new host. Tenma Line can
use the Corp's knowledge of a facedown bioroid. With Tāo, a previous
expose does not demonstrate its subtype to the Runner now. An instruction
that specifies protecting ice still needs a protecting position.

### Drawing cards

One [draw instruction](rules/src/state/draw.rs) prepares the count,
including limits and first-draw adjustments, and commits the cards before
collecting reactions. For a simultaneous draw, check for Corp exhaustion
first. Then issue both draws and collect one ordered reaction group.
First-draw facts and the number drawn this turn also apply to prior
actions in an authored opening. Supplying those facts earns no new draw.

The set of freshly issued hand handles identifies the cards in a batch.
Under [CR 8.4](https://rules.nullsignal.games/), a swap transfers membership
and the pending per-card subjects for both players. Bug can reveal the
incoming card once, at the normal price. Daily Business Show still acts
on the batch. Leaving by an ordinary move retires that subject, even
when the same physical card returns to HQ. Use the persisted batch and
pending group on resume. The transcript only reports what happened.
See the [draw checks](rules/src/state/draw/tests.rs) and the signed
`draw-swap` cases in [the transition audit](rules/check.mjs).

### Following a card that leaves play

[CR 9.1.8g](https://rules.nullsignal.games/) lets a card react to leaving
play in its new zone. The original departure earns the reaction. A later
move of that object ends the reference, even if the physical copy comes
back. A replacement that decides where the original move finishes is still
part of that first move. The [recovery test](rules/src/run/tests/programs.rs)
constructs a pending uninstall directly in the heap, then resumes it twice.
Deploy a reader for any new pending instruction before publishing a writer
that can leave it in a saved game.

[Pile departures](rules/src/state/departure.rs) end the old reference
before the destination issues a new handle. Single picks, random samples,
filtered batches and draws use the same rule. The instruction owns what
to reveal and where to put the cards. A strict cost checks the count before
sampling. Bring Them Home takes up to the requested count and randomizes
placement separately from the reveal. See the [Threat and refusal
checks](rules/src/test_support/board/rig_audit/rulings/elevation.rs).

- Removing the last card from the grip marks one checkpoint. Only a grip
  still empty at that checkpoint offers reactions. [Waiver and immediate
  replenishment](rules/src/test_support/board/rig_rulings/hardware.rs)
  exercise both outcomes. Opening deals, a created card going directly
  onto a host and a heap shuffled into the stack never pass through the grip.
- A draw consumes the known stack prefix. A search, removal or reorder
  invalidates it. Reordering stays in the deck. A shuffle that also returns
  the hand and discard detaches the two groups separately, preserving the
  seeded order. [Pending recovery](rules/src/triggers/tests/eligibility.rs)
  cannot follow a card out of the heap and back.
- Resolving cards leave at cleanup or when a specific instruction moves
  them first. Installed cards and active currents still have their own
  leave-play boundary. Both the heap and a facedown installation can hold
  a pending replacement destination.

A [replacement](rules/src/state/heap.rs) chooses the destination of one
movement. For damage or a grip payment the batch retains the chosen cards
in hand. A resolving event belongs to its cleanup instruction. Only cards
already detached from their former location need a staged origin. A card
that moves again loses that staged offer, even if it returns to the heap.
One payment can include the source and the entire grip. Replacing the
source sends the grip to its ordinary destinations. A decline settles the
batch and leaves the replacement ability unused.

Match [departure reactions](rules/src/state.rs) on the faceup installation
before detaching its host or resetting its face. Trash and uninstall can
both occur in one move. The original movement joins the current payment
or simultaneous group. Rolodex and Tri-maf Contact react to trash, while
Muertos Gang Member and Nanuq react to uninstall. The latter can reach the
stack through Test Run, then remove itself from there. Harbinger instead
changes the destination of its trash. A [Skorpios decision](rules/src/state/heap/tests.rs)
settles first, even if a later reaction would also remove the card.

The active instruction supplies the eligible copies and receives the
answer. The checkpoint writer projects the former target rows for previous
readers. Import checks those rows against the owner and discards the
duplicate representation. A concession has no suspended instruction to
restore. Keep only staged cards needed for the final board, even on older
finished heads opened to share a replay. Neither a journal nor a scan for
a matching card in older frames can select a parent.

## Encounter results and strength

The [full break](rules/src/run/full_break.rs) belongs to the encounter.
When the Runner reaches the paid window with no subroutines, the Runner
fully breaks the ice and no program does. With rows present, capture the
sole source only if it broke every row. Preserve that installation across
interruption. A later grant does not reopen the award, and a new installation
of the same physical program cannot inherit it. A new encounter on the same
ice starts with its own result. The [caller](rules/src/run/forced.rs) keeps
the parent's result until return.

Keep three other questions separate. A derez needs a live installed target.
A break instruction needs eligible rows in the current layout. A pass effect
can care about a particular printed subroutine even when another instruction
now precedes it. None of these queries needs a transcript. Older saves have
only the occurrence flag and row owners. At import, infer attribution once
from the surviving rows. Earlier layouts lost before that save cannot be
recovered. See [CR 6.5.7](https://rules.nullsignal.games/).

For [strength increases](rules/src/run/breakers/pumps.rs), the turn owns
the first positive increase. A simultaneous grant counts once for all
its recipients. An extension for the current run belongs to that run and
the original installations. The ability supplying the boost determines
its base duration. Detaching a host removes only the time that host added.
Use the same duration when quoting the ability, deciding whether to stop
and displaying the choice. Continuous strength modifiers still follow
the live board.

### What crosses a turn boundary

Keep [current occurrences](rules/src/turns/facts.rs) separate from
effects that change the rules for the rest of the turn. Dropping an
installation can end its eligibility as a target without undoing the
fact that the first rez already happened. [Runner facts and effects](rules/src/runner/facts.rs)
use the same boundary. Keep both through the last end-of-turn answer,
then replace the records together. A grant until a particular seat's
next turn follows that seat instead.

The previous Runner result records attempts, successful visits, steals
and trash separately. A steal or a trash can establish interference.
Only a trash qualifies for a trash-specific operation. Puzzles feed
the same facts, including counts with no known server or ice. An
older save with interference alone establishes a trash if it records
no steal. When it also records a steal, there is no evidence for a
separate trash unless explicitly saved. Legacy success and interference
flags are derived when writing a checkpoint.

The [turn tests](rules/src/turns/facts/tests.rs) compare grants, declines,
earned effects and reopened positions. The [hosted install tests](rules/src/corp/install/tests/hosted.rs)
also distinguish the first Corp install from the first in a root or
protecting a server. Installing a bioroid on Awakening Center can count
for the first two without consuming the first protecting installation.

### Which lifetime owns a fact

An encounter can be inside an access, inside another encounter, during a
single run. The top window owns the decision and the return address.
Duration tells us where to store the result. Neither the server nor the
ice identifies the owner. Two encounters can have both in common.

Use [the window chain](rules/src/run/lifetime.rs) in both directions.
`run_effects` follows only extra accesses belonging to the same attack.
It stops at a standalone access, even if a run is parked underneath.
`attack` additionally requires a real run. `active_run` excludes the
run-end window for benefits that have already stopped. Continue to use
the current window for encounter payments, row IDs and access choices.
Walking all parked frames is appropriate for retiring an installation,
since a card that leaves play leaves every suspended board too.

**Where state can live.** [Opening](rules/src/run.rs) distinguishes
starting a new attack from interrupting a caller. A borrowing window has
its own `BreachState`, current encounter and return point, and allocates
no `RunEffects`. A standalone window owns isolated effects. Returning
consumes one window and restores its saved priority or the next run-end
instruction. Do not store a second copy of a run effect on an access or
count an access once for each ancestor. The [save adapter](rules/src/run/encounter_save.rs)
retains the flat named fields for existing readers. At live import, bind
older child-local grants into their owner once. Old actual-access counts
already included the children.

**When an award applies.** Determine the owner, the event that earns it,
the destination and the point where its amount is measured separately.
A replacement that changes the server discards the original breach's
budget. The charges for that budget stand. A separate instruction to
breach a server earns a new budget, even on the same server.

[Card instructions](rules/src/run/breach/request.rs) ask to open a breach.
If a breach is in progress, including beneath a forced encounter or
direct access, that breach holds the new instruction until it ends.
The Runner orders it with other end-of-breach abilities. It keeps its
original source even if the card moves. Ending the run closes the breach
and cancels outstanding requests. A later run cannot claim them.
See [Comprehensive Rules](https://rules.nullsignal.games/) 6.8.2c,
7.3.5, 7.3.6 and 7.3.8. Tests that construct raw nested windows exercise
the storage and return paths for earlier positions. Card handlers go
through the request, including Shiro, Kitsune and Hades Shard.

The destination reached by movement, the result of the attack and the
servers actually breached during it answer different questions. Shiro
can cause an R&D breach on the way in. If the Runner then jacks out,
the attack failed. Info Bounty still pays if that run was on the mark
and the mark was R&D. A run on HQ with the same R&D breach pays nothing.
These facts are independent of recording.

The [save adapter](rules/src/run/encounter_save.rs) also imports older
windows whose effects were split across callers. It never fabricates
previous grants from card text or log entries. For example, an old
Severnius instruction that already committed a single bonus retains it.
New instructions carry the chosen amount as a per-breach grant before
the Runner chooses a server.

| Fact or grant | When to read or consume it | Check |
| --- | --- | --- |
| Earned breach during a breach | Keep the server, root restriction and any chosen first card. Resolve once after the last access. An end-the-run effect can cancel the unopened breach. | [Raymond Flint, Clone Retirement and Shiro](rules/src/run/tests/breach_timing.rs), [ordering](rules/src/run/tests/routes.rs), [signed end during an encounter](rules/check.mjs) |
| Actual accesses | Count each real access once across the attack. A replaced access can spend a slot without increasing the count. | [Hades Shard, Archives Interface and Zahya](rules/src/run/tests/breach_timing.rs) |
| Each breach of a chosen central | Bind the server when chosen. The Turning Wheel and Severnius apply on every matching breach of this attack, including a breach before success. A direct access does not spend a breach. | [Signed choices and controls](rules/check.mjs), [nested and repeated visits](rules/src/run/tests/access_lifetimes.rs) |
| Success on the specified server | A redirect changes which destination qualifies. A neutral breach earns no success instruction. At breach, count unused MU or live virus counters and capture the result. | [Amount and deck direction](rules/src/run/tests/access_lifetimes.rs), [Conduit source loss](rules/src/test_support/board/rig_rulings/early.rs) |
| Increase to the original breach | Add Mu Safecracker, Virtuoso and paid success awards to that pending breach. A replacement on a different server discards that budget and retains any per-server grants for its destination. | [Paid and declined, both destinations](rules/src/run/tests/routes.rs) |
| An extra card during the current breach | Extend the open cursor. Keep replacement, visited slots, card-specific exemptions, current fee and prior access local. | [Interrupted purchases](rules/src/run/tests/routes.rs), [prior card receipts](rules/src/run/tests/prior_access.rs) |
| A restriction or selection rule for the run | Keep the title protection, access lock, HQ chooser and success suppression on the attack. A prohibition limited to an individual agenda ends when that access does. | [Two copies across servers](rules/check.mjs), [two HQ visits](rules/src/run/tests/access_lifetimes.rs), [suppression and single-access controls](rules/src/run/tests/routes.rs) |
| Next matching access or next qualifying central | Consume a named steal waiver or pending prediction at its matching access. Consume turn awards on a qualifying pile breach. Keep run, turn and breach scopes distinct. | [Waiver and prohibitions](rules/src/run/tests/prior_access.rs), [access observers](rules/src/run/breach.rs) |
| After the attacked breach | Require the successful attack and its original breach. Losing the card that blocked success cannot make a completed neutral run successful. | [Crisium retained and trashed](rules/src/run/tests/routes.rs) |

| Rule | Commitment and expiry | Independent check |
| --- | --- | --- |
| An increase to a breaker | The granting instruction supplies the duration. A paid run increase follows its beneficiary through later breaches. An encounter increase stays with the encounter. | [Gordian Blade](rules/check.mjs) costs 1 at each Archangel after the earlier increase, or 5 then 1 when the first increase is bought in HQ. |
| A live contribution to an earned bonus | [IT Department](rules/src/installation.rs) earns one point per use. Only the variable portion reads the original installation's current counters. Losing the ice retires both portions. | Three activations leave +3 after overwrite. Reinstalling the same card and adding a counter leaves +3. |
| The next encounter | [Chum](rules/src/run/delayed.rs) counts encounters of the attack. An encounter's grants and row identities stay local to it. | [Same ice, nested twice](rules/src/run/tests/lifecycle.rs) checks the increase during the first encounter, absence in the second and restoration on return. |
| Ending the run | [CR 6.1.4](https://rules.nullsignal.games/) closes the borrowed access and the attack. Outside a run only the forced encounter ends. A prevented stop consumes the first attempt. | [Kitsune and Ganked!](rules/src/run/tests/lifecycle/interrupted_stop.rs) use the attacked remote's root for Shred's cost even when the accessed server is HQ. Check both answers and a standalone breach with the attack parked. |
| Limits and reductions | Hudson counts actual accesses across the attack. A declined access fee does not consume an access. SYNC BRE sets the reduction at the start of each later breach. | [Allowance tests](rules/src/run/tests/upgrades/allowance.rs) distinguish the last card still being accessed from permission to start another one. |
| A sequence of installations | The incoming copy identifies a pending placement. Placement fixes the server for subsequent installs, before identities can replace the card. | [Director Haas and Fast Break](rules/src/corp/install/tests.rs) continue on the same remote after Asa removes the first asset. |

The [strength projection](rules/src/run/strength.rs) reports both the
contributor and its duration. The AI can carry a paid increase for the
same installation into a later layer without projecting it onto another
copy. A forecast never writes a duration or grants a real activation.

## Ownership inventory

Start at the point where a choice can still change. A card definition
selects the instruction. It does not specify how far an earlier choice
continues to authorize work. Follow [the task](rules/src/effects.rs)
through the corresponding [answer](rules/src/resolution/answer.rs),
[funding](rules/src/pay.rs), [Runner prompt](rules/src/runner.rs) or
[run window](rules/src/run.rs). Each row below identifies something to
check independently of a second execution through the same interpreter.
Save at the indicated wait and check the return in both branches.

| Work | Fixed at the wait | What may change and where to return | Outcome checks |
| --- | --- | --- | --- |
| Ordinary and simultaneous observers | Event, subject, instruction ID and active seat's group | Loss of activity retires each unstarted occurrence, even below a child. Money and targets can return. A started instruction continues. | [Eligibility](rules/src/triggers/tests/eligibility.rs) covers derez, a return to the heap and income funding a sibling. [Team Sponsorship](rules/src/test_support/board/installation/conditions.rs) loses the third install. |
| Delayed effects and captured instructions | The grant names an installation, a server or a firing | Sensor Net follows the same installation through moves. Lightning Laboratory looks at the leased server's rezzed ice when its instruction starts. Neither depends on keeping the agenda. | [Leases](rules/src/test_support/board/agenda_audit/delayed.rs) retain order after forfeiture, reopen mid-pick on two servers and return to turn end once. [Separate firings](rules/src/run/tests/fired.rs) keep their own removals. |
| Persistent upgrades and run events | Original server, source and attack of each frame, including parked frames | Borrowed access can use that attack's persistent text. Another attack or off-run breach cannot. Blanking a new installation affects only that copy. | [Tucana, Matrix and a parked caller](rules/src/run/tests/upgrades.rs) check source identity, both payment decisions and one return. |
| Ordering and shortcuts | Only the ordering or shortcut the player submitted | Resolve the next ordinary choice. A stopped order releases its own unpaid suffix. A child cannot use the parent's order or joint decline. | [Scheduled income](rules/src/triggers/schedule/tests.rs), [nested bypass and private picks](rules/src/triggers/schedule/tests/reactions.rs) and [prepared commands](server/src/native/matches/plan.rs) |
| Activations, bids and funding | The selected X, exact accounts and remaining obligation | Collect one complete cost before its observers. Splitting an account, making two spends and buying a child effect have different returns. | [First observer balances](rules/src/run/tests/programs/selective.rs), [nested contests](rules/src/pay/tests/contests.rs) and [credit, click and trash ordering](rules/src/resolution/tests.rs) |
| Installation, rez and score | A grant to install names a physical copy until placement. The resulting installation owns the benefit, even inside a trigger. | A reserved site survives review. A later installation cannot take the free rez. A paid forfeit stays paid. | [Both install paths](rules/src/corp/install/tests.rs), [replacement before funding](rules/src/pay/tests/recovery.rs) and [rez before disclosure](rules/src/current.rs) |
| Movement, replacement and hidden selections | The chosen batch, origin and any costs already paid | Replace just the affected movement. Declining preserves unused protection. Disclose only the permitted cards and finish the surviving batch once. | [Hardware and trash batches](rules/src/runner/tests/protection.rs), [grip returns](rules/src/effects/tests/returns.rs) and [Archives and HQ alternatives](rules/src/run/replacement/tests.rs) |
| Prevention, damage, tags and trace | Pending hit, contest and original eligible copies | The first trace reducer represents a set. Remove any copy that becomes inactive. A paid reduction stays with that trace. A nested hit shields its parent. | [Copy loss and paid reduction](rules/src/prevention/interrupt/tests/trace.rs), [nested windows](rules/src/prevention/interrupt/tests/windows.rs) and [funded prevention](rules/src/resolution/tests.rs) |
| Encounter abilities | Activation, paid cost and encounter. First or last means a position until the effect is imminent. | Select from current rows, neighbors or breakers after payment. After announcement, keep surviving row IDs only. Stop future unpaid activations separately. | [Takobi, Surfer and edge breaks](rules/src/run/tests/programs.rs), [partial target loss](rules/src/run/tests/programs/selective.rs), [Baklan's spend and result](server/src/native/matches/transcript/tests/transactions/interactions.rs) |
| Run, encounter and subroutine returns | Visit, encounter, firing and suspended answer | Resume the original toll or break once. A new encounter on the same ice cannot inherit it. An ice bonus also needs the same installation. | [Same-ice nesting](rules/src/run/tests/subroutines.rs) and [Stavka before and after payment reactions](rules/src/test_support/board/ice_rows/identity.rs) |
| Breach, access and steal | Breach owns choices and visited slots. Attack owns steals, actual access count and run-wide modifiers. | An unpaid access fee can consume a slot without an access. Moving a paid agenda closes that steal. Extra breaches return to the original attack. | [Fee, exemption and server limits](rules/src/run/tests/upgrades.rs), [moving an agenda](rules/src/run/tests/prior_access.rs) and [two steals, one two-tag effect](rules/check.mjs) |
| Access reactions | Accessed card, first or next occurrence, both players' groups, named waiver or prediction | Active player goes first. If a sibling moves the card, drop pending abilities on both sides. Finish an ability that began. Resume the breach once. | [Gang Sign and Film Critic](rules/src/runner/tests.rs), [waivers, predictions and The Horde](rules/src/run/tests/prior_access.rs), [game-long removal and turn-long trash](rules/src/test_support/rig/event_access.rs) |
| Turn, mission, raid, priority and automatic play | Current answer owner and the policy for that seat | After a child finishes, check the next decision before passing or applying prepared input. End the game without running the remaining queue. | [Opening, first click and exit stops](rules/src/priority.rs), [rejected overlays](rules/src/resolution/tests.rs) and [signed, direct and silent transitions](server/src/native/matches/timeline/transitions.rs) |

See [CR 1.12, 7.1.7, 9.2.8, 9.5–9.6 and 9.12](https://rules.nullsignal.games/).
A receipt can link a visible payment and outcome across frames. It cannot
establish that a cost was paid, choose an installation or locate a caller.

## Persistence

The [checkpoint](live/src/manual/save.rs) records a capability while new
resolution data is outstanding. A reader that cannot understand it must
reject the position. The original reader `070001e6c` preceded the first
writer. For new frame formats, deploy a reader to all replicas and verify
both hosts before enabling the writer. Keep rollback targets able to read
every outstanding capability.

At turn end, the [derez schedule](rules/src/corp/temporary.rs) hands
each declaration to its own occurrence. A server pick keeps the site on
the prompt and the invocation on the current frame. No ice changes until
the group is complete. For older readers the checkpoint still appends
that declaration to the schedule. Import takes it back only for a matching
Corp derez prompt. A rez prompt leaves the future declaration in place.

The access grant reader recognizes a captured steal waiver, trash,
removal or prediction inside a pending Runner order. Capability bit 14
follows the grant from the order prompt to a waiting sibling on the stack
and clears on resolution or expiry. Readers without this support reject
the checkpoint. Reader `70f3f984f` precedes the writer. Keep that capability
on every rollback target.

Bit 15 covers an encounter's attributed full break, a row whose original
breaker left play, a simultaneous first increase with multiple recipients,
a retained grip modifier or a paid grant with its own encounter duration.
Check every suspended run, its encounter frames and the payment continuations.
The older boolean alone does not require this reader. Check the capability
before binding legacy rows to an installation. A new checkpoint after that
binding preserves the result. Keep a reader for these terms on rollback.

Reader `56f527193` preceded the writer. The [recovery test](rules/src/run/tests/lifecycle.rs)
loads a credited award, adds a row and checks the original breaker after a
nested encounter on the same ice and a restore.

Bit 16 protects a breach's captured reduction and the encounter numbering
of an older saved access. An untouched window needs neither field. Roll out
read support before recording either. Install sequences also accept a
[server](cards/src/orders.rs) in place of the earlier physical card when
placement has already fixed the destination. A new server cannot inherit
a removed server's remaining installs.

The [access window](rules/src/run/breach.rs) consumes a next-access
grant when it matches, including a number that will be checked only if
its owner gets to reveal the card. Ongoing effects remain with their
own play for the turn or the game. An older `ContinueAccess` resumes
after its host and delayed agenda choices. Import an old heap marker
as a turn grant and a removal title with its one-per-deck source.
There is no way to infer an earlier first operation that an old save
did not track when a different identity was active.

Resume an old continuation at its actual remaining step. A split after
Stealth may still owe a counter. A saved rez may already have forfeited.
An old breaker boost still owes its saved power price. New target prompts
owe zero. Old positional breaks retain a row hint. Recover the position
only when the printing uniquely determines it. Bind an older ice bonus
at live import against its own queued attack and current installation.
An older breach can supply the original exempt root from its own state.
It cannot recover a slot or an installation already discarded before saving.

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
