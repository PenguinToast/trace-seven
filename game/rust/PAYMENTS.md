# Payment and continuation ownership

A choice authorizes a specific change to the game. The player may still
have to choose how to pay, and paying can start another decision. Start
with the earliest step that still needs to run. Restarting an install after
a discard would let the player spend a second card. Freezing the entire
position would let a program that left play pay for its replacement.

The card or rule that offers the choice owns its price and any right to
refuse. [Quote](rules/src/pay/quote.rs) separates the signed total from
the amount due now. Most charges are immediate. A move can defer collection,
and a copied break can have a separate fee. [Accounts](rules/src/pay/accounts.rs)
answer which credits qualify. A reason such as avoiding damage explains a
receipt without giving access to ability credits.

While allocating credits, [Pending](rules/src/pay.rs) owns the agreed
amount, sources, assigned prefix and one `Resume`. The payer can differ
from the player who gets priority back. A voluntary command waits intact.
A mandatory debit has already consumed its instruction. A detached install,
event or break fee carries just the work left for that step. Keeping these
cases separate excludes combinations like an event with a rez target.
Once spent, the queue owns any remaining effect. A receipt describes the
payment that occurred, even if the next effect becomes impossible.

### When a card pick commits an install

[ServerQuote](rules/src/terms/click.rs) starts from the incoming copy and
the destination supplied by the [instruction](rules/src/install_plan.rs)
or the player. It prices the reviewed row after the proposed removals and
applies any waiver. A split has no exact charge until the allocation.
The price selected before a waiver still identifies older moves. Funding
consent, replay and new puzzle recordings use the charge. An explicit zero
binds the free install. A card pick that still needs a server binds neither
a server nor a charge, even when only one destination is legal.

* A direct install can offer individual replacements or one reviewed set.
  Minelayer fixes the server and waives the position cost. Removing the
  last ice leaves Diwan's surcharge. An inward install ignores both.
* A same-server instruction owns the server from the moment of placement.
  [InstallSite](cards/src/orders.rs) names the incoming copy while an
  install still needs its destination, replacements or funding. At
  [placement](rules/src/resolution/stack/instructions.rs), bind the actual
  server before any reactions run. Fast Break and Director Haas' Pet
  Project retain that server across later picks. If Asa installs another
  asset over the first, the remote and remaining picks survive. Closing
  the remote ends that option. A later install elsewhere cannot inherit it.
* [Identity reactions](rules/src/corp/install.rs) capture the site when
  earned, even when ordered behind another reaction. Asa needs the same
  server. A Teia excludes the original remote while checking which other
  remote can be used now. A free rez instead belongs to the particular
  installation and expires when that installation leaves play.
* A [portable pick](server/src/native/matches/puzzles/solution/menu/portable_tests/fixed.rs)
  identifies a fixed destination and charge, or the fact that both remain
  open. Older unqualified picks remain readable. They cannot prove which
  charge a past recorder saw. A bundled replacement review also binds its
  resulting bill. A change to automatic funding invalidates an outstanding
  bill but leaves a review that removed the last charge valid.

The reader for bound sites must be live before writing them. Keep that
reader or a newer release for rollback. [Restoring](rules/src/state/legacy.rs)
an older dormant sequence can recover its site from a still-installed
copy. Preserve the original payload of an already open prompt so its
signed answer survives. If an older save had already lost both the copy
and the site, the missing destination cannot be reconstructed.

### Optional payments from a source

The [branch price](cards/src/behavior.rs) declares clicks, credits and
hosted power. [Resolution](rules/src/behavior.rs) checks all three against
the payer and the actual source, collects the cost together and then runs
the chosen consequences. The same terms drive eligibility and the acting
seat's observation. Almenara spends a credit and a counter to tag. AU Co.,
Cacophony, Amanuensis and Labyrinthine Servers spend counters to use their
optional effects. Declining leaves those counters in place. Phật Gioan Baotixita removes
up to two as part of an instruction and still deals damage at zero.
Compulsory decay and counter placement also remain instructions.

### When another effect plays a card

