# Who can choose a move

The rules own the legal transitions. A caller needs the right seat, a current
offer and a valid plan for that offer. Rendering a button grants no authority.
Paths below are relative to this directory. Server paths beginning with
`matches/` refer to [server/src/native/matches](server/src/native/matches).

## Preserve the terms through a pause

The [resolution stack](RESOLUTION.md) owns the current instruction, the
answer it is waiting for and the return to its caller.
The [payment and continuation inventory](PAYMENTS.md) maps each kind of
commitment to its owner, the facts still open to change and the checks for
adding another case.

Separate what the player committed to from what the game must check again.
The [rez calculation](rules/src/corp/rez_price.rs) keeps ordinary credits
and additional fees separate. A discount reduces only the ordinary part.
A waiver can ignore the rez cost or all credit costs. Both still check for
other payments, such as forfeiting an agenda or trashing from HQ. A grant
that explicitly ignores all costs follows the free rez path.

The [install continuation](rules/src/corp_extra/orders/install.rs) offers
the Corp a choice before collecting an additional cost. Refusing leaves the
installed copy unrezzed and applies the effect's reveal instruction. A saved
`OfferRez` retains its zero-credit commitment. Priced offers carry the
existing discount field. The [execution path](rules/src/corp/rez.rs)
preserves the fee when calculating an alternative price and its receipt.

For a [redirect](rules/src/run/reroute.rs), the choice names a server.
Enumeration and execution use the same destination rule. Resolve the ice
position when the player answers. Move and record the redirect together,
and keep any independent exit cost if the run can no longer move. A copied
instruction that suspends inside another encounter must return to the row
that called it, including after reopening a save.

For a [paid program move](rules/src/runner/movement.rs), the first pick
authorizes payment. Damage from that payment hits the original grip. The
paid instruction follows the program's installation, then checks its
intended destination again. A replacement choice cannot charge a second
time. A swap uses the old slot even on a full host.

For a [batch of breaks](rules/src/run/batch.rs), the chosen X commits the
cost. Any rows sent early are instructions for a shortcut. Resolve payment
reactions before announcing targets. A stale shortcut leaves the Runner
the same live choice as paying first. Once announced, resolve only the
surviving targets. A future lost row or a loss of credits can stop the
next purchase without cancelling the paid effect. Recheck all remaining
identities and their combined affordability before buying again.

A [forced encounter or separately fired row](rules/src/run/forced.rs)
borrows priority. Return the caller's phase, passes and outstanding choice
together. In particular, firing a subroutine during movement still leaves
the Runner a decision to continue or jack out. A redirect can instead make
that decision obsolete. Never infer the caller from a server, ice or log
entry. An encounter number distinguishes two meetings with the same ice
within a single run. A [strength increase](rules/src/run/breakers/pumps.rs)
also needs the installation that paid for it and the printed duration.

An encounter, a pass and a full break answer three different questions.
The encounter in [run/owner.rs](rules/src/run/owner.rs) owns the current
instruction. A nested encounter can be the most recent encounter even
after its parent resumes. A pass consults the ice being passed. A full
break records the installation once in that run when the condition
becomes true, even if movement will never pass it. For The Gauntlet,
count those installations still protecting HQ. Bypassing an Ice Wall
does not earn that fact, but breaking the same wall in a later forced
encounter can. Reinstalling it ends the original installation. When loading
an older save, preserve the previous numeric references and recover explicit
full breaks from open or suspended encounters. A completed forced encounter
that left no such fact cannot be reconstructed from the remaining board.

[PaidWindow](cards/src/eligibility/window.rs) identifies the opportunity
to act. Card eligibility, priority, Smart stops and prepared actions ask
about that window. The run still owns its finer progress and any pending
decision. Keep the existing window keys at the save, signature, preference
and display boundaries. An action prompt can interrupt a paid window
without opening another opportunity to spend.

An [encounter-start reaction](rules/src/run/encounter.rs) needs the
original rezzed ice and its own open [encounter](rules/src/run/owner.rs).
Check the visit and encounter number even if the same ice is encountered
again. Older saves without this owner keep the phase and subject checks.
Ordering groups only decide who chooses next. A successful jack-out or bypass
expires the ice's pending ability, hosted and root reactions, and unused
prevention opportunities, even if the board still displays that ice.
Check single instructions and ordered groups before dispatch. A declined
or prevented jack-out leaves the window open. Instructions already resolving
and reactions to leaving the encounter keep their own continuations.

An entry cost or a choice to end the run belongs to the instruction that
opened it. Stop before the next reaction, even when the run itself holds
the question. An older save can already be bidding in a trace over that
question. Finish the trace and its effects, then recheck the original
credit, click or tag cost against the current Runner resources. Preserve
the alternative and the order of the remaining choices. Accepting a
preventable tag is distinct from paying a tag as a cost.

For [prevention](rules/src/prevention/interrupt.rs), identify the innermost
window before testing the damage type, amount, tags or run ending. If
the inner hit is meat damage, a net damage interrupt cannot reach a net
hit underneath it. During card selection the damage picker owns its hit.
A reminder can still show suspended damage. A pending run ending belongs
to one visit, even after reopening. Recheck the observing installation
for a lone reaction as well as a group. A copy spent in the inner window
cannot be used again on return.

A [trace interrupt](rules/src/trace.rs) uses the innermost contest for
eligibility, disclosure and changes to base strength. Before bidding,
retain the installations that can reduce this trace. If one is spent
on a nested trace, only the surviving copies remain eligible on return.
An outer trace stays unavailable during an inner bid, manual split or
payment reaction, including after reopening.

A [bid](rules/src/terms/bid.rs) binds the contest, issuer and stake, including
zero. A trace uses its own accounts. Psi defers the Corp payment until the
Runner commits. A parity or exact wager seals the Runner's amount until
the Corp guesses. Both wagers reveal before any funding choice or prize.
The guess costs nothing and carries no bid from the other seat. While
funding is open, only recovery can consult the suspended bid's price.
[Puzzle commands](server/src/native/matches/puzzles/solution/menu/portable_tests/bids.rs)
and actor replays use the same contest. Older amount selectors for an exact
wager still match the original signed action.

An older save can contain an outstanding trace bid in the run-end
window. Resolve the contest with its original bids. A cost to keep that
run going no longer applies, even if the Runner could pay. Applying the
alternative when the Runner cannot pay would end the same run twice.
Other trace outcomes and separate encounters still resolve normally.

