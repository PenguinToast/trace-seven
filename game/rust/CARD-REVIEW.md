# Reviewing card behavior in the Rust engine

Start at the printed instruction. Follow both accepting and declining it
through any nested decision, save, restore, payment and final event. Check
the actual mutation and what each seat, the AI, a saved command and a
spectator can observe. A search for card names in the engine misses most
ownership problems.

A useful test is to change the reward or add another instruction ahead
of the effect. If this also requires editing a legality match, an AI
price formula and a view switch, the definition has too little authority.
One caller is a useful review signal. A genuine operation like capturing
a subroutine before its source leaves play can have a single caller.

## Shared behavior checked against recordings

| Decision | What the definition controls | What the shared implementation protects |
| --- | --- | --- |
| [Forfeit](cards/src/forfeit.rs) | Who chooses, consent, count and consequences of full, partial or declined payment. Frame Job grants bad publicity on payment. Liberated Chela offers a counterpayment. | [Selection](rules/src/effects/forfeit.rs) validates distinct eligible copies, binds the group size and follow-up to the offer, and lets the departure reactions finish first. [Score eligibility](rules/src/corp/scoring.rs) honors exceptions such as Word on the Street. Sacrifice and Success still need the value of a card before removal and can accept a substitute. |
| [Prevention](cards/src/prevention.rs) | Cost, maximum, remaining-counter condition and the instructions that follow the amount chosen. | The [same plan](rules/src/prevention.rs) supplies the prompt, signed terms and actual debit. A last counter and an ordinary counter can have different consequences. Reopening a choice must not replay a hardware reaction. |
| [Threat purchases](cards/src/orders/threat.rs) | Threshold, price and optional second effect for the four Liberation operations. | The player, [policy](ai/src/corp/payments.rs), order resolver and receipts share the offer. The decision is made after reactions to the first effect. |
| [Ice](cards/src/ice.rs) | The ordered instructions for gaining credits, trashing the firing card, ending the run, access limits, advancement and payment. | [Resolution](rules/src/effects.rs) waits at subroutine and prevention prompts. A copied instruction retains its cause. A delayed self-trash checks the original installation. An instruction captured before a trash waits for the trash reactions. |
| [Countdown](cards/src/reboot/resource.rs) | The consequence of removing the final counter. The card captures the selected server before trashing itself. | The countdown, empty-counter trigger and resumable queue also handle a prevented trash. The reminder and restored run use the same destination. Rachel Beckman and Zona Sul Shipping use a common tagged trigger. |
| [Search, install and play](rules/src/runner/install.rs) | Origin, allowed targets, discounts and additional costs. | The quote distinguishes costs due now from funding after a search or replacement. [Granted plays](rules/src/runner/discount.rs) retain the physical selection, variable amount and paid costs. Inspecting the top cards does not shuffle the stack. |
| [Income](cards/src/effect.rs) | Whether a gain and draw or bad publicity form a single instruction. | Credit reactions wait through that instruction, even across prevention. An independent subsequent instruction still allows an intervening reaction. The original credit event remains the cause of a bonus draw. |
| [Breach replacement order](rules/src/triggers/instruction.rs) | Which alternatives can replace the breach. | Live ordering and recorded choices use the same copy identities and scheduler. Declining one option leaves the next pending. Accepting one ends the group. Ordering a private source must not disclose it. |
| [Bypass](cards/src/ice.rs) | Eligibility, maximum strength, power cost and when to remove the source. | The [shared planner](ai/src/runner/planning/bypass.rs) spends each visible copy in encounter order for either pilot. Live payment, signed terms and the prompt use the same terms. A one-counter source cannot also pay by removal after it leaves play. |
| [Activation targets](cards/src/ability.rs) | Whether the ability needs an eligible install, a particular window, a new destination or another target before activation. | [Eligibility](rules/src/eligibility.rs) and [unavailable hints](server/src/native/matches/hints/abilities.rs) check the same requirement. An extra instruction at the front of an ability cannot silently change its legality. |
| [Program replacement](rules/src/state.rs) | The targets and terms of the install. | Selected cards leave as a group. Only then do remaining hosted cards follow their hosts. Each automatic departure links to its own host movement, even if the player selected both a host and its attachment in reverse order. |

### Timing and availability

A [mandatory free target](rules/src/runner.rs) may be automatic only
after any earlier choice or payment has been accepted. The Maglectric
case has an explicit self-trash choice followed by a free derez.
Reviewing the cost and picking the target are distinct decisions. Keep
a paid target explicit. The [differential tests](rules/src/priority/differential/turns.rs)
compare multiple targets, a single target, a decline and Manual timing.
The [Q-Loop definition](cards/src/ashes/hardware.rs) checks the stack
when the effect resolves as well as when deciding to offer a preview.
That condition applies to both timing modes.

### Comparing bot choices

Use the same [seat filter](ai/comparison.mjs) as a live bot before
comparing the TypeScript and Rust decisions. Hidden hand order and
short-lived access handles must have the same meaning for both policies.
The comparison still checks each action, its targets and the observed
memory. Separately, [HQ loss estimates](ai/src/corp/loss.rs) use the same
retention value for sabotage and discarding. An extra copy has less
strategic value. This can favor throwing away a duplicate while keeping
a unique piece of ice or retaining income over a lower-value operation.

## Follow-up review

The [recording audit](REPLAY-AUDIT.md) separates differences seen in play
from issues found by tracing the same mechanisms in other cards. These
checks cover both. Start each regression at the initial offer so a stale
quote, a mistaken automatic choice or a repeated cost fails the test.

