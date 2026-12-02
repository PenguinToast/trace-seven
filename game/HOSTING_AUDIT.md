# Hosted cards and credit payments

December 2, 2026 · [Results](CHECKS.md) · [Turn-start triggers](REACTION_AUDIT.md)

On the rig, a hosted card slides behind its host with its top edge exposed. On ice, the card folds into a round portrait. This socket stays on the exposed edge when ice overlaps. The active encounter gets extra clearance when raising the ice would cover a later attachment. Hover or hold the strip or portrait to read the visible card. Tap to open the list without activating the host or running its server. Opponents see card backs for hidden cards.

One socket can hold several cards. A stack icon shows their count, including nested cards. The socket favors a card that can act and the inspector lists each card under its immediate host. When several copies can act, each has its own button. When only one can act, the shortcut names its copy. Empty virus counters stay visible next to the spent copy. A group arriving together gets one flight per host. Input can interrupt the animation.

Drag a program onto the highlighted ice, or a connection directly onto Hackerspace to use its displayed discount. Dropping on the rest of the rig preserves the usual choice. The server verifies the target and records the same install and choice as manual play. An intervening decision still stops the shortcut.

In a compact search for two different titles, the first card stays in its slot marked **Chosen** while you choose the second. This keeps another card from sliding under a second tap. Returning from **View board** shows only the remaining options. The first choice stays recorded.

Automatic payments take temporary run credits first, then credits on the initiating event, other eligible cards and finally the pool. **Match → Choose credit sources manually** asks only where there’s a choice. The panel identifies the cost, amounts already assigned, the current card and what each amount leaves to pay. When there are more than nine amounts, the two extremes are visible and **Other amounts** opens the rest. Cards keep their credits until the whole cost is assigned.

Both seats see a receipt after settlement. The engine captures public paying cards before they move and masks private costs. On tight layouts, **split** beside a cost means several balances paid. Open **Recent changes** for the breakdown. Controls and readouts remain available with reduced motion. Old recordings may lack the payment details or the distinction between installed and uninstalled cards.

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