A [trigger order](rules/src/triggers/schedule.rs) belongs to a pending
group of instructions. Review and cancellation must locate the same order
above the active caller’s return depth. An order in a suspended run or
turn cannot suppress the current group’s joint decline. When a player
cancels an order the rules return the new actions just as they do after
a pick. [Live games](live/src/manual.rs) use the rules generation as their
only revision. Check [both signed menus](server/src/native/matches/plan/tests/parity.rs)
against ordinary actions and a cold checkpoint at that revision.

### Which decision carries the price

A complete activation commits the printed price and any activation limit.
For The Holo Man, the click and four credits belong to the ability. The
subsequent selection supplies only a target and cannot authorize another
charge. Calibration Testing commits its own trash and the original site.
Ob can change what is there before the placement instruction starts.

If the cost has a player input, collect that input first. Corporate
Troubleshooter asks for X before asking for ice. Lakshmi Smartfabrics
collects the power required by the point value. If different agendas have
the same value, choosing that price still leaves a private choice in HQ.
A program swap can use an early selection to authorize a proposed payment.
The [movement instruction](rules/src/runner/movement.rs) rechecks it after
reactions. A later invalid choice cannot cancel a completed cost.

The [catalog test](rules/src/terms/tests.rs) checks the payment input against
the first instruction on every print. The [transition sweep](server/src/native/matches/timeline/transitions.rs)
also measures the balances and once-per-turn state at a pending paid
selection, independently of the rendering and the receipt.

### The position that issued a choice

[DecisionPoint](rules/src/turns/decision.rs) owns the game and the offer
that it issued. A local index is meaningful only within that pair.
The server authenticates the seat and resolves signed input against that
offer. A search branch can consume the pair. A live match must retain the
original on rejection. Both take the next menu from the rules transition.
Splitting a combined click and paid window, changing the timing policy
or forgetting a pass can replace the offer without advancing the revision.
Changing a future funding preference cannot reopen an existing payment.
An authenticated playback frame has no interactive offer, even when its
recorded position still has a player to act.

Opening a frame also binds its [permitted input](rules/src/turns/decision.rs).
Only a live decision can issue offers. A [verified current Heist head](server/src/native/matches/timeline/storage.rs)
with a retired continuation can still accept the Runner's stamped
concession once. That head cannot accept ordinary choices. A replay of
the same frame cannot concede. The server checks ownership and retirement
before granting this permission. It never writes the permission into a save.

The seat's [observation](rules/src/observation/offers.rs) projects
[typed actions and purposes](rules/src/terms/names.rs). A row choice
can order, fire, copy, break or preserve a row. A preserved row never
discloses the private identity of the breaker exception. Copying a row
and firing it may use the same scoring method. They retain distinct
operations in policy input and playback. Stable spellings belong at the
serialization, sorting and fingerprint boundaries.

The [answer projection](rules/src/observation/offers/choices.rs) reads
both branches of an optional effect. [A free pass](cards/src/behavior.rs)
can be an explicit pass or an empty list of instructions. A payment,
an immediate effect or a reveal makes declining consequential, even if
there is nothing to queue. This distinction affects how the seat values
the choice. Each branch keeps its original signed representation.

## What a copy owns

An instruction to play or install from the grip uses the same
[eligible sources](rules/src/runner/install.rs) as a basic action, then
applies its own restrictions. A card on Bling can be such a source. It
stays on Bling until selected and retains its real origin through discounts,
payment and save recovery. Its storage host does not choose the destination
of the install. Counting, revealing or discarding cards from the grip still
uses the actual hand.

Smart timing checks the window for an ability the rules already offered.
It must not infer whether an install is legal from the size of the grip.
Arissana can install a program from Bling with an empty grip. A nonempty
grip adds a separate reason to pause even without a legal program, so a
pass cannot reveal the types of cards in hand.

A Current that copies an agenda still occupies the Current zone. Its
[active text](rules/src/corp/scoring.rs) determines which abilities to offer,
their restrictions and which instructions to run. The physical source owns
each use, hosted card and counter. The stolen agenda stays in the Runner’s
score area. Requirements that explicitly depend on a score area still apply.

The same distinction applies to [Runner abilities](rules/src/activity.rs).
DJ Fenris can supply the text of a chosen identity. The text determines
heap permissions, prices, triggers and instructions. The installation
of DJ Fenris owns its counters and choices. A suspended choice keeps the
borrowed instruction and the original owner. A new installation cannot
inherit that choice. A card playable from the heap stays there until it
moves, even if the permission treats it as a card in the grip.

The same ownership rule applies to [AI forecasts](ai/src/lib.rs). Resolve
active text against the acting seat's observation. Read limits and counters
from the owner. Never add the hosted identity as a second installed source.

