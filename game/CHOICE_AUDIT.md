# Playing through multi-step card choices

November 29, 2026 · Original audit fingerprint `2-beb255e77252ffc4`

This pass follows [the full-pool control and outcome checks](CARD_AUDIT.md). We prepared positions for 63 cards, drove their choices through the animated table in Chromium and checked the resulting positions. Desktop and simulated touch were the primary inputs. We also tried short landscape screens, and tested R&D ordering down to 320 × 568. These walkthroughs cover selected branches. They don't establish how easy every card is for a first-time player, or cover every interaction in the current catalog.

The [run and access audit](RUN_AUDIT.md) continues these walkthroughs from both seats.

## Identifying the card behind a prompt · December 11, 2026

The [source header](ui/cards/ChoiceSource.tsx) shows the illustration and name of the card asking for a decision. Select it to read the card without answering. The same header works for card picks, ability and effect choices, damage prevention, traces and psi bids. When one prompt covers several copies, the name includes the count. During a bypass, the header shows the card offering the bypass and the question names the ice.

Use the source visible to that player. Never infer one from a hidden target or a previously seen face. Identities, cards being accessed and cards opened for inspection keep their own illustrated displays.

Plain answers are centered, even when one wraps or skips several copies. If any effect option has an icon, a separate price or a second line of detail, the whole menu uses left-aligned rows so players can compare the options. A credit symbol in the label alone doesn’t require a row.

## Where a player chooses a card · December 9, 2026

The table classifies the choosing player's legal actions in [cardChoices](ui/table/board.ts). The prompt, art tiles and highlighted cards share [the action and price](ui/table/installIntent.ts) and [the same checks before committing](ui/table/useTableControls.ts). The picker keeps every alternative and uses the exact copy chosen. Reading a card never submits a move.

| Decision | Where it appears |
| --- | --- |
| Optional grip or HQ install, or a single target among visible installed cards | One eligible card appears in the prompt with its action and ⓘ. With several, **Choose from…** opens the tiles. **Back** preserves the decision. Required replacements always get a review. |
| Required grip or HQ choice | Tiles open automatically. After **View board**, the outlined button reopens them even if only one card is eligible. Opening the picker spends nothing. A group can be edited and confirmed from either place. |
| Audrey strength or combined break | A fresh activation opens cancellable tiles, including a direct multiplayer response. Multiple cards have a payment order. Once a response has fired, an outstanding cost uses the required hand choice. |
| End-of-turn discard | The same tiles show the hand. The discard count, confirmation and animation stay with the end-turn controls. |
| Piles, hosted or set-aside cards outside the board, mixed zones | The picker opens with all eligible copies. Searches keep title rows, filters and counts for interchangeable copies. |
| Hidden targets and access order | Only the choosing player's information appears. A hidden target never gets an identifying thumbnail in the prompt. |
| Groups, multi-step choices and R&D ordering | Keep the selection count, progress or ordering controls. A single remaining card does not convert an unfinished group to a one-tap offer. |
| Abilities, effects, timing, credit sources, bids and guided instructions | Keep their own controls. An action associated with a card is only a target choice when the game explicitly marks it as one. |