A [grant](rules/src/play/grant.rs) supplies the basic action. Its
remaining terms distinguish waiving the basic click, waiving additional
costs and waiving all costs. A Double can still cost one click. A waiver
of additional costs alone still charges the play price. A later X or a
choice of sacrifice can leave part of the charge open. Print the fixed
part once, sign the actual terms and use the same quote for execution.

The caller decides which copies can be chosen, whether the player may
pass, when to shuffle and where to return. Preserve the grant's cleanup
instruction even on a free play. [Outcome checks](rules/src/corp_extra/tests/grants.rs)
cover both seats, exact funds, refusal and a later sacrifice.

### Which costs can be refused

An instruction can be compulsory even when it has a regular price. An
[additional cost](rules/src/pay.rs) can be refused even at the exact
affordability threshold. First find the legal alternatives. If a required
way to comply remains, retain every legal way to comply. Otherwise the
player can decline by taking another action. A refusal never consumes the
first-run charge or spends the click reserved for that action.

* [Always Be Running](rules/src/runner.rs) counts the basic run action
  and playing a Run event. The event's play cost belongs to this choice.
  Its instructions may later offer a server and a separate payment.
* [Access](rules/src/run/breach.rs) distinguishes a mandatory paid trash,
  any legal trash method and a mandatory free trash of the first R&D
  access. An extra grip payment can still be declined. The agenda quote
  applies the same rule to stealing, subject to restrictions and waivers.