An instruction can outlive its source. [Virtuoso](https://nullsignal.games/blog/on-your-mark/)
creates a delayed HQ breach when its successful mark ability resolves away
from HQ. Losing or blanking the console before resolution can stop an
untriggered ability. Once created, the delayed instruction belongs to the
successful run, even across another run or a reinstall. See
[CR 9.6.13 and 9.10](https://rules.nullsignal.games/) and the
[run-end queue](rules/src/run/events.rs). Old explicit markers can be bound
on load. A missing instruction cannot be inferred from the transcript.

An [Archives replacement](rules/src/run/archive_host.rs) spends the allowance
of that installation within this breach. Moving the card keeps the use.
Reinstalling it creates a fresh allowance. A resolving event has its own
copy binding. A player's explicit refusal for a subject remains separate.

The breach records whether the Runner stole or trashed an accessed card,
regardless of who can observe that fact at the time. At completion the
engine checks the active abilities. A freshly installed Aumakua can
therefore see a clean breach. It cannot erase an earlier trash. Older
positions without a clean-breach marker retain their recorded default.

For ice, ask three separate questions.

| Question | Source | Example |
| --- | --- | --- |
| Which ice are we encountering? | The current encounter | Wormhole still has to finish when a chosen subroutine returns. |
| Which physical card fired? | The firing's source | When Wormhole fires a subroutine on Fairchild 3.0, Fairchild deals the damage. When Loki gains a row, Loki fires it. |
| Which instruction supplies the terms? | The [row template](cards/src/ice.rs) | A row copied from Architect still waives the installation price. A row copied from Sensei gives other ice Sensei's granted row and excludes Loki. |

[Firing](rules/src/run/encounter.rs) binds the template before any effect
can pause. Use `instruction_text` for delayed target restrictions, install
prices and orders. Read the actual pieces separately for counters, zones,
and restrictions on a particular installation. A fresh target choice sees
the remaining rig, even if both rows came from the same card. A future
grant remembers its supplier after the firing ends. Marker binds to the
next encounter and Sensei applies at each other encounter. Neither
requires the donor to remain rezzed.

A pass remains part of the run after the ice leaves play. Its
[installation reference](rules/src/run/grants.rs) retires, so the original
pass still counts but cannot select a fresh installation of the same card.
Only the compatibility reader and writer translate a retired reference to
the historical zero. A live Corp identity can still have UID zero.

During a [forced encounter](rules/src/run/forced.rs) the caller lends
priority to a child and suspends its entire encounter together. Ending the
child restores the caller’s row identities, unspent allowances and trigger
parent. Run-wide boosts and the fact that a row broke survive the handoff.
The attacked server changes immediately on a redirect. Its pending movement
displaces the original encounter only after all forced encounters return.
Until then a breaker can pay for and select the current encounter’s rows,
even when it is facing the same physical ice again.
A separately fired subroutine borrows priority without starting an encounter.
When loading a save that predates explicit owners, [recovery](rules/src/run/owner.rs)
uses the queue depth of each suspension to find the run and then the
encounter that issued the instruction. A bypass and a paid break use the
same lookup.

## From rules to an acting seat

- [Game::legal_actions](rules/src/turns.rs) enumerates the current priority
  boundary. `Game::actions` also offers shortcuts such as answering an upcoming
  question early. Compare legal actions when testing timing independence.
  Interactive menus can differ. [Automation](rules/src/priority/automation.rs)
  chooses among offers, and `matches/timing.rs` filters what Smart displays
  after signing. A hold exposes the complete interactive menu.
- [ManualMatch::observation](live/src/manual.rs) passes the acting seat's menu
  to [Game::observe](rules/src/observation/board.rs). The latter rejects the
  wrong seat and finished positions. Its caller supplies the trusted menu.
  [Observed offers](rules/src/observation/offers.rs) expose prices, targets,
  roles and effects within the seat's knowledge. An index selects a row in
  that same menu only.
- [Play requirements](rules/src/play.rs) distinguish a known failure from a
  condition the seat cannot establish. A [private hand quote](rules/src/play/hand.rs)
  checks the actual copy, including any prohibition that survives a cost
  waiver. The Corp can instead ask what a particular Runner event would
  cost at the start of the next turn. [Event terms](rules/src/runner/install/price.rs)
  supply public modifiers, named titles and repeat taxes. The forecast
  checks the visible heap and never looks for the event in the hidden grip.
  It floors the ordinary price before additional fees. The
  [payment accounts](rules/src/pay/accounts.rs) distinguish the event's
  total charge from the part owed by the pool after recurring credits
  refresh. Credits granted by the run cannot fund the event that starts it.
- [DecisionPoint](rules/src/turns/decision.rs) owns a simulation branch and
  its menu together. A move consumes the pair. There is no API for mutating
  the underlying game and then applying an old index. The executor keeps
  the full game private and gives each pilot its own observation. A live
  request still needs the authenticated offer and atomic failure handling.
- `matches/bot.rs` gives [AI policy](ai/src/lib.rs) an observation, seat
  memory and authorized context. Only Hard practice can supply the opposing
  registered list. Scripted moves also update policy memory. The executor
  retains the full position. `matches/lessons/cues.rs` matches observed
  offers and associates visible instructions with their original signed keys.
- [Visibility](rules/src/visibility.rs) supplies a common inventory for
  board slots, seat observations and journal handles. For example, a host
  can leave play before its owner chooses a held card to install. The
  card definition specifies whether cards from the stack are held faceup
  (Bling) or facedown (Street Peddler). Private cards stay hidden through
  payment, selection and installation. A funding prompt uses the same
  physical selection as the install quote, including when an effect made
  the offer. A discount may reserve a copy in the grip, heap or on a host.
  Until the cost resolves, the copy stays in place and cannot pay for itself.
  A committed search that reveals a program for installation shows exactly
  that copy outside the stack during funding. Both seats see the adjusted
  stack count. The rest of the search stays private.
  Split funding waits for discounts, variable costs and host selection.
  [Game::funded_placement](rules/src/pay.rs) reads the physical copy and
  destination from the committed answer. Once the copy has left its pile
  for a public install, both boards and the journal show it once, on its
  chosen host or in the resolving area. Its abilities become available
  after payment and placement. The payer's observation keeps the copy
  separate from the active rig. [Resume](rules/src/terms/offer/payment.rs)
  checks the copy, host and final price without repeating a paid discard.
  A replacement or a spending reaction can pause placement. In that case
  `Game::waiting_installs` supplies the same copies to physical lookup,
  observations and both seat views until each continuation finishes.
- A temporary reveal and a remembered installation have different lifetimes.
  After an exposure the Runner can remember an independent Corp installation
  at its server. A hosted card loses its visible identity when the exposure
  ends. The original reveal remains in the history at the step it happened.

## Who specifies the consequence

Check ownership by following a selection through payment, any interrupt
and the last effect. Searching the rules for a card name misses instruction
variants that encode an entire card under a generic name. The
[card behavior review](CARD-REVIEW.md) identifies shared operations,
remaining exceptions and tests for the next conversions.

* A [named choice](cards/src/behavior.rs) gives a caption-only answer a
  stable mode and an ordered list of effects. The signature and the acting
  observation use the same mode. For example, the gain branch of Infiltration
  declares one credit effect. Its amount reaches both resolution and the
  observed interaction. An AI valuation hint can change how much a pilot
  likes that option without changing its identifier or effect.
* Simultaneous reactions use the window that produced them. A first-steal
  observer and the stolen agenda's own text can share an order decision.
  An advance can involve the identity, the advanced card and a hosted
  condition. Gather instructions by controller before resolving any of
  them. Retain each instruction's subject and check that it still applies
  when its turn comes. The [window classification](rules/src/triggers/window.rs)
  supplies the menu and automatic timing with the same grouping.
  A question inside a trigger keeps its own focus while the remaining
  triggers wait. Observers of a paid trash retain the identity of the copy
  used as payment. The public offer only identifies a visible subject.
  Even one Runner reaction to a score waits for the Corp's reactions.
  Check the original copy in its required zone before starting the ability.
  An ability that trashes itself can still finish its remaining instructions.
  A temporary program's [turn-end removal](rules/src/runner/reactions.rs)
  belongs to that installation. Changing identities leaves the removal
  in the order under the original identity's public handle. Returning
  the program to the grip first ends the obligation, even if the Runner
  later reinstalls the same copy.
* Each [delayed subroutine](rules/src/run/delayed.rs) registers its own
  consequence on the run. The firing ice owns it, even when the row came
  from another card. Resolve the borrowed text while the template is known.
  Two Bandwidth firings earn two tag removals. Checkpoint needs a successful
  trace to earn its damage. Both wait for run success. Chum follows the next
  actual encounter and checks for a full break when that encounter ends.
  Each due instruction enters the ordinary ordering window once. A source
  can occur more than once in that window. Never join two lists by source
  or collapse equal sources. Older positions that saved only the firing
  card retain that card's printed behavior. They cannot identify lost
  borrowed text.
* A [Corp search](rules/src/corp_extra/selection.rs) uses the card's
  eligibility check for both the menu and the decision to open it. An empty
  stage advances to the next search without a prompt. The last stage
  completes the shuffle even when none of the stages found an eligible card.
* On a paid trash, the ordinary trash effects resolve before the subsequent
  access-trash reactions. The [access continuation](rules/src/run/breach.rs)
  keeps the physical card and original audience through interruptions.
  Recheck reactions that need an open access before ordering them and
  before resolving queued instructions. If another ability already trashed
  the card, the first-access opportunity is spent. Never apply the cost to
  a later copy or cancel rewards earned by trashing the original.
  A [destination interrupt](rules/src/state/trash.rs) keeps the original
  movement and the installations choosing where to go. It settles each
  movement once. A prevented trash earns nothing. A successful trash can
  move a card directly into R&D or a score area. Capture the eligible
  observers at settlement even if their instructions must wait. The
  movement's optional receipt links the resulting events for display.
  Older saves already waiting on a shuffle keep their completed movement.
  An immediate steal records the access even when it skips access triggers.
  A paid steal uses the same complete quote for the offer and settlement.
  Debit the approved credits before spending a click can empty the pool.
  Keep the click reactions behind the payment continuation, including on
  a resumed manual split.
  Selecting a card set aside from R&D keeps R&D as the access origin for
  reactions, steal costs and the Runner's affordability hints.
  If a replacement sends the Runner to another server's root, the rules
  offer each eligible target even when there is only one. Smart can select
  that sole target. The Runner still decides whether to pay a trash cost.
  The card's new zone does not grant access to a previously private reveal.
  Effects that install a card as a result of an access can themselves
  interrupt this sequence. A scored asset keeps its points and leaves the
  set of installed trigger sources. Only agendas supply scored agenda text.
* A trash and its replacement destination can be separated by a decision.
  Carry the selected copy, its original location and the trash event through
  the interruption. A damage batch retains its sampled losses and a grip
  payment retains the selected copies until the destination is settled.
  Reopening the question must never resample or retarget them.
  A departing installation keeps its slot and counters for both seats.
  The [memory calculation](rules/src/runner/memory.rs) uses that same
  inventory for hosting discounts, granted memory and their visible sources.
  A card leaving a hidden zone can be identified by print in a replacement
  choice without giving the chooser a handle to track it in that zone.
  Each copy has a separate signed choice even when the prints are identical.
  Only cards that reached the heap count toward heap-based modifiers.
  The [receipt writer](server/src/native/matches/receipts.rs) can link a
  removal to an earlier event only if that viewer received the event.
* The [cost checkpoint](rules/src/state.rs) considers both the reactions
  queued by a debit and outstanding replacements. An encounter ability
  retains the instruction it purchased while its self-trash resolves.
  A program replacing an existing one waits to pay until the outgoing
  program's destination is known. An interrupted split keeps the chosen
  sources and amounts. These continuations also apply to automatic play.
  A click spent to break a subroutine can itself open a decision. Resolve
  that decision before marking any row broken. Keep the original encounter
  and row identities through the pause, including a break with one target.
* [Optional discounts](rules/src/runner/discount.rs) reserve a physical copy
  in the grip, in the heap or on its original host. The Runner can trash
  a different copy of the same print from the grip. A payment reaction
  may draw more cards or supply the last credits for the play. When an
  install interrupts another effect, the payment queue saves that effect's
  return point until the grip cost's own trash reactions finish. If the
  play still cannot be paid for, the original copy has never moved and
  the paid costs stand. A selection already moved out of its pile carries
  the detached card instead.
* A [Corp replacement plan](rules/src/install_plan.rs) resolves the original
  board handles, including the ones needed for historical display. Check
  voluntary removals against the [ordinary picker](rules/src/corp/install.rs).
  A protected defender or a hosted child can have a valid address and still
  be unavailable. Preserve mandatory replacements and the offer’s own
  pricing, including the position of ice installed during an encounter.
  The rules project the price for each removal count from the same quote
  used at placement. Removing the final layer can eliminate an outermost
  surcharge while a server fee remains. A split allowance stays unpriced
  until allocated. Older clients retain the original signed terms.
* Each live [Runner price modifier](rules/src/runner/install/price.rs)
  changes the subtotal and, when recording, contributes its source and
  signed amount to the receipt in the same operation. The receipt explains
  the charge. Funding decides which balances pay it. Switching off recording
  must preserve the next decision, balances and random state.
* [Program replacement](rules/src/runner/install.rs) prices the incoming
  program, its host and the programs retained to fund the install against
  the same [memory pools](rules/src/runner/memory.rs). A program can grant
  slots as well as use them. Offer a batch quote only when each charge
  is independent. Otherwise every pick returns the next legal menu.
  Smart timing ends an ordinary shortage as soon as the program fits.
  In an explicitly requested sequential review the Runner decides when
  to stop, even after a reconnect between picks.
* A forced memory correction tests each proposed group against the rig
  that would remain, including lost hosts, grants and restricted slots.
  Every selected program must be necessary. Offer a next pick when some
  valid group contains it and the picks so far. This permits either order
  when restricted slots can be reassigned. Reopen an older partial choice
  at its longest completable prefix. Voluntary replacement can still trash
  extra programs.
* A [batch plan](cards/src/batches.rs) supplies the prompt, pricing and
  follow-up instructions for a card. The [executor](rules/src/corp_extra/batches.rs)
  validates the group, moves physical copies and reports what happened.
  A follow-up can use the selected order, pre-move facts and the number
  actually moved. Losing a hosted card does not inflate that number.
  During an interrupt the engine stores the remaining instructions and
  their cause. The card callback never receives a mutable game.
* An [ability](cards/src/ability.rs) that spends a turn limit after a
  selection declares when to mark it. The legal menu still consults the
  same limit before offering the ability. Generic counter placement has
  no reason to spend a turn limit.
* [Order instructions](cards/src/orders.rs) supply placement terms to the
  interactive question and the private reminder for an automatic choice.
  Public counter events retain their own cause. No reminder grants
  visibility to another seat.

For an ordinary new combination of these mechanics, change the definition
and its scenarios. Add an engine primitive when a missing operation needs
access to private state or a new interruption boundary. Verify both paths
through a restored position.

### From payment to a result

An [activation cost](rules/src/terms/cost.rs) measures the components
of one use. The printed [Cost](cards/src/ability.rs) still distinguishes
a stealth credit from a credit with unrestricted funding, and an immediate
payment from one that waits for a mandatory choice. The break interface
uses that vocabulary. A break adds row eligibility, capacity and a rule
for repeating the activation. Its summary keeps the strength purchase
separate so it is charged only once. A quote never proves expenditure.

[Selection](rules/src/run/breakers.rs) prices the chosen rows once using
the live rate. A strength purchase can precede a break that spends both
counters and credits. For example, a two-credit boost and two one-counter
activations with a one-credit fee each require four credits and two
counters. The grip shortcut uses the same calculation with cards for
strength. Each instruction still pays separately and can be interrupted.

For example, selecting two rows at one power counter per two rows buys
one activation. An X-cost break with X = 2 and one additional power
counter costs two credits and one counter. A fee modifies the credits
once per purchase. Paying to trash the source consumes it even if no
target survives. The payment and the later result have separate events
under the same invocation. The [board quote](view/src/view/encounter.rs)
uses that same activation cost for clicks, credits, counters and cards.
For Yusuf, the amount is one virus counter. The account is a separate
decision made at payment. A receipt identifies the donor only after that
choice.

* A [break activation](rules/src/run/breakers.rs) owns its paid follow-up,
  including copied text. Its encounter owns announced rows. Losing a row
  after announcement never substitutes another. Only surviving breaks
  count toward rewards. When every break is prevented, Eater still
  restricts access and Mayfly still owes its delayed trash. Umbrella offers
  no draw. A later successful break can still earn the first-break reward.
  A delayed self-trash follows only the bound installation.
* The quoted [rate](rules/src/terms/encounter.rs) belongs to one use.
  The [offer](view/src/view/encounter.rs) shows the same credits, counters
  and self-trash whether the recipient owns or copies the text. Only the
  actual activation chosen by [Break all](rules/src/run/batch.rs) can be
  collapsed into its button. A second interface may have the same cost
  and cover every live row.
* For **break all except one**, a shortcut proposes the row to leave.
  After paying, refresh the encounter and follow that row if possible.
  When it has disappeared, resolve a unique outcome or ask which row to
  keep. The answer costs nothing. Announce the complement once and let
  guards affect only those rows. A nested encounter with the same ice
  has a different owner.
* A [strength increase](rules/src/run/breakers/pumps.rs) takes its printed
  lifetime from the activated ability and any extension from its recipient
  and window. Quote that rule for legal and disabled controls, including
  the grip picker. Evaluate it again when the paid instruction resolves.
  An attachment can stop extending a bonus while the original encounter
  still owns it. Permanent counters are a separate instruction.
* Disabled actions read the encountered ice by the seat's projected
  handle. It can name temporary ice during access, a hosted card or ice
  on another server. Traversal position can belong to the parent. A hidden
  or missing face supplies no extra information.
* An [exposure](rules/src/runner/exposure.rs) owns the original target,
  eligible guard installations, prevention and success effect. Find the
  nearest attempt before testing whether it is still open. Its remaining
  guards unwind before the parent resumes. If the ice is returned after
  reactions to the reveal, return only that installation. Older pauses
  bind installations on first live load.

The [checkpoint](live/src/manual/save.rs) derives required reader features
from pending break instructions, guarded exposures and boosts that still
have both an original lifetime and a turn extension. A reader that would
drop those terms must decline the position. These requirements expire
with the state they protect. Old saves without a copied instruction or
the underlying lifetime of a turn boost keep their old interpretation.

## Authorizing live moves

The [decision point](rules/src/turns/decision.rs) binds each refinement to
the selected action. The program review derives the incoming installation
from that action. A caller can suggest only a current, eligible replacement
handle. Requesting review with no suggestion still requires a reviewable
action. The [live adapter](live/src/manual.rs) and the direct rules API
share that check. A kept pass belongs to a legal Continue. Both refinements
commit with the action on a single candidate position. Rejection leaves
the original offers, balances and preferences intact.

[Decision scope and offer terms](rules/src/terms/offer.rs) separate the
current question from each action's source, mode, targets, effects and costs.
`matches/board/keys.rs` binds the scope to the match, branch, head and seat,
then authenticates each offer independently. Reordering buttons leaves the key
usable. Authorization requires exactly one matching tag. `matches/plan.rs`
checks all submitted keys and validates the requested group or payment.

A [choice](server/src/native/matches/plan.rs) carries the seat, generation,
selected action and arguments, and a fingerprint of the decision and offer
terms. A lesson cue, a bot recommendation or a signed key can identify a
row in the current menu. Bind it immediately. Opening a new menu under a
different timing policy need not advance the generation. Match the action
uniquely and recheck the terms after configuration, before touching any
resource or prepared answer. The [execution terms](rules/src/terms/offer.rs)
pair the offer with the consent it uses. A new debit can require manual
funding. An install can consume a one-time review or require a stop even
when the program fits. A No can cover one reaction or the rest of this
break. Changing a payment preference leaves a free End Turn and an
already committed funding split usable. The same selection supplies
the lesson, policy memory, timeline command and replay.
The database transaction still owns the match, branch and head.

The rules own the [window policy](rules/src/priority/automation.rs).
The live menu refreshes on a policy change from the same state used on
reconnect, without advancing priority. A previously opened movement
window retains its pinned mode. A consumed hold keeps its opening stop.

[Shortcut steps](server/src/native/matches/plan/shortcuts.rs) separate the
first accepted move from any later intent. Live play saves each ordinary
step. The editor and scripted opponents use the same cursor and timing.
A run destination, host, grip payment or Archives answer can follow only
after settlement, against the resulting decision. If an interrupt gets
there first, keep the completed steps and return control to the player.

The [Archives offer](rules/src/run/archives.rs) binds each installed
tool, its price, timing and remaining allowance. One remaining use is
implicit. The [server](server/src/native/matches/plan/archives.rs)
reserves the submitted uses in order before starting. Each successful
ordinary step spends its own allowance. Compare the next live offer to
the expected remainder as a set, independent of tool display order.
An older single-use quote authorizes at most one assignment per tool.
If an installation changes or a decision intervenes, stop the shortcut.
Keep the choices already resolved.

A faceup agenda's preview uses the same [steal reactions](rules/src/corp_extra.rs)
as ordinary play. A possible public reaction can require a pause.
The preview cannot reveal an unrezzed card or commit a reaction.
Recheck the actual event after the agenda moves.

`matches/timing/approach.rs` hashes the offers a pass would forgo. Passing
never consents to a debit. A queued click, preparation or between-click
response instead binds the selected action's execution terms before the
wait. Changing a relevant preference withdraws the click or turns the
activation into a stop for the owner. Reverting that setting cannot
revive the withdrawn action. The opponent can still pass. Recheck the
terms on return even after loading a saved position. A deferred action
from an older writer that lacks required consent expires in the same
way. The ordinary signed menu and prior recorded moves are unchanged.

[Boost terms](rules/src/terms/encounter.rs) use the installed recipient
for strength and duration. The granting copy identifies the text. A pump
that expires immediately stays legal as a manual action. Smart can pass it
and a prepared action must still be eligible when its window arrives.
The priority decision and the presentation of a secondary control are
separate projections of the terms. Old puzzle lines retain their explicit
passes under [recorded timing](../PUZZLES.md).

### Which orders matter

Permuting a menu must preserve the choices, automatic decision, payments
and resulting position. An offset can locate an offer in one immutable
menu. Resolve it to an action before comparing requests or carrying a
choice into another decision.

| Decision | Identity and owner | Reordering check |
| --- | --- | --- |
| Direct, prepared, queued or early response | The acting seat authorizes one offer. A future action must still match when its own window opens. | Changing the cost, effect, seat or parent invalidates the shortcut. Sorting buttons leaves it usable. |
| Repeated board action | [Repeat terms](rules/src/terms/repeat.rs) compare the same activation, installation, price, consent and timing on a single branch. Only the acting menu gets an opaque comparison value. | Require a unique match on each side of a one-move receipt, an undoable result and a new signed key. A new caption or smaller supply can leave the choice intact. A new encounter with the same ice stops the repeat. |
| Ordered triggers and Collect | The rules bind each pending instruction. The seat sees a source and, for repeated instructions, a relative part among visible siblings. The server accepts ordered actions. | A repeated source needs distinct parts. Collect follows the payout subsequence of the reviewed order. Each binding is rechecked after an interruption. |
| Smart and Archives | The pending group or breach supplies the order of equivalent choices. The requested tool takes priority among live quoted tools. | Moving a joint decline to the top cannot replace a single reaction. An unresolved choice still stops play. |
| Lesson and puzzle | Match the action, copy, targets and terms. Guided identical hand copies use the first eligible hand slot. | Reverse the menu. Ambiguity between different activations must remain unresolved. |
| Live draft | The [client](../liveMove.ts) binds the seat, branch, revision and input mode to the effective signed menu, ordered row handles and any available grip payment cards. | Resolve open dialogs by key on the current projection. Reordering keeps the draft. Changing the decision clears it, including on a prepared action or an off-turn response. |

Printed ability numbers, row order, positions in a deck or server and
explicit player order carry meaning. Moving the top card of R&D changes
an access. Moving its button does not. Even a singleton needs a rule or
a player policy authorizing automatic selection.

[Mode declarations](cards/src/modes.rs) separate the reward from its
display position. A threshold names the automatic reward. A power
cycle names its progression. A player who already selected one reward
retains that key through an interruption. The [permutation checks](cards/src/modes/permutations.rs)
exercise the declarations in every display order, including the
remaining rewards and both sides of an automatic threshold.

One offer takes at most one selection. In a [MovePlan](../types.ts) the
field itself identifies the selection. For example, `{}` supplies no
installation choice and `{ trashInstalled: [] }` explicitly chooses
to trash nothing. A grip payment with break targets is one instruction,
so the cards and rows travel together. Combining it with a separate
`breakPlan` would give two answers to the same question.

The [browser](../liveMove.ts) and [command decoder](command/src/board_move.rs)
share the [qualifier table](../data/moveQualifiers.json). A live move puts
the qualifier before the signed offer key, except for the unprefixed
installation selection. The puzzle editor sends the original key and a
detached selection. Both paths bind break targets to the row handles on
the displayed ice. Only the portable script and the local draft use row
positions. Reject conflicting selections before acting on any of them.

A group signs a proposed sequence of physical copies. Fold the prefix
through the ordinary selection rules before committing the last pick
or the explicit stop. [Validation](rules/src/turns.rs) uses the same
candidate for scripts and live moves. Rejecting a bad middle choice
leaves the original position and the script entry intact. Do not stage
an effect that moves a card or gives another player a decision after
each pick.

### The meaning of a selection

[End-turn discards](rules/src/turns.rs) use the same discard step for the
offer and the move. Only a step that needs a selection can ask the player
to mark cards. Wait for action-phase-end effects before quoting the count.
At a maximum hand size of zero the Runner discards the entire grip. Below
zero the Runner flatlines as the step begins, with the grip intact. A
skipped discard step does neither.

[Selected prices](rules/src/terms/offer.rs) cover the amounts the player
authorizes in this decision. Zero credits and one click are real values.
A run event can still lead to a separate server choice and then a toll.
Only accepting the toll commits its price. A copied ability identifies
both the card in play and the printing that supplies the instruction.
Neither a unique button nor a matching price establishes that identity.

[Runner install quotes](rules/src/runner/install.rs) distinguish a
proposal from a charge. A host, a discount, a review of installed
programs or the choice of X can still change a proposal. The signed
offer retains the estimate, including one Smart may accept immediately.
Only a fixed charge belongs in the selected price and the replay move.
A search or replacement can delay collection after that price is fixed.
An explicit zero is a fixed price too. Historical imports still check
the amount they quoted at the original step.

[Portable steps](server/src/native/matches/puzzles/solution/menu.rs)
can carry these exact terms. A previously omitted amount in an older
script remains unspecified. When demonstrating a solution, derive the
move from the actual selected action, with the same disclosure as a live
replay. Keep authoring selectors out of the viewer's move. Deploy support
for reading a selector to all replicas before recording it in new lines.

[RowChoice](rules/src/run/encounter/offer.rs) resolves the operation, the
ice and a row in the current layout. The signed binding includes the row
origin and instance. The seat, portable script and replay can describe the
operation without seeing those private identifiers. Choosing which row
fires second cannot guarantee that it fires. Check the resolution events
to learn which rows actually ran.

[AccessDecision](rules/src/run/breach/decision.rs) resolves the command
against the accessed card. Stealing uses the agenda quote, hosting and
removing use the source's ability payment, and trashing has a specific
method plus any additional random return from grip. Paying a grip cost
when trash is blocked is its own decision. Record the quote in the move.
Use the payment receipt to see what the player spent and from which
accounts. Leave the target in the original access while payment suspends.

### Access outcomes and forecasts

A steal needs both permission and a way to pay. A waiver removes the
price while leaving a run restriction in force. The rules quote records
which requirements fail, including mandatory prevention of net damage.
The Runner's hint, prior access and private refusal message use that
decision. Declining an affordable cost is a different outcome.

[Prior access](rules/src/run/breach/prior.rs) belongs to one slot of one
breach. Keep the accepted charge with that slot through payment reactions.
Record a trash, host or removal only when it happens. The installation
that accepted a hosted card matters even if another copy has the same
title. An older save can identify an access without recording the price.
Leave that gap intact. The command history cannot prove what settled.

The [Runner forecast](ai/src/runner/prize.rs) keeps entry separate from
the additional cost of stealing. A route budget includes both. A decision
inside the access has already paid entry. A per-turn allowance follows the
line through later runs, with the identity deciding which steals count.
A forecast can use visible facts and hypotheses. Only the rules decide
what the player may do to the actual card.

### Answering an instruction

The [current decision](rules/src/terms/answer.rs) interprets the command.
An agreement to use Nyashia spends one power counter. Pretty Mary da Silva
can give an extra access for free. Medium's virus count limits the answer
and remains intact. An amount of zero is a choice. A decline for this card,
encounter, window, batch of trashes or breach has a distinct scope.
Use the same terms to build and accept the access menu, project it for the
acting seat and describe it in replay. A button label is only an explanation.
An ordered gain and draw is a sequence even though its command holds a bool.

The permitted command encoding is a rule of the access offer. Adding a
caption or changing its translation cannot change the signed choice.
Preview eligibility belongs to the trigger and the current window. A
printed mode owns its ID even when the credit or damage amount in the
explanation changes. Decline scopes survive in the actor's observation
and portable steps.

The selected [branch](cards/src/behavior.rs) declares its price, payment
purpose and executable consequence once. A pass has no effect of its own.
The branch can apply [synchronous operations](cards/src/behavior/immediate.rs)
and enqueue a sequence below payment reactions. For example, Algernon
marks its use immediately. The click and delayed instruction still belong
to the queue. Neurostasis binds the number of cards it can shuffle before
paying. The later choice of eligible cards remains open. A check that
depends on an actual result, such as gaining a click or successfully
deferring a card, still runs when that result exists.

Live offers and [v2 funding commitments](rules/src/terms/offer/payment.rs)
use the selected branch's contract. A change to the other answer cannot
change it. A v1 funding proof continues to check the original price and
payment purpose. Check only the recorded version, even when a v2 proof
fails. Publish the readers before writing new proofs or selectors.

## Portable puzzles

An exact activation uses the [same contract](rules/src/terms/offer.rs)
as a live offer and its funding proof. The [printed ability](cards/src/ability.rs)
defines what it captures before payment. Prāna Condenser costs the same
two clicks at one and two power, but those activations deal different
damage. The [portable selector](server/src/native/matches/puzzles/solution/menu/identity.rs)
keeps that distinction, translating a lending copy and its host to
locations visible to the author. It treats a full break as the underlying
activation with the same rows. A Runner install selector distinguishes a
proposal from a charge even when both amounts are equal.

An exact card answer binds the same branch as live play. Replace physical
subjects with the author's visible print and slot, and reject a recording
if a required subject cannot be identified. Mindscaping at four tags and
at three tags offers the same capped damage. One tag changes that answer
but leaves its alternative alone. An authored command without a variant
asks for the current answer. Older selectors still check the instruction
and price they originally recorded. Keep these selectors off replay.

Paying a click to bypass commits a price. Losing all remaining clicks
after preventing core damage is a consequence. Both can reduce the same
balance. Neither a balance difference nor the displayed button text
identifies which happened. The rules' [answer terms](rules/src/terms/answer.rs)
distinguish the two. The puzzle reader checks the saved amounts and
the branch together, including the quantity lost. Deploy support for
both price encodings before changing what the recorder writes so a
rollback can still read solutions made during the rollout.

A trace can offer a choice between losing clicks and another penalty.
Tempus and Troll require enough clicks to resolve that alternative.
A loss can trigger a refund. It does not count toward the first spend.
The legacy Tempus signature and Troll encounter command still use their
original encodings. Reconstruct the exact printed alternative from
the [answer](rules/src/terms/offer.rs) or the [trace](cards/src/trace.rs).
The spelling of the command cannot decide which debit to apply.

An [instruction](rules/src/terms/offer.rs) has one set of operands.
Live offers bind the actual copies. A [portable solution](server/src/native/matches/puzzles/solution/menu/identity.rs)
uses the acting seat's visible locations for those operands, including
the bypass target of a follow-up run and the copy that determines a
trade's value. A missing location prevents recording. Passing on a run
does not select a bypass target. Keep a fixed zero distinct from an
amount the player will choose later. Deploy readers of the new selector
before enabling writers. Earlier solutions are checked against only the
facts their edition recorded.

New exact encounter selections bind the visible ice and supplier slots,
row template, occurrence, replacement, operation and, for breaks, the
activation and what it spends. Recheck the variant before acting. Losing
a grant can put a different instruction at the same number. Portable
scripts can distinguish only public facts, while live offers also bind
private instance identity. Authored positional scripts still mean that
position. Earlier explicit variants retain their original interpretation.
Publish the updated verifier before distributing a newly recorded exact
solution to an older server.

Selecting all eligible rows with the same ability at the same price and
using the full shortcut are one solution. Compare the activation in the
rules' full-break terms. Another ability on the same breaker can have
identical costs and different follow-up text. Preserve the selected
activation in that case. [Portable identity](server/src/native/matches/puzzles/solution/menu/identity.rs)
uses the actor's typed alternatives, visible sources and payment. A search
may distinguish identical prints by a disclosed copy number. Only an
explicitly revealed position may refer to deck order. A match key authorizes
a live request and never supplies a new portable selector. Isolate the old
signed variant and pick ranking in [readback](server/src/native/matches/puzzles/solution/menu/history.rs).
Never guess between indistinguishable offers.

In `matches/puzzles/solution/`, `author.rs` reconstructs the supplied position
and script prefix. Its keys detect stale editor requests. The author may see
the supplied deck order. The editor and solver use `menu.rs` and
`menu/record.rs` to match portable steps against the acting observation and
current engine terms. `bundle.rs`, `bundle/archives.rs` and `payment.rs` resolve
submitted handles and allocations there. The old button decoder in
`author/encode.rs` is compiled only for tests.

For a split draw the source alone cannot identify the chosen instruction.
Bind the [draw subject](rules/src/triggers/instruction.rs) visible to the
actor and distinguish repeated prints by occurrence among matching draws.
The selector includes their multiplicity. Reordering different draws
keeps the selection. Losing the print or changing that multiplicity makes
it stale. The same check applies to every child of a grouped order.
The digest is a selector in the authorized script, never a disclosure
mechanism. Omit it from replay. Older rank-only steps cannot prove which
print they meant after a deck edit.

Portable scripts can address slots, ranked picks and subroutine positions in
the reconstructed puzzle. These selectors carry no persistent physical copy
identity across edits. Revalidate a changed position, especially if two
copies of the same print can trade places. The [slot grammar](rules/src/puzzle/address.rs)
does both lookup and recording. An opening has full setup locations. The
acting seat has only its own addressable rows. Count installed children
then held children under their immediate parent, including identities.
A hidden back occupies its slot without supplying a print. A held program
can have a location without being installed. Conditions remain in their
owners’ holding rows. Applying an operation to its host cannot renumber
a Runner’s event. Anonymous server targets in
approach and selection commands use the direct ice or root address split
into three fields. A child cannot be represented as its parent's slot.

Separate the [instruction](rules/src/puzzle/question.rs) from its answers.
The v2 question uses the current owner and step together with the turn,
window, focus and occurrence. Declines, targets, prices and the number of
affordable alternatives belong to the answers. If Archer can now rez by
trashing a card too, the question stays the same. The chosen forfeit
must still be available on its own terms. Use only the saved edition
when matching older scripts. One decision may reach several editions
in different branches. Record one visit, count each matching address
separately and test each branch’s own answer and conditions. An ineligible
branch cannot suppress a valid fallback in another edition. New recordings
use v2 and can name held copies. Keep a reader for all editions and
held locations on every rollback target.
For scripts referencing a prompt template, `matches/puzzles/solution/legacy.rs` reads the
actor's `promptMessage.key` to locate that question. That adapter also inserts
an implicit install omitted by older scripts. The answer must still resolve
against the current menu.

## Historical display

Ordinary replay folds authenticated parent deltas. `matches/timeline/storage.rs`
retains the chosen command, actor, committed pass masking, activity and
branch-local seek data. Playback reads the recorded states without applying
the commands. Resume builds current offers and checks pending payment consent.
Puzzle demonstrations execute a script against today's rules.

[Printed operations](cards/src/selection/purpose.rs) define the typed
vocabulary and stable keys for choices, costs, amounts and targets. Resolve
the operation before projecting it. For example, an unrezzed card returned
to HQ and a rezzed card selected for derez can both have a neutral button.
The AI reads the actual operation. Controls and portable selectors share
the board marker, and replay uses the verbs its decoder supports. Smart
timing takes compulsory trash consent from the declared destination.

The [purpose of a card choice](rules/src/terms/pick.rs) belongs to the
instruction and the chosen card at the point of decision. For example, an
agenda forfeited to rez ice and a substitute trashed to pay the same cost
can appear in one neutral menu. A single selection and a complete group
use the same terms. Live controls can supply a shorter verb. The AI can
add policy information such as a search position or an installation
quote within the acting seat's visibility.

An [ordered instruction](view/src/view/order.rs) names an occurrence
within that choice. Two effects from one card can have different
instructions. The player chooses their order before either resolves.
Record the stable description visible to that player. Keep any preview
of what resolving it immediately would do on the live offer. A prior
effect in the sequence can change the answer.

[The actor’s offer classifier](rules/src/observation/offers.rs) identifies
the recorded command on its parent position. A missing label or a misleading
button role cannot turn a private choice into a public move. The actor's
caption and group details in `matches/playback/` still use the parent seat
display.
`matches/perspective.rs` combines seat projections with audience-specific
rules. These displays can change with the renderer. The recorded journal
and historical visibility supply event attribution, and undo checks the
typed command and disclosure boundary. [Legacy archive projection](archive/src/project.rs)
reads the older recording's board and audience data.

## Regression checks

The [decision consistency check](server/src/native/matches/timeline/consistency.rs)
runs at signed reference positions and across the native board export.
Inspect every single action, including siblings the test never selects.
Reauthorize the displayed key, reject the other seat, project the actor's
observation and materialize the saved command. Compare common operands
at that parent. Group plans and later receipts still require independent
execution checks. A shared wrong answer can pass a consistency check.

- The [recovery branches](live/tests/recovery/branches.rs) exercise
  recorded and unrecorded decisions under manual and Smart policies.
  Compare the menu, signed terms, run, material and both seats after
  ordinary and grouped picks. The completed subroutine log belongs to
  the journal. Check it with the full recorded activity and saved state
  on reopen. Keep independent expected charges, target and parent
  assertions even when all paths agree.
- [checkEngineDeps.mjs](checkEngineDeps.mjs) rejects runtime `serde_json`
  paths through the rules crate in standalone and server dependency graphs.
  Server wire adapters remain outside that check.
- [Timing differentials](rules/src/priority/differential.rs) compare both
  seats' toggles and paired games. [Observation tests](rules/src/observation/tests.rs)
  check hidden ice, accesses and private costs.
- `matches/board/keys/tests.rs` covers reordered, repriced, duplicate,
  wrong-seat and forked offers. `matches/timing/menus.rs` checks shortcuts
  and consent across restore.
- `matches/puzzles/solution/author/tests/typed.rs` changes the client display
  for discard, payment and Archives recordings. The test in
  `matches/puzzles/moments.rs` isolates the legacy key fallback.
- `matches/transcript/tests/transactions/history/recording/playback/roundtrip.rs`
  exercises four perspectives, parent deltas, forks and corruption against
  PostgreSQL. `matches/playback/detail/tests.rs` checks private HQ references
  and reordered payment parts.