### Costs and decisions

* [Granted plays](rules/src/runner/discount.rs) collect a grip sacrifice
  before asking for X. The reduction stays with the physical event through
  payment. Count the incoming copy against available grip only when it
  actually comes from there. The [payment tests](rules/src/pay/tests/recovery.rs)
  exercise the heap, refusal, an interrupted draw and both sizes of discount.
  Strike Fund and Steelskin Scarring each declare a single optional reward
  used for affordability, policy and resolution. A possible reward cannot
  be credited before the Runner accepts.
* The [breach quote](cards/src/selection/breach.rs) binds the chosen amount,
  price and follow-up for Vamp, Wanton Destruction and both versions of Code
  Siphon. Signing, AI, display and [resolution](rules/src/run/replacement.rs)
  use that contract. A target or budget change must not retarget a paid effect.
* [Ice definitions](cards/src/ice.rs) specify whether trashing a target is a
  cost, the available alternatives, their order and the fallback. Exercise a
  disappearing target and a resumed payment in the [subroutine tests](rules/src/run/tests/subroutines.rs).
  [Follow-up runs](cards/src/run.rs) bind the route, success requirement,
  toll, bypass and carried credits. [Route tests](rules/src/run/tests/routes.rs)
  cover redirection and a toll that becomes unaffordable.
  For a [redirect back outside](rules/src/run/reroute.rs), test the last
  card in a remote as well as a protected server. Removing the remote
  skips the move and its log entry. Resolve the remaining instructions,
  including an explicit jack-out choice, before normal run cleanup.
  When an access interrupts a run, keep the attacked server and run
  credits on the original run. Use `Run::displayed_encounter` for the
  ice, its temporary abilities and the status of each subroutine. A
  forced encounter during that access has its own rows. Check that
  [resuming a trace](rules/src/run/tests/fired.rs) preserves signed
  choices and restores the suspended ice with its fired rows intact.
* [Runner decisions](rules/src/runner/source.rs) identify the physical
  source separately from the card in focus. The archive reader can check
  this identity even when an observer cannot see it. The [Smart policy](rules/src/priority/automation.rs)
  checks whether the card allows a forced target and which instructions
  are useful. Manual retains its choices. Test with one ice to swap but
  multiple replacements, a region with restricted destinations and an
  unavailable instruction among two usable ones.

### Continuations and attribution

* A [subroutine](rules/src/run/encounter.rs) already chosen to fire owns
  its instructions. Printed damage, credits and callbacks all resolve
  under the firing cause. Suppressing non-subroutine text cannot cancel
  a selected row or grant a separate printed permission. Test both
  sides of this distinction with Hush, Mausolus and Syailendra.
* [Run ownership](rules/src/run/owner.rs) allocates a turn, attack and
  window at entry. Resuming restores the caller’s address. Repeating a run on the
  same server cannot inherit unfinished work. A temporary firing outside
  a run grants no run-only prevention. A nested access during a run uses
  the active attack's credit pool for both the quote and the debit.
* The [Runner picker](view/src/view/pending/runner_choice.rs) uses
  the card's declared server menu to focus a target. Keeping a delayed
  effect alive after its source leaves play is independent of that menu.
* [Breach resolution](rules/src/run/breach.rs) waits for the effects of
  each payment before resuming the original run. A depleted credit bank
  can trash itself before Cupellation trashes its source or accesses an
  extra card. Check nested trash reactions and a run ending early for
  extra accesses and for Chastushka and Stargate replacements. A queued
  continuation cannot finish a different run.
* The [Runner definitions](cards/src/liberation/resource.rs) and shared
  countdown separate depletion from its consequence. Nga can open a
  sabotage choice after an interrupted payment. Esa uses the same decision
  after drawing. Refragmenter counts a successful movement of the accessed
  copy once even with two observers. Cartographer captures its repetition
  count and depletes after the last draw. Juli Moreira Lee still refunds
  the last eligible click.
* [Prevention](rules/src/prevention/interrupt.rs) retains the paired damage
  on the initiating tag window. No One Home can answer a simultaneous
  threat from Byte! or Snare! without an intervening tag consuming the
  wrong damage. Save the outer threat, resolve the inner one and restore
  before answering.
* A [score declaration](rules/src/corp/scoring.rs) captures the relevant
  install turn before paying extra costs. Word on the Street uses a
  card-owned before-score instruction and the common score-area operation.
  Test an immediate win and a resource installed during a cost. Divested
  Trust composes an optional forfeit with returning the stolen card and
  gaining credits. Bioroid Efficiency Research queues derez for the original
  host installation. A new installation of that same copy is distinct.
* Méliès U and Nuvem share a private top-of-R&D question. The definition
  chooses the face or recovery, the public event records the actual flip,
  and the top card remains private. Biased Reporting supplies its category
  and payout through a typed card-type decision, a protected batch and
  a count of the matching cards retained after resolution.

## What enforces the boundary

The card crate describes rules in terms of typed facts and operations.
The engine owns mutable state, private inventories and resumable work.
[Signed terms](rules/src/terms/offer.rs) can bind an outcome without
exposing its private inputs. The AI receives a seat observation. Engine
dependency checks exclude runtime JSON and offline replay controls.
Those boundaries alone cannot prevent a developer from adding a one-card
enum or a second formula. Review every consumer of a new variant, including
the decline path and restored state, and add a behavioral case that would
fail if the price, target, event cause or order drifted.