The [verification notes](CHECKS-archive.md#shared-card-choices--december-9-2026) describe the coverage and limits.

## Interchangeable copies · December 2, 2026

The 22 searches in this review used the shared deck picker. A search followed by a shuffle offers one tile per matching print and shows how many copies are eligible. Choosing **Cleaver ×3** installs, reveals or moves one Cleaver as the effect directs. The player can still decline, even with a single title. Tocsin labels each subtype it can skip.

The same rule applies to eligible revealed hands, set-aside cards, installs from one host, ordinary recovery and faceup Archives access order. Touch-ups offers the remaining copies on its second pick. Harmony AR Therapy takes at most one of each title. Gachapon groups the install choice, then gives each remaining card its own slot because two copies can go back into the stack together. Stealing two identical agendas still takes two accesses.

The engine keeps every legal move and records the selected copy. Only matching offers with the same zone, visibility and terms can share a tile. Known deck positions, installed cards, pending trash reactions and individually tracked Heist targets stay separate. The [verification notes](CHECKS-archive.md#interchangeable-card-choices) cover the sampled games and browser walkthroughs.

## What changed

- One selection can be revised on the board or in the eligible-card list. The source stays available for inspection. The confirmation names the action, count and any quoted credit return. On Gachapon the remaining cards are explicitly marked for removal. On a phone the source and its inspection button share the heading.
- A choice among effects stays in place as effects resolve. Checkmarks and counts show past choices, including repeats. Smart timing can advance through a final compulsory effect. It still stops to ask which card to target, or whether to take an optional effect.
- R&D ordering starts with the actual top-to-bottom order. Drag a numbered handle or use the arrows, inspect a card, switch to the board, then apply the order or keep it. A visible position distinguishes identical copies. The Runner never receives a persistent copy handle for cards inspected inside R&D.
- Cards now explain the next instruction, the cost already paid, or what declining leaves in play. For example, Anoetic Void asks you to pay 2 credits before choosing two HQ cards. Selecting and deselecting those cards cannot undo that payment. Plutus names both ways to pay its extra cost.
- Khusyuk shows how many cards each printed cost sets aside and excludes facedown installed Runner cards. Type and cost restrictions now share that check. Unrestricted trash effects still work on those cards. Prepared rules fixtures also check faceup and hosted cards.

## Animation and interaction follow-up

[Follow-up checks](CHECKS-archive.md#card-decisions-in-motion--november-29-2026) used rules fingerprint `2-db144506770eb7c0`.

Table keeps a group’s original choices in place and animates picks into editable slots. Cultivate also labels the private Archives, HQ and R&D steps. When the effect reveals the order, tap two cards to swap, drag a number to move one, or use the arrows. **View board** preserves the draft. Single-card installs still resolve on selection.

The inspector shows every identity face, with the active one first and each printing available at full size. A play without a useful target shows its warning, cost and the option to play anyway. A repeated draw that risks defeat shows the remaining number of cards in R&D. These warnings add no separate confirmation dialog.

## Walkthrough inventory

| Cards | Decisions followed through resolution |
| --- | --- |
| Mitosis, Shipment from Vladisibirsk, Greasing the Palm, Trust Operation, Pivot, Project Yagi-Uda, Mitra Aman | Skip, repeat or split an install or advancement. Remove a tag, replace ice or a root card, then decide whether to continue the run. |
| Chastushka, realloc(), Mutually Assured Destruction, Simulation Reset, Kakurenbo, Let Them Dream, Kimberlite Field, Game Over | Mix HQ and blind R&D trashes, preview a refund, reuse an Archives card, sacrifice a card or pay to save individual cards. |
| Lotus Haze, Project Ingatan, Sericulture Expansion, Embedded Reporting, Off the Books | Move an upgrade, spend or keep a counter, advance, choose the top card or take an install. |
| The Price, Simulchip, Gachapon, Rejig, Madani, Meeting of Minds, World Tree | Follow a trash or return through replacement, discount, shuffle, reveal or removal. Include Strike Fund and Buffer Drive before The Price’s install. |
| Burner, Detente, Khusyuk, Deep Dive | Change destinations, return hosted cards to hidden HQ, choose a printed cost or take a second access. |
| Red Level Clearance, Key Performance Indicators, Bahia Bands, Into the Depths, Fully Operational, Business As Usual, Wall to Wall, Bigger Picture, Lie Low, Caveat Emptor, Scapegoat, Wildcat Strike, Cohort Guidance Program, Privileged Access, Mindscaping, Predictive Planogram | Choose effects in order, repeat where permitted, see options with no target, and follow decisions handed to the opponent. |
| Cultivate, Federal Fundraising, Cataloguer, Knowledge Seeker, Harmony AR Therapy, Chain Reaction, Moshing | Reorder identical copies, take or decline a draw, revise distinct titles across filters, hand off a trash or pay a multi-card cost. |
| Sprint, Spin Doctor, Longevity Serum, Anoetic Void, Carnivore | Choose which cards to shuffle or trash. Check the subsequent draw, access, run end or removal. |
| Moon Pool, Next Big Thing, Plutus, Lightning Laboratory | Skip or reveal facedown cards and place both counters on one card, keep new draws, compare both rez costs or derez different ice at turn end. |

## Where the shared logic stops

Use [selection helpers](engine/cards/shared/selection.ts) for a group of targets chosen together. Each instruction gets its own set of targets. Longevity Serum and Moon Pool now trash the HQ choices together, following [rules 1.15.2 and 9.12.2](../library/rules/comprehensive-rules-v26.03.txt). The next Archives decision sees the just-trashed cards. The Corp AI accounts for its pending choices before committing another agenda. Moon Pool filters and reveals cards on its own terms. Game Over still charges separately for each card saved. Hidden deck ordering uses its own private options.

The [board and list share a local draft](ui/cards/pickDraft.ts). Viewing the board preserves it. An update at the same revision preserves the draft when the offer stays the same. Reloading the page, changing the revision or replacing the offer clears it. A confirmed set becomes one input for rewind. The [server validates the selection](engine/groupPick.ts), records semantic choices and stops when the instruction changes. Recorded replay frames remain independent of the current rules. Older live saves that relied on a changed intermediate decision or illegal target may fail to resume.

## Repeatable checks

From this directory run the following using the [Playwright and Chromium setup](CARD_AUDIT.md#reproduce-the-checks).

```sh
npm run check
npm run build
npm test
node --experimental-strip-types tests/audit/browser.mjs --sequences
```

The last command runs [the scripted sequences](tests/audit/browserSequences.mjs) with animations enabled at 1440 × 900, 390 × 844 and 568 × 320. It checks the exact order after Cultivate, a revised ice selection and credit refund for realloc(), separate HQ and Archives choices for Simulation Reset, and draw followed by an extra click for Red Level Clearance. The other walkthroughs above were exploratory. [Engine checks](tests/engine/groupPick.test.ts) cover illegal submissions, private copies, partial selections and separate instructions. [Network checks](tests/server/runDrops.test.ts) cover restart and rewind.