For the ruling and the distinction between a single obligation and a choice
of effects, see [Comprehensive Rules 1.16.10a and 9.12.3e](https://rules.nullsignal.games/).
The [scripted probes](rules/check.mjs) enumerate expected actions before
comparing submitted commands, so absent alternatives also fail the check.

### What a receipt proves

A price answers how much is owed. A funding choice answers which eligible
accounts will pay it. A receipt links what happened to a particular event.
For example, Principia costs four credits before its own discount. Keeping
one icebreaker after memory review reduces that to three. Paying one from
a recurring account and two from the pool spends three. The breaker never
provided a credit. Trashing it during review would instead make the price
four, even if the preview showed three.

A [hand quote](rules/src/play/hand.rs) describes one actual copy in the
current position. Check the cost and spendable balance together for each
legal placement. A discount at one server and funds restricted to another
cannot pay for the same install. If prices vary, omit the single price.
Only show a credit shortfall when every available placement falls short.

[Virus counters](rules/src/runner/virus.rs) live on their physical holders.
An effect can count or spend counters shared by another program. A board
payment or purge counts each holder once, including identities. Apply host
protection to each physical balance before changing any of them. Rewards
use the sum actually removed. At breach the game commits the initiating
program’s access bonus once. The same value drives both players’ reminders
even if an access spends a counter. Leaving play before the breach retires
that installation’s claim, including if the same card returns.

For a strength increase, reserve the counter before quoting later breaks.
When the player can pay from either card, park the activation until they
choose. The resulting boost points to the debit on the selected holder.
A saved prompt resumes at that choice without paying a second time.

[Runner prices](rules/src/runner/install/price.rs) count the programs that
will remain. At commitment the same calculation captures each source, the
chosen X where applicable, and the minimum still due for additional costs.
[PriceQuote](rules/src/terms/price.rs) checks the signed amounts before
clipping reductions. A one-credit tax and a one-credit discount can both
apply to a five-credit play. The receipt should show both adjustments
even though the debit is five. An unused allowance contributes nothing.

A forecast applies these same discounts, taxes and printed reductions to
the proposed purchase. Turn history survives trashing a program. Only the
surviving rig supplies ongoing modifiers. Keep additional fees outside the
floor on ordinary cost. Determine which accounts can pay **after** quoting
the purchase. [Recurring credits](rules/src/bonus.rs) use the same refill
rule in play and in forecasts. For example, Pheromones can count viruses
on Hivemind without taking counters from either card.

The issuer of an install grant and the source of a paid reduction can be
different cards. Capture the issuer when granting the install. A sacrifice
turns an outstanding [choice](rules/src/runner/discount.rs) into a paid
continuation with its own source and amount. An intervening trash reaction
or X choice cannot reassign that credit to a later installation. Keep an
older save's amount even when the original handle is unavailable.

A paid grip or virus cost follows the selected card through funding. A
decline earns no reduction. The saved aggregate still includes applied
allowances for readers that lack the source details. On reopening, take
each amount into account once. After debit, the install or play carries
the explanation through reactions until its event exists. A swap has no
bill. Rez alternatives and steal restrictions keep their own rule terms.

[Disclosure](server/src/native/matches/receipts.rs) runs for each viewer.
Name only sources visible to that viewer and combine undisclosed amounts.
A replay can localize these facts without consulting the current rig, a
matching caption or the last payment in the log.

### Who owns the next step

A [return boundary](rules/src/resolution.rs) marks the caller on the
[resolution stack](RESOLUTION.md) before a debit. A credit can start a reaction.
Trashing a card can leave its destination unresolved even when the stack
has the same depth. Once both have settled, continue with the paid value.
If either is outstanding, put that value in its family’s existing task
above the caller and below the reactions. A trace can resume with the
next bid, a psi game with the reveal, and an install with placement.
None needs the original command or a second debit.

For example, spending hosted credits on a bypass can trigger Shackleton.
Resolve the damage choice before bypassing, even in a simulation with
no activity journal. The bypass still needs its original ice and encounter.
The optional payment link identifies an actual recorded charge. Treating
that link as a condition for waiting skipped the reaction in simulations.
Use a [single cost declaration](RESOLUTION.md#declaring-a-cost) for a
multi-part payment. A Runner ability can capture a hosted
amount before sacrificing the source, and a steal can owe both clicks
and credits. Their queued effects have different rules for ordering.

### Which action can resume

An address identifies the action that must still exist. An activity entry
can explain it to a viewer. Simulations without recording and live play
must agree. The [run clock](rules/src/run/owner.rs) allocates a visit for
each attack and a window for an interruption such as a separate access.
The caller keeps its address while suspended. A bypass also needs its
encounter and ice. A second run on the same server cannot collect it.
Older saves predate this clock. Import their existing visit numbering
once, binding queued work to the enclosing stack frame. Preserve earlier
signed questions byte for byte. Never consult the journal to resume play.

An [installation](rules/src/runner/install/terms.rs) starts with either a
discount or a waiver. Even a discount of zero still charges the printed
cost. On selection bind the incoming copy, origin, sponsor and any answer
about virus counters. Park these terms and the return point with the
prerequisite while a sacrifice or replacement opens another decision.
Refusal ends the offer. After payment the incoming copy owns placement
and the facts needed by install reactions. For example, trashing a grip
card to install a heap program cannot make it a grip install.

An [installation ID](rules/src/installation.rs) names one lifetime of a
physical copy. A program can be trashed and installed from the heap on
the same turn without changing its public handle. Use the physical UID
to move a card and the installation ID to follow a particular program
through reactions. A [follow-up](rules/src/runner/install/follow.rs)
in selected or paid terms is still conditional on placement. Register
temporary obligations when the copy enters the rig and let charge and
attachment instructions wait for its reactions. Run-end trash belongs to
the initiating attack even inside a separate access. A saved instruction
already on the effect stack does not need to be scheduled a second time.
The original numeric target denotes the lifetime present at upgrade.
A pending follow-up or the first departure of a Runner card from play
sets the installation capability in the [checkpoint](live/src/manual/save.rs).
Roll back only to the installation reader (6c2b6ac5c) or a later release.
An earlier reader cannot preserve this work and will reject the save.

A [board ability](rules/src/runner/targets.rs) can ask for an early
selection to set X. Pay that X and any printed trash cost together.
After cost reactions, use the proposed installation only if it still
qualifies at that amount. If it left play, ask about the remaining
eligible copies. A fixed trash cost can precede the question entirely.
An old unpaid prompt still owes its cost. A newly saved paid prompt
cannot charge it again. For Bookmark, the paid instruction alone holds
the cards until the return to grip resolves.

The first release that reads these instructions also accepts the previous
flat priority and install fields. Keep that reader or a newer build as
the rollback target once a paid target, held return or suspended grant
has been written.

### Program moves and breaker purchases

Under [CR 9.5.7 and 8.8.2–4](https://rules.nullsignal.games/), a Deva
swap or Ika move can pause after the debit and before target announcement.
[PaidMove](rules/src/runner/movement.rs) releases the original picker,
then waits behind payment reactions. Apply a surviving intention once,
ask again if there are alternatives, or return to the caller when none
remain. A swap keeps the original host and slot, skips ordinary install
costs and trash choices, and still produces install reactions.

An increase in strength belongs to one installation and its duration.
[Paid boosts](rules/src/run/breakers/pumps.rs) capture both before paying
with credits, grip cards or virus counters. A loss of memory can force a
program out before the increase resolves. Reinstalling the same physical
copy cannot restore that increase. A granted pump follows the recipient. The [copied break fee](rules/src/run/breakers/fee.rs) needs
both installations until the final debit. A [batch](rules/src/run/batch.rs)
checks its original installation before each new purchase. Losing the
breaker cannot cancel a completed payment's break instruction. Older
numeric batches retain their copy identity, including a breaker already
reinstalled when the position was saved.

The first paid move, installation-bound batch or split copied break
sets the paid-moves capability. A reader that would discard its new
terms must reject the save. After enabling writes, use the reader
release built from `0e16cf5f1` or a later release for rollback.

### Choosing which card prevents a trash

[Protection](rules/src/runner/protect.rs) owns the original batch, its
return point and any payout. A source choice identifies one installation.
Selecting it spends nothing. Its target prompt owns the subsequent choice
of a card in the grip, a credit payment or a self-trash. Passing on this
prompt declines only that installation for this attempt. Passing on the
source list declines the entire remaining batch. An unprevented target
must still be the same installation when the batch finishes.

Smart uses the same [source groups](rules/src/interchangeable.rs) for
the picker, automatic source selection and joint declines. It advances
only the source choice when one group covers the menu. The target and
payment still need consent. The group shortcut binds the selected source
and the other installations it covers. It never changes the meaning of a
saved single pass. A successful payment resets the declines before the
next offer. Threatened sources and suspended outer batches can distinguish
copies, so they keep their individual choices.

Bit 12 of the [save](live/src/manual/save.rs) protects these references.
The reader also accepts earlier physical UIDs and preserves print-wide
declines already committed in older games. Release #403 (`1574c6507`)
is the earliest rollback that can resume new protection batches. It
writes the earlier encoding when starting a batch but preserves the
semantics of any existing source choice or installation-bound batch.
Once a player records a group decline, use release #407 (`cca0a7176`)
or later for rollback. That reader understands the signed group action
in match history even though it does not offer the shortcut itself.

### One activation with multiple costs

Lampades pays one power counter plus the required Stealth credits to trash
the accessed card. [The payment](rules/src/pay.rs) collects the chosen
allocation, debits both components and releases their observers together.
Net Mercur can now ask to draw or load. At that prompt the card is still
being accessed, both debits have happened, and only the trash is pending.

[Prevention](cards/src/prevention.rs) distinguishes two kinds of
consequence. Spending the last power counter empties the shield, so
the trash it triggers happens before the shield prevents damage.
Losing the rest of your credits to Sacrificial Clone follows the prevention
instruction. Its trash cost can earn reactions while you still have the
credits. Mandatory prevention with a separate offer to retain the card
still applies even if you decline to pay.

A click and a credit spent to steal Ikawah Project can each earn a Corp
reaction. Seidr Laboratories and Shackleton Grid belong to the same order
choice. Each instruction keeps its own cause even if the Corp puts the
other one first. If Seidr moves the accessed agenda out of Archives, the
Runner still paid, but the access ends without a steal. Choosing a different
card leaves the original steal in place.
If the access ends in the meantime, the paid task has no other target.
A saved `PowerTrashAccess` from before this change still owes its counter.
It shares the counter debit and resumes the trash without buying credits
again. New payments queue only `PaidAbilityTrash`.

An [interface payment](rules/src/run/interface.rs) can spend a bank’s last
credit and sacrifice that same card. A split must keep the installation or
the selected grip copies until the debit. A copied ability can also have
different legal credit sources for its printed fee and a surcharge. The
first allocation has already been paid when the second opens. Keep their
receipts distinct, collect all components and then resolve payment
reactions together. Spending a required stealth credit and then funding
the balance of that same price triggers outside spending only once.
A subsequent boost or break starts its own payment.

The interface-payments capability covers new splits. Once the writer
is enabled, the rollback minimum is release 380 (8535c474c).
Older saves waiting for a balance still resume at the stage they recorded,
including a grip cost that was already paid or a reaction that already ran.

### Trashing as a cost

[Comprehensive Rules](https://rules.nullsignal.games/) v26.03 §§1.16.1,
1.16.11, 1.19.4 and 9.6.5 separate three questions.

* Did this ability trigger? Laser Pointer checks the ice subtypes when
  the encounter begins. Fransofia Ward checks the Corp's 15 credits when
  resolving the instruction. A newly added subtype cannot create a past
  occurrence. A change after payment cannot revoke the cost.
* What was paid? [Trash movement](rules/src/state.rs) distinguishes the
  symbol in a paid ability's chosen trigger cost from other sacrifices.
  Both bypass optional trash prevention. A nested cost such as trashing
  a program for a bypass does not trigger Geist or Tech Trader. Ordinary
  installed-card trash reactions still depend on the card's former zone.
* What remains? [Simulchip](rules/src/runner/paid.rs) can cost two cards.
  Only the hardware pays the symbol. [Cupellation](rules/src/run/archives.rs)
  costs both a credit and the program. Collect the components before
  either opens a window. The active player resolves reactions first.
  Resolve the benefit once, after destination and observer choices finish.

Read earlier splits at their original stopping point. An existing
`PayTrade` or breach sacrifice still owes the second card. A new
`ResolveBypass` can have no linked credit or power receipt. Deploy the
reader before writing such a pause, and retain a compatible rollback.

## What remains due

The [steal cost](rules/src/run/breach/steal.rs) contains the charging
copies, printed components and taxes that still apply. The quote adds
permission, available funds and any shortfall. Funding, debit, projections
and receipts read the same components. A saved access that already paid
its taxes and credit fee can owe just the printed non-credit balance.
Recheck that balance, including the combined demand on the grip. Preserve
earlier payments if the remaining cost becomes impossible. No benefit or
voluntary refusal follows a failed payment.

[StealRequirement](cards/src/run.rs) states the printed balance. An effect
can prohibit net damage costs and still allow a chosen grip card to
be trashed. The installed-program cost shares its faceup program predicate
with a scoring ability, independent of that ability's optional choice.
The quote, planner, signed action and funding guard use the same rule.
The player commits to the kind and quantity before choosing which
surviving copies will pay. New puzzle selectors and private shortfall
receipts preserve that obligation, even if card text later changes.
The recorder reads the three older label-based selectors by their frozen
wire spelling. Only the view converts a current price to localized text.

Count components from the price before opening a picker. Shuffling two
installed cards for Degree Mill takes one selection process and moves
two copies. Reactions wait for both copies and the shuffle. A damage tax
and printed damage keep two distinct hits under one cost checkpoint.

A mandatory debit, a selected allocation and a paid continuation are
different steps. A copied interface can owe both an installed sacrifice
and credits, including the last credit on the card being sacrificed.
Collect both before the first observer. An older payment can instead owe
only that card, or only a power counter. A paid grip loss never becomes a
new sacrifice. Installation departure retires old outstanding sacrifices
and counters in place, including parked extra accesses and program trades.
A later installation cannot pay for them. An earlier save recording only
a physical ID cannot establish a departure and reinstall that both happened
before import. Keep the recorded identity and track departures from import.

## Inventory and completion checks

For each row, check the offer and the resulting game independently. Exercise
just below, at and above the price where a threshold applies. Try both
answers when a choice is optional. Compare uninterrupted play with a reload
at each decision, including the following reply. Check the balance of each
physical source, the number of effects, the next actor and the parent window.

| Family and owner | Commitment and live checks | Expected outcome |
| --- | --- | --- |
| [Runner installs and plays](rules/src/runner/discount.rs) | Keep the incoming copy, destination and any paid sacrifice. Recheck space, surviving accounts, pool locks and actual income. | A two-credit reduction on a one-credit card leaves a three-credit tax intact. Two credits gained by trashing a card can help pay that tax. Refusing that income cannot spend unearned credits. |
| [Search, storage and replacement](rules/src/runner/install.rs) | A held copy and its future host can differ. Reserve shared activation credits. Distinguish an allocated split waiting for replacement from an open funding question. | Never use the incoming card as its own sacrifice. A reviewed replacement cannot ask twice, charge a removed bank or repeat a trash. |
| [Corp destinations](cards/src/orders.rs) and [bills](rules/src/pay/corp.rs) | Bind the selected server and the grant. Keep allowances, mandatory fees and explicit waivers distinct. Recheck selected replacements and the banks protecting this server. | A split reserves the full install before applying the chosen allowance. A fixed advance costs one. A changed bill cannot debit even its first account. |
| [Rez](rules/src/corp/rez_price.rs) | Keep any agreed alternative and paid forfeit. Distinguish a discount, a credit waiver and ignoring all costs. | Declining an additional cost leaves the copy unrezzed and follows the reveal instruction. A prior zero-credit offer stays zero. |
| [Card choices](rules/src/behavior.rs), [targets](rules/src/runner/targets.rs) and prevention | The branch names its payer and reason. The chosen physical target must still qualify when payment starts. | A moved target cannot transfer its cost to a replacement. Paying the Corp's demand and using a Runner ability trigger different reactions. A refusal runs only its own branch. |
| [Trace, psi and wagers](rules/src/pay/tests/contests.rs) | A trace uses its eligible accounts. Psi remembers the Corp payment while the Runner allocates. A sealed wager has its own reveal step. | No premature reveal or duplicate Corp debit. Resume the instruction that started the contest. |
| [Access and Archives](rules/src/run/breach.rs) | The accessed agenda owns the steal quote. Separate restrictions, voluntary costs, applied taxes and printed instructions still in effect. Recheck tools and required targets. | A free legal steal is compulsory. A payable steal with a cost can be declined. Pay taxes once, keep a waived steal at zero and record the actual amount and audience. |
| [Run fees](rules/src/run/fees.rs) and [redirects](rules/src/run/reroute.rs) | Keep the chosen server and any independent exit cost. Resolve the live position when the player answers. | An unavailable destination cannot turn into another redirect or cancel an independent cost. Resume the interrupted row. |
| [Encounter purchases](rules/src/run/breakers.rs) and [batches](rules/src/run/batch.rs) | Bind the run, encounter, ice and activation cost, including X. Keep any requested rows as intent until announcement. | Finish the paid activation after reactions. Lost future rows stop unpaid purchases independently. Never buy a smaller group automatically or transfer the effect to a new encounter. |
| [Forced encounters and external rows](rules/src/run/forced.rs) | The last fired row owns the return at its encounter depth. A deeper encounter owns its own window. The outer action waits underneath both. | Return from a paid trace to the inner encounter, then restore the original rows and priority. Only passing the traversed ice advances the run. |
| [Trigger orders and nested choices](live/tests/recovery/branches.rs) | Keep the parent event, selected copies and order. Recheck each remaining instruction's applicability before resolving it. | A stale reply leaves state unchanged. A lost subject neither repeats a paid effect nor steals another parent's return. |

## Where shortcuts stop

A signature authorizes a request. The ordinary action determines when a
choice becomes binding. Under the [Comprehensive Rules](https://rules.nullsignal.games/)
v26.03 §§9.5.7, 9.6, 1.15 and 9.8.6, an ordinary paid break resolves
the cost checkpoint before the instruction announces targets. Suppose
the Runner asks to break A and C with one activation. If a payment
reaction removes A, ask for the legal targets at that point, breaking
the required number as far as possible. If an interrupt removes A
**after** announcement, break C alone. If C belongs to a later activation
and only C disappears during payment, finish A and stop before buying C.

Use the same [signed request path](server/src/native/matches/plan.rs)
and ordinary steps as individual replies. Compare the action, next
question, payment history and both seat views after saving and reopening.

| Input | Boundary and check |
| --- | --- |
| Row first, ability first, combined boost or full break | [Break plans](../engine/breakPlan.ts) select instances. [Manual play](live/src/manual.rs) submits the plan. Each boost or break pays separately. Validate grip copies, counters and any copied fee before their respective debits. A paid activation consumes only its current intent. `ConfirmBreak` retains announced rows. |
| Grouped picks and trigger order | [Draft picks](../ui/cards/pickDraft.ts) can batch only the [remaining simultaneous picks](rules/src/effects/picks.rs). Each prefix must leave the next copy legal in the ordinary menu. A second copy of the same title can become illegal even though both copies were initially offered. Storage and recurring trash that resolve one at a time require fresh choices. [Scheduled triggers](rules/src/triggers/schedule.rs) recheck the occurrence before continuing an order. |
| Pass, early answer, Smart and prepared action | [Prepared actions](server/src/native/matches/timing/preparation.rs) depend on the same private opportunity. A pass cannot answer a later question. [Start answers](rules/src/start.rs) enter the ordinary payment path only when both seats have passed. Smart remembers a permitted decline within its own plan and for the same seat, source and event. |
| Play at a destination or start a run | [Bound targets](rules/src/terms/target.rs) follow the same source into the immediate matching choice. Stop for funding, tolls or a different question. Live and scripted choices use the same follow-up. Bind Archives sequences to the run visit. A grip pump also needs its original encounter, breaker installation and ability, even on a second encounter with the same ice. |
| Install and replace | [Placement](rules/src/terms/click.rs) preserves the original signed selection. Show the executable charge, including a waiver, and leave an undecided split open. [Historical imports](live/src/manual/import/single.rs) recognize the original selection or the corrected charge. Check the final receipt against the actual spend. |
| Access, rez and steal | Check each [Archives step](server/src/native/matches/plan/archives.rs) against the current pile, question and balance. A [trash interrupt](rules/src/state/trash.rs) holds the movement and its parent. Award earned effects once when the trash succeeds, including a direct return to R&D. Keep a waiver distinct from an optional cost. A rez answer cannot skip an additional cost or disclose a hidden refusal. |
| Automatic and manual funding | Apply each requested source to the next ordinary decision. Reject a stale sequence atomically. A pending split keeps its owner across intervening effects. [Playback](server/src/native/matches/playback/detail.rs) uses the recorded outcome and the viewer's disclosure. |

## Persistence and disclosure

Derive the quote and current caller from the existing action and frames.
There is no second saved stack. Keep the [signed payment terms](rules/src/terms/offer/payment.rs)
and serialized variant names stable. An older full allocation for a copied
break still pays the agreed total once. A newer staged allocation can pay
only its exact first charge and then the outstanding fee.

Check old and new writers in both directions on equivalent positions.
Compare the ordered offer encodings and authenticated commitments as well
as the resulting positions. A corrected rule can change which actions exist.
Playback reads the recorded result without asking for new authorization.
The [native board check](../CHECKS.md#native-board-check) verifies both
seats, observers, linked receipts, cold watch and rendering. Keep the
audience captured at payment even if the card becomes public later.

The [receipt disclosure](server/src/native/matches/receipts/disclosure.rs)
for a viewer can hide the source, name a print, or identify one copy.
Only the last case can attach an activation to its handle. A public
caption can name a trashed card without disclosing a hand slot. A play
can pay for another card without granting the latter a link to the
original play. Project every part of a split debit under the same rule.
