# Using cards during a run

[Following a run from both seats](RUN_AUDIT.md) covers timing, Smart stops, bluffing and information shown to the waiting player. This guide covers the actions available at a stop. See [the card review guide](rust/CARD-REVIEW.md) for the authoring and test checklist.

## Building the encounter panel

1. Find the exact ice with [`runIce`](decisionLabels.ts). A forced encounter can use ice at a different server, or a temporary public face during access. Never search by title or expose the private copy ID from HQ or R&D. [Puzzle recordings](puzzles/locations.ts) use an encounter slot for temporary ice.
2. Read the acting player’s offers. [`encounterOffers`](ui/table/encounterOffers.ts) merges the panel and Quick play commands. Keep distinct copies and modes, including ice and hosted abilities. When a full break replaces an activation, remove only the matching activation. Use `blockedEncounterOffers` for disabled actions and their reasons. Show only the information the engine sent to this seat.
3. Use `arrangeEncounter` to keep the same copy and mode mounted across price and funding changes. Send the latest signed command on activation. Reuse the [subroutine picker](ui/table/Subroutines.tsx) so broken and fired rows keep their original numbers. [Encounter tests](tests/ui/encounterOffers.test.ts) check two copies on one host and Revolver’s modes as its counters run out.

A shortcut can submit an existing legal action and the player’s selections. Leave bids, target choices, credit splits and later priority windows to their own prompts. Stop if a reaction changes the decision or makes the remaining plan invalid.

## Which cards take one tap?

The [native view](rust/view/src/view/abilities.rs) marks eligible actions with `quickAbility`. The [board](ui/table/cardIntent.ts) checks the complete legal menu for that copy, including secondary actions. A warning, competing mode, active break selection or guided move prevents a new ability shortcut. Turn off Quick play or inspect the card to review it first. At encounters, an eligible action in the panel names the copy and describes its cost and effect.

| Card | Quick play |
| --- | --- |
| Leech | Spend one virus to give the encountered ice −1 strength. Tap again for another −1. Each activation updates the remaining counters and break offers. |
| Coalescence | Spend one power to gain 2₡. Repeated activations are allowed. |
| Hyperbaric | Pay 2₡ to add one permanent power when that is its sole primary option and there is no other legal mode. Repeated activations stop when the menu changes. |
| Pelangi, Banner | Spend a virus and choose the ice subtype, or pay 2₡ to prevent the barrier from ending the run. |
| Madani, Vladisibirsk City Grid | Start the hosted install or move two advancement counters. Keep the target picker and any resulting payment. |
| Beatriz Friere Gonzalez, Matryoshka | Spend two clicks to run HQ and breach R&D, or one click to host a copy. Existing one-click actions on Conduit, Stargate, Baker, Red Team and Debbie “Downtown” Moreira keep their destination rules. |

A single available action can have a large downside. Self-modifying Code and Gachapon trash themselves. Arruaceiras Crew can give a tag or trash the ice. Light the Fire! deals core damage. Perfect Recall reveals information, and The Red Room ends the run. These actions still require an explicit choice. Identity, resolving event and hidden-zone abilities already offered as named commands keep those controls. A printed mode becoming temporarily unavailable does not authorize a different cost.

## Break all or choose rows

The [quote](engine/breakPlan.ts) includes any boost once and pays the break cost per activation. The same calculation supplies the card, encounter buttons and recorded move. The [engine](rust/rules/src/run/breakers.rs) treats early row selections as provisional until targets are announced. If a payment reaction invalidates the selection, keep the paid activation and ask for legal targets in the same encounter. After announcement, resolve only the surviving targets. A break never transfers to another encounter. The Runner can still boost or break manually.

| Payment | Behavior |
| --- | --- |
| Revolver | Buy +3 strength for 2₡ as needed, then spend one power per sentry subroutine. With one power and two live rows, select either row. Trashing Revolver stays a separate, labeled choice even when empty. |
| Botulus | Spend one virus per subroutine on the host ice. |
| Endurance, Audrey v2 | Pay two power or one virus per group of up to two rows. Three rows cost four power or two viruses. If Audrey needs strength, the [grip picker](ui/table/GripPayment.tsx) lets the Runner choose which cards to trash before spending viruses. |
| Propeller, Hantu | Spend only the power or virus counters needed to reach strength, then pay the ordinary credit price for the chosen rows. |
| Ordinary credit breakers and ice abilities | Keep existing per-activation prices, strength checks, printed-subroutine limits, click costs and reactions. |

Specialty costs stay explicit. Boomerang trashes itself. Poison Vial requires a prior break and trashes itself when empty. Slap Vandal has a limited use. Utae, Matryoshka and Lobisomem have additional costs tied to the chosen activation. Stealth, alternate and optional boosts on Afterimage, Penrose, Corsair, Odore, Euler and Pressure Spike remain available individually.

For a [grip payment](gripBreak.ts), recheck the breaker, the ice, every selected card and the original rows as the plan resolves. If a reaction interrupts the plan, preserve completed costs and let the player respond. The [server](rust/server/src/native/matches/plan/grip.rs) checks the remaining choices before each step.

[Selection and recovery tests](rust/rules/src/run/tests/programs/selective.rs) check exact payments, insufficient counters, selected rows, recorded prices and interruptions. [Card interaction tests](tests/ui/cardIntent.test.ts) check repeat use, manual review, competing modes and Revolver’s separate trash action.
