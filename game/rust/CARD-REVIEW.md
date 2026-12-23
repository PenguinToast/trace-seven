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

## Remaining review findings

These findings come from following code paths. They are separate from
observed replay failures. The tests below describe how to check each risk
before changing its implementation.

### Potentially different results

1. **After a paid trash.** Check the last counter on Nga in
   [resource resolution](rules/src/runner/resource.rs), Cupellation's
   [extra accesses](rules/src/run/archives.rs), and the end of a replaced
   breach for Chastushka and Stargate. Trace a nested trash reaction that
   opens a prompt. Resume the queued reward or breach completion exactly
   once, after the prompt. Check the obsolete run as well as the live run.
2. **Identity disclosure.** Méliès U assigns a face directly in
   [orders](rules/src/corp_extra/orders.rs) while the common face-change
   operation journals the change. The [visibility code](rules/src/visibility.rs)
   also recognizes the recovery prompt. Test the public flip, private
   top card and both recovery answers separately before consolidating them.
3. **Simultaneous interrupts.** [Paired damage](rules/src/prevention/interrupt.rs)
   searches pending work for a net damage consequence. Scope that lookup
   to the threatening invocation. Test an intervening unrelated tag
   while No One Home can answer the outer threat. Splitting Byte! and
   Snare! into two independent actions would lose the simultaneous choice.

### Remaining composition work

- [Granted event payments](rules/src/runner/discount.rs) can leave a
  variable cost and a grip sacrifice pending. TypeScript offers the
  sacrifice first. Native play currently chooses the amount first. Check
  both orders for equivalent prices, including a restored decision and a
  decline, before changing prompt order.
- [Grip trash rewards](rules/src/runner/discount.rs) declare the benefit for
  discount eligibility separately from the optional payout. Give Strike
  Fund and Steelskin Scarring a single optional branch with typed terms.
  Test a payment that needs the reward, including declining that reward.
- [Runner effects](rules/src/runner.rs) still own Refragmenter's conditional
  bottoming, depletion and draw. A successful physical move can trigger
  the standard countdown. With two copies, the second must spend nothing
  after its target has moved. Use the same depletion mechanism for
  Cartographer and Juli Moreira Lee where their timing permits.
- [Score timing](rules/src/corp/scoring.rs) hardcodes Word on the Street's
  move to the Corp score area. A card-owned before-score instruction must
  capture whether the agenda was installed this turn before an additional
  payment can change that fact. Preserve the immediate win check.
- [Breach alternatives](rules/src/run/replacement.rs) repeat amount and
  payment formulas for Vamp and Wanton Destruction across execution,
  action terms, observation and UI. Quote the chosen amount once. Include
  the follow-up in the quote for either version of Code Siphon.
- [Ice alternatives](rules/src/run/targets.rs) and
  [follow-up runs](cards/src/run.rs) encode specific fallback damage and
  retry sequences. Declare the payment, fallback, destination and success
  condition on the card. Verify a lost target, a toll that becomes
  unaffordable and a redirected first run before replacing these paths.
- Biased Reporting's category and reward, Divested Trust's optional
  forfeiture and Bioroid Efficiency Research's host derez still have
  dedicated sequences under [Corp effects](rules/src/corp_extra.rs).
  Preserve the selected category and capture the original host across
  trash. Reuse selection, payment and post-batch callbacks.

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
