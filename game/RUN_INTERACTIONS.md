# Using cards during a run

December 8, 2026

[Following a run from both seats](RUN_AUDIT.md) covers timing, Smart stops, bluffing and information shown to the waiting player. This review covers what the acting player can do when the game stops. In particular, Quick play now lets the Runner use Leech directly at the encounter. Inspecting a card still opens its full menu.

## Scope

I checked the [registry](registry.ts) for all 613 catalog cards and 56 Heist system printings. The following counts include overlapping groups. They describe the rules reviewed in code, including abilities that are restricted to a turn action. They are not counts of games played.

| Entry point | Definitions | What controls the interaction |
| --- | ---: | --- |
| Activated abilities | 105 | The card supplies legal modes. The paid window and Quick play determine which can appear on the board. |
| Icebreakers | 39 | Strength, subtype, boost and break costs, eligible rows and limits determine the quote. |
| Ice with its own break ability | 8 | Týr, F2P, Ansel 1.0 and 2.0, Brân 1.0, Hákarl 1.0, Bumi 1.0 and N-Pot keep their own credit or click payments. |
| Hand and discard abilities | 6 and 1 | Slash and Burn Agriculture, Eminent Domain, Tree Line, Descent, Angelique Garza Correa, Tocsin and Petty Cash use their zone and timing rules. |
| Access abilities | 5 | Carnivore, Eye for an Eye, Cupellation, Gourmand and Lampades stay alongside the current access and its other choices. |

I also traced the shared controls for starting and redirecting runs, passing priority, rezzing, jacking out, firing subs, paying from multiple sources, ordering triggers, choosing targets, bidding, breaching and resolving access. These keep their own timing and prompts. A shortcut submits an existing legal action or a checked list of subroutine indices. It cannot choose a hidden card, answer a bid, pick a payment source or pass a later window.

## Which cards take one tap?

The engine marks eligible abilities on the [card definition](engine/api.ts). The [board](ui/table/cardIntent.ts) checks the complete legal menu for that copy, including secondary actions. A warning, competing mode, active break selection or guided move prevents a new ability shortcut. Turn off Quick play or inspect the card to review it first. At encounters, an eligible action in the panel names the copy and describes its cost and effect.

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

The [quote](engine/breakPlan.ts) includes any boost once and pays the break cost per activation. The same calculation supplies the card, encounter buttons and recorded move. The [engine](engine/breakers.ts) rechecks the original targets and legal activation after each interruption. The Runner can still boost or break manually.

| Payment | Behavior |
| --- | --- |
| Revolver | Buy +3 strength for 2₡ as needed, then spend one power per sentry subroutine. With one power and two live rows, select either row. Trashing Revolver stays a separate, labeled choice even when empty. |
| Botulus | Spend one virus per subroutine on the host ice. |
| Endurance, Audrey v2 | Pay two power or one virus per group of up to two rows. Three rows cost four power or two viruses. Audrey needs sufficient strength first. Trashing a card from the grip for strength stays manual. |
| Propeller, Hantu | Spend only the power or virus counters needed to reach strength, then pay the ordinary credit price for the chosen rows. |
| Ordinary credit breakers and ice abilities | Keep existing per-activation prices, strength checks, printed-subroutine limits, click costs and reactions. |

Specialty costs stay explicit. Boomerang trashes itself. Poison Vial requires a prior break and trashes itself when empty. Slap Vandal has a limited use. Utae, Matryoshka and Lobisomem have additional costs tied to the chosen activation. Stealth, alternate and optional boosts on Afterimage, Penrose, Corsair, Odore, Euler and Pressure Spike remain available individually.

[Selection and recovery tests](tests/engine/selectiveBreak.test.ts) check exact payments, insufficient counters, selected rows, recorded prices and interruptions. [Card interaction tests](tests/ui/cardIntent.test.ts) check repeat use, manual review, competing modes and Revolver’s separate trash action.
