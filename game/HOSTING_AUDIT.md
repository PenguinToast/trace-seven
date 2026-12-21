# Hosted cards and credit payments

[Hosted card controls](CONTROLS.md#hosted-cards) · [Hosting checks](CHECKS-archive.md#busy-turns-hosting-and-credit-sources--november-29-2026) · [Payment checks](CHECKS-268.md#runner-payments-quick-breaks-and-hosted-cards--december-10-2026) · [Turn-start triggers](REACTION_AUDIT.md)

On the rig and in a server root, a hosted card slides behind its host with its top edge exposed. During a Corp install, tap the highlighted host or drop the card on it to host that copy. The separate replacement control opens the review of cards to trash. On ice, the attachment folds into a round portrait. This socket stays on the exposed edge when ice overlaps. The active encounter gets extra clearance when raising the ice would cover a later attachment. Hover over the strip or portrait to open the fan. Clicking or tapping pins it without activating the host or running its server. Hidden attachments show their owner’s sleeve.

One strip or socket can represent several cards. A stack icon shows their count, including nested cards. Encountered ice takes precedence over other cards that can act. The inspector lists each card under its immediate host. When several copies can act, each has its own button. When only one can act, the shortcut names its copy. Empty virus counters stay visible next to the spent copy. A group arriving together gets one flight per host. Input can interrupt the animation.

Drag a program onto the highlighted ice, or a connection directly onto Hackerspace to use its displayed discount. Dropping on the rest of the rig preserves the usual choice. The server verifies the target and records the same install and choice as manual play. An intervening decision still stops the shortcut.

In a compact search for two different titles, the first card stays in its slot marked **Chosen** while you choose the second. This keeps another card from sliding under a second tap. Returning from **View board** shows only the remaining options. The first choice stays recorded.

A play or install from a host keeps the original card as its target even after it leaves the host. A choice, payment or reconnect during that action keeps the same copy. Actions from the discard pile follow the same rule.

During [Corp installation](engine/install.ts), capture the original zone before moving the card. Hosting clears the card’s marks. Set the origin flag after placement and before running install reactions. The [install location tests](tests/engine/installLocations.test.ts) cover installing Stoke the Embers from Archives on a host, restoring its pending decision and choosing whether to reveal it. Only the reveal discloses the installed agenda to the Runner.

## Credit sources

Use [the payment rules](engine/payments.ts) to determine eligibility and suggest sources. Name each account in the submission. The engine, playback and puzzle recorder use [orderedFundingPlan](engine/fundingPlan.ts) to validate the split in the saved payment order.

Eligibility comes first. Stealth costs can only use stealth, and a locked pool cannot contribute. For ordinary costs the suggested order is run credits, event credits, companion credits above the safe end-of-turn balance, recurring credits, other hosted credits and the pool. When the Runner has an ability with a Stealth cost in their starting deck or on the board, the suggestion saves Stealth during runs and nonrecurring Stealth outside runs. Otherwise Stealth sources use the ordinary priorities, with first-use bonuses still offered. Within stealth, expiring and recurring credits come first. The last credit on a card that trashes itself is a last resort.

The Runner gets a choice if paying entirely from the pool would avoid a ready, rezzed Corp reaction. If an ability could need Stealth, the Runner chooses whenever two legal splits spend different amounts of it. This includes programs that could enter play mid-run. Other prompts cover a missed first-use bonus, emptying a card, or spending from a Stealth card subject to an end-of-turn penalty. Forced payments remain automatic. The game never consults stack order or hidden Corp cards to decide whether to prompt. If spending from an installed card could cost the incoming card its bonus this turn, the Runner chooses how to pay. The suggested split still follows the ordinary priorities. **Timing → Choose credit sources → Always** and **Stop at all windows** both open the payment panel for every flexible payment.

Each eligible card has its own row. Editing the suggested split balances the payment using untouched sources first, favoring the pool. The oldest edits give way first if necessary. **Clear** zeros every editable amount. From there, each change affects just one source. Once the total is covered, lower one amount to make room for another. **Suggested** restores the original split and automatic adjustments. Clicking a highlighted card adds one credit and shows its row. At the maximum it just shows the row. The card’s credit counter keeps its actual balance until **Pay**. The server verifies each copy, its eligibility, the amounts and the total before spending. A payment saved partway through the old chooser keeps earlier assignments, including zeros.

Both seats see a receipt after settlement. The engine captures public paying cards before they move and masks private costs. Open **Match log** to see the total and each contribution when several balances paid together. Controls and readouts remain available with reduced motion. Old recordings may lack the payment details or the distinction between installed and uninstalled cards.

## Positions played

| Cards | What we checked |
| --- | --- |
| Hackerspace, Dr. Nuka Vrolyck and Ásmund Pudlat | Compare install prices. Host two connections, tuck two different cards under Ásmund and use Dr. Nuka without moving the other cards. |
| Read/Write/Share | Host a card facedown and return it to the stack. The Corp never sees its title. |
| Botulus and Palisade | Inspect the ice attachment from either seat without starting a run. Use its virus counter during the encounter. |
| Two Botulus copies on Whitespace | Use the second copy, choose a subroutine, verify the spent counter and use the remaining copy to break the other subroutine. |
| Détente | The Corp chooses two of three hosted cards to return to HQ. The Runner declines the follow-up. |
| Bling and Paule’s Café | Play Sure Gamble from the tray. Host Cleaver, inspect the combined activation and installation cost, and install it. |
| Matryoshka | Host two copies and flip one to break a subroutine. Both seats see one of two faceup. |
| Overclock, Unity and Whitespace | Pay for two breaks with one bad publicity credit and one event credit. Jack out and see the other four event credits expire. |
| Superdeep Borehole, Azimat and two Cezves | Allocate a trash cost across five sources including the pool. Both Cezves keep distinct labels. No private R&D access or partial debit leaks while assigning credits. |
| Mahkota Langit Grid and Palisade | Only the local Grid can contribute to the rez cost. |
| Aircheck and Penumbral Toolkit | A locked pool cannot contribute. The payment preview flags a forced last credit that trashes the Toolkit. |
| Afterimage, Trickster Taka and Mantle | The Stealth-only bypass leaves Cezve, bad publicity credits and the pool untouched. |

These are selected gameplay sequences. See the [card audit](CARD_AUDIT.md) for coverage of effects and other ways to exercise the controls.

## Reproduce

Use the Chromium setup in the card audit. Each script mounts both player views on desktop and simulated portrait and landscape phones.

```sh
npm run build
node --experimental-strip-types tests/audit/hostedSequences.mjs
node --experimental-strip-types tests/audit/paymentSequences.mjs
node --experimental-strip-types tests/audit/reactionSequences.mjs
```
